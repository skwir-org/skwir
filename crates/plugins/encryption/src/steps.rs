//! Encrypt and Decrypt Here (ADR-172, 8): steps of a plan like a copy's,
//! made in a staging folder beside where they land and put in place whole
//! (`StepContext::stage`), a name taken asked about as a copy's is, undone
//! to the trash (where the volume keeps none, removed while it is as
//! made). The file encrypted stays: removing it is the user's own step.
//! A passphrase is asked when the plan runs, twice to encrypt.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use skwir_core::op::{
    self, Cancelled, Change, CouldntExt as _, EntryRef, Made, Operation, ResolveError, StepContext,
    StepStatus, Tenses, Unanswered,
};
use skwir_core::os_path::PathArg;
use skwir_core::secrets::Phrase;
use skwir_core::words;
use skwir_core::words::{Folder, Name, Words};

use crate::header;
use crate::originals::Shared;
use crate::tools::{self, Lock, Tool};

/// Encrypt the file at `entry` into `dest_dir` with `tool` for `lock`, as
/// `name` there (not said: its own name with the tool's extension).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Encrypt {
    pub entry: EntryRef,
    #[serde(with = "skwir_core::os_path")]
    #[schemars(with = "PathArg")]
    pub dest_dir: PathBuf,
    pub tool: Tool,
    pub lock: Lock,
    /// The age identity file set when the plan was made (`Lock::Me`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub identity: Option<PathBuf>,
    #[serde(
        default,
        with = "skwir_core::os_path::opt",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PathArg>")]
    pub name: Option<OsString>,
    /// What its plan offers once done, asked in the window.
    #[serde(skip)]
    pub originals: Shared,
}

/// Decrypt the file at `entry` into `dest_dir`, as `name` there (not
/// said: its own name less the encryption's extension).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Decrypt {
    pub entry: EntryRef,
    #[serde(with = "skwir_core::os_path")]
    #[schemars(with = "PathArg")]
    pub dest_dir: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub identity: Option<PathBuf>,
    #[serde(
        default,
        with = "skwir_core::os_path::opt",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PathArg>")]
    pub name: Option<OsString>,
}

impl Encrypt {
    fn named(&self) -> OsString {
        self.name.clone().unwrap_or_else(|| {
            let mut name = self.entry.path.file_name().unwrap_or_default().to_owned();
            name.push(".");
            name.push(self.tool.extension());
            name
        })
    }
}

