#!/usr/bin/env python3
"""The patches a release publishes from earlier releases' tarballs, and its
`update.json` (docs/update-patches.md, ADR-169), for installers that keep
skwir's Linux tarball unpacked and update their copy themselves (Mandara's
updater, issue #47).

    tools/release/patches.py NEW.tar.gz NEW.tar.zst OUT

`release-build` runs it (`just update-patches`) once the packages are
made. It takes the newest `FROM` releases published before this one
(never a draft or a pre-release) that carry the tarball, downloads each
tarball into the cache once (`skwir-release/previous`), checked against
its release's `SHA256SUMS`, that file's signatures (ADR-170, from 0.10.0)
and GitHub's digest of it, then has
`skwir-delta` make a set from each, apply it to that tarball's files and
check that it makes this one's, and write `update.json` with them. The
first release, or one whose earlier ones carry no tarball, publishes an
`update.json` that lists none.
"""

import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).parent))
import release  # noqa: E402

# Five: an install that skipped four releases still updates by patch, as
# Mandara's own updates do.
FROM = 5
# The first release whose SHA256SUMS is signed.
FIRST_SIGNED = (0, 10, 0)
# The platforms a tarball is published for (ADR-171): its name says which,
# and its sets are made from that platform's earlier tarballs alone.
TARGETS = ("linux-x86_64", "linux-aarch64")
TARGET = TARGETS[0]


def tarball(version, target=TARGET):
    return f"skwir-{version}-{target}.tar.gz"


def earlier(releases, version, count=FROM, target=TARGET):
    """The newest `count` releases published before `version` that carry
    its tarball for `target`, newest first, by version: (version, tag,
    asset). arm64's first release (0.11.0) has none."""
    found = []
    for item in releases:
        tag = item.get("tag_name", "")
        if item.get("draft") or item.get("prerelease") or not tag.startswith("v"):
            continue
        number = tag[1:]
        try:
            if release.numbers(number) >= release.numbers(version):
                continue
        except ValueError:
            continue
        asset = next((a for a in item.get("assets", []) if a.get("name") == tarball(number, target)), None)
        if asset is not None:
            found.append((number, tag, asset))
    found.sort(key=lambda item: release.numbers(item[0]), reverse=True)
    return found[:count]


def listed(sums, name):
    """The SHA-256 a `SHA256SUMS` gives `name`, or None."""
    for line in sums.splitlines():
        digest, _, file = line.partition("  ")
        if file == name and len(digest) == 64:
            return digest
    return None


def cache():
    base = os.environ.get("XDG_CACHE_HOME") or str(Path.home() / ".cache")
    return Path(base) / "skwir-release/previous"


def signed(number):
    """Whether release `number` signs its `SHA256SUMS` (ADR-170): every one
    from 0.10.0, so one without its signatures is refused, not taken for an
    earlier one."""
    return tuple(int(part) for part in number.split(".")) >= FIRST_SIGNED


def fetch(repo, number, tag, asset, folder):
    """The earlier release's tarball, downloaded once, checked against its
    `SHA256SUMS`, signed by the release's keys (`signed`), and GitHub's
    digest, which must agree."""
    path = folder / asset["name"]
    expected = asset.get("digest", "")
    release.require(expected.startswith("sha256:"), f"GitHub gives no SHA-256 of {asset["name"]}")
    expected = expected.removeprefix("sha256:")
    if path.is_file() and release.digest(path) == expected:
        return path
    work = folder / f".{number}"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    release.gh("release", "download", tag, "--repo", repo, "--dir", str(work),
               "--pattern", asset["name"], "--pattern", "SHA256SUMS",
               *(arg for name in (release.SIGNED if signed(number) else []) for arg in ("--pattern", name)))
    if signed(number):
        release.check_signatures(work / "SHA256SUMS", {name: (work / name).read_text() for name in release.SIGNED
                                                       if (work / name).is_file()})
    sums = (work / "SHA256SUMS").read_text()
    release.require(listed(sums, asset["name"]) == expected,
                    f"{tag}'s SHA256SUMS and GitHub disagree on {asset["name"]}")
    release.require(release.digest(work / asset["name"]) == expected,
                    f"{asset["name"]} downloaded is not the one {tag} lists")
    (work / asset["name"]).replace(path)
    shutil.rmtree(work)
    return path


def main():
    if len(sys.argv) != 4:
        sys.exit(f"usage: {sys.argv[0]} NEW.tar.gz NEW.tar.zst OUT")
    new, packed, out = (Path(a).resolve() for a in sys.argv[1:])
    prefix = "skwir-"
    target = next((t for t in TARGETS if new.name.endswith(f"-{t}.tar.gz")), None)
    release.require(new.name.startswith(prefix) and target is not None, f"{new.name}: not a tarball")
    version = new.name[len(prefix):-len(f"-{target}.tar.gz")]
    repo = release.github_repo()
    pages = release.gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
    previous = earlier([item for page in pages for item in page], version, target=target)
    folder = cache()
    folder.mkdir(parents=True, exist_ok=True)
    paths = [fetch(repo, number, tag, asset, folder) for number, tag, asset in previous]
    print(f"update-patches: from {', '.join(n for n, *_ in previous) or 'no earlier release'}", flush=True)
    release.run("cargo", "build", "--locked", "--release", "-p", "skwir-delta")
    program = release.ROOT / "target/release/skwir-delta"
    out.mkdir(parents=True, exist_ok=True)
    arguments = [str(program), "release", "--new", str(new), "--archive", str(new), "--archive", str(packed),
                 "--out", str(out)]
    for path in paths:
        arguments += ["--previous", str(path)]
    subprocess.run(arguments, check=True)


if __name__ == "__main__":
    try:
        main()
    except (subprocess.CalledProcessError, ValueError) as error:
        sys.exit(f"update-patches: {error}")
