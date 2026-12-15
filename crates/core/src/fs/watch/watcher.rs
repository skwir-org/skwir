//! A watcher of notify's, its every watch kept (`kept`): what a plugin
//! follows (`Settled`: Git's folders, the trashes, the places, a remote's
//! sources; Usage's tree) is let go of where a drive is to be removed, or
//! below a folder a step of Skwir's moves, and watched again after, as a
//! folder shown is (ADR-149, amended 2026-12-15). Windows' watch holds the
//! folder it watches open, which refuses both. Its paths are told as each
//! watch was asked for, wherever a step put its folder since.
//!
//! notify's watchers are made here alone (`clippy.toml`).

use std::path::Path;
#[cfg(any(not(target_os = "linux"), test))]
use std::path::PathBuf;
#[cfg(any(not(target_os = "linux"), test))]
use std::sync::Arc;

#[cfg(any(not(target_os = "linux"), test))]
use parking_lot::Mutex;

#[cfg(any(not(target_os = "linux"), test))]
use super::kept::{Kept, Live, Start};
#[cfg(any(not(target_os = "linux"), test))]
use super::{Changes, Deliver, WatchHandle};
#[cfg(any(not(target_os = "linux"), test))]
use crate::cancel::CancelToken;

/// A watcher of notify's whose watches hold nothing where something must
/// be let go of: on Linux, the system's (inotify holds nothing); elsewhere
/// each watch kept by its volume and folder (`kept`), let go of where a
/// drive is to be removed or a step of Skwir's moves a folder above it,
/// and watched again after, told a rescan (`Flag::Rescan`), or that its
/// folder went (`Remove`, with a rescan) where it cannot be. What it tells
/// names each path as its watch was asked for. Every watcher of notify's
/// in Skwir is one (`clippy.toml`).
pub struct KeptWatcher {
    #[cfg(target_os = "linux")]
    system: notify::RecommendedWatcher,
    #[cfg(not(target_os = "linux"))]
    watches: Watches,
}

impl KeptWatcher {
    /// A watcher telling `handler`, as notify's are made.
    ///
    /// # Errors
    /// Where the system gives no watcher.
    pub fn new<F: notify::EventHandler>(
        handler: F,
        config: notify::Config,
    ) -> notify::Result<Self> {
        #[cfg(target_os = "linux")]
        {
            // Linux's watches hold nothing: the system's, as it is.
            #[allow(clippy::disallowed_methods)]
            let system = <notify::RecommendedWatcher as notify::Watcher>::new(handler, config)?;
            Ok(KeptWatcher { system })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let kept = Arc::clone(super::imp::kept());
            Ok(KeptWatcher {
                watches: Watches::new(kept, handler, config)?,
            })
        }
    }
}

impl notify::Watcher for KeptWatcher {
    fn new<F: notify::EventHandler>(handler: F, config: notify::Config) -> notify::Result<Self> {
        KeptWatcher::new(handler, config)
    }

    fn watch(&mut self, path: &Path, mode: notify::RecursiveMode) -> notify::Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.system.watch(path, mode)
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.watches.watch(path, mode)
        }
    }

    fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        #[cfg(target_os = "linux")]
        {
            self.system.unwatch(path)
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.watches.unwatch(path)
        }
    }

    fn kind() -> notify::WatcherKind {
        <notify::RecommendedWatcher as notify::Watcher>::kind()
    }
}

/// The watches of a watcher of notify's, each kept (`kept`): Windows' and a
/// Mac's, and Linux's in tests.
#[cfg(any(not(target_os = "linux"), test))]
pub(super) struct Watches {
    kept: Arc<Kept>,
    shared: Arc<Shared>,
    /// Each watch, by the path it was asked for.
    handles: crate::hashing::Map<PathBuf, (notify::RecursiveMode, WatchHandle)>,
    /// Cancelled as it drops: nothing more is told.
    cancel: CancelToken,
}

/// What every watch of one watcher shares.
#[cfg(any(not(target_os = "linux"), test))]
struct Shared {
    /// The system's watcher, each watch's folder watched in it where it is
    /// now.
    system: Mutex<notify::RecommendedWatcher>,
    told: Arc<Told>,
}

/// What tells the watcher's handler.
#[cfg(any(not(target_os = "linux"), test))]
struct Told {
    /// Where each watch's folder is watched now (and, on a Mac, as its
    /// system resolves it, which `FSEvents` names), by the path it was
    /// asked for, and its watch's own token, cancelled as it is let go of.
    asked: Mutex<crate::hashing::Map<PathBuf, (PathBuf, CancelToken)>>,
    handler: Mutex<Box<dyn notify::EventHandler>>,
}

