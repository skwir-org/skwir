#!/bin/sh
# A portable AppImage, and the same tree as a tarball, built on any x86-64
# Linux, including NixOS, in an Ubuntu 22.04 root of its own (ADR-052). No
# container engine or root. The build root, downloads and Cargo artifacts
# stay in target/appimage; the distributables and their checksums land in
# target/package/appimage.
# Set SKWIR_PACKAGE_OUT to select a different destination for verified outputs.
#
#     tools/package/appimage.sh [x86_64|aarch64]
#
# aarch64: arm64's, cross-built in a root of its own (ADR-171) and not
# tried here, where nothing of arm64 runs: GitHub's arm64 runners try it
# (packages.yml).
set -eu
arch="${1:-x86_64}"
case "$arch" in
x86_64|aarch64) ;;
*) echo "No AppImage for $arch: x86_64 or aarch64" >&2; exit 1 ;;
esac
case "$(uname -sm)" in
'Linux x86_64') ;;
*) echo 'AppImage packaging is available on x86-64 Linux only' >&2; exit 1 ;;
esac
for program in bwrap python3 git tar flock gzip zstd sha256sum; do
    command -v "$program" >/dev/null || { echo "$program is needed" >&2; exit 1; }
done
tree="$(cd "$(dirname "$0")/../.." && pwd)"
cache="$tree/target/appimage"
root="$cache/root"
out="$cache/candidate"
if [ "$arch" != x86_64 ]; then
    root="$cache/root-$arch"
    out="$cache/candidate-$arch"
fi
dist="${SKWIR_PACKAGE_OUT:-$tree/target/package/appimage}"
mkdir -p "$cache" "$out" "$dist"
exec 9>"$cache/build.lock"
flock -n 9 || { echo 'An AppImage build is already running' >&2; exit 1; }
python3 "$tree/tools/package/appimage/fetch.py" "$cache/downloads"
# skwird's plain build for Linux, which the tarball carries (build.sh),
# checked against skwird.lock.
python3 "$tree/tools/package/skwird.py" fetch linux "$cache/downloads" >/dev/null
if [ "$arch" != x86_64 ] && python3 -c 'import sys; sys.path.insert(0, sys.argv[1]); import skwird; sys.exit(not skwird.Lock().has(sys.argv[2]))' "$tree/tools/package" "linux-$arch"; then
    python3 "$tree/tools/package/skwird.py" fetch "linux-$arch" "$cache/downloads" >/dev/null
fi
if [ ! -d "$root" ]; then
    mkdir -p "$root"
    tar --no-same-owner -xzf "$cache/downloads/ubuntu-base.tar.gz" -C "$root" --exclude='./dev/*'
    chmod u+rwx "$root/root"
    echo 'APT::Sandbox::User "root";' > "$root/etc/apt/apt.conf.d/99skwir-sandbox"
fi
rm -f "$root/etc/resolv.conf"
cp -L /etc/resolv.conf "$root/etc/resolv.conf"
mkdir -p "$root/src" "$root/out" "$root/inputs"
# No git history, personal build paths or host toolchains enter the root.
# Preserve Cargo's artifacts separately from this fresh source snapshot.
rm -rf "${root:?}/src"
mkdir -p "$root/src"
(cd "$tree" && git ls-files -co --exclude-standard -z | tar --null -T - -cf -) |
    tar -xf - -C "$root/src"
