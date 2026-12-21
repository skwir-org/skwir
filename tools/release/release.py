#!/usr/bin/env python3
"""Local Linux release gate, bundle and GitHub draft upload (ADR-053)."""

import argparse
import contextlib
import datetime
import fcntl
import getpass
import hashlib
import json
import os
from pathlib import Path
import platform
import posixpath
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
from urllib.parse import quote, unquote
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
# Where the release's own files are read (its versions, notes, package
# metadata): the working tree, which is the tag's while it is built, or the
# tag's tree exported apart for the steps after (`tagged`), whatever HEAD.
TREE = ROOT
# The gate, each a recipe, in the order it runs (ADR-053, amended
# 2026-12-07): what is likeliest to stop a release first. The 0.9.2 build
# stopped three times, each on a check running for the first time on its
# commit (deny's advisories after 16 minutes, a system's rsync in test-all
# after 42, a race in frames-check after 53), and each time ran again from
# its start.
# First, needing no build, a quarter of an hour at most (notices-check most
# of it, 2026-12-07), which `release-preflight` runs alone.
FIRST = ["lint-text", "deny", "notices-check", "release-tools-check"]
# Then the release build and the real window, whose races and slower
# machines stopped releases more than any test did.
LIKELIEST = ["build-release", "smoke", "a11y-check", "frames-check"]
# Then the long and steady: clippy, the cross builds, every test, Wine's
# forty minutes, the readers, and the budgets, which a busy machine misses.
STEADY = ["clippy-all", "check-cross", "test-all", "test-windows", "poppler-check", "mupdf-check",
          "djvu-check", "bench-check"]
CHECKS = FIRST + LIKELIEST + STEADY
# Where release-check records each commit it passed on, with a clean tree
# (`<commit>.json`), and how long a record counts for release-build: what
# no commit changes (a system's tools, the advisories) moves within days.
STAMPS = ROOT / "target/release-checks"
STAMP_HOURS = 72
# What release-build runs again where a stamp spares it the gate: the
# advisories, which move with the day. The rest of the first group (the
# formatting, the catalogs, the notices, the release's tools) moves only
# with the source, which the stamp's commit holds, documents alone after it
# changing none of it.
AGAIN = ["deny"]
# What GitHub's full checks run on, asked by release-rehearse.
FULL_WORKFLOW = "full.yml"
# What runs a part of a check, which the gate leaves out of its environment
# (tools/cross/test-windows-each.sh), and what asks the gate itself to leave
# a check out (below): no check runs told to narrow itself.
NARROWING = ("SKWIR_WINE_CRATES", "SKWIR_RELEASE_SKIP")
# What a release may leave out of its checks when its maker asks
# (`SKWIR_RELEASE_SKIP`, names apart by commas), its manifest saying so: a
# measurement of this machine's speed, which another load on it fails, and
# never a check of what the program does.
SKIPPABLE = ("bench-check",)
# What a build ran itself, in this order, before the gate's record (ADR-053,
# amended 2026-12-07): its bundle's manifest, schema 1, holds no `gate` nor
# `durations`, and still verifies for the steps after its build (0.9.2's
# AUR packages, prepared again).
CHECKS_BEFORE = ["lint-all", "deny", "notices-check", "test-all", "test-windows", "smoke", "a11y-check",
                 "frames-check", "poppler-check", "mupdf-check", "djvu-check", "bench-check",
                 "release-tools-check"]
PACKAGES = [("appimage", ["package-appimage"]),
            # arm64's, cross-built here, tried on GitHub's arm64 runners
            # by the rehearsal's full workflow (ADR-171); from schema 5.
            ("appimage-aarch64", ["package-appimage", "aarch64"]),
            *[(d, ["package-try", d]) for d in ("debian", "ubuntu", "fedora", "arch")],
            # Builds to try, made here as well (ADR-074, ADR-075).
            ("windows", ["package-windows"]), ("macos", ["package-macos"])]
# Markdown link targets, inline (after its text's `]`) or defined by reference (not
# a footnote), and code, where neither is one.
LINK = re.compile(r"\]\((?P<inline><[^>\n]*>|[^\s()]+)"
                  r"|^ {0,3}\[(?!\^)[^\]\n]+\]:[ \t]*(?P<defined><[^>\n]*>|\S+)", re.M)
CODE = re.compile(r"^ {0,3}(`{3,}|~{3,})[^\n]*\n.*?(?:^ {0,3}\1[`~]*[ \t]*$|\Z)"
                  r"|(`+).*?(?<!`)\2(?!`)", re.M | re.S)
# A line that keeps its own on the release page: a blank one, a list item, a
# heading, a quote, a table's row, HTML, a rule or a heading's underline, a link
# defined by reference; and one after which the next keeps its own: those but a
# list item or a quote, and a line ending in a break.
STARTS = re.compile(r"\s*$|\s*([-*+]|\d{1,9}[.)])(\s|$)"
                    r"| {0,3}(#{1,6}(\s|$)|>|\||<|[-*_=]+\s*$|\[[^\]\n]+\]:)")
ENDS = re.compile(r"\s*$| {0,3}(#{1,6}(\s|$)|\||<|[-*_=]+\s*$|\[[^\]\n]+\]:)|.*( {2}|\\)$")
FENCE = re.compile(r" {0,3}(`{3,}|~{3,})")
# Where a section's release page ends: the details below it are the changelog's.
DETAILS = re.compile(r"^### All changes[ \t]*$", re.M)
# The user's documents: what they name of a version is the release's, and their
# prose names none where it can (docs/RELEASING.md, step 1).
DOCUMENTS = ("README.md", "docs/guide.md", "docs/HELP-WANTED.md")
# A package's file name, as the README's install commands give it
# (`skwir_0.2.0-1_amd64.deb`, `skwir-media-0.2.0-1.x86_64.rpm`, several as
# `skwir*_0.2.0-1_amd64.deb`), or a version
# said in prose (`Skwir 0.2`, `Version 0.2`), outside code or in it alike.
VERSIONED = re.compile(r"\bskwir(?:-[a-z]+)*\*?[-_](?P<file>[0-9]+\.[0-9]+\.[0-9]+)(?=[-_.])"
                       r"|\b(?:Skwir|[Vv]ersion) (?P<said>[0-9]+\.[0-9]+(?:\.[0-9]+)?)\b")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def run(*args, capture=False, env=None):
    result = subprocess.run(args, cwd=ROOT, check=True, text=True,
                            stdout=subprocess.PIPE if capture else None, env=env)
    return result.stdout.strip() if capture else None


def git(*args):
    return run("git", *args, capture=True)


