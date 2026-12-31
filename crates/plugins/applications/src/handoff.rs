//! The installer a desktop offers, where it has one: a file given to it is
//! installed by it, with its own review, progress and queue, and what it
//! installs is recorded where Skwir reads it (`record`). It is asked over
//! the socket it listens on, one line of JSON each way. One that does not
//! answer in time, is older or has it turned off is as none: Skwir
//! installs by itself.
//!
//! Known today: Mandara's (its shell's `apps` commands).

use std::io::{ErrorKind, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::net::{
    AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with, sockopt,
};
use skwir_core::CancelToken;

/// What the names of its entries and icons begin with.
pub const PREFIX: &str = "mandara-";
/// What the keys marking its entries begin with.
pub const MARK: &str = "X-Mandara";

/// Where it keeps the applications it installs and their record, in the
/// user's data folder.
pub fn root(data: &Path) -> PathBuf {
    data.join("mandara").join("apps")
}

/// What it said to the files given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It took the files: its own window goes on from here.
    Taken,
    /// It was given the files and has not answered: it may have them, so
    /// that none is installed twice.
    Silent,
    /// There is none, or it does not install (older, turned off): nothing
    /// was given to it.
    None,
}

/// How long it may take to say that it installs applications.
const SAYS_WITHIN: Duration = Duration::from_millis(1500);
/// How long it may take to say that it took the files.
const TAKES_WITHIN: Duration = Duration::from_secs(10);
/// How long it is waited for before a cancel is looked at.
const SLICE: Duration = Duration::from_millis(100);
/// The largest answer read.
const LARGEST: usize = 1024 * 1024;

fn socket() -> Option<PathBuf> {
    Some(skwir_core::xdg::runtime_dir()?.join("mandara.sock"))
}

/// Whether it is there, by its socket: nothing is asked.
pub fn is_there() -> bool {
    use std::os::unix::fs::FileTypeExt as _;
    socket()
        .and_then(|socket| std::fs::symlink_metadata(socket).ok())
        .is_some_and(|meta| meta.file_type().is_socket())
}

/// One question to it: how long it may take, and what ends it.
struct Asked<'a> {
    until: Instant,
    cancel: &'a CancelToken,
}

impl Asked<'_> {
    /// `act`, again for as long as it says that it would wait; `None`
    /// once it failed, took too long or was cancelled.
    fn wait<T>(&self, mut act: impl FnMut() -> std::io::Result<T>) -> Option<T> {
        loop {
            if self.cancel.is_cancelled() || Instant::now() >= self.until {
                return None;
            }
            match act() {
                Ok(done) => return Some(done),
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(_) => return None,
            }
        }
    }

    /// What it answers to `args`; `None` for none, an answer cut
    /// short, too long or of another shape.
    fn ask(&self, mut stream: &UnixStream, args: &[&str]) -> Option<bool> {
        let mut line = serde_json::json!({ "args": args }).to_string();
        line.push('\n');
        let mut left = line.as_bytes();
        while !left.is_empty() {
            let some = self.wait(|| stream.write(left))?;
            left = left.get(some..).filter(|_| some > 0)?;
        }
        let mut answer = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let some = self.wait(|| stream.read(&mut buffer))?;
            answer.extend_from_slice(&buffer[..some]);
            if let Some(end) = answer.iter().position(|b| *b == b'\n') {
                answer.truncate(end);
                break;
            }
            if some == 0 {
                break;
            }
            if answer.len() > LARGEST {
                return None;
            }
        }
        let answer: serde_json::Value = serde_json::from_slice(&answer).ok()?;
        answer.get("ok")?.as_bool()
    }
}

/// A connection to what listens at `socket`, where it takes one at
/// once and is this user's own: one whose queue is full does not
/// answer in time either.
fn connected(socket: &Path) -> Option<UnixStream> {
    let flags = SocketFlags::NONBLOCK | SocketFlags::CLOEXEC;
    let ours = socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None).ok()?;
    connect(&ours, &SocketAddrUnix::new(socket).ok()?).ok()?;
    let peer = sockopt::socket_peercred(&ours).ok()?;
    if peer.uid != rustix::process::geteuid() {
        return None;
    }
    let stream = UnixStream::from(ours);
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(SLICE)).ok()?;
    stream.set_write_timeout(Some(SLICE)).ok()?;
    Some(stream)
}

/// Give `files` to it, all at once: asked first whether it installs
/// applications at all, on a connection of its own. One whose path is
/// no text cannot be given, and none is. Waits: a worker's.
pub fn give(files: &[PathBuf], cancel: &CancelToken) -> Answer {
    let paths: Option<Vec<&str>> = files
        .iter()
        .map(|file| file.to_str().filter(|_| file.is_absolute()))
        .collect();
    let (Some(paths), Some(socket)) = (paths, socket().filter(|_| is_there())) else {
        return Answer::None;
    };
    give_at(&socket, &paths, SAYS_WITHIN, TAKES_WITHIN, cancel)
}

