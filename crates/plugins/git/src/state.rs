//! The files' Git state in the views (ADR-134): what a folder's files are
//! to their repository, read by the helper (`git::status`) for the pane
//! that shows the folder (`vcs::StatesProvider`). Each repository asked of
//! has its git folder followed while a pane shows an answer of it
//! (`vcs::Hold`), so a commit, a `git add`, a checkout or a merge made
//! elsewhere (a terminal, an editor) is told (`generation`); what changes
//! below a folder shown has no watch of its own, and is asked again when a
//! window comes to the front (`looked_at`).
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use skwir_core::scheduler::{Priority, Scheduler};
use skwir_core::vcs::{Answer, Hold, StatesProvider};
use skwir_core::{App, CancelToken};
use skwir_platform::git::{self, Repo};

/// The setting: whether the views show the files' Git state.
pub const SHOWN: &str = "git.states";
/// The provider's id.
pub const ID: &str = "git.states";
/// How long a repository's changes settle before they are told: a commit
/// writes its index, its reference and its log one after the other.
const SETTLE: Duration = Duration::from_millis(300);
/// The names in a git folder (or its `logs`) whose change says the files'
/// state may have: the index, where `HEAD` is, the references packed, a
/// merge or a pick under way.
const TOLD: [&str; 6] = [
    "index",
    "HEAD",
    "packed-refs",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
];

/// What the watcher's thread and the provider share: each repository's
/// generation by its key, the folders followed by the key they tell, and
/// the generation every answer moves with.
#[derive(Default)]
struct Shared {
    generations: Mutex<HashMap<u64, u64>>,
    folders: Mutex<HashMap<PathBuf, u64>>,
    changed: Mutex<HashSet<u64>>,
    everyone: AtomicU64,
}

/// A repository followed: its key, the folders watched for it, and what
/// the answers of it the panes keep hold ([`Shown`]).
struct Followed {
    key: u64,
    watched: Vec<PathBuf>,
    shown: Weak<Shown>,
}

/// The repositories followed, each while a pane shows an answer of it
/// (ADR-134, amended 2026-12-15): following one no pane shows buys
/// nothing, as a pane coming back asks again, and on Windows its watch
/// holds its git folders against another program's move.
struct Following {
    shared: Arc<Shared>,
    /// Followed repositories by their git folder, and the watcher of
    /// their folders (`None` where the system gives none: what changes is
    /// then asked again only when a window comes to the front).
    followed: Mutex<(HashMap<PathBuf, Followed>, Option<skwir_core::fs::Settled>)>,
}

/// A repository shown: what the answers of it hold (`vcs::Hold`), kept by
/// each pane that shows one. Once the last lets go of it, the repository
/// is let go of on a worker: a pane lets go of an answer under the
/// workspace's lock, and the watch's end waits for the system.
struct Shown {
    git_dir: PathBuf,
    following: Weak<Following>,
    scheduler: Scheduler,
    lifetime: CancelToken,
}

impl Drop for Shown {
    fn drop(&mut self) {
        let git_dir = std::mem::take(&mut self.git_dir);
        let following = self.following.clone();
        self.scheduler.spawn(
            Priority::Background,
            "git.unfollow",
            self.lifetime.clone(),
            move || {
                if let Some(following) = following.upgrade() {
                    following.unfollow(&git_dir);
                }
            },
        );
    }
}

impl Following {
    /// Let go of the repository whose git folder is `git_dir`, unless an
    /// answer of it is shown again since.
    fn unfollow(&self, git_dir: &Path) {
        let Ok(mut followed) = self.followed.lock() else {
            return;
        };
        let (repos, watcher) = &mut *followed;
        if repos
            .get(git_dir)
            .is_none_or(|known| known.shown.strong_count() > 0)
        {
            return;
        }
        let Some(gone) = repos.remove(git_dir) else {
            return;
        };
        if let Ok(mut folders) = self.shared.folders.lock() {
            for folder in &gone.watched {
                folders.remove(folder);
            }
        }
        if let Ok(mut generations) = self.shared.generations.lock() {
            generations.remove(&gone.key);
        }
        if let Ok(mut changed) = self.shared.changed.lock() {
            changed.remove(&gone.key);
        }
        if let Some(watcher) = watcher {
            for folder in &gone.watched {
                watcher.unwatch(folder);
            }
        }
    }

