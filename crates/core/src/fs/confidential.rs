//! Which files are read with a key the cache is not (ADR-172, 1): what
//! Skwir keeps of a file is no less protected than the file, so what it
//! keeps of one of these is sealed, or not kept (`crate::cache`).
//!
//! A volume is confidential where an encrypted layer is under it that is
//! not under the folder the cache is in. An encrypted home with its cache
//! in it is ordinary; a drive unlocked beside it is not, nor is one behind
//! another key than the cache's. A folder a program decrypts (gocryptfs,
//! `CryFS`, Cryptomator) is always one. Asked by path, of one rule: never
//! of a plugin's list, nor of how the volume was opened (`crypttab`,
//! udisks, a terminal).
//!
//! Linux tells it here, from sysfs. Elsewhere the system's tools tell it
//! (a Mac's `diskutil` and `hdiutil`, Windows' shell), which core does not
//! run: the platform's [`Finder`] is installed by the binary, and asked on
//! a worker as the mounts change, never on the window's thread.

use std::path::{Path, PathBuf};

/// A volume whose files are read with a key the cache is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// Where it is mounted, what holds most of it first: the folders its
    /// key may be in. Always in one order, so that one key is found again
    /// whichever part of it is asked of first (btrfs subvolumes).
    pub points: Vec<PathBuf>,
    /// Its mount's device, as the table says it.
    pub device: u64,
    /// What knows it again, wherever it is mounted and whatever it is
    /// called: its container's UUID, else what it is made from.
    pub id: String,
}

/// Where an encrypted layer is said, under `/sys`.
#[cfg(target_os = "linux")]
const SYS: &str = "/sys";

/// The confidential volume holding the file at `path`, the cache being in
/// `cache`: `None` where reading the file takes no key reading the cache
/// does not. A link is followed: what is kept is of what is read. Stats
/// `path`: on a worker, in its lane.
#[cfg(target_os = "linux")]
pub fn holding(path: &Path, cache: &Path) -> Option<Volume> {
    let mounts = crate::fs::volume::mounts()?;
    holding_in(&mounts, Path::new(SYS), path, cache)
}

/// Whether `volume` is mounted where it was found, as the mount table says
/// now: nothing of it is read. From any thread.
#[cfg(target_os = "linux")]
pub fn still_mounted(volume: &Volume) -> bool {
    crate::fs::volume::mounts().is_some_and(|mounts| {
        mounts.iter().any(|mount| {
            mount.device == Some(volume.device) && volume.points.contains(&mount.point)
        })
    })
}

/// What tells, off Linux, which of the mount points given hold a volume
/// read with a key, each with what knows the volume again, the cache being
/// in the folder given: the platform's, from the system's tools.
pub type Finder = fn(&[PathBuf], &Path) -> Vec<(PathBuf, String)>;

static FINDER: std::sync::OnceLock<Finder> = std::sync::OnceLock::new();

/// Install what tells the confidential volumes off Linux (the binary's).
pub fn set_finder(finder: Finder) {
    let _ = FINDER.set(finder);
}

/// Whether this system tells which volumes are confidential: Linux by
/// itself, another once its finder is installed. Where it does not, what
/// asks of them says so (`system::not_yet`).
pub fn told() -> bool {
    cfg!(target_os = "linux") || FINDER.get().is_some()
}

/// Where confidential volumes are mounted, kept while the mount table says
/// the same.
#[derive(Debug, Default)]
pub struct Points {
    #[cfg(target_os = "linux")]
    known: parking_lot::Mutex<Option<(std::sync::Arc<[crate::fs::volume::Mounted]>, Mounts)>>,
    /// The table's points and what each is, and what the finder said of
    /// them.
    #[cfg(not(target_os = "linux"))]
    known: parking_lot::Mutex<Option<(Vec<(PathBuf, u64)>, Mounts)>>,
}

/// Each mount point of a confidential volume, with the volume's id.
pub type Mounts = std::sync::Arc<[(PathBuf, String)]>;

