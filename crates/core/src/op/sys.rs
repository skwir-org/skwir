//! What the built-in operations ask of the system, one function each, so
//! `builtin.rs` says what an operation means and this file how each
//! system does it (ADR-035). Errors are `std::io::Error`s: their kind
//! (`CrossesDevices`, `AlreadyExists`) is what the operations read, on
//! every system alike. What is not written for a system yet says so
//! ([`crate::system::not_yet`]).

use std::fs::{File, FileType, Metadata, Permissions};
use std::io;
use std::path::Path;

/// `clonefile`'s flag that clones a link itself, not what it leads to
/// (`<sys/clonefile.h>`; `libc` names it not).
#[cfg(target_os = "macos")]
const CLONE_NOFOLLOW: u32 = 0x0001;

/// Rename `from` to `to`, refusing to replace what is there
/// (`AlreadyExists`); across volumes it fails with `CrossesDevices`. What
/// it places out of a staging folder is noted, for the folder's removal
/// to leave it where its volume lists it still (`staging::moving`).
pub(crate) fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    super::staging::moving(from, to, || renamed_noreplace(from, to))
}

/// [`rename_noreplace`], nothing noted.
fn renamed_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::io::Errno;
        // Many FUSE filesystems (sshfs, bindfs, exfat-fuse) and some
        // network ones take no flags (macOS says so with ENOTSUP): look,
        // then rename. What appears in between is replaced; nothing better
        // is offered there.
        let takes_no_flags = |e: Errno| {
            matches!(e, Errno::INVAL | Errno::NOSYS)
                || (cfg!(target_os = "macos") && e == Errno::NOTSUP)
        };
        match rustix::fs::renameat_with(
            rustix::fs::CWD,
            from,
            rustix::fs::CWD,
            to,
            rustix::fs::RenameFlags::NOREPLACE,
        ) {
            Err(e) if takes_no_flags(e) && std::fs::symlink_metadata(to).is_err() => {
                std::fs::rename(from, to)
            }
            Err(e) if takes_no_flags(e) => Err(Errno::EXIST.into()),
            r => r.map_err(io::Error::from),
        }
    }
    #[cfg(windows)]
    {
        crate::fs::win::rename_noreplace(from, to)
    }
}

/// Exchange `a` and `b` at once: each takes the other's place. Refused on
/// Windows, which cannot.
pub(super) fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            a,
            rustix::fs::CWD,
            b,
            rustix::fs::RenameFlags::EXCHANGE,
        )
        .map_err(io::Error::from)
    }
    // Windows has no exchange of two names in one step: a swap there is
    // refused rather than done in three renames another program could
    // see half done.
    #[cfg(windows)]
    {
        let _ = (a, b);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            crate::words!(
                sys_swap_windows = "Windows cannot swap two names in one step",
                note = "Why two files' names are not exchanged, on Windows."
            ),
        ))
    }
}

/// The largest file a FAT volume keeps (FAT12, 16 and 32 alike): a file's
/// length is 32 bits in its folder's record. Its systems refuse a write
/// past it (`EFBIG`, `ERROR_FILE_TOO_LARGE`).
pub(super) const FAT_MOST: u64 = 0xFFFF_FFFF;

/// The largest file the volume `dir` is on keeps, where it keeps less
/// than any file asks: a FAT volume's [`FAT_MOST`] (USB sticks, SD cards,
/// cameras' cards), read from what the system says the volume is
/// (`statfs`, `GetVolumeInformationW`). `None` for any other, or where it
/// cannot be told. One call of the system's, which waits on a remote that
/// does not answer: asked through `StepContext::largest_in`, which asks no
/// remote, only of a file larger than [`FAT_MOST`] (no volume keeps less),
/// once per folder.
pub(super) fn largest_file(dir: &Path) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        const MSDOS_SUPER_MAGIC: u64 = 0x4d44;
        let fs = rustix::fs::statfs(dir).ok()?;
        // The kernel's `vfat` and `msdos`; exFAT (`0x2011bab0`) keeps any.
        (u64::try_from(fs.f_type).ok()? == MSDOS_SUPER_MAGIC).then_some(FAT_MOST)
    }
    #[cfg(target_os = "macos")]
    {
        let fs = rustix::fs::statfs(dir).ok()?;
        let name: Vec<u8> = fs
            .f_fstypename
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| c.cast_unsigned())
            .collect();
        (name == b"msdos").then_some(FAT_MOST)
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{GetVolumeInformationW, GetVolumePathNameW};
        // MAX_PATH and a system's name, with their ends.
        const ROOT: u32 = 261;
        const SYSTEM: u32 = 32;
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let mut root = [0u16; ROOT as usize];
        let mut system = [0u16; SYSTEM as usize];
        // SAFETY: a NUL-ended path, and places of the lengths given for
        // what is asked; what is not asked is null.
        #[allow(unsafe_code)]
        let asked = unsafe {
            GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), ROOT) != 0
                && GetVolumeInformationW(
                    root.as_ptr(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    system.as_mut_ptr(),
                    SYSTEM,
                ) != 0
        };
        let end = system.iter().position(|c| *c == 0).unwrap_or(system.len());
        // "FAT", "FAT32" (and "FAT12", "FAT16"); "exFAT" keeps any.
        (asked && String::from_utf16_lossy(&system[..end]).starts_with("FAT")).then_some(FAT_MOST)
    }
}

/// Make `dst` share `src`'s blocks (a reflink) where the filesystem can;
/// false where it cannot, and the bytes are to be copied.
pub(super) fn clone_file(src: &File, dst: &File) -> bool {
    #[cfg(target_os = "linux")]
    {
        rustix::fs::ioctl_ficlone(dst, src).is_ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (src, dst);
        false
    }
}

/// Copy the file `src` to `dst` (which is not there yet) in one call of
/// the system's, where it keeps more than the bytes: on Windows
/// `CopyFileExW`, its alternate streams (a download's mark), attributes
/// and times with it; on macOS `clonefile`, which shares the blocks on
/// APFS and keeps the attributes, mode and times, used where they are to
/// be kept (`keep_attributes`). `wrote` is told the
/// bytes written so far, and stops the copy when it says no. With
/// `flush` ([`flushed_as_closed`]), Windows' copy is on its drive once
/// made: flushed through its own handle as its copy ends, else (Wine's
/// copy tells its routine nothing) opened again for it. `None` where the
/// bytes are copied here (`copy_range`, a buffer): Linux, and a Mac
/// volume that clones nothing.
// One signature on every system: Windows' always copies, Linux's never.
#[cfg_attr(not(target_os = "macos"), allow(clippy::unnecessary_wraps))]
pub(super) fn copy_whole(
    src: &Path,
    dst: &Path,
    keep_attributes: bool,
    flush: bool,
    wrote: &mut dyn FnMut(u64) -> bool,
) -> Option<io::Result<Whole>> {
    #[cfg(windows)]
    {
        let _ = keep_attributes;
        Some(
            crate::fs::win::copy_file(src, dst, flush, wrote).and_then(|flushed| {
                if flush && !flushed {
                    flush_file(dst)?;
                }
                Ok(Whole::Copied)
            }),
        )
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let _ = flush;
        // A clone keeps every attribute: not for a copy asked without.
        if !keep_attributes {
            return None;
        }
        let (Ok(from), Ok(to)) = (
            std::ffi::CString::new(src.as_os_str().as_bytes()),
            std::ffi::CString::new(dst.as_os_str().as_bytes()),
        ) else {
            return None;
        };
        // SAFETY: both are NUL-terminated paths that outlive the call.
        #[allow(unsafe_code)]
        let cloned = unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), CLONE_NOFOLLOW) };
        if cloned != 0 {
            let error = io::Error::last_os_error();
            // Not APFS, or another volume: the bytes are copied here.
            return match error.raw_os_error() {
                Some(libc::ENOTSUP | libc::EXDEV) => None,
                _ => Some(Err(error)),
            };
        }
        // Shared, not copied: its bytes say nothing of a speed (ADR-113).
        let _ = wrote;
        Some(Ok(Whole::Cloned))
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (src, dst, keep_attributes, flush, wrote);
        None
    }
}

