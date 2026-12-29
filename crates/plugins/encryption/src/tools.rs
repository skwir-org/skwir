//! The installed tools: age and GnuPG, run as programs (ADR-172, 9, 10).
//! GnuPG is read by its machine output alone (`--with-colons`,
//! `--status-fd`), never its words, which are translated; it never fetches
//! a key. A secret goes to a tool through a pipe, never its command line
//! nor its environment.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sha2::Digest as _;
use skwir_core::secrets::Phrase;
use skwir_core::words::Words;
use skwir_core::{CancelToken, words};
use skwir_platform::process;

use crate::header::{Format, Header, Opener};

/// Where age's passphrase plugin (`age-plugin-batchpass`) reads the
/// passphrase: a descriptor it inherits from age, whose standard input is
/// the plugin's protocol, never its passphrase.
pub const AGE_SECRET_AT: i32 = 3;
/// What a quick question to a tool (its keys) may take.
const ASKED: Duration = Duration::from_secs(10);
/// What decrypting may take: GnuPG's agent may be waiting for the user to
/// type a passphrase in its own window.
const DECRYPTING: Duration = Duration::from_secs(600);

/// An OpenPGP key the keyring here holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PgpKey {
    /// Its owner's first user id (`Name <address>`).
    pub user: Option<String>,
    /// Whether its secret part is here: it opens the file.
    pub secret: bool,
}

/// The keys here that may open a file: the OpenPGP keys it names, the SSH
/// keys whose tag it carries, and whether an age identity is set.
#[derive(Default)]
pub struct Keys {
    pgp: HashMap<String, PgpKey>,
    /// SSH public keys here by their tag, with the private key's file name.
    ssh: HashMap<[u8; 4], String>,
    identity: bool,
}

impl Keys {
    /// Ask GnuPG of the keys `header` names and read the user's SSH public
    /// keys: on a worker.
    pub fn look(header: &Header, identity: Option<&Path>, cancel: &CancelToken) -> Keys {
        let ids: Vec<&str> = header
            .openers
            .iter()
            .filter_map(|opener| match opener {
                Opener::PgpKey { id: Some(id) } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let mut keys = Keys {
            identity: identity.is_some_and(Path::is_file),
            ..Keys::default()
        };
        if !ids.is_empty() && skwir_core::os_path::find_program("gpg").is_some() {
            keys.pgp = pgp_keys(&ids, cancel);
        }
        if header
            .openers
            .iter()
            .any(|o| matches!(o, Opener::SshKey { .. }))
        {
            keys.ssh = ssh_keys();
        }
        keys
    }

    pub fn pgp_named(&self, id: &str) -> Option<&PgpKey> {
        self.pgp.get(id)
    }

    pub fn ssh_named(&self, tag: [u8; 4]) -> Option<String> {
        self.ssh.get(&tag).cloned()
    }

    /// Whether a key here opens the file: `None` where that cannot be
    /// known without trying (an age key, which the file does not name).
    pub fn here(&self, header: &Header) -> Option<bool> {
        let mut unknown = false;
        for opener in &header.openers {
            match opener {
                Opener::Passphrase => {}
                Opener::PgpKey { id: Some(id) } => {
                    if self.pgp.get(id).is_some_and(|key| key.secret) {
                        return Some(true);
                    }
                }
                Opener::SshKey { tag, .. } => {
                    if self.ssh.contains_key(tag) {
                        return Some(true);
                    }
                }
                Opener::PgpKey { id: None } | Opener::AgeKey { .. } => unknown = true,
            }
        }
        if unknown {
            // An age identity set may well be it; a hidden recipient may be
            // any secret key here.
            return (!self.identity && header.format == Format::Age).then_some(false);
        }
        let keyed = header.openers.iter().any(|o| *o != Opener::Passphrase);
        keyed.then_some(false)
    }
}

/// What says the tool a format needs is not installed, if it is not.
pub fn missing(format: &Format) -> Option<Words> {
    let program = program_of(format);
    skwir_core::os_path::find_program(program)
        .is_none()
        .then(|| process::not_installed_said(program))
}

/// What says age cannot take a passphrase from Skwir, if it cannot: its
/// `batchpass` plugin (age 1.3 and later) is not installed. age asks a
/// passphrase on a terminal otherwise, which Skwir has not (ADR-172, 10).
pub fn missing_batchpass() -> Option<Words> {
    skwir_core::os_path::find_program("age-plugin-batchpass")
        .is_none()
        .then(|| {
            words!(
                encryption_no_batchpass = "age cannot be given a passphrase here: age-plugin-batchpass, which comes with age 1.3 and later, is not installed",
                note = "Why a file is not encrypted or decrypted with a passphrase by age. age-plugin-batchpass is a program's name."
            )
        })
}

/// What says `tool` is not installed, if it is not.
pub fn missing_tool(tool: Tool) -> Option<Words> {
    skwir_core::os_path::find_program(tool.program())
        .is_none()
        .then(|| process::not_installed_said(tool.program()))
}

fn program_of(format: &Format) -> &'static str {
    match format {
        Format::Age => "age",
        Format::OpenPgp => "gpg",
    }
}

/// A file name of `name`'s that names nothing else: no folder, no parent,
/// not empty.
pub fn safe_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | '\0') {
                '_'
            } else {
                c
            }
        })
        .collect();
    match name.as_str() {
        "" | "." | ".." => "contents".to_owned(),
        _ => name,
    }
}

