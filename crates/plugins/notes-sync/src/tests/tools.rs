//! Two windows' notes kept the same through the tools the guide names, as
//! they are run by people: Syncthing, git, and rclone over WebDAV. Each on
//! this machine alone, with made-up files and settings of its own; run by
//! `just notes-sync-check`.

#![allow(
    clippy::disallowed_methods,
    reason = "a test starting programs of its own"
)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{COMMAND_OF_WEBDAV, Machine, PLACE, auto, carry, has, machines};

/// A program of the test's own, stopped with it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn until(what: &str, met: &dyn Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(100);
    while !met() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn free_port() -> u16 {
    let at = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    at.local_addr().unwrap().port()
}

fn ran(command: &mut Command) -> String {
    let out = command.output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{command:?}: {said}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

impl Machine {
    /// Its sync folder is `place`, and `command` carries it.
    fn shares(&mut self, place: &Path, command: Option<&str>) {
        place.clone_into(&mut self.place);
        let place = place.to_string_lossy().into_owned();
        self.app.settings.set(PLACE, place.into());
        if let Some(line) = command {
            self.app.settings.set(carry::COMMAND, line.into());
        }
    }

    fn by_itself(&self) {
        self.app.settings.set(auto::AUTOMATIC, true.into());
        let window = self.app.workspace.read().active_window_id();
        self.app.set_window_focused(window, true);
    }

    fn reads(&self, id: &str) -> bool {
        self.place.join(format!("Photos.{id}.jsonl")).exists()
    }
}

/// Both have a file; a first sync each, looked over; then each follows the
/// other by itself.
fn follow_each_other(a: &Machine, b: &Machine) {
    a.noted("l'été.jpg", &["x"], Some(4));
    b.noted("l'été.jpg", &[], None);
    a.sync();
    b.sync();
    a.by_itself();
    b.by_itself();
    until("B has what A had", &|| {
        b.holds("l'été.jpg") == has(&["x"], Some(4))
    });
    until("A meets B", &|| a.reads("b"));
    b.tagged("l'été.jpg", &["x", "y"]);
    until("A follows", &|| {
        a.holds("l'été.jpg") == has(&["x", "y"], Some(4))
    });
    a.tagged("l'été.jpg", &["y"]);
    until("B follows", &|| {
        b.holds("l'été.jpg") == has(&["y"], Some(4))
    });
    for machine in [a, b] {
        machine.app.settings.set(auto::AUTOMATIC, false.into());
        let odd: Vec<PathBuf> = std::fs::read_dir(&machine.place)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().contains("conflict"))
            .collect();
        assert!(odd.is_empty(), "no conflict copy: {odd:?}");
    }
}

/// A Syncthing of the test's own, which tells nobody of itself.
struct Syncthing {
    home: PathBuf,
    folder: PathBuf,
    listens: u16,
    id: String,
}

impl Syncthing {
    fn new(home: PathBuf, folder: PathBuf) -> Self {
        std::fs::create_dir_all(&folder).unwrap();
        let mut generate = Command::new("syncthing");
        ran(generate.arg("generate").arg("--home").arg(&home));
        let mut id = Command::new("syncthing");
        let id = ran(id.arg("device-id").arg("--home").arg(&home));
        Syncthing {
            home,
            folder,
            listens: free_port(),
            id,
        }
    }

    fn start(&self, with: &Syncthing) -> Running {
        let device = |of: &Syncthing| {
            format!(
                "<device id=\"{}\" name=\"m\" compression=\"never\"><address>tcp://127.0.0.1:{}</address></device>",
                of.id, of.listens
            )
        };
        let config = format!(
            "<configuration version=\"37\"><folder id=\"notes\" path=\"{}\" type=\"sendreceive\" rescanIntervalS=\"5\" fsWatcherEnabled=\"true\" fsWatcherDelayS=\"1\"><device id=\"{}\"/><device id=\"{}\"/><minDiskFree unit=\"%\">0</minDiskFree></folder>{}{}<gui enabled=\"true\"><address>127.0.0.1:{}</address><apikey>test</apikey></gui><options><listenAddress>tcp://127.0.0.1:{}</listenAddress><globalAnnounceEnabled>false</globalAnnounceEnabled><localAnnounceEnabled>false</localAnnounceEnabled><relaysEnabled>false</relaysEnabled><natEnabled>false</natEnabled><reconnectionIntervalS>2</reconnectionIntervalS><startBrowser>false</startBrowser><urAccepted>-1</urAccepted><crashReportingEnabled>false</crashReportingEnabled><autoUpgradeIntervalH>0</autoUpgradeIntervalH><stunKeepaliveStartS>0</stunKeepaliveStartS><announceLANAddresses>false</announceLANAddresses></options></configuration>",
            self.folder.display(),
            self.id,
            with.id,
            device(self),
            device(with),
            free_port(),
            self.listens,
        );
        std::fs::write(self.home.join("config.xml"), config).unwrap();
        let mut command = Command::new("syncthing");
        command.arg("serve").arg("--home").arg(&self.home);
        command.args(["--no-browser", "--no-restart", "--no-upgrade"]);
        let command = command.stdin(Stdio::null()).stdout(Stdio::null());
        Running(command.stderr(Stdio::null()).spawn().unwrap())
    }
}