/// How the system made a whole copy ([`copy_whole`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whole {
    /// Its bytes copied, told as they went (Windows').
    #[cfg_attr(not(windows), allow(dead_code))]
    Copied,
    /// Its blocks shared (APFS's `clonefile`): no byte moved.
    Cloned,
}

/// The devices of a file read and of one written (their metadata): what
/// the kernel refusing to copy between them is remembered by.
// One signature on every system: Unix always says them, Windows never.
#[cfg_attr(unix, allow(clippy::unnecessary_wraps))]
pub(super) fn devices(src: &std::fs::Metadata, dst: &std::fs::Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((src.dev(), dst.dev()))
    }
    #[cfg(not(unix))]
    {
        let _ = (src, dst);
        None
    }
}

/// Whether the file holds holes: fewer blocks than its length needs (a
/// Mac's APFS keeps holes as Linux's filesystems do; its HFS+ keeps none,
/// so a file there never says so). A Mac's compressed file (`decmpfs`,
/// `UF_COMPRESSED`: what `ditto --hfsCompression` and the system's own
/// make) holds fewer blocks than its length for its compression, never a
/// hole: it is copied whole, never asked where its data is.
pub(super) fn is_sparse(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    if std::os::macos::fs::MetadataExt::st_flags(meta) & libc::UF_COMPRESSED != 0 {
        return false;
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks().saturating_mul(512) < meta.len()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = meta;
        false
    }
}

/// The next stretch of data in `file` at or after `from`, up to the hole
/// after it: `None` once only a hole is left.
///
/// # Errors
/// When the file cannot be asked.
pub(super) fn next_data(file: &File, from: u64) -> io::Result<Option<(u64, u64)>> {
    // macOS answers as Linux does (`SEEK_DATA`, `SEEK_HOLE`; `ENXIO` past
    // the last data) where its filesystem can say; one that cannot (no
    // generic answer, as Linux's `generic_file_llseek`) refuses the seek,
    // and the rest of the file is taken for data, as Linux takes it.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::{SeekFrom, seek};
        #[cfg(target_os = "macos")]
        let all_data = |e: rustix::io::Errno| -> io::Result<Option<(u64, u64)>> {
            use rustix::io::Errno;
            match e {
                Errno::INVAL | Errno::NOTTY | Errno::NOTSUP | Errno::OPNOTSUPP => {
                    let len = file.metadata()?.len();
                    Ok((from < len).then_some((from, len)))
                }
                e => Err(e.into()),
            }
        };
        #[cfg(not(target_os = "macos"))]
        let all_data = |e: rustix::io::Errno| -> io::Result<Option<(u64, u64)>> { Err(e.into()) };
        let data = match seek(file, SeekFrom::Data(from)) {
            Ok(data) => data,
            Err(rustix::io::Errno::NXIO) => return Ok(None),
            Err(e) => return all_data(e),
        };
        match seek(file, SeekFrom::Hole(data)) {
            Ok(hole) => Ok(Some((data, hole))),
            Err(e) => all_data(e).map(|all| all.map(|(_, len)| (data, len))),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (file, from);
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// [`copy_range`] at `at` in both files, leaving their offsets alone.
#[cfg_attr(not(target_os = "linux"), allow(clippy::unnecessary_wraps))]
pub(super) fn copy_range_at(
    src: &File,
    dst: &File,
    at: u64,
    len: usize,
) -> io::Result<Option<usize>> {
    #[cfg(target_os = "linux")]
    {
        use rustix::io::Errno;
        let (mut from, mut to) = (at, at);
        match rustix::fs::copy_file_range(src, Some(&mut from), dst, Some(&mut to), len) {
            Ok(n) => Ok(Some(n)),
            Err(Errno::XDEV | Errno::NOSYS | Errno::INVAL | Errno::OPNOTSUPP | Errno::PERM) => {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (src, dst, at, len);
        Ok(None)
    }
}

/// Copy up to `len` bytes from `src` to `dst` at their offsets, in the
/// kernel: `Some(n)` copied (0 is not trusted as the end, some
/// filesystems say it early), `None` where the kernel cannot, and a
/// buffer is to take over from where both offsets are.
#[cfg_attr(not(target_os = "linux"), allow(clippy::unnecessary_wraps))]
pub(super) fn copy_range(src: &File, dst: &File, len: usize) -> io::Result<Option<usize>> {
    #[cfg(target_os = "linux")]
    {
        use rustix::io::Errno;
        match rustix::fs::copy_file_range(src, None, dst, None, len) {
            Ok(n) => Ok(Some(n)),
            // Across filesystems, or a filesystem that cannot (procfs, a
            // few FUSE).
            Err(Errno::XDEV | Errno::NOSYS | Errno::INVAL | Errno::OPNOTSUPP | Errno::PERM) => {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (src, dst, len);
        Ok(None)
    }
}

/// Hand the drive what `file` holds in memory of its `len` bytes from
/// `from`, without waiting; or, `wait`, wait until the drive has them
/// all (`sync_file_range`). Their data only: the file's size and name,
/// and the drive's own cache, are its volume's write-out
/// (`Dir::sync_volume`). Of a file a program writes
/// ([`written_by_a_program`]) it reaches nothing. A Mac hands no range
/// alone: nothing is handed, and a wait syncs the whole file (`fsync`,
/// its data to the drive), once the drive holds the next range as on
/// Linux.
pub(super) fn write_range(file: &File, from: u64, len: u64, wait: bool) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let _ = (from, len);
        if wait {
            rustix::fs::fsync(file)?;
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let flags = if wait {
            libc::SYNC_FILE_RANGE_WAIT_BEFORE
                | libc::SYNC_FILE_RANGE_WRITE
                | libc::SYNC_FILE_RANGE_WAIT_AFTER
        } else {
            libc::SYNC_FILE_RANGE_WRITE
        };
        let too_far = |_| io::Error::from(io::ErrorKind::InvalidInput);
        let (from, len) = (
            from.try_into().map_err(too_far)?,
            len.try_into().map_err(too_far)?,
        );
        // SAFETY: a call on a descriptor `file` holds open; no memory is
        // passed. rustix has no `sync_file_range`.
        #[allow(unsafe_code)]
        let done = unsafe { libc::sync_file_range(file.as_raw_fd(), from, len, flags) };
        if done == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (file, from, len, wait);
        Err(write_through_not_yet())
    }
}

/// Writing a copy through to its drive as it goes has no implementation on
/// this system yet.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn write_through_not_yet() -> io::Error {
    crate::system::not_yet_words(crate::words!(
        sys_write_through_not_yet =
            "Writing through to a drive is not available on { $system } yet",
        system = crate::system::named(),
        note = "Why a copy to a removable drive is not written out as it goes. system: the system's name (macOS, Windows)."
    ))
}

/// Whether a copy into `dest_dir` is written through to its drive by
/// Skwir (`op::pace`): on Linux and a Mac, onto a drive the user can
/// unplug (`fs::volume::is_removable`), where the kernel keeps what is
/// written in memory for as long as it likes. Not on Windows, which writes
/// a removable drive through itself (quick removal, its default) and
/// writes out no volume for a user who is no administrator: asked there,
/// a copy's end would fail (`Dir::sync_volume`).
pub(super) fn written_through(dest_dir: &Path) -> bool {
    cfg!(any(target_os = "linux", target_os = "macos")) && crate::fs::volume::is_removable(dest_dir)
}

/// Whether a copy into `dest_dir` (a file's, or one in its folder) is
/// on its drive once made ([`copy_whole`]'s `flush`: `FlushFileBuffers`
/// on the copy's own handle as its copy ends, which no administrator
/// needs, as a whole volume's would), and a move's names before its
/// original is removed ([`flush_names`]): on Windows, onto a drive plugged
/// in by hand (`fs::volume::is_removable`: a USB disk Windows calls fixed
/// too, as on Linux and a Mac), which it writes through itself only under its Quick
/// removal policy (its default), where this costs nothing. Set to Better
/// performance, it keeps what is written in memory, and a stick pulled
/// out unejected would lose a copy, and a move's original with it.
/// Linux's and a Mac's are written through as they go
/// ([`written_through`]). Asks the system, not the drive.
pub(super) fn flushed_as_closed(dest_dir: &Path) -> bool {
    cfg!(windows) && crate::fs::volume::is_removable(dest_dir)
}

/// Have the drive hold the names of what is at `path`, a copy just
/// placed whose files were flushed as they were made
/// ([`flushed_as_closed`]): the record of it in its folder, and of what
/// each folder of it holds (Windows: `FlushFileBuffers` on each folder,
/// where the volume flushes one, as FAT does: one that does not is no
/// failure). No file is opened again. A link is left, its target no part
/// of the copy. Elsewhere, nothing.
///
/// # Errors
/// When a folder of it cannot be listed.
// One signature on every system: Windows' may fail, the others never.
#[cfg_attr(not(windows), allow(clippy::unnecessary_wraps))]
pub(super) fn flush_names(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        /// Flush `dir` and each folder below it, deepest first.
        fn below(dir: &Path) -> io::Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    below(&entry.path())?;
                }
            }
            flush_folder(dir);
            Ok(())
        }
        if std::fs::symlink_metadata(path)?.is_dir() {
            below(path)?;
        }
        if let Some(parent) = path.parent() {
            flush_folder(parent);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

/// Ask the drive to hold what the folder `dir` names (Windows:
/// `FlushFileBuffers` on it), where its volume flushes a folder: one that
/// does not, or that cannot be opened for it, is no failure.
#[cfg(windows)]
fn flush_folder(dir: &Path) {
    use std::os::windows::fs::OpenOptionsExt;
    // `FILE_FLAG_BACKUP_SEMANTICS`: what opens a folder.
    const FOLDER: u32 = 0x0200_0000;
    if let Ok(folder) = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(FOLDER)
        .open(dir)
    {
        let _ = folder.sync_all();
    }
}

/// Have the drive hold the file at `path`, a copy just made that was not
/// flushed as it was made ([`copy_whole`]: Wine's copy tells its routine
/// nothing), and its record (Windows: `FlushFileBuffers`, opened again):
/// a read-only one opened to its owner for it, and given its mode back.
#[cfg(windows)]
fn flush_file(path: &Path) -> io::Result<()> {
    let flush = || {
        std::fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .sync_all()
    };
    let own = std::fs::symlink_metadata(path)?.permissions();
    if open_to_owner(&own) {
        return flush();
    }
    std::fs::set_permissions(path, opened_to_owner(&own))?;
    let flushed = flush();
    std::fs::set_permissions(path, own)?;
    flushed
}

/// Whether a program, not the kernel, writes the volume `dir` is on
/// (FUSE: ntfs-3g, exfat-fuse). A file's bytes pass to it as they are
/// written, so none wait in the file's memory for [`write_range`]: what
/// it wrote only the volume's write-out reaches.
pub(super) fn written_by_a_program(dir: &crate::fs::Dir) -> bool {
    #[cfg(target_os = "linux")]
    {
        const FUSE_SUPER_MAGIC: u64 = 0x6573_5546;
        rustix::fs::fstatfs(dir.fd())
            .is_ok_and(|fs| u64::try_from(fs.f_type).is_ok_and(|t| t == FUSE_SUPER_MAGIC))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = dir;
        false
    }
}

/// Whether `kind` is a named pipe.
pub(super) fn is_fifo(kind: FileType) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileTypeExt::is_fifo(&kind)
    }
    #[cfg(not(unix))]
    {
        let _ = kind;
        false
    }
}

/// Whether `kind` is a socket.
pub(super) fn is_socket(kind: FileType) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileTypeExt::is_socket(&kind)
    }
    #[cfg(not(unix))]
    {
        let _ = kind;
        false
    }
}

