#!/usr/bin/env python3
"""What each frame of the real window draws, checked step by step: a window
changes in one frame, never through a state between two (the user's rule,
2026-12-06: no flash).

    just frames-check                       # finds Xvfb, Mesa and D-Bus through Nix
    tools/test/frames.py --xvfb X --icd I --dbus D --xdotool T [--skwir B]
                         [--only a,b] [--keep] [--report] [--cpus 0]
                         [--pass plain|slow] [--slow 20-40] [--seed N]

skwir is started on an X display of its own with `RUST_LOG` tracing
`skwir_ui::frames`, which says what each frame draws (crates/ui/src/
frames.rs): the look, whether the tab left is drawn, each pane's rows, the
preview's file, header and body, and the icons drawn with no picture.
Each step is an action (a selection, a link followed, Back, a folder
entered, in the list, grid and columns views, a tab shown, a search, two
steps quicker than the hold) and where it ends (the first pane's rows,
first row and view, the preview's file); the frames from it until nothing
changes for a while are checked:

- the step drew something, and ended where it says;
- every pane and the preview go from what they drew before the step to
  what they draw after it, never through anything else (no empty body,
  no "Loading…", no other file); what streams (a search) shows as it
  comes, never going back;
- each pane and the preview change in the same frame;
- a file shown before and after is not read again (no preview asked;
  the window says why one is, `frames::again`: left not whole, never
  drawn, none kept, not kept, not current);
- no row is drawn with its icon unknown or its picture unread, once the
  folder's files show.

A step starts once the window answered what the check did before it with
a frame and went quiet (`settled`): a window that stops drawing while it
takes commands fails the pass, "no frame since …", rather than a step
starting from a state never drawn. A step coming back to a file kept
starts once that file was drawn whole (`whole`).

A frame says the window's hold it is drawn in (`hold`, counted from the
start) and whether that hold ended past its time (`past_hold`): only past
a hold the step began is a wait said ("Loading…") a wait, not a flash.
Keys meant to come within one hold may come past it on a slow machine
(the window drawing the frame between for longer): a frame past the
step's hold, or a second hold begun, says so, and the step is checked as
the steps it then is (noted; its end, no empty body), not failed.

The look is checked apart, against a settings portal of the check's own on
a bus of its own: a first start with nothing kept draws light until the
portal answers (said, not failed), a second draws every frame dark.

`--cpus 0` runs the window on one processor, as slow as a shared runner
is: what coincides by luck on a fast machine (a folder's icons read
already) does not there.

Everything is checked twice, each pass in a window of its own: as it
comes (`plain`), then with slow workers (`slow`): skwir started with
`SKWIR_SLOW_WORKERS` (crates/core/src/scheduler.rs), each job of its
workers taken from 20 to 40 ms after it was queued (`--slow`), the
delays drawn from a seed (`--seed`, else one at random, said in the
pass's header and in each failure). What the window waits for from its
workers (a folder's entries, a search's results, icons, a preview) then
comes after its syncs, and a race a fast machine almost always wins (a
search drawn before its walk sent anything, c3c2d03a) is lost every
time: here, not on GitHub's runner at a release. The floor is longer
than a frame; the ceiling keeps a step's jobs one after another (a
folder's listing, its icons, the preview) within the window's hold
(150 ms), where every rule holds whole: with 20 to 60 ms, steps went past
it and were checked as waits. A failure says its pass; `--pass plain` or
`--pass slow` runs one, and `--seed` with the seed a failure said runs
its delays again.

Nothing of the user's is touched: everything lives under
~/.cache/skwir-tests/frames-*, with XDG folders, a runtime folder and a
session bus of its own, removed at the end with what the window started.
Nor is the machine's skwird asked: the window's searches walk, as on a
machine without it (`Window.start`; `just skwird-check` checks a search
an engine answers). `--keep` leaves the last window up, `--report` says
the failures without failing.
"""

import argparse
import json
import os
import pathlib
import random
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

import drivers

REPO = pathlib.Path(__file__).resolve().parents[2]
# How long nothing drawn must change for a step to be over, and the most
# a step may take.
QUIET = 1.2
LONGEST = 20.0
ANSI = re.compile(r"\x1b\[[0-9;]*m")
# The slow pass's delays, in milliseconds (`SKWIR_SLOW_WORKERS`).
SLOW = "20-40"


def fail(why):
    raise SystemExit(f"frames: {why}")


class Portal:
    """org.freedesktop.portal.Settings on the check's bus, answering the
    look (`color-scheme`, 1 dark), nothing before `delay` seconds from each
    start of the window (`restart`): a portal slow to answer at a start, as
    one the bus starts then is."""

    XML = """
    <node>
      <interface name="org.freedesktop.portal.Settings">
        <method name="ReadAll">
          <arg type="as" name="namespaces" direction="in"/>
          <arg type="a{sa{sv}}" name="value" direction="out"/>
        </method>
        <method name="Read">
          <arg type="s" name="namespace" direction="in"/>
          <arg type="s" name="key" direction="in"/>
          <arg type="v" name="value" direction="out"/>
        </method>
        <method name="ReadOne">
          <arg type="s" name="namespace" direction="in"/>
          <arg type="s" name="key" direction="in"/>
          <arg type="v" name="value" direction="out"/>
        </method>
        <signal name="SettingChanged">
          <arg type="s" name="namespace"/>
          <arg type="s" name="key"/>
          <arg type="v" name="value"/>
        </signal>
        <property name="version" type="u" access="read"/>
      </interface>
    </node>
    """

    def __init__(self, address, scheme, delay):
        from gi.repository import Gio, GLib
        self.Gio, self.GLib = Gio, GLib
        self.scheme, self.delay = scheme, delay
        self.restart()
        self.context = GLib.MainContext.new()
        self.loop = GLib.MainLoop.new(self.context, False)
        ready = threading.Event()

        def serve():
            self.context.push_thread_default()
            conn = Gio.DBusConnection.new_for_address_sync(
                address,
                Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
                | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
                None, None,
            )
            info = Gio.DBusNodeInfo.new_for_xml(self.XML).interfaces[0]
            conn.register_object("/org/freedesktop/portal/desktop", info,
                                 self.called, self.property, None)
            conn.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus",
                           "org.freedesktop.DBus", "RequestName",
                           GLib.Variant("(su)", ("org.freedesktop.portal.Desktop", 4)),
                           None, 0, -1, None)
            self.conn = conn
            ready.set()
            self.loop.run()

        self.thread = threading.Thread(target=serve, daemon=True)
        self.thread.start()
        if not ready.wait(10):
            fail("the settings portal did not start")

    def restart(self):
        """A window starts: answers wait for `delay` from now."""
        self.ready_at = time.time() + self.delay

    def value(self, namespace, key):
        if (namespace, key) == ("org.freedesktop.appearance", "color-scheme"):
            return self.GLib.Variant("u", self.scheme)
        return None

    def property(self, conn, sender, path, interface, name):
        return self.GLib.Variant("u", 2)

    def called(self, conn, sender, path, interface, method, params, invocation):
        GLib = self.GLib

        def answer():
            if method == "ReadAll":
                found = {}
                for namespace in params.unpack()[0]:
                    if "org.freedesktop.appearance".startswith(namespace.rstrip("*")):
                        found["org.freedesktop.appearance"] = {
                            "color-scheme": GLib.Variant("u", self.scheme)}
                invocation.return_value(GLib.Variant("(a{sa{sv}})", (found,)))
                return False
            namespace, key = params.unpack()
            value = self.value(namespace, key)
            if value is None:
                invocation.return_dbus_error("org.freedesktop.portal.Error.NotFound",
                                             "Requested setting not found")
            elif method == "Read":
                invocation.return_value(GLib.Variant("(v)", (GLib.Variant("v", value),)))
            else:
                invocation.return_value(GLib.Variant("(v)", (value,)))
            return False

        wait = max(0.0, self.ready_at - time.time())
        source = GLib.timeout_source_new(int(wait * 1000))
        source.set_callback(lambda *_: answer())
        source.attach(self.context)

    def stop(self):
        self.loop.quit()


