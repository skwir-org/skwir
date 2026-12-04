//! An entry for the user's own service manager (ADR-087, ADR-089): a
//! program of Skwir's the system runs from each login, or a few minutes
//! after it and then on a schedule, never a daemon of Skwir's. A systemd
//! user unit on Linux (a service, and a timer of its own for a schedule),
//! a launch agent on macOS, a Task Scheduler task on Windows. Nothing is
//! kept but the manager's files.
//!
//! An entry is data ([`Entry`]): what names it (a kind and an id), what
//! its manager shows of it, the command it runs as separate arguments
//! (never a shell's line), and when ([`Schedule`]). Each manager's file is
//! written from it here, every word quoted as that manager reads it back
//! ([`systemd_unit`], [`systemd_timer`], [`launch_agent`],
//! [`scheduled_task`]), on every system whichever one runs it, so that
//! each is tested everywhere. What it runs is its owner's: a remote's
//! mount (Connect at Login), the index's `skwir index`.
//!
//! Removing an entry stops it first, unless its owner keeps what it
//! carries running: systemd keeps a unit whose file was removed while it
//! runs running, as not found, and forgets its commands (ADR-087's
//! amendment of 2026-10-25). Where its manager fails to set an entry up,
//! nothing of it is left.
//!
//! Tests never touch the user's manager: a [`Manager`] names its folder,
//! its program and, on Linux, the runtime folder its manager is found
//! through, and a test names a stand-in of its own.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use skwir_core::cancel::CancelToken;
use skwir_core::words;

/// How long its manager may take to start an entry now: a remote's mount
/// waits for a cloud's first listing.
const PATIENCE: Duration = Duration::from_secs(120);

/// The shortest interval of a [`Schedule::Periodic`]: the Task Scheduler
/// repeats nothing faster.
const SHORTEST: Duration = Duration::from_secs(60);

/// When its manager runs an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Schedule {
    /// From each login, kept running: started again when it fails, ten
    /// seconds apart at least (a minute on Windows), and never a second
    /// at once. A remote's mount.
    #[default]
    AtLogin,
    /// Once `after_login` after each login, then every `every` (a minute
    /// at least), each run ending by itself, in the background, never two
    /// at once. A missed run (the machine asleep) is not made up for
    /// beyond one. Each manager, as it can:
    ///
    /// - systemd: a `oneshot` service at the lowest priority its user may
    ///   give (`Nice=19`, the lowest best-effort I/O), started by a timer
    ///   of its own. The timer's first run is `OnActiveSec=`, from when
    ///   the timer starts: with the user's manager at login, or when it is
    ///   set going ([`Manager::install`]). Not `OnStartupSec=`, which a
    ///   timer started past it (turned on in a session) runs at once. The
    ///   next are `OnUnitActiveSec=`, from each run's start, on a clock
    ///   that stops while the machine sleeps. `Persistent=` is left out:
    ///   it makes up only for calendar timers.
    /// - launchd: `StartInterval`, `RunAtLoad`, as a background process
    ///   (`ProcessType`). launchd delays no first run: loaded at login it
    ///   runs at once (without `RunAtLoad`, the first would wait a whole
    ///   interval), so `after_login` is not said there.
    /// - The Task Scheduler: a logon trigger delayed by `after_login`, and
    ///   a time trigger repeating every `every` from a boundary long past,
    ///   while the user is logged in. A logon trigger's own repetition
    ///   would begin at the next login only: turned on in a session that
    ///   lasts weeks, it would not run in it.
    Periodic {
        after_login: Duration,
        every: Duration,
    },
}

/// A command its manager runs around an entry's own: systemd's
/// `ExecStartPre=`, `ExecStop=`, `ExecStopPost=`. launchd and the Task
/// Scheduler have none: an owner wanting one there runs its command
/// through a script of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// A whole path: systemd looks for none on `PATH`.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Its failure is let pass (systemd's `-`).
    pub may_fail: bool,
}

/// What the user's service manager runs, and when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// What entries of its kind are for, a word of ASCII lowercase
    /// letters (`remote`, `index`): every name its managers know it by
    /// begins with it.
    pub kind: &'static str,
    /// Which of its kind it is (`rclone/rclone://gdrive/`), or empty for
    /// the one entry of its kind.
    pub id: String,
    /// What its manager shows of it, on one line, in English (other
    /// programs show it): "Connect gdrive at login (Skwir)".
    pub description: String,
    /// The line above it in its file, in English: who made it and how it
    /// goes ("Made by Skwir: … Turned off in Skwir, it is removed.").
    pub comment: String,
    /// The program it runs, a whole path: no manager looks on `PATH` as a
    /// shell does.
    pub program: PathBuf,
    /// Its arguments, each handed to it as it is.
    pub args: Vec<OsString>,
    pub schedule: Schedule,
    /// What runs before its program starts (systemd's alone, [`Step`]).
    pub before: Vec<Step>,
    /// What stops it (systemd's alone).
    pub stop: Vec<Step>,
    /// What runs once it ended, however (systemd's alone).
    pub after: Vec<Step>,
    /// It tells systemd once started (`sd_notify`: `Type=notify`); else
    /// systemd counts it started once its program is (`Type=exec`). A
    /// periodic entry is `oneshot` whatever this says.
    pub notifies: bool,
    /// What its program exits with, besides 0, that is a stop and never a
    /// failure (systemd's `SuccessExitStatus=`).
    pub stopped_with: Vec<u8>,
    /// systemd orders it after the network, where its user manager knows
    /// of one (`network-online.target`, which most have not).
    pub after_network: bool,
}

impl Entry {
    /// Whether every word its manager is handed is text it reads: UTF-8,
    /// no control character but a tab or a new line. [`Manager::install`]
    /// asks it first.
    ///
    /// # Errors
    /// Naming the first part that is not.
    pub fn check(&self) -> anyhow::Result<()> {
        let steps = || self.before.iter().chain(&self.stop).chain(&self.after);
        let programs = std::iter::once(&self.program)
            .chain(steps().map(|step| &step.program))
            .map(|program| program.as_os_str());
        let args = self
            .args
            .iter()
            .chain(steps().flat_map(|step| &step.args))
            .map(OsString::as_os_str);
        for part in programs.chain(args) {
            readable(part)?;
        }
        Ok(())
    }
}

/// `part` as text a service manager's file holds: UTF-8, no control
/// character but a tab or a new line.
///
/// # Errors
/// Where it is not.
pub fn readable(part: &OsStr) -> anyhow::Result<&str> {
    let text = part.to_str().ok_or_else(|| {
        anyhow::anyhow!(words!(
            service_entry_not_text = "{ $part } is not text a service manager reads",
            part = skwir_core::words::Arg::from(Path::new(part)),
            note = "part: a path or an argument of a command the system's service manager runs for Skwir (connecting a server at login, indexing while Skwir is closed)."
        ))
    })?;
    anyhow::ensure!(
        !text
            .chars()
            .any(|c| c.is_ascii_control() && !matches!(c, '\t' | '\n')),
        words!(
            service_entry_control_character =
                "{ $part } holds a character a service manager does not read",
            part = skwir_core::words::Name(text.escape_debug().to_string()),
            note = "part: a path or an argument of a command the system's service manager runs for Skwir (connecting a server at login, indexing while Skwir is closed)."
        )
    );
    Ok(text)
}

// Names.

/// A byte a unit's name or a launch agent's label holds as it is.
fn unit_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'.')
}

/// What a unit of `kind`'s `id` is named after: `skwir/<kind>/<id>`, or
/// `skwir/<kind>` for the one entry of its kind.
fn unit_path(kind: &str, id: &str) -> String {
    debug_assert!(!kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase()));
    if id.is_empty() {
        format!("skwir/{kind}")
    } else {
        format!("skwir/{kind}/{id}")
    }
}

/// The systemd service of `kind`'s `id`: `skwir/<kind>/<id>` escaped as
/// `systemd-escape` escapes (which reads it back, `-u`), as systemd names
/// a mount's unit by its folder: `skwir-remote-rclone-rclone:--gdrive-.service`,
/// `skwir-index.service`. Past systemd's 255 bytes, cut and told apart by
/// a hash of the whole.
pub fn unit_name(kind: &str, id: &str) -> String {
    fitted(
        &escaped(&unit_path(kind, id), "\\x", unit_byte),
        "\\x",
        ".service",
        255,
    )
}

/// The systemd timer of a periodic entry, beside its service
/// ([`unit_name`]): `skwir-index.timer`. It names its service itself
/// (`Unit=`), so the two may be cut apart past 255 bytes.
pub fn timer_name(kind: &str, id: &str) -> String {
    fitted(
        &escaped(&unit_path(kind, id), "\\x", unit_byte),
        "\\x",
        ".timer",
        255,
    )
}

