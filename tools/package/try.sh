#!/bin/sh
# A Linux package built and installed in a distribution's own root, from
# any Linux with bubblewrap (ADR-040): no container engine, no root, and
# nothing of this system touched.
#
# The distribution's root filesystem (images.linuxcontainers.org, checked
# against the sums published beside it) is unpacked under
# ~/.cache/skwir-tests/roots and entered as its root user in a user
# namespace. The build's needs are installed there on every try
# (tools/package/linux/prepare.sh), so a library added to its lists
# reaches a root kept from before; the tree's files are built into the
# package (deb.sh, rpm.sh, aur/build.sh); then a fresh root installs the
# package with the distribution's package manager, which brings what it
# depends on and nothing it only recommends, and
# tools/package/linux/check.sh checks it there. The package lands in
# target/package/linux.
# Set SKWIR_PACKAGE_OUT to collect checked packages in a different directory.
# Set SKWIR_RPM_KEY to the repositories' public key, a file
# (`tools/package/repository/skwir.asc`, as `release-build` sets it), for
# Fedora's packages signed by its key, here and not in the root
# (tools/package/rpm-sign.sh), then read back with that file alone, what
# systems hold, by the fresh root's own rpm before they are installed
# (ADR-142, amended).
#
#     tools/package/try.sh debian|ubuntu|fedora|arch
set -eu
distribution="${1:-}"
case "$distribution" in
debian) image=debian/trixie/amd64/default ;;
# The oldest Ubuntu LTS with the libraries' 64-bit time names (t64).
ubuntu) image=ubuntu/noble/amd64/default ;;
fedora) image=fedora/44/amd64/default ;;
arch) image=archlinux/current/amd64/default ;;
*)
    echo "usage: $0 debian|ubuntu|fedora|arch" >&2
    exit 2
    ;;
esac
tree="$(cd "$(dirname "$0")/../.." && pwd)"
roots="$HOME/.cache/skwir-tests/roots"
out="${SKWIR_PACKAGE_OUT:-$tree/target/package/linux}"
mkdir -p "$roots" "$out"
exec 9>"$roots/$distribution.lock"
flock -n 9 || { echo "A $distribution package build is already running" >&2; exit 1; }

# The image, once: its root filesystem, checked against its sum.
tarball="$roots/$distribution.rootfs.tar.xz"
if [ ! -f "$tarball" ]; then
    index="https://images.linuxcontainers.org/images/$image"
    build="$(curl -fsSL "$index/" | grep -o 'href="[0-9][^"]*/"' | tail -1 | cut -d'"' -f2)"
    curl -fsSL -o "$tarball.part" "$index/${build}rootfs.tar.xz"
    sum="$(curl -fsSL "$index/${build}SHA256SUMS" | awk '$2 == "rootfs.tar.xz" { print $1 }')"
    if [ "$(sha256sum "$tarball.part" | cut -d' ' -f1)" != "$sum" ]; then
        echo "$tarball.part: not the image's published sum" >&2
        exit 1
    fi
    mv "$tarball.part" "$tarball"
fi

# A root of it at $1, as unpacked by someone who is not root: folders
# their owner may write (Fedora's system folders and /root are not),
# this system's DNS, and the package managers' own sandboxes off (they
# would drop to users a namespace of one user does not have).
unpack() {
    if [ -d "$1" ]; then
        chmod -R u+rwX "$1"
        rm -rf "${1:?}"
    fi
    mkdir -p "$1"
    tar -xJf "$tarball" -C "$1" --exclude='./dev/*'
    chmod u+rwx "$1" "$1/root"
    rm -f "$1/etc/resolv.conf"
    cp -L /etc/resolv.conf "$1/etc/resolv.conf"
    case "$distribution" in
    debian | ubuntu)
        echo 'APT::Sandbox::User "root";' > "$1/etc/apt/apt.conf.d/99skwir-sandbox"
        ;;
    arch)
        sed -i 's/^CheckSpace/#CheckSpace/; s/^DownloadUser/#DownloadUser/; s/^#\(DisableSandbox\)/\1/' "$1/etc/pacman.conf"
        arch_mirrors "$1"
        ;;
    esac
}

