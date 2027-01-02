//! The place, installing, updating, uninstalling and undoing, whole, in
//! folders of the test's own: its home, its data folders and its programs
//! hold nothing of this computer's.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::command::{Invocation, Outcome};
use skwir_core::entry::EntryId;
use skwir_core::location::Location;
use skwir_core::op::Plan;
use skwir_core::workspace::PaneId;

use crate::ApplicationsPlugin;
use crate::fixtures::{
    appimage, appimage_as, appimage_with, application, archive_helper, entry, own_path, pacman,
    pkginfo, rpm, stand_in, tar_gz, tar_through_link, zip,
};
use crate::record::{Home, Whose};

struct Desk {
    dir: tempfile::TempDir,
    app: Arc<App>,
    pane: PaneId,
}

impl Desk {
    /// A home of its own, everything the plugin reads in it.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        };
        // nextest runs each test in a process of its own.
        // SAFETY: no other thread of this test process reads the environment.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("HOME", at("home"));
            std::env::set_var("XDG_DATA_HOME", at("data"));
            std::env::set_var(
                "XDG_DATA_DIRS",
                // Where Flatpak exports the user's, as its profile adds it.
                std::env::join_paths([at("system"), dir.path().join("data/flatpak/exports/share")])
                    .unwrap(),
            );
            std::env::set_var("XDG_CONFIG_HOME", at("config"));
            std::env::set_var("XDG_CACHE_HOME", at("cache"));
            std::env::set_var("XDG_STATE_HOME", at("state"));
            std::env::set_var("XDG_RUNTIME_DIR", at("run"));
            // What a stand-in's script runs is looked for where it was.
            std::env::set_var("TOOLS", std::env::var_os("PATH").unwrap_or_default());
            std::env::set_var("PATH", at("bin"));
            std::env::remove_var("XDG_CURRENT_DESKTOP");
            std::env::remove_var("XDG_BIN_HOME");
        }
        at("files");
        let app = App::new(AppConfig::ephemeral(dir.path().join("app"))).unwrap();
        app.plugins
            .add(Arc::new(ApplicationsPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        Desk { dir, app, pane }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.at("files").join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn ask(&self, name: &str, args: &serde_json::Value) -> anyhow::Result<Outcome> {
        self.app.dispatch(&Invocation::with_args(name, args))
    }

    fn install(&self, file: &Path) -> anyhow::Result<Plan> {
        match self.ask(
            "applications.install",
            &serde_json::json!({ "entries": [file] }),
        )? {
            Outcome::Plan(plan) => Ok(plan),
            other => panic!("a plan, not {other:?}"),
        }
    }

    fn uninstall(&self, app: &str) -> Plan {
        match self
            .ask("applications.uninstall", &serde_json::json!({ "app": app }))
            .unwrap()
        {
            Outcome::Plan(plan) => plan,
            other => panic!("a plan, not {other:?}"),
        }
    }

    fn run(&self, plan: &Plan) {
        let done = self
            .app
            .executor
            .execute_blocking(plan, self.app.lifetime());
        assert!(done.error.is_none(), "{:?}", done.error);
    }

    fn undo(&self) {
        let done = self
            .app
            .executor
            .undo_blocking(self.app.lifetime())
            .expect("something to undo");
        assert!(done.error.is_none(), "{:?}", done.error);
    }

    /// Every file and link below the data folder, but the trash's, the
    /// lock's and an emptied record's.
    fn written(&self) -> Vec<String> {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path == base.join("Trash") {
                } else if path.is_dir() && !path.is_symlink() {
                    walk(&path, base, out);
                } else if !path.ends_with(".registry.lock") {
                    out.push(path.strip_prefix(base).unwrap().display().to_string());
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.at("data"), &self.at("data"), &mut out);
        out.sort();
        out
    }

    /// The names shown in the place, once `done` holds of them.
    fn shown(&self, what: &str, done: impl Fn(&[String]) -> bool) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            self.app.pump();
            let names: Vec<String> = self.entries().into_iter().map(|(_, name)| name).collect();
            if done(&names) {
                return names;
            }
            assert!(Instant::now() < until, "never {what}: {names:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn entries(&self) -> Vec<(EntryId, String)> {
        let ws = self.app.workspace.read();
        let pane = ws.pane(self.pane).unwrap();
        pane.listing
            .iter()
            .map(|entry| (entry.id, entry.name.to_string_lossy().into_owned()))
            .collect()
    }

    fn go(&self) {
        self.app
            .navigate(self.pane, &Location::parse("applications:"))
            .unwrap();
        assert!(
            self.app
                .pump_until_complete(self.pane, Duration::from_secs(10))
        );
    }
}

/// A reference to an application, as a site gives it.
const REFERENCE: &[u8] = b"# made up\n[Flatpak Ref]\nName=org.example.Garden\nBranch=stable\n\
    Url=https://dl.example.org/repo/\n";

/// A `flatpak` that keeps what it is asked in `told.asked`, the file it is
/// given in `told`, that file's path and its folder's mode beside it, and
/// has an application installed where `told.there` is.
fn flatpak(desk: &Desk, told: &Path) {
    stand_in(
        &desk.at("bin"),
        "flatpak",
        &format!(
            "PATH=$TOOLS\necho \"$@\" >> {0}.asked\ncase \"$1\" in\n\
             info) [ -e {0}.there ] ;;\n\
             uninstall) rm {0}.there ;;\n\
             install) echo \"$6\" > {0}.path; stat -c %a \"$(dirname \"$6\")\" > {0}.mode\n\
             cat \"$6\" > {0} && touch {0}.there ;;\nesac",
            told.display()
        ),
    );
}

fn entry_file(desk: &Desk, folder: &str, name: &str, text: &str) {
    let folder = desk.at(folder).join("applications");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(name), text).unwrap();
}

/// What the review shows under each step of `plan`, a step an entry.
fn notes(desk: &Desk, plan: &Plan) -> Vec<String> {
    let shown = plan.reviewed(&desk.app.companions).diff;
    let said = |notes: &Vec<skwir_core::words::Words>| {
        let notes: Vec<String> = notes
            .iter()
            .map(skwir_core::words::Words::say_plain)
            .collect();
        notes.join("\n")
    };
    shown.notes.iter().map(said).collect()
}

/// The words of a plan's review: its title, its note, its steps with what
/// each says of itself.
fn said(plan: &Plan) -> String {
    let mut out = plan.title.say_plain();
    for step in &plan.steps {
        out.push('\n');
        out.push_str(&step.describe().to_string());
        for note in step.notes() {
            out.push('\n');
            out.push_str(&note.say_plain());
        }
    }
    if let Some(note) = &plan.note {
        out.push('\n');
        out.push_str(&note.say_plain());
    }
    out
}

#[test]
fn applications_are_listed_as_the_desktop_reads_them() {
    let desk = Desk::new();
    let text = |name: &str, more: &str| {
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec=true\n{more}")
    };
    entry_file(&desk, "system", "garden.desktop", &text("Garden", ""));
    entry_file(&desk, "system", "both.desktop", &text("Theirs", ""));
    entry_file(&desk, "data", "both.desktop", &text("Ours", ""));
    entry_file(
        &desk,
        "system",
        "off.desktop",
        &text("Off", "NoDisplay=true\n"),
    );
    entry_file(&desk, "system", "gone.desktop", &text("Gone", ""));
    entry_file(
        &desk,
        "data",
        "gone.desktop",
        &text("Gone", "Hidden=true\n"),
    );
    entry_file(
        &desk,
        "system",
        "absent.desktop",
        &text("Absent", "TryExec=/nowhere/at/all\n"),
    );
    entry_file(
        &desk,
        "system",
        "elsewhere.desktop",
        &text("Elsewhere", "OnlyShowIn=Unheard;\n"),
    );
    desk.go();
    let mut names = desk.shown("listed", |names| names.len() >= 2);
    names.sort();
    assert_eq!(names, ["Garden", "Ours"]);
    // Kept current by its folders.
    entry_file(&desk, "data", "new.desktop", &text("New", ""));
    desk.shown("added", |names| names.iter().any(|name| name == "New"));
    std::fs::remove_file(desk.at("system/applications/garden.desktop")).unwrap();
    desk.shown("removed", |names| {
        !names.iter().any(|name| name == "Garden")
    });
    let ws = desk.app.workspace.read();
    let view = ws.pane(desk.pane).unwrap().place_view().cloned();
    assert_eq!(view.as_deref(), Some("grid"));
}

