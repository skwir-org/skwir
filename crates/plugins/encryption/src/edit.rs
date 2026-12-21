//! Edit Contents (ADR-173): an encrypted file decrypted into a folder of
//! its own in the session's runtime folder, opened with the application
//! its contents' type opens with, and encrypted again as each save
//! settles, for what opened it, put in its place whole. Ended by the
//! user (Done), the plugin turned off or Skwir quitting; a copy is never
//! removed while it holds what was not encrypted.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::{NotifyAction, NotifyLevel};
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::fs::reach::Reads;
use skwir_core::fs::xattr;
use skwir_core::location::Location;
use skwir_core::op::EntryArg;
use skwir_core::registry::MenuItem;
use skwir_core::scheduler::Priority;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_core::{App, CancelToken, words};

use crate::header::{self, Format, Header, Opener};
use crate::tools::{self, Lock, Sealing, Tool};
use crate::{ENCRYPTED, ENCRYPTED_WHEN, ID};

/// How long the copy's writes are gathered before a save is told.
const SETTLED: Duration = Duration::from_millis(500);

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct EditArgs {
    /// The encrypted file, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    pub entries: Vec<EntryArg>,
    #[serde(default)]
    pub pane: Option<PaneId>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditedArgs {
    /// The encrypted file being edited, by absolute path.
    pub file: skwir_core::os_path::PathArg,
}

/// The name, in an edit's folder, of the file that says what is edited
/// there, locked while it is ([`Marker`]).
const MARKER: &str = "edit";

/// The folder, in an edit's folder, that the copy is in, and what
/// applications put beside it: apart from Skwir's own files, whatever the
/// copy is called.
const CONTENTS: &str = "contents";

/// What an edit's folder holds, for the skwir that finds it after the one
/// that made it ended; its file is locked while the edit goes on, so that
/// one going on in another process is never taken for one left.
struct Marker {
    file: std::fs::File,
}

impl Marker {
    /// Made before anything is decrypted there, saying that nothing was
    /// opened yet.
    fn made(folder: &Path, target: &Path) -> anyhow::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(folder.join(MARKER))?;
        file.try_lock()?;
        let marker = Self { file };
        marker.write(target, None)?;
        Ok(marker)
    }

    /// The copy as last encrypted, `None` before it is opened, then the
    /// file's path.
    fn write(&self, target: &Path, saved: Option<&blake3::Hash>) -> anyhow::Result<()> {
        use std::io::{Seek as _, Write as _};
        let mut file = &self.file;
        file.rewind()?;
        match saved {
            Some(saved) => file.write_all(saved.to_hex().as_bytes())?,
            None => file.write_all(&UNOPENED)?,
        }
        file.write_all(target.as_os_str().as_encoded_bytes())?;
        Ok(())
    }

    /// What `folder` was left with.
    fn left(folder: &Path) -> Left {
        use std::io::Read as _;
        let Ok(mut file) = std::fs::File::open(folder.join(MARKER)) else {
            return Left::Nothing;
        };
        let mut bytes = Vec::new();
        if file.try_lock().is_err() || file.read_to_end(&mut bytes).is_err() {
            return Left::GoingOn;
        }
        // Cut short as it was written: before anything was decrypted.
        let Some((hex, target)) = bytes.split_at_checked(UNOPENED.len()) else {
            return Left::Nothing;
        };
        match blake3::Hash::from_hex(hex) {
            Ok(saved) => Left::Edit {
                saved,
                target: skwir_core::os_path::from_bytes(target.to_vec()).into(),
            },
            Err(_) => Left::Nothing,
        }
    }
}

/// What stands for the copy's hash until it is opened.
const UNOPENED: [u8; blake3::OUT_LEN * 2] = [b'-'; blake3::OUT_LEN * 2];

/// What an edit's folder was left with.
#[derive(Debug, PartialEq)]
enum Left {
    /// An edit goes on there, or it cannot be told.
    GoingOn,
    /// Nothing the user saw: cut short before the copy was opened, a part
    /// of it maybe decrypted.
    Nothing,
    /// A copy that was opened: its hash as last encrypted, and the file
    /// edited.
    Edit {
        saved: blake3::Hash,
        target: PathBuf,
    },
}

/// One edit going on.
struct Edit {
    /// The encrypted file, links followed: it is replaced, never a link
    /// to it.
    target: PathBuf,
    copy: PathBuf,
    /// Its own, holding the marker, what is being encrypted, and the
    /// copy's folder ([`CONTENTS`]).
    folder: PathBuf,
    /// As the file was: for whom, by which program, as text or not.
    sealing: Sealing,
    identity: Option<PathBuf>,
    /// The passphrase it opened with, kept while the edit lasts (a file
    /// for a passphrase alone), cleared as it ends.
    passphrase: Option<String>,
    marker: Marker,
    /// Held while the copy is encrypted again, so that two saves (the
    /// watch's, Done's) follow one another.
    state: Mutex<State>,
    /// Why its last save could not be encrypted: what is said of it until
    /// one is.
    failed: Mutex<Option<Words>>,
    cancel: CancelToken,
}

struct State {
    /// The copy as last encrypted.
    saved: blake3::Hash,
    /// The encrypted file as it was read or last written: another there
    /// is somebody else's change, never replaced.
    sealed: blake3::Hash,
    ended: bool,
}

/// How many times a copy that changes while it is encrypted is encrypted
/// anew before it is said still being written.
const TRIES: usize = 5;

/// How long Skwir, ended by the system or told to stop what runs, waits
/// for the edits' last changes to be encrypted. The user's own Quit ends
/// them as tasks, which have no limit ([`Edits::end_as_tasks`]).
const QUITTING: Duration = Duration::from_secs(5);

impl Edit {
    /// Encrypt the copy again if it changed since, and put it in place of
    /// the file whole. What is in place then is the copy as it was at one
    /// time, whole: one written to meanwhile is encrypted anew.
    fn encrypt_again(&self, state: &mut State, cancel: &CancelToken) -> anyhow::Result<()> {
        for _ in 0..TRIES {
            let now = match hash_of(&self.copy) {
                Ok(now) => now,
                // Between an editor's two renames, or gone for good: there
                // is nothing to encrypt; back, it is told again.
                Err(error) if is_gone(&error) => return Ok(()),
                Err(error) => return Err(error),
            };
            if now == state.saved {
                return Ok(());
            }
            let out = self.folder.join("encrypted");
            let _ = std::fs::remove_file(&out);
            tools::encrypt(
                &self.sealing,
                &self.copy,
                &out,
                self.identity.as_deref(),
                &|| {
                    (self.passphrase.clone()).ok_or_else(|| anyhow::Error::from(tools::not_asked()))
                },
                cancel,
            )?;
            if hash_of(&self.copy).ok() != Some(now) {
                continue;
            }
            let placed = put_in_place(&out, &self.target, &state.sealed, cancel);
            let _ = std::fs::remove_file(&out);
            state.sealed = placed?;
            state.saved = now;
            if let Err(error) = self.marker.write(&self.target, Some(&now)) {
                tracing::debug!("an edit's marker is not up to date: {error:#}");
            }
            return Ok(());
        }
        anyhow::bail!(words!(
            encryption_edit_still_written = "another program is still writing it",
            note = "Why an edited encrypted file was not encrypted again. Begins in lower case: said after other words."
        ))
    }

