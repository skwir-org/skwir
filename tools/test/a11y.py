#!/usr/bin/env python3
"""What a screen reader hears of the real window: skwir started on an X
display and a D-Bus session of its own, with the AT-SPI registry a screen
reader talks to, told that one listens (as Orca does when it starts), then
driven by keys and read back over AT-SPI at every step
(`docs/invariants/accessibility.md`).

    just a11y-check                    # finds every tool through Nix
    tools/test/a11y.py --xvfb X --icd I --atspi A --dbus D --xdotool T
                       [--skwir B] [--keep]

Needs PyGObject and the Atspi typelib (`just a11y-check` sets PYTHONPATH and
GI_TYPELIB_PATH). It never touches the user's display, session bus, files,
settings or Trash: everything lives under ~/.cache/skwir-tests/a11y-*.
`--keep` leaves the window and its folder for a look.
"""

import argparse
import datetime
import json
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import time
import wave

import gi

gi.require_version("Atspi", "2.0")
gi.require_version("Gio", "2.0")
from gi.repository import Atspi, Gio, GLib  # noqa: E402

import drivers  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_SKWIR = str(REPO / "target/release/skwir")

# libatspi refuses the signature of AccessKit's RemoveAccessible signal, once
# per node removed (docs/invariants/accessibility.md, known gaps).
GLib.log_set_handler("dbind", GLib.LogLevelFlags.LEVEL_WARNING, lambda *_: None, None)


def fail(why):
    raise SystemExit(f"a11y: {why}")