#[cfg(any(not(target_os = "linux"), test))]
impl Told {
    /// An event of the system's, each path named as its watch was asked
    /// for; told only where a watch is not let go of.
    fn event(&self, event: notify::Result<notify::Event>) {
        let event = match event {
            Ok(mut event) if !event.paths.is_empty() => {
                let paths: Vec<PathBuf> = {
                    let asked = self.asked.lock();
                    event
                        .paths
                        .iter()
                        .filter_map(|path| as_asked(&asked, path))
                        .collect()
                };
                // Of watches let go of, or never this watcher's.
                if paths.is_empty() {
                    return;
                }
                event.paths = paths;
                Ok(event)
            }
            other => other,
        };
        self.handler.lock().handle_event(event);
    }
}

/// `path`, told by a watch of the folder at or above it, as that watch was
/// asked for; `None` where no watch not let go of tells it.
#[cfg(any(not(target_os = "linux"), test))]
fn as_asked(
    asked: &crate::hashing::Map<PathBuf, (PathBuf, CancelToken)>,
    path: &Path,
) -> Option<PathBuf> {
    path.ancestors().find_map(|at| {
        let (to, own) = asked.get(at)?;
        if own.is_cancelled() {
            return None;
        }
        let below = path.strip_prefix(at).ok()?;
        Some(if below.as_os_str().is_empty() {
            to.clone()
        } else {
            to.join(below)
        })
    })
}

/// A watch of the system's watcher: dropped, its folder is let go of (on
/// Windows, its handle closed before `unwatch` returns), then `ended`.
#[cfg(any(not(target_os = "linux"), test))]
struct Unwatch {
    shared: Arc<Shared>,
    /// Where it is watched.
    dir: PathBuf,
    /// The spellings its events are found by ([`Told::asked`]).
    spellings: Vec<PathBuf>,
    _ends: crossbeam_channel::Sender<()>,
}

#[cfg(any(not(target_os = "linux"), test))]
impl Drop for Unwatch {
    fn drop(&mut self) {
        use notify::Watcher as _;
        let _ = self.shared.system.lock().unwatch(&self.dir);
        let mut asked = self.shared.told.asked.lock();
        for spelling in &self.spellings {
            asked.remove(spelling);
        }
    }
}

#[cfg(any(not(target_os = "linux"), test))]
impl Watches {
    pub(super) fn new<F: notify::EventHandler>(
        kept: Arc<Kept>,
        handler: F,
        config: notify::Config,
    ) -> notify::Result<Self> {
        let told = Arc::new(Told {
            asked: Mutex::default(),
            handler: Mutex::new(Box::new(handler)),
        });
        let into = Arc::clone(&told);
        // The one place a watcher of notify's is made for what a plugin
        // follows: each watch is kept, let go of where it must be.
        #[allow(clippy::disallowed_methods)]
        let system = <notify::RecommendedWatcher as notify::Watcher>::new(
            move |event: notify::Result<notify::Event>| into.event(event),
            config,
        )?;
        Ok(Watches {
            kept,
            shared: Arc::new(Shared {
                system: Mutex::new(system),
                told,
            }),
            handles: crate::hashing::Map::default(),
            cancel: CancelToken::new(),
        })
    }

    /// Watch `path`, kept: one watched already is watched as asked now.
    pub(super) fn watch(&mut self, path: &Path, mode: notify::RecursiveMode) -> notify::Result<()> {
        if self.handles.get(path).is_some_and(|(was, _)| *was == mode) {
            return Ok(());
        }
        self.handles.remove(path);
        let start = self.start(path, mode);
        let deliver = self.deliver(path);
        let handle = self
            .kept
            .watch_with(
                start,
                path,
                std::time::Duration::ZERO,
                &self.cancel,
                deliver,
            )
            .map_err(as_notify)?;
        self.handles.insert(path.to_path_buf(), (mode, handle));
        Ok(())
    }

    pub(super) fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        match self.handles.remove(path) {
            Some(_) => Ok(()),
            None => Err(notify::Error::watch_not_found().add_path(path.to_path_buf())),
        }
    }

    /// How a watch asked for at `asked` is made where its folder is (`dir`):
    /// in the system's watcher, its events found by where it is.
    fn start(&self, asked: &Path, mode: notify::RecursiveMode) -> Start {
        let shared = Arc::clone(&self.shared);
        let asked = asked.to_path_buf();
        Arc::new(
            move |dir: &Path, _: std::time::Duration, own: &CancelToken, _: &Deliver| {
                use notify::Watcher as _;
                #[allow(unused_mut)]
                let mut spellings = vec![dir.to_path_buf()];
                // `FSEvents` names the path its system resolves.
                #[cfg(target_os = "macos")]
                if let Ok(resolved) = crate::os_path::canonical(dir)
                    && resolved != dir
                {
                    spellings.push(resolved);
                }
                {
                    let mut known = shared.told.asked.lock();
                    for spelling in &spellings {
                        known.insert(spelling.clone(), (asked.clone(), own.clone()));
                    }
                }
                let (ends, ended) = crossbeam_channel::bounded(0);
                let unwatch = Unwatch {
                    shared: Arc::clone(&shared),
                    dir: dir.to_path_buf(),
                    spellings,
                    _ends: ends,
                };
                // Its spellings known first: what it tells at once is found.
                let watched = shared.system.lock().watch(dir, mode);
                if let Err(error) = watched {
                    drop(unwatch);
                    return Err(std::io::Error::other(error));
                }
                Ok(Live {
                    watch: Box::new(unwatch),
                    ended,
                })
            },
        )
    }

    /// What the watch asked for at `asked` is told by what keeps it: read
    /// its folder again (watched again after it was let go of), or its
    /// folder went (not there to be watched again); each as a rescan of
    /// `asked`, a `Remove` where it went.
    fn deliver(&self, asked: &Path) -> Deliver {
        let told = Arc::clone(&self.shared.told);
        let asked = asked.to_path_buf();
        Arc::new(move |changes: Changes| {
            if !changes.rescan && !changes.deleted {
                return;
            }
            let kind = if changes.deleted {
                notify::EventKind::Remove(notify::event::RemoveKind::Folder)
            } else {
                notify::EventKind::Other
            };
            let event = notify::Event::new(kind)
                .add_path(asked.clone())
                .set_flag(notify::event::Flag::Rescan);
            told.handler.lock().handle_event(Ok(event));
        })
    }
}

