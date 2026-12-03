//! What KDE's Ark drags out of an archive (issue #28). Its drag carries no
//! files: only where Ark answers on the session bus, and the object there
//! that extracts (`application/x-kde-ark-dndextract-service` and `-path`,
//! read by gpui: `PromiseKeeper::Ark`). The program it is dropped on asks
//! it, as Dolphin does, to extract what is selected in it into a folder
//! (`org.kde.ark.DndExtract.extractSelectedFilesTo`, the folder's path),
//! and Ark extracts in its own time, with its own progress and questions,
//! and says nothing once done: the folder's watcher shows what arrives.
//!
//! Asked on a connection of its own with a call timeout: an Ark that hangs
//! must not hold the shared one (`bus`) for good.

use std::path::Path;

use skwir_core::words;
#[cfg(target_os = "linux")]
use skwir_core::words::Folder;

/// Ark's interface that extracts what is dragged out of it.
#[cfg(target_os = "linux")]
const INTERFACE: &str = "org.kde.ark.DndExtract";
/// Its one method, given the folder's path.
#[cfg(target_os = "linux")]
const METHOD: &str = "extractSelectedFilesTo";

/// Ask the Ark at `service` (its bus name), through its object `object`,
/// to extract what is selected in it into `folder`. Returns once Ark has
/// taken the request, not once it has extracted. Waits on the bus: call
/// from a worker.
///
/// # Errors
/// What Ark's drag named is no bus name or object path, the folder's path
/// is not text the bus can carry, or Ark did not answer.
pub fn extract_into(service: &str, object: &str, folder: &Path) -> anyhow::Result<()> {
    imp::extract_into(service, object, folder)
}

/// Why Ark was not asked, or did not take it.
#[cfg(target_os = "linux")]
fn not_asked(folder: &Path, error: impl std::fmt::Display) -> anyhow::Error {
    words!(
        ark_not_asked = "Ark could not extract into { $folder }: { $error }",
        folder = Folder::of(folder),
        error = error.to_string(),
        note = "Said when files dragged out of Ark (KDE's archive manager) were dropped in a folder and Ark, asked to extract them there, did not answer or refused. folder: where they were dropped; error: why, in English."
    )
    .into()
}

/// The error of a drop from Ark that cannot be asked of it on this system.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn not_here() -> std::io::Error {
    skwir_core::system::not_yet_words(words!(
        ark_not_yet = "Extracting what is dragged out of Ark is not available on { $system } yet",
        system = skwir_core::system::named(),
        note = "Said when files dragged out of Ark (KDE's archive manager) are dropped where the session bus it answers on does not exist."
    ))
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{INTERFACE, METHOD, not_asked};
    use std::path::Path;
    use std::time::Duration;

    /// How long Ark may take to take the request: it starts its extraction
    /// and answers.
    const PATIENCE: Duration = Duration::from_secs(10);

    pub(super) fn extract_into(service: &str, object: &str, folder: &Path) -> anyhow::Result<()> {
        let bus = zbus::blocking::connection::Builder::session()
            .map(|builder| builder.method_timeout(PATIENCE))
            .and_then(zbus::blocking::connection::Builder::build)
            .map_err(|error| not_asked(folder, error))?;
        ask(&bus, Some(service), object, folder)
    }

    /// [`extract_into`] on `bus`, of `service` where the bus routes by name.
    pub(super) fn ask(
        bus: &zbus::blocking::Connection,
        service: Option<&str>,
        object: &str,
        folder: &Path,
    ) -> anyhow::Result<()> {
        let service = service
            .map(zbus::names::BusName::try_from)
            .transpose()
            .map_err(|error| not_asked(folder, error))?;
        let object = zbus::zvariant::ObjectPath::try_from(object)
            .map_err(|error| not_asked(folder, error))?;
        // The bus carries text: a folder whose path is no UTF-8 cannot be
        // named to Ark.
        let path = folder
            .to_str()
            .ok_or_else(|| not_asked(folder, "its path is not UTF-8"))?;
        bus.call_method(service, object, Some(INTERFACE), METHOD, &(path,))
            .map(drop)
            .map_err(|error| not_asked(folder, error))
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use std::path::Path;

    pub(super) fn extract_into(_: &str, _: &str, _: &Path) -> anyhow::Result<()> {
        Err(super::not_here().into())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use skwir_core::words::Words;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// A stand-in for Ark's extracting object: what it was asked.
    struct Ark(Arc<Mutex<Vec<String>>>);

    #[zbus::interface(name = "org.kde.ark.DndExtract")]
    impl Ark {
        #[zbus(name = "extractSelectedFilesTo")]
        fn extract_selected_files_to(&self, path: String) {
            self.0.lock().unwrap().push(path);
        }
    }

    /// A connection asking the stand-in served at `object`, and the
    /// stand-in's.
    fn serve(
        object: &str,
        asked: Arc<Mutex<Vec<String>>>,
    ) -> (zbus::blocking::Connection, zbus::blocking::Connection) {
        let (theirs, ours) = std::os::unix::net::UnixStream::pair().unwrap();
        let object = object.to_owned();
        let server = std::thread::spawn(move || {
            zbus::blocking::connection::Builder::async_io_unix_stream(theirs)
                .server(zbus::Guid::generate())
                .unwrap()
                .p2p()
                .serve_at(object, Ark(asked))
                .unwrap()
                .build()
                .unwrap()
        });
        let client = zbus::blocking::connection::Builder::async_io_unix_stream(ours)
            .p2p()
            .method_timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        (client, server.join().unwrap())
    }

    /// Ark is asked to extract into the folder dropped on, by its whole
    /// path, whatever its name holds.
    #[test]
    fn ark_is_asked_to_extract_into_the_folder() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (bus, _ark) = serve("/DndExtract/0", Arc::clone(&asked));
        let folder = Path::new("/home/someone/it's a “folder” #1");
        imp::ask(&bus, None, "/DndExtract/0", folder).unwrap();
        assert_eq!(*asked.lock().unwrap(), [folder.display().to_string()]);
    }

    /// What Ark's drag named that is no object path, an object that is not
    /// there, a bus name that is none, and a folder that is no UTF-8 are
    /// said, Ark never asked.
    #[test]
    fn what_cannot_be_asked_is_said() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (bus, _ark) = serve("/DndExtract/0", Arc::clone(&asked));
        let folder = Path::new("/tmp/x");
        assert!(imp::ask(&bus, None, "not a path", folder).is_err());
        assert!(imp::ask(&bus, None, "/DndExtract/7", folder).is_err());
        assert!(imp::ask(&bus, Some("not a bus name!"), "/DndExtract/0", folder).is_err());
        let not_utf8 =
            std::path::PathBuf::from(skwir_core::os_path::from_bytes(b"/tmp/caf\xe9".to_vec()));
        let refused = imp::ask(&bus, None, "/DndExtract/0", &not_utf8).unwrap_err();
        assert!(
            Words::of_error(refused).english().contains("not UTF-8"),
            "said why"
        );
        assert!(asked.lock().unwrap().is_empty());
    }
}
