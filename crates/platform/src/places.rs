//! Places the user already knows: home, XDG user dirs, GTK bookmarks, mounts.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use skwir_core::CancelToken;
use skwir_core::words;
use skwir_core::words::{Name, Words};

/// An XDG user directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserDir {
    /// Display name (last path component).
    pub name: String,
    pub path: PathBuf,
    /// `desktop`, `download`, `documents`, `music`, `pictures`, `videos`,
    /// `templates`, `publicshare`, or the lowercase key for custom entries.
    pub kind: String,
}

/// A folder's bookmark: what the sidebar calls it, the folder, and who
/// keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub title: String,
    pub path: PathBuf,
    pub kept: Kept,
    /// The bookmarks file holds it ([`bookmarks_file`]): every bookmark
    /// kept here, and one the system's own list keeps that the file
    /// bookmarks too, which removing it takes out of the file (a Mac's
    /// Finder favorite that is Skwir's bookmark as well).
    pub in_file: bool,
}

/// Who keeps a bookmark, which says what may be done to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kept {
    /// The bookmarks file ([`bookmarks_file`]: GTK's on Linux and a Mac,
    /// Skwir's own on Windows): added, renamed, moved and removed here.
    #[default]
    Here,
    /// Windows' Quick Access: pinned and unpinned here, named and ordered
    /// by Explorer.
    QuickAccess,
    /// Finder's sidebar favorites: shown here, changed in Finder alone.
    Finder,
}

/// A mounted volume worth showing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// What it is called, said where it is shown: its folder's name as
    /// written, or Skwir's words for the volume the system runs from
    /// ("Root") and a Windows drive ("Local Disk (C:)", its letter alone
    /// until it is asked: [`ask_drives`], [`new_drives`]).
    pub label: Words,
    pub path: PathBuf,
    /// Its filesystem: as the mount table says it, or on Windows as the
    /// drive says (`NTFS`), empty until [`ask_drives`] has asked it.
    pub fstype: String,
    /// Mounted by udisks for the user (under `/run/media` or `/media`):
    /// what Eject lets go of. System volumes are not ours to detach.
    pub udisks: bool,
    /// On a drive plugged in by hand, by the rule that says which drives
    /// are written through (`fs::volume::is_removable`), wherever it is
    /// mounted: sysfs on Linux (`device_removable`, as `lsblk` says
    /// HOTPLUG), read by `mounts` from memory; the disk's bus and medium
    /// on a Mac (`device_removable`) and on Windows (`is_removable` of its
    /// root), as [`ask_drives`] last found on a worker, false until it
    /// has. False from the parser alone. What draws its icon.
    pub removable: bool,
    /// The mounted device (`/dev/sdb1`), as the kernel reports it.
    pub source: String,
    /// What of its filesystem is mounted there: `/` for all of it, a
    /// subvolume or a folder of it otherwise (`/@home`).
    pub root: PathBuf,
    /// Its volume is locked, though its place is there: a Windows drive
    /// BitLocker keeps locked (`windows::drive_locked`), its letter given
    /// and nothing readable, as [`ask_drives`] last found. Opening it
    /// unlocks it ([`unlock_by_system`]).
    pub locked: bool,
}

/// Free and total bytes of the filesystem holding `path`. Asks the
/// filesystem, which can block on a sleeping or unreachable volume: call it
/// from a worker.
pub fn space(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        let stat = rustix::fs::statvfs(path).ok()?;
        let total = stat.f_blocks.checked_mul(stat.f_frsize)?;
        (total > 0).then(|| (stat.f_bavail.saturating_mul(stat.f_frsize), total))
    }
    #[cfg(windows)]
    {
        crate::windows::space(path)
    }
}

/// A volume that is present but not mounted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// Device to hand to udisks (`/dev/sdb1`, `/dev/mapper/luks-…`).
    pub device: String,
    pub label: String,
    pub size: u64,
    /// Encrypted and locked: it needs a passphrase before it can be mounted.
    pub locked: bool,
    pub hotplug: bool,
    /// The locked container it is the cleartext of (`/dev/sdb2` for
    /// `/dev/mapper/luks-…`), as `lsblk` names it: once unlocked, a
    /// container is listed as this volume instead.
    pub container: Option<String>,
    /// A small FAT or NTFS partition: a boot or recovery one, by the
    /// judgement desktops make where udisks says nothing (`Identity`).
    pub system: bool,
    /// What the system's own listing names it by, where udev does not (a
    /// Mac's APFS volume UUID); on Linux `None`, and [`identity`] says.
    pub uuid: Option<String>,
}

/// What udev knows of a block device, read from sysfs and udev's
/// database: both in memory, never a drive, so it can be asked anywhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    /// Its filesystem's UUID; for a container's cleartext volume the
    /// container's, so that the volume is one, locked or not.
    pub uuid: Option<String>,
    /// Whether udisks says not to show it (`UDISKS_IGNORE`, which its
    /// rules set for EFI, BIOS boot, recovery and reserved partitions);
    /// `None` when udev has no record of it.
    pub ignored: Option<bool>,
}

/// What udev knows of `device` (`/dev/sdb1`, `/dev/mapper/luks-…`).
pub fn identity(device: &str) -> Identity {
    // The kernel's name for it: `/dev/mapper/luks-…` leads to `/dev/dm-3`.
    if !device.starts_with("/dev/") {
        return Identity::default();
    }
    let Some(name) = std::fs::canonicalize(device)
        .ok()
        .and_then(|node| node.file_name().map(ToOwned::to_owned))
    else {
        return Identity::default();
    };
    block_identity(
        Path::new("/sys/class/block"),
        Path::new("/run/udev/data"),
        &name,
    )
}

/// [`identity`] of the block device the kernel names `name`, from the
/// sysfs and udev trees at `sys` and `udev`.
fn block_identity(sys: &Path, udev: &Path, name: &std::ffi::OsStr) -> Identity {
    let dir = sys.join(name);
    let own = std::fs::read_to_string(dir.join("dev"))
        .ok()
        .and_then(|dev| std::fs::read_to_string(udev.join(format!("b{}", dev.trim()))).ok())
        .map(|record| udev_identity(&record))
        .unwrap_or_default();
    // A container's cleartext volume (device mapper's `CRYPT-…`) is the
    // container under it: the one device it is made of.
    let crypt =
        std::fs::read_to_string(dir.join("dm/uuid")).is_ok_and(|uuid| uuid.starts_with("CRYPT-"));
    let container = crypt
        .then(|| std::fs::read_dir(dir.join("slaves")).ok()?.flatten().next())
        .flatten()
        .map(|slave| block_identity(sys, udev, &slave.file_name()));
    match container {
        Some(container) => Identity {
            uuid: container.uuid.or(own.uuid),
            ignored: match (container.ignored, own.ignored) {
                (None, None) => None,
                (a, b) => Some(a == Some(true) || b == Some(true)),
            },
        },
        None => own,
    }
}

/// The properties of a udev record (`E:ID_FS_UUID=…` lines) that say
/// what a volume is: a record without `UDISKS_IGNORE` says to show it.
fn udev_identity(record: &str) -> Identity {
    let mut identity = Identity {
        uuid: None,
        ignored: Some(false),
    };
    for (key, value) in record
        .lines()
        .filter_map(|line| line.strip_prefix("E:")?.split_once('='))
    {
        match key {
            "ID_FS_UUID" if !value.is_empty() => identity.uuid = Some(value.to_owned()),
            "UDISKS_IGNORE" => identity.ignored = Some(value == "1"),
            _ => {}
        }
    }
    identity
}

#[derive(serde::Deserialize)]
struct BlockDevices {
    blockdevices: Vec<BlockDevice>,
}

#[derive(serde::Deserialize)]
struct BlockDevice {
    path: String,
    label: Option<String>,
    size: Option<u64>,
    fstype: Option<String>,
    mountpoint: Option<String>,
    #[serde(default)]
    hotplug: bool,
    pkname: Option<String>,
}

const LSBLK_ARGS: [&str; 5] = [
    "--json",
    "--bytes",
    "--list",
    "--output",
    "PATH,LABEL,SIZE,FSTYPE,MOUNTPOINT,HOTPLUG,PKNAME",
];

/// Below this a FAT or NTFS partition is a boot or recovery partition, which
/// desktops hide too, where udisks does not say (`Identity::ignored`).
const SYSTEM_PARTITION_MAX: u64 = 2 << 30;

fn device_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Volumes from `lsblk --json --list` that could be mounted and are not:
/// filesystems without a mount point, and locked encrypted containers.
/// Members of something else (swap, RAID, LVM, an unlocked container) are
/// left out; small system partitions are marked (`Volume::system`).
pub fn parse_lsblk(json: &str) -> Vec<Volume> {
    let Ok(listing) = serde_json::from_str::<BlockDevices>(json) else {
        return Vec::new();
    };
    let devices = listing.blockdevices;
    devices
        .iter()
        .filter_map(|device| {
            let fstype = device.fstype.as_deref()?;
            if device.mountpoint.is_some()
                || matches!(
                    fstype,
                    "swap" | "LVM2_member" | "linux_raid_member" | "zfs_member"
                )
            {
                return None;
            }
            let size = device.size.unwrap_or(0);
            let system = matches!(fstype, "vfat" | "ntfs") && size < SYSTEM_PARTITION_MAX;
            let locked = fstype == "crypto_LUKS";
            // An unlocked container shows up again as its cleartext device.
            let name = device_name(&device.path);
            if locked
                && devices
                    .iter()
                    .any(|other| other.pkname.as_deref() == Some(name))
            {
                return None;
            }
            // A cleartext device inherits "hotplug" from the disk under it.
            let hotplug = device.hotplug
                || device.pkname.as_ref().is_some_and(|parent| {
                    devices
                        .iter()
                        .any(|other| device_name(&other.path) == parent && other.hotplug)
                });
            let container = device.pkname.as_ref().and_then(|parent| {
                devices
                    .iter()
                    .find(|other| {
                        device_name(&other.path) == parent
                            && other.fstype.as_deref() == Some("crypto_LUKS")
                    })
                    .map(|other| other.path.clone())
            });
            Some(Volume {
                device: device.path.clone(),
                label: device.label.clone().unwrap_or_default(),
                size,
                locked,
                hotplug,
                container,
                system,
                uuid: None,
            })
        })
        .collect()
}

/// How long `lsblk` may take: it reads sysfs and udev's database, which
/// answer at once unless something is badly wrong.
const LSBLK_TIMEOUT: Duration = Duration::from_secs(10);

/// How long `diskutil` may take to mount, unlock or unmount a Mac's
/// volume: a key derivation takes seconds, flushing a slow stick before
/// unmounting longer. A drive that has not answered by then is not going to.
#[cfg(target_os = "macos")]
const DISKUTIL_TIMEOUT: Duration = Duration::from_secs(120);

/// Run `lsblk` and return its JSON. Spawns a process: call from a worker.
pub fn lsblk() -> Option<String> {
    let finished = crate::process::run_to_exit(
        crate::process::command("lsblk").args(LSBLK_ARGS),
        None,
        &CancelToken::new(),
        LSBLK_TIMEOUT,
    )
    .ok()?;
    finished
        .status
        .success()
        .then(|| String::from_utf8_lossy(&finished.stdout).into_owned())
}

/// Volumes present but not mounted, to mount or unlock from the sidebar:
/// `lsblk`'s (Linux); on a Mac the encrypted APFS volumes locked
/// (`apfs::locked`); on Windows none, a drive BitLocker locked being one of
/// its drives (`Mount::locked`). Spawns a process: call from a worker.
pub fn unmounted_volumes() -> Vec<Volume> {
    #[cfg(target_os = "macos")]
    {
        apfs::list()
            .map(|plist| apfs::locked(&plist))
            .unwrap_or_default()
    }
    #[cfg(windows)]
    {
        Vec::new()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        lsblk().map(|json| parse_lsblk(&json)).unwrap_or_default()
    }
}

/// udisks, asked over the system bus (Linux): what mounts, unlocks,
/// unmounts and locks a volume. Each is the user's own action, so nothing
/// forbids the system to ask the user: udisks's rules want an
/// administrator's password for a volume of the system (an internal
/// disk's partition, `filesystem-mount-system`), which polkit asks for
/// through the desktop's authentication agent, as for Dolphin or Nautilus
/// (issue #32: `udisksctl --no-user-interaction` forbade it, and mounting
/// such a partition failed). Skwir is the caller polkit asks about, and
/// says so on the call too (`ALLOW_INTERACTIVE_AUTHORIZATION`). Each action
/// is asked on a connection of its own, which the shared connections are
/// not (they have no limit): what may wait for the user is given
/// [`ASKING`], what asks nobody [`ANSWER`].
#[cfg(target_os = "linux")]
mod udisks {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use skwir_core::words;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    const SERVICE: &str = "org.freedesktop.UDisks2";
    const BLOCK: &str = "org.freedesktop.UDisks2.Block";
    const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
    const ENCRYPTED: &str = "org.freedesktop.UDisks2.Encrypted";
    const LOOP: &str = "org.freedesktop.UDisks2.Loop";
    const PARTITIONS: &str = "org.freedesktop.UDisks2.PartitionTable";

    /// What an image attached holds ([`Udisks::attach`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Holds {
        /// A volume, or nothing udisks knows, which mounting says.
        Volume,
        /// A LUKS container, to unlock first.
        Locked,
        /// Partitions, and no volume as a whole.
        Partitions,
    }

    /// How long udisks has to answer what asks nobody: which object a
    /// device is, what it is made of.
    pub(super) const ANSWER: Duration = Duration::from_secs(30);

    /// How long a mount, an unmount, an unlock or a lock may take: the
    /// system's password dialog waits for the user, then a key derivation
    /// takes seconds and flushing a slow stick before unmounting longer.
    pub(super) const ASKING: Duration = Duration::from_mins(10);

    /// How often an unmount refused as busy is asked again.
    const AGAIN: Duration = Duration::from_millis(150);

    /// udisks on a connection of its own, and how long each call may take
    /// (shorter in the tests).
    pub(super) struct Udisks {
        bus: zbus::Connection,
        answer: Duration,
        asking: Duration,
    }

    /// Whether a call may wait for the user: polkit asks then.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Asks {
        Nobody,
        Maybe,
    }

    impl Udisks {
        /// On the system bus.
        pub(super) fn system() -> anyhow::Result<Self> {
            let bus = zbus::blocking::connection::Builder::system()
                .and_then(zbus::blocking::connection::Builder::build)
                .map_err(unreached)?;
            Ok(Self::on(bus.into_inner(), ANSWER, ASKING))
        }

        pub(super) fn on(bus: zbus::Connection, answer: Duration, asking: Duration) -> Self {
            Self {
                bus,
                answer,
                asking,
            }
        }

        /// Mount `device` and answer where.
        pub(super) fn mount(&self, device: &str) -> anyhow::Result<PathBuf> {
            let object = self.object(device)?;
            let point: String = self
                .call(&object, FILESYSTEM, "Mount", &(no_options(),), Asks::Maybe)
                .map_err(|error| {
                    // Said by udisks as an interface it lacks.
                    match self.property::<String>(&object, BLOCK, "IdUsage") {
                        Ok(usage) if usage != "filesystem" => words!(
                            places_no_filesystem = "it holds no filesystem this system knows",
                            note = "Why a volume (a drive, a disk image) was not mounted, after a colon: it was never formatted, or by a system this one does not read."
                        )
                        .into(),
                        _ => error,
                    }
                })?;
            Ok(PathBuf::from(point))
        }

        /// Make the image file `file` a block device (a loop device), let
        /// go of by its caller ([`super::Loop`]), and answer it (`/dev/loop3`)
        /// and what it holds.
        pub(super) fn attach(
            &self,
            file: &std::fs::File,
            read_only: bool,
        ) -> anyhow::Result<(String, Holds)> {
            let options = HashMap::from([("read-only", Value::from(read_only))]);
            let object: OwnedObjectPath = self.call(
                "/org/freedesktop/UDisks2/Manager",
                "org.freedesktop.UDisks2.Manager",
                "LoopSetup",
                &(zbus::zvariant::Fd::from(file), options),
                Asks::Maybe,
            )?;
            let device: Vec<u8> = self.property(&object, BLOCK, "Device")?;
            let device = device.strip_suffix(&[0]).unwrap_or(&device);
            // Read by udisks as the device appears: asked for a moment.
            let usage =
                || -> String { self.property(&object, BLOCK, "IdUsage").unwrap_or_default() };
            let mut holds = Holds::Volume;
            for _ in 0..40 {
                let parted = self.property::<String>(&object, PARTITIONS, "Type").is_ok();
                // Read after the partitions: an ISO made for USB sticks too
                // has a table, and is a volume as a whole.
                let usage = usage();
                if !usage.is_empty() {
                    if usage == "crypto" {
                        holds = Holds::Locked;
                    }
                    break;
                }
                if parted {
                    holds = Holds::Partitions;
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok((String::from_utf8_lossy(device).into_owned(), holds))
        }

        /// Mark the loop device `device` to be let go of at its last close
        /// ([`super::Loop`]).
        pub(super) fn set_autoclear(&self, device: &str) -> anyhow::Result<()> {
            let object = self.object(device)?;
            self.call::<()>(
                &object,
                LOOP,
                "SetAutoclear",
                &(true, no_options()),
                Asks::Maybe,
            )
        }

        /// Let go of the loop device `device` now, locked again first where
        /// it was unlocked: unlocked, it is held, and what it holds stays
        /// readable.
        pub(super) fn delete_loop(&self, device: &str) -> anyhow::Result<()> {
            let object = self.object(device)?;
            let unlocked = self
                .property::<OwnedObjectPath>(&object, ENCRYPTED, "CleartextDevice")
                .is_ok_and(|cleartext| cleartext.as_str() != "/");
            if unlocked {
                // Just unlocked, udisks may still be reading what is in it.
                let mut tries = 0;
                while let Err(error) =
                    self.call::<()>(&object, ENCRYPTED, "Lock", &(no_options(),), Asks::Maybe)
                {
                    tries += 1;
                    if tries == 10 || super::is_dismissed(&error) {
                        return Err(error);
                    }
                    std::thread::sleep(AGAIN);
                }
            }
            self.call::<()>(&object, LOOP, "Delete", &(no_options(),), Asks::Maybe)
        }

        /// Unlock `device` and answer its cleartext device (`/dev/dm-3`).
        pub(super) fn unlock(&self, device: &str, passphrase: &str) -> anyhow::Result<String> {
            let object = self.object(device)?;
            let cleartext: OwnedObjectPath = self
                .call(
                    &object,
                    ENCRYPTED,
                    "Unlock",
                    &(passphrase, no_options()),
                    Asks::Maybe,
                )
                .map_err(|error| {
                    if wrong_key(&error.to_string()) {
                        anyhow::Error::new(super::Refused)
                    } else {
                        error
                    }
                })?;
            let device: Vec<u8> = self.property(&cleartext, BLOCK, "Device")?;
            // A path udisks gives with its terminating NUL.
            let device = device.strip_suffix(&[0]).unwrap_or(&device);
            Ok(String::from_utf8_lossy(device).into_owned())
        }

        /// Unmount `source`, asked again while it is busy, for `busy_for`
        /// from udisks's first answer and while `keep_trying` says so; then
        /// lock the container it was unlocked from, if any, so the volume
        /// is safe to unplug and asks for its passphrase next time. The
        /// unmount's result and the lock's are told apart.
        pub(super) fn unmount(
            &self,
            source: &str,
            busy_for: Duration,
            keep_trying: &mut dyn FnMut() -> bool,
        ) -> anyhow::Result<super::Unmounted> {
            let object = self.object(source)?;
            // `/` where it was unlocked from nothing.
            let container = self
                .property::<OwnedObjectPath>(&object, BLOCK, "CryptoBackingDevice")
                .ok()
                .filter(|container| container.as_str() != "/");
            let mut until = None;
            loop {
                match self.call::<()>(
                    &object,
                    FILESYSTEM,
                    "Unmount",
                    &(no_options(),),
                    Asks::Maybe,
                ) {
                    Err(error) if super::is_busy(&error) => {
                        // Counted from the first answer: not from before a
                        // password dialog the user took time over.
                        let until = *until.get_or_insert_with(|| Instant::now() + busy_for);
                        if Instant::now() >= until || !keep_trying() {
                            return Err(error);
                        }
                        std::thread::sleep(AGAIN);
                    }
                    result => break result?,
                }
            }
            let locked = container.map_or(Ok(()), |container| {
                self.call::<()>(&container, ENCRYPTED, "Lock", &(no_options(),), Asks::Maybe)
            });
            Ok(super::Unmounted { locked })
        }

        /// Whether udisks runs, or the bus starts it when asked.
        pub(super) fn present(&self) -> bool {
            let names = zbus::fdo::DBusProxy::new(&self.bus);
            let Ok(service) = zbus::names::BusName::from_static_str(SERVICE) else {
                return false;
            };
            Self::within(self.answer, async {
                let names = names.await?;
                Ok(names.name_has_owner(service).await?
                    || names
                        .list_activatable_names()
                        .await?
                        .iter()
                        .any(|name| name.as_str() == SERVICE))
            })
            .unwrap_or(false)
        }

        /// The object udisks shows `device` as (any of its names:
        /// `/dev/dm-3`, `/dev/mapper/luks-…`).
        fn object(&self, device: &str) -> anyhow::Result<OwnedObjectPath> {
            let spec = HashMap::from([("path", Value::from(device))]);
            let found: Vec<OwnedObjectPath> = self.call(
                "/org/freedesktop/UDisks2/Manager",
                "org.freedesktop.UDisks2.Manager",
                "ResolveDevice",
                &(spec, no_options()),
                Asks::Nobody,
            )?;
            found.into_iter().next().ok_or_else(|| {
                words!(
                    places_device_gone = "{ $device } is no longer there",
                    device = device,
                    note = "Why a volume was not mounted, unlocked or unmounted: the system no longer has the device the sidebar showed. device: its path (/dev/sdb1)."
                )
                .into()
            })
        }

        async fn proxy<'a>(
            &'a self,
            object: &'a str,
            interface: &'a str,
        ) -> zbus::Result<zbus::Proxy<'a>> {
            zbus::proxy::Builder::<zbus::Proxy<'a>>::new(&self.bus)
                .destination(SERVICE)?
                .path(object)?
                .interface(interface)?
                .cache_properties(zbus::proxy::CacheProperties::No)
                .build()
                .await
        }

        fn call<T>(
            &self,
            object: &str,
            interface: &str,
            method: &str,
            arguments: &(impl serde::Serialize + zbus::zvariant::DynamicType),
            asks: Asks,
        ) -> anyhow::Result<T>
        where
            T: for<'d> serde::Deserialize<'d> + zbus::zvariant::Type,
        {
            let limit = match asks {
                Asks::Nobody => self.answer,
                Asks::Maybe => self.asking,
            };
            Self::within(limit, async {
                let proxy = self.proxy(object, interface).await?;
                match asks {
                    Asks::Nobody => proxy.call(method, arguments).await,
                    Asks::Maybe => proxy
                        .call_with_flags(
                            method,
                            zbus::proxy::MethodFlags::AllowInteractiveAuth.into(),
                            arguments,
                        )
                        .await?
                        // A reply is always awaited: no NoReplyExpected.
                        .ok_or(zbus::Error::InvalidReply),
                }
            })
        }

        fn property<T>(&self, object: &str, interface: &str, name: &str) -> anyhow::Result<T>
        where
            T: TryFrom<OwnedValue>,
            T::Error: Into<zbus::Error>,
        {
            Self::within(self.answer, async {
                self.proxy(object, interface)
                    .await?
                    .get_property::<T>(name)
                    .await
            })
        }

        /// `asked`'s answer, given up on after `limit`: then, udisks did not
        /// answer in time, which is said so.
        fn within<T>(
            limit: Duration,
            asked: impl std::future::Future<Output = zbus::Result<T>>,
        ) -> anyhow::Result<T> {
            let answered = async_io::block_on(futures_lite::future::or(
                async { Some(asked.await) },
                async {
                    async_io::Timer::after(limit).await;
                    None
                },
            ));
            match answered {
                Some(answer) => answer.map_err(said),
                None => Err(words!(
                    places_udisks_silent = "udisks did not answer in time",
                    note = "Why a volume was not mounted, unlocked or unmounted: the system's service that does it (udisks, a name) gave no answer in time (half a minute to find the device, ten minutes for what may wait for the user's password)."
                )
                .into()),
            }
        }
    }

    /// No options: no `auth.no_user_interaction`, so polkit may ask.
    fn no_options() -> HashMap<&'static str, Value<'static>> {
        HashMap::new()
    }

    /// Whether udisks's words for a failed unlock say the passphrase was
    /// wrong: cryptsetup's refusal of every key slot (`EPERM`), which
    /// libblockdev 3 says "Incorrect passphrase" after "Failed to activate
    /// device" (seen with udisks 2.10), an older one "Operation not
    /// permitted", an older cryptsetup "No key available". Any other
    /// failure to activate is said as udisks said it.
    pub(super) fn wrong_key(said: &str) -> bool {
        [
            "Incorrect passphrase",
            "Operation not permitted",
            "No key available",
        ]
        .iter()
        .any(|wrong| said.contains(wrong))
    }

    /// What udisks answered, as Skwir tells it: the user's own cancel, a
    /// volume something uses, a password no program is there to ask, or
    /// udisks's own words.
    fn said(error: zbus::Error) -> anyhow::Error {
        let zbus::Error::MethodError(name, message, _) = &error else {
            return unreached(error);
        };
        let message = message.clone().unwrap_or_else(|| name.to_string());
        match name.as_str() {
            "org.freedesktop.UDisks2.Error.NotAuthorizedDismissed" => {
                anyhow::Error::new(super::Dismissed(message))
            }
            // polkit would have taken a password, and no authentication
            // agent was there to ask it.
            "org.freedesktop.UDisks2.Error.NotAuthorizedCanObtain" => words!(
                places_password_unasked = "a password is needed, and no program is running to ask for it (a polkit authentication agent)",
                note = "Why a volume was not mounted, unlocked or unmounted: the system wants the user's or an administrator's password, and the desktop runs no program that asks for it. polkit is a name."
            )
            .into(),
            "org.freedesktop.UDisks2.Error.DeviceBusy" => {
                anyhow::Error::new(super::Busy(message))
            }
            "org.freedesktop.DBus.Error.ServiceUnknown"
            | "org.freedesktop.DBus.Error.NameHasNoOwner"
            | "org.freedesktop.DBus.Error.NoReply"
            | "org.freedesktop.DBus.Error.Timeout" => unreached(error),
            // An older udisks says a busy volume in its words alone.
            _ if message.contains("target is busy") => anyhow::Error::new(super::Busy(message)),
            // udisks says what went wrong.
            _ => anyhow::Error::msg(message),
        }
    }

    fn unreached(error: zbus::Error) -> anyhow::Error {
        words!(
            places_udisks_unreached = "udisks could not be reached: { $error }",
            error = anyhow::Error::from(error),
            note = "udisks is the system's service that mounts and unlocks volumes (a name). error: why, as the system said it."
        )
        .into()
    }
}