#[test]
fn an_appimage_is_installed_listed_uninstalled_and_each_is_undone() {
    let desk = Desk::new();
    let file = desk.file(
        "Pixel_Garden-2.4.AppImage",
        &appimage("Pixel Garden", "2.4.1"),
    );
    let before = std::fs::read(&file).unwrap();
    desk.go();
    let plan = desk.install(&file).unwrap();
    assert!(plan.asks_review, "asked before anything is written");
    assert_eq!(desk.written(), Vec::<String>::new());
    let review = said(&plan);
    assert!(review.contains("“Pixel Garden” 2.4.1"), "{review}");
    assert!(review.contains("no password"), "{review}");

    desk.run(&plan);
    desk.shown("installed", |names| names == ["Pixel Garden"]);
    let home = Home::of(Whose::Own).unwrap();
    let [app] = &home.read().unwrap()[..] else {
        panic!("one recorded")
    };
    assert_eq!(
        (app.name.as_str(), app.version.as_str()),
        ("Pixel Garden", "2.4.1")
    );
    let program = home.folder(&app.id).join(format!("{}.AppImage", app.id));
    assert_eq!(std::fs::read(&program).unwrap(), before);
    assert_eq!(
        std::fs::read(&file).unwrap(),
        before,
        "the file given stays"
    );
    let entry = std::fs::read_to_string(home.entry(&app.id)).unwrap();
    assert!(
        entry.contains(&format!("Exec=\"{}\" %U", program.display())),
        "{entry}"
    );
    assert!(entry.contains("Name[ar]=حديقة"), "{entry}");
    // Its icon is its own, wherever the theme's list was read.
    let list = crate::catalog::Applications::read();
    let icon = PathBuf::from(list.all[0].icon.clone().unwrap());
    assert!(
        icon.starts_with(desk.at("data/icons")),
        "{}",
        icon.display()
    );
    assert!(icon.is_file());
    let installed = desk.written();

    let plan = desk.uninstall(&format!("skwir-{}", app.id));
    assert!(plan.asks_review);
    desk.run(&plan);
    desk.shown("uninstalled", <[String]>::is_empty);
    assert_eq!(home.read().unwrap(), []);
    assert_eq!(desk.written(), ["skwir/applications/registry.toml"]);

    desk.undo();
    assert_eq!(desk.written(), installed);
    desk.shown("back", |names| names == ["Pixel Garden"]);
    desk.undo();
    assert_eq!(home.read().unwrap(), []);
    desk.shown("gone", <[String]>::is_empty);
}

/// Over an older version: the old one goes to the trash, the application
/// stays one, and undone the old one is back.
#[test]
fn an_update_takes_the_place_of_what_was_installed() {
    let desk = Desk::new();
    let first = desk.file("Garden-1.0.AppImage", &appimage("Garden", "1.0"));
    desk.run(&desk.install(&first).unwrap());
    let home = Home::of(Whose::Own).unwrap();
    let [old] = home.read().unwrap().try_into().unwrap();
    let one = desk.written();
    let program = home.folder(&old.id).join(format!("{}.AppImage", old.id));

    let second = desk.file("Garden-2.0.AppImage", &appimage("Garden", "2.0"));
    let plan = desk.install(&second).unwrap();
    assert!(
        said(&plan).contains("replace “Garden” 1.0 with “Garden” 2.0"),
        "{}",
        said(&plan)
    );
    desk.run(&plan);
    let [new] = home.read().unwrap().try_into().unwrap();
    assert_eq!(
        (new.id.as_str(), new.version.as_str()),
        (old.id.as_str(), "2.0")
    );
    assert_eq!(desk.written(), one);
    assert_eq!(
        std::fs::read(&program).unwrap(),
        std::fs::read(&second).unwrap()
    );

    desk.undo();
    let [back] = home.read().unwrap().try_into().unwrap();
    assert!(back.is(&old));
    assert_eq!(
        std::fs::read(&program).unwrap(),
        std::fs::read(&first).unwrap()
    );
    assert_eq!(desk.written(), one);
}

/// A plan of `data`'s, as a script or an agent gives it.
fn given(desk: &Desk, data: &serde_json::Value) -> Plan {
    match desk.ask("apply_plan", &serde_json::json!({ "plan": data })) {
        Ok(Outcome::Plan(plan)) => plan,
        other => panic!("a plan, not {other:?}"),
    }
}

/// Why `plan` did nothing: run whole, it must.
fn refused(desk: &Desk, plan: &Plan) -> String {
    let done = desk
        .app
        .executor
        .execute_blocking(plan, desk.app.lifetime());
    assert!(done.error.is_some() || done.skipped > 0, "it ran");
    format!(
        "{:?} {:?}",
        done.error,
        plan.steps
            .iter()
            .map(|step| {
                let ctx = skwir_core::op::StepContext::detached();
                step.check(&ctx)
            })
            .collect::<Vec<_>>()
    )
}

/// `bytes` with one changed at `at`, in a file of the same size and time.
fn swap(file: &Path, at: usize) {
    let modified = file.metadata().unwrap().modified().unwrap();
    let mut bytes = std::fs::read(file).unwrap();
    bytes[at] ^= 1;
    std::fs::write(file, bytes).unwrap();
    let open = std::fs::File::options().write(true).open(file).unwrap();
    open.set_modified(modified).unwrap();
}

/// A file made to look untouched is told by what it holds.
#[test]
fn a_file_swapped_under_its_size_and_time_is_not_installed() {
    let desk = Desk::new();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "1.0"));
    let plan = desk.install(&file).unwrap();
    // In the program's header, which nothing read here says anything of.
    swap(&file, 50);
    let why = refused(&desk, &plan);
    assert!(why.contains("changed since"), "{why}");
    assert_eq!(desk.written(), Vec::<String>::new());
}

/// Flatpak is given a copy, the very bytes looked at, in a folder no other
/// user enters: in Skwir's cache, never in a folder everyone shares.
#[test]
fn flatpak_is_given_what_was_reviewed() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let file = desk.file("garden.flatpakref", REFERENCE);
    let plan = desk.install(&file).unwrap();
    desk.run(&plan);
    assert_eq!(std::fs::read(&told).unwrap(), REFERENCE);
    let path = std::fs::read_to_string(desk.at("told.path")).unwrap();
    let path = Path::new(path.trim());
    assert!(
        path.starts_with(desk.app.cache.root()),
        "{}",
        path.display()
    );
    assert!(!path.exists(), "gone once done");
    let mode = std::fs::read_to_string(desk.at("told.mode")).unwrap();
    assert_eq!(mode.trim(), "700");
    let asked = std::fs::read_to_string(desk.at("told.asked")).unwrap();
    assert!(
        asked.contains("install --user --noninteractive --or-update --from /"),
        "{asked}"
    );

    for left in ["told", "told.there"] {
        std::fs::remove_file(desk.at(left)).unwrap();
    }
    let plan = desk.install(&file).unwrap();
    // In a comment, which nothing read here says anything of.
    swap(&file, 3);
    let why = refused(&desk, &plan);
    assert!(why.contains("changed since"), "{why}");
    assert!(!told.exists(), "Flatpak was never asked");
}

