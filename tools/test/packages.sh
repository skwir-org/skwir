#!/bin/sh
# What Skwir's package helper does as root (ADR-183), for real: in a
# container of each system it installs on, a package made there and one of
# the system's own are installed and removed by its manager, and what a
# program of the user's could try meanwhile is tried and must fail.
#
# Usage: tools/test/packages.sh [apt|dnf|dnf4|pacman]…
#
# `dnf4`, asked for by name, is the dnf before version 5, on AlmaLinux 9.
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
            dnf4) image=quay.io/almalinuxorg/almalinux:9 ;;
            pacman) image=docker.io/library/archlinux:base-devel ;;
            *) echo "no such manager: $manager" >&2; exit 2 ;;
        esac
        # In memory, as /run is on a system started; then without; then on a
        # system nothing is written in; then on one that systemd runs.
        for how in memory disk whole started; do
            case $how in
                started) started "$manager" "$image"; continue ;;
                memory) run="--tmpfs /run:mode=755" ;;
                disk) run= ;;
                whole) run="--read-only" ;;
            esac
            # shellcheck disable=SC2086
            podman run --rm --name "skwirpkg-$manager-$$" $run \
                --security-opt label=disable \
                -v "$built:$HELPER:ro" -v "$(realpath "$0"):/packages.sh:ro" \
                -e RUNS="$RUNS" "$image" \
                sh /packages.sh --inside "$manager" "$how"
        done
    done
    echo "all as expected"
}

# The same where systemd is the first program of $2, with what it alone
# has: sessions, scopes, and what holds a shutdown back.
started() {
    name=skwirpkg-$1-$$
    podman run -d --rm --name "$name" --systemd=always --security-opt label=disable \
        -v "$built:$HELPER:ro" -v "$(realpath "$0"):/packages.sh:ro" \
        "$2" sh /packages.sh --start "$1" > /dev/null
    trap 'podman rm -f -t 0 "$name" > /dev/null 2>&1' EXIT
    n=0
    until podman exec "$name" systemctl is-active -q multi-user.target 2> /dev/null; do
        n=$((n + 1))
        [ $n -lt 240 ] || { echo "systemd does not start" >&2; exit 1; }
        sleep 1
    done
    podman exec "$name" sh /packages.sh --inside "$1" started
    podman rm -f -t 0 "$name" > /dev/null
    trap - EXIT
}

# Become the first program of a system: systemd, installed here.
start() {
    case $1 in
        apt) apt-get update && apt-get install -y systemd systemd-sysv dbus ;;
        dnf*) dnf install -y systemd dbus-broker ;;
        # Without one, its message bus does not start.
        pacman) rm -f /etc/machine-id; systemd-machine-id-setup ;;
    esac > /var/log/start 2>&1
    exec /sbin/init
}

say() { echo "[$manager] $*"; }
fail() { say "FAILED: $*"; exit 1; }
quiet() { "$@" > /tmp/log 2>&1 || { cat /tmp/log; fail "$*"; }; }

