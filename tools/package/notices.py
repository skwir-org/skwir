#!/usr/bin/env python3
"""The third-party notices each package ships: every crate its programs
link, under the licence it is used under, with that licence's text as the
crate carries it (its copyright lines included), then the notices and
licences a crate carries of code it took from elsewhere (`borrowed`:
merman's of Mermaid and dagre, crossbeam's of Go). The MIT, BSD, ISC and
Zlib licences ask for their notices in a program's distribution. A crate
carrying several texts of one licence has its own named in about.toml
(`clarify`): cargo-about would take one in the order the filesystem lists
them.

    tools/package/notices.py            # into tools/package/notices/<package>/THIRD-PARTY-NOTICES
    tools/package/notices.py --check    # fail if those are not what the crates say now

They are made here and kept with the source (ADR-063), which the packages
copy: they depend only on Cargo.lock and the programs each package ships,
and cargo-about reads every platform's crates, which a package build that
fetched only its own has not. A dependency added or updated, or a program
shipped in another package, makes them again (`just notices`);
`just notices-check`, in release-check, refuses stale ones.

Needs cargo-about (in the dev shell; `cargo install --locked --features
cli cargo-about` elsewhere: its program is behind `cli` since 0.9). It
fetches every platform's crates, then reads them offline: online, cargo-about
would look for a licence a crate leaves out on the network, and the notices
would depend on what it found that day. Which programs a package ships is
tools/package/packages, one list for Debian's, Fedora's and Arch's
packages alike (ADR-041, amended 2026-11-28): each package's notices name
what its programs link, and the AppImage's and the tarball's, which hold
them all, carry every one. Nix's package carries those of each package it
builds a program of. Windows' package holds the programs
tools/package/windows/programs lists, built for Windows, whose crates
differ (windows/skwir, ADR-074); macOS's those of
tools/package/macos/programs, built for Apple silicon (macos/skwir,
ADR-075).

skwird, skwir's index of names (ADR-050), is another project's program,
which Windows' and macOS's packages and Linux's tarball carry: its
notices are its release's own, in each archive tools/package/skwird.lock
pins, which tools/package/skwird.py carries beside it as they are
(amended 2026-11-27). None is made here.
"""

import difflib
import functools
import json
import pathlib
import re
import subprocess
import sys
import textwrap

import packages

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONFIG = ROOT / "tools/package/about.toml"
OUT = ROOT / "tools/package/notices"
NAME = "THIRD-PARTY-NOTICES"
# What Windows' and macOS's packages are built for (tools/package/windows.sh,
# tools/package/macos.sh).
WINDOWS = "x86_64-pc-windows-gnu"
MACOS = "aarch64-apple-darwin"


def lines(name):
    text = (ROOT / "tools/package" / name).read_text()
    return [l.strip() for l in text.splitlines() if l.strip() and not l.startswith("#")]


def files():
    """Each notices file, under OUT, and the package, programs and target
    it is for (`None`: about.toml's, Linux's): each Linux package that
    holds programs, then Windows' and macOS's packages, under windows/ and
    macos/."""
    held = packages.packages()
    if set(lines("programs")) != {p for programs in held.values() for p in programs}:
        sys.exit("tools/package/packages and tools/package/programs name other programs")
    out = {pathlib.Path(name) / NAME: (name, programs, None) for name, programs in held.items()}
    out[pathlib.Path("windows/skwir") / NAME] = (
        "skwir for Windows", lines("windows/programs"), WINDOWS)
    out[pathlib.Path("macos/skwir") / NAME] = (
        "skwir for macOS", lines("macos/programs"), MACOS)
    return out


def manifest(program):
    """The crate a program is built from: `skwir` is crates/skwir, a
    helper `skwir-x-worker` crates/x-worker."""
    folder = "skwir" if program == "skwir" else program.removeprefix("skwir-")
    path = ROOT / "crates" / folder / "Cargo.toml"
    if not path.exists():
        sys.exit(f"no crate for {program}: {path}")
    return path


@functools.cache
def licences(program, target=None):
    """cargo-about's reading of what `program` links, built for `target`
    (about.toml's where `None`): (id, name, text) -> the crates that use
    it, as `name version`."""
    run = subprocess.run(
        [
            "cargo", "about", "generate", "--offline", "--fail",
            "--format", "json", "-c", str(CONFIG), "-m", str(manifest(program)),
            *(["--target", target] if target else []),
        ],
        cwd=ROOT, capture_output=True, text=True,
    )
    if run.returncode != 0:
        sys.exit(f"cargo about for {program}:\n{run.stderr}")
    found = {}
    for licence in json.loads(run.stdout)["licenses"]:
        # A crate's licence file may end its lines as Windows does. Two
        # versions of a crate whose files differ only in spacing are one
        # licence to cargo-about, which then gives either file's text, by
        # no order of its own (miniz_oxide 0.8.9 and 0.9.1): spaces at a
        # line's end and blank lines beyond one are left out, so the text
        # kept is the same whichever it gave.
        text = licence["text"].replace("\r\n", "\n").replace("\r", "\n")
        text = re.sub(r"\n{3,}", "\n\n", re.sub(r"[ \t]+\n", "\n", text)).strip()
        key = (licence["id"], licence["name"], text)
        crates = {f'{u["crate"]["name"]} {u["crate"]["version"]}' for u in licence["used_by"]}
        found.setdefault(key, set()).update(crates)
    return found


