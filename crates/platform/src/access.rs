//! What the system adds to a file's mode: POSIX ACLs (`ls` shows them as
//! a `+` after the mode), file capabilities (what `setcap` gave a program)
//! and a security label (`SELinux`). They are the system's, not notes: read here,
//! for the one file Properties shows, on a worker; never per row.
//!
//! All three are extended attributes in the `system.` and `security.`
//! namespaces, read through what a link leads to, as its permissions are.
//! A Mac's access list is its own (`acl_get_file`, the entries `ls -le`
//! shows), and Windows' is the file's security descriptor (the entries
//! Explorer's Security tab shows, by their basic rights; those only new
//! items in a folder are given, apart).

use std::path::Path;

const ACL_ACCESS: &str = "system.posix_acl_access";
const ACL_DEFAULT: &str = "system.posix_acl_default";
const CAPABILITIES: &str = "security.capability";
const SELINUX: &str = "security.selinux";

/// What a fact of `facts_words` is.
#[derive(Clone, Copy)]
enum Fact {
    Access,
    Default,
    Capabilities,
    SELinux,
}

impl Fact {
    /// Its label, as words.
    fn words(self) -> skwir_core::words::Words {
        match self {
            Fact::Access => skwir_core::words!(
                access_acl = "Access list",
                note = "A row of Properties: who else may read or change the file, beyond its mode (a POSIX access control list)."
            ),
            Fact::Default => skwir_core::words!(
                access_acl_default = "Default for new items",
                note = "A row of a folder's Properties: the access list each item made in it is given."
            ),
            Fact::Capabilities => skwir_core::words!(
                access_capabilities = "Capabilities",
                note = "A row of a program's Properties: the privileges it is given when it runs (file capabilities, as setcap sets them)."
            ),
            // A name, as written.
            Fact::SELinux => skwir_core::words::Words::as_written("SELinux"),
        }
    }
}

/// The facts of `path` beyond its mode, each with its label, in the
/// order Properties shows them; nothing for a file that has none.
pub fn facts_words(path: &Path) -> Vec<(skwir_core::words::Words, String)> {
    read_facts(path)
        .into_iter()
        .map(|(fact, value)| (fact.words(), value))
        .collect()
}

/// The facts of `path`, by what each is.
fn read_facts(path: &Path) -> Vec<(Fact, String)> {
    // The attributes Linux keeps its lists in; none where they cannot be
    // listed (a volume that keeps none, Windows'), which leaves the
    // system's own list (`system_acl`) to be read.
    let names: Vec<String> = skwir_core::fs::xattr::list_deref(path)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|n| n.into_string().ok())
        .collect();
    let read = |name: &str| {
        names
            .iter()
            .any(|n| n == name)
            .then(|| skwir_core::fs::xattr::get_deref(path, name).ok().flatten())
            .flatten()
    };
    let mut out = Vec::new();
    if let Some(acl) = read(ACL_ACCESS).as_deref().and_then(acl) {
        out.push((Fact::Access, acl));
    }
    if let Some(acl) = read(ACL_DEFAULT).as_deref().and_then(acl) {
        out.push((Fact::Default, acl));
    }
    if let Some(caps) = read(CAPABILITIES).as_deref().and_then(capabilities) {
        out.push((Fact::Capabilities, caps));
    }
    out.extend(system_acl(path));
    if let Some(label) = read(SELINUX) {
        let label = String::from_utf8_lossy(&label)
            .trim_end_matches('\0')
            .trim()
            .to_owned();
        if !label.is_empty() {
            out.push((Fact::SELinux, label));
        }
    }
    out
}

fn rwx(perm: u16) -> String {
    [(4, 'r'), (2, 'w'), (1, 'x')]
        .iter()
        .map(|(bit, c)| if perm & bit != 0 { *c } else { '-' })
        .collect()
}