#[test]
#[ignore = "runs Syncthing: just notes-sync-check"]
fn through_syncthing() {
    let (tmp, [mut a, mut b]) = machines(["a", "b"]);
    let [one, other] = ["a", "b"].map(|id| {
        let of = tmp.path().join(format!("syncthing-{id}"));
        Syncthing::new(of, tmp.path().join(format!("Sync {id}")))
    });
    let _running = [one.start(&other), other.start(&one)];
    a.shares(&one.folder, None);
    b.shares(&other.folder, None);
    follow_each_other(&a, &b);
}

/// The guide's line for git, two clones of one repository.
#[test]
#[ignore = "runs git: just notes-sync-check"]
fn through_git() {
    let (tmp, [mut a, mut b]) = machines(["a", "b"]);
    let hub = tmp.path().join("hub.git");
    let git = || {
        let mut git = Command::new("git");
        let git_config = ["-c", "user.name=Test", "-c", "user.email=test@example.org"];
        git.args(git_config).env("GIT_CONFIG_GLOBAL", "/dev/null");
        git
    };
    ran(git().args(["init", "-q", "--bare", "-b", "main"]).arg(&hub));
    for (machine, at) in [(&mut a, "clone a"), (&mut b, "clone b")] {
        let clone = tmp.path().join(at);
        ran(git().arg("clone").arg("-q").arg(&hub).arg(&clone));
        for (key, value) in [("user.name", "Test"), ("user.email", "test@example.org")] {
            ran(git().arg("-C").arg(&clone).args(["config", key, value]));
        }
        if at == "clone a" {
            std::fs::write(clone.join("README.md"), "Notes\n").unwrap();
            ran(git().arg("-C").arg(&clone).args(["add", "-A"]));
            ran(git().arg("-C").arg(&clone).args(["commit", "-qm", "start"]));
            ran(git()
                .arg("-C")
                .arg(&clone)
                .args(["push", "-q", "-u", "origin", "HEAD"]));
        }
        machine.shares(&clone, Some(super::COMMAND_OF_GIT));
    }
    follow_each_other(&a, &b);
    let log = ran(git().arg("-C").arg(&hub).args(["log", "--oneline", "main"]));
    assert!(log.lines().count() >= 4, "{log}");
}

/// The guide's line for WebDAV, a folder on each machine.
#[test]
#[ignore = "runs rclone: just notes-sync-check"]
fn through_webdav() {
    let (tmp, [mut a, mut b]) = machines(["a", "b"]);
    let hub = tmp.path().join("dav");
    // The folder made on the server first, as the guide says.
    std::fs::create_dir_all(hub.join("Skwir")).unwrap();
    let port = free_port();
    let mut serve = Command::new("rclone");
    serve.args(["serve", "webdav", "--addr", &format!("127.0.0.1:{port}")]);
    serve.arg(&hub).env("RCLONE_CONFIG", "/dev/null");
    let serve = serve.stdin(Stdio::null()).stdout(Stdio::null());
    let _running = Running(serve.stderr(Stdio::null()).spawn().unwrap());
    until("the server answers", &|| {
        std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
    });
    let config = tmp.path().join("rclone.conf");
    let text = format!("[dav]\ntype = webdav\nurl = http://127.0.0.1:{port}\nvendor = other\n");
    std::fs::write(&config, text).unwrap();
    let line = format!(
        "export RCLONE_CONFIG='{}'; {COMMAND_OF_WEBDAV}",
        config.display()
    );
    for (machine, at) in [(&mut a, "place a"), (&mut b, "place b")] {
        let place = tmp.path().join(at);
        std::fs::create_dir_all(&place).unwrap();
        machine.shares(&place, Some(&line));
    }
    follow_each_other(&a, &b);
}
