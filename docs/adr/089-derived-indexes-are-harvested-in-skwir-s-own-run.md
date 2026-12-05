# ADR-089: Derived indexes are harvested in Skwir's own run, never by a daemon; content stays out of skwird

Status: accepted, 2026-10-26, the user's choice, with indexing while
closed turned on in Settings (point 3); from the design review recorded
in `docs/indexing-and-ai.md`. Not built. Amends ADR-050 (skwird's open
question 4 is answered: no content in skwird; its journal feeds Skwir's
derived indexes) and keeps ADR-000's principle 3 as ADR-050 read it (a
helper that ends with Skwir is not a daemon). Brought up to date
2026-12-01, the user's choice: the plugin that owns the harvest is
`index` (was `extract`: in a file manager, extracting is unpacking an
archive), in the group Finding and overview (ADR-153); what ADR-150
built since is named where this record asked for it. Built on Linux
2026-12-01 (`skwir_core::harvest`, the index plugin, `skwir index`, the
switch): a run lists every folder of its scope and stats every file (the
check's table of folders is not kept: every file is stat-ed anyway);
skwird's journal is not read yet; without a window the pace read
logind's idle hint, which this machine's desktop (Hyprland) never sets,
so there a run read nothing, until the display's own idle notice
(2026-12-04, below); macOS and Windows compiled only. The
switch was folded with the page's other settings, twenty essentials at
most (`docs/invariants/settings.md`); it is essential as point 3 says
since 2026-12-04, two others folded for it (below). Since 2026-12-04 a
run reads skwird's journal of a root in place of a walk where it serves
(`docs/invariants/indexes.md`, "Freshness"); since 2026-12-05, the
user's choices, it walks a root at least once a day by the wall clock,
and whenever the scope's fingerprint moved (it holds the indexes'
versions, the field providers' and Skwir's own), and an index lets go
of the folder of a root no longer indexed as a run begins, a drive's
only when it is forgotten in Skwir, never because skwird stops naming it
("Scope"); since 0.9.1 a drive's index and record are keyed by its
identity, one wherever it is mounted.

## Context

- ADR-000 rules out a daemon and a database; one deletable cache.
  ADR-050 made one exception for skwird, a project of its own with three
  lifetimes (a system service, a user service, on demand), which Skwir
  may start for the session where it is installed.
- skwird's design leaves open (its question 4) whether an index of
  content belongs in skwird or in each client. skwir measured a trigram
  index on 2026-10-10: 11 % of the text, queries 5 to 175 times faster
  than the scan.
- An index of names is already "a list of what is on someone's disk"
  and skwird treats its system service as attack surface from the first
  line, answering each asker only the folders they could list. Content
  is more: a service reading every user's files would have to filter
  every chunk per asker, and would hold what no other user may see.
  Models, their caches and the user's suggestions are per user anyway.
- The user asked which lifetime indexing should have: root or user
  daemons, and how to never slow the host.
- skwird's phase 0 measured the check that proves names current without
  any watch: 52 ms warm and 1.9 s cold for 652,336 folders. That makes a
  reconciliation at the start of a session cheap, and skwird's
  `changes` journal removes even that where it covers a root.

## Decision

1. **skwird indexes names and attributes only.** Content and derived
   facts never enter it. What Skwir's indexes take from skwird is its
   enumeration (a query by kinds, size and time under a root, no walk)
   and its journal (`changes {root, since}`), which keeps them current
   where skwird covers a root live. Its session recorded both on
   2026-11-23 (its `docs/DESIGN.md`, open question 4; its plan's step D,
   `changes` live from phase 2), and Skwir's names seam carries the
   journal since ADR-150 (`names::Session::changes`, a `names::Mark`
   kept, `Journal::complete`).
2. **Derived indexes are per user, in the user's deletable cache, built
   by the harvest in Skwir's own run.** `skwir_core::harvest` runs one
   lane at `Priority::Background` in the window's process, and the
   models it needs run in a helper (`skwir-infer-worker`, ADR-093) that
   ends with the window or a minute after its last call. No daemon of
   Skwir's, nothing as root, nothing reading another user's files.