/// Whether udisks, which mounts, unlocks and unmounts volumes on Linux, is
/// there to ask: running, or started by the system bus when asked. Asks
/// the bus: call from a worker.
pub fn udisks_present() -> bool {
    #[cfg(target_os = "linux")]
    {
        udisks::Udisks::system().is_ok_and(|udisks| udisks.present())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// The user dismissed the system's password dialog (polkit's) for a
/// volume: a cancel, said nowhere ([`is_dismissed`]).
#[derive(Debug)]
pub struct Dismissed(String);

impl std::fmt::Display for Dismissed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Dismissed {}

/// Whether [`mount`], [`unlock`] or [`unmount`] stopped as the user
/// dismissed the system's password dialog: the user's cancel, no error.
pub fn is_dismissed(error: &anyhow::Error) -> bool {
    error.is::<Dismissed>()
}

/// Something still uses the volume, so udisks did not unmount it
/// ([`is_busy`]); udisks's words.
#[derive(Debug)]
pub struct Busy(String);

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Busy {}

/// Mount through udisks (`diskutil` on a Mac) and return the mount point.
/// The system may ask for a password first ([`is_dismissed`] when the
/// user cancels it). Blocks: worker only.
pub fn mount(device: &str) -> anyhow::Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        apfs::mount(device)
    }
    #[cfg(windows)]
    {
        let _ = device;
        Err(skwir_core::system::not_yet_words(skwir_core::words!(
            places_mount_not_yet = "Mounting a volume is not available on { $system } yet",
            system = skwir_core::system::named(),
            note = "Why a volume shown in the sidebar is not mounted. system: the system's name (Windows)."
        ))
        .into())
    }
    #[cfg(target_os = "linux")]
    {
        udisks::Udisks::system()?.mount(device)
    }
}

/// An image file attached as a volume ([`attach_image`]).
#[derive(Debug)]
pub enum Attached {
    /// A device to mount, or to unlock first where `locked`: on Linux, a
    /// loop device, let go of when `held` is dropped unless it was kept.
    Device {
        device: String,
        locked: bool,
        held: Loop,
    },
    /// Mounted already, where (a Mac's `hdiutil attach`).
    Mounted(PathBuf),
    /// Encrypted, unlocked and mounted at once with its passphrase, which
    /// it waits for (a Mac's).
    Asks(Encrypted),
    /// Handed to the system, which shows it itself (Windows' ISO and
    /// `.vhdx`, mounted by their own verb).
    BySystem,
}

/// An encrypted image a Mac attaches with its passphrase.
#[derive(Debug)]
pub struct Encrypted {
    /// What it is known by, wherever its file is.
    pub uuid: Option<String>,
    #[cfg(target_os = "macos")]
    path: PathBuf,
    #[cfg(target_os = "macos")]
    read_only: bool,
}

impl Encrypted {
    /// Attach it with `passphrase`, and answer where it is mounted. Blocks:
    /// worker only.
    ///
    /// # Errors
    /// [`is_refused`] where the passphrase is not its own, or what the
    /// system says.
    pub fn open(&self, passphrase: &str) -> anyhow::Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            hdiutil::attach(&self.path, self.read_only, Some(passphrase))
        }
        #[cfg(not(target_os = "macos"))]
        {
            // Made on a Mac alone.
            let _ = passphrase;
            anyhow::bail!(Refused)
        }
    }
}

/// A loop device attached for an image ([`Attached::Device`]): deleted when
/// dropped, as when its passphrase was not given or it did not mount,
/// unless [`Loop::keep_while_used`] was called once it was mounted.
///
/// The kernel lets go of a loop device marked so (autoclear) at its last
/// close: marked as soon as it is made, it goes as udisks' own probe
/// closes it, before its contents are read. It is marked once a
/// filesystem, or the volume unlocked from it, holds it.
#[derive(Debug)]
pub struct Loop {
    device: Option<String>,
}

impl Loop {
    /// Keep the device while it is used, the system letting go of it once
    /// unmounted (and locked). Blocks: worker only.
    pub fn keep_while_used(mut self) -> anyhow::Result<()> {
        let Some(device) = self.device.take() else {
            return Ok(());
        };
        #[cfg(target_os = "linux")]
        {
            let set = udisks::Udisks::system().and_then(|u| u.set_autoclear(&device));
            if set.is_err() {
                // Not let go of by itself: removed now rather than left.
                self.device = Some(device);
            }
            set
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = device;
            Ok(())
        }
    }
}

impl Drop for Loop {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(device) = self.device.take() {
            let deleted = udisks::Udisks::system().and_then(|u| u.delete_loop(&device));
            if let Err(error) = deleted {
                tracing::warn!("loop device {device} not let go of: {error:#}");
            }
        }
    }
}

/// Attach the image file at `path` as a volume (ADR-172, 13): a disk
/// image, plain or the system's own encrypted kind (LUKS on Linux, a
/// Mac's encrypted `.dmg` or `.sparsebundle`). Blocks: worker only.
///
/// `read_only`: as asked; `None` for what suits the image. Mounted to be
/// written in, an image is changed by being opened (its mount's time, its
/// journal), and a download is no longer the one its checksum names: only
/// an encrypted one, kept to write in, is opened so, and read only where
/// the file cannot be written.
///
/// # Errors
/// The file unreadable, the system refusing, or none here to ask.
pub fn attach_image(path: &std::path::Path, read_only: Option<bool>) -> anyhow::Result<Attached> {
    #[cfg(target_os = "linux")]
    {
        let mut read_only = match read_only {
            Some(asked) => asked,
            None => !is_luks(path)?,
        };
        let file = if read_only {
            std::fs::File::open(path)?
        } else {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
            {
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::PermissionDenied
                            | std::io::ErrorKind::ReadOnlyFilesystem
                    ) =>
                {
                    read_only = true;
                    std::fs::File::open(path)?
                }
                opened => opened?,
            }
        };
        let (device, holds) = udisks::Udisks::system()?.attach(&file, read_only)?;
        // Held from here on: let go of with any error below.
        let held = Loop {
            device: Some(device.clone()),
        };
        if holds == udisks::Holds::Partitions {
            anyhow::bail!(words!(
                places_image_partitions = "This image holds partitions, as a whole disk does: Skwir does not open them yet",
                note = "Why Open as Volume refused a disk image (.img): it is a copy of a whole disk, not of one volume."
            ));
        }
        Ok(Attached::Device {
            held,
            device,
            locked: holds == udisks::Holds::Locked,
        })
    }
    #[cfg(target_os = "macos")]
    {
        let (encrypted, uuid) = hdiutil::ask_encrypted(path)?;
        // hdiutil itself opens read only what cannot be written.
        let read_only = read_only.unwrap_or(!encrypted);
        if encrypted {
            return Ok(Attached::Asks(Encrypted {
                uuid,
                path: path.to_path_buf(),
                read_only,
            }));
        }
        hdiutil::attach(path, read_only, None).map(Attached::Mounted)
    }
    #[cfg(windows)]
    {
        let _ = read_only;
        crate::open::open_path(path)?;
        Ok(Attached::BySystem)
    }
}

/// Whether the file at `path` is a LUKS container, by its first bytes.
#[cfg(target_os = "linux")]
fn is_luks(path: &std::path::Path) -> std::io::Result<bool> {
    use std::io::Read as _;
    let mut head = Vec::new();
    crate::file::open_regular(path)?
        .take(6)
        .read_to_end(&mut head)?;
    Ok(head == *b"LUKS\xba\xbe")
}

/// The system refused the passphrase given to unlock a volume
/// ([`is_refused`]): typed wrong, or kept from before it changed.
#[derive(Debug)]
pub struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Words, so that a chain said in the reader's language says it so.
        std::fmt::Display::fmt(
            &words!(
                places_passphrase_refused = "The passphrase was not accepted",
                note = "Why an encrypted volume was not unlocked: the passphrase was typed wrong, or has changed."
            ),
            f,
        )
    }
}

impl std::error::Error for Refused {}

/// Whether [`unlock`] failed because the passphrase was refused, which
/// another may answer, rather than for something it cannot.
pub fn is_refused(error: &anyhow::Error) -> bool {
    error.is::<Refused>()
}

/// Unlock an encrypted volume and return its cleartext device (a Mac's
/// APFS volume is its own, mounted by then). The passphrase travels to
/// udisks over the system bus (on a Mac on `diskutil`'s standard input),
/// never on a command line, and is not kept here. The system may ask for
/// a password too ([`is_dismissed`] when the user cancels it). Windows
/// asks for it itself ([`SYSTEM_ASKS`]). Blocks: worker only.
pub fn unlock(device: &str, passphrase: &str) -> anyhow::Result<String> {
    #[cfg(target_os = "macos")]
    {
        apfs::unlock(device, passphrase)
    }
    #[cfg(windows)]
    {
        let _ = (device, passphrase);
        anyhow::bail!(words!(
            places_bitlocker_asks =
                "Windows asks for a BitLocker drive's password itself: open the drive",
            note = "BitLocker is Windows' encryption of drives (a name)."
        ))
    }
    #[cfg(target_os = "linux")]
    {
        udisks::Udisks::system()?.unlock(device, passphrase)
    }
}

/// Whether the system asks for a locked volume's passphrase itself, in a
/// dialog of its own that offers to remember it (Windows' BitLocker): Skwir
/// then asks nothing and keeps nothing ([`unlock_by_system`], ADR-088).
pub const SYSTEM_ASKS: bool = cfg!(windows);

/// Unlock `device` through the system's own dialog, where it asks itself
/// ([`SYSTEM_ASKS`]), and answer where it is then, `None` when the user
/// left it locked or `cancel` came first. Blocks until the dialog closes:
/// worker only.
pub fn unlock_by_system(device: &str, cancel: &CancelToken) -> anyhow::Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        crate::windows::unlock_drive(device, cancel)
    }
    #[cfg(not(windows))]
    {
        let _ = (device, cancel);
        anyhow::bail!(words!(
            places_system_asks_not = "This system does not ask for a volume's passphrase itself",
            note = "Skwir asks for an encrypted volume's passphrase on this system; the system has no dialog of its own for it."
        ))
    }
}

/// Whether udisks refused to unmount because something still uses the
/// volume ([`Busy`]).
pub fn is_busy(error: &anyhow::Error) -> bool {
    error.is::<Busy>()
}

/// Write to the drive what the filesystem mounted at `path` still holds in
/// memory, and say what could not be. Unmounting writes it too, but the
/// kernel takes the mount out of the list as the unmount begins, before
/// those writes, so the volume would look unmounted while the drive is
/// still being written, and a write lost then is not reported. Blocks for
/// as long as the drive takes: worker only.
pub fn flush(path: &Path) -> anyhow::Result<()> {
    // Closed before the unmount, which this would otherwise hold up.
    skwir_core::fs::Dir::open(path)?.sync_volume()?;
    Ok(())
}

/// What another program says of an unmount (`follow_unmounts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnmountNotice {
    /// A desktop announced it before unmounting (GIO, Solid), and asks
    /// again while it is refused (GNOME's dialog retries).
    Announced(Vec<PathBuf>),
    /// udisks began it, asked by a program that announces nothing
    /// (`udisksctl`, udiskie): as the system unmounts, so what held the
    /// volume then made it refuse.
    Begun(Vec<PathBuf>),
    /// udisks's unmount of these was refused (busy, or anything else).
    Refused(Vec<PathBuf>),
}

/// Call `told` with what other programs say of unmounting a volume, until
/// `stop` (ADR-149, amended): on the session bus, GIO's volume monitor
/// before an unmount through it (GNOME's Eject, Nautilus, `gio mount -u`:
/// `MountPreUnmount`, the mount's root a `file://` URI) and KDE's Solid
/// before a teardown (Dolphin, the device notifier: `teardownRequested`,
/// the device's udi in its object path); on the system bus, udisks's
/// unmount jobs, whoever asked (`filesystem-unmount`, its block devices
/// in `Objects`, then `Completed`). On threads of their own, connecting
/// again when a bus is; `told` takes each at once and hands what may wait
/// to a worker. On Windows, what Windows says of removing, locking or
/// dismounting a drive a folder watch is on (`devices`, ADR-149 amended):
/// asked, `Announced`, the window answering once Skwir's watches there
/// are let go of; the removal refused or cancelled, `Refused`. On macOS,
/// `DiskArbitration`'s approval of any unmount (`devices`): `Announced`,
/// approved once Skwir's folders there are let go of; a refusal is
/// Finder's to say. Whether it follows.
pub fn follow_unmounts(
    stop: &CancelToken,
    told: impl Fn(UnmountNotice) + Send + Sync + 'static,
) -> bool {
    #[cfg(target_os = "linux")]
    {
        let told = std::sync::Arc::new(told);
        let session = {
            let (stop, told) = (stop.clone(), std::sync::Arc::clone(&told));
            std::thread::Builder::new()
                .name("skwir-unmounts".into())
                .spawn(move || {
                    crate::bus::keep(crate::bus::session, &stop, |bus| {
                        let rules = signal_rules(
                            None,
                            &[
                                ("org.gtk.Private.RemoteVolumeMonitor", "MountPreUnmount"),
                                ("org.kde.Solid.Device", "teardownRequested"),
                            ],
                        );
                        crate::bus::listen(
                            bus,
                            rules,
                            &stop,
                            || {},
                            |message| {
                                let points = announced(message);
                                tracing::debug!(?points, "an unmount announced");
                                if !points.is_empty() {
                                    told(UnmountNotice::Announced(points));
                                }
                            },
                        );
                    });
                })
                .is_ok()
        };
        let system = {
            let (stop, told) = (stop.clone(), std::sync::Arc::clone(&told));
            std::thread::Builder::new()
                .name("skwir-udisks-jobs".into())
                .spawn(move || {
                    crate::bus::keep(zbus::blocking::Connection::system, &stop, |bus| {
                        let rules = signal_rules(
                            Some("org.freedesktop.UDisks2"),
                            &[
                                ("org.freedesktop.DBus.ObjectManager", "InterfacesAdded"),
                                ("org.freedesktop.UDisks2.Job", "Completed"),
                            ],
                        );
                        // The unmount jobs begun, by their object, with the
                        // points they unmount.
                        let mut jobs: std::collections::HashMap<String, Vec<PathBuf>> =
                            std::collections::HashMap::new();
                        crate::bus::listen(
                            bus,
                            rules,
                            &stop,
                            || {},
                            |message| match udisks_job(message) {
                                Some(Job::Begun(job, blocks)) => {
                                    let points: Vec<PathBuf> =
                                        blocks.iter().flat_map(|b| points_of_block(b)).collect();
                                    tracing::debug!(?points, "an unmount begun by udisks");
                                    if !points.is_empty() {
                                        jobs.insert(job, points.clone());
                                        told(UnmountNotice::Begun(points));
                                    }
                                }
                                Some(Job::Ended(job, success)) => {
                                    if let Some(points) = jobs.remove(&job)
                                        && !success
                                    {
                                        told(UnmountNotice::Refused(points));
                                    }
                                }
                                None => {}
                            },
                        );
                    });
                })
                .is_ok()
        };
        session || system
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        crate::devices::follow(stop, std::sync::Arc::new(told))
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = (stop, told);
        false
    }
}

/// Match rules for the signals `pairs` names, by interface and member,
/// sent by `sender` where one is named.
#[cfg(target_os = "linux")]
fn signal_rules(
    sender: Option<&'static str>,
    pairs: &[(&'static str, &'static str)],
) -> Vec<zbus::MatchRule<'static>> {
    pairs
        .iter()
        .filter_map(|(interface, member)| {
            let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal);
            let rule = match sender {
                Some(sender) => rule.sender(sender).ok()?,
                None => rule,
            };
            rule.interface(*interface)
                .and_then(|rule| rule.member(*member))
                .map(zbus::match_rule::Builder::build)
                .ok()
        })
        .collect()
}

/// What a signal of udisks says of an unmount job.
#[cfg(target_os = "linux")]
#[derive(Debug, PartialEq, Eq)]
enum Job {
    /// Begun: its object, and the block devices it unmounts (`loop0`).
    Begun(String, Vec<String>),
    /// Ended: its object, and whether it unmounted.
    Ended(String, bool),
}

/// The unmount job a signal of udisks tells of: one added to its objects
/// (`InterfacesAdded`, a `Job` whose `Operation` is `filesystem-unmount`),
/// or one completed (`Completed`, on the job's object).
#[cfg(target_os = "linux")]
fn udisks_job(message: &zbus::Message) -> Option<Job> {
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};
    let header = message.header();
    match header.member()?.as_str() {
        "InterfacesAdded" => {
            let (job, interfaces) = message
                .body()
                .deserialize::<(
                    OwnedObjectPath,
                    std::collections::HashMap<
                        String,
                        std::collections::HashMap<String, OwnedValue>,
                    >,
                )>()
                .ok()?;
            let props = interfaces.get("org.freedesktop.UDisks2.Job")?;
            let operation = String::try_from(props.get("Operation")?.try_clone().ok()?).ok()?;
            if operation != "filesystem-unmount" {
                return None;
            }
            let objects =
                Vec::<OwnedObjectPath>::try_from(props.get("Objects")?.try_clone().ok()?).ok()?;
            let blocks = objects
                .iter()
                .filter_map(|object| {
                    let name = object
                        .as_str()
                        .strip_prefix("/org/freedesktop/UDisks2/block_devices/")?;
                    unescaped(name).filter(|name| !name.is_empty() && !name.contains('/'))
                })
                .collect();
            Some(Job::Begun(job.as_str().to_owned(), blocks))
        }
        "Completed" => {
            let (success, _) = message.body().deserialize::<(bool, String)>().ok()?;
            Some(Job::Ended(header.path()?.as_str().to_owned(), success))
        }
        _ => None,
    }
}

