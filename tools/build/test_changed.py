"""Tests of changed.py: which crates a change reaches."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changed  # noqa: E402

ROOT = changed.ROOT


def member(name, folder, deps=()):
    return {
        "id": name,
        "name": name,
        "manifest_path": str(ROOT / folder / "Cargo.toml"),
        "dependencies": [{"name": d, "path": str(ROOT / "x")} for d in deps]
        + [{"name": "serde"}],
    }


def meta(default=None):
    packages = [
        member("core", "crates/core"),
        member("ui", "crates/ui", ["core"]),
        member("plugin-a", "crates/plugins/a", ["core"]),
        member("plugin-ab", "crates/plugins/ab", ["core"]),
        member("app", "crates/skwir", ["ui", "plugin-a", "plugin-ab"]),
        member("worker", "crates/pdf-worker"),
    ]
    ids = [p["id"] for p in packages]
    return {
        "packages": packages,
        "workspace_members": ids,
        "workspace_default_members": default or [i for i in ids if i != "worker"],
    }


class Reached(unittest.TestCase):
    def test_a_plugin_reaches_itself_and_what_depends_on_it(self):
        self.assertEqual(
            changed.reached(["crates/plugins/a/src/lib.rs"], meta(), False),
            ["app", "plugin-a"],
        )

    def test_a_folder_named_like_the_start_of_another_is_not_it(self):
        self.assertEqual(
            changed.reached(["crates/plugins/ab/src/lib.rs"], meta(), False),
            ["app", "plugin-ab"],
        )

    def test_core_reaches_every_default_member(self):
        self.assertEqual(
            changed.reached(["crates/core/src/entry.rs"], meta(), False),
            ["app", "core", "plugin-a", "plugin-ab", "ui"],
        )

    def test_what_every_build_reads_reaches_every_member(self):
        for f in ["Cargo.lock", ".cargo/config.toml", "vendor/zed/x.rs"]:
            self.assertEqual(len(changed.reached([f], meta(), False)), 5, f)
            self.assertEqual(len(changed.reached([f], meta(), True)), 6, f)

    def test_docs_and_scripts_reach_nothing(self):
        self.assertEqual(
            changed.reached(["docs/PLAN.md", "tools/build/prune.py", "README.md"], meta(), False),
            [],
        )

    def test_a_worker_outside_the_default_members_only_when_asked(self):
        files = ["crates/pdf-worker/src/main.rs"]
        self.assertEqual(changed.reached(files, meta(), False), [])
        self.assertEqual(changed.reached(files, meta(), True), ["worker"])


if __name__ == "__main__":
    unittest.main()