impl Points {
    /// Where every confidential volume is mounted now, the cache being in
    /// `cache`. Asks the mount table and sysfs, never a volume: one that
    /// does not answer holds nobody.
    #[cfg(target_os = "linux")]
    pub fn now(&self, cache: &Path) -> Mounts {
        let Some(mounts) = crate::fs::volume::mounts() else {
            return Mounts::default();
        };
        let mut known = self.known.lock();
        if let Some((of, points)) = &*known
            && std::sync::Arc::ptr_eq(of, &mounts)
        {
            return std::sync::Arc::clone(points);
        }
        let points: Mounts = linux::mounted_in(&mounts, Path::new(SYS), cache).into();
        *known = Some((mounts, std::sync::Arc::clone(&points)));
        points
    }

    /// Where every confidential volume is mounted now, as the finder
    /// tells it of the table's local mounts, asked again once they change.
    /// On the window's thread, what it said last: it runs programs.
    #[cfg(not(target_os = "linux"))]
    pub fn now(&self, cache: &Path) -> Mounts {
        let Some(finder) = FINDER.get() else {
            return Mounts::default();
        };
        let table: Vec<(PathBuf, u64)> = crate::fs::reach::points()
            .into_iter()
            .filter(|mount| !mount.remote && !mount.kernel && !mount.on_demand)
            .map(|mount| (mount.point, mount.id))
            .collect();
        {
            let known = self.known.lock();
            match &*known {
                Some((of, points)) if *of == table => return std::sync::Arc::clone(points),
                Some((_, points)) if crate::scheduler::on_window_thread() => {
                    return std::sync::Arc::clone(points);
                }
                None if crate::scheduler::on_window_thread() => return Mounts::default(),
                _ => {}
            }
        }
        let points: Vec<PathBuf> = table.iter().map(|(point, _)| point.clone()).collect();
        let found: Mounts = finder(&points, cache).into();
        *self.known.lock() = Some((table, std::sync::Arc::clone(&found)));
        found
    }

    /// The confidential volume holding the file at `path`, the cache being
    /// in `cache`. Stats `path` and asks the mount table: on a worker.
    pub fn holding(&self, path: &Path, cache: &Path) -> Option<Volume> {
        #[cfg(target_os = "linux")]
        {
            let _ = self;
            holding(path, cache)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mounts = self.now(cache);
            let compared = crate::os_path::as_compared(path);
            let (point, id) = mounts
                .iter()
                .filter(|(point, _)| compared.starts_with(crate::os_path::as_compared(point)))
                .max_by_key(|(point, _)| point.components().count())?;
            Some(Volume {
                points: vec![point.clone()],
                device: crate::fs::stat::id_of(point).map_or(0, |id| id.dev),
                id: id.clone(),
            })
        }
    }