/// `text` with each `_` and the two hex digits after it made the byte they
/// name: how Solid escapes a udi in an object path, and udisks a device's
/// name (`dm_2d3` for `dm-3`). `None` for an escape cut short.
#[cfg(target_os = "linux")]
fn unescaped(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'_' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The mount points a notice of an unmount names: GIO's mount's root,
/// a `file://` URI; Solid's device, by the mounts of its block device or
/// of what it holds unlocked.
#[cfg(target_os = "linux")]
fn announced(message: &zbus::Message) -> Vec<PathBuf> {
    type Mount = (
        String,
        String,
        String,
        String,
        String,
        String,
        bool,
        String,
        Vec<String>,
        String,
        std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
    );
    let header = message.header();
    match header.member().map(zbus::names::MemberName::as_str) {
        Some("MountPreUnmount") => message
            .body()
            .deserialize::<(String, String, Mount)>()
            .ok()
            .and_then(|(_, _, mount)| crate::uri::local_path_of(&mount.5))
            .into_iter()
            .collect(),
        Some("teardownRequested") => header
            .path()
            .and_then(|path| solid_block(path.as_str()))
            .map(|block| points_of_block(&block))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The block device (`sdb1`, `dm-3`) Solid's object path for a device
/// names: `/org/kde/solid/Device_` and its udi, `_` escaping each byte
/// other than a letter, a digit and `.~-`; a udisks udi
/// (`/org/freedesktop/UDisks2/block_devices/sdb1`) ends with the device's
/// name, escaped as udisks escapes it (`dm_2d3`).
#[cfg(target_os = "linux")]
fn solid_block(path: &str) -> Option<String> {
    let udi = unescaped(path.strip_prefix("/org/kde/solid/Device_")?)?;
    let name = udi.strip_prefix("/org/freedesktop/UDisks2/block_devices/")?;
    unescaped(name).filter(|name| !name.is_empty() && !name.contains('/'))
}

/// Where `block`'s filesystem is mounted, or the filesystem of what is
/// made of it (a LUKS container's, a volume group's on it): sysfs's
/// `slaves` and the mount table, both in memory.
#[cfg(target_os = "linux")]
fn points_of_block(block: &str) -> Vec<PathBuf> {
    points_made_of(Path::new("/sys/class/block"), block)
}

/// [`points_of_block`], with sysfs's block devices at `sys`.
#[cfg(target_os = "linux")]
fn points_made_of(sys: &Path, block: &str) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read("/proc/self/mountinfo") else {
        return Vec::new();
    };
    skwir_core::fs::volume::mountinfo(&text)
        .into_iter()
        .filter(|mounted| {
            // A device's alone: no other source is a path to follow.
            if !mounted.source.as_encoded_bytes().starts_with(b"/dev/") {
                return false;
            }
            let Some(name) = std::fs::canonicalize(&mounted.source)
                .ok()
                .and_then(|device| Some(device.strip_prefix("/dev").ok()?.to_path_buf()))
            else {
                return false;
            };
            made_of(sys, name.as_os_str(), block, LAYERS)
        })
        .map(|mounted| mounted.point)
        .collect()
}

/// How many layers a block device is followed down through: LVM on LUKS on
/// RAID is three.
#[cfg(target_os = "linux")]
const LAYERS: u8 = 8;

/// Whether the block device `name` is `block`, or is made of it through at
/// most `layers` layers (device mapper's LUKS and LVM, RAID): each one's
/// `slaves` in sysfs at `sys`.
#[cfg(target_os = "linux")]
fn made_of(sys: &Path, name: &std::ffi::OsStr, block: &str, layers: u8) -> bool {
    if name == block {
        return true;
    }
    let Some(below) = layers.checked_sub(1) else {
        return false;
    };
    std::fs::read_dir(sys.join(name).join("slaves")).is_ok_and(|slaves| {
        slaves
            .flatten()
            .any(|slave| made_of(sys, &slave.file_name(), block, below))
    })
}

/// What an unmount came to once the volume was unmounted: whether the
/// container under it, if any, was locked again ([`is_dismissed`] when the
/// user cancelled the system's password dialog for it).
#[derive(Debug)]
pub struct Unmounted {
    pub locked: anyhow::Result<()>,
}

/// Unmount through udisks, asked again while something still uses the
/// volume ([`is_busy`]), for `busy_for` from the first answer and while
/// `keep_trying` says so; then lock the container under it if there is
/// one, so the volume is safe to unplug and asks for its passphrase next
/// time ([`Unmounted`]). The system may ask for a password first
/// ([`is_dismissed`]). Linux alone: no mount of a Mac or Windows is
/// udisks's ([`Mount::udisks`]). Blocks: worker only.
pub fn unmount(
    source: &str,
    busy_for: Duration,
    keep_trying: &mut dyn FnMut() -> bool,
) -> anyhow::Result<Unmounted> {
    #[cfg(target_os = "linux")]
    {
        udisks::Udisks::system()?.unmount(source, busy_for, keep_trying)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (source, busy_for, keep_trying);
        Err(skwir_core::system::not_yet_words(skwir_core::words!(
            places_unmount_not_yet = "Unmounting a volume is not available on { $system } yet",
            system = skwir_core::system::named(),
            note = "Why a volume was not unmounted. system: the system's name (Windows)."
        ))
        .into())
    }
}

pub fn home() -> Option<PathBuf> {
    skwir_core::os_path::home()
}

/// The user's folders, the home folder itself excluded, where they are
/// kept ([`user_folders`]): those on this machine that are there, and
/// those on a server, never looked at there (a Documents redirected to a
/// share that stopped answering, ADR-077). On a worker: what leads to each
/// is read on this machine (`fs::reach`).
pub fn user_dirs() -> Vec<UserDir> {
    user_dirs_there(&user_folders())
}

/// `kept`'s folders that are there ([`user_folders`]'s, as one read
/// them), those on a server kept unasked: on a worker, as [`user_dirs`].
pub fn user_dirs_there(kept: &[UserDir]) -> Vec<UserDir> {
    user_dirs_of(kept, &skwir_core::fs::reach::Met::default())
}

/// `kept`'s folders that are there, those on a server kept unasked.
fn user_dirs_of(kept: &[UserDir], met: &skwir_core::fs::reach::Met) -> Vec<UserDir> {
    kept.iter()
        .filter(|d| {
            skwir_core::fs::reach::remote_named(&d.path, None, met).is_some() || d.path.is_dir()
        })
        .cloned()
        .collect()
}

/// The user's folders where the system keeps them, the home folder itself
/// excluded, whether there or not: XDG's from `~/.config/user-dirs.dirs` on
/// Linux; elsewhere the system's own (Windows' known folders, a Mac's
/// `~/Documents`…), named by XDG's kinds. Read once and kept: on Linux
/// read again once its file changes, elsewhere once the places are
/// refreshed ([`read_user_folders_again`]). Asked without looking at a
/// folder, which a server or a sleeping disk may hold: on Linux the
/// configuration's file stat-ed, elsewhere the system's settings read
/// once (Windows' registry, unverified).
pub fn user_folders() -> std::sync::Arc<Vec<UserDir>> {
    let Some(home) = home() else {
        return std::sync::Arc::default();
    };
    let read = FoldersRead::now(home);
    if let Some((kept_read, kept)) = &*USER_FOLDERS.lock()
        && *kept_read == read
    {
        return std::sync::Arc::clone(kept);
    }
    let folders = std::sync::Arc::new(read.folders());
    *USER_FOLDERS.lock() = Some((read, std::sync::Arc::clone(&folders)));
    folders
}

/// The user's folders as last read ([`user_folders`]), with what they were
/// read from.
static USER_FOLDERS: parking_lot::Mutex<Option<(FoldersRead, std::sync::Arc<Vec<UserDir>>)>> =
    parking_lot::Mutex::new(None);

/// Read the user's folders again where they are next asked: the places
/// refreshed, a folder Windows or a Mac moved seen. On a worker, which
/// asks them next.
pub fn read_user_folders_again() {
    *USER_FOLDERS.lock() = None;
}

/// What the user's folders are read from: the home folder, and on Linux
/// `user-dirs.dirs` as it is now (its length and time), which a change
/// tells apart.
#[derive(PartialEq, Eq)]
struct FoldersRead {
    home: PathBuf,
    #[cfg(target_os = "linux")]
    file: Option<(PathBuf, Option<(u64, Option<std::time::SystemTime>)>)>,
}

impl FoldersRead {
    fn now(home: PathBuf) -> Self {
        #[cfg(target_os = "linux")]
        return Self::from_file(
            home,
            crate::xdg::config_home().map(|config| config.join("user-dirs.dirs")),
        );
        #[cfg(not(target_os = "linux"))]
        Self { home }
    }

    /// Read from `file`, `user-dirs.dirs`, as it is now.
    #[cfg(target_os = "linux")]
    fn from_file(home: PathBuf, file: Option<PathBuf>) -> Self {
        Self {
            file: file.map(|file| {
                let state = std::fs::metadata(&file)
                    .ok()
                    .map(|m| (m.len(), m.modified().ok()));
                (file, state)
            }),
            home,
        }
    }

    fn folders(&self) -> Vec<UserDir> {
        #[cfg(target_os = "linux")]
        let folders = {
            let Some((file, _)) = &self.file else {
                return Vec::new();
            };
            let text = std::fs::read_to_string(file).unwrap_or_default();
            parse_user_dirs(&text, &self.home)
        };
        #[cfg(not(target_os = "linux"))]
        let folders = system_user_dirs();
        folders
            .into_iter()
            .filter(|d| d.path != self.home)
            .collect()
    }
}

/// Where the system keeps the user's folders, by XDG's kind for each:
/// Windows' known folders, asked without the shell looking at them
/// (`folder_names::known_folder`).
#[cfg(windows)]
fn system_user_folders() -> [(&'static str, Option<PathBuf>); 8] {
    use ::windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
        FOLDERID_Pictures, FOLDERID_Public, FOLDERID_Templates, FOLDERID_Videos,
    };
    let at = crate::folder_names::known_folder;
    [
        ("desktop", at(&FOLDERID_Desktop)),
        ("download", at(&FOLDERID_Downloads)),
        ("documents", at(&FOLDERID_Documents)),
        ("music", at(&FOLDERID_Music)),
        ("pictures", at(&FOLDERID_Pictures)),
        ("videos", at(&FOLDERID_Videos)),
        ("publicshare", at(&FOLDERID_Public)),
        ("templates", at(&FOLDERID_Templates)),
    ]
}

/// Where the system keeps the user's folders, by XDG's kind for each: a
/// Mac's, in the home folder (`dirs` reads nothing).
#[cfg(not(any(windows, target_os = "linux")))]
fn system_user_folders() -> [(&'static str, Option<PathBuf>); 8] {
    [
        ("desktop", dirs::desktop_dir()),
        ("download", dirs::download_dir()),
        ("documents", dirs::document_dir()),
        ("music", dirs::audio_dir()),
        ("pictures", dirs::picture_dir()),
        ("videos", dirs::video_dir()),
        ("publicshare", dirs::public_dir()),
        ("templates", dirs::template_dir()),
    ]
}

/// The system's own user folders, by XDG's kind for each.
#[cfg(not(target_os = "linux"))]
fn system_user_dirs() -> Vec<UserDir> {
    system_user_folders()
        .into_iter()
        .filter_map(|(kind, path)| {
            let path = path?;
            // As Explorer or Finder shows it (ADR-139, 16), else its name.
            let name = match skwir_core::folder_names::at(&path) {
                Some(shown) => shown.to_owned(),
                None => path
                    .file_name()
                    .map_or_else(|| kind.to_owned(), |n| n.to_string_lossy().into_owned()),
            };
            Some(UserDir {
                name,
                path,
                kind: kind.to_owned(),
            })
        })
        .collect()
}

/// Parse the `user-dirs.dirs` format.
pub fn parse_user_dirs(text: &str, home: &Path) -> Vec<UserDir> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let kind = k
                .strip_prefix("XDG_")?
                .strip_suffix("_DIR")?
                .to_ascii_lowercase();
            let v = v.trim().trim_matches('"');
            let path = if let Some(rest) = v.strip_prefix("$HOME/") {
                home.join(rest)
            } else if v == "$HOME" {
                home.to_path_buf()
            } else {
                PathBuf::from(v)
            };
            let name = path
                .file_name()
                .map_or_else(|| kind.clone(), |n| n.to_string_lossy().into_owned());
            Some(UserDir { name, path, kind })
        })
        .collect()
}

/// The folders bookmarked ([`every_bookmark`]'s): the system's own list,
/// then the bookmarks file's ([`bookmarks_file`]: GTK's
/// `~/.config/gtk-3.0/bookmarks`, on Windows Skwir's own).
pub fn bookmarks() -> Vec<Bookmark> {
    every_bookmark()
        .into_iter()
        .filter_map(|b| match b {
            Bookmarked::Folder(b) => Some(b),
            Bookmarked::Address(_) => None,
        })
        .collect()
}

/// Parse `file:///path%20x Label` lines. Non-`file://` entries are skipped.
pub fn parse_bookmarks(text: &str) -> Vec<Bookmark> {
    lines_of(text).iter().filter_map(folder_bookmark).collect()
}

fn folder_bookmark(line: &Line) -> Option<Bookmark> {
    let (path, _, label) = line.mark.clone()?;
    let title = label
        .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| path.display().to_string());
    Some(Bookmark {
        title,
        path,
        kept: Kept::Here,
        in_file: true,
    })
}

/// A bookmark of a remote folder: its address as written
/// (`sftp://me@example.com/home/me`, `smb://nas/photos`) and its label, the
/// address's last part when it has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteBookmark {
    pub title: String,
    pub address: String,
}

/// The GTK bookmarks of remote folders, which another file manager wrote
/// (ADR-077): what the remote plugin opens.
pub fn remote_bookmarks() -> Vec<RemoteBookmark> {
    let Some(file) = bookmarks_file() else {
        return Vec::new();
    };
    parse_remote_bookmarks(&std::fs::read_to_string(file).unwrap_or_default())
}

/// The lines of `text` that bookmark an address of another scheme than
/// `file://` (`sftp://host/path Label`).
pub fn parse_remote_bookmarks(text: &str) -> Vec<RemoteBookmark> {
    lines_of(text).iter().filter_map(remote_bookmark).collect()
}

fn remote_bookmark(line: &Line) -> Option<RemoteBookmark> {
    if line.mark.is_some() {
        return None;
    }
    let (address, label) = address_and_label(line);
    let (scheme, rest) = address.split_once("://")?;
    if scheme.is_empty() || scheme.eq_ignore_ascii_case("file") || rest.is_empty() {
        return None;
    }
    let title = label.map_or_else(|| address_name(address), str::to_owned);
    Some(RemoteBookmark {
        title,
        address: address.to_owned(),
    })
}

/// The name an address shows without a label: its last part, decoded.
pub fn address_name(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let named = rest.trim_end_matches('/');
    let last = named.rsplit('/').next().unwrap_or(named);
    String::from_utf8_lossy(&crate::uri::percent_decode(last)).into_owned()
}

/// A bookmark of either kind, as the file orders them: what the sidebar
/// lists, a folder's and an address's side by side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bookmarked {
    Folder(Bookmark),
    Address(RemoteBookmark),
}

/// Every bookmark, folders and addresses: the system's own list first,
/// as last read ([`read_system_bookmarks`]: Quick Access's pins, Finder's
/// favorites), then the bookmarks file's in its order, a folder the
/// system's list holds left out of it. From memory and the file: never
/// the shell's.
pub fn every_bookmark() -> Vec<Bookmarked> {
    let own = bookmarks_file()
        .map(|file| parse_every_bookmark(&std::fs::read_to_string(file).unwrap_or_default()))
        .unwrap_or_default();
    merged(system_bookmarks(), own)
}

/// `system`'s bookmarks, then `own`'s less the folders `system` holds,
/// which say the file holds them too ([`Bookmark::in_file`]).
fn merged(system: Vec<Bookmark>, own: Vec<Bookmarked>) -> Vec<Bookmarked> {
    let filed: HashSet<&Path> = own
        .iter()
        .filter_map(|b| match b {
            Bookmarked::Folder(folder) => Some(folder.path.as_path()),
            Bookmarked::Address(_) => None,
        })
        .collect();
    let system: Vec<Bookmark> = system
        .into_iter()
        .map(|b| Bookmark {
            in_file: filed.contains(b.path.as_path()),
            ..b
        })
        .collect();
    let held: HashSet<PathBuf> = system.iter().map(|b| b.path.clone()).collect();
    system
        .into_iter()
        .map(Bookmarked::Folder)
        .chain(
            own.into_iter()
                .filter(|b| !matches!(b, Bookmarked::Folder(f) if held.contains(&f.path))),
        )
        .collect()
}

/// The system's own list of bookmarks as last read, and its reading
/// ([`read_system_bookmarks`]).
static SYSTEM: std::sync::LazyLock<SystemList> =
    std::sync::LazyLock::new(|| SystemList::new(Box::new(system_list), READ_DEADLINE));

/// Whether this system keeps a list of bookmarks of its own: Quick
/// Access, Finder's favorites. Linux's desktop shares GTK's file.
const SYSTEM_KEEPS_A_LIST: bool = cfg!(any(windows, target_os = "macos"));

/// How long an edit of the system's own list waits for Quick Access to pin
/// or unpin a folder, and for the list to be read again after: the shell
/// answers within moments. One of its extensions that does not, or a
/// server a folder is on, is waited for no longer: the list is shown as
/// it is once read ([`read_system_bookmarks`]).
pub(crate) const SYSTEM_LIST_WAIT: Duration = Duration::from_secs(5);

/// The system's own list as last read; empty until it answered.
fn system_bookmarks() -> Vec<Bookmark> {
    if !system_list_asked() {
        return Vec::new();
    }
    SYSTEM.list().unwrap_or_default()
}

/// Whether the system's own list answered when last read: where it did
/// not (Wine, a shell without Quick Access), the bookmarks file keeps
/// every bookmark.
fn system_answers() -> bool {
    SYSTEM.answered()
}

/// Read the system's own list of bookmarks again, kept for
/// [`every_bookmark`]: Windows' Quick Access, both ways; a Mac's Finder
/// favorites, read-only, but those already places (the home folder and its
/// user folders); none on Linux, whose desktop shares GTK's file. Never
/// where a test keeps its own bookmarks ([`keep_bookmarks_in`]).
///
/// Read on a thread of its own, one read at a time (a read asked while one
/// runs is made once it ends), and never waited for: a shell extension
/// that is slow, or a folder on a server that does not answer, holds no
/// thread of the caller's, nor what turns the caller off. A read that has
/// not ended by `READ_DEADLINE` is let go of, and the next ask reads anew.
/// `changed` runs on that thread once a read begun after this call ends,
/// if the list changed since this call, unless `cancel` was cancelled by
/// then; `asker` is told once, whatever it asked meanwhile (the newest
/// `changed`), as Explorer rewrites what Quick Access lists at every
/// folder it opens.
pub fn read_system_bookmarks(
    asker: &'static str,
    cancel: &CancelToken,
    changed: impl FnOnce() + Send + 'static,
) {
    if !system_list_asked() {
        return;
    }
    SYSTEM.ask(Some(Told::new(asker, cancel, changed)));
}

/// How long a read of the system's list is waited for before the next
/// ask reads anew, the read let go of (a shell extension that hangs):
/// doubled at each read let go of in a row, an hour at most, so one that
/// always hangs holds a thread an hour, not one an ask.
const READ_DEADLINE: Duration = Duration::from_secs(10);

/// Read the system's own list again and wait for it, [`SYSTEM_LIST_WAIT`]
/// at most: after an edit of it, before what the edit changed is shown.
fn read_system_list_now() {
    if !system_list_asked() {
        return;
    }
    let asked = SYSTEM.ask(None);
    SYSTEM.wait(asked, SYSTEM_LIST_WAIT);
}

/// A list the system keeps, as last read, and its reading: one read at a
/// time, on a thread of its own, which no caller waits for longer than it
/// chose ([`read_system_bookmarks`]).
struct SystemList {
    state: parking_lot::Mutex<Listed>,
    /// Told as a read ends.
    ended: parking_lot::Condvar,
    /// What reads the list: the system's ([`system_list`]), a test's.
    read: Box<dyn Fn() -> Option<Vec<Bookmark>> + Send + Sync>,
    /// How long a read is waited for before the next ask reads anew
    /// (`READ_DEADLINE`).
    deadline: Duration,
}

/// What a [`SystemList`] holds.
#[derive(Default)]
struct Listed {
    /// As last read; `None` until the system answered.
    list: Option<Vec<Bookmark>>,
    /// Bumped as `list` changes.
    version: u64,
    /// The reads asked, numbered: the last one's.
    asked: u64,
    /// The last read asked that a read ended since covers: one begun
    /// after it was asked.
    covered: u64,
    /// A thread reads the list.
    reading: bool,
    /// The thread reading it, numbered: one let go of (`READ_DEADLINE`)
    /// keeps nothing it reads.
    reader: u64,
    /// When the read under way began.
    began: Option<std::time::Instant>,
    /// The reads let go of in a row.
    let_go: u32,
    /// Who asked to be told the list changed, once a read covering their
    /// ask ends: one each.
    told: Vec<Told>,
}

/// One asking to be told the list changed: who, what runs unless `cancel`
/// was cancelled by then, the read it asked, and the list's version then.
struct Told {
    asker: &'static str,
    cancel: CancelToken,
    then: Box<dyn FnOnce() + Send>,
    asked: u64,
    seen: u64,
}

impl Told {
    fn new(
        asker: &'static str,
        cancel: &CancelToken,
        then: impl FnOnce() + Send + 'static,
    ) -> Told {
        Told {
            asker,
            cancel: cancel.clone(),
            then: Box::new(then),
            asked: 0,
            seen: 0,
        }
    }
}

impl SystemList {
    fn new(
        read: Box<dyn Fn() -> Option<Vec<Bookmark>> + Send + Sync>,
        deadline: Duration,
    ) -> SystemList {
        SystemList {
            state: parking_lot::Mutex::new(Listed::default()),
            ended: parking_lot::Condvar::new(),
            read,
            deadline,
        }
    }

    /// The list as last read; `None` until it answered.
    fn list(&self) -> Option<Vec<Bookmark>> {
        self.state.lock().list.clone()
    }

    /// Whether the list answered when last read.
    fn answered(&self) -> bool {
        self.state.lock().list.is_some()
    }

    /// Ask a read of the list, begun after this call: on a thread of its
    /// own where none reads, else once the read under way ends. `told`, if
    /// given, is told there as that read ends. The ask's number, for
    /// [`Self::wait`].
    fn ask(&'static self, told: Option<Told>) -> u64 {
        let mut state = self.state.lock();
        state.asked += 1;
        let asked = state.asked;
        // Who was turned off since is told nothing, and let go of at once:
        // a read that never ends would keep them.
        state.told.retain(|told| !told.cancel.is_cancelled());
        if let Some(told) = told {
            // One each: told after the newest read it asked, of a change
            // since its first ask still waiting.
            let seen = state
                .told
                .iter()
                .position(|t| t.asker == told.asker)
                .map_or(state.version, |at| state.told.swap_remove(at).seen);
            state.told.push(Told {
                asked,
                seen,
                ..told
            });
        }
        // A read that hangs is let go of: the next ask reads anew.
        let deadline = self.deadline.saturating_mul(1 << state.let_go.min(8));
        let hangs = state
            .began
            .is_some_and(|began| began.elapsed() > deadline.min(Duration::from_secs(3600)));
        if state.reading && hangs {
            state.let_go += 1;
            state.reading = false;
        }
        if !state.reading {
            state.reader += 1;
            let reader = state.reader;
            let started = std::thread::Builder::new()
                .name("skwir-system-bookmarks".into())
                .spawn(move || self.run(reader));
            if started.is_ok() {
                state.reading = true;
                state.began = None;
            } else {
                // Nothing reads: nobody waits for it, nor is told.
                state.covered = asked;
                state.told.clear();
            }
        }
        asked
    }

    /// Read the list until a read covers every ask, telling, as each read
    /// ends, those whose ask it covers that the list changed since; the
    /// thread numbered `reader`, which ends keeping nothing once let go of.
    fn run(&self, reader: u64) {
        loop {
            let asked = {
                let mut state = self.state.lock();
                state.began = Some(std::time::Instant::now());
                state.asked
            };
            // A read that panicked answers nothing, as a shell that did not.
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.read)()))
                .ok()
                .flatten();
            let (changed, again) = {
                let mut state = self.state.lock();
                if state.reader != reader {
                    return;
                }
                state.began = None;
                state.let_go = 0;
                if let Some(read) = read
                    && state.list.as_ref() != Some(&read)
                {
                    state.list = Some(read);
                    state.version += 1;
                }
                state.covered = asked;
                let version = state.version;
                let (due, waiting): (Vec<Told>, Vec<Told>) = std::mem::take(&mut state.told)
                    .into_iter()
                    .partition(|told| told.asked <= asked);
                state.told = waiting;
                let again = state.asked > asked;
                state.reading = again;
                let changed: Vec<Told> = due
                    .into_iter()
                    .filter(|told| told.seen != version)
                    .collect();
                (changed, again)
            };
            self.ended.notify_all();
            for told in changed {
                if !told.cancel.is_cancelled() {
                    (told.then)();
                }
            }
            if !again {
                return;
            }
        }
    }

    /// Wait for a read covering the ask numbered `asked` to end, `wait` at
    /// most: whether one did.
    fn wait(&self, asked: u64, wait: Duration) -> bool {
        let deadline = std::time::Instant::now() + wait;
        let mut state = self.state.lock();
        while state.covered < asked {
            if self.ended.wait_until(&mut state, deadline).timed_out() {
                return state.covered >= asked;
            }
        }
        true
    }
}

/// Quick Access's pins, but the places the sidebar lists already: Windows
/// pins Desktop, Downloads, Documents and Pictures as it ships.
#[cfg(windows)]
fn system_list() -> Option<Vec<Bookmark>> {
    let pinned = crate::quick_access::pinned()?
        .into_iter()
        .map(|pinned| Bookmark {
            title: pinned.title,
            path: pinned.path,
            kept: Kept::QuickAccess,
            in_file: false,
        })
        .collect();
    Some(not_places(pinned, &place_folders()))
}