/// GnuPG, asked as Skwir asks it: in batch, never on a terminal, its
/// output in English and by status lines, fetching no key.
pub fn gpg() -> Command {
    let mut command = process::command("gpg");
    command
        .env("LC_ALL", "C")
        .args(["--batch", "--no-tty", "--with-colons"])
        .args(["--auto-key-locate", "local", "--no-auto-key-retrieve"]);
    command
}

/// The keys the keyring holds among `ids` (64-bit ids, as files name them:
/// a subkey's id names its primary key's owner).
fn pgp_keys(ids: &[&str], cancel: &CancelToken) -> HashMap<String, PgpKey> {
    let mut found = HashMap::new();
    for (secret, list) in [(false, "--list-keys"), (true, "--list-secret-keys")] {
        let mut command = gpg();
        command.arg(list).args(ids);
        let Ok(done) = process::run_to_exit(&mut command, None, cancel, ASKED) else {
            continue;
        };
        for (id, user) in colons_keys(&String::from_utf8_lossy(&done.stdout)) {
            if !ids.contains(&id.as_str()) {
                continue;
            }
            let key: &mut PgpKey = found.entry(id).or_default();
            key.user = key.user.take().or(user);
            key.secret |= secret;
        }
    }
    found
}

/// Each key and subkey of a `--with-colons` listing, by its 64-bit id,
/// with its primary key's first user id.
fn colons_keys(listing: &str) -> Vec<(String, Option<String>)> {
    let mut keys: Vec<(String, Option<String>)> = Vec::new();
    // Where the primary key being read starts, and its first user id: a
    // subkey listed after it takes it too.
    let (mut primary_from, mut user) = (0, None::<String>);
    for line in listing.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        match fields.first().copied() {
            Some("pub" | "sec") => {
                primary_from = keys.len();
                user = None;
                if let Some(id) = fields.get(4) {
                    keys.push(((*id).to_owned(), None));
                }
            }
            Some("sub" | "ssb") => {
                if let Some(id) = fields.get(4) {
                    keys.push(((*id).to_owned(), user.clone()));
                }
            }
            Some("uid") if user.is_none() => {
                user = fields.get(9).map(|uid| unescape_colons(uid));
                for key in &mut keys[primary_from..] {
                    key.1.clone_from(&user);
                }
            }
            _ => {}
        }
    }
    keys
}