class Window:
    def __init__(self, args):
        base = pathlib.Path.home() / ".cache" / "skwir-tests"
        base.mkdir(parents=True, exist_ok=True)
        # Short: a Unix socket's path has room for 108 bytes.
        self.root = pathlib.Path(tempfile.mkdtemp(prefix="a11y-", dir=base))
        self.home = self.root / "home"
        self.files = self.home / "files"
        self.runtime = self.root / "rt"
        self.args = args
        self.procs = []
        self.display = None
        self.bus = None
        self.app = None

    def env(self):
        drop = {"WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "AT_SPI_BUS_ADDRESS", "PS1"}
        # The window speaks English with British English's formats ("18
        # November 2026", what the steps read), whatever the session's
        # locale: its dates, numbers and order follow LC_TIME and the rest
        # (ADR-139), and a French LC_TIME named the timeline's bar in French.
        env = {k: v for k, v in os.environ.items()
               if k not in drop and k != "LANGUAGE" and not k.startswith("LC_")}
        env.update(
            LANG="en_GB.UTF-8",
            # The terminal's shell: a plain one, with nothing of the user's.
            SHELL="/bin/sh",
            # Settings kept in memory: the accessibility bus keeps there
            # that a screen reader listens (`IsEnabled`), which dconf, where
            # a desktop keeps it, refuses on a runner that has none.
            GSETTINGS_BACKEND="memory",
            DISPLAY=self.display,
            DBUS_SESSION_BUS_ADDRESS=self.bus,
            HOME=str(self.home),
            **drivers.one_mesa(self.args.icd),
            XDG_CONFIG_HOME=str(self.root / "config"),
            XDG_CACHE_HOME=str(self.root / "cache"),
            XDG_STATE_HOME=str(self.root / "state"),
            XDG_DATA_HOME=str(self.root / "data"),
            XDG_RUNTIME_DIR=str(self.runtime),
            # What the media worker plays goes nowhere: no sound card here.
            SKWIR_MEDIA_TEST_AUDIO="1",
        )
        return env

    def spawn(self, argv, log):
        proc = subprocess.Popen(
            argv, env=self.env(), stdin=subprocess.DEVNULL,
            stdout=open(self.root / log, "w"), stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        self.procs.append(proc)
        return proc

    def start(self):
        (self.files / "notes").mkdir(parents=True)
        (self.files / "empty").mkdir()
        (self.files / "notes" / "it's a draft.txt").write_text("draft\n")
        (self.files / "café list.md").write_text("# List\n- bread\n")
        (self.files / "report 2026.txt").write_text("a report\n")
        # Tags, as Dolphin writes them: what a reader hears beside its name.
        os.setxattr(self.files / "report 2026.txt", "user.xdg.tags", b"print,Places/Paris")
        self.runtime.mkdir(mode=0o700)
        config = self.root / "config" / "skwir"
        config.mkdir(parents=True)
        (config / "settings.toml").write_text("[plugins.control]\nenabled = true\n")
        self.display = self.start_display()
        self.start_bus()
        self.spawn([self.args.skwir, str(self.files)], "skwir.log")
        # Atspi reads the session bus it talks to once, when it starts.
        os.environ["DBUS_SESSION_BUS_ADDRESS"] = self.bus
        os.environ.pop("AT_SPI_BUS_ADDRESS", None)
        Atspi.init()
        if not until(lambda: self.find_app() is not None, 60):
            # Said here: a runner's folders go with it.
            said = {log: (self.root / log).read_text(errors="replace").strip()
                    for log in ("skwir.log", "atspi.log", "registryd.log")
                    if (self.root / log).exists()}
            fail("the window never came on the bus; what was said:\n"
                 + "\n".join(f"--- {log}\n{text[-3000:] or 'nothing'}"
                              for log, text in said.items()))

    def start_display(self):
        """A display of its own, from :90 up, never one the desktop may use."""
        for number in range(90, 200):
            if pathlib.Path(f"/tmp/.X{number}-lock").exists() or pathlib.Path(
                f"/tmp/.X11-unix/X{number}"
            ).exists():
                continue
            xvfb = subprocess.Popen(
                [self.args.xvfb, f":{number}", "-screen", "0", "1280x860x24", "-nolisten", "tcp"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
            )
            socket = pathlib.Path(f"/tmp/.X11-unix/X{number}")
            deadline = time.time() + 10
            while not socket.exists() and xvfb.poll() is None and time.time() < deadline:
                time.sleep(0.1)
            if socket.exists() and xvfb.poll() is None:
                self.procs.append(xvfb)
                return f":{number}"
            if xvfb.poll() is None:
                os.killpg(xvfb.pid, signal.SIGTERM)
        fail("no display free from :90 to :199")

    def start_bus(self):
        """A session bus of its own, the accessibility bus behind it, its
        registry, and the flag a screen reader raises when it starts."""
        socket = self.runtime / "bus"
        self.bus = f"unix:path={socket}"
        # Its own package's configuration: the default is the system's
        # /etc/dbus-1/session.conf, which a CI runner has not.
        self.spawn([f"{self.args.dbus}/bin/dbus-daemon",
                    f"--config-file={self.args.dbus}/share/dbus-1/session.conf",
                    "--nofork", f"--address={self.bus}"], "dbus.log")
        if not until(socket.exists, 10):
            # What the daemon said: on a CI runner, the only word of why.
            said = (self.root / "dbus.log").read_text(errors="replace").strip()
            fail(f"the session bus did not start: {said[-2000:] or 'it said nothing'}")
        libexec = pathlib.Path(self.args.atspi) / "libexec"
        self.spawn([str(libexec / "at-spi-bus-launcher"), "--launch-immediately"], "atspi.log")
        session = Gio.DBusConnection.new_for_address_sync(
            self.bus,
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
            | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
            None, None,
        )

        def owned():
            reply = session.call_sync(
                "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                "NameHasOwner", GLib.Variant("(s)", ("org.a11y.Bus",)), None, 0, -1, None,
            )
            return reply.unpack()[0]

        if not until(owned, 10):
            fail("the accessibility bus did not start")
        # The registry is a systemd service on a desktop; started here.
        self.spawn([str(libexec / "at-spi2-registryd")], "registryd.log")
        for flag in ("IsEnabled", "ScreenReaderEnabled"):
            session.call_sync(
                "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
                GLib.Variant("(ssv)", ("org.a11y.Status", flag, GLib.Variant("b", True))),
                None, 0, -1, None,
            )

    def find_app(self):
        desktop = Atspi.get_desktop(0)
        for i in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(i)
            if app is not None and app.get_name() == "skwir" and app.get_child_count() > 0:
                return app
        return None

    def frame(self):
        app = self.find_app()
        return app.get_child_at_index(0) if app else None

    def cmd(self, command, args=None):
        """A command run in the window, as a script runs it."""
        argv = [self.args.skwir, "cmd", command]
        if args is not None:
            argv.append(json.dumps(args))
        run = subprocess.run(argv, env=self.env(), capture_output=True, text=True, timeout=60)
        if run.returncode != 0:
            fail(f"`skwir cmd {command}`: {run.stderr.strip() or run.stdout.strip()}")
        try:
            return json.loads(run.stdout)
        except json.JSONDecodeError:
            return run.stdout

    def keys(self, *keys):
        """Keys pressed in the window, as a user presses them."""
        xdotool = self.args.xdotool
        env = self.env()
        wid = subprocess.run([xdotool, "search", "--name", "skwir$"], env=env,
                             capture_output=True, text=True).stdout.split()
        if not wid:
            fail("no window to send keys to")
        # No window manager: the window is given the keyboard's focus.
        subprocess.run([xdotool, "windowfocus", "--sync", wid[0]], env=env, check=True)
        for key in keys:
            subprocess.run([xdotool, "key", "--window", wid[0], key], env=env, check=True)
            time.sleep(0.3)

    def resize(self, width=None, height=None):
        """The window's size, set to `width` × `height` where given: what it
        was, as (width, height)."""
        xdotool = self.args.xdotool
        env = self.env()
        wid = subprocess.run([xdotool, "search", "--name", "skwir$"], env=env,
                             capture_output=True, text=True).stdout.split()
        if not wid:
            fail("no window to resize")
        shell = subprocess.run([xdotool, "getwindowgeometry", "--shell", wid[0]], env=env,
                               capture_output=True, text=True, check=True).stdout
        geometry = dict(line.split("=", 1) for line in shell.split() if "=" in line)
        was = (int(geometry["WIDTH"]), int(geometry["HEIGHT"]))
        if width is not None:
            subprocess.run([xdotool, "windowsize", "--sync", wid[0], str(width),
                            str(height or was[1])], env=env, check=True)
            time.sleep(0.5)
        return was

    def focused(self):
        """What a screen reader says has focus: the focused node that has no
        focused node under it."""
        frame = self.frame()
        if frame is None:
            return None
        found = None
        stack = [frame]
        while stack:
            node = stack.pop()
            if node is None:
                continue
            try:
                if has(node, "focused"):
                    found = node
                for i in range(node.get_child_count()):
                    stack.append(node.get_child_at_index(i))
            except GLib.Error:
                continue
        return found

    def type(self, text):
        """Text typed in the window."""
        subprocess.run([self.args.xdotool, "type", "--delay", "60", text],
                       env=self.env(), check=True)
        time.sleep(0.3)

    def stop(self):
        for proc in reversed(self.procs):
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
        for proc in self.procs:
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)


def has(node, state):
    return any(s.value_nick == state for s in node.get_state_set().get_states())


def said(node):
    """A node as a screen reader names it: role, name, states, position."""
    if node is None:
        return "nothing"
    attrs = node.get_attributes() or {}
    where = f" {attrs['posinset']} of {attrs['setsize']}" if "posinset" in attrs else ""
    states = [s for s in ("selected", "focused") if has(node, s)]
    return f"{node.get_role_name()} {node.get_name()!r}{where} {' '.join(states)}".strip()


def text_of(node):
    """A text field's text and where its caret is."""
    count = Atspi.Text.get_character_count(node)
    return Atspi.Text.get_text(node, 0, count), Atspi.Text.get_caret_offset(node)


class Announcements:
    """What the window announces (`object:announcement`, a live region's
    name), as a screen reader hears it."""

    def __init__(self):
        self.said = []
        self.listener = Atspi.EventListener.new(self.heard)
        self.listener.register("object:announcement")

    def heard(self, event):
        try:
            self.said.append(event.source.get_name())
        except GLib.Error:
            pass

    def hears(self, text, seconds=20):
        context = GLib.MainContext.default()
        deadline = time.time() + seconds
        while time.time() < deadline:
            while context.iteration(False):
                pass
            if text in self.said:
                return True
            time.sleep(0.1)
        print(f"  announced: {self.said}")
        return False


def within(node):
    """The names of a node's ancestors, nearest first."""
    names = []
    node = node.get_parent() if node else None
    while node is not None and node.get_role_name() != "application":
        names.append(node.get_name())
        node = node.get_parent()
    return names


def selected_in(node):
    """What a text field has selected, as offsets."""
    if Atspi.Text.get_n_selections(node) == 0:
        return None
    selected = Atspi.Text.get_selection(node, 0)
    return selected.start_offset, selected.end_offset


def reads(w, expected, seconds=20):
    """Whether the focused field's text and caret are `expected` in time."""
    read = []

    def holds():
        read[:] = [text_of(w.focused())]
        return read[0] == expected

    ok = until(holds, seconds)
    if not ok:
        print(f"  read: {read[0] if read else 'nothing'}")
    return ok


def children_of(w, role, name):
    """The children of the node `role` `name`, wherever it is."""
    stack = [w.frame()]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() == role and node.get_name() == name:
            return [node.get_child_at_index(i) for i in range(node.get_child_count())]
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return []


def nodes_of(w, role):
    """Every node of role `role` in the window, in no order."""
    found, stack = [], [w.frame()]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() == role:
            found.append(node)
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return found


def under(w, role, name, kind):
    """The nodes of role `kind` anywhere under the node `role` `name`, in
    the order a reader meets them."""
    stack = [w.frame()]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() == role and node.get_name() == name:
            found, inside = [], [node]
            while inside:
                n = inside.pop(0)
                for i in range(n.get_child_count()):
                    child = n.get_child_at_index(i)
                    if child is None:
                        continue
                    if child.get_role_name() == kind:
                        found.append(child)
                    else:
                        inside.append(child)
            return found
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return []


def names_of(w):
    """Every name in the window, wherever it is."""
    names, stack = [], [w.frame()]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        names.append(node.get_name())
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return names


def options_of(w, name):
    """The names of the options of list box `name`, wherever it is."""
    stack = [w.frame()]
    while stack:
        node = stack.pop()
        if node is None:
            continue
        if node.get_role_name() == "list box" and node.get_name() == name:
            return [node.get_child_at_index(i).get_name() for i in range(node.get_child_count())]
        stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
    return []


def check(what, holds):
    if not holds:
        fail(f"failed: {what}")
    print(f"ok: {what}")


def until(holds, seconds=20):
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            if holds():
                return True
        # A node gone while read, or no focus yet while a popup opens.
        except (GLib.Error, AttributeError, IndexError):
            pass
        time.sleep(0.2)
    return False


def hears(w, expected, seconds=20):
    """Whether the focus is `expected` (as `said` says it) within the time."""
    heard = []

    def holds():
        heard[:] = [said(w.focused())]
        return heard[0] == expected

    ok = until(holds, seconds)
    if not ok:
        print(f"  heard: {heard[0] if heard else 'nothing'}")
    return ok


def run(w):
    # The order the list shows: folders first, then files by name.
    first, second = "empty", "notes"
    check("the window is named by the folder it shows",
          until(lambda: w.frame().get_name() == "files — skwir"))

    # A first start shows the grid (`view::FIRST`): the list is heard
    # first, the grid further on.
    w.cmd("ui.view", {"id": "list"})
    w.keys()
    check("the file list has the focus, named by its folder",
          hears(w, "list box 'files' focused"))

    def path():
        parts = children_of(w, "landmark", "Path")
        links = [p.get_name() for p in parts if p.get_role_name() == "link"]
        lefts = [p.get_extents(Atspi.CoordType.WINDOW).x for p in parts]
        return links, lefts == sorted(lefts) and len(lefts) > 1

    check("the path reads from its first folder to the one shown, as on screen",
          until(lambda: path() == (["Home", "files"], True)) or print("  read:", path()))

    w.keys("Down")
    check("Down: the entry under the cursor, its place and that it is selected",
          hears(w, f"list item {first!r} 1 of 4 selected focused"))
    w.keys("Down")
    check("Down again: the next one", hears(w, f"list item {second!r} 2 of 4 selected focused"))

    def status():
        stack, found = [w.frame()], []
        while stack:
            node = stack.pop()
            if node is None:
                continue
            if node.get_role_name() == "status bar":
                found.append(node.get_name())
            stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
        return found

    check("the footer is a status line saying the count and the selection",
          until(lambda: any(s.startswith("4 items") and "1 selected" in s for s in status()))
          or print("  read:", status()))

    w.keys("ctrl+l")
    check("Ctrl+L: the address, a text field named so", hears(w, "entry 'Address' focused"))
    shown = str(w.files)
    check("it holds the folder's path, all of it selected",
          reads(w, (shown, len(shown))) and selected_in(w.focused()) == (0, len(shown)))

    # The window's language, which every node inherits from its root
    # (`a11y_language`): AT-SPI gives it as a text's "language" attribute;
    # its Locale property stays empty (accesskit_unix 0.22 answers none).
    def language():
        node = w.focused()
        return (Atspi.Text.get_default_attributes(node) or {}).get("language"), node.get_object_locale()

    check("its text says the language the window speaks (English, as en-GB)",
          until(lambda: language()[0] == "en-GB") or print("  read (language, Locale):", language()))
    print(f"  AT-SPI's Locale of it: {language()[1]!r}")
    w.keys("End", "BackSpace", "Left")
    check("what is typed and where the caret goes are read back",
          reads(w, (shown[:-1], len(shown) - 2)))
    check("the names that go on with it are a list box beside the field",
          until(lambda: w.files.name in options_of(w, "Suggestions"))
          or print("  read:", options_of(w, "Suggestions")))
    w.keys("Down")
    check("Down: the suggestion reached, said as focused",
          until(lambda: said(w.focused()).startswith(f"list item {w.files.name!r}")
                and has(w.focused(), "selected")))
    w.keys("Escape")
    check("Escape: back to the files", hears(w, f"list item {second!r} 2 of 4 selected focused"))

    # Ctrl+F: where words look stands before the text, and how deep
    # (ADR-098): the folder and its subfolders; Ctrl+Shift+F in the field,
    # the folder alone, as the switch on the card's first line says.
    def looking():
        return [n for n in names_of(w) if n and ("folder" in n or n.startswith(("Searching", "Filtering")))]

    w.keys("ctrl+f")
    check("Ctrl+F: the field, where words search a button before it, named so",
          hears(w, "entry 'Address' focused")
          and until(lambda: f"Searching {w.files.name} and below" in names_of(w))
          or print("  named:", looking()))
    w.keys("ctrl+shift+f")
    check("Ctrl+Shift+F there: the words look in the folder alone, the switch says so",
          until(lambda: f"Filtering {w.files.name}" in names_of(w)
                and "This folder only, chosen" in names_of(w))
          or print("  named:", looking()))
    w.type("?")
    check("? alone: what the field takes, the terms of a search among the options",
          until(lambda: any(o and o.startswith("kind:") for o in options_of(w, "Suggestions")))
          or print("  read:", options_of(w, "Suggestions")))
    w.keys("Escape")
    check("Escape: back to the files", hears(w, f"list item {second!r} 2 of 4 selected focused"))

    # Words typed over the folder filter it; the field let go, they are a
    # pill after the path, described as this folder's, not a search's.
    def filters():
        found, stack = [], [w.frame()]
        while stack:
            node = stack.pop()
            if node is None:
                continue
            if "this folder only" in (node.get_description() or ""):
                found.append(node.get_name())
            stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
        return found

    w.keys("ctrl+l", "ctrl+a")
    w.type(second)
    w.keys("F6")
    check("F6: the words typed stay, a pill after the path said to filter this folder only",
          until(lambda: any(second in (n or "") for n in filters()))
          or print("  read:", filters()))
    w.keys("Escape")
    check("Escape: from the sidebar F6 reached back to the files, still filtered",
          hears(w, f"list item {second!r} 1 of 1 selected focused"))
    w.keys("Escape")
    check("Escape in the files: everything shown again",
          hears(w, f"list item {second!r} 2 of 4 selected focused"))

    # Into the Trash of the window's own data folder, and back.
    third, fourth = "café list.md", "report 2026.txt"
    announced = Announcements()
    w.keys("Down", "Delete")
    check("a file trashed is announced", announced.hears(f"Moved “{third}” to Trash"))
    check("the cursor goes to the file after it, selected, as in Dolphin and Nautilus",
          hears(w, f"list item {fourth!r} 3 of 3 selected focused"))
    check("its tags as its description, by the names its chips show",
          until(lambda: (w.focused().get_description() or "") == "tagged Paris and print")
          or print("  description:", w.focused().get_description()))
    w.keys("ctrl+z")
    check("an undoing is announced too", announced.hears("Undid: move to trash")
          and until(lambda: (w.files / third).exists()))
    w.keys("Home")
    check("Home: the first entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("shift+F10")
    check("Shift+F10: the context menu, its first item said as focused",
          until(lambda: w.focused().get_role_name() == "menu item"
                and within(w.focused())[0] == "Context menu"))
    # Open With, near the top, opens a submenu. AccessKit's AT-SPI adapter
    # (0.19) says no element expandable: the row is found by its name.
    for _ in range(30):
        if w.focused().get_name() == "Open With":
            break
        w.keys("Down")
    check("Down reaches Open With, a submenu's row",
          w.focused().get_name() == "Open With" or print("  focused:", said(w.focused())))
    row = w.focused().get_name()
    w.keys("Right")
    # Its first row may be a choice: a radio item in a group named by it.
    check("Right on a submenu's row: its first item said as focused, in a menu named by that row",
          until(lambda: w.focused().get_role_name().endswith("menu item")
                and row in within(w.focused())[:2])
          or print("  row:", row, "focused:", said(w.focused()), within(w.focused())))
    w.keys("Left")
    check("Left: back to the submenu's row, in the context menu",
          until(lambda: w.focused().get_name() == row
                and within(w.focused())[0] == "Context menu")
          or print("  focused:", said(w.focused()), within(w.focused())))
    # The row of tags ready (ADR-182): a group of checks, each said by its
    # tag and whether the files have it, pressed with the menu open.
    def tags_there():
        try:
            return os.getxattr(w.files / first, "user.xdg.tags").decode()
        except OSError:
            return ""

    for _ in range(40):
        if within(w.focused())[:1] == ["Tags"]:
            break
        w.keys("Down")
    check("Down reaches the row of tags, on its first, said as a check in their group",
          until(lambda: w.focused().get_name() == "Red"
                and "check" in w.focused().get_role_name()
                and within(w.focused())[:2] == ["Tags", "Context menu"])
          or print("  focused:", said(w.focused()), within(w.focused())))
    w.keys("Right")
    check("Right: the next tag said", until(lambda: w.focused().get_name() == "Orange")
          or print("  focused:", said(w.focused())))
    w.keys("Left", "space")
    check("Space gives the tag, said checked, the menu still open",
          until(lambda: w.focused().get_name() == "Red" and has(w.focused(), "checked")
                and tags_there() == "Red")
          or print("  focused:", said(w.focused()), "tags:", tags_there()))
    w.keys("space")
    check("Space again takes it back, said unchecked",
          until(lambda: w.focused().get_name() == "Red" and not has(w.focused(), "checked")
                and tags_there() == "")
          or print("  focused:", said(w.focused()), "tags:", tags_there()))
    w.keys("Escape")
    check("Escape: back to the entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("ctrl+shift+p")
    check("Ctrl+Shift+P: the palette's highlighted command, in its dialog",
          until(lambda: w.focused().get_role_name() == "list item"
                and within(w.focused())[:2] == ["Commands", "Command palette"]))
    w.type("grid view")
    check("what is typed finds a command, said as focused",
          until(lambda: said(w.focused()).startswith("list item 'Grid view' 1 of")
                and has(w.focused(), "selected")))
    w.keys("Escape")

    w.cmd("ui.tags_prompt")
    # The field keeps the keyboard; the tags known (the fixture's) are a
    # list box beside it, the first said as focused.
    check("the tag editor: the tags known, the first said as focused, in its dialog",
          until(lambda: w.focused().get_role_name() == "list item"
                and within(w.focused())[:2] == ["Tags", "Tag editor"])
          or print("  focused:", said(w.focused()), within(w.focused())))
    w.type("draft")
    check("a tag typed is offered to add, said as focused",
          hears(w, "list item 'Add draft' 1 of 1 selected focused")
          and within(w.focused())[:2] == ["Tags", "Tag editor"])
    w.keys("Escape")

    # Jump is the address field, places first (ADR-098).
    w.cmd("ui.jump")
    check("Jump: the address field", hears(w, "entry 'Address' focused"))
    w.keys("Escape")
    check("Escape: back to the entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("F2")
    check("F2: the rename prompt's field, named by its question",
          hears(w, "entry 'Rename' focused") and within(w.focused())[0] == "Rename")
    w.keys("Escape")

    # A field that says what it takes (ADR-137): F1 lists it under the
    # field, a list box the field keeps the keyboard beside; no row is lit
    # before the arrows move, Down lights the first, said as focused, and
    # Escape puts the list away, the field heard again.
    w.cmd("ui.ask", {
        "title": "Mode", "command": "set_access", "field": "mode",
        "reference": {"title": "Modes", "groups": [{"title": "Examples", "items": [
            {"written": "u+x", "says": "Its owner may run it", "inserts": "u+x"},
            {"written": "644", "says": "Read by all, written by its owner",
             "inserts": "644"},
        ]}]},
    })
    check("a question that says what it takes: its field", hears(w, "entry 'Mode' focused"))
    w.keys("F1")
    check("F1: no row lit, the field keeps the keyboard", hears(w, "entry 'Mode' focused"))
    w.keys("Down")
    check("Down: the first of what it takes, said as focused, in its list",
          hears(w, "list item 'u+x, Its owner may run it' 1 of 2 selected focused")
          and within(w.focused())[0] == "Modes")
    w.keys("Escape")
    check("Escape: the list put away, the field heard", hears(w, "entry 'Mode' focused"))
    w.keys("Escape")

    # A form's grid of icons (Change Icon, ADR-156): its filter keeps the
    # keyboard (what is typed, an input method's, a reader's echo), the
    # cell the keys reach said as focused, as a picker's option is; Escape
    # folds it back to its button.
    w.cmd("folder_icons.choose")
    for _ in range(8):
        if until(lambda: w.focused().get_role_name() == "combo box", seconds=2):
            break
        w.keys("Tab")
    check("Change Icon: its icon field, a combo box",
          until(lambda: said(w.focused()).startswith("combo box 'Icon'"))
          or print("  focused:", said(w.focused())))
    w.keys("Return")
    check("Return: the grid unfolds, none said as focused, in its list",
          until(lambda: said(w.focused()).startswith("list item \"The theme's folder\"")
                and within(w.focused())[0] == "Icons")
          or print("  focused:", said(w.focused()), within(w.focused())))
    w.keys("Down")
    check("Down: the first icon the filter leaves",
          until(lambda: said(w.focused()).startswith("list item 'Folder'"))
          or print("  focused:", said(w.focused())))
    w.keys("Right")
    check("Right: the next along its row",
          until(lambda: said(w.focused()).startswith("list item 'New folder'"))
          or print("  focused:", said(w.focused())))
    w.keys("Home")
    check("Home: none again",
          until(lambda: said(w.focused()).startswith("list item \"The theme's folder\""))
          or print("  focused:", said(w.focused())))
    w.keys("Escape")
    check("Escape: the grid folded, its button heard",
          until(lambda: said(w.focused()).startswith("combo box 'Icon'"))
          or print("  focused:", said(w.focused())))
    w.keys("Escape")

    w.keys("ctrl+comma")
    check("Ctrl+,: the settings, their page said as the selected tab",
          hears(w, "page tab 'General' selected focused")
          and within(w.focused())[:2] == ["Pages", "Settings"])

    # A choice its owner keeps (ADR-140): named by its row, described by
    # its description and then what the value means.
    def kept(node):
        description = node.get_description() or ""
        return (node.get_name() == "Default file manager"
                and description.startswith("Which application opens folders")
                and any(said in description for said in
                        ("cannot be chosen", "also shows the files", "still shows")))
    check("and the default file manager, a combo box named by its row, what it means after its description",
          until(lambda: any(kept(node) for node in nodes_of(w, "combo box"))))
    w.keys("Escape")
    check("Escape: back to the entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    # Too narrow to list its pages, the dialog names the page shown with a
    # combo box that drops them down (`settings_view::lists_pages`).
    was = w.resize(460)
    w.keys("ctrl+comma")
    check("Ctrl+, in a narrow window: the page, a combo box of the dialog",
          hears(w, "combo box 'Page' focused") and within(w.focused())[:1] == ["Settings"])
    w.keys("space")
    check("Space: the pages dropped down, the one shown said as selected",
          hears(w, "list item 'General' selected focused")
          and within(w.focused())[:1] == ["Pages"])
    w.keys("Down")
    check("Down: the next page, the list still down",
          hears(w, "list item 'Appearance' selected focused"))
    w.keys("Escape")
    check("Escape: the list closed, the combo box again", hears(w, "combo box 'Page' focused"))
    w.keys("Return")
    check("Enter: into the page, past the search field under the header",
          until(lambda: (w.focused().get_name() or "") not in ("Page", "Search settings")
                and within(w.focused())[:1] != ["Pages"]))
    w.keys("Escape")
    w.resize(*was)
    check("Escape: back to the entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("End", "space")
    check("Space: Peek, a dialog named by the file, saying what it is and its keys",
          until(lambda: w.focused().get_role_name() == "dialog"
                and w.focused().get_name() == fourth
                and "Escape to close" in (w.focused().get_description() or "")))
    check("and the file's text, in a document named by it",
          until(lambda: "a report" in [n.get_name() for n in children_of(w, "document frame", fourth)]))
    w.keys("Escape")
    w.keys("F11")
    w.keys("F6")
    check("F6 with the preview open: the keyboard goes to what it shows, a document",
          hears(w, f"document frame {fourth!r} focused"))
    w.keys("F6")
    check("F6 again: the sidebar", until(lambda: within(w.focused())[:1] == ["Sidebar"]))
    w.keys("F6")
    check("and again: back to the files", hears(w, f"list item {fourth!r} 4 of 4 selected focused"))
    w.keys("F11", "Home")
    check("Escape: back to the entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    # Grouped (ADR-130): a heading among the rows for each group, the
    # entries' positions and count their own, a group's first entry
    # described by its group.
    def headings():
        return [n.get_name() for n in under(w, "list box", "files", "heading")]

    w.cmd("group", {"by": "kind"})
    groups = ["Folders, 2 items", "Documents, 1 item", "Text and code, 1 item"]
    check("grouped by kind: a heading for each group, named by it and its count",
          until(lambda: headings() == groups) or print("  headings:", headings()))
    w.keys("Home")
    check("Home: the first entry, 1 of 4, described by its group",
          hears(w, f"list item {first!r} 1 of 4 selected focused")
          and (w.focused().get_description() or "").startswith(groups[0]))
    w.keys("Down")
    check("Down: 2 of 4, not the first of its group, which it does not say",
          hears(w, f"list item {second!r} 2 of 4 selected focused")
          and "item" not in (w.focused().get_description() or ""))
    # A heading is a key stop (ADR-131): focused, never selected; Left
    # folds its group and Right unfolds it. The heading says it expanded or
    # not, which AccessKit's AT-SPI adapter (0.19) says of no element: what
    # is checked is its group's entries leaving the list and coming back.
    def entries():
        return [n.get_name() for n in under(w, "list box", "files", "list item")]

    w.keys("Down")
    check("Down, at the next group: its heading, focused, not selected",
          hears(w, f"heading {groups[1]!r} focused"))
    w.keys("Left")
    check("Left on the heading: its group folded, its entry gone from the list",
          until(lambda: said(w.focused()) == f"heading {groups[1]!r} focused"
                and third not in entries() and fourth in entries())
          or print("  heard:", said(w.focused()), "entries:", entries()))
    check("and its heading kept, with its count", headings() == groups)
    w.keys("Right")
    check("Right: unfolded again",
          until(lambda: said(w.focused()) == f"heading {groups[1]!r} focused"
                and third in entries())
          or print("  heard:", said(w.focused()), "entries:", entries()))
    w.keys("Down")
    check("Down from the heading: 3 of 4, its group's first, which it says",
          hears(w, f"list item {third!r} 3 of 4 selected focused")
          and (w.focused().get_description() or "").startswith(groups[1]))
    w.keys("Down", "Down")
    check("Down past the last group's heading: 4 of 4, its first",
          hears(w, f"list item {fourth!r} 4 of 4 selected focused")
          and (w.focused().get_description() or "").startswith(groups[2]))
    w.keys("ctrl+2")
    check("the grid, grouped: the same headings among its tiles",
          until(lambda: headings() == groups) or print("  headings:", headings()))
    w.keys("Home")
    check("and Home its first tile, 1 of 4, described by its group",
          hears(w, f"list item {first!r} 1 of 4 selected focused")
          and (w.focused().get_description() or "").startswith(groups[0]))
    w.keys("ctrl+3")
    check("the columns, grouped: the same headings in the folder shown's column",
          until(lambda: headings() == groups) or print("  headings:", headings()))
    w.keys("Up")
    check("Up from its first entry: its group's heading, focused",
          hears(w, f"heading {groups[0]!r} focused"))
    w.keys("Down")
    check("Down: the first entry again",
          hears(w, f"list item {first!r} 1 of 4 selected focused"))
    w.keys("ctrl+1")
    w.cmd("group", {"by": "none"})
    check("not grouped again: no heading", until(lambda: not headings()))
    w.keys("Home")
    check("Home: the first entry again", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("ctrl+2")
    check("the grid says the same entry", hears(w, f"list item {first!r} 1 of 4 selected focused"))

    w.keys("ctrl+3")
    check("the columns say it in its folder's list",
          hears(w, f"list item {first!r} 1 of 4 selected focused")
          and w.focused().get_parent().get_name() == "files")

    w.cmd("ui.view", {"id": "tree"})
    check("the tree says it as an item of the folder's tree",
          hears(w, f"tree item {first!r} selected focused")
          and w.focused().get_parent().get_role_name() == "tree")
    w.keys("Down", "Right", "Down")
    check("Right opens a folder in place: its file is said",
          hears(w, "tree item \"it's a draft.txt\" selected focused"))
    w.cmd("expand", {"mode": "collapse_all"})
    check("closed with the cursor inside, the folder takes the cursor",
          hears(w, f"tree item {second!r} selected focused"))
    w.keys("Up")

    w.cmd("ui.view", {"id": "board"})
    check("the board's columns are list boxes named by their folders",
          until(lambda: "it's a draft.txt" in options_of(w, "notes")))

    w.keys("ctrl+1", "Up", "Return")
    check("an empty folder says so", until(
        lambda: (lambda f: f is not None and f.get_role_name() == "panel"
                 and f.get_name() == "empty"
                 and "empty" in (f.get_description() or "").lower())(w.focused())))

    w.keys("F4")
    check("F4: the terminal, named so", hears(w, "terminal 'Terminal' focused"))
    w.type("echo hello-a11y")
    w.keys("Return")
    check("what it shows is read as text: the command and what it printed",
          until(lambda: text_of(w.focused())[0].count("hello-a11y") == 2, 30)
          or print("  read:", text_of(w.focused())))
    w.keys("F4")

    w.keys("F6")
    check("F6: the sidebar's first group, in the sidebar's tree",
          hears(w, "tree item 'Places' focused")
          and w.focused().get_parent().get_name() == "Sidebar")
    w.keys("Down")
    check("Down: its first place", hears(w, "tree item 'Home' focused"))

    # The fixture's files were all made today: one bar, a day, in words.
    months = ["January", "February", "March", "April", "May", "June", "July",
              "August", "September", "October", "November", "December"]
    today = datetime.date.today()
    day = f"{today.day} {months[today.month - 1]} {today.year}"
    # Out of the empty folder, back to the fixture's files.
    w.cmd("back")
    w.keys("ctrl+shift+l", "F6", "F6")
    check("Ctrl+Shift+L, F6 twice: the timeline, a list of its bars, once counted",
          hears(w, "list box 'Timeline' focused")
          and (until(lambda: options_of(w, "Timeline") == [day])
               or print("  options:", options_of(w, "Timeline"))))
    w.keys("Right")
    check("a key: the bar it is on, said as focused",
          hears(w, f"list item {day!r} 1 of 1 selected focused")
          and w.focused().get_parent().get_name() == "Timeline")
    check("and what it holds as its description",
          "files" in (w.focused().get_description() or ""))

    # A second tab brings the tabs; split, a tab is said by both its panes.
    w.cmd("tab.new")
    w.cmd("ui.split")

    def made_is_active():
        shown = [tab for tab in w.cmd("tab.list") if tab["shown"]]
        return len(shown[0]["panes"]) == 2 and shown[0]["active"] == shown[0]["panes"][1]["id"]
    check("the pane a split makes is the active one", until(made_is_active))
    check("a split tab, in the strip, is named by both its panes",
          until(lambda: "files and files" in names_of(w))
          or print("  tabs:", children_of(w, "page tab list", "Tabs")))
    w.cmd("settings.apply", {"changes": {"ui.tabs_at": "sidebar"}})
    w.cmd("ui.focus_sidebar")
    check("listed in the sidebar, the tabs are its first group",
          hears(w, "tree item 'Tabs' focused"))
    w.keys("Down")
    check("Down: the first tab", hears(w, "tree item 'files' focused"))
    w.keys("Down")
    check("Down again: the split one, the tab shown, as selected",
          hears(w, "tree item 'files and files' selected focused"))
    w.keys("Down")
    check("Down again: the row that opens another",
          hears(w, "tree item 'New tab' focused"))


def pinned_player(w):
    """The player pinned at the side panel's foot takes the keyboard (ADR-164):
    F6 goes round to it, a group named by its track; Alt+M opens the panel
    for it when the pin is in the footer. It needs the media worker beside
    the window's program (`just workers`), which plays into nothing here:
    without one, said and passed over."""
    worker = pathlib.Path(w.args.skwir).with_name("skwir-media-worker")
    if not worker.exists():
        print(f"skipped: the pinned player (no {worker.name} beside the program; `just workers`)")
        return
    sounds = w.home / "sounds"
    sounds.mkdir()
    (sounds / "a note.txt").write_text("a note\n")
    # A second of silence, as the wave module writes it.
    with wave.open(str(sounds / "tone.wav"), "wb") as tone:
        tone.setnchannels(1)
        tone.setsampwidth(2)
        tone.setframerate(8000)
        tone.writeframes(b"\0\0" * 8000)
    w.cmd("tab.new")
    w.cmd("navigate", {"location": str(sounds)})
    w.cmd("ui.focus_pane")
    check("a tab of the folder, its files listed",
          hears(w, "list box 'sounds' focused")
          and (until(lambda: options_of(w, "sounds") == ["a note.txt", "tone.wav"])
               or print("  options:", options_of(w, "sounds"))))
    w.keys("End")
    check("the track, selected", hears(w, "list item 'tone.wav' 2 of 2 selected focused"))
    w.cmd("ui.media_play")
    w.keys("Home", "F11")
    docked = "panel 'Pinned player: tone' focused"

    def round_to_dock():
        for _ in range(5):
            w.keys("F6")
            if until(lambda: said(w.focused()) == docked, 3):
                return True
        print("  heard:", said(w.focused()))
        return False

    check("F6 round the parts: the pinned player, a group named by its track", round_to_dock())
    w.keys("Escape")
    check("Escape: back to the files", hears(w, "list item 'a note.txt' 1 of 2 selected focused"))
    w.keys("F11", "alt+m")
    check("the panel closed, Alt+M: opened, its pinned player given the keyboard",
          hears(w, docked))
    w.keys("Escape")
    check("Escape: the files again", hears(w, "list item 'a note.txt' 1 of 2 selected focused"))

    # The preview off, Focus preview from the palette: the preview turned
    # on, what it shows given the keyboard once read (`keys_shown::Wanted`).
    w.keys("F11", "ctrl+shift+p")
    w.type("Focus preview")
    offered = "list item 'Focus preview' 1 of"
    check("the palette offers Focus preview", until(lambda: said(w.focused()).startswith(offered))
          or print("  heard:", said(w.focused())))
    # Behind a dialog the window's keys do nothing (`Shell::dialog_takes`).
    w.keys("alt+m", "F6")
    time.sleep(1)
    check("Alt+M and F6 behind the palette: nothing, the palette keeps the keyboard",
          said(w.focused()).startswith(offered) or print("  heard:", said(w.focused())))
    w.keys("Return")
    check("Enter: the preview on, its text given the keyboard once read",
          hears(w, "document frame 'a note.txt' focused"))


def activity_part(w):
    """Activity, open, is a part the keyboard goes to (ADR-164): Alt+A
    gives its first button the keyboard, Escape gives it back to the files
    and leaves it open, F6 reaches it last, and Alt+A in it folds it."""
    def in_activity():
        return "Activity" in within(w.focused())

    def on_files():
        node = w.focused()
        return (node is not None and node.get_role_name() in ("list item", "list box")
                and not in_activity())

    w.cmd("ui.focus_pane")
    check("the files have the keyboard", until(on_files) or print("  heard:", said(w.focused())))
    w.keys("alt+a")
    check("Alt+A: Activity open, its first button given the keyboard",
          until(lambda: in_activity() and w.focused().get_role_name() == "button")
          or print("  heard:", said(w.focused()), within(w.focused())))
    w.keys("Escape")
    check("Escape: the files, Activity left open",
          until(on_files) or print("  heard:", said(w.focused())))

    def round_to_activity():
        for _ in range(7):
            w.keys("F6")
            if until(in_activity, 3):
                return True
        print("  heard:", said(w.focused()), within(w.focused()))
        return False

    check("F6 round the parts: Activity, open, last", round_to_activity())
    w.keys("F6")
    check("F6 from Activity: round to the sidebar",
          until(lambda: within(w.focused())[:1] == ["Sidebar"]
                or "Sidebar" in within(w.focused()))
          or print("  heard:", said(w.focused()), within(w.focused())))
    w.keys("alt+a")
    check("Alt+A with the keyboard elsewhere: Activity's first button again",
          until(in_activity) or print("  heard:", said(w.focused())))
    w.keys("alt+a")
    check("Alt+A in it: folded, the keyboard back to the files",
          until(on_files) or print("  heard:", said(w.focused())))


def long_name_answer(w):
    """An answer naming a file whose name is one word wider than its card
    (underscores, no spaces, quoted, an extension) keeps its words in the
    card: the name is broken between its letters, never run out of the
    card over its glyph. `elements::beside` says in the log where texts
    run out of their row, which the window would otherwise draw unsaid."""
    folder = w.home / "long names"
    folder.mkdir()
    name = "the_quick_brown_fox_jumps_over_the_lazy_dog_again_and_again.epub"
    (folder / name).write_text("not a book\n")
    w.cmd("navigate", {"location": str(folder)})
    w.cmd("ui.focus_pane")
    check("a folder of one file with a long name, listed",
          until(lambda: options_of(w, "long names") == [name])
          or print("  options:", options_of(w, "long names")))
    log = w.root / "skwir.log"
    before = len(log.read_text(errors="replace"))

    def answer():
        stack = [w.frame()]
        while stack:
            node = stack.pop()
            if node is None:
                continue
            if node.get_role_name() in ("status bar", "alert") and name in (node.get_name() or ""):
                return node
            stack.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
        return None

    w.keys("Home", "Delete")
    check("Delete: an answer naming the file", until(lambda: answer() is not None))
    # What is checked is an absence, which no wait ends: the frames that
    # slide the answer in are given a second to be drawn and said.
    time.sleep(1)
    ran_out = [line for line in log.read_text(errors="replace")[before:].splitlines()
               if "texts run out of their row" in line]
    check("its words stay in its card, the name broken between its letters",
          not ran_out or print("  said:", ran_out[0][-300:]))


def diagram_menu(w):
    """A document's diagrams are images, named by their title, else as
    diagrams (ADR-167), and the right button's menu has a key: the Menu
    key in the preview labels them, a label typed opening its diagram's
    menu, its first item said as focused. It needs the Mermaid helper
    beside the window's program, which `just a11y-check` builds: a build
    named by `--skwir` without one is said and passed over, the release
    build's is a failure."""
    worker = pathlib.Path(w.args.skwir).with_name("skwir-mermaid-worker")
    if not worker.exists():
        if w.args.skwir == DEFAULT_SKWIR:
            fail(f"no {worker.name} beside the release build: `just a11y-check` builds it")
        print(f"skipped: the diagrams (no {worker.name} beside the program; `just workers`)")
        return
    folder = w.home / "diagrams"
    folder.mkdir()
    (folder / "flow.md").write_text(
        "# Flow\n\n```mermaid\nflowchart LR\n  accTitle: Reading a folder\n  A[Read] --> B[Show]\n```\n\n"
        "```mermaid\nflowchart LR\n  C[Kept] --> D[Shown]\n```\n"
    )
    w.cmd("navigate", {"location": str(folder)})
    w.cmd("ui.focus_pane")
    check("a folder of one document, listed",
          until(lambda: options_of(w, "diagrams") == ["flow.md"])
          or print("  options:", options_of(w, "diagrams")))
    w.keys("Home")

    def images():
        return sorted(n.get_name() for n in nodes_of(w, "image"))

    named = ["Diagram", "Reading a folder"]
    if not until(lambda: images() == named, 5):
        # The preview closed by an earlier step: opened.
        w.keys("F11")
    check("its diagrams are images, one named by its title, the other as a diagram",
          until(lambda: images() == named) or print("  images:", images()))
    w.cmd("ui.focus_preview")
    check("the preview has the keyboard", hears(w, "document frame 'flow.md' focused"))
    w.keys("Menu", "a")
    check("Menu, then the first label: the diagram's menu, its first item said as focused",
          until(lambda: w.focused().get_role_name() == "menu item"
                and w.focused().get_name() == "Open Alone")
          or print("  heard:", said(w.focused())))
    w.keys("Escape")
    check("Escape: the preview again", hears(w, "document frame 'flow.md' focused"))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--xvfb", required=True, help="the Xvfb program")
    parser.add_argument("--icd", required=True, help="a Vulkan ICD file (lavapipe's)")
    parser.add_argument("--atspi", required=True, help="at-spi2-core's store path")
    parser.add_argument("--dbus", required=True, help="dbus's store path")
    parser.add_argument("--xdotool", required=True, help="the xdotool program")
    parser.add_argument("--skwir", default=DEFAULT_SKWIR)
    parser.add_argument("--keep", action="store_true", help="leave the window running")
    args = parser.parse_args()
    if not pathlib.Path(args.skwir).exists():
        fail(f"no skwir at {args.skwir}: `cargo build --release -p skwir`")
    w = Window(args)
    try:
        w.start()
        run(w)
        pinned_player(w)
        activity_part(w)
        long_name_answer(w)
        diagram_menu(w)
        print("a11y: passed")
    finally:
        if args.keep:
            groups = " ".join(f"-{p.pid}" for p in w.procs)
            print(f"a11y: kept in {w.root} on DISPLAY={w.display}, "
                  f"DBUS_SESSION_BUS_ADDRESS={w.bus}; stop with: kill -- {groups}")
        else:
            w.stop()
            shutil.rmtree(w.root, ignore_errors=True)


if __name__ == "__main__":
    main()