fn give_at(
    socket: &Path,
    files: &[&str],
    says: Duration,
    takes: Duration,
    cancel: &CancelToken,
) -> Answer {
    let within = |time| Asked {
        until: Instant::now() + time,
        cancel,
    };
    let able = connected(socket).and_then(|stream| within(says).ask(&stream, &["apps", "jobs"]));
    if able != Some(true) || cancel.is_cancelled() {
        return Answer::None;
    }
    let Some(stream) = connected(socket) else {
        return Answer::None;
    };
    let words: Vec<&str> = ["apps", "install"]
        .into_iter()
        .chain(files.iter().copied())
        .collect();
    match within(takes).ask(&stream, &words) {
        Some(true) => Answer::Taken,
        // It said no: nothing of it is under way.
        Some(false) => Answer::None,
        None => Answer::Silent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead as _, BufReader};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};

    const SHORT: Duration = Duration::from_millis(200);

    fn given(socket: &Path, files: &[&str]) -> Answer {
        give_at(socket, files, SHORT, SHORT, &CancelToken::new())
    }

    /// A stand-in for the desktop's shell, answering each line as
    /// `answers` says; none, it hangs. What it was asked.
    fn desktop(
        dir: &Path,
        answers: impl Fn(&str) -> Option<String> + Send + 'static,
    ) -> (PathBuf, Arc<Mutex<Vec<String>>>) {
        let socket = dir.join("mandara.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let said = Arc::clone(&asked);
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                said.lock().unwrap().push(line.trim().to_owned());
                if let Some(answer) = answers(&line) {
                    let _ = stream.write_all(answer.as_bytes());
                }
                held.push(stream);
            }
        });
        (socket, asked)
    }

    #[test]
    fn files_are_given_at_once_to_an_installer_that_answers() {
        let dir = tempfile::tempdir().unwrap();
        let (socket, asked) = desktop(dir.path(), |_| Some("{\"ok\":true,\"data\":[]}\n".into()));
        let answer = given(&socket, &["/tmp/a \"b\".AppImage", "/tmp/c.deb"]);
        assert_eq!(answer, Answer::Taken);
        assert_eq!(
            *asked.lock().unwrap(),
            [
                r#"{"args":["apps","jobs"]}"#,
                r#"{"args":["apps","install","/tmp/a \"b\".AppImage","/tmp/c.deb"]}"#
            ]
        );
    }

    #[test]
    fn one_that_refuses_is_old_or_hangs_is_as_none() {
        type Says = fn(&str) -> Option<String>;
        let says: [Says; 5] = [
            |_| Some("{\"ok\":false,\"error\":\"unknown command\"}\n".into()),
            |_| Some("not json\n".into()),
            |_| Some("{}\n".into()),
            |_| None,
            |line| Some(format!("{{\"ok\":{}}}\n", !line.contains("install"))),
        ];
        for answers in says {
            let dir = tempfile::tempdir().unwrap();
            let (socket, _) = desktop(dir.path(), answers);
            assert_eq!(given(&socket, &["/tmp/a"]), Answer::None);
        }
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("mandara.sock");
        assert_eq!(given(&gone, &["/tmp/a"]), Answer::None);
    }

    #[test]
    fn one_that_hangs_with_the_file_may_have_it() {
        let dir = tempfile::tempdir().unwrap();
        let (socket, _) = desktop(dir.path(), |line| {
            (!line.contains("install")).then(|| "{\"ok\":true}\n".into())
        });
        let started = Instant::now();
        assert_eq!(given(&socket, &["/tmp/a"]), Answer::Silent);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    /// One that listens and takes no connection, its queue full.
    #[test]
    fn one_that_accepts_nobody_does_not_hold_it() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("mandara.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        rustix::net::listen(&listener, 0).unwrap();
        let mut held = Vec::new();
        while let Some(stream) = connected(&socket) {
            held.push(stream);
            assert!(held.len() < 100, "its queue never fills");
        }
        let started = Instant::now();
        assert_eq!(given(&socket, &["/tmp/a"]), Answer::None);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_cancel_ends_the_wait() {
        let dir = tempfile::tempdir().unwrap();
        let (socket, _) = desktop(dir.path(), |_| None);
        let cancel = CancelToken::new();
        let stop = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            stop.cancel();
        });
        let started = Instant::now();
        let long = Duration::from_secs(60);
        assert_eq!(
            give_at(&socket, &["/tmp/a"], long, long, &cancel),
            Answer::None
        );
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn an_answer_that_trickles_in_does_not_hold_it() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("mandara.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            while stream.write_all(b" ").is_ok() {
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let started = Instant::now();
        assert_eq!(given(&socket, &["/tmp/a"]), Answer::None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