3. **Indexing while Skwir is closed is the system's service manager's,
   turned on in Settings.** A switch on the Index page, "Also while
   Skwir is closed" (`index.while_closed`, essential: it changes what
   the system runs), writes an entry for the user's own manager, as
   ADR-087's Connect at Login does: a systemd user service and its
   timer, a launch agent, a Task Scheduler task. The index plugin
   applies the switch on a worker (`on_settings_changed`); where the
   manager fails, the switch goes back off with the reason on its row,
   as ADR-087's entry is taken back. Turned off, the entry is stopped,
   then removed and its manager told (a unit removed while it runs is
   kept running and forgotten, ADR-087's amendment of 2026-10-25).
   Scripts and agents change the same switch through `settings.apply`;
   nothing else writes the entry, and never a package. Turning the
   plugin off removes it; turning the plugin on again with the switch on
   writes it again.
4. **What the entry runs is `skwir index`,** a windowless Skwir that
   reconciles and harvests under the same scope and pace, then exits:
   once a few minutes after login, then hourly (provisional; a run that
   finds nothing new costs the check). Without a window, the pace's sign
   of the user is the session's idle signal: logind's idle hint on
   Linux, where the desktop sets it (which desktops do is checked when
   built), the system's idle time on macOS and Windows. A desktop that
   gives none leaves the run reading nothing, and the Index page says
   why beside the switch. One harvest runs at a time for a user (a lock
   in the cache's `index` namespace); a windowless run that finds a
   window of Skwir open ends after its batch and leaves the harvest to
   the window and its setting. Tests never touch the user's manager
   (ADR-087's harness: `systemd-analyze verify` in folders of the
   test's own, the command run, a stand-in `systemctl`).
5. **Freshness without skwird is the check, in Skwir.** At each run the
   harvest lists again the folders whose change time moved (read before
   the entries, a second change within a tick read again next time,
   device and inode compared, as skwird's design says), then stats
   every file in scope and re-reads those whose version moved. Between
   runs, Skwir's own plans tell the indexes what they changed
   (`Executor::observe`). The proof words are skwird's four: live since,
   checked at, as of, not covered and why.
6. **Every index is an accelerator** (ADR-003's rule, kept): absent,
   damaged, of another layout, behind or over its room, Skwir walks,
   reads, or says what it has not read. Nothing waits for an index.

## Consequences

- Idle cost is zero with the plugins off and reclaimable with them on:
  the helper's pages go back when it exits; `just idle-pss` with every
  AI plugin on and idle must equal the baseline (ADR-092).
- `skwir index` joins `skwir cmd` and `skwir mcp` in the CLI; its unit
  files take ADR-087's shape and tests (a stand-in manager, the unit's
  command run).
- Without skwird, a session's first reconcile stats the scope while the
  user is idle: a fraction of a second warm for the XDG folders; the
  cold cost needs root to measure and is recorded when it is.
- skwird's `docs/DESIGN.md` and `docs/PLAN.md` took in question 4's
  answer and the journal's new place on 2026-11-23 (its own session's
  work; `docs/indexing-and-ai.md`, last section).
- A content daemon is a door closed; opening it again needs an ADR with
  a per-asker story for content.

## Amendments

### 2026-12-04: the session's idle signal is the display's own

Point 4 read logind's idle hint, "where the desktop sets it". Hyprland
and sway never set it (on 2026-12-01 it still said false after hours
unused), so there "Also while Skwir is closed" read nothing. The user's
choice: the compositor's own signal, which needs no window.

- **The session's idle signal is a platform adapter**
  (`skwir_platform::idle::Away`), the first that answers of: on Wayland,
  the compositor's idle notification (`ext-idle-notify-v1`: Hyprland,
  sway, KDE's, niri); on X11, the screen saver extension's time since
  the last input, never in a Wayland session (Xwayland hears only its own
  clients); then logind's idle hint, where the desktop has set it in
  this session (a hint never set says nothing: GNOME's sets it once it
  first goes idle); on macOS the time since the session's last input
  event (CoreGraphics' combined session state), on Windows
  `GetLastInputInfo`. None, and a run reads nothing, ends at once and
  says why, as before; a signal that goes (the session ended) ends it.
- **Away is a minute without input** (the compositor's notice is asked
  for a minute, the other times since the last input compared with it;
  logind's hint keeps the desktop's own delay). An idle inhibitor (a
  film playing) holds the compositor's notice off, as it holds off the
  screen's blanking. The user's return pauses the run before its next
  batch; a run that waited ten minutes for the session gives up until
  its next start, as before.
- **The display is the one the service manager hands:** systemd gives
  every unit its user manager's environment, into which a compositor
  imports `WAYLAND_DISPLAY` and `DISPLAY` at its start (Hyprland does it
  itself; sway's, GNOME's and KDE's session files do), so the entry
  writes none of its own, which would be wrong at the next login. A
  session whose manager holds neither has logind's hint alone. launchd's
  agents and a task with the user's interactive token run in the user's
  session, where the system's idle time is the user's.

### 2026-12-04: the switch is essential

Point 3 made "Also while Skwir is closed" essential, and it was built
folded: twenty essentials at most, a new one taking another's place,
which was the user's to choose. The user's choice: "Fill thumbnails"
(the grid) and "Continuous scrolling" (the reader) are folded, both
details of the look, each changed where it is used (the grid's View
menu, the reader's own button); "Also while Skwir is closed", which
changes what the system runs, is essential. "Reopen folders on other
drives and servers", also named, was folded already.