/// Make a new named pipe at `dst`, with the permissions `like` has.
pub(super) fn make_fifo(dst: &Path, like: &Metadata) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        rustix::fs::mknodat(
            rustix::fs::CWD,
            dst,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(like.permissions().mode() & 0o7777),
            0,
        )
        .map_err(io::Error::from)
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::PermissionsExt;
        let path = std::ffi::CString::new(dst.as_os_str().as_bytes())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mode = libc::mode_t::try_from(like.permissions().mode() & 0o7777).unwrap_or(0o600);
        // SAFETY: a NUL-terminated path that outlives the call.
        #[allow(unsafe_code)]
        let result = unsafe { libc::mkfifo(path.as_ptr(), mode) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(windows)]
    {
        let _ = (dst, like);
        Err(crate::system::not_yet_words(crate::words!(
            sys_pipe_not_yet = "Copying a pipe is not available on { $system } yet",
            system = crate::system::named(),
            note = "Why a named pipe is not copied. system: the system's name (Windows)."
        )))
    }
}

/// Make a link at `dst` that says `target`, a copy of a link of `kind`:
/// on Windows a link to a folder is made as one.
pub(super) fn symlink_like(target: &Path, dst: &Path, kind: FileType) -> io::Result<()> {
    #[cfg(unix)]
    {
        let _ = kind;
        std::os::unix::fs::symlink(target, dst)
    }
    #[cfg(windows)]
    {
        if std::os::windows::fs::FileTypeExt::is_symlink_dir(&kind) {
            std::os::windows::fs::symlink_dir(target, dst)
        } else {
            std::os::windows::fs::symlink_file(target, dst)
        }
    }
}

/// Make a new link at `dst` that says `target`, a folder when `folder`:
/// on Windows a link to a folder is made as one.
pub(super) fn symlink_to(target: &Path, dst: &Path, folder: bool) -> io::Result<()> {
    #[cfg(unix)]
    {
        let _ = folder;
        std::os::unix::fs::symlink(target, dst)
    }
    #[cfg(windows)]
    {
        if folder {
            std::os::windows::fs::symlink_dir(target, dst)
        } else {
            std::os::windows::fs::symlink_file(target, dst)
        }
    }
}

/// Remove the link at `link`, never what it leads to: on Windows a link
/// to a folder is removed as a folder.
pub(super) fn remove_link(link: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        if std::fs::symlink_metadata(link)?
            .file_type()
            .is_symlink_dir()
        {
            return std::fs::remove_dir(link);
        }
    }
    std::fs::remove_file(link)
}

/// Remove the entry `name` of the folder `dir` holds open: a `folder` as
/// `rmdir` does (refused while it holds anything: `DirectoryNotEmpty`),
/// anything else as `unlink` does, a link never followed. On Unix through
/// the folder's descriptor, so no link put in place of a folder above it
/// leads the removal elsewhere; on Windows by its path in the folder,
/// a link to a folder removed as a folder, and what is marked read-only
/// (which Windows refuses to remove, and `remove_dir_all` removes) unmarked
/// first.
pub(super) fn remove_at(
    dir: &crate::fs::Dir,
    name: &std::ffi::OsStr,
    folder: bool,
) -> io::Result<()> {
    #[cfg(unix)]
    {
        let flags = if folder {
            rustix::fs::AtFlags::REMOVEDIR
        } else {
            rustix::fs::AtFlags::empty()
        };
        rustix::fs::unlinkat(dir.fd(), name, flags).map_err(io::Error::from)
    }
    #[cfg(windows)]
    {
        let path = dir
            .path_to(name)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let remove = |path: &Path| {
            if folder {
                std::fs::remove_dir(path)
            } else {
                remove_link(path)
            }
        };
        match remove(&path) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                let meta = std::fs::symlink_metadata(&path)?;
                if meta.file_type().is_symlink() || !meta.permissions().readonly() {
                    return Err(e);
                }
                let mut permissions = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)] // Not Unix: no bits for others.
                permissions.set_readonly(false);
                std::fs::set_permissions(&path, permissions)?;
                remove(&path)
            }
            removed => removed,
        }
    }
}

