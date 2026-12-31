//! A new file with what it holds given at once: a picture or a text pasted
//! as a file (ADR-062, 10). Written in a staging folder and placed whole,
//! never over what is there, as a copy is; undone to the trash, or, where
//! its volume keeps none, removed while it is as it was made.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::builtin::{
    already_there, copy_buffered, name_of, no_folder_to_go_in, not_placed, refuse_new,
};
use super::context::moves_nothing;
use super::sys;
use super::{
    Change, CouldntExt as _, EntryRef, Made, MakeWords, Operation, ResolveError, StepContext,
    StepStatus, Trash, made_state, made_stays, remove_made,
};
use crate::os_path::PathArg;
use crate::words;
use crate::words::Words;

/// What a file is made to hold: bytes in memory alone, never part of a
/// step's data nor of what is logged of it (the clipboard is the user's).
#[derive(Clone, PartialEq, Eq)]
pub struct Content(Arc<[u8]>);

impl Content {
    pub fn new(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self(bytes.into())
    }
}

impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Content({} bytes)", self.0.len())
    }
}

/// Make the file `path` (its folder must exist) holding `content`, never
/// over what is there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WriteNew {
    #[serde(with = "crate::os_path")]
    #[schemars(with = "PathArg")]
    pub path: PathBuf,
    /// `None` in a step read back from its data, which never carries it:
    /// refused, saying so.
    #[serde(skip)]
    #[schemars(skip)]
    pub content: Option<Content>,
}

impl WriteNew {
    /// How many bytes it holds.
    fn size(&self) -> usize {
        self.content.as_ref().map_or(0, |content| content.0.len())
    }

    /// Whether the file at `path` holds what this step writes already.
    fn holds(&self, content: &Content) -> bool {
        let wanted = content.0.len() as u64;
        std::fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_file() && m.len() == wanted)
            && crate::fs::file::read_regular(&self.path, wanted)
                .is_ok_and(|there| *there == *content.0)
    }

    /// Write it in a staging folder of `dest_dir` and put it in place, as
    /// a copy is: a chunk at a time, counted and answering Cancel between
    /// two (`copy_buffered`), written through to a drive the user can
    /// unplug (its volume, names included, written out at the plan's end:
    /// `pace_through`), its name flushed where Windows may keep it.
    fn write(&self, content: &Content, dest_dir: &Path, ctx: &StepContext) -> anyhow::Result<()> {
        let couldnt = || not_placed(&self.path, dest_dir);
        let through = sys::written_through(dest_dir);
        let pace = if through {
            ctx.pace_through(dest_dir).couldnt(couldnt)?
        } else {
            Rc::new(super::pace::Pace::at_once())
        };
        let sends_later = !through && ctx.sends_later(dest_dir);
        let flush = sys::flushed_as_closed(dest_dir);
        let staging = ctx.stage(dest_dir).couldnt(couldnt)?;
        let made = staging.path().join("new");
        let written = (|| -> anyhow::Result<()> {
            let file = std::fs::File::create_new(&made)?;
            let mut writing = pace.writing(&file, 0);
            let mut buf = ctx.copy_buffer();
            copy_buffered(&mut &content.0[..], &mut &file, &mut buf, ctx, &mut |n| {
                writing.wrote(n, ctx)
            })?;
            writing.close(ctx)?;
            if flush {
                file.sync_all()?;
            }
            // Whole once closing it says so: a server's mount may send it
            // only then, and says there what was refused.
            sys::close(file)?;
            staging.place(&made, &self.path)?;
            if flush {
                sys::flush_names(&self.path)?;
            }
            Ok(())
        })()
        .couldnt(couldnt);
        // Whatever happened, the staging folder goes now. Should it stay, a
        // later run sweeps it.
        if let Err(error) = staging.remove() {
            tracing::warn!("a staging folder stays: {error}");
        }
        written?;
        if sends_later {
            ctx.written_later(dest_dir, [self.path.clone()]);
        }
        Ok(())
    }
}

/// Why a step read back from its data writes nothing.
fn no_content() -> Words {
    words!(
        op_write_new_no_content = "what it was to hold is no longer known",
        note = "Why a file pasted from the clipboard (a picture, a text) is not made: the action was read back from its record, which never keeps what the clipboard held. Begins in lower case: said after other words."
    )
}

impl super::Kind for WriteNew {
    const KIND: &'static str = "write_new";
}