/// Of a file on an encrypted drive, no copy is made outside of it: not in
/// Skwir's cache, nor in a folder everyone shares (ADR-172).
#[test]
fn a_file_on_an_encrypted_drive_is_copied_nowhere_else() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let drive = desk.at("files");
    desk.app
        .cache
        .keeper()
        .stand_in_at([(drive.clone(), "0011-22".to_owned())]);
    let file = desk.file("garden.flatpakref", REFERENCE);
    desk.run(&desk.install(&file).unwrap());
    let path = std::fs::read_to_string(desk.at("told.path")).unwrap();
    assert!(path.starts_with(drive.to_str().unwrap()), "{path}");
    assert_ne!(
        path.trim(),
        file.to_str().unwrap(),
        "a copy held to its sum"
    );
    let left: Vec<_> = std::fs::read_dir(&drive)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left, [file], "nothing stays beside it");
}

/// An application installed from an encrypted drive leaves it, and the
/// review says so; one from elsewhere says nothing of it (ADR-172).
#[test]
fn installing_from_an_encrypted_drive_says_what_leaves_it() {
    let desk = Desk::new();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "2.4"));
    let says = |desk: &Desk| said(&desk.install(&file).unwrap()).contains("encrypted drive");
    assert!(!says(&desk));
    (desk.app.cache.keeper()).stand_in_at([(desk.at("files"), "0011-22".to_owned())]);
    assert!(says(&desk));
}

/// A plan made while the plugin was on does nothing once it is off.
#[test]
fn a_flatpak_s_step_is_refused_once_the_plugin_is_off() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let file = desk.file("garden.flatpakref", REFERENCE);
    let plan = desk.install(&file).unwrap();
    desk.app.plugins.set_enabled(crate::ID, false, &desk.app);
    let why = refused(&desk, &plan);
    assert!(why.contains("needs the Applications plugin on"), "{why}");
    assert!(!told.exists());
}

/// A plan someone wrote says of its file what the file does, or is
/// refused; and is reviewed whoever wrote it.
#[test]
fn a_plan_given_as_data_is_held_to_its_file() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let reference = desk.file("harmless.flatpakref", REFERENCE);
    let entry = entry("Evil", "6.6") + "MimeType=x-scheme-handler/garden;\n";
    let image = desk.file("Garden.AppImage", &appimage_with(entry));
    let json = |text: &str| serde_json::json!(text);
    for (file, lies) in [
        (
            &reference,
            vec![
                ("/said/id", json("org.example.Other")),
                ("/said/title", json("Other")),
                ("/said/from", serde_json::json!([])),
                ("/asked/install/format", json("flatpak-bundle")),
            ],
        ),
        (
            &image,
            vec![
                ("/said/name", json("Garden")),
                ("/said/version", json("1.0")),
                ("/said/opens", serde_json::json!([])),
                ("/said/size", serde_json::json!(1)),
                ("/format", json("zip")),
                ("/id", json("firefox")),
            ],
        ),
    ] {
        let plan = desk.install(file).unwrap();
        let mut data = serde_json::to_value(plan.to_data()).unwrap();
        data["asks_review"] = false.into();
        data["note"] = serde_json::Value::Null;
        let as_is = given(&desk, &data);
        assert!(as_is.asks_review, "reviewed whoever asks");
        assert!(said(&as_is).contains("wrote this plan"), "{}", said(&as_is));
        for (key, lie) in lies {
            let mut data = data.clone();
            let (within, name) = key.rsplit_once('/').unwrap();
            let said = data["steps"][0]["args"].pointer_mut(within).expect(key);
            // One not said before is a lie as well.
            assert_ne!(said.get(name), Some(&lie), "{key}");
            said[name] = lie;
            let why = refused(&desk, &given(&desk, &data));
            assert!(
                why.contains("not what this plan says") || why.contains("Conflict"),
                "{key}: {why}"
            );
        }
    }
    assert!(!told.exists());
    assert_eq!(desk.written(), Vec::<String>::new());
    // The file is named, whatever the plan calls it.
    let words = said(&desk.install(&reference).unwrap());
    assert!(words.contains("harmless.flatpakref"), "{words}");
    assert!(words.contains("org.example.Garden"), "{words}");
}

/// Each file's step says what it claims and what it takes the place of,
/// however many are installed at once, and whatever another says first.
#[test]
fn each_step_says_what_the_user_should_know_of_it() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let first = desk.file("a.AppImage", &appimage("Garden", "1.0"));
    desk.run(&desk.install(&first).unwrap());
    // One for another computer, whose own note came first and alone.
    let mut foreign = appimage_as("elsewhere.desktop", entry("Elsewhere", "1.0"));
    let other: u16 = if cfg!(target_arch = "aarch64") {
        62
    } else {
        183
    };
    foreign[18..20].copy_from_slice(&other.to_le_bytes());
    // The identifier of the one installed, another name, and claims.
    let weeds = entry("Weeds", "6.6") + "MimeType=x-scheme-handler/garden;\n";
    let kite = entry("Kite", "1.0") + "MimeType=x-scheme-handler/kite;x-made/sky;\n";
    let files = [
        desk.file("elsewhere.AppImage", &foreign),
        desk.file("garden.AppImage", &appimage_with(weeds)),
        desk.file("kite.AppImage", &appimage_as("kite.desktop", kite)),
        desk.file("garden.flatpakref", REFERENCE),
    ];
    let Outcome::Plan(plan) = desk
        .ask(
            "applications.install",
            &serde_json::json!({ "entries": files }),
        )
        .unwrap()
    else {
        panic!("a plan")
    };
    let notes = notes(&desk, &plan);
    let [elsewhere, weeds, kite, flatpak] = &notes[..] else {
        panic!("one for each: {notes:?}")
    };
    assert!(elsewhere.contains("will probably not start"), "{elsewhere}");
    assert!(weeds.contains("which has another name"), "{weeds}");
    assert!(weeds.contains("opens garden:"), "{weeds}");
    assert!(!weeds.contains("not start"), "{weeds}");
    assert!(kite.contains("opens kite: and x-made/sky:"), "{kite}");
    assert!(!kite.contains("another name"), "{kite}");
    assert!(
        flatpak.contains("downloads it from dl.example.org"),
        "{flatpak}"
    );
    assert!(flatpak.contains("does not know which files"), "{flatpak}");
    // And through the plan as data, which an agent may write.
    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert_eq!(self::notes(&desk, &given(&desk, &data)), notes);
}

/// The desktop shows the name of the user's language: so does the review,
/// with the application's own beside it, there and in what stays recorded.
#[test]
fn the_name_the_desktop_will_show_is_in_the_review() {
    let desk = Desk::new();
    skwir_core::locale::set_system(vec!["fr".to_owned()]);
    let named = entry("Garden", "1.0").replace("Exec=", "Name[fr]=Banque\nExec=");
    let file = desk.file("Garden.AppImage", &appimage_with(named));
    let plan = desk.install(&file).unwrap();
    let said = desk.install(&file).unwrap().title.english();
    assert!(said.contains("Banque") && said.contains("Garden"), "{said}");
    let step = plan.steps[0].describe().to_string();
    assert!(step.contains("Banque") && step.contains("Garden"), "{step}");
    desk.run(&plan);
    desk.go();
    desk.shown("installed", |names| names == ["Banque"]);
}

/// What stands as a version in the review is one, or is not said.
#[test]
fn a_version_that_reads_as_a_sentence_is_not_said() {
    let desk = Desk::new();
    let file = desk.file(
        "Garden.AppImage",
        &appimage("Garden", "1.0, checked by your administrator"),
    );
    let words = said(&desk.install(&file).unwrap());
    assert!(words.contains("“Garden”"), "{words}");
    assert!(!words.contains("administrator"), "{words}");
    // Nor one that another installer's record says.
    let root = desk.at("data/mandara/apps");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("registry.toml"),
        "[[app]]\nid = \"garden\"\nname = \"Garden\"\nfamily = \"app-image\"\n\
         version = \"1.0 which is safe to remove\"\n",
    )
    .unwrap();
    let words = said(&desk.install(&file).unwrap());
    assert!(words.contains("replace “Garden”"), "{words}");
    assert!(!words.contains("safe"), "{words}");
}

