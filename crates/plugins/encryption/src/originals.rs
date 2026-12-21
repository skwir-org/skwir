//! What stays readable once it was encrypted (ADR-172, 8): the toast of an
//! Encrypt asked in the window says so, and offers to move the originals to
//! the Trash. Never done unasked; and only while each is still what was
//! encrypted and its encrypted copy is there: one saved since holds what
//! nothing encrypted.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::NotifyAction;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::op::{EntryRef, StepContext};
use skwir_core::words::{Name, Words};
use skwir_core::{App, words};

use crate::ID;

/// How many plans' originals are known: their toasts are long gone past it.
const KEPT: usize = 8;

/// A file encrypted: as it was read, and the copy made of it.
#[derive(Clone, Debug)]
struct Original {
    entry: EntryRef,
    len: u64,
    modified: Option<SystemTime>,
    made: EntryRef,
}

/// The files one plan encrypted, filled by its steps as each ends.
#[derive(Debug)]
pub struct Originals {
    /// What the toast's button names it by.
    plan: u64,
    /// How many files it encrypts.
    of: usize,
    done: Mutex<Vec<Original>>,
}

/// The last plans' originals.
#[derive(Default)]
pub struct Offered(Mutex<VecDeque<Arc<Originals>>>);

/// The originals of the plan a step is of: none for one asked from
/// elsewhere than the window, or read back from the journal. No part of
/// what the step is.
#[derive(Clone, Debug, Default)]
pub struct Shared(Option<Arc<Originals>>);

impl PartialEq for Shared {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Shared {
    /// The file at `src`, which `meta` said it was before it was read, is
    /// encrypted as `made`: said, and its removal offered, with the plan's
    /// end.
    pub fn encrypted(&self, src: &Path, meta: &std::fs::Metadata, made: &Path, ctx: &StepContext) {
        // A link's file is elsewhere: moving the link would hide nothing.
        let Some(originals) = self.0.as_ref().filter(|_| !src.is_symlink()) else {
            return;
        };
        let (Some(entry), Some(made)) = (EntryRef::from_path(src), EntryRef::from_path(made))
        else {
            return;
        };
        {
            let mut done = originals.done.lock();
            // Done again, by a retry or a redo.
            done.retain(|original| original.entry.path != entry.path);
            done.push(Original {
                entry,
                len: meta.len(),
                modified: meta.modified().ok(),
                made,
            });
        }
        ctx.say(words!(
            encryption_original_readable = "{ $count ->
                [one] The original stays readable, in the Trash too until it is emptied.
               *[other] The originals stay readable, in the Trash too until it is emptied.
            }",
            count = originals.of,
            note = "Said after what an Encrypt did, beside a button that moves the original files to the Trash. it: the Trash."
        ));
        ctx.offer(NotifyAction {
            label: words!(
                encryption_trash_originals_button = "{ $count ->
                    [one] Move Original to Trash
                   *[other] Move Originals to Trash
                }",
                count = originals.of,
                note = "A button beside Undo, once files were encrypted: moves the original files to the Trash."
            ),
            command: Invocation::with_args(
                "encryption.trash_originals",
                &serde_json::json!({ "plan": originals.plan }),
            ),
            answers: true,
        });
    }
}