    /// Whether the repository whose git folder is `git_dir` is followed.
    #[cfg(test)]
    fn follows(&self, git_dir: &Path) -> bool {
        self.followed
            .lock()
            .is_ok_and(|followed| followed.0.contains_key(git_dir))
    }
}

pub struct States {
    shown: AtomicBool,
    shared: Arc<Shared>,
    following: Arc<Following>,
    next_key: AtomicU64,
    scheduler: Scheduler,
    lifetime: CancelToken,
}

impl States {
    pub fn new(app: &App) -> Self {
        let shared = Arc::new(Shared::default());
        let relevant = {
            let shared = Arc::clone(&shared);
            move |path: &Path| {
                let told = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| TOLD.contains(&name));
                let Some(folder) = path.parent() else {
                    return false;
                };
                let key = shared
                    .folders
                    .lock()
                    .ok()
                    .and_then(|f| f.get(folder).copied());
                match key {
                    Some(key) if told => {
                        if let Ok(mut changed) = shared.changed.lock() {
                            changed.insert(key);
                        }
                        true
                    }
                    _ => false,
                }
            }
        };
        let then = {
            let shared = Arc::clone(&shared);
            let weak = app.weak();
            move || {
                let Some(app) = weak.upgrade() else {
                    return false;
                };
                let changed: Vec<u64> = shared
                    .changed
                    .lock()
                    .map(|mut changed| changed.drain().collect())
                    .unwrap_or_default();
                if let Ok(mut generations) = shared.generations.lock() {
                    for key in changed {
                        *generations.entry(key).or_default() += 1;
                    }
                }
                app.wake();
                true
            }
        };
        let watcher = skwir_core::fs::Settled::start("skwir-git", SETTLE, relevant, then);
        States {
            shown: AtomicBool::new(app.settings.get::<bool>(SHOWN).unwrap_or(true)),
            following: Arc::new(Following {
                shared: Arc::clone(&shared),
                followed: Mutex::new((HashMap::new(), watcher)),
            }),
            shared,
            next_key: AtomicU64::new(1),
            scheduler: app.scheduler.clone(),
            lifetime: app.lifetime().clone(),
        }
    }

    /// The setting changed: every answer is asked again, saying nothing
    /// while it is off.
    pub fn settings_changed(&self, app: &App) {
        self.shown.store(
            app.settings.get::<bool>(SHOWN).unwrap_or(true),
            Ordering::Release,
        );
        self.looked_at();
    }

    /// A window came to the front: what changed below the folders shown,
    /// which no watch tells, is asked again.
    pub fn looked_at(&self) {
        self.shared.everyone.fetch_add(1, Ordering::AcqRel);
    }

    /// The key of `repo`'s answers, and what they hold while shown: its
    /// git folders are followed until no pane shows an answer of it.
    fn follow(&self, repo: &Repo) -> (u64, Hold) {
        let shown = || {
            Arc::new(Shown {
                git_dir: repo.git_dir.clone(),
                following: Arc::downgrade(&self.following),
                scheduler: self.scheduler.clone(),
                lifetime: self.lifetime.clone(),
            })
        };
        let Ok(mut followed) = self.following.followed.lock() else {
            return (0, Hold::default());
        };
        let (repos, watcher) = &mut *followed;
        if let Some(known) = repos.get_mut(&repo.git_dir) {
            let held = known.shown.upgrade().unwrap_or_else(|| {
                // Let go of by the panes, not yet by its worker: shown again.
                let held = shown();
                known.shown = Arc::downgrade(&held);
                held
            });
            return (known.key, Hold::new(held));
        }
        let key = self.next_key.fetch_add(1, Ordering::AcqRel);
        // Its own folder (its index, its `HEAD`), its log of where `HEAD`
        // went (a commit on a branch moves no file of the folder itself),
        // and the common folder a linked worktree shares (its packed
        // references).
        let mut dirs = vec![repo.git_dir.clone(), repo.git_dir.join("logs")];
        if repo.common_dir != repo.git_dir {
            dirs.push(repo.common_dir.clone());
        }
        if let Ok(mut folders) = self.shared.folders.lock() {
            for folder in &dirs {
                folders.insert(folder.clone(), key);
            }
        }
        if let Some(watcher) = watcher {
            for folder in &dirs {
                watcher.watch(folder);
            }
        }
        let held = shown();
        repos.insert(
            repo.git_dir.clone(),
            Followed {
                key,
                watched: dirs,
                shown: Arc::downgrade(&held),
            },
        );
        (key, Hold::new(held))
    }
}

