//! A remote's address: `sftp://me@host:2222/home/me`, `smb://nas/photos`,
//! `rclone://gdrive/Photos` (ADR-077), or a device's on this machine that
//! GVfs reads (`mtp://Example_Phone_0123/`, ADR-096). What the user types,
//! bookmarks and keeps; what a connector turns into a mount. Never a
//! password: one written in an address is refused, not kept.

use std::fmt::{self, Write as _};

use skwir_core::location::Location;
use skwir_core::words;
use skwir_core::words::Words;

/// The protocols an address may name, as a connector maps them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scheme {
    Sftp,
    Smb,
    Dav,
    Davs,
    Ftp,
    Ftps,
    Nfs,
    Afp,
    /// A remote of rclone's configuration, by its name (`rclone://gdrive/`).
    Rclone,
    /// An S3 bucket, through the user's own AWS configuration
    /// (`s3://bucket/path`, `s3://profile@bucket/`, ADR-086).
    S3,
    /// A phone over MTP, by the name GVfs gives it (its USB serial:
    /// `mtp://Example_Phone_0123/`).
    Mtp,
    /// A camera over PTP, through GVfs's gPhoto2, by its USB port
    /// (`gphoto2://[usb:001,004]/`).
    Gphoto2,
    /// An iPhone or an iPad, through GVfs's AFC, by its identifier; a port
    /// names another of its services (`afc://00008030-0123/`).
    Afc,
}

impl Scheme {
    /// Every scheme, each by its own name: what the plugin opens.
    pub const ALL: [Scheme; 13] = [
        Scheme::Sftp,
        Scheme::Smb,
        Scheme::Dav,
        Scheme::Davs,
        Scheme::Ftp,
        Scheme::Ftps,
        Scheme::Nfs,
        Scheme::Afp,
        Scheme::Rclone,
        Scheme::S3,
        Scheme::Mtp,
        Scheme::Gphoto2,
        Scheme::Afc,
    ];

    /// Names another program gives a scheme here: `ssh://` is SFTP for
    /// GVfs, `cifs://` SMB, `webdav://` WebDAV.
    pub const ALIASES: [(&'static str, Scheme); 4] = [
        ("ssh", Scheme::Sftp),
        ("cifs", Scheme::Smb),
        ("webdav", Scheme::Dav),
        ("webdavs", Scheme::Davs),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Scheme::Sftp => "sftp",
            Scheme::Smb => "smb",
            Scheme::Dav => "dav",
            Scheme::Davs => "davs",
            Scheme::Ftp => "ftp",
            Scheme::Ftps => "ftps",
            Scheme::Nfs => "nfs",
            Scheme::Afp => "afp",
            Scheme::Rclone => "rclone",
            Scheme::S3 => "s3",
            Scheme::Mtp => "mtp",
            Scheme::Gphoto2 => "gphoto2",
            Scheme::Afc => "afc",
        }
    }

    /// The device on this machine an address of this scheme names, where
    /// it names one rather than a server: never looked up on a network,
    /// never logged in to, nothing of its kept as a server's (ADR-096).
    pub fn device(self) -> Option<crate::connector::Device> {
        use crate::connector::Device;
        match self {
            Scheme::Mtp | Scheme::Afc => Some(Device::Phone),
            Scheme::Gphoto2 => Some(Device::Camera),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Scheme> {
        let name = name.to_ascii_lowercase();
        Scheme::ALL
            .into_iter()
            .find(|s| s.name() == name)
            .or_else(|| {
                Scheme::ALIASES
                    .into_iter()
                    .find(|(alias, _)| *alias == name)
                    .map(|(_, s)| s)
            })
    }

    /// The protocol in the user's words: "SFTP", "SMB".
    pub fn title(self) -> &'static str {
        match self {
            Scheme::Sftp => "SFTP",
            Scheme::Smb => "SMB",
            Scheme::Dav | Scheme::Davs => "WebDAV",
            Scheme::Ftp | Scheme::Ftps => "FTP",
            Scheme::Nfs => "NFS",
            Scheme::Afp => "AFP",
            Scheme::Rclone => "rclone",
            Scheme::S3 => "S3",
            Scheme::Mtp => "MTP",
            Scheme::Gphoto2 => "PTP",
            Scheme::Afc => "AFC",
        }
    }
}

/// A parsed address. The path is the server's, its bytes decoded: an SMB
/// address's first part is the share.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Address {
    pub scheme: Scheme,
    /// Who to connect as; `None` for the tool's default (ssh's
    /// configuration, the user's name). For SMB, `domain;user` as GVfs
    /// writes it is split: the domain is [`Address::domain`].
    pub user: Option<String>,
    pub domain: Option<String>,
    /// The server; for rclone, the remote's name in its configuration.
    pub host: String,
    pub port: Option<u16>,
    /// The path on the server, decoded, always starting with `/` (`/` for
    /// the server's top).
    pub path: Vec<u8>,
    /// An SFTP address written with no path (`sftp://me@host`): the
    /// folder the server starts a login in (the user's home) is meant, as
    /// `FileZilla` and ssh take it, found once connected; `path` is `/`
    /// meanwhile, and the server's top where it cannot be told.
    pub login: bool,
}

