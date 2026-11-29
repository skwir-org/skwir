#!/usr/bin/env python3
"""tools/package/packages read: what each of skwir's Linux packages holds
and needs, and the tiers (ADR-041, amended 2026-11-28).

    tools/package/packages.py names               # every package, the core first, the tiers last
    tools/package/packages.py closure <package>   # the packages installing it installs, itself first
    tools/package/packages.py holds <package>     # the programs a package, or a tier, installs

The shell scripts that run where no Python is (tools/package/linux/check.sh,
in a root holding only what the packages installed) read the table with
awk alike.
"""

import functools
import pathlib
import sys

TABLE = pathlib.Path(__file__).resolve().with_name("packages")
CORE = "skwir-minimal"


@functools.cache
def _read():
    programs, needs, tiers = {}, {}, {}
    for number, line in enumerate(TABLE.read_text().splitlines(), 1):
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] == "needs" and len(words) > 2:
            needs[words[1]] = words[2:]
        elif words[0] == "tier" and len(words) > 2:
            tiers[words[1]] = words[2:]
        elif len(words) == 3:
            if words[0] in programs:
                sys.exit(f"{TABLE}:{number}: {words[0]} twice")
            programs[words[0]] = (words[1], None if words[2] == "-" else words[2])
        else:
            sys.exit(f"{TABLE}:{number}: not a program, its package and its flag, nor needs or tier")
    return programs, needs, tiers


def programs():
    """Each program: (its package, Nix's flag for it or None), in the
    table's order."""
    return dict(_read()[0])


def packages():
    """Each package that holds programs, the core first: its programs."""
    out = {}
    for program, (package, _) in programs().items():
        out.setdefault(package, []).append(program)
    if next(iter(out), None) != CORE:
        sys.exit(f"{TABLE}: {CORE} first")
    return out


def needs(package):
    """skwir's packages `package` depends on: the core, then what the table
    says, or for a tier, what it names."""
    tiers = _read()[2]
    if package in tiers:
        return list(tiers[package])
    if package == CORE:
        return []
    return [CORE, *_read()[1].get(package, [])]


def tiers():
    """Each tier beside the core: the packages it names."""
    return dict(_read()[2])


def names():
    """Every package: those that hold programs, the core first, then the tiers."""
    return [*packages(), *tiers()]


def closure(package):
    """The packages installing `package` installs, itself included."""
    out, todo = [], [package]
    while todo:
        name = todo.pop(0)
        if name not in out:
            out.append(name)
            todo.extend(needs(name))
    return out


def holds(package):
    """The programs installing `package` installs, in the table's order."""
    installed = set(closure(package))
    return [program for program, (owner, _) in programs().items() if owner in installed]


def main():
    match sys.argv[1:]:
        case ["names"]:
            print("\n".join(names()))
        case ["closure", package] if package in names():
            print("\n".join(closure(package)))
        case ["holds", package] if package in names():
            print("\n".join(holds(package)))
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