/// A `--with-colons` field, its `\xNN` escapes read.
fn unescape_colons(field: &str) -> String {
    let mut bytes = Vec::new();
    let raw = field.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'\\'
            && raw.get(i + 1) == Some(&b'x')
            && let Some(hex) = field.get(i + 2..i + 4)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            bytes.push(byte);
            i += 4;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The user's SSH public keys (`~/.ssh/*.pub`) whose private key is beside
/// them, by the tag age writes for them: the first four bytes of the
/// SHA-256 of the key's wire form.
fn ssh_keys() -> HashMap<[u8; 4], String> {
    use base64::Engine as _;
    let mut keys = HashMap::new();
    let Some(folder) = skwir_core::os_path::home().map(|home| home.join(".ssh")) else {
        return keys;
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return keys;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "pub") || !path.with_extension("").is_file() {
            continue;
        }
        let Ok(text) = skwir_platform::file::read_regular(&path, 64 * 1024) else {
            continue;
        };
        let text = String::from_utf8_lossy(&text);
        let Some(blob) = text.split_whitespace().nth(1) else {
            continue;
        };
        let Ok(wire) = base64::engine::general_purpose::STANDARD.decode(blob) else {
            continue;
        };
        let digest = sha2::Sha256::digest(&wire);
        let tag = [digest[0], digest[1], digest[2], digest[3]];
        let name = path.with_extension("");
        let name = name.file_name().map(|n| n.to_string_lossy().into_owned());
        keys.insert(tag, name.unwrap_or_default());
    }
    keys
}

/// The user's SSH public key whose tag is `tag`, as age takes a
/// recipient (`ssh-ed25519 AAAA…`), its private key beside it.
pub fn ssh_public(tag: [u8; 4]) -> Option<String> {
    let name = ssh_keys().remove(&tag)?;
    let folder = skwir_core::os_path::home()?.join(".ssh");
    let text =
        skwir_platform::file::read_regular(&folder.join(format!("{name}.pub")), 64 * 1024).ok()?;
    let text = String::from_utf8_lossy(&text);
    let mut fields = text.split_whitespace();
    Some(format!("{} {}", fields.next()?, fields.next()?))
}

/// Whether GnuPG encrypts to every key of `ids` here, tried on nothing: a
/// key not here, or one not trusted enough to encrypt to in batch, fails.
pub fn can_encrypt_to(ids: &[String], cancel: &CancelToken) -> Result<(), ()> {
    let mut command = gpg();
    command.args(["--encrypt", "--output", "-"]);
    for id in ids {
        command.arg("--recipient").arg(id);
    }
    match process::run_to_exit(&mut command, Some(b""), cancel, ASKED) {
        Ok(done) if done.status.success() => Ok(()),
        _ => Err(()),
    }
}

/// The private SSH keys here whose tag `header` carries.
fn ssh_identities(header: &Header) -> Vec<PathBuf> {
    let tags: Vec<[u8; 4]> = header
        .openers
        .iter()
        .filter_map(|o| match o {
            Opener::SshKey { tag, .. } => Some(*tag),
            _ => None,
        })
        .collect();
    if tags.is_empty() {
        return Vec::new();
    }
    let Some(folder) = skwir_core::os_path::home().map(|home| home.join(".ssh")) else {
        return Vec::new();
    };
    ssh_keys()
        .into_iter()
        .filter(|(tag, _)| tags.contains(tag))
        .map(|(_, name)| folder.join(name))
        .collect()
}

/// Why decrypting failed: the passphrase or keys refused, which a new
/// passphrase may answer, or anything else.
#[derive(Debug)]
pub enum Failed {
    Refused,
    Other(anyhow::Error),
}

impl From<anyhow::Error> for Failed {
    fn from(error: anyhow::Error) -> Self {
        Failed::Other(error)
    }
}

impl From<std::io::Error> for Failed {
    fn from(error: std::io::Error) -> Self {
        Failed::Other(error.into())
    }
}

impl From<Failed> for anyhow::Error {
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::Refused => refused().into(),
            Failed::Other(error) => error,
        }
    }
}

/// [`decrypt`], a passphrase asked again while the one given is refused:
/// `ask` is given the attempt, from 1, and answers `None` once the user
/// gives up (or no one can be asked).
///
/// # Errors
/// As [`decrypt`]; the last refusal once the user gives up.
pub fn decrypt_asking(
    header: &Header,
    source: &Path,
    out: &Path,
    identity: Option<&Path>,
    ask: &dyn Fn(u32) -> anyhow::Result<Phrase>,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let attempt = std::cell::Cell::new(0);
    loop {
        let asked = || {
            attempt.set(attempt.get() + 1);
            ask(attempt.get())
        };
        let before = attempt.get();
        match decrypt(header, source, out, identity, &asked, cancel) {
            Ok(()) => return Ok(()),
            Err(Failed::Refused) if attempt.get() > before && attempt.get() < 5 => {}
            Err(failed) => return Err(failed.into()),
        }
    }
}

