//! What the window and the plugins ask of remote folders (ADR-077): what
//! a plugin knows of each (`Registry::remotes`) beside what the mount
//! table says (`fs::reach`). A remote folder is a folder; these say only
//! what differs there.

use std::path::Path;
use std::sync::Arc;

use crate::app::App;
use crate::fs::reach::{self, Known, Remote};
use crate::location::{Location, OpenLocation};
use crate::scheduler::Priority;
use crate::words::Words;

/// How often the window coming back reads remote folders again.
pub const REFRESHED_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

impl App {
    /// The remote holding `path`, and what a plugin knows of it.
    pub fn remote(&self, path: &Path) -> Option<(Arc<Remote>, Option<Known>)> {
        let remote = reach::of(path)?;
        let known = self
            .registry
            .remotes
            .find(|known| known.point == remote.point);
        Some((remote, known))
    }

    /// Whether a thumbnail of the file `reads` reads, of `size` bytes if
    /// known, may be made unasked: anywhere on this machine; on a remote,
    /// a link on the way followed, as its rule says (none where no plugin
    /// knows it); never on a volume about to be let go of (`letting_go`).
    /// The remote is told from memory where it can be
    /// (`Reads::remote_known`: by an entry's identity, a link's too);
    /// else off the window's thread by the folders on the way, and on it by
    /// the path's text alone (a Mac's, Windows', a path with no identity).
    pub fn shows_thumbnail(&self, reads: &reach::Reads, size: Option<u64>) -> bool {
        self.shows_thumbnail_in(reads, size, &reach::Met::default())
    }

    /// [`App::shows_thumbnail`], the folders on the way named in `met`
    /// off the window's thread: what asks of several files (a batch's
    /// folder and the folders it lists, a picture and the file its name
    /// leads to) names each folder once.
    pub fn shows_thumbnail_in(
        &self,
        reads: &reach::Reads,
        size: Option<u64>,
        met: &reach::Met,
    ) -> bool {
        self.thumbnails_rule(reads, met).shows(size)
    }

    /// The rule [`App::shows_thumbnail`] follows for what `reads` reads,
    /// named once: `Always` on this machine, `Never` on a volume about to be
    /// let go of, a remote's as it is set. Off the window's thread, the
    /// folders on the way are named in the caller's `met`, never anew at
    /// each call.
    pub fn thumbnails_rule(&self, reads: &reach::Reads, met: &reach::Met) -> reach::Thumbnails {
        let Some(path) = reads.read_path() else {
            return reach::Thumbnails::Always;
        };
        // Nothing read unasked on a volume about to be let go of (ADR-149).
        if self.letting_go(path) {
            return reach::Thumbnails::Never;
        }
        // A bridge's device says a remote, not which of the bridge's: its
        // rule (none set: Never) on the window's thread, named elsewhere.
        let window = crate::scheduler::on_window_thread();
        let remote = match reads.remote_known() {
            Some(Some(remote)) if reach::is_bridge(&remote) && !window => reads.remote_in(met),
            Some(remote) => remote,
            None if window => reach::of(path),
            None => reads.remote_in(met),
        };
        remote.map_or(reach::Thumbnails::Always, |remote| {
            self.known_of(&remote)
                .map_or_else(reach::Thumbnails::default, |known| known.thumbnails)
        })
    }

    /// The trash `remote` keeps what is deleted there in (a cloud's,
    /// ADR-086), as its server names it. `None` where what is deleted
    /// there is gone for good, as on any network folder.
    pub fn trash_of(&self, remote: &Remote) -> Option<Words> {
        self.known_of(remote)?.trash
    }

