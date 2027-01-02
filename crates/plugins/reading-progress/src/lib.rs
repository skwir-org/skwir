//! Remembers how far each document was read in Skwir's own reader (issue
//! #90), from one run to the next: the reader opens it there again, and the
//! views show how far with a thin bar.
//!
//! What is known is core's, in memory (`skwir_core::reading_progress`);
//! this keeps it in a file of its own beside `state.toml`, never in the
//! cache, which may be deleted. Several programs may keep it at once (a
//! window, `skwir view`): each writes what it changed over the file as it
//! stands, and reads it again when a window comes to the front.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime};

use anyhow::Context;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::fs::file;
use skwir_core::plugin::{Group, Plugin};
use skwir_core::reading_progress::{Known, Read, Reading};
use skwir_core::scheduler::{Priority, wait_releasing};
use skwir_core::words;
use skwir_core::words::Words;

const ID: &str = "reading-progress";
/// Beside `state.toml`.
const FILE: &str = "reading-progress.toml";
/// The documents remembered: past it, those left longest ago go.
const MOST: usize = 2_000;
/// The largest file read: many times what `MOST` documents take.
const LARGEST: u64 = 8 << 20;
/// How long a page turned waits to be written down, with those turned
/// meanwhile: a book leafed through writes the file once.
const PACE: Duration = Duration::from_secs(3);

/// The file: each document by what it is known by (`Known::to_kept`).
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    read: BTreeMap<String, Read>,
}

/// What is known, and the file it is kept in.
struct Keeper {
    /// None where the program keeps no state: for this run alone.
    file: Option<PathBuf>,
    reading: Arc<Reading>,
    /// A save is on its way (`PACE`).
    waits: AtomicBool,
    /// When the file read or written last was changed; held while it is
    /// read or written, one at a time.
    seen: Mutex<Option<SystemTime>>,
}

impl Keeper {
    fn new(file: Option<PathBuf>, app: Weak<App>) -> Arc<Keeper> {
        Arc::new_cyclic(|me: &Weak<Keeper>| {
            let held = {
                let me = me.clone();
                move || Some((me.upgrade()?, app.upgrade()?))
            };
            let held_too = held.clone();
            Keeper {
                file,
                reading: Arc::new(Reading::new(
                    move || {
                        if let Some((keeper, app)) = held() {
                            keeper.load(&app);
                        }
                    },
                    move || {
                        if let Some((keeper, app)) = held_too() {
                            keeper.save_soon(&app);
                        }
                    },
                )),
                waits: AtomicBool::default(),
                seen: Mutex::default(),
            }
        })
    }

    /// Write down what changed once `PACE` has gone by, on a worker.
    fn save_soon(self: &Arc<Self>, app: &App) {
        if self.file.is_none() || self.waits.swap(true, Ordering::AcqRel) {
            return;
        }
        let (keeper, weak, lifetime) = (Arc::downgrade(self), app.weak(), app.lifetime().child());
        let waiting = std::thread::Builder::new()
            .name("skwir-reading".into())
            .spawn(move || {
                // Ending, Skwir saves it itself (`on_quit`).
                if wait_releasing(&lifetime, PACE) {
                    return;
                }
                let (Some(keeper), Some(app)) = (keeper.upgrade(), weak.upgrade()) else {
                    return;
                };
                app.scheduler
                    .spawn(Priority::Background, "reading.save", lifetime, move || {
                        keeper.waits.store(false, Ordering::Release);
                        keeper.save();
                    });
            });
        if let Err(error) = waiting {
            tracing::warn!("how far documents were read waits to be saved: {error}");
            self.waits.store(false, Ordering::Release);
        }
    }