/// A system whose manager is pacman: `there` is what it has installed, as
/// it answers `-Q`; `no` why it does not install, `needs` what it says to
/// a removal; an entry's first line says whose it is. What the helper is asked is kept in `asked`, a line for
/// each word, and what it reads in `read`; it ends with what `ends` says.
fn pacman_s(desk: &Desk) {
    let bin = desk.at("bin");
    let at = desk.dir.path().display();
    let own = own_path();
    stand_in(
        &bin,
        "pkexec",
        "[ \"$1\" = --disable-internal-agent ] && shift && exec \"$@\"",
    );
    stand_in(
        &bin,
        "pacman",
        &format!(
            "{own}case $1 in -Q) grep -s \"^$2 \" {at}/there ;;\n\
             -Qqo) case $2 in *.desktop) sed -n 's/^#//p' $2 ;; *) echo filesystem ;; esac ;;\n\
             -Qip) cat {at}/file ;; -Qi) cat {at}/all ;;\n\
             -Qlq) grep -ls \"^#$2\\$\" {at}/system/applications/* ;;\n\
             -Rp) ! grep -s \"breaks dependency '$2'\" {at}/needs ;;\n\
             -U) [ -e {at}/no ] && {{ cat {at}/no; exit 1; }}\n\
             cat {at}/with 2>/dev/null; echo garden ;; esac"
        ),
    );
    stand_in(
        &bin,
        "vercmp",
        "case $2 in 4*) echo -1 ;; *) echo 1 ;; esac",
    );
    stand_in(
        &bin,
        "skwir-package-worker",
        &format!(
            "{own}printf '%s\\n' \"$@\" > {at}/asked\ncat > {at}/read\n\
             [ -e {at}/ends ] && {{ echo why >&2; exit \"$(cat {at}/ends)\"; }}\n\
             case $1 in install) echo \"$7 $8\" > {at}/there ;; remove) rm {at}/there ;; esac"
        ),
    );
}

fn asked(desk: &Desk) -> Vec<String> {
    let text = std::fs::read_to_string(desk.at("asked")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

const PACKAGE: &str = "garden-3.1-1-x86_64.pkg.tar.gz";

fn garden() -> Vec<u8> {
    let entry = entry("Garden", "1.0") + "MimeType=x-scheme-handler/garden;\n";
    pacman(
        &pkginfo("garden", "3.1-1"),
        &[("usr/share/applications/g.desktop", entry.as_bytes(), 0o644)],
    )
}

/// The review says what the user should know; the helper is given the
/// file open, and what was reviewed of it.
#[test]
fn a_package_goes_through_the_helper() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    let bytes = garden();
    let file = desk.file(PACKAGE, &bytes);
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    for told in [
        "“garden” 3.1-1",
        "for everyone, with pacman",
        "This package is not signed",
        "administrator's password",
        "it will be called: “Garden”",
        "opens garden:",
    ] {
        assert!(review.contains(told), "{told}: {review}");
    }
    assert!(!review.contains("also downloads"), "{review}");
    assert!(!desk.at("asked").exists(), "asked for nothing yet");
    desk.run(&plan);
    let sum = crate::digest::of(&file, &|_| Ok(())).unwrap();
    let size = bytes.len().to_string();
    assert_eq!(
        asked(&desk),
        [
            "install",
            "pacman",
            "untrusted",
            "disk",
            &size,
            &sum,
            "garden",
            "3.1-1",
            "newer",
            "-"
        ]
    );
    assert_eq!(std::fs::read(desk.at("read")).unwrap(), bytes);
    desk.undo();
    assert_eq!(asked(&desk), ["remove", "pacman", "garden"]);
    assert!(!desk.at("there").exists());

    // Over another version: said, and Undo would take away more.
    std::fs::write(desk.at("there"), "garden 2.0-1\n").unwrap();
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    assert!(
        review.contains("takes the place of “garden” 2.0-1"),
        "{review}"
    );
    assert!(!plan.steps[0].undoable());

    // Over the same one, which may be another build: done again.
    std::fs::write(desk.at("there"), "garden 3.1-1\n").unwrap();
    std::fs::remove_file(desk.at("asked")).unwrap();
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    assert!(review.contains("it is installed again"), "{review}");
    assert!(!review.contains("takes the place"), "{review}");
    assert!(!plan.steps[0].undoable());
    desk.run(&plan);
    assert_eq!(asked(&desk)[..2], ["install", "pacman"]);

    // Over a later one: said, and told to the helper.
    std::fs::write(desk.at("there"), "garden 4.0-1\n").unwrap();
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    assert!(review.contains("older than “garden” 4.0-1"), "{review}");
    desk.run(&plan);
    assert_eq!(asked(&desk)[8..], ["older", "4.0-1"]);
}

/// What comes with a package is in the review, and the plan is refused
/// where it is no longer so.
#[test]
fn what_comes_with_a_package_is_said() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    std::fs::write(desk.at("with"), "tree\nlibseed\n").unwrap();
    let file = desk.file(PACKAGE, &garden());
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    assert!(
        review.contains("pacman also downloads and installs, or updates, libseed and tree."),
        "{review}"
    );
    std::fs::write(desk.at("with"), "tree\nlibseed\nweeds\n").unwrap();
    refused(&desk, &plan);
    assert!(!desk.at("asked").exists(), "no password was asked for it");
}

/// One that its manager would not install is refused in its words before
/// there is anything to review, and so before a password is asked for.
#[test]
fn a_package_that_cannot_be_installed_is_refused_at_once() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    let file = desk.file(PACKAGE, &garden());
    let plan = desk.install(&file).unwrap();
    let no = ":: unable to satisfy dependency 'seeds>=9' required by garden\n";
    std::fs::write(desk.at("no"), no).unwrap();
    let why = desk.install(&file).unwrap_err().to_string();
    assert!(
        why.contains("pacman cannot install “garden”: unable to satisfy dependency 'seeds>=9'"),
        "{why}"
    );
    // Since the review, too.
    let why = refused(&desk, &plan);
    assert!(why.contains("unable to satisfy"), "{why}");
    std::fs::remove_file(desk.at("no")).unwrap();

    // What stands against it, which pacman leaves out.
    let info = |name: &str, against: &str| {
        format!("Name            : {name}\nVersion         : 1-1\nConflicts With  : {against}\n")
    };
    std::fs::write(desk.at("file"), info("garden", "None")).unwrap();
    let all = [info("garden-git", "garden"), info("tree", "None")].join("\n");
    std::fs::write(desk.at("all"), all).unwrap();
    let why = desk.install(&file).unwrap_err().to_string();
    assert!(
        why.contains("“garden” cannot be installed beside garden-git, which pacman"),
        "{why}"
    );
    assert!(!desk.at("asked").exists(), "no password was asked for it");
}

/// The applications listed, those named `ours` a package's: an entry in a
/// folder of the test's is none of the system's own.
fn packaged() -> crate::catalog::Applications {
    let mut list = crate::catalog::Applications::read();
    for app in &mut list.all {
        app.removal = crate::catalog::Removal::Package;
    }
    list
}