#[cfg(any(not(target_os = "linux"), test))]
impl Drop for Watches {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.handles.clear();
    }
}

/// The error a watch's start gave, as notify's.
#[cfg(any(not(target_os = "linux"), test))]
fn as_notify(error: std::io::Error) -> notify::Error {
    error
        .downcast::<notify::Error>()
        .unwrap_or_else(notify::Error::io)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use parking_lot::Mutex;

    use super::Watches;
    use crate::fs::watch::kept::{Kept, Live};

    /// What the watcher told, by the paths it named.
    type Heard = Arc<Mutex<Vec<notify::Event>>>;

    fn heard_until(heard: &Heard, what: &str, found: impl Fn(&notify::Event) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !heard.lock().iter().any(&found) {
            assert!(Instant::now() < deadline, "{what}: {:?}", heard.lock());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn no_start(
        _: &Path,
        _: Duration,
        _: &crate::cancel::CancelToken,
        _: &crate::fs::watch::Deliver,
    ) -> std::io::Result<Live> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    /// A watcher's watch kept: let go of below a folder a step moves, it
    /// tells nothing; watched again where the step put its folder, it says
    /// to read it again, then tells what changes there by the path it was
    /// asked for. Let go of where its folder went, it says so.
    #[test]
    fn a_watchers_watch_is_let_go_of_and_told_by_the_path_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let above = tmp.path().join("it's above, été");
        let dir = above.join("followed");
        std::fs::create_dir_all(&dir).unwrap();
        let kept = Kept::new(no_start, |_| None);
        let heard: Heard = Arc::default();
        let into = Arc::clone(&heard);
        let mut watches = Watches::new(
            Arc::clone(&kept),
            move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    into.lock().push(event);
                }
            },
            notify::Config::default(),
        )
        .unwrap();
        watches
            .watch(&dir, notify::RecursiveMode::NonRecursive)
            .unwrap();
        let compared = |path: &Path| crate::os_path::as_compared(path).into_owned();
        assert!(kept.any_below(&compared(&above)));
        std::fs::write(dir.join("first"), b"1").unwrap();
        heard_until(&heard, "told", |e| e.paths == [dir.join("first")]);

        let (away, all) =
            kept.let_go_below(&[compared(&above)], Instant::now() + Duration::from_secs(5));
        assert!(all);
        assert_eq!(kept.live_below(&above), 0);
        heard.lock().clear();
        std::fs::write(dir.join("unheard"), b"1").unwrap();
        let renamed = tmp.path().join("renamed, été");
        std::fs::rename(&above, &renamed).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(heard.lock().is_empty(), "nothing told while let go of");
        kept.take_up_below(away, |was| {
            Some(renamed.join(was.strip_prefix(&above).unwrap()))
        });
        heard_until(&heard, "read again", |e| {
            e.need_rescan() && e.paths == [dir.clone()]
        });
        std::fs::write(renamed.join("followed").join("then"), b"1").unwrap();
        heard_until(&heard, "told by the path asked", |e| {
            e.paths == [dir.join("then")]
        });

        // Gone where it was: said so.
        heard.lock().clear();
        let (away, _) = kept.let_go_below(
            &[compared(&renamed)],
            Instant::now() + Duration::from_secs(5),
        );
        std::fs::remove_dir_all(&renamed).unwrap();
        kept.take_up_below(away, |_| None);
        heard_until(&heard, "gone", |e| {
            e.need_rescan()
                && matches!(e.kind, notify::EventKind::Remove(_))
                && e.paths == [dir.clone()]
        });
        assert!(watches.unwatch(&dir).is_ok());
        assert!(
            !kept.any_below(&compared(tmp.path())),
            "none kept once unwatched"
        );
        assert!(watches.unwatch(&dir).is_err(), "not watched");
    }
}
