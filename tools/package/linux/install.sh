#!/bin/sh
# Install a tier of skwir's Linux packages (tools/package/packages:
# skwir-minimal, skwir or skwir-full) from the files a build made, with
# this system's package manager, which brings what they depend on from
# the distribution's repositories: skwir-minimal without what it only
# recommends, the others with it; on Arch, skwir's own fonts too, which
# the AUR's source package carries none of (ADR-118) and check.sh then
# asks of the system. tools/package/try.sh installs each tier so in a
# distribution's root, the packages workflow in its container; then
# tools/package/linux/check.sh checks it.
#
#     tools/package/linux/install.sh tier=NAME FOLDER
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
tier=""
folder=""
for argument in "$@"; do
    case "$argument" in
    tier=*) tier="${argument#tier=}" ;;
    *) folder="$argument" ;;
    esac
done
table="$here/packages"
# shellcheck source=tools/package/linux/table.sh
. "$here/linux/table.sh"
if [ -z "$tier" ] || ! is_tier "$tier" || [ ! -d "$folder" ]; then
    echo "usage: $0 tier=NAME FOLDER (a tier of tools/package/packages, a folder of packages)" >&2
    exit 2
fi
folder="$(cd "$folder" && pwd)"
# Each package's file, by the names the tools give it
# (skwir_0.8.0-1_amd64.deb, skwir-0.8.0-1.x86_64.rpm,
# skwir-0.8.0-1-x86_64.pkg.tar.zst: the name, then its version).
if command -v apt-get >/dev/null; then
    manager=apt
elif command -v dnf >/dev/null; then
    manager=dnf
elif command -v pacman >/dev/null; then
    manager=pacman
else
    echo "no apt-get, dnf or pacman here" >&2
    exit 1
fi
packages="$(tier_packages "$tier")"
set --
for package in $packages; do
    case "$manager" in
    apt) set -- "$@" "$folder/${package}_"*.deb ;;
    dnf) set -- "$@" "$folder/${package}-"[0-9]*.rpm ;;
    pacman) set -- "$@" "$folder/${package}-"[0-9]*.pkg.tar.zst ;;
    esac
done
for file in "$@"; do
    if [ ! -f "$file" ]; then
        echo "not in $folder: $file" >&2
        exit 1
    fi
done
if [ "$#" -ne "$(echo "$packages" | wc -l)" ]; then
    echo "more than one file for a package of $tier in $folder: $*" >&2
    exit 1
fi
case "$manager" in
apt)
    weak=""
    [ "$tier" = skwir-minimal ] && weak=--no-install-recommends
    apt-get update -q
    # shellcheck disable=SC2086 # empty, or one option
    DEBIAN_FRONTEND=noninteractive apt-get install -y -q $weak "$@"
    ;;
dnf)
    weak=""
    [ "$tier" = skwir-minimal ] && weak=--setopt=install_weak_deps=False
    # shellcheck disable=SC2086 # empty, or one option
    dnf -y -q install $weak "$@"
    ;;
pacman)
    if [ "$tier" != skwir-minimal ]; then
        pacman -S --noconfirm --needed inter-font ttf-jetbrains-mono
    fi
    pacman -U --noconfirm "$@"
    ;;
esac
