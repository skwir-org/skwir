//! What kind of drive a path is on, as the kernel describes it in sysfs
//! on Linux, as Foundation does on a Mac (ADR-035), as Windows names its
//! drive's type. Windows writes a removable drive through itself (its
//! default policy, quick removal).
//!
//! A drive that can be unplugged is written through (`op::builtin`): a copy
//! is on it, not in memory, when the copy says it is done, as Windows does
//! for removable drives. Devices that take a file over USB (a keyboard's or
//! a printer's firmware) are made for that, and one written to only when it
//! is unmounted may reset before the writes end and lose them.
//!
//! Where a lookup leads ([`Here`]) is read from the mount table too: a path
//! a file names is looked up only where that stays on this machine.

use std::path::{Component, Path, PathBuf, Prefix};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use std::time::{Duration, Instant};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use parking_lot::Mutex;

/// The buses a drive is plugged into by hand, as `lsblk` counts them for
/// HOTPLUG (util-linux's `hotplug_subsystems`).
#[cfg(target_os = "linux")]
const PLUGGED: [&str; 5] = ["usb", "ieee1394", "firewire", "pcmcia", "ccw"];

/// How deep device mapper and RAID layers are followed to the disks.
#[cfg(target_os = "linux")]
const LAYERS: u8 = 8;

/// Whether the volume holding `path` is one the user may let go of while
/// Skwir shows it, whose unmount nothing of Skwir's may refuse as busy
/// (ADR-149, amended): a remote, one mounted for the user
/// ([`user_mounted`]) or a drive that can be unplugged ([`is_removable`]).
/// Reads the table in memory, and asks the system of the drive as
/// [`is_removable`] does (sysfs; a Mac's `diskarbitrationd`; Windows' mount
/// manager and the drive's storage driver): on a worker.
pub fn lets_go(path: &Path) -> bool {
    crate::fs::reach::of(path).is_some()
        || crate::fs::reach::volume_of(path).is_some_and(|point| user_mounted(&point))
        || is_removable(path)
}

/// Whether `point` is where the system mounts what the user mounts and
/// lets go of: udisks' folders (`/run/media/<user>`, `/media/<user>`),
/// macOS's `/Volumes`. By its text alone.
pub fn user_mounted(point: &Path) -> bool {
    if cfg!(target_os = "macos") {
        return point.starts_with("/Volumes") && point != Path::new("/Volumes");
    }
    point.starts_with("/run/media") || point.starts_with("/media")
}

/// Whether `path` is on a drive the user plugs in by hand, by one rule on
/// every system ([`by_hand`]): its disk is on USB, Firewire or a memory
/// card's slot, or holds a medium that comes out. A drive inside the
/// computer or on PCI Express, Thunderbolt's included, is not. What is copied
/// onto one is written through (`op::sys::written_through`,
/// `flushed_as_closed`).
///
/// On Linux, as sysfs says: the disk's own flag, or a bus `lsblk` counts
/// as hot-plugged ([`PLUGGED`]: USB, Firewire, PC Card, s390's channels)
/// or an SD card, through any device mapper (LUKS) or RAID layer. Reads
/// sysfs: on a worker. A filesystem mounted from no block device (FUSE,
/// NFS) is not known to be on one.
///
/// On a Mac, the disk the volume is mounted from, as `DiskArbitration`
/// describes it (`DADeviceProtocol`, `DAMediaRemovable`, `look_up`): a
/// server's volume is mounted from none.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn is_removable(path: &Path) -> bool {
    let Ok(stat) = rustix::fs::stat(path) else {
        return false;
    };
    // Its number, whatever its width on this system.
    #[cfg(target_os = "linux")]
    let device = stat.st_dev;
    #[cfg(target_os = "macos")]
    let device = u64::from(stat.st_dev.cast_unsigned());
    // Asked once per step of a copy: an answer is kept a moment.
    let now = Instant::now();
    let mut known = KNOWN.lock();
    known.retain(|k| now.duration_since(k.asked) < KEEP);
    if let Some(k) = known.iter().find(|k| k.device == device) {
        return k.removable;
    }
    drop(known);
    let removable = look_up(path, device);
    KNOWN.lock().push(Known {
        device,
        removable,
        asked: now,
    });
    removable
}

/// [`is_removable`]'s answer on a Mac: the disk the volume holding `path`
/// is mounted from (`/dev/disk4s1`, as `statfs` names it; a server's is
/// none), by its bus and medium ([`device_removable`]).
#[cfg(target_os = "macos")]
fn look_up(path: &Path, _device: u64) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(st) = rustix::fs::statfs(path) else {
        return false;
    };
    let from: Vec<u8> = st
        .f_mntfromname
        .iter()
        .map(|c| c.cast_unsigned())
        .take_while(|b| *b != 0)
        .collect();
    device_removable(Path::new(std::ffi::OsStr::from_bytes(&from)))
}

/// What carries a drive, as far as being written through goes: one rule on
/// every system ([`by_hand`]), each system naming its buses its own way.
#[cfg(any(target_os = "macos", windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bus {
    /// A bus made to plug a drive into by hand: USB, Firewire, a memory
    /// card's slot.
    ByHand,
    /// Any other: inside the computer (SATA, `NVMe`, a Mac's own), on PCI Express
    /// (a Thunderbolt drive's), a disk image, or not said.
    Other,
}

#[cfg(any(target_os = "macos", windows, test))]
impl Bus {
    /// A Mac's name of the interconnect (`DiskArbitration`'s
    /// `DADeviceProtocol`, `IOKit`'s "Physical Interconnect"): `USB`,
    /// `FireWire`, `Secure Digital`; `PCI-Express` (a Thunderbolt drive's
    /// too), `SATA`, `Apple Fabric`, `Disk Image` are others.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn of_mac(protocol: &str) -> Bus {
        if ["USB", "FireWire", "Secure Digital"].contains(&protocol) {
            Bus::ByHand
        } else {
            Bus::Other
        }
    }

    /// Windows' `STORAGE_BUS_TYPE`, as its storage driver describes the
    /// disk: USB (7), 1394 (4), SD (12); `NVMe`, SATA, RAID, virtual are
    /// others, and so is MMC (13), which is a laptop's soldered eMMC as
    /// often as a card: one there is plugged in by hand by its medium
    /// alone ([`by_hand`]), as Linux takes an SD card and what says MMC
    /// only by the disk's own flag (`block_removable`).
    #[cfg(any(windows, test))]
    pub(crate) fn of_windows(bus: i32) -> Bus {
        if [WINDOWS_USB, WINDOWS_1394, WINDOWS_SD].contains(&bus) {
            Bus::ByHand
        } else {
            Bus::Other
        }
    }
}

/// Windows' numbers of the buses plugged by hand (`STORAGE_BUS_TYPE`'s
/// `BusTypeUsb`, `BusType1394`, `BusTypeSd`), and of MMC's
/// (`BusTypeMmc`), which is not one.
#[cfg(any(windows, test))]
const WINDOWS_USB: i32 = 7;
#[cfg(any(windows, test))]
const WINDOWS_1394: i32 = 4;
#[cfg(any(windows, test))]
const WINDOWS_SD: i32 = 12;
#[cfg(test)]
const WINDOWS_MMC: i32 = 13;

