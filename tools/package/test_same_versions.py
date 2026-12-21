"""What the arm64 build root holds while Ubuntu's two archives are out of
step (tools/package/appimage/aarch64/same_versions.py), dpkg not asked."""

import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "appimage/aarch64"))
import same_versions  # noqa: E402


def order(a, b):
    """dpkg's order, for versions made of numbers alone."""
    a, b = ([int(n) for n in v.split(".")] for v in (a, b))
    return (a > b) - (a < b)


class Held(unittest.TestCase):
    def held(self, amd64, arm64):
        return same_versions.held({"amd64": amd64, "arm64": arm64}, order)

    def test_an_index_names_each_version(self):
        index = ("Package: libone\nArchitecture: arm64\nVersion: 1:1.2-3\nDepends: libtwo (= 4)\n\n"
                 "Package: libtwo\nVersion: 4\n")
        self.assertEqual(list(same_versions.versions(index)), [("libone", "1:1.2-3"), ("libtwo", "4")])

    def test_in_step_nothing_is_held(self):
        both = {"libone": {"1.0", "1.2"}}
        self.assertEqual(self.held(both, both), {})
        # An older version one archive let go of changes nothing.
        self.assertEqual(self.held(both, {"libone": {"1.2"}}), {})

    def test_either_ahead_the_newest_both_have_is_held(self):
        ahead, behind = {"libone": {"1.0", "1.9", "1.10"}}, {"libone": {"1.0", "1.9"}}
        self.assertEqual(self.held(ahead, behind), {"libone": "1.9"})
        self.assertEqual(self.held(behind, ahead), {"libone": "1.9"})

    def test_none_in_common_or_one_archive_alone_is_left_to_apt(self):
        self.assertEqual(self.held({"libone": {"2.0"}, "only": {"1.0"}}, {"libone": {"1.0"}}), {})

    def test_both_architectures_go_back_to_it(self):
        self.assertEqual(
            same_versions.preferences({"libone": "1.9"}),
            "Package: libone:amd64 libone:arm64\nPin: version 1.9\nPin-Priority: 1001\n",
        )