    /// Whether the copy holds what was not encrypted.
    fn has_changes(&self, state: &State) -> bool {
        match hash_of(&self.copy) {
            Ok(now) => now != state.saved,
            Err(error) => !is_gone(&error),
        }
    }
}

impl Drop for Edit {
    fn drop(&mut self) {
        if let Some(passphrase) = self.passphrase.as_mut() {
            // Overwritten in place, as far as a String lets it be.
            let len = passphrase.len();
            passphrase.clear();
            passphrase.extend(std::iter::repeat_n('\0', len));
        }
        self.cancel.cancel();
    }
}

/// How the end of an edit went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Ended,
    /// Its changes could not be encrypted: it goes on, said.
    NotSaved,
    /// Its copy was written to as it was encrypted: it goes on.
    WrittenSince,
}

/// How many times an edit that ends as a task is encrypted again as its
/// copy is written to meanwhile.
const WRITTEN_MEANWHILE: usize = 5;

/// An edit and the watch that tells its saves.
struct Watched {
    edit: Arc<Edit>,
    _watch: skwir_core::fs::watch::WatchHandle,
}

#[derive(Default)]
pub struct Edits {
    open: Mutex<HashMap<PathBuf, Watched>>,
    /// The plugin is off, or Skwir quits: none begins. Written and read
    /// under `open`'s lock, so that one still being decrypted then is
    /// either ended with the others or never begun.
    over: AtomicBool,
    /// The files being decrypted to be edited: asked twice, one is.
    starting: Mutex<HashSet<PathBuf>>,
    /// The files whose edit is ending as a task: asked twice, one is.
    ending: Mutex<HashSet<PathBuf>>,
}

fn hash_of(path: &Path) -> anyhow::Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(skwir_platform::file::open_regular(path)?)?;
    Ok(hasher.finalize())
}

