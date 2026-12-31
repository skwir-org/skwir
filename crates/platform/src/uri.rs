//! `file://` URIs, written the way the desktop writes them.
//!
//! One escaping rule for every URI skwir hands to another program or uses as
//! a key: `GLib`'s `g_filename_to_uri`, which GNOME, tumbler, GTK bookmarks and
//! most thumbnailers use. The thumbnail cache is keyed by the MD5 of this
//! string, so a single byte of difference means never finding the desktop's
//! thumbnails, and the desktop never finding ours.
//!
//! Paths are bytes: both directions are lossless for names that are not
//! UTF-8. On Windows a path is written as `GLib` writes it there:
//! `file:///C:/…` for a drive, `file://server/share/…` for a share.

use std::path::{Path, PathBuf};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};

/// What `GLib` escapes in a path (`UNSAFE_PATH` in `gconvert.c`): everything
/// but letters, digits, `-._~/` and `!$&'()*+,:=@`. `;` is escaped.
const PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'/')
    .remove(b'!')
    .remove(b'$')
    .remove(b'&')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*')
    .remove(b'+')
    .remove(b',')
    .remove(b':')
    .remove(b'=')
    .remove(b'@');

/// The `file://` URI of an absolute path, escaped as `g_filename_to_uri` does.
pub fn file_uri(path: &Path) -> String {
    #[cfg(windows)]
    if let Some(path) = path.to_str() {
        return windows_file_uri(path);
    }
    let encoded = percent_encoding::percent_encode(path.as_os_str().as_encoded_bytes(), PATH);
    format!("file://{encoded}")
}

/// A file's URI as SQLite opens one (`SQLITE_OPEN_URI`): [`file_uri`],
/// a Windows share named in its path rather than its authority
/// (`file:////server/share/x`), as SQLite refuses an authority other than
/// `localhost`.
pub fn sqlite_uri(path: &Path) -> String {
    share_in_path(file_uri(path))
}

fn share_in_path(uri: String) -> String {
    match uri.strip_prefix("file://") {
        Some(rest) if !rest.starts_with('/') => format!("file:////{rest}"),
        _ => uri,
    }
}

/// A remote folder's address as a URI other programs read (GTK
/// bookmarks, GVfs): `scheme://` then what follows it, its bytes escaped as
/// a path's are (ADR-077). `rest` is the text after `scheme:`, its `%XX`
/// already decoded: `//me@host/Two Words` gives `//me@host/Two%20Words`;
/// a domain's `;` (`WORK;me@nas`) stays.
pub fn address_uri(scheme: &str, rest: &[u8]) -> String {
    /// [`PATH`], a domain's `;` kept.
    const ADDRESS: &AsciiSet = &PATH.remove(b';');
    let encoded = percent_encoding::percent_encode(rest, ADDRESS);
    format!("{scheme}:{encoded}")
}

/// [`file_uri`] of a Windows path: `C:\a b` is `file:///C:/a%20b`,
/// `\\server\share\x` is `file://server/share/x`. Tested everywhere.
#[cfg(any(windows, test))]
fn windows_file_uri(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    if let Some(share) = slashed.strip_prefix("//") {
        let (host, rest) = share.split_at(share.find('/').unwrap_or(share.len()));
        return format!(
            "file://{host}{}",
            percent_encoding::percent_encode(rest.as_bytes(), PATH)
        );
    }
    format!(
        "file:///{}",
        percent_encoding::percent_encode(slashed.as_bytes(), PATH)
    )
}

/// The path a `file://` URI names on this machine: with no host,
/// `localhost`, or this machine's name, as `ls --hyperlink` writes it.
/// `None` for another scheme or another host (on Windows, another host
/// is a share: `\\server\share`).
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let here = host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || hostname().is_some_and(|name| host.eq_ignore_ascii_case(name));
    #[cfg(windows)]
    {
        windows_path_of(host, path, here).map(PathBuf::from)
    }
    #[cfg(not(windows))]
    here.then(|| PathBuf::from(skwir_core::os_path::from_bytes(percent_decode(path))))
}

/// [`path_of`] for a file of this machine only: a URI naming another host,
/// or a share in its path, is none. For a link a program wrote, which no
/// one chose to follow to a server: on Windows `path_of` makes another
/// host its share (`\\host\share`), which opening would connect to. A
/// path with a NUL in it (`%00`) names no file on any system: none. What
/// a sender left unescaped (a `#`, a `?`, a `%` alone) is read as part of
/// the name, as programs that join `file://` and a path mean it.
pub fn local_path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let host = &rest[..rest.find('/')?];
    let here = host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || hostname().is_some_and(|name| host.eq_ignore_ascii_case(name));
    path_of(uri).filter(|path| {
        here && !path.to_string_lossy().starts_with(r"\\")
            && !path.as_os_str().as_encoded_bytes().contains(&0)
    })
}

