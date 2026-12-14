//! A folder held open, listed and stat-ed by its entries' names: the one
//! seam between the listing and the system (ADR-035).
//!
//! On Unix it is a directory descriptor: names are looked up relative to
//! it, so a listing follows its folder when the folder moves, and a stat
//! costs no path walk. Linux lists with getdents and stats with statx
//! (`stat.rs`), other Unix systems with readdir and fstatat. On Windows
//! it is a handle opened with every share mode, listed through the IDs
//! the folder's records carry and stat-ed by its path (ADR-036).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use crate::entry::{EntryKind, FileId};

/// One name a listing reads, before anything is stat-ed: what the folder
/// itself says of it.
pub struct Listed {
    pub name: OsString,
    /// Its number within the folder's device (an inode): with
    /// [`Dir::device`], the provisional identity a listing names it by.
    pub ino: u64,
    pub kind: EntryKind,
    /// Marked hidden by the system, where the folder says so (Windows).
    pub hidden: bool,
}

#[cfg(unix)]
pub use unix::Dir;
#[cfg(unix)]
pub(crate) use unix::kind_of;

/// Where the file `file` holds open is now, wherever it moved, as the
/// system knows it from the handle (a link on the way to it resolved):
/// what tells the volume something held open is on by a path the mount
/// table names, asking nothing of that volume where the system keeps it
/// in memory. `None` when the system cannot say, or it was removed.
pub(crate) fn held_at(file: &std::fs::File) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;
        unix::path_held(file.as_fd())
    }
    #[cfg(windows)]
    {
        crate::fs::win::path_now(file)
    }
}

#[cfg(unix)]
mod unix {
    use rustix::fd::{AsFd, BorrowedFd, OwnedFd};
    use rustix::fs::{FileType, Mode, OFlags};

    use super::{EntryKind, FileId, Listed, OsStr, Path, PathBuf, io};

    pub(crate) fn kind_of(t: FileType) -> EntryKind {
        match t {
            FileType::RegularFile => EntryKind::File,
            FileType::Directory => EntryKind::Directory,
            FileType::Symlink => EntryKind::Symlink,
            FileType::Fifo => EntryKind::Fifo,
            FileType::Socket => EntryKind::Socket,
            FileType::CharacterDevice => EntryKind::CharDevice,
            FileType::BlockDevice => EntryKind::BlockDevice,
            FileType::Unknown => EntryKind::Unknown,
        }
    }