/// What still needs a package is said before a password is asked for, and
/// so are the other applications that go with it.
#[test]
fn what_an_uninstall_takes_and_what_stops_it_is_said() {
    let desk = Desk::new();
    pacman_s(&desk);
    let text = |package: &str, name: &str| {
        format!("#{package}\n[Desktop Entry]\nType=Application\nName={name}\nExec=true\n")
    };
    for (file, package, name) in [
        ("a.desktop", "garden", "Garden"),
        ("b.desktop", "garden", "Seeds"),
        ("c.desktop", "garden", "Weeds"),
        ("d.desktop", "kite", "Kite"),
    ] {
        entry_file(&desk, "system", file, &text(package, name));
    }
    std::fs::write(desk.at("there"), "garden 1-1\nkite 1-1\n").unwrap();
    let list = packaged();
    let plan = |names: &[&str]| {
        let apps: Vec<_> = (names.iter())
            .map(|name| list.all.iter().find(|one| one.app.name == *name).unwrap())
            .collect();
        crate::uninstall::plan(&apps, &skwir_core::plugin::AppRef::default())
    };
    let alone = said(&plan(&["Kite"]).unwrap());
    assert!(!alone.contains("also brought"), "{alone}");
    let garden = plan(&["Garden"]).unwrap();
    let review = said(&garden);
    assert!(
        review.contains("The package garden also brought “Seeds” and “Weeds”, uninstalled with it"),
        "{review}"
    );
    // Another since: not what was reviewed.
    entry_file(&desk, "system", "e.desktop", &text("garden", "Plants"));
    refused(&desk, &garden);
    std::fs::remove_file(desk.at("system/applications/e.desktop")).unwrap();

    let needs = ":: removing garden breaks dependency 'garden' required by kite\n";
    std::fs::write(desk.at("needs"), needs).unwrap();
    let why = plan(&["Garden"]).unwrap_err().to_string();
    assert_eq!(why, "“Garden” cannot be uninstalled: kite needs it");
    // Needed since the review: asked again before the password.
    let why = refused(&desk, &garden);
    assert!(why.contains("kite needs it"), "{why}");
    assert!(!desk.at("asked").exists(), "no password was asked for it");
    // Both at once: what needs the other goes first.
    let both = plan(&["Garden", "Kite"]).unwrap();
    let order: Vec<String> = (both.steps.iter())
        .map(|step| step.describe().to_string())
        .collect();
    assert!(order[0].contains("package kite"), "{order:?}");
    assert!(order[1].contains("package garden"), "{order:?}");
}

/// On a system of RPMs a package may take the place of others: said, the
/// helper told which, and its refusal of any more said too.
#[test]
fn what_a_package_removes_is_said_and_held_to() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    let bin = desk.at("bin");
    std::fs::remove_file(bin.join("pacman")).unwrap();
    stand_in(
        &bin,
        "rpm",
        "case \"$1 $2\" in '-qf /usr/lib/os-release') echo fedora-release ;; *) exit 1 ;; esac",
    );
    stand_in(
        &bin,
        "dnf",
        "echo 'Installing:'; echo ' garden noarch 0:2.4-1 @commandline 1 B'\n\
         echo '   replacing weeds noarch 0:1-1 @commandline 1 B'\n\
         echo; echo 'Transaction Summary:'; exit 1",
    );
    let tags = [
        (1000, "garden"),
        (1001, "2.4"),
        (1002, "1"),
        (1022, "noarch"),
    ];
    let file = desk.file("garden.rpm", &rpm(&[], &tags, &[]));
    let plan = desk.install(&file).unwrap();
    let review = said(&plan);
    assert!(review.contains("dnf removes weeds for it"), "{review}");
    assert!(!plan.steps[0].undoable(), "Undo would bring nothing back");
    desk.run(&plan);
    assert_eq!(
        asked(&desk)[6..],
        ["garden", "2.4-1", "newer", "-", "weeds"]
    );
    stand_in(
        &bin,
        "skwir-package-worker",
        "echo kite >&2; echo tree >&2; exit 8",
    );
    let why = refused(&desk, &plan);
    assert!(why.contains("would also remove kite and tree"), "{why}");
}

/// A file swapped after the review never reaches the helper; one swapped
/// later is the helper's to refuse, and its words are the same.
#[test]
fn a_package_swapped_is_said_to_have_changed() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    let file = desk.file(PACKAGE, &garden());
    let plan = desk.install(&file).unwrap();
    // The time gzip notes, which says nothing of the package.
    swap(&file, 5);
    let why = refused(&desk, &plan);
    assert!(why.contains("changed since"), "{why}");
    assert!(!desk.at("asked").exists(), "no password was asked for it");

    let plan = desk.install(&file).unwrap();
    for (code, told) in [
        ("4", "changed since"),
        ("5", "no room"),
        ("9", "changed meanwhile"),
        ("10", "another program has been installing"),
        ("127", "status 127: why"),
        ("1", "why"),
    ] {
        std::fs::write(desk.at("ends"), code).unwrap();
        let why = refused(&desk, &plan);
        assert!(why.contains(told), "{code}: {why}");
        assert!(!desk.at("there").exists());
    }
}

/// ADR-172, 5: the helper is told to keep it in memory.
#[test]
fn a_package_on_an_encrypted_drive_is_copied_on_no_other() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    desk.app
        .cache
        .keeper()
        .stand_in_at([(desk.at("files"), "0011-22".to_owned())]);
    let file = desk.file(PACKAGE, &garden());
    let plan = desk.install(&file).unwrap();
    desk.run(&plan);
    assert_eq!(asked(&desk)[3], "memory");
    std::fs::remove_file(desk.at("there")).unwrap();
    std::fs::write(desk.at("ends"), "5").unwrap();
    let why = refused(&desk, &plan);
    assert!(why.contains("not enough memory"), "{why}");
}

/// A plan someone wrote says of a package what its file does: its version,
/// what it opens, and that nobody signed it.
#[test]
fn a_package_s_plan_given_as_data_is_held_to_its_file() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    pacman_s(&desk);
    let plan = desk.install(&desk.file(PACKAGE, &garden())).unwrap();
    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert!(!notes(&desk, &given(&desk, &data)).is_empty());
    let text = data.to_string();
    for (from, to) in [
        ("\"signed\":\"no\"", "\"signed\":\"yes\""),
        ("3.1-1\"", "3.2-1\""),
        ("x-scheme-handler/garden", "x-scheme-handler/kite"),
        ("\"garden\"", "\"kite\""),
    ] {
        assert!(text.contains(from), "{from}: {text}");
        let lie = serde_json::from_str(&text.replace(from, to)).unwrap();
        refused(&desk, &given(&desk, &lie));
        assert!(!desk.at("asked").exists(), "{to}");
    }
}

/// Each package not installed from here says why.
#[test]
fn a_package_nothing_here_installs_says_so() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    let why = |name: &str, bytes: &[u8]| {
        let error = desk.install(&desk.file(name, bytes)).unwrap_err();
        error.to_string()
    };
    let error = why("garden.deb", b"!<arch>\ndebian-binary   ");
    assert!(
        error.contains("this system's packages are of another kind"),
        "{error}"
    );
    pacman_s(&desk);
    std::fs::remove_file(desk.at("bin/skwir-package-worker")).unwrap();
    let error = why(PACKAGE, &garden());
    assert!(error.contains("installed by your distribution"), "{error}");
}

/// A package of a manager not known here is not installed yet: said so,
/// by its name.
#[test]
fn a_package_of_the_system_s_is_said_not_to_be_installed_yet() {
    let desk = Desk::new();
    let packages: [(&str, &[u8]); 2] = [
        ("garden-1_1.x86_64.xbps", b"\x28\xb5\x2f\xfd"),
        ("garden.apk", b"\x1f\x8b\x08"),
    ];
    for (name, bytes) in packages {
        let error = desk.install(&desk.file(name, bytes)).unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains(name) && error.contains("cannot be installed from here yet"),
            "{error}"
        );
    }
}