/// Decrypt `source` into `out`, made new. age opens with the identity set
/// and the SSH keys the file names, else a passphrase asked by
/// `passphrase`; GnuPG with its own keys, its agent asking what it needs.
///
/// # Errors
/// The tool missing, no key or passphrase that opens it, or the tool
/// failing: said in words the user reads.
fn decrypt(
    header: &Header,
    source: &Path,
    out: &Path,
    identity: Option<&Path>,
    passphrase: &dyn Fn() -> anyhow::Result<Phrase>,
    cancel: &CancelToken,
) -> Result<(), Failed> {
    let program = program_of(&header.format);
    let found = process::required(program)?;
    match header.format {
        Format::Age => {
            let mut identities: Vec<PathBuf> =
                identity.map(Path::to_path_buf).into_iter().collect();
            identities.extend(ssh_identities(header));
            identities.retain(|p| p.is_file());
            // A file for a passphrase alone refuses any key given.
            let passphrase_only = header.openers == [Opener::Passphrase];
            if identities.is_empty() || passphrase_only {
                if !header.by_passphrase() {
                    return Err(anyhow::Error::from(no_age_key()).into());
                }
                if let Some(missing) = missing_batchpass() {
                    return Err(anyhow::Error::from(missing).into());
                }
                let secret = passphrase()?.reveal()?;
                let mut command = process::command(&found);
                command
                    .env("AGE_PASSPHRASE_FD", AGE_SECRET_AT.to_string())
                    .args(["--decrypt", "-j", "batchpass", "-o"])
                    .arg(out)
                    .arg(source);
                let done = process::run_with_secret(
                    &mut command,
                    secret.as_bytes(),
                    Some(AGE_SECRET_AT),
                    cancel,
                    DECRYPTING,
                )?;
                return ended(&done, program, out);
            }
            let mut command = process::command(&found);
            command.arg("--decrypt");
            for identity in &identities {
                command.arg("-i").arg(identity);
            }
            command.arg("-o").arg(out).arg(source);
            let done = process::run_to_exit(&mut command, None, cancel, DECRYPTING)?;
            ended(&done, program, out)
        }
        Format::OpenPgp => {
            let mut command = gpg();
            command
                .args(["--status-fd", "1", "--yes", "--output"])
                .arg(out)
                .arg("--decrypt")
                .arg(source);
            let done = process::run_to_exit(&mut command, None, cancel, DECRYPTING)?;
            let status = String::from_utf8_lossy(&done.stdout);
            if status.lines().any(|l| l.starts_with("[GNUPG:] NO_SECKEY"))
                && !status
                    .lines()
                    .any(|l| l.starts_with("[GNUPG:] DECRYPTION_OKAY"))
            {
                let _ = std::fs::remove_file(out);
                return Err(anyhow::Error::from(no_pgp_key()).into());
            }
            // An altered message decrypts in part: only one checked whole
            // is kept.
            if !status
                .lines()
                .any(|l| l.starts_with("[GNUPG:] DECRYPTION_OKAY"))
                || status.lines().any(|l| l.starts_with("[GNUPG:] BADMDC"))
            {
                let _ = std::fs::remove_file(out);
                return Err(anyhow::Error::from(failed(program, &done.stderr)).into());
            }
            ended(&done, program, out)
        }
    }
}

/// Which tool encrypts.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    /// age (`.age`).
    Age,
    /// GnuPG (`.gpg`).
    Gpg,
}

impl Tool {
    pub fn program(self) -> &'static str {
        match self {
            Tool::Age => "age",
            Tool::Gpg => "gpg",
        }
    }
    /// The extension of what it writes.
    pub fn extension(self) -> &'static str {
        match self {
            Tool::Age => "age",
            Tool::Gpg => "gpg",
        }
    }
}

