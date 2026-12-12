//! Names for the numeric owner and group of a file.
//!
//! Read once by `load`, on a worker: from `/etc/passwd` and `/etc/group`,
//! with no unsafe `getpwuid` and no lookup service that could block. On a
//! Mac those list the system's own accounts alone, the user's being in
//! Directory Services: there its local node is read instead (`dscl`,
//! within a time limit). Where it does not answer, the files' names stand
//! meanwhile, and the directory is asked again when a window comes to the
//! front (`asks_again`), a minute on at the soonest. A user neither lists
//! (LDAP, a container's stray id) keeps its number. What keys a version
//! on the names keys it on `generation`, which moves each time they
//! change, and what keys an order on them is told (`tell_when_named`).
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

#[cfg(unix)]
fn table(path: &str) -> HashMap<u64, String> {
    std::fs::read_to_string(path)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// `name:password:id:...` lines; the first name of an id wins. Unix's.
#[cfg(any(unix, test))]
pub(crate) fn parse(text: &str) -> HashMap<u64, String> {
    let mut names = HashMap::new();
    for line in text.lines() {
        let mut fields = line.split(':');
        if let (Some(name), Some(_), Some(id)) = (fields.next(), fields.next(), fields.next())
            && let Some(id) = id_of(id)
            && !name.is_empty()
        {
            names.entry(id).or_insert_with(|| name.to_owned());
        }
    }
    names
}

/// An id as a file's owner carries it: 32 bits, a negative one as its
/// two's complement (a Mac writes `nobody` as -2, which a file holds as
/// 4294967294). One no file can hold (past 32 bits) is none, never
/// another's.
#[cfg(any(unix, test))]
fn id_of(text: &str) -> Option<u64> {
    let id: i64 = text.parse().ok()?;
    let id = if id < 0 {
        i32::try_from(id).ok()?.cast_unsigned()
    } else {
        u32::try_from(id).ok()?
    };
    Some(u64::from(id))
}

/// The users' names by id in `/etc/passwd`. None on Windows, whose owners
/// are no numbers (SIDs, which Properties leaves out).
fn users() -> HashMap<u64, String> {
    #[cfg(unix)]
    {
        table("/etc/passwd")
    }
    #[cfg(windows)]
    {
        HashMap::new()
    }
}

/// The groups' names by id in `/etc/group`. None on Windows (`users`).
fn groups() -> HashMap<u64, String> {
    #[cfg(unix)]
    {
        table("/etc/group")
    }
    #[cfg(windows)]
    {
        HashMap::new()
    }
}

/// What `dscl . -list <records> <key>` writes: a record's name, then its
/// values, on a line each (`ada   501`); a record without the key alone
/// on its line, left out.
#[cfg(any(target_os = "macos", test))]
fn listing(text: &str) -> Vec<(&str, &str)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?))
        })
        .collect()
}