# Make the package skwir-proof at $1, which leaves the file $2 in
# /usr/share/skwir-proof, and whose own script says it ran as root. Its
# version is $3 (1.0), its name $4, and $5 a line of its record, as its
# manager writes one. Its script goes on with `does`.
make_package() {
    root=$(mktemp -d)
    of=${3:-1.0} name=${4:-skwir-proof} more=${5:-}
    mkdir -p "$root/usr/share/$name"
    echo "$2" > "$root/usr/share/$name/$2"
    script="id -u > /ran-$2
${does:-true}"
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
            printf 'post_upgrade() {\npost_install\n}\n' >> "$root/.INSTALL"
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
# the one installed or `newer`, removing the packages `removes` names. The
# review saw the version `had` installed, or the one that is.
install_as() {
    # shellcheck disable=SC2086
    "$HELPER" install "$manager" "${signed:-untrusted}" "${kept:-disk}" \
        "$(stat -c %s "$2")" "$(sha256sum "$2" | cut -d' ' -f1)" "$3" "$4" \
        "${order:-newer}" "${had:-$(version_of "$3")}" ${removes:-} < "$1" > /tmp/log 2>&1
}

# The version of $1 that is installed, as `system.rs` has it, or `-`.
version_of() {
    its=$(case $manager in
        apt) dpkg-query -W -f '${db:Status-Status} ${Version}' "$1" | sed -n 's/^installed //p' ;;
        dnf) ! rpm -q "$1" > /dev/null || rpm -q --qf '%|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}' "$1" ;;
        pacman) pacman -Q "$1" | cut -d' ' -f2 ;;
    esac 2> /dev/null) || true
    echo "${its:--}"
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
    old=
    [ "$manager" != dnf4 ] || { manager=dnf old=yes; }
    if [ "$memory" = whole ]; then
        # Before the file is looked at, whatever it is.
        refused 6 "a system whose own files are not written" \
            install_as /etc/passwd /etc/passwd skwir-proof $version
        refused 6 "the same, to remove a package" "$HELPER" remove "$manager" tree
        return
    fi
    case $manager in
        apt) quiet apt-get update ;;
        dnf) quiet dnf install -y rpm-build util-linux ${old:+dnf-plugins-core} ;;
        pacman) quiet pacman -Syu --noconfirm ;;
    esac
    useradd -m mallory
    make_package /tmp/good good
    make_package /tmp/evil evil
    cp /tmp/good "$home/file"
    chown mallory "$home/file"

    if [ "$memory" = disk ]; then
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
        quiet "$HELPER" remove "$manager" skwir-proof
        killed /var/cache
        return
    fi

    kept=memory
    if [ "$memory" = started ]; then in_a_session; return; fi

    # Installed and removed for real.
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
    nothing_else_there
    busy
    meanwhile
    limited
    # No other distribution's manager is packaged for that one.
    [ -n "$old" ] || beside
    killed /run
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
        "$HELPER" install "$manager" untrusted disk "$size" "$sum" skwir-proof $version newer - \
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
        apt) signed=untrusted; is=$(dpkg-deb -f "$file" Version) ;;
        dnf) is=$(rpm -qp --qf '%|EPOCH?{%{EPOCH}:}|%{VERSION}-%{RELEASE}' "$file" 2> /dev/null) ;;
        pacman) signed=untrusted; is=$(pacman -Qp "$file" | cut -d' ' -f2) ;;
    esac
    install_as "$file" "$file" tree "$is" || { cat /tmp/log; fail "install tree $is"; }
    is_installed tree || fail "tree is not installed"
    tree --version > /dev/null || fail "tree does not run"
    quiet "$HELPER" remove "$manager" tree
    ! is_installed tree || fail "tree stays"
    say "installed, ran and removed the system's own tree $is ($signed)"
    signed=untrusted
    # Said signed by a trusted maker, an unsigned one is not let through
    # where a package can be signed.
    if [ "$manager" = dnf ]; then
        signed=trusted
        refused 4 "an unsigned package said to be of a trusted maker" \
            install_as /tmp/good /tmp/good skwir-proof $version
        signed=untrusted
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
    # The same version, built again: its files are those of the file given,
    # where a manager may find that there is nothing to do.
    make_package /tmp/again again 1.0
    install_as /tmp/again /tmp/again skwir-proof $version || { cat /tmp/log; fail "install again"; }
    [ -e /usr/share/skwir-proof/again ] || { cat /tmp/log; fail "said installed, and is not"; }
    [ ! -e /usr/share/skwir-proof/good ] || fail "the files of the other build stay"
    say "installed another build of the version that was there"
    quiet "$HELPER" remove "$manager" skwir-proof
}

# What a user is told before a password is asked for, as `system.rs` asks
# it and `refusal.rs` reads it: the command $2 says no, and the line $1.
told() {
    ! as_user "LC_ALL=C PATH=/usr/sbin:/usr/bin:/sbin:/bin $2" > /tmp/log 2>&1 \
        || { cat /tmp/log; fail "$2: nothing is wrong to it"; }
    grep -q -e "$1" /tmp/log || { cat /tmp/log; fail "$2: does not say: $1"; }
}

