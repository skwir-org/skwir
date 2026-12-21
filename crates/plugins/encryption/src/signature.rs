//! A file's detached signature beside it, said in Properties (ADR-172,
//! 11): checked by GnuPG with the keys here, never one fetched. A key
//! missing is said missing, never a bad signature.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::op::EntryArg;
use skwir_core::registry::{Property, PropertyAction};
use skwir_core::words::Words;
use skwir_core::{App, CancelToken, words};
use skwir_platform::process;

use crate::tools;

/// Properties' group of a signature's row.
pub const GROUP: &str = "encryption.signature";
/// A file larger than this is checked when asked, not as Properties shows
/// it: GnuPG reads it whole.
const CHECKED_UNASKED: u64 = 256 * 1024 * 1024;
/// What checking may take: a large file is read whole.
const CHECKING: Duration = Duration::from_secs(600);
/// Verdicts kept, the oldest let go of past it.
const KEPT: usize = 64;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EntryArgs {
    /// The file, by absolute path.
    pub entries: Vec<EntryArg>,
}

/// What a check found, as GnuPG's status lines say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Good, by a key whose owner the user certified, or their own.
    Good { user: String },
    /// Good, by a key the user has not certified: anyone may have made it.
    GoodUncertified { user: String },
    /// Good, by a key expired or revoked since.
    GoodOldKey { user: String },
    /// Not this file's, or the file changed since.
    Bad { user: String },
    /// Made by a key not here: it cannot be checked.
    MissingKey { id: String },
    /// No signature GnuPG reads.
    None,
}

/// A file's version: a verdict is kept for it alone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Version {
    file: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    signature: PathBuf,
    signed: Option<SystemTime>,
}

#[derive(Default)]
pub struct Signatures {
    pub revision: Arc<AtomicU64>,
    done: Mutex<HashMap<Version, Verdict>>,
    checking: Mutex<Vec<Version>>,
}

impl Signatures {
    /// `encryption.signature`: the row Properties shows for a file with a
    /// signature beside it, or for the signature itself. Stats and checks:
    /// Properties asks on a worker.
    pub fn properties(self: &Arc<Self>, args: EntryArgs) -> Outcome {
        let Some(file) = one(args.entries) else {
            return Property::answer(&[]);
        };
        let Some(version) = version(&file) else {
            return Property::answer(&[]);
        };
        if skwir_core::os_path::find_program("gpg").is_none() {
            return Property::answer(&[row(process::not_installed_said("gpg"), Vec::new())]);
        }
        if let Some(verdict) = self.done.lock().get(&version).cloned() {
            return answer(&verdict);
        }
        let unasked = version.size <= CHECKED_UNASKED
            && skwir_core::fs::reach::holding(&version.file).is_none();
        if !unasked {
            let checking = self.checking.lock().contains(&version);
            let (said, actions) = if checking {
                (
                    words!(
                        encryption_signature_checking = "Checking…",
                        note = "A file's signature in Properties while GnuPG checks it."
                    ),
                    Vec::new(),
                )
            } else {
                (
                    words!(
                        encryption_signature_unchecked = "Signed, not checked yet",
                        note = "A large file's signature in Properties, before it is checked (it is read whole)."
                    ),
                    vec![PropertyAction {
                        words: words!(
                            encryption_signature_check = "Check",
                            note = "A link after a file's signature in Properties: checks it."
                        ),
                        command: Invocation::with_args(
                            "encryption.verify",
                            &serde_json::json!({ "entries": [file] }),
                        ),
                    }],
                )
            };
            return Property::answer(&[row(said, actions)]);
        }
        let verdict = check(&version, &CancelToken::new());
        self.keep(version, verdict.clone());
        answer(&verdict)
    }

