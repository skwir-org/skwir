#!/bin/sh
# Run the Windows build's tests under Wine (ADR-035), from Linux: built
# with Zig through cargo-zigbuild, run by nextest with Wine as the runner.
# Wine answers for the logic, never for Windows itself.
#
# Nothing reaches the user's own: a Wine prefix of its own under
# ~/.cache/skwir-tests that writes nothing into the desktop's menus or
# types (wine-env.sh), no display (Wine opens no window in the session),
# and nextest's XDG isolation (Wine's Recycle Bin is the freedesktop trash
# of XDG_DATA_HOME). Arguments go to nextest (`-p skwir-core`, a filter);
# given none, every default member's tests, one crate at a time from one
# build (test-windows-each.sh, run here in this environment), or those
# SKWIR_WINE_CRATES names alone from that build.
set -eu
if ! command -v wine >/dev/null; then
    exec nix develop .#windows --command "$0" "$@"
fi
scratch="$HOME/.cache/skwir-tests/wine"
mkdir -p "$scratch"
export WINEPREFIX="$scratch/prefix"
. tools/cross/wine-env.sh
# Several runs may share the prefix and the target folder (agents, two
# terminals): what this one puts there is put in place at once, by a
# rename, and only when it changed, so a run already testing never reads
# a file or a folder half made.
#
# Windows keeps its fonts in its Fonts folder, where a program that reads
# their files finds them (printing does, ADR-111); Wine keeps its own in
# its data folder, leaving the prefix's empty. Its TrueType faces (Tahoma
# among them, as Windows has) are put where Windows keeps them.
wine_fonts="$(dirname "$(readlink -f "$(command -v wine)")")/../share/wine/fonts"
fonts="$WINEPREFIX/drive_c/windows/Fonts"
mkdir -p "$fonts"
for font in "$wine_fonts"/*.ttf; do
    [ -f "$font" ] || continue
    name="$(basename "$font")"
    if ! cmp -s "$font" "$fonts/$name"; then
        cp "$font" "$fonts/.$name.$$"
        mv -f "$fonts/.$name.$$" "$fonts/$name"
    fi
done
unset DISPLAY WAYLAND_DISPLAY
# Each test program run by Wine, and ended once it said its result if it
# does not end then: Wine at times hangs ending one (wine-test-runner).
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER="$(pwd)/tools/cross/wine-test-runner"
# Tests that need what Wine lacks (its shell does not trash) skip, saying so.
export SKWIR_TEST_UNDER_WINE=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/cross}"
# The type database a package carries, where it puts it, beside the
# program (ADR-037): in `share` above the test programs. Made aside, then
# renamed into place, or exchanged with the one there (a rename too).
share="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/share"
mkdir -p "$share"
made="$(mktemp -d "$share/.mime.XXXXXX")"
trap 'rm -rf "${made:?}"' EXIT
tools/package/mime-database.sh "$made/mime" >/dev/null
if ! diff -rq "$made/mime" "$share/mime" >/dev/null 2>&1; then
    mv -T "$made/mime" "$share/mime" 2>/dev/null ||
        mv -T --exchange "$made/mime" "$share/mime"
fi
rm -rf "${made:?}"
trap - EXIT
# Not incremental, as `just check-cross`: its caches only fill the disk.
export CARGO_INCREMENTAL=0
# Line tables alone for debugging: `release-check` builds this at every
# release, and a test program with the whole of its debug information
# was 1.4 GB, 83 % of it DWARF (2026-11-25), one set of them 59 GB. A
# failure's backtrace still names each file and line.
export CARGO_PROFILE_DEV_DEBUG=line-tables-only
REAL_CARGO="$(command -v cargo)"
export REAL_CARGO
# What test-windows-each.sh asks to know it runs here.
export SKWIR_WINE_HARNESS=1
# A test program that ends while one of its threads starts a program
# leaves that program, and with it the prefix's wineserver and services,
# running for good: Wine starts a program's first thread suspended and
# lets it go once the start is told back, which a thread killed meanwhile
# never does, and the program, never run, is in no job of Skwir's yet
# (`KILL_ON_JOB_CLOSE`, which holds a program once started). Found
# 2026-11-26 (six runs' leftovers, `schtasks /Query`, one two days old);
# read 2026-12-08: such a leftover never ran (kernel32 is not loaded).
# Each run holds the prefix shared while it tests, its programs not
# holding it (`-o`); the run that ends with no other holding it takes it
# alone and ends what is left there, while a run starting waits. So every
# use of Wine here holds it shared, from the first (winepath, which also
# makes a new prefix: cut short, it would leave one half made for every
# later run).
lock="$scratch/prefix.lock"
end_left_over() {
    flock -n -x -o "$lock" sh -c 'wineserver -k 2>/dev/null; wineserver -w' || true
}
trap end_left_over EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
# rclone's own Windows release, pinned, for its remote control and
# configuration as Windows has them (ADR-086); without it they skip.
if rclone="$(tools/test/rclone-windows.sh)"; then
    SKWIR_TEST_RCLONE="$(flock -s -o "$lock" winepath -w "$rclone" 2>/dev/null)"
    export SKWIR_TEST_RCLONE
fi
if [ "$#" -eq 0 ]; then
    flock -s -o "$lock" tools/cross/test-windows-each.sh
else
    CARGO="$(pwd)/tools/cross/zig-nextest" \
        flock -s -o "$lock" cargo-zigbuild test --target x86_64-pc-windows-gnu "$@"
fi
