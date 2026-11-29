"""The checks' skwir.app is made whole around the program, on any system."""

import importlib.util
from pathlib import Path
import plistlib
import sys
import tempfile
import unittest


SPEC = importlib.util.spec_from_file_location("macos_dev", Path(__file__).with_name("macos-dev.py"))
DEV = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(DEV)


class DevBundle(unittest.TestCase):
    def test_the_bundle_holds_the_program_and_the_release_declarations(self):
        with tempfile.TemporaryDirectory() as root:
            program = Path(root) / "built" / "skwir"
            program.parent.mkdir()
            program.write_bytes(b"#!/bin/sh\n")
            program.chmod(0o755)
            app = Path(root) / "A traveller's apps" / "skwir.app"
            DEV.assemble(app, program, "0.7.3")
            # What an older bundle held is gone.
            stale = app / "Contents/Resources/stale"
            stale.write_text("old")
            DEV.assemble(app, program, "0.7.3")
            self.assertFalse(stale.exists())
            executable = app / "Contents/MacOS/skwir"
            self.assertEqual(executable.read_bytes(), b"#!/bin/sh\n")
            self.assertTrue(executable.stat().st_mode & 0o100)
            info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
            self.assertEqual(info["CFBundleIdentifier"], "org.skwir.skwir")
            self.assertEqual(info["CFBundleShortVersionString"], "0.7.3")
            self.assertEqual(info["CFBundleDocumentTypes"][0]["LSItemContentTypes"], ["public.item"])

    def test_the_workspace_version_is_read_not_written(self):
        manifest = DEV.ROOT / "Cargo.toml"
        before = manifest.read_bytes()
        self.assertRegex(DEV.version(), r"^\d+\.\d+\.\d+")
        self.assertEqual(manifest.read_bytes(), before)

    def test_a_profile_names_its_folder(self):
        self.assertEqual(DEV.built("dev").parent.name, "debug")
        self.assertEqual(DEV.built("release").parent.name, "release")

    @unittest.skipIf(sys.platform == "darwin", "a Mac builds it")
    def test_elsewhere_it_refuses_before_building(self):
        with self.assertRaises(SystemExit) as refused:
            DEV.main([])
        self.assertEqual(refused.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
