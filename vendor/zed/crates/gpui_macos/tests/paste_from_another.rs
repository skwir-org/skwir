//! SKWIR: how long another application takes to paste 100,000 files this
//! one put on a pasteboard (0100), said in the output (Skwir's ADR-062).
//! The reader is this program again, asked to read (`read <pasteboard>
//! <files>`), while this one's main thread runs AppKit's loop, as an
//! application's does: a test of the library cannot, its main thread being
//! the test harness's. A pasteboard of its own: the user's is not touched.
//!
//! It timed the same files promised too (2026-12-13, GitHub's Mac runner):
//! put on the pasteboard in 1.7 s rather than 5.1 s, but not pasted within
//! 300 s, where made at once they were read in 10 s. A Mac's URLs are made
//! at once since.

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::PathBuf;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use gpui_macos::Pasteboard;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRunLoop};

    const FILES: usize = 100_000;

    /// How long a paste may take before it is said too slow to measure.
    const PATIENCE: Duration = Duration::from_secs(300);

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        if let [_, read, name, files] = args.as_slice()
            && read == "read"
        {
            read_as_another(name, files.parse().expect("a count of files"));
            return;
        }
        let mtm = MainThreadMarker::new().expect("a test of its own runs on the main thread");
        // An application, as the one that copies is.
        let _app = NSApplication::sharedApplication(mtm);
        let paths: Vec<PathBuf> = (0..FILES)
            .map(|n| PathBuf::from(format!("/data/many/file {n}.txt")))
            .collect();
        let text = paths
            .iter()
            .map(|path| path.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");

        let pasteboard = Pasteboard::unique();
        let asked = Instant::now();
        pasteboard.write_files(&paths, &text);
        let written = asked.elapsed();
        let pasted = pasted_by_another(&pasteboard);
        pasteboard.clear();

        println!(
            "pasteboard: another application pasted {FILES} files put on the pasteboard \
             in {written:?}: {pasted}"
        );
        assert!(!pasted.starts_with("not"), "the paste did not end");
    }

    /// What another process says of pasting the files on `pasteboard`,
    /// this one running AppKit's loop meanwhile.
    fn pasted_by_another(pasteboard: &Pasteboard) -> String {
        let me = std::env::current_exe().expect("this program");
        let mut reader = gpui_util::new_std_command(me)
            .args(["read", &pasteboard.name(), &FILES.to_string()])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the reader started");
        let asked = Instant::now();
        let run_loop = NSRunLoop::currentRunLoop();
        loop {
            if let Some(status) = reader.try_wait().expect("the reader waited for") {
                let mut said = String::new();
                if let Some(mut out) = reader.stdout.take() {
                    use std::io::Read as _;
                    out.read_to_string(&mut said).expect("the reader's answer");
                }
                assert!(status.success(), "the reader failed: {said}");
                return format!("{} (all told, {:?})", said.trim(), asked.elapsed());
            }
            if asked.elapsed() > PATIENCE {
                let _ = reader.kill();
                let _ = reader.wait();
                return format!("not pasted within {PATIENCE:?}");
            }
            let soon = NSDate::dateWithTimeIntervalSinceNow(0.05);
            // SAFETY: a static AppKit's Foundation defines.
            run_loop.runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &soon);
        }
    }

    /// The reader: the URLs on the pasteboard `name`, as an application
    /// pasting files reads them, and how long that took.
    fn read_as_another(name: &str, files: usize) {
        let pasteboard = Pasteboard::named(name);
        let asked = Instant::now();
        let read = pasteboard.read_urls().len();
        let took = asked.elapsed();
        assert_eq!(read, files, "every file read");
        println!("its URLs read in {took:?}");
    }
}