    /// The trash of the one server keeping all that is deleted on
    /// `holding`, each the remote holding a name deleted (`None`: this
    /// machine's; `fs::reach::holding_name`, a link on the way followed):
    /// what a plan deleting them for good says they go to
    /// (`Plan::kept_in`). `None` where one is gone for good, two servers
    /// keep them, or there are none.
    pub fn kept_in<'a>(
        &self,
        holding: impl IntoIterator<Item = Option<&'a Remote>>,
    ) -> Option<Words> {
        let mut kept: Option<(&Path, Words)> = None;
        for remote in holding {
            let remote = remote?;
            match &kept {
                Some((first, _)) if *first != remote.point.as_path() => return None,
                Some(_) => {}
                None => kept = Some((&remote.point, self.trash_of(remote)?)),
            }
        }
        kept.map(|(_, trash)| trash)
    }

    /// Whether a server a plugin knows keeps what is deleted in a trash of
    /// its own (ADR-086): where none does, nothing deleted is kept, and
    /// where each file is need not be worked out to say so.
    pub fn servers_keep_trash(&self) -> bool {
        self.registry
            .remotes
            .find(|known| known.trash.is_some())
            .is_some()
    }

    /// What a plugin knows of `remote`.
    fn known_of(&self, remote: &Remote) -> Option<Known> {
        self.registry
            .remotes
            .find(|known| known.point == remote.point)
    }

    /// `location` as the address it is reached by, when it is a folder of
    /// a remote whose address is known (`sftp://me@host/home/me/docs`):
    /// what a tab keeps of it, so a later start connects again. `None`
    /// for anything else.
    pub fn address_of(&self, location: &Location) -> Option<Location> {
        let path = location.path()?;
        let (remote, known) = self.remote(&path)?;
        let address = known?.address?;
        let below = below_point(&path, &remote.point)?;
        Some(address_below(&address, &below))
    }

    /// Remove what copies cut short left on the remote mounted at `point`,
    /// as this machine noted it (`staging::UnderWay::sweep_noted`), now
    /// that it answers. Reads that remote where a note names it: on a
    /// worker, in its lane.
    pub fn sweep_left_on(&self, point: &Path) {
        if let Some(under_way) = self.executor.under_way()
            && under_way.notes_under(point)
        {
            // A program that answers from what it read before is told to
            // forget it first: kio-fuse still holds a file its server
            // refused, which keeps its folder from going.
            if let Some(forget) = self.remote(point).and_then(|(_, known)| known?.forget) {
                (forget.0)();
            }
            under_way.sweep_noted(point);
        }
    }

    /// Read `open` again, from its server where it is a remote folder
    /// whose program answers from what it read before (`Known::forget`):
    /// told so first, in the remote's lane, then listed.
    pub fn read_again(&self, open: &Arc<dyn OpenLocation>) {
        // The folder it holds, as the system resolved it: a link on the
        // way to a remote followed (`OpenLocation::holds`).
        let forget = open
            .holds()
            .or_else(|| open.location().path())
            .and_then(|path| {
                let (remote, known) = self.remote(&path)?;
                Some((remote, known?.forget?))
            });
        let Some((remote, forget)) = forget else {
            open.refresh();
            return;
        };
        let open = Arc::clone(open);
        self.scheduler.spawn_in(
            remote.lane(),
            Priority::Visible,
            "remote.forget",
            self.lifetime().child(),
            move || {
                (forget.0)();
                open.refresh();
            },
        );
    }

    /// Read again each of `folders` a pane shows or keeps beside what it
    /// shows: a plan's transfer changed them beside the mount showing them
    /// (`Executor::set_changed_beside`), and no watch of this machine's saw
    /// it.
    pub fn refresh_showing(&self, folders: &[std::path::PathBuf]) {
        let open: Vec<_> = {
            let ws = self.workspace.read();
            ws.panes()
                .iter()
                .filter(|p| !p.is_dormant())
                .flat_map(|p| p.open_in(folders))
                .collect()
        };
        for open in open {
            self.read_again(&open);
        }
    }

    /// Read again each folder shown that is on a remote: a server does not
    /// say what changed on it, so the window does when it comes back; and
    /// ask each remote what its plugin looks at then (`Known::looked_at`:
    /// what waits to be sent there). At most once in
    /// [`REFRESHED_WITHIN`]: a window gone back and forth does not list a
    /// large folder across the network each time.
    pub fn refresh_remote(&self) {
        static LAST: parking_lot::Mutex<Option<std::time::Instant>> = parking_lot::Mutex::new(None);
        {
            let mut last = LAST.lock();
            if last.is_some_and(|at| at.elapsed() < REFRESHED_WITHIN) {
                return;
            }
            *last = Some(std::time::Instant::now());
        }
        for known in self.registry.remotes.all() {
            let (Some(look), Some(remote)) = (known.looked_at, reach::of(&known.point)) else {
                continue;
            };
            self.scheduler.spawn_in(
                remote.lane(),
                Priority::Normal,
                "remote.looked_at",
                self.lifetime().child(),
                move || (look.0)(),
            );
        }
        let open: Vec<_> = {
            let ws = self.workspace.read();
            ws.panes()
                .iter()
                .filter(|p| !p.is_dormant())
                .filter_map(|p| p.open.clone())
                .filter(|open| {
                    open.location()
                        .path()
                        .is_some_and(|path| reach::of(&path).is_some())
                })
                .collect()
        };
        for open in open {
            self.read_again(&open);
        }
    }
}

/// How often a mount is asked whether it answers because a folder of it
/// failed (`App::ask_failed_remotes`).
const REASKED: std::time::Duration = std::time::Duration::from_secs(5);