/// The one rule of a drive the user plugs in by hand, which is written
/// through (operations.md, "Removable"): on a bus made for it, or holding
/// a medium that comes out. Linux's sysfs walk says the same of its buses
/// (`block_removable`).
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn by_hand(bus: Bus, removable_medium: bool) -> bool {
    bus == Bus::ByHand || removable_medium
}

/// A disk's bus and whether its medium comes out, as `DiskArbitration`
/// describes it. Compiled only here: no Mac.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // DiskArbitration's and CoreFoundation's C calls, on objects they hand, each released here.
mod disks {
    use std::ffi::{CStr, c_char, c_void};

    use super::Bus;

    type Object = *const c_void;

    /// `kCFStringEncodingUTF8`.
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "DiskArbitration", kind = "framework")]
    unsafe extern "C" {
        static kDADiskDescriptionDeviceProtocolKey: Object;
        static kDADiskDescriptionMediaRemovableKey: Object;
        fn DASessionCreate(allocator: Object) -> Object;
        fn DADiskCreateFromBSDName(
            allocator: Object,
            session: Object,
            name: *const c_char,
        ) -> Object;
        fn DADiskCopyDescription(disk: Object) -> Object;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: Object);
        fn CFDictionaryGetValue(dictionary: Object, key: Object) -> Object;
        fn CFGetTypeID(object: Object) -> usize;
        fn CFStringGetTypeID() -> usize;
        fn CFBooleanGetTypeID() -> usize;
        fn CFStringGetCString(
            string: Object,
            buffer: *mut c_char,
            size: isize,
            encoding: u32,
        ) -> u8;
        fn CFBooleanGetValue(boolean: Object) -> u8;
    }

    /// An object a call handed over, released once dropped.
    struct Owned(Object);

    impl Owned {
        fn new(object: Object) -> Option<Owned> {
            (!object.is_null()).then_some(Owned(object))
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: an object handed over to this one, released once.
            unsafe { CFRelease(self.0) };
        }
    }

    /// The bus of the disk named `name` (`disk4s1`), and whether its
    /// medium comes out; `None` where the framework does not know it.
    pub(super) fn described(name: &CStr) -> Option<(Bus, bool)> {
        // SAFETY: the default allocator; a session owned here, or null.
        let session = Owned::new(unsafe { DASessionCreate(std::ptr::null()) })?;
        // SAFETY: a session alive, a NUL-ended name; a disk owned here.
        let disk = Owned::new(unsafe {
            DADiskCreateFromBSDName(std::ptr::null(), session.0, name.as_ptr())
        })?;
        // SAFETY: a disk alive; a description owned here.
        let description = Owned::new(unsafe { DADiskCopyDescription(disk.0) })?;
        // SAFETY: keys the framework holds for the program's life; each
        // value, held by the description while it lives, is read only
        // once its type is the one asked.
        let (protocol, removable) = unsafe {
            (
                text(CFDictionaryGetValue(
                    description.0,
                    kDADiskDescriptionDeviceProtocolKey,
                )),
                flag(CFDictionaryGetValue(
                    description.0,
                    kDADiskDescriptionMediaRemovableKey,
                )),
            )
        };
        Some((
            protocol.as_deref().map_or(Bus::Other, Bus::of_mac),
            removable.unwrap_or(false),
        ))
    }

    /// The text of `object` where it is a string.
    ///
    /// # Safety
    /// `object` is null or an object alive for the call.
    unsafe fn text(object: Object) -> Option<String> {
        // SAFETY: an object alive, as the caller says.
        if object.is_null() || unsafe { CFGetTypeID(object) != CFStringGetTypeID() } {
            return None;
        }
        let mut buffer: [c_char; 64] = [0; 64];
        // SAFETY: a string; a buffer of the size given, NUL-ended once
        // the call succeeds.
        let ok = unsafe { CFStringGetCString(object, buffer.as_mut_ptr(), 64, UTF8) };
        // SAFETY: as above.
        (ok != 0).then(|| {
            unsafe { CStr::from_ptr(buffer.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        })
    }

    /// The value of `object` where it is a boolean.
    ///
    /// # Safety
    /// `object` is null or an object alive for the call.
    unsafe fn flag(object: Object) -> Option<bool> {
        // SAFETY: an object alive, as the caller says, read as a boolean
        // only once it is one.
        (!object.is_null() && unsafe { CFGetTypeID(object) == CFBooleanGetTypeID() })
            .then(|| unsafe { CFBooleanGetValue(object) } != 0)
    }
}

/// The bytes free for the user on the volume `path` is on, as the system
/// says (`statvfs`'s blocks available, Windows' bytes free to the caller):
/// what a copy there may write. `None` when it cannot say, as a volume of
/// no size at all does (GVfs's WebDAV and FTP through its bridge: 0 blocks,
/// none free). A network share may say 0, or more than there is: a copy
/// asks rather than refuses (`op::room`). I/O: a worker's.
pub fn free(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        let st = rustix::fs::statvfs(path).ok()?;
        (st.f_blocks > 0).then(|| st.f_bavail.saturating_mul(st.f_frsize))
    }
    #[cfg(windows)]
    {
        super::win::free_space(path)
    }
}

/// Whether the volume `path` is on is mounted read-only (`statvfs`'s
/// `ST_RDONLY`): nothing on it can change, its access included. `None`
/// where the system is not asked yet (Windows). I/O: a worker's.
pub fn read_only(path: &Path) -> Option<bool> {
    #[cfg(unix)]
    {
        let st = rustix::fs::statvfs(path).ok()?;
        Some(st.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY))
    }
    #[cfg(windows)]
    {
        let _ = path;
        None
    }
}

/// Ask the volume `path` is on how full it is (`statvfs`), for whether it
/// answers rather than for the answer: the system's error where it does
/// not, by which a FUSE program says its server is gone (sshfs: an
/// input/output error, or `ENOTCONN`), sshfs asking its server, never its
/// cache. I/O: in the remote's lane, where it may wait for a server.
#[cfg(unix)]
pub fn answers(path: &Path) -> std::io::Result<()> {
    rustix::fs::statvfs(path)
        .map(|_| ())
        .map_err(std::io::Error::from)
}

/// [`is_removable`] on Windows: the drive `path` is on, by its letter or
/// mounted in a folder of another drive, is one Windows calls removable
/// (`GetDriveTypeW`: a USB stick, a card reader) or a disc's, or its disk
/// is on USB, Firewire or a memory card's bus or holds a medium that comes
/// out, as its storage driver describes it ([`by_hand`]: a USB disk
/// Windows calls fixed is one). A server's share is not asked. Asks the
/// system, not the medium: where each drive is mounted is listed once in
/// [`KEEP`] (`win::mount_points`), and `path` found among them by its
/// text, as the system compares names (`os_path::as_compared`), a link on
/// its way not followed; each drive is asked once in that time.
#[cfg(windows)]
pub fn is_removable(path: &Path) -> bool {
    if crate::fs::reach::of(path).is_some() {
        return false;
    }
    let Some(letter) = crate::fs::reach::volume_of(path) else {
        return false;
    };
    let now = Instant::now();
    if DRIVES
        .lock()
        .as_ref()
        .is_none_or(|drives| now.duration_since(drives.listed) >= KEEP)
    {
        let drives = Drives::listed(super::win::mount_points(), now);
        *DRIVES.lock() = Some(drives);
    }
    let root = {
        let drives = DRIVES.lock();
        let Some(drives) = drives.as_ref() else {
            return false;
        };
        let root = drives.mounted_at(path, &letter);
        if let Some(removable) = drives.answers.get(&root) {
            return *removable;
        }
        root
    };
    let removable = super::win::is_removable_drive(&root);
    if let Some(drives) = DRIVES.lock().as_mut() {
        drives.answers.insert(root, removable);
    }
    removable
}