impl super::Effect for WriteNew {
    fn footprint(&self, _: &super::footprint::Volumes) -> Option<super::footprint::Footprint> {
        Some(super::footprint::Footprint::default().settles_name(&self.path, true))
    }
    fn describe(&self) -> Change {
        Change::Create {
            path: self.path.clone(),
            directory: false,
            words: None,
        }
    }
    fn held(&self) -> usize {
        self.size()
    }
    fn writes(&self, _: &StepContext) -> Option<(PathBuf, u64)> {
        Some((self.path.parent()?.to_path_buf(), self.size() as u64))
    }
    fn check(&self, ctx: &StepContext) -> StepStatus {
        if let Some(refused) = refuse_new(&self.path) {
            return refused;
        }
        let conflict = |reason| StepStatus::Conflict { reason };
        let Some(content) = &self.content else {
            return conflict(no_content());
        };
        let Some(folder) = self.path.parent().filter(|p| ctx.is_folder(p)) else {
            return conflict(no_folder_to_go_in());
        };
        if !ctx.stages_in(folder) {
            return conflict(moves_nothing());
        }
        // As the plan's earlier steps leave it: one may put what is there
        // in the trash (Replace).
        if !ctx.exists(&self.path) {
            return StepStatus::Pending { reversible: true };
        }
        if self.holds(content) {
            StepStatus::AlreadyDone
        } else {
            conflict(already_there(&self.path))
        }
    }
    fn makes(&self, _: &StepContext) -> Option<Made> {
        Some(Made {
            target: self.path.clone(),
            from: self.path.clone(),
            inputs: Vec::new(),
            folder: false,
            size: Some(self.size() as u64),
            words: MakeWords {
                verb: words!(
                    op_write_new_button = "Paste",
                    note = "A button: makes the file pasted from the clipboard (a picture, a text), its name found taken."
                ),
                waiting: words!(
                    op_write_new_waiting = "Nothing is pasted until you choose.",
                    note = "Under the title of the question asking what becomes of the name a file pasted from the clipboard finds taken."
                ),
                cancelled: words!(
                    op_write_new_cancelled = "Cancelled: nothing was pasted",
                    note = "A file pasted from the clipboard found its name taken, asked what becomes of it, and the user cancelled it."
                ),
            },
        })
    }
    fn made_as(&self, name: OsString) -> Option<Box<dyn Operation>> {
        Some(Box::new(WriteNew {
            path: self.path.with_file_name(name),
            content: self.content.clone(),
        }))
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let content = self.content.as_ref().ok_or_else(no_content)?;
        let dest_dir = self.path.parent().ok_or_else(no_folder_to_go_in)?;
        self.write(content, dest_dir, ctx)?;
        let made = EntryRef::from_path(&self.path).ok_or_else(|| {
            words!(
                op_write_new_went_missing = "{ $name } went missing as it was made",
                name = name_of(&self.path),
                note = "Why a file was not pasted from the clipboard: it was gone as soon as it was made."
            )
        })?;
        if ctx.keeps_no_trash_for(&made) {
            return Ok(Some(Box::new(Unwrite {
                made_as: made_state(&self.path),
                entry: made,
                again: self.clone(),
            })));
        }
        // Undone to the trash, as a copy is: it may have been changed since,
        // and Redo puts it back as it was.
        Ok(Some(Box::new(Trash { entry: made })))
    }
}

/// Remove for good what [`WriteNew`] made where its volume keeps no trash,
/// only while it is as it was made: its undo there, whose redo writes it
/// again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Unwrite {
    pub entry: EntryRef,
    /// What it was once made ([`made_state`]); `None`: never removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_as: Option<String>,
    pub again: WriteNew,
}

impl Unwrite {
    fn stays(&self, at: &Path, ctx: &StepContext) -> Option<Words> {
        made_stays(at, &self.entry.path, self.made_as.as_deref(), &[], ctx)
    }
}

impl super::Kind for Unwrite {
    const KIND: &'static str = "unwrite";
}

