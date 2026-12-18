"""What the patch step of a release takes from earlier releases (ADR-169)."""

import hashlib
import shutil
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).parent))
import patches  # noqa: E402


def published(version, **fields):
    name = f"skwir-{version}-linux-x86_64.tar.gz"
    return {"tag_name": f"v{version}", "draft": False, "prerelease": False,
            "assets": [{"name": name, "digest": "sha256:" + "0" * 64}], **fields}


class EarlierTests(unittest.TestCase):
    def test_the_newest_five_published_before_it_newest_first(self):
        releases = [published(v) for v in ("0.9.4", "0.8.0", "0.9.3", "0.9.10", "0.9.2", "0.9.0", "0.9.1")]
        releases += [published("0.9.11", draft=True), published("0.9.12", prerelease=True)]
        found = [number for number, _, _ in patches.earlier(releases, "0.9.11")]
        self.assertEqual(found, ["0.9.10", "0.9.4", "0.9.3", "0.9.2", "0.9.1"])

    def test_one_without_its_tarball_or_of_another_tag_is_passed_over(self):
        bare = {**published("0.9.3"), "assets": [{"name": "skwir-0.9.3-x86_64.AppImage"}]}
        releases = [bare, published("0.9.2"), {**published("0.9.1"), "tag_name": "nightly"}]
        self.assertEqual([n for n, _, _ in patches.earlier(releases, "0.9.4")], ["0.9.2"])

    def test_the_first_release_has_none(self):
        self.assertEqual(patches.earlier([published("0.9.4")], "0.9.4"), [])


class FetchTests(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="skwir-patches-"))
        self.addCleanup(shutil.rmtree, self.folder)
        self.bytes = b"the 0.9.3 tarball"
        self.digest = hashlib.sha256(self.bytes).hexdigest()
        self.asset = {"name": "skwir-0.9.3-linux-x86_64.tar.gz", "digest": "sha256:" + self.digest}
        self.downloads = 0

    def download(self, sums=None, data=None):
        def gh(*args, **_):
            self.downloads += 1
            folder = Path(args[args.index("--dir") + 1])
            (folder / self.asset["name"]).write_bytes(data or self.bytes)
            (folder / "SHA256SUMS").write_text(sums or f"{self.digest}  {self.asset['name']}\n")
        return mock.patch.object(patches.release, "gh", gh)

    def test_downloaded_once_and_checked(self):
        with self.download():
            path = patches.fetch("o/r", "0.9.3", "v0.9.3", self.asset, self.folder)
            self.assertEqual(path.read_bytes(), self.bytes)
            patches.fetch("o/r", "0.9.3", "v0.9.3", self.asset, self.folder)
        self.assertEqual(self.downloads, 1)
        self.assertEqual(sorted(p.name for p in self.folder.iterdir()), [self.asset["name"]])

    def test_sums_github_and_bytes_must_agree(self):
        with self.download(sums=f"{'1' * 64}  {self.asset['name']}\n"):
            with self.assertRaisesRegex(ValueError, "disagree"):
                patches.fetch("o/r", "0.9.3", "v0.9.3", self.asset, self.folder)
        with self.download(data=b"another tarball"):
            with self.assertRaisesRegex(ValueError, "not the one"):
                patches.fetch("o/r", "0.9.3", "v0.9.3", self.asset, self.folder)
        with self.assertRaisesRegex(ValueError, "no SHA-256"):
            patches.fetch("o/r", "0.9.3", "v0.9.3", {"name": self.asset["name"]}, self.folder)
        self.assertFalse((self.folder / self.asset["name"]).exists())


if __name__ == "__main__":
    unittest.main()