/// Why text is no address, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAnAddress(pub Words);

impl fmt::Display for NotAnAddress {
    /// Its words: in the reader's language while an error's chain is said.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for NotAnAddress {}

impl Address {
    /// Read `text`: `scheme://[user@]host[:port][/path]`. The path's
    /// `%XX` are decoded (a space is written as it is or as `%20`).
    ///
    /// # Errors
    /// When the scheme is not one, the host is missing, or the address
    /// holds a password: Skwir keeps none, and the tool that connects asks.
    pub fn parse(text: &str) -> Result<Address, NotAnAddress> {
        let (scheme, rest) = text.split_once(':').ok_or_else(|| {
            NotAnAddress(words!(
                remote_address_no_protocol = "{ $text } names no protocol",
                text = skwir_core::words::Name(text.to_owned()),
                note = "text: what was typed as an address."
            ))
        })?;
        let scheme = Scheme::from_name(scheme).ok_or_else(|| not_a_protocol(scheme))?;
        Address::parse_rest(scheme, rest)
    }

    /// [`Address::parse`] for what follows the scheme and its colon: a
    /// location's `rest`.
    ///
    /// # Errors
    /// As [`Address::parse`].
    pub fn parse_rest(scheme: Scheme, rest: &str) -> Result<Address, NotAnAddress> {
        let rest = rest.strip_prefix("//").ok_or_else(|| {
            NotAnAddress(words!(
                remote_address_no_slashes = "{ $text } needs // before the server",
                text = skwir_core::words::Name(format!("{}:{rest}", scheme.name())),
                note = "text: what was typed as an address."
            ))
        })?;
        let (authority, path) = match rest.find('/') {
            Some(at) => (&rest[..at], &rest[at..]),
            None => (rest, "/"),
        };
        let login = scheme == Scheme::Sftp && !rest.contains('/');
        // An rclone remote is its name alone, which may hold a space, an
        // `@` or another alphabet: written escaped (`rclone://my%20drive/`).
        if scheme == Scheme::Rclone {
            return Address::rclone(&decoded_text(authority), &decoded(path));
        }
        if scheme.device().is_some() {
            return Address::of_device(scheme, &decoded_text(authority), &decoded(path));
        }
        let (userinfo, hostport) = match authority.rfind('@') {
            Some(at) => (Some(&authority[..at]), &authority[at + 1..]),
            None => (None, authority),
        };
        let (mut user, mut domain) = (None, None);
        if let Some(info) = userinfo {
            if info.contains(':') {
                return Err(NotAnAddress(words!(
                    remote_address_password =
                        "an address holds no password: the server asks for it"
                )));
            }
            let info = decoded_text(info);
            match info.split_once(';') {
                Some((d, u)) if scheme == Scheme::Smb => {
                    domain = (!d.is_empty()).then(|| d.to_owned());
                    user = (!u.is_empty()).then(|| u.to_owned());
                }
                _ => user = (!info.is_empty()).then_some(info),
            }
        }
        let (host, port) = split_port(hostport)?;
        if host.is_empty() {
            return Err(NotAnAddress(words!(
                remote_address_no_server = "{ $text } names no server",
                text = skwir_core::words::Name(format!("{}://{rest}", scheme.name())),
                note = "text: what was typed as an address."
            )));
        }
        // What reaches a tool's command line is a name, never an option of
        // it nor several words: a server's name or address, a user's.
        if !server_name(host) {
            return Err(NotAnAddress(words!(
                remote_address_bad_server = "{ $host } is no server's name",
                host = skwir_core::words::Name(host.to_owned()),
                note = "host: what was typed as a server's name or address."
            )));
        }
        for part in [&user, &domain].into_iter().flatten() {
            if !plain(part) {
                return Err(NotAnAddress(words!(
                    remote_address_bad_user = "{ $user } is no user's name",
                    user = skwir_core::words::Name(part.clone()),
                    note = "user: what was typed as the user's name (or an SMB domain)."
                )));
            }
        }
        let mut path = without_dots(&decoded(path));
        if path.is_empty() {
            path.push(b'/');
        }
        Ok(Address {
            login,
            scheme,
            user,
            domain,
            host: host.to_owned(),
            port,
            path,
        })
    }