/// The launch agent's label of `kind`'s `id`, its file's name too
/// (`<label>.plist`): `org.skwir.skwir.<kind>.` and the id escaped as a
/// unit's name is, or `org.skwir.skwir.<kind>` for the one of its kind.
pub fn agent_label(kind: &str, id: &str) -> String {
    let mut label = format!("org.skwir.skwir.{kind}");
    if !id.is_empty() {
        label.push('.');
        label.push_str(&escaped(id, "\\x", unit_byte));
    }
    fitted(&label, "\\x", "", 249)
}

/// The task's name of `kind`'s `id`, in Skwir's folder of the Task
/// Scheduler (`Skwir\remote-rclone-rclone_x3a--gdrive-`, `Skwir\index`):
/// the id escaped as a unit's name is, its escapes marked `_x` and `:`
/// escaped too, which a task's name cannot hold.
pub fn task_name(kind: &str, id: &str) -> String {
    let mut name = kind.to_owned();
    if !id.is_empty() {
        name.push('-');
        name.push_str(&escaped(id, "_x", |b| {
            b.is_ascii_alphanumeric() || b == b'.'
        }));
    }
    format!("Skwir\\{}", fitted(&name, "_x", "", 200))
}

/// The tasks `schtasks /Query /FO CSV /NH` lists, by the names
/// [`task_name`] gives (`Skwir\remote-…`): each line's first field, its
/// leading `\` left out.
pub fn task_names(listed: &str) -> HashSet<String> {
    listed
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.split_once('"'))
        .map(|(name, _)| name.trim_start_matches('\\').to_owned())
        .collect()
}

/// `text` escaped as systemd escapes a name (`systemd-escape`): `/` as `-`,
/// a byte `kept` takes as it is (but a `.` first), any other as `mark` and
/// its two hexadecimal digits.
fn escaped(text: &str, mark: &str, kept: fn(u8) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'/' => out.push('-'),
            b'.' if at == 0 => {
                let _ = write!(out, "{mark}{byte:02x}");
            }
            byte if kept(byte) => out.push(char::from(byte)),
            byte => {
                let _ = write!(out, "{mark}{byte:02x}");
            }
        }
    }
    out
}