/// Who opens what is encrypted.
#[derive(
    Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Lock {
    /// Whoever knows a passphrase, asked of the user when the plan runs.
    Passphrase,
    /// The user: their age identity (set in Settings), or their own
    /// OpenPGP key.
    Me,
    /// These recipients: age recipients (`age1…`, an SSH public key), or
    /// OpenPGP keys of the keyring here, by id, fingerprint or address.
    To(Vec<String>),
}

/// How a file is encrypted.
#[derive(Clone, Debug)]
pub struct Sealing {
    pub tool: Tool,
    pub lock: Lock,
    /// As text that can be pasted, both tools' ASCII armor.
    pub armored: bool,
}

/// Encrypt `source` into `out`, made new, as `sealing` says.
/// `passphrase` is asked only for [`Lock::Passphrase`].
///
/// # Errors
/// The tool missing, no key for the user, or the tool failing: said in
/// words the user reads.
pub fn encrypt(
    sealing: &Sealing,
    source: &Path,
    out: &Path,
    identity: Option<&Path>,
    passphrase: &dyn Fn() -> anyhow::Result<Phrase>,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let Sealing {
        tool,
        lock,
        armored,
    } = sealing;
    let program = tool.program();
    let found = process::required(program)?;
    let mut command = match tool {
        Tool::Age => process::command(&found),
        Tool::Gpg => gpg(),
    };
    if *armored {
        command.arg("--armor");
    }
    let done = match (tool, lock) {
        (Tool::Age, Lock::Passphrase) => {
            let secret = passphrase()?.reveal()?;
            command
                .env("AGE_PASSPHRASE_FD", AGE_SECRET_AT.to_string())
                .args(["--encrypt", "-j", "batchpass", "-o"])
                .arg(out)
                .arg(source);
            process::run_with_secret(
                &mut command,
                secret.as_bytes(),
                Some(AGE_SECRET_AT),
                cancel,
                DECRYPTING,
            )?
        }
        (Tool::Gpg, Lock::Passphrase) => {
            let secret = passphrase()?.reveal()?;
            command
                .args([
                    "--pinentry-mode",
                    "loopback",
                    "--passphrase-fd",
                    "0",
                    "--yes",
                ])
                .args(["--symmetric", "--output"])
                .arg(out)
                .arg(source);
            process::run_with_secret(&mut command, secret.as_bytes(), None, cancel, DECRYPTING)?
        }
        (Tool::Age, Lock::Me) => {
            let identity = identity
                .filter(|p| p.is_file())
                .ok_or_else(|| anyhow::Error::from(no_identity_set()))?;
            command
                .args(["--encrypt", "-i"])
                .arg(identity)
                .arg("-o")
                .arg(out)
                .arg(source);
            process::run_to_exit(&mut command, None, cancel, DECRYPTING)?
        }
        (Tool::Gpg, Lock::Me) => {
            command
                .args(["--yes", "--encrypt", "--default-recipient-self", "--output"])
                .arg(out)
                .arg(source);
            process::run_to_exit(&mut command, None, cancel, DECRYPTING)?
        }
        (Tool::Age, Lock::To(recipients)) => {
            anyhow::ensure!(!recipients.is_empty(), no_recipient());
            command.arg("--encrypt");
            for recipient in recipients {
                command.arg("-r").arg(recipient);
            }
            command.arg("-o").arg(out).arg(source);
            process::run_to_exit(&mut command, None, cancel, DECRYPTING)?
        }
        (Tool::Gpg, Lock::To(recipients)) => {
            anyhow::ensure!(!recipients.is_empty(), no_recipient());
            command.args(["--yes", "--encrypt"]);
            for recipient in recipients {
                command.arg("--recipient").arg(recipient);
            }
            command.arg("--output").arg(out).arg(source);
            process::run_to_exit(&mut command, None, cancel, DECRYPTING)?
        }
    };
    if done.status.success() && out.is_file() {
        return Ok(());
    }
    let _ = std::fs::remove_file(out);
    anyhow::bail!(words!(
        encryption_encrypt_failed = "{ $program } could not encrypt it: { $said }",
        program = program.to_owned(),
        said = done.stderr.lines().last().unwrap_or_default().to_owned(),
        note = "An error encrypting a file. program: age or gpg; said: what the program said, in its own words (often English)."
    ))
}

