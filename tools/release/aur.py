#!/usr/bin/env python3
"""Prepare and publish a verified Linux release's AUR packages: skwir,
built from the release's source; skwir-bin, the Arch packages that one
built for the release; and skwir-git, built from main, published again
with each release. What they are made of is the tag's (its templates, the
files beside them, its metadata), whatever HEAD and the working tree hold:
they run from main once it has moved on past the release."""

import argparse
import fcntl
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile

# Importing the shared release checks must not dirty the source tree.
sys.dont_write_bytecode = True
import release

FILES = ("PKGBUILD", ".SRCINFO")
# What a PKGBUILD names beside it, which makepkg reads from its folder and
# the AUR serves with it: a package's install script (skwir-minimal's,
# ADR-041 amended 2026-12-07) or changelog.
BESIDE = re.compile(r"^\s*(?:install|changelog)=([\w.+-]+)\s*$", re.M)
# One AUR package base each, in its own checkout.
TEMPLATES = ("tools/package/aur/PKGBUILD", "tools/package/aur/skwir-bin/PKGBUILD",
             "tools/package/aur/skwir-git/PKGBUILD")


def run(directory, *args):
    return subprocess.run(args, cwd=directory, check=True, text=True,
                          stdout=subprocess.PIPE).stdout.strip()


def git(directory, *args):
    return run(directory, "git", *args)