def metadata(tag):
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag),
            "Expected a stable release tag: v<major>.<minor>.<patch>")
    version = tag[1:]
    cargo = tomllib.loads((TREE / "Cargo.toml").read_text())
    require(cargo["workspace"]["package"]["version"] == version,
            "The tag and workspace version disagree")
    crates = []
    for manifest in (TREE / "crates").rglob("Cargo.toml"):
        package = tomllib.loads(manifest.read_text()).get("package", {})
        require(package.get("version") in (version, {"workspace": True}),
                f"{manifest.relative_to(TREE)} does not share the release version")
        if package:
            crates.append(package["name"])
    # Cargo.lock names each crate of the workspace at the release's version:
    # the packages build `--locked` and refuse it otherwise, an hour into
    # release-build (docs/RELEASING.md, step 1).
    locked = {p["name"]: p["version"] for p in tomllib.loads((TREE / "Cargo.lock").read_text()).get("package", [])
              if "source" not in p}
    for name in crates:
        require(locked.get(name) == version, f"Cargo.lock names {name} {locked.get(name)}, not {version}:"
                " run any cargo command (`cargo update --workspace`) and commit it (docs/RELEASING.md, step 1)")
    # skwir-git's is the commit it builds (aur.py names it at publication).
    for path in ("tools/package/aur/PKGBUILD", "tools/package/aur/skwir-bin/PKGBUILD"):
        pkgbuild = (TREE / path).read_text()
        require(re.search(rf"^pkgver={re.escape(version)}$", pkgbuild, re.M),
                f"{path}'s version disagrees")
        # The AUR takes .SRCINFO beside it, which `just package-aur` makes.
        srcinfo = Path(path).with_name(".SRCINFO")
        require(re.search(rf"^\tpkgver = {re.escape(version)}$", (TREE / srcinfo).read_text(), re.M),
                f"{srcinfo}'s version disagrees: run `just package-aur` and commit it (docs/RELEASING.md, step 1)")
    changelog = (TREE / "CHANGELOG.md").read_text()
    section = re.search(rf"^## {re.escape(version)} \((\d{{4}}-\d{{2}}-\d{{2}})\)\n"
                        r"(.*?)(?=^## |\Z)", changelog, re.M | re.S)
    require(section, f"CHANGELOG.md needs a dated section for {version}")
    # The tag holds everything above too: its notes would leave it out.
    first = re.search(r"^## .*$", changelog, re.M)
    require(first.start() == section.start(),
            f"CHANGELOG.md has “{first[0]}” above {version}: fold it into the release's section")
    date = section[1]
    datetime.date.fromisoformat(date)
    notes = section[2].strip() + "\n"
    require(notes.strip(), "Release notes are empty")
    split = details(notes)
    require(split is None or notes[:split.start()].strip() and notes[split.end():].strip(),
            f"CHANGELOG.md's {version} section needs its release page above “### All changes” "
            "and the changes below it")
    for _, path, _, target in relative_links(notes):
        require(path is not None and (TREE / path).exists(),
                f"CHANGELOG.md's {version} notes link to a file not in the source: {target}")
    for path in DOCUMENTS:
        if (TREE / path).is_file():
            for match in VERSIONED.finditer((TREE / path).read_text()):
                named = match["file"] or match["said"]
                require(named == version if match["file"] else version.startswith(named + "."),
                        f"{path} names {named}, not {version}: say no version there, or this one "
                        "(docs/RELEASING.md, step 1)")
    metainfo = ET.parse(TREE / "tools/package/linux/org.skwir.skwir.metainfo.xml")
    require(any(r.get("version") == version and r.get("date") == date
                for r in metainfo.findall("./releases/release")),
            "AppStream needs the same release version and date as the changelog")
    merged_since(version)
    return version, date, notes


def numbers(version):
    return tuple(int(n) for n in version.split("."))


def merged_since(version):
    """Each package tools/package/packages names merged into another or
    renamed (ADR-041, amended 2026-11-30) says the first version without its
    files, which the packages break, conflict with or obsolete below: that
    version is this release's or an earlier one's, else the package made
    again, empty, at this version would be one its holder breaks; and it is
    after the last release whose table did not name it merged yet, which
    still made it with its files, else that release's package would be left
    beside the holder taking them. The version is written before the
    release is named (0.9.2, where 0.10.0 may come first)."""
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(ROOT / "tools/package"))
    import packages
    path = "tools/package/packages"
    merged = packages.parse((TREE / path).read_text(), path)[3]
    tags = sorted((t for t in git("tag", "--list", "v*").split() if re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", t)
                   and numbers(t[1:]) < numbers(version)), key=lambda t: numbers(t[1:]), reverse=True)
    tables = {}

    def named(tag):
        if tag not in tables:
            held = git("ls-tree", "--name-only", tag, "--", path)
            tables[tag] = packages.parse(git("show", f"{tag}:{path}"), f"{tag}:{path}")[3] if held else {}
        return tables[tag]

    for name, (_, since, _) in merged.items():
        require(numbers(since) <= numbers(version),
                f"{path} merges {name} from {since}, after {version}: the first version without it is this "
                f"one or an earlier one (ADR-041)")
        last = next((tag for tag in tags if name not in named(tag)), None)
        if last is not None:
            require(numbers(last[1:]) < numbers(since),
                    f"{path} merges {name} from {since}, but {last} still made it: say a version after "
                    f"{last[1:]} (ADR-041)")


def relative_links(notes):
    """Each link and image in the notes that names a file of the source, outside code.

    Yields its target's span, its path from the root (None when it leaves the
    source), whether it is an image, and the target as written. The changelog is
    at the root, so paths start there.
    """
    code = [m.span() for m in CODE.finditer(notes)]
    for link in LINK.finditer(notes):
        group = "inline" if link["inline"] is not None else "defined"
        start, end = link.span(group)
        target = link[group].removeprefix("<").removesuffix(">")
        if any(a <= start < b for a, b in code) or re.match(r"[A-Za-z][\w+.-]*:|#|//", target):
            continue
        image = False
        if group == "inline":
            # The text's `[`, past any brackets nested in it (an image in a link).
            depth, opening = 0, link.start()
            while opening >= 0:
                depth += {"]": 1, "[": -1}.get(notes[opening], 0)
                if depth == 0:
                    break
                opening -= 1
            if opening < 0:
                continue
            image = notes[opening - 1:opening] == "!"
        path = posixpath.normpath(unquote(target.partition("#")[0]).lstrip("/"))
        outside = path in (".", "..") or path.startswith("../")
        yield (start, end), None if outside else path, image, target


def unwrapped(notes):
    """The notes with each paragraph and list item on one line.

    GitHub breaks a release's notes at the end of each line, and the changelog
    wraps its lines; fenced code keeps them (the changelog fences its code).
    """
    lines, fence = [], None
    for line in notes.splitlines():
        opening = FENCE.match(line)
        if fence:
            lines.append(line)
            if re.fullmatch(rf" {{0,3}}{re.escape(fence[0])}{{{len(fence)},}}\s*", line):
                fence = None
        elif opening:
            fence = opening[1]
            lines.append(line)
        elif lines and not STARTS.match(line) and not ENDS.match(lines[-1]) and not FENCE.match(lines[-1]):
            lines[-1] = lines[-1].rstrip() + " " + line.strip()
        else:
            lines.append(line)
    return "\n".join(lines) + "\n" * notes.endswith("\n")


def details(notes):
    """A section's `### All changes` heading, outside code, if it has one."""
    code = [m.span() for m in CODE.finditer(notes)]
    return next((m for m in DETAILS.finditer(notes) if not any(a <= m.start() < b for a, b in code)), None)


def anchor(heading):
    """GitHub's anchor for a heading: lowercase, its punctuation but hyphens and
    underscores dropped, its spaces hyphens."""
    return re.sub(r"[^\w\- ]", "", heading.lower()).replace(" ", "-")


def release_page(notes, heading):
    """What a release's page shows of its changelog section: what is above its
    `### All changes`, then a link to the section for the rest; a section
    without it, whole."""
    split = details(notes)
    if split is None:
        return notes
    return (notes[:split.start()].rstrip() +
            f"\n\n**Full details**: [CHANGELOG.md](CHANGELOG.md#{anchor(heading)})\n")


def published(notes, repo, tag):
    """The notes for GitHub's release page, away from the files they link to.

    Each paragraph and list item is one line (`unwrapped`). The changelog keeps
    its links relative, read in the repository; on the page each leads to its
    file at the tag (an image to the file itself). Paths that leave the source
    never get here: metadata refuses them.
    """
    notes = unwrapped(notes)
    parts, last = [], 0
    for (start, end), path, image, target in relative_links(notes):
        kind = "raw" if image else "tree" if (TREE / path).is_dir() else "blob"
        fragment = target.partition("#")[2]
        url = f"https://github.com/{repo}/{kind}/{tag}/{quote(path)}" + (f"#{fragment}" if fragment else "")
        parts += [notes[last:start], url]
        last = end
    return "".join(parts) + notes[last:]


def source(tag):
    """The tag's commit, checked out with a clean tree: what a build makes
    its packages of."""
    commit = git("rev-parse", "HEAD")
    require(tag_commit(tag) == commit, "Check out the release tag before building")
    require(not git("status", "--porcelain", "--untracked-files=all"),
            "Release source must be clean, including untracked files")
    return commit


def tag_commit(tag):
    """The commit a release's tag names, annotated or not."""
    found = subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"],
                           cwd=ROOT, text=True, stdout=subprocess.PIPE)
    require(found.returncode == 0, f"No tag {tag} here")
    return found.stdout.strip()


@contextlib.contextmanager
def tagged(tag):
    """The tag's commit, its tree read as TREE meanwhile: checked out apart
    (under target/, gone after) through an index of its own, whatever HEAD
    and the working tree hold. The steps after the build (verify, upload,
    the AUR's) run so from main once it has moved on, and refuse a bundle
    of another commit as before; a build alone needs the tag checked out
    (`source`)."""
    global TREE
    commit = tag_commit(tag)
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f".{tag}-", dir=ROOT / "target") as apart:
        tree = Path(apart) / "tree"
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(apart) / "index")}
        for args in (("read-tree", commit), ("checkout-index", "--all", f"--prefix={tree}/")):
            subprocess.run(["git", *args], cwd=ROOT, env=env, check=True, stdout=subprocess.DEVNULL)
        kept, TREE = TREE, tree
        try:
            yield commit
        finally:
            TREE = kept