/// Where Windows' drives are mounted, listed at most once in [`KEEP`],
/// and what [`is_removable`] answered of each since.
#[cfg(windows)]
struct Drives {
    listed: Instant,
    /// Each mount, as the system compares names and as it names it, the
    /// deepest first.
    points: Vec<(PathBuf, PathBuf)>,
    /// Whether each drive is plugged in by hand, by where it is mounted.
    answers: std::collections::HashMap<PathBuf, bool>,
}

#[cfg(windows)]
impl Drives {
    fn listed(points: Vec<PathBuf>, listed: Instant) -> Drives {
        let mut points: Vec<(PathBuf, PathBuf)> = points
            .into_iter()
            .map(|point| (crate::os_path::as_compared(&point).into_owned(), point))
            .collect();
        points.sort_by_key(|(compared, _)| std::cmp::Reverse(compared.components().count()));
        Drives {
            listed,
            points,
            answers: std::collections::HashMap::new(),
        }
    }

    /// Where the drive holding `path` is mounted: the deepest mount that
    /// holds it, whether a file is there yet or not, however its drive is
    /// spelled (`\\?\C:\`, `c:\`); its drive's `letter` where none does (a
    /// drive Windows lists no volume of).
    fn mounted_at(&self, path: &Path, letter: &Path) -> PathBuf {
        let below: PathBuf = path
            .components()
            .skip_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
            .collect();
        let path = letter.join(below);
        let path = crate::os_path::as_compared(&path);
        self.points
            .iter()
            .find(|(compared, _)| path.starts_with(compared))
            .map_or_else(|| letter.to_path_buf(), |(_, point)| point.clone())
    }
}

/// [`Drives`], once listed.
#[cfg(windows)]
static DRIVES: Mutex<Option<Drives>> = Mutex::new(None);

/// [`is_removable`] elsewhere: never known.
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn is_removable(_: &Path) -> bool {
    false
}

/// How long an answer of [`is_removable`] is kept, by device number
/// (Windows: where the drives are mounted, and each drive's answer).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const KEEP: Duration = Duration::from_secs(5);

#[cfg(any(target_os = "linux", target_os = "macos"))]
struct Known {
    device: u64,
    removable: bool,
    asked: Instant,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());

#[cfg(target_os = "linux")]
fn look_up(path: &Path, device: u64) -> bool {
    let sys = Path::new("/sys");
    let own = number(device);
    if sys.join("dev/block").join(&own).exists() {
        return removable_in(sys, &own);
    }
    // btrfs numbers its files' device apart from its disks: the disk is
    // the device mounted.
    mounted_from(path).is_some_and(|device| device_removable(&device))
}

/// [`is_removable`] for the block device `source` (`/dev/sdb1`, as
/// mountinfo names what a mount holds). Reads `/dev` and sysfs only, never
/// the filesystem mounted, so a sleeping or unreachable volume cannot hold
/// the caller.
#[cfg(target_os = "linux")]
pub fn device_removable(source: &Path) -> bool {
    rustix::fs::stat(source)
        .ok()
        .filter(|d| {
            rustix::fs::FileType::from_raw_mode(d.st_mode) == rustix::fs::FileType::BlockDevice
        })
        .is_some_and(|d| removable_in(Path::new("/sys"), &number(d.st_rdev)))
}

/// [`is_removable`] for the disk `source` a Mac's volume is mounted from
/// (`/dev/disk4s1`, as `getmntinfo` names it), as `DiskArbitration`
/// describes it. The volume itself is not read, but the description is
/// asked of `diskarbitrationd`, waited for with no time limit, and a disk
/// that fails can keep the daemon busy: on a worker, never the window's
/// thread. A server's volume (`//server/share`) is mounted from no disk.
#[cfg(target_os = "macos")]
pub fn device_removable(source: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    source
        .as_os_str()
        .as_bytes()
        .strip_prefix(b"/dev/")
        .and_then(|name| std::ffi::CString::new(name).ok())
        .and_then(|name| disks::described(&name))
        .is_some_and(|(bus, removable)| by_hand(bus, removable))
}

/// [`device_removable`] on Windows, where a drive is asked by its root,
/// which its mount names ([`is_removable`]): no device is named so.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn device_removable(_: &Path) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn number(device: u64) -> String {
    format!(
        "{}:{}",
        rustix::fs::major(device),
        rustix::fs::minor(device)
    )
}

/// The device mounted where `path` is, as mountinfo names it.
#[cfg(target_os = "linux")]
fn mounted_from(path: &Path) -> Option<PathBuf> {
    let path = std::fs::canonicalize(path).ok()?;
    let mountinfo = std::fs::read("/proc/self/mountinfo").ok()?;
    source_of(&path, &mountinfo)
}

/// Whether only this machine writes the filesystem holding `path`: it is
/// mounted from one of its block devices (a disk, a stick, an `ntfs-3g`
/// drive), not shared over a network, so a lock taken on a file there is
/// seen by everything that could write to it. Reads mountinfo: on a
/// worker.
#[cfg(target_os = "linux")]
pub fn only_here(path: &Path) -> bool {
    let (Ok(path), Ok(mountinfo)) = (
        std::fs::canonicalize(path),
        std::fs::read("/proc/self/mountinfo"),
    ) else {
        return false;
    };
    only_here_in(&path, &mountinfo)
}

/// [`only_here`] where only Linux is read yet: never known.
#[cfg(not(target_os = "linux"))]
pub fn only_here(_: &Path) -> bool {
    false
}

/// [`only_here`] for `path` in `mountinfo`. The filesystems of a cluster
/// are mounted from a disk several machines share.
#[cfg(target_os = "linux")]
fn only_here_in(path: &Path, mountinfo: &(impl AsRef<[u8]> + ?Sized)) -> bool {
    mount_of(path, mountinfo).is_some_and(|mount| {
        Path::new(&mount.source).starts_with("/dev/")
            && !matches!(mount.fstype.as_str(), "gfs2" | "ocfs2")
    })
}

/// One line of `/proc/self/mountinfo`: a mount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mounted {
    /// What of its filesystem is mounted: `/` for all of it, a subvolume
    /// or a folder of it otherwise (`/@home`).
    pub root: PathBuf,
    /// Where it is mounted.
    pub point: PathBuf,
    pub fstype: String,
    /// What is mounted (`/dev/sdb1`, `user@host:/`), as the kernel says.
    pub source: std::ffi::OsString,
    /// The device its files are on (`major:minor`), what a stat of them
    /// says; `None` where the line gives none.
    pub device: Option<u64>,
    /// Its number in the table, which a later mount may take again once
    /// it is let go of.
    pub id: Option<u64>,
}

impl Mounted {
    /// Its device as the kernel numbers it inside (`major << 20 | minor`),
    /// the name sysfs gives it (a FUSE connection's folder,
    /// `/sys/fs/fuse/connections/<n>`); `device` is a stat's number.
    pub fn kernel_device(&self) -> Option<u64> {
        let device = self.device?;
        let major = ((device >> 32) & 0xffff_f000) | ((device >> 8) & 0x0000_0fff);
        let minor = ((device >> 12) & 0xffff_ff00) | (device & 0x0000_00ff);
        Some((major << 20) | minor)
    }
}