    /// The address of rclone's remote `name` at `path`: a name as rclone
    /// takes one ([`rclone_name`]), whatever an address's text could hold.
    ///
    /// # Errors
    /// When rclone would take no remote of that name.
    pub fn rclone(name: &str, path: &[u8]) -> Result<Address, NotAnAddress> {
        if !rclone_name(name) {
            return Err(NotAnAddress(words!(
                remote_address_bad_remote = "{ $name } is no remote's name",
                name = skwir_core::words::Name(name.to_owned()),
                note = "name: what was typed as the name of a remote of rclone's."
            )));
        }
        let mut path = without_dots(path);
        if path.is_empty() {
            path.push(b'/');
        }
        Ok(Address {
            login: false,
            scheme: Scheme::Rclone,
            user: None,
            domain: None,
            host: name.to_owned(),
            port: None,
            path,
        })
    }

    /// The address of the device `authority` names (`Example_Phone_0123`,
    /// `[usb:001,004]`, an iPhone's identifier and a service's port), as
    /// GVfs writes it, at `path`.
    ///
    /// # Errors
    /// When it names a user, or no device GVfs would name so.
    fn of_device(scheme: Scheme, authority: &str, path: &[u8]) -> Result<Address, NotAnAddress> {
        if authority.contains('@') {
            return Err(NotAnAddress(words!(
                remote_address_device_user = "{ $text }: a device's address names no user",
                text = skwir_core::words::Name(authority.to_owned()),
                note = "text: what an address of a phone or a camera names as its device."
            )));
        }
        let (host, port) = split_port(authority)?;
        if !device_name(host) || (port.is_some() && scheme != Scheme::Afc) {
            return Err(NotAnAddress(words!(
                remote_address_bad_device = "{ $text } is no device's name",
                text = skwir_core::words::Name(authority.to_owned()),
                note = "text: what an address of a phone or a camera names as its device."
            )));
        }
        let mut path = without_dots(path);
        if path.is_empty() {
            path.push(b'/');
        }
        Ok(Address {
            login: false,
            scheme,
            user: None,
            domain: None,
            host: host.to_owned(),
            port,
            path,
        })
    }

    /// The address of a location of one of the plugin's schemes.
    ///
    /// # Errors
    /// As [`Address::parse`].
    pub fn of_location(location: &Location) -> Result<Address, NotAnAddress> {
        let scheme =
            Scheme::from_name(&location.scheme).ok_or_else(|| not_a_protocol(&location.scheme))?;
        Address::parse_rest(scheme, &location.rest)
    }

    /// This address as a location, which opens it (`sftp:` and the rest).
    pub fn location(&self) -> Location {
        let text = self.to_string();
        let rest = text
            .split_once(':')
            .map_or(text.as_str(), |(_, rest)| rest)
            .to_owned();
        Location::new(self.scheme.name(), rest)
    }

    /// The server's address, at its top: what one mount of it holds,
    /// for the protocols whose mount is of the whole server (SFTP, FTP,
    /// rclone's remote). An SMB share and an AFP volume are mounted one at
    /// a time: their first part stays. An NFS export may be of several
    /// parts (`/srv/photos`), and a WebDAV share is where its server
    /// serves it (`/remote.php/dav/files/me`, its root often no share at
    /// all), which only the server says: the whole path stays, a folder,
    /// and what a connector mounted for it (GVfs: the export or share
    /// holding it; the system: that folder of it) says the export or
    /// share ([`Connected::address`](crate::connector::Connected)).
    pub fn top(&self) -> Address {
        let mut top = self.clone();
        top.login = false;
        top.path = match self.scheme {
            Scheme::Smb | Scheme::Afp => {
                let share = self.first_part();
                if share.is_empty() {
                    b"/".to_vec()
                } else {
                    [b"/".as_slice(), share, b"/"].concat()
                }
            }
            Scheme::Nfs | Scheme::Dav | Scheme::Davs if !self.path.ends_with(b"/") => {
                [self.path.as_slice(), b"/"].concat()
            }
            Scheme::Nfs | Scheme::Dav | Scheme::Davs => self.path.clone(),
            _ => b"/".to_vec(),
        };
        top
    }

    /// The first part of the path: an SMB share, an AFP volume.
    pub fn first_part(&self) -> &[u8] {
        let path = self.path.strip_prefix(b"/").unwrap_or(&self.path);
        path.split(|b| *b == b'/').next().unwrap_or_default()
    }

    /// Whether `other` is on the same server, as the same user: a mount of
    /// one holds what the other names, below its own path.
    pub fn same_server(&self, other: &Address) -> bool {
        self.scheme == other.scheme
            && self.host.eq_ignore_ascii_case(&other.host)
            && self.effective_port() == other.effective_port()
            && (self.user.is_none() || other.user.is_none() || self.user == other.user)
            && self.domain == other.domain
    }

