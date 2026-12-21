#!/bin/sh
# In the Ubuntu root: compile, stage, bundle and verify before publishing.
#
#     tools/package/appimage/build.sh <source date, seconds since 1970> [x86_64|aarch64]
#
# aarch64: arm64's, cross-built in this x86-64 root (ADR-171), where none
# of it runs: no film made, no layout checked, no skwird unless its
# release publishes one.
set -eu
source_date="$1"
arch="${2:-x86_64}"
export CARGO_TARGET_DIR=/build/target
export CARGO_INCREMENTAL=0
export SKWIR_ARCH="$arch"
dist="$CARGO_TARGET_DIR/dist"
pdfium=linux-x64
if [ "$arch" = aarch64 ]; then
    . tools/package/appimage/aarch64/env.sh
    export CARGO_TARGET_DIR=/build/target-aarch64
    dist="$CARGO_TARGET_DIR/aarch64-unknown-linux-gnu/dist"
    pdfium=linux-arm64
fi
export SKWIR_DIST="$dist"
python3 tools/package/appimage/gstreamer.py
python3 tools/package/appimage/heif.py
# skwird, for the tarball alone: its release's plain build for Linux,
# made in an Ubuntu 22.04 root as skwir is made here, from its archive in
# /inputs, which appimage.sh fetched and skwird.py checks against
# tools/package/skwird.lock again: the program, its licences and its
# notices as the archive holds them. The folder holds nothing else, so it
# is made anew: the root outlives each build, and what an earlier way of
# carrying skwird left there (0.2.0's source and its build, 136 MB) would
# stay for good.
rm -rf /build/skwird
skwird_kind=linux
[ "$arch" = x86_64 ] || skwird_kind="linux-$arch"
if python3 -c 'import sys; sys.path.insert(0, "tools/package"); import skwird; sys.exit(not skwird.Lock().has(sys.argv[1]))' "$skwird_kind"; then
    python3 tools/package/skwird.py "$skwird_kind" /build/skwird --downloads /inputs
else
    echo "skwird.lock pins no skwird for $arch: its tarball carries none"
fi
if [ "$arch" = x86_64 ]; then
    # A film for the bundle's check (check.py's check_film), made by the
    # GStreamer built here: twelve seconds of VP8 and Vorbis in Matroska.
    # (arm64's is made where it is tried, by that machine's GStreamer.)
    /opt/skwir-gstreamer/bin/gst-launch-1.0 -q \
        videotestsrc num-buffers=360 ! video/x-raw,width=320,height=240,framerate=30/1 ! vp8enc deadline=1 ! queue ! mux. \
        audiotestsrc num-buffers=360 samplesperbuffer=1600 ! audio/x-raw,rate=48000,channels=2 ! audioconvert ! vorbisenc ! queue ! mux. \
        matroskamux name=mux ! filesink location=/out/check-film.mkv
fi
. tools/build/order-link-env.sh
# SQLite built in: Ubuntu 22.04's is older than rusqlite needs, and the
# systems the AppImage runs on may be as old (ADR-022).
# shellcheck disable=SC2046 # the shared list is one package per line
# Every program, but those it leaves out (tools/package/appimage/left-out).
# The HEIF helper links the libheif built here (heif.py), not Jammy's: its
# folder is searched before the system's (crates/heif-worker/build.rs).
SKWIR_HEIF_LIB=/opt/skwir-heif/lib \
cargo build --locked --profile dist --features skwir/bundled-sqlite \
    $(grep -vxF -f tools/package/appimage/left-out tools/package/programs | sed 's/^/-p /')
# What ships has what a start runs laid out together (ADR-128), on x86-64,
# the one architecture it is laid out for.
if [ "$arch" = x86_64 ]; then
    tools/build/link-ordered --check "$dist/skwir"
fi
tools/package/pdfium.sh "$pdfium" target/pdfium
python3 tools/package/fonts.py target/fonts
for tool in linuxdeploy appimagetool; do
    rm -rf "/opt/$tool"
    mkdir -p "/opt/$tool"
    (cd "/opt/$tool" && "/inputs/$tool.AppImage" --appimage-extract >/dev/null)
done
python3 tools/package/appimage/stage.py
rm -f /build/AppDir/AppRun
install -m755 tools/package/appimage/AppRun /build/AppDir/AppRun
desktop-file-validate /build/AppDir/usr/share/applications/org.skwir.skwir.desktop
desktop-file-validate /build/AppDir/usr/share/applications/org.skwir.skwir.view.desktop
tools/package/linux/l10n.sh installed /build/AppDir/usr/share
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
site="$(sed -n 's/^homepage = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
image="/build/skwir-$version-$arch.AppImage"
# What AppImage's updaters read (ADR-142): the image says where the latest
# release's zsync file is, on skwir.org, which sends it on to the release
# (its `/latest/` redirect); that file, named without a version, says
# where this image is, by an address of its own (`/files/`), never
# relative to a redirect.
zsync="skwir-$arch.AppImage.zsync"
ARCH="$arch" /opt/appimagetool/squashfs-root/AppRun \
    --runtime-file "/inputs/runtime-$arch" -u "zsync|$site/latest/$zsync" /build/AppDir "$image"
# appimagetool's own zsync file, named after the image, relative: not
# what the update information names.
rm -f "$image.zsync" "./$(basename "$image").zsync"
zsyncmake -u "$site/files/v$version/$(basename "$image")" -o "/build/$zsync" "$image"
# The same usr tree as a tarball, for a system without FUSE or a folder
# of the user's choosing: the program at its top, and `skw` beside it,
# none of the AppImage's own files, and skwird beside skwir, which the
# AppImage never carries (ADR-052). Names sorted, owned by root and dated
# by the source, so the archive depends on the tree alone.
tarball="skwir-$version-linux-$arch"
rm -rf /build/tarball
mkdir -p "/build/tarball/$tarball"
cp -al /build/AppDir/usr "/build/tarball/$tarball/usr"
# How the copy came (ADR-142): the tarball's own word, not the
# AppImage's, which the link would share.
rm "/build/tarball/$tarball/usr/share/skwir/channel"
install -m644 tools/package/channel/tarball "/build/tarball/$tarball/usr/share/skwir/channel"
# New files beside the AppImage's, never written into those the link
# shares with it.
if [ -f /build/skwird/skwird ]; then
    install -m755 /build/skwird/skwird "/build/tarball/$tarball/usr/bin/skwird"
    cp -R /build/skwird/licenses/skwird "/build/tarball/$tarball/usr/share/licenses/"
fi
ln -s usr/bin/skwir "/build/tarball/$tarball/skwir"
# Started under this name, skwir is `skwir view` (ADR-151).
ln -s usr/bin/skwir "/build/tarball/$tarball/skw"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$source_date" \
    -C /build/tarball -cf - "$tarball" | gzip -n > "/build/$tarball.tar.gz"
# The caller checks these in a separate runtime-only root.
install -m755 "$image" "/out/$(basename "$image")"
install -m644 "/build/$tarball.tar.gz" "/out/$tarball.tar.gz"
install -m644 "/build/$zsync" "/out/$zsync"
for artifact in "$(basename "$image")" "$tarball.tar.gz"; do
    (cd /out && sha256sum "$artifact" > "$artifact.sha256")
done