/// The path a Mac's file URL names (`file:///a/l%E2%80%99e%CC%81te/`), as
/// its text says: [`local_path_of`], its escapes decoded byte for byte, as
/// gpui reads the pasteboard's (patch 0100's `path_of_file_url`), never
/// through Foundation's file system representation, which decomposes a
/// name. A folder's URL ends in `/`, which is no part of its name: the path
/// keeps none (but the root's), as Foundation's reading keeps none, so a
/// link to a folder is the link, not the folder it leads to.
pub fn path_of_file_url(url: &str) -> Option<PathBuf> {
    let path = local_path_of(url)?;
    let bytes = path.as_os_str().as_encoded_bytes();
    let slashes = bytes.iter().rev().take_while(|&&b| b == b'/').count();
    if slashes == 0 {
        return Some(path);
    }
    // The root is all slashes: its own one stays.
    let kept = (bytes.len() - slashes).max(1);
    Some(PathBuf::from(skwir_core::os_path::from_bytes(
        bytes[..kept].to_vec(),
    )))
}

/// [`path_of`] on Windows, for a URI's `host` and `path` (`/C:/a%20b`):
/// a drive's path here, a share's elsewhere. Tested everywhere.
#[cfg(any(windows, test))]
fn windows_path_of(host: &str, path: &str, here: bool) -> Option<String> {
    let path = String::from_utf8(percent_decode(path))
        .ok()?
        .replace('/', "\\");
    let drive = path.strip_prefix('\\').filter(|p| {
        let b = p.as_bytes();
        b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
    });
    match drive {
        Some(drive) if here => Some(if drive.len() == 2 {
            format!("{drive}\\")
        } else {
            drive.to_owned()
        }),
        None if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") => {
            Some(format!(r"\\{host}{path}"))
        }
        _ => None,
    }
}

/// This machine's name, as `file://` URIs name it, read once: the
/// kernel's on Unix, `COMPUTERNAME` on Windows.
pub fn hostname() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        #[cfg(target_os = "linux")]
        let name = std::fs::read_to_string("/proc/sys/kernel/hostname").ok();
        #[cfg(all(unix, not(target_os = "linux")))]
        let name = Some(
            rustix::system::uname()
                .nodename()
                .to_string_lossy()
                .into_owned(),
        );
        #[cfg(not(unix))]
        let name = std::env::var("COMPUTERNAME").ok();
        name.map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
    })
    .as_deref()
}

