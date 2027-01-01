#!/bin/sh
# What Skwir's package helper does as root (ADR-183), for real: in a
# container of each system it installs on, a package made there and one of
# the system's own are installed and removed by its manager, and what a
# program of the user's could try meanwhile is tried and must fail.
#
# Usage: tools/test/packages.sh [apt|dnf|pacman]…
#
# Needs podman, without root, and the network (the tools that make a
# package). Containers are named skwirpkg-*, and gone at the end. The
# helper is built linked to nothing, so that one runs in all of them.
#
# Polkit is not in it (tools/test/pkexec.sh): there is nobody to ask here.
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
    [ $# -gt 0 ] || set -- apt dnf pacman
    for manager; do
        case $manager in
            apt) image=docker.io/library/debian:stable ;;
            dnf) image=registry.fedoraproject.org/fedora:latest ;;
            pacman) image=docker.io/library/archlinux:base-devel ;;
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

# Make the package skwir-proof at $1, which leaves the file $2 in
# /usr/share/skwir-proof, and whose own script says it ran as root. Its
# version is $3 (1.0), its name $4, and $5 a line of its record, as its
# manager writes one.
make_package() {
    root=$(mktemp -d)
    of=${3:-1.0} name=${4:-skwir-proof} more=${5:-}
    mkdir -p "$root/usr/share/$name"
    echo "$2" > "$root/usr/share/$name/$2"
    script="id -u > /ran-$2"
    case $manager in
        apt)
            # A file of settings, which its user may change.
            mkdir "$root/DEBIAN" "$root/etc"
            echo "of $of" > "$root/etc/$name.conf"
            echo "/etc/$name.conf" > "$root/DEBIAN/conffiles"
            printf 'Package: %s\nVersion: %s-1\nArchitecture: all\nMaintainer: nobody <nobody@example.org>\n%sDescription: a proof\n' \
                "$name" "$of" "${more:+$more
}" > "$root/DEBIAN/control"
            printf '#!/bin/sh\n%s\n' "$script" > "$root/DEBIAN/postinst"
            chmod 755 "$root" "$root/DEBIAN/postinst"
            quiet dpkg-deb --root-owner-group --build "$root" "$1"
            ;;
        dnf)
            spec=$(mktemp) top=$(mktemp -d)
            printf 'Name: %s\nVersion: %s\nRelease: 1\nSummary: a proof\nLicense: MIT\nBuildArch: noarch\n%s\n%%description\nA proof.\n%%install\nmkdir -p %%{buildroot}\ncp -a %s/usr %%{buildroot}/\n%%post\n%s\n%%files\n/usr/share/%s\n' \
                "$name" "$of" "$more" "$root" "$script" "$name" > "$spec"
            quiet rpmbuild -bb --define "_topdir $top" "$spec"
            cp "$top"/RPMS/noarch/*.rpm "$1"
            ;;
        pacman)
            printf 'pkgname = %s\npkgver = %s-1\npkgdesc = a proof\nbuilddate = 1\nsize = 1\narch = any\n%s\n' \
                "$name" "$of" "$more" > "$root/.PKGINFO"
            printf 'post_install() {\n%s\n}\n' "$script" > "$root/.INSTALL"
            (cd "$root" && tar --owner=0 --group=0 --zstd -cf "$1" .PKGINFO .INSTALL usr)
            ;;
    esac
}

is_installed() {
    case $manager in
        apt) dpkg-query -W -f '${db:Status-Status}\n' "$1" 2> /dev/null | grep -qx installed ;;
        dnf) rpm -q "$1" > /dev/null 2>&1 ;;
        pacman) pacman -Q "$1" > /dev/null 2>&1 ;;
    esac
}

# Have the helper install the file $1, reviewed as $2 (its sum and size
# are those of that file), as the package $3 of version $4, `older` than
# the one installed or `newer`, removing the packages `removes` names.
install_as() {
    # shellcheck disable=SC2086
    "$HELPER" install "$manager" "${signed:-unsigned}" "${kept:-disk}" \
        "$(stat -c %s "$2")" "$(sha256sum "$2" | cut -d' ' -f1)" "$3" "$4" \
        "${order:-newer}" ${removes:-} < "$1" > /tmp/log 2>&1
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
        pacman) quiet pacman -Syu --noconfirm ;;
    esac
    useradd -m mallory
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
    another_version
    another_package
    beside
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
    for tool in apt-get dpkg dpkg-deb rpm rpmkeys dnf dpkg-query pacman tar sh; do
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
        "$HELPER" install "$manager" unsigned disk "$size" "$sum" skwir-proof $version newer \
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
        pacman) quiet pacman -Sw --noconfirm --cachedir /tmp/real tree ;;
    esac
    file=$(find /tmp/real -type f \( -name 'tree*.deb' -o -name 'tree*.rpm' -o -name 'tree*.zst' \) | head -n 1)
    signed=trusted
    case $manager in
        apt) signed=unsigned; is=$(dpkg-deb -f "$file" Version) ;;
        dnf) is=$(rpm -qp --qf '%|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}' "$file" 2> /dev/null) ;;
        pacman) signed=unsigned; is=$(pacman -Qp "$file" | cut -d' ' -f2) ;;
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
    if [ "$manager" = dnf ]; then
        signed=trusted
        refused 4 "an unsigned package said to be of a trusted maker" \
            install_as /tmp/good /tmp/good skwir-proof $version
        signed=unsigned
    fi
}

# Over an earlier version and a later one, its settings changed by hand.
another_version() {
    make_package /tmp/later later 2.0
    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "install"; }
    [ "$manager" != apt ] || echo mine > /etc/skwir-proof.conf
    install_as /tmp/later /tmp/later skwir-proof 2.0-1 || { cat /tmp/log; fail "update"; }
    [ -e /usr/share/skwir-proof/later ] || fail "not updated"
    if [ "$manager" = apt ]; then
        is_installed skwir-proof || fail "left half way"
        [ "$(cat /etc/skwir-proof.conf)" = mine ] || fail "the user's settings were written over"
        say "updated it, its settings as the user left them"
        # The review did not say that it goes back.
        ! install_as /tmp/good /tmp/good skwir-proof $version || fail "went back unsaid"
        [ -e /usr/share/skwir-proof/later ] || fail "went back unsaid"
    fi
    order=older
    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "go back"; }
    order=newer
    [ ! -e /usr/share/skwir-proof/later ] || fail "not gone back"
    say "went back to the earlier version, where the review said so"
    # Once more, the same: nothing is to do, or it is done again.
    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "install again"; }
    quiet "$HELPER" remove "$manager" skwir-proof
}

# A package that takes the place of another.
another_package() {
    case $manager in
        apt) takes='Conflicts: skwir-other
Replaces: skwir-other' ;;
        dnf) takes='Obsoletes: skwir-other' ;;
        pacman) takes='conflict = skwir-other
replaces = skwir-other' ;;
    esac
    make_package /tmp/other other 1.0 skwir-other
    make_package /tmp/instead instead 2.0 skwir-proof "$takes"
    install_as /tmp/other /tmp/other skwir-other 1.0-1 || { cat /tmp/log; fail "install another"; }
    wanted=1
    [ "$manager" != dnf ] || wanted=8
    refused $wanted "a package that would remove another, unsaid" \
        install_as /tmp/instead /tmp/instead skwir-proof 2.0-1
    is_installed skwir-other || fail "another package was removed, unsaid"
    if [ "$manager" = dnf ]; then
        [ "$(cat /tmp/log)" = skwir-other ] || { cat /tmp/log; fail "which one is not said"; }
        removes=skwir-other
        install_as /tmp/instead /tmp/instead skwir-proof 2.0-1 || { cat /tmp/log; fail "instead"; }
        removes=
        ! is_installed skwir-other || fail "both are there"
        say "took the place of another, where the review said so"
        quiet "$HELPER" remove "$manager" skwir-proof
    else
        quiet "$HELPER" remove "$manager" skwir-other
    fi
}

# Another distribution's manager, installed beside the system's own.
beside() {
    case $manager in
        apt) other=dnf; quiet apt-get install -y dnf rpm ;;
        dnf) other=apt; quiet dnf install -y apt dpkg ;;
        pacman) other=dnf; quiet pacman -S --noconfirm dnf ;;
    esac
    own=$manager manager=$other
    refused 6 "$other, where the system is $own's" \
        install_as /tmp/good /tmp/good skwir-proof $version
    refused 6 "$other, to remove a package where the system is $own's" \
        "$HELPER" remove "$other" bash
    manager=$own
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
        for file in package.deb package.rpm package.pkg.tar; do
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