/// `name` and `suffix`, `most` bytes at most: a longer name cut where no
/// escape (`mark` and two digits) is cut in two, a hash of the whole after.
fn fitted(name: &str, mark: &str, suffix: &str, most: usize) -> String {
    if name.len() + suffix.len() <= most {
        return format!("{name}{suffix}");
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    let hash = format!("-{hash:016x}");
    let mut cut = most - suffix.len() - hash.len();
    let escape = mark.len() + 2;
    if let Some(start) =
        (cut.saturating_sub(escape - 1)..cut).find(|&at| name[at..].starts_with(mark))
    {
        cut = start;
    }
    format!("{}{hash}{suffix}", &name[..cut])
}

// systemd.

/// The systemd user service that runs `entry` (`systemd.service`), every
/// word quoted as systemd reads it back exactly ([`exec_word`]).
///
/// From each login ([`Schedule::AtLogin`]): `Type=notify` where it tells
/// once started, else `exec`; started again ten seconds after it fails,
/// its [`Entry::stopped_with`] a stop; wanted by `default.target`. On a
/// schedule: `oneshot`, at the lowest priority, wanted by nothing: its
/// timer ([`systemd_timer`]) starts it.
pub fn systemd_unit(entry: &Entry) -> String {
    let mut unit = String::new();
    let _ = writeln!(unit, "# {}", unit_text(&entry.comment));
    unit.push_str("[Unit]\n");
    let _ = writeln!(unit, "Description={}", unit_value(&entry.description));
    if entry.after_network {
        unit.push_str("Wants=network-online.target\nAfter=network-online.target\n");
    }
    let kind = match entry.schedule {
        Schedule::Periodic { .. } => "oneshot",
        Schedule::AtLogin if entry.notifies => "notify",
        Schedule::AtLogin => "exec",
    };
    let _ = write!(unit, "\n[Service]\nType={kind}\n");
    for step in &entry.before {
        let _ = writeln!(unit, "ExecStartPre={}", step_line(step));
    }
    let _ = writeln!(unit, "ExecStart={}", exec_line(&entry.program, &entry.args));
    for step in &entry.stop {
        let _ = writeln!(unit, "ExecStop={}", step_line(step));
    }
    for step in &entry.after {
        let _ = writeln!(unit, "ExecStopPost={}", step_line(step));
    }
    if !entry.stopped_with.is_empty() {
        let codes: Vec<String> = entry.stopped_with.iter().map(u8::to_string).collect();
        let _ = writeln!(unit, "SuccessExitStatus={}", codes.join(" "));
    }
    match entry.schedule {
        Schedule::AtLogin => unit.push_str(
            "Restart=on-failure\n\
             RestartSec=10s\n\
             \n\
             [Install]\n\
             WantedBy=default.target\n",
        ),
        Schedule::Periodic { .. } => unit.push_str(
            "Nice=19\n\
             IOSchedulingClass=best-effort\n\
             IOSchedulingPriority=7\n",
        ),
    }
    unit
}

/// The systemd user timer that starts a periodic `entry`'s service
/// (`systemd.timer`, [`Schedule::Periodic`] says how), wanted by
/// `timers.target`; `None` for an entry run from each login.
pub fn systemd_timer(entry: &Entry) -> Option<String> {
    let Schedule::Periodic { after_login, every } = entry.schedule else {
        return None;
    };
    Some(format!(
        "# {comment}\n\
         [Unit]\n\
         Description={description}\n\
         \n\
         [Timer]\n\
         Unit={service}\n\
         OnActiveSec={after}s\n\
         OnUnitActiveSec={every}s\n\
         \n\
         [Install]\n\
         WantedBy=timers.target\n",
        comment = unit_text(&entry.comment),
        description = unit_value(&entry.description),
        service = unit_name(entry.kind, &entry.id),
        after = seconds(after_login),
        every = seconds(every.max(SHORTEST)),
    ))
}

/// `d` in whole seconds, a part of one counted as one.
fn seconds(d: Duration) -> u64 {
    d.as_secs() + u64::from(d.subsec_nanos() > 0)
}

/// `text` on one line of a unit: a control character as a space. A value
/// writes its `%` as `%%` ([`unit_value`]); a comment does not.
fn unit_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// `text` as a unit's value on one line: a `%` as `%%` (a specifier
/// otherwise).
fn unit_value(text: &str) -> String {
    unit_text(text).replace('%', "%%")
}

/// `step` as a systemd command line, `-` before it where it may fail.
fn step_line(step: &Step) -> String {
    let line = exec_line(&step.program, &step.args);
    if step.may_fail {
        format!("-{line}")
    } else {
        line
    }
}

/// `program` run with `args`, as a systemd command line. Through `/bin/sh`,
/// which runs it in its place, where systemd refuses its path (it holds a
/// quote, a backslash or a control character).
fn exec_line(program: &Path, args: &[OsString]) -> String {
    let program = program.to_string_lossy();
    let mut line = if program.contains(['"', '\'', '\\']) || program.chars().any(char::is_control) {
        format!(
            "/bin/sh -c {} {}",
            exec_word(r#"exec "$0" "$@""#, true),
            exec_word(&program, true)
        )
    } else {
        exec_word(&program, false)
    };
    for arg in args {
        line.push(' ');
        line.push_str(&exec_word(&arg.to_string_lossy(), true));
    }
    line
}

/// `word` as a word of a systemd command line (`systemd.syntax`'s
/// quoting): in double quotes, a backslash and a quote escaped, a control
/// character as a C escape, `%` as `%%` (a specifier otherwise). An
/// argument's `$` is `$$` (a variable otherwise); the program's path is
/// not substituted.
fn exec_word(word: &str, argument: bool) -> String {
    let mut out = String::with_capacity(word.len() + 2);
    out.push('"');
    for c in word.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '%' => out.push_str("%%"),
            '$' if argument => out.push_str("$$"),
            c if c.is_ascii_control() => {
                let _ = write!(out, "\\x{:02x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// launchd.

/// The launch agent that runs `entry` (`launchd.plist`), its program and
/// arguments word for word. From each login: at load, again when it
/// fails (`KeepAlive`), ten seconds apart at least. On a schedule: at
/// load and every interval, as a background process
/// ([`Schedule::Periodic`] says what launchd cannot).
pub fn launch_agent(entry: &Entry) -> String {
    let mut plist = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
    );
    let _ = write!(
        plist,
        "<!-- {} -->\n<plist version=\"1.0\">\n<dict>\n",
        xml_comment(&entry.comment)
    );
    let _ = writeln!(
        plist,
        "  <key>Label</key>\n  <string>{}</string>",
        xml_text(&agent_label(entry.kind, &entry.id))
    );
    plist.push_str("  <key>ProgramArguments</key>\n  <array>\n");
    let words = std::iter::once(entry.program.as_os_str())
        .chain(entry.args.iter().map(OsString::as_os_str));
    for word in words {
        let _ = writeln!(
            plist,
            "    <string>{}</string>",
            xml_text(&word.to_string_lossy())
        );
    }
    plist.push_str(
        "  </array>\n\
         \x20 <key>RunAtLoad</key>\n  <true/>\n",
    );
    match entry.schedule {
        Schedule::AtLogin => plist.push_str(
            "  <key>KeepAlive</key>\n  <dict>\n    <key>SuccessfulExit</key>\n    <false/>\n  </dict>\n\
             \x20 <key>ThrottleInterval</key>\n  <integer>10</integer>\n",
        ),
        Schedule::Periodic { every, .. } => {
            let _ = write!(
                plist,
                "  <key>StartInterval</key>\n  <integer>{}</integer>\n\
                 \x20 <key>ProcessType</key>\n  <string>Background</string>\n",
                seconds(every.max(SHORTEST))
            );
        }
    }
    plist.push_str("</dict>\n</plist>\n");
    plist
}

// The Task Scheduler.

/// The Task Scheduler's task that runs `entry` for `user` (`DOMAIN\name`):
/// hidden, no time limit, never a second at once, its program and
/// arguments word for word ([`windows_command_line`]). From each login:
/// started again a minute after it fails. On a schedule: a logon trigger
/// and a repeating time trigger ([`Schedule::Periodic`]), at the Task
/// Scheduler's below-normal priority. Registered by
/// `schtasks /Create /XML`.
pub fn scheduled_task(entry: &Entry, user: &str) -> String {
    let user = xml_text(user);
    let (triggers, settings) = match entry.schedule {
        Schedule::AtLogin => (
            format!(
                "\x20   <LogonTrigger>\n\
                 \x20     <Enabled>true</Enabled>\n\
                 \x20     <UserId>{user}</UserId>\n\
                 \x20   </LogonTrigger>\n"
            ),
            "\x20   <RestartOnFailure>\n\
             \x20     <Interval>PT1M</Interval>\n\
             \x20     <Count>999</Count>\n\
             \x20   </RestartOnFailure>\n"
                .to_owned(),
        ),
        Schedule::Periodic { after_login, every } => (
            format!(
                "\x20   <LogonTrigger>\n\
                 \x20     <Enabled>true</Enabled>\n\
                 \x20     <UserId>{user}</UserId>\n\
                 \x20     <Delay>{after}</Delay>\n\
                 \x20   </LogonTrigger>\n\
                 \x20   <TimeTrigger>\n\
                 \x20     <Repetition>\n\
                 \x20       <Interval>{every}</Interval>\n\
                 \x20       <StopAtDurationEnd>false</StopAtDurationEnd>\n\
                 \x20     </Repetition>\n\
                 \x20     <StartBoundary>2000-01-01T00:00:00</StartBoundary>\n\
                 \x20     <Enabled>true</Enabled>\n\
                 \x20   </TimeTrigger>\n",
                after = task_duration(after_login),
                every = task_duration(every.max(SHORTEST)),
            ),
            "\x20   <Priority>7</Priority>\n".to_owned(),
        ),
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
         <!-- {comment} -->\n\
         <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\n\
         \x20 <RegistrationInfo>\n\
         \x20   <Description>{description}</Description>\n\
         \x20 </RegistrationInfo>\n\
         \x20 <Triggers>\n\
         {triggers}\
         \x20 </Triggers>\n\
         \x20 <Principals>\n\
         \x20   <Principal id=\"Author\">\n\
         \x20     <UserId>{user}</UserId>\n\
         \x20     <LogonType>InteractiveToken</LogonType>\n\
         \x20     <RunLevel>LeastPrivilege</RunLevel>\n\
         \x20   </Principal>\n\
         \x20 </Principals>\n\
         \x20 <Settings>\n\
         \x20   <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n\
         \x20   <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n\
         \x20   <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n\
         \x20   <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\n\
         \x20   <Hidden>true</Hidden>\n\
         {settings}\
         \x20   <Enabled>true</Enabled>\n\
         \x20 </Settings>\n\
         \x20 <Actions Context=\"Author\">\n\
         \x20   <Exec>\n\
         \x20     <Command>{command}</Command>\n\
         \x20     <Arguments>{arguments}</Arguments>\n\
         \x20   </Exec>\n\
         \x20 </Actions>\n\
         </Task>\n",
        comment = xml_comment(&entry.comment),
        description = xml_text(&entry.description),
        command = xml_text(&entry.program.to_string_lossy()),
        arguments = xml_text(&windows_command_line(&entry.args)),
    )
}

/// `d` as the Task Scheduler writes a duration (`PT1H`, `PT5M`,
/// `PT1M30S`, `PT0S`), in whole seconds.
fn task_duration(d: Duration) -> String {
    let total = seconds(d);
    let (hours, minutes, secs) = (total / 3600, total / 60 % 60, total % 60);
    let mut out = String::from("PT");
    if hours > 0 {
        let _ = write!(out, "{hours}H");
    }
    if minutes > 0 {
        let _ = write!(out, "{minutes}M");
    }
    if secs > 0 || total == 0 {
        let _ = write!(out, "{secs}S");
    }
    out
}

/// `args` as one command line Windows splits back into them (the C
/// runtime's rules, `CommandLineToArgvW`'s): a word with no space, tab or
/// quote as it is; any other in quotes, a quote and the backslashes before
/// it escaped, and those before the closing quote doubled.
pub fn windows_command_line(args: &[OsString]) -> String {
    let mut line = String::new();
    for arg in args {
        let arg = arg.to_string_lossy();
        if !line.is_empty() {
            line.push(' ');
        }
        if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
            line.push_str(&arg);
            continue;
        }
        line.push('"');
        let mut backslashes = 0;
        for c in arg.chars() {
            match c {
                '\\' => backslashes += 1,
                '"' => {
                    line.push_str(&"\\".repeat(backslashes * 2 + 1));
                    line.push('"');
                    backslashes = 0;
                }
                c => {
                    line.push_str(&"\\".repeat(backslashes));
                    line.push(c);
                    backslashes = 0;
                }
            }
        }
        line.push_str(&"\\".repeat(backslashes * 2));
        line.push('"');
    }
    line
}

/// `text` as XML's text or an attribute's value holds it: its markup
/// escaped, a control character as a character reference (a parser keeps
/// a tab and a new line so, and drops none).
fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => {
                let _ = write!(out, "&#x{:x};", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// `text` as an XML comment holds it, which takes no reference: a control
/// character as a space, two hyphens in a row (which end a comment) and a
/// last one (before the closing `-->`) parted by a space.
fn xml_comment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '-' && out.ends_with('-') {
            out.push(' ');
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    if out.ends_with('-') {
        out.push(' ');
    }
    out
}

// The manager.

/// The service manager entries go to, and the program it is asked
/// through: the user's own ([`Manager::user`]), or a stand-in a test
/// names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manager {
    /// Where its entries' files are: systemd's
    /// `$XDG_CONFIG_HOME/systemd/user`, launchd's `~/Library/LaunchAgents`;
    /// on Windows, where a task's file is written for `schtasks` to read.
    pub folder: PathBuf,
    /// What it is asked through: `systemctl`, `launchctl`, `schtasks`.
    pub program: PathBuf,
    /// On Linux, the runtime folder `systemctl --user` finds its manager
    /// in, its environment holding nothing else: a manager of a test's
    /// own. `None`: as Skwir's environment says, the user's.
    pub runtime: Option<PathBuf>,
}

/// Setting entries up is not available on this system yet, said.
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn not_yet_here() -> anyhow::Error {
    skwir_core::system::not_yet_words(words!(
        service_entry_not_yet =
            "Running a program by the system's service manager is not available on { $system } yet",
        system = skwir_core::system::named(),
        note = "Why a server does not connect at login, or Skwir does not index while closed: Skwir does not ask this system's service manager yet. system: the system's name."
    ))
    .into()
}

/// What its file at `file` being read-only says: a link to a file that
/// cannot be written.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn read_only(file: &Path) -> skwir_core::words::Words {
    words!(
        service_entry_read_only = "{ $file } is read-only; change it where it is managed",
        file = skwir_core::words::Arg::from(file),
        note = "Why the system's service manager was not given an entry of Skwir's (connecting a server at login, indexing while Skwir is closed): its file is a link to one that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it. file: the file's path."
    )
}

impl Manager {
    /// The user's own: systemd's user manager, launchd's agents of the
    /// user's session, the Task Scheduler.
    ///
    /// # Errors
    /// Where the system has none Skwir asks, or its program is missing.
    pub fn user() -> anyhow::Result<Manager> {
        #[cfg(target_os = "linux")]
        {
            let config = skwir_core::xdg::config_home().ok_or_else(|| {
                anyhow::anyhow!(words!(
                    service_entry_no_config = "there is no configuration folder"
                ))
            })?;
            Ok(Manager {
                folder: config.join("systemd").join("user"),
                program: skwir_core::os_path::find_program("systemctl").ok_or_else(|| {
                    anyhow::anyhow!(words!(
                        service_entry_no_systemd = "systemd is not here (no systemctl)",
                        note = "Why a server does not connect at login, or Skwir does not index while closed: the system's service manager is systemd's, and its program is missing."
                    ))
                })?,
                runtime: None,
            })
        }
        #[cfg(target_os = "macos")]
        {
            let home = skwir_core::os_path::home().ok_or_else(|| {
                anyhow::anyhow!(words!(service_entry_no_home = "there is no home folder"))
            })?;
            Ok(Manager {
                folder: home.join("Library").join("LaunchAgents"),
                program: PathBuf::from("/bin/launchctl"),
                runtime: None,
            })
        }
        #[cfg(windows)]
        {
            Ok(Manager {
                folder: std::env::temp_dir(),
                program: skwir_core::os_path::find_program("schtasks").ok_or_else(|| {
                    anyhow::anyhow!(words!(
                        service_entry_no_schtasks = "the Task Scheduler's schtasks is missing"
                    ))
                })?,
                runtime: None,
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            Err(not_yet_here())
        }
    }

    /// Set `entry` up for each login, written anew where it was, and where
    /// `start`, set it going now as a login would: one run from each login
    /// started (systemd waits until it says it started, or failed); a
    /// periodic one's schedule begun (systemd: its timer started, the
    /// first run `after_login` later; launchd: loaded, which runs it at
    /// once; the Task Scheduler: its time trigger runs from its
    /// registration whether or not). Not `start`: what runs stays as it
    /// was, the next login's made anew. Writes files and waits on its
    /// manager: on a worker.
    ///
    /// # Errors
    /// What its manager said, or a file it could not write: then nothing
    /// of it is left set up.
    pub fn install(&self, entry: &Entry, start: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        entry.check()?;
        #[cfg(target_os = "linux")]
        {
            self.install_units(entry, start, cancel)
        }
        #[cfg(target_os = "macos")]
        {
            self.install_agent(entry, start, cancel)
        }
        #[cfg(windows)]
        {
            self.install_task(entry, start, cancel)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = (start, cancel);
            Err(not_yet_here())
        }
    }

    /// Take `kind`'s `id` out: stopped where `stop` (a run in progress
    /// ended, a failing one no longer started again), then its files
    /// removed and its manager told. Not `stop`: what it runs now goes on
    /// as one its manager no longer knows (a remote's mount kept until
    /// Eject). One never set up is nothing to take out.
    ///
    /// # Errors
    /// What its manager said.
    pub fn uninstall(
        &self,
        kind: &str,
        id: &str,
        stop: bool,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.uninstall_units(kind, id, stop, cancel)
        }
        #[cfg(target_os = "macos")]
        {
            self.uninstall_agent(&agent_label(kind, id), stop, cancel)
        }
        #[cfg(windows)]
        {
            self.uninstall_task(&task_name(kind, id), stop, cancel)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = (kind, id, stop, cancel);
            Err(not_yet_here())
        }
    }

    /// Whether `kind`'s `id` is set up: its file is there and enabled (on
    /// Linux, its service wanted by `default.target`, or its timer by
    /// `timers.target`), or its task registered (asked of `schtasks`:
    /// briefly blocks).
    pub fn installed(&self, kind: &str, id: &str) -> bool {
        #[cfg(target_os = "linux")]
        {
            let wanted = |name: String, by: &str| {
                self.folder.join(&name).is_file()
                    && self
                        .folder
                        .join(format!("{by}.wants"))
                        .join(&name)
                        .symlink_metadata()
                        .is_ok()
            };
            wanted(unit_name(kind, id), "default.target")
                || wanted(timer_name(kind, id), "timers.target")
        }
        #[cfg(target_os = "macos")]
        {
            self.folder
                .join(format!("{}.plist", agent_label(kind, id)))
                .is_file()
        }
        #[cfg(windows)]
        {
            let mut command = crate::process::command(&self.program);
            command.args(["/Query", "/TN"]).arg(task_name(kind, id));
            crate::process::run_to_exit(
                &mut command,
                None,
                &CancelToken::new(),
                Duration::from_secs(10),
            )
            .is_ok_and(|finished| finished.status.success())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = (kind, id);
            false
        }
    }

    /// Which of `kind`'s `ids` are set up ([`Manager::installed`]), asked
    /// of the manager once: on Windows, one `schtasks` listing every task,
    /// not one for each.
    pub fn installed_of(
        &self,
        kind: &str,
        ids: impl IntoIterator<Item = String>,
    ) -> HashSet<String> {
        #[cfg(windows)]
        {
            let mut command = crate::process::command(&self.program);
            command.args(["/Query", "/FO", "CSV", "/NH"]);
            let listed = crate::process::run_to_exit(
                &mut command,
                None,
                &CancelToken::new(),
                Duration::from_secs(10),
            )
            .ok()
            .filter(|finished| finished.status.success())
            .map(|finished| task_names(&String::from_utf8_lossy(&finished.stdout)))
            .unwrap_or_default();
            ids.into_iter()
                .filter(|id| listed.contains(&task_name(kind, id)))
                .collect()
        }
        #[cfg(not(windows))]
        {
            ids.into_iter()
                .filter(|id| self.installed(kind, id))
                .collect()
        }
    }

    /// Whether `entry` is set up as [`Manager::install`] would set it up
    /// now, so that writing it again would change nothing: on Linux its
    /// files hold what would be written and it is enabled; on macOS its
    /// launch agent's file does (launchd loads it at each login); on
    /// Windows its task is registered (asked of `schtasks`: briefly
    /// blocks), what it holds not compared. Read from its files alone,
    /// nothing asked of systemd or launchd: what an owner applying a
    /// switch it holds on asks first, so that a start of Skwir neither
    /// writes nor restarts what runs (a run of the entry's own among it).
    pub fn holds(&self, entry: &Entry) -> bool {
        #[cfg(target_os = "linux")]
        {
            let holds = |name: String, text: String| {
                std::fs::read_to_string(self.folder.join(name)).is_ok_and(|held| held == text)
            };
            holds(unit_name(entry.kind, &entry.id), systemd_unit(entry))
                && systemd_timer(entry)
                    .is_none_or(|timer| holds(timer_name(entry.kind, &entry.id), timer))
                && self.installed(entry.kind, &entry.id)
        }
        #[cfg(target_os = "macos")]
        {
            let file = self
                .folder
                .join(format!("{}.plist", agent_label(entry.kind, &entry.id)));
            std::fs::read_to_string(file).is_ok_and(|held| held == launch_agent(entry))
        }
        #[cfg(windows)]
        {
            self.installed(entry.kind, &entry.id)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = entry;
            false
        }
    }

    /// Run its program with `args`, its words when it fails.
    fn ask(&self, args: Vec<OsString>, cancel: &CancelToken) -> anyhow::Result<()> {
        let mut command = crate::process::command(&self.program);
        command.args(args);
        if let Some(runtime) = &self.runtime {
            command.env_clear().env("XDG_RUNTIME_DIR", runtime);
        }
        let finished = crate::process::run_to_exit(&mut command, None, cancel, PATIENCE)?;
        if finished.status.success() {
            return Ok(());
        }
        // Its manager's last line, as it wrote it; else how it ended.
        let said = finished.stderr.trim();
        match said.lines().next_back() {
            Some(line) => anyhow::bail!("{line}"),
            None => anyhow::bail!(words!(
                service_entry_ended = "it ended ({ $status })",
                status = finished.status.to_string(),
                note = "it: the system's service manager's program (systemctl, launchctl, schtasks); status: how it ended, as the system says it (exit status: 1)."
            )),
        }
    }
}

#[cfg(target_os = "linux")]
impl Manager {
    fn systemctl(&self, args: &[&str], cancel: &CancelToken) -> anyhow::Result<()> {
        let args = std::iter::once("--user")
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect();
        self.ask(args, cancel)
    }

    /// `text` as the unit `name`, in its folder.
    fn write_unit(&self, name: &str, text: String) -> anyhow::Result<()> {
        let file = self.folder.join(name);
        crate::file::rewrite_words(&file, read_only(&file), |_| Some((text, ())))?;
        Ok(())
    }

    fn install_units(
        &self,
        entry: &Entry,
        start: bool,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let service = unit_name(entry.kind, &entry.id);
        self.write_unit(&service, systemd_unit(entry))?;
        // What is enabled and started: the timer of one on a schedule,
        // which starts its service.
        let wanted = match systemd_timer(entry) {
            Some(timer) => {
                let name = timer_name(entry.kind, &entry.id);
                self.write_unit(&name, timer)?;
                name
            }
            None => service,
        };
        let set_up = self
            .systemctl(&["daemon-reload"], cancel)
            .and_then(|()| self.systemctl(&["enable", "--quiet", wanted.as_str()], cancel));
        let started = set_up.and_then(|()| {
            if !start {
                return Ok(());
            }
            self.systemctl(&["start", wanted.as_str()], cancel)
                .map_err(|error| {
                    anyhow::anyhow!(words!(
                        service_entry_journal =
                            "{ $error } (journalctl --user -u { $unit } says why)",
                        error = error,
                        unit = wanted.as_str(),
                        note = "error: why systemd did not start the unit; unit: its name. The \
                                command in brackets is typed as it is."
                    ))
                })
        });
        if let Err(error) = started {
            let _ = self.uninstall_units(entry.kind, &entry.id, true, &CancelToken::new());
            return Err(error);
        }
        Ok(())
    }

    /// Disable `name` (stopping it where `stop`); `Ok` where it was never
    /// written, whatever systemd said of it.
    fn disable(&self, name: &str, stop: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        let there = self.folder.join(name).exists();
        let mut disable = vec!["disable", "--quiet"];
        if stop {
            disable.push("--now");
        }
        disable.push(name);
        let disabled = self.systemctl(&disable, cancel);
        // One never written is nothing to disable.
        if there { disabled } else { Ok(()) }
    }

    fn uninstall_units(
        &self,
        kind: &str,
        id: &str,
        stop: bool,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        let service = unit_name(kind, id);
        let timer = timer_name(kind, id);
        let periodic = self.folder.join(&timer).exists()
            || self
                .folder
                .join("timers.target.wants")
                .join(&timer)
                .symlink_metadata()
                .is_ok();
        // Stopped before its files go: a unit removed while it runs is
        // kept running and forgotten.
        let stopped = if periodic {
            let disabled = self.disable(&timer, stop, cancel);
            // A run its timer started, ended too.
            let ended = if stop && self.folder.join(&service).exists() {
                self.systemctl(&["stop", service.as_str()], cancel)
            } else {
                Ok(())
            };
            disabled.and(ended)
        } else {
            self.disable(&service, stop, cancel)
        };
        let names = if periodic {
            vec![timer, service]
        } else {
            vec![service]
        };
        for name in names {
            match std::fs::remove_file(self.folder.join(name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        self.systemctl(&["daemon-reload"], cancel)?;
        stopped
    }
}

#[cfg(target_os = "macos")]
impl Manager {
    /// The user's session in launchd: `gui/<uid>`.
    fn domain(cancel: &CancelToken) -> anyhow::Result<String> {
        let mut id = crate::process::command("/usr/bin/id");
        id.arg("-u");
        let uid = crate::process::run(&mut id, cancel, Duration::from_secs(10))?;
        Ok(format!("gui/{}", String::from_utf8_lossy(&uid).trim()))
    }

    fn install_agent(
        &self,
        entry: &Entry,
        start: bool,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        let label = agent_label(entry.kind, &entry.id);
        let file = self.folder.join(format!("{label}.plist"));
        std::fs::create_dir_all(&self.folder)?;
        let agent = launch_agent(entry);
        crate::file::rewrite_words(&file, read_only(&file), |_| Some((agent, ())))?;
        if !start {
            return Ok(());
        }
        let started = Manager::domain(cancel).and_then(|domain| {
            // One loaded already (failing again and again) is loaded anew.
            let _ = self.ask(
                vec!["bootout".into(), format!("{domain}/{label}").into()],
                cancel,
            );
            self.ask(
                vec!["bootstrap".into(), domain.into(), file.clone().into()],
                cancel,
            )
        });
        if let Err(error) = started {
            let _ = std::fs::remove_file(&file);
            return Err(error);
        }
        Ok(())
    }

    fn uninstall_agent(&self, label: &str, stop: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        if stop {
            let domain = Manager::domain(cancel)?;
            let _ = self.ask(
                vec!["bootout".into(), format!("{domain}/{label}").into()],
                cancel,
            );
        }
        match std::fs::remove_file(self.folder.join(format!("{label}.plist"))) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(windows)]
impl Manager {
    fn install_task(&self, entry: &Entry, start: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        let name = task_name(entry.kind, &entry.id);
        let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
            (Ok(domain), Ok(user)) => format!("{domain}\\{user}"),
            (_, Ok(user)) => user,
            _ => anyhow::bail!(words!(
                service_entry_no_user = "Windows does not say who the user is (USERNAME)"
            )),
        };
        // schtasks reads the task as UTF-16, as its declaration says.
        let mut bytes = vec![0xff, 0xfe];
        for unit in scheduled_task(entry, &user).encode_utf16() {
            bytes.extend(unit.to_le_bytes());
        }
        std::fs::create_dir_all(&self.folder)?;
        let file = self.folder.join(format!(
            "skwir-task-{}-{:x}.xml",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::write(&file, bytes)?;
        let created = self.ask(
            vec![
                "/Create".into(),
                "/XML".into(),
                file.clone().into(),
                "/TN".into(),
                name.clone().into(),
                "/F".into(),
            ],
            cancel,
        );
        let _ = std::fs::remove_file(&file);
        created?;
        // A periodic one runs from its registration (its time trigger).
        if !start || entry.schedule != Schedule::AtLogin {
            return Ok(());
        }
        if let Err(error) = self.ask(
            vec!["/Run".into(), "/TN".into(), name.clone().into()],
            cancel,
        ) {
            let _ = self.uninstall_task(&name, true, &CancelToken::new());
            return Err(error);
        }
        Ok(())
    }

    fn uninstall_task(&self, name: &str, stop: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        if stop {
            let _ = self.ask(vec!["/End".into(), "/TN".into(), name.into()], cancel);
        }
        self.ask(
            vec!["/Delete".into(), "/TN".into(), name.into(), "/F".into()],
            cancel,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words that read differently in every grammar a unit, a plist and a
    /// task pass through.
    const HOSTILE: &[&str] = &[
        "plain",
        "two words",
        "it's",
        "say \"hi\"",
        "back\\slash",
        "trailing\\",
        "\\\"",
        "100%",
        "%%",
        "%h",
        "$HOME",
        "${HOME}",
        "$$",
        ";",
        "\\;",
        "tab\there",
        "new\nline",
        "é ü 中 🦀",
        "-dash",
        "@at",
        "&amp; <b>",
        "\\x41",
    ];

    /// The one entry of the kind `index`, run five minutes after login,
    /// then hourly.
    fn periodic(program: PathBuf) -> Entry {
        Entry {
            kind: "index",
            id: String::new(),
            description: "Index the user's files at 100% while Skwir is closed (Skwir)".to_owned(),
            comment: "Made by Skwir: it indexes -- while Skwir is closed. Turned off in Skwir, it is removed.-"
                .to_owned(),
            program,
            args: HOSTILE.iter().map(OsString::from).collect(),
            schedule: Schedule::Periodic {
                after_login: Duration::from_secs(300),
                every: Duration::from_secs(3600),
            },
            ..Entry::default()
        }
    }

    /// The words systemd reads from a command line in a unit: quoted
    /// (double or single quotes, C escapes), then `%%` as `%`, then, in an
    /// argument, `$$` as `$` (systemd.syntax, systemd.service). `None` for
    /// what it would read otherwise (a specifier, a variable, a lone `;`).
    fn systemd_words(line: &str) -> Option<Vec<String>> {
        let line = line.trim_start_matches(['-', '@', ':', '+', '!']);
        let mut words = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
            let Some(&first) = chars.peek() else { break };
            if first == ';' {
                return None;
            }
            let mut word = String::new();
            let mut quote = None;
            while let Some(c) = chars.next() {
                match (c, quote) {
                    ('"' | '\'', None) => quote = Some(c),
                    (c, Some(q)) if c == q => quote = None,
                    (c, None) if c.is_whitespace() => break,
                    ('\\', _) => match chars.next()? {
                        'n' => word.push('\n'),
                        't' => word.push('\t'),
                        'r' => word.push('\r'),
                        's' => word.push(' '),
                        'x' => {
                            let hex: String = [chars.next()?, chars.next()?].iter().collect();
                            word.push(char::from(u8::from_str_radix(&hex, 16).ok()?));
                        }
                        c @ ('\\' | '"' | '\'') => word.push(c),
                        _ => return None,
                    },
                    (c, _) => word.push(c),
                }
            }
            words.push(word);
        }
        let mut read = Vec::with_capacity(words.len());
        for (at, word) in words.into_iter().enumerate() {
            let mut out = String::new();
            let mut chars = word.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '%' if chars.next_if_eq(&'%').is_some() => out.push('%'),
                    '%' => return None,
                    '$' if at > 0 && chars.next_if_eq(&'$').is_some() => out.push('$'),
                    '$' if at > 0 => return None,
                    c => out.push(c),
                }
            }
            read.push(out);
        }
        Some(read)
    }

    /// The value of each line of `unit` whose key is `key`.
    fn values<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
        unit.lines()
            .filter_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .collect()
    }

    /// How Windows splits a command line into words (the C runtime's
    /// rules), as a program the task starts reads it.
    fn windows_words(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
            if chars.peek().is_none() {
                break;
            }
            let (mut word, mut quoted) = (String::new(), false);
            loop {
                let mut backslashes = 0;
                while chars.next_if_eq(&'\\').is_some() {
                    backslashes += 1;
                }
                match chars.peek() {
                    Some('"') => {
                        word.push_str(&"\\".repeat(backslashes / 2));
                        chars.next();
                        if backslashes % 2 == 1 {
                            word.push('"');
                        } else if quoted && chars.peek() == Some(&'"') {
                            chars.next();
                            word.push('"');
                        } else {
                            quoted = !quoted;
                        }
                    }
                    Some(&c) if !quoted && (c == ' ' || c == '\t') => {
                        word.push_str(&"\\".repeat(backslashes));
                        break;
                    }
                    Some(&c) => {
                        word.push_str(&"\\".repeat(backslashes));
                        word.push(c);
                        chars.next();
                    }
                    None => {
                        word.push_str(&"\\".repeat(backslashes));
                        break;
                    }
                }
            }
            words.push(word);
        }
        words
    }

    #[test]
    fn the_one_entry_of_a_kind_and_one_of_many_are_named() {
        assert_eq!(unit_name("index", ""), "skwir-index.service");
        assert_eq!(timer_name("index", ""), "skwir-index.timer");
        assert_eq!(agent_label("index", ""), "org.skwir.skwir.index");
        assert_eq!(task_name("index", ""), "Skwir\\index");
        // One of many, as the remote plugin's have always been named.
        let id = "rclone/rclone://gdrive/";
        assert_eq!(
            unit_name("remote", id),
            "skwir-remote-rclone-rclone:--gdrive-.service"
        );
        assert_eq!(
            timer_name("remote", id),
            "skwir-remote-rclone-rclone:--gdrive-.timer"
        );
        assert_eq!(
            agent_label("remote", id),
            "org.skwir.skwir.remote.rclone-rclone:--gdrive-"
        );
        assert_eq!(
            task_name("remote", id),
            "Skwir\\remote-rclone-rclone_x3a--gdrive-"
        );
        assert_eq!(
            unit_name("remote", "sshfs/sftp://me@example.com:2222/"),
            "skwir-remote-sshfs-sftp:--me\\x40example.com:2222-.service"
        );
        // Long ones are cut alike, each within its manager's bound.
        let long = "é".repeat(200);
        assert!(unit_name("index", &long).len() <= 255);
        assert!(timer_name("index", &long).len() <= 255);
        assert!(agent_label("index", &long).len() <= 249);
        assert!(task_name("index", &long).len() <= "Skwir\\".len() + 200);
    }

    /// A unit run from each login, as the remote plugin's have been written
    /// since ADR-087: byte for byte, so that one written again is the same.
    #[test]
    fn a_unit_at_login_is_written_as_it_was() {
        let entry = Entry {
            kind: "remote",
            id: "rclone/rclone://gdrive/".to_owned(),
            description: "Connect gdrive at login (Skwir)".to_owned(),
            comment: "Made by Skwir: gdrive connects at login. Turned off in Skwir, it is removed."
                .to_owned(),
            program: PathBuf::from("/opt/rclone/rclone"),
            args: vec!["mount".into(), "gdrive:".into()],
            schedule: Schedule::AtLogin,
            before: vec![Step {
                program: PathBuf::from("/bin/mkdir"),
                args: vec!["-p".into(), "/run/p".into()],
                may_fail: false,
            }],
            stop: vec![Step {
                program: PathBuf::from("/bin/fusermount3"),
                args: vec!["-u".into(), "/run/p".into()],
                may_fail: true,
            }],
            after: Vec::new(),
            notifies: true,
            stopped_with: vec![143],
            after_network: true,
        };
        assert_eq!(
            systemd_unit(&entry),
            "# Made by Skwir: gdrive connects at login. Turned off in Skwir, it is removed.\n\
             [Unit]\n\
             Description=Connect gdrive at login (Skwir)\n\
             Wants=network-online.target\n\
             After=network-online.target\n\
             \n\
             [Service]\n\
             Type=notify\n\
             ExecStartPre=\"/bin/mkdir\" \"-p\" \"/run/p\"\n\
             ExecStart=\"/opt/rclone/rclone\" \"mount\" \"gdrive:\"\n\
             ExecStop=-\"/bin/fusermount3\" \"-u\" \"/run/p\"\n\
             SuccessExitStatus=143\n\
             Restart=on-failure\n\
             RestartSec=10s\n\
             \n\
             [Install]\n\
             WantedBy=default.target\n"
        );
        assert_eq!(systemd_timer(&entry), None);
    }

    #[test]
    fn a_periodic_entry_is_a_oneshot_service_its_timer_starts() {
        let entry = periodic(PathBuf::from("/opt/my tools/é/skwir"));
        let unit = systemd_unit(&entry);
        assert_eq!(values(&unit, "Type"), ["oneshot"]);
        let start = values(&unit, "ExecStart");
        assert_eq!(start.len(), 1, "{unit}");
        let words = systemd_words(start[0]).unwrap();
        assert_eq!(words[0], "/opt/my tools/é/skwir");
        assert_eq!(&words[1..], HOSTILE, "{}", start[0]);
        assert_eq!(
            values(&unit, "Description"),
            ["Index the user's files at 100%% while Skwir is closed (Skwir)"]
        );
        // Its timer starts it: never wanted itself, never started again.
        assert!(!unit.contains("[Install]") && values(&unit, "WantedBy").is_empty());
        assert!(values(&unit, "Restart").is_empty());
        assert_eq!(values(&unit, "Nice"), ["19"]);
        assert_eq!(values(&unit, "IOSchedulingClass"), ["best-effort"]);
        let timer = systemd_timer(&entry).unwrap();
        assert_eq!(values(&timer, "Unit"), ["skwir-index.service"]);
        assert_eq!(values(&timer, "OnActiveSec"), ["300s"]);
        assert_eq!(values(&timer, "OnUnitActiveSec"), ["3600s"]);
        assert!(values(&timer, "OnStartupSec").is_empty());
        assert_eq!(values(&timer, "WantedBy"), ["timers.target"]);
        assert_eq!(values(&timer, "Description"), values(&unit, "Description"));
        // Never more often than a minute; a part of a second is a second.
        let mut quick = entry.clone();
        quick.schedule = Schedule::Periodic {
            after_login: Duration::from_millis(1500),
            every: Duration::from_secs(5),
        };
        let timer = systemd_timer(&quick).unwrap();
        assert_eq!(values(&timer, "OnActiveSec"), ["2s"]);
        assert_eq!(values(&timer, "OnUnitActiveSec"), ["60s"]);
    }

    /// A plist read back by a plist reader.
    fn plist_of(text: &str) -> plist::Dictionary {
        plist::Value::from_reader(std::io::Cursor::new(text.as_bytes()))
            .unwrap()
            .into_dictionary()
            .unwrap()
    }

    #[test]
    fn a_launch_agent_runs_its_command_word_for_word_on_its_schedule() {
        let entry = periodic(PathBuf::from("/Applications/Skwir 100%.app/skwir"));
        let dict = plist_of(&launch_agent(&entry));
        assert_eq!(
            dict.get("Label").and_then(plist::Value::as_string),
            Some("org.skwir.skwir.index")
        );
        let arguments: Vec<&str> = dict
            .get("ProgramArguments")
            .and_then(plist::Value::as_array)
            .unwrap()
            .iter()
            .map(|a| a.as_string().unwrap())
            .collect();
        assert_eq!(arguments[0], "/Applications/Skwir 100%.app/skwir");
        assert_eq!(&arguments[1..], HOSTILE);
        assert_eq!(
            dict.get("RunAtLoad").and_then(plist::Value::as_boolean),
            Some(true)
        );
        assert_eq!(
            dict.get("StartInterval")
                .and_then(plist::Value::as_unsigned_integer),
            Some(3600)
        );
        assert_eq!(
            dict.get("ProcessType").and_then(plist::Value::as_string),
            Some("Background")
        );
        assert!(dict.get("KeepAlive").is_none());
        // From each login: kept running, started again ten seconds apart.
        let at_login = Entry {
            schedule: Schedule::AtLogin,
            ..entry
        };
        let dict = plist_of(&launch_agent(&at_login));
        let keep = dict
            .get("KeepAlive")
            .and_then(plist::Value::as_dictionary)
            .unwrap();
        assert_eq!(
            keep.get("SuccessfulExit")
                .and_then(plist::Value::as_boolean),
            Some(false)
        );
        assert_eq!(
            dict.get("ThrottleInterval")
                .and_then(plist::Value::as_unsigned_integer),
            Some(10)
        );
        assert!(dict.get("StartInterval").is_none());
    }

    #[test]
    fn a_scheduled_task_runs_its_command_word_for_word_on_its_schedule() {
        let mut entry = periodic(PathBuf::from(r"C:\Program Files\Skwir & co\skwir.exe"));
        entry.args.push("".into());
        entry.args.push(r"C:\trailing\".into());
        let task = scheduled_task(&entry, r"WORK\o'brien & co");
        let document = roxmltree::Document::parse(&task).unwrap();
        let find = |tag: &str| document.descendants().find(|n| n.has_tag_name(tag));
        let text_in = |node: roxmltree::Node<'_, '_>, tag: &str| {
            node.descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .map(str::to_owned)
        };
        let root = document.root_element();
        assert_eq!(
            text_in(root, "Command").as_deref(),
            Some(r"C:\Program Files\Skwir & co\skwir.exe")
        );
        let wanted: Vec<String> = entry
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(windows_words(&text_in(root, "Arguments").unwrap()), wanted);
        // A few minutes after login; then hourly while the user is in,
        // from when it is set up.
        let logon = find("LogonTrigger").unwrap();
        assert_eq!(
            text_in(logon, "UserId").as_deref(),
            Some(r"WORK\o'brien & co")
        );
        assert_eq!(text_in(logon, "Delay").as_deref(), Some("PT5M"));
        assert!(text_in(logon, "Repetition").is_none());
        let time = find("TimeTrigger").unwrap();
        let repetition = time
            .children()
            .find(|n| n.has_tag_name("Repetition"))
            .unwrap();
        assert_eq!(text_in(repetition, "Interval").as_deref(), Some("PT1H"));
        assert!(text_in(repetition, "Duration").is_none(), "indefinitely");
        assert!(text_in(time, "StartBoundary").is_some());
        let settings = find("Settings").unwrap();
        assert_eq!(text_in(settings, "Priority").as_deref(), Some("7"));
        assert_eq!(
            text_in(settings, "MultipleInstancesPolicy").as_deref(),
            Some("IgnoreNew")
        );
        assert!(find("RestartOnFailure").is_none());
        assert_eq!(
            text_in(root, "Description").as_deref(),
            Some(entry.description.as_str())
        );
        // From each login: no delay, no time trigger, started again.
        let at_login = Entry {
            schedule: Schedule::AtLogin,
            ..entry
        };
        let task = scheduled_task(&at_login, "me");
        let document = roxmltree::Document::parse(&task).unwrap();
        assert!(
            document
                .descendants()
                .any(|n| n.has_tag_name("RestartOnFailure"))
        );
        assert!(
            !document
                .descendants()
                .any(|n| n.has_tag_name("TimeTrigger"))
        );
        assert!(!document.descendants().any(|n| n.has_tag_name("Delay")));
    }

    #[test]
    fn durations_are_written_as_the_task_scheduler_writes_them() {
        let said = |s: u64| task_duration(Duration::from_secs(s));
        assert_eq!(said(0), "PT0S");
        assert_eq!(said(90), "PT1M30S");
        assert_eq!(said(300), "PT5M");
        assert_eq!(said(3600), "PT1H");
        assert_eq!(said(5400), "PT1H30M");
        assert_eq!(said(90_061), "PT25H1M1S");
        assert_eq!(task_duration(Duration::from_millis(1)), "PT1S");
    }

    /// Two hyphens end an XML comment, and one before its close: a comment
    /// of the entry's never does.
    #[test]
    fn a_comment_never_ends_an_xml_comment() {
        for text in ["a--b", "a---b", "ends-", "--", "-", "x\u{7}y"] {
            let said = xml_comment(text);
            assert!(
                !said.contains("--") && !said.ends_with('-'),
                "{text:?}: {said:?}"
            );
            let document = format!("<!-- {said} --><a/>");
            assert!(roxmltree::Document::parse(&document).is_ok(), "{document}");
        }
        assert_eq!(xml_comment("a--b"), "a- -b");
    }

    #[test]
    fn what_a_manager_cannot_read_is_refused() {
        let mut entry = periodic(PathBuf::from("/opt/skwir"));
        assert!(entry.check().is_ok());
        entry.after.push(Step {
            program: PathBuf::from("/bin/true"),
            args: vec!["bell\u{7}".into()],
            may_fail: true,
        });
        assert!(entry.check().is_err());
        assert!(readable(OsStr::new("tab\tand\nline")).is_ok());
        assert!(readable(OsStr::new("escape\u{1b}")).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert!(readable(OsStr::from_bytes(b"not \xff utf-8")).is_err());
        }
    }

    /// A folder of the test's own on the home's file system, never `/tmp`.
    #[cfg(target_os = "linux")]
    fn fixture(name: &str) -> PathBuf {
        let base = dirs::home_dir()
            .unwrap()
            .join(".cache/skwir-tests/service-entry")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    /// A program at `path` that writes its arguments to `out`, each ended
    /// by a NUL.
    #[cfg(target_os = "linux")]
    fn recorder(path: &Path, out: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("#!/bin/sh\nprintf '%s\\0' \"$@\" > '{}'\n", out.display()),
        )
        .unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A periodic entry's service and timer as `systemd-analyze verify`
    /// judges them, written in a folder of units of the test's own, with
    /// a runtime folder and a home of its own: it asks no manager. Its
    /// command, read back as systemd reads it, hands the program its words
    /// as they were. Not verified, saying why, where systemd-analyze is
    /// missing.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_periodic_service_and_its_timer_are_read_by_systemd_as_written() {
        let base = fixture("verify");
        let program = base.join("tools 100% $x é 中;").join("record args");
        let out = base.join("argv");
        recorder(&program, &out);
        let entry = periodic(program.clone());
        let unit = systemd_unit(&entry);
        let words = systemd_words(values(&unit, "ExecStart")[0]).unwrap();
        assert_eq!(words[0], program.to_str().unwrap());
        let status = std::process::Command::new(&words[0])
            .args(&words[1..])
            .status()
            .unwrap();
        assert!(status.success());
        let recorded = String::from_utf8(std::fs::read(&out).unwrap()).unwrap();
        let recorded: Vec<&str> = recorded.strip_suffix('\0').unwrap().split('\0').collect();
        assert_eq!(recorded, HOSTILE, "what the program was given");
        let Some(analyze) = skwir_core::os_path::find_program("systemd-analyze") else {
            eprintln!("not verified: systemd-analyze is not installed");
            std::fs::remove_dir_all(&base).unwrap();
            return;
        };
        let units = base.join("verify/config/systemd/user");
        for folder in [&units, &base.join("verify/home")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        // Only names are made of it (nothing is written there): `/tmp`
        // keeps them short, as the sockets systemd 262 names below it are
        // refused past a socket's 108 bytes; it goes with the test.
        let runtime = tempfile::Builder::new()
            .prefix("skwir-se")
            .tempdir_in("/tmp")
            .unwrap();
        let service = units.join(unit_name("index", ""));
        let timer = units.join(timer_name("index", ""));
        std::fs::write(&service, &unit).unwrap();
        std::fs::write(&timer, systemd_timer(&entry).unwrap()).unwrap();
        let verified = std::process::Command::new(analyze)
            .env_clear()
            .env("HOME", base.join("verify/home"))
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env("XDG_CONFIG_HOME", base.join("verify/config"))
            .args(["--user", "verify", "--man=no"])
            .arg(&service)
            .arg(&timer)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&verified.stderr);
        assert!(
            verified.status.success() && said.trim().is_empty(),
            "systemd refused it: {said}\n{unit}"
        );
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A stand-in for `systemctl` at `base/systemctl`: notes each call's
    /// words in `base/systemctl.log`, with whether the unit named last has
    /// its file then, and its environment in `base/systemctl.env`;
    /// `enable` links the unit where its `WantedBy=` says, as systemd does,
    /// `disable` takes its links out; `start` fails where `base/fail-start`
    /// is. Its environment holds no `PATH`: it names its programs whole.
    #[cfg(target_os = "linux")]
    fn stand_in(base: &Path) -> Manager {
        use std::os::unix::fs::PermissionsExt;
        let units = base.join("units");
        let runtime = base.join("runtime");
        std::fs::create_dir_all(&runtime).unwrap();
        let program = base.join("systemctl");
        let named = |name: &str| {
            skwir_core::os_path::find_program(name)
                .unwrap()
                .display()
                .to_string()
        };
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\n\
                 for name; do :; done\n\
                 case \"$name\" in\n\
                 *.service|*.timer) [ -e '{units}'/\"$name\" ] && mark=' (file there)' || mark=' (file gone)' ;;\n\
                 *) mark='' ;;\n\
                 esac\n\
                 printf '%s%s\\n' \"$*\" \"$mark\" >> '{log}'\n\
                 '{env_program}' > '{env}'\n\
                 case \"$2\" in\n\
                 enable) target=$('{sed}' -n 's/^WantedBy=//p' '{units}'/\"$name\") && \
                 '{mkdir}' -p '{units}'/\"$target.wants\" && \
                 '{ln}' -sf \"../$name\" '{units}'/\"$target.wants\"/\"$name\" ;;\n\
                 disable) '{rm}' -f '{units}'/*.wants/\"$name\" ;;\n\
                 start) [ -e '{fail}' ] && {{ echo \"Job for $name failed.\" >&2; exit 1; }} ;;\n\
                 esac\n\
                 exit 0\n",
                units = units.display(),
                log = base.join("systemctl.log").display(),
                env = base.join("systemctl.env").display(),
                fail = base.join("fail-start").display(),
                env_program = named("env"),
                sed = named("sed"),
                mkdir = named("mkdir"),
                ln = named("ln"),
                rm = named("rm"),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        Manager {
            folder: units,
            program,
            runtime: Some(runtime),
        }
    }

    /// What the stand-in was asked since asked last.
    #[cfg(target_os = "linux")]
    fn asked(base: &Path) -> Vec<String> {
        let log = base.join("systemctl.log");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        text.lines().map(str::to_owned).collect()
    }

    /// Installing a periodic entry writes its service and timer, enables
    /// and starts the timer (never the service, which it starts), each
    /// call with the test's runtime folder alone in its environment;
    /// removing it stops the timer and a run in progress before its files
    /// go, then reloads; one whose start failed leaves nothing behind. An
    /// entry from each login is enabled and taken out as itself.
    #[cfg(target_os = "linux")]
    #[test]
    fn installing_a_periodic_entry_enables_its_timer_and_takes_it_back_where_it_fails() {
        let base = fixture("install");
        let manager = stand_in(&base);
        let entry = periodic(PathBuf::from("/opt/skwir/skwir"));
        let (service, timer) = (unit_name("index", ""), timer_name("index", ""));
        let cancel = CancelToken::new();
        assert!(!manager.installed("index", ""));
        manager.install(&entry, true, &cancel).unwrap();
        assert_eq!(
            asked(&base),
            [
                "--user daemon-reload".to_owned(),
                format!("--user enable --quiet {timer} (file there)"),
                format!("--user start {timer} (file there)"),
            ]
        );
        // Its manager is told of the runtime folder alone: never the user's.
        let env = std::fs::read_to_string(base.join("systemctl.env")).unwrap();
        assert!(
            env.lines()
                .any(|l| l == format!("XDG_RUNTIME_DIR={}", base.join("runtime").display())),
            "{env}"
        );
        for variable in ["HOME=", "XDG_CONFIG_HOME=", "DBUS_SESSION_BUS_ADDRESS="] {
            assert!(!env.lines().any(|l| l.starts_with(variable)), "{env}");
        }
        assert_eq!(
            std::fs::read_to_string(manager.folder.join(&service)).unwrap(),
            systemd_unit(&entry)
        );
        assert_eq!(
            std::fs::read_to_string(manager.folder.join(&timer)).unwrap(),
            systemd_timer(&entry).unwrap()
        );
        assert!(manager.installed("index", ""));
        assert!(
            manager
                .folder
                .join("timers.target.wants")
                .join(&timer)
                .symlink_metadata()
                .is_ok()
        );
        assert!(!manager.folder.join("default.target.wants").exists());
        assert_eq!(
            manager.installed_of("index", [String::new(), "other".to_owned()]),
            HashSet::from([String::new()])
        );
        manager.uninstall("index", "", true, &cancel).unwrap();
        assert_eq!(
            asked(&base),
            [
                format!("--user disable --quiet --now {timer} (file there)"),
                format!("--user stop {service} (file there)"),
                "--user daemon-reload".to_owned(),
            ],
            "stopped while its files are there, then reloaded once they are gone"
        );
        assert!(!manager.folder.join(&service).exists());
        assert!(!manager.folder.join(&timer).exists());
        assert!(!manager.installed("index", ""));
        // Taken out again: nothing there, nothing to stop.
        manager.uninstall("index", "", true, &cancel).unwrap();
        assert_eq!(
            asked(&base),
            [
                format!("--user disable --quiet --now {service} (file gone)"),
                "--user daemon-reload".to_owned(),
            ]
        );
        // A start that fails: taken back, and said with where to read why.
        std::fs::write(base.join("fail-start"), "").unwrap();
        let error = manager
            .install(&entry, true, &cancel)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("failed") && error.contains(&format!("journalctl --user -u {timer}")),
            "{error}"
        );
        assert!(!manager.folder.join(&service).exists());
        assert!(!manager.folder.join(&timer).exists());
        assert!(!manager.installed("index", ""));
        assert!(
            std::fs::read_dir(manager.folder.join("timers.target.wants"))
                .unwrap()
                .next()
                .is_none(),
            "no link left"
        );
        assert_eq!(
            asked(&base)[3..],
            [
                format!("--user disable --quiet --now {timer} (file there)"),
                format!("--user stop {service} (file there)"),
                "--user daemon-reload".to_owned(),
            ]
        );
        std::fs::remove_file(base.join("fail-start")).unwrap();
        // From each login, written for the next one alone, taken out with
        // what it runs kept: enabled and disabled as itself, never stopped.
        let at_login = Entry {
            kind: "remote",
            id: "x/y".to_owned(),
            schedule: Schedule::AtLogin,
            ..entry
        };
        let name = unit_name("remote", "x/y");
        manager.install(&at_login, false, &cancel).unwrap();
        assert_eq!(
            asked(&base),
            [
                "--user daemon-reload".to_owned(),
                format!("--user enable --quiet {name} (file there)"),
            ]
        );
        assert!(manager.installed("remote", "x/y"));
        assert!(!manager.folder.join(timer_name("remote", "x/y")).exists());
        manager.uninstall("remote", "x/y", false, &cancel).unwrap();
        assert_eq!(
            asked(&base),
            [
                format!("--user disable --quiet {name} (file there)"),
                "--user daemon-reload".to_owned(),
            ]
        );
        assert!(!manager.installed("remote", "x/y"));
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// An entry set up as it would be written holds; one whose program
    /// moved, whose file was edited or that is no longer enabled does not.
    /// Asking it asks nothing of the manager.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_entry_holds_only_as_it_would_be_written_and_enabled() {
        let base = fixture("holds");
        let manager = stand_in(&base);
        let entry = periodic(PathBuf::from("/opt/skwir/skwir"));
        let cancel = CancelToken::new();
        assert!(!manager.holds(&entry));
        manager.install(&entry, true, &cancel).unwrap();
        asked(&base);
        assert!(manager.holds(&entry));
        let moved = periodic(PathBuf::from("/opt/skwir 0.9/skwir"));
        assert!(!manager.holds(&moved), "its program moved");
        let timer = manager.folder.join(timer_name("index", ""));
        let written = std::fs::read_to_string(&timer).unwrap();
        std::fs::write(&timer, written.replace("3600s", "60s")).unwrap();
        assert!(!manager.holds(&entry), "its timer edited");
        std::fs::write(&timer, written).unwrap();
        assert!(manager.holds(&entry));
        std::fs::remove_file(
            manager
                .folder
                .join("timers.target.wants")
                .join(timer_name("index", "")),
        )
        .unwrap();
        assert!(!manager.holds(&entry), "no longer enabled");
        assert!(asked(&base).is_empty(), "nothing asked of the manager");
        std::fs::remove_dir_all(&base).unwrap();
    }
}