/// Remove the entry `name` of the folder `dir` holds open, a `folder` only
/// when empty, only where `holds` says of what is there now (a stat of it,
/// a link not followed): `Ok(false)`, nothing removed, where it does not,
/// or where an entry not a folder is gone already. On Unix it is stat-ed,
/// then removed through the folder's descriptor ([`remove_at`]): what is
/// put under its name between the two (microseconds) is removed, a race
/// accepted; a folder is removed as `rmdir` removes it, not looked at
/// (only an empty one goes). On Windows it is looked at through a handle
/// of its own, opened never through a link, that deletes it
/// (`fs::win::delete_held`: POSIX semantics, a read-only mark no
/// refusal); where the volume refuses that (FAT, Wine), looked at so and
/// then removed by its path, as [`remove_at`] removes it. Refused for a
/// lock where `unlock` lets it ([`Unlock`], a Mac's), unlocked through
/// the folder's descriptor and tried once again.
pub(super) fn remove_listed(
    dir: &crate::fs::Dir,
    name: &std::ffi::OsStr,
    folder: bool,
    holds: impl FnOnce(&crate::fs::stat::Own) -> bool,
    unlock: Unlock,
) -> io::Result<bool> {
    let gone = |error: io::Error| {
        if !folder && error.kind() == io::ErrorKind::NotFound {
            Ok(false)
        } else {
            Err(error)
        }
    };
    #[cfg(unix)]
    {
        if !folder && !crate::fs::stat::own(dir, name).is_some_and(|now| holds(&now)) {
            return Ok(false);
        }
        let unlocked = || {
            // Both asked, never one skipped for the other.
            let entry = unlock != Unlock::No && unlock_at(dir, name);
            let holding = unlock == Unlock::Both && unlock_held(dir);
            entry || holding
        };
        match remove_at(dir, name, folder) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && unlocked() => {
                remove_at(dir, name, folder)
            }
            removed => removed,
        }
        .map_or_else(gone, |()| Ok(true))
    }
    #[cfg(windows)]
    {
        use crate::fs::win::{Held, delete_held};
        let _ = unlock;
        let path = dir
            .path_to(name)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let own = |info: &crate::fs::win::Info| crate::fs::stat::Own {
            id: info.id,
            kind: info.kind,
            mode: None,
            size: info.size,
            names: info.links,
            modified: info.modified,
            changed: info.changed,
            created: info.created,
            mount_root: None,
            link: None,
        };
        match delete_held(&path, |info| holds(&own(info))) {
            Ok(Held::Deleted) => Ok(true),
            Ok(Held::Other) => Ok(false),
            Ok(Held::Refused) => remove_at(dir, name, folder).map_or_else(gone, |()| Ok(true)),
            Err(error) => gone(error),
        }
    }
}

/// Close `file`, a copy just written, and say what closing it said. A
/// FUSE program sends there what it still held (sshfs its writes, rclone
/// and kio-fuse the whole file) and tells there what the server refused,
/// as NFS does: a file dropped never hears it, and `syncfs` is not passed
/// to a FUSE program.
pub(super) fn close(file: File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::fd::IntoRawFd;
        let fd = file.into_raw_fd();
        // SAFETY: `fd` was the file's own, taken from it, and is not used
        // again, whatever the call says.
        #[allow(unsafe_code)]
        let closed = unsafe { rustix::io::try_close(fd) };
        closed.map_err(Into::into)
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::IntoRawHandle;
        let handle = file.into_raw_handle();
        // SAFETY: `handle` was the file's own, taken from it, and is not
        // used again, whatever the call says.
        #[allow(unsafe_code)]
        let closed = unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
        if closed == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

/// Give the file at `path` (a link itself, never what it leads to) the
/// modification time `when`, its access time left: by its path, opened
/// on Windows alone.
pub(super) fn set_modified(path: &Path, when: std::time::SystemTime) -> io::Result<()> {
    #[cfg(unix)]
    {
        let since = when
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let times = rustix::fs::Timestamps {
            last_access: rustix::fs::Timespec {
                tv_sec: 0,
                tv_nsec: rustix::fs::UTIME_OMIT,
            },
            last_modification: rustix::fs::Timespec {
                tv_sec: i64::try_from(since.as_secs())
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?,
                tv_nsec: since.subsec_nanos().into(),
            },
        };
        rustix::fs::utimensat(
            rustix::fs::CWD,
            path,
            &times,
            rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
        )
        .map_err(Into::into)
    }
    #[cfg(windows)]
    {
        File::options().write(true).open(path)?.set_modified(when)
    }
}

/// Open the folder `dir` to set its times: as any file on Unix; on
/// Windows with the flag a folder needs and the right to write what is
/// said of it.
pub(super) fn open_to_set_times(dir: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        File::open(dir)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem as fs;
        std::fs::OpenOptions::new()
            .access_mode(fs::FILE_WRITE_ATTRIBUTES)
            .custom_flags(fs::FILE_FLAG_BACKUP_SEMANTICS)
            .open(dir)
    }
}

/// Recreating a foreign-owned folder changes which mode class applies to
/// this user. If its owner cannot refill it, keep the original directory
/// so Undo can still use the group/ACL access that allowed the merge.
pub(super) fn directory_can_be_recreated(meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        recreatable_as(meta.mode(), meta.uid(), rustix::process::geteuid().as_raw())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        true
    }
}

#[cfg(unix)]
fn recreatable_as(mode: u32, owner: u32, creator: u32) -> bool {
    owner == creator || mode & 0o700 == 0o700
}

#[cfg(all(test, unix))]
#[test]
fn foreign_directory_permissions_must_allow_the_new_owner_to_refill_it() {
    assert!(
        !recreatable_as(0o570, 100, 200),
        "group access would become owner access"
    );
    assert!(
        !recreatable_as(0o370, 100, 200),
        "the recreated owner must also list the folder"
    );
    assert!(recreatable_as(0o770, 100, 200));
    assert!(
        recreatable_as(0o500, 100, 100),
        "an owned empty read-only directory stays representable"
    );
}

/// Permissions retained by a removed directory's serialized inverse. Keep
/// the system explicit: a Unix mode is never interpreted as Windows access.
#[derive(
    Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "system", rename_all = "snake_case")]
pub(super) enum DirectoryPermissions {
    Unix { mode: u32 },
    Windows { read_only: bool },
}

impl DirectoryPermissions {
    pub(super) fn read(permissions: &Permissions) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            Self::Unix {
                mode: permissions.mode() & 0o7777,
            }
        }
        #[cfg(not(unix))]
        Self::Windows {
            read_only: permissions.readonly(),
        }
    }

    pub(super) fn apply(&self, path: &Path) -> io::Result<()> {
        match self {
            Self::Unix { mode } => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if mode & !0o7777 != 0 {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            crate::words!(
                                sys_bad_folder_permissions = "invalid directory permissions",
                                note = "Why a folder removed is not made again by its undo: the permissions it kept are none a folder can have."
                            ),
                        ));
                    }
                    mode_kept(std::fs::set_permissions(
                        path,
                        Permissions::from_mode(*mode),
                    ))
                }
                #[cfg(not(unix))]
                {
                    let _ = (mode, path);
                    Err(crate::system::not_yet_words(crate::words!(
                        sys_unix_permissions_not_yet = "Restoring Unix directory permissions is not available on { $system } yet",
                        system = crate::system::named(),
                        note = "Why a folder removed on Linux or macOS is not made again on another system by its undo. system: the system's name."
                    )))
                }
            }
            Self::Windows { read_only } => {
                #[cfg(windows)]
                {
                    let mut permissions = std::fs::metadata(path)?.permissions();
                    permissions.set_readonly(*read_only);
                    std::fs::set_permissions(path, permissions)
                }
                #[cfg(not(windows))]
                {
                    let _ = (read_only, path);
                    Err(crate::system::not_yet_words(crate::words!(
                        sys_windows_permissions_not_yet = "Restoring Windows directory permissions is not available on { $system } yet",
                        system = crate::system::named(),
                        note = "Why a folder removed on Windows is not made again on another system by its undo. system: the system's name."
                    )))
                }
            }
        }
    }
}