/// Finder's favorites, but the places the sidebar lists already.
#[cfg(target_os = "macos")]
fn system_list() -> Option<Vec<Bookmark>> {
    let favorites = crate::finder_favorites::favorites()?
        .into_iter()
        .map(|(title, path)| Bookmark {
            title,
            path,
            kept: Kept::Finder,
            in_file: false,
        })
        .collect();
    Some(not_places(favorites, &place_folders()))
}

/// The folders the sidebar lists as places, the home folder and the
/// user's, which the system's own list may hold too: shown once, as
/// places. As kept ([`user_folders`]), none looked at.
#[cfg(any(windows, target_os = "macos"))]
fn place_folders() -> HashSet<PathBuf> {
    home()
        .into_iter()
        .chain(user_folders().iter().map(|d| d.path.clone()))
        .collect()
}

/// `list` less the folders `places` holds.
#[cfg(any(windows, target_os = "macos", test))]
fn not_places(list: Vec<Bookmark>, places: &HashSet<PathBuf>) -> Vec<Bookmark> {
    list.into_iter()
        .filter(|b| !places.contains(&b.path))
        .collect()
}

/// None: Linux's desktop keeps its bookmarks in GTK's file.
#[cfg(target_os = "linux")]
fn system_list() -> Option<Vec<Bookmark>> {
    None
}

/// The folder the system's own list is kept in, watched with the
/// bookmarks file's ([`bookmarks_folders`]): Quick Access's jump list,
/// beside the Recent folder; Finder's shared file lists.
#[cfg(windows)]
fn system_list_folder() -> Option<PathBuf> {
    Some(crate::recent::shortcuts::folder()?.join("AutomaticDestinations"))
}

#[cfg(target_os = "macos")]
fn system_list_folder() -> Option<PathBuf> {
    Some(home()?.join("Library/Application Support/com.apple.sharedfilelist"))
}

/// The names of the files the system keeps its list in: Quick Access's
/// jump list, Finder's favorites (`.sfl2` before macOS 13).
const SYSTEM_LIST_FILES: [&str; 3] = [
    "f01b4d95cf55d32a.automaticDestinations-ms",
    "com.apple.LSSharedFileList.FavoriteItems.sfl3",
    "com.apple.LSSharedFileList.FavoriteItems.sfl2",
];

/// Whether `path` is a file a list of bookmarks is kept in: the bookmarks
/// file, or the system's own list. What a change in the folders
/// [`bookmarks_folders`] names is told for.
pub fn is_bookmarks_file(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    bookmarks_file().is_some_and(|file| file.file_name() == Some(name))
        || SYSTEM_LIST_FILES.iter().any(|file| name == *file)
}

/// The bookmarks of `text`, folders and addresses, in its order.
pub fn parse_every_bookmark(text: &str) -> Vec<Bookmarked> {
    lines_of(text)
        .iter()
        .filter_map(|line| {
            folder_bookmark(line)
                .map(Bookmarked::Folder)
                .or_else(|| remote_bookmark(line).map(Bookmarked::Address))
        })
        .collect()
}

/// What a bookmark keeps: a folder, or a remote folder by its address
/// (`sftp://me@host/docs`, as the file writes it). Edits name either, so
/// the two kinds share one order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marked {
    Folder(PathBuf),
    Address(String),
}

impl Marked {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Folder(path) => Some(path),
            Self::Address(_) => None,
        }
    }

    pub fn address(&self) -> Option<&str> {
        match self {
            Self::Folder(_) => None,
            Self::Address(address) => Some(address),
        }
    }
}

/// A change to the bookmarks file, as data: what a command applies, and
/// what [`edit_text`] hands back to take it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookmarkEdit {
    /// Bookmark `path`, labelled `title` (the folder's own name when
    /// `None`), before the bookmark of `before` (last when `None` or when
    /// that one is gone).
    Add {
        path: PathBuf,
        title: Option<String>,
        before: Option<Marked>,
        /// Put in the bookmarks file too where the system's own list keeps
        /// it (Quick Access pins it, Finder shows it): a removal from the
        /// file undone, which puts back what it took.
        in_file: bool,
        /// Pinned to the system's list again (Quick Access): an unpin
        /// undone. With neither, a new bookmark, kept where the system
        /// keeps them; with `in_file` alone, the file's record put back,
        /// nothing pinned.
        pinned: bool,
    },
    Remove {
        path: PathBuf,
    },
    /// Label a bookmark `title`; `None` is the folder's own name (an
    /// address's last part).
    Rename {
        mark: Marked,
        title: Option<String>,
    },
    /// Put a bookmark before `before`'s, last when `None`: folders and
    /// addresses in one order.
    Move {
        mark: Marked,
        before: Option<Marked>,
    },
    /// Bookmark a remote folder by its address (`sftp://me@host/docs`, as
    /// `uri::address_uri` writes it), labelled `title`, before `before`'s
    /// bookmark (last when `None`): what other file managers write, and
    /// what opens it again once its mount is gone (ADR-077).
    AddAddress {
        address: String,
        title: Option<String>,
        before: Option<Marked>,
    },
    /// Remove the bookmark of `address`.
    RemoveAddress {
        address: String,
    },
}

impl BookmarkEdit {
    /// The folder the edit is about; `None` for an address's.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Add { path, .. } | Self::Remove { path } => Some(path),
            Self::Rename { mark, .. } | Self::Move { mark, .. } => mark.path(),
            Self::AddAddress { .. } | Self::RemoveAddress { .. } => None,
        }
    }

    /// The address the edit is about; `None` for a folder's.
    pub fn address(&self) -> Option<&str> {
        match self {
            Self::AddAddress { address, .. } | Self::RemoveAddress { address } => Some(address),
            Self::Rename { mark, .. } | Self::Move { mark, .. } => mark.address(),
            Self::Add { .. } | Self::Remove { .. } => None,
        }
    }
}

/// The address a line bookmarks, when it is no folder's.
fn address_of(line: &Line) -> Option<&str> {
    if line.mark.is_some() {
        return None;
    }
    let address = line.raw.trim().split(' ').next()?;
    address.contains("://").then_some(address)
}

/// An address line's address and its label, when it has one.
fn address_and_label(line: &Line) -> (&str, Option<&str>) {
    let trimmed = line.raw.trim();
    match trimmed.split_once(' ') {
        Some((address, label)) => (address, Some(label.trim()).filter(|l| !l.is_empty())),
        None => (trimmed, None),
    }
}

/// What a line bookmarks, when it bookmarks something.
fn marked(line: &Line) -> Option<Marked> {
    match &line.mark {
        Some((path, ..)) => Some(Marked::Folder(path.clone())),
        None => address_of(line).map(|address| Marked::Address(address.to_owned())),
    }
}

fn is(line: &Line, mark: &Marked) -> bool {
    match mark {
        Marked::Folder(path) => line.mark.as_ref().is_some_and(|(p, ..)| p == path),
        Marked::Address(address) => address_of(line) == Some(address.as_str()),
    }
}

/// A line of the bookmarks file. Lines that are not folders (`sftp://`
/// bookmarks, blank lines) are kept as they were written.
struct Line {
    raw: String,
    /// The folder, its URI as written, and its label.
    mark: Option<(PathBuf, String, Option<String>)>,
}

fn lines_of(text: &str) -> Vec<Line> {
    text.lines()
        .map(|raw| {
            let trimmed = raw.trim();
            let (uri, label) = match trimmed.split_once(' ') {
                Some((uri, label)) => (uri, Some(label.trim()).filter(|l| !l.is_empty())),
                None => (trimmed, None),
            };
            let mark = crate::uri::path_of(uri)
                .map(|path| (path, uri.to_owned(), label.map(str::to_owned)));
            Line {
                raw: raw.to_owned(),
                mark,
            }
        })
        .collect()
}

fn text_of(lines: &[Line]) -> String {
    lines.iter().fold(String::new(), |mut out, line| {
        out.push_str(&line.raw);
        out.push('\n');
        out
    })
}

fn mark_line(uri: &str, label: Option<&str>) -> String {
    label.map_or_else(|| uri.to_owned(), |label| format!("{uri} {label}"))
}

/// A label as the file stores it: one line, and none at all when it is
/// empty or the folder's own name, so the bookmark follows a rename.
fn label_for(path: &Path, title: Option<&str>) -> Option<String> {
    let title = title?
        .split(['\n', '\r'])
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned();
    let own = path.file_name().map(|n| n.to_string_lossy());
    (!title.is_empty() && own.as_deref() != Some(title.as_str())).then_some(title)
}

/// An address's label as the file stores it: one line, none when empty.
/// Kept as given otherwise: an address has no name of its own to follow.
fn address_label(title: Option<&str>) -> Option<String> {
    title
        .map(|t| {
            t.split(['\n', '\r'])
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .to_owned()
        })
        .filter(|t| !t.is_empty())
}

fn position(lines: &[Line], mark: &Marked) -> Option<usize> {
    lines.iter().position(|l| is(l, mark))
}

/// The bookmark after line `index`, folder or address, other than `mark`
/// itself.
fn next_after(lines: &[Line], index: usize, mark: &Marked) -> Option<Marked> {
    lines[index + 1..]
        .iter()
        .filter(|l| !is(l, mark))
        .find_map(marked)
}

/// Where a line goes to stand before `before`'s bookmark: at its line, or
/// at the end.
fn insertion(lines: &[Line], before: Option<&Marked>) -> usize {
    before
        .and_then(|before| position(lines, before))
        .unwrap_or(lines.len())
}

/// Apply `edit` to the text of a bookmarks file. `None` when it changes
/// nothing (the folder is already there, or is not, or already has that
/// label or place), else the new text and the edit that reverts it. Other
/// lines, and the URIs other applications wrote, are kept as they were.
pub fn edit_text(text: &str, edit: &BookmarkEdit) -> Option<(String, BookmarkEdit)> {
    let mut lines = lines_of(text);
    let inverse = match edit {
        BookmarkEdit::Add {
            path,
            title,
            before,
            ..
        } => {
            if position(&lines, &Marked::Folder(path.clone())).is_some() {
                return None;
            }
            let uri = crate::uri::file_uri(path);
            let label = label_for(path, title.as_deref());
            let at = insertion(&lines, before.as_ref());
            lines.insert(
                at,
                Line {
                    raw: mark_line(&uri, label.as_deref()),
                    mark: Some((path.clone(), uri, label)),
                },
            );
            BookmarkEdit::Remove { path: path.clone() }
        }
        BookmarkEdit::Remove { path } => {
            let mark = Marked::Folder(path.clone());
            let first = position(&lines, &mark)?;
            let before = next_after(&lines, first, &mark);
            let title = lines[first].mark.as_ref().and_then(|(.., l)| l.clone());
            lines.retain(|l| !is(l, &mark));
            BookmarkEdit::Add {
                path: path.clone(),
                title,
                before,
                in_file: true,
                pinned: false,
            }
        }
        BookmarkEdit::Rename { mark, title } => {
            let at = position(&lines, mark)?;
            let line = &mut lines[at];
            let old = match mark {
                Marked::Folder(path) => {
                    let label = label_for(path, title.as_deref());
                    let (_, uri, old) = line.mark.as_mut()?;
                    if *old == label {
                        return None;
                    }
                    line.raw = mark_line(uri, label.as_deref());
                    std::mem::replace(old, label)
                }
                Marked::Address(_) => {
                    let label = address_label(title.as_deref());
                    let (address, old) = address_and_label(line);
                    if old == label.as_deref() {
                        return None;
                    }
                    let (address, old) = (address.to_owned(), old.map(str::to_owned));
                    line.raw = mark_line(&address, label.as_deref());
                    old
                }
            };
            BookmarkEdit::Rename {
                mark: mark.clone(),
                title: old,
            }
        }
        BookmarkEdit::AddAddress {
            address,
            title,
            before,
        } => {
            if position(&lines, &Marked::Address(address.clone())).is_some() {
                return None;
            }
            let label = address_label(title.as_deref());
            let at = insertion(&lines, before.as_ref());
            lines.insert(
                at,
                Line {
                    raw: mark_line(address, label.as_deref()),
                    mark: None,
                },
            );
            BookmarkEdit::RemoveAddress {
                address: address.clone(),
            }
        }
        BookmarkEdit::RemoveAddress { address } => {
            let mark = Marked::Address(address.clone());
            let at = position(&lines, &mark)?;
            let before = next_after(&lines, at, &mark);
            let title = address_and_label(&lines[at]).1.map(str::to_owned);
            lines.retain(|l| !is(l, &mark));
            BookmarkEdit::AddAddress {
                address: address.clone(),
                title,
                before,
            }
        }
        BookmarkEdit::Move { mark, before } => {
            let from = position(&lines, mark)?;
            let was = next_after(&lines, from, mark);
            if before.as_ref() == Some(mark) || was == *before {
                return None;
            }
            let line = lines.remove(from);
            let at = insertion(&lines, before.as_ref());
            lines.insert(at, line);
            BookmarkEdit::Move {
                mark: mark.clone(),
                before: was,
            }
        }
    };
    Some((text_of(&lines), inverse))
}

/// The GTK bookmarks file every file manager and file dialog on the desktop
/// shares, as it is named (it may be a link). On a Mac, GTK's own, which
/// the GTK programs there share (`GLib`'s configuration folder is XDG's on a
/// Mac); on Windows, Skwir's alone, kept with its settings
/// (`folders::bookmarks`). Neither is the list Finder's favorites or
/// Explorer's Quick Access are: a gap (`docs/PORTING.md`, "Bookmarks shared
/// with the desktop"). A test's own where it named one
/// ([`keep_bookmarks_in`]).
pub fn bookmarks_file() -> Option<PathBuf> {
    if let Some(own) = OWN_BOOKMARKS.get() {
        return Some(own.clone());
    }
    #[cfg(target_os = "linux")]
    let file = crate::xdg::config_home().map(|config| config.join("gtk-3.0").join("bookmarks"));
    #[cfg(target_os = "macos")]
    let file =
        crate::xdg::tools::config_home().map(|config| config.join("gtk-3.0").join("bookmarks"));
    #[cfg(windows)]
    let file = skwir_core::folders::bookmarks();
    file
}

/// Keep the bookmarks in `file`, in place of the system's: a test's own,
/// named before anything reads them, the test in a process of its own
/// (nextest's). No variable moves Skwir's settings folder, where Windows'
/// are kept, as `XDG_CONFIG_HOME` moves GTK's elsewhere.
pub fn keep_bookmarks_in(file: PathBuf) {
    let _ = OWN_BOOKMARKS.set(file);
}

/// The bookmarks file a test named ([`keep_bookmarks_in`]).
static OWN_BOOKMARKS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Whether the system's own list is asked ([`ask_the_systems_list`]).
static SYSTEM_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether the system's own list of bookmarks is asked at all, by
/// [`every_bookmark`] and the edits: not by a headless test's app, which
/// must find the same bookmarks whatever this machine's desktop pins and
/// never pin there (the places plugin says so as it registers, from
/// `App::index_services`, which `AppConfig::ephemeral` turns off), nor
/// where a test keeps its own bookmarks ([`keep_bookmarks_in`]), nor
/// where the system keeps none (Linux).
pub fn ask_the_systems_list(asked: bool) {
    SYSTEM_ASKED.store(asked, std::sync::atomic::Ordering::Relaxed);
}

/// [`ask_the_systems_list`]'s answer, and whether there is a list to ask.
fn system_list_asked() -> bool {
    SYSTEM_KEEPS_A_LIST
        && OWN_BOOKMARKS.get().is_none()
        && SYSTEM_ASKED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The folders to watch to see the bookmarks change: the file's own, and
/// the one it points into when it is a link (a dotfile manager's), since
/// writers replace the file rather than write into it.
pub fn bookmarks_folders() -> Vec<PathBuf> {
    let Some(file) = bookmarks_file() else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = file.parent().map(Path::to_path_buf).into_iter().collect();
    if let Some(target) = skwir_core::os_path::canonical(&file)
        .ok()
        .and_then(|target| target.parent().map(Path::to_path_buf))
        && !folders.contains(&target)
    {
        folders.push(target);
    }
    #[cfg(any(windows, target_os = "macos"))]
    if OWN_BOOKMARKS.get().is_none()
        && let Some(system) = system_list_folder()
        && !folders.contains(&system)
    {
        folders.push(system);
    }
    folders
}

/// Apply `edit` to the GTK bookmarks. Returns the edit that reverts it, or
/// `None` when nothing changed. Writes a file: call from a worker. A link
/// is followed and a read-only file refused ([`crate::file::rewrite_words`]).
pub fn edit_bookmarks(edit: &BookmarkEdit) -> anyhow::Result<Option<BookmarkEdit>> {
    match system_edit(edit)? {
        SystemEdit::Done(undo) => Ok(undo),
        SystemEdit::File => file_edit(edit),
    }
}

/// An edit of the bookmarks file alone.
fn file_edit(edit: &BookmarkEdit) -> anyhow::Result<Option<BookmarkEdit>> {
    let link = bookmarks_file().ok_or_else(|| {
        anyhow::Error::from(words!(
            places_no_config_dir = "no configuration directory",
            note = "Why a bookmark cannot be kept: the user has no configuration folder to write it in."
        ))
    })?;
    let read_only = words!(
        places_bookmarks_read_only =
            "the bookmarks file is read-only; change it where it is managed",
        note = "Why a bookmark was not kept: the desktop's bookmarks file is a link to a file that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it."
    );
    crate::file::rewrite_words(&link, read_only, |text| edit_text(text, edit))
}

/// What the system's own list made of an edit of the bookmarks.
enum SystemEdit {
    /// Done there (or nothing to do), with the edit that reverts it, if
    /// anything changed.
    Done(Option<BookmarkEdit>),
    /// The bookmarks file's alone: a bookmark it keeps, an address, no
    /// system list answering.
    File,
}

/// An edit of a bookmark the system's own list keeps, done there or
/// refused; the file's where the bookmarks file answers it alone. A folder
/// bookmarked in both is shown as the system's, and its edit is the file's
/// too.
fn system_edit(edit: &BookmarkEdit) -> anyhow::Result<SystemEdit> {
    if !system_list_asked() {
        return Ok(SystemEdit::File);
    }
    // A folder added or removed may be the system's to pin or unpin: not
    // read yet, as Skwir starts, the list is read now, a while at most.
    // Another edit takes the list as read, if it was (an address's never
    // asks it).
    if matches!(edit, BookmarkEdit::Add { .. } | BookmarkEdit::Remove { .. }) && !system_answers() {
        read_system_list_now();
    }
    if !system_answers() {
        return Ok(SystemEdit::File);
    }
    let file_holds = |path: &Path| {
        bookmarks_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .is_some_and(|text| parse_bookmarks(&text).iter().any(|b| b.path == path))
    };
    // Quick Access's pin or unpin, the list read again after (Windows);
    // Finder's favorites are never changed.
    #[cfg(windows)]
    let pin = |path: &Path, pin: bool| {
        let done = if pin {
            crate::quick_access::pin(path)
        } else {
            crate::quick_access::unpin(path)
        };
        read_system_list_now();
        done
    };
    #[cfg(windows)]
    let pin: Option<&dyn Fn(&Path, bool) -> std::io::Result<()>> = Some(&pin);
    #[cfg(not(windows))]
    let pin = None;
    #[cfg(windows)]
    let places = place_folders;
    #[cfg(not(windows))]
    let places = HashSet::<PathBuf>::new;
    kept_edit(
        edit,
        &system_bookmarks(),
        &Keepers {
            pin,
            places: &places,
            file_holds: &file_holds,
            file_edit: &file_edit,
        },
    )
}

/// What [`kept_edit`] changes, or asks, beside the system's list as read.
struct Keepers<'a> {
    /// Pins a folder to the system's list (`true`) or unpins it, where
    /// Skwir changes that list (Windows' Quick Access, read again after):
    /// `None` where it does not (a Mac's Finder). An error of kind
    /// `TimedOut` is a list that has not answered yet.
    pin: Option<&'a dyn Fn(&Path, bool) -> std::io::Result<()>>,
    /// The folders the sidebar lists as places, which the system's list
    /// leaves out and Skwir's file keeps ([`place_folders`]).
    places: &'a dyn Fn() -> HashSet<PathBuf>,
    /// Whether the bookmarks file holds a folder.
    file_holds: &'a dyn Fn(&Path) -> bool,
    /// An edit of the bookmarks file alone ([`file_edit`]).
    file_edit: &'a dyn Fn(&BookmarkEdit) -> anyhow::Result<Option<BookmarkEdit>>,
}

/// [`system_edit`], of a system's list `system` read, with what changes
/// the list and the file beside it.
fn kept_edit(
    edit: &BookmarkEdit,
    system: &[Bookmark],
    keepers: &Keepers,
) -> anyhow::Result<SystemEdit> {
    let kept = |path: &Path| system.iter().find(|b| b.path == path);
    match edit {
        BookmarkEdit::Add {
            path,
            in_file,
            pinned,
            ..
        } => {
            let kept_there = kept(path).is_some();
            // Pinned to Quick Access, which names it, but a place's
            // (Desktop, which Quick Access pins as it ships, and the
            // sidebar lists apart), which is the file's. A removal undone
            // puts back what it took: the file's record, the pin, or both.
            if let Some(pin) = keepers.pin
                && !(keepers.places)().contains(path)
            {
                let pins = !kept_there && (*pinned || !in_file);
                if pins {
                    pin(path, true).map_err(|error| pin_refused(path, &error, true))?;
                }
                let filed = *in_file && (keepers.file_edit)(edit)?.is_some();
                return Ok(SystemEdit::Done(
                    (pins || filed).then(|| BookmarkEdit::Remove { path: path.clone() }),
                ));
            }
            // A Mac's is Skwir's, beside Finder's favorites: one Finder
            // keeps is bookmarked already, but where its removal from the
            // file is undone.
            if kept_there && !in_file {
                return Ok(SystemEdit::Done(None));
            }
            Ok(SystemEdit::File)
        }
        BookmarkEdit::Remove { path } => match (kept(path), keepers.pin) {
            (Some(b), Some(pin)) if b.kept == Kept::QuickAccess => {
                pin(path, false).map_err(|error| pin_refused(path, &error, false))?;
                // Taken out of the file too, where it was: undone, both are
                // put back, the file's named and placed as it was.
                let filed = if (keepers.file_holds)(path) {
                    (keepers.file_edit)(edit)?
                } else {
                    None
                };
                let back = match filed {
                    Some(BookmarkEdit::Add {
                        path,
                        title,
                        before,
                        ..
                    }) => BookmarkEdit::Add {
                        path,
                        title,
                        before,
                        in_file: true,
                        pinned: true,
                    },
                    _ => BookmarkEdit::Add {
                        path: path.clone(),
                        title: None,
                        before: None,
                        in_file: false,
                        pinned: true,
                    },
                };
                Ok(SystemEdit::Done(Some(back)))
            }
            (Some(b), _) if !(keepers.file_holds)(path) => Err(refused(b)),
            _ => Ok(SystemEdit::File),
        },
        BookmarkEdit::Rename {
            mark: Marked::Folder(path),
            ..
        }
        | BookmarkEdit::Move {
            mark: Marked::Folder(path),
            ..
        } => match kept(path) {
            Some(b) if !(keepers.file_holds)(path) => Err(refused(b)),
            _ => Ok(SystemEdit::File),
        },
        _ => Ok(SystemEdit::File),
    }
}

