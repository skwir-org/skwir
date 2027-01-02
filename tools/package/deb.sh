#!/bin/sh
# Debian's and Ubuntu's packages (ADR-040, ADR-041), made on the
# distribution they are for, whose libraries they depend on: the programs
# shipped (tools/package/programs) built for shipping, PDFium and skwir's
# own fonts fetched (tools/package/pdfium.sh, fonts.py), the desktop
# entry and the metainfo merged with their translations
# (tools/package/linux/l10n.sh), then cargo-deb, from
# crates/skwir/Cargo.toml's
# [package.metadata.deb]: every package tools/package/packages names
# (ADR-041 amended), and those merged since a release made again, empty
# (`packages.py made deb`), the `skwir` tier their base and the others its
# variants, each by its name.
#
#     tools/package/deb.sh        # into target/debian/
#
# Made on Ubuntu, a package's revision names the release
# (skwir_0.1.0-1ubuntu24.04_amd64.deb), so Ubuntu's are named apart from
# Debian's (skwir_0.1.0-1_amd64.deb) in a release.
#
# Needs rustup's Rust (a distribution's may be older than skwir needs),
# cargo-deb (`cargo install cargo-deb`) and what
# tools/package/linux/build-deps.debian lists. Each package's notices are
# the source's (tools/package/notices, ADR-063).
set -eu
cd "$(dirname "$0")/../.."
if ! command -v cargo-deb >/dev/null; then
    echo "cargo-deb is needed: cargo install cargo-deb" >&2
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
tools/package/linux/l10n.sh policy /usr/lib/skwir \
    target/l10n/polkit/lib/org.skwir.skwir.packages.policy
revision=1
if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091 # the system's, read where it runs
    os="$(. /etc/os-release && echo "${ID:-}:${VERSION_ID:-}")"
    case "$os" in
    ubuntu:?*) revision="1ubuntu${os#ubuntu:}" ;;
    esac
fi
cargo deb --locked -p skwir --no-build --deb-revision "$revision"
for variant in $(python3 tools/package/packages.py made deb | grep -vx skwir); do
    cargo deb --locked -p skwir --no-build --deb-revision "$revision" --variant "$variant"
done
