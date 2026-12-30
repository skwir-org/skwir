#!/usr/bin/env python3
"""Run the vendored gpui crates' tests that cover Skwir's patches, alongside
upstream's tests of the same modules, on a copy of vendor/zed (a workspace of
its own), so gpui's dev dependencies stay out of Skwir's.

    check.py [crate] [-- cargo test arguments]

The text, list, scrolling and key tests need no GPU; gpui_wgpu's atlas and
renderer tests ask wgpu for any adapter (lavapipe will do). On a Mac (the
full workflow's Mac job) gpui_macos's pasteboard tests run too; on Windows
(its Windows job) gpui_windows's clipboard, promised files, drag out and
power request tests, which `check-windows.sh` runs under Wine (the power
request's when asked). gpui's library
tests embed two of Zed's fonts, which the vendored crates leave out: they are
fetched once from Zed's repository at the vendored commit, into
~/.cache/skwir-tests. A variable font's weights (0045) are tried with Inter's,
taken from the archive Skwir's packages pin (tools/package/fonts.lock).
"""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import urllib.request
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "package"))
import fonts as package_fonts  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
VENDOR = ROOT / "vendor/zed"
COPY = Path.home() / ".cache/skwir-tests/gpui-check/zed"
FONTS = {
    "ibm-plex-sans": ["IBMPlexSans-Regular.ttf", "IBMPlexSans-Italic.ttf",
                      "IBMPlexSans-SemiBold.ttf", "IBMPlexSans-SemiBoldItalic.ttf"],
    "lilex": ["Lilex-Regular.ttf", "Lilex-Bold.ttf", "Lilex-Italic.ttf",
              "Lilex-BoldItalic.ttf"],
}
# A variable font: (folder, name) under assets/fonts, from a pinned archive.
VARIABLE = ("inter", "InterVariable.ttf", "Inter-4.1.zip")
PATCHED = {"async-process", "async-task", "calloop", "khronos-egl"}
RUNS = [
    ("gpui", ["--no-default-features", "--features", "wayland,x11"], [
        # Upstream's lists, their height hints kept across a width change
        # and the first layout (0040), and an inferred list as tall as its
        # items where they are drawn (0052).
        "elements::list", "elements::div::scroll_axis_tests",
        # A long press nobody claims is a secondary click (0122), its menu
        # before a tooltip (0125), beside upstream's long press and gesture
        # tests; a touch drag an element claims is its pointer drag (0124).
        "long_press", "gestures::", "touch_drag",
        # An element styled when hovered, without an id, draws its view
        # again as the pointer enters and leaves it (0117).
        "hover_without_an_id",
        # A layout right to left, inherited, and a strip that scrolls
        # sideways starting at its right (0075; the strips are
        # scroll_axis_tests', start and end alignment style::tests').
        "elements::div::layout_direction_tests",
        "elements::text::tests::a_text_aligned_to_its_start",
        # A uniform list's rows right to left, scrolled sideways too, and a
        # list's items in its own direction (0082; upstream's uniform list
        # tests beside them; the list's are elements::list's).
        "elements::uniform_list",
        # A text aligned centered or at its right answers where its rows
        # are drawn (0080); the direction a text reads in (0081) is
        # style::tests'.
        "elements::text::tests::an_aligned_text",
        # The menu macOS lists the windows in, by a flag (0083).
        "platform::app_menu",
        "text_system::line_wrapper", "text_system::line_layout", "style::tests",
        # Where a line may wrap, UAX #14 by ICU4X and ASCII by its classes
        # (0072).
        "text_system::line_breaks",
        # Right-to-left text: levels, carets and spans (0069), a run's colour
        # and underline following its characters. A text's paragraphs read
        # in the direction it says, code left to right (0084: its levels and
        # marks are text_system::bidi's).
        "text_system::bidi", "text_system::line::tests::a_decoration_follows",
        "elements::text::tests::a_text_reads_in_the_direction",
        # Upstream's, and what an action sees of a key held down (0032).
        "key_dispatch",
        # The accessibility tree (0030) and what an element writes into it
        # (0031), the window's language and a node's (0073).
        "window::a11y", "elements::div::tests::test_write_a11y_info",
        "elements::text::tests::a_text_says_its_language",
        # A mesh and its normals (0033).
        "mesh::",
        # Upstream's tooltips, and a press before one shows (0038).
        "elements::div::tests::tooltip",
        # A drop from elsewhere on a window last used by keyboard (0050),
        # with the keys the platform says are held (0098).
        "window::tests::a_drop_lands", "window::tests::a_drop_carries",
        # A deferred draw paints in the text style it stands in (0057).
        "window::tests::a_deferred_draw",
        # A rounded mask on device pixels (0058), its corners only where a
        # primitive reaches them (0059).
        "window::tests::a_rounded_mask", "scene::tests",
        # Where a line's boxes are drawn (0060; their shaping is
        # text_system::line_layout's).
        "text_system::line::tests::inline_boxes",
        # An SVG given as bytes leaves the atlas when dropped (0062).
        "window::tests::an_svg_given_as_bytes",
        # A text in a row too narrow wraps at its widest word (0061; that
        # width is text_system::line_layout's).
        "elements::text::tests::a_text_in_a_narrow_row_wraps",
        "elements::text::tests::a_text_laid_out_narrow_first",
        "elements::text::tests::a_text_s_narrowest_is_kept_with_its_unwrapped_lines",
        # What is laid out on its own (a tooltip, what a drag shows) as wide
        # as its words, not its widest word (0061).
        "window::tests::what_is_laid_out_on_its_own",
        # A length that fits its content within a limit (0079).
        "taffy::fit_content_tests",
        # A frame larger than a texture, cut and drawn in pieces (0090).
        "assets::tests::a_frame_larger_than_a_texture",
        "window::tests::an_image_wider_than_a_texture",
        # Files another program will write, dropped where they are taken
        # (0093).
        "window::tests::promised_files",
    ]),
    # All of them: the atlas (an upload to a removed texture), the context,
    # the renderer and the text system (a variable face's weights, 0045),
    # images in planes (0123).
    ("gpui_wgpu", [], []),
    # The text system again, faces chosen by font-kit as Skwir builds it.
    ("gpui_wgpu", ["--features", "font-kit"], ["cosmic_text_system"]),
    # The clipboard (0024), and the space bar with Shift (0039).
    # Shortcuts named on layouts whose letters are not Latin, the digit
    # row, the US positions (0076).
    # What KDE's Ark drags, entered as promised files (0094).
    # Fontconfig's index of the fonts read as they are needed (0104).
    # What is sent through a pipe never holds the loop (0112), a drop
    # finished only once an action was chosen (0114), failed draws backed
    # off (0118), sizes in whole pixels (0119), a pinch's delta relative
    # (0120), and the clipboard's text or picture read off the main thread
    # (0126).
    ("gpui_linux", [], ["clipboard", "the_space_bar_with_shift", "a_shortcut_is_named",
                        "a_us_position_is", "ark_s_drag_enters", "fontconfig_lists",
                        "a_drop_is_finished", "a_large_payload",
                        "presentation_state_tests", "a_pinch_s_deltas_multiply"]),
]
if sys.platform == "darwin":
    # Files on a Mac's pasteboard (0100), and how long 100,000 take to be
    # written and read on the window's thread, said in the output
    # (`--nocapture`, ADR-062).
    RUNS.append(("gpui_macos", [], ["pasteboard", "--nocapture"]))
    # Another application pasting 100,000 of them: a test of its own,
    # whose main thread runs AppKit's loop as an application's does (0105,
    # ADR-062).
    RUNS.append(("gpui_macos", ["--features", "test-support", "--test", "paste_from_another"], []))
