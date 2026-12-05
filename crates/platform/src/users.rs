//! Names for the numeric owner and group of a file.
//!
//! Read once from `/etc/passwd` and `/etc/group` by `load`, on a worker: no
//! unsafe `getpwuid`, and no lookup service that could block. A user
//! those files do not list (LDAP, a container's stray id) keeps its number.
use std::collections::HashMap;
use std::sync::OnceLock;

fn table(path: &str) -> HashMap<u64, String> {
    std::fs::read_to_string(path)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// `name:password:id:...` lines; the first name of an id wins.
pub(crate) fn parse(text: &str) -> HashMap<u64, String> {
    let mut names = HashMap::new();
    for line in text.lines() {
        let mut fields = line.split(':');
        if let (Some(name), Some(_), Some(id)) = (fields.next(), fields.next(), fields.next())
            && let Ok(id) = id.parse()
            && !name.is_empty()
        {
            names.entry(id).or_insert_with(|| name.to_owned());
        }
    }
    names
}

static USERS: OnceLock<HashMap<u64, String>> = OnceLock::new();
static GROUPS: OnceLock<HashMap<u64, String>> = OnceLock::new();

/// Read both files. Call it from a worker: a file read can block.
pub fn load() {
    USERS.get_or_init(|| table("/etc/passwd"));
    GROUPS.get_or_init(|| table("/etc/group"));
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
/// as ([`me`]; `/etc/passwd`'s last field): what a terminal starts where
/// `$SHELL` names none, as a login would. `None` where the file does not
/// list the user (a directory's, LDAP's), names no shell, and on Windows.
/// Reads a file: call it from a worker.
pub fn login_shell() -> Option<String> {
    let me = me()?;
    shell_in(&std::fs::read_to_string("/etc/passwd").ok()?, me)
}

/// The shell `passwd`, the text of `/etc/passwd`, gives the user `id`: the
/// last field of its first line, `None` where it is empty.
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