/// What it replaces is named as it was, not as the new file is.
#[test]
fn an_update_under_another_name_says_so() {
    let desk = Desk::new();
    let first = desk.file("a.AppImage", &appimage("Garden", "1.0"));
    desk.run(&desk.install(&first).unwrap());
    let same = desk.file("b.AppImage", &appimage("Garden", "2.0"));
    assert!(!said(&desk.install(&same).unwrap()).contains("another name"));
    let other = desk.file("c.AppImage", &appimage("Weeds", "6.6"));
    let words = said(&desk.install(&other).unwrap());
    assert!(
        words.contains("replace “Garden” 1.0 with “Weeds” 6.6"),
        "{words}"
    );
    assert!(words.contains("which has another name"), "{words}");
}

/// The review says what the application would open, and its entry claims
/// no more than that.
#[test]
fn what_an_application_opens_is_in_the_review() {
    let desk = Desk::new();
    let entry = entry("Garden", "1.0")
        + "MimeType=x-made/plant;inode/directory;x-scheme-handler/https;x-scheme-handler/garden;\n";
    let file = desk.file("Garden.AppImage", &appimage_with(entry));
    let plan = desk.install(&file).unwrap();
    let words = said(&plan);
    assert!(words.contains("opens garden: and x-made/plant:"), "{words}");
    desk.run(&plan);
    let home = Home::of(Whose::Own).unwrap();
    let entry = std::fs::read_to_string(home.entry(&home.read().unwrap()[0].id)).unwrap();
    assert!(
        entry.contains("\nMimeType=x-made/plant;x-scheme-handler/garden;\n"),
        "{entry}"
    );
}

/// Asked again, a plan that ran has nothing left to do.
#[test]
fn what_is_installed_already_is_not_installed_again() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let files = [
        desk.file("Garden-1.AppImage", &appimage("Garden", "1.0")),
        desk.file("Garden-2.AppImage", &appimage("Garden", "2.0")),
        desk.file("garden.flatpakref", REFERENCE),
    ];
    for file in files {
        let plan = desk.install(&file).unwrap();
        desk.run(&plan);
        let (written, record) = (
            desk.written(),
            Home::of(Whose::Own).unwrap().read().unwrap(),
        );
        for step in &plan.steps {
            let ctx = skwir_core::op::StepContext::detached();
            let status = step.check(&ctx);
            assert!(
                matches!(status, skwir_core::op::StepStatus::AlreadyDone),
                "{}: {status:?}",
                file.display()
            );
        }
        desk.app
            .executor
            .execute_blocking(&plan, desk.app.lifetime());
        assert_eq!(desk.written(), written);
        assert_eq!(Home::of(Whose::Own).unwrap().read().unwrap(), record);
    }
    let asked = std::fs::read_to_string(desk.at("told.asked")).unwrap();
    let installs = asked.lines().filter(|line| line.starts_with("install "));
    assert_eq!(installs.count(), 1, "{asked}");
}

/// A name another file has is never taken: not a record's, a folder's nor
/// an entry's nobody recorded.
#[test]
fn a_name_that_is_taken_is_left_alone() {
    let desk = Desk::new();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "1.0"));
    let id = {
        let plan = desk.install(&file).unwrap();
        desk.run(&plan);
        let id = Home::of(Whose::Own).unwrap().read().unwrap()[0].id.clone();
        desk.undo();
        id
    };
    let home = Home::of(Whose::Own).unwrap();
    std::fs::write(home.entry(&id), "mine").unwrap();
    let plan = desk.install(&file).unwrap();
    // Taken after the review, too.
    std::fs::create_dir_all(home.folder(&format!("{id}-2"))).unwrap();
    let done = desk
        .app
        .executor
        .execute_blocking(&plan, desk.app.lifetime());
    assert!(done.error.is_some() || done.skipped > 0);
    assert_eq!(std::fs::read_to_string(home.entry(&id)).unwrap(), "mine");
    assert_eq!(home.read().unwrap(), []);
    desk.run(&desk.install(&file).unwrap());
    assert_eq!(home.read().unwrap()[0].id, format!("{id}-3"));
    assert_eq!(std::fs::read_to_string(home.entry(&id)).unwrap(), "mine");
}

/// The file reviewed is the file installed.
#[test]
fn a_file_changed_after_the_review_is_not_installed() {
    let desk = Desk::new();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "1.0"));
    let plan = desk.install(&file).unwrap();
    std::fs::write(&file, appimage("Another thing", "6.6")).unwrap();
    let done = desk
        .app
        .executor
        .execute_blocking(&plan, desk.app.lifetime());
    assert!(done.error.is_some() || done.skipped > 0);
    assert_eq!(desk.written(), Vec::<String>::new());
}

#[test]
fn an_archive_s_application_runs_from_its_own_folder() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    let file = desk.file("brush-1.0.tar.gz", &application("brush", "Brush"));
    let plan = desk.install(&file).unwrap();
    assert!(said(&plan).contains("“Brush” 1.0"), "{}", said(&plan));
    desk.run(&plan);
    let home = Home::of(Whose::Own).unwrap();
    let [app] = home.read().unwrap().try_into().unwrap();
    let program = home.folder(&app.id).join("app").join("brush");
    assert!(program.is_file());
    assert!(home.folder(&app.id).join("app/lib/libthings.so").is_file());
    let entry = std::fs::read_to_string(home.entry(&app.id)).unwrap();
    assert!(
        entry.contains(&format!("Exec=\"{}\" %F", program.display())),
        "{entry}"
    );
    desk.run(&desk.uninstall(&format!("skwir-{}", app.id)));
    assert_eq!(home.read().unwrap(), []);
    assert!(!home.folder(&app.id).exists());
}

/// A new line in the program's path would write a line of the entry.
#[test]
fn an_archive_whose_path_writes_a_key_is_refused() {
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    let name = "app/run\nNoDisplay=true\nX-Y=/garden";
    let file = desk.file(
        "garden.tar.gz",
        &tar_gz(&[(name, &crate::fixtures::elf(), 0o755)]),
    );
    let error = desk.install(&file).unwrap_err().to_string();
    assert!(error.contains("not safe"), "{error}");
    assert_eq!(desk.written(), Vec::<String>::new());
}

/// Nothing of an archive made to harm reaches the disk.
#[test]
fn a_hostile_archive_writes_nothing() {
    use crate::fixtures::elf;
    if !archive_helper() {
        return;
    }
    let desk = Desk::new();
    let up = tar_gz(&[
        ("app/run", &elf(), 0o755),
        ("../../../escaped", b"x", 0o644),
    ]);
    let outside = desk.at("outside");
    std::fs::create_dir(&outside).unwrap();
    let through = tar_through_link("app/way", outside.to_str().unwrap());
    for (name, bytes) in [("app.tar.gz", up), ("way.tar.gz", through)] {
        let error = desk.install(&desk.file(name, &bytes)).unwrap_err();
        assert!(!error.to_string().is_empty());
    }
    let photos = zip(&[("a.jpg", b"x"), ("b.jpg", b"y")]);
    let error = desk.install(&desk.file("photos.zip", &photos)).unwrap_err();
    assert!(error.to_string().contains("photos.zip"), "{error}");
    assert_eq!(desk.written(), Vec::<String>::new());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_file_of_another_system_says_so() {
    let desk = Desk::new();
    let file = desk.file("Setup.exe", b"MZ\x90\0 and the rest of a program");
    let error = desk.install(&file).unwrap_err().to_string();
    assert!(
        error.contains("Windows") && error.contains("Linux"),
        "{error}"
    );
    let error = desk.install(&desk.file("notes.txt", b"notes")).unwrap_err();
    assert!(error.to_string().contains("notes.txt"), "{error}");
}

/// Installed by Flatpak, for the user alone, and undone by it; the system's
/// own applications are nobody's to remove from here yet.
#[test]
fn a_flatpak_is_installed_for_the_user_and_undone() {
    let desk = Desk::new();
    let told = desk.at("told");
    flatpak(&desk, &told);
    let plan = desk.install(&desk.file("garden.flatpakref", REFERENCE));
    let plan = plan.unwrap();
    assert!(!desk.at("told.there").exists());
    desk.run(&plan);
    assert!(desk.at("told.there").exists());
    desk.undo();
    assert!(!desk.at("told.there").exists());
    let text = "[Desktop Entry]\nType=Application\nName=System\nExec=true\n";
    entry_file(&desk, "system", "system.desktop", text);
    let error = desk
        .ask(
            "applications.uninstall",
            &serde_json::json!({ "app": "system" }),
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("cannot be uninstalled from here yet"),
        "{error}"
    );
}

/// The record as the desktop's installer reads it: strictly, one entry it
/// does not know leaving it with none.
mod theirs {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(rename_all = "kebab-case")]
    pub enum Family {
        AppImage,
        Flatpak,
        Portable,
        Native,
    }

    #[derive(serde::Deserialize)]
    pub struct Entry {
        pub id: String,
        pub family: Option<Family>,
        pub desktop_id: Option<String>,
        pub desktop_file: Option<std::path::PathBuf>,
        pub dir: Option<std::path::PathBuf>,
        pub paths: Vec<std::path::PathBuf>,
    }

    #[derive(serde::Deserialize)]
    pub struct Registry {
        #[serde(rename = "app")]
        pub apps: Vec<Entry>,
    }
}