if sys.platform == "win32":
    # The clipboard (0099), files dropped that another program writes
    # (0096), files dragged out to another (0102) and the display kept on
    # by a power request (0023) on a real Windows: under Wine, OLE's
    # clipboard tells no other application that a cut was pasted
    # (ADR-062), and a power request does nothing.
    RUNS.append(("gpui_windows", ["--features", "test-support"],
                 ["clipboard_files", "promised_files", "drag_out",
                  "power_request"]))


def fonts(commit):
    cache = Path.home() / ".cache/skwir-tests/gpui-check/fonts" / commit
    for folder, names in FONTS.items():
        for name in names:
            path = cache / folder / name
            if path.is_file():
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            url = ("https://raw.githubusercontent.com/zed-industries/zed/"
                   f"{commit}/assets/fonts/{folder}/{name}")
            print(f"fetching {url}", flush=True)
            with urllib.request.urlopen(url, timeout=60) as response:
                data = response.read()
            path.with_suffix(".part").write_bytes(data)
            path.with_suffix(".part").rename(path)
    folder, name, archive = VARIABLE
    path = cache / folder / name
    if not path.is_file():
        # Where the Linux packages keep the archives (fonts.py target/fonts).
        downloads = ROOT / "target/fonts/.downloads"
        downloads.mkdir(parents=True, exist_ok=True)
        (url, sum_), = [(u, s) for n, u, s in package_fonts.pinned() if n == archive]
        print(f"taking {name} from {archive}", flush=True)
        with zipfile.ZipFile(package_fonts.fetched(downloads, archive, url, sum_)) as zipped:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.with_suffix(".part").write_bytes(zipped.read(name))
            path.with_suffix(".part").rename(path)
    return cache


def copy():
    """Make the copy of vendor/zed the tests build in (check-windows.sh's
    too)."""
    commit = (VENDOR / "UPSTREAM-COMMIT").read_text().split()[0]
    # One place, copied anew each run: the build reuses what did not change.
    shutil.rmtree(COPY, ignore_errors=True)
    shutil.copytree(VENDOR, COPY)
    shutil.copyfile(ROOT / "Cargo.lock", COPY / "Cargo.lock")
    # Skwir's root manifest repeats Zed's patches of the crates gpui reaches:
    # the tests build with them too.
    patches = [
        line for line in (ROOT / "Cargo.toml").read_text().splitlines()
        if line.split("=")[0].strip() in PATCHED and "git =" in line
    ]
    with (COPY / "Cargo.toml").open("a") as out:
        out.write("\n[patch.crates-io]\n" + "\n".join(patches) + "\n")
    shutil.copytree(fonts(commit), COPY / "assets/fonts")


def main():
    args = sys.argv[1:]
    extra = args[args.index("--") + 1:] if "--" in args else []
    only = {a for a in (args[:args.index("--")] if "--" in args else args)}
    copy()
    failed = []
    for crate, features, filters in RUNS:
        if only and crate not in only:
            continue
        command = [
            "cargo", "test", "--manifest-path", str(COPY / "Cargo.toml"), "-p", crate,
            "--target-dir", str(ROOT / "target/gpui-check"), *features,
            *([] if "--test" in features else ["--lib"]), *extra,
            "--", *filters,
        ]
        print("+", " ".join(command), flush=True)
        # A C object of a test dependency (alloca, by criterion) is built with
        # LTO, which mold cannot link. MSVC's compiler takes no such flag.
        env = {**os.environ, **({} if sys.platform == "win32" else {"CFLAGS": "-fno-lto"})}
        if subprocess.run(command, env=env).returncode != 0:
            failed.append(crate)
    sys.exit(f"failed: {', '.join(failed)}" if failed else 0)


if __name__ == "__main__":
    main()