/// Why Quick Access did not pin (`pin`) or unpin the folder at `path`: it
/// refused, or has not answered yet, when the list read once it does
/// shows what it did.
fn pin_refused(path: &Path, error: &std::io::Error, pin: bool) -> anyhow::Error {
    let name = skwir_core::words::Name::of(path);
    let unanswered = error.kind() == std::io::ErrorKind::TimedOut;
    anyhow::Error::from(match (pin, unanswered) {
        (true, false) => words!(
            places_not_pinned = "Quick Access did not pin { $name }",
            name = name,
            note = "Why a folder was not bookmarked on Windows, where the bookmarks are Explorer's Quick Access."
        ),
        (false, false) => words!(
            places_not_unpinned = "Quick Access did not unpin { $name }",
            name = name,
            note = "Why a bookmark was not removed on Windows, where the bookmarks are Explorer's Quick Access."
        ),
        (true, true) => words!(
            places_pin_unanswered =
                "Quick Access has not answered yet: { $name } is bookmarked once it pins it",
            name = name,
            note = "Said on Windows, where the bookmarks are Explorer's Quick Access, when it took too long to pin a folder: the sidebar shows the bookmark by itself once Quick Access has pinned it."
        ),
        (false, true) => words!(
            places_unpin_unanswered = "Quick Access has not answered yet: { $name } leaves the bookmarks once it unpins it",
            name = name,
            note = "Said on Windows, where the bookmarks are Explorer's Quick Access, when it took too long to unpin a folder: the bookmark leaves the sidebar by itself once Quick Access has unpinned it."
        ),
    })
}

/// Why a bookmark the system's list keeps is not changed here.
fn refused(b: &Bookmark) -> anyhow::Error {
    let name = Name(b.title.clone());
    anyhow::Error::from(match b.kept {
        Kept::Finder => words!(
            places_kept_by_finder = "Finder keeps { $name } in its sidebar: change it in Finder",
            name = name,
            note = "Why a Mac's bookmark cannot be changed in Skwir: it is one of Finder's sidebar favorites, which Skwir shows and never changes."
        ),
        Kept::QuickAccess | Kept::Here => words!(
            places_kept_by_quick_access =
                "Explorer names and orders the folders of Quick Access: change { $name } there",
            name = name,
            note = "Why a bookmark cannot be renamed or moved on Windows: the bookmarks are Explorer's Quick Access, which names and orders its folders itself."
        ),
    })
}

/// Mounted volumes the user cares about, read from memory: the mount
/// table, sysfs on Linux, and what [`ask_drives`] last found of each
/// drive on a Mac and on Windows.
pub fn mounts() -> Vec<Mount> {
    imp::mounts()
}

/// Ask again what [`mounts`] says of each drive that asking can hold the
/// asker for: on a Mac whether it is plugged in by hand
/// (`Mount::removable`, of `diskarbitrationd`); on Windows that, of the
/// mount manager and the drive's storage driver
/// (`fs::volume::is_removable`), and what the drive says of itself, its
/// label and filesystem, or whether BitLocker keeps it locked (asked of
/// the volume, which a sleeping or failing disk holds). None is asked
/// with a time limit: on a worker, never where the places are scanned. On
/// Linux, where [`mounts`] reads the mount table and sysfs from memory,
/// nothing. Returns the answers' version ([`drives_version`]), which
/// moves when an answer did.
pub fn ask_drives() -> u64 {
    #[cfg(any(target_os = "macos", windows))]
    {
        let asked: std::collections::HashMap<(String, PathBuf), imp::Asked> = imp::listed()
            .into_iter()
            .map(|(source, path)| {
                let asked = imp::ask(&source, &path);
                ((source, path), asked)
            })
            .collect();
        let mut kept = ASKED.lock();
        if kept.answers != asked {
            kept.answers = asked;
            kept.version += 1;
        }
        kept.version
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        0
    }
}

/// The drives mounted that [`ask_drives`] never asked, which [`mounts`]
/// says by what is known without asking (a Windows drive by its letter
/// alone, the plain drive): each asked on a job of its own
/// ([`NewDrive::ask`]), and waited for a moment, the drives are shown as
/// they are from the first. From memory, as [`mounts`]; none on Linux,
/// where nothing is asked.
pub fn new_drives() -> Vec<NewDrive> {
    #[cfg(any(target_os = "macos", windows))]
    {
        let listed = imp::listed();
        let kept = ASKED.lock();
        listed
            .into_iter()
            .filter(|key| !kept.answers.contains_key(key))
            .map(|key| NewDrive { key })
            .collect()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Vec::new()
    }
}

/// A drive mounted that [`ask_drives`] never asked ([`new_drives`]).
#[derive(Debug)]
pub struct NewDrive {
    /// What it is mounted from and where (`Mount::source`, `Mount::path`).
    #[cfg(any(target_os = "macos", windows))]
    key: (String, PathBuf),
}

impl NewDrive {
    /// Ask it as [`ask_drives`] asks every drive, and keep the answer,
    /// moving [`drives_version`] where it is new. Can hold the caller, with
    /// no time limit: on a job of its own.
    pub fn ask(self) {
        #[cfg(any(target_os = "macos", windows))]
        {
            let asked = imp::ask(&self.key.0, &self.key.1);
            let mut kept = ASKED.lock();
            if kept.answers.get(&self.key) != Some(&asked) {
                kept.answers.insert(self.key, asked);
                kept.version += 1;
            }
        }
    }
}

/// The version of what [`mounts`] says of the drives as they were asked
/// ([`ask_drives`], [`NewDrive::ask`]), which moves when an answer
/// changed: what read the mounts before asking tells by it whether to
/// read them again.
pub fn drives_version() -> u64 {
    #[cfg(any(target_os = "macos", windows))]
    {
        ASKED.lock().version
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        0
    }
}

/// What [`ask_drives`] last found, by what each volume is mounted from
/// and where (`Mount::source`, `Mount::path`): a disk's name, which
/// another disk may take once it is gone, is told apart by where it is
/// mounted.
#[cfg(any(target_os = "macos", windows))]
#[derive(Default)]
struct Asked {
    answers: std::collections::HashMap<(String, PathBuf), imp::Asked>,
    version: u64,
}

#[cfg(any(target_os = "macos", windows))]
static ASKED: std::sync::LazyLock<parking_lot::Mutex<Asked>> =
    std::sync::LazyLock::new(parking_lot::Mutex::default);

/// What [`ask_drives`] last found of the volume mounted from `source` at
/// `path`: `None` until it has asked.
#[cfg(any(target_os = "macos", windows))]
fn kept(source: &str, path: &Path) -> Option<imp::Asked> {
    ASKED
        .lock()
        .answers
        .get(&(source.to_owned(), path.to_path_buf()))
        .cloned()
}

/// Filesystems that hold user data (others are pseudo or system).
fn is_user_fs(fstype: &str) -> bool {
    matches!(
        fstype,
        "btrfs"
            | "ext2"
            | "ext3"
            | "ext4"
            | "xfs"
            | "vfat"
            | "exfat"
            | "ntfs"
            | "ntfs3"
            | "f2fs"
            | "zfs"
            | "hfsplus"
            | "apfs"
            | "udf"
            | "iso9660"
    ) || fstype.starts_with("fuse")
}

fn is_interesting_mountpoint(p: &Path) -> bool {
    p == Path::new("/")
        || p == Path::new("/home")
        || p == Path::new("/boot")
        || p.starts_with("/run/media")
        || p.starts_with("/media")
        || p.starts_with("/mnt")
}

/// The volumes worth showing among `/proc/self/mountinfo`'s mounts
/// (`fs::volume::mountinfo`, the one reading of it).
pub fn parse_mountinfo(text: &(impl AsRef<[u8]> + ?Sized)) -> Vec<Mount> {
    let mut out: Vec<Mount> = Vec::new();
    for mounted in skwir_core::fs::volume::mountinfo(text) {
        let mountpoint = mounted.point;
        if !is_user_fs(&mounted.fstype) || !is_interesting_mountpoint(&mountpoint) {
            continue;
        }
        if out.iter().any(|m| m.path == mountpoint) {
            continue;
        }
        let label = if mountpoint == Path::new("/") {
            words!(
                places_root = "Root",
                noun,
                note = "The name of the volume the system runs from (/), in the sidebar's Devices."
            )
        } else {
            Words::as_written(
                mountpoint
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            )
        };
        let udisks = skwir_core::fs::volume::user_mounted(&mountpoint);
        out.push(Mount {
            label,
            path: mountpoint,
            fstype: mounted.fstype,
            udisks,
            removable: false,
            source: mounted.source.to_string_lossy().into_owned(),
            root: mounted.root,
            locked: false,
        });
    }
    out
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{Mount, parse_mountinfo};

    /// Reads procfs, `/dev` and sysfs, never a volume itself.
    pub fn mounts() -> Vec<Mount> {
        let mut mounts = std::fs::read("/proc/self/mountinfo")
            .map(|t| parse_mountinfo(&t))
            .unwrap_or_default();
        for mount in &mut mounts {
            mount.removable =
                skwir_core::fs::volume::device_removable(std::path::Path::new(&mount.source));
        }
        mounts
    }
}

/// Windows: the local drives, each its label (or what Windows calls an
/// unnamed one) with its letter, removable when it is plugged in, locked
/// when BitLocker keeps it so (asked only of a drive that says nothing of
/// itself: an empty card reader's says nothing either), as a worker last
/// asked them ([`super::ask_drives`]): its letter alone until then.
#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};

    use skwir_core::words::Words;

    use super::Mount;

    /// What a worker asks of a drive ([`super::ask_drives`]).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Asked {
        /// Plugged in by hand (`fs::volume::is_removable`).
        removable: bool,
        /// Its label and filesystem (`windows::volume_information`),
        /// `None` where it says nothing of itself.
        information: Option<(String, String)>,
        /// BitLocker keeps it locked (`windows::drive_locked`), asked only
        /// where it says nothing of itself.
        locked: bool,
    }

    /// A drive's letter (`E:`), what names its volume's source.
    fn letter(root: &Path) -> String {
        root.to_string_lossy().trim_end_matches('\\').to_owned()
    }

    /// The drives, by their letter and root, as [`mounts`] lists them:
    /// from memory.
    pub fn listed() -> Vec<(String, PathBuf)> {
        crate::windows::local_drives()
            .into_iter()
            .map(|root| (letter(&root), root))
            .collect()
    }

    /// What the drive at `root` is: asks the mount manager, the drive's
    /// storage driver and the drive itself. On a worker.
    pub fn ask(_letter: &str, root: &Path) -> Asked {
        let information = crate::windows::volume_information(root);
        Asked {
            removable: skwir_core::fs::volume::is_removable(root),
            locked: information.is_none() && crate::windows::drive_locked(root),
            information,
        }
    }

    /// A drive called `label` (empty for none) with its `letter`, as
    /// Windows names it.
    fn named(label: String, letter: &str) -> Words {
        if label.is_empty() {
            skwir_core::words!(
                places_local_disk = "Local Disk ({ $letter })",
                letter = letter.to_owned(),
                note = "A Windows drive that has no name of its own, as Windows names it. letter: its drive letter (C:)."
            )
        } else {
            skwir_core::words!(
                places_drive = "{ $label } ({ $letter })",
                label = label,
                letter = letter.to_owned(),
                note = "A Windows drive, as Windows names it. label: the drive's own name; letter: its drive letter (C:)."
            )
        }
    }

    /// Asks no drive: reads what [`asked`] last found.
    pub fn mounts() -> Vec<Mount> {
        crate::windows::local_drives()
            .into_iter()
            .map(|root| {
                let letter = letter(&root);
                let (label, fstype, removable, locked) = match super::kept(&letter, &root) {
                    Some(Asked {
                        removable,
                        information,
                        locked,
                    }) => {
                        let (label, fstype) = information.unwrap_or_default();
                        (named(label, &letter), fstype, removable, locked)
                    }
                    // Not asked yet: its letter alone, the plain drive.
                    None => (
                        Words::as_written(letter.clone()),
                        String::new(),
                        false,
                        false,
                    ),
                };
                Mount {
                    label,
                    removable,
                    fstype,
                    udisks: false,
                    source: letter,
                    root: PathBuf::from("\\"),
                    path: root,
                    locked,
                }
            })
            .collect()
    }
}

/// macOS: what `getmntinfo` says is mounted, the root and the volumes
/// under `/Volumes` the Finder shows (not those it hides). Compiled,
/// never run (ADR-035).
#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CStr;
    use std::path::{Path, PathBuf};

    use super::Mount;

    /// What a worker asks of a volume ([`super::ask_drives`]).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Asked {
        /// Its disk is plugged in by hand (`fs::volume::device_removable`).
        removable: bool,
    }

    /// The volumes shown, by their disk and where they are mounted, as
    /// [`mounts`] lists them: from memory.
    pub fn listed() -> Vec<(String, PathBuf)> {
        mounts().into_iter().map(|m| (m.source, m.path)).collect()
    }

    /// What the volume mounted from `source` is: asks `diskarbitrationd`
    /// of its disk, never the volume. On a worker.
    pub fn ask(source: &str, _path: &Path) -> Asked {
        Asked {
            removable: skwir_core::fs::volume::device_removable(Path::new(source)),
        }
    }

    pub fn mounts() -> Vec<Mount> {
        let mut list: *mut libc::statfs = std::ptr::null_mut();
        // SAFETY: an out pointer the system fills with its own array of
        // `count` entries, which it keeps (it is not to be freed).
        #[allow(unsafe_code)]
        let count = unsafe { libc::getmntinfo(&raw mut list, libc::MNT_NOWAIT) };
        let Ok(count) = usize::try_from(count) else {
            return Vec::new();
        };
        if list.is_null() {
            return Vec::new();
        }
        // SAFETY: `count` entries at `list`, alive until the next call on
        // this thread; read now.
        #[allow(unsafe_code)]
        let entries = unsafe { std::slice::from_raw_parts(list, count) };
        let text = |field: &[libc::c_char]| {
            // SAFETY: the system's fixed fields are NUL-terminated.
            #[allow(unsafe_code)]
            let text = unsafe { CStr::from_ptr(field.as_ptr()) };
            text.to_string_lossy().into_owned()
        };
        entries
            .iter()
            .filter(|e| e.f_flags & (libc::MNT_DONTBROWSE as u32) == 0)
            .filter_map(|e| {
                let path = PathBuf::from(text(&e.f_mntonname));
                if path != Path::new("/") && !path.starts_with("/Volumes") {
                    return None;
                }
                // The Finder's name of the system's volume, as it writes it.
                let label = skwir_core::words::Words::as_written(if path == Path::new("/") {
                    "Macintosh HD".to_owned()
                } else {
                    path.file_name()?.to_string_lossy().into_owned()
                });
                let source = text(&e.f_mntfromname);
                Some(Mount {
                    label,
                    fstype: text(&e.f_fstypename),
                    udisks: false,
                    // As a worker last asked (`asked`).
                    removable: super::kept(&source, &path).is_some_and(|a| a.removable),
                    source,
                    root: PathBuf::from("/"),
                    path,
                    locked: false,
                })
            })
            .collect()
    }
}

/// A Mac's disk images through `hdiutil` (ADR-172, 13): whether one is
/// encrypted (`isencrypted -plist`), attached and mounted with its
/// passphrase on standard input, ended by a NUL (`attach -stdinpass
/// -plist`). Compiled, never run; the parser runs in the tests
/// everywhere.
#[cfg(any(target_os = "macos", test))]
mod hdiutil {
    /// Whether `hdiutil isencrypted -plist` said the image is encrypted,
    /// and the UUID it says it has.
    pub fn encrypted(plist: &[u8]) -> (bool, Option<String>) {
        let said = plist::Value::from_reader(std::io::Cursor::new(plist)).ok();
        let said = said.as_ref().and_then(plist::Value::as_dictionary);
        let encrypted =
            (said.and_then(|said| said.get("encrypted")?.as_boolean())).unwrap_or(false);
        let uuid = said
            .and_then(|said| said.get("uuid")?.as_string())
            .filter(|uuid| !uuid.is_empty())
            .map(str::to_owned);
        (encrypted, uuid)
    }

    /// Whether what `hdiutil attach` said is a passphrase refused.
    pub fn refused(said: &str) -> bool {
        said.contains("Authentication error")
    }

    /// Where `hdiutil attach -plist` says the image's volume is mounted:
    /// the first of its entities that has a mount point.
    pub fn mounted(plist: &[u8]) -> Option<std::path::PathBuf> {
        let info = plist::Value::from_reader(std::io::Cursor::new(plist)).ok()?;
        info.as_dictionary()?
            .get("system-entities")?
            .as_array()?
            .iter()
            .filter_map(|entity| entity.as_dictionary()?.get("mount-point")?.as_string())
            .find(|at| !at.is_empty())
            .map(std::path::PathBuf::from)
    }

    /// [`encrypted`], asked of the image at `path`.
    #[cfg(target_os = "macos")]
    pub fn ask_encrypted(path: &std::path::Path) -> anyhow::Result<(bool, Option<String>)> {
        let mut asked = crate::process::command("hdiutil");
        asked.args(["isencrypted", "-plist"]).arg(path);
        let cancel = skwir_core::CancelToken::new();
        let wait = std::time::Duration::from_secs(30);
        let said = crate::process::run_to_exit(&mut asked, None, &cancel, wait)?;
        Ok(encrypted(&said.stdout))
    }

    /// Attach the image at `path`, with its `passphrase` where it is
    /// encrypted, and answer where it is mounted.
    #[cfg(target_os = "macos")]
    pub fn attach(
        path: &std::path::Path,
        read_only: bool,
        passphrase: Option<&str>,
    ) -> anyhow::Result<std::path::PathBuf> {
        let cancel = skwir_core::CancelToken::new();
        let wait = std::time::Duration::from_secs(120);
        let mut command = crate::process::command("hdiutil");
        command.args(["attach", "-plist", "-nobrowse"]);
        if read_only {
            command.arg("-readonly");
        }
        let done = if let Some(secret) = passphrase {
            command.arg("-stdinpass").arg(path);
            let mut secret = secret.as_bytes().to_vec();
            secret.push(0);
            crate::process::run_with_secret(&mut command, &secret, None, &cancel, wait)?
        } else {
            command.arg(path);
            crate::process::run_to_exit(&mut command, None, &cancel, wait)?
        };
        if passphrase.is_some() && !done.status.success() && refused(&done.stderr) {
            return Err(super::Refused.into());
        }
        anyhow::ensure!(done.status.success(), "{}", done.stderr);
        mounted(&done.stdout).ok_or_else(|| anyhow::anyhow!("hdiutil attached nothing it mounted"))
    }
}

/// macOS's encrypted APFS volumes through `diskutil` (ADR-088): those
/// locked listed, unlocked with the passphrase on its standard input
/// (`-stdinpassphrase`), mounted where macOS mounts them (`/Volumes`).
/// Compiled, never run; the parser runs in the tests everywhere.
#[cfg(any(target_os = "macos", test))]
mod apfs {
    use super::Volume;

    /// The volumes `diskutil apfs list -plist` says are locked: each by its
    /// device (`disk4s1`), name and UUID. A volume with a role (the system
    /// of another macOS, its data, a recovery) is offered hidden.
    pub fn locked(plist: &[u8]) -> Vec<Volume> {
        let Ok(listing) = plist::Value::from_reader(std::io::Cursor::new(plist)) else {
            return Vec::new();
        };
        let field = |volume: &plist::Dictionary, key: &str| volume.get(key).cloned();
        listing
            .as_dictionary()
            .and_then(|top| top.get("Containers")?.as_array())
            .into_iter()
            .flatten()
            .filter_map(|container| container.as_dictionary()?.get("Volumes")?.as_array())
            .flatten()
            .filter_map(plist::Value::as_dictionary)
            .filter(|volume| field(volume, "Locked").and_then(|v| v.as_boolean()) == Some(true))
            .filter_map(|volume| {
                let device = field(volume, "DeviceIdentifier")?.into_string()?;
                let roles = field(volume, "Roles")
                    .and_then(plist::Value::into_array)
                    .unwrap_or_default();
                Some(Volume {
                    device,
                    label: field(volume, "Name")
                        .and_then(plist::Value::into_string)
                        .unwrap_or_default(),
                    size: field(volume, "CapacityInUse")
                        .and_then(|v| v.as_unsigned_integer())
                        .unwrap_or(0),
                    locked: true,
                    hotplug: false,
                    container: None,
                    system: !roles.is_empty(),
                    uuid: field(volume, "APFSVolumeUUID").and_then(plist::Value::into_string),
                })
            })
            .collect()
    }

    /// Where `diskutil info -plist` says a volume is mounted, `None` when
    /// it is not (an empty `MountPoint`).
    pub fn mount_point(plist: &[u8]) -> Option<std::path::PathBuf> {
        let info = plist::Value::from_reader(std::io::Cursor::new(plist)).ok()?;
        let at = info.as_dictionary()?.get("MountPoint")?.as_string()?;
        (!at.is_empty()).then(|| std::path::PathBuf::from(at))
    }

    /// Whether what `diskutil apfs unlockVolume` said is a passphrase
    /// refused ("Passphrase incorrect or user does not exist").
    pub fn refused(said: &str) -> bool {
        said.contains("Passphrase incorrect")
    }

    /// What `diskutil` answered `args`, with `input` on its standard input.
    #[cfg(target_os = "macos")]
    fn diskutil(args: &[&str], input: Option<&[u8]>) -> anyhow::Result<crate::process::Finished> {
        crate::process::run_to_exit(
            crate::process::command("diskutil").args(args),
            input,
            &skwir_core::CancelToken::new(),
            super::DISKUTIL_TIMEOUT,
        )
        .map_err(|error| {
            skwir_core::words!(
                places_diskutil_unrun = "diskutil could not be run: { $error }",
                error = error,
                note = "diskutil is the program that mounts and unlocks a Mac's volumes (a name). error: why it could not be run."
            )
            .into()
        })
    }

    /// `diskutil apfs list -plist`.
    #[cfg(target_os = "macos")]
    pub fn list() -> Option<Vec<u8>> {
        let finished = diskutil(&["apfs", "list", "-plist"], None).ok()?;
        finished.status.success().then_some(finished.stdout)
    }

    #[cfg(target_os = "macos")]
    pub fn unlock(device: &str, passphrase: &str) -> anyhow::Result<String> {
        // A line, as macOS's own scripts give it.
        let mut input = passphrase.as_bytes().to_vec();
        input.push(b'\n');
        let finished = diskutil(
            &["apfs", "unlockVolume", device, "-stdinpassphrase"],
            Some(&input),
        )?;
        if finished.status.success() {
            return Ok(device.to_owned());
        }
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&finished.stdout),
            finished.stderr
        );
        if refused(&said) {
            return Err(anyhow::Error::new(super::Refused));
        }
        // Unlocked meanwhile (macOS's own dialog, a Keychain): mounted.
        if said.contains("already unlocked") {
            return Ok(device.to_owned());
        }
        anyhow::bail!("{}", said.trim())
    }

    /// Mounted where macOS mounts it: as it was unlocked, else now.
    #[cfg(target_os = "macos")]
    pub fn mount(device: &str) -> anyhow::Result<std::path::PathBuf> {
        let at = || -> anyhow::Result<Option<std::path::PathBuf>> {
            let finished = diskutil(&["info", "-plist", device], None)?;
            anyhow::ensure!(finished.status.success(), "{}", finished.stderr.trim());
            Ok(mount_point(&finished.stdout))
        };
        if let Some(path) = at()? {
            return Ok(path);
        }
        let finished = diskutil(&["mount", device], None)?;
        anyhow::ensure!(finished.status.success(), "{}", finished.stderr.trim());
        at()?.ok_or_else(|| {
            skwir_core::words!(
                places_diskutil_no_mount_point = "diskutil did not say where it mounted the volume",
                note = "diskutil is the program that mounts a Mac's volumes (a name)."
            )
            .into()
        })
    }
}

#[cfg(test)]
mod tests {