/// Every mount `mountinfo` (the bytes of `/proc/self/mountinfo`) lists,
/// in its order, its paths exact whatever bytes they hold. The one reading
/// of it: the places plugin's volumes and the write-through's devices.
/// Bytes, not text: the kernel escapes only a space, a tab, a line end and
/// a backslash, and writes every other byte of a path as it is, so one
/// mount point anywhere whose name is not UTF-8 made the whole read fail.
pub fn mountinfo(text: &(impl AsRef<[u8]> + ?Sized)) -> Vec<Mounted> {
    text.as_ref()
        .split(|b| *b == b'\n')
        .filter_map(|line| {
            // 36 35 98:0 /mnt1 /mnt2 rw,noatime master:1 - ext3 /dev/root rw
            let at = line.windows(3).position(|w| w == b" - ")?;
            let (own, rest) = (&line[..at], &line[at + 3..]);
            let mut own = own.split(|b| *b == b' ');
            let id = own
                .next()
                .and_then(|id| std::str::from_utf8(id).ok()?.parse().ok());
            let device = own.nth(1).and_then(device_number);
            let root = own.next()?;
            let point = own.next()?;
            let mut rest = rest.split(|b| *b == b' ');
            Some(Mounted {
                root: PathBuf::from(unescape(root)),
                point: PathBuf::from(unescape(point)),
                fstype: String::from_utf8_lossy(rest.next()?).into_owned(),
                source: unescape(rest.next().unwrap_or_default()),
                device,
                id,
            })
        })
        .collect()
}

/// The mount points at `path` or below it, as the system's table has them
/// (a remote's included: each GVfs mount a folder of its bridge): what a
/// removal of `path` would reach into, a drive's files or a server's.
/// Compared by the paths' text, never by reading them: from any thread.
/// The shallowest first: `path` itself when it is one.
pub fn mounted_within(path: &Path) -> Vec<PathBuf> {
    let mut points = points_within(path);
    if let Some(remote) = crate::fs::reach::of(path)
        && remote.point == path
        && !points.contains(&remote.point)
    {
        points.push(remote.point.clone());
    }
    points
}

/// The mount points at `path` or below it, in the order of their paths,
/// as the system's table has them now: a mount made a moment ago is
/// there. Linux's table is read once and kept, and read again when the
/// kernel says it changed (a `poll` of `/proc/self/mountinfo`, which
/// wakes on any mount or unmount): a call costs that `poll`, not a read
/// and parse of the table, which a check of every file a plan trashes
/// or deletes would pay. Where the kernel will not say, it is read at
/// every call. macOS's (`getfsstat`) is read at every call; Windows has
/// none here. Compared by the paths' text, never by reading them: from
/// any thread.
pub fn points_within(path: &Path) -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        watched::points_within(path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut points: Vec<PathBuf> = Here::now()
            .mounts
            .unwrap_or_default()
            .into_iter()
            .map(|(point, _)| point)
            .filter(|point| point.starts_with(path))
            .collect();
        points.sort();
        points.dedup();
        points
    }
}

/// Linux's mount table, kept as long as the kernel says it did not change
/// ([`points_within`]).
#[cfg(target_os = "linux")]
mod watched {
    use std::collections::BTreeSet;
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::ops::Bound;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use parking_lot::Mutex;

    /// How many times the table was read, for a test to count.
    #[cfg(test)]
    pub(super) static READS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);

    /// The table read, and the file it was read from, held open: its
    /// `poll` says when the table changed since.
    struct Watched {
        file: File,
        table: Table,
    }

    /// What the table said: its mounts in its order, and their points in
    /// the paths'.
    struct Table {
        mounts: Arc<[super::Mounted]>,
        points: BTreeSet<PathBuf>,
    }

    static WATCHED: Mutex<Option<Watched>> = Mutex::new(None);

    impl Watched {
        /// The table, read now from a file opened for it.
        fn open() -> Option<Watched> {
            let mut file = File::open("/proc/self/mountinfo").ok()?;
            let table = read(&mut file)?;
            Some(Watched { file, table })
        }

        /// Whether the table changed since it was read, as the kernel says:
        /// `None` where it will not.
        fn changed(&self) -> Option<bool> {
            use rustix::event::{PollFd, PollFlags, Timespec};
            let mut fds = [PollFd::new(&self.file, PollFlags::PRI)];
            let now = Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            rustix::event::poll(&mut fds, Some(&now)).ok()?;
            Some(fds[0].revents().intersects(PollFlags::PRI | PollFlags::ERR))
        }

        fn within(&self, path: &Path) -> Vec<PathBuf> {
            // What is below `path` follows it in the paths' order, by their
            // components.
            self.table
                .points
                .range::<Path, _>((Bound::Included(path), Bound::Unbounded))
                .take_while(|point| point.starts_with(path))
                .cloned()
                .collect()
        }
    }

    /// The table `file` holds, read from its start.
    fn read(file: &mut File) -> Option<Table> {
        #[cfg(test)]
        READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        file.seek(SeekFrom::Start(0)).ok()?;
        let mut text = Vec::new();
        file.read_to_end(&mut text).ok()?;
        let mounts = super::mountinfo(&text);
        Some(Table {
            points: mounts
                .iter()
                .map(|mount| mount.point.clone())
                .filter(|point| !point.as_os_str().is_empty())
                .collect(),
            mounts: mounts.into(),
        })
    }

    pub(super) fn points_within(path: &Path) -> Vec<PathBuf> {
        now(|watched| watched.within(path)).unwrap_or_default()
    }

    /// Every mount there is now, in the table's order: the same list until
    /// the table changes, so what is worked out of it is kept by it.
    /// `None` when the table cannot be read.
    pub(super) fn mounts() -> Option<Arc<[super::Mounted]>> {
        now(|watched| Arc::clone(&watched.table.mounts))
    }

    /// `ask` of the table as it is now.
    fn now<T>(ask: impl Fn(&Watched) -> T) -> Option<T> {
        let mut held = WATCHED.lock();
        let kept = match held.as_mut() {
            Some(watched) => match watched.changed() {
                Some(false) => true,
                Some(true) => match read(&mut watched.file) {
                    Some(table) => {
                        watched.table = table;
                        true
                    }
                    None => false,
                },
                None => false,
            },
            None => false,
        };
        if !kept {
            // Read afresh: kept only where the kernel will say what
            // changes, else read again at the next call.
            let opened = Watched::open();
            let answer = opened.as_ref().map(&ask);
            *held = opened.filter(|watched| watched.changed().is_some());
            return answer;
        }
        held.as_ref().map(ask)
    }
}

/// Every mount there is now, in the table's order, kept as
/// [`points_within`] keeps it: the same list until the kernel says the
/// table changed. `None` when it cannot be read. From any thread.
#[cfg(target_os = "linux")]
pub(crate) fn mounts() -> Option<std::sync::Arc<[Mounted]>> {
    watched::mounts()
}

