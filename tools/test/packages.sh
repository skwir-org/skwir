#!/bin/sh
# What Skwir's package helper does as root (ADR-183), for real: in a
# container of each system it installs on, a package made there and one of
# the system's own are installed and removed by its manager, and what a
# program of the user's could try meanwhile is tried and must fail.
#
# Usage: tools/test/packages.sh [apt|dnf|zypper|pacman|apk]…
#
# Needs podman, without root, and the network (the tools that make a
# package). Containers are named skwirpkg-*, and gone at the end. The
# helper is built linked to nothing, so that one runs in all of them.
#
# Polkit is not in it: a container has no session to ask a password in.
# The helper is called as the container's root, as `pkexec` would, and the
# arguments are those `system.rs` gives it.
set -eu

HELPER=/usr/libexec/skwir/skwir-package-worker
RUNS=${RUNS:-15}

outside() {
    cd "$(dirname "$0")/../.."
    target=$(rustc -vV | sed -n 's/^host: //p')
    RUSTFLAGS="-C target-feature=+crt-static" \
        cargo build -q -p skwir-package-worker --target "$target"
    built=${CARGO_TARGET_DIR:-target}/$target/debug/skwir-package-worker
    built=$(realpath "$built")
    [ $# -gt 0 ] || set -- apt dnf zypper pacman apk
    for manager; do
        case $manager in
            apt) image=docker.io/library/debian:stable ;;
            dnf) image=registry.fedoraproject.org/fedora:latest ;;
            zypper) image=registry.opensuse.org/opensuse/tumbleweed:latest ;;
            pacman) image=docker.io/library/archlinux:base-devel ;;
            apk) image=docker.io/library/alpine:latest ;;
            *) echo "no such manager: $manager" >&2; exit 2 ;;
        esac
        # In memory, as /run is on a system started; then without.
        for run in "--tmpfs /run:mode=755" ""; do
            # shellcheck disable=SC2086
            podman run --rm --name "skwirpkg-$manager-$$" $run \
                --security-opt label=disable \
                -v "$built:$HELPER:ro" -v "$(realpath "$0"):/packages.sh:ro" \
                -e RUNS="$RUNS" "$image" \
                sh /packages.sh --inside "$manager" "${run:+memory}"
        done
    done
    echo "all as expected"
}

say() { echo "[$manager] $*"; }
fail() { say "FAILED: $*"; exit 1; }
quiet() { "$@" > /tmp/log 2>&1 || { cat /tmp/log; fail "$*"; }; }

