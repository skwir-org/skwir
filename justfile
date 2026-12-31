# skwir task runner. Run `just` to list recipes.

default:
    @just --list

# Cheap routine CI: workspace formatting, core/API contracts and release tooling.
ci-check: release-tools-check
    cargo fmt --all --check
    cargo clippy --locked -p skwir-core -p skwir-plugin-api --all-targets -- -D warnings
    cargo nextest run --locked -p skwir-core -p skwir-plugin-api --no-tests=pass

# Each check timed, the likeliest to stop first; passed on a clean tree, a
# stamp of its commit, which release-build takes (target/release-checks). A
# tag checks its metadata first; `--list` says the order, and whether a
# stamp counts for HEAD.
# All required checks before packaging a release (ADR-053).
release-check *args:
    python3 tools/release/release.py check {{args}}

# Formatting and catalogs, advisories, notices, the release's tools, in
# minutes, before the hour of the rest (a tag: its metadata too).
# release-check's first checks alone, needing no build; no stamp.
release-preflight *tag:
    python3 tools/release/release.py check --first {{tag}}

# GitHub's full checks of HEAD, pushed over HTTPS to check/rehearse-<hash>
# (`--local`: not), and release-check here, which stamps HEAD for
# release-build; a tag: its metadata first. Waits for no run on GitHub.
# Rehearse a release on its commit: GitHub's full checks and release-check.
release-rehearse *args:
    python3 tools/release/release.py rehearse {{args}}

# Exercise release validation, isolated staging and draft uploads with fake tools.
release-tools-check:
    python3 -B -m unittest discover -s tools/release -p 'test_*.py'
    python3 -B -m unittest discover -s tools/build -p 'test_*.py'
    python3 -B -m unittest discover -s tools/words -p 'test_*.py'
    python3 -B -m unittest discover -s tools/package -p 'test_*.py'
    python3 -B -m unittest discover -s tools/deny -p 'test_*.py'

# Check that tag, crates, package metadata and dated release notes agree.
release-metadata tag:
    python3 tools/release/release.py metadata {{quote(tag)}}

# Make the keys that sign each release's SHA256SUMS (ADR-170), once: their
# private halves, encrypted, outside the source; their public halves added
# to tools/release/release-keys.txt, to commit.
release-keys *args:
    python3 tools/release/release.py keys {{args}}

# Check a clean tagged source, build/install-test Linux packages, stage one bundle.
release-build tag:
    python3 tools/release/release.py build {{quote(tag)}}

# The patches from the last five releases' tarballs to this one's, and
# update.json (docs/update-patches.md, ADR-169), into OUT: release-build's
# step after the packages, which downloads those tarballs once.
update-patches tarball packed out:
    python3 tools/release/patches.py {{quote(tarball)}} {{quote(packed)}} {{quote(out)}}

# Recheck an existing local bundle's identity, asset set and checksums.
release-verify tag:
    python3 tools/release/release.py verify {{quote(tag)}}

# Create/update a GitHub draft from a verified bundle; never publish it.
release-upload tag:
    python3 tools/release/release.py upload {{quote(tag)}}

# Build the default members (no native workers; see the root Cargo.toml).
build:
    cargo build
    tools/build/prune.py record build --quiet

# Build the optional native workers (Poppler, MuPDF, DjVuLibre, libheif, GStreamer, libarchive).
workers:
    cargo build -p skwir-poppler-worker -p skwir-mupdf-worker -p skwir-djvulibre-worker -p skwir-heif-worker -p skwir-media-worker -p skwir-archive-worker

# Build everything, native workers included.
build-all:
    cargo build --workspace

# Build what is shipped: skwir and every helper, without debug info, into
# target/dist (the `dist` profile). Helpers sit beside skwir, where it finds them.
dist:
    . tools/build/order-link-env.sh && cargo build --profile dist $(sed 's/^/-p /' tools/package/programs)

# Build the plugins from outside skwir this workspace holds as WebAssembly
# modules, into target/plugins (ADR-046): SKWIR_PLUGIN_PATH=$PWD/target/plugins.
plugins:
    tools/plugins/build.sh

# Run the tests of the default members.
test:
    cargo nextest run --no-tests=pass
    tools/build/prune.py record test --quiet
    tools/build/prune.py --if-below 40G --quiet