fn is_gone(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// Whether the encrypted file `target` is still the one of hash `was`: an
/// error saying what became of it otherwise.
fn still_there(target: &Path, was: &blake3::Hash) -> anyhow::Result<()> {
    match hash_of(target) {
        Ok(now) if now == *was => Ok(()),
        Ok(_) => anyhow::bail!(words!(
            encryption_edit_changed_there = "another program changed it meanwhile",
            note = "Why an edited encrypted file was not encrypted again: the encrypted file is no longer the one that was opened. Begins in lower case: said after other words."
        )),
        Err(error) if is_gone(&error) => anyhow::bail!(words!(
            encryption_edit_gone = "it was moved or removed meanwhile",
            note = "Why an edited encrypted file was not encrypted again: the encrypted file is no longer there. Begins in lower case: said after other words."
        )),
        Err(error) => Err(error),
    }
}

/// Put what `out` holds in the place of the encrypted file `target`, whole,
/// if it is still the one of hash `was`; it keeps its permissions and its
/// attributes (its tags). Its hash now.
fn put_in_place(
    out: &Path,
    target: &Path,
    was: &blake3::Hash,
    cancel: &CancelToken,
) -> anyhow::Result<blake3::Hash> {
    still_there(target, was)?;
    let beside = target
        .parent()
        .ok_or_else(|| anyhow::Error::from(crate::not_encrypted()))?;
    let mut staged = tempfile::Builder::new()
        .prefix(".skwir-")
        .tempfile_in(beside)?;
    std::io::copy(
        &mut skwir_platform::file::open_regular(out)?,
        staged.as_file_mut(),
    )?;
    let sealed = hash_of(staged.path())?;
    for name in xattr::list(target).unwrap_or_default() {
        if !xattr::kept(&name) {
            continue;
        }
        let kept = xattr::get(target, &name)
            .and_then(|value| value.map_or(Ok(()), |v| xattr::set(staged.path(), &name, &v)));
        if let Err(error) = kept {
            tracing::warn!(%error, ?name, "an edited file's attribute is not kept");
        }
    }
    // After the attributes, which a file nobody may write takes none of. A
    // volume that keeps neither (FAT) has none to lose.
    if let Err(error) = std::fs::metadata(target)
        .and_then(|meta| std::fs::set_permissions(staged.path(), meta.permissions()))
    {
        tracing::debug!(%error, "an edited file's permissions are not kept");
    }
    staged.as_file().sync_all()?;
    // Again: copying and syncing took a while, on a slow drive a long one.
    still_there(target, was)?;
    if cancel.is_cancelled() {
        return Err(skwir_core::op::Cancelled.into());
    }
    skwir_platform::file::take_place(staged, target)?;
    Ok(sealed)
}

/// Whether `name`, beside an edit's copy, is an application's own: a
/// backup, a recovery file, a lock. They go with the copy; anything else
/// was saved there by the user.
fn is_an_application_s(name: &std::ffi::OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name.starts_with(b".") || name.starts_with(b"#") || name.ends_with(b"~")
}

/// Remove the edit's folder `folder`, whose copy `copy` holds nothing that
/// is not encrypted. Whether it is gone: a file the user saved there under
/// another name stays, the copy alone removed.
fn clear(folder: &Path, copy: &Path) -> std::io::Result<bool> {
    match std::fs::remove_file(copy) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    for entry in std::fs::read_dir(folder.join(CONTENTS))? {
        if !is_an_application_s(&entry?.file_name()) {
            return Ok(false);
        }
    }
    std::fs::remove_dir_all(folder)?;
    Ok(true)
}

/// What the file is encrypted again for, as it was: `None` where that
/// cannot be told and kept (keys hidden, an age key not the user's, an
/// OpenPGP passphrase, which GnuPG's own agent asks), with why.
fn lock_of(
    header: &Header,
    identity: Option<&Path>,
    cancel: &CancelToken,
) -> Result<(Tool, Lock), Words> {
    // A second key of age's, which it does not name, or recipients past
    // what was read of the header: encrypted again without them, they
    // could open it no more.
    if !header.names_all() {
        return Err(not_yours());
    }
    match header.format {
        Format::Age => match header.openers.as_slice() {
            [Opener::Passphrase] => Ok((Tool::Age, Lock::Passphrase)),
            [Opener::AgeKey { .. }] if identity.is_some_and(Path::is_file) => {
                Ok((Tool::Age, Lock::Me))
            }
            [Opener::SshKey { tag, .. }] => match tools::ssh_public(*tag) {
                Some(public) => Ok((Tool::Age, Lock::To(vec![public]))),
                None => Err(not_yours()),
            },
            _ => Err(not_yours()),
        },
        Format::OpenPgp => {
            let ids: Option<Vec<String>> = header
                .openers
                .iter()
                .map(|opener| match opener {
                    Opener::PgpKey { id: Some(id) } => Some(id.clone()),
                    _ => None,
                })
                .collect();
            let ids = ids.filter(|ids| !ids.is_empty()).ok_or_else(not_yours)?;
            // Every key it was for must take it again here: tried on
            // nothing before anything is decrypted.
            tools::can_encrypt_to(&ids, cancel).map_err(|()| not_yours())?;
            Ok((Tool::Gpg, Lock::To(ids)))
        }
    }
}

fn not_yours() -> Words {
    words!(
        encryption_edit_refused = "This file cannot be encrypted again for all who open it: use Decrypt Here, then Encrypt",
        note = "Why Edit Contents refuses a file: it was encrypted for keys that are not on this computer or are hidden, or with a passphrase GnuPG asks itself. Decrypt Here and Encrypt name menu items."
    )
}

impl Edits {
    /// `encryption.edit`: decrypt the file named into the runtime folder
    /// and open it, its saves encrypted again. The user's alone, unless they let
    /// agents ask for it (`AGENTS`), who never see the copy.
    pub fn edit(self: &Arc<Self>, args: EditArgs, app: &App) -> anyhow::Result<Outcome> {
        let (entry, typed) = app
            .targets_typed(args.pane, args.entries)?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::Error::from(crate::not_encrypted()))?;
        let encrypted = typed.file().is_some_and(|name| {
            skwir_platform::mime::by_names([name])
                .into_iter()
                .flatten()
                .any(|m| ENCRYPTED.contains(m.as_str()))
        });
        anyhow::ensure!(encrypted, crate::not_encrypted());
        let path = entry.path;
        let this = Arc::clone(self);
        let weak = app.weak();
        let identity = crate::identity_of(app);
        let cancel = app.lifetime().child();
        app.scheduler.spawn_reading(
            Reads::path(&path),
            Priority::Visible,
            "encrypted-edit",
            cancel.clone(),
            move || {
                let Some(app) = weak.upgrade() else { return };
                if let Err(error) = this.begin(&app, &weak, &path, identity, &cancel) {
                    app.notify(NotifyLevel::Error, Words::of_error(error));
                }
                app.wake();
            },
        );
        Ok(Outcome::Done)
    }

    /// Edit the file at `path`, or show its copy again where it is being
    /// edited.
    fn begin(
        self: &Arc<Self>,
        app: &App,
        weak: &Weak<App>,
        path: &Path,
        identity: Option<PathBuf>,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        // The file itself, which a save replaces, not a link to it.
        let target = if path.is_symlink() {
            std::fs::canonicalize(path)?
        } else {
            path.to_path_buf()
        };
        let going_on = |this: &Self| {
            let open = this.open.lock();
            open.get(&target).map(|w| w.edit.copy.clone())
        };
        if let Some(copy) = going_on(self) {
            skwir_platform::open::open_path(&copy)?;
            self.say_going_on(app, &target);
            return Ok(());
        }
        if !self.starting.lock().insert(target.clone()) {
            return Ok(());
        }
        let begun = self.begin_new(app, weak, &target, identity, cancel);
        self.starting.lock().remove(&target);
        begun
    }

    fn begin_new(
        self: &Arc<Self>,
        app: &App,
        weak: &Weak<App>,
        target: &Path,
        identity: Option<PathBuf>,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        let edits = app.cache.keeper().edits()?;
        let ask = |attempt| {
            crate::ask_passphrase(app, attempt)
                .ok_or_else(|| anyhow::Error::from(tools::not_asked()))
        };
        let edit = Arc::new(open_copy(
            &edits,
            target,
            identity,
            &ask,
            cancel,
            app.lifetime().child(),
        )?);
        // Unwatched, no save would be encrypted: refused, the copy, as it
        // was decrypted, removed.
        let watch = self.watch(weak, &edit).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&edit.folder);
        })?;
        let copy = edit.copy.clone();
        let watched = Watched {
            edit,
            _watch: watch,
        };
        if let Err(watched) = self.insert(target, watched) {
            let folder = watched.edit.folder.clone();
            drop(watched);
            std::fs::remove_dir_all(&folder)?;
            return Ok(());
        }
        if let Err(error) = skwir_platform::open::open_path(&copy) {
            // Nothing was edited: nothing to wait for but the copy's removal.
            self.end(app, target, &CancelToken::new());
            return Err(error);
        }
        self.say_going_on(app, target);
        Ok(())
    }

    /// Keep `watched` among the edits going on; given back where none may
    /// begin any more (`over`).
    fn insert(&self, target: &Path, watched: Watched) -> Result<(), Watched> {
        let mut open = self.open.lock();
        if self.over.load(Ordering::Relaxed) {
            return Err(watched);
        }
        open.insert(target.to_path_buf(), watched);
        Ok(())
    }

    /// Each save of `edit`'s copy that settles is encrypted again, on a
    /// worker.
    fn watch(
        self: &Arc<Self>,
        weak: &Weak<App>,
        edit: &Edit,
    ) -> std::io::Result<skwir_core::fs::watch::WatchHandle> {
        let (this, weak) = (Arc::downgrade(self), weak.clone());
        let target = edit.target.clone();
        let name = edit.copy.file_name().map(ToOwned::to_owned);
        skwir_core::fs::watch::watch(
            &edit.folder.join(CONTENTS),
            SETTLED,
            &edit.cancel,
            move |changes| {
                let told = name.as_ref().is_some_and(|name| {
                    changes.names.contains(name) && !changes.writing.contains(name)
                });
                if !(told || changes.rescan) {
                    return;
                }
                if let (Some(this), Some(app)) = (this.upgrade(), weak.upgrade()) {
                    this.on_worker(
                        &app,
                        target.clone(),
                        "encrypted-save",
                        |this, app, target| {
                            this.save(app, target);
                        },
                    );
                }
            },
        )
    }

    /// Run `job` on a worker, in the lane of the file it replaces.
    fn on_worker(
        self: &Arc<Self>,
        app: &App,
        target: PathBuf,
        label: &'static str,
        job: impl FnOnce(&Self, &App, &Path) + Send + 'static,
    ) {
        let (this, weak) = (Arc::clone(self), app.weak());
        app.scheduler.spawn_reading(
            Reads::path(&target),
            Priority::Visible,
            label,
            app.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade() {
                    job(&this, &app, &target);
                    app.wake();
                }
            },
        );
    }

    fn edit_of(&self, target: &Path) -> Option<Arc<Edit>> {
        self.open.lock().get(target).map(|w| Arc::clone(&w.edit))
    }

    /// Encrypt the copy again if it changed since. A failure keeps it, and
    /// says so.
    fn save(&self, app: &App, target: &Path) {
        let Some(edit) = self.edit_of(target) else {
            return;
        };
        let mut state = edit.state.lock();
        if state.ended {
            return;
        }
        if !edit.has_changes(&state) {
            drop(state);
            self.saved(app, &edit);
            return;
        }
        // Work under way, as a copy is: Quit asks of it, and it is finished
        // without the window (ADR-115).
        let task = shown(app, target);
        let saved = edit.encrypt_again(&mut state, task.cancel_token());
        drop(state);
        drop(task);
        match saved {
            Ok(()) => self.saved(app, &edit),
            Err(error) => {
                not_saved(app, &edit, error);
                self.say_going_on(app, target);
            }
        }
    }

    /// Nothing of `edit`'s copy is left to encrypt: a save that could not
    /// be is said no more.
    fn saved(&self, app: &App, edit: &Edit) {
        let failed = edit.failed.lock().take();
        if failed.is_some() {
            self.say_going_on(app, &edit.target);
        }
    }

    /// `encryption.edit_save`: encrypt the copy again now.
    pub fn save_now(self: &Arc<Self>, args: EditedArgs, app: &App) -> Outcome {
        self.on_worker(
            app,
            args.file.into_inner(),
            "encrypted-save",
            |this, app, target| {
                this.save(app, target);
            },
        );
        Outcome::Done
    }

    /// `encryption.edit_done`: end the edit: encrypted a last time if it
    /// changed, then the copy removed. A copy that could not be encrypted
    /// stays, said.
    pub fn done(self: &Arc<Self>, args: EditedArgs, app: &App) -> Outcome {
        self.end_as_task(app, args.file.into_inner());
        Outcome::Done
    }

    /// The encrypted files being edited.
    pub fn going_on(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self.open.lock().keys().cloned().collect();
        files.sort();
        files
    }

    /// The user leaves: every edit ends, each a task the program finishes
    /// without its window. One whose changes cannot be encrypted goes on,
    /// said, until Skwir ends ([`Edits::quit`]).
    pub fn end_as_tasks(self: &Arc<Self>, app: &App) {
        for target in self.going_on() {
            self.end_as_task(app, target);
        }
    }

    /// End the edit of `target` on a worker, a task from now on.
    fn end_as_task(self: &Arc<Self>, app: &App, target: PathBuf) {
        if !self.ending.lock().insert(target.clone()) {
            return; // It is ending already: asked by the window, then its close.
        }
        let task = shown(app, &target);
        self.on_worker(app, target, "encrypted-end", move |this, app, target| {
            // Nobody may be there to choose Done again: what is written
            // meanwhile is encrypted too, a few times at most.
            for _ in 0..WRITTEN_MEANWHILE {
                if this.end(app, target, task.cancel_token()) != End::WrittenSince {
                    break;
                }
            }
            this.ending.lock().remove(target);
        });
    }

    /// Say an edit going on: one whose last save could not be encrypted
    /// before any other, `target`'s before another's; none left, what was
    /// said goes. What is said stays: a failure said once and gone would
    /// leave the notice of an edit whose saves are encrypted.
    fn say_going_on(&self, app: &App, target: &Path) {
        let going_on = {
            let open = self.open.lock();
            let mut edits: Vec<&Arc<Edit>> = open.values().map(|watched| &watched.edit).collect();
            edits.sort_by_key(|edit| {
                let failed = edit.failed.lock().is_some();
                (!failed, edit.target != target, edit.target.clone())
            });
            edits.first().map(|edit| Arc::clone(edit))
        };
        let Some(edit) = going_on else {
            app.take_back_question(ID);
            return;
        };
        let failed = edit.failed.lock().clone();
        match failed {
            Some(why) => {
                let (said, buttons) = not_saved_said(&edit, why);
                app.ask_quietly(ID, said, buttons);
            }
            None => say_editing(app, &edit.target),
        }
    }

    /// End the edit of `target`, and say what goes on: it, where its
    /// changes could not be encrypted, or another.
    fn end(&self, app: &App, target: &Path, cancel: &CancelToken) -> End {
        let ended = self.end_one(app, target, cancel);
        self.say_going_on(app, target);
        ended
    }

    /// End the edit of `target`, its last changes encrypted: one whose
    /// changes could not be encrypted goes on.
    fn end_one(&self, app: &App, target: &Path, cancel: &CancelToken) -> End {
        let Some(edit) = self.edit_of(target) else {
            return End::Ended;
        };
        let mut state = edit.state.lock();
        if state.ended {
            return End::Ended;
        }
        if let Err(error) = edit.encrypt_again(&mut state, cancel) {
            drop(state);
            not_saved(app, &edit, error);
            return End::NotSaved;
        }
        // Written to since: the watch tells it, and Done is asked again.
        if edit.has_changes(&state) {
            return End::WrittenSince;
        }
        state.ended = true;
        // Before its folder goes: its watch would tell it, and holds it
        // open on Windows.
        let watched = self.open.lock().remove(target);
        drop(watched);
        match clear(&edit.folder, &edit.copy) {
            Ok(true) => {}
            Ok(false) => say_left(app, &edit.folder, target),
            Err(error) => tracing::warn!("an edit's folder stays: {error}"),
        }
        End::Ended
    }

    /// End every edit, each on a worker, encrypted a last time; one that
    /// could not be is kept in its folder, offered as the plugin is next
    /// turned on. What is told once each has ended or `cancel` cut it.
    fn end_all(self: &Arc<Self>, app: &App, cancel: &CancelToken) -> std::sync::mpsc::Receiver<()> {
        let (ended, told) = std::sync::mpsc::channel();
        let targets: Vec<PathBuf> = {
            let open = self.open.lock();
            self.over.store(true, Ordering::Relaxed);
            open.keys().cloned().collect()
        };
        for target in targets {
            let (ended, cancel) = (ended.clone(), cancel.clone());
            self.on_worker(app, target, "encrypted-end", move |this, app, target| {
                if this.end(app, target, &cancel) != End::Ended {
                    let kept = this.open.lock().remove(target);
                    drop(kept);
                }
                let _ = ended.send(());
            });
        }
        told
    }

    /// The plugin is turned off: every edit ends, waited for by nobody.
    pub fn turn_off(self: &Arc<Self>, app: &App) {
        drop(self.end_all(app, &CancelToken::new()));
    }

    /// Skwir ends: every edit still going on ends, waited for [`QUITTING`] at most: a file
    /// on a server that answers no more, a program that hangs, never keep
    /// Skwir from ending. What did not end is offered at the next start.
    pub fn quit(self: &Arc<Self>, app: &App) {
        let cancel = CancelToken::new();
        let told = self.end_all(app, &cancel);
        let deadline = std::time::Instant::now() + QUITTING;
        // Over once each job dropped its end of the channel.
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) | Ok(()) =
            told.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
        {
            if std::time::Instant::now() >= deadline {
                tracing::warn!("quitting before every edit ended: its copy is kept");
                cancel.cancel();
                return;
            }
        }
    }

    /// What an earlier run left in the edits' folder: a copy that was all
    /// encrypted is removed, another offered, never removed unasked.
    pub fn offer_left(app: &App) {
        // Not made for this alone: most never edit one.
        let folder = skwir_core::sealed::edits();
        if !folder.is_dir() {
            return;
        }
        let Ok(folder) = app.cache.keeper().edits() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return;
        };
        for left in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let (saved, target) = match Marker::left(&left) {
                Left::Edit { saved, target } => (saved, target),
                Left::GoingOn => continue,
                Left::Nothing => {
                    if let Err(error) = std::fs::remove_dir_all(&left) {
                        tracing::warn!("an edit cut short stays: {error}");
                    }
                    continue;
                }
            };
            let copy = copy_in(&left, &target);
            let encrypted = match hash_of(&copy) {
                Ok(now) => now == saved,
                Err(error) => is_gone(&error),
            };
            if encrypted && matches!(clear(&left, &copy), Ok(true)) {
                continue;
            }
            say_left(app, &left, &target);
        }
    }
}