enter() {
    entered_root="$1"
    shift
    bwrap --unshare-user --uid 0 --gid 0 --cap-add ALL --unshare-pid --share-net --die-with-parent \
        --bind "$entered_root" / --proc /proc --dev /dev --tmpfs /tmp \
        --bind "$root/src" /src \
        --ro-bind "$cache/downloads" /inputs --bind "$out" /out \
        --clearenv --setenv HOME /root --setenv LANG C.UTF-8 \
        --setenv PATH /root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
        --setenv CARGO_BUILD_JOBS "${CARGO_BUILD_JOBS:-4}" \
        --chdir /src sh -c '
            # Linux 6.7+ gives this user namespace a private registry.
            # Otherwise NixOS may intercept AppImages and try to invoke
            # its host appimage-run, which is deliberately absent here.
            # Older kernels without such a handler need no registry.
            mount -t binfmt_misc binfmt_misc /proc/sys/fs/binfmt_misc 2>/dev/null || :
            exec "$@"
        ' sh "$@"
}
enter "$root" sh tools/package/appimage/prepare.sh "$arch"
# The tarball is dated by the commit, not by the build.
enter "$root" sh tools/package/appimage/build.sh "$(git -C "$tree" log -1 --format=%ct)" "$arch"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$tree/Cargo.toml" | head -1)"
image="skwir-$version-$arch.AppImage"
tarball="skwir-$version-linux-$arch.tar.gz"
if [ "$arch" = x86_64 ]; then
# A separate root has desktop runtime packages, no compiler, development
# libraries, Nix store or host profile. Hidden build dependencies fail here.
test_root="$cache/test-root"
if [ ! -d "$test_root" ]; then
    mkdir -p "$test_root"
    tar --no-same-owner -xzf "$cache/downloads/ubuntu-base.tar.gz" -C "$test_root" --exclude='./dev/*'
    chmod u+rwx "$test_root/root"
    echo 'APT::Sandbox::User "root";' > "$test_root/etc/apt/apt.conf.d/99skwir-sandbox"
fi
rm -f "$test_root/etc/resolv.conf"
cp -L /etc/resolv.conf "$test_root/etc/resolv.conf"
mkdir -p "$test_root/src" "$test_root/out" "$test_root/inputs"
# shellcheck disable=SC2046 # one argument per runtime dependency
enter "$test_root" sh tools/package/appimage/install-deps.sh $(cat "$tree/tools/package/appimage/test-deps")
enter "$test_root" python3 tools/package/appimage/check.py "/out/$image" --film /out/check-film.mkv
enter "$test_root" python3 tools/package/appimage/check.py "/out/$tarball" --film /out/check-film.mkv \
    --skwird-archives /inputs
else
    # Nothing of arm64 runs here: what can be read of it without running
    # it is, every ELF built for arm64 (check.py runs it all where it runs,
    # on GitHub's arm64 runners).
    enter "$root" python3 tools/package/appimage/foreign.py "/out/$tarball" "$arch"
fi
# Only verified candidates replace the previous distributables.
install -m755 "$out/$image" "$dist/$image.part"
install -m644 "$out/$tarball" "$dist/$tarball.part"
for name in "$image" "$tarball"; do
    install -m644 "$out/$name.sha256" "$dist/$name.sha256.part"
    mv "$dist/$name.part" "$dist/$name"
    mv "$dist/$name.sha256.part" "$dist/$name.sha256"
done
# The same tar compressed by zstd, a quarter smaller (docs/update-patches.md,
# ADR-169): made of the tarball checked above and read back whole, so it
# holds that tarball's bytes. `--long=27` stays within the 128 MiB window
# every decoder takes by default.
packed="skwir-$version-linux-$arch.tar.zst"
gzip -dc "$dist/$tarball" | zstd -q -19 --long=27 -T0 -o "$out/$packed" -f
gz_tar="$(gzip -dc "$dist/$tarball" | sha256sum | cut -d' ' -f1)"
zst_tar="$(zstd -q -dc --long=27 "$out/$packed" | sha256sum | cut -d' ' -f1)"
[ "$gz_tar" = "$zst_tar" ] || { echo "$packed does not hold $tarball's tar" >&2; exit 1; }
(cd "$out" && sha256sum "$packed" > "$packed.sha256")
install -m644 "$out/$packed" "$dist/$packed.part"
install -m644 "$out/$packed.sha256" "$dist/$packed.sha256.part"
mv "$dist/$packed.part" "$dist/$packed"
mv "$dist/$packed.sha256.part" "$dist/$packed.sha256"
# What AppImage's updaters read (ADR-142), checked with the image.
install -m644 "$out/skwir-$arch.AppImage.zsync" "$dist/skwir-$arch.AppImage.zsync"
echo "AppImage, tarball (gzip and zstd), their checksums and the zsync file: $dist"