/// An ACL as the kernel stores it (a version, then tag, permissions and
/// id for each entry), in words: the users and groups it names, and the
/// mask that bounds them. The owner, group and others it repeats from
/// the mode are left out: the Access row says them.
fn acl(value: &[u8]) -> Option<String> {
    const VERSION: u32 = 2;
    const USER: u16 = 0x02;
    const GROUP: u16 = 0x08;
    const MASK: u16 = 0x10;
    const USER_OBJ: u16 = 0x01;
    const GROUP_OBJ: u16 = 0x04;
    const OTHER: u16 = 0x20;
    let (version, entries) = value.split_first_chunk::<4>()?;
    if u32::from_le_bytes(*version) != VERSION || entries.len() % 8 != 0 {
        return None;
    }
    let mut named = Vec::new();
    let mut mask = None;
    let mut base = Vec::new();
    for [t0, t1, p0, p1, i0, i1, i2, i3] in entries.as_chunks::<8>().0.iter().copied() {
        let tag = u16::from_le_bytes([t0, t1]);
        let perm = u16::from_le_bytes([p0, p1]);
        let id = u64::from(u32::from_le_bytes([i0, i1, i2, i3]));
        // Transitional: each entry said once here, the list joined in
        // code (ADR-139); `rwx` is the mode's notation, as written.
        match tag {
            USER => named.push(
                skwir_core::words!(
                    access_acl_user = "user { $user }: { $permissions }",
                    user = crate::users::user(id).unwrap_or_else(|| id.to_string()),
                    permissions = rwx(perm),
                    note = "An entry of a file's access list in Properties. user: a user's name or number; permissions: rwx notation (r read, w write, x run), as written."
                )
                .say(),
            ),
            GROUP => named.push(
                skwir_core::words!(
                    access_acl_group = "group { $group }: { $permissions }",
                    group = crate::users::group(id).unwrap_or_else(|| id.to_string()),
                    permissions = rwx(perm),
                    note = "An entry of a file's access list in Properties. group: a group's name or number; permissions: rwx notation, as written."
                )
                .say(),
            ),
            MASK => mask = Some(rwx(perm)),
            USER_OBJ => base.push(
                skwir_core::words!(
                    access_acl_owner = "owner: { $permissions }",
                    permissions = rwx(perm),
                    note = "An entry of a folder's default access list: what the owner of an item made in it may do. permissions: rwx notation, as written."
                )
                .say(),
            ),
            GROUP_OBJ => base.push(
                skwir_core::words!(
                    access_acl_owning_group = "group: { $permissions }",
                    permissions = rwx(perm),
                    note = "An entry of a folder's default access list: what the group of an item made in it may do. permissions: rwx notation, as written."
                )
                .say(),
            ),
            OTHER => base.push(
                skwir_core::words!(
                    access_acl_others = "others: { $permissions }",
                    permissions = rwx(perm),
                    note = "An entry of a folder's default access list: what everyone else may do with an item made in it. permissions: rwx notation, as written."
                )
                .say(),
            ),
            _ => return None,
        }
    }
    // A default list has no mode to repeat: it is said in full.
    // Transitional: a list argument (ADR-139).
    if named.is_empty() {
        return (!base.is_empty()).then(|| base.join(", "));
    }
    if let Some(mask) = mask {
        named.push(
            skwir_core::words!(
                access_acl_mask = "at most { $permissions }",
                permissions = mask,
                note = "The last entry of a file's access list: what no user or group it names may exceed. permissions: rwx notation, as written."
            )
            .say(),
        );
    }
    Some(named.join(", "))
}

/// Who an entry of an access list names, and whether it allows or denies.
#[cfg_attr(target_os = "linux", allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    User,
    Group,
}