/// Decode `%XX` escapes into the bytes they stand for; a `%` not followed by
/// two hex digits is kept as it is.
pub fn percent_decode(s: &str) -> Vec<u8> {
    percent_encoding::percent_decode_str(s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_written_as_other_programs_read_it() {
        assert_eq!(
            address_uri("sftp", b"//me@example.com:2222/home/me/Two Words"),
            "sftp://me@example.com:2222/home/me/Two%20Words"
        );
        assert_eq!(
            address_uri("smb", b"//WORK;me@nas/photos/2024"),
            "smb://WORK;me@nas/photos/2024"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_uri_of_this_machine_is_a_path() {
        assert_eq!(path_of("file:///etc/hosts"), Some("/etc/hosts".into()));
        assert_eq!(path_of("file://localhost/a%20b"), Some("/a b".into()));
        if let Some(host) = hostname() {
            assert_eq!(
                path_of(&format!("file://{host}/srv/x")),
                Some("/srv/x".into())
            );
        }
        assert_eq!(path_of("file://elsewhere.invalid/srv/x"), None);
        assert_eq!(path_of("https://a.b/c"), None);
    }

    #[cfg(unix)]
    #[test]
    fn punctuation_is_escaped_as_glib_does() {
        // What `gio list -u` prints for this name.
        let path = Path::new("/x/a (1) b&c'd!e+f,g;h=i@j:k$l*m~n#o?p%q[r]\"s<t>u^v`w{x}y|z é");
        let uri = file_uri(path);
        assert_eq!(
            uri,
            "file:///x/a%20(1)%20b&c'd!e+f,g%3Bh=i@j:k$l*m~n%23o%3Fp%25q%5Br%5D%22s%3Ct%3Eu%5Ev%60w%7Bx%7Dy%7Cz%20%C3%A9"
        );
        assert_eq!(path_of(&uri).as_deref(), Some(path));
    }

    #[cfg(unix)]
    #[test]
    fn only_local_file_uris_name_a_path() {
        assert_eq!(
            path_of("file://localhost/srv/a%20b").as_deref(),
            Some(Path::new("/srv/a b"))
        );
        assert_eq!(path_of("file://host/srv"), None);
        assert_eq!(path_of("sftp://host/srv"), None);
        assert_eq!(percent_decode("a%20b%zz%4"), b"a b%zz%4");
    }

    #[cfg(unix)]
    #[test]
    fn names_that_are_not_utf8_round_trip() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"/x/caf\xe9"));
        let uri = file_uri(path);
        assert_eq!(uri, "file:///x/caf%E9");
        assert_eq!(path_of(&uri).as_deref(), Some(path));
    }

    #[test]
    fn a_file_of_another_machine_is_no_local_path() {
        #[cfg(unix)]
        {
            assert_eq!(
                local_path_of("file:///tmp/it%27s%20here"),
                Some(PathBuf::from("/tmp/it's here"))
            );
            assert_eq!(
                local_path_of("file://localhost/tmp/x"),
                Some(PathBuf::from("/tmp/x"))
            );
        }
        // A program's link to a server is never followed to it.
        assert_eq!(local_path_of("file://server.example/share/x"), None);
        assert_eq!(local_path_of("https://example.org/"), None);
        // No file is named with a NUL, on any system.
        assert_eq!(local_path_of("file:///tmp/bad%00name.txt"), None);
    }

    /// A sender that joins `file://` and a path leaves its `#`, `?` and
    /// `%` as they are: they are the name's, as before.
    #[cfg(unix)]
    #[test]
    fn what_a_sender_left_unescaped_is_the_names() {
        for (uri, path) in [
            ("file:///tmp/notes#1.txt", "/tmp/notes#1.txt"),
            ("file:///tmp/why?.txt", "/tmp/why?.txt"),
            ("file:///tmp/100% done.txt", "/tmp/100% done.txt"),
        ] {
            assert_eq!(local_path_of(uri), Some(PathBuf::from(path)), "{uri}");
        }
    }

    /// A Mac's file URL names its file byte for byte, a name composed or
    /// decomposed as it is on disk, and a folder's ends in no slash but
    /// the root's (Finder's references followed, `file_reference`).
    #[cfg(unix)]
    #[test]
    fn a_macs_file_url_keeps_its_names_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let composed = "/Users/someone/l\u{2019}\u{e9}t\u{e9} \u{2713}";
        let decomposed = "/Users/someone/l\u{2019}e\u{301}te\u{301} \u{2713}";
        for name in [composed, decomposed] {
            let url = file_uri(Path::new(name));
            assert_eq!(path_of_file_url(&url), Some(PathBuf::from(name)), "{url}");
            assert_eq!(
                path_of_file_url(&format!("{url}/")),
                Some(PathBuf::from(name)),
                "{url}/"
            );
        }
        assert_eq!(
            path_of_file_url("file:///Volumes/disk/a%20folder//"),
            Some(PathBuf::from("/Volumes/disk/a folder"))
        );
        assert_eq!(path_of_file_url("file:///"), Some(PathBuf::from("/")));
        assert_eq!(
            path_of_file_url("file://localhost/x/caf%E9/").as_deref(),
            Some(Path::new(std::ffi::OsStr::from_bytes(b"/x/caf\xe9")))
        );
        assert_eq!(path_of_file_url("file://server.example/share/a/"), None);
        assert_eq!(path_of_file_url("file:///.file/bad%00/"), None);
    }

    #[test]
    fn windows_paths_are_written_as_glib_writes_them_there() {
        assert_eq!(
            windows_file_uri(r"C:\Users\it's me\a b#1.txt"),
            "file:///C:/Users/it's%20me/a%20b%231.txt"
        );
        assert_eq!(
            windows_file_uri(r"\\server\share\x y"),
            "file://server/share/x%20y"
        );
        // SQLite reads a share in the path, never the authority.
        assert_eq!(
            share_in_path(windows_file_uri(r"\\server\share\it's.mbtiles")),
            "file:////server/share/it's.mbtiles"
        );
        assert_eq!(
            share_in_path(windows_file_uri(r"C:\a b.db")),
            "file:///C:/a%20b.db"
        );
        assert_eq!(
            windows_path_of("", "/C:/Users/it's%20me", true).as_deref(),
            Some(r"C:\Users\it's me")
        );
        assert_eq!(windows_path_of("", "/D:", true).as_deref(), Some(r"D:\"));
        assert_eq!(
            windows_path_of("server", "/share/x%20y", false).as_deref(),
            Some(r"\\server\share\x y")
        );
        assert_eq!(windows_path_of("", "/no-drive", true), None);
        assert_eq!(windows_path_of("server", "/C:/x", false), None);
    }
}
