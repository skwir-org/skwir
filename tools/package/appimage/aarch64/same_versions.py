#!/usr/bin/env python3
"""Hold what the arm64 build root's two architectures share at versions both
have (ADR-171).

Run in the root after `apt-get update`. A library installed for x86-64 and
for arm64 must be of one version (Debian's multiarch), but each comes from
an archive of its own: archive.ubuntu.com and ports.ubuntu.com, the second
hours behind for a security update. Meanwhile apt refuses to install
arm64's ("held broken packages"). Where the newest version differs, both are
pinned to the newest one both archives have, older than what is installed
for x86-64 or not; in step again, no pin is written.
"""
import functools
import subprocess
from pathlib import Path

PINS = Path("/etc/apt/preferences.d/skwir-same-versions")
ARCHITECTURES = ("amd64", "arm64")


def versions(index):
    """What a Packages index offers: each package's name and version."""
    name = None
    for line in index.splitlines():
        if line.startswith("Package: "):
            name = line.removeprefix("Package: ").strip()
        elif line.startswith("Version: ") and name:
            yield name, line.removeprefix("Version: ").strip()


def newer(a, b):
    """dpkg's order of two versions, as `cmp` says it."""
    if a == b:
        return 0
    done = subprocess.run(["dpkg", "--compare-versions", a, "gt", b], check=False)
    return 1 if done.returncode == 0 else -1


def held(offered, order=newer):
    """The packages whose newest version differs, with the newest version
    both architectures have; `offered` is each architecture's versions by
    name. One that has no version in common is left to apt."""
    first, second = (offered[arch] for arch in ARCHITECTURES)
    pins = {}
    for name in sorted(first.keys() & second.keys()):
        if first[name] == second[name]:
            continue
        newest = functools.partial(max, key=functools.cmp_to_key(order))
        both = first[name] & second[name]
        if both and newest(first[name]) != newest(second[name]):
            pins[name] = newest(both)
    return pins


def preferences(pins):
    """apt's preferences for `held`'s pins: above 1000, so that what is
    installed newer goes back to it."""
    return "\n".join(
        f"Package: {' '.join(f'{name}:{arch}' for arch in ARCHITECTURES)}\n"
        f"Pin: version {version}\nPin-Priority: 1001\n"
        for name, version in pins.items()
    )


def main():
    offered = {arch: {} for arch in ARCHITECTURES}
    listed = subprocess.run(
        ["apt-get", "indextargets", "--format", "$(SUITE) $(ARCHITECTURE) $(FILENAME)", "Created-By: Packages"],
        check=True, capture_output=True, text=True).stdout
    for line in listed.splitlines():
        suite, arch, path = line.split(" ", 2)
        # Nothing is taken from the backports unless asked by name.
        if arch not in offered or suite.endswith("-backports"):
            continue
        # As apt keeps it, compressed or not.
        index = subprocess.run(["/usr/lib/apt/apt-helper", "cat-file", path],
                               check=True, capture_output=True, text=True).stdout
        for name, version in versions(index):
            offered[arch].setdefault(name, set()).add(version)
    pins = held(offered)
    if pins:
        PINS.write_text(preferences(pins))
        print(f"{len(pins)} packages differ between Ubuntu's x86-64 and arm64 archives, "
              "held at the newest version both have:")
        print("\n".join(f"  {name} {version}" for name, version in pins.items()))
    else:
        PINS.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
