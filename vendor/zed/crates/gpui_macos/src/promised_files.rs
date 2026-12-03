//! SKWIR: what is left to do once a drag's file promises are called in: gathering what
//! the source says of each file as it writes it, then moving each from the folder it was
//! written in into the folder dropped on, at the name the application gives it, never
//! over what is there. Nothing here asks `AppKit`, so its tests run on any system.

use anyhow::{Context as _, anyhow};
use futures::channel::oneshot;
use std::{
    ffi::OsStr,
    fs, io, mem,
    path::{Path, PathBuf},
};

/// What the source of files promised said of them: the files it wrote, in the folder it
/// was asked to write them in, and why it wrote no others.
#[derive(Debug, Default)]
pub(crate) struct Received {
    pub(crate) files: Vec<PathBuf>,
    pub(crate) failed: Vec<anyhow::Error>,
}

/// The source's answers, one for each file as it is written or fails, which may come
/// before or after the number awaited is known, on any thread. Sent once every one is
/// in, or once `AppKit` lets go of the reader that takes them.
pub(crate) struct PromiseAnswers {
    expected: Option<usize>,
    received: Received,
    done: Option<oneshot::Sender<Received>>,
}

impl PromiseAnswers {
    pub(crate) fn new(done: oneshot::Sender<Received>) -> Self {
        Self {
            expected: None,
            received: Received::default(),
            done: Some(done),
        }
    }

    pub(crate) fn answer(&mut self, answer: anyhow::Result<PathBuf>) {
        match answer {
            Ok(file) => self.received.files.push(file),
            Err(error) => self.received.failed.push(error),
        }
        self.finish_if_answered();
    }

    pub(crate) fn expect(&mut self, expected: usize) {
        self.expected = Some(expected);
        self.finish_if_answered();
    }

    fn answered(&self) -> usize {
        self.received.files.len() + self.received.failed.len()
    }

    fn finish_if_answered(&mut self) {
        if self
            .expected
            .is_some_and(|expected| self.answered() >= expected)
        {
            self.finish();
        }
    }

    /// Sends what was answered, and one failure for the files never answered for.
    fn finish(&mut self) {
        let Some(done) = self.done.take() else {
            return;
        };
        let answered = self.answered();
        let unanswered = self.expected.unwrap_or(answered).saturating_sub(answered);
        if unanswered > 0 {
            self.received.failed.push(anyhow!(
                "the source said nothing of {unanswered} of the files it promised"
            ));
        }
        done.send(mem::take(&mut self.received)).ok();
    }
}

impl Drop for PromiseAnswers {
    // AppKit let go of the reader: what was not answered for by then never will be.
    fn drop(&mut self) {
        self.finish();
    }
}

/// Moves each file `received` in `received_in` into `folder`, at the path `name_for`
/// gives for its name, never over what is there, then removes `received_in` where
/// nothing is left in it. A file that cannot be moved stays where it was received, which
/// its failure names. Says what was placed, and why the rest was not.
pub(crate) fn place(
    received: Received,
    received_in: &Path,
    folder: &Path,
    name_for: &dyn Fn(&Path, &OsStr) -> PathBuf,
) -> (Vec<PathBuf>, Vec<anyhow::Error>) {
    let Received { files, mut failed } = received;
    let mut placed = Vec::with_capacity(files.len());
    for file in files {
        match move_into_place(&file, folder, name_for) {
            Ok(path) => placed.push(path),
            Err(error) => failed.push(error),
        }
    }
    if let Err(error) = fs::remove_dir(received_in)
        && error.kind() != io::ErrorKind::NotFound
    {
        failed.push(anyhow::Error::new(error).context(format!(
            "what else the source wrote stays in {}",
            received_in.display()
        )));
    }
    (placed, failed)
}

/// How many times `name_for` is asked for a name that something takes before the file
/// can be moved there.
const NAMES_ASKED: usize = 8;

fn move_into_place(
    file: &Path,
    folder: &Path,
    name_for: &dyn Fn(&Path, &OsStr) -> PathBuf,
) -> anyhow::Result<PathBuf> {
    let name = file
        .file_name()
        .with_context(|| format!("{} has no name to be given in its folder", file.display()))?;
    for _ in 0..NAMES_ASKED {
        let path = name_for(folder, name);
        match rename_exclusive(file, &path) {
            Ok(()) => return Ok(path),
            // Taken since it was given: another is asked for.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(anyhow::Error::new(error).context(format!(
                    "{} stays where it was written, not moved to {}",
                    file.display(),
                    path.display()
                )));
            }
        }
    }
    Err(anyhow!(
        "{} stays where it was written: each name given for it in {} was taken",
        file.display(),
        folder.display()
    ))
}

