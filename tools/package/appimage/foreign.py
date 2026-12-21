#!/usr/bin/env python3
"""What can be checked of a tarball built for another architecture where
nothing of it runs (ADR-171): arm64's, cross-built in the x86-64 root.

    foreign.py <tarball> <aarch64>

Its tree as check.py unpacks it, every ELF built for that architecture,
and check.py's ELF checks, each library an ELF links found as that
architecture's loader would find it: carried, along the ELF's relative
runtime path, or left to the system (its libc, its graphics and sound,
stage.py's HOST_ABI). Run in the build root, where `dpkg` names the libc
of that architecture. The rest of check.py (the helpers answering, PDFs
drawn, a film played, the window) runs where the architecture runs, on
GitHub's runners for it (packages.yml).
"""

import fnmatch
import pathlib
import subprocess
import sys
import tempfile

import check
import stage

# e_machine, by architecture.
MACHINES = {"aarch64": b"\xb7\x00", "x86_64": b"\x3e\x00"}


def main():
    tarball, arch = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
    machine = MACHINES[arch]
    debian = {"aarch64": "arm64", "x86_64": "amd64"}[arch]
    system = {pathlib.Path(p).name for p in subprocess.check_output(
        ["dpkg-query", "-L", f"libc6:{debian}"], text=True).splitlines() if ".so" in p}

    def unresolved(path):
        needed, own = stage.dynamic(path)
        return [name for name in needed
                if name not in system and not any(fnmatch.fnmatch(name, p) for p in stage.HOST_ABI)
                and not any((pathlib.Path(folder) / name).exists() for folder in own)]

    base = pathlib.Path.home() / ".cache/skwir-tests"
    base.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="package check's ", dir=base) as directory:
        app, _ = check.unpack(tarball, pathlib.Path(directory))
        elves = [path for path in app.rglob("*") if stage.elf(path)]
        wrong = [str(path.relative_to(app)) for path in elves if stage.elf_machine(path) != machine]
        assert not wrong, (f"not built for {arch}", wrong)
        print(f"ok: {len(elves)} ELFs, every one built for {arch}", flush=True)
        check.check_elf(app, unresolved)
        check.check_fonts(app)
        check.check_channel(app, "tarball")
        if check.skwird_pinned(tarball):
            # Run where it runs (check.py); here, that it is carried.
            assert (app / "usr/bin/skwird").is_file(), "skwird.lock pins skwird, which the tarball lacks"
            print("ok: skwird carried", flush=True)
        else:
            check.check_skwird(app, pathlib.Path(directory), carried=False)
    print(f"{tarball.name}: what can be read without running it passed; the rest is tried on "
          f"{arch} itself", flush=True)


if __name__ == "__main__":
    main()
