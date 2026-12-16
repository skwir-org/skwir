#!/usr/bin/env python3
"""The workspace's crates a change reaches, for checks of what it touched.

    tools/build/changed.py [BASE] [--all-members]

Prints, one per line, the packages whose files changed since `BASE` (a
commit, `HEAD` by default: what the working tree changed, files not yet
added included), and every member that depends on one, directly or not:
what a change can break, and nothing else. `just test-changed` and
`just lint-changed` build and check those alone, where `just test` builds
every test binary first (a test filter of nextest's, `rdeps()`, chooses
what runs, not what is built, and the build is most of the time).

A change outside every crate that every build reads (`Cargo.toml`,
`Cargo.lock`, the toolchain, `.cargo`, `.config`, `clippy.toml`, the
flake) reaches every member; one only documents and scripts read
(`docs/`, a `.md`) reaches none. Members outside `default-members` (the
native workers) are left out unless `--all-members`, as `just test`
leaves them. A change to core reaches nearly everything: this narrows
the work for a change in a plugin, the UI or a worker.

Prints nothing when nothing is reached; the recipes then say so and run
nothing.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# What every build reads, at the root: a change there reaches everything.
EVERY_BUILD = {
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "clippy.toml",
    "rustfmt.toml",
    "flake.nix",
    "flake.lock",
}
EVERY_BUILD_DIRS = (".cargo/", ".config/", "vendor/")


def changed_files(base):
    """The paths changed since `base`, the working tree's and new files'."""
    git = ["git", "-C", str(ROOT)]
    tracked = subprocess.run(
        git + ["diff", "--name-only", base, "--"],
        check=True, capture_output=True, text=True,
    ).stdout.split("\n")
    new = subprocess.run(
        git + ["ls-files", "--others", "--exclude-standard"],
        check=True, capture_output=True, text=True,
    ).stdout.split("\n")
    return sorted({p for p in tracked + new if p})


def metadata():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def reached(files, meta, all_members):
    members = {p["id"]: p for p in meta["packages"] if p["id"] in meta["workspace_members"]}
    default = set(meta.get("workspace_default_members") or meta["workspace_members"])
    # Each member's folder, the deepest first: a file belongs to the
    # member whose folder holds it nearest.
    folders = sorted(
        ((Path(p["manifest_path"]).parent.relative_to(ROOT).as_posix() + "/", pid)
         for pid, p in members.items()),
        key=lambda f: -len(f[0]),
    )
    names = {p["name"]: pid for pid, p in members.items()}
    # Who depends on whom, among members: path dependencies by name.
    dependents = {pid: set() for pid in members}
    for pid, p in members.items():
        for dep in p["dependencies"]:
            if dep.get("path") and dep["name"] in names:
                dependents[names[dep["name"]]].add(pid)

    touched = set()
    for f in files:
        if f in EVERY_BUILD or f.startswith(EVERY_BUILD_DIRS):
            touched = set(members)
            break
        for folder, pid in folders:
            if f.startswith(folder):
                touched.add(pid)
                break

    seen = set(touched)
    todo = list(touched)
    while todo:
        for d in dependents[todo.pop()]:
            if d not in seen:
                seen.add(d)
                todo.append(d)
    keep = seen if all_members else seen & default
    return sorted(members[pid]["name"] for pid in keep)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("base", nargs="?", default="HEAD")
    ap.add_argument("--all-members", action="store_true")
    args = ap.parse_args()
    for name in reached(changed_files(args.base), metadata(), args.all_members):
        print(name)


if __name__ == "__main__":
    sys.exit(main())