# Arch's packages from more than one server: the image names one
# (mirrors.kernel.org), and pacman goes on to the next only when there
# is one (that one stalled mid-download, 2026-11-03).
arch_mirrors() {
    # shellcheck disable=SC2016 # pacman expands $repo and $arch
    printf 'Server = %s/$repo/os/$arch\n' \
        https://geo.mirror.pkgbuild.com \
        https://fastly.mirror.pkgbuild.com \
        http://mirrors.kernel.org/archlinux > "$1/etc/pacman.d/mirrorlist"
}

# Run "$@" in the root $1 as its root user (uid 0) or as `builder`
# (1000), with the tree's tools at /tools and this system's crates
# cache shared.
enter() {
    root="$1"
    uid="$2"
    shift 2
    if [ "$uid" = 0 ]; then
        package_home=/root
        set -- --cap-add ALL "$@"
    else
        package_home=/home/builder
    fi
    mkdir -p "$root$package_home/.cargo/registry" "$root$package_home/.cargo/git" "$HOME/.cargo/git"
    bwrap --unshare-user --uid "$uid" --gid "$uid" --unshare-pid --share-net --die-with-parent \
        --bind "$root" / --proc /proc --dev /dev --tmpfs /tmp \
        --ro-bind "$tree/tools" /tools \
        --bind "$HOME/.cargo/registry" "$package_home/.cargo/registry" \
        --bind "$HOME/.cargo/git" "$package_home/.cargo/git" \
        --clearenv --setenv HOME "$package_home" --setenv LANG C.UTF-8 \
        --setenv PATH "$package_home/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" \
        --setenv CARGO_BUILD_JOBS "${CARGO_BUILD_JOBS:-8}" \
        "$@"
}

# Packages give files to users and groups this namespace does not have
# (a package's script on Debian, polkit's files on Fedora): dpkg, and on
# Fedora dnf, run under fakeroot.
rootless() {
    case "$distribution" in
    debian | ubuntu) enter "$1" 0 /tools/package/linux/rootless-apt.sh >/dev/null ;;
    fedora) enter "$1" 0 /tools/package/linux/rootless-dnf.sh ;;
    esac
}

# The build root, unpacked once and kept. What the build needs is
# installed on every try: prepare.sh passes over what is there in a
# second or two, and a root kept from before gains what the lists gained
# since (one prepared only once never had DjVuLibre, ADR-061).
builder="$roots/$distribution-build"
if [ ! -f "$builder/.skwir-prepared" ]; then
    unpack "$builder"
    if [ "$distribution" = arch ]; then
        enter "$builder" 0 sh -c 'pacman-key --init && pacman-key --populate archlinux' >/dev/null
    fi
    rootless "$builder"
    touch "$builder/.skwir-prepared"
fi
# A root kept from before asks the servers a new one is given.
if [ "$distribution" = arch ]; then
    arch_mirrors "$builder"
fi
enter "$builder" 0 /tools/package/linux/prepare.sh "$distribution"
# Its owner may write the root again: an update can make it read-only
# (on Arch, systemd's tmpfiles hook applies its root.conf, `z / 555`),
# and the tree's files are put in it below.
chmod u+rwx "$builder" "$builder/root"

# The tree's files, fresh; the build's target kept between tries.
if [ -d "$builder/src" ]; then
    chmod -R u+rwX "$builder/src"
    rm -rf "${builder:?}/src"
fi
mkdir -p "$builder/src"
(cd "$tree" && git ls-files -co --exclude-standard -z | tar --null -T - -cf -) | tar -xf - -C "$builder/src"
# The packages made: every one tools/package/packages names (ADR-041
# amended), by names of the tools' own making.
case "$distribution" in
debian | ubuntu)
    # Keep Cargo's compiled dependencies, but never reuse old packages.
    rm -rf "$builder/build/target/debian"
    enter "$builder" 0 env CARGO_TARGET_DIR=/build/target sh -c 'cd /src && tools/package/deb.sh'
    made="$builder/build/target/debian"
    ;;
fedora)
    rm -rf "$builder/build/target/generate-rpm"
    enter "$builder" 0 env CARGO_TARGET_DIR=/build/target sh -c 'cd /src && tools/package/rpm.sh'
    made="$builder/build/target/generate-rpm"
    if [ -n "${SKWIR_RPM_KEY:-}" ]; then
        "$tree/tools/package/rpm-sign.sh" "$SKWIR_RPM_KEY" "$made"/skwir*.rpm
    else
        echo "fedora: the packages unsigned (no SKWIR_RPM_KEY)"
    fi
    ;;