# A package that misses another, one that stands against another, and one
# that another needs.
nothing_else_there() {
    case $manager in
        apt)
            misses='Depends: skwir-nowhere (>= 9)' against='Conflicts: skwir-other'
            needs='Depends: skwir-proof' suffix=.deb
            asks="apt-get -s install --no-remove --reinstall --allow-downgrades"
            says_misses='^ skwir-proof : Depends: skwir-nowhere (>= 9)'
            says_against='remove is disabled'
            removes_it="dpkg --dry-run -r" says_needs='^ skwir-kite depends on skwir-proof'
            ;;
        dnf)
            misses='Requires: skwir-nowhere >= 9' against='Conflicts: skwir-other'
            needs='Requires: skwir-proof' suffix=.rpm
            asks="dnf install --assumeno"
            says_misses='nothing provides skwir-nowhere >= 9' says_against=' conflicts with '
            # It answers root alone.
            [ -z "$old" ] || { says_misses='superuser privileges' says_against=$says_misses; }
            removes_it="rpm -e --test"
            says_needs='skwir-proof is needed by (installed) skwir-kite-1.0-1.noarch'
            ;;
        pacman)
            misses='depend = skwir-nowhere>=9' against='conflict = skwir-other'
            needs='depend = skwir-proof' suffix=.pkg.tar.zst
            asks="pacman -U --print --print-format %n"
            says_misses="^:: unable to satisfy dependency 'skwir-nowhere>=9'"
            removes_it="pacman -Rp"
            says_needs="breaks dependency 'skwir-proof' required by skwir-kite"
            ;;
    esac
    make_package "/tmp/misses$suffix" misses 1.0 skwir-proof "$misses"
    make_package "/tmp/against$suffix" against 1.0 skwir-proof "$against"
    make_package /tmp/kite kite 1.0 skwir-kite "$needs"
    chmod 644 "/tmp/misses$suffix" "/tmp/against$suffix"
    told "$says_misses" "$asks /tmp/misses$suffix"
    refused 1 "a package that misses another" \
        install_as "/tmp/misses$suffix" "/tmp/misses$suffix" skwir-proof $version
    grep -q skwir-nowhere /tmp/log || { cat /tmp/log; fail "what it misses is not said"; }
    install_as /tmp/other /tmp/other skwir-other 1.0-1 || { cat /tmp/log; fail "install another"; }
    if [ "$manager" = pacman ]; then
        # It leaves that out, so its records are read.
        as_user "LC_ALL=C pacman -Qip /tmp/against$suffix" > /tmp/log 2>&1
        grep -q '^Conflicts With  : skwir-other$' /tmp/log || { cat /tmp/log; fail "-Qip"; }
    else
        told "$says_against" "$asks /tmp/against$suffix"
    fi
    refused 1 "a package that stands against another" \
        install_as "/tmp/against$suffix" "/tmp/against$suffix" skwir-proof $version
    is_installed skwir-other || fail "another package was removed, unsaid"
    quiet "$HELPER" remove "$manager" skwir-other

    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "install"; }
    as_user "PATH=/usr/sbin:/usr/bin:/sbin:/bin $removes_it skwir-proof" > /tmp/log 2>&1 \
        || { cat /tmp/log; fail "a user is not told that it can go"; }
    install_as /tmp/kite /tmp/kite skwir-kite 1.0-1 || { cat /tmp/log; fail "install what needs it"; }
    told "$says_needs" "$removes_it skwir-proof"
    ! "$HELPER" remove "$manager" skwir-proof > /tmp/log 2>&1 || fail "removed what another needs"
    is_installed skwir-proof || fail "removed what another needs"
    quiet "$HELPER" remove "$manager" skwir-kite
    quiet "$HELPER" remove "$manager" skwir-proof
    say "told a user before the password what is missing, in the way, or still needed"
}

