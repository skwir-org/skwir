#!/usr/bin/env python3
"""What each frame of the real window draws, checked step by step: a window
changes in one frame, never through a state between two (the user's rule,
2026-12-06: no flash).

    just frames-check                       # finds Xvfb, Mesa and D-Bus through Nix
    tools/test/frames.py --xvfb X --icd I --dbus D --xdotool T [--skwir B]
                         [--only a,b] [--keep] [--report]

skwir is started on an X display of its own with `RUST_LOG` tracing
`skwir_ui::frames`, which says what each frame draws (crates/ui/src/
frames.rs): the look, whether the tab left is drawn, each pane's rows, the
preview's file, header and body, and the icons drawn with no picture.
Each step is an action (a selection, a link followed, Back, a folder
entered); the frames from it until nothing changes for a while are
checked:

- every pane and the preview go from what they drew before the step to
  what they draw after it, never through anything else (no empty body,
  no "Loading…", no other file);
- the pane and the preview change in the same frame;
- a file shown before and after is not read again (no preview asked);
- no row is drawn with its icon unknown or its picture unread, once the
  folder's files show.

The look is checked apart, against a settings portal of the check's own on
a bus of its own: a first start with nothing kept draws light until the
portal answers (said, not failed), a second draws every frame dark.

Nothing of the user's is touched: everything lives under
~/.cache/skwir-tests/frames-*, with XDG folders, a runtime folder and a
session bus of its own. `--keep` leaves the last window up, `--report`
says the failures without failing.
"""

import argparse
import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

