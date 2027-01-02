#!/bin/sh
# What installed Linux packages must hold (ADR-040, ADR-041), checked on
# the system they were installed on, after the tier named was installed
# (tools/package/packages: skwir-base, skwir or skwir-full). Every
# program the tier holds is where skwir finds it and works: skwir finds
# its libraries, each helper answers `--build` as skwir's own build and
# `--probe` (the PDFium helper finding the library its package carries);
# every other program is absent. One that needs FUSE (tools/package/fuse)
# may say it cannot work where the system has none, as a test root has
# not. Each package's licences are installed (skwir-base's and the
# crates' notices, and PDFium's with the PDF helper), and the libraries
# skwir opens at run time are there, and so are `skw`, a link to skwir
# (ADR-151), the desktop entries (the file manager's and the viewer's)
# and the metainfo, in every language translated, and the icon. Skwir's
# own fonts are where skwir finds those a package carries (ADR-118); with
# `system-fonts`, for a package that carries none (the AUR's source
# package), they are the system's optional packages instead: found
# through fontconfig once installed beside a tier, and not asked of
# skwir-base alone. How the copy came is the word its package wrote
# (ADR-142, tools/package/channel), `channel=deb` or `channel=rpm`, or
# none at all for a package a package manager updates (`channel=none`,
# the AUR's).
#
#     tools/package/linux/check.sh tier=NAME [system-fonts] [channel=WORD|none]
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
tier=""
fonts=carried
channel=""
for argument in "$@"; do
    case "$argument" in
    tier=*) tier="${argument#tier=}" ;;
    system-fonts) fonts=system ;;
    channel=*) channel="${argument#channel=}" ;;
    *)
        echo "usage: $0 tier=NAME [system-fonts] [channel=WORD|none]" >&2
        exit 2
        ;;
    esac
done
# The packages a tier installs, itself and skwir-base included, as
# tools/package/packages names them, read without Python, which the
# system may not have (linux/table.sh).
table="$here/packages"
# shellcheck source=tools/package/linux/table.sh
. "$here/linux/table.sh"
if [ -z "$tier" ] || ! is_tier "$tier"; then
    echo "not a tier of tools/package/packages: ${tier:-none named}" >&2
    exit 2
fi
packages="$(tier_packages "$tier")"
# Whether the tier installs a program: its package is one of them.
held() {
    package="$(awk -v p="$1" '$1 == p && NF == 3 { print $2 }' "$here/packages")"
    echo "$packages" | grep -qx "$package"
}
failed=0
fuse() {
    grep -qx "$1" "$here/fuse"
}
# Whether this system lets a user mount FUSE: its device, and the program
# that mounts it on PATH.
fuse_here() {
    [ -e /dev/fuse ] && { command -v fusermount3 || command -v fusermount; } >/dev/null
}
# skwir's build, as `skwir --version` says it: every helper's `--build`.
build=""
said="$(mktemp)"
while read -r program; do
    found=""
    for dir in /usr/bin /usr/lib/skwir /usr/libexec/skwir; do
        if [ -x "$dir/$program" ]; then
            found="$dir/$program"
            break
        fi
    done
    if [ -z "$found" ]; then
        if held "$program"; then
            echo "missing: $program"
            failed=1
        else
            echo "absent, as $tier holds none: $program"
        fi
    elif ! held "$program"; then
        echo "found, though $tier holds none: $found"
        failed=1
    elif [ "$program" = skwir ]; then
        if ldd "$found" | grep -q "not found"; then
            echo "$found lacks:"
            ldd "$found" | grep "not found"
            failed=1
        else
            build="$("$found" --version | sed 's/^skwir //')"
            echo "ok: $found ($build)"
        fi
    elif "$found" --probe >/dev/null 2>"$said"; then
        if [ "$("$found" --build 2>/dev/null)" = "$build" ]; then
            echo "works: $found"
        else
            echo "not skwir's build ($build): $found"
            failed=1
        fi
    elif fuse "$program" && ! fuse_here && [ "$("$found" --build 2>/dev/null)" = "$build" ]; then
        echo "starts, but this system has no FUSE, as it says: $found ($(head -c 120 "$said" | head -1))"
    else
        echo "does not work: $found ($(head -c 200 "$said" | head -1))"
        failed=1
    fi
