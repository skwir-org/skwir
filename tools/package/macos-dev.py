#!/usr/bin/env python3
"""A skwir.app of this tree, built on a Mac, for the checks of what macOS
asks of the app (macos-reveal-check.py, macos-association-check.py).

skwir alone, built natively, in a bundle declaring what the release's
declares (macos-plist.py), signed ad hoc. Not a release: no helpers, no
fonts of its own, no GStreamer. `just package-macos` makes the release's
app, on Linux (ADR-075).
"""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
PLIST = Path(__file__).with_name("macos-plist.py")


def version() -> str:
    """The workspace's version, as `skwir --version` says it."""
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    return manifest["workspace"]["package"]["version"]


def built(profile: str) -> Path:
    """Where cargo puts skwir for `profile`."""
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    if not target.is_absolute():
        target = ROOT / target
    return target / {"dev": "debug"}.get(profile, profile) / "skwir"


def assemble(app: Path, executable: Path, release: str) -> None:
    """The bundle around `executable`, made anew: nothing of an older one stays."""
    if app.exists():
        shutil.rmtree(app)
    (app / "Contents/MacOS").mkdir(parents=True)
    shutil.copy2(executable, app / "Contents/MacOS/skwir")
    subprocess.run([sys.executable, str(PLIST), str(app), release], check=True)


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--profile", default="release", help="cargo's profile (default: release)")
    parser.add_argument("--out", type=Path, default=ROOT / "target/package/macos-dev",
                        help="the folder skwir.app is made in (default: target/package/macos-dev)")
    args = parser.parse_args(argv)
    if sys.platform != "darwin":
        parser.error("this builds on a Mac; `just package-macos` makes the release's app on Linux")
    subprocess.run(
        ["cargo", "build", "--locked", "--profile", args.profile, "-p", "skwir",
         "--features", "skwir/bundled-sqlite"],
        cwd=ROOT, check=True,
    )
    app = args.out / "skwir.app"
    assemble(app, built(args.profile), version())
    subprocess.run(["codesign", "--force", "--sign", "-", str(app)], check=True)
    subprocess.run(["codesign", "--verify", "--strict", str(app)], check=True)
    said = subprocess.run([str(app / "Contents/MacOS/skwir"), "--version"],
                          capture_output=True, text=True, check=True).stdout.strip()
    print(f"{app}: {said}", flush=True)


if __name__ == "__main__":
    main()