# Since BASE (HEAD: the working tree, new files included), the crates a
# change touched and the members depending on them (tools/build/changed.py),
# their tests built and run alone, args to nextest; nothing recorded for
# prune, `just test` staying the whole run and the gate.
# Run the tests of the crates a change reaches (narrower than `test`).
test-changed base="HEAD" *args:
    #!/usr/bin/env bash
    set -euo pipefail
    crates=$(tools/build/changed.py {{base}})
    if [ -z "$crates" ]; then echo "test-changed: no crate reached since {{base}}"; exit 0; fi
    echo "test-changed: $(echo $crates | wc -w) crates"
    cargo nextest run --no-tests=pass $(printf -- '-p %s ' $crates) {{args}}

# Run every test, native workers included (full release gate and manual CI);
# args go to nextest (`--no-fail-fast`). The terminal's PowerShell test runs
# with pwsh from the flake's nixpkgs, for this run alone, and fails without it.
test-all *args:
    PATH="$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#powershell)/bin:$PATH" \
        SKWIR_TEST_PWSH=required cargo nextest run --workspace --no-tests=pass {{args}}

# What smoke, a11y-check and frames-check run, a step of its own in
# release-check, timed apart.
# The release build of skwir, and of the helper whose diagrams a11y-check
# hears.
build-release:
    cargo build --release -p skwir -p skwir-mermaid-worker

# The real window on an X display of its own, driven by a script and checked
# on disk (tools/test/smoke.py): Xvfb and Mesa's software Vulkan come from
# the flake's nixpkgs, so no display or GPU is needed.
smoke:
    cargo build --release -p skwir
    tools/test/smoke.py \
        --xvfb "$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#xorg.xorgserver)/bin/Xvfb" \
        --icd "$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json"

# What a screen reader hears of the real window (tools/test/a11y.py): a
# display, a session bus and the AT-SPI registry of its own, keys pressed,
# the window's accessibility tree read back. Every tool from the flake's
# nixpkgs. `just a11y-check --skwir target/debug/skwir` checks a debug build,
# its diagrams heard where the Mermaid helper was built beside it.
a11y-check *args:
    #!/usr/bin/env bash
    set -euo pipefail
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1"; }
    case " {{args}} " in *" --skwir "*) ;; *) cargo build --release -p skwir -p skwir-mermaid-worker ;; esac
    atspi=$(nixpkgs at-spi2-core)
    python=$(python3 -c 'import sys; print(f"python{sys.version_info[0]}.{sys.version_info[1]}")')
    export PYTHONPATH="$(nixpkgs python3Packages.pygobject3)/lib/$python/site-packages"
    export GI_TYPELIB_PATH="$atspi/lib/girepository-1.0:$(nixpkgs glib.out)/lib/girepository-1.0:$(nixpkgs gobject-introspection.out)/lib/girepository-1.0"
    # A type database where no data folder holds one (a CI runner's dev
    # shell): the window's files are typed, and grouped by kind.
    types=$(sh tools/test/types.sh "$HOME/.cache/skwir-tests/xdg")
    [ -z "$types" ] || export XDG_DATA_DIRS="${XDG_DATA_DIRS:-/usr/local/share:/usr/share}:$types"
    tools/test/a11y.py \
        --xvfb "$(nixpkgs xorg.xorgserver)/bin/Xvfb" \
        --icd "$(nixpkgs mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json" \
        --atspi "$atspi" --dbus "$(nixpkgs dbus.out)" \
        --xdotool "$(nixpkgs xdotool)/bin/xdotool" {{args}}

# What each frame of the real window draws, step by step
# (tools/test/frames.py): a window changes in one frame, never through a
# state between two (no empty preview, no other file, pane and preview
# together, nothing read again, no row without its icon), and the look a
# desktop prefers drawn from the first frame; a display, a session bus and
# a settings portal of its own, and no skwird (its searches walk, as on a
# machine without it; `skwird-check` checks an engine's). `--only <words>`
# runs some, `--pass plain|slow` one pass, `--seed N` a slow pass's delays
# again, `--report` fails none.
# Each frame of the real window, step by step, as it comes and with slow workers.
frames-check *args:
    #!/usr/bin/env bash
    set -euo pipefail
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1"; }
    case " {{args}} " in *" --skwir "*) ;; *) cargo build --release -p skwir ;; esac
    python=$(python3 -c 'import sys; print(f"python{sys.version_info[0]}.{sys.version_info[1]}")')
    export PYTHONPATH="$(nixpkgs python3Packages.pygobject3)/lib/$python/site-packages"
    export GI_TYPELIB_PATH="$(nixpkgs glib.out)/lib/girepository-1.0:$(nixpkgs gobject-introspection.out)/lib/girepository-1.0"
    types=$(sh tools/test/types.sh "$HOME/.cache/skwir-tests/xdg")
    [ -z "$types" ] || export XDG_DATA_DIRS="${XDG_DATA_DIRS:-/usr/local/share:/usr/share}:$types"
    tools/test/frames.py \
        --xvfb "$(nixpkgs xorg.xorgserver)/bin/Xvfb" \
        --icd "$(nixpkgs mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json" \
        --dbus "$(nixpkgs dbus.out)" \
        --xdotool "$(nixpkgs xdotool)/bin/xdotool" {{args}}