done < "$here/programs"
rm -f "$said"
# Each package's licences (ADR-041, ADR-042) where its package manager
# keeps them: Debian's in its copyright file and the package's documents,
# the others' in the licences' folder; skwir-base's with the crates'
# notices and the fonts' licences, which About shows
# (skwir_platform::about::licences), and the PDF helper's with PDFium's.
licences() {
    for folder in "/usr/share/doc/$1" "/usr/share/licenses/$1"; do
        if [ -f "$folder/copyright" ] || [ -f "$folder/LICENSE" ]; then
            echo "$folder"
            return
        fi
    done
}
for package in $packages; do
    folder="$(licences "$package")"
    if [ -z "$folder" ]; then
        echo "missing: $package's licence"
        failed=1
    elif awk -v p="$package" '$2 == p && NF == 3 { found = 1 } END { exit !found }' "$here/packages" &&
        [ ! -s "$folder/THIRD-PARTY-NOTICES" ]; then
        echo "missing: $package's crates' notices, in $folder"
        failed=1
    else
        echo "ok: $package's licences, in $folder"
    fi
done
if held skwir-pdf-worker && [ ! -f "$(licences skwir-documents)/pdfium/LICENSE" ]; then
    echo "missing: PDFium's notices, with skwir-documents's"
    failed=1
fi
# Skwir's own fonts where skwir finds them, and their licences (ADR-118);
# or the system's, where the package carries none.
if [ "$fonts" = system ]; then
    if [ "$tier" = skwir-base ]; then
        echo "ok: skwir's own fonts are the system's optional packages, not installed with skwir-base alone"
    elif fc-list 'Inter' family | grep -q . && fc-list 'JetBrains Mono' family | grep -q .; then
        echo "ok: skwir's own fonts, Inter and JetBrains Mono, from the system's packages"
    else
        echo "missing: Inter or JetBrains Mono, which the system's optional packages install"
        failed=1
    fi
elif [ -f /usr/share/skwir/fonts/Inter-Regular.ttf ] &&
    [ -f /usr/share/skwir/fonts/Inter-Bold.ttf ] &&
    [ -f /usr/share/skwir/fonts/JetBrainsMono-Regular.ttf ] &&
    [ -f "$(licences skwir-base)/fonts/Inter/LICENSE.txt" ]; then
    echo "ok: skwir's own fonts, in /usr/share/skwir/fonts"
else
    echo "missing: skwir's own fonts or their licences"
    failed=1
fi
# How the copy came (ADR-142): the word its package wrote, or none.
if [ "$channel" = none ]; then
    if [ -e /usr/share/skwir/channel ]; then
        echo "found: /usr/share/skwir/channel, in a package a package manager updates"
        failed=1
    else
        echo "ok: no channel, as a package manager updates it"
    fi
elif [ -n "$channel" ]; then
    if [ "$(cat /usr/share/skwir/channel 2>/dev/null)" = "$channel" ]; then
        echo "ok: the channel says $channel"
    else
        echo "missing: /usr/share/skwir/channel saying $channel"
        failed=1
    fi
fi
# `skw`, the program under the name that makes it `skwir view` (ADR-151):
# a link, leading where skwir does.
if [ -L /usr/bin/skw ] && [ "$(readlink -f /usr/bin/skw)" = "$(readlink -f /usr/bin/skwir)" ]; then
    echo "ok: /usr/bin/skw, a link to skwir"
else
    echo "missing: /usr/bin/skw, a link to skwir"
    failed=1
fi
# ... and the viewer through it, its name reaching the program
# (`--help` answers before any display).
if /usr/bin/skw --help 2>/dev/null | grep -q '^skwir view'; then
    echo "ok: skw --help is the viewer's"
else
    echo "missing: skw starting the viewer (skw --help)"
    failed=1
fi
# The desktop entries and the icon they name, where the desktop finds them.
for file in /usr/share/applications/org.skwir.skwir.desktop \
    /usr/share/applications/org.skwir.skwir.view.desktop \
    /usr/share/icons/hicolor/scalable/apps/org.skwir.skwir.svg \
    /usr/share/xdg-desktop-portal/portals/skwir.portal \
    /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skwir.service; do
    if [ -s "$file" ]; then
        echo "ok: $file"
    else
        echo "missing: $file"
        failed=1
    fi
done
# The desktop entry and the metainfo in every language translated
# (tools/package/linux/l10n.sh, ADR-139).
if ! "$here/linux/l10n.sh" installed /usr/share; then
    failed=1
fi
# What the desktop says as it asks for the password the package helper
# needs (ADR-183), with that helper alone, and for where it is.
policy=/usr/share/polkit-1/actions/org.skwir.skwir.packages.policy
if held skwir-package-worker; then
    helpers=/usr/lib/skwir
    [ -e "$helpers/skwir-package-worker" ] || helpers=/usr/libexec/skwir
    if ! "$here/linux/l10n.sh" policy-installed "$helpers" "$policy"; then
        failed=1
    fi
elif [ -e "$policy" ]; then
    echo "not of this tier: $policy"
    failed=1
fi
for library in libvulkan.so.1 libfontconfig.so.1; do
    if ldconfig -p | grep -q "$library"; then
        echo "ok: $library"
    else
        echo "missing: $library, which skwir opens at run time"
        failed=1
    fi
done
exit "$failed"
