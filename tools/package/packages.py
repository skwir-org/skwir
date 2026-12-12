#!/usr/bin/env python3
"""tools/package/packages read: what each of skwir's Linux packages holds
and needs, the tiers, and the packages merged into another or renamed
(ADR-041, amended 2026-11-28 and 2026-12-06).

    tools/package/packages.py names               # every package, the core first, the tiers last
    tools/package/packages.py made <format>       # what deb, rpm or arch makes: those, and the merged it makes again
    tools/package/packages.py merged <format>     # the packages merged into another that the format had
                                                  # (`bin`: those the AUR's skwir-bin had a twin of)
    tools/package/packages.py since <package>     # the first version a merged package's files left it
                                                  # (status 3, said, where the table merges no such package)
    tools/package/packages.py closure <package>   # the packages installing it installs, itself first
    tools/package/packages.py holds <package>     # the programs a package, or a tier, installs
    tools/package/packages.py pin                 # write the workspace's version into the relations of
                                                  # skwir's packages to each other (crates/skwir/Cargo.toml)

The shell scripts that run where no Python is (tools/package/linux/check.sh,
in a root holding only what the packages installed) read the table with
awk alike.
"""

import functools
import pathlib
import re
import sys
import tomllib

TABLE = pathlib.Path(__file__).resolve().with_name("packages")
ROOT = TABLE.parents[2]
METADATA = ROOT / "crates/skwir/Cargo.toml"
CORE = "skwir-base"
FORMATS = ("deb", "rpm", "arch")
# What a merged package's line may say had it, beside the formats: the
# AUR's skwir-bin, whose packages are `-bin` twins of the release's Arch
# packages, unpacked (one package up to 0.7.2, so not every one had one).
HAD = (*FORMATS, "bin")
# The formats that make a merged package again, empty: Fedora's obsoletes
# it instead, which dnf's `upgrade` applies.
REMADE = ("deb", "arch")
# The status `since` ends with for a package the table merges not.
NOT_MERGED = 3


def parse(text, where=TABLE):
    """A table's text, this one's or a release's (`where` names it in an
    error): its programs, needs, tiers and merged packages."""
    programs, needs, tiers, merged = {}, {}, {}, {}
    for number, line in enumerate(text.splitlines(), 1):
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if words[0] == "needs" and len(words) > 2:
            needs[words[1]] = words[2:]
        elif words[0] == "tier" and len(words) > 2:
            tiers[words[1]] = words[2:]
        elif words[0] == "merged" and len(words) > 4:
            if not set(words[4:]) <= set(HAD):
                sys.exit(f"{where}:{number}: formats are {', '.join(HAD)}")
            merged[words[1]] = (words[2], words[3], words[4:])
        elif len(words) == 3:
            if words[0] in programs:
                sys.exit(f"{where}:{number}: {words[0]} twice")
            programs[words[0]] = (words[1], None if words[2] == "-" else words[2])
        else:
            sys.exit(f"{where}:{number}: not a program, its package and its flag, nor needs, tier or merged")
    return programs, needs, tiers, merged


@functools.cache
def _read():
    return parse(TABLE.read_text())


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
    says; for a tier, what it names; for a package merged into another,
    that one."""
    tiers = _read()[2]
    if package in tiers:
        return list(tiers[package])
    if package in merged():
        return [merged()[package][0]]
    if package == CORE:
        return []
    return [CORE, *_read()[1].get(package, [])]


def tiers():
    """Each tier beside the core: the packages it names."""
    return dict(_read()[2])


def names():
    """Every package: those that hold programs, the core first, then the tiers."""
    return [*packages(), *tiers()]


def merged(format=None):
    """Each package merged into another, or renamed, since a release, of
    those `format` had (`bin`: skwir-bin; all where `None`): (the package
    holding its files now, the first version without them, the formats
    that had it)."""
    return {name: (into, since, formats) for name, (into, since, formats) in _read()[3].items()
            if format is None or format in formats}


def made(format):
    """What a format makes: every package, then, in Debian's and Arch's, the
    merged ones it had, made again, empty, to be updated."""
    return [*names(), *(merged(format) if format in REMADE else [])]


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


def pinned(text, version):
    """crates/skwir/Cargo.toml's `text` with `version` in each relation one
    of skwir's packages has with another (ADR-041, amended 2026-12-01):
    Debian's `(>= V-R)` and `(<< V-R.~)`, Fedora's `= V-R`, their revision
    and release kept. The PKGBUILDs say `$pkgver`, which makepkg fills."""
    ours = "|".join(re.escape(n) for n in sorted({*names(), *merged()}, key=len, reverse=True))
    text = re.sub(rf"(?<![\w-])({ours}) \((>=|<<) [^-)\s]+-(\d+)(\.~)?\)",
                  lambda m: f"{m[1]} ({m[2]} {version}-{m[3]}{m[4] or ''})", text)
    return re.sub(rf'(?<![\w-])({ours}) = "= [^"\s]+-(\d+)"',
                  lambda m: f'{m[1]} = "= {version}-{m[2]}"', text)


def workspace_version():
    return tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def main():
    match sys.argv[1:]:
        case ["names"]:
            print("\n".join(names()))
        case ["made", format] if format in FORMATS:
            print("\n".join(made(format)))
        case ["merged", format] if format in HAD:
            print("\n".join(merged(format)))
        case ["since", package] if package in merged():
            print(merged()[package][1])
        case ["since", package]:
            # Apart from a failure of its own (status 1, a table it cannot
            # read): try.sh tells the two apart.
            print(f"{TABLE}: no package {package} merged into another", file=sys.stderr)
            sys.exit(NOT_MERGED)
        case ["closure", package] if package in names() or package in merged():
            print("\n".join(closure(package)))
        case ["holds", package] if package in names() or package in merged():
            print("\n".join(holds(package)))
        case ["pin"]:
            METADATA.write_text(pinned(METADATA.read_text(), workspace_version()))
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