fn no_identity_set() -> Words {
    words!(
        encryption_no_identity_set =
            "No age key of yours is set: choose your identity file in Settings, Privacy",
        note = "An error encrypting a file for the user with age. Settings and Privacy name a dialog and its page."
    )
}

fn no_recipient() -> Words {
    words!(
        encryption_no_recipient = "name one recipient at least",
        note = "An error an agent or a script reads: it asked to encrypt for recipients and named none."
    )
}

fn ended(done: &process::Finished, program: &str, out: &Path) -> Result<(), Failed> {
    if done.status.success() && out.is_file() {
        return Ok(());
    }
    let _ = std::fs::remove_file(out);
    // age says why in English alone, and has no machine output: these
    // are its own errors' words (age 1.x), read for no message of
    // Skwir's.
    if done.stderr.contains("incorrect passphrase") || done.stderr.contains("no identity matched") {
        return Err(Failed::Refused);
    }
    Err(anyhow::Error::from(failed(program, &done.stderr)).into())
}

fn failed(program: &str, said: &str) -> Words {
    words!(
        encryption_tool_failed = "{ $program } could not decrypt it: { $said }",
        program = program.to_owned(),
        said = said.lines().last().unwrap_or_default().to_owned(),
        note = "An error decrypting a file. program: age or gpg; said: what the program said, in its own words (often English)."
    )
}

fn refused() -> Words {
    words!(
        encryption_refused = "No key here and no passphrase given opens this file",
        note = "An error decrypting a file: the keys on this computer, or the passphrase typed, are not those it was encrypted for."
    )
}

fn no_age_key() -> Words {
    words!(
        encryption_no_age_key =
            "No age key is set to open this file: choose your identity file in Settings, Privacy",
        note = "An error decrypting an age file encrypted for a key. Settings and Privacy name a dialog and its page."
    )
}

fn no_pgp_key() -> Words {
    words!(
        encryption_no_pgp_key = "None of your OpenPGP keys opens this file",
        note = "An error decrypting an OpenPGP file: it was encrypted for keys whose secret part is not on this computer."
    )
}