# The architectures Linux's portable builds are made for (ADR-171), x86-64
# first: arm64 from the manifest's schema 5.
ARCHES = ("x86_64", "aarch64")
# The schema of the manifest a build writes now.
SCHEMA = 5


def arches(schema=SCHEMA):
    """The architectures a bundle of `schema` holds portable builds for."""
    return ARCHES if schema >= 5 else ARCHES[:1]


def packages(schema=SCHEMA):
    """What a build of `schema` packaged, in order."""
    return [(name, command) for name, command in PACKAGES if schema >= 5 or name != "appimage-aarch64"]


def portable(version, arch="x86_64"):
    """The AppImage and the tarball of the same tree (ADR-052), the tarball
    by gzip and by zstd (ADR-169), for `arch`."""
    return [f"skwir-{version}-{arch}.AppImage", f"skwir-{version}-linux-{arch}.tar.gz",
            f"skwir-{version}-linux-{arch}.tar.zst"]


def patching(arch):
    """The patch step of `arch`, as a build times it: x86-64's by the name
    it had before arm64 (ADR-171)."""
    return PATCHES if arch == "x86_64" else f"{PATCHES} {arch}"


# The step after the packages that makes the patches from earlier releases
# and update.json (ADR-169), timed as they are.
PATCHES = "update-patches"


def patched(version, directory, schema=SCHEMA):
    """What the patch step adds to a bundle: update.json, and the sets it
    lists, each checked against it, as are the tarballs it names, the
    program it names against the tarball's, and each set's own set.json
    against its entry; a target for each architecture of `schema`."""
    try:
        return patched_checked(version, directory, schema)
    except (KeyError, TypeError, AttributeError, json.JSONDecodeError) as error:
        raise ValueError(f"update.json lacks or misnames what it holds: {error!r}") from error


def patched_checked(version, directory, schema):
    manifest = json.loads((directory / "update.json").read_text())
    platforms = sorted(f"linux-{arch}" for arch in arches(schema))
    require(manifest.get("schema") == 1 and manifest.get("name") == "skwir"
            and manifest.get("version") == version and sorted(manifest.get("targets", {})) == platforms,
            "update.json is not this release's")
    names = []
    for arch in arches(schema):
        names += patched_target(version, directory, manifest, arch)
    require(len(set(names)) == len(names), "update.json names a set twice")
    return ["update.json", *names]


def patched_target(version, directory, manifest, arch):
    """update.json's target for `arch`, checked: its tarballs, its program,
    its sets."""
    platform_ = f"linux-{arch}"
    target = manifest["targets"][platform_]
    gz, zst = portable(version, arch)[1:]
    refs = [target["archive"], *target["archives"], *target["patches"]]
    require({a["file"] for a in target["archives"]} == {gz, zst} and target["archive"]["file"] == gz,
            "update.json names other tarballs")
    for ref in refs:
        path = directory / ref["file"]
        require(path.is_file() and digest(path) == ref["sha256"] and path.stat().st_size == ref["size"],
                f"update.json disagrees with {ref['file']}")
    binary = target["binary"]
    require(binary["path"] == "usr/bin/skwir", "update.json names another program")
    program = tarball_file(directory / gz, f"skwir-{version}-{platform_}/usr/bin/skwir")
    require(program is not None and hashlib.sha256(program).hexdigest() == binary["sha256"]
            and len(program) == binary["size"], "update.json's program is not the tarball's")
    hex64 = re.compile(r"[0-9a-f]{64}")
    names = []
    for patch in target["patches"]:
        name = patch["file"]
        named = re.fullmatch(rf"skwir-([0-9]+\.[0-9]+\.[0-9]+)-to-{re.escape(version)}-{platform_}\.patch\.tar",
                             name)
        require(named and named.group(1) == patch["from"] and patch["kind"] == "tree"
                and hex64.fullmatch(patch["from_sha256"]),
                f"update.json's entry for {name} names another set")
        said = set_doc(directory / name)
        require(said is not None and said.get("schema") == 1 and said.get("from") == patch["from"]
                and said.get("to") == version and said.get("target") == platform_,
                f"{name} says it is another set")
        names.append(name)
    return names


def tarball_file(path, member):
    """The bytes of `member` of the gzip tarball at `path`, if it holds it
    as a file."""
    with tarfile.open(path, "r:gz") as tar:
        try:
            info = tar.getmember(member)
        except KeyError:
            return None
        stream = tar.extractfile(info) if info.isfile() else None
        return stream.read() if stream else None


def set_doc(path):
    """What a set's set.json, its first member, says; None where it has none."""
    try:
        with tarfile.open(path, "r:") as tar:
            first = tar.next()
            if first is None or first.name != "set.json" or not first.isfile():
                return None
            return json.loads(tar.extractfile(first).read())
    except (tarfile.TarError, json.JSONDecodeError):
        return None


def updating(arch="x86_64"):
    """What AppImage's updaters read beside the AppImage (ADR-142): its zsync
    file, named without a version, so the latest release's is found by its
    name (skwir.org's `/latest/`). It holds the image's own checksums."""
    return [f"skwir-{arch}.AppImage.zsync"]


def tried(version):
    """Windows' and macOS's builds to try, by system (ADR-074, ADR-075)."""
    return {"windows": [f"skwir-{version}-windows-x86_64.msi", f"skwir-{version}-windows-x86_64.zip"],
            "macos": [f"skwir-{version}-macos-arm64.dmg", f"skwir-{version}-macos-arm64.zip"]}


def companioned(version, schema=SCHEMA):
    """The assets each with its checksum beside it (`<name>.sha256`)."""
    return [*(name for arch in arches(schema) for name in portable(version, arch)),
            *(name for names in tried(version).values() for name in names)]


def macos_sdk():
    """Where `just macos-sdk` puts Apple's SDK, as tools/package/macos.sh
    reads it."""
    data = os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local/share")
    return Path(data) / "skwir-build/macos-sdk"


def rpm_key():
    """The key that signs the release's `.rpm` packages (ADR-142, amended),
    named by its public file: the repositories' key,
    `tools/package/repository/skwir.asc`. Skwir's dnf repository checks each
    package, and PackageKit (GNOME Software, Discover) takes only what a key
    it trusts signed. Checked now as `just repositories` checks it
    (`repository.py --check-key`), so that a key the publication would
    refuse stops the release before its hour of checks: one key, its secret
    part in GnuPG's keyring and signing here (gpg asks for its passphrase
    now), valid for 180 days yet, what it signs read back with the file
    alone."""
    public = ROOT / "tools/package/repository/skwir.asc"
    require(public.is_file(), "No repositories' key (tools/package/repository/skwir.asc): docs/RELEASING.md")
    run(sys.executable, "tools/package/repository.py", "--check-key", "--key", str(public), capture=True)
    return public


# The signatures of a release's SHA256SUMS (ADR-170), each in hex, as
# Mandara signs its own: the name its key has in `release-keys.txt` and its
# private file, OpenSSL's name, the file published, and the DER that makes
# its raw public key OpenSSL's to read. Ed25519 for what verifies releases
# today; SLH-DSA (FIPS 205, its pure form, no context), hash-based, for a
# quantum computer that would forge Ed25519's.
SIGNATURES = [
    ("ed25519", "ED25519", "SHA256SUMS.sig", "302a300506032b6570032100"),
    ("slh-dsa-sha2-128s", "SLH-DSA-SHA2-128s", "SHA256SUMS.slh-dsa-sha2-128s.sig",
     "3030300b0609608648016503040314032100"),
]
SIGNED = [name for _, _, name, _ in SIGNATURES]


def release_keys_file():
    """The release keys' public halves, in the tree the release is read
    from: a line each, `<name> <hex>`, `#` beginning a comment. A key
    changed is added before the one it replaces is let go of, so a
    release signed with either verifies meanwhile."""
    return TREE / "tools/release/release-keys.txt"