    /// Where `other` is below `self`, which a mount holds: the path
    /// relative to it, `Some(b"")` for itself. `None` when `other` is
    /// elsewhere.
    pub fn below<'a>(&self, other: &'a Address) -> Option<&'a [u8]> {
        if !self.same_server(other) {
            return None;
        }
        let base = self.path.strip_suffix(b"/").unwrap_or(&self.path);
        let rest = other.path.strip_prefix(base)?;
        if rest.is_empty() {
            return Some(rest);
        }
        rest.strip_prefix(b"/")
    }

    /// The port when the address names the protocol's usual one too, so
    /// `sftp://h` and `sftp://h:22` are one server.
    pub fn effective_port(&self) -> Option<u16> {
        let usual = match self.scheme {
            Scheme::Sftp => Some(22),
            Scheme::Smb => Some(445),
            Scheme::Dav => Some(80),
            Scheme::Davs => Some(443),
            Scheme::Ftp => Some(21),
            Scheme::Ftps => Some(990),
            Scheme::Nfs => Some(2049),
            Scheme::Afp => Some(548),
            Scheme::Rclone | Scheme::S3 | Scheme::Mtp | Scheme::Gphoto2 | Scheme::Afc => None,
        };
        self.port.filter(|p| Some(*p) != usual)
    }

    /// What the user calls it: `me@host`, `photos on nas`, `gdrive`; a
    /// port not its scheme's usual one is said (`nas:8080`), so two
    /// servers of one host are told apart. A device by GVfs's name for it
    /// (`Example Phone 0123 (MTP)`), where its volume's is not known
    /// (`Remotes::label_of`). Said where it is shown; in English where
    /// another program reads it (a keyring's item, a mount's name).
    pub fn label(&self) -> Words {
        if let Some(label) = self.device_label() {
            return label;
        }
        let share = String::from_utf8_lossy(self.first_part()).into_owned();
        let server = match self.effective_port() {
            Some(port) => format!("{}:{port}", self.host),
            None => self.host.clone(),
        };
        match self.scheme {
            Scheme::Smb | Scheme::Afp if !share.is_empty() => share_on(share, server),
            Scheme::Nfs if self.path != b"/" => {
                let path = String::from_utf8_lossy(&self.path);
                let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
                share_on(name.to_owned(), server)
            }
            Scheme::Rclone => Words::as_written(self.host.clone()),
            // A bucket, and the AWS profile it is reached by.
            Scheme::S3 => match &self.user {
                Some(profile) => words!(
                    remote_bucket_label = "{ $bucket } ({ $profile })",
                    bucket = self.host.clone(),
                    profile = profile.clone(),
                    note = "What an S3 bucket is called: bucket is its name, profile the AWS profile it is reached by (both as written)."
                ),
                None => Words::as_written(self.host.clone()),
            },
            // A login and its server, as an address writes them.
            _ => Words::as_written(match &self.user {
                Some(user) => format!("{user}@{server}"),
                None => server,
            }),
        }
    }

    /// What a device's address says of it: its name with spaces, its
    /// protocol after.
    fn device_label(&self) -> Option<Words> {
        device_words(self.scheme, self.bare_host().replace('_', " "))
    }

    /// The address as a URI other programs read (`gio mount`): its path's
    /// bytes `%XX`-escaped but for what a path may hold as it is.
    pub fn uri(&self) -> String {
        let text = self.to_string();
        let start = text.len() - skwir_core::location::escape(&self.path).len();
        let mut uri = text[..start].to_owned();
        for &b in &self.path {
            if b.is_ascii_alphanumeric() || b"-._~/!$&'()*+,;=:@".contains(&b) {
                uri.push(char::from(b));
            } else {
                let _ = write!(uri, "%{b:02X}");
            }
        }
        uri
    }

    /// The name of the server to look up on the network, to tell whether
    /// it is near (`nas.local`, `example.com`, `192.168.1.2`): `None` where
    /// the address names none. A device is on this machine (ADR-096); a
    /// remote of rclone's configuration (`rclone://gdrive/`) and an S3
    /// bucket (`s3://photos/`) are names, not hosts: looked up, they went
    /// to the network's resolvers for nothing, a single-label name waiting
    /// on each, and the system's name service waited with them for every
    /// program on the machine (each process that follows the mounts
    /// asking at once, a user's name took ten seconds to look up).
    pub fn server_name(&self) -> Option<&str> {
        match self.scheme {
            Scheme::Rclone | Scheme::S3 => None,
            scheme if scheme.device().is_some() => None,
            _ => Some(self.bare_host()),
        }
    }

    /// The host without the brackets an IPv6 literal is written in.
    pub fn bare_host(&self) -> &str {
        self.host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(&self.host)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://", self.scheme.name())?;
        match (&self.domain, &self.user) {
            (Some(domain), Some(user)) => write!(f, "{};{}@", encoded(domain), encoded(user))?,
            (Some(domain), None) => write!(f, "{};@", encoded(domain))?,
            (None, Some(user)) => write!(f, "{}@", encoded(user))?,
            (None, None) => {}
        }
        if self.scheme == Scheme::Rclone {
            f.write_str(&remote_name_written(&self.host))?;
        } else {
            f.write_str(&self.host)?;
        }
        if let Some(port) = self.port {
            write!(f, ":{port}")?;
        }
        // Written as it was: no path, the login folder meant.
        if self.login {
            return Ok(());
        }
        f.write_str(&skwir_core::location::escape(&self.path))
    }
}