# Another package manager at work, as where updates install themselves, is
# waited for, to install and to remove.
busy() {
    does="touch /begun; sleep 5" make_package "/tmp/slow$suffix" slow 1.0 skwir-other
    does=
    elsewhere
    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "install, another at work"; }
    wait $other || { cat /tmp/slowlog; fail "the other one failed"; }
    is_installed skwir-proof || fail "not installed after another"
    is_installed skwir-other || fail "the other's package is not installed"
    quiet "$HELPER" remove "$manager" skwir-other
    elsewhere
    "$HELPER" remove "$manager" skwir-proof > /tmp/log 2>&1 || { cat /tmp/log; fail "remove, another at work"; }
    wait $other || { cat /tmp/slowlog; fail "the other one failed"; }
    ! is_installed skwir-proof || fail "not removed after another"
    quiet "$HELPER" remove "$manager" skwir-other
    say "waited for another package manager at work"
}

# A later version than the one reviewed, brought meanwhile by another
# manager: it stays, and the review is to be made again.
meanwhile() {
    install_as /tmp/good /tmp/good skwir-proof $version || { cat /tmp/log; fail "install"; }
    make_package /tmp/later later 2.0
    does="touch /begun; sleep 5" make_package "/tmp/slow$suffix" slow 3.0
    does=
    elsewhere
    had=$version
    install_as /tmp/later /tmp/later skwir-proof 2.0-1 && code=0 || code=$?
    had=
    wait $other || { cat /tmp/slowlog; fail "the other one failed"; }
    [ $code = 9 ] || { cat /tmp/log; fail "changed meanwhile: ended with $code, not 9"; }
    [ "$(version_of skwir-proof)" = 3.0-1 ] || fail "$(version_of skwir-proof) took the place of 3.0-1"
    say "refused as it should: a package another manager changed meanwhile"
    quiet "$HELPER" remove "$manager" skwir-proof
}

# A limit its caller is held to does not hold the manager: one that may be
# raised again, as a container's root raises no other.
limited() {
    does="ulimit -f > /limit" make_package /tmp/held held
    (
        # shellcheck disable=SC3045
        ulimit -S -f 200
        install_as /tmp/held /tmp/held skwir-proof $version
    ) || { cat /tmp/log; fail "install, its caller limited"; }
    [ "$(cat /limit)" = unlimited ] || fail "the manager ran with a limit of $(cat /limit)"
    say "the caller's limit on files did not hold it"
    quiet "$HELPER" remove "$manager" skwir-proof
}

# The helper asked from a session, which ends; where memory is short; and
# with the computer to be shut down.
in_a_session() {
    begin 'sleep 4'
    grep -q "/system.slice/$scope\$" "/proc/$helper/cgroup" || fail "it stays in the session: $(cat "/proc/$helper/cgroup")"
    held="held a shutdown back meanwhile"
    if systemd-inhibit --list > /dev/null 2>&1; then
        systemd-inhibit --list --no-legend | grep -q '^skwir .*shutdown' || fail "a shutdown would stop it"
    else
        held="a shutdown not tried, with no logind here"
    fi
    systemctl stop skwir-session.scope
    wait $asked || true
    over "the session ended"
    ! systemd-inhibit --list --no-legend 2> /dev/null | grep -q '^skwir ' || fail "a shutdown is still held back"
    say "went to its end, its session ended; $held"

    # One program of the package's script is ended for want of memory, and
    # none but it.
    begin 'while [ ! -e /go ]; do sleep 0.1; done; head -c 2000000000 /dev/zero | tail > /dev/null || touch /short; sleep 1'
    quiet systemctl set-property --runtime "$scope" MemoryMax=600M MemorySwapMax=0
    touch /go
    wait $asked && code=0 || code=$?
    [ $code = 0 ] || { cat /tmp/log; fail "memory was short: ended with $code"; }
    [ "$(cat "/sys/fs/cgroup/system.slice/memory.events" | sed -n 's/^oom_kill //p')" -gt 0 ] || fail "memory was not short"
    over "memory was short"
    say "went to its end, one program of a package's ended for want of memory"
}