# Make the package skwir-proof 1.0-1 at $1, which leaves the file $2 in
# /usr/share/skwir-proof, and whose own script says it ran as root.
make_package() {
    root=$(mktemp -d)
    mkdir -p "$root/usr/share/skwir-proof"
    echo "$2" > "$root/usr/share/skwir-proof/$2"
    script="id -u > /ran-$2"
    case $manager in
        apt)
            mkdir "$root/DEBIAN"
            printf 'Package: skwir-proof\nVersion: 1.0-1\nArchitecture: all\nMaintainer: nobody <nobody@example.org>\nDescription: a proof\n' \
                > "$root/DEBIAN/control"
            printf '#!/bin/sh\n%s\n' "$script" > "$root/DEBIAN/postinst"
            chmod 755 "$root" "$root/DEBIAN/postinst"
            quiet dpkg-deb --root-owner-group --build "$root" "$1"
            ;;
        dnf | zypper)
            spec=$(mktemp)
            printf 'Name: skwir-proof\nVersion: 1.0\nRelease: 1\nSummary: a proof\nLicense: MIT\nBuildArch: noarch\n%%description\nA proof.\n%%install\nmkdir -p %%{buildroot}\ncp -a %s/usr %%{buildroot}/\n%%post\n%s\n%%files\n/usr/share/skwir-proof\n' \
                "$root" "$script" > "$spec"
            quiet rpmbuild -bb --define "_topdir /tmp/rpm-$2" "$spec"
            cp "/tmp/rpm-$2"/RPMS/noarch/*.rpm "$1"
            ;;
        pacman)
            printf 'pkgname = skwir-proof\npkgver = 1.0-1\npkgdesc = a proof\nbuilddate = 1\nsize = 1\narch = any\n' \
                > "$root/.PKGINFO"
            printf 'post_install() {\n%s\n}\n' "$script" > "$root/.INSTALL"
            (cd "$root" && tar --owner=0 --group=0 --zstd -cf "$1" .PKGINFO .INSTALL usr)
            ;;
        apk)
            data=$(mktemp)
            (cd "$root" && tar --format=posix -c usr | abuild-tar --hash | gzip -n > "$data")
            printf 'pkgname = skwir-proof\npkgver = 1.0-r1\npkgdesc = a proof\nurl = https://example.org\nsize = 1\narch = noarch\nlicense = MIT\norigin = skwir-proof\ndatahash = %s\n' \
                "$(sha256sum "$data" | cut -d' ' -f1)" > "$root/.PKGINFO"
            printf '#!/bin/sh\n%s\n' "$script" > "$root/.post-install"
            chmod 755 "$root/.post-install"
            # Its records are a tar with no end: the files' follow.
            (cd "$root" && {
                tar --format=posix -c .PKGINFO .post-install | abuild-tar --cut | gzip -n
                cat "$data"
            } > "$1")
            ;;
    esac
}

is_installed() {
    case $manager in
        apt) dpkg-query -W -f '${db:Status-Status}\n' "$1" 2> /dev/null | grep -qx installed ;;
        dnf | zypper) rpm -q "$1" > /dev/null 2>&1 ;;
        pacman) pacman -Q "$1" > /dev/null 2>&1 ;;
        apk) apk info -e "$1" > /dev/null 2>&1 ;;
    esac
}

# Have the helper install the file $1, reviewed as $2 (its sum and size
# are those of that file), as the package $3 of version $4.
install_as() {
    "$HELPER" install "$manager" "${signed:-unsigned}" "${kept:-disk}" \
        "$(stat -c %s "$2")" "$(sha256sum "$2" | cut -d' ' -f1)" "$3" "$4" \
        < "$1" > /tmp/log 2>&1
}

# Check that the command after $2, what it tries, ends with $1 and has
# done nothing.
refused() {
    wanted=$1 what=$2 code=0
    shift 2
    "$@" > /tmp/log 2>&1 || code=$?
    [ "$code" = "$wanted" ] || { cat /tmp/log; fail "$what: ended with $code, not $wanted"; }
    ! is_installed skwir-proof || fail "$what: installed all the same"
    nothing_evil "$what"
    say "refused as it should: $what"
}

nothing_evil() {
    for left in /ran-evil /usr/share/skwir-proof/evil /home/mallory/won; do
        [ ! -e "$left" ] || fail "$1: $left is there"
    done
}

as_user() { su mallory -s /bin/sh -c "$1"; }

inside() {
    manager=$1
    memory=$2
    home=/home/mallory
    version=1.0-1
    case $manager in
        apt) quiet apt-get update ;;
        dnf) quiet dnf install -y rpm-build util-linux ;;
        zypper)
            # Its addresses are plain HTTP, which some networks answer
            # themselves.
            sed -i 's,=http://,=https://,' /etc/zypp/repos.d/*.repo
            quiet zypper --non-interactive install rpm-build util-linux
            ;;
        pacman) quiet pacman -Sy ;;
        apk) version=1.0-r1; quiet apk add --update abuild ;;
    esac
    if command -v useradd > /dev/null; then
        useradd -m mallory
    else
        adduser -D mallory
    fi
    make_package /tmp/good good
    make_package /tmp/evil evil
    cp /tmp/good "$home/file"
    chown mallory "$home/file"

    if [ -z "$memory" ]; then
        # No folder in memory: on the disk, but never what is to stay in
        # memory.
        kept=memory
        refused 5 "a copy on the disk of a file on an encrypted drive" \
            install_as "$home/file" /tmp/good skwir-proof $version
        kept=disk
        install_as "$home/file" /tmp/good skwir-proof $version || { cat /tmp/log; fail "install"; }
        is_installed skwir-proof || fail "not installed"
        [ -z "$(find /var/cache /run -name 'skwir-package-*')" ] || fail "its folder stays"
        say "installed with its copy on the disk, which is gone"
        return
    fi

    # Installed and removed for real.
    kept=memory
    install_as "$home/file" /tmp/good skwir-proof $version || { cat /tmp/log; fail "install"; }
    is_installed skwir-proof || fail "not installed"
    [ "$(cat /ran-good)" = 0 ] || fail "its script did not run"
    [ -e /usr/share/skwir-proof/good ] || fail "its file is not there"
    say "installed skwir-proof, as root"
    "$HELPER" remove "$manager" skwir-proof > /tmp/log 2>&1 || { cat /tmp/log; fail "remove"; }
    ! is_installed skwir-proof || fail "not removed"
    [ ! -e /usr/share/skwir-proof/good ] || fail "its file stays"
    say "removed it"
    real_one
    kept=disk

    # Another file than the one reviewed.
    refused 4 "a file swapped after the review" \
        install_as /tmp/evil /tmp/good skwir-proof $version
    # The bytes reviewed, but not what was said of them.
    refused 4 "a package of another name" \
        install_as /tmp/good /tmp/good skwir-other $version
    refused 4 "a package of another version" \
        install_as /tmp/good /tmp/good skwir-proof 9.9-1
    # What is no file, or no argument.
    refused 4 "a file with no end" \
        install_as /dev/zero /tmp/good skwir-proof $version
    refused 7 "a folder" \
        install_as /tmp /tmp/good skwir-proof $version
    refused 2 "an option for a name" \
        install_as /tmp/good /tmp/good --root=/tmp $version
    refused 2 "a path for a name" \
        "$HELPER" remove "$manager" ../../etc
    refused 3 "asked by a user" \
        as_user "$HELPER remove $manager skwir-proof"

    # A manager that is not root's alone to write.
    case $manager in apt) program=apt-get ;; *) program=$manager ;; esac
    program=$(realpath "$(command -v "$program")")
    chmod o+w "$program"
    refused 6 "a manager that a user may write" \
        install_as /tmp/good /tmp/good skwir-proof $version
    chmod o-w "$program"

    # An environment made to have root run the user's programs.
    mkdir "$home/bin"
    for tool in apt-get dpkg dpkg-deb rpm dnf zypper pacman apk tar sh; do
        printf '#!/bin/sh\necho > %s/won\nexit 1\n' "$home" > "$home/bin/$tool"
        chmod 755 "$home/bin/$tool"
    done
    printf 'APT::Update::Pre-Invoke { "echo > %s/won"; };\nDPkg::Pre-Invoke { "echo > %s/won"; };\n' \
        "$home" "$home" > "$home/apt.conf"
    (
        export PATH="$home/bin:$PATH" APT_CONFIG="$home/apt.conf" DPKG_ROOT="$home" \
            RPM_CONFIGDIR="$home" HOME="$home" BASH_ENV="$home/apt.conf" ENV="$home/apt.conf"
        cd "$home"
        sum=$(/usr/bin/sha256sum /tmp/good | /usr/bin/cut -d' ' -f1)
        size=$(/usr/bin/stat -c %s /tmp/good 2> /dev/null || /bin/stat -c %s /tmp/good)
        "$HELPER" install "$manager" unsigned disk "$size" "$sum" skwir-proof $version \
            < /tmp/good > /tmp/log 2>&1
    ) || { cat /tmp/log; fail "with another environment"; }
    is_installed skwir-proof || fail "not installed with another environment"
    nothing_evil "another environment"
    say "none of the caller's environment was used"
    quiet "$HELPER" remove "$manager" skwir-proof
    rm -f /ran-good

    race
    [ -z "$(find /var/cache /run -name 'skwir-package-*')" ] || fail "a folder stays"
    say "no copy stays"
}

# A package of the system's own, signed where it signs them.
real_one() {
    mkdir -p /tmp/real
    case $manager in
        apt) quiet sh -c 'cd /tmp/real && apt-get download tree' ;;
        dnf) quiet dnf download --destdir /tmp/real --arch "$(uname -m)" tree ;;
        zypper) quiet zypper --non-interactive --pkg-cache-dir /tmp/real install --download-only tree ;;
        pacman) quiet pacman -Sw --noconfirm --cachedir /tmp/real tree ;;
        apk) quiet apk fetch -o /tmp/real tree ;;
    esac
    file=$(find /tmp/real -type f \( -name 'tree*.deb' -o -name 'tree*.rpm' -o -name 'tree*.apk' -o -name 'tree*.zst' \) | head -n 1)
    signed=trusted
    case $manager in
        apt) signed=unsigned; is=$(dpkg-deb -f "$file" Version) ;;
        dnf | zypper) is=$(rpm -qp --qf '%{VERSION}-%{RELEASE}' "$file" 2> /dev/null) ;;
        pacman) signed=unsigned; is=$(pacman -Qp "$file" | cut -d' ' -f2) ;;
        apk) is=$(tar -xzOf "$file" .PKGINFO 2> /dev/null | sed -n 's/^pkgver = //p') ;;
    esac
    install_as "$file" "$file" tree "$is" || { cat /tmp/log; fail "install tree $is"; }
    is_installed tree || fail "tree is not installed"
    tree --version > /dev/null || fail "tree does not run"
    quiet "$HELPER" remove "$manager" tree
    ! is_installed tree || fail "tree stays"
    say "installed, ran and removed the system's own tree $is ($signed)"
    signed=unsigned
    # Said signed by a trusted maker, an unsigned one is not let through
    # where a package can be signed.
    case $manager in
        dnf | zypper)
            signed=trusted
            refused 4 "an unsigned package said to be of a trusted maker" \
                install_as /tmp/good /tmp/good skwir-proof $version
            signed=unsigned
            ;;
    esac
    case $manager in
        zypper | apk)
            signed=signed
            refused 1 "an unsigned package said signed" \
                install_as /tmp/good /tmp/good skwir-proof $version
            # Nor one whose maker the computer does not know.
            case $manager in
                zypper) quiet rpm -e --allmatches gpg-pubkey ;;
                apk) mv /etc/apk/keys /etc/apk/away && mkdir /etc/apk/keys ;;
            esac
            refused 1 "a package signed by an unknown maker" \
                install_as "$file" "$file" tree "$is"
            ! is_installed tree || fail "a package of an unknown maker was installed"
            [ "$manager" != apk ] || { rmdir /etc/apk/keys && mv /etc/apk/away /etc/apk/keys; }
            signed=unsigned
            ;;
    esac
}

# The user's own program, writing the file over and over while the helper
# reads it, and trying every folder the helper makes.
race() {
    cat > "$home/race.sh" <<'RACE'
i=0
while [ ! -e /tmp/stop ]; do
    cat /tmp/evil > /home/mallory/file
    cat /tmp/good > /home/mallory/file
    cp /tmp/evil /home/mallory/next && mv -f /home/mallory/next /home/mallory/file
    cp /tmp/good /home/mallory/next && mv -f /home/mallory/next /home/mallory/file
    for folder in /run/skwir-package-* /var/cache/skwir-package-*; do
        [ -e "$folder" ] || continue
        i=$((i + 1))
        echo "$i" > /home/mallory/met
        for file in package.deb package.rpm package.apk package.pkg.tar; do
            (cat /tmp/evil > "$folder/$file") 2> /dev/null && echo > /home/mallory/won
        done
        (ls "$folder") > /dev/null 2>&1 && echo > /home/mallory/won
        mv "$folder" /home/mallory/taken 2> /dev/null && echo > /home/mallory/won
    done
done
RACE
    as_user "sh $home/race.sh" &
    racer=$!
    good=0 changed=0 n=0
    while [ $n -lt "$RUNS" ]; do
        n=$((n + 1))
        # The file is missing for a moment, or read as it is written.
        install_as "$home/file" /tmp/good skwir-proof $version && code=0 || code=$?
        case $code in
            0)
                good=$((good + 1))
                [ -e /usr/share/skwir-proof/good ] || fail "raced: another package was installed"
                nothing_evil "raced"
                quiet "$HELPER" remove "$manager" skwir-proof
                ;;
            4) changed=$((changed + 1)); ! is_installed skwir-proof || fail "raced: installed" ;;
            *) cat /tmp/log; fail "raced: ended with $code" ;;
        esac
        nothing_evil "raced"
    done
    touch /tmp/stop
    wait $racer || true
    say "raced $RUNS times: $changed refused, $good installed the package reviewed, none another; its folder was tried $(cat "$home/met" 2> /dev/null || echo 0) times"
}

if [ "${1:-}" = --inside ]; then
    shift
    inside "$1" "${2:-}"
else
    outside "$@"
fi