impl App {
    /// The remotes' folders among what `changed` panes show that failed:
    /// their plugin is asked whether the mount still answers
    /// (`Known::looked_at`, in the remote's lane), as when the window
    /// comes back, once in [`REASKED`] a mount: a server that died under
    /// its mount (sshfs keeps it) is said lost, and offers to connect again
    /// (ADR-149, amended). Reads nothing here.
    pub(crate) fn ask_failed_remotes(&self, changed: &[crate::workspace::PaneId]) {
        static ASKED: parking_lot::Mutex<Vec<(std::path::PathBuf, std::time::Instant)>> =
            parking_lot::Mutex::new(Vec::new());
        if changed.is_empty() {
            return;
        }
        let failed: Vec<std::path::PathBuf> = {
            let ws = self.workspace.read();
            changed
                .iter()
                .filter_map(|id| {
                    let pane = ws.pane(*id)?;
                    pane.listing.error()?;
                    pane.location()?.path()
                })
                .collect()
        };
        for path in failed {
            let Some((remote, Some(known))) = self.remote(&path) else {
                continue;
            };
            let Some(look) = known.looked_at else {
                continue;
            };
            {
                let now = std::time::Instant::now();
                let mut asked = ASKED.lock();
                asked.retain(|(_, at)| now.duration_since(*at) < REASKED);
                if asked.iter().any(|(point, _)| *point == remote.point) {
                    continue;
                }
                asked.push((remote.point.clone(), now));
            }
            self.scheduler.spawn_in(
                remote.lane(),
                Priority::Normal,
                "remote.failed",
                self.lifetime().child(),
                move || (look.0)(),
            );
        }
    }
}

/// `path` below `point`, the point of the remote holding it by its text
/// (`fs::reach::of`). On Windows the parts are compared as the system
/// compares names, case aside: a share typed `\\NAS\Photos\x` is below its
/// point, which is folded (`\\nas\photos\`).
fn below_point(path: &Path, point: &Path) -> Option<std::path::PathBuf> {
    if let Ok(below) = path.strip_prefix(point) {
        return Some(below.to_path_buf());
    }
    #[cfg(windows)]
    {
        let mut parts = path.components();
        for part in point.components() {
            if !parts
                .next()?
                .as_os_str()
                .eq_ignore_ascii_case(part.as_os_str())
            {
                return None;
            }
        }
        Some(parts.as_path().to_path_buf())
    }
    #[cfg(not(windows))]
    None
}

/// The address of what is `below` the folder `address` is of.
pub fn address_below(address: &Location, below: &Path) -> Location {
    let mut rest = address.rest.trim_end_matches('/').to_owned();
    for part in below.components() {
        rest.push('/');
        rest.push_str(&crate::location::escape(
            part.as_os_str().as_encoded_bytes(),
        ));
    }
    if rest.matches('/').count() < 3 {
        // `//host` names the server's top: written as `//host/`.
        rest.push('/');
    }
    Location::new(&address.scheme, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_below_a_remote_is_its_address_and_its_path() {
        let top = Location::new("sftp", "//me@example.com/");
        assert_eq!(
            address_below(&top, Path::new("home/me/Two Words")).to_string(),
            "sftp://me@example.com/home/me/Two Words"
        );
        assert_eq!(
            address_below(&top, Path::new("")).to_string(),
            "sftp://me@example.com/"
        );
        let share = Location::new("smb", "//nas/photos/");
        assert_eq!(
            address_below(&share, Path::new("2024/a%b")).to_string(),
            "smb://nas/photos/2024/a%25b",
            "what would end it escaped"
        );
    }

    /// A share typed in another case than its point is below it: its
    /// address is the remote's, what a tab keeps of it.
    #[cfg(windows)]
    #[test]
    fn a_share_typed_in_another_case_has_its_address() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let point = reach::of(Path::new(r"\\nas\photos\x"))
            .unwrap()
            .point
            .clone();
        app.registry.remotes.add(
            "test",
            reach::Known {
                point,
                address: Some(Location::new("smb", "//nas/photos/")),
                label: crate::words::Words::as_written("Photos"),
                thumbnails: reach::Thumbnails::default(),
                forget: None,
                trash: None,
                looked_at: None,
            },
        );
        let typed = Location::from_path(Path::new(r"\\NAS\Photos\Two Words"));
        assert_eq!(
            app.address_of(&typed).map(|at| at.to_string()).as_deref(),
            Some("smb://nas/photos/Two Words")
        );
    }

    /// A remote's rule holds for a file reached through a link into it
    /// (`~/tablet/a.jpg`), named off the window's thread by the folders on
    /// the way: no plugin knows the remote, so no picture is made unasked;
    /// this machine's files show theirs.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_through_a_link_into_a_remote_follows_its_rule() {
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let point = root.join("served");
        std::fs::create_dir(&point).unwrap();
        std::fs::write(point.join("a.jpg"), b"").unwrap();
        std::fs::write(root.join("here's.jpg"), b"").unwrap();
        reach::pretend_remote(&point);
        let link = root.join("tablet");
        std::os::unix::fs::symlink(&point, &link).unwrap();
        let app = App::new(crate::app::AppConfig::ephemeral(root.join("app"))).unwrap();
        let shows = |reads: reach::Reads| app.shows_thumbnail(&reads, Some(0));
        assert!(
            !shows(reach::Reads::path(link.join("a.jpg"))),
            "through the link"
        );
        assert!(
            !shows(reach::Reads::path(point.join("a.jpg"))),
            "at its point"
        );
        assert!(shows(reach::Reads::path(root.join("here's.jpg"))), "here");
        assert!(shows(reach::Reads::Nothing));
    }
}
