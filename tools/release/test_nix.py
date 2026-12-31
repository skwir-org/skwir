"""The Nix package (tools/package/nix/package.nix, ADR-124) builds what
the Linux packages ship: each helper of tools/package/programs under the
flag tools/package/packages names for it, on by default where the `skwir`
tier holds it (ADR-041 amended 2026-11-28), with the notices of the
package that holds it, the source's. Written as nixpkgs writes a package,
it names them itself rather than reading the lists, so this keeps them
alike."""

from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/package"))
import packages  # noqa: E402
PACKAGE = ROOT / "tools/package/nix/package.nix"


def listed(name):
    text = (ROOT / "tools/package" / name).read_text()
    return {line.strip() for line in text.splitlines() if line.strip()}


def between(text, start, end):
    """The text from `start` to the first `end` after it."""
    at = text.index(start) + len(start)
    return text[at:text.index(end, at)]


def quoted(text):
    return set(re.findall(r'"([a-z0-9-]+)"', text))


class Package(unittest.TestCase):
    def setUp(self):
        self.text = PACKAGE.read_text()
        # `features = { withX = { on = …; programs = [ … ]; … package = "…"; }; … };`
        self.features = between(self.text, "features = {", "enabled =")
        self.flags = {}
        for flag, body in re.findall(r"^    (with[A-Z]\w*) = \{(.*?)^    \};", self.features, re.M | re.S):
            programs = quoted(between(body, "programs = [", "]"))
            package = re.search(r'package = "([a-z0-9-]+)";', body)
            self.flags[flag] = (programs, package[1] if package else None)
        self.flagged = {p for programs, _ in self.flags.values() for p in programs}

    def test_it_builds_every_program_shipped_but_what_the_table_leaves_out(self):
        self.assertIn('[ "skwir" ] ++ helpers', self.text, "skwir itself")
        left_out = {program for program, (_, flag) in packages.programs().items()
                    if not flag and program != "skwir"}
        self.assertEqual(left_out, {"skwir-package-worker"}, "another system's (ADR-183)")
        self.assertEqual(self.flagged | {"skwir"} | left_out, listed("programs"))

    def test_the_flake_lays_out_what_a_start_runs_and_the_package_does_not(self):
        flake = (ROOT / "flake.nix").read_text()
        self.assertIn('linker=\\"tools/build/link-ordered\\"', flake,
                      "ADR-128, by --config: nixpkgs' build sets the linker's variable itself")
        self.assertIn("patchShebangs tools/build/link-ordered", flake, "a build's own shell")
        self.assertNotIn("link-ordered", self.text, "written to stand in nixpkgs, as ADR-124 says")

    def test_the_players_plugins_are_told_to_its_helper_alone(self):
        fixup = between(self.text, "postFixup =", "disallowedReferences")
        for wrapped in re.findall(r"wrapProgram (\S+)([^\n]*)", fixup):
            if "GST_PLUGIN" in wrapped[1]:
                self.assertEqual(wrapped[0], "$out/libexec/skwir/skwir-media-worker")
        self.assertIn("skwir-media-worker --set-default GST_PLUGIN_SYSTEM_PATH_1_0", fixup)

    def test_each_helper_is_under_the_flag_the_table_names(self):
        named = {flag: program for program, (_, flag) in packages.programs().items() if flag}
        self.assertEqual({flag: programs for flag, (programs, _) in self.flags.items()},
                         {flag: {program} for flag, program in named.items()})

    def test_a_flag_holds_its_package_notices(self):
        for flag, (programs, package) in self.flags.items():
            with self.subTest(flag):
                (program,) = programs
                self.assertEqual(package, packages.programs()[program][0])
                self.assertTrue((ROOT / "tools/package/notices" / package / "THIRD-PARTY-NOTICES").is_file())
        self.assertIn(f'lib.unique ([ "{packages.CORE}" ] ++ map (feature: feature.package) enabled)', self.text,
                      f"{packages.CORE}'s notices, which hold the program's")

    def test_every_flag_is_an_argument_with_the_skwir_tiers_default(self):
        default = set(packages.holds("skwir"))
        self.assertTrue(self.flags)
        for flag, (programs, package) in self.flags.items():
            with self.subTest(flag):
                (program,) = programs
                if package == "skwir-documents" and flag != "withDocuments":
                    # An engine's, its package's by default (ADR-124
                    # amended), so an override written for it holds.
                    self.assertRegex(self.text, rf"\n  {flag} \? withDocuments,")
                    continue
                self.assertRegex(self.text, rf"\n  {flag} \? {str(program in default).lower()},")

    def test_a_package_of_the_linux_packages_has_its_flag(self):
        flagged = {package for _, package in self.flags.values()}
        self.assertEqual(flagged, set(packages.packages()))
        for package in packages.packages():
            if package == packages.CORE:
                continue
            with self.subTest(package):
                name = "with" + "".join(w.capitalize() for w in package.removeprefix("skwir-").split("-"))
                self.assertIn(name, self.flags, "named as its package is")

    def test_the_bad_and_ugly_plugins_are_full_s(self):
        plugins = between(self.text, "gstPlugins ? (", "),")
        self.assertNotIn("gst-plugins-bad", plugins)
        self.assertNotIn("gst-plugins-ugly", plugins)
        flake = (ROOT / "flake.nix").read_text()
        full = between(flake, "packages.full = skwirWith true {", "};")
        self.assertIn("gst-plugins-bad", full)
        self.assertIn("gst-plugins-ugly", full)
        self.assertIn("packages.base = skwirWith false { withArchive = true; };", flake)
        # Its name up to 0.9.1, kept: a configuration naming it still builds.
        self.assertIn("packages.minimal = self.packages.${system}.base;", flake)


if __name__ == "__main__":
    unittest.main()