/// The copy of `target` in the edit's folder `folder`.
fn copy_in(folder: &Path, target: &Path) -> PathBuf {
    folder
        .join(CONTENTS)
        .join(tools::safe_name(&crate::inner_name(target)))
}

/// Decrypt `target` into a folder of its own in `edits`, to be edited.
/// `ask`: its passphrase, by how many times it was asked. Nothing is left
/// where it cannot.
fn open_copy(
    edits: &Path,
    target: &Path,
    identity: Option<PathBuf>,
    ask: &dyn Fn(u32) -> anyhow::Result<String>,
    cancel: &CancelToken,
    edit_cancel: CancelToken,
) -> anyhow::Result<Edit> {
    let head = {
        use std::io::Read as _;
        let mut head = Vec::new();
        skwir_platform::file::open_regular(target)?
            .take(header::HEAD as u64)
            .read_to_end(&mut head)?;
        head
    };
    let header = header::read(&head).ok_or_else(|| anyhow::Error::from(crate::not_encrypted()))?;
    let (tool, lock) =
        lock_of(&header, identity.as_deref(), cancel).map_err(anyhow::Error::from)?;
    if let Some(missing) = tools::missing_tool(tool) {
        anyhow::bail!(missing);
    }
    // One of its own, never another edit's: what one left holds may be
    // encrypted nowhere.
    let folder = tempfile::Builder::new().prefix("edit-").tempdir_in(edits)?;
    // Before anything is decrypted: killed meanwhile, what is there is
    // known for a copy nobody saw, and removed at the next start.
    let marker = Marker::made(folder.path(), target)?;
    skwir_core::folders::private(&folder.path().join(CONTENTS))?;
    let copy = copy_in(folder.path(), target);
    let sealed = hash_of(target)?;
    let given = std::cell::RefCell::new(None::<String>);
    tools::decrypt_asking(
        &header,
        target,
        &copy,
        identity.as_deref(),
        &|attempt| {
            let answer = ask(attempt)?;
            given.replace(Some(answer.clone()));
            Ok(answer)
        },
        cancel,
    )?;
    let saved = hash_of(&copy)?;
    marker.write(target, Some(&saved))?;
    Ok(Edit {
        target: target.to_path_buf(),
        copy,
        folder: folder.keep(),
        sealing: Sealing {
            tool,
            lock,
            armored: header.armored,
        },
        identity,
        passphrase: given.into_inner(),
        marker,
        state: Mutex::new(State {
            saved,
            sealed,
            ended: false,
        }),
        failed: Mutex::default(),
        cancel: edit_cancel,
    })
}