def public_keys():
    """The release keys' public halves, raw, by name; each algorithm one at
    least."""
    path = release_keys_file()
    require(path.is_file(), f"No release keys ({path.relative_to(TREE)}): run `just release-keys` (docs/RELEASING.md)")
    keys = {name: [] for name, *_ in SIGNATURES}
    for line in path.read_text().splitlines():
        line = line.split("#", 1)[0].split()
        if not line:
            continue
        require(len(line) == 2 and line[0] in keys and re.fullmatch(r"[0-9a-f]{64}", line[1]),
                f"{path.relative_to(TREE)} holds a line that names no release key: {' '.join(line)}")
        keys[line[0]].append(bytes.fromhex(line[1]))
    for name, found in keys.items():
        require(found, f"{path.relative_to(TREE)} names no {name} key")
    return keys


def private_keys():
    """Where the release keys' private halves are kept, outside the
    source: `SKWIR_RELEASE_KEYS`, else beside the macOS SDK, in the user's
    data folder. Each encrypted by the one passphrase."""
    asked = os.environ.get("SKWIR_RELEASE_KEYS")
    return Path(asked) if asked else macos_sdk().parent / "release-keys"


# The release keys' passphrase where the tests give it, taken out of the
# environment as this starts, so that nothing it starts inherits it.
GIVEN_PASSPHRASE = os.environ.pop("SKWIR_RELEASE_KEYS_PASSPHRASE", None)
# The passphrase the keys had, for `--change-passphrase`, where the tests
# give it; else it is asked at the prompt.
GIVEN_OLD_PASSPHRASE = os.environ.pop("SKWIR_RELEASE_KEYS_OLD_PASSPHRASE", None)


def passphrase(again=False):
    """The release keys' passphrase, never left in the environment where
    the builds started after would inherit it:
    `SKWIR_RELEASE_KEYS_PASSPHRASE` where set (the tests, taken out of
    it as this starts); else what the command `SKWIR_RELEASE_KEYS_ASK`
    prints (a password manager's, through the desktop's Secret Service:
    `secret-tool lookup <attribute> <value>`); else asked here."""
    if GIVEN_PASSPHRASE is not None:
        return GIVEN_PASSPHRASE
    command = os.environ.get("SKWIR_RELEASE_KEYS_ASK", "").strip()
    if command:
        # Its input and its errors the terminal's, for it to ask there.
        result = subprocess.run(shlex.split(command), stdout=subprocess.PIPE, text=True)
        said = result.stdout.removesuffix("\n")
        require(result.returncode == 0 and said,
                f"SKWIR_RELEASE_KEYS_ASK gave no passphrase (`{command}`: a database locked, an entry not found?)")
        return said
    said = getpass.getpass("Passphrase of the release keys: ")
    if again:
        require(getpass.getpass("The same passphrase again: ") == said, "The two passphrases differ")
    return said


def openssl(*args, secret, capture=True):
    """openssl, the passphrase given on its input, never on its command
    line."""
    return subprocess.run(["openssl", *args], input=(secret + "\n").encode(), check=True,
                          capture_output=capture).stdout


# The cost of guessing a release key's passphrase: scrypt (memory-hard),
# 16 MiB a guess (N, r: OpenSSL refuses more than 32 MiB), p raising its
# time to 0.4 s (2026-12-18, OpenSSL 3.5.9). `genpkey`'s own encryption is
# PBKDF2 at 2,048 iterations: 5 ms a guess.
SCRYPT = ("-scrypt", "-scrypt_N", "16384", "-scrypt_r", "8", "-scrypt_p", "16")


def encrypted(pem, secret, out):
    """The private key `pem` (bytes, never written in the clear) written to
    `out`, encrypted by `secret` under `SCRYPT`. The key goes on openssl's
    input, the passphrase through a pipe of its own."""
    read, write = os.pipe()
    try:
        os.write(write, (secret + "\n").encode())
    finally:
        os.close(write)
    old = os.umask(0o077)
    try:
        subprocess.run(["openssl", "pkcs8", "-topk8", *SCRYPT, "-passout", f"fd:{read}", "-out", str(out)],
                       input=pem, pass_fds=(read,), check=True, capture_output=True)
    finally:
        os.umask(old)
        os.close(read)


def check_openssl():
    """OpenSSL 3.5 or later: the first to sign with SLH-DSA."""
    listed = subprocess.run(["openssl", "list", "-signature-algorithms"], check=True,
                            capture_output=True, text=True).stdout
    for _, algorithm, _, _ in SIGNATURES:
        require(algorithm.lower() in listed.lower(), f"This openssl cannot sign with {algorithm}: 3.5 or later is needed")


def sign(data_path, secret, folder):
    """Each signature of the file at `data_path`, in hex, by name."""
    signed = {}
    for name, _, published, _ in SIGNATURES:
        key = folder / f"{name}.pem"
        require(key.is_file(), f"No {name} release key in {folder}: run `just release-keys` (docs/RELEASING.md)")
        try:
            raw = openssl("pkeyutl", "-sign", "-rawin", "-inkey", str(key), "-passin", "stdin",
                          "-in", str(data_path), secret=secret)
        except subprocess.CalledProcessError as error:
            raise ValueError(f"The {name} release key did not sign (a wrong passphrase?): "
                             f"{error.stderr.decode(errors='replace').strip()}") from None
        signed[published] = raw.hex() + "\n"
    return signed


def check_signatures(data_path, signatures):
    """Whether each signature (hex, by its file's name) is one of a release
    key's over the file at `data_path`; none missing."""
    keys = public_keys()
    with tempfile.TemporaryDirectory(prefix="skwir-signature-") as work:
        work = Path(work)
        for name, _, published, prefix in SIGNATURES:
            text = signatures.get(published)
            require(text is not None, f"No {published}: the release is not signed")
            require(re.fullmatch(r"(?:[0-9a-f]{2})+\n?", text) is not None, f"{published} is not a signature in hex")
            (work / "signature").write_bytes(bytes.fromhex(text.strip()))
            good = False
            for key in keys[name]:
                (work / "key.der").write_bytes(bytes.fromhex(prefix) + key)
                result = subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
                                         "-inkey", str(work / "key.der"), "-in", str(data_path),
                                         "-sigfile", str(work / "signature")], capture_output=True)
                good = good or result.returncode == 0
            require(good, f"{published} is no release key's signature of {data_path.name}")


def signing(secret=None):
    """The release keys, proven now as the `.rpm`'s is: OpenSSL able, the
    keys there, the passphrase theirs, what they sign checked against the
    keys published. Their folder and the passphrase."""
    check_openssl()
    folder = private_keys()
    secret = passphrase() if secret is None else secret
    with tempfile.TemporaryDirectory(prefix="skwir-signature-") as work:
        probe = Path(work) / "probe"
        probe.write_text("skwir's release keys, proven\n")
        check_signatures(probe, sign(probe, secret, folder))
    return folder, secret


def make_keys():
    """The release keys made (`just release-keys`): their private halves
    encrypted by a passphrase asked twice (`SCRYPT`), in a folder of the
    user's alone, and their public halves added to `release-keys.txt`.
    Refused where the folder holds one already. Both are made in a folder
    beside them before either is put in place: one that fails leaves
    none."""
    check_openssl()
    folder = private_keys()
    for name, *_ in SIGNATURES:
        require(not (folder / f"{name}.pem").exists(),
                f"{folder / (name + '.pem')} exists: a key is never made over another (docs/RELEASING.md, A new release key)")
    secret = passphrase(again=True)
    require(len(secret) >= 12, "A passphrase of 12 characters at least")
    folder.mkdir(parents=True, exist_ok=True, mode=0o700)
    folder.chmod(0o700)
    lines = []
    with tempfile.TemporaryDirectory(prefix=".making-", dir=folder) as making:
        making = Path(making)
        for name, algorithm, _, prefix in SIGNATURES:
            pem = subprocess.run(["openssl", "genpkey", "-algorithm", algorithm], check=True,
                                 capture_output=True).stdout
            encrypted(pem, secret, making / f"{name}.pem")
            der = openssl("pkey", "-in", str(making / f"{name}.pem"), "-passin", "stdin", "-pubout",
                          "-outform", "DER", secret=secret)
            require(der.startswith(bytes.fromhex(prefix)) and len(der) == len(prefix) // 2 + 32,
                    f"openssl made a {name} key of another form")
            lines.append(f"{name} {der[len(prefix) // 2:].hex()}\n")
        for name, *_ in SIGNATURES:
            (making / f"{name}.pem").rename(folder / f"{name}.pem")
    path = release_keys_file()
    head = path.read_text() if path.is_file() else (
        "# skwir's release keys (ADR-170): the public halves of the keys that\n"
        "# sign each release's SHA256SUMS, `<name> <hex>`. SHA256SUMS.sig is\n"
        "# Ed25519's, SHA256SUMS.slh-dsa-sha2-128s.sig SLH-DSA's (FIPS 205, pure,\n"
        "# no context), each in hex. A release is genuine where both verify.\n")
    path.write_text(head + "".join(lines))
    print(f"Release keys made in {folder}: keep a copy of that folder and its passphrase apart.")
    print(f"Their public halves are added to {path.relative_to(ROOT)}: commit it.")