    /// `encryption.verify`: check a file's signature. From the window, on
    /// a worker, Properties saying it when done; anywhere else, checked
    /// here and answered.
    pub fn verify(self: &Arc<Self>, args: EntryArgs, app: &App) -> anyhow::Result<Outcome> {
        let file = one(args.entries).ok_or_else(|| anyhow::Error::from(name_one()))?;
        if !skwir_core::scheduler::on_window_thread() {
            let version = version(&file).ok_or_else(|| anyhow::Error::from(no_signature()))?;
            let verdict = check(&version, app.lifetime());
            self.keep(version, verdict.clone());
            self.revision.fetch_add(1, Ordering::Release);
            return Ok(Outcome::Value(
                serde_json::json!({ "verdict": said(&verdict).say_plain() }),
            ));
        }
        let this = Arc::clone(self);
        let wake = app.waker_handle();
        let cancel = app.lifetime().child();
        app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::path(&file),
            skwir_core::scheduler::Priority::Normal,
            "signature",
            cancel.clone(),
            move || {
                let Some(version) = version(&file) else {
                    return;
                };
                this.checking.lock().push(version.clone());
                this.revision.fetch_add(1, Ordering::Release);
                wake();
                let verdict = check(&version, &cancel);
                this.checking.lock().retain(|v| *v != version);
                if !cancel.is_cancelled() {
                    this.keep(version, verdict);
                }
                this.revision.fetch_add(1, Ordering::Release);
                wake();
            },
        );
        Ok(Outcome::Done)
    }

    fn keep(&self, version: Version, verdict: Verdict) {
        let mut done = self.done.lock();
        if done.len() >= KEPT {
            done.clear();
        }
        done.insert(version, verdict);
    }

    pub fn forget(&self) {
        self.done.lock().clear();
        self.checking.lock().clear();
        self.revision.fetch_add(1, Ordering::Release);
    }
}

fn one(mut entries: Vec<EntryArg>) -> Option<PathBuf> {
    if entries.len() != 1 {
        return None;
    }
    let path = match entries.remove(0) {
        EntryArg::Path(path) | EntryArg::Named { path, .. } => path.into_inner(),
    };
    path.is_absolute().then_some(path)
}

/// The signature beside `path` (`path.sig`, `path.asc`), or, for a
/// signature, the file it signs; with both versions. Stats: on a worker.
fn version(path: &Path) -> Option<Version> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let (file, signature) = if let Some(signed) = crate::without_suffix(&name, &[".sig", ".asc"]) {
        (path.with_file_name(signed), path.to_path_buf())
    } else {
        let beside = [".sig", ".asc"].into_iter().map(|suffix| {
            let mut with = path.as_os_str().to_owned();
            with.push(suffix);
            PathBuf::from(with)
        });
        let signature = beside.into_iter().find(|p| p.is_file())?;
        (path.to_path_buf(), signature)
    };
    let meta = std::fs::metadata(&file)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let signed = std::fs::metadata(&signature)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    // An armored file that signs nothing beside it (a key, a message) is
    // not a detached signature.
    Some(Version {
        file,
        size: meta.len(),
        modified: meta.modified().ok(),
        signature,
        signed: signed.modified().ok(),
    })
}

/// Check `version` with GnuPG, reading its status lines alone.
fn check(version: &Version, cancel: &CancelToken) -> Verdict {
    let mut command = tools::gpg();
    command
        .args(["--status-fd", "1", "--verify"])
        .arg(&version.signature)
        .arg(&version.file);
    match process::run_to_exit(&mut command, None, cancel, CHECKING) {
        Ok(done) => read_status(&String::from_utf8_lossy(&done.stdout)),
        Err(_) => Verdict::None,
    }
}

/// The verdict GnuPG's status lines say (`doc/DETAILS` of GnuPG). Of
/// several signatures in one file, a bad one is said whatever the others
/// are; else the best, each judged by its own trust alone.
pub fn read_status(status: &str) -> Verdict {
    let mut verdicts: Vec<Verdict> = Vec::new();
    for line in status.lines() {
        let Some(line) = line.strip_prefix("[GNUPG:] ") else {
            continue;
        };
        let (keyword, rest) = line.split_once(' ').unwrap_or((line, ""));
        // `<keyid> <user id>`, the user id percent-escaped.
        let user = || {
            rest.split_once(' ')
                .map(|(_, u)| unescape(u))
                .unwrap_or_default()
        };
        let id = || rest.split(' ').next().unwrap_or_default().to_owned();
        match keyword {
            // What follows is of this one, never of the one before.
            "NEWSIG" | "EXPSIG" => verdicts.push(Verdict::None),
            "GOODSIG" => verdicts.push(Verdict::GoodUncertified { user: user() }),
            "EXPKEYSIG" | "REVKEYSIG" => verdicts.push(Verdict::GoodOldKey { user: user() }),
            "BADSIG" => verdicts.push(Verdict::Bad { user: user() }),
            "ERRSIG" | "NO_PUBKEY" => verdicts.push(Verdict::MissingKey { id: id() }),
            "TRUST_FULLY" | "TRUST_ULTIMATE" => {
                if let Some(last) = verdicts.last_mut()
                    && let Verdict::GoodUncertified { user } = last
                {
                    *last = Verdict::Good {
                        user: std::mem::take(user),
                    };
                }
            }
            _ => {}
        }
    }
    verdicts
        .into_iter()
        .min_by_key(|verdict| match verdict {
            Verdict::Bad { .. } => 0,
            Verdict::Good { .. } => 1,
            Verdict::GoodUncertified { .. } => 2,
            Verdict::GoodOldKey { .. } => 3,
            Verdict::MissingKey { .. } => 4,
            Verdict::None => 5,
        })
        .unwrap_or(Verdict::None)
}