impl StatesProvider for States {
    fn id(&self) -> &'static str {
        ID
    }

    /// A folder in a repository's checked-out files, read by the helper
    /// from the highest folder shown above it in the same repository (a
    /// columns view's), so one reading marks them all, and what the
    /// folders opened in place below it hold that is ignored; a bare repository,
    /// a folder in none, or the setting off say nothing. What the helper
    /// stopped short of (its limits) is said not whole.
    fn states(
        &self,
        folder: &Path,
        above: &[PathBuf],
        opened: &[PathBuf],
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Answer>> {
        if !self.shown.load(Ordering::Acquire) {
            return Ok(None);
        }
        let Some(repo) = Repo::find(folder, true) else {
            return Ok(None);
        };
        let Some(work_tree) = &repo.work_tree else {
            return Ok(None);
        };
        let root = above
            .iter()
            .filter(|up| {
                up.starts_with(work_tree)
                    && folder.starts_with(up)
                    && Repo::find(up, true).as_ref() == Some(&repo)
            })
            .min_by_key(|up| up.components().count())
            .map_or(folder, PathBuf::as_path);
        let Some(relative) = repo.relative(root) else {
            return Ok(None);
        };
        // The folders opened in place below, as the repository names them.
        let open: Vec<String> = opened
            .iter()
            .filter(|below| below.starts_with(root))
            .filter_map(|below| repo.relative(below))
            .collect();
        let (key, hold) = self.follow(&repo);
        let status = git::status(&repo, &relative, &open, cancel)?;
        Ok(Some(Answer {
            root: root.to_owned(),
            folder: status.folder,
            states: status.states,
            whole: !status.cut && !status.stopped,
            key,
            hold,
        }))
    }

    fn generation(&self, key: u64) -> u64 {
        let own = self
            .shared
            .generations
            .lock()
            .ok()
            .and_then(|generations| generations.get(&key).copied())
            .unwrap_or(0);
        own.wrapping_add(self.shared.everyone.load(Ordering::Acquire))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use skwir_core::App;
    use skwir_core::app::AppConfig;
    use skwir_platform::git::Repo;

    use super::States;

    /// Wait until `done`, 10 s at most, saying `what` otherwise.
    fn until(what: &str, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A repository's git folders are followed while an answer of it is
    /// held (a pane shows it), one key for every answer meanwhile, and let
    /// go of once the last is: asked again, it is followed again, under
    /// another key. One shown again before its worker lets go of it stays.
    #[test]
    fn a_repository_is_followed_while_an_answer_of_it_is_shown() {
        let tmp = tempfile::tempdir().unwrap();
        let work_tree = tmp.path().join("it's a repo, été");
        let git_dir = work_tree.join(".git");
        std::fs::create_dir_all(git_dir.join("logs")).unwrap();
        let repo = Repo {
            git_dir: git_dir.clone(),
            work_tree: Some(work_tree),
            common_dir: git_dir.clone(),
            readable: vec![git_dir.clone()],
        };
        let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
        let states = States::new(&app);
        let folders = |dir: &Path| states.shared.folders.lock().unwrap().contains_key(dir);

        let (key, first) = states.follow(&repo);
        let (again, second) = states.follow(&repo);
        assert_eq!(key, again, "one key while shown");
        assert!(states.following.follows(&git_dir));
        assert!(folders(&git_dir) && folders(&git_dir.join("logs")));
        drop(first);
        // Still shown by the second: its worker leaves it followed.
        states.following.unfollow(&git_dir);
        assert!(states.following.follows(&git_dir), "shown still");
        drop(second);
        until("let go of once no answer of it is shown", || {
            !states.following.follows(&git_dir)
        });
        assert!(!folders(&git_dir) && !folders(&git_dir.join("logs")));

        let (key_again, held) = states.follow(&repo);
        assert_ne!(key_again, key, "followed anew");
        assert!(states.following.follows(&git_dir));
        // Let go of by the panes, shown again before its worker ran.
        let followed = Arc::clone(&states.following);
        drop(held);
        let (_, shown_again) = states.follow(&repo);
        followed.unfollow(&git_dir);
        assert!(states.following.follows(&git_dir), "shown again");
        drop(shown_again);
        until("let go of at last", || !states.following.follows(&git_dir));
    }
}