/// Renames `from` to `to` where nothing is at `to`, failing as `AlreadyExists` where
/// something is.
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    match rename_excl(from, to) {
        // A file system that cannot rename so: the name is taken first.
        Err(error) if error.raw_os_error() == Some(ENOTSUP) => {}
        renamed => return renamed,
    }
    rename_into_taken(from, to)
}

/// `ENOTSUP` (`<sys/errno.h>`).
#[cfg(target_os = "macos")]
const ENOTSUP: i32 = 45;

#[cfg(target_os = "macos")]
fn rename_excl(from: &Path, to: &Path) -> io::Result<()> {
    use std::{
        ffi::{CString, c_char, c_int, c_uint},
        os::unix::ffi::OsStrExt,
    };

    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }
    /// `RENAME_EXCL` (`<sys/stdio.h>`): `EEXIST` where `to` exists, never replaced.
    const RENAME_EXCL: c_uint = 0x0000_0004;

    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both are nul-terminated strings that outlive the call.
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Takes the name `to` where nothing holds it, with an empty folder or file as `from` is
/// one, then renames `from` over it: what is replaced is only what was made here a
/// moment before.
fn rename_into_taken(from: &Path, to: &Path) -> io::Result<()> {
    let is_dir = fs::symlink_metadata(from)?.is_dir();
    if is_dir {
        fs::create_dir(to)?;
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)?;
    }
    fs::rename(from, to).inspect_err(|_| {
        // The name is given back, where it still holds what was made for it.
        let made = fs::symlink_metadata(to);
        if is_dir {
            fs::remove_dir(to).ok();
        } else if made.is_ok_and(|made| made.is_file() && made.len() == 0) {
            fs::remove_file(to).ok();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
    };

    fn answers() -> (PromiseAnswers, oneshot::Receiver<Received>) {
        let (done, answered) = oneshot::channel();
        (PromiseAnswers::new(done), answered)
    }

    fn messages(failed: &[anyhow::Error]) -> Vec<String> {
        failed.iter().map(|error| format!("{error:#}")).collect()
    }

    #[test]
    fn answers_before_the_count_is_known() {
        let (mut answers, answered) = answers();
        answers.answer(Ok("/r/a".into()));
        answers.answer(Ok("/r/b".into()));
        answers.expect(2);
        let received = block_on(answered).unwrap();
        assert_eq!(received.files, [PathBuf::from("/r/a"), "/r/b".into()]);
        assert!(received.failed.is_empty());
        drop(answers);
    }

    #[test]
    fn answers_from_threads_after_the_count() {
        let (mut answers, answered) = answers();
        answers.expect(3);
        let answers = Arc::new(parking_lot::Mutex::new(answers));
        let threads: Vec<_> = (0..4)
            .map(|i| {
                let answers = answers.clone();
                thread::spawn(move || answers.lock().answer(Ok(format!("/r/{i}").into())))
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        // A fourth answer, after the third, is no one's.
        assert_eq!(block_on(answered).unwrap().files.len(), 3);
    }

    #[test]
    fn a_failure_is_kept_beside_what_was_written() {
        let (mut answers, answered) = answers();
        answers.expect(2);
        answers.answer(Ok("/r/a".into()));
        answers.answer(Err(anyhow!("the operation could not be completed")));
        let received = block_on(answered).unwrap();
        assert_eq!(received.files, [PathBuf::from("/r/a")]);
        assert_eq!(
            messages(&received.failed),
            ["the operation could not be completed"]
        );
    }

    #[test]
    fn the_reader_let_go_of_says_what_was_never_answered() {
        let (mut answers, answered) = answers();
        answers.expect(3);
        answers.answer(Ok("/r/a".into()));
        drop(answers);
        let received = block_on(answered).unwrap();
        assert_eq!(received.files, [PathBuf::from("/r/a")]);
        assert_eq!(
            messages(&received.failed),
            ["the source said nothing of 2 of the files it promised"]
        );
    }

    /// A folder of its own under the system's temporary folder, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "gpui-promised-files-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(path.join("received")).unwrap();
            fs::create_dir_all(path.join("folder")).unwrap();
            Self(path)
        }

        fn received(&self) -> PathBuf {
            self.0.join("received")
        }

        fn folder(&self) -> PathBuf {
            self.0.join("folder")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    /// The application's rule for a name taken: "name 2", "name 3"… where nothing is.
    fn copy_name(folder: &Path, name: &OsStr) -> PathBuf {
        let path = folder.join(name);
        if fs::symlink_metadata(&path).is_err() {
            return path;
        }
        (2..100)
            .map(|n| folder.join(format!("{} {n}", name.to_string_lossy())))
            .find(|path| fs::symlink_metadata(path).is_err())
            .unwrap()
    }

    #[test]
    fn files_and_folders_are_placed_never_over_what_is_there() {
        let scratch = Scratch::new();
        let (received, folder) = (scratch.received(), scratch.folder());
        fs::write(received.join("letter.eml"), "new").unwrap();
        fs::create_dir(received.join("album")).unwrap();
        fs::write(received.join("album/picture.jpg"), "picture").unwrap();
        fs::write(folder.join("letter.eml"), "kept").unwrap();
        fs::create_dir(folder.join("album")).unwrap();

        let (placed, failed) = place(
            Received {
                files: vec![received.join("letter.eml"), received.join("album")],
                failed: vec![anyhow!("a third was not written")],
            },
            &received,
            &folder,
            &copy_name,
        );

        assert_eq!(
            placed,
            [folder.join("letter.eml 2"), folder.join("album 2")]
        );
        assert_eq!(messages(&failed), ["a third was not written"]);
        assert_eq!(
            fs::read_to_string(folder.join("letter.eml")).unwrap(),
            "kept"
        );
        assert_eq!(
            fs::read_to_string(folder.join("letter.eml 2")).unwrap(),
            "new"
        );
        assert_eq!(fs::read_dir(folder.join("album")).unwrap().count(), 0);
        assert_eq!(
            fs::read_to_string(folder.join("album 2/picture.jpg")).unwrap(),
            "picture"
        );
        assert!(!received.exists(), "the folder received in is removed");
    }

    #[test]
    fn a_name_always_taken_leaves_the_file_where_it_was_received() {
        let scratch = Scratch::new();
        let (received, folder) = (scratch.received(), scratch.folder());
        fs::write(received.join("letter.eml"), "new").unwrap();
        fs::write(folder.join("letter.eml"), "kept").unwrap();
        let asked = AtomicUsize::new(0);
        // A rule that gives a name something takes each time.
        let taken = |folder: &Path, name: &OsStr| {
            asked.fetch_add(1, Ordering::Relaxed);
            folder.join(name)
        };

        let (placed, failed) = place(
            Received {
                files: vec![received.join("letter.eml")],
                failed: Vec::new(),
            },
            &received,
            &folder,
            &taken,
        );

        assert_eq!(placed, Vec::<PathBuf>::new());
        assert_eq!(asked.load(Ordering::Relaxed), NAMES_ASKED);
        let failed = messages(&failed);
        assert_eq!(failed.len(), 2);
        assert!(failed[0].contains(&received.join("letter.eml").display().to_string()));
        assert!(failed[1].starts_with(&format!(
            "what else the source wrote stays in {}",
            received.display()
        )));
        assert_eq!(
            fs::read_to_string(folder.join("letter.eml")).unwrap(),
            "kept"
        );
        assert_eq!(
            fs::read_to_string(received.join("letter.eml")).unwrap(),
            "new"
        );
    }

    #[test]
    fn a_move_that_fails_gives_its_name_back() {
        let scratch = Scratch::new();
        let (received, folder) = (scratch.received(), scratch.folder());
        fs::create_dir(received.join("album")).unwrap();
        fs::write(received.join("album/picture.jpg"), "picture").unwrap();
        // Into itself: no rename can do that.
        let inside = received.join("album");
        let (placed, failed) = place(
            Received {
                files: vec![received.join("album")],
                failed: Vec::new(),
            },
            &received,
            &folder,
            &|_: &Path, name: &OsStr| inside.join(name),
        );
        assert_eq!(placed, Vec::<PathBuf>::new());
        assert!(messages(&failed)[0].starts_with(&format!(
            "{} stays where it was written, not moved to {}",
            received.join("album").display(),
            received.join("album/album").display()
        )));
        assert!(
            !received.join("album/album").exists(),
            "the name is given back"
        );
        assert!(received.join("album/picture.jpg").exists());
    }
}