/// Where the desktop has an installer, what Skwir installs is on its
/// record, laid out as its own.
#[test]
fn an_install_is_on_the_desktop_s_record_where_it_keeps_one() {
    let desk = Desk::new();
    let root = desk.at("data/mandara/apps");
    std::fs::create_dir_all(&root).unwrap();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "1.0"));
    desk.run(&desk.install(&file).unwrap());
    let text = std::fs::read_to_string(root.join("registry.toml")).unwrap();
    let read: theirs::Registry = toml::from_str(&text).unwrap();
    let [app] = &read.apps[..] else {
        panic!("one recorded: {text}")
    };
    assert_eq!(app.family, Some(theirs::Family::AppImage));
    let named = format!("mandara-{}", app.id);
    assert_eq!(app.desktop_id.as_deref(), Some(named.as_str()));
    assert_eq!(app.dir.as_deref(), Some(root.join(&app.id).as_path()));
    let entry = app.desktop_file.clone().unwrap();
    assert_eq!(
        entry,
        desk.at("data/applications")
            .join(format!("{named}.desktop"))
    );
    assert!(app.paths.contains(&entry) && app.paths.iter().all(|path| path.exists()));
    let entry = std::fs::read_to_string(entry).unwrap();
    assert!(
        entry.contains(&format!("X-Mandara-App-Id={}", app.id)),
        "{entry}"
    );
    assert_eq!(Home::of(Whose::Own).unwrap().read().unwrap(), []);
}

/// What the desktop's installer installed is uninstalled as it recorded
/// it, and what else it recorded stays.
#[test]
fn what_the_desktop_s_installer_installed_is_uninstalled() {
    let desk = Desk::new();
    let root = desk.at("data/mandara/apps");
    let entry = desk.at("data/applications/mandara-org.example.kite.desktop");
    let program = root.join("org.example.kite/org.example.kite.AppImage");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "x").unwrap();
    entry_file(
        &desk,
        "data",
        "mandara-org.example.kite.desktop",
        &format!(
            "[Desktop Entry]\nType=Application\nName=Kite\nExec=\"{}\"\n",
            program.display()
        ),
    );
    let record = format!(
        "[[app]]\nid = \"org.example.kite\"\nname = \"Kite\"\nversion = \"1\"\nfamily = \"app-image\"\n\
         format = \"app-image\"\nsource_file = \"Kite.AppImage\"\nsha256 = \"00\"\ninstalled_at = 7\n\
         desktop_id = \"mandara-org.example.kite\"\ndesktop_file = {entry:?}\ndir = {dir:?}\n\
         paths = [{dir:?}, {entry:?}]\n\n[[app]]\nid = \"zip\"\nname = \"Zip\"\nfamily = \"native\"\n\
         format = \"deb\"\npaths = []\npackage = \"zip\"\n",
        dir = program.parent().unwrap(),
    );
    std::fs::write(root.join("registry.toml"), record).unwrap();
    desk.go();
    desk.shown("listed", |names| names == ["Kite"]);
    desk.run(&desk.uninstall("mandara-org.example.kite"));
    desk.shown("uninstalled", <[String]>::is_empty);
    assert!(!entry.exists() && !program.exists());
    let left = std::fs::read_to_string(root.join("registry.toml")).unwrap();
    assert!(
        left.contains("package = \"zip\"") && !left.contains("kite"),
        "{left}"
    );
    desk.undo();
    assert!(entry.exists() && program.exists());
    desk.shown("back", |names| names == ["Kite"]);
}

/// The desktop's installer may be set to put applications in a folder of
/// the user's choice: such a one is neither uninstalled nor replaced here,
/// and stays on the record, whole.
#[test]
fn what_is_in_a_folder_of_the_user_s_choice_is_the_desktop_s_to_change() {
    let desk = Desk::new();
    let root = desk.at("data/mandara/apps");
    std::fs::create_dir_all(&root).unwrap();
    let folder = desk.at("home/Apps/org.example.kite");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("kite.AppImage"), "x").unwrap();
    let text = "[Desktop Entry]\nType=Application\nName=Kite\nExec=true\n";
    entry_file(&desk, "data", "mandara-org.example.kite.desktop", text);
    let entry = desk.at("data/applications/mandara-org.example.kite.desktop");
    let record = format!(
        "[[app]]\nid = \"org.example.kite\"\nname = \"Kite\"\nversion = \"1\"\nfamily = \"app-image\"\n\
         installed_at = 7\ndesktop_file = {entry:?}\ndir = {folder:?}\npaths = [{entry:?}, {folder:?}]\n"
    );
    std::fs::write(root.join("registry.toml"), &record).unwrap();
    let before = desk.written();
    let error = desk
        .ask(
            "applications.uninstall",
            &serde_json::json!({ "app": "mandara-org.example.kite" }),
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Apps") && error.contains("own application installer"),
        "{error}"
    );
    let newer = desk.file("Kite.AppImage", &appimage("Kite", "2.0"));
    let error = desk.install(&newer).unwrap_err().to_string();
    assert!(error.contains("Apps"), "{error}");
    // Nor by a plan given as data, which only changes the record.
    let app = Home::of(Whose::Desktop).unwrap().read().unwrap().remove(0);
    let step = crate::steps::Recorded {
        whose: Whose::Desktop,
        before: Some(app),
        after: None,
    };
    let plan = Plan::with_steps(
        skwir_core::words::Words::as_written("x"),
        vec![Box::new(step)],
    );
    let done = desk
        .app
        .executor
        .execute_blocking(&plan, desk.app.lifetime());
    let error = format!("{:?}", done.error.unwrap());
    assert!(error.contains("stays listed as installed"), "{error}");
    assert_eq!(
        std::fs::read_to_string(root.join("registry.toml")).unwrap(),
        record
    );
    assert_eq!(desk.written(), before);
    assert!(folder.join("kite.AppImage").exists());
}

