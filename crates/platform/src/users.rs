//! Names for the numeric owner and group of a file.
//!
//! Read once by `load`, on a worker: from `/etc/passwd` and `/etc/group`,
//! with no unsafe `getpwuid` and no lookup service that could block. On a
//! Mac those list the system's own accounts alone, the user's being in
//! Directory Services: there its local node is read instead (`dscl`,
//! within a time limit), the files where it does not answer. A user
//! neither lists (LDAP, a container's stray id) keeps its number.
use std::collections::HashMap;
use std::sync::OnceLock;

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

/// An id as a file's owner carries it: a Mac writes `nobody` as -2,
/// which a file holds as 4294967294.
#[cfg(any(unix, test))]
fn id_of(text: &str) -> Option<u64> {
    let id: i64 = text.parse().ok()?;
    u32::try_from(id.rem_euclid(1 << 32)).ok().map(u64::from)
}

/// The users' names by id: a Mac's from Directory Services, else
/// `/etc/passwd`. None on Windows, whose owners are no numbers (SIDs,
/// which Properties leaves out).
fn users() -> HashMap<u64, String> {
    #[cfg(target_os = "macos")]
    if let Some(names) = mac::listed("/Users", "UniqueID").map(|listed| ids(&listed)) {
        return names;
    }
    #[cfg(unix)]
    {
        table("/etc/passwd")
    }
    #[cfg(windows)]
    {
        HashMap::new()
    }
}

/// The groups' names by id: a Mac's from Directory Services, else
/// `/etc/group`. None on Windows (`users`).
fn groups() -> HashMap<u64, String> {
    #[cfg(target_os = "macos")]
    if let Some(names) = mac::listed("/Groups", "PrimaryGroupID").map(|listed| ids(&listed)) {
        return names;
    }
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
    use std::time::Duration;

    use skwir_core::CancelToken;

    /// How long the directory may take to list: it answers in a few
    /// milliseconds; one that hangs leaves the names to the files.
    const PATIENCE: Duration = Duration::from_secs(10);
    /// The most a listing may write: a machine's accounts, many times over.
    const MOST: u64 = 16 << 20;

    /// `dscl . -list <records> <key>`, read as [`super::listing`]: `None`
    /// where it does not answer.
    pub(super) fn listed(records: &str, key: &str) -> Option<Vec<(String, String)>> {
        let mut command = crate::process::command("/usr/bin/dscl");
        command.args([".", "-list", records, key]);
        let finished =
            crate::process::run_capped(&mut command, None, &CancelToken::new(), PATIENCE, MOST)
                .ok()?;
        if !finished.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&finished.stdout);
        Some(
            super::listing(&text)
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        )
    }

    /// The login shell Directory Services gives the user `id`.
    pub(super) fn login_shell(id: u64) -> Option<String> {
        let names = super::ids(&listed("/Users", "UniqueID")?);
        let name = names.get(&id)?;
        listed("/Users", "UserShell")?
            .into_iter()
            .find(|(user, _)| user == name)
            .map(|(_, shell)| shell)
            .filter(|shell| shell.starts_with('/'))
    }
}

static USERS: OnceLock<HashMap<u64, String>> = OnceLock::new();
static GROUPS: OnceLock<HashMap<u64, String>> = OnceLock::new();

/// Read both lists. Call it from a worker: a file read can block, and a
/// Mac's directory is asked.
pub fn load() {
    USERS.get_or_init(users);
    GROUPS.get_or_init(groups);
}

/// Whether `load` has finished: names shown before it did are only numbers.
pub fn loaded() -> bool {
    USERS.get().is_some() && GROUPS.get().is_some()
}

/// The user's name, once `load` has run; never reads a file itself, so it is
/// safe where blocking is not allowed.
pub fn user(uid: u64) -> Option<String> {
    USERS.get()?.get(&uid).cloned()
}

pub fn group(gid: u64) -> Option<String> {
    GROUPS.get()?.get(&gid).cloned()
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
        if let Some(shell) = mac::login_shell(me) {
            return Some(shell);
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