# skwird's plugin against a real engine (ADR-150, 11): its tests, each
# starting an engine on a fixture of its own (crates/skwir/tests/skwird_engine.rs),
# then a search in the release window heard over AT-SPI
# (tools/test/skwird_window.py). `SKWIRD` names skwird's program, else the
# PATH's; with none, it fails. Nothing of the user's is read.
skwird-check *args:
    #!/usr/bin/env bash
    set -euo pipefail
    skwird="${SKWIRD:-$(command -v skwird || true)}"
    if [ -z "$skwird" ] || [ ! -x "$skwird" ]; then
        echo "skwird-check: no skwird: install it, or name its program in SKWIRD" >&2
        exit 1
    fi
    export SKWIRD="$(realpath "$skwird")"
    cargo nextest run -p skwir --test skwird_engine --run-ignored only
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1"; }
    case " {{args}} " in *" --skwir "*) ;; *) cargo build --release -p skwir ;; esac
    atspi=$(nixpkgs at-spi2-core)
    python=$(python3 -c 'import sys; print(f"python{sys.version_info[0]}.{sys.version_info[1]}")')
    export PYTHONPATH="$(nixpkgs python3Packages.pygobject3)/lib/$python/site-packages"
    export GI_TYPELIB_PATH="$atspi/lib/girepository-1.0:$(nixpkgs glib.out)/lib/girepository-1.0:$(nixpkgs gobject-introspection.out)/lib/girepository-1.0"
    tools/test/skwird_window.py \
        --xvfb "$(nixpkgs xorg.xorgserver)/bin/Xvfb" \
        --icd "$(nixpkgs mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json" \
        --atspi "$atspi" --dbus "$(nixpkgs dbus.out)" \
        --xdotool "$(nixpkgs xdotool)/bin/xdotool" --skwird "$SKWIRD" {{args}}

# Run after the window changes, and look at docs/images/ before committing
# (tools/screenshots/readme.py: an X display of its own, synthetic files).
# Make the README's screenshots again, light and dark.
screenshots *args:
    cargo build --release -p skwir
    tools/screenshots/readme.py {{args}}

# Exercise real Poppler with synthetic text, geometry and navigation fixtures.
poppler-check:
    cargo build -p skwir-poppler-worker
    python3 tools/pdf/check.py --engine poppler --worker target/debug/skwir-poppler-worker

# Exercise MuPDF with the same synthetic fixtures (its first build compiles MuPDF).
mupdf-check:
    cargo build -p skwir-mupdf-worker
    python3 tools/pdf/check.py --engine mupdf --worker target/debug/skwir-mupdf-worker

# Exercise both DjVu readers, DjVuLibre and djvu-rs, with the same synthetic
# documents, made by DjVuLibre's own tools (ADR-061).
djvu-check:
    cargo build -p skwir-djvulibre-worker -p skwir-djvu-worker
    python3 tools/djvu/check.py --engine djvulibre --worker target/debug/skwir-djvulibre-worker
    python3 tools/djvu/check.py --engine djvu-rs --worker target/debug/skwir-djvu-worker