/// The value `dscl . -read <record> <key>` writes: after `key:` on its
/// line, or alone on the next where it is long (`UserShell:` then
/// ` /bin/zsh`).
#[cfg(any(target_os = "macos", test))]
fn read_value(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    let first = lines.find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?;
    let value = if first.trim().is_empty() {
        lines.next()?
    } else {
        first
    };
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Names by the id a listing gives them; the first name of an id wins.
#[cfg(any(target_os = "macos", test))]
fn ids(listing: &[(String, String)]) -> HashMap<u64, String> {
    let mut names = HashMap::new();
    for (name, id) in listing {
        if let Some(id) = id_of(id) {
            names.entry(id).or_insert_with(|| name.clone());
        }
    }
    names
}

/// A Mac's Directory Services, its local node: where its accounts are.
#[cfg(target_os = "macos")]
mod mac {
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};

    use skwir_core::CancelToken;

    /// How long the directory may take to answer: it answers in a few
    /// milliseconds; one that hangs leaves the names to the files.
    const PATIENCE: Duration = Duration::from_secs(10);
    /// The most an answer may write: a machine's accounts, many times over.
    const MOST: u64 = 16 << 20;
    /// How long a directory that did not answer is left before a `load`
    /// asks it again.
    const AGAIN: Duration = Duration::from_secs(60);

    /// When the directory last did not answer; held while it is asked, so
    /// a second `load` waits for the first's answer rather than asking
    /// again.
    static FAILED: Mutex<Option<Instant>> = Mutex::new(None);
    /// Whether the directory did not answer a minute ago or more, and
    /// is not being asked: a `load` would ask it again.
    pub(super) fn due() -> bool {
        match FAILED.try_lock() {
            Ok(failed) => failed.is_some_and(|at| at.elapsed() >= AGAIN),
            // Asked at this moment.
            Err(_) => false,
        }
    }

    /// Ask the directory for every user's and group's name, unless it
    /// answered already or did not a moment ago; the files' names stand
    /// meanwhile ([`super::FALLBACK`]).
    pub(super) fn load() {
        let answered = || super::USERS.get().is_some();
        if answered() {
            return;
        }
        let mut failed = FAILED.lock().unwrap_or_else(PoisonError::into_inner);
        if answered() || failed.is_some_and(|at| at.elapsed() < AGAIN) {
            return;
        }
        let users = listed("/Users", "UniqueID").map(|listed| super::ids(&listed));
        let groups = listed("/Groups", "PrimaryGroupID").map(|listed| super::ids(&listed));
        if let (Some(users), Some(groups)) = (users, groups) {
            let _ = super::USERS.set(users);
            let _ = super::GROUPS.set(groups);
            super::named();
        } else {
            let mut standing_in = false;
            super::FALLBACK.get_or_init(|| {
                standing_in = true;
                (super::users(), super::groups())
            });
            *failed = Some(Instant::now());
            if standing_in {
                super::named();
            }
        }
    }

    /// What `dscl .` writes when asked `args`: `None` where it does not
    /// answer.
    fn dscl(args: &[&str]) -> Option<String> {
        let mut command = crate::process::command("/usr/bin/dscl");
        command.arg(".").args(args);
        let finished =
            crate::process::run_capped(&mut command, None, &CancelToken::new(), PATIENCE, MOST)
                .ok()?;
        finished
            .status
            .success()
            .then(|| String::from_utf8_lossy(&finished.stdout).into_owned())
    }

    /// `dscl . -list <records> <key>`, read as [`super::listing`]: `None`
    /// where it does not answer.
    fn listed(records: &str, key: &str) -> Option<Vec<(String, String)>> {
        let text = dscl(&["-list", records, key])?;
        Some(
            super::listing(&text)
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        )
    }

    /// The login shell Directory Services gives the user `name`, read of
    /// their record alone.
    pub(super) fn login_shell(name: &str) -> Option<String> {
        let text = dscl(&["-read", &format!("/Users/{name}"), "UserShell"])?;
        super::read_value(&text, "UserShell").filter(|shell| shell.starts_with('/'))
    }
}

static USERS: OnceLock<HashMap<u64, String>> = OnceLock::new();
static GROUPS: OnceLock<HashMap<u64, String>> = OnceLock::new();
/// A Mac's users' and groups' names from the files, while its directory
/// has not answered (`mac::load`).
#[cfg(target_os = "macos")]
static FALLBACK: OnceLock<(HashMap<u64, String>, HashMap<u64, String>)> = OnceLock::new();

/// Moves each time the names known change ([`generation`]).
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// What is moved as the names change until they are final
/// ([`tell_when_named`]).
static TOLD: Mutex<Vec<Weak<AtomicU64>>> = Mutex::new(Vec::new());

/// Read both lists. Call it from a worker: a file read can block, and a
/// Mac's directory is asked; where it did not answer a minute ago or
/// more, it is asked again ([`asks_again`]).
pub fn load() {
    #[cfg(target_os = "macos")]
    mac::load();
    #[cfg(not(target_os = "macos"))]
    {
        let mut read = false;
        USERS.get_or_init(|| {
            read = true;
            users()
        });
        GROUPS.get_or_init(|| {
            read = true;
            groups()
        });
        if read {
            named();
        }
    }
}

/// Whether the names known are final: read, and on a Mac its
/// directory's, not the files' standing in for it.
fn settled() -> bool {
    USERS.get().is_some() && GROUPS.get().is_some()
}

/// The names known changed: [`generation`] moves, and so does what asked
/// to be told while they were not final.
fn named() {
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    GENERATION.fetch_add(1, Ordering::AcqRel);
    told.retain(|changed| {
        changed
            .upgrade()
            .inspect(|changed| {
                changed.fetch_add(1, Ordering::AcqRel);
            })
            .is_some()
    });
    if settled() {
        told.clear();
    }
}

/// How many times the names known changed: none before `load` read
/// them, one more each time they change after (a Mac's directory
/// answering after its files stood in). What keys a version on the names
/// (what Properties says) keys it on this, never on [`loaded`], which
/// does not move again.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Have `changed` moved each time the names known change, as long as it
/// lives and until they are final: what keys an order on the names (a
/// grouping by owner's `Keys::changed`) made while they were not. Nothing
/// is kept once they are.
pub fn tell_when_named(changed: &Arc<AtomicU64>) {
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    if settled() {
        return;
    }
    told.retain(|changed| changed.strong_count() > 0);
    told.push(Arc::downgrade(changed));
}