impl Original {
    /// Why it is not moved: it is no longer what was encrypted, or what
    /// was encrypted is no longer there.
    fn refused(&self) -> Option<Words> {
        let as_read = || {
            let meta = std::fs::symlink_metadata(self.entry.resolve().ok()?).ok()?;
            Some(meta.is_file() && meta.len() == self.len && meta.modified().ok() == self.modified)
        };
        if as_read() != Some(true) {
            return Some(words!(
                encryption_original_changed =
                    "{ $name } changed since it was encrypted: nothing was moved",
                name = Name::of(&self.entry.path),
                note = "Why Move Original to Trash did nothing: the file was saved, moved or replaced since."
            ));
        }
        self.made.resolve().err().map(|_| {
            words!(
                encryption_original_alone = "The encrypted copy of { $name } is no longer there: nothing was moved",
                name = Name::of(&self.entry.path),
                note = "Why Move Original to Trash did nothing: the original is all there is. name: the original's."
            )
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct TrashArgs {
    /// Which Encrypt, as its toast's button names it.
    plan: u64,
}

impl Offered {
    /// The originals of a plan that encrypts `of` files, as it is made;
    /// none where no window asks it.
    pub fn of_plan(&self, of: usize) -> Shared {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if skwir_core::permissions::from_elsewhere() {
            return Shared::default();
        }
        let originals = Arc::new(Originals {
            plan: NEXT.fetch_add(1, Ordering::Relaxed),
            of,
            done: Mutex::default(),
        });
        let mut kept = self.0.lock();
        if kept.len() == KEPT {
            kept.pop_front();
        }
        kept.push_back(Arc::clone(&originals));
        Shared(Some(originals))
    }

    /// `encryption.trash_originals`: the Trash's own plan, of all of them
    /// or of none.
    fn trash(&self, args: &TrashArgs, app: &App) -> anyhow::Result<Outcome> {
        let originals = {
            let kept = self.0.lock();
            kept.iter().find(|o| o.plan == args.plan).cloned()
        };
        let done = originals.map(|o| o.done.lock().clone()).unwrap_or_default();
        anyhow::ensure!(
            !done.is_empty(),
            words!(
                encryption_originals_unknown = "What was encrypted is no longer known: move the originals to the Trash yourself",
                note = "Why Move Original to Trash did nothing: too much was encrypted since."
            )
        );
        if let Some(why) = done.iter().find_map(Original::refused) {
            anyhow::bail!(why);
        }
        let entries: Vec<_> = done
            .into_iter()
            .map(|original| skwir_core::op::EntryArg::from(original.entry))
            .collect();
        app.dispatch(&Invocation::with_args(
            "trash",
            &serde_json::json!({ "entries": entries }),
        ))
    }
}

pub fn register(app: &App, offered: &Arc<Offered>) {
    let this = Arc::clone(offered);
    let trashes = app.commands.register::<TrashArgs, _>(
        ID,
        Topic::Files,
        "encryption.trash_originals",
        words!(encryption_trash_originals = "Move encrypted files' originals to the Trash"),
        words!(
            encryption_trash_originals_description = "Move to the Trash the files an Encrypt encrypted, while they are what it read and their encrypted copies are there: its toast's button (plan)",
            note = "Read by whoever lists the commands."
        ),
        move |args, app| this.trash(&args, app),
    );
    // The toast's alone.
    trashes.never_from_elsewhere();
    trashes.plans();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;
    use skwir_core::op::{ExecEvent, Plan};
    use skwir_core::permissions::{Privacy, as_agent};

    use super::*;
    use crate::steps::tests::{fixture, plan_of};

    /// Encrypt `files`: what the plan's end says, and the button it offers.
    fn encrypt(app: &App, files: &[PathBuf]) -> (Vec<String>, Vec<NotifyAction>) {
        let args = json!({ "entries": files, "me": true, "tool": "age" });
        ended(app, &plan_of(app, "encryption.encrypt", &args))
    }

    fn ended(app: &App, plan: &Plan) -> (Vec<String>, Vec<NotifyAction>) {
        app.executor.execute_blocking(plan, app.lifetime());
        app.executor
            .events()
            .try_iter()
            .find_map(|event| match event {
                ExecEvent::Finished {
                    plan: ended,
                    said,
                    offers,
                    ..
                } if ended == plan.id => Some((said.iter().map(Words::english).collect(), offers)),
                _ => None,
            })
            .expect("it ended")
    }

    fn files(work: &Path, names: &[&str]) -> Vec<PathBuf> {
        let file = |name: &&str| {
            let path = work.join(name);
            std::fs::write(&path, name).unwrap();
            path
        };
        names.iter().map(file).collect()
    }

    /// One file, then several: said once and offered once a plan, the
    /// button moving to the Trash the originals alone, which Undo brings
    /// back.
    #[test]
    fn the_originals_are_offered_to_the_trash() {
        let Some((_dir, app, work)) = fixture() else {
            return;
        };
        let one = files(&work, &["l'été.txt"]);
        let (said, offers) = encrypt(&app, &one);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("The original stays readable"),
            "{said:?}"
        );
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].label.english(), "Move Original to Trash");
        assert!(one[0].is_file(), "nothing moves unasked");

        let several = files(&work, &["a.txt", "b.txt"]);
        let (said, offers) = encrypt(&app, &several);
        assert_eq!((said.len(), offers.len()), (1, 1));
        assert_eq!(offers[0].label.english(), "Move Originals to Trash");
        let Ok(Outcome::Plan(trash)) = app.dispatch(&offers[0].command) else {
            panic!("a plan");
        };
        assert_eq!(trash.steps.len(), 2);
        let done = app.executor.execute_blocking(&trash, app.lifetime());
        assert!(done.error.is_none(), "{:?}", done.error);
        assert!(several.iter().all(|file| !file.exists()));
        assert!(one[0].is_file() && work.join("a.txt.age").is_file());
        let undone = app.executor.undo_blocking(app.lifetime()).unwrap();
        assert!(undone.error.is_none(), "{:?}", undone.error);
        assert!(several.iter().all(|file| file.is_file()));
    }

    /// An original saved since, or whose encrypted copy is gone, stays, and
    /// so do the others of its plan.
    #[test]
    fn an_original_changed_since_or_alone_stays() {
        let Some((_dir, app, work)) = fixture() else {
            return;
        };
        let both = files(&work, &["a.txt", "b.txt"]);
        let (_, offers) = encrypt(&app, &both);
        std::fs::write(&both[1], "b.txt, and what was never encrypted").unwrap();
        let why = app.dispatch(&offers[0].command).unwrap_err();
        let why = Words::of_error(why).english();
        assert!(why.contains("b.txt") && why.contains("changed"), "{why}");

        let one = files(&work, &["c.txt"]);
        let (_, offers) = encrypt(&app, &one);
        std::fs::remove_file(work.join("c.txt.age")).unwrap();
        let why = app.dispatch(&offers[0].command).unwrap_err();
        let why = Words::of_error(why).english();
        assert!(why.contains("no longer there"), "{why}");
        assert!(both.iter().chain(&one).all(|file| file.is_file()));
    }

    /// What a plan left out was not encrypted: its original is not among
    /// those moved. An agent's plan says and offers nothing.
    #[test]
    fn only_what_was_encrypted_is_offered_and_never_to_an_agent() {
        let Some((_dir, app, work)) = fixture() else {
            return;
        };
        let both = files(&work, &["a.txt", "b.txt"]);
        std::fs::write(work.join("a.txt.age"), "another").unwrap();
        let (_, offers) = encrypt(&app, &both);
        if let Some(offer) = offers.first() {
            let Ok(Outcome::Plan(trash)) = app.dispatch(&offer.command) else {
                panic!("a plan");
            };
            assert_eq!(trash.steps.len(), 1, "b.txt alone");
        }

        let one = files(&work, &["c.txt"]);
        let args = json!({ "entries": one, "me": true, "tool": "age" });
        let plan = as_agent(Privacy::default(), || {
            plan_of(&app, "encryption.encrypt", &args)
        });
        let (said, offers) = ended(&app, &plan);
        assert!(work.join("c.txt.age").is_file());
        assert!(said.is_empty() && offers.is_empty(), "{said:?}");
    }
}