/// Permissions only the owner has, for a private staging folder; `None`
/// where a new folder's own are kept (Windows, whose folders inherit
/// their parent's access).
#[cfg_attr(unix, allow(clippy::unnecessary_wraps))]
pub(super) fn owner_only() -> Option<Permissions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    None
}

/// `current` opened to its owner, so what is inside can be written and
/// removed: a read-only folder made writable.
pub(super) fn opened_to_owner(current: &Permissions) -> Permissions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Permissions::from_mode(current.mode() | 0o700)
    }
    #[cfg(not(unix))]
    {
        let mut opened = current.clone();
        #[allow(clippy::permissions_set_readonly_false)] // Not Unix: no bits for others.
        opened.set_readonly(false);
        opened
    }
}

/// Whether this process may make names in the folder `dir`, as the system
/// answers for its user (owner, group, ACLs, a read-only mount). Elsewhere
/// than Unix, a folder's read-only mark keeps nothing out: yes, and what
/// its access list refuses fails as the item is placed.
pub(super) fn may_write_in(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use rustix::fs::{Access, access};
        access(dir, Access::WRITE_OK | Access::EXEC_OK).is_ok()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        true
    }
}

/// Whether `current` lets its owner write and walk what is inside.
pub(super) fn open_to_owner(current: &Permissions) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        current.mode() & 0o700 == 0o700
    }
    #[cfg(not(unix))]
    {
        !current.readonly()
    }
}

/// Put `path` in the trash, and say where it went, for its undo to bring
/// back that item and no other from the same path: on macOS
/// `trashItemAtURL`'s resulting path, the Mac's trash keeping no record of
/// where an item came from; on Windows the record (`$I`) of the Recycle
/// Bin's item it became, `None` where that cannot be told (the undo then
/// brings what was trashed last from its path). Linux's is the plan's own
/// (`builtin::trash_item`). An error is words, or holds the trash's own:
/// said where it is shown, in its reader's language (ADR-139).
#[cfg(not(target_os = "linux"))]
pub(super) fn trash_item(path: &Path) -> anyhow::Result<Option<std::path::PathBuf>> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let text = path.to_str().ok_or_else(|| {
            anyhow::Error::new(crate::words!(
                sys_path_not_utf8 = "{ $path } is no UTF-8 path",
                path = path,
                note = "Why a file is not put in the trash on macOS: its path is not text the system's trash takes."
            ))
        })?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(text));
        let mut landed = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, Some(&mut landed))
            .map_err(|e| {
                anyhow::Error::new(crate::words!(
                    sys_trash_refused = "trash { $path }: { $error }",
                    path = path,
                    error = e.to_string(),
                    note = "Why a file is not put in the trash on macOS, terse: its path, then what the system said."
                ))
            })?;
        let landed = landed
            .and_then(|url| url.path())
            .map(|p| std::path::PathBuf::from(p.to_string()));
        // Where it came from, which the trash keeps no record of (ADR-165).
        if let Some(landed) = &landed {
            let original = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            super::mac_trash::mark_item(landed, &original);
        }
        Ok(landed)
    }
    #[cfg(windows)]
    {
        // Held while the shell moves it into the Recycle Bin, which its
        // sharing allows (`fs::win::open`): where it is then is the bin's
        // item, its record beside it. The shell says neither, and two
        // items from one path (a replace undone: what replaced it trashed
        // after) are told apart by nothing else it keeps to the second.
        let held = crate::fs::win::open(path, false, false).ok();
        trash::delete(path)?;
        Ok(held
            .and_then(|file| crate::fs::win::path_now(&file))
            .and_then(|item| super::records::record_of(&item)))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Ok(trash::delete(path).map(|()| None)?)
    }
}

/// What setting a copy's mode said, unless its volume keeps no modes: one
/// that says so (`ENOTSUP`: GVfs's WebDAV and FTP through its bridge;
/// `ENOTTY`, kio-fuse's word for what its protocol does not do, which
/// setting a mode says nowhere else) keeps none of the copy's either, as
/// of anything written there. Its times are set as they can be already.
pub(super) fn mode_kept(set: io::Result<()>) -> io::Result<()> {
    match set {
        Err(e) if e.kind() == io::ErrorKind::Unsupported => Ok(()),
        #[cfg(unix)]
        Err(e) if e.raw_os_error() == Some(rustix::io::Errno::NOTTY.raw_os_error()) => Ok(()),
        set => set,
    }
}

/// What the system's trash holds, as the `trash` crate lists it; Linux's
/// is the plan's own (`trash_list`), which reads no server unasked, and a
/// Mac's (`mac_trash::Listed`), whose trash keeps no record.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn trash_list() -> anyhow::Result<Vec<trash::TrashItem>> {
    Ok(trash::os_limited::list()?)
}

/// Put `items` of the trash back where they came from. Linux's and a
/// Mac's are the plan's own (`builtin::restore_listed`).
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn trash_restore(items: Vec<trash::TrashItem>) -> anyhow::Result<()> {
    Ok(trash::os_limited::restore_all(items)?)
}

/// The flags that keep a file from being removed by its owner on a Mac:
/// Finder's Locked (`uchg`) and append-only (`uappnd`).
#[cfg(target_os = "macos")]
const LOCKS: u32 = libc::UF_IMMUTABLE | libc::UF_APPEND;

/// The flags that keep a file from being removed by anyone but an
/// administrator on a Mac, which its owner may not clear: the system's
/// immutable (`schg`) and append-only (`sappnd`).
#[cfg(target_os = "macos")]
const SYSTEM_LOCKS: u32 = libc::SF_IMMUTABLE | libc::SF_APPEND;

/// What may stand in the way of the user removing an entry on a Mac, as
/// [`held`] reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// It is another user's (root's included).
    pub others: bool,
    /// It is a folder (a link is none).
    pub folder: bool,
    /// How it is locked, if it is.
    pub lock: Option<Lock>,
}

/// How an entry is locked on a Mac ([`held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Read on a Mac alone: elsewhere only asked (`mac_trash::Holding`) and
// tested.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) enum Lock {
    /// By flags its owner may clear alone (`LOCKS`: Finder's Locked,
    /// append-only).
    Owners,
    /// By flags only an administrator may clear (`SYSTEM_LOCKS`), its
    /// owner's too or not.
    Systems,
}

/// What may stand in the way of the user removing the entry `path`, never
/// followed, on a Mac (`mac_trash::holding`). `None` where it cannot be
/// read, and off a Mac. One stat.
pub(super) fn held(path: &Path) -> Option<Held> {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt as _;
        use std::os::unix::fs::MetadataExt as _;
        let meta = std::fs::symlink_metadata(path).ok()?;
        let flags = meta.st_flags();
        Some(Held {
            others: meta.uid() != rustix::process::getuid().as_raw(),
            folder: meta.is_dir(),
            lock: if flags & SYSTEM_LOCKS != 0 {
                Some(Lock::Systems)
            } else if flags & LOCKS != 0 {
                Some(Lock::Owners)
            } else {
                None
            },
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        None
    }
}

/// What a removal a lock refused may unlock to try it again: an item of a
/// Mac's trash deleted for good, as Finder does once asked (ADR-165).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unlock {
    /// Nothing: a lock refuses.
    No,
    /// The entry removed alone (the folder holding it is not removed).
    Entry,
    /// The entry and the folder holding it, removed too.
    Both,
}