/// Whether a [`load`] now would ask for names anew: on a Mac whose
/// directory did not answer, a minute after it last did not, unless it
/// is being asked. Asked when a window comes to the front, which loads on
/// a worker and wakes the window where it is: never elsewhere.
pub fn asks_again() -> bool {
    #[cfg(target_os = "macos")]
    {
        !settled() && mac::due()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Whether `load` has finished: names shown before it did are only
/// numbers. On a Mac whose directory did not answer they are the files'
/// meanwhile, the directory's once it answers ([`generation`] moves).
pub fn loaded() -> bool {
    #[cfg(target_os = "macos")]
    if FALLBACK.get().is_some() {
        return true;
    }
    USERS.get().is_some() && GROUPS.get().is_some()
}

/// The users' names known: the lists `load` read, else a Mac's files'.
fn users_known() -> Option<&'static HashMap<u64, String>> {
    #[cfg(target_os = "macos")]
    if USERS.get().is_none() {
        return FALLBACK.get().map(|(users, _)| users);
    }
    USERS.get()
}

/// The groups' names known ([`users_known`]).
fn groups_known() -> Option<&'static HashMap<u64, String>> {
    #[cfg(target_os = "macos")]
    if GROUPS.get().is_none() {
        return FALLBACK.get().map(|(_, groups)| groups);
    }
    GROUPS.get()
}

/// The user's name, once `load` has run; never reads a file itself, so it is
/// safe where blocking is not allowed.
pub fn user(uid: u64) -> Option<String> {
    users_known()?.get(&uid).cloned()
}

pub fn group(gid: u64) -> Option<String> {
    groups_known()?.get(&gid).cloned()
}

/// `rwxr-xr-x (755)` for the permission bits of a mode, as `ls` writes
/// them (`skwir_core::op::access::mode_text`).
pub fn mode(mode: u64) -> String {
    skwir_core::op::access::mode_text(u32::try_from(mode & 0o7777).unwrap_or_default())
}

/// The user skwir runs as (its effective id), whose files it may change
/// the access of; `None` where users are not numbers (Windows).
pub fn me() -> Option<u64> {
    #[cfg(unix)]
    {
        Some(u64::from(rustix::process::geteuid().as_raw()))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// The login shell the system's list of users gives the user skwir runs
/// as ([`me`]; `/etc/passwd`'s last field, a Mac's Directory Services'
/// `UserShell`): what a terminal starts where `$SHELL` names none, as a
/// login would. `None` where neither lists the user (LDAP's), names no
/// shell, and on Windows. Reads a file or asks the directory: call it
/// from a worker.
pub fn login_shell() -> Option<String> {
    #[cfg(unix)]
    {
        let me = me()?;
        #[cfg(target_os = "macos")]
        {
            load();
            if let Some(shell) = user(me).and_then(|name| mac::login_shell(&name)) {
                return Some(shell);
            }
        }
        shell_in(&std::fs::read_to_string("/etc/passwd").ok()?, me)
    }
    #[cfg(windows)]
    {
        None
    }
}

/// The shell `passwd`, the text of `/etc/passwd`, gives the user `id`: the
/// last field of its first line, `None` where it is empty. Unix's.
#[cfg(any(unix, test))]
pub(crate) fn shell_in(passwd: &str, id: u64) -> Option<String> {
    passwd
        .lines()
        .find_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let [_, _, line_id, _, _, _, shell] = fields[..] else {
                return None;
            };
            (line_id.parse::<u64>().ok() == Some(id)).then(|| shell.to_owned())
        })
        .filter(|shell| !shell.is_empty())
}