/// What a share (or an NFS export) of a server is called: `photos on nas`.
fn share_on(share: String, server: String) -> Words {
    words!(
        remote_share_label = "{ $share } on { $server }",
        share = share,
        server = server,
        note = "What a share of a server (SMB, AFP, an NFS export) is called in the sidebar and elsewhere: share is its name, server the server's (with its port where it is not the usual one), both as written."
    )
}

/// What a device GVfs reads on this machine is called, its name `device`
/// (as its address or GVfs says it) and what it is: `None` for a server's
/// scheme.
pub(crate) fn device_words(scheme: Scheme, device: String) -> Option<Words> {
    Some(match scheme {
        Scheme::Mtp => words!(
            remote_gvfs_mtp_label = "{ $device } (MTP)",
            device = device,
            note = "What a phone GVfs reads over MTP is called: device is its name or serial."
        ),
        Scheme::Gphoto2 => words!(
            remote_gvfs_camera_label = "{ $device } (camera)",
            device = device,
            note = "What a camera GVfs reads is called: device is its name or where it is \
                    plugged in."
        ),
        Scheme::Afc => words!(
            remote_gvfs_ios_label = "{ $device } (iOS)",
            device = device,
            note = "What an iPhone or iPad GVfs reads is called: device is its name or serial."
        ),
        _ => return None,
    })
}

/// A server's or a mount's name (`Address::label`, a server's own) as an
/// argument of a sentence: quoted as a name where it is as written (the
/// user's, a login and its server), else its words (`photos on nas`),
/// said in the reader's language as they are, never said here first.
pub(crate) fn named(label: &Words) -> skwir_core::words::Arg {
    if label.is_message() {
        skwir_core::words::Arg::Words(Box::new(label.clone()))
    } else {
        // As written: its text is the user's or the system's, in no
        // language.
        skwir_core::words::Arg::Name(label.english())
    }
}

/// Whether `host` is a server's name (letters, digits, `.`, `-`, `_`; an
/// rclone remote's `+` too) or an address (`[fe80::1%eth0]`), starting with
/// neither `-` nor `.`.
fn server_name(host: &str) -> bool {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '%'));
    }
    !host.starts_with(['-', '.'])
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Whether `host` is a device's name as GVfs writes one: a USB serial
/// (letters, digits, `.`, `-`, `_`, `+`, starting with neither `-` nor
/// `.`) or a port in brackets (`[usb:001,004]`).
fn device_name(host: &str) -> bool {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | ','));
    }
    !host.is_empty()
        && !host.starts_with(['-', '.'])
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Whether a user's or a domain's name is one: not empty, starting with
/// no `-`, holding no control character.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && !name.chars().any(char::is_control)
}

impl Address {
    /// Whether the user's name is one ssh takes as it is on a command line
    /// that splits words at spaces (rclone's `--sftp-ssh`): letters, digits,
    /// `.`, `-`, `_`.
    ///
    /// # Errors
    /// When it holds anything else.
    pub fn ssh_user(&self) -> Result<(), NotAnAddress> {
        match &self.user {
            Some(user)
                if !user
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) =>
            {
                Err(NotAnAddress(words!(
                    remote_address_bad_ssh_user = "{ $user } is no user's name ssh can be given",
                    user = skwir_core::words::Name(user.clone()),
                    note = "user: the user's name an address names."
                )))
            }
            _ => Ok(()),
        }
    }
}

/// `scheme` names no protocol Skwir opens.
fn not_a_protocol(scheme: &str) -> NotAnAddress {
    NotAnAddress(words!(
        remote_address_not_protocol = "{ $scheme } is not a protocol Skwir opens",
        scheme = skwir_core::words::Name(format!("{scheme}:")),
        note = "scheme: what an address names before its colon (sftp, smb)."
    ))
}

