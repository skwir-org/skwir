#!/bin/sh
# Installing a package with the password asked for (ADR-183), for real: in a
# container of Debian with polkit's own daemon, a user who is no
# administrator has `pkexec` start Skwir's package helper, the package open
# as its input as `system.rs` gives it, and the question is answered by an
# agent as a desktop's answers it: the right password, a wrong one, and
# Cancel.
#
# Usage: tools/test/pkexec.sh
#
# Needs podman, without root, and the network. The container is named
# skwirpkg-pkexec-*, and gone at the end; its users and their passwords are
# made up there.
set -eu

HELPER=/usr/lib/skwir/skwir-package-worker

outside() {
    cd "$(dirname "$0")/../.."
    target=$(rustc -vV | sed -n 's/^host: //p')
    RUSTFLAGS="-C target-feature=+crt-static" \
        cargo build -q -p skwir-package-worker --target "$target"
    built=$(realpath "${CARGO_TARGET_DIR:-target}/$target/debug/skwir-package-worker")
    podman run --rm --name "skwirpkg-pkexec-$$" --tmpfs /run:mode=755 \
        --security-opt label=disable \
        -v "$built:$HELPER:ro" -v "$(realpath "$0"):/pkexec.sh:ro" \
        docker.io/library/debian:stable sh /pkexec.sh --inside
    echo "all as expected"
}

fail() { echo "FAILED: $*"; cat /tmp/log /tmp/polkit 2> /dev/null; exit 1; }
quiet() { "$@" > /tmp/log 2>&1 || fail "$*"; }

# An agent for the programs it starts, as a desktop's is for its session's:
# asked, it gives polkit's own helper the password, or says it was
# cancelled.
agent() {
    cat > /agent.py <<'PY'
import subprocess, sys
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

answer, package, *command = sys.argv[1:]
POLKIT = "org.freedesktop.PolicyKit1"
HELPER = "/usr/lib/polkit-1/polkit-agent-helper-1"

class Cancelled(dbus.DBusException):
    _dbus_error_name = POLKIT + ".Error.Cancelled"

class Failed(dbus.DBusException):
    _dbus_error_name = POLKIT + ".Error.Failed"

class Agent(dbus.service.Object):
    @dbus.service.method(POLKIT + ".AuthenticationAgent", in_signature="sssa{ss}sa(sa{sv})")
    def BeginAuthentication(self, action, message, icon, details, cookie, identities):
        users = [subprocess.check_output(["id", "-nu", str(int(who["uid"]))], text=True).strip()
                 for _, who in identities]
        print("asked:", message, "| of", *users, flush=True)
        if answer == "cancel":
            raise Cancelled("dismissed")
        said = subprocess.run([HELPER, users[0]], input=f"{cookie}\n{answer}\n", text=True,
                              capture_output=True)
        if "SUCCESS" not in said.stdout:
            raise Failed("not authenticated")

    @dbus.service.method(POLKIT + ".AuthenticationAgent", in_signature="s")
    def CancelAuthentication(self, cookie):
        pass

DBusGMainLoop(set_as_default=True)
bus = dbus.SystemBus()
agent = Agent(bus, "/agent")
with open("/proc/self/stat") as stat:
    started = int(stat.read().rsplit(")", 1)[1].split()[19])
import os
me = ("unix-process", {"pid": dbus.UInt32(os.getpid()), "start-time": dbus.UInt64(started)})
authority = dbus.Interface(bus.get_object(POLKIT, "/org/freedesktop/PolicyKit1/Authority"),
                           POLKIT + ".Authority")
authority.RegisterAuthenticationAgent(me, "C", "/agent")
loop = GLib.MainLoop()
# No terminal: pkexec would ask there.
run = subprocess.Popen(command, stdin=open(package, "rb"), start_new_session=True)
def ended():
    if run.poll() is None:
        return True
    loop.quit()
    return False
GLib.timeout_add(50, ended)
loop.run()
sys.exit(run.returncode)
PY
}

# Ask for the package to be installed, the question answered by $1.
install_answering() {
    su mallory -s /bin/sh -c "python3 /agent.py '$1' /home/mallory/file pkexec $HELPER \
        install apt untrusted disk $(stat -c %s /tmp/good) $(sha256sum /tmp/good | cut -d' ' -f1) \
        skwir-proof 1.0-1 newer" > /tmp/log 2>&1
}

is_installed() {
    dpkg-query -W -f '${db:Status-Status}\n' skwir-proof 2> /dev/null | grep -qx installed
}

inside() {
    export DEBIAN_FRONTEND=noninteractive
    quiet apt-get update
    quiet apt-get install -y --no-install-recommends dbus polkitd pkexec python3-dbus python3-gi
    useradd -m mallory
    useradd -m -G sudo keeper
    echo 'keeper:made up here' | chpasswd
    agent
    root=$(mktemp -d)
    mkdir "$root/DEBIAN"
    printf 'Package: skwir-proof\nVersion: 1.0-1\nArchitecture: all\nMaintainer: nobody <nobody@example.org>\nDescription: a proof\n' \
        > "$root/DEBIAN/control"
    printf '#!/bin/sh\nid -u > /ran\n' > "$root/DEBIAN/postinst"
    chmod 755 "$root" "$root/DEBIAN/postinst"
    quiet dpkg-deb --root-owner-group --build "$root" /tmp/good
    install -o mallory -m 600 /tmp/good /home/mallory/file

    mkdir -p /run/dbus
    quiet dbus-daemon --system --fork
    /usr/lib/polkit-1/polkitd --no-debug > /tmp/polkit 2>&1 &
    n=0
    until dbus-send --system --print-reply --dest=org.freedesktop.DBus / \
        org.freedesktop.DBus.GetNameOwner string:org.freedesktop.PolicyKit1 > /tmp/log 2>&1; do
        n=$((n + 1))
        [ $n -lt 50 ] || fail "polkit does not start"
        sleep 0.1
    done

    for case in "cancel:126:Cancel" "wrong:127:a wrong password"; do
        answer=${case%%:*} rest=${case#*:} code=0
        install_answering "$answer" || code=$?
        grep '^asked:' /tmp/log || fail "nothing was asked"
        [ "$code" = "${rest%%:*}" ] || fail "${rest#*:}: ended with $code"
        ! is_installed || fail "${rest#*:}: installed all the same"
        echo "${rest#*:}: ended with $code, nothing installed"
    done
    install_answering "made up here" || fail "the right password: ended with $?"
    grep '^asked:' /tmp/log || fail "nothing was asked"
    is_installed || fail "the right password: not installed"
    [ "$(cat /ran)" = 0 ] || fail "its script did not run as root"
    echo "the right password: installed, its file read from the input pkexec handed on"
}

if [ "${1:-}" = --inside ]; then inside; else outside; fi