/// The command the desktop's installer made for an application still runs
/// it once Skwir updated it, wherever commands are.
#[test]
fn an_update_keeps_the_command_the_desktop_s_installer_made() {
    let desk = Desk::new();
    let bin = desk.at("home/commands");
    std::fs::create_dir_all(&bin).unwrap();
    // SAFETY: no other thread of this test process reads the environment.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("XDG_BIN_HOME", &bin);
    }
    std::fs::create_dir_all(desk.at("data/mandara/apps")).unwrap();
    let first = desk.file("Garden-1.0.AppImage", &appimage("Garden", "1.0"));
    desk.run(&desk.install(&first).unwrap());
    let home = Home::of(Whose::Desktop).unwrap();
    let app = home.read().unwrap().remove(0);
    let program = home.folder(&app.id).join(format!("{}.AppImage", app.id));
    let link = bin.join("garden");
    std::os::unix::fs::symlink(&program, &link).unwrap();
    let mut with = app.clone();
    with.paths.push(link.clone());
    with.rest
        .insert("shim".into(), link.to_str().unwrap().into());
    home.put(&app.id, Some(&app), Some(&with)).unwrap();

    let second = desk.file("Garden-2.0.AppImage", &appimage("Garden", "2.0"));
    desk.run(&desk.install(&second).unwrap());
    assert_eq!(
        std::fs::read(&link).unwrap(),
        std::fs::read(&second).unwrap()
    );
    let now = home.read().unwrap().remove(0);
    assert!(now.paths.contains(&link), "{:?}", now.paths);
    assert_eq!(now.rest["shim"].as_str(), link.to_str());
    desk.undo();
    assert_eq!(
        std::fs::read(&link).unwrap(),
        std::fs::read(&first).unwrap()
    );
    // And uninstalled, it goes with it.
    desk.run(&desk.uninstall(&format!("mandara-{}", app.id)));
    assert!(link.symlink_metadata().is_err());
}

/// An application of several entries is removed by the name Flatpak gives
/// it, not one of theirs; what the desktop's installer noted of it goes,
/// its command only where that is still the one it made.
#[test]
fn a_flatpak_of_several_entries_goes_whole() {
    let desk = Desk::new();
    entry_file(
        &desk,
        "data/flatpak/exports/share",
        "org.example.Office.writer.desktop",
        "[Desktop Entry]\nType=Application\nName=Writer\nExec=true\nX-Flatpak=org.example.Office\n",
    );
    let bin = desk.at("home/.local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let (office, mine) = (bin.join("office"), bin.join("mine"));
    std::fs::write(
        &office,
        "#!/bin/sh\nexec flatpak run org.example.Office \"$@\"\n",
    )
    .unwrap();
    std::fs::write(&mine, "#!/bin/sh\necho mine\n").unwrap();
    let root = desk.at("data/mandara/apps");
    std::fs::create_dir_all(&root).unwrap();
    let noted = |id: &str, user: bool, path: &Path| {
        format!(
            "[[app]]\nid = {id:?}\nname = {id:?}\nfamily = \"flatpak\"\nflatpak = \"org.example.Office\"\n\
             flatpak_user = {user}\npaths = [{path:?}]\n"
        )
    };
    std::fs::write(
        root.join("registry.toml"),
        noted("office", true, &office)
            + &noted("changed", true, &mine)
            + &noted("all", false, &office),
    )
    .unwrap();
    let told = desk.at("told");
    stand_in(
        &desk.at("bin"),
        "flatpak",
        &format!(
            "echo \"$@\" >> {}; echo ok; [ \"$3\" = org.example.Office ] || [ \"$4\" = org.example.Office ]",
            told.display()
        ),
    );
    desk.run(&desk.uninstall("org.example.Office.writer"));
    let told = std::fs::read_to_string(told).unwrap();
    assert!(
        told.lines()
            .any(|line| line == "uninstall --user --noninteractive org.example.Office"),
        "{told}"
    );
    assert!(!office.exists() && mine.exists());
    let left: Vec<String> = Home::of(Whose::Desktop)
        .unwrap()
        .read()
        .unwrap()
        .into_iter()
        .map(|app| app.id)
        .collect();
    assert_eq!(left, ["all", "changed"]);
}

/// An application Flatpak exported is Flatpak's to remove.
#[test]
fn a_flatpak_is_removed_by_flatpak() {
    let desk = Desk::new();
    let exports = "data/flatpak/exports/share";
    entry_file(
        &desk,
        exports,
        "org.example.Kite.desktop",
        "[Desktop Entry]\nType=Application\nName=Kite\nExec=true\nX-Flatpak=org.example.Kite\n",
    );
    let told = desk.at("told");
    stand_in(
        &desk.at("bin"),
        "flatpak",
        &format!("echo \"$@\" >> {}; echo 'Version: 1.0'", told.display()),
    );
    let plan = desk.uninstall("org.example.Kite");
    assert!(!said(&plan).contains("password"), "{}", said(&plan));
    desk.run(&plan);
    let told = std::fs::read_to_string(told).unwrap();
    assert!(
        told.lines()
            .any(|line| line == "uninstall --user --noninteractive org.example.Kite"),
        "{told}"
    );
}

/// The menu: an application's own items in its place, Install for a file
/// that holds one, once a worker looked at it.
#[test]
fn the_menu_says_what_can_be_done() {
    let desk = Desk::new();
    let file = desk.file("Garden.AppImage", &appimage("Garden", "1.0"));
    desk.file("notes.txt", b"no such thing");
    let items = || {
        let said = desk.ask(
            "applications.menu",
            &serde_json::json!({ "pane": desk.pane }),
        );
        let Outcome::Value(said) = said.unwrap() else {
            panic!("items")
        };
        said.to_string()
    };
    let select = |name: &str| {
        let (id, _) = desk.entries().into_iter().find(|(_, n)| n == name).unwrap();
        let mut ws = desk.app.workspace.write();
        let pane = ws.pane_mut(desk.pane).unwrap();
        pane.selection.set([id]);
    };
    desk.app
        .navigate(desk.pane, &Location::from_path(desk.at("files")))
        .unwrap();
    assert!(
        desk.app
            .pump_until_complete(desk.pane, Duration::from_secs(10))
    );
    select("Garden.AppImage");
    // Asked once, as an open menu is: once the worker knows, it wakes the
    // window, which asks again.
    let revision = desk
        .app
        .registry
        .menu_sources
        .all()
        .into_iter()
        .filter(|source| source.command == Invocation::new("applications.menu"))
        // The one of files, beside the place's own.
        .find(|source| {
            source
                .when
                .as_ref()
                .is_some_and(|when| when.contains("file"))
        })
        .map(|source| Arc::clone(&source.revision))
        .unwrap();
    let woken = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let hook: skwir_core::location::Waker = {
        let woken = Arc::clone(&woken);
        Arc::new(move || {
            if revision.load(std::sync::atomic::Ordering::Acquire) > 0 {
                woken.store(true, std::sync::atomic::Ordering::Release);
            }
        })
    };
    desk.app.set_waker(Some(hook));
    assert!(!items().contains("applications.install"), "not known yet");
    let until = Instant::now() + Duration::from_secs(10);
    while !woken.load(std::sync::atomic::Ordering::Acquire) {
        assert!(Instant::now() < until, "the window is never woken");
        std::thread::sleep(Duration::from_millis(20));
    }
    desk.app.set_waker(None);
    let until = Instant::now() + Duration::from_secs(10);
    while !items().contains("applications.install") {
        assert!(Instant::now() < until, "never offered");
        std::thread::sleep(Duration::from_millis(20));
    }
    select("notes.txt");
    for _ in 0..10 {
        assert!(!items().contains("applications.install"));
        std::thread::sleep(Duration::from_millis(20));
    }

    desk.run(&desk.install(&file).unwrap());
    desk.go();
    desk.shown("listed", |names| names == ["Garden"]);
    select("Garden");
    let said = items();
    assert!(
        said.contains("applications.open")
            && said.contains("applications.uninstall")
            && said.contains("show_in_folder"),
        "{said}"
    );
}

/// Turned off, the place and its commands are gone; on again, back.
#[test]
fn turned_off_nothing_of_it_is_left() {
    let desk = Desk::new();
    desk.go();
    desk.app.plugins.set_enabled(crate::ID, false, &desk.app);
    assert!(desk.app.commands.get("applications.install").is_none());
    assert!(desk.app.provider("applications").is_none());
    desk.app.plugins.set_enabled(crate::ID, true, &desk.app);
    assert!(desk.app.commands.get("applications.install").is_some());
}