class Window:
    def __init__(self, args, root, display, files, portal=None, slow=None):
        self.args = args
        self.root = root
        self.display = display
        self.files = files
        # `SKWIR_SLOW_WORKERS` for the window alone (its workers made late),
        # never for `skwir cmd`.
        self.slow = slow
        self.runtime = root / "rt"
        self.procs = []
        self.bus = None
        self.portal = portal
        self.log = None
        self.read_at = 0
        self.frames = []
        self.asked = []
        # Files come back to and read again, and why (`frames::again`).
        self.again = []
        # When the check last did something to the window (`settled`), and
        # what, with the frames drawn before it, until a frame answers it.
        self.acted = 0.0
        self.waiting = None

    def env(self):
        drop = {"WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "AT_SPI_BUS_ADDRESS"}
        env = {k: v for k, v in os.environ.items()
               if k not in drop and k != "LANGUAGE" and not k.startswith("LC_")}
        env.update(
            LANG="en_GB.UTF-8",
            SHELL="/bin/sh",
            DISPLAY=self.display,
            DBUS_SESSION_BUS_ADDRESS=self.bus,
            HOME=str(self.root / "home"),
            **drivers.one_mesa(self.args.icd),
            XDG_CONFIG_HOME=str(self.root / "config"),
            XDG_CACHE_HOME=str(self.root / "cache"),
            XDG_STATE_HOME=str(self.root / "state"),
            XDG_DATA_HOME=str(self.root / "data"),
            XDG_RUNTIME_DIR=str(self.runtime),
            RUST_LOG="warn,skwir_ui::frames=trace",
        )
        return env

    def spawn(self, argv, log, cpus=None, env=None):
        proc = subprocess.Popen(
            argv, env=self.env() | (env or {}), stdin=subprocess.DEVNULL,
            stdout=open(self.root / log, "a"), stderr=subprocess.STDOUT,
            start_new_session=True,
            preexec_fn=(lambda: os.sched_setaffinity(0, cpus)) if cpus else None,
        )
        self.procs.append(proc)
        return proc

    def start_bus(self, scheme=None, delay=0.0):
        """A session bus of its own that activates nothing (no service
        folders: nothing of the machine's starts on it), and the settings
        portal when the look is checked."""
        self.runtime.mkdir(mode=0o700, exist_ok=True)
        socket = self.runtime / "bus"
        config = self.root / "bus.conf"
        config.write_text(
            "<busconfig><type>session</type>"
            f"<listen>unix:path={socket}</listen><auth>EXTERNAL</auth>"
            "<policy context='default'><allow send_destination='*' eavesdrop='true'/>"
            "<allow eavesdrop='true'/><allow own='*'/></policy></busconfig>")
        self.bus = f"unix:path={socket}"
        self.spawn([f"{self.args.dbus}/bin/dbus-daemon", f"--config-file={config}",
                    "--nofork"], "dbus.log")
        deadline = time.time() + 10
        while not socket.exists() and time.time() < deadline:
            time.sleep(0.05)
        if not socket.exists():
            fail("the session bus did not start")
        if scheme is not None:
            self.portal = Portal(self.bus, scheme, delay)

    def start(self, where, settings=""):
        """The window at `where`, its channel for scripts on and the
        `skwird` plugin off. With it on, a window's first search starts the
        skwird on the `PATH` (this machine's, none on GitHub's runner) and
        waits for it (ADR-150, 3), whose client looks for its socket after
        2, 12, 32, 72 and 152 ms: an engine up just after the fourth look
        is seen at the fifth, and the search ends past the window's hold
        (150 ms), which a step drawing it at once then fails (one run in
        ten or fifteen, 2026-12-09 and 10). What this check checks is the
        frames, the same on every machine; a search an engine answers, its
        start included, is `just skwird-check`'s (ADR-150, 11)."""
        config = self.root / "config" / "skwir"
        config.mkdir(parents=True, exist_ok=True)
        (config / "settings.toml").write_text(
            "[plugins.control]\nenabled = true\n"
            "[plugins.skwird]\nenabled = false\n" + settings)
        self.log = self.root / "skwir.log"
        self.log.write_text("")
        self.read_at = 0
        self.frames, self.asked, self.again = [], [], []
        self.waiting = None
        if self.portal:
            self.portal.restart()
        slow = {"SKWIR_SLOW_WORKERS": self.slow} if self.slow else None
        self.app = self.spawn([self.args.skwir, str(where)], "skwir.log", self.args.cpus, slow)
        self.acted = time.time()
        if not self.until(lambda: self.frames, 60):
            said = self.log.read_text(errors="replace")[-3000:]
            fail(f"the window drew no frame; it said:\n{said}")
        # The scheduler says so as its pool starts, before any frame: a
        # pass said slow and not is no pass.
        if self.slow and "slow workers (SKWIR_SLOW_WORKERS=" not in self.log.read_text(
                errors="replace"):
            fail(f"SKWIR_SLOW_WORKERS={self.slow}: the window did not say its workers are slow")

    def read(self):
        """The frames said since last read."""
        with open(self.log, "rb") as log:
            log.seek(self.read_at)
            chunk = log.read()
        # A line not ended yet is read next time.
        end = chunk.rfind(b"\n") + 1
        self.read_at += end
        for line in chunk[:end].decode(errors="replace").splitlines():
            line = ANSI.sub("", line)
            if "skwir_ui::frames:" not in line:
                continue
            said = json.loads(line[line.index("{"):])
            if "asked" in said:
                said["at"] = len(self.frames)
                self.asked.append(said)
            elif "again" in said:
                said["at"] = len(self.frames)
                self.again.append(said)
            else:
                said["seen"] = time.time()
                self.frames.append(said)

    def until(self, holds, seconds):
        deadline = time.time() + seconds
        while time.time() < deadline:
            self.read()
            if holds():
                return True
            time.sleep(0.05)
        return False

    def acting(self, what):
        """The check does `what` to the window now: the frames drawn so far
        are before it (`settled`)."""
        self.read()
        self.waiting = (what, len(self.frames))

    def settled(self, drawn=True):
        """Frames until what is drawn has not changed for `QUIET` since the
        check last acted (`acted`: a start, a command, a key): at once
        where it has not since the last settle, the time waited then not
        waited again before a step. Once the window drew a frame since
        then: a window that stops drawing while it takes commands (a
        machine starved, 2026-12-10) is quiet too, and what follows would
        start from a state never drawn. No frame by `LONGEST` fails, but
        where the action may change nothing drawn (`drawn` false)."""
        started = time.time()
        while time.time() - started < LONGEST:
            self.read()
            changed = self.acted
            last = None
            for frame in self.frames:
                now = signature(frame)
                if now != last:
                    changed = max(changed, frame["seen"])
                    last = now
            answered = not drawn or self.waiting is None or len(self.frames) > self.waiting[1]
            if answered and time.time() - changed >= QUIET:
                self.waiting = None
                return
            time.sleep(0.05)
        if self.waiting is not None and len(self.frames) <= self.waiting[1]:
            fail(f"no frame since {self.waiting[0]} ({time.time() - self.acted:.1f} s): the "
                 f"window drew nothing after it, though it takes commands (a stall)")
        fail("the window never settled")

    def whole(self, name):
        """Until the preview draws `name` whole: its content, not a wait
        for it, nor the file left held. A file left is kept only so
        (ADR-163, 5): a step coming back to it starts from there."""
        def drawn():
            p = self.frames[-1]["preview"] if self.frames else {}
            return (p.get("open") and p.get("file") == name and not p.get("held")
                    and p.get("body") not in ("loading", "placeholder", "empty"))
        if not self.until(drawn, LONGEST):
            fail(f"{name} never drawn whole: the last frame drew "
                 f"{preview_of(self.frames[-1]) if self.frames else 'nothing'}")

    def kept_look(self):
        """Whether the look the desktop said is kept in the cache for the
        next start (`desktop-style`, the window's reading of the portal)."""
        for path in (self.root / "cache").rglob("*"):
            if path.is_file() and b'"dark":true' in path.read_bytes():
                return True
        return False

    def select(self, name):
        """`name` selected once the pane lists it."""
        deadline = time.time() + 15
        self.acting(f"selecting {name}")
        while True:
            run = subprocess.run([self.args.skwir, "cmd", "select",
                                  json.dumps({"names": [name]})],
                                 env=self.env(), capture_output=True, text=True, timeout=60)
            if run.returncode == 0:
                self.acted = time.time()
                return
            if time.time() > deadline:
                fail(f"`skwir cmd select {name}`: {run.stderr.strip() or run.stdout.strip()}")
            time.sleep(0.2)

    def press(self, key):
        """A key pressed in the window, as a user presses it (xdotool): the
        window given the keyboard first, there being no window manager."""
        env = self.env()
        xdotool = self.args.xdotool
        wid = subprocess.run([xdotool, "search", "--name", "skwir$"], env=env,
                             capture_output=True, text=True).stdout.split()
        if not wid:
            fail("no window to press keys in")
        subprocess.run([xdotool, "windowfocus", "--sync", wid[0]], env=env, check=True)
        self.acting(f"pressing {key}")
        subprocess.run([xdotool, "key", "--window", wid[0], key], env=env, check=True)
        self.acted = time.time()

    def cmd(self, command, args=None):
        argv = [self.args.skwir, "cmd", command]
        if args is not None:
            argv.append(json.dumps(args))
        self.acting(f"`{command}`")
        run = subprocess.run(argv, env=self.env(), capture_output=True, text=True,
                             timeout=60)
        if run.returncode != 0:
            fail(f"`skwir cmd {command}`: {run.stderr.strip() or run.stdout.strip()}")
        self.acted = time.time()

    def quick(self, *calls):
        """Commands run one right after the other, meant to come within the
        window's hold (`tabs::HOLD`, 150 ms): over the window's channel
        for scripts (ADR-043), each sent once the one before is taken, as
        a user's quick keys are. A `skwir cmd` each would start a program
        each, slower than the hold in a debug build. A function among them
        is waited for (what a call made the window do, `asks`): two calls
        taken before the window syncs would be one step. Whether they came
        within the hold is the frames' to say (`Step.holds_ended`)."""
        path = self.runtime / "skwir" / "control.sock.scripts"
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
            sock.settimeout(30)
            sock.connect(str(path))
            stream = sock.makefile("rwb")

            def send(message):
                stream.write(json.dumps(message).encode() + b"\n")
                stream.flush()

            def answer(number):
                while True:
                    line = stream.readline()
                    if not line:
                        fail("the window's channel closed")
                    said = json.loads(line)
                    if said.get("id") == number:
                        if "error" in said:
                            fail(f"the window's channel: {said['error']}")
                        return said["result"]

            send({"jsonrpc": "2.0", "id": 0, "method": "initialize",
                  "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                             "clientInfo": {"name": "frames-check", "version": "1"}}})
            answer(0)
            send({"jsonrpc": "2.0", "method": "notifications/initialized"})
            self.acting("the quick steps")
            started = time.time()
            for number, call in enumerate(calls, start=1):
                if callable(call):
                    while not call():
                        if time.time() - started > 10:
                            fail("the quick steps: what a call made the window do never came")
                        self.read()
                        time.sleep(0.005)
                    continue
                command, args = call
                send({"jsonrpc": "2.0", "id": number, "method": "tools/call",
                      "params": {"name": command.replace(".", "__"), "arguments": args,
                                 "_meta": {"skwir/plan": "print"}}})
                result = answer(number)
                self.acted = time.time()
                if result.get("isError"):
                    fail(f"`{command}` refused: {result.get('content')}")
        # Longer than the hold (a slow machine), they are steps of their
        # own: what the step checks says so by the holds its frames carry
        # (`one_hold`), not by this clock.

    def asks(self, name):
        """Whether the window asked for `name`'s preview since now, for
        `quick` to wait for."""
        since = len(self.asked)
        return lambda: any(a["asked"] == name for a in self.asked[since:])

    def stop_app(self):
        if self.app.poll() is None:
            os.killpg(self.app.pid, signal.SIGTERM)
            try:
                self.app.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(self.app.pid, signal.SIGKILL)

    def stop(self):
        if self.portal:
            self.portal.stop()
        for proc in reversed(self.procs):
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
        for proc in self.procs:
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
        self.end_left()

    def left_running(self):
        """What the window started and still runs, in a process group of
        its own (as skwird's client starts skwird, were its plugin on),
        outliving it: known by the runtime folder its environment names,
        this check's alone. A zombie has ended."""
        mine = f"XDG_RUNTIME_DIR={self.runtime}".encode()
        found = []
        for proc in pathlib.Path("/proc").iterdir():
            if not proc.name.isdigit() or int(proc.name) == os.getpid():
                continue
            try:
                environ = (proc / "environ").read_bytes()
                state = (proc / "stat").read_text().rsplit(")", 1)[1].split()[0]
            except (OSError, IndexError):
                continue
            if state != "Z" and mine in environ.split(b"\0"):
                found.append(int(proc.name))
        return found

    def end_left(self):
        """End what the window left running before its root is removed:
        a program outliving it (skwird, were its plugin on, serves a minute
        after its last client, then writes its index into the window's
        cache) would leave a folder behind once the root is gone. Asked to
        end, waited for."""
        left = self.left_running()
        for pid in left:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
        deadline = time.time() + 10
        while left and time.time() < deadline:
            time.sleep(0.05)
            left = self.left_running()
        for pid in left:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        deadline = time.time() + 5
        while left and time.time() < deadline:
            time.sleep(0.05)
            left = self.left_running()


def start_display(args):
    """A display of its own, from :90 up, never one the desktop may use."""
    for number in range(90, 200):
        if pathlib.Path(f"/tmp/.X{number}-lock").exists() or pathlib.Path(
                f"/tmp/.X11-unix/X{number}").exists():
            continue
        xvfb = subprocess.Popen(
            [args.xvfb, f":{number}", "-screen", "0", "1280x860x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        socket = pathlib.Path(f"/tmp/.X11-unix/X{number}")
        deadline = time.time() + 10
        while not socket.exists() and xvfb.poll() is None and time.time() < deadline:
            time.sleep(0.1)
        if socket.exists() and xvfb.poll() is None:
            return xvfb, f":{number}"
        if xvfb.poll() is None:
            os.killpg(xvfb.pid, signal.SIGTERM)
    fail("no display free from :90 to :199")


def panes_of(frame):
    """Each pane's rows and first row: whose files it draws."""
    return tuple((p.get("rows"), p.get("first")) for p in frame["panes"])


def pane_at(index):
    """What pane `index` draws, `None` where there is none."""
    def of(frame):
        panes = frame["panes"]
        return (panes[index].get("rows"), panes[index].get("first")) if index < len(panes) else None
    return of


def preview_of(frame):
    p = frame["preview"]
    if not p["open"]:
        return ("closed",)
    return (p["file"], p["header"], p["body"])


def signature(frame):
    return (frame["dark"], panes_of(frame), preview_of(frame),
            frame["icons"]["unknown"], frame["icons"]["waiting"])


def runs(values):
    """`values` with each run of equal ones said once, and its length."""
    out = []
    for value in values:
        if out and out[-1][0] == value:
            out[-1][1] += 1
        else:
            out.append([value, 1])
    return " → ".join(f"{v}×{n}" if n > 1 else f"{v}" for v, n in out)


# A step's end state left unsaid.
ANY = object()


class Step:
    def __init__(self, name, before, frames, asked, first=0, again=()):
        self.name, self.before, self.frames, self.asked = name, before, frames, asked
        self.first = first
        # Why a file come back to was read again, as the window said.
        self.again = list(again)
        self.after = frames[-1] if frames else before
        self.faults = []
        self.notes = []

    def past_own_hold(self, frame):
        """Whether `frame` is drawn past a hold this step began: what each
        part had was drawn, its wait said. A hold begun before the step
        (the last one stays said past until the next begins) excuses
        nothing of it."""
        return bool(frame.get("past_hold")) and frame.get("hold", 0) > self.before.get("hold", 0)

    def between(self, of, label, streams=False):
        """Each frame's `of` is the one before the step or the one after;
        past the step's hold (a slow build), a wait said ("Loading…") is a
        wait, not a flash: noted, not failed. What `streams` (a search)
        shows as it comes, once it changed: only going back is a fault."""
        before, after = of(self.before), of(self.after)
        seen = [of(f) for f in self.frames]
        waits = [s for f, s in zip(self.frames, seen)
                 if s not in (before, after) and self.past_own_hold(f) and "loading" in s]
        others = [s for s in seen if s not in (before, after) and s not in waits]
        if streams and before != after:
            moved = next((i for i, s in enumerate(seen) if s != before), len(seen))
            others = [s for s in seen[moved:] if s == before]
            if others:
                self.faults.append(f"{label} went back: {runs([before] + seen)}")
            return moved if moved < len(seen) else None
        if others:
            self.faults.append(f"{label} drew something between: {runs([before] + seen)}")
        elif waits:
            self.notes.append(f"{label} past the hold, its wait said: {runs([before] + seen)}")
        # Back and forth counts too: after, then before again.
        if before != after and after in seen:
            first = seen.index(after)
            if any(s != after for s in seen[first:]):
                self.faults.append(f"{label} went back: {runs([before] + seen)}")
        return (seen.index(after) if before != after and after in seen else None)

    def holds_ended(self):
        """Whether a hold the step began ended before the step did: a
        frame drawn past it, or another hold begun after it (what its end
        showed drawn in no frame of its own)."""
        begun = max((f.get("hold", 0) for f in self.frames), default=0) - self.before.get("hold", 0)
        return begun > 1 or any(self.past_own_hold(f) for f in self.frames)

    def check(self, want, together=True, read_again=None, icons=True, streams=False,
              at_once=False, apart=None, asks=None, one_hold=False):
        """The step's frames, and where it ended: `want` says the rows the
        first pane draws, its first row, its view and the preview's file
        (`None`: nothing), `ANY` what it leaves unsaid. `apart`: why the
        pane and the preview may change in two frames (a decision that
        says so), noted rather than failed. `asks`: a preview the step
        asks for on its way, which says it happened where nothing drawn
        changes. `one_hold`: its keys come within one hold, which a slow
        machine may not keep (the window drawing the frame before for
        longer); then it is two steps, each as the window makes it past a
        hold: noted, its end and its waits checked, the file before read
        again as a step to it is."""
        if asks is not None and not any(a["asked"] == asks for a in self.asked):
            self.faults.append(f"{asks} never asked for: the step did not happen as said")
        if not self.frames and asks is None:
            self.faults.append("no frame drawn: the step did nothing to see")
            return self
        if one_hold and self.holds_ended():
            self.notes.append("its hold ended before its last key (a slow machine): two steps, "
                              "previews drawn: "
                              + runs([preview_of(self.before)] + [preview_of(f) for f in self.frames]))
            # Nothing to show is a state of its own (a search with nothing
            # selected); an empty body on the way to something else is not.
            ends = (preview_of(self.before), preview_of(self.after))
            empty = [preview_of(f) for f in self.frames
                     if f["preview"].get("body") == "empty" and preview_of(f) not in ends]
            if empty:
                self.faults.append(f"the preview drew an empty body between: {runs(empty)}")
            self.ends(want)
            return self
        self.ends(want)
        self.held_marks()
        count = max(len(self.before["panes"]), len(self.after["panes"]))
        panes = [self.between(pane_at(i), f"pane {i + 1}" if count > 1 else "the pane",
                              streams=streams)
                 for i in range(count)]
        preview = self.between(preview_of, "the preview")
        for i, pane in enumerate(panes):
            if together and pane is not None and preview is not None and pane != preview:
                said = (f"pane {i + 1} changed at frame {pane + 1} of the step, "
                        f"the preview at {preview + 1}")
                if self.past_own_hold(self.frames[min(pane, preview)]):
                    self.notes.append(said + " (past the hold)")
                elif apart:
                    self.notes.append(f"{said} ({apart})")
                else:
                    self.faults.append(said)
        if at_once:
            changed = [i for i in panes + [preview] if i is not None]
            if changed and self.past_own_hold(self.frames[min(changed)]):
                self.faults.append("waited for the hold's end, though nothing was to wait for")
        if read_again is not None:
            again = [a["asked"] for a in self.asked if a["asked"] == read_again]
            if again:
                why = "; ".join(a["why"] for a in self.again if a["again"] == read_again)
                asked = ", ".join(f'{a["asked"]} (frame {a["at"] - self.first + 1})'
                                  for a in self.asked)
                holds = runs([(f.get("hold", 0) - self.before.get("hold", 0), bool(f.get("past_hold")))
                              for f in self.frames])
                self.faults.append(f"{read_again} read again ({len(again)}×"
                                   f"{', ' + why if why else ''}); asked: {asked}; "
                                   f"previews drawn: {runs([preview_of(self.before)] + [preview_of(f) for f in self.frames])}; "
                                   f"holds (begun in the step, past): {holds}")
        if icons:
            shown = [f for f in self.frames if panes_of(f) == panes_of(self.after)]
            bare = [(f["icons"]["unknown"], f["icons"]["waiting"]) for f in shown
                    if f["icons"]["unknown"] or f["icons"]["waiting"]]
            late = all(self.past_own_hold(f) for f in shown
                       if f["icons"]["unknown"] or f["icons"]["waiting"])
            if bare and late:
                self.notes.append(
                    "past the hold, rows drawn before their icons (unknown, unread): "
                    + runs(bare))
            elif bare:
                self.faults.append(
                    "rows drawn without their icon (unknown, unread): " + runs(bare))
        return self

    def held_marks(self):
        """While a pane holds the files of the folder left, they are drawn
        as the last frame not held drew them: the rows selected then stay
        so until the window changes (ADR-163), though the step changed the
        selection for the folder gone to. A frame the pane went on while
        it was drawn says it held them too (`frames::drew_left`)."""
        for i, before in enumerate(self.before["panes"]):
            drawn, lost = before, []
            for f in self.frames:
                if i >= len(f["panes"]):
                    continue
                pane = f["panes"][i]
                if not pane.get("held"):
                    drawn = pane
                elif (pane_at(i)(f) == (drawn.get("rows"), drawn.get("first"))
                      and pane.get("chosen") != drawn.get("chosen")):
                    lost.append(f"{drawn.get('chosen')} held as {pane.get('chosen')}")
            if lost:
                self.faults.append(f"pane {i + 1} held its rows without their marks: "
                                   f"{runs(lost)}")

    def drawn(self):
        """Each frame of the step, after the one before it, as the check
        reads it: its hold (`+` past it), each pane's rows and first row
        (`held`: the folder left), the preview's file and body (`held`: the
        file left), and the icons drawn unknown and unread. Said with a
        failure, to tell a flash from a check expecting too much."""
        def said(frame):
            hold = f"hold {frame.get('hold', 0)}{'+' if frame.get('past_hold') else ''}"
            panes = "; ".join(f"{p.get('rows')} {p.get('first')}{' held' if p.get('held') else ''}"
                              for p in frame["panes"])
            p = frame["preview"]
            preview = (f"{p.get('file')} {p.get('body')}{' held' if p.get('held') else ''}"
                       if p["open"] else "closed")
            icons = f"{frame['icons']['unknown']},{frame['icons']['waiting']}"
            return f"{hold} | {panes} | {preview} | icons {icons}"
        lines = [f"before: {said(self.before)}"]
        lines += [f"{i + 1}: {said(f)}" for i, f in enumerate(self.frames)]
        return lines

    def ends(self, want):
        """Where the step ended is where it says it ends."""
        pane = self.after["panes"][0] if self.after["panes"] else {}
        got = {"rows": pane.get("rows"), "first": pane.get("first"),
               "view": pane.get("view"), "file": self.after["preview"]["file"]}
        wrong = [f"{key} {got[key]!r}, not {value!r}" for key, value in want.items()
                 if value is not ANY and got[key] != value]
        if wrong:
            self.faults.append("ended elsewhere: " + "; ".join(wrong))


def act(w, name, do, drawn=True):
    """`do`, a step: what it drew, from the frame before it. `drawn` false:
    it may change nothing drawn (a step back within the hold)."""
    w.settled()
    before = w.frames[-1]
    count, asked, again = len(w.frames), len(w.asked), len(w.again)
    do()
    w.settled(drawn)
    return Step(name, before, w.frames[count:], w.asked[asked:], count, w.again[again:])


def fixture(files):
    f1 = files / "F1"
    f2 = f1 / "F2"
    far = files / "far"
    kinds = files / "kinds"
    quick = files / "quick"
    back = files / "back"
    for folder in (f2, far, kinds, quick / "one", quick / "two", files / "empty",
                   files / "after", back):
        folder.mkdir(parents=True)
    (f2 / "README.md").write_text(
        "# F2\n\nSee [the other](other.md), or [one far away](../../far/far.md).\n")
    (f2 / "other.md").write_text("# Other\n\nBack to [the README](README.md).\n")
    (f1 / "a.md").write_text("# A\n\nOn to [b](b.md).\n")
    (f1 / "b.md").write_text("# B\n\nNothing more.\n")
    (f1 / "notes.txt").write_text("plain notes\n")
    (far / "far.md").write_text("# Far\n\nA file in another folder.\n")
    (quick / "one" / "x1.txt").write_text("one\n")
    (quick / "two" / "x2.txt").write_text("two\n")
    (files / "after" / "after.txt").write_text("after\n")
    # A file and one whose preview takes longer than the hold, and
    # another such for a step of its own: the first, drawn whole where a
    # step's second key comes after it is read (a slow runner), is kept
    # once left, and shown again without being asked for (ADR-163, 5).
    (back / "a.md").write_text("# A\n\nA file to come back to.\n")
    (back / "long.txt").write_text("".join(f"line {n} of a long text\n" for n in range(150000)))
    (back / "longer.txt").write_text("".join(f"line {n} of a longer text\n"
                                             for n in range(150000)))
    # Files of many types, each its icon to find and read.
    for name, text in [
        ("page.html", "<html><body>page</body></html>\n"), ("data.json", "{}\n"),
        ("table.csv", "a,b\n1,2\n"), ("script.py", "print(1)\n"),
        ("main.rs", "fn main() {}\n"), ("style.css", "a {}\n"),
        ("notes.txt", "notes\n"), ("readme.md", "# R\n"), ("conf.toml", "a = 1\n"),
        ("doc.xml", "<a/>\n"), ("run.sh", "#!/bin/sh\n"), ("list.yaml", "a: 1\n"),
    ]:
        (kinds / name).write_text(text)
    for name in ("one", "two", "three"):
        (kinds / name).mkdir()
    # A folder no step lists before it is gone up to: the types of its
    # files shown nowhere before, their icons to read then.
    fresh = files / "fresh"
    (fresh / "inner").mkdir(parents=True)
    for name, text in [
        ("drawing.svg", "<svg xmlns='http://www.w3.org/2000/svg'/>\n"),
        ("events.ics", "BEGIN:VCALENDAR\nEND:VCALENDAR\n"),
        ("paper.tex", "\\documentclass{article}\n"),
        ("change.diff", "--- a\n+++ b\n"),
    ]:
        (fresh / name).write_text(text)
    # Found by a search, of types no step showed before: the search's files
    # wait for their icons while the folder left is drawn.
    found = files / "found"
    found.mkdir()
    for name in ("song.ogg", "clip.mkv", "font.ttf", "sheet.ods"):
        (found / name).write_bytes(b"")
    return f1, f2, far, kinds, quick


def picture(width, height):
    """A PNG of `width` by `height`, its colors running across it."""
    import struct
    import zlib
    raw = b"".join(b"\0" + b"".join(bytes((x * 255 // width, y * 255 // height, 160))
                                       for x in range(width))
                   for y in range(height))

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def document(text):
    """A PDF of one page saying `text`."""
    stream = f"BT /F1 24 Tf 72 720 Td ({text}) Tj ET".encode()
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    out = b"%PDF-1.4\n"
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    out += b"".join(b"%010d 00000 n \n" % offset for offset in offsets)
    out += (b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n"
            % (len(objects) + 1, xref))
    return out


def run_steps(w, f1, f2, far, kinds, quick):
    """Each step: what it does, and where it ends (the first pane's rows
    and first row, the preview's file; `None`, nothing)."""
    steps = []
    files = f1.parent

    def go(location, select=None, view=None):
        """Where the next step starts, settled."""
        w.cmd("navigate", {"location": str(location)})
        w.settled()
        if view:
            w.cmd("ui.view", {"id": view})
        if select:
            w.select(select)
        w.settled()

    # The preview panel shown.
    w.settled()
    if not w.frames[-1]["preview"]["open"]:
        w.cmd("ui.toggle_preview")
    in_f1 = {"rows": 4, "first": "F2"}
    in_f2 = {"rows": 2, "first": "other.md"}
    w.select("a.md")
    w.settled()
    steps.append(act(w, "file to file", lambda: w.select("b.md"))
                 .check(in_f1 | {"file": "b.md"}))
    w.select("a.md")
    steps.append(act(w, "a document's link to a file beside it",
                     lambda: w.cmd("ui.inspect", {"action": "link", "target": "b.md",
                                                  "keys": True}))
                 .check(in_f1 | {"file": "b.md"}))
    # The file left is kept as it was drawn (ADR-163, 5): Back and
    # Forward show it again, nothing read again.
    steps.append(act(w, "back after a link", lambda: w.cmd("back"))
                 .check(in_f1 | {"file": "a.md"}, read_again="a.md"))
    steps.append(act(w, "forward again", lambda: w.cmd("forward"))
                 .check(in_f1 | {"file": "b.md"}, read_again="b.md"))
    w.select("F2")
    steps.append(act(w, "a folder entered, its README shown already",
                     lambda: w.cmd("navigate", {"location": str(f2)}))
                 .check(in_f2 | {"file": "F2"}, read_again="F2"))
    steps.append(act(w, "a README's link to a file beside it",
                     lambda: w.cmd("ui.inspect", {"action": "link", "target": "other.md",
                                                  "keys": True}))
                 .check(in_f2 | {"file": "other.md"}))
    steps.append(act(w, "back to the README", lambda: w.cmd("back"))
                 .check(in_f2 | {"file": "F2"}, read_again="F2"))
    steps.append(act(w, "a README's link to another folder",
                     lambda: w.cmd("ui.inspect", {"action": "link",
                                                  "target": "../../far/far.md",
                                                  "keys": True}))
                 .check({"rows": 1, "first": "far.md", "file": "far.md"}))
    steps.append(act(w, "back from another folder", lambda: w.cmd("back"))
                 .check(in_f2 | {"file": "F2"}, read_again="F2"))
    steps.append(act(w, "up to the folder above", lambda: w.cmd("up"))
                 .check(in_f1 | {"file": "F2"}, read_again="F2"))
    # The same, to a folder whose icons are read only then (as on a slow
    # machine, where they are read later than the folder): the folder left
    # is the file shown, named as reached once the files change, not before.
    go(files / "fresh" / "inner")
    steps.append(act(w, "up to a folder whose icons are not read yet", lambda: w.cmd("up"))
                 .check({"rows": 5, "first": "inner", "file": "inner"}, read_again="inner"))
    steps.append(act(w, "a folder of many kinds",
                     lambda: w.cmd("navigate", {"location": str(kinds)}))
                 .check({"rows": 15, "first": "one", "file": "kinds"}))
    # A search shows nothing selected at once: nothing waits for it.
    go(f1, select="a.md")
    steps.append(act(w, "a search, nothing selected",
                     lambda: w.cmd("query.search", {"expr": "*.md", "root": str(f1)}))
                 .check({"rows": 4, "file": None}, streams=True, at_once=True))
    # The search left for a folder it found is kept (ADR-166): Back draws
    # it whole in the step's first frame, as it was left, nothing between,
    # and its search in place takes no row out to put it back.
    # Entered as a setup: from a search with nothing selected, the folder's
    # preview is drawn loading a frame before it is ready (PLAN, What is
    # left, 2026-12-16), a step of its own once fixed.
    w.cmd("navigate", {"location": str(f2)})
    w.settled()
    steps.append(act(w, "back to the search kept", lambda: w.cmd("back"))
                 .check({"rows": 4, "file": None}, at_once=True))
    go(files / "empty")
    steps.append(act(w, "leaving an empty folder",
                     lambda: w.cmd("navigate", {"location": str(files / "after")}))
                 .check({"rows": 1, "first": "after.txt", "file": "after"}))
    # Two steps quicker than the hold: the window goes from the first
    # state to the last, never through the one between.
    go(f1)
    steps.append(act(w, "two quick steps",
                     lambda: w.quick(("navigate", {"location": str(quick / "one")}),
                                     ("navigate", {"location": str(quick / "two")})))
                 .check({"rows": 1, "first": "x2.txt", "file": "two"}, one_hold=True))
    steps.append(act(w, "back right after a step",
                     lambda: w.quick(("navigate", {"location": str(quick / "one")}),
                                     ("back", {})))
                 .check({"rows": 1, "first": "x2.txt", "file": "two"}, read_again="two",
                        one_hold=True))
    # A, B, then A again within the hold: no switch, A shown on as drawn,
    # never read again (ADR-163, 3); B's preview takes longer than that.
    go(files / "back", select="a.md")
    steps.append(act(w, "a file and back to it within the hold",
                     lambda: w.quick(("select", {"names": ["long.txt"]}),
                                     w.asks("long.txt"),
                                     ("select", {"names": ["a.md"]})), drawn=False)
                 .check({"rows": 3, "first": "a.md", "file": "a.md"}, read_again="a.md",
                        asks="long.txt", one_hold=True))
    # A file asked for, then a search with nothing selected within the
    # hold, its files' icons read only then: nothing shows with the
    # search's files, the file held until then. A file never shown: the
    # step before may have drawn long.txt whole and kept it (its second
    # key late, two steps), which selected again is shown unasked.
    steps.append(act(w, "a file, then a search within the hold",
                     lambda: w.quick(("select", {"names": ["longer.txt"]}),
                                     w.asks("longer.txt"),
                                     ("query.search", {"expr": "*",
                                                       "root": str(files / "found")})))
                 .check({"rows": 4, "file": None}, streams=True, asks="longer.txt",
                        one_hold=True))
    # Previews kept (ADR-163, 5): a file left and come back to, selected
    # again or by Back, is drawn as it was from the step's first frame,
    # with the files, the file left never held, nothing read again; one of
    # each kind (a text, a long one read where it is shown, Markdown, a
    # picture, a document).
    kept = files / "kept"
    (kept / "sub").mkdir(parents=True)
    (kept / "sub" / "inner.txt").write_text("inner\n")
    (kept / "notes.txt").write_text("plain notes, kept\n")
    (kept / "other.txt").write_text("the file stepped to\n")
    (kept / "rows.txt").write_text("".join(f"row {n} of a text read where it is shown\n"
                                           for n in range(40000)))
    (kept / "page.md").write_text("# Kept\n\nA page to come back to, *as it was*.\n")
    (kept / "dot.png").write_bytes(picture(96, 64))
    (kept / "doc.pdf").write_bytes(document("A page to come back to"))
    in_kept = {"rows": 7, "first": "sub"}

    def kept_drawn(step, name, first=True):
        """No frame of the step draws the file left held: `name` was kept,
        whole at once; with `first`, it is drawn from the step's first
        frame."""
        held = [str(i + 1) for i, f in enumerate(step.frames) if f["preview"].get("held")]
        if held:
            step.faults.append(f"the file left drawn held (frames {', '.join(held)}): "
                               f"{name} not kept")
        if first and step.frames and step.frames[0]["preview"].get("file") != name:
            step.faults.append(f"{name} not drawn from the step's first frame "
                               f"({step.frames[0]['preview'].get('file')})")
        return step

    # Each file is left drawn whole (`whole`), as a preview is kept only so:
    # left on its way, or never drawn (a machine slow to draw), it is read
    # again by design (2026-12-10).
    for name in ("notes.txt", "rows.txt", "page.md", "dot.png", "doc.pdf"):
        go(kept, select=name)
        w.whole(name)
        w.select("other.txt")
        w.settled()
        w.whole("other.txt")
        steps.append(kept_drawn(act(w, f"{name} selected again, kept",
                                    lambda name=name: w.select(name))
                                .check(in_kept | {"file": name}, read_again=name,
                                       at_once=True), name))
    go(kept, select="page.md")
    w.whole("page.md")
    w.cmd("navigate", {"location": str(kept / "sub")})
    w.settled()
    steps.append(kept_drawn(act(w, "back to a file kept", lambda: w.cmd("back"))
                            .check(in_kept | {"file": "page.md"}, read_again="page.md"),
                            "page.md", first=False))
    go(files / "back", select="a.md")
    w.cmd("tab.new", {"location": str(far)})
    w.settled()
    steps.append(act(w, "a tab switch", lambda: w.cmd("tab.select", {"delta": -1}))
                 .check({"rows": 3, "first": "a.md", "file": "a.md"},
                        apart="ADR-163: a tab and its preview change in two steps, left for later"))
    go(quick / "two", view="grid")
    steps.append(act(w, "the grid view going into a folder",
                     lambda: w.cmd("navigate", {"location": str(f1)}))
                 .check(in_f1 | {"view": "grid", "file": "F1"}))
    # Gone into the folder under the cursor, the view lands on its first
    # entry (`views/columns.rs`, `land`).
    go(f1, view="columns", select="F2")
    steps.append(act(w, "the columns view going into a folder",
                     lambda: w.cmd("navigate", {"location": str(f2)}))
                 .check(in_f2 | {"view": "columns", "file": "other.md"}))
    w.cmd("ui.view", {"id": "list"})
    return steps


def keys_steps(w):
    """Where the keyboard goes, pressed as a user presses (issue #36): each
    part's Alt key, Escape back to the files, F6's round; outlined after a
    key. Each step says where the keyboard ended and whether outlined."""
    results = []
    w.select("a.md")
    w.settled()

    def step(name, key, part, outlined=True, drawn=True):
        w.press(key)
        w.settled(drawn)
        last = w.frames[-1]
        got = (last.get("keys"), last.get("outlined"))
        results.append((name, got == (part, outlined), f"{got}, wanted {(part, outlined)}"))

    step("Alt+P: the preview", "alt+p", "preview")
    step("Escape: back to the files", "Escape", "files")
    step("Alt+S: the sidebar", "alt+s", "sidebar")
    step("Alt+S again: back to the files", "alt+s", "files")
    step("Alt+T: the timeline, opened", "alt+t", "timeline")
    step("Escape from the timeline", "Escape", "files")
    step("F6 from the files: the timeline", "F6", "timeline")
    step("F6: the preview", "F6", "preview")
    step("F6: the sidebar", "F6", "sidebar")
    step("F6: the files again", "F6", "files")
    step("Alt+M with nothing to play: stays", "alt+m", "files", drawn=False)
    return results


def look(args, base, display, slow=None):
    """The look at a start: the portal says dark, a second late. Nothing
    kept, the first frames are light until it answers (said); kept, every
    frame is dark."""
    root = pathlib.Path(tempfile.mkdtemp(prefix="frames-look-", dir=base))
    files = root / "home" / "files"
    files.mkdir(parents=True)
    (files / "a.txt").write_text("a\n")
    w = Window(args, root, display, files, slow=slow)
    notes = []
    try:
        w.start_bus(scheme=1, delay=1.0)
        for start in ("first", "second"):
            w.start(files)
            w.until(lambda: w.frames and w.frames[-1]["dark"], 15)
            w.settled()
            # The window's own reading done and kept before it ends.
            w.until(w.kept_look, 30)
            looks = [f["dark"] for f in w.frames]
            w.stop_app()
            light = looks.count(False)
            if start == "first":
                notes.append(f"a first start, nothing kept: {light} light frame(s) "
                             f"before the portal answered, then dark")
                if not looks[-1]:
                    notes.append("FAULT: the first start never turned dark")
            elif light:
                notes.append(f"FAULT: a second start drew {light} light frame(s): "
                             + runs(["dark" if d else "light" for d in looks]))
            else:
                notes.append(f"a second start: all {len(looks)} frames dark")
    finally:
        w.stop()
        if not args.keep:
            shutil.rmtree(root, ignore_errors=True)
    return notes


def one_pass(args, base, display, only, name, slow=None):
    """Every step checked in a window of its own, its workers slow where
    `slow` says (`SKWIR_SLOW_WORKERS`), each result said with the pass's
    `name`: what failed."""
    failed = []
    if not only or "look" in only:
        for note in look(args, base, display, slow):
            print(f"look, {name}: {note}")
            if note.startswith("FAULT"):
                failed.append("look: " + note.removeprefix("FAULT: "))
    if only == ["look"]:
        return failed
    root = pathlib.Path(tempfile.mkdtemp(prefix="frames-", dir=base))
    files = root / "home" / "files"
    f1, f2, far, kinds, quick = fixture(files)
    w = Window(args, root, display, files, slow=slow)
    try:
        w.start_bus()
        w.start(f1)
        if not only or any(word != "keys" for word in only):
            for step in run_steps(w, f1, f2, far, kinds, quick):
                if only and not any(word in step.name for word in only):
                    continue
                said = "PASS" if not step.faults else "FAIL"
                print(f"{said}  {name}: {step.name}  ({len(step.frames)} frames)")
                for fault in step.faults:
                    print(f"      {fault}")
                for note in step.notes:
                    print(f"      note: {note}")
                if step.faults:
                    print("      frames drawn:")
                    for line in step.drawn():
                        print(f"        {line}")
                    failed.append(step.name)
        if not only or "keys" in only:
            w.cmd("navigate", {"location": str(f1)})
            w.settled()
            for step, passed, said in keys_steps(w):
                print(f"{'PASS' if passed else 'FAIL'}  {name}: keys: {step}  ({said})")
                if not passed:
                    failed.append(f"keys: {step}")
    finally:
        if args.keep:
            print(f"kept: {root} on {display}")
        else:
            w.stop()
            shutil.rmtree(root, ignore_errors=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--xvfb", required=True)
    parser.add_argument("--icd", required=True)
    parser.add_argument("--dbus", required=True)
    parser.add_argument("--xdotool", required=True)
    parser.add_argument("--skwir", default=str(REPO / "target" / "release" / "skwir"))
    parser.add_argument("--only", default="", help="steps whose name holds one of these words")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("--cpus", type=lambda said: {int(c) for c in said.split(",")},
                        help="the window on these processors alone (e.g. 0): a slow machine, "
                             "as a shared runner is")
    parser.add_argument("--pass", dest="passes", choices=("plain", "slow"), action="append",
                        help="run this pass alone: as it comes (plain), or with slow workers "
                             "(slow); both by default")
    parser.add_argument("--slow", default=SLOW,
                        help=f"the slow pass's delay of each job, in ms: a range or one "
                             f"(default {SLOW})")
    parser.add_argument("--seed", type=int, default=None,
                        help="the slow pass's seed (default: one at random, said)")
    parser.add_argument("--report", action="store_true", help="say failures, exit 0")
    args = parser.parse_args()
    if args.keep and args.passes != ["plain"] and args.passes != ["slow"]:
        parser.error("--keep leaves one window up: give one --pass")
    seed = args.seed if args.seed is not None else random.randrange(1 << 32)
    passes = [("plain", None), ("slow", f"{args.slow}:{seed}")]
    passes = [(name, slow) for name, slow in passes if not args.passes or name in args.passes]

    base = pathlib.Path.home() / ".cache" / "skwir-tests"
    base.mkdir(parents=True, exist_ok=True)
    xvfb, display = start_display(args)
    failed = []
    try:
        only = [word for word in args.only.split(",") if word]
        for name, slow in passes:
            said = f"SKWIR_SLOW_WORKERS={slow}" if slow else "workers as they come"
            print(f"== the {name} pass: {said}", flush=True)
            try:
                failed += [f"{name} ({said}): {step}"
                           for step in one_pass(args, base, display, only, name, slow)]
            except SystemExit as stopped:
                # What could not go on (`fail`) says its pass too.
                if isinstance(stopped.code, str):
                    raise SystemExit(f"{stopped.code}\n(the {name} pass: {said})") from None
                raise
    finally:
        if not args.keep:
            os.killpg(xvfb.pid, signal.SIGTERM)
    for failure in failed:
        print(f"FAILED  {failure}")
    if failed and not args.report:
        sys.exit(1)


if __name__ == "__main__":
    main()
