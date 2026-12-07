"""The AUR's PKGBUILDs agree (tools/package/aur): skwir-git builds and
installs what the release's PKGBUILD does, skwir-bin unpacks the packages
that one makes (but those merged since a release, made again empty to be
updated, which skwir-bin, one package up to 0.7.2, never had: the
table's `merged` says `bin` of those it had), each with the release's
dependencies, and each .SRCINFO is makepkg's own."""

from collections import Counter
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

AUR = Path(__file__).resolve().parents[1] / "package/aur"
sys.path.insert(0, str(AUR.parent))
import packages  # noqa: E402
RELEASE = AUR / "PKGBUILD"
GIT = AUR / "skwir-git/PKGBUILD"
BIN = AUR / "skwir-bin/PKGBUILD"


def shell(pkgbuild, script):
    """What bash says once it has read a PKGBUILD."""
    return subprocess.run(["bash", "-c", f'. "$1" && {script}', "_", str(pkgbuild)],
                          check=True, capture_output=True, text=True).stdout


def array(pkgbuild, name):
    return shell(pkgbuild, f'printf "%s\\n" "${{{name}[@]}}"').splitlines()


def function(pkgbuild, name):
    """A function's body as bash prints it, what skwir-git's changes on
    purpose made alike: the folder it builds in, what it provides and
    conflicts with, its packages' names (and the build's word for them,
    SKWIR_PACKAGES)."""
    body = []
    for line in shell(pkgbuild, f"declare -f {name}").splitlines()[1:]:
        if re.match(r"\s*(provides|conflicts)=", line):
            continue
        line = line.replace('cd "$pkgbase-$pkgver"', "cd skwir")
        # Its packages' names, which the window says, take its suffix too.
        line = line.replace("SKWIR_PACKAGES=linux-git", "SKWIR_PACKAGES=linux")
        body.append(re.sub(r"\b(skwir(?:-[a-z]+)*)-git\b", r"\1", line))
    return body


def srcinfo(pkgbuild, package, key):
    """A package's values in a .SRCINFO, its base's where it has none."""
    sections, current = {}, None
    for line in (pkgbuild.parent / ".SRCINFO").read_text().splitlines():
        if match := re.fullmatch(r"pkg(?:base|name) = (.+)", line):
            current = sections.setdefault(match[1], {})
        elif match := re.fullmatch(r"\t(\w+) = (.*)", line):
            current.setdefault(match[1], []).append(match[2])
    base = next(iter(sections.values()))
    return sections[package].get(key, base.get(key, []))


# pacman's vercmp, where the shell has none, for the versions the install
# scripts are tried with below: the numbers before a commit's count.
VERCMP = """#!/usr/bin/env python3
import re, sys
def key(version):
    return [int(n) for n in re.match(r"[0-9.]*[0-9]", version.rsplit("-", 1)[0])[0].split(".")]
a, b = map(key, sys.argv[1:])
print((a > b) - (a < b))
"""


def plain(name, suffix):
    """A package's name without the base's suffix, where it has it."""
    return name.removesuffix(suffix)