/// What looking a path up reaches: this machine, and the server the user
/// is on already. A path written in a file or printed in the terminal is
/// looked up only where [`Here::holds`] says so (ADR-029): on Windows a
/// name like `\\host\share` connects to that host and offers it the user's
/// credentials; below an automount point nothing is mounted on yet
/// (autofs: macOS's `/net` and `/home`, Linux's `-hosts` maps and
/// systemd's automount units) a lookup mounts what the name says, from
/// another machine for `/net/host`. A link on the disk is followed as
/// listing follows it: only the path as written is read here.
#[derive(Clone, Debug)]
pub struct Here {
    /// Every mount point, and whether it is an automount point, in the
    /// table's order; `None` when the table could not be read.
    mounts: Option<Vec<(PathBuf, bool)>>,
}

impl Here {
    /// The mounts as the system has them now. Reads the mount table, never
    /// a path; on a worker all the same.
    #[must_use]
    pub fn now() -> Self {
        #[cfg(target_os = "linux")]
        let mounts = std::fs::read("/proc/self/mountinfo")
            .ok()
            .map(|text| automounts(&text));
        #[cfg(target_os = "macos")]
        let mounts = mac::mounts();
        // Windows names a server by its path, which `holds` reads.
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let mounts = Some(Vec::new());
        Self { mounts }
    }

    /// The automount points `points`, nothing mounted on them: a table read
    /// elsewhere, or a test's.
    #[must_use]
    pub fn with_automounts(points: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            mounts: Some(points.into_iter().map(|point| (point, true)).collect()),
        }
    }

    /// Whether looking `path` up from `from`, the folder the user is in (the
    /// document's, the shell's), stays on this machine or on the server
    /// `from` is on. Both absolute, `.` and `..` worked out by their text.
    /// A table that could not be read leaves only what is below `from`.
    #[must_use]
    pub fn holds(&self, path: &Path, from: &Path) -> bool {
        if let Some(Component::Prefix(prefix)) = path.components().next()
            && !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            && from.components().next() != Some(Component::Prefix(prefix))
        {
            return false;
        }
        let Some(mounts) = &self.mounts else {
            return path.starts_with(from);
        };
        // The deepest mount holding `path`, the last of those at one point:
        // the kernel stacks them, and a mount on an automount point is what
        // it mounted.
        let mut deepest: Option<&(PathBuf, bool)> = None;
        for mount in mounts.iter().filter(|(point, _)| path.starts_with(point)) {
            if deepest.is_none_or(|(point, _)| mount.0.as_os_str().len() >= point.as_os_str().len())
            {
                deepest = Some(mount);
            }
        }
        // The point itself is read without mounting anything (`stat` does
        // not automount the name it ends with); what is below it is not.
        !deepest.is_some_and(|(point, automount)| *automount && path != point)
    }
}

/// Every mount point `mountinfo` lists, and whether it is an automount point.
#[cfg(target_os = "linux")]
fn automounts(mountinfo: &(impl AsRef<[u8]> + ?Sized)) -> Vec<(PathBuf, bool)> {
    self::mountinfo(mountinfo)
        .into_iter()
        .map(|mount| (mount.point, mount.fstype == "autofs"))
        .collect()
}

/// macOS's mount table, read by `getfsstat`, which looks no path up.
#[cfg(target_os = "macos")]
mod mac {
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;

    /// A name the kernel wrote into a fixed array, up to its NUL.
    fn name(chars: &[libc::c_char]) -> Vec<u8> {
        chars
            .iter()
            .map(|c| c.cast_unsigned())
            .take_while(|b| *b != 0)
            .collect()
    }

    pub(super) fn mounts() -> Option<Vec<(PathBuf, bool)>> {
        // SAFETY: no buffer: the call only counts the mounts.
        #[allow(unsafe_code)]
        let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
        // Room for a few mounted meanwhile; more are read next time.
        let mut table: Vec<libc::statfs> = Vec::with_capacity(usize::try_from(count).ok()? + 8);
        let bytes = libc::c_int::try_from(table.capacity() * size_of::<libc::statfs>()).ok()?;
        // SAFETY: the buffer has room for `bytes` bytes; the call writes
        // whole records within them and says how many.
        #[allow(unsafe_code)]
        let filled = unsafe { libc::getfsstat(table.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
        let filled = usize::try_from(filled).ok()?.min(table.capacity());
        // SAFETY: the call initialized the first `filled` records.
        #[allow(unsafe_code)]
        unsafe {
            table.set_len(filled);
        }
        Some(
            table
                .iter()
                .map(|fs| {
                    let point = name(&fs.f_mntonname);
                    let point = PathBuf::from(std::ffi::OsStr::from_bytes(&point));
                    (point, name(&fs.f_fstypename) == b"autofs")
                })
                .collect(),
        )
    }
}

/// In `mountinfo`, the mount that holds `path`: the last of the deepest,
/// as the kernel stacks them.
#[cfg(target_os = "linux")]
fn mount_of(path: &Path, mountinfo: &(impl AsRef<[u8]> + ?Sized)) -> Option<Mounted> {
    let mut best: Option<Mounted> = None;
    for mount in self::mountinfo(mountinfo) {
        if path.starts_with(&mount.point)
            && best
                .as_ref()
                .is_none_or(|b| mount.point.as_os_str().len() >= b.point.as_os_str().len())
        {
            best = Some(mount);
        }
    }
    best
}

/// In `mountinfo`, the device mounted where `path` is.
#[cfg(target_os = "linux")]
fn source_of(path: &Path, mountinfo: &(impl AsRef<[u8]> + ?Sized)) -> Option<PathBuf> {
    let source = PathBuf::from(mount_of(path, mountinfo)?.source);
    source.starts_with("/dev/").then_some(source)
}

/// A mount's device as mountinfo writes it, `major:minor`, as a stat's
/// device number (glibc's `makedev`).
fn device_number(field: &[u8]) -> Option<u64> {
    let (major, minor) = std::str::from_utf8(field).ok()?.split_once(':')?;
    let (major, minor): (u64, u64) = (major.parse().ok()?, minor.parse().ok()?);
    Some(
        ((major & 0xffff_f000) << 32)
            | ((major & 0x0000_0fff) << 8)
            | ((minor & 0xffff_ff00) << 12)
            | (minor & 0x0000_00ff),
    )
}

/// mountinfo writes a space, a tab, a newline and a backslash as `\040`…
fn unescape(field: &[u8]) -> std::ffi::OsString {
    let b = field;
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\'
            && let Some(v) = b
                .get(i + 1..i + 4)
                .and_then(|d| std::str::from_utf8(d).ok())
                .and_then(|d| u8::from_str_radix(d, 8).ok())
        {
            out.push(v);
            i += 4;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    crate::os_path::from_bytes(out)
}

/// [`is_removable`] for the block device `major:minor` of the sysfs at `sys`.
#[cfg(target_os = "linux")]
fn removable_in(sys: &Path, device: &str) -> bool {
    let Ok(sys) = std::fs::canonicalize(sys) else {
        return false;
    };
    std::fs::canonicalize(sys.join("dev/block").join(device))
        .is_ok_and(|dir| block_removable(&sys, &dir, 0))
}

#[cfg(target_os = "linux")]
fn block_removable(sys: &Path, dir: &Path, depth: u8) -> bool {
    // A mapped or RAID device is on whatever its members are on.
    if depth < LAYERS
        && let Ok(members) = std::fs::read_dir(dir.join("slaves"))
    {
        let members: Vec<PathBuf> = members
            .filter_map(|m| std::fs::canonicalize(m.ok()?.path()).ok())
            .collect();
        if !members.is_empty() {
            return members.iter().any(|m| block_removable(sys, m, depth + 1));
        }
    }
    // A partition's flags are its disk's.
    let disk = match dir.parent() {
        Some(parent) if dir.join("partition").exists() => parent,
        _ => dir,
    };
    if read(&disk.join("removable")).as_deref() == Some("1") {
        return true;
    }
    let devices = sys.join("devices");
    disk.ancestors()
        .take_while(|a| a.starts_with(&devices) && *a != devices)
        .any(|a| {
            let subsystem = std::fs::read_link(a.join("subsystem")).ok();
            match subsystem.as_deref().and_then(Path::file_name) {
                Some(s) if PLUGGED.iter().any(|p| s == *p) => true,
                // An SD card, not the eMMC a laptop may boot from.
                Some(s) if s == "mmc" => read(&a.join("type")).is_some_and(|t| t != "MMC"),
                _ => false,
            }
        })
}

/// The physical disks the filesystem holding `path` is on, by their names
/// in sysfs (`nvme0n1`, `sda`): through any device mapper (LUKS) or RAID
/// layer, a partition its disk's. Empty for one mounted from no block
/// device (FUSE, NFS, tmpfs). Reads mountinfo and sysfs: on a worker. What
/// one heavy action at a time uses (ADR-079: channels).
#[cfg(target_os = "linux")]
pub fn disks_of(path: &Path) -> Vec<String> {
    let Ok(stat) = rustix::fs::stat(path) else {
        return Vec::new();
    };
    let sys = Path::new("/sys");
    let own = number(stat.st_dev);
    let device = if sys.join("dev/block").join(&own).exists() {
        Some(own)
    } else {
        // btrfs numbers its files' device apart from its disks: the disk
        // is the device mounted.
        mounted_from(path)
            .and_then(|source| rustix::fs::stat(&source).ok())
            .filter(|d| {
                rustix::fs::FileType::from_raw_mode(d.st_mode) == rustix::fs::FileType::BlockDevice
            })
            .map(|d| number(d.st_rdev))
    };
    device
        .map(|device| disks_in(sys, &device))
        .unwrap_or_default()
}

/// [`disks_of`] the block device `major:minor` of the sysfs at `sys`.
#[cfg(target_os = "linux")]
fn disks_in(sys: &Path, device: &str) -> Vec<String> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<String>) {
        // A mapped or RAID device is on whatever its members are on.
        if depth < LAYERS
            && let Ok(members) = std::fs::read_dir(dir.join("slaves"))
        {
            let members: Vec<PathBuf> = members
                .filter_map(|m| std::fs::canonicalize(m.ok()?.path()).ok())
                .collect();
            if !members.is_empty() {
                for member in members {
                    walk(&member, depth + 1, out);
                }
                return;
            }
        }
        // A partition is on its disk.
        let disk = match dir.parent() {
            Some(parent) if dir.join("partition").exists() => parent,
            _ => dir,
        };
        if let Some(name) = disk.file_name().and_then(|n| n.to_str())
            && !out.iter().any(|known| known == name)
        {
            out.push(name.to_owned());
        }
    }
    let mut out = Vec::new();
    if let Ok(dir) = std::fs::canonicalize(sys.join("dev/block").join(device)) {
        walk(&dir, 0, &mut out);
    }
    out
}

/// [`disks_of`] where sysfs does not say: none told.
#[cfg(not(target_os = "linux"))]
pub fn disks_of(_: &Path) -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "linux")]
fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_owned())
}