/// An entry of a Mac's or Windows' access list, said: who, whether it
/// allows or denies, and the rights (said already, or as written).
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn entry(who: Who, name: &str, allows: bool, rights: &str) -> String {
    let how = if allows { "allow" } else { "deny" };
    match who {
        Who::User => skwir_core::words!(
            access_ace_user = "user { $user }: { $how ->
                [deny] denied { $rights }
               *[allow] { $rights }
            }",
            user = name.to_owned(),
            how = how,
            rights = rights.to_owned(),
            note = "An entry of a Mac's or Windows' access list in Properties. user: a user's name; how: allow or deny, what the entry does; rights: what it allows or denies (on a Mac as the system writes them, read,write)."
        )
        .say(),
        Who::Group => skwir_core::words!(
            access_ace_group = "group { $group }: { $how ->
                [deny] denied { $rights }
               *[allow] { $rights }
            }",
            group = name.to_owned(),
            how = how,
            rights = rights.to_owned(),
            note = "An entry of a Mac's or Windows' access list in Properties. group: a group's name; how: allow or deny, what the entry does; rights: what it allows or denies."
        )
        .say(),
    }
}

/// A Mac's access list as `acl_to_text` writes it: after its first line,
/// an entry a line, `user:UUID:name:id:allow:read,write` (a group's
/// `group:`), its rights as written, how it passes down after a comma
/// (`allow,file_inherit,directory_inherit`, Libc's `acl_translate.c`).
/// The entries that apply to the item, inherited or passed down too, and
/// those only given to new items (`only_inherit`, as Windows'
/// inherit-only entries), each a fact where it has any.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn apple_acl(text: &str) -> Vec<(Fact, String)> {
    let (mut own, mut given) = (Vec::new(), Vec::new());
    for line in text.lines() {
        if line.starts_with('!') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.trim().split(':').collect();
        let who = match fields.first() {
            Some(&"user") => Who::User,
            Some(&"group") => Who::Group,
            _ => continue,
        };
        let name = match (fields.get(2), fields.get(3), fields.get(1)) {
            (Some(name), _, _) if !name.is_empty() => *name,
            (_, Some(id), _) if !id.is_empty() => *id,
            (_, _, Some(uuid)) => *uuid,
            _ => continue,
        };
        let Some(mut how) = fields.get(4).map(|how| how.split(',')) else {
            continue;
        };
        let allows = match how.next() {
            Some("allow") => true,
            Some("deny") => false,
            _ => continue,
        };
        let only_given = how.any(|flag| flag == "only_inherit");
        let rights = fields
            .get(5)
            .copied()
            .unwrap_or_default()
            .replace(',', ", ");
        let line = entry(who, name, allows, &rights);
        if only_given {
            given.push(line);
        } else {
            own.push(line);
        }
    }
    // Transitional: a list argument (ADR-139).
    [(Fact::Access, own), (Fact::Default, given)]
        .into_iter()
        .filter(|(_, entries)| !entries.is_empty())
        .map(|(fact, entries)| (fact, entries.join("; ")))
        .collect()
}

/// The Mac's access list of `path`, through what a link leads to.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // The system's access lists (`acl(3)`).
fn system_acl(path: &Path) -> Vec<(Fact, String)> {
    use std::ffi::{CStr, CString, c_char, c_void};
    use std::os::unix::ffi::OsStrExt as _;
    /// `ACL_TYPE_EXTENDED`, the Mac's one kind of list.
    const EXTENDED: u32 = 0x0000_0100;
    unsafe extern "C" {
        fn acl_get_file(path: *const c_char, kind: u32) -> *mut c_void;
        fn acl_to_text(acl: *mut c_void, length: *mut isize) -> *mut c_char;
        fn acl_free(object: *mut c_void) -> i32;
    }
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return Vec::new();
    };
    // SAFETY: a NUL-terminated path; the list and its text, when made,
    // read as C strings and freed by `acl_free`, as acl(3) asks.
    let text = unsafe {
        let acl = acl_get_file(path.as_ptr(), EXTENDED);
        if acl.is_null() {
            return Vec::new();
        }
        let text = acl_to_text(acl, std::ptr::null_mut());
        let said = (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().into_owned());
        if !text.is_null() {
            acl_free(text.cast());
        }
        acl_free(acl);
        said
    };
    text.as_deref().map(apple_acl).unwrap_or_default()
}