# Remote folders (ADR-077) against servers of rclone's on this machine,
# mounted for real: rclone, sshfs, and a GVfs and a KIO (kio-fuse, ADR-081) of
# the test's own, each on a bus of its own, taken from the flake's nixpkgs
# (never the session's); OpenSSH's own server and Samba run as the user, for
# copies through rsync (ADR-078) and SMB. The tests skip what is missing when
# run alone. Then GVfs's NFS and AFP, whose servers run as root, in namespaces
# of their own (tools/test/gvfs-nfs-afp.sh); GVfs's AFC against a stand-in
# iPhone (tools/test/gvfs-afc.sh); servers found nearby on a network of the
# test's own (tools/test/nearby.sh, ADR-084); and passwords in keyrings of the
# tests' own (ADR-082): GNOME Keyring, unlocked and locked behind its prompt,
# and KeePassXC.
remote-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tools=$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#sshfs nixpkgs#gvfs nixpkgs#rclone 'nixpkgs#glib^bin' nixpkgs#openssh nixpkgs#rsync nixpkgs#kdePackages.kio-fuse nixpkgs#kdePackages.kio nixpkgs#kdePackages.kio-extras nixpkgs#kdePackages.kde-cli-tools nixpkgs#samba nixpkgs#uid_wrapper nixpkgs#nss_wrapper)
    out() { grep -E "/[a-z0-9]{32}-$1-[0-9.]+(p[0-9]+)?(-bin)?$" <<< "$tools" | head -1; }
    export PATH="$(out sshfs-fuse)/bin:$(out rclone)/bin:$(out glib)/bin:$(out openssh)/bin:$(out rsync)/bin:$(out kde-cli-tools)/bin:$PATH"
    export SKWIR_TEST_GVFS="$(out gvfs)"
    export SKWIR_TEST_KIO="$(out kio-fuse):$(out kio):$(out kio-extras)"
    # Samba run as the user, believing it is root (ADR-082's SMB tests).
    export SKWIR_TEST_SAMBA="$(out samba):$(out uid_wrapper):$(out nss_wrapper)"
    # Every part runs, whichever failed before it, and the failing ones are
    # named at the end: a part stopping the rest hid a stale test of Nearby
    # for a week (2026-11-27).
    failed=()
    part() { local name=$1; shift; echo "== $name"; "$@" || failed+=("$name"); }
    part "tests" cargo nextest run -p skwir -p skwir-plugin-remote --no-fail-fast \
        -E 'binary(remote_folders) | binary(remote_configs) | package(skwir-plugin-remote)'
    binary=$(cargo nextest list -p skwir -p skwir-plugin-remote -E 'binary(remote_folders)' \
        --message-format json | python3 -c 'import json, sys; print(json.load(sys.stdin)["rust-suites"]["skwir::remote_folders"]["binary-path"])')
    part "NFS and AFP" tools/test/gvfs-nfs-afp.sh "$binary"
    part "AFC" tools/test/gvfs-afc.sh "$binary"
    # Servers found nearby, on a network of the test's own (ADR-084).
    part "Nearby" tools/test/nearby.sh "$binary"
    # Servers' passwords, and the secrets of Settings' records given back
    # when a record is not kept, in a keyring of the tests' own (ADR-082).
    keyring=$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#gnome-keyring)
    part "gnome-keyring" env PATH="$keyring/bin:$PATH" tools/test/private-keyring.sh cargo nextest run \
        -p skwir-platform -p skwir-plugin-remote -p skwir-ui --run-ignored only \
        -E 'test(secret) | test(password) | test(passphrase)'
    # The same against KeePassXC's Secret Service, and a keyring locked
    # whose own prompt asks to unlock it, each on a display of its own.
    part "KeePassXC" tools/test/keepassxc-keyring.sh cargo nextest run \
        -p skwir-platform -p skwir-plugin-remote --run-ignored only \
        -E 'test(secret) | test(password) | test(passphrase)'
    part "a locked keyring" tools/test/locked-keyring.sh cargo nextest run \
        -p skwir-platform -p skwir-plugin-remote --run-ignored only \
        -E 'test(locked_keyring)' -j 1
    if [ "${#failed[@]}" -gt 0 ]; then
        echo "remote-check failed: ${failed[*]}" >&2
        exit 1
    fi
    echo "remote-check passed: every part"

# A phone over MTP, then as a camera over gPhoto2, through a GVfs of the
# test's own (tools/test/gvfs-mtp.sh): run on purpose alone, it writes to the
# phone plugged in (unlocked, in file transfer mode), in a folder of its own
# that it removes after, each way.
mtp-check:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo nextest list -p skwir -E 'binary(remote_folders)' > /dev/null
    binary=$(cargo nextest list -p skwir -E 'binary(remote_folders)' \
        --message-format json | python3 -c 'import json, sys; print(json.load(sys.stdin)["rust-suites"]["skwir::remote_folders"]["binary-path"])')
    cargo build -p skwir-kmtp-worker
    tools/test/gvfs-mtp.sh "$binary" target/debug/skwir-kmtp-worker