# What skwir's program carries that is no crate: the code themes compiled
# into skwir-platform (crates/platform/assets/code-themes, ADR-071), each
# under the licence beside it, and the palettes whose colors it wears.
CARRIED = ROOT / "crates/platform/assets/code-themes"
CARRIED_THEMES = [
    ("Rosé Pine's code themes (rose-pine.tmTheme, rose-pine-dawn.tmTheme)",
     "MIT License (MIT)", "rose-pine.LICENSE"),
    ("Tokyo Night's code themes (tokyonight_night.tmTheme, tokyonight_day.tmTheme), "
     "by Folke Lemaitre, changed by Skwir as each file's first comment says",
     "Apache License 2.0 (Apache-2.0)", "tokyonight.LICENSE"),
    ("Everforest's code themes (everforest-dark.tmTheme, everforest-light.tmTheme), "
     "from everforest-textmate",
     "MIT License (MIT)", "everforest-textmate.LICENSE"),
]
PALETTES = (
    "Skwir's palettes wear the colors of Solarized (Ethan Schoonover, MIT), "
    "Nord (Sven Greb, MIT), Gruvbox (Pavel Pertsev, MIT), Catppuccin (MIT), "
    "Dracula (Dracula Theme, MIT), Rosé Pine (MIT), Tokyo Night (Enkia, MIT; "
    "Folke Lemaitre's tokyonight.nvim, Apache-2.0) and Everforest "
    "(Sainnhe Park, MIT), as their makers publish them."
)


def carried():
    """The notices of what the skwir program carries that is no crate."""
    rule = "-" * 72
    out = [rule, "Carried in skwir, not crates", "",
           *textwrap.wrap(PALETTES, 72, break_on_hyphens=False), ""]
    for what, name, licence in CARRIED_THEMES:
        out += [rule, name, "",
                *textwrap.wrap("Used by: " + what, 72, break_on_hyphens=False), "",
                (CARRIED / licence).read_text().rstrip("\n"), ""]
    return out


@functools.cache
def folders():
    """Where each crate of Cargo.lock is, by `name version`."""
    run = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--offline"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    )
    return {f'{p["name"]} {p["version"]}': pathlib.Path(p["manifest_path"]).parent
            for p in json.loads(run.stdout)["packages"]}


# What a crate carries for code it took from elsewhere, beside its own
# licence, which cargo-about reads alone: files of these names at its top,
# and every file in folders of these names. A file of a `LICENSES` folder
# named as REUSE names one (`MIT.txt`) is the crate's own licence, left
# out; a crate's own texts kept elsewhere (granit-parser's `.licenses`)
# are about.toml's to name (`clarify`).
BORROWED_FILES = ("THIRD_PARTY", "THIRD-PARTY", "THIRDPARTY", "LICENSE-THIRD-PARTY", "NOTICE")
BORROWED_FOLDERS = ("THIRD_PARTY_LICENSES", "LICENSE-THIRD-PARTY", "LICENSES")
REUSE_OWN = {"MIT.txt", "Apache-2.0.txt", "MIT", "Apache-2.0"}


def borrowed_files(folder):
    """The files `folder`, a crate's, carries for others' code: sorted,
    relative to it."""
    found = []
    for entry in folder.iterdir():
        if entry.is_file() and entry.name.upper().startswith(BORROWED_FILES):
            found.append(entry)
        elif entry.is_dir() and entry.name in BORROWED_FOLDERS:
            found += [f for f in entry.rglob("*") if f.is_file()
                      and not (entry.name == "LICENSES" and f.name in REUSE_OWN)]
    return sorted(f.relative_to(folder) for f in found)


def borrowed(crates):
    """The notices `crates` carry for code they took from elsewhere
    (merman's of Mermaid, dagre and Cytoscape, crossbeam's of Go,
    subsetter's of ttf-parser): `crates` maps `name version` to the
    licence texts printed for it already, which are not repeated. Each
    text once, with every crate and file that carries it."""
    texts = {}
    for crate in sorted(crates):
        folder = folders().get(crate)
        if folder is None:
            continue
        for path in borrowed_files(folder):
            raw = (folder / path).read_bytes().decode("utf-8", errors="replace")
            text = raw.replace("\r\n", "\n").replace("\r", "\n").strip()
            if text and text not in crates[crate]:
                texts.setdefault(text, []).append(f"{crate}: {path.as_posix()}")
    if not texts:
        return []
    rule = "-" * 72
    out = [rule, "What the crates carry of code taken from elsewhere", "",
           *textwrap.wrap("Beside its own licence above, a crate may carry the notices "
                          "and licences of code it took from elsewhere (translated, "
                          "copied, generated): each follows, once, after the crates and "
                          "files that carry it.", 72, break_on_hyphens=False), ""]
    for text, where in sorted(texts.items(), key=lambda kv: kv[1]):
        out += [rule, *where, "", text, ""]
    return out


