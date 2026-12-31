//! Where this computer's launchers keep their libraries: the folders each
//! writes on each system, looked for on a worker, never searched for. Read
//! only: Skwir writes nothing in them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::launcher::Launcher;

/// The system whose launchers these are: a value, so that each system's
/// folders are tested on every other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Mac,
    Windows,
}

impl System {
    pub const HERE: System = if cfg!(windows) {
        System::Windows
    } else if cfg!(target_os = "macos") {
        System::Mac
    } else {
        System::Linux
    };
}

/// The folders the launchers' own are found from.
#[derive(Clone, Debug)]
pub struct Machine {
    pub system: System,
    pub home: PathBuf,
    /// The user's data and configuration, as the specification of the
    /// desktops of Linux has them.
    pub data: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
    /// Windows' `%APPDATA%`.
    pub roaming: Option<PathBuf>,
    /// Windows' `%ProgramData%`.
    pub shared: Option<PathBuf>,
    /// Where Windows' programs are installed.
    pub programs: Vec<PathBuf>,
}

impl Machine {
    /// This one, for this user; none without a home.
    pub fn here() -> Option<Machine> {
        use skwir_core::xdg::tools;
        let home = skwir_core::os_path::home()?;
        let folder = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|folder| folder.is_absolute())
        };
        Some(Machine {
            system: System::HERE,
            data: tools::data_home().unwrap_or_else(|| home.join(".local/share")),
            config: tools::config_home().unwrap_or_else(|| home.join(".config")),
            cache: tools::cache_home().unwrap_or_else(|| home.join(".cache")),
            roaming: folder("APPDATA"),
            shared: folder("ProgramData"),
            programs: ["ProgramFiles(x86)", "ProgramFiles"]
                .into_iter()
                .filter_map(folder)
                .collect(),
            home,
        })
    }

    /// A computer of `system` whose user's home is `home`, all of its
    /// folders in it: a test's.
    pub fn at(system: System, home: &Path) -> Machine {
        Machine {
            system,
            home: home.to_path_buf(),
            data: home.join(".local/share"),
            config: home.join(".config"),
            cache: home.join(".cache"),
            roaming: Some(home.join("AppData/Roaming")),
            shared: Some(home.join("ProgramData")),
            programs: vec![home.join("Program Files (x86)")],
        }
    }

    /// The libraries there are, each once: a launcher's own folder found
    /// by two names (`~/.steam/steam` leads to its data) is one. Reads: on
    /// a worker.
    pub fn sources(&self) -> Vec<Source> {
        let mut seen = std::collections::HashSet::new();
        self.known()
            .into_iter()
            .filter(Source::is_there)
            .filter(|source| {
                let root = skwir_core::os_path::canonical(&source.root)
                    .unwrap_or_else(|_| source.root.clone());
                seen.insert((source.launcher, root))
            })
            .collect()
    }

    /// Every place a launcher this system may have keeps its library in,
    /// there or not.
    fn known(&self) -> Vec<Source> {
        let mut known = Vec::new();
        let mut add = |launcher, root: PathBuf, way| {
            known.push(Source {
                launcher,
                root,
                way,
                rank: known.len(),
            });
        };
        match self.system {
            System::Linux => {
                let app = |id: &str| self.home.join(".var/app").join(id);
                let native = Way::Native;
                add(Launcher::Steam, self.data.join("Steam"), native);
                add(Launcher::Steam, self.home.join(".steam/steam"), native);
                add(Launcher::Steam, self.home.join(".steam/root"), native);
                let id = "com.valvesoftware.Steam";
                for within in [".local/share/Steam", "data/Steam"] {
                    add(Launcher::Steam, app(id).join(within), Way::Flatpak(id));
                }
                add(
                    Launcher::Steam,
                    self.home.join("snap/steam/common/.local/share/Steam"),
                    Way::Snap("steam"),
                );
                add(Launcher::Heroic, self.config.join("heroic"), native);
                let id = "com.heroicgameslauncher.hgl";
                add(
                    Launcher::Heroic,
                    app(id).join("config/heroic"),
                    Way::Flatpak(id),
                );
                add(Launcher::Lutris, self.data.join("lutris"), native);
                let id = "net.lutris.Lutris";
                add(
                    Launcher::Lutris,
                    app(id).join("data/lutris"),
                    Way::Flatpak(id),
                );
                add(Launcher::Bottles, self.data.join("bottles"), native);
                let id = "com.usebottles.bottles";
                add(
                    Launcher::Bottles,
                    app(id).join("data/bottles"),
                    Way::Flatpak(id),
                );
                add(Launcher::RetroArch, self.config.join("retroarch"), native);
                let id = "org.libretro.RetroArch";
                add(
                    Launcher::RetroArch,
                    app(id).join("config/retroarch"),
                    Way::Flatpak(id),
                );
            }
            System::Mac => {
                let support = self.home.join("Library/Application Support");
                add(Launcher::Steam, support.join("Steam"), Way::Native);
                add(Launcher::Heroic, support.join("heroic"), Way::Native);
                add(
                    Launcher::Epic,
                    support.join("Epic/EpicGamesLauncher/Data/Manifests"),
                    Way::Native,
                );
            }
            System::Windows => {
                for programs in &self.programs {
                    add(Launcher::Steam, programs.join("Steam"), Way::Native);
                }
                if let Some(roaming) = &self.roaming {
                    add(Launcher::Heroic, roaming.join("heroic"), Way::Native);
                }
                if let Some(shared) = &self.shared {
                    add(
                        Launcher::Epic,
                        shared.join("Epic/EpicGamesLauncher/Data/Manifests"),
                        Way::Native,
                    );
                }
            }
        }
        known
    }
}

/// How a launcher is installed, which says how it is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// By the system's packages, or its own installer.
    Native,
    /// As a Flatpak, by its application's id.
    Flatpak(&'static str),
    /// As a snap, by its name.
    Snap(&'static str),
}

/// A launcher's library: where it is, and how the launcher is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub launcher: Launcher,
    pub root: PathBuf,
    pub way: Way,
    /// Its place among those looked for: what two libraries share is the
    /// first one's.
    pub rank: usize,
}

impl Source {
    /// Whether the launcher keeps a library here: the file or the folder
    /// it reads first is there. One installed and never started has none.
    fn is_there(&self) -> bool {
        self.launcher
            .marks()
            .iter()
            .any(|mark| self.root.join(mark).exists())
    }

    /// What starts the launcher: its program, and what comes before its
    /// own arguments. `within` is the program to run inside a Flatpak,
    /// where it is not the application's own.
    pub fn starts(&self, within: Option<&str>) -> (OsString, Vec<OsString>) {
        match self.way {
            Way::Native => (within.unwrap_or(self.launcher.program()).into(), Vec::new()),
            Way::Flatpak(id) => {
                let mut args: Vec<OsString> = vec!["run".into()];
                args.extend(within.map(|within| format!("--command={within}").into()));
                args.push(id.into());
                ("flatpak".into(), args)
            }
            Way::Snap(name) => ("snap".into(), vec!["run".into(), name.into()]),
        }
    }
}