# Notes synced through the tools the guide names, on this machine alone, with
# made-up files: Syncthing (told to nobody), git, and rclone over WebDAV.
notes-sync-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tools=$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' nixpkgs#syncthing nixpkgs#rclone nixpkgs#git)
    for tool in $tools; do [ -d "$tool/bin" ] && PATH="$tool/bin:$PATH"; done
    export PATH
    cargo nextest run -p skwir-plugin-notes-sync --run-ignored only -E 'test(through_)'

# Exercise GStreamer playback using a synthetic two-track video and subtitles.
media-check:
    cargo build -p skwir-media-worker
    python3 tools/media/check.py

# Exercise audio and archive helpers against generated inputs outside the repo.
previews-check:
    cargo build -p skwir-media-worker -p skwir-archive-worker
    python3 tools/previews/check.py --temporary

# Run the vendored gpui crates' tests that cover our patches, on a copy of
# vendor/zed (`just gpui-check gpui_wgpu`: one crate; the atlas's and the
# renderer's tests need a wgpu adapter, lavapipe will do).
gpui-check *args:
    python3 tools/gpui/check.py {{args}}

# Run gpui_windows's tests of our patches under Wine, its Direct3D 11 on
# Mesa on an X display of its own (args go to the test binary).
gpui-check-windows *args:
    tools/gpui/check-windows.sh {{args}}

# Lint: rustfmt check + clippy with warnings as errors (default members),
# and each crate's English catalog as its code says it (ADR-139).
lint:
    cargo fmt --all -- --check
    tools/words/extract.py --check
    cargo clippy --all-targets -- -D warnings
    tools/build/prune.py record clippy --quiet
    tools/build/prune.py --if-below 40G --quiet

# Formatting and the catalogs whole (quick), clippy for the crates a change
# reaches since BASE (HEAD), as `test-changed` finds them.
# Lint what a change reaches (narrower than `lint`).
lint-changed base="HEAD":
    #!/usr/bin/env bash
    set -euo pipefail
    cargo fmt --all -- --check
    tools/words/extract.py --check
    crates=$(tools/build/changed.py {{base}})
    if [ -z "$crates" ]; then echo "lint-changed: no crate reached since {{base}}"; exit 0; fi
    echo "lint-changed: $(echo $crates | wc -w) crates"
    cargo clippy $(printf -- '-p %s ' $crates) --all-targets -- -D warnings

# Each crate's English catalog (l10n/en.ftl), made from its words! calls, and
# the catalogs shipped with how much of each language they say (ADR-139,
# 13): `--check` fails where one is behind, `--release` also where a
# language offered as reviewed (tools/words/offered, no `draft`) is under
# 75% reviewed, or one offered as a draft is short of the draft's bar.
words *args:
    tools/words/extract.py {{args}}

# What no build of the workspace uses any more, out of target/debug: units
# of other dependencies or features, split debug info no artifact names,
# old incremental sessions (`--dry-run` says what would go). `just build`,
# `test` and `lint` note what they use; `test` and `lint` prune by
# themselves under 40 GB free.
prune *args:
    tools/build/prune.py {{args}}

# The dependencies against deny.toml: their licences, known advisories
# (read from RustSec's database, fetched), and where they come from (CI);
# the crates patched in by path or from git, which cargo-deny passes over,
# against the advisories as the releases they stand for.
deny:
    cargo deny check
    python3 tools/deny/vendored.py

# Lint everything, native workers and the Windows and macOS builds included (CI).
lint-all: lint-text clippy-all check-cross

# The formatting, and each crate's catalogs as its code says them with the
# languages offered (ADR-139, `words --release`); release-check runs it first.
# What lint-all checks without building.
lint-text:
    cargo fmt --all -- --check
    tools/words/extract.py --release

# Clippy on every crate, native workers included, warnings as errors.
clippy-all:
    cargo clippy --workspace --all-targets -- -D warnings

# Phase 5 (ADR-035): Zig is the C compiler of these builds, `target/cross`
# their build directory (not incremental: checks, rarely rebuilt in a loop,
# whose caches only fill the disk), and nothing is run. On macOS skwir-ui
# and skwir are left out: gpui's Metal backend generates its bindings from
# Apple's SDK.

# Compile and lint the Windows and macOS builds from Linux.
check-cross: check-windows check-macos