fn unescape(text: &str) -> String {
    let mut bytes = Vec::new();
    let raw = text.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%'
            && let Some(hex) = text.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            bytes.push(byte);
            i += 3;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn said(verdict: &Verdict) -> Words {
    match verdict {
        Verdict::Good { user } => words!(
            encryption_signature_good = "Good signature from { $user }",
            user = user.clone(),
            note = "A file's signature in Properties: checked, made by the key of the person named (name and address), whom the user trusts."
        ),
        Verdict::GoodUncertified { user } => words!(
            encryption_signature_uncertified =
                "Good signature from { $user }, a key you have not certified",
            user = user.clone(),
            note = "A file's signature in Properties: checked, made by a key that names the person, which the user never confirmed is theirs."
        ),
        Verdict::GoodOldKey { user } => words!(
            encryption_signature_old_key =
                "Good signature from { $user }, whose key has expired or been revoked",
            user = user.clone(),
            note = "A file's signature in Properties: checked, made by a key no longer valid."
        ),
        Verdict::Bad { user } => words!(
            encryption_signature_bad = "Bad signature from { $user }: the file changed since it was signed, or the signature is another file's",
            user = user.clone(),
            note = "A file's signature in Properties: it does not match the file."
        ),
        Verdict::MissingKey { id } => words!(
            encryption_signature_missing_key =
                "Signed by key { $id }, which is not here: it cannot be checked",
            id = id.clone(),
            note = "A file's signature in Properties: made by an OpenPGP key not in the user's keyring. Not a bad signature."
        ),
        Verdict::None => words!(
            encryption_signature_unreadable = "No signature GnuPG can read",
            note = "A file's signature in Properties: the file beside it holds no signature GnuPG reads."
        ),
    }
}

fn answer(verdict: &Verdict) -> Outcome {
    Property::answer(&[row(said(verdict), Vec::new())])
}

fn row(value: Words, actions: Vec<PropertyAction>) -> Property {
    Property {
        heading: Some(words!(
            encryption_signature_heading = "Signature",
            note = "The heading of a file's signature in Properties."
        )),
        actions,
        ..Property::new(
            GROUP,
            words!(
                encryption_signature_label = "OpenPGP",
                note = "The label of a file's signature row in Properties: the kind of signature."
            ),
            value,
        )
    }
}

fn name_one() -> Words {
    words!(
        encryption_name_one_file = "name one file",
        note = "An error an agent reads: the command was given several files, or none."
    )
}

fn no_signature() -> Words {
    words!(
        encryption_no_signature = "no signature is beside this file",
        note = "An error an agent reads: no .sig or .asc file signs the file named."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools;

    #[test]
    fn status_lines_say_the_verdict() {
        let good = "[GNUPG:] NEWSIG\n[GNUPG:] GOODSIG FCC0B696E977C3ED Test Person <test@example.invalid>\n[GNUPG:] VALIDSIG D6A5 2026-12-20 x\n[GNUPG:] TRUST_ULTIMATE 0 pgp\n";
        assert_eq!(
            read_status(good),
            Verdict::Good {
                user: "Test Person <test@example.invalid>".into()
            }
        );
        let stranger = "[GNUPG:] GOODSIG FCC0B696E977C3ED Ann%C3%A9e <a@example.invalid>\n[GNUPG:] TRUST_UNDEFINED 0 pgp\n";
        assert_eq!(
            read_status(stranger),
            Verdict::GoodUncertified {
                user: "Année <a@example.invalid>".into()
            }
        );
        let bad = "[GNUPG:] BADSIG FCC0B696E977C3ED Test Person <test@example.invalid>\n";
        assert!(matches!(read_status(bad), Verdict::Bad { .. }));
        let missing = "[GNUPG:] ERRSIG FCC0B696E977C3ED 22 10 00 1797804453 9 -\n[GNUPG:] NO_PUBKEY FCC0B696E977C3ED\n";
        assert_eq!(
            read_status(missing),
            Verdict::MissingKey {
                id: "FCC0B696E977C3ED".into()
            }
        );
        assert_eq!(read_status("[GNUPG:] NODATA 1\n"), Verdict::None);
        // Several in one file: a bad one is said whatever comes after, and
        // no signer has another's trust.
        assert!(matches!(
            read_status(&format!("{bad}{good}")),
            Verdict::Bad { .. }
        ));
        assert!(matches!(
            read_status(&format!("{good}{bad}")),
            Verdict::Bad { .. }
        ));
        let trusted_expired =
            "[GNUPG:] NEWSIG\n[GNUPG:] EXPSIG A B\n[GNUPG:] TRUST_ULTIMATE 0 pgp\n";
        assert_eq!(
            read_status(&format!("{stranger}{trusted_expired}")),
            Verdict::GoodUncertified {
                user: "Année <a@example.invalid>".into()
            }
        );
        assert!(matches!(
            read_status(&format!("{good}{missing}")),
            Verdict::Good { .. }
        ));
    }

    /// GnuPG in a home of its own, a key without a passphrase made there:
    /// a file encrypted for it and decrypted, a signature checked good, then
    /// bad once the file changed, then missing in a home without the key.
    #[test]
    fn gnupg_decrypts_and_checks_with_its_own_keys() {
        if skwir_core::os_path::find_program("gpg").is_none() {
            eprintln!("skipped: gpg is not installed");
            return;
        }
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let base = PathBuf::from(home.expect("a home")).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let gnupg = dir.path().join("g");
        let empty = dir.path().join("e");
        for home in [&gnupg, &empty] {
            std::fs::create_dir(home).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
        }
        let set_home = |home: &Path| {
            // nextest runs each test in a process of its own.
            // SAFETY: no other thread of this test process reads the
            // environment.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("GNUPGHOME", home);
            }
        };
        set_home(&gnupg);
        let gpg_ = |args: &[&str]| {
            let mut command = tools::gpg();
            command
                .args(["--pinentry-mode", "loopback", "--passphrase", ""])
                .args(args);
            process::run_to_exit(&mut command, None, &CancelToken::new(), CHECKING).unwrap()
        };
        let made = gpg_(&[
            "--quick-gen-key",
            "Test Person <test@example.invalid>",
            "default",
            "default",
            "never",
        ]);
        assert!(made.status.success(), "{}", made.stderr);
        let file = dir.path().join("l'été.iso");
        std::fs::write(&file, b"contents").unwrap();
        // Encrypted for the key, and decrypted by the plugin's way.
        let sealed = dir.path().join("l'été.iso.gpg");
        let encrypted = gpg_(&[
            "--encrypt",
            "--recipient",
            "test@example.invalid",
            "--output",
            sealed.to_str().unwrap(),
            file.to_str().unwrap(),
        ]);
        assert!(encrypted.status.success(), "{}", encrypted.stderr);
        let header = crate::header::read(&std::fs::read(&sealed).unwrap()).unwrap();
        let out = dir.path().join("out");
        tools::decrypt_asking(
            &header,
            &sealed,
            &out,
            None,
            &|_| panic!("asked"),
            &CancelToken::new(),
        )
        .unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"contents");
        // Signed beside it: good, made by a key of the user's own.
        let sig = dir.path().join("l'été.iso.sig");
        let signed = gpg_(&[
            "--detach-sign",
            "--output",
            sig.to_str().unwrap(),
            file.to_str().unwrap(),
        ]);
        assert!(signed.status.success(), "{}", signed.stderr);
        let signed = version(&file).unwrap();
        assert_eq!(
            check(&signed, &CancelToken::new()),
            Verdict::Good {
                user: "Test Person <test@example.invalid>".into()
            }
        );
        // Changed since: bad.
        std::fs::write(&file, b"contents changed").unwrap();
        let changed = version(&file).unwrap();
        assert!(matches!(
            check(&changed, &CancelToken::new()),
            Verdict::Bad { .. }
        ));
        // Without the key: missing, never bad.
        set_home(&empty);
        assert!(matches!(
            check(&changed, &CancelToken::new()),
            Verdict::MissingKey { .. }
        ));
        for home in [&gnupg, &empty] {
            set_home(home);
            #[allow(clippy::disallowed_methods)] // A test stopping its own agent.
            let _ = std::process::Command::new("gpgconf")
                .args(["--kill", "gpg-agent"])
                .status();
        }
    }

    #[test]
    fn a_signature_is_found_from_either_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("l'été 1.iso");
        std::fs::write(&file, b"x").unwrap();
        assert!(version(&file).is_none(), "nothing signs it yet");
        let sig = tmp.path().join("l'été 1.iso.sig");
        std::fs::write(&sig, b"y").unwrap();
        let from_file = version(&file).unwrap();
        assert_eq!(from_file.signature, sig);
        let from_sig = version(&sig).unwrap();
        assert_eq!(from_sig.file, file);
        assert_eq!(from_sig, from_file);
    }
}