def katex_fonts():
    """KaTeX's fonts, which ratex-katex-fonts carries into the math helper
    (ADR-129): under the SIL Open Font License, not the crate's own MIT, as
    the notice beside them says; both are the crate's version's."""
    crate, folder = next((c, f) for c, f in folders().items()
                         if c.split()[0] == "ratex-katex-fonts")
    fonts = folder / "fonts"
    rule = "-" * 72
    return [rule, "SIL Open Font License 1.1 (OFL-1.1)", "",
            *textwrap.wrap(f"Used by: KaTeX's fonts (KaTeX_*.ttf), carried by "
                           f"{crate}", 72, break_on_hyphens=False), "",
            (fonts / "FONT_NOTICE.txt").read_text().rstrip("\n"), "",
            (fonts / "OFL.txt").read_text().rstrip("\n"), ""]


@functools.cache
def own():
    """The names of skwir's own crates: its workspace's members, told by
    what they are, never by how a name starts (skwird's client and
    protocol, copied in vendor/, start as skwir's do and are another
    project's, under their own licence)."""
    run = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--no-deps"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    )
    return {package["name"] for package in json.loads(run.stdout)["packages"]}


def notices(package, programs, target):
    merged = {}
    for program in programs:
        for key, crates in licences(program, target).items():
            merged.setdefault(key, set()).update(crates)
    ours = {c for crates in merged.values() for c in crates if c.split()[0] in own()}
    out = [
        f"Third-party software in {package}",
        "",
        *textwrap.wrap(
            f"The programs of this package ({', '.join(programs)}) are built from "
            "skwir's own code, under the package's licence, and the crates below, "
            "each under the licence it is listed with, whose text follows.",
            72,
            break_on_hyphens=False,
        ),
        "",
    ]
    rule = "-" * 72
    linked = {}
    for (ident, name, text), crates in sorted(merged.items(), key=lambda kv: (kv[0][0], sorted(kv[1]))):
        used = sorted(crates - ours)
        if not used:
            continue
        for crate in used:
            linked.setdefault(crate, set()).add(text)
        out += [rule, f"{name} ({ident})", "", "Used by: " + ", ".join(used), "", text, ""]
    out += borrowed(linked)
    if "skwir" in programs:
        out += carried()
    if "skwir-math-worker" in programs:
        out += katex_fonts()
    return "\n".join(out) + "\n"


def main():
    check = sys.argv[1:] == ["--check"]
    if sys.argv[1:] and not check:
        sys.exit(f"usage: {sys.argv[0]} [--check]")
    # Every platform's crates, which cargo-about's graph names, read offline
    # below; nothing is downloaded once they are there.
    subprocess.run(["cargo", "fetch", "--locked", "--quiet"], cwd=ROOT, check=True)
    wanted = files()
    made = {path: notices(*wanted[path]) for path in wanted}
    kept = {p.relative_to(OUT) for p in OUT.rglob(NAME)}
    if check:
        stale = [p for p, text in made.items()
                 if p not in kept or (OUT / p).read_bytes() != text.encode()]
        if stale or kept - made.keys():
            # What differs, a few lines of each: where the crates were read
            # elsewhere (a CI runner), the only word of why.
            for p in sorted(stale):
                before = (OUT / p).read_text().splitlines() if p in kept else []
                diff = list(difflib.unified_diff(before, made[p].splitlines(),
                                                 f"kept/{p}", f"now/{p}", lineterm="", n=1))
                print("\n".join(diff[:60]), file=sys.stderr)
            listed = ", ".join(str(p) for p in sorted([*stale, *(kept - made.keys())]))
            sys.exit(f"The notices in {OUT.relative_to(ROOT)} are not the crates' now "
                     f"({listed}): run `just notices`")
        print(f"{OUT.relative_to(ROOT)}: {len(made)} notices, current")
        return
    for path, text in made.items():
        (OUT / path).parent.mkdir(parents=True, exist_ok=True)
        (OUT / path).write_bytes(text.encode())
        print(f"{(OUT / path).relative_to(ROOT)}: {len(wanted[path][1])} programs")
    # A package no longer made.
    for path in kept - made.keys():
        (OUT / path).unlink()
        if not any((OUT / path).parent.iterdir()):
            (OUT / path).parent.rmdir()
        print(f"{(OUT / path).relative_to(ROOT)}: removed")


if __name__ == "__main__":
    main()