# Compile and lint the Windows build (default members, and the archive and media helpers, which its package carries; tests included).
check-windows:
    CARGO_TARGET_DIR=target/cross CARGO_INCREMENTAL=0 cargo-zigbuild clippy --target x86_64-pc-windows-gnu --all-targets --workspace --exclude skwir-poppler-worker --exclude skwir-mupdf-worker --exclude skwir-djvulibre-worker --exclude skwir-media-worker -- -D warnings
    tools/cross/clippy-media.sh x86_64-pc-windows-gnu

# xmac (the flake's `.#macos` shell) downloads the SDK from Apple's servers
# into ~/.local/share/skwir-build/macos-sdk; it is never committed or
# shipped. It is under Apple's licence, which xmac shows and asks you to
# accept (or pass --accept-license yourself; `xmac license` prints it in
# full). Arguments go to `xmac splat` (`--arch arm64`). The SDK is 26.5
# unless `--sdk` says another: LLVM's linker (21 to 23) cannot read 27's
# stubs, which name an architecture it does not know (arm64e.x1).
# Apple's macOS SDK, for building for macOS from Linux (you accept Apple's licence).
macos-sdk *args:
    nix develop '{{justfile_directory()}}#macos' --command sh -c 'case " $* " in *" --sdk "*) ;; *) set -- --sdk 26.5 "$@" ;; esac; xmac splat --output "${XDG_DATA_HOME:-$HOME/.local/share}/skwir-build/macos-sdk" "$@"' xmac {{args}}

# Compile and lint the macOS build, but for the crates built on gpui; the media helper against GStreamer's macOS build (fetched and kept once).
check-macos:
    CARGO_TARGET_DIR=target/cross CARGO_INCREMENTAL=0 cargo-zigbuild clippy --target aarch64-apple-darwin --all-targets --workspace --exclude skwir-ui --exclude skwir --exclude skwir-poppler-worker --exclude skwir-mupdf-worker --exclude skwir-djvulibre-worker --exclude skwir-media-worker -- -D warnings
    tools/cross/clippy-media.sh aarch64-apple-darwin

# Run the Windows build's tests under Wine (args go to nextest: `-p skwir-core`); none, every crate's, one at a time from one build.
test-windows *args:
    tools/cross/test-windows.sh {{args}}

# The Nix package (ADR-124): skwir and the helpers its flags keep, from the
# git tree; `variant` is default, base (`minimal` its old name) or full.
package-nix variant="default":
    nix build "git+file://{{justfile_directory()}}#{{variant}}"

# What the Nix package's variants hold (tools/package/nix/check.sh): built
# from scratch, so a release step rather than a routine check.
package-nix-check *variants:
    tools/package/nix/check.sh {{variants}}

# The notices of the crates each package's programs link, into
# tools/package/notices, kept with the source for the packages to copy
# (ADR-063): made again when a dependency, or what a package ships,
# changes. cargo-about, every platform's crates read offline. skwird's are
# its release's own, carried from its archives (tools/package/skwird.py).
notices:
    tools/package/notices.py

# Whether tools/package/notices is what the crates say now (release-check).
notices-check:
    tools/package/notices.py --check

# Debian's and Ubuntu's package, made on the distribution it is for
# (ADR-040), into target/debian.
package-deb:
    tools/package/deb.sh

# The RPM package, made on Fedora or the distribution it is for (ADR-040),
# into target/generate-rpm.
package-rpm:
    tools/package/rpm.sh

# The AUR packages (ADR-040): skwir, skwir-bin and skwir-git, each .SRCINFO
# beside its PKGBUILD, which the AUR wants with it (makepkg, from pacman in
# the Linux Nix shell).
package-aur:
    cd tools/package/aur && makepkg --printsrcinfo > .SRCINFO
    cd tools/package/aur/skwir-bin && makepkg --printsrcinfo > .SRCINFO
    cd tools/package/aur/skwir-git && makepkg --printsrcinfo > .SRCINFO

# The desktop entry's and metainfo's translations: check them, or `update` after their English changed.
package-l10n action="check":
    tools/package/linux/l10n.sh {{action}}

# Prepare a verified release's PKGBUILDs and .SRCINFOs, and the install scripts
# they name, in separate AUR checkouts, one per package base (cloned over SSH:
# requires the AUR SSH key already).
aur-prepare tag:
    python3 tools/release/aur.py prepare {{quote(tag)}}