class Pkgbuilds(unittest.TestCase):
    def test_git_builds_and_installs_as_the_release(self):
        # What each conflicts with and replaces, which function() leaves
        # out, is held below (test_git_and_bin_name_their_own_twins).
        names = array(RELEASE, "pkgname")
        self.assertEqual(array(GIT, "pkgname"), [f"{name}-git" for name in names])
        for name in ("build", "_licences", *(f"package_{n}" for n in names)):
            twin = name if name in ("build", "_licences") else f"{name}-git"
            with self.subTest(function=name):
                self.assertEqual(function(GIT, twin), function(RELEASE, name))
            if name.startswith("package_"):
                package = name.removeprefix("package_")
                text = shell(GIT, f"declare -f {twin}")
                self.assertIn(f'provides=("{package}=$pkgver");', text)
                # Read from its text: a package function installs files.
                conflicts = re.search(r"conflicts=\(([^)]*)\)", text)
                self.assertTrue(conflicts, twin)
                self.assertIn(f"'{package}'", conflicts[1].split())
        self.assertEqual(array(GIT, "makedepends"), ["git", *array(RELEASE, "makedepends")])
        for name in ("arch", "options", "_pdfium", "source_x86_64", "source_aarch64",
                     "sha256sums_x86_64", "sha256sums_aarch64"):
            with self.subTest(variable=name):
                self.assertEqual(array(GIT, name), array(RELEASE, name))

    def test_bin_unpacks_the_release_packages(self):
        # A -bin twin unpacks the release's Arch package, empty.
        self.assertLessEqual(set(packages.merged("bin")), set(packages.merged("arch")))
        never = set(packages.merged()) - set(packages.merged("bin"))
        names = [name for name in array(RELEASE, "pkgname") if name not in never]
        self.assertEqual(array(BIN, "pkgname"), [f"{name}-bin" for name in names])
        self.assertEqual(array(BIN, "pkgver"), array(RELEASE, "pkgver"))
        self.assertEqual(array(BIN, "_rel"), array(RELEASE, "pkgrel"))
        files = [f"{name}-{array(RELEASE, 'pkgver')[0]}-{array(RELEASE, 'pkgrel')[0]}-x86_64.pkg.tar.zst"
                 for name in names]
        self.assertEqual([s.split("::")[0] for s in srcinfo(BIN, f"{names[0]}-bin", "source")], files)
        self.assertEqual(srcinfo(BIN, f"{names[0]}-bin", "noextract"), files)
        for name in names:
            with self.subTest(package=name):
                ours = set(names)
                for key in ("depends", "optdepends"):
                    # skwir's own packages by the base's names, the
                    # system's alike.
                    released = [re.sub(r"^(skwir(?:-[a-z]+)*)(?=$|:|[<>=])",
                                       lambda m: m[1] + "-bin" if m[1] in ours else m[1], d)
                                for d in srcinfo(RELEASE, name, key)]
                    self.assertEqual(srcinfo(BIN, f"{name}-bin", key), released, key)
                self.assertEqual(srcinfo(BIN, f"{name}-bin", "license"), srcinfo(RELEASE, name, "license"))
                self.assertEqual(srcinfo(BIN, f"{name}-bin", "provides"), [f"{name}={array(RELEASE, 'pkgver')[0]}"])
                self.assertIn(name, srcinfo(BIN, f"{name}-bin", "conflicts"))
                self.assertLessEqual(set(srcinfo(RELEASE, name, "conflicts")),
                                     set(srcinfo(BIN, f"{name}-bin", "conflicts")))
                self.assertIn(f"_unpack {name}", shell(BIN, f"declare -f package_{name}-bin"))

    def test_git_and_bin_name_their_own_twins(self):
        # A package of skwir-git or skwir-bin conflicts with the plain one it
        # stands for and with what the release's conflicts with; it replaces,
        # below the version without them, the twins its base made of the
        # packages merged into it, and skwir-git's conflicts with them too
        # (ADR-041, amended 2026-12-06 and 2026-12-07).
        for pkgbuild, suffix, format in ((GIT, "-git", "arch"), (BIN, "-bin", "bin")):
            for name in array(pkgbuild, "pkgname"):
                plain = name.removesuffix(suffix)
                twins = [f"{merged}{suffix}<{since}" for merged, (into, since, _) in packages.merged(format).items()
                         if into == plain]
                with self.subTest(package=name):
                    self.assertEqual(srcinfo(pkgbuild, name, "conflicts"),
                                     [plain, *srcinfo(RELEASE, plain, "conflicts"), *(twins if suffix == "-git" else [])])
                    self.assertEqual(srcinfo(pkgbuild, name, "replaces"), twins)

    def test_the_program_s_old_name_says_to_keep_its_new_one(self):
        # A package merged into skwir-base (skwir-minimal, the program up to
        # 0.9.1) is made again empty, depending on it: an AUR helper may
        # install skwir-base as its dependency, which removing it with what
        # it needs, or a sweep of orphans, would remove with the program.
        # Its pkgdesc says to mark skwir-base explicit, and so does an
        # install script of its own, beside each PKGBUILD (skwir-bin's too:
        # _unpack leaves the release package's out), as it is installed or
        # updated from below the version without the program, never after
        # (ADR-041, amended 2026-12-07). No other package has one.
        with tempfile.TemporaryDirectory() as folder:
            path = os.environ["PATH"]
            if not shutil.which("vercmp"):
                (Path(folder) / "vercmp").write_text(VERCMP)
                (Path(folder) / "vercmp").chmod(0o755)
                path = f"{folder}:{path}"
            for pkgbuild, suffix, format in ((RELEASE, "", "arch"), (GIT, "-git", "arch"), (BIN, "-bin", "bin")):
                for name in array(pkgbuild, "pkgname"):
                    merged = packages.merged(format).get(name.removesuffix(suffix))
                    with self.subTest(package=name):
                        if not merged or merged[0] != packages.CORE:
                            self.assertEqual(srcinfo(pkgbuild, name, "install"), [])
                            continue
                        keep = f"sudo pacman -D --asexplicit {packages.CORE}{suffix}"
                        self.assertIn(keep, srcinfo(pkgbuild, name, "pkgdesc")[0])
                        self.assertEqual(srcinfo(pkgbuild, name, "install"), [f"{name}.install"])
                        script = pkgbuild.parent / f"{name}.install"
                        since = merged[1]
                        below = re.sub(r"[0-9]+$", lambda m: str(int(m[0]) - 1), since)
                        for call, says in ((f"post_install {since}-1", True),
                                           (f"post_upgrade {since}-1 {below}-1", True),
                                           (f"post_upgrade {since}.r3.g0000000-1 {below}.r40.g0000000-1", True),
                                           (f"post_upgrade {since}.1-1 {since}-1", False)):
                            said = subprocess.run(["sh", "-c", f'. "$1" && {call}', "_", str(script)],
                                                  env={**os.environ, "PATH": path}, check=True,
                                                  capture_output=True, text=True).stdout
                            self.assertEqual(keep in said, says, call)

    def test_each_function_is_written_once(self):
        # bash keeps a function's last definition, which every other test
        # reads through `declare -f`: one written twice would pass unseen.
        for pkgbuild in (RELEASE, GIT, BIN):
            with self.subTest(pkgbuild=str(pkgbuild.relative_to(AUR))):
                names = re.findall(r"^([\w-]+)\(\) \{", pkgbuild.read_text(), re.M)
                twice = sorted(name for name, count in Counter(names).items() if count > 1)
                self.assertEqual(twice, [], "functions written twice")

    @unittest.skipUnless(shutil.which("makepkg"), "makepkg is available in the Linux Nix shell")
    def test_srcinfo_is_makepkg_own(self):
        for pkgbuild in (RELEASE, GIT, BIN):
            with self.subTest(pkgbuild=str(pkgbuild.relative_to(AUR))):
                made = subprocess.run(["makepkg", "--printsrcinfo"], cwd=pkgbuild.parent,
                                      check=True, capture_output=True, text=True).stdout
                self.assertEqual((pkgbuild.parent / ".SRCINFO").read_text(), made,
                                 "run `just package-aur`")


if __name__ == "__main__":
    unittest.main()