/// Unlock the entry `name` of the folder `dir` holds open, never
/// followed, on a Mac: the locks [`held`] says cleared through a
/// descriptor of its own, checked to be the entry stat-ed. A pipe, a
/// socket or a device is never opened: it stays locked, and its removal
/// says why. Whether a lock was cleared; never off a Mac.
#[cfg(unix)] // Windows' removal unmarks what is read-only alone (`remove_at`).
pub(super) fn unlock_at(dir: &crate::fs::Dir, name: &std::ffi::OsStr) -> bool {
    #[cfg(target_os = "macos")]
    {
        use rustix::fs::{AtFlags, FileType, Mode, OFlags};
        use std::os::fd::AsFd as _;
        let Ok(st) = rustix::fs::statat(dir.fd(), name, AtFlags::SYMLINK_NOFOLLOW) else {
            return false;
        };
        if st.st_flags & LOCKS == 0 {
            return false;
        }
        let how = match FileType::from_raw_mode(st.st_mode) {
            FileType::Directory => OFlags::DIRECTORY | OFlags::NOFOLLOW,
            FileType::RegularFile => OFlags::NOFOLLOW | OFlags::NONBLOCK,
            // The link itself.
            FileType::Symlink => OFlags::SYMLINK,
            _ => return false,
        };
        let Ok(fd) = rustix::fs::openat(
            dir.fd(),
            name,
            OFlags::RDONLY | OFlags::CLOEXEC | how,
            Mode::empty(),
        ) else {
            return false;
        };
        unlock_fd(fd.as_fd(), Some((st.st_dev, st.st_ino)))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (dir, name);
        false
    }
}

/// Unlock the folder `dir` holds open itself, on a Mac ([`unlock_at`]).
/// Whether a lock was cleared; never off a Mac.
#[cfg(unix)] // Windows' removal unmarks what is read-only alone (`remove_at`).
pub(super) fn unlock_held(dir: &crate::fs::Dir) -> bool {
    #[cfg(target_os = "macos")]
    {
        unlock_fd(dir.fd(), None)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dir;
        false
    }
}

/// The locks of what `fd` holds cleared, where it is the file `was`
/// names (device and number) when one is given.
#[cfg(target_os = "macos")]
fn unlock_fd(fd: std::os::fd::BorrowedFd<'_>, was: Option<(i32, u64)>) -> bool {
    use std::os::fd::AsRawFd as _;
    let Ok(st) = rustix::fs::fstat(fd) else {
        return false;
    };
    if was.is_some_and(|was| was != (st.st_dev, st.st_ino)) || st.st_flags & LOCKS == 0 {
        return false;
    }
    // SAFETY: a descriptor held open for the call; it reads nothing else.
    #[allow(unsafe_code)]
    let cleared = unsafe { libc::fchflags(fd.as_raw_fd(), st.st_flags & !LOCKS) };
    cleared == 0
}

/// What a change of access (`access.rs`, ADR-058) asks of the system: what
/// an item is, without following a link inside a folder; a hold on an
/// item through which its mode and group change, never through a link
/// or another file put in its place since; who the user is; and the umask
/// `chmod` applies to a clause that names no class.
pub(super) mod access {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;

    use crate::entry::FileId;
    use crate::fs::Dir;