impl super::Effect for Unwrite {
    fn footprint(&self, _: &super::footprint::Volumes) -> Option<super::footprint::Footprint> {
        Some(super::footprint::Footprint::default().made(&self.entry.path))
    }
    fn describe(&self) -> Change {
        Change::Remove {
            path: self.entry.path.clone(),
        }
    }
    fn held(&self) -> usize {
        self.again.size()
    }
    fn check(&self, ctx: &StepContext) -> StepStatus {
        match ctx.resolve(&self.entry) {
            Ok(at) => self
                .stays(&at, ctx)
                .map_or(StepStatus::Pending { reversible: true }, |reason| {
                    StepStatus::Conflict { reason }
                }),
            Err(ResolveError::Gone(_)) => StepStatus::AlreadyDone,
            Err(replaced) => StepStatus::Conflict {
                reason: replaced.words(),
            },
        }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let at = ctx.resolve(&self.entry)?;
        if let Some(why) = self.stays(&at, ctx) {
            return Err(why.into());
        }
        remove_made(&at, &self.entry.path, &[], ctx)?;
        Ok(Some(Box::new(self.again.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Effect as _;
    use super::{Content, StepContext, StepStatus, Unwrite, WriteNew};

    fn step(path: &std::path::Path, bytes: &[u8]) -> WriteNew {
        WriteNew {
            path: path.to_path_buf(),
            content: Some(Content::new(bytes)),
        }
    }

    /// The file is made whole with what it was given, its staging folder
    /// gone; made already, nothing is left to do; undone to the trash, it
    /// is not there any more.
    #[test]
    fn a_file_is_made_with_what_it_holds() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("it's “pasted” 1.png");
        let write = step(&path, b"\x89PNG\r\n\x00bytes");
        let ctx = StepContext::detached();
        assert_eq!(write.check(&ctx), StepStatus::Pending { reversible: true });
        let undo = write.apply(&ctx).unwrap().expect("an undo");
        assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG\r\n\x00bytes");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        assert_eq!(write.check(&ctx), StepStatus::AlreadyDone);
        assert_eq!(undo.kind(), "trash");
    }

    /// Cancelled, it stops between two chunks and leaves nothing: neither
    /// the file nor its staging folder.
    #[test]
    fn a_paste_cancelled_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("pasted.png");
        let write = step(&path, &vec![7; 3 << 20]);
        let cancel = crate::CancelToken::new();
        let ctx = StepContext::with_cancel(cancel.clone());
        assert_eq!(
            write.work(&ctx, Some(3 << 20)),
            3 << 20,
            "its bytes counted"
        );
        cancel.cancel();
        write.apply(&ctx).unwrap_err();
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    /// Never over what is there, whatever it is: refused before it runs,
    /// and by the placing itself where the name was taken in between.
    #[test]
    fn a_name_taken_is_never_written_over() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("notes.txt");
        std::fs::write(&path, b"mine").unwrap();
        let write = step(&path, b"text");
        let ctx = StepContext::detached();
        assert!(matches!(write.check(&ctx), StepStatus::Conflict { .. }));
        write.apply(&ctx).unwrap_err();
        assert_eq!(std::fs::read(&path).unwrap(), b"mine");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        let beside = write.made_as("notes (2).txt".into()).unwrap();
        beside.apply(&ctx).unwrap();
        assert_eq!(
            std::fs::read(tmp.path().join("notes (2).txt")).unwrap(),
            b"text"
        );
    }

    /// A camera or a phone takes only copies written straight onto it: a
    /// paste there is refused before it runs, saying so.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_paste_onto_a_phone_is_refused_before_it_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let phone = tmp.path().join("mtp:host=A_phone");
        std::fs::create_dir(&phone).unwrap();
        crate::fs::reach::pretend_camera(&phone);
        let write = step(&phone.join("pasted.txt"), b"text");
        let ctx = StepContext::detached();
        assert_eq!(
            write.check(&ctx),
            StepStatus::Conflict {
                reason: super::moves_nothing()
            }
        );
        write.apply(&ctx).unwrap_err();
        assert_eq!(std::fs::read_dir(&phone).unwrap().count(), 0);
    }

    /// Its data and what is logged of it never say what it holds, so one
    /// read back is refused and makes nothing.
    #[test]
    fn what_it_holds_is_in_memory_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let write = step(&tmp.path().join("secret.txt"), b"hunter2 hunter2");
        let data = serde_json::to_string(&write).unwrap();
        assert!(
            !data.contains("hunter2") && !data.contains("content"),
            "{data}"
        );
        assert!(!format!("{write:?}").contains("104, 117"), "{write:?}");
        assert!(format!("{write:?}").contains("15 bytes"), "{write:?}");
        let back: WriteNew = serde_json::from_str(&data).unwrap();
        let ctx = StepContext::detached();
        assert!(matches!(back.check(&ctx), StepStatus::Conflict { .. }));
        back.apply(&ctx).unwrap_err();
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    /// Where no trash is kept, its undo removes it only while it is as it
    /// was made, and its redo writes it again.
    #[test]
    fn where_no_trash_is_kept_it_is_removed_only_as_it_was_made() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("pasted.txt");
        let write = step(&path, b"one");
        let ctx = StepContext::detached();
        write.apply(&ctx).unwrap();
        let undo = Unwrite {
            entry: super::EntryRef::from_path(&path).unwrap(),
            made_as: super::made_state(&path),
            again: write,
        };
        let redo = undo.apply(&ctx).unwrap().expect("a redo");
        assert!(!path.exists());
        redo.apply(&ctx).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        std::fs::write(&path, b"one, and what I added").unwrap();
        let undo = Unwrite {
            entry: super::EntryRef::from_path(&path).unwrap(),
            ..undo
        };
        assert!(matches!(undo.check(&ctx), StepStatus::Conflict { .. }));
        undo.apply(&ctx).unwrap_err();
        assert!(path.exists(), "what was written since stays");
    }
}