/// The one rule of a drive plugged in by hand, as each system names its
/// buses.
#[cfg(test)]
mod by_hand_tests {
    use super::{Bus, by_hand};

    #[test]
    fn a_drive_plugged_in_by_hand_is_told_alike_everywhere() {
        for protocol in ["USB", "FireWire", "Secure Digital"] {
            assert_eq!(Bus::of_mac(protocol), Bus::ByHand, "{protocol}");
        }
        for protocol in [
            "PCI-Express",
            "Thunderbolt",
            "SATA",
            "Apple Fabric",
            "Disk Image",
            "",
        ] {
            assert_eq!(Bus::of_mac(protocol), Bus::Other, "{protocol}");
        }
        for bus in [7, 4, 12] {
            assert_eq!(Bus::of_windows(bus), Bus::ByHand, "{bus}");
        }
        // NVMe (a Thunderbolt drive's too), SATA, RAID, virtual, unknown,
        // and MMC: a laptop's eMMC, as Linux tells it apart.
        for bus in [17, 11, 8, 14, 0, 13] {
            assert_eq!(Bus::of_windows(bus), Bus::Other, "{bus}");
        }
        assert!(by_hand(Bus::ByHand, false));
        assert!(by_hand(Bus::Other, true), "a medium that comes out");
        assert!(!by_hand(Bus::Other, false));
        assert!(
            !by_hand(Bus::of_windows(super::WINDOWS_MMC), false),
            "an eMMC the system boots from"
        );
        assert!(
            by_hand(Bus::of_windows(super::WINDOWS_MMC), true),
            "an MMC card that comes out"
        );
    }

    /// Windows' own numbers are the ones the rule names.
    #[cfg(windows)]
    #[test]
    fn windows_buses_are_its_own_numbers() {
        use windows_sys::Win32::Storage::FileSystem::{
            BusType1394, BusTypeMmc, BusTypeSd, BusTypeUsb,
        };
        assert_eq!(
            [
                super::WINDOWS_USB,
                super::WINDOWS_1394,
                super::WINDOWS_SD,
                super::WINDOWS_MMC
            ],
            [BusTypeUsb, BusType1394, BusTypeSd, BusTypeMmc]
        );
    }

    /// Where the drive holding a path is mounted, a file there or not yet:
    /// its drive's root, Wine's as Windows', listed or not. Wine's drive is
    /// no drive plugged in by hand.
    #[cfg(windows)]
    #[test]
    fn a_path_is_on_the_drive_mounted_where_it_leads() {
        let dir = std::env::temp_dir();
        let letter = crate::fs::reach::volume_of(&dir).expect("a drive's letter");
        let drives =
            super::Drives::listed(super::super::win::mount_points(), std::time::Instant::now());
        for path in [dir.clone(), dir.join("not yet").join("a file.txt")] {
            assert_eq!(drives.mounted_at(&path, &letter), letter, "{path:?}");
        }
        assert!(!super::is_removable(&dir));
    }