REPO = pathlib.Path(__file__).resolve().parents[2]
# How long nothing drawn must change for a step to be over, and the most
# a step may take.
QUIET = 1.2
LONGEST = 20.0
ANSI = re.compile(r"\x1b\[[0-9;]*m")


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
    def __init__(self, args, root, display, files, portal=None):
        self.args = args
        self.root = root
        self.display = display
        self.files = files
        self.runtime = root / "rt"
        self.procs = []
        self.bus = None
        self.portal = portal
        self.log = None
        self.read_at = 0
        self.frames = []
        self.asked = []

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
            VK_ICD_FILENAMES=self.args.icd,
            XDG_CONFIG_HOME=str(self.root / "config"),
            XDG_CACHE_HOME=str(self.root / "cache"),
            XDG_STATE_HOME=str(self.root / "state"),
            XDG_DATA_HOME=str(self.root / "data"),
            XDG_RUNTIME_DIR=str(self.runtime),
            RUST_LOG="warn,skwir_ui::frames=trace",
        )
        return env

    def spawn(self, argv, log):
        proc = subprocess.Popen(
            argv, env=self.env(), stdin=subprocess.DEVNULL,
            stdout=open(self.root / log, "a"), stderr=subprocess.STDOUT,
            start_new_session=True,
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
        config = self.root / "config" / "skwir"
        config.mkdir(parents=True, exist_ok=True)
        (config / "settings.toml").write_text(
            "[plugins.control]\nenabled = true\n" + settings)
        self.log = self.root / "skwir.log"
        self.log.write_text("")
        self.read_at = 0
        self.frames, self.asked = [], []
        if self.portal:
            self.portal.restart()
        self.app = self.spawn([self.args.skwir, str(where)], "skwir.log")
        if not self.until(lambda: self.frames, 60):
            said = self.log.read_text(errors="replace")[-3000:]
            fail(f"the window drew no frame; it said:\n{said}")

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

    def settled(self):
        """Frames until what is drawn has not changed for `QUIET`."""
        started = time.time()
        while time.time() - started < LONGEST:
            time.sleep(0.05)
            self.read()
            changed = started
            last = None
            for frame in self.frames:
                now = signature(frame)
                if now != last:
                    changed = max(changed, frame["seen"])
                    last = now
            if time.time() - changed >= QUIET:
                return
        fail("the window never settled")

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
        while True:
            run = subprocess.run([self.args.skwir, "cmd", "select",
                                  json.dumps({"names": [name]})],
                                 env=self.env(), capture_output=True, text=True, timeout=60)
            if run.returncode == 0:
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
        subprocess.run([xdotool, "key", "--window", wid[0], key], env=env, check=True)

    def cmd(self, command, args=None):
        argv = [self.args.skwir, "cmd", command]
        if args is not None:
            argv.append(json.dumps(args))
        run = subprocess.run(argv, env=self.env(), capture_output=True, text=True,
                             timeout=60)
        if run.returncode != 0:
            fail(f"`skwir cmd {command}`: {run.stderr.strip() or run.stdout.strip()}")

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


def pane_of(frame):
    first = frame["panes"][0] if frame["panes"] else {}
    return (first.get("rows"), first.get("first"))


def preview_of(frame):
    p = frame["preview"]
    if not p["open"]:
        return ("closed",)
    return (p["file"], p["header"], p["body"])


def signature(frame):
    return (frame["dark"], pane_of(frame), preview_of(frame),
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


class Step:
    def __init__(self, name, before, frames, asked, first=0):
        self.name, self.before, self.frames, self.asked = name, before, frames, asked
        self.first = first
        self.after = frames[-1] if frames else before
        self.faults = []
        self.notes = []

    def between(self, of, label):
        """Each frame's `of` is the one before the step or the one after;
        past the window's hold (a slow build), a wait said ("Loading…") is
        a wait, not a flash: noted, not failed."""
        before, after = of(self.before), of(self.after)
        seen = [of(f) for f in self.frames]
        waits = [s for f, s in zip(self.frames, seen)
                 if s not in (before, after) and f.get("past_hold") and "loading" in s]
        others = [s for s in seen if s not in (before, after) and s not in waits]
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

    def check(self, together=True, read_again=None, icons=False):
        pane = self.between(pane_of, "the pane")
        preview = self.between(preview_of, "the preview")
        if together and pane is not None and preview is not None and pane != preview:
            said = (f"the pane changed at frame {pane + 1} of the step, "
                    f"the preview at {preview + 1}")
            if self.frames[min(pane, preview)].get("past_hold"):
                self.notes.append(said + " (past the hold)")
            else:
                self.faults.append(said)
        if read_again is not None:
            again = [a["asked"] for a in self.asked if a["asked"] == read_again]
            if again:
                asked = ", ".join(f'{a["asked"]} (frame {a["at"] - self.first + 1})'
                                  for a in self.asked)
                self.faults.append(f"{read_again} read again ({len(again)}×); asked: {asked}; "
                                   f"previews drawn: {runs([preview_of(self.before)] + [preview_of(f) for f in self.frames])}")
        if icons:
            shown = [f for f in self.frames if pane_of(f) == pane_of(self.after)]
            bare = [(f["icons"]["unknown"], f["icons"]["waiting"]) for f in shown
                    if f["icons"]["unknown"] or f["icons"]["waiting"]]
            late = all(f.get("past_hold") for f in shown
                       if f["icons"]["unknown"] or f["icons"]["waiting"])
            if bare and late:
                self.notes.append(
                    "past the hold, rows drawn before their icons (unknown, unread): "
                    + runs(bare))
            elif bare:
                self.faults.append(
                    "rows drawn without their icon (unknown, unread): " + runs(bare))
        return self


def act(w, name, do):
    w.settled()
    before = w.frames[-1]
    count, asked = len(w.frames), len(w.asked)
    do()
    w.settled()
    return Step(name, before, w.frames[count:], w.asked[asked:], count)


def fixture(files):
    f1 = files / "F1"
    f2 = f1 / "F2"
    far = files / "far"
    kinds = files / "kinds"
    for folder in (f2, far, kinds):
        folder.mkdir(parents=True)
    (f2 / "README.md").write_text(
        "# F2\n\nSee [the other](other.md), or [one far away](../../far/far.md).\n")
    (f2 / "other.md").write_text("# Other\n\nBack to [the README](README.md).\n")
    (f1 / "a.md").write_text("# A\n\nOn to [b](b.md).\n")
    (f1 / "b.md").write_text("# B\n\nNothing more.\n")
    (f1 / "notes.txt").write_text("plain notes\n")
    (far / "far.md").write_text("# Far\n\nA file in another folder.\n")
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
    return f1, f2, far, kinds


def run_steps(w, f1, f2, far, kinds):
    steps = []
    # The preview panel shown.
    w.settled()
    if not w.frames[-1]["preview"]["open"]:
        w.cmd("ui.toggle_preview")
    w.select("a.md")
    w.settled()
    steps.append(act(w, "file to file", lambda: w.select("b.md")).check())
    w.select("a.md")
    steps.append(act(w, "a document's link to a file beside it",
                     lambda: w.cmd("ui.inspect", {"action": "link", "target": "b.md",
                                                  "keys": True})).check())
    steps.append(act(w, "back after a link", lambda: w.cmd("back")).check())
    steps.append(act(w, "forward again", lambda: w.cmd("forward")).check())
    w.select("F2")
    steps.append(act(w, "a folder entered, its README shown already",
                     lambda: w.cmd("navigate", {"location": str(f2)}))
                 .check(read_again="F2"))
    steps.append(act(w, "a README's link to a file beside it",
                     lambda: w.cmd("ui.inspect", {"action": "link", "target": "other.md",
                                                  "keys": True})).check())
    steps.append(act(w, "back to the README", lambda: w.cmd("back")).check())
    steps.append(act(w, "a README's link to another folder",
                     lambda: w.cmd("ui.inspect", {"action": "link",
                                                  "target": "../../far/far.md",
                                                  "keys": True})).check())
    steps.append(act(w, "back from another folder", lambda: w.cmd("back")).check())
    steps.append(act(w, "up to the folder above", lambda: w.cmd("up")).check(read_again="F2"))
    steps.append(act(w, "a folder of many kinds",
                     lambda: w.cmd("navigate", {"location": str(kinds)})).check(icons=True))
    return steps


def keys_steps(w):
    """Where the keyboard goes, pressed as a user presses (issue #36): each
    part's Alt key, Escape back to the files, F6's round; outlined after a
    key. Each step says where the keyboard ended and whether outlined."""
    results = []
    w.select("a.md")
    w.settled()

    def step(name, key, part, outlined=True):
        w.press(key)
        w.settled()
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
    step("Alt+M with nothing to play: stays", "alt+m", "files")
    return results


def look(args, base, display):
    """The look at a start: the portal says dark, a second late. Nothing
    kept, the first frames are light until it answers (said); kept, every
    frame is dark."""
    root = pathlib.Path(tempfile.mkdtemp(prefix="frames-look-", dir=base))
    files = root / "home" / "files"
    files.mkdir(parents=True)
    (files / "a.txt").write_text("a\n")
    w = Window(args, root, display, files)
    notes = []
    try:
        w.start_bus(scheme=1, delay=1.0)
        for start in ("first", "second"):
            w.start(files)
            w.until(lambda: w.frames[-1]["dark"], 15)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--xvfb", required=True)
    parser.add_argument("--icd", required=True)
    parser.add_argument("--dbus", required=True)
    parser.add_argument("--xdotool", required=True)
    parser.add_argument("--skwir", default=str(REPO / "target" / "release" / "skwir"))
    parser.add_argument("--only", default="", help="steps whose name holds one of these words")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("--report", action="store_true", help="say failures, exit 0")
    args = parser.parse_args()

    base = pathlib.Path.home() / ".cache" / "skwir-tests"
    base.mkdir(parents=True, exist_ok=True)
    xvfb, display = start_display(args)
    faults = 0
    try:
        only = [word for word in args.only.split(",") if word]
        if not only or "look" in only:
            for note in look(args, base, display):
                print(f"look: {note}")
                faults += note.startswith("FAULT")
        if only == ["look"]:
            return
        root = pathlib.Path(tempfile.mkdtemp(prefix="frames-", dir=base))
        files = root / "home" / "files"
        f1, f2, far, kinds = fixture(files)
        w = Window(args, root, display, files)
        try:
            w.start_bus()
            w.start(f1)
            if not only or any(word != "keys" for word in only):
                for step in run_steps(w, f1, f2, far, kinds):
                    if only and not any(word in step.name for word in only):
                        continue
                    said = "PASS" if not step.faults else "FAIL"
                    print(f"{said}  {step.name}  ({len(step.frames)} frames)")
                    for fault in step.faults:
                        print(f"      {fault}")
                    for note in step.notes:
                        print(f"      note: {note}")
                    faults += bool(step.faults)
            if not only or "keys" in only:
                w.cmd("navigate", {"location": str(f1)})
                w.settled()
                for name, passed, said in keys_steps(w):
                    print(f"{'PASS' if passed else 'FAIL'}  keys: {name}  ({said})")
                    faults += not passed
        finally:
            if args.keep:
                print(f"kept: {root} on {display}")
            else:
                w.stop()
                shutil.rmtree(root, ignore_errors=True)
    finally:
        if not args.keep:
            os.killpg(xvfb.pid, signal.SIGTERM)
    if faults and not args.report:
        sys.exit(1)


if __name__ == "__main__":
    main()