def head(directory):
    result = subprocess.run(["git", "rev-parse", "--verify", "HEAD"],
                            cwd=directory, capture_output=True, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def checkout(directory, remote):
    release.require(directory.is_dir() and not directory.is_symlink(),
                    "No AUR checkout; run aur-prepare first")
    # Git names its top folder resolved: target/ may be reached through a link.
    top = subprocess.run(["git", "rev-parse", "--show-toplevel"], cwd=directory, capture_output=True, text=True)
    release.require(top.returncode == 0 and Path(top.stdout.strip()).resolve() == directory.resolve(),
                    "Expected a separate AUR checkout")
    release.require(git(directory, "remote", "get-url", "origin") == remote
                    and git(directory, "remote", "get-url", "--push", "origin") == remote,
                    "AUR checkout origin disagrees with the package")
    release.require(git(directory, "symbolic-ref", "--short", "HEAD") == "master",
                    "AUR checkout must be on master")


def sync(directory, remote):
    """The package base's checkout, clean and at the AUR's master."""
    if not directory.exists():
        run(directory.parent, "git", "-c", "init.defaultBranch=master",
            "clone", "--", remote, str(directory))
    checkout(directory, remote)
    release.require(not git(directory, "status", "--porcelain", "--untracked-files=all"),
                    f"AUR checkout has changes ({directory.name}); publish or resolve them before preparing again")
    git(directory, "fetch", "origin")
    refs = git(directory, "for-each-ref", "--format=%(refname)", "refs/remotes/origin/master")
    if refs:
        git(directory, "merge", "--ff-only", "origin/master")
        release.require(head(directory) == git(directory, "rev-parse", "origin/master"),
                        "AUR checkout has unpublished commits; resolve them first")
    else:
        release.require(head(directory) is None, "Expected an empty new AUR repository")


def download(work, url):
    archive = work / "source"
    run(work, "curl", "--fail", "--location", "--silent", "--show-error",
        "--proto", "=https", "--proto-redir", "=https", "--output", str(archive), url)
    checksum = release.digest(archive)
    archive.unlink()
    return checksum


def beside(template, folder):
    """The files a template names beside it, as written there: {name: text}."""
    named = {}
    for name in BESIDE.findall(template):
        path = folder / name
        release.require(path.is_file() and not path.is_symlink(),
                        f"{name}, which the PKGBUILD names, is not beside it")
        named[name] = path.read_text()
    return named


def fill(template, files, tag, commit, version, bundle, work):
    """The PKGBUILD and .SRCINFO a template makes for this release: its
    sources' checksums, the release's own (its source's, or each asset's
    the base unpacks, skwir-bin's packages); for a package built from
    main, the version the release's commit gives it. `files`, those it
    names beside it, are where makepkg looks for them."""
    with tempfile.TemporaryDirectory(prefix=".prepare-", dir=work) as work:
        work = Path(work)
        (work / "PKGBUILD").write_text(template)
        for name, text in files.items():
            (work / name).write_text(text)
        info = run(work, "makepkg", "--printsrcinfo")
        sources = re.findall(r"^\s+source = (.+)$", info, re.M)
        release.require(sources, "Expected a release source")
        sums = re.search(r"^sha256sums=\(([^\n]*)\)$", template, re.M)
        release.require(sums, "Expected a one-line sha256sums array")
        given = shlex.split(sums[1])
        release.require(len(given) == len(sources), "Expected one checksum per release source")
        checksums, repos, main = [], set(), False
        for url, said in zip((s.split("::", 1)[-1] for s in sources), given):
            archive = re.fullmatch(r"https://github\.com/([\w.-]+/[\w.-]+)/archive/"
                                   + re.escape(tag) + r"\.tar\.gz", url)
            asset = re.fullmatch(r"https://github\.com/([\w.-]+/[\w.-]+)/releases/download/"
                                 + re.escape(tag) + r"/([\w.+-]+)", url)
            git = re.fullmatch(r"git\+https://github\.com/([\w.-]+/[\w.-]+)\.git", url)
            release.require(archive or asset or git,
                            "PKGBUILD source must name this GitHub release tag, one of its assets or main")
            repos.add((archive or asset or git)[1])
            if git:
                release.require(said == "SKIP", "A Git source's checksum is SKIP")
                main = True
                checksums.append("SKIP")
                continue
            if archive:
                checksum = download(work, url)
            else:
                # The asset GitHub serves is the one the bundle holds.
                release.require((bundle / asset[2]).is_file(), f"{asset[2]} is not a release asset")
                checksum = release.digest(bundle / asset[2])
                release.require(download(work, url) == checksum,
                                f"GitHub's {asset[2]} is not the release bundle's; publish the release first")
            release.require(said in ("SKIP", checksum), "Release source checksum disagrees with PKGBUILD")
            checksums.append(checksum)
        for repo in repos:
            release.require(release.remote_commit(repo, tag) == commit,
                            "Push the exact release tag first; remote commit disagrees")
        if main:
            release.require(len(sources) == 1, "A package built from main has one source")
            describe = f"{version}.r0.g{commit[:7]}"
            pkgbuild = re.sub(r"^pkgver=.*$", f"pkgver={describe}", template, count=1, flags=re.M)
            pkgbuild = re.sub(r"^pkgrel=.*$", "pkgrel=1", pkgbuild, count=1, flags=re.M)
        else:
            filled = " ".join(f"'{c}'" for c in checksums)
            pkgbuild = template[:sums.start()] + f"sha256sums=({filled})" + template[sums.end():]
        (work / "PKGBUILD").write_text(pkgbuild)
        info = run(work, "makepkg", "--printsrcinfo") + "\n"
        sources = re.findall(r"^\s+source(?:_\w+)? = (.+)$", info, re.M)
        checksums = re.findall(r"^\s+sha256sums(?:_\w+)? = (.+)$", info, re.M)
        release.require(len(sources) == len(checksums), "Expected one checksum per source")
        # Only a Git source, whose commit names its contents, goes unsummed.
        release.require(all(s != "SKIP" or "git+" in u for u, s in zip(sources, checksums)),
                        "AUR source checksums must not be SKIP")
        named = re.findall(r"^\s+(?:install|changelog) = (.+)$", info, re.M)
        release.require(sorted(set(named)) == sorted(files),
                        "The files the PKGBUILD names beside it disagree with makepkg's")
        return pkgbuild, info


def bases():
    """Each template, the files it names beside it and the AUR package base
    it is published as, the tag's (`release.tagged`)."""
    for path in TEMPLATES:
        path = release.TREE / path
        template = path.read_text()
        base = re.search(r"^pkg(?:base|name)=([a-z0-9][a-z0-9+_.-]*)$", template, re.M)
        release.require(base, f"Expected a literal pkgbase in {path.relative_to(release.TREE)}")
        yield template, beside(template, path.parent), base[1]


def remote(base):
    return f"ssh://aur@aur.archlinux.org/{base}.git"


def prepare(tag, commit, version, bundle, work):
    # Every package is made before any checkout is written: one that fails
    # leaves none half prepared.
    made = []
    for template, files, base in bases():
        sync(work / base, remote(base))
        made.append((work / base, files, *fill(template, files, tag, commit, version, bundle, work)))
    release.require(release.tag_commit(tag) == commit, f"{tag} moved during preparation")
    for directory, files, pkgbuild, info in made:
        (directory / "PKGBUILD").write_text(pkgbuild)
        (directory / ".SRCINFO").write_text(info)
        for name, text in files.items():
            (directory / name).write_text(text)
        # A file named beside an earlier release's PKGBUILD and no longer
        # leaves with it (an install script of a package no longer made).
        removed = [name for name in git(directory, "ls-files", "-z").split("\0")
                   if name.endswith((".install", ".changelog")) and name not in files]
        if removed:
            git(directory, "rm", "-q", "--", *removed)
        published = [*FILES, *files]
        git(directory, "add", "--", *published)
        state(directory).write_text(json.dumps(
            {"tag": tag, "source": commit, "base": head(directory), "commit": None,
             "files": {n: release.digest(directory / n) for n in published}, "removed": removed},
            indent=2) + "\n")
        print(f"Prepared AUR files: {directory}")
        print(f"Review: git -C {shlex.quote(str(directory))} diff --cached")
    print(f"Then: just aur-publish {tag}")


def state(directory):
    return directory.with_name(f"{directory.name}.json")


def publish(tag, commit, work):
    directories = [work / base for _, _, base in bases()]
    for directory in directories:
        checkout(directory, remote(directory.name))
        release.require(state(directory).is_file(), f"{directory.name} is not prepared; run aur-prepare")
        prepared = json.loads(state(directory).read_text())
        release.require(prepared["tag"] == tag and prepared["source"] == commit,
                        "Preparation belongs to another release; run aur-prepare")
        files, removed = prepared["files"], prepared.get("removed", [])
        release.require(set(FILES) <= set(files) and all(
                            (directory / n).is_file() and not (directory / n).is_symlink()
                            and release.digest(directory / n) == digest for n, digest in files.items())
                        and not any((directory / n).exists() for n in removed),
                        "Prepared AUR files changed; review and prepare again")
        changes = set()
        for args in (("diff", "--name-only", "-z"), ("diff", "--cached", "--name-only", "-z"),
                     ("ls-files", "--others", "--exclude-standard", "-z")):
            changes.update(filter(None, git(directory, *args).split("\0")))
        release.require(changes <= {*files, *removed}, "AUR checkout contains unrelated changes")
        release.require(head(directory) == (prepared["commit"] or prepared["base"]),
                        "AUR checkout history changed since preparation")
    for directory in directories:
        prepared = json.loads(state(directory).read_text())
        files, removed = list(prepared["files"]), prepared.get("removed", [])
        git(directory, "add", "--", *files)
        if git(directory, "diff", "--cached", "--name-only"):
            git(directory, "commit", "-m", f"Update {directory.name} to {tag}", "--", *files, *removed)
            prepared["commit"] = head(directory)
            state(directory).write_text(json.dumps(prepared, indent=2) + "\n")
        release.require(head(directory), "No AUR commit to publish")
    for directory in directories:
        # A normal push rejects concurrent remote changes. Keep the local commit
        # and preparation record so a failed network/authentication attempt retries.
        git(directory, "push", "origin", "HEAD:refs/heads/master")
        print(f"Published AUR package: https://aur.archlinux.org/pkgbase/{directory.name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("prepare", "publish"))
    parser.add_argument("tag")
    args = parser.parse_args()
    try:
        with release.tagged(args.tag) as commit:
            version, _, notes = release.metadata(args.tag)
            bundle = release.ROOT / "target/releases" / args.tag
            # The bundle is the tag's commit's, built from it clean.
            release.verify(bundle, args.tag, commit, version, notes)
            work = release.ROOT / "target/aur-publish"
            work.mkdir(parents=True, exist_ok=True)
            with (work / ".lock").open("w") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                if args.command == "prepare":
                    prepare(args.tag, commit, version, bundle, work)
                else:
                    publish(args.tag, commit, work)
    except (ValueError, KeyError, OSError, release.ET.ParseError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"AUR publication stopped: {error}\n")


if __name__ == "__main__":
    main()