/// Windows' basic rights in `mask`, as Explorer's Security tab names
/// them: full control, modify, else read and run (or read) and write;
/// special rights where none of them is whole. Generic rights (an entry
/// only new items are given) count as the rights they stand for.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_rights(mask: u32) -> String {
    const FULL: u32 = 0x001F_01FF;
    const MODIFY: u32 = 0x0013_01BF;
    const READ_RUN: u32 = 0x0012_00A9;
    const READ: u32 = 0x0012_0089;
    const WRITE: u32 = 0x0010_0116;
    const GENERIC_ALL: u32 = 0x1000_0000;
    const GENERIC_EXECUTE: u32 = 0x2000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const GENERIC_READ: u32 = 0x8000_0000;
    let mut mask = mask;
    for (generic, rights) in [
        (GENERIC_ALL, FULL),
        (GENERIC_EXECUTE, READ_RUN & !READ | 0x0010_0000),
        (GENERIC_WRITE, WRITE),
        (GENERIC_READ, READ),
    ] {
        if mask & generic != 0 {
            mask = mask & !generic | rights;
        }
    }
    let has = |rights: u32| mask & rights == rights;
    if has(FULL) {
        return skwir_core::words!(
            access_rights_full = "full control",
            note = "What an entry of Windows' access list allows or denies, as Explorer's Security tab says it."
        )
        .say();
    }
    if has(MODIFY) {
        return skwir_core::words!(
            access_rights_modify = "modify",
            note = "What an entry of Windows' access list allows or denies: read, run, write and delete, as Explorer says it."
        )
        .say();
    }
    let mut rights = Vec::new();
    if has(READ_RUN) {
        rights.push(
            skwir_core::words!(
                access_rights_read_run = "read and run",
                note = "What an entry of Windows' access list allows or denies: read and run (Explorer's Read & execute)."
            )
            .say(),
        );
    } else if has(READ) {
        rights.push(
            skwir_core::words!(
                access_rights_read = "read",
                note = "What an entry of Windows' access list allows or denies: read, as Explorer says it."
            )
            .say(),
        );
    }
    if has(WRITE) {
        rights.push(
            skwir_core::words!(
                access_rights_write = "write",
                note = "What an entry of Windows' access list allows or denies: write, as Explorer says it."
            )
            .say(),
        );
    }
    if rights.is_empty() {
        return skwir_core::words!(
            access_rights_special = "special rights",
            note = "What an entry of Windows' access list allows or denies, when it is none of Explorer's basic rights (Explorer's Special permissions)."
        )
        .say();
    }
    // Transitional: a list argument (ADR-139).
    rights.join(", ")
}