/// `host[:port]`, an IPv6 literal in brackets.
fn split_port(hostport: &str) -> Result<(&str, Option<u16>), NotAnAddress> {
    let (host, port) = if hostport.starts_with('[') {
        match hostport.find(']') {
            Some(end) => (&hostport[..=end], hostport[end + 1..].strip_prefix(':')),
            None => {
                return Err(NotAnAddress(words!(
                    remote_address_ipv6 = "{ $text } has no ] to end its IPv6 address",
                    text = skwir_core::words::Name(hostport.to_owned()),
                    note = "An error: an address's server opens an IPv6 address with [ but never closes it with ]. text: what was typed as the server's address and port."
                )));
            }
        }
    } else {
        match hostport.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (hostport, None),
        }
    };
    let port = match port {
        Some("") | None => None,
        Some(port) => Some(port.parse::<u16>().map_err(|_| {
            NotAnAddress(words!(
                remote_address_bad_port = "{ $port } is no port",
                port = skwir_core::words::Name(port.to_owned()),
                note = "port: what was typed after the server's name and a colon."
            ))
        })?),
    };
    Ok((host, port))
}

/// `%XX` decoded, other bytes as they are.
pub fn decoded(text: &str) -> Vec<u8> {
    skwir_core::location::unescape(text)
}

/// `path` without its `.` and `..` parts (RFC 3986's dot segments), never
/// above the server's top: a folder of the server, which the path below a
/// mount's point joins as it is, where `..` would leave the mount for a
/// folder of this machine. Read once decoded: `%2E%2E` is `..` too.
fn without_dots(path: &[u8]) -> Vec<u8> {
    let parts: Vec<&[u8]> = path.split(|b| *b == b'/').collect();
    let mut kept: Vec<&[u8]> = Vec::with_capacity(parts.len());
    let mut folder = false;
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        match *part {
            b"." => folder = last,
            b".." => {
                // The first part is the empty one before the top's `/`.
                if kept.len() > 1 {
                    kept.pop();
                }
                folder = last;
            }
            part => {
                kept.push(part);
                folder = false;
            }
        }
    }
    let mut out = kept.join(&b'/');
    if folder && !out.ends_with(b"/") {
        out.push(b'/');
    }
    out
}

fn decoded_text(text: &str) -> String {
    String::from_utf8_lossy(&decoded(text)).into_owned()
}

/// Whether rclone takes `name` for a remote's: letters and digits of any
/// alphabet, `_ - . + @` and spaces, starting with neither `-` nor a space
/// and ending with no space (rclone's own rule, its `config create`'s).
pub fn rclone_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', ' '])
        && !name.ends_with(' ')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '+' | '@' | ' '))
}

