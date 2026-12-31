//! Which paths the desktop may be told: never one on an encrypted drive,
//! nor of a file encrypted alone (`Keeper::is_private`, ADR-172), whose
//! name the desktop's shelf would keep once the drive is locked.
//!
//! Only a stat tells, which a drive that does not answer holds, so each
//! path is looked at in its drive's lane and told once it is known to be
//! anyone's: until then, and where nothing is there to look at (a drive
//! locked again), it stays Skwir's own and holds back no other.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::app::App;
use skwir_core::fs::{reach, stat};
use skwir_core::scheduler::{Lane, Priority};
use skwir_core::sealed::Keeper;

use super::Desk;

/// What is known of the paths the desktop is still to be told.
#[derive(Default)]
pub(super) struct Told {
    looked: HashMap<PathBuf, Looked>,
    /// How many times what a look finds may have changed for every path (a
    /// mount made or let go of, another choice for a drive).
    round: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Looked {
    /// Being looked at.
    Now,
    /// The desktop may be told.
    Anyones,
    Private,
    /// Nothing was there, or something else as soon as it was looked at.
    Away,
}

impl Told {
    pub(super) fn may(&self, path: &Path) -> bool {
        self.looked.get(path) == Some(&Looked::Anyones)
    }

    pub(super) fn is_private(&self, path: &Path) -> bool {
        self.looked.get(path) == Some(&Looked::Private)
    }

    /// Those of `paths`, all that is to be told, not looked at yet: they
    /// are from here on, for this round. What is no longer to be told is
    /// forgotten.
    pub(super) fn unlooked(&mut self, paths: &HashSet<&Path>) -> (u64, Vec<PathBuf>) {
        self.looked.retain(|path, _| paths.contains(path.as_path()));
        let new: Vec<PathBuf> = paths
            .iter()
            .filter(|path| !self.looked.contains_key(**path))
            .map(|path| path.to_path_buf())
            .collect();
        self.looked
            .extend(new.iter().map(|path| (path.clone(), Looked::Now)));
        (self.round, new)
    }

    /// What looking found, in a round: of one that is over, nothing.
    pub(super) fn found(&mut self, round: u64, found: Vec<(PathBuf, Looked)>) {
        if round != self.round {
            return;
        }
        for (path, looked) in found {
            if let Some(known) = self.looked.get_mut(&path) {
                *known = looked;
            }
        }
    }

    /// Look at each again: a mount came or went, or the user chose anew.
    pub(super) fn again(&mut self) {
        self.round += 1;
        self.looked.clear();
    }

    /// Look again for what was not there.
    pub(super) fn away_again(&mut self) {
        self.looked.retain(|_, looked| *looked != Looked::Away);
    }

    #[cfg(test)]
    pub(super) fn looks(&self) -> bool {
        self.looked.values().any(|looked| *looked == Looked::Now)
    }
}

/// Ask of the file at `path`. A stat of it: in its drive's lane.
fn look(keeper: &Keeper, path: &Path) -> Looked {
    // Of a path with nothing there nobody can say it is private: the file
    // must be the same one before and after.
    let Some(before) = stat::id_of(path) else {
        return Looked::Away;
    };
    if keeper.is_private(path) {
        return Looked::Private;
    }
    if stat::id_of(path) == Some(before) {
        Looked::Anyones
    } else {
        Looked::Away
    }
}

impl Desk {
    /// Look at what the desktop is still to be told and nobody looked at.
    pub(super) fn look_who_may(self: &Arc<Self>, round: u64, paths: Vec<PathBuf>, app: &App) {
        let keeper = Arc::clone(app.cache.keeper());
        self.by_drive(
            app,
            "shelf.private",
            paths,
            PathBuf::as_path,
            move |desk, paths| {
                let found = paths
                    .into_iter()
                    .map(|path| {
                        let looked = look(&keeper, &path);
                        (path, looked)
                    })
                    .collect();
                let Some(state) = desk.state.upgrade() else {
                    return;
                };
                let mut s = state.lock();
                if !desk.stop.is_cancelled() {
                    s.mirror.told.found(round, found);
                    drop(s);
                    desk.wake(None);
                }
            },
        );
    }

    /// Run `job` on each drive's share of `items`, by the file each is
    /// (`at`), in a lane of the drive's: one that does not answer, a
    /// server's or this machine's own, holds its files alone.
    pub(super) fn by_drive<T: Send + 'static>(
        self: &Arc<Self>,
        app: &App,
        label: &'static str,
        items: Vec<T>,
        at: impl Fn(&T) -> &Path + Copy + Send + 'static,
        job: impl Fn(&Arc<Desk>, Vec<T>) + Send + Sync + 'static,
    ) {
        if items.is_empty() {
            return;
        }
        let (desk, job) = (Arc::clone(self), Arc::new(job));
        let scheduler = app.scheduler.clone();
        app.scheduler.split_reading(
            items,
            move |item| (at(item), None),
            self.stop.child(),
            move |lane, items| {
                let shares = if lane.is_shared() {
                    by_mount(items, at)
                } else {
                    vec![(lane, items)]
                };
                for (lane, items) in shares {
                    let (desk, job) = (Arc::clone(&desk), Arc::clone(&job));
                    let stop = desk.stop.child();
                    scheduler.spawn_in(lane, Priority::Normal, label, stop, move || {
                        job(&desk, items);
                    });
                }
            },
        );
    }
}

/// `items` of this machine's by the mount each is on, from the table of
/// mounts in memory, each mount with a lane of its own.
fn by_mount<T>(items: Vec<T>, at: impl Fn(&T) -> &Path) -> Vec<(Lane, Vec<T>)> {
    let points: HashSet<PathBuf> = reach::points().into_iter().map(|m| m.point).collect();
    let mut shares: HashMap<Option<PathBuf>, Vec<T>> = HashMap::new();
    for item in items {
        let point = at(&item).ancestors().find(|above| points.contains(*above));
        let point = point.map(Path::to_path_buf);
        shares.entry(point).or_default().push(item);
    }
    let lane = |point: Option<PathBuf>| {
        let mut key = std::hash::DefaultHasher::new();
        ("shelf", point).hash(&mut key);
        Lane::keyed(key.finish())
    };
    shares
        .into_iter()
        .map(|(point, items)| (lane(point), items))
        .collect()
}