# Commit and push the reviewed files from aur-prepare (requires an AUR SSH key).
aur-publish tag:
    python3 tools/release/aur.py publish {{quote(tag)}}

# gpg asks for the repositories' key's passphrase; the packages stay the
# release's, which the site's redirects reach; publishing is deploying the
# site, after the release is. Into skwir-site's static folder by default:
# a verified release's apt and dnf repositories, signed, listing the
# packages of the skwird release tools/package/skwird.lock pins, fetched
# into target/skwird from its release (ADR-142).
repositories tag site="../skwir-site/static":
    #!/usr/bin/env bash
    set -euo pipefail
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1^out" | head -1; }
    PATH="$(nixpkgs apt)/bin:$(nixpkgs createrepo_c)/bin:$(nixpkgs gnupg)/bin:$(nixpkgs nfpm)/bin:$(nixpkgs rpm)/bin:$PATH" \
        python3 tools/package/repository.py target/releases/{{quote(tag)}} --site {{quote(site)}}

# With throwaway keys against a stand-in for the site, the newest bundle in
# target/releases or the one named: the repositories tried in fresh Debian,
# Ubuntu and Fedora roots from skwir-repository 1 as published, a change of
# key, an extension and skwird's packages included (ADR-142); the
# distributions' mirrors and skwird's release needed.
repository-check bundle="":
    #!/usr/bin/env bash
    set -euo pipefail
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1^out" | head -1; }
    PATH="$(nixpkgs apt)/bin:$(nixpkgs createrepo_c)/bin:$(nixpkgs gnupg)/bin:$(nixpkgs nfpm)/bin:$(nixpkgs rpm)/bin:$PATH" \
        tools/package/repository-check.sh {{quote(bundle)}}

# Beside its bundle in target/releases/<tag>-winget, for a pull request to
# microsoft/winget-pkgs: a verified release's winget manifests (ADR-142).
winget tag:
    python3 tools/package/winget.py target/releases/{{quote(tag)}}

# For the user to push once the release is published, into a checkout of
# skwir-org/homebrew-tap (../homebrew-tap by default): a verified
# release's Homebrew cask, Casks/skwir.rb (ADR-075, ADR-142).
cask tag tap="../homebrew-tap":
    python3 tools/package/cask.py target/releases/{{quote(tag)}} --tap {{quote(tap)}}

# A Linux package built in a distribution's own root and installed in a
# fresh one, from any Linux with bubblewrap (ADR-040): debian, ubuntu, fedora,
# arch. With SKWIR_RPM_KEY (the repositories' public key file, as
# release-build sets it), Fedora's signed by its key, rpmsign from the
# flake's nixpkgs (ADR-142).
package-try distribution:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "${SKWIR_RPM_KEY:-}" ]; then
        PATH="$(nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' 'nixpkgs#rpm^out' | head -1)/bin:$PATH"
    fi
    exec tools/package/try.sh {{quote(distribution)}}

# Windows' build to try, made on Linux (ADR-074): skwir, its helpers that
# carry no library and skwird's release's programs, as a zip and a per-user
# installer (wixl), into target/package/windows, then both tried under Wine.
package-windows:
    tools/package/windows.sh
    tools/package/windows-check.sh

# macOS's build to try, made on Linux (ADR-075): skwir.app for Apple silicon,
# skwird's release's program in it, signed ad hoc, zipped and in a disk
# image in target/package/macos, then looked over (nothing here runs it).
# Needs Apple's SDK: `just macos-sdk`.
package-macos:
    tools/package/macos.sh
    tools/package/macos-check.sh

# On a Mac: skwir.app of this tree, skwir alone built there, signed ad hoc,
# into target/package/macos-dev, for the checks of what macOS asks of the
# app. Not a release: no helper, no font of its own (`package-macos`).
macos-dev *args:
    python3 tools/package/macos-dev.py {{args}}

# On a Mac: what other programs' reveals do in a skwir.app (ADR-140, 7),
# eleven cases, each read back from the window. It chooses the app's copy
# as NSFileViewer for the run and puts your choice back; it stops only its
# own copies. GitHub's runners run it too (.github/workflows/macos-reveal.yml).
macos-reveal-check app="target/package/macos-dev/skwir.app" *args:
    python3 tools/package/macos-reveal-check.py --app {{app}} {{args}}