arch)
    enter "$builder" 1000 sh -c 'cd /src && tools/package/aur/build.sh'
    made="$builder/src/target/aur"
    ;;
esac
# A package's file in the root's /package, by the tools' names for it
# (skwir_0.8.0-1_amd64.deb, skwir-0.8.0-1.x86_64.rpm,
# skwir-0.8.0-1-x86_64.pkg.tar.zst: the name, then its version).
file_of() {
    case "$distribution" in
    debian | ubuntu) echo "/package/new/$1_*.deb" ;;
    fedora) echo "/package/new/$1-[0-9]*.rpm" ;;
    arch) echo "/package/new/$1-[0-9]*.pkg.tar.zst" ;;
    esac
}
# What a fresh root holds before skwir: the made packages, and the
# root's own users and repositories.
fresh_root() {
    unpack "$1"
    rootless "$1"
    mkdir -p "$1/package/new"
    for package in "$made"/*; do
        case "$package" in
        *-debug-* | *-dbgsym*) continue ;;
        *.deb | *.rpm | *.pkg.tar.zst) cp "$package" "$1/package/new/" ;;
        esac
    done
    if [ "$distribution" = arch ]; then
        enter "$1" 0 sh -c 'pacman-key --init && pacman-key --populate archlinux && pacman -Syu --noconfirm' >/dev/null
    fi
}
# Fedora's packages, signed, each say so to Fedora's own rpm, which has
# the key alone.
signed() {
    cp "$SKWIR_RPM_KEY" "$1/package/key.asc"
    # shellcheck disable=SC2016 # expanded in the root
    enter "$1" 0 sh -c 'rpmkeys --import /package/key.asc &&
        for package in /package/new/*.rpm; do
            said="$(LC_ALL=C rpmkeys --checksig "$package")"
            case "$said" in
            *" signatures OK") ;;
            *) echo "not signed by the key: $said" >&2; exit 1 ;;
            esac
        done'
    echo "== fedora: every package signed by the key of $SKWIR_RPM_KEY, as Fedora's rpm reads it"
}
# Install a tier from the files, with what it depends on from the
# distribution's repositories, as tools/package/linux/install.sh does
# (the packages workflow too): skwir-base without what it only
# recommends, the others with it, and on Arch skwir's own fonts.
install_tier() {
    enter "$1" 0 /tools/package/linux/install.sh "tier=$2" /package/new >/dev/null
}
fonts=""
if [ "$distribution" = arch ]; then
    fonts=system-fonts
fi
# How the copy came (ADR-142): what skwir's .deb and .rpm write, none in
# the AUR's.
case "$distribution" in
debian | ubuntu) channel=deb ;;
fedora) channel=rpm ;;
arch) channel=none ;;
esac
# A fresh root installs each tier in turn, the smallest first, and checks
# what it holds: its programs, working, and none of the others'.
fresh="$roots/$distribution-try"
fresh_root "$fresh"
if [ "$distribution" = fedora ] && [ -n "${SKWIR_RPM_KEY:-}" ]; then
    signed "$fresh"
fi
for tier in skwir-base skwir skwir-full; do
    install_tier "$fresh" "$tier"
    echo "== $distribution: $tier"
    enter "$fresh" 0 /tools/package/linux/check.sh "tier=$tier" ${fonts:+"$fonts"} "channel=$channel"
done
# Fedora's `skw` is made by skwir-base's scriptlets (crates/skwir/Cargo.toml:
# cargo-generate-rpm 0.21.1 puts no link in a package, nor a %ghost, so
# no package owns it): kept through a reinstall, where the old package's
# %postun runs once the new one's skwir is in place, and gone with
# skwir-base, whatever erases the others first (ADR-151).
if [ "$distribution" = fedora ]; then
    enter "$fresh" 0 sh -c 'dnf -y -q reinstall /package/new/*.rpm' >/dev/null
    # shellcheck disable=SC2016 # expanded in the root
    enter "$fresh" 0 sh -c '[ -L /usr/bin/skw ] && [ "$(readlink /usr/bin/skw)" = skwir ]' ||
        { echo "fedora: /usr/bin/skw, a link to skwir, lost to a reinstall" >&2; exit 1; }
    echo "ok: fedora: /usr/bin/skw kept through a reinstall"
    enter "$fresh" 0 sh -c 'dnf -y -q remove skwir-base' >/dev/null
    enter "$fresh" 0 sh -c '! rpm -q skwir-base >/dev/null && [ ! -e /usr/bin/skw ] && [ ! -L /usr/bin/skw ]' ||
        { echo "fedora: /usr/bin/skw left once skwir-base was removed" >&2; exit 1; }
    echo "ok: fedora: /usr/bin/skw gone with skwir-base"
fi
# An update from the last release (git's last tag before this commit), as
# someone who has `skwir`, what it recommended and the packages merged
# since into another (tools/package/packages' `merged`), and updates as
# most do, nothing removed and no question answered: the old packages
# installed from the release's files, then
# - Debian and Ubuntu: the new ones in a repository of the root's own,
#   and apt's `upgrade` (what the README says), checked to remove
#   nothing: every package installed before is installed after;
# - Fedora: the same with dnf's `upgrade`;
# - Arch: as an AUR helper updates what the AUR built, one `pacman -U` of
#   the base's packages that are installed and of what they need of it,
#   `--noconfirm` answering no to any question (a conflict's removal).
# It ends with every skwir package installed at this tree's version (an
# update kept back leaves the old one), the merged packages updated to
# the empty ones (Debian, Arch) or obsoleted (Fedora), the empty ones
# removed without taking any file of skwir's along, and `skwir`'s tier
# working. The release updated from is git's last tag before this commit,
# or each SKWIR_TRY_FROM names (`v0.8.0 v0.7.2`), each in a root of its
# own; SKWIR_TRY_KEEP=1 keeps those roots, to look into after.
#
# The tree's version, which its packages carry: an update needs it newer
# than the release's (between releases, until step 1 of
# docs/RELEASING.md sets it, it is the last release's own).
current="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$tree/Cargo.toml" | head -1)"
update_from() {
    previous="$1"
    if [ "$current" = "${previous#v}" ]; then
        echo "== $distribution: no update tried: this tree's version is $previous's own"
        return
    fi
    version="${previous#v}"
    olds="$roots/previous/$previous/$distribution"
    mkdir -p "$olds"
    case "$distribution" in
    debian) suffix="-1_amd64.deb" separator=_ format=deb ;;
    ubuntu) suffix="-1ubuntu24.04_amd64.deb" separator=_ format=deb ;;
    fedora) suffix="-1.x86_64.rpm" separator=- format=rpm ;;
    arch) suffix="-1-x86_64.pkg.tar.zst" separator=- format=arch ;;
    esac
    merged="$(python3 "$tree/tools/package/packages.py" merged "$format" | tr '\n' ' ')"
    # The release's files, as GitHub lists them, once.
    assets="$roots/previous/$previous/assets"
    if [ ! -s "$assets" ]; then
        curl -fsSL "https://api.github.com/repos/skwir-org/skwir/releases/tags/$previous" |
            python3 -c 'import json, sys; print("\n".join(a["name"] for a in json.load(sys.stdin)["assets"]))' \
            > "$assets.part"
        mv "$assets.part" "$assets"
    fi
    # What `skwir` installed then, by the names it had then or has now,
    # where the release made a package of that name for this system.
    had=""
    for package in $(python3 "$tree/tools/package/packages.py" closure skwir) $merged; do
        name="$package$separator$version$suffix"
        if grep -qxF "$name" "$assets"; then
            had="$had $package"
            if [ ! -f "$olds/$name" ]; then
                curl -fsSL -o "$olds/$name.part" "https://github.com/skwir-org/skwir/releases/download/$previous/$name"
                mv "$olds/$name.part" "$olds/$name"
            fi
        fi
    done
    update="$roots/$distribution-update-$previous"
    fresh_root "$update"
    mkdir -p "$update/package/old"
    for package in $had; do
        cp "$olds/$package$separator$version$suffix" "$update/package/old/"
    done
    echo "== $distribution: updating from $previous's$had"
    case "$distribution" in
    debian | ubuntu)
        # apt's `upgrade`, which removes nothing and keeps back what it
        # cannot update without a new package whose recommends cannot be
        # met: skwir-remote's GVfs backends, whose Debian 13 recommends a
        # wsdd it lacks, are one of three alternatives (crates/skwir's
        # metadata), so that from 0.7.2, which had none, skwir is updated
        # all the same. That it removed nothing (the merged packages
        # updated, not taken out) is checked here, with what was installed
        # before and after; that nothing was kept back, below.
        # shellcheck disable=SC2016 # expanded in the root
        enter "$update" 0 sh -c 'apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q /package/old/*.deb apt-utils &&
            dpkg-query -W -f="\${db:Status-Status} \${Package}\n" | sed -n "s/^installed //p" | LC_ALL=C sort > /package/before &&
            cd /package/new && apt-ftparchive packages . > Packages &&
            echo "deb [trusted=yes] file:/package/new ./" > /etc/apt/sources.list.d/skwir-new.list &&
            apt-get update -q && DEBIAN_FRONTEND=noninteractive apt upgrade -y -q &&
            dpkg-query -W -f="\${db:Status-Status} \${Package}\n" | sed -n "s/^installed //p" | LC_ALL=C sort > /package/after' >/dev/null
        removed="$(LC_ALL=C comm -23 "$update/package/before" "$update/package/after" | tr '\n' ' ')"
        if [ -n "$removed" ]; then
            echo "$distribution: the update removed $removed" >&2
            exit 1
        fi
        echo "ok: $distribution: the update removed nothing"
        ;;
    fedora)
        enter "$update" 0 sh -c 'dnf -y -q install /package/old/*.rpm createrepo_c &&
            createrepo_c -q /package/new &&
            printf "[skwir-new]\nname=skwir-new\nbaseurl=file:///package/new\ngpgcheck=0\n" > /etc/yum.repos.d/skwir-new.repo &&
            dnf -y -q upgrade' >/dev/null
        ;;
    arch)
        # The base's packages an AUR helper updates: those installed, each
        # with what it needs of skwir's (packages.py's closure).
        targets="$(for package in $had; do
            if python3 "$tree/tools/package/packages.py" made arch | grep -qx "$package"; then
                python3 "$tree/tools/package/packages.py" closure "$package"
            fi
        done | sort -u | tr '\n' ' ')"
        files=""
        for package in $targets; do
            files="$files $(file_of "$package")"
        done
        echo "== arch: pacman -U of $targets"
        enter "$update" 0 sh -c "pacman -U --noconfirm /package/old/*.pkg.tar.zst &&
            pacman -S --noconfirm --needed inter-font ttf-jetbrains-mono &&
            { pacman -U --noconfirm $files > /package/update.log || { cat /package/update.log >&2; exit 1; }; }" >/dev/null
        # What pacman said on that update, as an AUR helper shows it, for a
        # package whose install script speaks: skwir-minimal's, to keep
        # skwir-base (ADR-041, amended 2026-12-07). It speaks once: on the
        # update from a version that had its files (before the table's
        # `since`), and on none after, which an update from a release since
        # then shows.
        for package in $had; do
            install="$tree/tools/package/aur/$package.install"
            [ -f "$install" ] || continue
            said="$(sed -n 's/^ *echo " *\(sudo pacman .*\)"$/\1/p' "$install")"
            if [ -z "$said" ]; then
                echo "arch: $package's install script says no command" >&2
                exit 1
            fi
            # What packages.py says of a failure is kept: status 3 is a
            # package the table merges not, any other its own (a table it
            # cannot read, no Python).
            since="$(python3 "$tree/tools/package/packages.py" since "$package")" && status=0 || status=$?
            case $status in
            0) ;;
            3)
                echo "arch: $package's install script speaks, but the packages table merges no $package" >&2
                exit 1
                ;;
            *)
                echo "arch: packages.py could not say since when $package is merged (status $status)" >&2
                exit 1
                ;;
            esac
            if [ "$(printf '%s\n' "$version" "$since" | sort -V | sed -n 1p)" = "$since" ]; then
                if grep -qF "$said" "$update/package/update.log"; then
                    echo "arch: the update of $package from $version said again: $said" >&2
                    exit 1
                fi
                echo "ok: arch: the update of $package from $version said nothing, as from $since on"
            elif grep -qF "$said" "$update/package/update.log"; then
                echo "ok: arch: the update of $package from $version said: $said"
            else
                echo "arch: the update of $package from $version did not say: $said" >&2
                exit 1
            fi
        done
        ;;
    esac
    # Every skwir package installed is this tree's: none was kept back.
    for package in $(python3 "$tree/tools/package/packages.py" made "$format"); do
        case "$distribution" in
        debian | ubuntu) query="dpkg-query -W -f='\${db:Status-Status} \${Version}' $package 2>/dev/null | sed -n 's/^installed //p'" ;;
        fedora) query="if rpm -q $package >/dev/null 2>&1; then rpm -q --qf '%{VERSION}-%{RELEASE}' $package; fi" ;;
        arch) query="pacman -Q $package 2>/dev/null | cut -d' ' -f2" ;;
        esac
        installed="$(enter "$update" 0 sh -c "$query")"
        case "$installed" in
        "" | "$current"-*) ;;
        *)
            echo "$distribution: $package $installed kept back, not updated to $current" >&2
            exit 1
            ;;
        esac
    done
    echo "ok: $distribution: every skwir package installed is $current's"
    # The packages merged into another: Fedora's obsoleted, gone; Debian's
    # and Arch's updated to the empty ones, which hold only their
    # documents or licence, and removed now as their description says.
    for package in $merged; do
        case "$distribution" in
        debian | ubuntu)
            installed="dpkg-query -W -f='\${db:Status-Status}' $package 2>/dev/null | grep -qx installed"
            files="dpkg-query -L $package | grep -vx -e /. -e /usr -e /usr/share -e /usr/share/doc | grep -v '^/usr/share/doc/$package\(/\|\$\)'"
            ;;
        fedora) installed="rpm -q $package >/dev/null 2>&1" files="" ;;
        arch)
            installed="pacman -Q $package >/dev/null 2>&1"
            files="pacman -Qlq $package | grep -vx -e /usr/ -e /usr/share/ -e /usr/share/licenses/ | grep -v '^/usr/share/licenses/$package/'"
            ;;
        esac
        case " $had " in
        *" $package "*) ;;
        *) continue ;;
        esac
        if [ "$distribution" = fedora ]; then
            if enter "$update" 0 sh -c "$installed"; then
                echo "fedora: $package still installed after the update" >&2
                exit 1
            fi
            echo "ok: fedora: $package obsoleted by the update"
        elif ! enter "$update" 0 sh -c "$installed"; then
            echo "$distribution: $package removed by the update, not updated to the empty one" >&2
            exit 1
        elif held="$(enter "$update" 0 sh -c "$files")" && [ -n "$held" ]; then
            echo "$distribution: $package, updated, still holds: $held" >&2
            exit 1
        else
            echo "ok: $distribution: $package updated to the empty $current"
        fi
    done
    case "$distribution" in
    debian | ubuntu) remove="DEBIAN_FRONTEND=noninteractive apt-get remove -y -q" ;;
    arch) remove="pacman -R --noconfirm" ;;
    fedora) remove="" ;;
    esac
    left="$(for package in $merged; do case " $had " in *" $package "*) printf ' %s' "$package" ;; esac; done)"
    if [ -n "$remove" ] && [ -n "$left" ]; then
        enter "$update" 0 sh -c "$remove$left" >/dev/null
        echo "ok: $distribution: removed the empty$left"
    fi
    echo "== $distribution: skwir, updated from $previous"
    enter "$update" 0 /tools/package/linux/check.sh tier=skwir ${fonts:+"$fonts"} "channel=$channel"
    if [ -n "${SKWIR_TRY_KEEP:-}" ]; then
        echo "kept: $update"
    else
        chmod -R u+rwX "$update"
        rm -rf "${update:?}"
    fi
}
from="${SKWIR_TRY_FROM:-$(git -C "$tree" describe --tags --abbrev=0 --match 'v*' HEAD^ 2>/dev/null || true)}"
if [ -z "$from" ]; then
    echo "== $distribution: no release before this commit to update from"
fi
for previous in $from; do
    update_from "$previous"
done
# Only packages that passed every installation leave the test root.
for package in "$fresh"/package/new/*; do
    cp "$package" "$out/"
    echo "built and checked: $out/$(basename "$package")"
done
chmod -R u+rwX "$fresh"
rm -rf "${fresh:?}"