impl Decrypt {
    fn named(&self) -> OsString {
        self.name
            .clone()
            .unwrap_or_else(|| tools::safe_name(&crate::inner_name(&self.entry.path)).into())
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn conflict(reason: impl Into<Words>) -> StepStatus {
    StepStatus::Conflict {
        reason: reason.into(),
    }
}

/// The check both steps share: the folder there, the file read, the name
/// free.
fn check_making(
    entry: &EntryRef,
    dest_dir: &Path,
    name: &OsString,
    ctx: &StepContext,
) -> StepStatus {
    if !ctx.is_folder(dest_dir) {
        return conflict(words!(
            encryption_not_a_folder = "{ $path } is not a folder",
            path = Folder(dest_dir.display().to_string()),
            note =
                "Why a file is not encrypted or decrypted there: what was named is not a folder."
        ));
    }
    let src = match entry.resolve() {
        Ok(src) => src,
        Err(e) => return conflict(e.words()),
    };
    if !std::fs::metadata(&src).is_ok_and(|meta| meta.is_file()) {
        return conflict(words!(
            encryption_not_a_file = "{ $name } is not a file",
            name = Name::of(&src),
            note = "Why something is not encrypted or decrypted: only a file is (a folder is not yet)."
        ));
    }
    if let Err(invalid) = op::valid_file_name(name) {
        return conflict(Words::of_error(invalid));
    }
    let target = dest_dir.join(name);
    if ctx.exists(&target) {
        return conflict(words!(
            encryption_already_there = "{ $name } is already there",
            name = Name::of(&target),
            note = "Why a file is not encrypted or decrypted: a file of the name it would take is there."
        ));
    }
    StepStatus::Pending { reversible: true }
}

/// Make `target` through `make`, which writes the file it is given, in a
/// staging folder beside it; then put it in place, its undo returned.
fn make_placed(
    dest_dir: &Path,
    target: &Path,
    ctx: &StepContext,
    again: Again,
    write: impl FnOnce(&Path) -> anyhow::Result<()>,
) -> anyhow::Result<Option<Box<dyn Operation>>> {
    let staging = ctx.stage(dest_dir)?;
    let made = staging.path().join("made");
    let result = write(&made)
        .and_then(|()| Ok(ctx.check_cancelled()?))
        .and_then(|()| {
            staging
                .place_within(&made, target)
                .couldnt(|| {
                    op::Couldnt::new(
                        target,
                        words!(
                            encryption_not_placed = "{ $name } could not be placed in { $folder }",
                            name = Name::of(target),
                            folder = Name::of(dest_dir),
                            note = "What was encrypted or decrypted could not be put in place; why follows."
                        ),
                    )
                })
        });
    if let Err(e) = staging.remove() {
        tracing::warn!("a staging folder stays: {e}");
    }
    result?;
    let made = EntryRef::from_path(target).with_context(|| {
        words!(
            encryption_went_missing = "{ $name } went missing",
            name = Name::of(target),
            note = "An error: the file just made was gone at once."
        )
    })?;
    if ctx.keeps_no_trash(target) {
        return Ok(Some(Box::new(Unmake::of(made, again))));
    }
    // Undone to the trash, as a copy is: it may have been changed since.
    Ok(Some(Box::new(op::Trash { entry: made })))
}

/// The passphrase a file is encrypted with, asked twice to be sure of it.
fn new_passphrase(ctx: &StepContext, file: &str) -> anyhow::Result<Phrase> {
    let ask = |title: &Words, accept: &Words| ctx.ask_secret(title, accept).map_err(unanswered);
    let next = words!(
        encryption_passphrase_next = "Next",
        note = "The button that gives a file's new passphrase, before it is asked again."
    );
    let mut title = words!(
        encryption_passphrase_new = "A passphrase for { $name }",
        name = Name(file.to_owned()),
        note = "The title of the question asking the passphrase a file is encrypted with."
    );
    loop {
        let first = ask(&title, &next)?;
        if first.is_empty() {
            title = words!(
                encryption_passphrase_new_empty = "A passphrase for { $name }: it cannot be empty",
                name = Name(file.to_owned()),
                note = "The question asked again, nothing having been typed."
            );
            continue;
        }
        let again = words!(
            encryption_passphrase_again = "The same passphrase again, to be sure of it",
            note = "The title of the question asking a file's new passphrase a second time."
        );
        let accept = words!(
            encryption_encrypt_button = "Encrypt",
            note =
                "The button that gives a file's new passphrase the second time, and encrypts it."
        );
        if ask(&again, &accept)?.reveal()? == first.reveal()? {
            return Ok(first);
        }
        title = words!(
            encryption_passphrase_differed =
                "The two passphrases differed: a passphrase for { $name }",
            name = Name(file.to_owned()),
            note = "The question asked again, the passphrase typed the second time not being the first."
        );
    }
}

fn unanswered(why: Unanswered) -> anyhow::Error {
    match why {
        Unanswered::Declined => Cancelled.into(),
        Unanswered::NoOne => words!(
            encryption_passphrase_unasked = "A passphrase is asked in Skwir's window",
            note = "Why a file was not encrypted or decrypted where no window can ask its passphrase (a script's, an agent's). Skwir is the program's name."
        )
        .into(),
    }
}

fn make_words(verb: Words, waiting: Words, cancelled: Words) -> op::MakeWords {
    op::MakeWords {
        verb,
        waiting,
        cancelled,
    }
}

impl op::Kind for Encrypt {
    const KIND: &'static str = "encrypt";
}

impl op::Effect for Encrypt {
    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        self.entry
            .resolve()
            .ok()
            .and_then(|src| std::fs::metadata(src).ok())
            .map_or(0, |meta| meta.len())
    }

    fn footprint(&self, _: &op::footprint::Volumes) -> Option<op::footprint::Footprint> {
        Some(
            op::footprint::Footprint::default()
                .read(&self.entry.path)
                .made(&self.dest_dir.join(self.named())),
        )
    }

    fn describe(&self) -> Change {
        let (file, name) = (display_name(&self.entry.path), self.named());
        let into = name.to_string_lossy().into_owned();
        Change::Create {
            path: self.dest_dir.join(&name),
            directory: false,
            words: Some(Tenses {
                will: words!(
                    encryption_encrypt_step = "encrypt { $file } as { $into }",
                    file = Name(file.clone()),
                    into = Name(into.clone()),
                    note = "A step of a plan, in its review: the file, and the encrypted file made beside it. Begins in lower case."
                ),
                did: words!(
                    encryption_encrypted_step = "encrypted { $file } as { $into }",
                    file = Name(file),
                    into = Name(into),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        if let Some(missing) = tools::missing_tool(self.tool) {
            return conflict(missing);
        }
        if self.tool == Tool::Age
            && self.lock == Lock::Passphrase
            && let Some(missing) = tools::missing_batchpass()
        {
            return conflict(missing);
        }
        check_making(&self.entry, &self.dest_dir, &self.named(), ctx)
    }

    fn makes(&self, _: &StepContext) -> Option<Made> {
        Some(Made {
            target: self.dest_dir.join(self.named()),
            from: self.entry.path.clone(),
            inputs: vec![self.entry.path.clone()],
            folder: false,
            size: None,
            words: make_words(
                words!(
                    encryption_encrypt_verb = "Encrypt",
                    note = "The button of the question asking what becomes of the names encrypting finds taken."
                ),
                words!(
                    encryption_nothing_encrypted = "Nothing is encrypted until you choose.",
                    note = "Under the title of the question asking what becomes of the names encrypting finds taken."
                ),
                words!(
                    encryption_cancelled_encrypt = "Cancelled: nothing was encrypted",
                    note = "Encrypting found names taken, asked what becomes of them, and the user cancelled it."
                ),
            ),
        })
    }

    fn made_as(&self, name: OsString) -> Option<Box<dyn Operation>> {
        Some(Box::new(Encrypt {
            name: Some(name),
            ..self.clone()
        }))
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let src = self.entry.resolve()?;
        let target = self.dest_dir.join(self.named());
        let meta = std::fs::metadata(&src)?;
        let size = meta.len();
        ctx.add_total(size);
        let file = display_name(&src);
        let again = Again::Encrypt(Encrypt {
            name: target.file_name().map(ToOwned::to_owned),
            ..self.clone()
        });
        let undo = make_placed(&self.dest_dir, &target, ctx, again, |out| {
            tools::encrypt(
                &tools::Sealing {
                    tool: self.tool,
                    lock: self.lock.clone(),
                    armored: false,
                },
                &src,
                out,
                self.identity.as_deref(),
                &|| new_passphrase(ctx, &file),
                ctx.cancel_token(),
            )
        })?;
        self.originals.encrypted(&src, &meta, &target, ctx);
        ctx.advance(size);
        Ok(undo)
    }
}

impl op::Kind for Decrypt {
    const KIND: &'static str = "decrypt";
}

impl op::Effect for Decrypt {
    fn work(&self, _: &StepContext, _: Option<u64>) -> u64 {
        self.entry
            .resolve()
            .ok()
            .and_then(|src| std::fs::metadata(src).ok())
            .map_or(0, |meta| meta.len())
    }

    fn footprint(&self, _: &op::footprint::Volumes) -> Option<op::footprint::Footprint> {
        Some(
            op::footprint::Footprint::default()
                .read(&self.entry.path)
                .made(&self.dest_dir.join(self.named())),
        )
    }

    fn describe(&self) -> Change {
        let (file, name) = (display_name(&self.entry.path), self.named());
        let into = name.to_string_lossy().into_owned();
        Change::Create {
            path: self.dest_dir.join(&name),
            directory: false,
            words: Some(Tenses {
                will: words!(
                    encryption_decrypt_step = "decrypt { $file } as { $into }, readable by anyone who reads this folder; Undo puts it in the Trash, which keeps it readable",
                    file = Name(file.clone()),
                    into = Name(into.clone()),
                    note = "A step of a plan, in its review: the encrypted file, and the file made of its contents, in clear. Begins in lower case."
                ),
                did: words!(
                    encryption_decrypted_step = "decrypted { $file } as { $into }",
                    file = Name(file),
                    into = Name(into),
                    note = "What a step did, said once its plan ran. Begins in lower case."
                ),
                already: None,
            }),
        }
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        check_making(&self.entry, &self.dest_dir, &self.named(), ctx)
    }

    fn makes(&self, _: &StepContext) -> Option<Made> {
        Some(Made {
            target: self.dest_dir.join(self.named()),
            from: self.entry.path.clone(),
            inputs: vec![self.entry.path.clone()],
            folder: false,
            size: None,
            words: make_words(
                words!(
                    encryption_decrypt_verb = "Decrypt",
                    note = "The button of the question asking what becomes of the names decrypting finds taken."
                ),
                words!(
                    encryption_nothing_decrypted = "Nothing is decrypted until you choose.",
                    note = "Under the title of the question asking what becomes of the names decrypting finds taken."
                ),
                words!(
                    encryption_cancelled_decrypt = "Cancelled: nothing was decrypted",
                    note = "Decrypting found names taken, asked what becomes of them, and the user cancelled it."
                ),
            ),
        })
    }

    fn made_as(&self, name: OsString) -> Option<Box<dyn Operation>> {
        Some(Box::new(Decrypt {
            name: Some(name),
            ..self.clone()
        }))
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let src = self.entry.resolve()?;
        let target = self.dest_dir.join(self.named());
        let size = std::fs::metadata(&src)?.len();
        ctx.add_total(size);
        let head = {
            use std::io::Read as _;
            let mut head = Vec::new();
            skwir_platform::file::open_regular(&src)?
                .take(header::HEAD as u64)
                .read_to_end(&mut head)?;
            head
        };
        let header =
            header::read(&head).ok_or_else(|| anyhow::Error::from(crate::not_encrypted()))?;
        let file = display_name(&src);
        let again = Again::Decrypt(Decrypt {
            name: target.file_name().map(ToOwned::to_owned),
            ..self.clone()
        });
        let undo = make_placed(&self.dest_dir, &target, ctx, again, |out| {
            tools::decrypt_asking(
                &header,
                &src,
                out,
                self.identity.as_deref(),
                &|attempt| {
                    let title = if attempt == 1 {
                        words!(
                            encryption_passphrase_of = "Passphrase of { $name }",
                            name = Name(file.clone()),
                            note = "The title of the question asking the passphrase that decrypts a file."
                        )
                    } else {
                        crate::wrong_passphrase()
                    };
                    let accept = words!(
                        encryption_decrypt_button = "Decrypt",
                        note = "The button that gives a file's passphrase and decrypts it."
                    );
                    ctx.ask_secret(&title, &accept).map_err(unanswered)
                },
                ctx.cancel_token(),
            )
        })?;
        ctx.advance(size);
        Ok(undo)
    }
}

/// The step that made what [`Unmake`] takes back, which Redo runs again.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Again {
    Encrypt(Encrypt),
    Decrypt(Decrypt),
}

/// The undo of a file encrypted or decrypted where its volume keeps no
/// trash: removed for good only while it is as it was made
/// (`op::made_stays`); changed since, it stays, and Undo says so.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Unmake {
    pub entry: EntryRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_as: Option<String>,
    pub again: Again,
}

impl Unmake {
    fn of(made: EntryRef, again: Again) -> Self {
        Unmake {
            made_as: op::made_state(&made.path),
            entry: made,
            again,
        }
    }

    fn again(&self) -> Box<dyn Operation> {
        match &self.again {
            Again::Encrypt(step) => Box::new(step.clone()),
            Again::Decrypt(step) => Box::new(step.clone()),
        }
    }
}

impl op::Kind for Unmake {
    const KIND: &'static str = "encryption_unmake";
}

impl op::Effect for Unmake {
    fn footprint(&self, _: &op::footprint::Volumes) -> Option<op::footprint::Footprint> {
        Some(op::footprint::Footprint::default().made(&self.entry.path))
    }

    fn describe(&self) -> Change {
        Change::Remove {
            path: self.entry.path.clone(),
        }
    }

    fn check(&self, ctx: &StepContext) -> StepStatus {
        match self.entry.resolve() {
            Ok(path) => {
                match op::made_stays(&path, &self.entry.path, self.made_as.as_deref(), &[], ctx) {
                    Some(reason) => StepStatus::Conflict { reason },
                    None => StepStatus::Pending { reversible: true },
                }
            }
            Err(ResolveError::Gone(_)) => StepStatus::AlreadyDone,
            Err(e) => StepStatus::Conflict { reason: e.words() },
        }
    }

    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let path = self.entry.resolve()?;
        if let Some(why) =
            op::made_stays(&path, &self.entry.path, self.made_as.as_deref(), &[], ctx)
        {
            return Err(why.into());
        }
        op::remove_made(&path, &self.entry.path, &[], ctx)?;
        Ok(Some(self.again()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::json;
    use skwir_core::App;
    use skwir_core::app::{AppConfig, SecretQuestion};
    use skwir_core::command::{Invocation, Outcome};
    use skwir_core::op::{ExecEvent, Plan};

    use super::*;
    use crate::installed;

    /// A scratch folder on the home disk, where the trash works, and an
    /// app of its own with this plugin; `None` without age.
    pub(crate) fn fixture() -> Option<(tempfile::TempDir, Arc<App>, PathBuf)> {
        if !installed("age") || !installed("age-keygen") {
            return None;
        }
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let base = PathBuf::from(home.expect("a home")).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let identity = dir.path().join("key.txt");
        #[allow(clippy::disallowed_methods)] // A test making its own key.
        let made = std::process::Command::new("age-keygen")
            .arg("-o")
            .arg(&identity)
            .output()
            .unwrap();
        assert!(made.status.success());
        let app = App::new(AppConfig::ephemeral(dir.path().join("state"))).unwrap();
        app.plugins
            .add(Arc::new(crate::EncryptionPlugin::default()), &app);
        app.settings.set(
            crate::AGE_IDENTITY,
            identity.to_str().expect("a plain name").into(),
        );
        let work = dir.path().join("l'été");
        std::fs::create_dir(&work).unwrap();
        Some((dir, app, work))
    }

    pub(crate) fn plan_of(app: &App, command: &str, args: &serde_json::Value) -> Plan {
        match app.dispatch(&Invocation::with_args(command, args)).unwrap() {
            Outcome::Plan(plan) => plan,
            other => panic!("expected a plan, got {other:?}"),
        }
    }

    /// What a folder holds, by name, hidden names (a staging folder's)
    /// included.
    fn held(folder: &Path) -> Vec<(OsString, Vec<u8>)> {
        let mut held: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let contents = std::fs::read(entry.path()).expect("a file");
                (entry.file_name(), contents)
            })
            .collect();
        held.sort();
        held
    }

    fn secret_asked(app: &App) -> SecretQuestion {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(question) = app.take_secret_questions().pop() {
                return question;
            }
            assert!(Instant::now() < deadline, "never asked");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Encrypt, then Decrypt, through their commands: the file encrypted
    /// stays as it was, the copy opens, Undo brings the folder back as it
    /// was and Redo the copy; a name already there is not written over.
    #[test]
    fn encrypting_and_decrypting_are_undone_and_redone() {
        let Some((_dir, app, work)) = fixture() else {
            return;
        };
        let clear = work.join("l'été notes.txt");
        std::fs::write(&clear, "un secret\n").unwrap();
        let before = held(&work);
        let run = |plan: &Plan| app.executor.execute_blocking(plan, app.lifetime());
        let undo = || {
            let undone = app.executor.undo_blocking(app.lifetime()).unwrap();
            assert!(undone.error.is_none(), "{:?}", undone.error);
        };
        let redo = || {
            let redone = app.executor.redo_blocking(app.lifetime()).unwrap();
            assert!(redone.error.is_none(), "{:?}", redone.error);
        };

        let args = json!({ "entries": [clear], "me": true, "tool": "age" });
        let encrypt = plan_of(&app, "encryption.encrypt", &args);
        assert_eq!(held(&work), before, "a plan does nothing by itself");
        let done = run(&encrypt);
        assert!(done.error.is_none(), "{:?}", done.error);
        let sealed = work.join("l'été notes.txt.age");
        let encrypted = held(&work);
        assert_eq!(encrypted.len(), 2, "the copy, and no staging folder");
        assert_eq!(std::fs::read_to_string(&clear).unwrap(), "un secret\n");
        let bytes = std::fs::read(&sealed).unwrap();
        assert!(bytes.starts_with(b"age-encryption.org/v1"));

        // Its name is there now: left as it is.
        assert_eq!(run(&encrypt).applied, 0);
        assert_eq!(held(&work), encrypted);

        undo();
        assert_eq!(held(&work), before);
        redo();
        assert_eq!(held(&work), encrypted);

        // Decrypted beside it: the clear file's name is taken, until the
        // file is elsewhere.
        let args = json!({ "entries": [sealed] });
        let decrypt = plan_of(&app, "encryption.decrypt", &args);
        assert_eq!(run(&decrypt).applied, 0);
        assert_eq!(held(&work), encrypted);
        std::fs::remove_file(&clear).unwrap();
        let alone = held(&work);
        let done = run(&decrypt);
        assert!(done.error.is_none(), "{:?}", done.error);
        assert_eq!(held(&work), encrypted, "the same contents, the same name");
        undo();
        assert_eq!(held(&work), alone);
        redo();
        assert_eq!(held(&work), encrypted);
    }

    /// The passphrase asked as the plan runs, and not given: nothing is
    /// made, and no staging folder stays.
    #[test]
    fn a_passphrase_not_given_makes_nothing() {
        let Some((_dir, app, work)) = fixture() else {
            return;
        };
        if !installed("age-plugin-batchpass") {
            return;
        }
        let clear = work.join("l'été notes.txt");
        std::fs::write(&clear, "un secret\n").unwrap();
        let before = held(&work);
        let args = json!({ "entries": [clear], "passphrase": true, "tool": "age" });
        let plan = plan_of(&app, "encryption.encrypt", &args);
        let id = plan.id;
        // Someone to ask.
        app.set_window_shown();
        let events = app.executor.events();
        app.apply_whole(plan);
        let first = secret_asked(&app);
        assert!(app.answer_secret(first.id, Some("pass word".into())));
        let again = secret_asked(&app);
        assert!(app.answer_secret(again.id, None));
        let deadline = Instant::now() + Duration::from_secs(30);
        while !matches!(
            events.recv_deadline(deadline).expect("the plan finishes"),
            ExecEvent::Finished { plan, .. } if plan == id
        ) {}
        assert_eq!(held(&work), before);
    }

    /// Where no trash is kept, what was made is removed only while it is
    /// as it was made, and Redo makes it again.
    #[test]
    fn what_was_made_is_removed_while_it_is_unchanged() {
        let Some((dir, app, work)) = fixture() else {
            return;
        };
        let clear = work.join("l'été notes.txt");
        std::fs::write(&clear, "un secret\n").unwrap();
        let step = Encrypt {
            entry: EntryRef::from_path(&clear).unwrap(),
            dest_dir: work.clone(),
            tool: Tool::Age,
            lock: Lock::Me,
            identity: Some(dir.path().join("key.txt")),
            name: None,
            originals: Shared::default(),
        };
        let ctx = StepContext::detached();
        let sealed = work.join("l'été notes.txt.age");
        step.apply(&ctx).unwrap();
        let of_it = || {
            Unmake::of(
                EntryRef::from_path(&sealed).unwrap(),
                Again::Encrypt(step.clone()),
            )
        };
        let unmake = of_it();
        let mut changed = std::fs::read(&sealed).unwrap();
        changed.push(b'x');
        std::fs::write(&sealed, &changed).unwrap();
        assert!(matches!(unmake.check(&ctx), StepStatus::Conflict { .. }));
        assert!(unmake.apply(&ctx).is_err());
        assert!(sealed.is_file(), "changed since: it stays");

        let again = of_it().apply(&ctx).unwrap().expect("Redo has a step");
        assert!(!sealed.exists());
        assert!(matches!(unmake.check(&ctx), StepStatus::AlreadyDone));
        again.apply(&ctx).unwrap();
        assert!(sealed.is_file());
        drop(app);
    }
}
