"""The AppImage's inputs as they are fetched (tools/package/appimage/fetch.py):
a mirror asked where the first address does not answer or refuses, the
checksum held whoever answers, and a connection that fails tried again."""

import contextlib
import hashlib
import io
import json
import pathlib
import sys
import tempfile
import unittest
import urllib.error
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "appimage"))
import fetch  # noqa: E402

FIRST = "https://first.example/COPYRIGHT"
MIRROR = "https://mirror.example/COPYRIGHT"


def refusal(code):
    return urllib.error.HTTPError(FIRST, code, "refused", {}, io.BytesIO())


class Download(unittest.TestCase):
    def fetched(self, urls, answers):
        """What `download` leaves of `urls`, each answering in turn what
        `answers` lists for it (bytes, or an error), and what was asked."""
        asked = []

        def answer(url, timeout):
            asked.append(url)
            given = answers[url].pop(0)
            if isinstance(given, urllib.error.HTTPError):
                self.addCleanup(given.close)
            if isinstance(given, Exception):
                raise given
            return io.BytesIO(given)

        with tempfile.TemporaryDirectory() as folder, \
                mock.patch.object(fetch.urllib.request, "urlopen", answer), \
                mock.patch.object(fetch.time, "sleep"), \
                contextlib.redirect_stdout(io.StringIO()):
            partial = pathlib.Path(folder) / "partial"
            try:
                fetch.download(urls, partial)
            except SystemExit as stopped:
                return str(stopped), asked
            return partial.read_bytes(), asked

    def test_a_mirror_is_asked_at_once_where_the_first_is_unreachable(self):
        down = OSError(101, "Network is unreachable")
        self.assertEqual(self.fetched([FIRST, MIRROR], {FIRST: [down], MIRROR: [b"text"]}),
                         (b"text", [FIRST, MIRROR]))

    def test_the_mirror_is_left_alone_where_the_first_answers(self):
        self.assertEqual(self.fetched([FIRST, MIRROR], {FIRST: [b"text"]}), (b"text", [FIRST]))

    def test_a_connection_that_fails_is_tried_again(self):
        self.assertEqual(self.fetched([FIRST], {FIRST: [refusal(503), OSError("reset"), b"text"]}),
                         (b"text", [FIRST] * 3))

    def test_a_refusal_is_not_asked_again(self):
        said, asked = self.fetched([FIRST], {FIRST: [refusal(404)]})
        self.assertIn("404", said)
        self.assertEqual(asked, [FIRST])
        down = [OSError("down")]
        said, asked = self.fetched([FIRST, MIRROR],
                                   {FIRST: [refusal(404)], MIRROR: down * fetch.ATTEMPTS})
        self.assertIn(FIRST, said)
        self.assertIn(MIRROR, said)
        self.assertEqual(asked, [FIRST] + [MIRROR] * fetch.ATTEMPTS)

    def test_a_mirrors_bytes_are_held_to_the_checksum(self):
        with tempfile.TemporaryDirectory() as folder:
            tools = pathlib.Path(folder)
            (tools / "downloads.json").write_text(json.dumps({"COPYRIGHT": {
                "url": FIRST, "mirrors": [MIRROR],
                "sha256": hashlib.sha256(b"text").hexdigest()}}))

            def other(_urls, partial):
                self.assertEqual(_urls, [FIRST, MIRROR])
                partial.write_bytes(b"other text")

            with mock.patch.object(fetch, "__file__", str(tools / "fetch.py")), \
                    mock.patch.object(fetch, "download", other), \
                    mock.patch.object(sys, "argv", ["fetch.py", str(tools / "out")]), \
                    contextlib.redirect_stdout(io.StringIO()), \
                    self.assertRaisesRegex(SystemExit, "checksum differs"):
                fetch.main()
            self.assertEqual(list((tools / "out").iterdir()), [])


if __name__ == "__main__":
    unittest.main()