    /// A LUKS image made in a scratch folder, attached as a loop device by
    /// the system's udisks (its descriptor passed over the bus), said
    /// locked; a wrong passphrase refused, the right one unlocking it; then
    /// locked and its loop device let go. Changes the system's devices for
    /// a moment, so run by hand: `cargo nextest run -p skwir-platform
    /// a_luks_image --run-ignored only`.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "sets up a loop device through the system's udisks"]
    fn a_luks_image_attaches_locked_and_unlocks_with_its_passphrase() {
        use super::udisks::Udisks;
        use std::io::Write as _;
        let home = std::env::var_os("HOME").expect("a home");
        let base = std::path::PathBuf::from(home).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let image = dir.path().join("l'été.img");
        std::fs::File::create(&image)
            .unwrap()
            .set_len(32 << 20)
            .unwrap();
        #[allow(clippy::disallowed_methods)] // A test making its fixture.
        let mut format = std::process::Command::new("cryptsetup")
            .args([
                "luksFormat",
                "--batch-mode",
                "--type",
                "luks2",
                "--pbkdf",
                "pbkdf2",
            ])
            .args(["--pbkdf-force-iterations", "1000", "--key-file", "-"])
            .arg(&image)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        format
            .stdin
            .take()
            .unwrap()
            .write_all(b"pass word")
            .unwrap();
        assert!(format.wait().unwrap().success());

        let udisks = Udisks::system().unwrap();
        let attach = || {
            let attached = super::attach_image(&image, None).unwrap();
            let super::Attached::Device {
                device,
                locked,
                held,
            } = attached
            else {
                panic!("a loop device on Linux");
            };
            assert!(device.starts_with("/dev/loop"), "{device}");
            assert!(locked, "a LUKS image is said locked");
            (device, held)
        };
        // The kernel's word: udisks lists a loop device holding nothing.
        let holds = |device: &str| {
            let name = device.trim_start_matches("/dev/");
            std::path::Path::new(&format!("/sys/block/{name}/loop/backing_file")).exists()
        };
        let goes = |device: &str| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while holds(device) && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            !holds(device)
        };

        // Its passphrase refused, and nothing mounted: let go of.
        let (device, held) = attach();
        let refused = udisks
            .unlock(&device, "wrong")
            .map_err(|e| super::is_refused(&e));
        assert!(holds(&device), "kept while held");
        drop(held);
        assert!(goes(&device), "let go of once dropped");
        assert_eq!(refused, Err(true));

        // Unlocked and kept: there while it is used, gone once locked.
        let (device, held) = attach();
        let cleartext = udisks.unlock(&device, "pass word").unwrap();
        assert!(cleartext.starts_with("/dev/dm-"), "{cleartext}");
        let kept = held.keep_while_used();
        let used = holds(&device);
        #[allow(clippy::disallowed_methods)] // A test undoing its own device.
        let _ = std::process::Command::new("udisksctl")
            .args(["lock", "--no-user-interaction", "-b", &device])
            .output();
        kept.unwrap();
        assert!(used, "kept while the volume unlocked from it is there");
        assert!(goes(&device), "let go of as it is locked");

        // Unlocked, and nothing in it to mount: said so, locked again, and
        // let go of.
        let (device, held) = attach();
        let cleartext = udisks.unlock(&device, "pass word").unwrap();
        let empty = udisks.mount(&cleartext).unwrap_err();
        drop(held);
        assert!(goes(&device), "not left unlocked");
        assert!(!std::path::Path::new(&cleartext).exists(), "locked");
        assert!(empty.to_string().contains("no filesystem"), "{empty:#}");
    }

    /// A plain image is attached read only, so that opening it changes
    /// nothing of it, one the user may only read too; one of a whole disk
    /// says that it holds partitions. By hand: it asks udisks for real.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "asks the machine's udisks for loop devices"]
    fn a_plain_image_is_attached_read_only() {
        use std::io::Write as _;
        use std::os::unix::fs::PermissionsExt as _;
        let base =
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::tempdir_in(base).unwrap();
        let image = dir.path().join("l'été.img");
        let blank = |path: &std::path::Path| {
            let file = std::fs::File::create(path).unwrap();
            file.set_len(8 << 20).unwrap();
            file
        };
        blank(&image);
        #[allow(clippy::disallowed_methods)] // A test making its fixture.
        let made = std::process::Command::new("mkfs.vfat")
            .arg(&image)
            .output()
            .unwrap();
        assert!(made.status.success());
        std::fs::set_permissions(&image, std::fs::Permissions::from_mode(0o444)).unwrap();
        let attached = super::attach_image(&image, None).unwrap();
        let super::Attached::Device {
            device,
            locked,
            held,
        } = attached
        else {
            panic!("a loop device on Linux");
        };
        let name = device.trim_start_matches("/dev/");
        let ro = std::fs::read_to_string(format!("/sys/block/{name}/ro"));
        drop(held);
        assert_eq!(ro.unwrap().trim(), "1");
        assert!(!locked);

        // One partition of Linux's, from 1 MiB on, in an MBR.
        let whole = dir.path().join("disk.img");
        let mut file = blank(&whole);
        let mut table = [0u8; 512];
        table[446 + 4] = 0x83;
        table[446 + 8..446 + 12].copy_from_slice(&2048u32.to_le_bytes());
        table[446 + 12..446 + 16].copy_from_slice(&8192u32.to_le_bytes());
        table[510..].copy_from_slice(&[0x55, 0xaa]);
        file.write_all(&table).unwrap();
        file.sync_all().unwrap();
        let refused = super::attach_image(&whole, None).unwrap_err();
        assert!(refused.to_string().contains("partitions"), "{refused:#}");
    }

    /// GIO's notice of an unmount names the mount by its root, a `file://`
    /// URI: its folder is told, whatever bytes it holds; a server's (an
    /// `sftp://` root) is none of a drive's.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_unmount_gio_announces_names_its_folder() {
        let notice = |root: &str| {
            let mount = (
                "0x1",
                "USB stick",
                "",
                "",
                "",
                root,
                true,
                "",
                Vec::<String>::new(),
                "",
                std::collections::HashMap::<String, zbus::zvariant::Value>::new(),
            );
            let message = zbus::Message::signal(
                "/org/gtk/Private/RemoteVolumeMonitor",
                "org.gtk.Private.RemoteVolumeMonitor",
                "MountPreUnmount",
            )
            .unwrap()
            .build(&("org.gtk.vfs.UDisks2VolumeMonitor", "0x1", mount))
            .unwrap();
            super::announced(&message)
        };
        assert_eq!(
            notice("file:///run/media/example/USB%20stick%2C%20%C3%A9t%C3%A9"),
            [PathBuf::from("/run/media/example/USB stick, été")]
        );
        assert!(notice("sftp://example.com/").is_empty());
    }

    /// A notice naming a partition (Solid's teardown of a LUKS container)
    /// names the volumes made of it, through every layer between.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_block_device_is_followed_down_through_its_layers() {
        // LVM's volume (dm-5) on a LUKS container's cleartext (dm-4) on a
        // partition (sdb2), as sysfs's `slaves` say.
        let sys = tempfile::tempdir().unwrap();
        for (device, slave) in [
            ("dm-5", Some("dm-4")),
            ("dm-4", Some("sdb2")),
            ("sdb2", None),
        ] {
            let slaves = sys.path().join(device).join("slaves");
            std::fs::create_dir_all(&slaves).unwrap();
            if let Some(slave) = slave {
                std::fs::create_dir_all(slaves.join(slave)).unwrap();
            }
        }
        let made_of = |name: &str, block: &str, layers: u8| {
            super::made_of(sys.path(), name.as_ref(), block, layers)
        };
        assert!(made_of("sdb2", "sdb2", 0), "itself");
        assert!(made_of("dm-4", "sdb2", super::LAYERS), "the container's");
        assert!(made_of("dm-5", "sdb2", super::LAYERS), "the volume group's");
        assert!(!made_of("dm-5", "sdb2", 1), "one layer only");
        assert!(!made_of("dm-5", "sdc1", super::LAYERS), "another drive's");
        assert!(!made_of("nvme0n1", "sdb2", super::LAYERS), "not there");
    }

    /// Solid names the device whose teardown it announces by its udi,
    /// escaped twice: by Solid in its object path, by udisks in its own.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_teardown_solid_announces_names_its_block_device() {
        assert_eq!(
            super::solid_block(
                "/org/kde/solid/Device__2Forg_2Ffreedesktop_2FUDisks2_2Fblock_5Fdevices_2Fsdb1"
            )
            .as_deref(),
            Some("sdb1")
        );
        assert_eq!(
            super::solid_block(
                "/org/kde/solid/Device__2Forg_2Ffreedesktop_2FUDisks2_2Fblock_5Fdevices_2Fdm_5F2d3"
            )
            .as_deref(),
            Some("dm-3")
        );
        // Another backend's device, or a path cut short, names none.
        assert_eq!(
            super::solid_block("/org/kde/solid/Device__2Ffstab_2Fnas"),
            None
        );
        assert_eq!(super::solid_block("/org/kde/solid/Device__2"), None);
        assert_eq!(super::solid_block("/org/kde/other"), None);
    }
    /// udisks's unmount jobs, whoever asked for them (`udisksctl`,
    /// udiskie): begun as their object is added, naming the block devices
    /// they unmount, ended as they complete, refused or not. Its other
    /// jobs say nothing. The fields as `gdbus monitor` showed them.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_unmount_udisks_begins_names_its_devices_and_ends() {
        use super::Job;
        use std::collections::HashMap;
        use zbus::zvariant::{ObjectPath, Value};
        let added = |operation: &str, blocks: &[&str]| {
            let objects: Vec<ObjectPath<'_>> = blocks
                .iter()
                .map(|b| ObjectPath::try_from(*b).unwrap())
                .collect();
            let job: HashMap<&str, Value<'_>> = HashMap::from([
                ("Operation", Value::from(operation)),
                ("Objects", Value::from(objects)),
                ("StartedByUID", Value::from(0u32)),
            ]);
            let message = zbus::Message::signal(
                "/org/freedesktop/UDisks2",
                "org.freedesktop.DBus.ObjectManager",
                "InterfacesAdded",
            )
            .unwrap()
            .build(&(
                ObjectPath::try_from("/org/freedesktop/UDisks2/jobs/74").unwrap(),
                HashMap::from([("org.freedesktop.UDisks2.Job", job)]),
            ))
            .unwrap();
            super::udisks_job(&message)
        };
        assert_eq!(
            added(
                "filesystem-unmount",
                &[
                    "/org/freedesktop/UDisks2/block_devices/loop0",
                    "/org/freedesktop/UDisks2/block_devices/dm_2d3",
                ]
            ),
            Some(Job::Begun(
                "/org/freedesktop/UDisks2/jobs/74".into(),
                vec!["loop0".into(), "dm-3".into()]
            ))
        );
        assert_eq!(
            added(
                "filesystem-mount",
                &["/org/freedesktop/UDisks2/block_devices/loop0"]
            ),
            None
        );
        let completed = |success: bool, why: &str| {
            let message = zbus::Message::signal(
                "/org/freedesktop/UDisks2/jobs/76",
                "org.freedesktop.UDisks2.Job",
                "Completed",
            )
            .unwrap()
            .build(&(success, why))
            .unwrap();
            super::udisks_job(&message)
        };
        assert_eq!(
            completed(false, "target is busy"),
            Some(Job::Ended("/org/freedesktop/UDisks2/jobs/76".into(), false))
        );
        assert_eq!(
            completed(true, ""),
            Some(Job::Ended("/org/freedesktop/UDisks2/jobs/76".into(), true))
        );
    }

    /// What `diskutil apfs list -plist` answers, cut to what is read: a
    /// Mac's own container (its system, its data, unlocked) and a drive's,
    /// one volume locked, one not encrypted. Synthetic names and UUIDs, in
    /// the keys captured from real answers.
    const APFS_LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Containers</key>
  <array>
    <dict>
      <key>APFSContainerUUID</key><string>00000000-0000-4000-8000-000000000001</string>
      <key>Volumes</key>
      <array>
        <dict>
          <key>APFSVolumeUUID</key><string>00000000-0000-4000-8000-000000000002</string>
          <key>DeviceIdentifier</key><string>disk3s1</string>
          <key>Encryption</key><true/>
          <key>FileVault</key><true/>
          <key>Locked</key><false/>
          <key>Name</key><string>Macintosh HD</string>
          <key>Roles</key><array><string>System</string></array>
        </dict>
        <dict>
          <key>APFSVolumeUUID</key><string>00000000-0000-4000-8000-000000000003</string>
          <key>DeviceIdentifier</key><string>disk3s7</string>
          <key>FileVault</key><true/>
          <key>Locked</key><true/>
          <key>Name</key><string>Other Data</string>
          <key>Roles</key><array><string>Data</string></array>
        </dict>
      </array>
    </dict>
    <dict>
      <key>APFSContainerUUID</key><string>00000000-0000-4000-8000-000000000004</string>
      <key>Volumes</key>
      <array>
        <dict>
          <key>APFSVolumeUUID</key><string>00000000-0000-4000-8000-000000000005</string>
          <key>CapacityInUse</key><integer>1000000000</integer>
          <key>DeviceIdentifier</key><string>disk5s1</string>
          <key>Encryption</key><true/>
          <key>FileVault</key><true/>
          <key>Locked</key><true/>
          <key>Name</key><string>It's a backup</string>
          <key>Roles</key><array/>
        </dict>
        <dict>
          <key>APFSVolumeUUID</key><string>00000000-0000-4000-8000-000000000006</string>
          <key>DeviceIdentifier</key><string>disk5s2</string>
          <key>Encryption</key><false/>
          <key>FileVault</key><false/>
          <key>Locked</key><false/>
          <key>Name</key><string>Open</string>
          <key>Roles</key><array/>
        </dict>
      </array>
    </dict>
  </array>
