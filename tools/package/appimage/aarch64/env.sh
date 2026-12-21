# Sourced in the arm64 build root (build.sh, gstreamer.py's and heif.py's
# callers): what builds for arm64 there, Rust, Meson and CMake alike, and
# where its libraries are (Debian's multiarch folder, then the prefixes
# built here, which put theirs first).
t=aarch64_unknown_linux_gnu
export CARGO_BUILD_TARGET=aarch64-unknown-linux-gnu
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
export CC_$t=aarch64-linux-gnu-gcc CXX_$t=aarch64-linux-gnu-g++ AR_$t=aarch64-linux-gnu-ar
export BINDGEN_EXTRA_CLANG_ARGS_$t=--target=aarch64-linux-gnu
# What a build runs through make for itself links with `$(LD)` (MuPDF's
# fonts, made objects by `ld -r -b binary`): arm64's, or they are x86-64's.
export LD=aarch64-linux-gnu-ld
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR=/opt/skwir-heif/lib/pkgconfig:/opt/skwir-gstreamer/lib/pkgconfig:/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig
export SKWIR_MESON_CROSS=/src/tools/package/appimage/aarch64/meson-cross.ini
export SKWIR_CMAKE_TOOLCHAIN=/src/tools/package/appimage/aarch64/toolchain.cmake
unset t