def encrypt_keys_again(change=False):
    """The release keys there encrypted again under `SCRYPT`: by the same
    passphrase (`just release-keys --encrypt-again`: keys made before
    their encryption was), or by another (`--change-passphrase`: the one
    they had asked at the prompt, as it was typed when they were made; the
    new one as a passphrase is taken, a password manager's where
    `SKWIR_RELEASE_KEYS_ASK` names it). Each is written beside itself, then
    put in its place; neither is changed unless both open."""
    check_openssl()
    folder = private_keys()
    if change:
        old = GIVEN_OLD_PASSPHRASE if GIVEN_OLD_PASSPHRASE is not None else getpass.getpass(
            "The release keys' passphrase until now, typed as when they were made: ")
        secret = passphrase(again=True)
        require(len(secret) >= 12, "A passphrase of 12 characters at least")
    else:
        old = secret = passphrase()
    with tempfile.TemporaryDirectory(prefix=".encrypting-", dir=folder) as work:
        work = Path(work)
        for name, *_ in SIGNATURES:
            key = folder / f"{name}.pem"
            require(key.is_file(), f"No {name} release key in {folder}")
            try:
                pem = openssl("pkey", "-in", str(key), "-passin", "stdin", secret=old)
            except subprocess.CalledProcessError:
                hint = ("" if change else ": where it was typed when they were made and now comes "
                        "from elsewhere, `just release-keys --change-passphrase` asks that one")
                raise ValueError(f"The {name} release key did not open (a wrong passphrase?){hint}") from None
            encrypted(pem, secret, work / f"{name}.pem")
        for name, *_ in SIGNATURES:
            (work / f"{name}.pem").replace(folder / f"{name}.pem")
    signing(secret)
    print(f"Release keys in {folder} encrypted again{', by the new passphrase' if change else ''}, and proven.")


def patterns(version, schema=SCHEMA):
    """Derive split package names from their owning manifests, not a second list."""
    package = tomllib.loads((TREE / "crates/skwir/Cargo.toml").read_text())["package"]
    result = {}
    for arch in arches(schema):
        result["appimage" if arch == "x86_64" else f"appimage-{arch}"] = [
            rf"{re.escape(name)}{suffix}" for name in portable(version, arch) for suffix in ("", r"\.sha256")
        ] + [re.escape(name) for name in updating(arch)]
    for system, names in tried(version).items():
        result[system] = [rf"{re.escape(name)}{suffix}" for name in names for suffix in ("", r"\.sha256")]
    for distro, key, template in (
        ("debian", "deb", r"{}_{version}-[0-9]+_amd64\.deb"),
        # Ubuntu's revision names the release it was made on (deb.sh).
        ("ubuntu", "deb", r"{}_{version}-[0-9]+ubuntu[0-9]+\.[0-9]+_amd64\.deb"),
        ("fedora", "generate-rpm", r"{}-{version}-[0-9]+\.x86_64\.rpm"),
    ):
        config = package["metadata"][key]
        names = [config.get("name", package["name"])]
        names += [v["name"] for v in config.get("variants", {}).values()]
        result[distro] = [template.format(re.escape(n), version=re.escape(version))
                          for n in names]
    pkgbuild = (TREE / "tools/package/aur/PKGBUILD").read_text()
    # A literal array, on one line or several.
    name_match = re.search(r"^pkgname=\(([^)]*)\)$", pkgbuild, re.M)
    revision_match = re.search(r"^pkgrel=([0-9]+)$", pkgbuild, re.M)
    require(name_match and revision_match, "Expected literal pkgname array and numeric pkgrel in PKGBUILD")
    names = shlex.split(name_match[1])
    revision = revision_match[1]
    result["arch"] = [rf"{re.escape(n)}-{re.escape(version)}-{revision}-x86_64\.pkg\.tar\.zst"
                      for n in names]
    return result


def select(directory, expressions):
    files = list(directory.iterdir())
    require(all(p.is_file() and not p.is_symlink() for p in files),
            f"Unexpected directory or symlink in {directory.name}")
    selected = []
    for expression in expressions:
        matches = [p for p in files if re.fullmatch(expression, p.name)]
        require(len(matches) == 1, f"Expected exactly one asset matching {expression}")
        selected.extend(matches)
    require(set(selected) == set(files), f"Unexpected assets in {directory.name}")
    require(len(selected) == len(set(selected)), "Package metadata declares duplicate asset names")
    return selected


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def skipped():
    """The checks `SKWIR_RELEASE_SKIP` asks left out, in the gate's order;
    any but what `SKIPPABLE` names is refused."""
    asked = {n.strip() for n in os.environ.get("SKWIR_RELEASE_SKIP", "").split(",") if n.strip()}
    for name in sorted(asked):
        require(name in SKIPPABLE, f"{name} is not left out of a release: only {', '.join(SKIPPABLE)} may be")
    return [c for c in CHECKS if c in asked]


def now():
    return datetime.datetime.now(datetime.timezone.utc)


def instant(moment):
    """A moment as the records keep it: UTC, to the second."""
    return moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def spent(seconds):
    """A duration as people read it: `21s`, `12m 05s`, `1h 42m`."""
    hours, rest = divmod(round(seconds), 3600)
    minutes, seconds = divmod(rest, 60)
    return f"{hours}h {minutes:02d}m" if hours else f"{minutes}m {seconds:02d}s" if minutes else f"{seconds}s"


def timed(label, steps, env=None, durations=None):
    """Runs each step (`(name, just's arguments)`), saying as each ends how
    long it took, into `durations` (seconds by name, in order, those of
    steps before included); on a failure, how long it ran and what passed
    before. Returns `durations`."""
    durations = {} if durations is None else durations
    for number, (name, command) in enumerate(steps, 1):
        start = now()
        try:
            run("just", *command, env=env)
        except subprocess.CalledProcessError:
            print(f"{label}: {name} failed after {spent((now() - start).total_seconds())}; before it:", flush=True)
            say_durations(durations)
            raise
        durations[name] = round((now() - start).total_seconds())
        count = f" ({number}/{len(steps)})" if len(steps) > 1 else ""
        print(f"{label}: {name} passed in {spent(durations[name])}{count}", flush=True)
    return durations


def say_durations(durations):
    for name, seconds in durations.items():
        print(f"  {name:<22} {spent(seconds):>9}")
    if durations:
        print(f"  {'in all':<22} {spent(sum(durations.values())):>9}", flush=True)


def changed_between(older, newer):
    """The paths changed from commit `older` to commit `newer`, its
    descendant, or None when it is not one."""
    if older != newer and subprocess.run(["git", "merge-base", "--is-ancestor", older, newer],
                                         cwd=ROOT, stderr=subprocess.DEVNULL).returncode != 0:
        return None
    return [p for p in git("diff", "--no-renames", "--name-only", "-z", older, newer).split("\0") if p]


def documents_alone(paths):
    """Whether each path is a document no check reads: a Markdown file, or
    anything under docs/ (its images too). A version, Cargo.lock, the
    metainfo or a PKGBUILD is none: a version's bump checks again. The
    documents a release names (CHANGELOG.md, the README) are the
    release's metadata, which release-build always checks."""
    return all(p.endswith(".md") or p.startswith("docs/") for p in paths)


def clean():
    return not git("status", "--porcelain", "--untracked-files=all")