# Have the helper install a package whose script does $1, from a session
# with another program in it, and wait for that script to begin.
begin() {
    rm -f /begun /ended /go
    does="touch /begun
$1
touch /ended" make_package /tmp/slow slow
    # shellcheck disable=SC2016
    systemd-run --scope -q --collect --unit=skwir-session sh -c 'sleep 300 & exec "$@"' sh \
        "$HELPER" install "$manager" untrusted memory \
        "$(stat -c %s /tmp/slow)" "$(sha256sum /tmp/slow | cut -d' ' -f1)" skwir-proof $version newer - \
        < /tmp/slow > /tmp/log 2>&1 &
    asked=$!
    n=0
    while [ ! -e /begun ]; do
        n=$((n + 1))
        [ $n -lt 300 ] || { cat /tmp/log; fail "its script never begins"; }
        sleep 0.1
    done
    scope=$(systemctl list-units --plain --no-legend 'skwir-package-*' | cut -d' ' -f1)
    helper=${scope#skwir-package-} helper=${helper%.scope}
    [ -n "$helper" ] || fail "it has no scope of its own"
}

# Check that what began went to its end, $1, and left nothing.
over() {
    n=0
    while [ -e "/proc/$helper" ]; do
        n=$((n + 1))
        [ $n -lt 100 ] || fail "$1: it never ends"
        sleep 0.2
    done
    [ -e /ended ] || fail "$1: the package's script was stopped"
    is_installed skwir-proof || fail "$1: not installed"
    [ -z "$(find /run /var/cache -maxdepth 1 -name 'skwir-package-*')" ] || fail "$1: a copy stays"
    [ -z "$(systemctl list-units --all --plain --no-legend 'skwir-package-*')" ] || fail "$1: its scope stays"
    quiet "$HELPER" remove "$manager" skwir-proof
    systemctl stop skwir-session.scope 2> /dev/null || true
}

# Have the manager itself begin a package that takes a while, as `other`.
elsewhere() {
    rm -f /begun
    case $manager in
        # Without a question: the settings of one removed are still there.
        apt) dpkg --force-confold -i "/tmp/slow$suffix" ;;
        dnf) rpm -U --nosignature "/tmp/slow$suffix" ;;
        pacman) pacman -U --noconfirm "/tmp/slow$suffix" ;;
    esac > /tmp/slowlog 2>&1 &
    other=$!
    n=0
    while [ ! -e /begun ]; do
        n=$((n + 1))
        [ $n -lt 300 ] || { cat /tmp/slowlog; fail "the other one never begins"; }
        sleep 0.1
    done
}

# The helper killed while the manager works: the copy it reads, in $1,
# stays as long as it does, and goes at the next start.
killed() {
    does="touch /begun; sleep 4" make_package /tmp/slow slow
    rm -f /begun
    "$HELPER" install "$manager" untrusted "$kept" "$(stat -c %s /tmp/slow)" \
        "$(sha256sum /tmp/slow | cut -d' ' -f1)" skwir-proof $version newer - \
        < /tmp/slow > /tmp/slowlog 2>&1 &
    helper=$!
    n=0
    while [ ! -e /begun ]; do
        n=$((n + 1))
        [ $n -lt 300 ] || { cat /tmp/slowlog; fail "the slow one never begins"; }
        sleep 0.1
    done
    kill -9 $helper
    wait $helper || true
    left=$(find "$1" -maxdepth 1 -name 'skwir-package-*')
    [ -n "$left" ] || fail "killed, it left nothing in $1"
    # Each start looks, whatever it is asked.
    "$HELPER" remove "$manager" skwir-nowhere > /dev/null 2>&1 || true
    [ -e "$left" ] || fail "the copy is gone while the manager reads it"
    n=0
    until [ -z "$(find "$1" -maxdepth 1 -name 'skwir-package-*')" ]; do
        n=$((n + 1))
        [ $n -lt 100 ] || fail "what it left in $1 stays"
        sleep 0.2
        "$HELPER" remove "$manager" skwir-nowhere > /dev/null 2>&1 || true
    done
    is_installed skwir-proof || fail "the manager was stopped with it"
    # Pacman ends at the first word nobody hears, its package in place and
    # its own lock left, as where it is killed itself.
    if [ "$manager" = pacman ]; then rm -f /var/lib/pacman/db.lck; fi
    say "killed, the helper left its copy in $1 while the manager worked, and the next one removed it"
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

if [ "${1:-}" = --start ]; then
    start "$2"
elif [ "${1:-}" = --inside ]; then
    shift
    inside "$1" "${2:-}"
else
    outside "$@"
fi
