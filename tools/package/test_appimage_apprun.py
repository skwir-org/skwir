"""The AppImage's AppRun keeps the runtime's ARGV0 for the skw link, then
starts skwir without it: zsh reads an exported ARGV0 as argv[0] of every
external command (AppImage/AppImageKit#852)."""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
APPRUN = HERE / "appimage/AppRun"


class AppRun(unittest.TestCase):
    def starts(self, argv0, *args):
        """The environment and arguments the fake skwir receives, as AppRun
        starts it with ARGV0 set to `argv0` (None: unset)."""
        with tempfile.TemporaryDirectory() as folder:
            appdir = pathlib.Path(folder)
            shutil.copy(APPRUN, appdir / "AppRun")
            skwir = appdir / "usr/bin/skwir"
            skwir.parent.mkdir(parents=True)
            # The Python running the test, wherever it is: NixOS has no
            # /usr/bin/python3.
            skwir.write_text(
                f"#!{sys.executable}\n"
                "import json, os, sys\n"
                "print(json.dumps({'argv0': os.environ.get('ARGV0'), 'args': sys.argv[1:]}))\n"
            )
            skwir.chmod(0o755)
            env = dict(os.environ)
            env.pop("ARGV0", None)
            if argv0 is not None:
                env["ARGV0"] = argv0
            said = subprocess.run([str(appdir / "AppRun"), *args], env=env,
                                  capture_output=True, text=True, check=True).stdout
            return json.loads(said)

    def test_plain_launch_does_not_pass_ARGV0_on(self):
        self.assertEqual(self.starts("/opt/skwir.AppImage", "--version"),
                         {"argv0": None, "args": ["--version"]})

    def test_skw_links_start_the_viewer_without_ARGV0(self):
        for argv0 in ("skw", "/opt/apps/skw"):
            with self.subTest(argv0=argv0):
                self.assertEqual(self.starts(argv0, "--help"),
                                 {"argv0": None, "args": ["view", "--help"]})


if __name__ == "__main__":
    unittest.main()