    /// A drive mounted in a folder holds what is below that folder,
    /// however the path spells its names and its drive, and nothing
    /// beside it whose name only begins alike. Wine mounts no drive in a
    /// folder: the mounts are given.
    #[cfg(windows)]
    #[test]
    fn a_drive_mounted_in_a_folder_holds_what_is_below_it() {
        use std::path::{Path, PathBuf};
        let drives = super::Drives::listed(
            vec![
                PathBuf::from(r"C:\"),
                PathBuf::from(r"C:\mnt\Stick\"),
                PathBuf::from(r"C:\mnt\Stick\inner\"),
                PathBuf::from(r"E:\"),
            ],
            std::time::Instant::now(),
        );
        let c = Path::new(r"C:\");
        for (path, point) in [
            (r"C:\mnt\Stick\a file.txt", r"C:\mnt\Stick\"),
            (r"c:\MNT\stick\not yet\a file.txt", r"C:\mnt\Stick\"),
            (r"\\?\C:\mnt\Stick\a file.txt", r"C:\mnt\Stick\"),
            (r"C:\mnt\Stick", r"C:\mnt\Stick\"),
            (r"C:\mnt\Stick\inner\b", r"C:\mnt\Stick\inner\"),
            (r"C:\mnt\Sticks\a file.txt", r"C:\"),
            (r"C:\mnt", r"C:\"),
        ] {
            assert_eq!(
                drives.mounted_at(Path::new(path), c),
                Path::new(point),
                "{path}"
            );
        }
        // A letter no volume listed is its own drive's root.
        let z = Path::new(r"Z:\");
        assert_eq!(drives.mounted_at(Path::new(r"Z:\a"), z), z);
    }

    /// The Mac's own volume is no drive plugged in by hand. Compiled only
    /// here: it runs on the Mac runner.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_macs_own_volume_is_not_plugged_in_by_hand() {
        assert!(!super::is_removable(std::path::Path::new("/")));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    /// The mount points within a folder come from the table read once:
    /// a thousand asks read it once more at most each time the system
    /// mounts or unmounts something meanwhile (tests mounting remotes run
    /// beside this one). What is below `/proc` is found, `/proc` first.
    #[test]
    fn the_mount_table_is_read_again_only_when_it_changed() {
        use std::sync::atomic::Ordering;
        let before = watched::READS.load(Ordering::Relaxed);
        for _ in 0..1000 {
            let points = points_within(Path::new("/proc"));
            assert_eq!(
                points.first().map(PathBuf::as_path),
                Some(Path::new("/proc"))
            );
        }
        let reads = watched::READS.load(Ordering::Relaxed) - before;
        assert!(reads < 20, "{reads} reads");
        assert!(points_within(Path::new("/")).len() > 1);
        assert!(points_within(Path::new("/proc/no such folder")).is_empty());
    }

    /// A sysfs of synthetic devices under the tests' cache folder.
    struct Sys(tempfile::TempDir);

    impl Sys {
        fn new() -> Self {
            let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
            std::fs::create_dir_all(&base).unwrap();
            let dir = tempfile::tempdir_in(base).unwrap();
            for d in [
                "dev/block",
                "devices",
                "bus/usb",
                "bus/mmc",
                "bus/pci",
                "bus/scsi",
            ] {
                std::fs::create_dir_all(dir.path().join(d)).unwrap();
            }
            Self(dir)
        }

        fn root(&self) -> &Path {
            self.0.path()
        }

        /// A device directory `path` under `devices`, of `subsystem`.
        fn device(&self, path: &str, subsystem: Option<&str>) -> PathBuf {
            let dir = self.root().join("devices").join(path);
            std::fs::create_dir_all(&dir).unwrap();
            if let Some(s) = subsystem {
                symlink(self.root().join("bus").join(s), dir.join("subsystem")).unwrap();
            }
            dir
        }

        /// A block device at `path`, numbered `number`: a partition when
        /// its parent is a disk.
        fn block(&self, path: &str, number: &str, removable: Option<&str>) -> PathBuf {
            let dir = self.device(path, None);
            if let Some(r) = removable {
                std::fs::write(dir.join("removable"), format!("{r}\n")).unwrap();
            }
            symlink(&dir, self.root().join("dev/block").join(number)).unwrap();
            dir
        }

        fn partition(&self, path: &str, number: &str) {
            let dir = self.block(path, number, None);
            std::fs::write(dir.join("partition"), "1\n").unwrap();
        }

        fn removable(&self, number: &str) -> bool {
            removable_in(self.root(), number)
        }
    }

    #[test]
    fn nothing_below_an_automount_point_is_looked_up() {
        let mountinfo = "\
22 1 0:30 /@ / rw - btrfs /dev/mapper/root rw
30 22 0:40 / /net rw - autofs -hosts rw,fd=5
31 22 0:41 / /boot rw - autofs systemd-1 rw,fd=6
32 31 259:1 / /boot rw - vfat /dev/nvme0n1p1 rw
33 30 0:42 / /net/nas/export rw - nfs4 nas:/export rw
34 22 0:43 / /mnt/archive rw - autofs systemd-1 rw,fd=7
";
        let here = Here {
            mounts: Some(automounts(mountinfo)),
        };
        let from = Path::new("/home/example");
        let holds = |path: &str| here.holds(Path::new(path), from);
        assert!(holds("/home/example/notes.md"));
        assert!(holds("/etc/hosts"));
        // The points themselves, not what a lookup there would mount.
        assert!(holds("/net"));
        assert!(holds("/mnt/archive"));
        assert!(!holds("/net/elsewhere"));
        assert!(!holds("/net/elsewhere/notes.md"));
        assert!(!holds("/mnt/archive/2025"));
        // Mounted already.
        assert!(holds("/net/nas/export/notes.md"));
        assert!(!holds("/net/nas/other"));
        assert!(holds("/boot/efi/loader.conf"));

        let unread = Here { mounts: None };
        assert!(unread.holds(Path::new("/home/example/a/b.md"), from));
        assert!(!unread.holds(Path::new("/etc/hosts"), from));
    }

    #[test]
    fn a_path_is_on_the_deepest_mount_that_holds_it() {
        let mountinfo = "\
22 1 0:30 /@ / rw - btrfs /dev/mapper/root rw
40 22 0:52 / /run/media/example/Back\\040up rw,nosuid - btrfs /dev/mapper/luks-example rw
41 22 0:53 / /run/media/example/net rw - fuse.sshfs host:/share rw
";
        let source = |p: &str| source_of(Path::new(p), mountinfo);
        assert_eq!(
            source("/run/media/example/Back up/2026"),
            Some(PathBuf::from("/dev/mapper/luks-example"))
        );
        assert_eq!(
            source("/home/example"),
            Some(PathBuf::from("/dev/mapper/root"))
        );
        assert_eq!(source("/run/media/example/net/x"), None, "not a device");
        assert_eq!(
            source("/run/media/example/Back"),
            Some(PathBuf::from("/dev/mapper/root")),
            "a name that only begins like the mount's is not in it"
        );
    }

    #[test]
    fn a_mount_s_device_reads_back_as_the_kernel_numbers_it() {
        let table = "\
41 22 0:75 / /run/user/1000/skwir/remote/a rw - fuse.rclone a: rw
42 22 0:300 / /run/user/1000/skwir/remote/b rw - fuse.sshfs host:/ rw
43 22 8:17 / /media/stick rw - fuseblk /dev/sdb1 rw
";
        let numbers: Vec<_> = mountinfo(table)
            .iter()
            .map(Mounted::kernel_device)
            .collect();
        // 8:17, the major above the kernel's 20 bits of minor.
        assert_eq!(numbers, [Some(75), Some(300), Some(0x0080_0011)]);
    }

    #[test]
    fn only_a_filesystem_mounted_from_a_device_here_is_written_only_here() {
        let mountinfo = "\
22 1 0:30 /@ / rw - btrfs /dev/mapper/root rw
40 22 8:49 / /run/media/example/STICK rw - vfat /dev/sdd1 rw
41 22 0:53 / /run/media/example/net rw - fuse.sshfs host:/share rw
42 22 0:54 / /mnt/nas rw - nfs4 nas.example:/photos rw
43 22 8:65 / /mnt/old rw - fuseblk /dev/sde1 rw
44 22 253:3 / /mnt/cluster rw - gfs2 /dev/mapper/shared rw
45 22 0:40 / /tmp rw - tmpfs tmpfs rw
";
        let here = |p: &str| only_here_in(Path::new(p), mountinfo);
        assert!(here("/home/example"));
        assert!(here("/run/media/example/STICK/DCIM"));
        assert!(here("/mnt/old/a"), "ntfs-3g, on a disk of this machine");
        assert!(!here("/run/media/example/net/a"));
        assert!(!here("/mnt/nas/2026"));
        assert!(!here("/mnt/cluster/a"), "a disk machines share");
        assert!(!here("/tmp/a"), "no device to tell");
    }

    #[test]
    fn a_usb_stick_and_its_partition_are_removable() {
        let sys = Sys::new();
        sys.device("pci0000:00", Some("pci"));
        sys.device("pci0000:00/usb9/9-1", Some("usb"));
        sys.block("pci0000:00/usb9/9-1/host3/block/sdd", "8:48", Some("0"));
        sys.partition("pci0000:00/usb9/9-1/host3/block/sdd/sdd1", "8:49");
        assert!(sys.removable("8:48"));
        assert!(sys.removable("8:49"), "a partition is on its disk's bus");
    }

    #[test]
    fn an_internal_disk_is_not() {
        let sys = Sys::new();
        sys.device("pci0000:00", Some("pci"));
        sys.block("pci0000:00/nvme/nvme0/nvme0n1", "259:0", Some("0"));
        sys.partition("pci0000:00/nvme/nvme0/nvme0n1/nvme0n1p2", "259:2");
        assert!(!sys.removable("259:2"));
        assert!(!sys.removable("1:99"), "no such device");
    }

    /// A Thunderbolt drive is on PCI Express, as a Mac's and Windows' are told
    /// (`Bus::Other`): no bus plugged in by hand.
    #[test]
    fn a_thunderbolt_drive_is_not() {
        let sys = Sys::new();
        sys.device("pci0000:00", Some("pci"));
        sys.device("pci0000:00/0000:00:07.0/domain0/0-0", Some("thunderbolt"));
        sys.block(
            "pci0000:00/0000:00:07.0/domain0/0-0/0000:05:00.0/nvme/nvme1/nvme1n1",
            "259:5",
            Some("0"),
        );
        assert!(!sys.removable("259:5"));
    }

    #[test]
    fn a_disk_that_says_it_is_removable_is() {
        let sys = Sys::new();
        sys.block("pci0000:00/ata1/host0/block/sr0", "11:0", Some("1"));
        assert!(sys.removable("11:0"));
    }

    #[test]
    fn a_container_is_on_its_member_drive() {
        let sys = Sys::new();
        sys.device("pci0000:00/usb2/2-1", Some("usb"));
        sys.block("pci0000:00/usb2/2-1/host5/block/sdb", "8:16", Some("0"));
        sys.partition("pci0000:00/usb2/2-1/host5/block/sdb/sdb2", "8:18");
        let dm = sys.block("virtual/block/dm-2", "254:2", Some("0"));
        std::fs::create_dir(dm.join("slaves")).unwrap();
        symlink(
            sys.root()
                .join("devices/pci0000:00/usb2/2-1/host5/block/sdb/sdb2"),
            dm.join("slaves/sdb2"),
        )
        .unwrap();
        assert!(sys.removable("254:2"));

        let root = sys.block("virtual/block/dm-0", "254:0", Some("0"));
        std::fs::create_dir(root.join("slaves")).unwrap();
        sys.block("pci0000:00/nvme/nvme0n1", "259:0", Some("0"));
        symlink(
            sys.root().join("devices/pci0000:00/nvme/nvme0n1"),
            root.join("slaves/nvme0n1"),
        )
        .unwrap();
        assert!(!sys.removable("254:0"));
    }

    /// The disks a device is on: a partition its disk, a mapped device its
    /// members', a RAID of two both.
    #[test]
    fn a_device_is_on_its_disks() {
        let sys = Sys::new();
        sys.block("pci0000:00/nvme/nvme0n1", "259:0", Some("0"));
        sys.partition("pci0000:00/nvme/nvme0n1/nvme0n1p2", "259:2");
        let crypt = sys.block("virtual/block/dm-0", "254:0", Some("0"));
        std::fs::create_dir(crypt.join("slaves")).unwrap();
        symlink(
            sys.root().join("devices/pci0000:00/nvme/nvme0n1/nvme0n1p2"),
            crypt.join("slaves/nvme0n1p2"),
        )
        .unwrap();
        sys.block("pci0000:00/ata1/sda", "8:0", Some("0"));
        sys.block("pci0000:00/ata2/sdb", "8:16", Some("0"));
        let raid = sys.block("virtual/block/md0", "9:0", Some("0"));
        std::fs::create_dir(raid.join("slaves")).unwrap();
        for disk in ["ata1/sda", "ata2/sdb"] {
            let name = disk.rsplit('/').next().unwrap();
            symlink(
                sys.root().join("devices/pci0000:00").join(disk),
                raid.join("slaves").join(name),
            )
            .unwrap();
        }
        assert_eq!(disks_in(sys.root(), "259:2"), ["nvme0n1"]);
        assert_eq!(disks_in(sys.root(), "254:0"), ["nvme0n1"]);
        let mut both = disks_in(sys.root(), "9:0");
        both.sort();
        assert_eq!(both, ["sda", "sdb"]);
        assert!(disks_in(sys.root(), "1:99").is_empty());
    }

    #[test]
    fn an_sd_card_is_removable_and_emmc_is_not() {
        let sys = Sys::new();
        let card = sys.device("pci0000:00/mmc_host/mmc0/mmc0:aaaa", Some("mmc"));
        std::fs::write(card.join("type"), "SD\n").unwrap();
        sys.block(
            "pci0000:00/mmc_host/mmc0/mmc0:aaaa/block/mmcblk0",
            "179:0",
            Some("0"),
        );
        assert!(sys.removable("179:0"));

        let emmc = sys.device("pci0000:00/mmc_host/mmc1/mmc1:0001", Some("mmc"));
        std::fs::write(emmc.join("type"), "MMC\n").unwrap();
        sys.block(
            "pci0000:00/mmc_host/mmc1/mmc1:0001/block/mmcblk1",
            "179:8",
            Some("0"),
        );
        assert!(!sys.removable("179:8"));
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    /// A server named by a path is reached only from a folder on its share:
    /// the user is there already.
    #[test]
    fn a_server_is_looked_up_only_from_its_own_share() {
        let here = Here::now();
        let from = Path::new(r"C:\Users\example");
        let holds = |path: &str, from: &Path| here.holds(Path::new(path), from);
        assert!(holds(r"C:\Users\example\notes.md", from));
        assert!(holds(r"D:\notes.md", from));
        assert!(holds(r"\\?\C:\notes.md", from));
        assert!(!holds(r"\\host\share\notes.md", from));
        assert!(!holds("//host/share/notes.md", from));
        assert!(!holds(r"\\?\UNC\host\share\notes.md", from));
        assert!(!holds(r"\\.\pipe\example", from));
        let share = Path::new(r"\\host\share\docs");
        assert!(holds(r"\\host\share\other\notes.md", share));
        assert!(!holds(r"\\elsewhere\share\notes.md", share));
    }
}