# A portable AppImage, and the same tree as a tarball, built in Ubuntu 22.04
# and checked in a separate runtime-only root; builds on NixOS too. Into
# target/package/appimage. `aarch64`: arm64's, cross-built there and tried
# on GitHub's arm64 runners, not here (ADR-171).
package-appimage arch="x86_64":
    tools/package/appimage.sh {{arch}}

# Format the workspace.
fmt:
    cargo fmt --all

# Generate the synthetic benchmark trees under bench-data/ (idempotent).
bench-gen *profiles:
    cargo run --release -p skwir-bench -- gen {{profiles}}

# Print raw filesystem measurements as JSON.
bench-list *profiles:
    cargo run --release -p skwir-bench -- list {{profiles}}

# Fail on any performance budget regression (full release gate and manual CI);
# `--only <metric,…>` and `--runs N` measure a part.
bench-check *args:
    cargo run --release -p skwir-bench -- check {{args}}

# Skwir's copies of the model packs the plugins offer made smaller (ADR-093
# as amended): each original fetched once into ~/.cache/skwir-tests/models,
# made smaller by the platform's code, checked against the hashes its
# manifest pins, and left in skwir-models/<tag>/ there, to upload as its
# release. Downloads the originals (434 MB) the first time: run on purpose.
# `--fetch skwir` (or `original`) fetches the pack instead, as the plugin does.
models-check *args:
    cargo run --release -p skwir-bench -- models --dir "$HOME/.cache/skwir-tests/models" {{args}}

# Idle memory and first frame (ADR-033) on this display; close other skwir first.
idle-pss:
    . tools/build/order-link-env.sh && cargo build --profile dist -p skwir
    tools/measure/idle-pss.py

# Make tools/build/startup-order.txt: what a start runs, in order, which
# `dist` builds lay out together (ADR-128): the file manager's, then a
# viewer's own program's (`skwir view`). Before tagging, after the last
# fix. Traces real starts on displays of its own; needs Intel PT.
startup-order *args:
    #!/usr/bin/env bash
    set -euo pipefail
    nixpkgs() { nix build --no-link --print-out-paths --inputs-from 'git+file://{{justfile_directory()}}' "nixpkgs#$1"; }
    . tools/build/order-link-env.sh
    cargo build --profile dist -p skwir
    tools/build/startup_order.py \
        --sway "$(nixpkgs sway)/bin/sway" \
        --xvfb "$(nixpkgs xorg.xorgserver)/bin/Xvfb" \
        --icd "$(nixpkgs mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json" \
        --perf "$(nixpkgs perf)/bin/perf" {{args}}

# Build both toolkit spikes.
spike-build:
    cd spikes && cargo build --release

# Run a spike: `just spike gpui nvidia` or `just spike floem intel`.
spike toolkit gpu="intel" rows="100000":
    ./spikes/run.sh {{toolkit}} {{gpu}} {{rows}}

# Run the app (release) on a directory, default: the current one.
run dir=".":
    cargo build --release -p skwir -p skwir-pdf-worker -p skwir-poppler-worker -p skwir-mupdf-worker -p skwir-djvu-worker -p skwir-djvulibre-worker -p skwir-heif-worker -p skwir-media-worker -p skwir-archive-worker -p skwir-mermaid-worker -p skwir-math-worker -p skwir-model-worker -p skwir-git-worker -p skwir-package-worker -p skwir-module-worker -p skwir-kmtp-worker -p skwir-tree-sitter-worker -p skwir-print-worker
    ./target/release/skwir {{dir}}

# Profile the app with samply (opens the Firefox Profiler UI when done).
flame dir=".":
    cargo build --release -p skwir -p skwir-pdf-worker -p skwir-poppler-worker -p skwir-mupdf-worker -p skwir-djvu-worker -p skwir-djvulibre-worker -p skwir-heif-worker -p skwir-media-worker -p skwir-archive-worker -p skwir-mermaid-worker -p skwir-math-worker -p skwir-model-worker -p skwir-git-worker -p skwir-package-worker -p skwir-module-worker -p skwir-kmtp-worker -p skwir-tree-sitter-worker -p skwir-print-worker
    samply record ./target/release/skwir {{dir}}

# Profile a bench profile's listing with a flamegraph SVG.
flame-bench profile="flat100k":
    cargo flamegraph --release -p skwir-bench -o flamegraph-{{profile}}.svg -- list {{profile}}

# Watch and re-check on change.
watch:
    bacon clippy