/// Say that `target` is being edited, until it is answered: Done is chosen
/// once the application is closed, long after. One is said at a time, the
/// others' as it ends (`Edits::say_going_on`).
fn say_editing(app: &App, target: &Path) {
    let args = serde_json::json!({ "file": target });
    app.ask_quietly(
        ID,
        words!(
            encryption_editing = "Editing { $name }: each save is encrypted again. Choose Done once you closed it.",
            name = Name::of(target),
            note = "A notice while an encrypted file is edited in another application. Done names the button beside."
        ),
        vec![NotifyAction {
            label: words!(
                encryption_editing_done = "Done",
                note = "The button of the notice of an encrypted file being edited: ends the edit, the decrypted copy removed."
            ),
            command: Invocation::with_args("encryption.edit_done", &args),
            answers: true,
        }],
    );
}

/// The encryption of what was edited of `target`, as work under way.
fn shown(app: &App, target: &Path) -> skwir_core::task::Task {
    app.tasks.start(
        words!(
            encryption_edit_task = "Encrypt { $name }",
            name = Name::of(target),
            note = "What is under way, in Activity and in what Quit asks: an encrypted file edited in another application is encrypted again."
        ),
        app.lifetime().child(),
    )
}

/// The button showing the folder `folder`, where a decrypted copy is.
fn show(folder: &Path) -> NotifyAction {
    NotifyAction {
        label: words!(
            encryption_edit_left_show = "Show",
            note = "The button that shows the folder of a decrypted copy left from before."
        ),
        command: Invocation::navigate(&Location::from_path(folder.join(CONTENTS))),
        answers: true,
    }
}