def gate_record(record):
    """Whether a record of the gate has the shape the stamps and the
    manifests give it; its checks those this gate runs, but what it left out."""
    left_out = record.get("skipped", [])
    durations = record.get("durations")
    return (isinstance(record.get("commit"), str) and re.fullmatch(r"[0-9a-f]{40}", record["commit"])
            and isinstance(left_out, list) and all(c in SKIPPABLE for c in left_out)
            and left_out == [c for c in CHECKS if c in left_out]
            and record.get("checks") == [c for c in CHECKS if c not in left_out]
            and isinstance(durations, dict) and list(durations) == record["checks"]
            and all(isinstance(s, int) and s >= 0 for s in durations.values())
            and all(isinstance(record.get(k), str) for k in ("began", "ended")))


def stamp(commit, left_out):
    """The newest stamp that counts for `commit`, or None, saying why each
    of the last days' did not: release-check's record of a whole gate passed
    on this commit, or on an ancestor whose difference is documents alone,
    within STAMP_HOURS, that left out nothing this build does not."""
    moment, found, expired = now(), [], None
    for path in sorted(STAMPS.glob("*.json")) if STAMPS.is_dir() else ():
        try:
            record = json.loads(path.read_text())
            age = (moment - datetime.datetime.fromisoformat(record["ended"])).total_seconds() / 3600
            stamped = record["commit"]
        except (OSError, ValueError, KeyError, TypeError, AttributeError):
            print(f"Stamp {path.name}: unreadable, so it does not count")
            continue
        # Another line's stamps, and those of commits gone, are none of this one's.
        if path.stem != stamped or not re.fullmatch(r"[0-9a-f]{40}", stamped):
            continue
        changed = changed_between(stamped, commit)
        if changed is None:
            continue
        where = "this commit" if stamped == commit else stamped[:12]
        if not 0 <= age <= STAMP_HOURS:
            expired = expired if expired and expired[1] < age else (where, age)
        elif not gate_record(record):
            print(f"Stamp of {where}: not a record of this gate's checks, so it does not count")
        elif not documents_alone(changed):
            others = [p for p in changed if not documents_alone([p])]
            print(f"Stamp of {where} ({age:.0f} h old): {', '.join(others[:3])}"
                  f"{' and more' if len(others) > 3 else ''} changed since, so it does not count")
        elif not set(record.get("skipped", [])) <= set(left_out):
            print(f"Stamp of {where}: it left out {', '.join(record['skipped'])}, which this build"
                  " does not, so it does not count")
        else:
            found.append((age, record))
    if found:
        return min(found, key=lambda f: f[0])[1]
    if expired:
        print(f"Stamp of {expired[0]}: {expired[1]:.0f} h old, and a stamp counts for {STAMP_HOURS} h")
    return None


def gate(tag=None, first=False):
    """release-check: the release's metadata when a tag is given, then each
    check, timed, stopping at the first that fails. The whole gate passed
    on a clean tree stamps its commit (STAMPS); `first` runs the first
    group alone (release-preflight) and stamps nothing. Returns the gate's
    record."""
    label = "release-preflight" if first else "release-check"
    left_out = [] if first else skipped()
    if tag:
        metadata(tag)
        print(f"{label}: {tag}'s metadata agrees", flush=True)
    commit, kept = git("rev-parse", "HEAD"), clean()
    if not first and not kept:
        print(f"{label}: the tree has changes, so this gate stamps no commit", flush=True)
    # The whole gate, whatever the shell running it narrowed: a
    # SKWIR_WINE_CRATES left there would run only its crates under Wine.
    env = {k: v for k, v in os.environ.items() if k not in NARROWING}
    for recipe in left_out:
        print(f"Left out, as SKWIR_RELEASE_SKIP asks: {recipe}")
    began = now()
    names = [c for c in (FIRST if first else CHECKS) if c not in left_out]
    durations = timed(label, [(c, [c]) for c in names], env=env)
    record = {"schema": 1, "commit": commit, "began": instant(began), "ended": instant(now()),
              "checks": names, **({"skipped": left_out} if left_out else {}), "durations": durations}
    print(f"{label} passed in {spent((now() - began).total_seconds())}:")
    say_durations(durations)
    if first:
        return record
    if kept and clean() and git("rev-parse", "HEAD") == commit:
        STAMPS.mkdir(parents=True, exist_ok=True)
        path = STAMPS / f"{commit}.json"
        partial = path.with_suffix(".partial")
        partial.write_text(json.dumps(record, indent=2) + "\n")
        partial.replace(path)
        print(f"Stamped {commit[:12]}: {path.relative_to(ROOT)}; release-build takes it for"
              f" {STAMP_HOURS} h, then runs {', '.join(AGAIN)} alone")
    elif kept:
        print(f"{label}: the tree changed while it ran, so it stamps no commit")
    return record


def checksums(directory):
    return "".join(f"{digest(p)}  {p.name}\n" for p in sorted(directory.iterdir())
                   if p.name not in ("SHA256SUMS", *SIGNED))


def verify(directory, tag, commit, version, notes):
    require(directory.is_dir() and not directory.is_symlink(), "No release bundle; run release-build first")
    manifest = json.loads((directory / "manifest.json").read_text())
    require(manifest.get("schema") in (1, 2, 3, 4, 5), "Bundle's manifest is of no schema this release knows")
    before = manifest["schema"] == 1
    checks = CHECKS_BEFORE if before else CHECKS
    left_out = manifest.get("skipped", [])
    require(isinstance(left_out, list) and all(c in SKIPPABLE for c in left_out)
            and left_out == [c for c in checks if c in left_out],
            "Bundle names a check left out that no release may leave out")
    require(manifest["tag"] == tag
            and manifest["version"] == version and manifest["commit"] == commit
            and manifest["date"] == metadata(tag)[1]
            and manifest["checks"] == [c for c in checks if c not in left_out]
            and manifest["platform"] == "linux-x86_64",
            "Bundle identity or required checks disagree with the release")
    if not before:
        record_of_gate(manifest, commit)
    if left_out:
        print(f"Left out of its checks, as its build was asked: {', '.join(left_out)}")
    expressions = [e for group in patterns(version, manifest["schema"]).values() for e in group]
    # Before schema 3, a release carried no zstd tarball and no patches.
    if manifest["schema"] < 3:
        expressions = [e for e in expressions if not e.startswith(re.escape(portable(version)[2]))]
    else:
        expressions += [re.escape(n) for n in patched(version, directory, manifest["schema"])]
    expressions += [re.escape(n) for n in ("notes.md", "manifest.json", "SHA256SUMS")]
    # From schema 4, SHA256SUMS signed (ADR-170).
    signed = manifest["schema"] >= 4
    if signed:
        expressions += [re.escape(n) for n in SIGNED]
    files = select(directory, expressions)
    assets = {p.name: {"sha256": digest(p), "bytes": p.stat().st_size} for p in files
              if p.name not in ("manifest.json", "SHA256SUMS", *SIGNED)}
    require(assets == manifest["assets"], "An asset changed since the release build")
    require((directory / "notes.md").read_text() == notes, "Bundle notes disagree with the changelog")
    require((directory / "SHA256SUMS").read_text() == checksums(directory), "SHA256SUMS does not match")
    if signed:
        check_signatures(directory / "SHA256SUMS",
                         {n: (directory / n).read_text() for n in SIGNED if (directory / n).is_file()})
    for name in companioned(version, manifest["schema"]):
        if manifest["schema"] < 3 and name == portable(version)[2]:
            continue
        require((directory / (name + ".sha256")).read_text().strip() == f"{digest(directory / name)}  {name}",
                f"{name}'s companion checksum does not match")
    return files


def record_of_gate(manifest, commit):
    """Where a bundle's checks passed: its build's own gate, or a stamp's of
    this commit or of an ancestor whose difference is documents alone, the
    build running `AGAIN` itself; and what its build ran, timed."""
    passed = manifest.get("gate")
    require(isinstance(passed, dict) and gate_record(passed) and isinstance(passed.get("stamp"), bool)
            and passed["checks"] == manifest["checks"],
            "Bundle does not say where its checks passed")
    changed = changed_between(passed["commit"], commit)
    require(changed is not None and documents_alone(changed),
            f"Bundle's checks passed on {passed['commit'][:12]}, neither its commit nor one whose"
            " difference with it is documents alone")
    # What its build ran, timed: what a stamp leaves to it or the whole
    # gate, then each package.
    spent_here = manifest.get("durations")
    ran = (AGAIN if passed["stamp"] else passed["checks"]) + [" ".join(c) for _, c in packages(manifest["schema"])]
    if manifest["schema"] >= 3:
        ran += [patching(arch) for arch in arches(manifest["schema"])]
    require(isinstance(spent_here, dict) and list(spent_here) == ran
            and all(isinstance(s, int) and s >= 0 for s in spent_here.values()),
            "Bundle's durations disagree with what its build ran")