/// An rclone remote's name written into an address: what a server's name
/// does not hold (a space, an `@`, another alphabet) escaped, `%XX` of its
/// bytes, so the address reads back to the name.
fn remote_name_written(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+') {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// A user or domain written into an address: what would end it escaped.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '@' | ':' | ';' | '/' | '%' | '?' | '#') || c.is_control() {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                let _ = write!(out, "%{b:02X}");
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An SFTP address written with no path means the login folder,
    /// and is written back so; one with `/` the server's top. Its top,
    /// what a mount holds, is the server's whatever it meant.
    #[test]
    fn an_sftp_address_with_no_path_means_the_login_folder() {
        let home = Address::parse("sftp://me@h").unwrap();
        assert!(home.login);
        assert_eq!(home.path, b"/");
        assert_eq!(home.to_string(), "sftp://me@h");
        assert_eq!(Address::parse(&home.to_string()).unwrap(), home);
        assert!(!home.top().login);
        assert_eq!(home.top().to_string(), "sftp://me@h/");
        assert!(!Address::parse("sftp://me@h/").unwrap().login);
        assert!(!Address::parse("sftp://me@h/srv").unwrap().login);
        // Other protocols have no login folder.
        assert!(!Address::parse("smb://nas").unwrap().login);
    }

    #[test]
    fn an_address_is_read_and_written_back() {
        let a = Address::parse("sftp://me@example.com:2222/home/me/My Files").unwrap();
        assert_eq!(a.scheme, Scheme::Sftp);
        assert_eq!(a.user.as_deref(), Some("me"));
        assert_eq!(a.host, "example.com");
        assert_eq!(a.port, Some(2222));
        assert_eq!(a.path, b"/home/me/My Files");
        assert_eq!(a.to_string(), "sftp://me@example.com:2222/home/me/My Files");
        assert_eq!(Address::parse(&a.to_string()).unwrap(), a);
        let spaced = Address::parse("sftp://example.com/My%20Files").unwrap();
        assert_eq!(spaced.path, b"/My Files", "a bookmark's %20");
    }

    #[test]
    fn other_programs_names_of_a_scheme_are_taken() {
        assert_eq!(Address::parse("ssh://h/").unwrap().scheme, Scheme::Sftp);
        assert_eq!(Address::parse("cifs://h/s").unwrap().scheme, Scheme::Smb);
        assert_eq!(Address::parse("webdavs://h/").unwrap().scheme, Scheme::Davs);
        assert!(Address::parse("http://h/").is_err());
        assert!(Address::parse("sftp:h").is_err(), "no //");
        assert!(Address::parse("sftp:///path").is_err(), "no server");
    }

    /// What reaches a tool's command line is a name, never an option of
    /// it nor several words: an address holding one is refused.
    #[test]
    fn an_address_passes_no_option_to_a_tool() {
        for text in [
            "sftp://-oProxyCommand=x/",
            "sftp://host -o x/",
            "sftp://-me@host/",
            "sftp://me%0A@host/",
            "sftp://.hidden/",
            "rclone://-x/",
            "smb://WORK%0D;me@nas/s",
        ] {
            assert!(Address::parse(text).is_err(), "{text}");
        }
        assert!(Address::parse("rclone://my.drive+2/").is_ok());
        let spaced = Address::parse("smb://first%20last@nas/s").unwrap();
        assert_eq!(
            spaced.user.as_deref(),
            Some("first last"),
            "SMB names hold spaces"
        );
        assert!(spaced.ssh_user().is_err(), "ssh's do not");
        assert!(
            Address::parse("sftp://me.name_2@host/")
                .unwrap()
                .ssh_user()
                .is_ok()
        );
        let words = Address::parse("sftp://me%20-oProxyCommand=x@host/").unwrap();
        assert!(words.ssh_user().is_err(), "never ssh's words");
    }

    #[test]
    fn a_password_in_an_address_is_refused() {
        let error = Address::parse("sftp://me:secret@h/").unwrap_err();
        assert!(!error.0.english().contains("secret"), "{error}");
    }

    #[test]
    fn an_smb_user_may_say_its_domain() {
        let a = Address::parse("smb://WORK;me@nas/photos/2024").unwrap();
        assert_eq!(
            (a.domain.as_deref(), a.user.as_deref()),
            (Some("WORK"), Some("me"))
        );
        assert_eq!(a.first_part(), b"photos");
        assert_eq!(a.top().path, b"/photos/");
        assert_eq!(a.label().english(), "photos on nas");
        // An NFS export may be of several parts: the server says which.
        let nfs = Address::parse("nfs://nas/srv/photos").unwrap();
        assert_eq!(nfs.top().path, b"/srv/photos/");
        assert_eq!(nfs.top().below(&nfs), Some(b"".as_slice()));
        assert_eq!(Address::parse("nfs://nas/").unwrap().top().path, b"/");
        // So may a WebDAV share, its server's root often none.
        let dav = Address::parse("davs://me@cloud.example/remote.php/dav/files/me").unwrap();
        assert_eq!(dav.top().path, b"/remote.php/dav/files/me/");
        let below =
            Address::parse("davs://me@cloud.example/remote.php/dav/files/me/It's 2024").unwrap();
        assert_eq!(dav.top().below(&below), Some(b"It's 2024".as_slice()));
        assert_eq!(Address::parse("dav://nas:8080/").unwrap().top().path, b"/");
        // A port not the usual one is said; the usual one is not.
        let label = |text: &str| Address::parse(text).unwrap().label().english();
        assert_eq!(label("dav://127.0.0.1:8080/"), "127.0.0.1:8080");
        assert_eq!(label("dav://127.0.0.1:80/"), "127.0.0.1");
        assert_eq!(label("smb://nas:4450/photos"), "photos on nas:4450");
        assert_eq!(label("sftp://me@[fe80::1]:2200/srv"), "me@[fe80::1]:2200");
        assert_eq!(a.to_string(), "smb://WORK;me@nas/photos/2024");
    }

    #[test]
    fn a_path_never_goes_above_the_server_s_top() {
        let path = |text: &str| String::from_utf8(Address::parse(text).unwrap().path).unwrap();
        assert_eq!(path("sftp://h/a/../../etc"), "/etc");
        assert_eq!(path("sftp://h/../.."), "/");
        assert_eq!(path("sftp://h/%2E%2E/%2e%2e/x"), "/x");
        assert_eq!(path("sftp://h/a/./b/.."), "/a/");
        assert_eq!(path("smb://nas/photos/2024/"), "/photos/2024/");
        assert_eq!(path("sftp://h/it's ..x/.y"), "/it's ..x/.y");
        let mount = Address::parse("sftp://me@h/").unwrap();
        let above = Address::parse("sftp://me@h/srv/../../../home").unwrap();
        assert_eq!(mount.below(&above), Some(b"home".as_slice()));
    }

    #[test]
    fn its_uri_escapes_what_a_uri_path_cannot_hold() {
        let a = Address::parse("sftp://me@h/home/me/Two Words/é").unwrap();
        assert_eq!(a.uri(), "sftp://me@h/home/me/Two%20Words/%C3%A9");
    }

    #[test]
    fn ipv6_hosts_keep_their_brackets() {
        let a = Address::parse("sftp://[fe80::1]:2200/srv").unwrap();
        assert_eq!((a.host.as_str(), a.port), ("[fe80::1]", Some(2200)));
        assert_eq!(a.bare_host(), "fe80::1");
        assert_eq!(a.to_string(), "sftp://[fe80::1]:2200/srv");
    }

    #[test]
    fn what_a_mount_holds_is_below_its_address() {
        let mount = Address::parse("sftp://me@h/").unwrap();
        let there = Address::parse("sftp://me@h/home/me/docs").unwrap();
        assert_eq!(mount.below(&there), Some(b"home/me/docs".as_slice()));
        assert_eq!(mount.below(&mount), Some(b"".as_slice()));
        let usual_port = Address::parse("sftp://me@h:22/x").unwrap();
        assert_eq!(mount.below(&usual_port), Some(b"x".as_slice()));
        let other = Address::parse("sftp://you@h/x").unwrap();
        assert_eq!(mount.below(&other), None, "another user");
        let share = Address::parse("smb://nas/photos/").unwrap();
        assert_eq!(
            share.below(&Address::parse("smb://nas/photos/2024").unwrap()),
            Some(b"2024".as_slice())
        );
        assert_eq!(
            share.below(&Address::parse("smb://nas/photosynth").unwrap()),
            None,
            "a share whose name starts the same"
        );
    }

    /// A device GVfs reads has an address of its own (ADR-096), as GVfs
    /// names it: never a user, a port only for an iPhone's services.
    #[test]
    fn a_device_s_address_is_read_and_written_back() {
        use crate::connector::Device;
        let phone = Address::parse("mtp://Example_Phone_0123/").unwrap();
        assert_eq!(
            (phone.scheme, phone.host.as_str(), phone.port),
            (Scheme::Mtp, "Example_Phone_0123", None)
        );
        assert_eq!(phone.to_string(), "mtp://Example_Phone_0123/");
        assert_eq!(phone.label().english(), "Example Phone 0123 (MTP)");
        assert_eq!(phone.scheme.device(), Some(Device::Phone));
        assert_eq!(Scheme::Sftp.device(), None);
        let camera = Address::parse("gphoto2://[usb:001,004]/DCIM/It's 100").unwrap();
        assert_eq!(camera.host, "[usb:001,004]");
        assert_eq!(camera.scheme.device(), Some(Device::Camera));
        assert_eq!(camera.top().to_string(), "gphoto2://[usb:001,004]/");
        assert_eq!(camera.uri(), "gphoto2://[usb:001,004]/DCIM/It's%20100");
        assert_eq!(camera.label().english(), "usb:001,004 (camera)");
        assert_eq!(
            Address::parse("gphoto2://%5Busb%3A001%2C004%5D/").unwrap(),
            camera.top(),
            "escaped, as a URI may write it"
        );
        let documents = Address::parse("afc://00008030-0123:3/").unwrap();
        assert_eq!(documents.port, Some(3));
        assert!(
            !documents.same_server(&Address::parse("afc://00008030-0123/").unwrap()),
            "another of its services"
        );
        for text in [
            "mtp://me@Example_Phone/",
            "mtp://Example_Phone:3/",
            "mtp://-oOption/",
            "mtp:///",
            "gphoto2://[usb 1]/",
        ] {
            assert!(Address::parse(text).is_err(), "{text}");
        }
    }

    /// A server's name is looked up to tell whether it is near; a device,
    /// a remote of rclone's configuration and an S3 bucket name none, and
    /// are never sent to the network's resolvers.
    #[test]
    fn only_a_server_s_name_is_looked_up() {
        let name = |text: &str| {
            Address::parse(text)
                .unwrap()
                .server_name()
                .map(str::to_owned)
        };
        assert_eq!(
            name("sftp://me@nas.local:2222/srv").as_deref(),
            Some("nas.local")
        );
        assert_eq!(name("smb://[fe80::1]/share").as_deref(), Some("fe80::1"));
        assert_eq!(name("dav://127.0.0.1:8080/").as_deref(), Some("127.0.0.1"));
        for text in [
            "s3://bucket-one/",
            "s3://work@photos/2024",
            "rclone://gdrive/Photos",
            "mtp://Example_Phone/",
            "gphoto2://[usb:001,004]/",
        ] {
            assert_eq!(name(text), None, "{text}");
        }
    }

    #[test]
    fn an_address_is_a_location_of_its_scheme() {
        let a = Address::parse("rclone://gdrive/Photos/2024").unwrap();
        let location = a.location();
        assert_eq!(&*location.scheme, "rclone");
        assert_eq!(location.to_string(), "rclone://gdrive/Photos/2024");
        assert_eq!(Address::of_location(&location).unwrap(), a);
        assert_eq!(a.label().english(), "gdrive");
    }
}