    /// What a change of access reads of an item.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Meta {
        pub id: FileId,
        /// Its permission bits (`0o7777`). On Windows, the read-only
        /// attribute as the owner's write bit, the rest as Windows lets
        /// everyone have it.
        pub mode: u32,
        /// Its owner and group; `None` where they are not numbers
        /// (Windows).
        pub uid: Option<u32>,
        pub gid: Option<u32>,
        pub folder: bool,
        pub link: bool,
    }

    /// Who runs skwir: whose files it may change, and the groups it may
    /// give them to.
    #[derive(Clone, Debug)]
    pub struct Me {
        pub uid: u32,
        pub root: bool,
        pub groups: Vec<u32>,
    }

    impl Me {
        /// Whether a file of theirs may be given to the group `gid`, or
        /// given back to it.
        pub fn may_give(&self, gid: u32) -> bool {
            self.root || self.groups.contains(&gid)
        }

        /// Whether they may run a file of `mode` owned by `uid` and
        /// `gid`: by the run bit of the one class they are in, owner,
        /// else group, else others, as the system asks it; root by any.
        pub fn may_run(&self, mode: u32, uid: u32, gid: u32) -> bool {
            let bit = if self.root {
                0o111
            } else if uid == self.uid {
                0o100
            } else if self.groups.contains(&gid) {
                0o010
            } else {
                0o001
            };
            mode & bit != 0
        }
    }

    /// Why a file's group is not changed where groups are not numbers
    /// (Windows): one message for the plan's check and the step.
    pub fn group_not_yet() -> crate::words::Words {
        crate::words!(
            sys_group_not_yet = "Changing a file's group is not available on { $system } yet",
            system = crate::system::named(),
            note = "Why a file's group cannot be changed. system: the system's name (Windows)."
        )
    }

    /// The user skwir runs as and their groups; `None` where users are not
    /// numbers (Windows).
    #[cfg(unix)]
    #[allow(clippy::unnecessary_wraps)] // Windows' answer is `None`.
    pub fn me() -> Option<Me> {
        let uid = rustix::process::geteuid();
        let mut groups = vec![rustix::process::getegid().as_raw()];
        for group in rustix::process::getgroups().unwrap_or_default() {
            if !groups.contains(&group.as_raw()) {
                groups.push(group.as_raw());
            }
        }
        Some(Me {
            uid: uid.as_raw(),
            root: uid.is_root(),
            groups,
        })
    }

    #[cfg(windows)]
    pub fn me() -> Option<Me> {
        None
    }

    /// The umask, as `chmod` applies it to a clause naming no class: read
    /// on Linux from `/proc/self/status` (never by setting it and setting
    /// it back, which races with every thread creating a file meanwhile).
    /// skwir never changes it, so it is read once. `None` where it cannot
    /// be read (macOS, a Linux before 4.7 or without `/proc`). Windows
    /// keeps none: a mode there is the read-only attribute alone.
    // Windows' answer is always `Some(0)`; the others' may be `None`.
    #[cfg_attr(windows, allow(clippy::unnecessary_wraps))]
    pub fn umask() -> Option<u32> {
        #[cfg(target_os = "linux")]
        {
            static UMASK: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
            *UMASK.get_or_init(|| {
                let status = std::fs::read_to_string("/proc/self/status").ok()?;
                let line = status.lines().find_map(|l| l.strip_prefix("Umask:"))?;
                u32::from_str_radix(line.trim(), 8)
                    .ok()
                    .map(|mask| mask & 0o777)
            })
        }
        #[cfg(all(unix, not(target_os = "linux")))]
        {
            None
        }
        #[cfg(windows)]
        {
            Some(0)
        }
    }

    /// What a hold found in place of the item it was asked for.
    #[derive(Debug)]
    struct Replaced(crate::words::Words);

    impl std::fmt::Display for Replaced {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Display::fmt(&self.0, f)
        }
    }

    impl std::error::Error for Replaced {}

    /// Another file where the one asked for was.
    pub fn replaced() -> io::Error {
        io::Error::other(Replaced(crate::words!(
            sys_now_another_file = "it is now another file",
            note = "Why a change of access stopped: another file took the name of the one it acts on. Begins in lower case: said after the step's own words."
        )))
    }

    fn a_link() -> io::Error {
        io::Error::other(Replaced(crate::words!(
            sys_now_a_link = "it is a link now",
            note = "Why a change of access stopped: a link took the place of the file it acts on. Begins in lower case: said after the step's own words."
        )))
    }

    /// The folder at `path`, a link there followed, opened to be listed:
    /// the one `expect` names, not another put in its place since.
    pub fn open_top(path: &Path, expect: FileId) -> io::Result<Dir> {
        let folder = Dir::open(path)?;
        if folder_id(&folder)? == expect {
            Ok(folder)
        } else {
            Err(replaced())
        }
    }

    /// The folder `name` in `dir`, opened to be listed: the one `expect`
    /// names, never through a link (one put there since is said to be a
    /// link) nor another folder put in its place.
    pub fn open_folder(dir: &Dir, name: &OsStr, expect: FileId) -> io::Result<Dir> {
        match dir.open_folder(name) {
            Ok(folder) if folder_id(&folder)? == expect => Ok(folder),
            Ok(_) => Err(replaced()),
            Err(e) if stat_at(dir, name).is_ok_and(|meta| meta.link) => {
                let _ = e;
                Err(a_link())
            }
            Err(e) => Err(e),
        }
    }

    /// Whether `e` says the item asked for is not there any more: gone, a
    /// path through it gone, or another file (a link) in its place.
    pub fn is_gone(e: &io::Error) -> bool {
        matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ) || e
            .get_ref()
            .is_some_and(<dyn std::error::Error + Send + Sync>::is::<Replaced>)
    }

    // ---------------------------------------------------------------- Linux

    #[cfg(target_os = "linux")]
    use rustix::fs::{AtFlags, StatxFlags};

    #[cfg(target_os = "linux")]
    const ASKED: StatxFlags = StatxFlags::TYPE
        .union(StatxFlags::MODE)
        .union(StatxFlags::UID)
        .union(StatxFlags::GID)
        .union(StatxFlags::INO);

    #[cfg(target_os = "linux")]
    fn of(st: &rustix::fs::Statx) -> Meta {
        use rustix::fs::FileType;
        let mode = u32::from(st.stx_mode);
        let kind = FileType::from_raw_mode(mode);
        Meta {
            // As `fs::stat` names a file.
            id: crate::fs::stat::file(
                rustix::fs::makedev(st.stx_dev_major, st.stx_dev_minor),
                st.stx_ino,
            ),
            mode: mode & 0o7777,
            uid: Some(st.stx_uid),
            gid: Some(st.stx_gid),
            folder: kind == FileType::Directory,
            link: kind == FileType::Symlink,
        }
    }

    /// The item at `path`, what a link there leads to when `follow`.
    #[cfg(target_os = "linux")]
    pub fn stat(path: &Path, follow: bool) -> io::Result<Meta> {
        let flags = if follow {
            AtFlags::empty()
        } else {
            AtFlags::SYMLINK_NOFOLLOW
        };
        Ok(of(&rustix::fs::statx(rustix::fs::CWD, path, flags, ASKED)?))
    }

    /// The item `name` in `dir`, itself: a link is not followed.
    #[cfg(target_os = "linux")]
    pub fn stat_at(dir: &Dir, name: &OsStr) -> io::Result<Meta> {
        Ok(of(&rustix::fs::statx(
            dir.fd(),
            name,
            AtFlags::SYMLINK_NOFOLLOW,
            ASKED,
        )?))
    }

    /// The identity of the folder `dir` holds open, as [`stat`] says it.
    #[cfg(target_os = "linux")]
    pub fn folder_id(dir: &Dir) -> io::Result<FileId> {
        Ok(of(&rustix::fs::statx(
            dir.fd(),
            c"",
            AtFlags::EMPTY_PATH,
            ASKED,
        )?)
        .id)
    }

    /// An item held to change who may use it. On Linux a descriptor that
    /// opens nothing (`O_PATH`: no read access needed, a pipe or a device
    /// not opened), checked to be the item stat-ed and no link: its group
    /// changes through it (`fchownat` on the descriptor itself), its mode
    /// through `/proc/self/fd`, which names the very file it holds (as
    /// glibc's own `fchmodat` does for `AT_SYMLINK_NOFOLLOW`): Linux's
    /// `fchmodat` takes no flags before `fchmodat2` (6.6), and `fchmod`
    /// refuses such a descriptor.
    #[cfg(target_os = "linux")]
    pub struct Held(rustix::fd::OwnedFd);

    #[cfg(target_os = "linux")]
    impl Held {
        /// Hold the item at `path`, the one `expect` names; what a link
        /// there leads to when `follow`, else the item itself, which must
        /// be no link.
        pub fn path(path: &Path, expect: FileId, follow: bool) -> io::Result<Held> {
            use rustix::fs::{Mode, OFlags};
            let mut flags = OFlags::PATH | OFlags::CLOEXEC;
            if !follow {
                flags |= OFlags::NOFOLLOW;
            }
            Self::checked(rustix::fs::open(path, flags, Mode::empty())?, expect)
        }

        /// Hold the item `name` in `dir`, the one `expect` names, itself:
        /// a link put there since is refused.
        pub fn at(dir: &Dir, name: &OsStr, expect: FileId) -> io::Result<Held> {
            use rustix::fs::{Mode, OFlags};
            let fd = rustix::fs::openat(
                dir.fd(),
                name,
                OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
            Self::checked(fd, expect)
        }

        fn checked(fd: rustix::fd::OwnedFd, expect: FileId) -> io::Result<Held> {
            let held = Held(fd);
            let meta = held.stat()?;
            if meta.link {
                return Err(a_link());
            }
            if meta.id != expect {
                return Err(replaced());
            }
            Ok(held)
        }

        /// What the held item is now.
        pub fn stat(&self) -> io::Result<Meta> {
            Ok(of(&rustix::fs::statx(
                &self.0,
                c"",
                AtFlags::EMPTY_PATH,
                ASKED,
            )?))
        }

        /// Give it to the group `gid`.
        pub fn set_group(&self, gid: u32) -> io::Result<()> {
            rustix::fs::chownat(
                &self.0,
                c"",
                None,
                Some(rustix::fs::Gid::from_raw(gid)),
                AtFlags::EMPTY_PATH,
            )?;
            Ok(())
        }

        /// Set its permission bits to `mode`.
        pub fn set_mode(&self, mode: u32) -> io::Result<()> {
            use std::os::fd::AsRawFd;
            let at = format!("/proc/self/fd/{}", self.0.as_raw_fd());
            match rustix::fs::chmod(at.as_str(), rustix::fs::Mode::from_raw_mode(mode & 0o7777)) {
                Err(rustix::io::Errno::NOENT) if !Path::new("/proc/self/fd").is_dir() => {
                    Err(io::Error::other(crate::words!(
                        sys_no_proc =
                            "the system's /proc is not mounted, which changing access needs",
                        note = "Why a change of access failed on Linux: the system's /proc folder, through which it reaches the file, is missing."
                    )))
                }
                r => r.map_err(io::Error::from),
            }
        }
    }

    // ----------------------------------------------------- macOS (other Unix)

    #[cfg(all(unix, not(target_os = "linux")))]
    fn of(st: &rustix::fs::Stat) -> Meta {
        use rustix::fs::FileType;
        let kind = FileType::from_raw_mode(st.st_mode);
        Meta {
            id: crate::fs::stat::file(crate::fs::stat::device_number(st.st_dev), st.st_ino),
            mode: u32::from(st.st_mode) & 0o7777,
            uid: Some(st.st_uid),
            gid: Some(st.st_gid),
            folder: kind == FileType::Directory,
            link: kind == FileType::Symlink,
        }
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn follow_flags(follow: bool) -> rustix::fs::AtFlags {
        if follow {
            rustix::fs::AtFlags::empty()
        } else {
            rustix::fs::AtFlags::SYMLINK_NOFOLLOW
        }
    }

    /// The item at `path`, what a link there leads to when `follow`.
    #[cfg(all(unix, not(target_os = "linux")))]
    pub fn stat(path: &Path, follow: bool) -> io::Result<Meta> {
        Ok(of(&rustix::fs::statat(
            rustix::fs::CWD,
            path,
            follow_flags(follow),
        )?))
    }

    /// The item `name` in `dir`, itself: a link is not followed.
    #[cfg(all(unix, not(target_os = "linux")))]
    pub fn stat_at(dir: &Dir, name: &OsStr) -> io::Result<Meta> {
        Ok(of(&rustix::fs::statat(
            dir.fd(),
            name,
            rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
        )?))
    }

    /// The identity of the folder `dir` holds open, as [`stat`] says it.
    #[cfg(all(unix, not(target_os = "linux")))]
    pub fn folder_id(dir: &Dir) -> io::Result<FileId> {
        Ok(of(&rustix::fs::fstat(dir.fd())?).id)
    }

    /// An item held to change who may use it: its name in a folder held
    /// open (or its path), changed with `AT_SYMLINK_NOFOLLOW`, which these
    /// systems' `fchmodat` and `fchownat` take: a link put in its place
    /// since is changed itself, never what it leads to. Checked to be the
    /// item stat-ed when held.
    #[cfg(all(unix, not(target_os = "linux")))]
    pub struct Held {
        /// The folder it is named in; `None` for a path.
        dir: Option<rustix::fd::OwnedFd>,
        name: std::path::PathBuf,
        follow: bool,
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    impl Held {
        /// Hold the item at `path`, the one `expect` names; what a link
        /// there leads to when `follow`, else the item itself, which must
        /// be no link.
        pub fn path(path: &Path, expect: FileId, follow: bool) -> io::Result<Held> {
            Held {
                dir: None,
                name: path.to_path_buf(),
                follow,
            }
            .checked(expect)
        }

        /// Hold the item `name` in `dir`, the one `expect` names, itself.
        pub fn at(dir: &Dir, name: &OsStr, expect: FileId) -> io::Result<Held> {
            Held {
                dir: Some(dir.fd().try_clone_to_owned()?),
                name: name.into(),
                follow: false,
            }
            .checked(expect)
        }

        fn checked(self, expect: FileId) -> io::Result<Held> {
            let meta = self.stat()?;
            if meta.link {
                return Err(a_link());
            }
            if meta.id != expect {
                return Err(replaced());
            }
            Ok(self)
        }

        fn base(&self) -> rustix::fd::BorrowedFd<'_> {
            use rustix::fd::AsFd;
            self.dir.as_ref().map_or(rustix::fs::CWD, |dir| dir.as_fd())
        }

        /// What the held item is now.
        pub fn stat(&self) -> io::Result<Meta> {
            Ok(of(&rustix::fs::statat(
                self.base(),
                &self.name,
                follow_flags(self.follow),
            )?))
        }

        /// Give it to the group `gid`.
        pub fn set_group(&self, gid: u32) -> io::Result<()> {
            rustix::fs::chownat(
                self.base(),
                &self.name,
                None,
                Some(rustix::fs::Gid::from_raw(gid)),
                follow_flags(self.follow),
            )?;
            Ok(())
        }

        /// Set its permission bits to `mode`.
        pub fn set_mode(&self, mode: u32) -> io::Result<()> {
            let bits = rustix::fs::RawMode::try_from(mode & 0o7777).unwrap_or_default();
            rustix::fs::chmodat(
                self.base(),
                &self.name,
                rustix::fs::Mode::from_raw_mode(bits),
                follow_flags(self.follow),
            )?;
            Ok(())
        }
    }

    // -------------------------------------------------------------- Windows

    /// The item at `path`, what a link there leads to when `follow`.
    #[cfg(windows)]
    pub fn stat(path: &Path, follow: bool) -> io::Result<Meta> {
        use crate::entry::EntryKind;
        use crate::fs::win;
        let info = win::info(&win::open(path, false, follow)?)?;
        let meta = if follow {
            std::fs::metadata(path)?
        } else {
            std::fs::symlink_metadata(path)?
        };
        let folder = info.kind == EntryKind::Directory;
        let base = if folder { 0o777 } else { 0o666 };
        Ok(Meta {
            id: info.id,
            mode: if meta.permissions().readonly() {
                base & !0o222
            } else {
                base
            },
            uid: None,
            gid: None,
            folder,
            link: info.kind == EntryKind::Symlink,
        })
    }

    /// The item `name` in `dir`, itself: a link is not followed.
    #[cfg(windows)]
    pub fn stat_at(dir: &Dir, name: &OsStr) -> io::Result<Meta> {
        let path = dir
            .path_to(name)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        stat(&path, false)
    }

    /// The identity of the folder `dir` holds open.
    #[cfg(windows)]
    pub fn folder_id(dir: &Dir) -> io::Result<FileId> {
        dir.identity()
    }

    /// An item held to change who may use it: on Windows its path,
    /// checked to be the item stat-ed and no link when held, and changed
    /// by that path (a link put there between the two aside: see
    /// PORTING.md).
    #[cfg(windows)]
    pub struct Held {
        path: std::path::PathBuf,
        follow: bool,
    }

    #[cfg(windows)]
    impl Held {
        /// Hold the item at `path`, the one `expect` names; what a link
        /// there leads to when `follow`, else the item itself.
        pub fn path(path: &Path, expect: FileId, follow: bool) -> io::Result<Held> {
            Held {
                path: path.to_path_buf(),
                follow,
            }
            .checked(expect)
        }

        /// Hold the item `name` in `dir`, the one `expect` names, itself.
        pub fn at(dir: &Dir, name: &OsStr, expect: FileId) -> io::Result<Held> {
            let path = dir
                .path_to(name)
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            Self::path(&path, expect, false)
        }

        fn checked(self, expect: FileId) -> io::Result<Held> {
            let meta = self.stat()?;
            if meta.link {
                return Err(a_link());
            }
            if meta.id != expect {
                return Err(replaced());
            }
            Ok(self)
        }

        /// What the held item is now.
        pub fn stat(&self) -> io::Result<Meta> {
            stat(&self.path, self.follow)
        }

        /// Windows says no group by number.
        #[allow(clippy::unused_self)]
        pub fn set_group(&self, gid: u32) -> io::Result<()> {
            let _ = gid;
            Err(crate::system::not_yet_words(group_not_yet()))
        }

        /// The owner's write bit of `mode` as the read-only attribute.
        pub fn set_mode(&self, mode: u32) -> io::Result<()> {
            let mut permissions = std::fs::metadata(&self.path)?.permissions();
            permissions.set_readonly(mode & 0o200 == 0);
            std::fs::set_permissions(&self.path, permissions)
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// A compressed file (`ditto --hfsCompression`, as the system keeps
    /// its own) holds fewer blocks than its length, and no hole: it is
    /// copied whole, its data never asked of `SEEK_DATA`, and what is
    /// asked of a plain file finds it all data.
    #[test]
    fn a_compressed_file_is_no_sparse_one() {
        use std::os::macos::fs::MetadataExt as _;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let (plain, compressed) = (tmp.path().join("l'été.txt"), tmp.path().join("packed.txt"));
        std::fs::write(&plain, "it's text, said again and again. ".repeat(1 << 15)).unwrap();
        let made = std::process::Command::new("ditto")
            .arg("--hfsCompression")
            .args([&plain, &compressed])
            .status()
            .unwrap();
        assert!(made.success());
        let meta = std::fs::metadata(&compressed).unwrap();
        assert_ne!(meta.st_flags() & libc::UF_COMPRESSED, 0, "compressed");
        assert!(!super::is_sparse(&meta));
        assert_eq!(
            std::fs::read(&compressed).unwrap(),
            std::fs::read(&plain).unwrap()
        );
        let file = std::fs::File::open(&plain).unwrap();
        let len = file.metadata().unwrap().len();
        assert_eq!(super::next_data(&file, 0).unwrap(), Some((0, len)));
        assert_eq!(super::next_data(&file, len).unwrap(), None);
    }
}
