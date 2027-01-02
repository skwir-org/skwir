#!/bin/sh
# The RPM packages (ADR-040, ADR-041), made on the distribution they are
# for (Fedora, openSUSE…), whose libraries they depend on: the programs
# shipped (tools/package/programs) built for shipping, PDFium and skwir's
# own fonts fetched (tools/package/pdfium.sh, fonts.py), the desktop
# entry and the metainfo merged with their translations
# (tools/package/linux/l10n.sh), then cargo-generate-rpm, from
# crates/skwir/Cargo.toml's [package.metadata.generate-rpm]: every
# package tools/package/packages names (ADR-041 amended; those merged
# since a release are obsoleted, not made again: `packages.py made rpm`),
# the `skwir` tier their base and the others its variants, each by its
# name.
#
#     tools/package/rpm.sh        # into target/generate-rpm/
#
# Needs rustup's Rust (a distribution's may be older than skwir needs),
# cargo-generate-rpm (`cargo install cargo-generate-rpm`) and what
# tools/package/linux/build-deps.fedora lists (named as Fedora names
# them). Each package's notices are the source's (tools/package/notices,
# ADR-063).
set -eu
cd "$(dirname "$0")/../.."
if ! command -v cargo-generate-rpm >/dev/null; then
    echo "cargo-generate-rpm is needed: cargo install cargo-generate-rpm" >&2
    exit 1
fi
case "$(uname -m)" in
x86_64) platform=linux-x64 ;;
aarch64) platform=linux-arm64 ;;
*) echo "no PDFium is pinned for $(uname -m)" >&2; exit 1 ;;
esac
. tools/build/order-link-env.sh
# Its helpers are named by the packages that hold them where one is
# missing (skwir_platform::packaged, ADR-041 amended).
export SKWIR_PACKAGES=linux
# shellcheck disable=SC2046 # one `-p name` per program
cargo build --locked --profile dist $(sed 's/^/-p /' tools/package/programs)
# What ships has what a start runs laid out together (ADR-128).
tools/build/link-ordered --check "${CARGO_TARGET_DIR:-target}/dist/skwir"
tools/package/pdfium.sh "$platform" target/pdfium
python3 tools/package/fonts.py target/fonts
# The desktop entry and the metainfo in every language translated
# (ADR-139), merged where the package's assets take them.
tools/package/linux/l10n.sh merge target/l10n
# What the desktop says as it asks for the password the package helper
# needs (ADR-183), for the folder this package has it in.
tools/package/linux/l10n.sh policy /usr/libexec/skwir \
    target/l10n/polkit/libexec/org.skwir.skwir.packages.policy
cargo generate-rpm -p crates/skwir --profile dist
for variant in $(python3 tools/package/packages.py made rpm | grep -vx skwir); do
    cargo generate-rpm -p crates/skwir --profile dist --variant "$variant"
done