/// Windows' access list of `path` (its DACL), through what a link leads
/// to: the entries the file has, then those only new items in a folder
/// are given (`INHERIT_ONLY_ACE`), each by its user's or group's name.
#[cfg(windows)]
#[allow(unsafe_code)] // The security descriptor's entries.
fn system_acl(path: &Path) -> Vec<(Fact, String)> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
        LookupAccountSidW, PSECURITY_DESCRIPTOR, SID_NAME_USE, SidTypeUser,
    };
    const ALLOWED: u8 = 0; // ACCESS_ALLOWED_ACE_TYPE
    const DENIED: u8 = 1; // ACCESS_DENIED_ACE_TYPE
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: a NUL-terminated path; the DACL points into the descriptor,
    // which is freed with `LocalFree` once read.
    let status = unsafe {
        GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut dacl,
            std::ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    if status != ERROR_SUCCESS || dacl.is_null() {
        if !descriptor.is_null() {
            // SAFETY: the descriptor the call made.
            unsafe { LocalFree(descriptor) };
        }
        return Vec::new();
    }
    let (mut own, mut given) = (Vec::new(), Vec::new());
    // SAFETY: the DACL's entries, below its count, each read as the
    // allowed or denied entry its header says it is (the two share their
    // layout), its SID within it.
    unsafe {
        for index in 0..u32::from((*dacl).AceCount) {
            let mut ace: *mut std::ffi::c_void = std::ptr::null_mut();
            if GetAce(dacl, index, &raw mut ace) == 0 || ace.is_null() {
                continue;
            }
            let header = &*ace.cast::<ACE_HEADER>();
            let allows = match header.AceType {
                ALLOWED => true,
                DENIED => false,
                _ => continue,
            };
            let ace = &*ace.cast::<ACCESS_ALLOWED_ACE>();
            let sid = (&raw const ace.SidStart).cast_mut().cast();
            let (mut account, mut domain) = ([0u16; 256], [0u16; 256]);
            let (mut account_len, mut domain_len) = (256u32, 256u32);
            let mut kind: SID_NAME_USE = 0;
            let found = LookupAccountSidW(
                std::ptr::null(),
                sid,
                account.as_mut_ptr(),
                &raw mut account_len,
                domain.as_mut_ptr(),
                &raw mut domain_len,
                &raw mut kind,
            ) != 0;
            let who = if found && kind == SidTypeUser {
                Who::User
            } else {
                Who::Group
            };
            let named = if found {
                let account = String::from_utf16_lossy(&account[..account_len as usize]);
                let domain = String::from_utf16_lossy(&domain[..domain_len as usize]);
                if domain.is_empty() {
                    account
                } else {
                    format!("{domain}\\{account}")
                }
            } else {
                // A SID no account answers to (a user since deleted).
                let mut text: *mut u16 = std::ptr::null_mut();
                if windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW(
                    sid,
                    &raw mut text,
                ) == 0
                {
                    String::from("?")
                } else {
                    let mut length = 0;
                    while *text.add(length) != 0 {
                        length += 1;
                    }
                    let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
                    LocalFree(text.cast());
                    sid
                }
            };
            let line = entry(who, &named, allows, &windows_rights(ace.Mask));
            if u32::from(header.AceFlags) & INHERIT_ONLY_ACE == 0 {
                own.push(line);
            } else {
                given.push(line);
            }
        }
        LocalFree(descriptor);
    }
    // Transitional: a list argument (ADR-139).
    [(Fact::Access, own), (Fact::Default, given)]
        .into_iter()
        .filter(|(_, entries)| !entries.is_empty())
        .map(|(fact, entries)| (fact, entries.join("; ")))
        .collect()
}

/// Linux's are its attributes, read above.
#[cfg(not(any(target_os = "macos", windows)))]
fn system_acl(_: &Path) -> Vec<(Fact, String)> {
    Vec::new()
}

/// The capabilities' names, by bit.
const CAPS: [&str; 41] = [
    "chown",
    "dac_override",
    "dac_read_search",
    "fowner",
    "fsetid",
    "kill",
    "setgid",
    "setuid",
    "setpcap",
    "linux_immutable",
    "net_bind_service",
    "net_broadcast",
    "net_admin",
    "net_raw",
    "ipc_lock",
    "ipc_owner",
    "sys_module",
    "sys_rawio",
    "sys_chroot",
    "sys_ptrace",
    "sys_pacct",
    "sys_admin",
    "sys_boot",
    "sys_nice",
    "sys_resource",
    "sys_time",
    "sys_tty_config",
    "mknod",
    "lease",
    "audit_write",
    "audit_control",
    "setfcap",
    "mac_override",
    "mac_admin",
    "syslog",
    "wake_alarm",
    "block_suspend",
    "audit_read",
    "perfmon",
    "bpf",
    "checkpoint_restore",
];