    /// Write down what changed, over the file as it stands.
    fn save(&self) {
        let Some(path) = &self.file else { return };
        let mut seen = self.seen.lock();
        let unsaved = self.reading.take_unsaved();
        if unsaved.is_empty() {
            return;
        }
        match write(path, &unsaved) {
            Ok(read) => {
                self.reading.replace(read);
                *seen = changed_at(path);
            }
            Err(error) => {
                tracing::warn!("cannot save how far documents were read: {error:#}");
                self.reading.put_back(unsaved);
            }
        }
    }

    /// Take in what the file says, where it changed since it was last seen:
    /// the views show it then.
    fn load(&self, app: &App) {
        let Some(path) = &self.file else { return };
        let mut seen = self.seen.lock();
        let now = changed_at(path);
        if now.is_none() || *seen == now {
            return;
        }
        // Seen, though it does not read: said once.
        *seen = now;
        match read(path) {
            Ok(kept) => self.reading.replace(kept),
            Err(error) => {
                tracing::warn!("cannot read how far documents were read: {error:#}");
                return;
            }
        }
        drop(seen);
        app.wake();
    }
}

fn changed_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// What the file says: nothing where there is none.
fn read(path: &Path) -> anyhow::Result<HashMap<Known, Read>> {
    let text = match file::read_regular_text(path, LARGEST) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error.into()),
    };
    let kept: Kept = toml::from_str(&text)?;
    Ok(kept
        .read
        .into_iter()
        .filter_map(|(known, read)| Some((Known::from_kept(&known)?, read)))
        .collect())
}

/// Write `unsaved` over what the file says now: all it says then. One that
/// does not read is set aside, never written over.
fn write(
    path: &Path,
    unsaved: &HashMap<Known, Option<Read>>,
) -> anyhow::Result<HashMap<Known, Read>> {
    let folder = path.parent().context("no folder to keep it in")?;
    std::fs::create_dir_all(folder)?;
    let mut all = match read(path) {
        Ok(all) => all,
        Err(error) => {
            tracing::warn!("{} set aside: {error:#}", path.display());
            std::fs::rename(path, path.with_extension("toml.broken"))?;
            HashMap::new()
        }
    };
    for (known, left) in unsaved {
        match left {
            Some(read) => all.insert(known.clone(), *read),
            None => all.remove(known),
        };
    }
    if all.len() > MOST {
        let mut newest: Vec<(Known, Read)> = all.into_iter().collect();
        newest.select_nth_unstable_by_key(MOST, |(_, read)| std::cmp::Reverse(read.at));
        newest.truncate(MOST);
        all = newest.into_iter().collect();
    }
    let kept = Kept {
        read: all
            .iter()
            .filter_map(|(known, read)| Some((known.to_kept()?, *read)))
            .collect(),
    };
    let mut staged = tempfile::NamedTempFile::new_in(folder)?;
    staged.write_all(toml::to_string(&kept)?.as_bytes())?;
    staged.as_file().sync_all()?;
    file::take_place(staged, path)?;
    Ok(all)
}

/// Remembers how far each document was read in Skwir's reader.
#[derive(Default)]
pub struct ReadingProgressPlugin {
    keeper: Mutex<Option<Arc<Keeper>>>,
}

impl ReadingProgressPlugin {
    fn keeper(&self) -> Option<Arc<Keeper>> {
        self.keeper.lock().clone()
    }
}