/// The groups the user is in, the one new files take first: those a file
/// of theirs can be given to. None on Windows.
pub fn my_groups() -> Vec<u64> {
    #[cfg(unix)]
    {
        let mut groups = vec![u64::from(rustix::process::getegid().as_raw())];
        for group in rustix::process::getgroups().unwrap_or_default() {
            let group = u64::from(group.as_raw());
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
        groups
    }
    #[cfg(not(unix))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names read move what keys on them: their generation, and what
    /// asked to be told while they were not read; read, they are final
    /// here (a Mac's directory may answer later), and nothing more is
    /// kept to tell. A process of its own, as nextest runs each test.
    #[test]
    fn what_keys_on_the_names_is_told_once_they_are_read() {
        assert!(!loaded(), "the names read before the test, in its process");
        let changed = Arc::new(AtomicU64::new(0));
        let gone = Arc::new(AtomicU64::new(0));
        tell_when_named(&changed);
        tell_when_named(&gone);
        drop(gone);
        let before = generation();
        load();
        assert_eq!(generation(), before + 1);
        assert_eq!(changed.load(Ordering::Acquire), 1);
        load();
        assert_eq!(generation(), before + 1, "read once");
        let after = Arc::new(AtomicU64::new(0));
        tell_when_named(&after);
        assert!(TOLD.lock().unwrap().is_empty(), "nothing kept to tell");
        assert!(!asks_again());
    }

    #[test]
    fn names_and_modes_read_as_words() {
        let names = parse(
            "root:x:0:0:root:/root:/bin/sh\n# comment\nada:x:1000:100::/home/ada:/bin/sh\nalias:x:1000:100::/:/bin/sh\n",
        );
        assert_eq!(names.get(&0).map(String::as_str), Some("root"));
        assert_eq!(
            names.get(&1000).map(String::as_str),
            Some("ada"),
            "the first name wins"
        );
        assert_eq!(names.len(), 2);
        assert_eq!(mode(0o100_644), "rw-r--r-- (644)");
        assert_eq!(mode(0o040_755), "rwxr-xr-x (755)");
        assert_eq!(mode(0o041_777), "rwxrwxrwt (1777)");
        assert_eq!(mode(0o042_775), "rwxrwsr-x (2775)");
        assert_eq!(mode(0o104_644), "rwSr--r-- (4644)");
    }

    /// A Mac's directory lists a record's name, then its value; a record
    /// without the key is alone on its line. Its ids are signed
    /// (`nobody` is -2), as a file's owner is not.
    #[test]
    fn a_directory_listing_names_ids() {
        let text = "_www                    70\nada                     501\nnobody                  -2\nnokey\nalias   501\n";
        let listed: Vec<(String, String)> = listing(text)
            .into_iter()
            .map(|(name, id)| (name.to_owned(), id.to_owned()))
            .collect();
        assert_eq!(listed.len(), 4, "the record without the key left out");
        let names = ids(&listed);
        assert_eq!(names.get(&501).map(String::as_str), Some("ada"));
        assert_eq!(names.get(&70).map(String::as_str), Some("_www"));
        assert_eq!(
            names.get(&4_294_967_294).map(String::as_str),
            Some("nobody")
        );
        assert_eq!(
            parse("nobody:*:-2:-2::0:0:Unprivileged User:/var/empty:/usr/bin/false\n")
                .get(&4_294_967_294)
                .map(String::as_str),
            Some("nobody")
        );
    }

    /// An id is 32 bits, a negative one its two's complement: one past
    /// them names no file's owner, never another's (4294967296 is not
    /// root's 0).
    #[test]
    fn an_id_past_32_bits_is_none() {
        assert_eq!(id_of("0"), Some(0));
        assert_eq!(id_of("4294967295"), Some(4_294_967_295));
        assert_eq!(id_of("-2"), Some(4_294_967_294));
        assert_eq!(id_of("-2147483648"), Some(2_147_483_648));
        assert_eq!(id_of("4294967296"), None);
        assert_eq!(id_of("-2147483649"), None);
        assert_eq!(id_of("x"), None);
        let names = parse("evil:x:4294967296:0::/:/bin/sh\nroot:x:0:0:root:/root:/bin/sh\n");
        assert_eq!(names.get(&0).map(String::as_str), Some("root"));
        assert_eq!(names.len(), 1);
    }

    /// A record's value as `dscl . -read` writes it: on its key's line, or
    /// on the next where it is long; none where the key is not there.
    #[test]
    fn a_directory_record_s_value_is_read_on_its_line_or_the_next() {
        assert_eq!(
            read_value("UserShell: /bin/zsh\n", "UserShell").as_deref(),
            Some("/bin/zsh")
        );
        assert_eq!(
            read_value("UserShell:\n /opt/shells/my shell\n", "UserShell").as_deref(),
            Some("/opt/shells/my shell")
        );
        assert_eq!(read_value("RealName: Ada\n", "UserShell"), None);
        assert_eq!(read_value("UserShellX: /bin/sh\n", "UserShell"), None);
        assert_eq!(read_value("UserShell:\n", "UserShell"), None);
    }

    /// On a Mac the user's own account is named, though `/etc/passwd`
    /// lists the system's alone, and has a login shell.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_macs_own_account_is_named() {
        load();
        let me = me().unwrap();
        let name = user(me);
        assert!(name.is_some(), "uid {me} unnamed");
        assert!(group(u64::from(rustix::process::getegid().as_raw())).is_some());
        let shell = login_shell().expect("a login shell");
        assert!(shell.starts_with('/'), "{shell}");
    }

    /// The login shell is the last field of the user's first whole line; a
    /// line that names none names no shell.
    #[test]
    fn the_login_shell_is_the_users_first_lines() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n# a note\nbad:line\nada:x:1000:100::/home/ada\nada:x:1000:100::/home/ada:/usr/bin/fish\nalias:x:1000:100::/:/bin/zsh\nnone:x:1001:100::/home/none:\n";
        assert_eq!(shell_in(passwd, 0).as_deref(), Some("/bin/bash"));
        assert_eq!(shell_in(passwd, 1000).as_deref(), Some("/usr/bin/fish"));
        assert_eq!(shell_in(passwd, 1001), None);
        assert_eq!(shell_in(passwd, 1002), None);
    }
}