    /// Where what `fd` holds open is now, wherever it moved, as the
    /// system knows it (Linux's `/proc/self/fd`, macOS's `F_GETPATH`),
    /// asking nothing of its volume: `None` when the system cannot say, or
    /// it was removed.
    pub(crate) fn path_held(fd: BorrowedFd<'_>) -> Option<PathBuf> {
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            let link = format!("/proc/self/fd/{}", fd.as_raw_fd());
            std::fs::read_link(link).ok().filter(|now| {
                now.is_absolute() && !now.as_os_str().as_encoded_bytes().ends_with(b" (deleted)")
            })
        }
        #[cfg(target_os = "macos")]
        {
            let path = rustix::fs::getpath(fd).ok()?;
            let path: &OsStr = std::os::unix::ffi::OsStrExt::from_bytes(path.to_bytes());
            Some(PathBuf::from(path)).filter(|now| now.is_absolute())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = fd;
            None
        }
    }

    /// A folder held open by its descriptor, its own identity once asked,
    /// and on a Mac its volume's once asked (`path_of`).
    pub struct Dir(
        OwnedFd,
        std::sync::OnceLock<(FileId, u64)>,
        #[cfg_attr(not(target_os = "macos"), allow(dead_code))] std::sync::OnceLock<Volume>,
    );

    /// The volume a folder is on, as a Mac asks it of its files by their
    /// numbers (`fsgetpath`): its identity (`statfs`'s `f_fsid`).
    #[cfg(target_os = "macos")]
    type Volume = libc::fsid_t;
    /// Asked on a Mac alone.
    #[cfg(not(target_os = "macos"))]
    type Volume = ();

    impl Dir {
        /// Open the folder at `path`. I/O: a sleeping disk can hold it.
        ///
        /// # Errors
        /// When it is no folder, or cannot be opened.
        pub fn open(path: &Path) -> io::Result<Self> {
            let fd = rustix::fs::open(
                path,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
            Ok(Self(
                fd,
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
            ))
        }

        /// The folder `name` in this one, opened never through a link: a
        /// link there fails (`ELOOP`), whatever it leads to. What a walk
        /// that must not leave the folders it was given opens
        /// (`op::access`), checking then that it is the folder it stat-ed.
        ///
        /// # Errors
        /// When it is no folder, a link, or cannot be opened.
        pub(crate) fn open_folder(&self, name: &OsStr) -> io::Result<Self> {
            let fd = rustix::fs::openat(
                &self.0,
                name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
            Ok(Self(
                fd,
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
            ))
        }

        pub(crate) fn fd(&self) -> BorrowedFd<'_> {
            self.0.as_fd()
        }

        /// The device the folder is on, as its entries' identities say it
        /// (`stat::device_number`).
        ///
        /// # Errors
        /// When the folder cannot be stat-ed.
        pub fn device(&self) -> io::Result<u64> {
            let st = rustix::fs::fstat(&self.0)?;
            Ok(crate::fs::stat::device_number(st.st_dev))
        }

        /// The folder's own file, stat-ed once: what tells its entries'
        /// names apart (`EntryId::in_folder`).
        ///
        /// # Errors
        /// When the folder cannot be stat-ed.
        pub fn identity(&self) -> io::Result<FileId> {
            self.known().map(|(id, _)| id)
        }

        /// Where the file numbered `ino` on the folder's volume is now,
        /// asked of the volume by its number (`fsgetpath`): what a file
        /// renamed is called now, where a Mac's watcher tells its old name and
        /// its new one apart. A path the volume spells its way (a firmlink,
        /// `/private`): what it names is to be checked by its identity. The
        /// volume is asked once a folder, each number with one call.
        ///
        /// # Errors
        /// Where the file is no more, where the volume keeps no map of its
        /// files' numbers (a server's, probably), or the number is none it
        /// gave.
        #[cfg(target_os = "macos")]
        pub fn path_of(&self, ino: u64) -> io::Result<PathBuf> {
            use std::os::unix::ffi::OsStrExt;

            // libSystem's since macOS 10.13 (`sys/fsgetpath.h`), which the
            // libc crate does not declare.
            #[allow(unsafe_code)]
            unsafe extern "C" {
                fn fsgetpath(
                    buf: *mut libc::c_char,
                    size: libc::size_t,
                    fsid: *mut libc::fsid_t,
                    obj_id: u64,
                ) -> libc::ssize_t;
            }
            let mut volume = self.volume()?;
            let mut path = [0_u8; libc::PATH_MAX as usize];
            // SAFETY: `path` is writable for the length given, and `volume`
            // is the identity `fstatfs` filled.
            #[allow(unsafe_code)]
            let length =
                unsafe { fsgetpath(path.as_mut_ptr().cast(), path.len(), &raw mut volume, ino) };
            let Ok(length) = usize::try_from(length) else {
                return Err(io::Error::last_os_error());
            };
            // Its length, the NUL ending it counted or not.
            let path = path.get(..length.min(path.len())).unwrap_or_default();
            let path = path.split(|&b| b == 0).next().unwrap_or_default();
            let path = PathBuf::from(OsStr::from_bytes(path));
            if path.is_absolute() {
                Ok(path)
            } else {
                Err(io::ErrorKind::InvalidData.into())
            }
        }

        /// The folder's volume (`fstatfs`'s `f_fsid`), asked once.
        #[cfg(target_os = "macos")]
        fn volume(&self) -> io::Result<Volume> {
            use std::os::fd::AsRawFd;

            if let Some(volume) = self.2.get() {
                return Ok(*volume);
            }
            let mut volume = std::mem::MaybeUninit::<libc::statfs>::zeroed();
            // SAFETY: the descriptor is open while `self` holds it, and
            // `volume` is writable for a whole `statfs`, which the call
            // fills when it answers 0.
            #[allow(unsafe_code)]
            let stated = unsafe { libc::fstatfs(self.0.as_raw_fd(), volume.as_mut_ptr()) };
            if stated != 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: filled by the call above, which answered 0; zeroed
            // before.
            #[allow(unsafe_code)]
            let volume = unsafe { volume.assume_init() };
            Ok(*self.2.get_or_init(|| volume.f_fsid))
        }

        /// The number of the mount the folder is on, where its program
        /// makes inode numbers up (`reach::mount_of`), 0 elsewhere: what
        /// its entries' identities are told apart by (`stat::file`).
        ///
        /// # Errors
        /// When the folder cannot be stat-ed.
        pub(crate) fn mount(&self) -> io::Result<u64> {
            self.known().map(|(_, mount)| mount)
        }

        /// The folder's identity and its mount's number, stat-ed once.
        fn known(&self) -> io::Result<(FileId, u64)> {
            if let Some(known) = self.1.get() {
                return Ok(*known);
            }
            let st = rustix::fs::fstat(&self.0)?;
            let dev = crate::fs::stat::device_number(st.st_dev);
            let mount = crate::fs::reach::mount_of(dev);
            let id = FileId::new(dev, crate::fs::stat::on_mount(st.st_ino, mount));
            Ok(*self.1.get_or_init(|| (id, mount)))
        }

        /// The names the folder holds now, `.` and `..` left out, read as
        /// the iterator is walked. An entry whose kind the folder does not
        /// say (`DT_UNKNOWN`: XFS without `ftype`, some network and FUSE
        /// filesystems) is stat-ed for it, without following a link: else
        /// a folder there would show, sort and open as a file until its
        /// row was drawn.
        ///
        /// # Errors
        /// When the folder cannot be read; each name read may fail too.
        pub fn read(&self) -> io::Result<impl Iterator<Item = io::Result<Listed>> + use<>> {
            let mut dir = rustix::fs::Dir::read_from(&self.0)?;
            let fd = self.0.try_clone()?;
            Ok(std::iter::from_fn(move || {
                loop {
                    let ent = match dir.next()? {
                        Ok(ent) => ent,
                        Err(e) => return Some(Err(e.into())),
                    };
                    let name = ent.file_name();
                    if name == c"." || name == c".." {
                        continue;
                    }
                    let mut kind = kind_of(ent.file_type());
                    if kind == EntryKind::Unknown
                        && let Ok(st) =
                            rustix::fs::statat(&fd, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW)
                    {
                        kind = kind_of(FileType::from_raw_mode(st.st_mode));
                    }
                    return Some(Ok(Listed {
                        name: std::os::unix::ffi::OsStringExt::from_vec(name.to_bytes().to_vec()),
                        ino: ent.ino(),
                        kind,
                        hidden: false,
                    }));
                }
            }))
        }

        /// Write out what the folder's volume holds in memory, and say
        /// what failed to be written since the folder was opened
        /// (`syncfs`); then have the drive write what it holds in its own
        /// memory, by syncing the folder (`fsync`): FAT and exFAT ask the
        /// drive for it only as a file or folder is synced, never as the
        /// volume is or is unmounted, and a drive with a memory of its own
        /// (a USB enclosure's) may lose what it holds when unplugged. A
        /// volume that cannot sync a folder says so, and is no failure.
        /// A Mac's `syncfs` is `fsync_volume_np`, waited for: every folder
        /// and file of the volume written since, wherever below (folders
        /// made, staged files renamed into place, times and modes set after
        /// a file's data was synced), which FAT and exFAT, keeping no
        /// journal, would otherwise leave in memory; then the folder is
        /// synced, and the drive asked once to write out its own memory
        /// (`F_FULLFSYNC`, which commits an APFS or HFS+ volume's records
        /// too).
        ///
        /// # Errors
        /// When the volume could not write it all.
        pub fn sync_volume(&self) -> io::Result<()> {
            #[cfg(target_os = "macos")]
            {
                use rustix::io::Errno;
                use std::os::fd::AsRawFd;
                // libSystem's since macOS 10.8 (`unistd.h`), which neither
                // rustix nor the libc crate declares.
                #[allow(unsafe_code)]
                unsafe extern "C" {
                    /// The volume holding the descriptor's file synced.
                    fn fsync_volume_np(fd: libc::c_int, flags: libc::c_int) -> libc::c_int;
                }
                /// `SYNC_VOLUME_WAIT`: returned once written, not when asked.
                const WAIT: libc::c_int = 0x02;
                let unable = |result: rustix::io::Result<()>| match result {
                    Err(Errno::INVAL | Errno::NOTSUP | Errno::ROFS | Errno::NOTTY) | Ok(()) => {
                        Ok(())
                    }
                    Err(e) => Err(io::Error::from(e)),
                };
                // SAFETY: a call on the descriptor this folder holds open;
                // no memory is passed.
                #[allow(unsafe_code)]
                let synced = unsafe { fsync_volume_np(self.0.as_raw_fd(), WAIT) };
                unable(if synced == 0 {
                    Ok(())
                } else {
                    Err(Errno::from_io_error(&io::Error::last_os_error()).unwrap_or(Errno::IO))
                })?;
                unable(rustix::fs::fsync(&self.0))?;
                unable(rustix::fs::fcntl_fullfsync(&self.0))
            }
            #[cfg(target_os = "linux")]
            {
                use rustix::io::Errno;
                rustix::fs::syncfs(&self.0)?;
                match rustix::fs::fsync(&self.0) {
                    Err(Errno::INVAL | Errno::NOTSUP | Errno::ROFS | Errno::NOSYS) | Ok(()) => {
                        Ok(())
                    }
                    Err(e) => Err(e.into()),
                }
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            {
                Err(crate::system::not_yet_words(crate::words!(
                    fs_sync_not_yet =
                        "Writing through to a drive is not available on { $system } yet",
                    system = crate::system::named(),
                    note = "Why a copy could not wait for the drive to write what it holds (before a drive is ejected): the system's name."
                )))
            }
        }

        /// Whether the folder was removed: it has no links left, while we
        /// hold it open.
        pub fn is_unlinked(&self) -> bool {
            rustix::fs::fstat(&self.0).is_ok_and(|st| st.st_nlink == 0)
        }

        /// Where the folder is now, wherever it moved: `None` when the
        /// system cannot say, or it was removed.
        pub fn path_now(&self) -> Option<PathBuf> {
            path_held(self.0.as_fd())
        }

        /// A path to `name` in the folder that holds wherever the folder
        /// moved: the kernel's own on Linux (`/proc/self/fd`), the folder's
        /// path now elsewhere.
        pub fn path_to(&self, name: &OsStr) -> Option<PathBuf> {
            #[cfg(target_os = "linux")]
            {
                use std::os::fd::AsRawFd;
                Some(
                    Path::new("/proc/self/fd")
                        .join(self.0.as_raw_fd().to_string())
                        .join(name),
                )
            }
            #[cfg(not(target_os = "linux"))]
            {
                Some(self.path_now()?.join(name))
            }
        }
    }
}

#[cfg(windows)]
pub use windows::Dir;

#[cfg(windows)]
mod windows {
    use std::fs::File;

    use parking_lot::Mutex;

    use super::{EntryKind, FileId, Listed, OsStr, Path, PathBuf, io};
    use crate::fs::win;

    /// A folder held open by a handle, and where it was last known to be:
    /// its entries are opened by their path in it.
    pub struct Dir {
        file: File,
        path: Mutex<PathBuf>,
        id: std::sync::OnceLock<FileId>,
    }

    impl Dir {
        /// Open the folder at `path`. I/O: a sleeping disk can hold it.
        ///
        /// # Errors
        /// When it is no folder, or cannot be opened.
        pub fn open(path: &Path) -> io::Result<Self> {
            let file = win::open(path, true, true)?;
            if win::info(&file)?.kind != EntryKind::Directory {
                return Err(io::Error::from(io::ErrorKind::NotADirectory));
            }
            Ok(Self {
                file,
                path: Mutex::new(path.to_path_buf()),
                id: std::sync::OnceLock::new(),
            })
        }

        /// The folder `name` in this one, never through a link (a
        /// symbolic link or a junction there fails), by its path in the
        /// folder: what a walk that must not leave the folders it was
        /// given opens (`op::access`).
        ///
        /// # Errors
        /// When it is no folder, a link, or cannot be opened.
        pub(crate) fn open_folder(&self, name: &OsStr) -> io::Result<Self> {
            let path = self
                .path_to(name)
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            let file = win::open(&path, true, false)?;
            if win::info(&file)?.kind != EntryKind::Directory {
                return Err(io::Error::from(io::ErrorKind::NotADirectory));
            }
            Ok(Self {
                file,
                path: Mutex::new(path),
                id: std::sync::OnceLock::new(),
            })
        }

        /// The volume the folder is on, as its entries' identities say it.
        ///
        /// # Errors
        /// When the folder cannot be asked.
        pub fn device(&self) -> io::Result<u64> {
            Ok(win::identity(&self.file)?.dev)
        }

        /// The folder's own file, asked once: what tells its entries'
        /// names apart (`EntryId::in_folder`).
        ///
        /// # Errors
        /// When the folder cannot be asked.
        pub fn identity(&self) -> io::Result<FileId> {
            if let Some(id) = self.id.get() {
                return Ok(*id);
            }
            let id = win::identity(&self.file)?;
            Ok(*self.id.get_or_init(|| id))
        }

        /// The number of the mount the folder is on, where its program
        /// makes inode numbers up (`reach::mount_of`): none Windows lists.
        ///
        /// # Errors
        /// When the folder cannot be asked.
        pub(crate) fn mount(&self) -> io::Result<u64> {
            self.identity().map(|id| crate::fs::reach::mount_of(id.dev))
        }

        /// The names the folder holds now, `.` and `..` left out, read as
        /// the iterator is walked, each with the ID its record carries.
        ///
        /// # Errors
        /// When the folder cannot be read; each batch read may fail too.
        pub fn read(&self) -> io::Result<impl Iterator<Item = io::Result<Listed>> + use<>> {
            let listing = win::Listing::new(win::reopen(&self.file)?);
            Ok(listing.map(|listed| {
                listed.map(|l| Listed {
                    name: l.name,
                    ino: l.ino,
                    kind: l.kind,
                    hidden: l.hidden,
                })
            }))
        }

        /// # Errors
        /// Always, for now.
        #[allow(clippy::unused_self)]
        pub fn sync_volume(&self) -> io::Result<()> {
            Err(crate::system::not_yet_words(crate::words!(
                fs_sync_not_yet = "Writing through to a drive is not available on { $system } yet",
                system = crate::system::named(),
                note = "Why a copy could not wait for the drive to write what it holds (before a drive is ejected): the system's name."
            )))
        }

        /// Whether the folder was removed while we hold it open.
        pub fn is_unlinked(&self) -> bool {
            win::info(&self.file).is_ok_and(|info| info.deleting)
        }

        /// Where the folder is now, wherever it moved; its entries are
        /// opened there from now on.
        pub fn path_now(&self) -> Option<PathBuf> {
            let now = win::path_now(&self.file)?;
            now.clone_into(&mut self.path.lock());
            Some(now)
        }

        /// The path of `name` in the folder, where the folder was last
        /// known to be.
        pub fn path_to(&self, name: &OsStr) -> Option<PathBuf> {
            Some(self.path.lock().join(name))
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// A file renamed is found by its number where it went, as the volume
    /// spells its path; gone, it is found nowhere.
    #[test]
    fn a_file_renamed_is_found_by_its_number() {
        use std::os::unix::fs::MetadataExt;

        let tmp = tempfile::tempdir().unwrap();
        let (old, new) = (tmp.path().join("it's old"), tmp.path().join("it's new"));
        std::fs::write(&old, b"x").unwrap();
        let ino = std::fs::metadata(&old).unwrap().ino();
        let folder = Dir::open(tmp.path()).unwrap();
        std::fs::rename(&old, &new).unwrap();
        let now = folder.path_of(ino).unwrap();
        assert_eq!(now.file_name(), Some(OsStr::new("it's new")), "{now:?}");
        assert_eq!(
            std::fs::metadata(&now).unwrap().ino(),
            ino,
            "the file, however the volume spells its folder"
        );
        std::fs::remove_file(&new).unwrap();
        assert!(folder.path_of(ino).is_err(), "gone");
    }

    /// A volume is written out whole, what is below the folder included,
    /// and says no failure where nothing failed: `fsync_volume_np` found
    /// and answering. On a Mac alone: Linux's `syncfs` of the home's volume
    /// would wait for everything else written there.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_volume_written_out_says_no_failure() {
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let folder = Dir::open(tmp.path()).unwrap();
        std::fs::create_dir(tmp.path().join("l'été")).unwrap();
        std::fs::write(tmp.path().join("l'été/it's new"), b"x").unwrap();
        folder.sync_volume().unwrap();
    }
}