fn cap_names(bits: u64) -> String {
    (0..64)
        .filter(|bit| bits & (1 << bit) != 0)
        .map(|bit| match CAPS.get(bit) {
            Some(name) => format!("cap_{name}"),
            None => format!("cap_{bit}"),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// File capabilities as the kernel stores them (`vfs_cap_data`: a
/// revision and the effective flag, then permitted and inheritable sets),
/// written as `getcap` does: `cap_net_raw=ep`.
fn capabilities(value: &[u8]) -> Option<String> {
    const REVISION_MASK: u32 = 0xFF00_0000;
    const REVISION_1: u32 = 0x0100_0000;
    const EFFECTIVE: u32 = 0x0000_0001;
    let word = |i: usize| -> Option<u32> {
        let bytes = value.get(i * 4..i * 4 + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let magic = word(0)?;
    let halves = if magic & REVISION_MASK == REVISION_1 {
        1
    } else {
        2
    };
    let (mut permitted, mut inheritable) = (0u64, 0u64);
    for half in 0..halves {
        permitted |= u64::from(word(1 + half * 2)?) << (32 * half);
        inheritable |= u64::from(word(2 + half * 2)?) << (32 * half);
    }
    let effective = if magic & EFFECTIVE != 0 { "e" } else { "" };
    Some(match (permitted, inheritable) {
        (0, 0) => return None,
        (p, 0) => format!("{}={effective}p", cap_names(p)),
        (0, i) => format!("{}=i", cap_names(i)),
        (p, i) if p == i => format!("{}={effective}ip", cap_names(p)),
        (p, i) => format!("{}={effective}p {}+i", cap_names(p), cap_names(i)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acl_bytes(entries: &[(u16, u16, u32)]) -> Vec<u8> {
        let mut out = 2u32.to_le_bytes().to_vec();
        for (tag, perm, id) in entries {
            out.extend(tag.to_le_bytes());
            out.extend(perm.to_le_bytes());
            out.extend(id.to_le_bytes());
        }
        out
    }

    const NONE: u32 = u32::MAX;

    /// A Mac's list as `acl_to_text` writes it, and Windows' rights as
    /// Explorer's Security tab names them.
    #[test]
    fn a_macs_and_windows_lists_are_said_as_their_systems_show_them() {
        let said = |text: &str| {
            apple_acl(text)
                .into_iter()
                .map(|(fact, said)| (matches!(fact, Fact::Access), said))
                .collect::<Vec<_>>()
        };
        let text = "!#acl 1\nuser:FFFFEEEE-DDDD-CCCC-BBBB-AAAA000001F5:someone:501:allow:read,write\ngroup:ABCDEFAB-CDEF-ABCD-EFAB-CDEF0000000C:everyone:12:deny:delete\n";
        assert_eq!(
            said(text),
            [(
                true,
                "user someone: read, write; group everyone: denied delete".to_owned()
            )]
        );
        assert!(said("!#acl 1\n").is_empty());
        // How each passes down, after a comma: inherited, or passed down
        // too, it applies here; only given to new items, it is said apart.
        let folder = "!#acl 1\n\
            user:FFFFEEEE-DDDD-CCCC-BBBB-AAAA000001F5:someone:501:allow,inherited:read\n\
            group:ABCDEFAB-CDEF-ABCD-EFAB-CDEF0000000C:staff:20:allow,file_inherit,directory_inherit:list,search\n\
            user:FFFFEEEE-DDDD-CCCC-BBBB-AAAA000001F6:other:502:deny,file_inherit,only_inherit:delete\n";
        assert_eq!(
            said(folder),
            [
                (
                    true,
                    "user someone: read; group staff: list, search".to_owned()
                ),
                (false, "user other: denied delete".to_owned())
            ]
        );
        assert_eq!(windows_rights(0x001F_01FF), "full control");
        assert_eq!(windows_rights(0x1000_0000), "full control", "generic");
        assert_eq!(windows_rights(0x0013_01BF), "modify");
        assert_eq!(windows_rights(0x0012_00A9), "read and run");
        assert_eq!(windows_rights(0x0012_0089), "read");
        assert_eq!(windows_rights(0x0012_0089 | 0x0010_0116), "read, write");
        assert_eq!(windows_rights(0xA000_0000), "read and run", "generic");
        assert_eq!(windows_rights(0x0001_0000), "special rights");
        assert_eq!(
            entry(Who::User, "PC\\someone", false, "write"),
            "user PC\\someone: denied write"
        );
    }

    /// A file Windows made has its access list, inherited from its
    /// folder, as Explorer's Security tab shows it.
    #[cfg(windows)]
    #[test]
    fn a_windows_file_shows_its_access_list() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("l'été.txt");
        std::fs::write(&file, b"x").unwrap();
        let facts = read_facts(&file);
        if skwir_core::system::under_wine("files' security descriptors") {
            return;
        }
        assert!(
            facts
                .iter()
                .any(|(fact, said)| matches!(fact, Fact::Access) && !said.is_empty()),
            "{:?}",
            facts.iter().map(|(_, said)| said).collect::<Vec<_>>()
        );
    }

    #[test]
    fn an_acl_names_its_users_and_groups_and_its_mask() {
        let access = acl_bytes(&[
            (0x01, 6, NONE),
            (0x02, 6, 4_000_000_001),
            (0x04, 4, NONE),
            (0x08, 5, 4_000_000_002),
            (0x10, 7, NONE),
            (0x20, 4, NONE),
        ]);
        assert_eq!(
            acl(&access).unwrap(),
            "user 4000000001: rw-, group 4000000002: r-x, at most rwx"
        );
        // A default list is said in full.
        let default = acl_bytes(&[(0x01, 7, NONE), (0x04, 5, NONE), (0x20, 0, NONE)]);
        assert_eq!(
            acl(&default).unwrap(),
            "owner: rwx, group: r-x, others: ---"
        );
        assert_eq!(acl(&[1, 0, 0, 0]), None, "another version");
        assert_eq!(acl(&acl_bytes(&[(0x40, 7, 0)])), None, "an unknown tag");
        assert_eq!(acl(&[2, 0, 0, 0, 1]), None, "a truncated entry");
    }

    #[test]
    fn capabilities_read_as_getcap_writes_them() {
        let caps = |magic: u32, words: &[u32]| {
            let mut out = magic.to_le_bytes().to_vec();
            for w in words {
                out.extend(w.to_le_bytes());
            }
            out
        };
        // Revision 2, effective, cap_net_bind_service and cap_net_raw.
        let bind_raw = (1 << 10) | (1 << 13);
        assert_eq!(
            capabilities(&caps(0x0200_0001, &[bind_raw, 0, 0, 0])).unwrap(),
            "cap_net_bind_service,cap_net_raw=ep"
        );
        // Revision 3 (a root id follows), not effective, a high bit.
        assert_eq!(
            capabilities(&caps(0x0300_0000, &[0, 0, 1 << 7, 0, 0])).unwrap(),
            "cap_bpf=p"
        );
        assert_eq!(
            capabilities(&caps(0x0200_0001, &[1, 1, 0, 0])).unwrap(),
            "cap_chown=eip"
        );
        assert_eq!(
            capabilities(&caps(0x0100_0000, &[1 << 21, 1 << 5])).unwrap(),
            "cap_sys_admin=p cap_kill+i"
        );
        assert_eq!(capabilities(&caps(0x0200_0000, &[0, 0, 0, 0])), None);
        assert_eq!(capabilities(&[0, 0]), None);
    }

    /// A POSIX ACL, in its attribute, read back. Unix alone: every file
    /// of Windows has an access list of its own, which keeps no
    /// attributes (`a_windows_file_shows_its_access_list`).
    #[cfg(unix)]
    #[test]
    fn an_acl_set_on_a_real_file_is_read_back() {
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("access-")
            .tempdir_in(base)
            .unwrap();
        let file = tmp.path().join("it's shared.txt");
        std::fs::write(&file, b"x").unwrap();
        let facts = |file: &Path| -> Vec<(String, String)> {
            facts_words(file)
                .into_iter()
                .map(|(label, value)| (label.english(), value))
                .collect()
        };
        assert!(facts(&file).is_empty(), "a mode alone says nothing more");
        // What `setfacl -m u:4000000001:r` writes: the owner may set it.
        let list = acl_bytes(&[
            (0x01, 6, NONE),
            (0x02, 4, 4_000_000_001),
            (0x04, 4, NONE),
            (0x10, 4, NONE),
            (0x20, 4, NONE),
        ]);
        if skwir_core::fs::xattr::set(&file, ACL_ACCESS, &list).is_err() {
            eprintln!("skipped: no POSIX ACLs here");
            return;
        }
        assert_eq!(
            facts(&file),
            [(
                "Access list".to_owned(),
                "user 4000000001: r--, at most r--".to_owned()
            )]
        );
    }
}
