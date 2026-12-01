# ADR-087: Connect at login by the system's service manager

Status: accepted, 2026-10-24. Builds on ADR-077 (a remote folder is a
mount an installed tool makes) and ADR-086; keeps ADR-000's third
principle (no daemon). Amended 2026-12-01 (below): the entry is the
platform's, for the index too.

## Context

A remote mounted by Skwir lasts until the session ends or it is let go
of. Users asked for a remote that is there when they log in, before
Skwir starts, as a drive is. Skwir has no daemon and keeps none: it would
need one to mount at login, or the system's own service manager to do it.
The user chose the latter for the night of 2026-10-24 ("it's fine since
it's not a skwir daemon, but systemd"), and asked that its tests stay out
of their own manager.

## Decision

1. **The system's service manager mounts, never Skwir.** Connect at
   Login (a remote's menu, `remote.connect_at_login`) writes an entry for
   the user's own manager: a systemd user unit on Linux
   (`$XDG_CONFIG_HOME/systemd/user/skwir-remote-….service`, wanted by
   `default.target`), a launch agent on macOS (`~/Library/LaunchAgents`),
   a Task Scheduler logon task on Windows. Turned off, the entry is
   removed and its manager told; nothing else is kept.
2. **It runs Skwir's own mount command, in the foreground, at Skwir's
   own mount point** (`login::AtLogin`: rclone's `mount` as the connector
   runs it, telling systemd once mounted; sshfs with `-f`): Skwir knows the
   mount as its own, and Eject lets go of it as of any other. What a run
   that died left (a mount whose program is gone, its sockets) is let go
   of before the next and after it ends.
3. **What would need an answer at login is refused**: nobody is there to
   give it. Only a remote of rclone's configuration that is not
   encrypted, and an SFTP server logged in to by key (tried once with
   ssh's `BatchMode`, as the unit's will), connect at login; a server
   needing a password does not. Key login is set up from Skwir for that
   (Set Up Key Login…, ADR-086).
4. **Connecting now too, or nothing.** Turned on, the entry connects now
   where nothing is mounted at its point; where its manager fails, the
   entry is taken back. Turned off, a mount it carries stays until Eject
   or the session's end.
5. **Tests never touch the user's manager.** A unit is read by
   `systemd-analyze verify` in folders of the test's own, its command run
   as the unit would run it against servers of the test's own, and its
   installing asked of a stand-in for `systemctl` given a runtime folder of
   the test's own. A private manager of the test's own is not run: systemd's
   user manager moves every process of the cgroup it starts in into its
   `init.scope` (tried once, from a terminal: it moved that terminal's
   processes), and a cgroup of its own is one the user's manager would
   have to delegate.

## Consequences

- A mount at login outlives Skwir and needs none of it, as a mount Skwir
  made does.
- No real systemd, launchd or Task Scheduler has run one of these
  entries here: Linux's checked as described, macOS's compiled and its
  agent's file tested, Windows' task's file tested (Wine's Task Scheduler
  does not start). (Amended 2026-10-25: on Windows rclone's remotes
  connect at login, below.)
- A remote set to connect at login and then removed from rclone's
  configuration outside Skwir leaves its entry failing until turned off;
  removed from Skwir, it takes its entry along (ADR-086, amended
  2026-10-24).

## Amendments

- 2026-10-25: the user's own systemd, checked by them
  (`tools/test/login-user-systemd.sh`), started, mounted and restarted
  the unit as written, and showed what no stand-in did: turned off while
  it carries a mount, the unit's file removed and its manager reloaded,
  systemd keeps the unit running as not found and forgets its commands
  (it no longer heard rclone's notifications; once let go of by hand, its
  clean-up did not run and its point stayed). Such a mount is then as one
  Skwir made, with no manager behind it: Eject lets go of it and its
  point, the next mount there lets go of what it leaves otherwise, and
  it is not started again. The check ejects as Skwir does, and asks the
  unit's own clean-up only of a unit still set up.
- 2026-10-25: on Windows a remote of rclone's configuration connects at
  login by a logon task too. A mount there is let go of through its
  remote control on the loopback (ADR-086, 13), and a task's program is
  given nothing in its environment: its rclone serves on a port it
  chooses as it starts (a port fixed when the task is made may be taken
  by then, and reserved ranges move between boots), which its log says
  and Skwir reads back, behind a login made with the task and kept beside
  the mounts as long as the task is, rclone checking it by its SHA-1 in
  an htpasswd file (`--rc-htpasswd`): the password itself is never on
  its command line. Its log rotates where the installed rclone can
  (`--log-file-max-size`); no console is shown and nothing is asked.
  Nothing runs before or after it: WinFsp makes its folder and takes it
  away. Turned off while it carries a mount, its login stays for Eject,
  which forgets it once no task is there. The task's file and its remote
  control are tried (under Wine, with rclone's own Windows release); no
  Task Scheduler ran the task and no WinFsp mounted it.
- 2026-12-01: what writes the entry for the user's manager moved to the
  platform (`skwir_platform::service_entry`), so that the index plugin
  writes its own (ADR-089, 3): an entry described by data (a kind and an
  id, its program and arguments apart), installed (checked first,
  nothing left set up where a step fails), uninstalled (stopped before
  its files go), and a second schedule, `Periodic`: a oneshot service
  and a timer (`OnActiveSec`, not `OnStartupSec`, which runs at once for
  a timer turned on mid-session), a launch agent's `StartInterval` (no
  first delay: launchd has none), a logon trigger with a delay plus a
  time trigger repeating (a logon trigger's own repetition begins only
  at the next logon). The remote writes every file as before but the
  plist's and the task's comments, which name it.