/// `edit`'s last save could not be encrypted: said at once as an error, and
/// kept for what stays said of it (`Edits::say_going_on`).
fn not_saved(app: &App, edit: &Edit, error: anyhow::Error) {
    let why = Words::of_error(error);
    *edit.failed.lock() = Some(why.clone());
    let (said, buttons) = not_saved_said(edit, why);
    app.notify_from(ID, NotifyLevel::Error, said, buttons);
}

/// What is said of a save that could not be encrypted, and its buttons.
fn not_saved_said(edit: &Edit, why: Words) -> (Words, Vec<NotifyAction>) {
    let args = serde_json::json!({ "file": edit.target });
    let said = words!(
        encryption_save_failed =
            "{ $name } was not encrypted again: { $error }. Your changes are kept.",
        name = Name::of(&edit.target),
        error = why,
        note = "A notice: a save of an encrypted file being edited could not be encrypted again; the decrypted copy stays."
    );
    let buttons = vec![
        NotifyAction {
            label: words!(
                encryption_save_again = "Try Again",
                note = "The button that encrypts an edited file again, after it failed."
            ),
            command: Invocation::with_args("encryption.edit_save", &args),
            answers: true,
        },
        show(&edit.folder),
    ];
    (said, buttons)
}

fn say_left(app: &App, folder: &Path, target: &Path) {
    app.notify_from(
        ID,
        NotifyLevel::Warning,
        words!(
            encryption_edit_left = "Decrypted files of the edit of { $name } were kept: they are not encrypted",
            name = Name::of(target),
            note = "A notice: what was changed in an encrypted file could not be encrypted before Skwir ended, or was saved beside it under another name; it stays in a private folder, which a button shows. name: the encrypted file's."
        ),
        vec![show(folder)],
    );
}