pub fn not_asked() -> Words {
    words!(
        encryption_not_asked = "No passphrase was given",
        note = "An error decrypting a file that opens with a passphrase: none was typed (the question was closed, or there is no window to ask in)."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installed;

    /// A folder under the tests' cache, never `/tmp`.
    fn fixture() -> tempfile::TempDir {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let base = PathBuf::from(home.expect("a home")).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    fn header_of(path: &Path) -> Header {
        crate::header::read(&std::fs::read(path).unwrap()).expect("an encrypted file")
    }

    /// age with a passphrase, given through descriptor 3 to its plugin both
    /// ways, never asked on a terminal; a wrong one asked again.
    #[cfg(unix)]
    #[test]
    fn age_takes_a_passphrase_through_a_pipe() {
        if !installed("age") || !installed("age-plugin-batchpass") {
            return;
        }
        let dir = fixture();
        let clear = dir.path().join("l'été notes.txt");
        std::fs::write(&clear, "un secret\n").unwrap();
        let sealed = dir.path().join("l'été notes.txt.age");
        let cancel = CancelToken::new();
        encrypt(
            &Sealing {
                tool: Tool::Age,
                lock: Lock::Passphrase,
                armored: false,
            },
            &clear,
            &sealed,
            None,
            &|| Ok("pass word".into()),
            &cancel,
        )
        .unwrap();
        let header = header_of(&sealed);
        assert_eq!(header.openers, [Opener::Passphrase]);
        let out = dir.path().join("out.txt");
        let asked = std::cell::Cell::new(0);
        decrypt_asking(
            &header,
            &sealed,
            &out,
            None,
            &|attempt| {
                asked.set(attempt);
                Ok(if attempt == 1 {
                    "wrong".into()
                } else {
                    "pass word".into()
                })
            },
            &cancel,
        )
        .unwrap();
        assert_eq!(asked.get(), 2, "asked again once refused");
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "un secret\n");
    }

    /// age for the user's identity, and back with it.
    #[test]
    fn age_encrypts_for_the_identity_set() {
        if !installed("age") || !installed("age-keygen") {
            return;
        }
        let dir = fixture();
        let identity = dir.path().join("key.txt");
        #[allow(clippy::disallowed_methods)] // A test making its own key.
        let made = std::process::Command::new("age-keygen")
            .arg("-o")
            .arg(&identity)
            .output()
            .unwrap();
        assert!(made.status.success());
        let clear = dir.path().join("a.txt");
        std::fs::write(&clear, "x").unwrap();
        let sealed = dir.path().join("a.txt.age");
        let cancel = CancelToken::new();
        let never = || -> anyhow::Result<Phrase> { panic!("no passphrase is asked") };
        encrypt(
            &Sealing {
                tool: Tool::Age,
                lock: Lock::Me,
                armored: true,
            },
            &clear,
            &sealed,
            Some(&identity),
            &never,
            &cancel,
        )
        .unwrap();
        let header = header_of(&sealed);
        assert!(matches!(header.openers.as_slice(), [Opener::AgeKey { .. }]));
        let out = dir.path().join("out");
        decrypt_asking(
            &header,
            &sealed,
            &out,
            Some(&identity),
            &|_| panic!("asked"),
            &cancel,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "x");
        // Without the identity, it says so rather than asking.
        let error = decrypt_asking(
            &header,
            &sealed,
            &dir.path().join("o2"),
            None,
            &|_| panic!("asked"),
            &cancel,
        )
        .unwrap_err();
        assert!(error.to_string().contains("age"), "{error:#}");
    }

    #[test]
    fn colons_name_each_key_by_its_owner() {
        let listing = "tru::1:1797804453:0:3:1:5\n\
            pub:u:255:22:FCC0B696E977C3ED:1797804453:::u:::scESC:::::ed25519:::0:\n\
            fpr:::::::::D6A58CC38199FC91213A8E53FCC0B696E977C3ED:\n\
            uid:u::::1797804453::HASH::Test Person \\x3ctest@example.invalid\\x3e::::::::::0:\n\
            sub:u:255:18:22C9F3DD7AAA28E6:1797804453::::::e:::::cv25519::\n";
        assert_eq!(
            colons_keys(listing),
            [
                (
                    "FCC0B696E977C3ED".to_owned(),
                    Some("Test Person <test@example.invalid>".to_owned())
                ),
                (
                    "22C9F3DD7AAA28E6".to_owned(),
                    Some("Test Person <test@example.invalid>".to_owned())
                ),
            ]
        );
    }

    #[test]
    fn a_name_inside_names_nothing_else() {
        assert_eq!(safe_name("../x/y"), ".._x_y");
        assert_eq!(safe_name(".."), "contents");
        assert_eq!(safe_name("l'été.txt"), "l'été.txt");
    }

    #[test]
    fn whether_a_key_is_here() {
        let age = |openers: Vec<Opener>| Header {
            format: Format::Age,
            armored: false,
            recipients: Some(openers.len()),
            openers,
        };
        let keys = Keys::default();
        assert_eq!(keys.here(&age(vec![Opener::Passphrase])), None);
        assert_eq!(
            keys.here(&age(vec![Opener::AgeKey {
                kind: "X25519".into()
            }])),
            Some(false)
        );
        let set = Keys {
            identity: true,
            ..Keys::default()
        };
        assert_eq!(
            set.here(&age(vec![Opener::AgeKey {
                kind: "X25519".into()
            }])),
            None
        );
        let ssh = Keys {
            ssh: HashMap::from([([1, 2, 3, 4], "id_ed25519".to_owned())]),
            ..Keys::default()
        };
        let named = age(vec![Opener::SshKey {
            kind: "ssh-ed25519".into(),
            tag: [1, 2, 3, 4],
        }]);
        assert_eq!(ssh.here(&named), Some(true));
    }
}