impl Plugin for ReadingProgressPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(reading_progress_title = "Reading progress")
    }

    fn description(&self) -> Words {
        words!(
            reading_progress_description = "Opens a document at the page you left it at, and shows how far you read it in the folder's views. Nothing is remembered of files on encrypted drives"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Documents)
    }

    fn for_viewer(&self) -> bool {
        true
    }

    fn register(&self, app: &App) {
        let file = app
            .settings
            .state_path()
            .map(|state| state.with_file_name(FILE));
        let keeper = Keeper::new(file, app.weak());
        app.registry.reading.add(ID, Arc::clone(&keeper.reading));
        *self.keeper.lock() = Some(Arc::clone(&keeper));
        self.on_looked_at(app);
    }

    /// What another of Skwir's programs noted meanwhile.
    fn on_looked_at(&self, app: &App) {
        let Some(keeper) = self.keeper() else { return };
        let weak = app.weak();
        app.scheduler.spawn(
            Priority::Normal,
            "reading.load",
            app.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade() {
                    keeper.load(&app);
                }
            },
        );
    }

    fn on_disable(&self, _app: &App) {
        if let Some(keeper) = self.keeper.lock().take() {
            keeper.save();
        }
    }

    fn on_quit(&self, _app: &App) {
        if let Some(keeper) = self.keeper() {
            keeper.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::entry::FileId;

    fn known(ino: u64) -> Known {
        Known::Numbered(FileId::new(1, ino))
    }

    fn left(page: u32, at: u64) -> Read {
        Read {
            page,
            pages: 100,
            at,
        }
    }

    /// Two programs at once: each writes what it changed, and neither loses
    /// what the other did.
    #[test]
    fn each_writes_over_what_the_other_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("state").join(FILE);
        write(&path, &[(known(1), Some(left(5, 1)))].into()).unwrap();
        write(&path, &[(known(2), Some(left(6, 2)))].into()).unwrap();
        let all = write(
            &path,
            &[(known(1), None), (known(3), Some(left(7, 3)))].into(),
        )
        .unwrap();
        assert_eq!(read(&path).unwrap(), all);
        let want = [(known(2), left(6, 2)), (known(3), left(7, 3))];
        assert_eq!(all, want.into());
    }

    #[test]
    fn those_left_longest_ago_go_first() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(FILE);
        let more = MOST as u64 + 3;
        let unsaved = (0..more).map(|n| (known(n), Some(left(2, n)))).collect();
        let all = write(&path, &unsaved).unwrap();
        assert_eq!(all.len(), MOST);
        assert!((0..3).all(|n| !all.contains_key(&known(n))));
    }

    /// From one run to the next, and turned off meanwhile: what was read is
    /// there again once it is on.
    #[test]
    fn what_was_read_outlives_the_run() {
        let tmp = tempfile::tempdir().unwrap();
        let book = tmp.path().join("it's a book.pdf");
        std::fs::write(&book, "1").unwrap();
        let start = |run: &str| {
            let app = App::new(AppConfig {
                settings_path: Some(tmp.path().join(run).join("settings.toml")),
                state_path: Some(tmp.path().join("state").join("state.toml")),
                ..AppConfig::ephemeral(tmp.path().join(run))
            })
            .unwrap();
            app.plugins
                .add(Arc::new(ReadingProgressPlugin::default()), &app);
            app
        };
        let entry = skwir_core::fs::stat::stat_path(&book).unwrap();
        let page = |app: &App| Some(app.left_at(&entry, &book)?.page);

        let first = start("first");
        assert_eq!(page(&first), None);
        first.note_read(&entry, &book, 12, 40);
        assert!(first.plugins.set_enabled(ID, false, &first));
        assert_eq!(page(&first), None, "off, it says nothing");
        assert!(first.plugins.set_enabled(ID, true, &first));
        assert_eq!(page(&first), Some(12));

        // Another program, which reads on: the first sees it.
        let second = start("second");
        assert_eq!(page(&second), Some(12));
        second.note_read(&entry, &book, 15, 40);
        assert!(second.plugins.set_enabled(ID, false, &second));
        assert_eq!(page(&first), Some(15));
    }

    /// A file that does not read (another version's, cut short) is never
    /// written over.
    #[test]
    fn a_file_that_does_not_read_is_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(FILE);
        std::fs::write(&path, "read = 3").unwrap();
        write(&path, &[(known(1), Some(left(5, 1)))].into()).unwrap();
        assert_eq!(read(&path).unwrap().len(), 1);
        let aside = tmp.path().join("reading-progress.toml.broken");
        assert_eq!(std::fs::read_to_string(aside).unwrap(), "read = 3");
    }
}