pub fn register(app: &App, edits: &Arc<Edits>) {
    {
        // Turned on again after it was off.
        let _open = edits.open.lock();
        edits.over.store(false, Ordering::Relaxed);
    }
    let this = Arc::clone(edits);
    // Acts: an agent let ask for it is allowed by the user each time.
    app.commands
        .register::<EditArgs, _>(
            ID,
            Topic::Files,
            "encryption.edit",
            words!(encryption_edit_command = "Edit contents"),
            words!(
                encryption_edit_command_description = "Decrypt an encrypted file into a private folder in memory and open it, each save encrypted again for what opened it. The copy is the user's, never an agent's, which asks for it only where Settings lets agents",
                note = "Read by agents and in F1's list of actions."
            ),
            move |args, app| this.edit(args, app),
        )
        .for_agents_where(crate::AGENTS);
    let this = Arc::clone(edits);
    app.commands
        .register::<EditedArgs, _>(
            ID,
            Topic::Files,
            "encryption.edit_save",
            words!(encryption_edit_save_command = "Encrypt edited file again"),
            words!(
                encryption_edit_save_command_description =
                    "Encrypt again now what was changed in an encrypted file being edited",
                note = "Read by agents and in F1's list of actions."
            ),
            move |args, app| Ok(this.save_now(args, app)),
        )
        .user_only();
    let this = Arc::clone(edits);
    app.commands
        .register::<EditedArgs, _>(
            ID,
            Topic::Files,
            "encryption.edit_done",
            words!(encryption_edit_done_command = "End editing an encrypted file"),
            words!(
                encryption_edit_done_command_description = "End editing an encrypted file: encrypted a last time if it changed, then its decrypted copy removed",
                note = "Read by agents and in F1's list of actions."
            ),
            move |args, app| Ok(this.done(args, app)),
        )
        .user_only();
    app.registry.menus.add(
        ID,
        MenuItem::new(
            "context",
            words!(
                encryption_edit_menu = "Edit Contents",
                note = "A menu item of an encrypted file: its contents opened in an application, each save encrypted again."
            ),
            "lock",
            5,
            Invocation::new("encryption.edit"),
        )
        .when(&format!("selection single {ENCRYPTED_WHEN} !place")),
    );
    Edits::offer_left(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installed;

    /// An age file as text, for an identity, in a scratch folder: its
    /// folder, the identity, the encrypted file and the edits' folder.
    fn fixture() -> Option<(tempfile::TempDir, PathBuf, PathBuf, PathBuf)> {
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
        let clear = dir.path().join("clear");
        std::fs::write(&clear, "one").unwrap();
        let target = dir.path().join("l'été diary.txt.age");
        tools::encrypt(
            &Sealing {
                tool: Tool::Age,
                lock: Lock::Me,
                armored: true,
            },
            &clear,
            &target,
            Some(&identity),
            &|| panic!("asked"),
            &CancelToken::new(),
        )
        .unwrap();
        let edits = dir.path().join("edits");
        std::fs::create_dir(&edits).unwrap();
        Some((dir, identity, target, edits))
    }

    fn open(edits: &Path, target: &Path, identity: &Path) -> Edit {
        let cancel = CancelToken::new();
        let never = |_| -> anyhow::Result<String> { panic!("no passphrase is asked") };
        open_copy(
            edits,
            target,
            Some(identity.to_path_buf()),
            &never,
            &cancel,
            CancelToken::new(),
        )
        .unwrap()
    }

    fn read(target: &Path, identity: &Path) -> String {
        let out = tempfile::tempdir_in(target.parent().unwrap()).unwrap();
        let out = out.path().join("out");
        let header = header::read(&std::fs::read(target).unwrap()).unwrap();
        assert!(header.armored, "text it was, text it stays");
        tools::decrypt_asking(
            &header,
            target,
            &out,
            Some(identity),
            &|_| panic!("asked"),
            &CancelToken::new(),
        )
        .unwrap();
        std::fs::read_to_string(out).unwrap()
    }

    /// A save is encrypted for the same key, as text still, its mode and
    /// its attributes kept; one that changed nothing writes nothing.
    #[test]
    fn a_save_is_encrypted_as_it_was() {
        let Some((_dir, identity, target, edits)) = fixture() else {
            return;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        let tagged = xattr::set(&target, "user.xdg.tags", b"family").is_ok();
        let edit = open(&edits, &target, &identity);
        assert_eq!(edit.copy.file_name().unwrap(), "l'été diary.txt");
        let before = std::fs::read(&target).unwrap();
        edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
            .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), before, "nothing changed");
        std::fs::write(&edit.copy, "two").unwrap();
        assert!(edit.has_changes(&edit.state.lock()));
        edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
            .unwrap();
        assert!(!edit.has_changes(&edit.state.lock()));
        assert_eq!(read(&target, &identity), "two");
        std::fs::write(&edit.copy, "three").unwrap();
        edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
            .unwrap();
        assert_eq!(read(&target, &identity), "three");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&target).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o640);
        }
        if tagged {
            let tags = xattr::get(&target, "user.xdg.tags").unwrap();
            assert_eq!(tags.as_deref(), Some(&b"family"[..]));
        }
        // One nobody may write keeps them too.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o400)).unwrap();
            std::fs::write(&edit.copy, "four").unwrap();
            edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
                .unwrap();
            assert_eq!(read(&target, &identity), "four");
            let mode = std::fs::metadata(&target).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o400);
            let tags = xattr::get(&target, "user.xdg.tags").unwrap_or_default();
            assert_eq!(tags.is_some(), tagged, "its tags stay");
        }
    }

    /// Another program's change of the encrypted file is never replaced,
    /// nor one moved away made again: the copy keeps what was typed.
    #[test]
    fn what_changed_meanwhile_is_not_replaced() {
        let Some((_dir, identity, target, edits)) = fixture() else {
            return;
        };
        let edit = open(&edits, &target, &identity);
        std::fs::write(&edit.copy, "mine").unwrap();
        std::fs::write(&target, "theirs").unwrap();
        assert!(
            edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "theirs");
        std::fs::remove_file(&target).unwrap();
        assert!(
            edit.encrypt_again(&mut edit.state.lock(), &CancelToken::new())
                .is_err()
        );
        assert!(!target.exists());
        assert!(edit.has_changes(&edit.state.lock()));
        assert_eq!(std::fs::read_to_string(&edit.copy).unwrap(), "mine");
    }

    /// A file others open too, or may, is not edited: a second age key,
    /// which the file does not name, would be left out of the save.
    #[test]
    fn a_file_for_someone_unseen_is_refused() {
        let Some((dir, identity, target, edits)) = fixture() else {
            return;
        };
        let other = dir.path().join("other.txt");
        #[allow(clippy::disallowed_methods)] // A test making its own keys.
        let run = |program: &str, args: &[&Path]| {
            let done = std::process::Command::new(program)
                .args(args)
                .output()
                .unwrap();
            assert!(done.status.success(), "{program}: {done:?}");
        };
        run("age-keygen", &["-o".as_ref(), &other]);
        let clear = dir.path().join("clear");
        let both = dir.path().join("both.txt.age");
        let [e, i, o] = ["-e", "-i", "-o"].map(Path::new);
        run("age", &[e, i, &identity, i, &other, o, &both, &clear]);
        let refused = |target: &Path| {
            let error = open_copy(
                &edits,
                target,
                Some(identity.clone()),
                &|_| panic!("asked"),
                &CancelToken::new(),
                CancelToken::new(),
            );
            let left = std::fs::read_dir(&edits).unwrap().count();
            let error = error.err().map(|error| error.to_string());
            assert_eq!(left == 0, error.is_some(), "nothing refused is decrypted");
            error
        };
        let why = not_yours().english();
        assert_eq!(refused(&both).as_deref(), Some(why.as_ref()));
        // A header that goes on past what is read of it.
        let mut long = b"age-encryption.org/v1\n-> X25519 abc\nxyz\n".to_vec();
        long.resize(header::HEAD + 10, b'A');
        long.extend(b"\n-> X25519 def\nxyz\n--- mac\n");
        let cut = dir.path().join("long.txt.age");
        std::fs::write(&cut, long).unwrap();
        assert_eq!(refused(&cut).as_deref(), Some(why.as_ref()));
        assert_eq!(refused(&target), None, "one of the user's own is edited");
    }

    /// An OpenPGP file for two keys is encrypted again for both.
    #[test]
    fn a_save_is_for_every_key_the_file_was_for() {
        if !installed("gpg") {
            return;
        }
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let base = PathBuf::from(home.expect("a home")).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        // Short: gpg's agent listens there.
        let dir = tempfile::Builder::new()
            .prefix("g")
            .tempdir_in(base)
            .unwrap();
        let [mine, theirs, edits] = ["m", "t", "e"].map(|name| {
            let folder = dir.path().join(name);
            skwir_core::folders::private(&folder).unwrap();
            folder
        });
        let set_home = |home: &Path| {
            // SAFETY: nextest runs each test in a process of its own, no
            // other thread of which reads the environment.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("GNUPGHOME", home);
            }
        };
        let gpg = |args: &[&std::ffi::OsStr]| {
            let mut command = tools::gpg();
            command
                .args(["--pinentry-mode", "loopback", "--passphrase", ""])
                .args(args);
            let wait = Duration::from_secs(60);
            let done =
                skwir_platform::process::run_to_exit(&mut command, None, &CancelToken::new(), wait)
                    .unwrap();
            assert!(done.status.success(), "{}", done.stderr);
        };
        set_home(&mine);
        let users = ["me@example.invalid", "them@example.invalid"];
        for user in users {
            let args = ["--quick-gen-key", user, "default", "default", "never"];
            gpg(&args.map(AsRef::as_ref));
        }
        let secret = dir.path().join("secret");
        gpg(&[
            "--output".as_ref(),
            secret.as_ref(),
            "--export-secret-keys".as_ref(),
            users[1].as_ref(),
        ]);
        let clear = dir.path().join("clear");
        std::fs::write(&clear, "one").unwrap();
        let target = dir.path().join("l'été.txt.gpg");
        gpg(&[
            "--recipient".as_ref(),
            users[0].as_ref(),
            "--recipient".as_ref(),
            users[1].as_ref(),
            "--output".as_ref(),
            target.as_ref(),
            "--encrypt".as_ref(),
            clear.as_ref(),
        ]);
        let cancel = CancelToken::new();
        let never = |_| -> anyhow::Result<String> { panic!("no passphrase is asked") };
        let edit = open_copy(&edits, &target, None, &never, &cancel, CancelToken::new()).unwrap();
        std::fs::write(&edit.copy, "two").unwrap();
        edit.encrypt_again(&mut edit.state.lock(), &cancel).unwrap();
        let header = header::read(&std::fs::read(&target).unwrap()).unwrap();
        assert_eq!(header.recipients, Some(2));
        for (home, out) in [(&mine, "a"), (&theirs, "b")] {
            set_home(home);
            if out == "b" {
                gpg(&["--import".as_ref(), secret.as_ref()]);
            }
            let out = dir.path().join(out);
            tools::decrypt_asking(&header, &target, &out, None, &never, &cancel).unwrap();
            assert_eq!(std::fs::read_to_string(&out).unwrap(), "two");
        }
        for home in [&mine, &theirs] {
            #[allow(clippy::disallowed_methods)] // A test ending its own agents.
            let _ = std::process::Command::new("gpgconf")
                .arg("--homedir")
                .arg(home)
                .args(["--kill", "all"])
                .output();
        }
    }

    /// A copy cut short before it was opened is known for one, whatever
    /// was decrypted of it.
    #[test]
    fn a_copy_never_opened_is_nothing_left() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Marker::left(dir.path()), Left::Nothing);
        let marker = Marker::made(dir.path(), Path::new("/a/b.age")).unwrap();
        assert_eq!(Marker::left(dir.path()), Left::GoingOn);
        drop(marker);
        std::fs::create_dir(dir.path().join(CONTENTS)).unwrap();
        std::fs::write(dir.path().join(CONTENTS).join("b"), "part").unwrap();
        assert_eq!(Marker::left(dir.path()), Left::Nothing);
    }

    /// Two edits of one file never share a folder; one going on is not
    /// taken for one left; one left says its file and what was encrypted.
    #[test]
    fn an_edit_left_is_told_from_one_going_on() {
        let Some((_dir, identity, target, edits)) = fixture() else {
            return;
        };
        let edit = open(&edits, &target, &identity);
        assert_ne!(open(&edits, &target, &identity).folder, edit.folder);
        assert_eq!(Marker::left(&edit.folder), Left::GoingOn);
        let (folder, copy) = (edit.folder.clone(), edit.copy.clone());
        drop(edit);
        let saved = hash_of(&copy).unwrap();
        assert_eq!(
            Marker::left(&folder),
            Left::Edit {
                saved,
                target: target.clone()
            }
        );
        // What the user saved beside it stays; an application's goes.
        let another = copy.with_file_name("another name.txt");
        std::fs::write(copy.with_file_name(".diary.txt.swp"), "x").unwrap();
        std::fs::write(&another, "x").unwrap();
        assert!(!clear(&folder, &copy).unwrap());
        assert!(!copy.exists() && another.exists());
        std::fs::remove_file(&another).unwrap();
        assert!(clear(&folder, &copy).unwrap());
        assert!(!folder.exists());
    }

    /// What is being edited stays said until it ends, then another going
    /// on is, then nothing: Done is never out of reach.
    #[test]
    fn an_edit_is_said_until_it_ends() {
        let Some((dir, identity, target, folder)) = fixture() else {
            return;
        };
        let second = dir.path().join("second.txt.age");
        std::fs::copy(&target, &second).unwrap();
        let config = skwir_core::app::AppConfig::ephemeral(dir.path().join("app"));
        let app = App::new(config).unwrap();
        app.plugins
            .add(Arc::new(crate::EncryptionPlugin::default()), &app);
        let edits = Arc::new(Edits::default());
        for target in [&target, &second] {
            let edit = Arc::new(open(&folder, target, &identity));
            let watch = edits.watch(&app.weak(), &edit).unwrap();
            let watched = Watched {
                edit,
                _watch: watch,
            };
            assert!(edits.insert(target, watched).is_ok());
        }
        let said = || -> Vec<(bool, serde_json::Value)> {
            app.take_notifications()
                .into_iter()
                .map(|n| (n.stays, n.actions[0].command.args["file"].clone()))
                .collect()
        };
        say_editing(&app, &target);
        assert_eq!(said(), [(true, serde_json::json!(target))]);
        assert_eq!(edits.end(&app, &target, &CancelToken::new()), End::Ended);
        assert_eq!(said(), [(true, serde_json::json!(second))]);
        assert_eq!(edits.end(&app, &second, &CancelToken::new()), End::Ended);
        assert!(said().is_empty());
        // One still being decrypted as the plugin is turned off never begins.
        let edit = Arc::new(open(&folder, &target, &identity));
        let watch = edits.watch(&app.weak(), &edit).unwrap();
        edits.turn_off(&app);
        let late = Watched {
            edit,
            _watch: watch,
        };
        assert!(edits.insert(&target, late).is_err());
        assert!(edits.open.lock().is_empty());
    }

    /// Leaving ends every edit as a task begun at once, which keeps the
    /// program until it is over; one that cannot be encrypted goes on, its
    /// copy kept.
    #[test]
    fn leaving_ends_each_edit_as_a_task() {
        let Some((dir, identity, target, folder)) = fixture() else {
            return;
        };
        let second = dir.path().join("second.txt.age");
        std::fs::copy(&target, &second).unwrap();
        let config = skwir_core::app::AppConfig::ephemeral(dir.path().join("app"));
        let app = App::new(config).unwrap();
        let edits = Arc::new(Edits::default());
        let mut copies = Vec::new();
        for target in [&target, &second] {
            let edit = Arc::new(open(&folder, target, &identity));
            copies.push(edit.copy.clone());
            let watch = edits.watch(&std::sync::Weak::new(), &edit).unwrap();
            let watched = Watched {
                edit,
                _watch: watch,
            };
            assert!(edits.insert(target, watched).is_ok());
        }
        assert_eq!(edits.going_on(), [target.clone(), second.clone()]);
        std::fs::write(&copies[0], "changed").unwrap();
        std::fs::write(&copies[1], "changed").unwrap();
        // Somebody else's now: never replaced.
        let sealed = std::fs::read(&second).unwrap();
        std::fs::write(&second, "another file").unwrap();
        // Asked by the window, then as it closes: each ends once.
        edits.ending.lock().extend([target.clone(), second.clone()]);
        edits.end_as_tasks(&app);
        assert!(app.tasks.running().is_empty(), "both are ending already");
        edits.ending.lock().clear();
        edits.end_as_tasks(&app);
        assert!(!app.tasks.running().is_empty(), "under way at once");
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while !app.tasks.running().is_empty() {
            assert!(
                std::time::Instant::now() < deadline,
                "the tasks never ended"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(edits.going_on(), std::slice::from_ref(&second));
        assert!(!copies[0].exists());
        assert_eq!(std::fs::read_to_string(&copies[1]).unwrap(), "changed");
        assert_eq!(std::fs::read(&second).unwrap(), b"another file");
        // What stays said of it is that its changes are not encrypted, until
        // they are.
        let stays = || {
            let said = app.take_notifications();
            let stays = said.into_iter().rfind(|n| n.stays);
            stays.map(|n| n.actions[0].command.name.to_string())
        };
        assert_eq!(stays().as_deref(), Some("encryption.edit_save"));
        std::fs::write(&second, &sealed).unwrap();
        edits.save(&app, &second);
        assert_eq!(stays().as_deref(), Some("encryption.edit_done"));
        let again = open(&folder, &target, &identity);
        assert_eq!(std::fs::read_to_string(&again.copy).unwrap(), "changed");
    }
}
