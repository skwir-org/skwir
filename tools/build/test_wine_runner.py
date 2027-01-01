"""wine-test-runner asked for a program's tests: a few programs at a time,
and one a signal ended asked once more. A stand-in plays Wine."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

RUNNER = Path(__file__).resolve().parents[1] / "cross/wine-test-runner"

WINE = """#!/bin/sh
echo run >> "$SAID"
case "$1" in
killed-once) [ "$(wc -l < "$SAID")" -gt 1 ] || { echo half; kill -9 $$; } ;;
killed) kill -9 $$ ;;
leaves) sleep 20 & ;;
esac
echo "a::test: test"
"""


class Listed(unittest.TestCase):
    def ask(self, program):
        with tempfile.TemporaryDirectory() as folder:
            wine, said = Path(folder, "wine"), Path(folder, "said")
            wine.write_text(WINE, encoding="utf-8")
            wine.chmod(0o755)
            env = {
                **os.environ,
                "PATH": f"{folder}:{os.environ['PATH']}",
                "TMPDIR": folder,
                "SAID": str(said),
            }
            done = subprocess.run(
                [RUNNER, program, "--list"],
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                timeout=10,
                check=False,
            )
            return done.returncode, done.stdout, said.read_text().count("run")

    def test_what_it_says_is_passed_on(self):
        self.assertEqual(self.ask("one"), (0, b"a::test: test\n", 1))

    def test_killed_once_it_is_asked_again_and_says_it_once(self):
        self.assertEqual(self.ask("killed-once"), (0, b"a::test: test\n", 2))

    def test_killed_twice_it_fails(self):
        self.assertEqual(self.ask("killed"), (137, b"", 2))

    def test_what_it_leaves_running_holds_nothing(self):
        self.assertEqual(self.ask("leaves"), (0, b"a::test: test\n", 1))


if __name__ == "__main__":
    unittest.main()