    /// Whether `volume` is mounted where it was found, as the table says
    /// now: nothing of it is read.
    pub fn still_mounted(&self, volume: &Volume, cache: &Path) -> bool {
        #[cfg(target_os = "linux")]
        {
            let _ = (self, cache);
            still_mounted(volume)
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.now(cache)
                .iter()
                .any(|(point, id)| *id == volume.id && volume.points.contains(point))
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::holding_in;

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};

    use super::Volume;
    use crate::fs::volume::Mounted;

    /// How many layers a device is looked through: LUKS on LVM on RAID on
    /// partitions is four.
    const LAYERS: u8 = 8;

    /// [`super::holding`] with the mounts and the sysfs given.
    pub fn holding_in(mounts: &[Mounted], sys: &Path, path: &Path, cache: &Path) -> Option<Volume> {
        let (mount, device) = mount_of(mounts, path)?;
        let beside = cache_mount(mounts, cache);
        if beside.is_some_and(|cache| cache.device.is_some() && cache.device == mount.device) {
            return None;
        }
        let keys = keys_under(mount, sys);
        let known = beside
            .map(|cache| keys_under(cache, sys))
            .unwrap_or_default();
        let id = keys.into_iter().find(|key| !known.contains(key))?;
        let mut held: Vec<&Mounted> = mounts
            .iter()
            .filter(|m| m.source == mount.source && m.fstype == mount.fstype)
            .collect();
        held.sort_by_key(|m| (m.root.components().count(), &m.root, &m.point));
        Some(Volume {
            points: held.into_iter().map(|m| m.point.clone()).collect(),
            device: mount.device.unwrap_or(device),
            id,
        })
    }

    /// The mount the cache is on: one not made yet is where its nearest
    /// folder is.
    fn cache_mount<'a>(mounts: &'a [Mounted], cache: &Path) -> Option<&'a Mounted> {
        cache
            .ancestors()
            .find(|folder| folder.exists())
            .and_then(|folder| mount_of(mounts, folder))
            .map(|(mount, _)| mount)
    }

    /// Where the volumes [`holding_in`] finds are mounted, each with its
    /// id, whatever is asked of them: none of them is read.
    pub fn mounted_in(mounts: &[Mounted], sys: &Path, cache: &Path) -> Vec<(PathBuf, String)> {
        let beside = cache_mount(mounts, cache);
        let known = beside
            .map(|cache| keys_under(cache, sys))
            .unwrap_or_default();
        mounts
            .iter()
            .filter(|mount| !beside.is_some_and(|b| b.device.is_some() && b.device == mount.device))
            .filter_map(|mount| {
                let id = keys_under(mount, sys)
                    .into_iter()
                    .find(|key| !known.contains(key))?;
                Some((mount.point.clone(), id))
            })
            .collect()
    }

    /// The mount holding `path`: the one a stat of it names, the last made
    /// where several are of one device and hold it; else the deepest whose
    /// point holds it, links followed (a btrfs subvolume not mounted
    /// itself has a device the table does not name).
    fn mount_of<'a>(mounts: &'a [Mounted], path: &Path) -> Option<(&'a Mounted, u64)> {
        let device = std::os::unix::fs::MetadataExt::dev(&std::fs::metadata(path).ok()?);
        let real = std::fs::canonicalize(path).ok()?;
        let deepest = |of_device: bool| {
            mounts
                .iter()
                .filter(|m| !of_device || m.device == Some(device))
                .filter(|m| real.starts_with(&m.point))
                .max_by_key(|m| m.point.components().count())
        };
        Some((deepest(true).or_else(|| deepest(false))?, device))
    }

    /// What names each key reading `mount`'s files takes: none for a
    /// volume in clear.
    fn keys_under(mount: &Mounted, sys: &Path) -> Vec<String> {
        if decrypted_by_a_program(&mount.fstype) {
            return vec![format!(
                "{}:{}",
                mount.fstype,
                mount.source.to_string_lossy()
            )];
        }
        let mut keys = Vec::new();
        if let Some(device) = block_device(mount, sys) {
            walk(&device, 0, &mut keys);
        }
        keys
    }

    /// Whether files of this type are in clear only in this mount, a
    /// program or the kernel decrypting a folder that holds them
    /// encrypted.
    fn decrypted_by_a_program(fstype: &str) -> bool {
        match fstype.strip_prefix("fuse.") {
            Some(program) => {
                let program = program.to_ascii_lowercase();
                ["crypt", "cryfs", "encfs", "securefs"]
                    .iter()
                    .any(|name| program.contains(name))
            }
            None => fstype == "ecryptfs",
        }
    }

    /// The folder sysfs keeps of the block device `mount` is of: by its
    /// files' device, else by the device mounted (btrfs numbers its files'
    /// apart).
    fn block_device(mount: &Mounted, sys: &Path) -> Option<PathBuf> {
        let blocks = sys.join("dev/block");
        let named = |device: u64| {
            let name = format!(
                "{}:{}",
                rustix::fs::major(device),
                rustix::fs::minor(device)
            );
            std::fs::canonicalize(blocks.join(name)).ok()
        };
        mount.device.and_then(named).or_else(|| {
            let source = Path::new(&mount.source);
            if !source.is_absolute() {
                return None;
            }
            let meta = std::fs::metadata(source).ok()?;
            std::os::unix::fs::FileTypeExt::is_block_device(&meta.file_type())
                .then(|| named(std::os::unix::fs::MetadataExt::rdev(&meta)))?
        })
    }

    /// The keys of the device kept at `device` and of every one it is on.
    fn walk(device: &Path, depth: u8, keys: &mut Vec<String>) {
        if let Some(key) = key_of(device)
            && !keys.contains(&key)
        {
            keys.push(key);
        }
        if depth == LAYERS {
            return;
        }
        // A partition of a mapped device says its members by its disk.
        let whole = match device.parent() {
            Some(disk) if device.join("partition").exists() => disk,
            _ => device,
        };
        if whole != device {
            walk(whole, depth + 1, keys);
            return;
        }
        for member in std::fs::read_dir(device.join("slaves"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Ok(member) = std::fs::canonicalize(member.path()) {
                walk(&member, depth + 1, keys);
            }
        }
    }

    /// What names the key of a mapped device that decrypts, as cryptsetup
    /// marks it: `CRYPT-LUKS2-<uuid>-<name>`, whose UUID stays whatever
    /// name it is opened under; another type (`PLAIN`, `TCRYPT`,
    /// `BITLK`…) by all it says. `VeraCrypt` marks nothing and names its
    /// own.
    fn key_of(device: &Path) -> Option<String> {
        let said = |what: &str| {
            std::fs::read_to_string(device.join("dm").join(what))
                .ok()
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        if let Some(uuid) = said("uuid") {
            let rest = uuid.strip_prefix("CRYPT-")?;
            let mut parts = rest.splitn(3, '-');
            let (kind, id) = (parts.next()?, parts.next().unwrap_or_default());
            let luks = kind.starts_with("LUKS") && id.len() == 32;
            return Some(if luks { id.to_owned() } else { uuid });
        }
        said("name").filter(|name| name.starts_with("veracrypt") || name.starts_with("truecrypt"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::{MetadataExt as _, symlink};

        /// A sysfs of its own: `name` a device, `uuid` and `title` what
        /// device mapper says of it, on `members`.
        struct Sys(tempfile::TempDir);

        impl Sys {
            fn new() -> Self {
                let sys = Self(tempfile::tempdir().unwrap());
                std::fs::create_dir_all(sys.0.path().join("dev/block")).unwrap();
                sys
            }

            fn device(&self, name: &str, uuid: &str, title: &str, members: &[&str]) {
                let dir = self.0.path().join("devices").join(name);
                std::fs::create_dir_all(dir.join("slaves")).unwrap();
                if !title.is_empty() {
                    std::fs::create_dir_all(dir.join("dm")).unwrap();
                    std::fs::write(dir.join("dm/uuid"), format!("{uuid}\n")).unwrap();
                    std::fs::write(dir.join("dm/name"), format!("{title}\n")).unwrap();
                }
                for member in members {
                    let to = self.0.path().join("devices").join(member);
                    symlink(to, dir.join("slaves").join(member)).unwrap();
                }
            }

            /// The device numbered `number` is `name`.
            fn numbered(&self, number: u64, name: &str) {
                let link = format!(
                    "{}:{}",
                    rustix::fs::major(number),
                    rustix::fs::minor(number)
                );
                symlink(
                    self.0.path().join("devices").join(name),
                    self.0.path().join("dev/block").join(link),
                )
                .unwrap();
            }
        }

        fn mount(point: &Path, fstype: &str, source: &str, device: u64) -> Mounted {
            Mounted {
                root: "/".into(),
                point: point.to_path_buf(),
                fstype: fstype.into(),
                source: source.into(),
                device: Some(device),
                id: None,
            }
        }

        const DRIVE: &str = "CRYPT-LUKS2-00112233445566778899aabbccddeeff-luks-drive";
        const HOME: &str = "CRYPT-LUKS2-ffeeddccbbaa99887766554433221100-home";

        /// A drive's folder and the cache's, both on this one filesystem:
        /// the table given tells them apart by their points.
        fn folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
            let tmp = tempfile::tempdir().unwrap();
            let real = std::fs::canonicalize(tmp.path()).unwrap();
            let (drive, home) = (real.join("drive"), real.join("home"));
            std::fs::create_dir_all(&drive).unwrap();
            std::fs::create_dir_all(&home).unwrap();
            std::fs::write(drive.join("a.png"), b"").unwrap();
            (tmp, drive, home)
        }

        #[test]
        fn a_drive_behind_a_key_the_cache_is_not_behind_is_confidential() {
            let (_tmp, drive, home) = folders();
            let file = drive.join("a.png");
            let cache = home.join("cache/not-made-yet");
            let sys = Sys::new();
            sys.device("sda1", "", "", &[]);
            sys.device("sdb1", "", "", &[]);
            sys.device("dm-0", HOME, "home", &["sda1"]);
            sys.device("dm-1", DRIVE, "luks-drive", &["sdb1"]);
            // A volume of LVM's on the encrypted drive, marked as LVM's.
            sys.device("dm-2", "LVM-abc", "group-data", &["dm-1"]);
            sys.device("dm-3", "", "veracrypt1", &["sdb1"]);
            for (number, name) in [
                (1, "sda1"),
                (2, "sdb1"),
                (10, "dm-0"),
                (11, "dm-1"),
                (12, "dm-2"),
                (13, "dm-3"),
            ] {
                sys.numbered(number, name);
            }
            let ask = |of_drive: u64, of_home: u64| {
                let mounts = [
                    mount(&drive, "ext4", "/dev/drive", of_drive),
                    mount(&home, "ext4", "/dev/home", of_home),
                ];
                holding_in(&mounts, sys.0.path(), &file, &cache)
            };
            let opened = ask(11, 1).expect("an encrypted drive, the cache in clear");
            assert_eq!(opened.points, std::slice::from_ref(&drive));
            assert_eq!(opened.id, "00112233445566778899aabbccddeeff");
            assert!(ask(11, 10).is_some(), "two drives, two keys");
            assert_eq!(ask(12, 1).map(|v| v.id), Some(opened.id), "through LVM");
            assert_eq!(ask(13, 1).map(|v| v.id).as_deref(), Some("veracrypt1"));
            assert_eq!(ask(2, 10), None, "a drive in clear");
            assert_eq!(ask(10, 10), None, "the cache's own volume");
            assert_eq!(ask(12, 11), None, "behind the cache's key");
            // The same said of every mount, none of them asked.
            let mounts = [
                mount(&home, "ext4", "/dev/home", 10),
                mount(&drive, "ext4", "/dev/drive", 12),
                mount(Path::new("/gone/clear"), "ext4", "/dev/clear", 2),
                mount(Path::new("/gone/vault"), "fuse.gocryptfs", "/a/b.enc", 60),
            ];
            assert_eq!(
                mounted_in(&mounts, sys.0.path(), &cache),
                [
                    (drive.clone(), "00112233445566778899aabbccddeeff".into()),
                    ("/gone/vault".into(), "fuse.gocryptfs:/a/b.enc".into()),
                ]
            );
        }

        #[test]
        fn a_folder_a_program_decrypts_is_confidential() {
            let (_tmp, drive, home) = folders();
            let sys = Sys::new();
            let ask = |fstype: &str| {
                let mounts = [
                    mount(&drive, fstype, "/home/a/vault.enc", 50),
                    mount(&home, "ext4", "/dev/home", 1),
                ];
                holding_in(&mounts, sys.0.path(), &drive.join("a.png"), &home)
            };
            for fstype in ["fuse.gocryptfs", "fuse.cryfs", "fuse.encfs", "ecryptfs"] {
                assert_eq!(
                    ask(fstype).map(|v| v.points),
                    Some(vec![drive.clone()]),
                    "{fstype}"
                );
            }
            for fstype in ["fuse.sshfs", "fuse.rclone", "nfs4", "tmpfs", "fuseblk"] {
                assert_eq!(ask(fstype), None, "{fstype}");
            }
        }

        #[test]
        fn a_link_is_where_it_leads() {
            let (_tmp, drive, home) = folders();
            let device = std::fs::metadata(&home).unwrap().dev();
            let mounts = [
                mount(&drive, "fuse.gocryptfs", "/home/a/vault.enc", device + 1),
                mount(&home, "ext4", "/dev/home", device + 2),
            ];
            let link = home.join("link.png");
            symlink(drive.join("a.png"), &link).unwrap();
            let sys = Sys::new();
            assert!(holding_in(&mounts, sys.0.path(), &link, &home).is_some());
        }
    }
}
