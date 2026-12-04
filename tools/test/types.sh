#!/bin/sh
# The folder holding a type database (ADR-037) to put after the data
# folders, printed, where none of them holds one: a CI runner, whose dev
# shell keeps only its own data folders, or a Mac without Homebrew's. Where
# a data folder holds one, nothing: what runs types files as that system
# does. The tests' setup (isolate-xdg.sh) and `a11y-check` ask it.
#
# The one vendored, which the macOS and Windows packages carry, compiled
# whole as a desktop has it (its types' names too, which the packages
# leave out) under `$1`, once a release, where `update-mime-database` is
# (the dev shell; a Mac's `brew install shared-mime-info`). Windows'
# runner names MSYS2's (full.yml): nothing here.
#
#     sh tools/test/types.sh <folder>
set -eu
root=$1
# The tree this script is in, wherever it is run from.
tree=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) exit 0 ;;
esac
old_ifs=$IFS
IFS=:
for dir in ${XDG_DATA_DIRS:-/usr/local/share:/usr/share}; do
    [ -f "$dir/mime/globs2" ] && exit 0
done
IFS=$old_ifs
version=$(cat "$tree/vendor/shared-mime-info/VERSION" 2>/dev/null || true)
[ -n "$version" ] || exit 0
types="$root/types-$version-whole"
if [ ! -f "$types/mime/globs2" ] && command -v update-mime-database >/dev/null 2>&1; then
    # Made aside and moved in whole. Runs at once may each make one: the
    # first moved in stays. `mv` puts a later one inside it, which is
    # removed, as is one not moved.
    made="$types.$$"
    mkdir -p "$made/mime/packages"
    cp "$tree/vendor/shared-mime-info/freedesktop.org.xml.in" "$made/mime/packages/freedesktop.org.xml"
    if XDG_DATA_DIRS="$made" update-mime-database "$made/mime" >/dev/null 2>&1; then
        mv "$made" "$types" 2>/dev/null || true
        inside="$types/${made##*/}"
        [ ! -e "$inside" ] || rm -rf "$inside"
    fi
    [ ! -e "$made" ] || rm -rf "$made"
fi
if [ -f "$types/mime/globs2" ]; then
    echo "$types"
else
    echo "types: no type database (update-mime-database is needed)" >&2
fi