</dict>
</plist>"#;

    /// A Mac's locked encrypted volumes are listed by their device, name
    /// and UUID; another macOS's (a role) offered hidden; what is unlocked
    /// or not encrypted is not one to unlock.
    #[test]
    fn a_macs_locked_apfs_volumes_are_listed() {
        let volumes = super::apfs::locked(APFS_LIST.as_bytes());
        let listed: Vec<(&str, &str, bool, Option<&str>)> = volumes
            .iter()
            .map(|v| {
                (
                    v.device.as_str(),
                    v.label.as_str(),
                    v.system,
                    v.uuid.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                (
                    "disk3s7",
                    "Other Data",
                    true,
                    Some("00000000-0000-4000-8000-000000000003")
                ),
                (
                    "disk5s1",
                    "It's a backup",
                    false,
                    Some("00000000-0000-4000-8000-000000000005")
                ),
            ]
        );
        assert!(volumes.iter().all(|v| v.locked));
        assert_eq!(volumes[1].size, 1_000_000_000);
        assert!(super::apfs::locked(b"not a plist").is_empty());
    }

    /// What `hdiutil` says of an image, read on every system.
    #[test]
    fn a_mac_s_image_says_whether_it_is_encrypted_and_where_it_mounted() {
        let plist = |body: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">{body}</plist>"
            )
        };
        let encrypted = |body: &str| super::hdiutil::encrypted(plist(body).as_bytes());
        assert_eq!(
            encrypted(
                "<dict><key>encrypted</key><true/>\
                 <key>uuid</key><string>1B2C-3D</string></dict>"
            ),
            (true, Some("1B2C-3D".to_owned()))
        );
        assert_eq!(
            encrypted("<dict><key>encrypted</key><true/><key>uuid</key><string></string></dict>"),
            (true, None),
            "no UUID said: nothing to remember a passphrase by"
        );
        assert_eq!(
            encrypted("<dict><key>encrypted</key><false/></dict>"),
            (false, None)
        );
        assert_eq!(super::hdiutil::encrypted(b"not a plist"), (false, None));
        assert!(super::hdiutil::refused(
            "hdiutil: attach failed - Authentication error"
        ));
        assert!(!super::hdiutil::refused(
            "hdiutil: attach failed - no mountable file systems"
        ));
        let attached = plist(
            "<dict><key>system-entities</key><array>\
             <dict><key>dev-entry</key><string>/dev/disk4</string></dict>\
             <dict><key>dev-entry</key><string>/dev/disk4s1</string>\
             <key>mount-point</key><string>/Volumes/l'été</string></dict>\
             </array></dict>",
        );
        assert_eq!(
            super::hdiutil::mounted(attached.as_bytes()),
            Some(std::path::PathBuf::from("/Volumes/l'été"))
        );
        assert_eq!(super::hdiutil::mounted(b"not a plist"), None);
    }

    /// Where `diskutil info -plist` says a volume is mounted; an empty
    /// mount point is none. A refusal is told by what diskutil says.
    #[test]
    fn diskutil_says_where_a_volume_is_and_when_a_passphrase_is_refused() {
        let info = |at: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>DeviceIdentifier</key><string>disk5s1</string><key>MountPoint</key><string>{at}</string></dict></plist>"#
            )
        };
        assert_eq!(
            super::apfs::mount_point(info("/Volumes/It's a backup").as_bytes()),
            Some(std::path::PathBuf::from("/Volumes/It's a backup"))
        );
        assert_eq!(super::apfs::mount_point(info("").as_bytes()), None);
        assert!(super::apfs::refused(
            "Error unlocking APFS Volume: Passphrase incorrect or user does not exist"
        ));
        assert!(!super::apfs::refused(
            "Error unlocking APFS Volume: This operation is restricted by Sandbox (-69464)"
        ));
    }

    const LSBLK: &str = r#"{"blockdevices": [
        {"path":"/dev/sda","label":null,"size":500107862016,"fstype":null,"mountpoint":null,"hotplug":true,"pkname":null},
        {"path":"/dev/sda1","label":null,"size":104857600,"fstype":"vfat","mountpoint":null,"hotplug":true,"pkname":"sda"},
        {"path":"/dev/sda3","label":"Windows","size":499000000000,"fstype":"ntfs","mountpoint":null,"hotplug":true,"pkname":"sda"},
        {"path":"/dev/sdb2","label":null,"size":3840000000000,"fstype":"crypto_LUKS","mountpoint":null,"hotplug":true,"pkname":"sdb"},
        {"path":"/dev/sdb","label":null,"size":4001000000000,"fstype":null,"mountpoint":null,"hotplug":true,"pkname":null},
        {"path":"/dev/sdc","label":null,"size":2000000000000,"fstype":"crypto_LUKS","mountpoint":null,"hotplug":false,"pkname":null},
        {"path":"/dev/mapper/luks-example","label":"Backup 4T","size":3840000000000,"fstype":"btrfs","mountpoint":null,"hotplug":false,"pkname":"sdb2"},
        {"path":"/dev/nvme0n1p2","label":null,"size":1024000000000,"fstype":"crypto_LUKS","mountpoint":null,"hotplug":false,"pkname":"nvme0n1"},
        {"path":"/dev/mapper/root","label":"root","size":1024000000000,"fstype":"btrfs","mountpoint":"/","hotplug":false,"pkname":"nvme0n1p2"},
        {"path":"/dev/nvme0n1p3","label":null,"size":8000000000,"fstype":"swap","mountpoint":null,"hotplug":false,"pkname":"nvme0n1"}
    ]}"#;

    #[test]
    fn unmounted_volumes_are_listed_without_members_and_system_partitions_marked() {
        let volumes = super::parse_lsblk(LSBLK);
        let devices: Vec<&str> = volumes.iter().map(|v| v.device.as_str()).collect();
        assert_eq!(
            devices,
            [
                "/dev/sda1",
                "/dev/sda3",
                "/dev/sdc",
                "/dev/mapper/luks-example"
            ],
            "no unlocked or in-use container, no swap, nothing mounted"
        );
        let (efi, volumes) = volumes.split_first().unwrap();
        assert!(efi.system, "a small FAT partition, where udev says nothing");
        assert!(volumes.iter().all(|v| !v.system));
        assert!(volumes[1].locked && !volumes[0].locked);
        assert!(
            volumes[2].hotplug,
            "inherited from the disk under the container"
        );
        assert_eq!(volumes[2].label, "Backup 4T");
        assert_eq!(volumes[2].container.as_deref(), Some("/dev/sdb2"));
        assert_eq!(volumes[0].container, None);
        assert!(super::parse_lsblk("not json").is_empty());
    }

    /// udisks's word on a volume is read where udev keeps it, and a
    /// container's cleartext volume is known by the container: one
    /// volume, locked or not.
    #[test]
    fn a_volume_is_known_by_its_filesystem_and_what_udisks_says_of_it() {
        let root = tempfile::tempdir().unwrap();
        let (sys, udev) = (root.path().join("sys"), root.path().join("udev"));
        let block = |name: &str, dev: &str, record: Option<&str>| {
            std::fs::create_dir_all(sys.join(name)).unwrap();
            std::fs::write(sys.join(name).join("dev"), format!("{dev}\n")).unwrap();
            if let Some(record) = record {
                std::fs::create_dir_all(&udev).unwrap();
                std::fs::write(udev.join(format!("b{dev}")), record).unwrap();
            }
        };
        block(
            "sda1",
            "8:1",
            Some(
                "S:disk/by-uuid/0A1B\nE:ID_FS_UUID=0A1B-2C3D\nE:UDISKS_IGNORE=1\nE:ID_FS_TYPE=vfat\n",
            ),
        );
        block("sda3", "8:3", Some("E:ID_FS_UUID=ABC\n"));
        block("sdb2", "8:18", Some("E:ID_FS_UUID=1111-luks\n"));
        block("dm-3", "254:3", Some("E:ID_FS_UUID=2222-ext4\n"));
        std::fs::create_dir_all(sys.join("dm-3/dm")).unwrap();
        std::fs::write(sys.join("dm-3/dm/uuid"), "CRYPT-LUKS2-1111-luks-x\n").unwrap();
        std::fs::create_dir_all(sys.join("dm-3/slaves/sdb2")).unwrap();
        block("sdc1", "8:33", None);
        let of = |name: &str| super::block_identity(&sys, &udev, std::ffi::OsStr::new(name));
        assert_eq!(
            of("sda1"),
            super::Identity {
                uuid: Some("0A1B-2C3D".into()),
                ignored: Some(true)
            }
        );
        assert_eq!(
            of("sda3").ignored,
            Some(false),
            "a record that says nothing"
        );
        assert_eq!(
            of("dm-3"),
            super::Identity {
                uuid: Some("1111-luks".into()),
                ignored: Some(false)
            },
            "the container's"
        );
        assert_eq!(of("sdc1"), super::Identity::default(), "no record");
        assert_eq!(of("nothing"), super::Identity::default());
        assert_eq!(super::identity("not a device"), super::Identity::default());
    }

    /// A udisks of the tests' own, over a pair of sockets: a stick
    /// (`sdb1`); an internal partition that wants a password no agent asks
    /// (`nvme0n1p3`, issue #32); one whose password dialog the user
    /// dismisses on mounting and unmounting (`sdc1`); one always busy
    /// (`sdf1`), one busy twice (`sdg1`); one that never answers a mount
    /// (`sdh1`); an encrypted volume (`sdd2`) whose cleartext is `dm-3`,
    /// and another (`sde2`, cleartext `dm-4`) whose lock's dialog is
    /// dismissed; and a device whose service is gone (`sdu9`).
    #[cfg(target_os = "linux")]
    mod fake_udisks {
        use std::collections::HashMap;
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::Duration;

        use zbus::zvariant::{OwnedObjectPath, OwnedValue};

        use super::super::udisks::Udisks;

        const ROOT: &str = "/org/freedesktop/UDisks2/block_devices/";

        /// What each call asked: the method, the object's name, whether its
        /// options let polkit ask the user, and whether the message says
        /// the caller allows it (`ALLOW_INTERACTIVE_AUTHORIZATION`).
        type Asked = Arc<Mutex<Vec<(&'static str, &'static str, bool, bool)>>>;

        #[derive(zbus::DBusError, Debug)]
        #[zbus(prefix = "org.freedesktop.UDisks2.Error")]
        enum Refusal {
            #[zbus(error)]
            ZBus(zbus::Error),
            Failed(String),
            NotAuthorizedCanObtain(String),
            NotAuthorizedDismissed(String),
            DeviceBusy(String),
        }

        /// What the bus says of a name nobody owns.
        #[derive(zbus::DBusError, Debug)]
        #[zbus(prefix = "org.freedesktop.DBus.Error")]
        enum Gone {
            #[zbus(error)]
            ZBus(zbus::Error),
            ServiceUnknown(String),
        }

        fn object(name: &str) -> OwnedObjectPath {
            OwnedObjectPath::try_from(format!("{ROOT}{name}")).unwrap()
        }

        fn note(
            asked: &Asked,
            method: &'static str,
            name: &'static str,
            options: &HashMap<String, OwnedValue>,
            header: &zbus::message::Header<'_>,
        ) {
            let leave = !options.contains_key("auth.no_user_interaction");
            let allows = header
                .primary()
                .flags()
                .contains(zbus::message::Flags::AllowInteractiveAuth);
            asked.lock().unwrap().push((method, name, leave, allows));
        }

        struct Manager;

        #[zbus::interface(name = "org.freedesktop.UDisks2.Manager")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Manager {
            #[allow(clippy::unused_self)] // zbus serves a method of an object.
            fn resolve_device(
                &self,
                devspec: HashMap<String, OwnedValue>,
                options: HashMap<String, OwnedValue>,
            ) -> Result<Vec<OwnedObjectPath>, Gone> {
                let _ = options;
                let path = devspec
                    .get("path")
                    .and_then(|path| <&str>::try_from(path).ok())
                    .unwrap_or_default();
                Ok(match path {
                    "/dev/sdu9" => {
                        return Err(Gone::ServiceUnknown("The name is not activatable".into()));
                    }
                    "/dev/dm-3" | "/dev/mapper/luks-example" => vec![object("dm_2d3")],
                    "/dev/dm-4" => vec![object("dm_2d4")],
                    path => match path.strip_prefix("/dev/") {
                        Some(
                            name @ ("sdb1" | "sdc1" | "sdf1" | "sdg1" | "sdh1" | "nvme0n1p3"
                            | "sdd2" | "sde2"),
                        ) => {
                            vec![object(name)]
                        }
                        _ => Vec::new(),
                    },
                })
            }
        }

        struct Block {
            device: &'static str,
            backing: &'static str,
        }

        #[zbus::interface(name = "org.freedesktop.UDisks2.Block")]
        impl Block {
            #[zbus(property)]
            fn device(&self) -> Vec<u8> {
                [self.device.as_bytes(), &[0]].concat()
            }

            #[zbus(property)]
            fn crypto_backing_device(&self) -> OwnedObjectPath {
                OwnedObjectPath::try_from(self.backing).unwrap()
            }
        }

        struct Filesystem {
            name: &'static str,
            asked: Asked,
            /// Unmounts refused as busy so far (`sdg1`).
            busy: AtomicU32,
        }

        #[zbus::interface(name = "org.freedesktop.UDisks2.Filesystem")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Filesystem {
            fn mount(
                &self,
                options: HashMap<String, OwnedValue>,
                #[zbus(header)] header: zbus::message::Header<'_>,
            ) -> Result<String, Refusal> {
                note(&self.asked, "Mount", self.name, &options, &header);
                match self.name {
                    "nvme0n1p3" => Err(Refusal::NotAuthorizedCanObtain(
                        "Not authorized to perform operation".into(),
                    )),
                    "sdc1" => Err(Refusal::NotAuthorizedDismissed(
                        "The authentication dialog was dismissed".into(),
                    )),
                    // Longer than the test lets a call that may ask take.
                    "sdh1" => {
                        std::thread::sleep(Duration::from_millis(400));
                        Ok("/run/media/example/sdh1".into())
                    }
                    name => Ok(format!("/run/media/example/{name}")),
                }
            }

            fn unmount(
                &self,
                options: HashMap<String, OwnedValue>,
                #[zbus(header)] header: zbus::message::Header<'_>,
            ) -> Result<(), Refusal> {
                note(&self.asked, "Unmount", self.name, &options, &header);
                let busy = || {
                    Refusal::DeviceBusy(format!(
                        "Error unmounting /dev/{}: target is busy",
                        self.name
                    ))
                };
                match self.name {
                    "sdc1" => Err(Refusal::NotAuthorizedDismissed(
                        "The authentication dialog was dismissed".into(),
                    )),
                    "sdf1" => Err(busy()),
                    "sdg1" if self.busy.fetch_add(1, Ordering::Relaxed) < 2 => Err(busy()),
                    _ => Ok(()),
                }
            }
        }

        struct Encrypted {
            name: &'static str,
            asked: Asked,
        }

        #[zbus::interface(name = "org.freedesktop.UDisks2.Encrypted")]
        #[allow(clippy::needless_pass_by_value)] // zbus hands its arguments by value.
        impl Encrypted {
            fn unlock(
                &self,
                passphrase: String,
                options: HashMap<String, OwnedValue>,
                #[zbus(header)] header: zbus::message::Header<'_>,
            ) -> Result<OwnedObjectPath, Refusal> {
                note(&self.asked, "Unlock", self.name, &options, &header);
                match passphrase.as_str() {
                    "example words" => Ok(object(if self.name == "sdd2" {
                        "dm_2d3"
                    } else {
                        "dm_2d4"
                    })),
                    "dismissed" => Err(Refusal::NotAuthorizedDismissed(
                        "The authentication dialog was dismissed".into(),
                    )),
                    "busy" => Err(Refusal::Failed(format!(
                        "Error unlocking /dev/{}: Failed to activate device: Device or resource busy",
                        self.name
                    ))),
                    _ => Err(Refusal::Failed(format!(
                        "Error unlocking /dev/{}: Failed to activate device: Operation not permitted",
                        self.name
                    ))),
                }
            }

            fn lock(
                &self,
                options: HashMap<String, OwnedValue>,
                #[zbus(header)] header: zbus::message::Header<'_>,
            ) -> Result<(), Refusal> {
                note(&self.asked, "Lock", self.name, &options, &header);
                if self.name == "sde2" {
                    return Err(Refusal::NotAuthorizedDismissed(
                        "The authentication dialog was dismissed".into(),
                    ));
                }
                Ok(())
            }
        }

        /// The test's udisks, served on the other end of a pair of sockets,
        /// and what it is asked. A call that may ask is given 200 ms here.
        fn served() -> (Udisks, zbus::blocking::Connection, Asked) {
            let asked = Asked::default();
            let (theirs, ours) = std::os::unix::net::UnixStream::pair().unwrap();
            let server = {
                let asked = Arc::clone(&asked);
                std::thread::spawn(move || {
                    let mut builder =
                        zbus::blocking::connection::Builder::async_io_unix_stream(theirs)
                            .server(zbus::Guid::generate())
                            .unwrap()
                            .p2p()
                            .serve_at("/org/freedesktop/UDisks2/Manager", Manager)
                            .unwrap();
                    for (name, device, backing) in [
                        ("sdb1", "/dev/sdb1", "/"),
                        ("sdc1", "/dev/sdc1", "/"),
                        ("sdf1", "/dev/sdf1", "/"),
                        ("sdg1", "/dev/sdg1", "/"),
                        ("sdh1", "/dev/sdh1", "/"),
                        ("nvme0n1p3", "/dev/nvme0n1p3", "/"),
                        (
                            "dm_2d3",
                            "/dev/dm-3",
                            "/org/freedesktop/UDisks2/block_devices/sdd2",
                        ),
                        (
                            "dm_2d4",
                            "/dev/dm-4",
                            "/org/freedesktop/UDisks2/block_devices/sde2",
                        ),
                    ] {
                        let path = format!("{ROOT}{name}");
                        builder = builder
                            .serve_at(path.clone(), Block { device, backing })
                            .unwrap()
                            .serve_at(
                                path,
                                Filesystem {
                                    name,
                                    asked: Arc::clone(&asked),
                                    busy: AtomicU32::new(0),
                                },
                            )
                            .unwrap();
                    }
                    for (name, device) in [("sdd2", "/dev/sdd2"), ("sde2", "/dev/sde2")] {
                        let path = format!("{ROOT}{name}");
                        builder = builder
                            .serve_at(
                                path.clone(),
                                Block {
                                    device,
                                    backing: "/",
                                },
                            )
                            .unwrap()
                            .serve_at(
                                path,
                                Encrypted {
                                    name,
                                    asked: Arc::clone(&asked),
                                },
                            )
                            .unwrap();
                    }
                    builder.build().unwrap()
                })
            };
            let client = zbus::blocking::connection::Builder::async_io_unix_stream(ours)
                .p2p()
                .build()
                .unwrap();
            let udisks = Udisks::on(
                client.into_inner(),
                Duration::from_secs(10),
                Duration::from_millis(200),
            );
            (udisks, server.join().unwrap(), asked)
        }

        /// Every action lets the system ask for a password (issue #32) and
        /// says so on the call: a password no agent is there to ask is said
        /// so; a dismissed dialog is the user's cancel, on a mount, an
        /// unlock or an unmount; only a wrong key is a refused passphrase;
        /// a volume in use is asked again on one connection, for as long
        /// as allowed from the first answer; a cleartext volume's container
        /// is locked once it is unmounted, the lock's own answer told
        /// apart; udisks gone, or silent past its time, is said so.
        #[test]
        fn udisks_is_asked_with_leave_to_ask_for_a_password() {
            use super::super::{is_busy, is_dismissed, is_refused};
            let (udisks, _server, asked) = served();
            let never = &mut || false;
            let always = &mut || true;
            assert_eq!(
                udisks.mount("/dev/sdb1").unwrap(),
                std::path::Path::new("/run/media/example/sdb1")
            );

            let unasked = udisks.mount("/dev/nvme0n1p3").unwrap_err();
            assert!(!is_dismissed(&unasked));
            assert!(
                unasked
                    .to_string()
                    .contains("no program is running to ask for it"),
                "{unasked}"
            );
            assert!(is_dismissed(&udisks.mount("/dev/sdc1").unwrap_err()));
            let gone = udisks.mount("/dev/sdx9").unwrap_err();
            assert!(gone.to_string().contains("/dev/sdx9"), "{gone}");
            let unreached = udisks.mount("/dev/sdu9").unwrap_err();
            assert!(
                unreached
                    .to_string()
                    .starts_with("udisks could not be reached"),
                "{unreached}"
            );
            let silent = udisks.mount("/dev/sdh1").unwrap_err();
            assert_eq!(silent.to_string(), "udisks did not answer in time");

            assert!(is_refused(
                &udisks.unlock("/dev/sdd2", "other words").unwrap_err()
            ));
            let busy = udisks.unlock("/dev/sdd2", "busy").unwrap_err();
            assert!(!is_refused(&busy), "only a wrong key is refused: {busy}");
            assert!(
                busy.to_string().contains("Device or resource busy"),
                "{busy}"
            );
            assert!(is_dismissed(
                &udisks.unlock("/dev/sdd2", "dismissed").unwrap_err()
            ));
            assert_eq!(
                udisks.unlock("/dev/sdd2", "example words").unwrap(),
                "/dev/dm-3",
                "the cleartext device, without the NUL udisks ends it with"
            );

            let window = Duration::from_millis(400);
            let busy = udisks.unmount("/dev/sdf1", window, never).unwrap_err();
            assert!(is_busy(&busy), "{busy}");
            let busy = udisks.unmount("/dev/sdf1", window, always).unwrap_err();
            assert!(is_busy(&busy), "{busy}");
            udisks
                .unmount("/dev/sdg1", window, always)
                .unwrap()
                .locked
                .unwrap();
            assert!(is_dismissed(
                &udisks.unmount("/dev/sdc1", window, always).unwrap_err()
            ));
            udisks
                .unmount("/dev/sdb1", window, always)
                .unwrap()
                .locked
                .unwrap();
            udisks
                .unmount("/dev/mapper/luks-example", window, always)
                .unwrap()
                .locked
                .unwrap();
            let unlocked = udisks.unmount("/dev/dm-4", window, always).unwrap();
            assert!(
                unlocked.locked.as_ref().is_err_and(is_dismissed),
                "unmounted, its lock's dialog dismissed: {:?}",
                unlocked.locked
            );

            let asked = asked.lock().unwrap().clone();
            let count = |method: &str, name: &str| {
                asked
                    .iter()
                    .filter(|(m, n, _, _)| *m == method && *n == name)
                    .count()
            };
            assert!(
                count("Unmount", "sdf1") > 2,
                "asked again while busy and allowed: {asked:?}"
            );
            assert_eq!(count("Unmount", "sdg1"), 3, "busy twice, then unmounted");
            assert_eq!(count("Lock", "sdd2"), 1, "a cleartext's container locked");
            assert_eq!(count("Lock", "sde2"), 1);
            assert_eq!(
                count("Lock", "sdb1") + count("Lock", "sdf1") + count("Lock", "sdc1"),
                0,
                "a stick, a busy volume, a dismissed unmount lock nothing"
            );
            assert!(
                asked.iter().all(|(_, _, leave, allows)| *leave && *allows),
                "every call that may ask lets the system ask, and says so: {asked:?}"
            );
        }

        /// A wrong key, and nothing else, is a refused passphrase.
        #[test]
        fn only_a_wrong_key_is_a_refused_passphrase() {
            use super::super::udisks::wrong_key;
            assert!(wrong_key(
                "Error unlocking /dev/loop1: Failed to activate device: Incorrect passphrase."
            ));
            assert!(wrong_key(
                "Error unlocking /dev/sdb2: Failed to activate device: Operation not permitted"
            ));
            assert!(wrong_key("No key available with this passphrase"));
            assert!(!wrong_key(
                "Error unlocking /dev/sdb2: Failed to activate device: Device or resource busy"
            ));
            assert!(!wrong_key(
                "Error unlocking /dev/sdb2: Failed to activate device: Cannot allocate memory"
            ));
        }
    }

    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn bookmarks_are_added_once_as_escaped_uris() {
        use super::BookmarkEdit::{Add, Remove};
        let path = std::path::Path::new("/example/Work files/it's 100% done");
        let uri = crate::uri::file_uri(path);
        assert_eq!(uri, "file:///example/Work%20files/it's%20100%25%20done");
        let add = Add {
            path: path.into(),
            title: None,
            before: None,
            in_file: false,
            pinned: false,
        };
        let (first, inverse) = super::edit_text("file:///example/other Other\n", &add).unwrap();
        assert_eq!(
            first,
            format!("file:///example/other Other\n{uri}\n"),
            "existing bookmarks and their labels are kept"
        );
        assert_eq!(inverse, Remove { path: path.into() });
        assert_eq!(super::edit_text(&first, &add), None);
        assert_eq!(
            super::edit_text(
                "file:///example/Work%20files/it%27s%20100%25%20done\n",
                &add
            ),
            None,
            "another application's escaping names the same folder"
        );
        assert_eq!(super::edit_text("", &add).unwrap().0, format!("{uri}\n"));
    }

    /// Every edit is undone by the edit it returns: the bookmarks come back
    /// in their order with their labels, and every line that is not a
    /// folder (remote bookmarks) survives the round trip, though it may end
    /// up on the other side of a neighbour. A removed bookmark comes back
    /// with our escaping of its URI, which names the same folder.
    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn bookmark_edits_are_undone_by_their_inverse() {
        use super::BookmarkEdit::{Add, Move, Remove, Rename};
        use super::Marked::Folder;
        let text = "file:///example/a%20b A label\nsftp://host/x Remote\nfile:///example/it%27s\n\nfile:///example/c\n";
        let a = PathBuf::from("/example/a b");
        let its = PathBuf::from("/example/it's");
        let c = PathBuf::from("/example/c");
        let d = PathBuf::from("/example/Ünïcode d");
        let edits = [
            Remove { path: a.clone() },
            Remove { path: its.clone() },
            Rename {
                mark: Folder(its.clone()),
                title: Some("Reports".into()),
            },
            Rename {
                mark: Folder(a.clone()),
                title: None,
            },
            Move {
                mark: Folder(c.clone()),
                before: Some(Folder(a.clone())),
            },
            Move {
                mark: Folder(a.clone()),
                before: None,
            },
            Move {
                mark: Folder(a.clone()),
                before: Some(Folder(c.clone())),
            },
            Add {
                path: d.clone(),
                title: Some("Dee".into()),
                before: Some(Folder(its.clone())),
                in_file: false,
                pinned: false,
            },
        ];
        for edit in edits {
            let (changed, inverse) = super::edit_text(text, &edit)
                .unwrap_or_else(|| panic!("{edit:?} changes something"));
            assert_ne!(changed, text, "{edit:?}");
            let (back, redo) = super::edit_text(&changed, &inverse)
                .unwrap_or_else(|| panic!("{inverse:?} reverts {edit:?}"));
            let sorted = |text: &str| {
                let mut lines: Vec<&str> = text
                    .lines()
                    .filter(|l| {
                        crate::uri::path_of(l.split(' ').next().unwrap_or_default()).is_none()
                    })
                    .collect();
                lines.sort_unstable();
                lines.join("\n")
            };
            assert_eq!(parse_bookmarks(&back), parse_bookmarks(text), "{edit:?}");
            assert_eq!(sorted(&back), sorted(text), "{edit:?} then {inverse:?}");
            let (again, _) = super::edit_text(&back, &redo).expect("redo");
            assert_eq!(parse_bookmarks(&again), parse_bookmarks(&changed), "redo");
        }
    }

    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn bookmark_edits_that_change_nothing_say_so() {
        use super::BookmarkEdit::{Move, Remove, Rename};
        use super::Marked::Folder;
        let text = "file:///example/a\nfile:///example/b Bee\n";
        let a = PathBuf::from("/example/a");
        let b = PathBuf::from("/example/b");
        for edit in [
            Remove {
                path: "/example/z".into(),
            },
            // Already where it is asked to go.
            Move {
                mark: Folder(a.clone()),
                before: Some(Folder(b.clone())),
            },
            Move {
                mark: Folder(b.clone()),
                before: None,
            },
            Move {
                mark: Folder(a.clone()),
                before: Some(Folder(a.clone())),
            },
            Rename {
                mark: Folder(b.clone()),
                title: Some("Bee".into()),
            },
            // The folder's own name is no label at all.
            Rename {
                mark: Folder(a.clone()),
                title: Some(" a ".into()),
            },
        ] {
            assert_eq!(super::edit_text(text, &edit), None, "{edit:?}");
        }
        let (renamed, _) = super::edit_text(
            text,
            &Rename {
                mark: Folder(b),
                title: Some("two\nlines ".into()),
            },
        )
        .unwrap();
        assert_eq!(renamed, "file:///example/a\nfile:///example/b two lines\n");
        let (moved, _) = super::edit_text(
            text,
            &Move {
                mark: Folder(a),
                before: None,
            },
        )
        .unwrap();
        assert_eq!(moved, "file:///example/b Bee\nfile:///example/a\n");
    }

    /// Linux's mount table, its format and its folders.
    #[cfg(target_os = "linux")]
    #[test]
    fn mounts_report_their_device() {
        let line = "36 35 98:0 / /run/media/example/USB\\040stick rw - vfat /dev/sdb1 rw";
        let mounts = super::parse_mountinfo(line);
        assert_eq!(mounts[0].source, "/dev/sdb1");
        assert!(mounts[0].udisks);
    }

    use super::*;

    /// A remote folder is bookmarked by its address, last, and taken out
    /// again by it, every other line as it was (ADR-077).
    #[test]
    fn an_address_is_bookmarked_and_taken_out_by_itself() {
        let text = "file:///home/example/Documents\nsftp://old@example.com/ Old\n";
        let address = "sftp://me@example.com/home/me/Two%20Words".to_owned();
        let (added, inverse) = edit_text(
            text,
            &BookmarkEdit::AddAddress {
                address: address.clone(),
                title: Some("Work".into()),
                before: None,
            },
        )
        .unwrap();
        assert_eq!(added, format!("{text}{address} Work\n"));
        assert_eq!(
            inverse,
            BookmarkEdit::RemoveAddress {
                address: address.clone()
            }
        );
        assert!(
            edit_text(
                &added,
                &BookmarkEdit::AddAddress {
                    address: address.clone(),
                    title: None,
                    before: None,
                }
            )
            .is_none(),
            "already bookmarked"
        );
        let (removed, back) = edit_text(&added, &inverse).unwrap();
        assert_eq!(removed, text);
        assert_eq!(
            back,
            BookmarkEdit::AddAddress {
                address,
                title: Some("Work".into()),
                before: None,
            }
        );
    }

    /// Folders and addresses are one list in the file's order: an address
    /// is renamed and moved among folders as a folder is, before one or
    /// after, and every edit's inverse gives the file back as it was, an
    /// address removed coming back where it stood.
    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn addresses_and_folders_share_one_order() {
        let text = "file:///example/a\nsftp://me@example.com/docs Docs\nfile:///example/c See\nsmb://nas/photos%20x\n";
        let a = Marked::Folder("/example/a".into());
        let docs = Marked::Address("sftp://me@example.com/docs".into());
        let c = Marked::Folder("/example/c".into());
        let photos = Marked::Address("smb://nas/photos%20x".into());
        let order = |text: &str| -> Vec<String> {
            parse_every_bookmark(text)
                .into_iter()
                .map(|b| match b {
                    Bookmarked::Folder(b) => b.title,
                    Bookmarked::Address(b) => b.title,
                })
                .collect()
        };
        assert_eq!(order(text), ["a", "Docs", "See", "photos x"]);
        let edits = [
            BookmarkEdit::Move {
                mark: docs.clone(),
                before: Some(a.clone()),
            },
            BookmarkEdit::Move {
                mark: a.clone(),
                before: Some(photos.clone()),
            },
            BookmarkEdit::Move {
                mark: photos.clone(),
                before: Some(docs.clone()),
            },
            BookmarkEdit::Move {
                mark: docs.clone(),
                before: None,
            },
            BookmarkEdit::Rename {
                mark: docs.clone(),
                title: Some("Work\nfiles ".into()),
            },
            BookmarkEdit::Rename {
                mark: docs.clone(),
                title: None,
            },
            BookmarkEdit::Rename {
                mark: photos.clone(),
                title: Some("Photos".into()),
            },
            BookmarkEdit::RemoveAddress {
                address: "sftp://me@example.com/docs".into(),
            },
            BookmarkEdit::Remove {
                path: "/example/c".into(),
            },
            BookmarkEdit::AddAddress {
                address: "dav://nas/share".into(),
                title: None,
                before: Some(c.clone()),
            },
        ];
        for edit in edits {
            let (changed, inverse) =
                edit_text(text, &edit).unwrap_or_else(|| panic!("{edit:?} changes something"));
            let (back, _) = edit_text(&changed, &inverse)
                .unwrap_or_else(|| panic!("{inverse:?} reverts {edit:?}"));
            assert_eq!(back, text, "{edit:?} then {inverse:?}");
        }
        let moved = |edit| edit_text(text, &edit).unwrap().0;
        assert_eq!(
            order(&moved(BookmarkEdit::Move {
                mark: docs.clone(),
                before: Some(a.clone()),
            })),
            ["Docs", "a", "See", "photos x"]
        );
        assert_eq!(
            order(&moved(BookmarkEdit::Move {
                mark: a,
                before: Some(photos),
            })),
            ["Docs", "See", "a", "photos x"]
        );
        let (renamed, _) = edit_text(
            text,
            &BookmarkEdit::Rename {
                mark: docs.clone(),
                title: Some("Work\nfiles ".into()),
            },
        )
        .unwrap();
        assert!(renamed.contains("sftp://me@example.com/docs Work files\n"));
        // Where it already is, as it is already called: nothing to do.
        for edit in [
            BookmarkEdit::Move {
                mark: docs.clone(),
                before: Some(c),
            },
            BookmarkEdit::Rename {
                mark: docs,
                title: Some(" Docs ".into()),
            },
        ] {
            assert_eq!(edit_text(text, &edit), None, "{edit:?}");
        }
    }

    /// The bookmarks another file manager made of remote folders are
    /// read as their addresses (ADR-077), named by their label or their
    /// last part.
    #[test]
    fn remote_bookmarks_are_their_addresses() {
        let text = "file:///home/example/Documents\n\
            sftp://me@example.com/home/me Work\n\
            smb://nas/photos/2024%20Summer\n\
            \n";
        assert_eq!(
            parse_remote_bookmarks(text),
            [
                RemoteBookmark {
                    title: "Work".into(),
                    address: "sftp://me@example.com/home/me".into(),
                },
                RemoteBookmark {
                    title: "2024 Summer".into(),
                    address: "smb://nas/photos/2024%20Summer".into(),
                },
            ]
        );
    }

    #[test]
    fn user_dirs_parse() {
        let text = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_DOWNLOAD_DIR=\"$HOME/dl\"\nXDG_PROJECTS_DIR=\"$HOME/Projets\"\nXDG_MUSIC_DIR=\"$HOME\"\nGARBAGE\n";
        let v = parse_user_dirs(text, Path::new("/home/u"));
        assert_eq!(v.len(), 4);
        assert_eq!(
            v[0],
            UserDir {
                name: "Bureau".into(),
                path: "/home/u/Bureau".into(),
                kind: "desktop".into()
            }
        );
        assert_eq!(v[1].kind, "download");
        assert_eq!(v[2].kind, "projects");
        assert_eq!(v[3].path, Path::new("/home/u"));
    }

    /// The user's folders are kept as read, the home folder left out and
    /// none looked at, until `user-dirs.dirs` changes; one not there is no
    /// place.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_users_folders_are_kept_until_their_file_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(home.join("Bureau d'été")).unwrap();
        let file = tmp.path().join("user-dirs.dirs");
        std::fs::write(
            &file,
            "XDG_DESKTOP_DIR=\"$HOME/Bureau d'été\"\nXDG_MUSIC_DIR=\"$HOME/Musique\"\nXDG_TEMPLATES_DIR=\"$HOME\"\n",
        )
        .unwrap();
        let read = FoldersRead::from_file(home.clone(), Some(file.clone()));
        let folders = read.folders();
        let paths: Vec<PathBuf> = folders.iter().map(|d| d.path.clone()).collect();
        assert_eq!(paths, [home.join("Bureau d'été"), home.join("Musique")]);
        assert!(
            FoldersRead::from_file(home.clone(), Some(file.clone())) == read,
            "unchanged, kept"
        );
        let there = user_dirs_of(&folders, &skwir_core::fs::reach::Met::default());
        let kinds: Vec<&str> = there.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, ["desktop"], "Musique is not there");
        std::fs::write(&file, "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n").unwrap();
        assert!(
            FoldersRead::from_file(home, Some(file)) != read,
            "read again once written"
        );
    }

    /// A user's folder on a share is kept without being looked at (a
    /// Documents redirected to a server that stopped answering); one on
    /// this machine that is not there is no place.
    #[cfg(windows)]
    #[test]
    fn a_users_folder_on_a_share_is_never_looked_at() {
        let folder = |path: &str, kind: &str| UserDir {
            name: kind.into(),
            path: path.into(),
            kind: kind.into(),
        };
        let kept = [
            folder(r"\\unreachable.invalid\users\me\Documents", "documents"),
            folder(r"C:\skwir-no-such-folder\Music", "music"),
        ];
        let started = std::time::Instant::now();
        let there = user_dirs_of(&kept, &skwir_core::fs::reach::Met::default());
        assert_eq!(there, kept[..1]);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    // GTK's bookmarks (step F, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn bookmarks_parse() {
        let v = parse_bookmarks(
            "file:///home/u/My%20Docs Docs\nfile:///srv/data\nsftp://host/x Remote\n\n",
        );
        assert_eq!(v.len(), 2);
        assert_eq!(
            v[0],
            Bookmark {
                title: "Docs".into(),
                path: "/home/u/My Docs".into(),
                kept: Kept::Here,
                in_file: true,
            }
        );
        assert_eq!(
            v[1],
            Bookmark {
                title: "data".into(),
                path: "/srv/data".into(),
                kept: Kept::Here,
                in_file: true,
            }
        );
    }

    /// Linux's mount table, its format and its folders.
    #[cfg(target_os = "linux")]
    #[test]
    fn mountinfo_parse() {
        let text = "\
22 1 0:20 / /proc rw,nosuid - proc proc rw
23 1 0:21 /root / rw,noatime shared:1 - btrfs /dev/nvme0n1p2 rw,compress=zstd:3
24 23 0:21 /home /home rw,noatime - btrfs /dev/nvme0n1p2 rw
25 23 0:25 / /nix/store ro,nosuid - btrfs /dev/nvme0n1p2 ro
26 23 0:30 / /run/media/u/my\\040disk rw,relatime - vfat /dev/sdb1 rw
27 23 0:31 / /tmp rw - tmpfs tmpfs rw
28 23 0:32 / /mnt/backup rw - fuse.sshfs user@host:/ rw
";
        let v = parse_mountinfo(text);
        let paths: Vec<String> = v.iter().map(|m| m.path.display().to_string()).collect();
        assert_eq!(paths, ["/", "/home", "/run/media/u/my disk", "/mnt/backup"]);
        assert_eq!(v[0].label.english(), "Root");
        assert!(!v[0].udisks);
        assert_eq!(v[2].label.english(), "my disk");
        assert!(v[2].udisks);
        assert_eq!(v[3].fstype, "fuse.sshfs");
        assert_eq!(v[0].root, Path::new("/root"), "a subvolume");
        assert_eq!(v[2].root, Path::new("/"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn live_mounts_include_root() {
        assert!(mounts().iter().any(|m| m.path == Path::new("/")));
    }

    // Linux's mounts.
    #[cfg(target_os = "linux")]
    #[test]
    fn mount_points_keep_their_own_bytes() {
        let mounts = parse_mountinfo(
            "26 23 0:30 / /run/media/u/Cl\\303\\251\\040A rw - vfat /dev/sdb1 rw\n",
        );
        assert_eq!(mounts[0].path, Path::new("/run/media/u/Clé A"));
        // As the kernel writes it: a byte that is not UTF-8 raw, which
        // must not empty the list.
        let raw: &[u8] = b"22 1 0:30 / / rw - btrfs /dev/root rw\n\
            26 23 0:30 / /mnt/caf\xe9 rw - vfat /dev/sdb1 rw\n";
        let mounts = parse_mountinfo(raw);
        assert_eq!(mounts.len(), 2);
        assert_eq!(
            mounts[1].path.as_os_str().as_encoded_bytes(),
            b"/mnt/caf\xe9"
        );
    }

    /// The machine's udisks (`--run-ignored only`), on loop devices the
    /// user set up (`udisksctl loop-setup -f <image>`), which it mounts,
    /// unlocks and locks without asking a password: a filesystem's
    /// (`SKWIR_UDISKS_LOOP`) mounted and unmounted; an encrypted one's
    /// (`SKWIR_UDISKS_LUKS_LOOP`, its passphrase in
    /// `SKWIR_UDISKS_LUKS_PASSPHRASE`) refused a wrong passphrase, unlocked,
    /// mounted, and unmounted by its mount's source as Eject does, which
    /// locks it again.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs loop devices set up through udisks"]
    fn the_machines_udisks_mounts_unlocks_and_unmounts_loop_devices() {
        let mounted = |point: &Path| mounts().iter().any(|m| m.path == point);
        assert!(super::udisks_present());
        if let Ok(device) = std::env::var("SKWIR_UDISKS_LOOP") {
            let point = super::mount(&device).unwrap();
            assert!(mounted(&point), "{}", point.display());
            super::unmount(&device, std::time::Duration::from_secs(3), &mut || true)
                .unwrap()
                .locked
                .unwrap();
            assert!(!mounted(&point));
        }
        if let Ok(device) = std::env::var("SKWIR_UDISKS_LUKS_LOOP") {
            let passphrase = std::env::var("SKWIR_UDISKS_LUKS_PASSPHRASE").unwrap();
            let refused = super::unlock(&device, "not the passphrase").unwrap_err();
            assert!(super::is_refused(&refused), "{refused:#}");
            let cleartext = super::unlock(&device, &passphrase).unwrap();
            assert!(cleartext.starts_with("/dev/dm-"), "{cleartext}");
            let point = super::mount(&cleartext).unwrap();
            let source = mounts()
                .into_iter()
                .find(|m| m.path == point)
                .map(|m| m.source)
                .unwrap();
            super::unmount(&source, std::time::Duration::from_secs(3), &mut || true)
                .unwrap()
                .locked
                .unwrap();
            assert!(!mounted(&point));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while Path::new(&cleartext).exists() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "{cleartext} not locked"
                );
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }

    /// Windows' drives are the devices, each named with its letter: the
    /// letter alone until a worker asked what the drive says of itself,
    /// then as Windows names it. Asking them all after each was asked alone
    /// keeps the version: nothing moved. Wine's drive says its label and filesystem, and is never
    /// locked (Wine has no BitLocker).
    #[cfg(windows)]
    #[test]
    fn windows_lists_its_drives_and_the_users_folders() {
        let drive_c = || {
            let mounts = super::mounts();
            mounts
                .iter()
                .find(|m| m.path == std::path::Path::new("C:\\"))
                .cloned()
                .unwrap_or_else(|| panic!("{mounts:?}"))
        };
        let unasked = drive_c();
        assert_eq!(unasked.label.english(), "C:");
        assert!(unasked.fstype.is_empty() && !unasked.removable && !unasked.locked);
        // Each drive asked alone, as a first scan asks them, says what
        // asking them all says.
        let version = super::drives_version();
        let new = super::new_drives();
        assert!(!new.is_empty(), "C: never asked");
        for drive in new {
            drive.ask();
        }
        assert!(super::new_drives().is_empty(), "every drive asked");
        let asked = super::drives_version();
        assert_ne!(asked, version, "what C: says was found");
        assert_eq!(super::ask_drives(), asked, "nothing moved");
        let c = drive_c();
        assert!(c.label.english().ends_with("(C:)"), "{}", c.label);
        assert!(!c.fstype.is_empty() && !c.locked, "{c:?}");
        assert!(super::space(&c.path).is_some());
        let dirs = super::user_dirs();
        assert!(
            dirs.iter()
                .any(|d| d.kind == "documents" || d.kind == "desktop"),
            "{dirs:?}"
        );
    }

    /// A folder Finder keeps that Skwir's file holds too is taken out of the
    /// file, and put back there when that is undone; one the file does not
    /// hold is Finder's to change; and bookmarking one Finder keeps changes
    /// nothing.
    #[test]
    fn a_finder_favorite_skwir_bookmarks_too_is_taken_out_of_the_file() {
        use super::{Bookmark, BookmarkEdit, Keepers, Kept, SystemEdit, kept_edit};
        use std::collections::HashSet;
        use std::path::Path;

        let favorite = |path: &str| Bookmark {
            title: path.into(),
            path: path.into(),
            kept: Kept::Finder,
            in_file: false,
        };
        let system = [favorite("/srv/both"), favorite("/srv/finder")];
        let holds_both = |path: &Path| path == Path::new("/srv/both");
        let holds_none = |_: &Path| false;
        let places = HashSet::<std::path::PathBuf>::new;
        let file_edit = |_: &BookmarkEdit| -> anyhow::Result<Option<BookmarkEdit>> {
            panic!("the file is the caller's to edit")
        };
        let (both, none) = (
            Keepers {
                pin: None,
                places: &places,
                file_holds: &holds_both,
                file_edit: &file_edit,
            },
            Keepers {
                pin: None,
                places: &places,
                file_holds: &holds_none,
                file_edit: &file_edit,
            },
        );
        let add = |path: &str, in_file| BookmarkEdit::Add {
            path: path.into(),
            title: None,
            before: None,
            in_file,
            pinned: false,
        };
        let remove = |path: &str| BookmarkEdit::Remove { path: path.into() };
        assert!(matches!(
            kept_edit(&remove("/srv/both"), &system, &both),
            Ok(SystemEdit::File)
        ));
        assert!(matches!(
            kept_edit(&add("/srv/both", true), &system, &none),
            Ok(SystemEdit::File)
        ));
        assert!(kept_edit(&remove("/srv/finder"), &system, &both).is_err());
        assert!(matches!(
            kept_edit(&add("/srv/finder", false), &system, &both),
            Ok(SystemEdit::Done(None))
        ));
        assert!(matches!(
            kept_edit(&add("/srv/new", false), &system, &both),
            Ok(SystemEdit::File)
        ));
    }

    /// Quick Access (Windows): a removal undone puts back what it took and
    /// nothing more. A bookmark Skwir's file alone held comes back to the
    /// file, never pinned; one pinned and filed, to both, named and placed
    /// as it was; one pinned alone, pinned. A new one is pinned, a place's
    /// (Desktop) filed.
    #[test]
    fn undoing_a_removal_puts_back_what_it_took_and_nothing_more() {
        use super::{
            Bookmark, BookmarkEdit, Keepers, Kept, SystemEdit, edit_text, kept_edit,
            parse_bookmarks,
        };
        use std::cell::RefCell;
        use std::collections::HashSet;
        use std::path::{Path, PathBuf};

        // Absolute where the test runs (Wine's too).
        let at = |name: &str| {
            if cfg!(windows) {
                PathBuf::from(format!(r"C:\example\{name}"))
            } else {
                PathBuf::from(format!("/example/{name}"))
            }
        };
        let pins: RefCell<HashSet<PathBuf>> = RefCell::default();
        let file = RefCell::new(String::new());
        let pin = |path: &Path, pin: bool| -> std::io::Result<()> {
            if pin {
                pins.borrow_mut().insert(path.to_owned());
            } else {
                pins.borrow_mut().remove(path);
            }
            Ok(())
        };
        let file_holds = |path: &Path| {
            parse_bookmarks(&file.borrow())
                .iter()
                .any(|b| b.path == path)
        };
        let file_edit = |edit: &BookmarkEdit| -> anyhow::Result<Option<BookmarkEdit>> {
            let changed = edit_text(&file.borrow(), edit);
            Ok(changed.map(|(text, inverse)| {
                *file.borrow_mut() = text;
                inverse
            }))
        };
        let places = || HashSet::from([at("Desktop")]);
        let keepers = Keepers {
            pin: Some(&pin),
            places: &places,
            file_holds: &file_holds,
            file_edit: &file_edit,
        };
        // An edit as `edit_bookmarks` makes it: the list's, else the file's.
        let apply = |edit: &BookmarkEdit| -> BookmarkEdit {
            let system: Vec<Bookmark> = pins
                .borrow()
                .iter()
                .map(|path| Bookmark {
                    title: "pinned".into(),
                    path: path.clone(),
                    kept: Kept::QuickAccess,
                    in_file: false,
                })
                .collect();
            match kept_edit(edit, &system, &keepers).unwrap() {
                SystemEdit::Done(inverse) => inverse,
                SystemEdit::File => file_edit(edit).unwrap(),
            }
            .expect("something changed")
        };
        let state = || {
            let mut pinned: Vec<PathBuf> = pins.borrow().iter().cloned().collect();
            pinned.sort();
            (pinned, file.borrow().clone())
        };
        let remove = |path: &Path| BookmarkEdit::Remove { path: path.into() };
        let old = at("old work");

        // Kept in the file alone (from before Quick Access answered).
        *file.borrow_mut() = format!("{} Old work\n", crate::uri::file_uri(&old));
        let before = state();
        let undo = apply(&remove(&old));
        assert_eq!(state(), (Vec::new(), String::new()));
        apply(&undo);
        assert_eq!(state(), before, "back in the file, never pinned");

        // Pinned and filed: both put back, the file's label kept.
        pins.borrow_mut().insert(old.clone());
        let before = state();
        let undo = apply(&remove(&old));
        assert_eq!(state(), (Vec::new(), String::new()));
        apply(&undo);
        assert_eq!(state(), before, "pinned and filed again, as it was");

        // Pinned alone: pinned again.
        *file.borrow_mut() = String::new();
        let undo = apply(&remove(&old));
        assert_eq!(state(), (Vec::new(), String::new()));
        apply(&undo);
        assert_eq!(state(), (vec![old.clone()], String::new()));

        // New: pinned; a place's: filed.
        let add = |path: &Path| BookmarkEdit::Add {
            path: path.into(),
            title: None,
            before: None,
            in_file: false,
            pinned: false,
        };
        apply(&add(&at("new")));
        assert!(pins.borrow().contains(&at("new")));
        apply(&add(&at("Desktop")));
        assert!(!pins.borrow().contains(&at("Desktop")));
        assert!(file_holds(&at("Desktop")));
    }

    /// The system's own list comes first, a folder it holds left out of the
    /// file's and said to be there too (a Finder favorite Skwir bookmarks as
    /// well, which Remove takes out of the file); and the places the sidebar
    /// lists apart (Quick Access pins Desktop as it ships) are none of its
    /// bookmarks.
    #[test]
    fn the_systems_list_comes_first_and_holds_no_place() {
        use super::{Bookmark, Bookmarked, Kept, RemoteBookmark, merged, not_places};
        use std::collections::HashSet;
        use std::path::PathBuf;

        let system = |path: &str| Bookmark {
            title: format!("system {path}"),
            path: path.into(),
            kept: Kept::Finder,
            in_file: false,
        };
        let own = |path: &str| {
            Bookmarked::Folder(Bookmark {
                title: format!("own {path}"),
                path: path.into(),
                kept: Kept::Here,
                in_file: true,
            })
        };
        let places: HashSet<PathBuf> = [PathBuf::from("/home/u/Desktop")].into();
        let listed = not_places(
            vec![
                system("/home/u/Desktop"),
                system("/srv/a"),
                system("/srv/b"),
            ],
            &places,
        );
        let address = Bookmarked::Address(RemoteBookmark {
            title: "x".into(),
            address: "sftp://host/x".into(),
        });
        let all = merged(listed, vec![own("/srv/b"), address.clone(), own("/srv/c")]);
        assert_eq!(
            all,
            vec![
                Bookmarked::Folder(system("/srv/a")),
                Bookmarked::Folder(Bookmark {
                    in_file: true,
                    ..system("/srv/b")
                }),
                address,
                own("/srv/c"),
            ]
        );
    }

    /// The system's own list (Quick Access, Finder's favorites) is read on
    /// a thread of its own, one read at a time: a read that does not end (a
    /// shell extension, a server) holds no caller, a caller turned off is
    /// told nothing, and the reads asked while one runs are made once, after
    /// it, telling those who asked whether the list changed since.
    #[test]
    fn the_system_list_is_read_apart_never_waited_for() {
        use super::{Bookmark, CancelToken, Kept, SystemList, Told};
        use std::path::PathBuf;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant};

        let (answer, answers) = crossbeam_channel::unbounded::<Option<Vec<Bookmark>>>();
        let reads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let list: &'static SystemList = Box::leak(Box::new(SystemList::new(
            Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                answers.recv().ok().flatten()
            }),
            Duration::from_secs(3600),
        )));
        let pinned = |name: &str| Bookmark {
            title: name.into(),
            path: PathBuf::from(format!("/pinned/{name}")),
            kept: Kept::QuickAccess,
            in_file: false,
        };
        let (told, tellings) = crossbeam_channel::unbounded::<&'static str>();
        // Each its own asker, but where said.
        let tell_as = |asker: &'static str, what: &'static str, cancel: &CancelToken| {
            let told = told.clone();
            Told::new(asker, cancel, move || {
                let _ = told.send(what);
            })
        };
        let tell = |what: &'static str, cancel: &CancelToken| tell_as(what, what, cancel);
        let long = Duration::from_secs(10);
        let on = CancelToken::new();
        // Asked, the read waits for the system; the caller does not.
        let started = Instant::now();
        let first = list.ask(Some(tell("first", &on)));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!list.wait(first, Duration::from_millis(50)));
        assert!(!list.answered());
        // Asked twice meanwhile, one asker turned off: one read more.
        let off = CancelToken::new();
        list.ask(Some(tell("turned off", &off)));
        let third = list.ask(Some(tell("third", &on)));
        off.cancel();
        answer.send(Some(vec![pinned("a")])).unwrap();
        assert!(list.wait(first, long));
        assert_eq!(tellings.recv_timeout(long), Ok("first"));
        assert_eq!(list.list(), Some(vec![pinned("a")]));
        answer.send(Some(vec![pinned("a")])).unwrap();
        assert!(list.wait(third, long));
        assert_eq!(tellings.recv_timeout(long), Ok("third"));
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        // Read again as it was: nothing to tell; changed: told.
        let same = list.ask(Some(tell("same", &on)));
        answer.send(Some(vec![pinned("a")])).unwrap();
        assert!(list.wait(same, long));
        let changed = list.ask(Some(tell("changed", &on)));
        answer.send(Some(vec![pinned("a"), pinned("b")])).unwrap();
        assert!(list.wait(changed, long));
        assert_eq!(tellings.recv_timeout(long), Ok("changed"));
        // A system that answers nothing leaves the list as last read.
        let unanswered = list.ask(None);
        answer.send(None).unwrap();
        assert!(list.wait(unanswered, long));
        assert_eq!(list.list().map(|list| list.len()), Some(2));
        assert!(tellings.try_recv().is_err(), "told what did not change");
        assert_eq!(reads.load(Ordering::SeqCst), 5);
        // One asker asking again while a read runs is told once, by what
        // it asked last, of a change since its first ask.
        let held = list.ask(Some(tell_as("places", "older", &on)));
        list.ask(Some(tell_as("places", "newer", &on)));
        answer.send(Some(vec![pinned("c")])).unwrap();
        assert!(list.wait(held, long));
        answer.send(Some(vec![pinned("c")])).unwrap();
        assert_eq!(tellings.recv_timeout(long), Ok("newer"));
        assert!(
            tellings.recv_timeout(Duration::from_millis(200)).is_err(),
            "told once"
        );
    }

    /// A read of the system's list that hangs (a shell extension) is let
    /// go of once past its deadline: the next ask reads anew, and what the
    /// read let go of answers later is kept out.
    #[test]
    fn a_read_of_the_system_list_that_hangs_is_let_go_of() {
        use super::{Bookmark, Kept, SystemList};
        use std::path::PathBuf;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Duration;

        let (release, hangs) = crossbeam_channel::bounded::<()>(0);
        let reads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let pinned = |name: &str| Bookmark {
            title: name.into(),
            path: PathBuf::from(format!("/pinned/{name}")),
            kept: Kept::QuickAccess,
            in_file: false,
        };
        let late = vec![pinned("late")];
        let list: &'static SystemList = Box::leak(Box::new(SystemList::new(
            Box::new(move || {
                if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                    let _ = hangs.recv();
                    return Some(late.clone());
                }
                Some(vec![pinned("a")])
            }),
            Duration::from_millis(30),
        )));
        let first = list.ask(None);
        assert!(!list.wait(first, Duration::from_millis(200)), "it hangs");
        let second = list.ask(None);
        assert!(list.wait(second, Duration::from_secs(10)), "read anew");
        assert!(list.wait(first, Duration::ZERO));
        assert_eq!(list.list(), Some(vec![pinned("a")]));
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        // The read let go of answers at last: kept out.
        release.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(list.list(), Some(vec![pinned("a")]));
    }
}
