#!/bin/sh
# Run inside the arm64 build root, by prepare.sh, after its own packages
# (ADR-171): the root stays Ubuntu 22.04 for x86-64, and arm64's
# libraries are installed beside its own (Debian's multiarch), from
# Ubuntu's ports archive, with a cross compiler and Rust's arm64 target.
# Nothing of arm64 runs here: what is built is tried on GitHub's arm64
# runners (packages.yml).
set -eu
if [ ! -f /etc/apt/sources.list.d/arm64-ports.list ]; then
    sed -i -E 's/^deb (http)/deb [arch=amd64] \1/' /etc/apt/sources.list
    for suite in jammy jammy-updates jammy-security; do
        echo "deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports/ $suite main restricted universe multiverse"
    done > /etc/apt/sources.list.d/arm64-ports.list
    dpkg --add-architecture arm64
fi
# The development libraries both lists name, and what arm64's AppImage
# carries or links that no development package brings, for arm64.
# shellcheck disable=SC2046 # one argument per dependency
sh tools/package/appimage/install-deps.sh crossbuild-essential-arm64 \
    $({ cat tools/package/linux/build-deps.debian tools/package/appimage/build-deps \
          | grep -E '^lib.*-dev$|^zlib1g-dev$' | grep -vx libclang-dev
        cat tools/package/appimage/aarch64/build-deps; } | sed 's/$/:arm64/')
channel="$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)"
rustup target add --toolchain "$channel" aarch64-unknown-linux-gnu