def build(tag, destination, commit, version, date, notes):
    require(platform.system() == "Linux" and platform.machine() == "x86_64",
            "Local release packaging requires x86-64 Linux")
    require(not destination.exists() and not destination.is_symlink(),
            "A bundle already exists; move it aside before rebuilding")
    expected = patterns(version)
    # macOS's build needs Apple's SDK, which its user alone may fetch: said
    # now, not after the hour of checks.
    require((macos_sdk() / "env.sh").is_file(),
            "No macOS SDK for its build: run `just macos-sdk` first (Apple's licence is yours to accept)")
    # The key that signs Fedora's packages, proven now too: gpg asks for its
    # passphrase here, and again once they are built unless gpg-agent still
    # holds it.
    # What is left out of the checks, refused now if it may not be.
    left_out = skipped()
    key = rpm_key()
    # And the keys that sign SHA256SUMS: their passphrase asked now, kept
    # for the end (ADR-170).
    keys, secret = signing()
    # The gate once a commit: a stamp release-check left on this commit (a
    # rehearsal's), or on one before it whose difference is documents alone,
    # spares the hour of checks, deny alone running again (`AGAIN`).
    record = stamp(commit, left_out)
    stamped = record is not None
    if stamped:
        print(f"release-build: the checks passed on "
              f"{'this commit' if record['commit'] == commit else record['commit'][:12]}"
              f" from {record['began']} to {record['ended']} (its stamp); {', '.join(AGAIN)} runs again",
              flush=True)
        durations = timed("release-build", [(c, [c]) for c in AGAIN],
                          env={k: v for k, v in os.environ.items() if k not in NARROWING})
    else:
        print("release-build: no stamp counts for this commit, so the whole gate runs", flush=True)
        record = gate()
        durations = dict(record["durations"])
    require(source(tag) == commit, "Source changed during release checks")
    # A failed build never replaces a previous bundle or leaves an uploadable one.
    with tempfile.TemporaryDirectory(prefix=f".{tag}-", dir=destination.parent) as work:
        work = Path(work)
        bundle = work / "bundle"
        bundle.mkdir()
        env = {**os.environ, "SKWIR_RPM_KEY": str(key)}
        for distro, command in PACKAGES:
            output = work / distro
            output.mkdir()
            timed("release-build", [(" ".join(command), command)],
                  env={**env, "SKWIR_PACKAGE_OUT": str(output)}, durations=durations)
            for asset in select(output, expected[distro]):
                shutil.copy2(asset, bundle / asset.name)
        # The patches from earlier releases and update.json, of the
        # tarballs just made (ADR-169), each architecture's apart, its sets
        # from its earlier tarballs (ADR-171); one update.json, a target
        # each.
        update = None
        for arch in ARCHES:
            patches = work / f"patches-{arch}"
            tarball, packed = portable(version, arch)[1:]
            timed("release-build", [(patching(arch), [PATCHES, str(bundle / tarball), str(bundle / packed),
                                                      str(patches)])],
                  env=env, durations=durations)
            said = json.loads((patches / "update.json").read_text())
            if update is None:
                update = said
            else:
                require({k: v for k, v in said.items() if k != "targets"}
                        == {k: v for k, v in update.items() if k != "targets"}
                        and not set(said["targets"]) & set(update["targets"]),
                        f"{arch}'s update.json is another release's")
                update["targets"].update(said["targets"])
            for made in sorted(patches.iterdir()):
                if made.name != "update.json":
                    shutil.copy2(made, bundle / made.name)
        update["targets"] = dict(sorted(update["targets"].items()))
        (bundle / "update.json").write_text(json.dumps(update, indent=2) + "\n")
        require(source(tag) == commit, "Source changed during packaging")
        (bundle / "notes.md").write_text(notes)
        # What the gate that counts left out, which a stamp may not have
        # where this build was asked to (it ran the budgets then).
        left_out = record.get("skipped", [])
        # Schema 5: arm64's portable builds too (ADR-171); 4, SHA256SUMS
        # signed (ADR-170); 3, with the zstd tarball,
        # update.json and its sets (ADR-169); 2, before them; 1, before
        # `gate` and `durations`.
        manifest = {"schema": SCHEMA, "tag": tag, "version": version, "date": date,
                    "commit": commit, "platform": "linux-x86_64",
                    "checks": [c for c in CHECKS if c not in left_out],
                    **({"skipped": left_out} if left_out else {}),
                    # Where they passed, and when: this build's own gate, or
                    # a stamp's (`stamp`), whose commit may be an ancestor.
                    "gate": {**{k: v for k, v in record.items() if k != "schema"}, "stamp": stamped},
                    # What this build ran, in order, in seconds.
                    "durations": durations,
                    "assets": {p.name: {"sha256": digest(p), "bytes": p.stat().st_size}
                               for p in sorted(bundle.iterdir())}}
        (bundle / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        (bundle / "SHA256SUMS").write_text(checksums(bundle))
        for name, text in sign(bundle / "SHA256SUMS", secret, keys).items():
            (bundle / name).write_text(text)
        verify(bundle, tag, commit, version, notes)
        bundle.rename(destination)
    print(f"Verified release bundle: {destination}")
    print("release-build took:")
    say_durations(durations)


def gh(*args, capture=False):
    # origin chooses github.com; an unrelated GH_HOST must not redirect it.
    return run("gh", *args, capture=capture, env={**os.environ, "GH_HOST": "github.com"})


def gh_json(*args):
    return json.loads(gh(*args, capture=True))


def remote_commit(repo, tag):
    obj = gh_json("api", f"repos/{repo}/git/ref/tags/{tag}")["object"]
    for _ in range(8):
        if obj["type"] == "commit":
            return obj["sha"]
        require(obj["type"] == "tag", "Remote tag does not reference a commit")
        obj = gh_json("api", f"repos/{repo}/git/tags/{obj['sha']}")["object"]
    raise ValueError("Too many nested annotated tags")


def remote_release(repo, tag):
    pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
    releases = [r for page in pages for r in page if r["tag_name"] == tag]
    require(len(releases) <= 1, "More than one release uses this tag")
    if not releases:
        return None
    release = releases[0]
    require(release["draft"] and not release.get("immutable", False),
            "Refusing to change a published or immutable release")
    return release


def remote_assets(repo, release):
    pages = gh_json("api", "--paginate", "--slurp",
                    f"repos/{repo}/releases/{release['id']}/assets?per_page=100")
    return [asset for page in pages for asset in page]


def github_repo():
    """The GitHub repository `origin` names (`owner/repo`), by SSH or HTTPS."""
    origin = git("remote", "get-url", "origin")
    match = re.fullmatch(r"(?:git@github\.com:|ssh://git@github\.com/|https://github\.com/)"
                         r"([\w.-]+/[\w.-]+?)(?:\.git)?", origin)
    require(match, "origin must name the intended GitHub repository (SSH or HTTPS)")
    return match[1]


def upload(tag, directory, commit, version, date, notes):
    files = verify(directory, tag, commit, version, notes)
    repo = github_repo()
    gh("auth", "status", "--hostname", "github.com", capture=True)
    require(remote_commit(repo, tag) == commit, "Push the exact release tag first; remote commit disagrees")
    # The bundle's notes.md stays the changelog's section; the page shows what is
    # above its details, with joined lines and absolute links.
    post = "--notes=" + published(release_page(notes, f"{version} ({date})"), repo, tag)
    release = remote_release(repo, tag)
    if release:
        require({a["name"] for a in remote_assets(repo, release)} <= {p.name for p in files},
                "Draft contains unexpected assets; review those on GitHub first")
    else:
        gh("release", "create", tag, "--repo", repo, "--draft", "--verify-tag",
            "--title", f"skwir {version}", post)
    gh("release", "upload", tag, "--repo", repo, "--clobber", *map(str, sorted(files)))
    release = remote_release(repo, tag)
    require(release, "The draft disappeared during upload")
    assets = remote_assets(repo, release)
    expected = {p.name: (p.stat().st_size, "sha256:" + digest(p), "uploaded") for p in files}
    actual = {a["name"]: (a["size"], a.get("digest"), a["state"]) for a in assets}
    require(actual == expected and len(assets) == len(expected),
            "GitHub asset names, sizes or SHA256 digests disagree; leave the draft unpublished and retry")
    require(remote_commit(repo, tag) == commit, "Remote tag changed during upload")
    gh("release", "edit", tag, "--repo", repo, "--draft=true",
        "--title", f"skwir {version}", post)
    print(f"Draft updated: https://github.com/{repo}/releases (review and publish manually)")


def run_url(repo, branch, commit, said):
    """The address of the run a dispatch made: gh says it where GitHub
    answers with it; else the run of the workflow on that branch and
    commit, looked for over a few seconds. None if not found."""
    address = re.compile(rf"https://github\.com/{re.escape(repo)}/actions/runs/[0-9]+")
    found = address.search(said)
    for wait in (0, 2, 4, 8):
        if found:
            break
        time.sleep(wait)
        runs = gh_json("run", "list", "--repo", repo, "--workflow", FULL_WORKFLOW, "--branch", branch,
                       "--commit", commit, "--event", "workflow_dispatch", "--json", "url", "--limit", "1")
        found = address.fullmatch(runs[0].get("url", "")) if runs else None
    return found[0] if found else None


def rehearse(tag, local):
    """release-rehearse: GitHub's full checks asked on HEAD, pushed over
    HTTPS to a branch of its own, then release-check here, which stamps
    HEAD for release-build. Waits for no run on GitHub; `local` asks none."""
    require(clean(), "A rehearsal checks a commit and stamps it: commit or put aside every change first")
    commit = git("rev-parse", "HEAD")
    if tag:
        metadata(tag)
        print(f"release-rehearse: {tag}'s metadata agrees", flush=True)
    said = None
    if not local:
        repo = github_repo()
        gh("auth", "status", "--hostname", "github.com", capture=True)
        branch = f"check/rehearse-{git('rev-parse', '--short', commit)}"
        # Over HTTPS with gh's token, whatever origin's address and the
        # credentials git keeps for it: one branch, never a tag
        # (push.followTags would send the release's).
        run("git", "-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential",
            "push", "--no-follow-tags", f"https://github.com/{repo}.git", f"{commit}:refs/heads/{branch}",
            env={**os.environ, "GH_HOST": "github.com", "GIT_TERMINAL_PROMPT": "0"})
        url = run_url(repo, branch, commit,
                      gh("workflow", "run", FULL_WORKFLOW, "--repo", repo, "--ref", branch, capture=True) or "")
        if url:
            said = (f"GitHub's full checks of {commit[:12]}: {url}\n"
                    f"  follow them: gh run watch {url.rsplit('/', 1)[1]} --repo {repo}\n")
        else:
            said = (f"GitHub's full checks of {commit[:12]} were asked on {branch}, run not found yet:"
                    f" gh run list --repo {repo} --workflow {FULL_WORKFLOW} --branch {branch}\n")
        said += f"  once read, delete their branch: gh api -X DELETE repos/{repo}/git/refs/heads/{branch}"
        print(said, flush=True)
    try:
        gate()
    finally:
        if said:
            print(said)


def show_order():
    """release-check --list: the gate's order, as the newest stamp timed it,
    then what release-build would make of HEAD."""
    records = []
    for path in sorted(STAMPS.glob("*.json")) if STAMPS.is_dir() else ():
        try:
            records.append(json.loads(path.read_text()))
        except (OSError, ValueError):
            continue
    timed_last = max((r for r in records if isinstance(r, dict) and gate_record(r)),
                     key=lambda r: r["ended"], default=None)
    seconds = timed_last["durations"] if timed_last else {}
    if timed_last:
        print(f"The gate, in order, as it ran on {timed_last['commit'][:12]} (ended {timed_last['ended']}):")
    else:
        print("The gate, in order (no stamp times it yet):")
    groups = (("first, needing no build (release-preflight)", FIRST),
              ("the likeliest to fail", LIKELIEST), ("the long and steady", STEADY))
    number = 0
    for title, names in groups:
        print(f"  {title}:")
        for name in names:
            number += 1
            print(f"  {number:>4}. {name:<22}{spent(seconds[name]) if name in seconds else '':>9}".rstrip())
    print(f"  then release-build's packages: {', '.join(' '.join(c) for _, c in PACKAGES)}")
    commit = git("rev-parse", "HEAD")
    record = stamp(commit, skipped())
    if record:
        where = "this commit" if record["commit"] == commit else record["commit"][:12]
        print(f"For HEAD ({commit[:12]}): the stamp of {where} counts;"
              f" release-build would run {', '.join(AGAIN)} alone.")
    else:
        print(f"For HEAD ({commit[:12]}): no stamp counts; release-build would run the whole gate.")


def describe(directory, commit):
    """Where a verified bundle's checks passed, and what its build spent."""
    manifest = json.loads((directory / "manifest.json").read_text())
    if manifest["schema"] == 1:
        print("Its checks passed on this commit, by its build, which kept no record of when nor how long.")
        return
    passed = manifest["gate"]
    where = ("this commit" if passed["commit"] == commit
             else f"{passed['commit'][:12]}, documents alone changed since")
    how = f"its stamp, and its build ran {', '.join(AGAIN)} again" if passed["stamp"] else "its build"
    print(f"Its checks passed on {where}, from {passed['began']} to {passed['ended']}, by {how}.")
    print("Its build took:")
    say_durations(manifest["durations"])


def release_step(args):
    """metadata, build, verify or upload, the release's files read from TREE."""
    version, date, notes = metadata(args.tag)
    if args.command == "metadata":
        print(f"Release metadata agrees: {args.tag} ({date})")
        return
    commit = source(args.tag) if args.command == "build" else tag_commit(args.tag)
    releases = ROOT / "target/releases"
    releases.mkdir(parents=True, exist_ok=True)
    with (releases / ".lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        destination = releases / args.tag
        if args.command == "build":
            build(args.tag, destination, commit, version, date, notes)
        elif args.command == "verify":
            verify(destination, args.tag, commit, version, notes)
            describe(destination, commit)
            print(f"Release bundle verified: {args.tag}")
        else:
            upload(args.tag, destination, commit, version, date, notes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("check", "rehearse", "metadata", "build", "verify", "upload", "keys"))
    parser.add_argument("tag", nargs="?")
    parser.add_argument("--first", action="store_true",
                        help="check: the first group alone, minutes, stamping nothing (release-preflight)")
    parser.add_argument("--list", action="store_true",
                        help="check: the gate's order, and whether a stamp counts for HEAD")
    parser.add_argument("--local", action="store_true", help="rehearse: without GitHub's full checks")
    parser.add_argument("--encrypt-again", action="store_true",
                        help="keys: encrypt the keys there again, as keys are made now")
    parser.add_argument("--change-passphrase", action="store_true",
                        help="keys: encrypt the keys there again, as keys are made now, by a new passphrase")
    args = parser.parse_args()
    if (args.first or args.list) and args.command != "check" or args.local and args.command != "rehearse":
        parser.error("--first and --list go with check, --local with rehearse")
    if (args.encrypt_again or args.change_passphrase) and args.command != "keys":
        parser.error("--encrypt-again and --change-passphrase go with keys")
    if args.encrypt_again and args.change_passphrase:
        parser.error("--change-passphrase encrypts them again too: one or the other")
    if args.list and (args.first or args.tag):
        parser.error("--list takes nothing more")
    try:
        if args.command == "check":
            if args.list:
                show_order()
            else:
                gate(args.tag, first=args.first)
            return
        if args.command == "rehearse":
            rehearse(args.tag, args.local)
            return
        if args.command == "keys":
            require(not args.tag, "keys takes nothing more")
            if args.encrypt_again or args.change_passphrase:
                encrypt_keys_again(change=args.change_passphrase)
            else:
                make_keys()
            return
        require(args.tag, "This command needs a release tag")
        if args.command in ("metadata", "build"):
            # The working tree: before its tag, or the tag checked out.
            release_step(args)
        else:
            with tagged(args.tag):
                release_step(args)
    except (ValueError, KeyError, OSError, ET.ParseError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Release stopped: {error}\n")


if __name__ == "__main__":
    main()
