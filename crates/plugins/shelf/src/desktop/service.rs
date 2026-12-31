//! The desktop's shelf as asked over the bus: `docs/shelf-service.md`,
//! from Skwir's side. A connection and what is read of its answers; when
//! each is asked is [`super::Desk`]'s.

use std::collections::HashMap;
use std::path::PathBuf;

use skwir_core::CancelToken;
use skwir_platform::uri;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use super::mirror::has_uri;

/// The service's name, and its interface's.
pub(super) const NAME: &str = "sh.mandara.Shelf1";
pub(super) const PATH: &str = "/sh/mandara/Shelf1";

/// How many files one call adds at most (the interface's own bound), and
/// how many one names to take off or to follow.
pub(super) const ADDED: usize = 500;
pub(super) const NAMED: usize = 5_000;
/// The most files taken from a desktop: past it, its list is as one cut
/// short.
const LISTED: usize = 50_000;

/// What an item or a shelf says besides: nothing Skwir knows yet.
pub(super) type More = HashMap<String, OwnedValue>;

/// A shelf as listed: its id, whether it is minimized, what else it says,
/// and its files (id, URI, whether a folder, what else each says).
pub(super) type Listed = (u64, bool, More, Vec<(u64, String, bool, More)>);

/// What the desktop holds.
#[derive(Debug, Default)]
pub(super) struct Holds {
    pub(super) revision: u64,
    /// It holds more than it lists: one not listed may be there still.
    pub(super) cut: bool,
    /// Each item's id and its path, those of files on this computer.
    pub(super) items: Vec<(u64, PathBuf)>,
}

/// What became of one file named in a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Became {
    /// It is on the shelf as this item: added, there already, or followed.
    /// 0 where the desktop names none.
    Held(u64),
    /// No item was where it was said to have been.
    Unheld,
    /// Its drive did not answer: nothing was done, and it may be asked
    /// again.
    Unreachable,
    /// Not taken, for a reason that stands (not there for the desktop, no
    /// room, not a file's URI) or one Skwir does not know.
    Refused,
}

impl Became {
    fn of(said: &str, item: u64) -> Self {
        match said {
            "added" | "held" | "moved" => Became::Held(item),
            "unheld" => Became::Unheld,
            "unreachable" => Became::Unreachable,
            _ => Became::Refused,
        }
    }
}

/// The service coming and going, and its word that it changed.
pub(super) fn rules() -> zbus::Result<Vec<zbus::MatchRule<'static>>> {
    let signal = || zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal);
    Ok(vec![
        signal()
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(0, NAME)?
            .build(),
        signal()
            .sender(NAME)?
            .path(PATH)?
            .interface(NAME)?
            .member("Changed")?
            .build(),
    ])
}

/// Who serves the desktop's shelf now. Asked of the bus, so a program that
/// is only installed is never started for it.
pub(super) fn owner(bus: &Connection) -> zbus::Result<Option<String>> {
    let name = zbus::names::BusName::try_from(NAME)?;
    match zbus::blocking::fdo::DBusProxy::new(bus)?.get_name_owner(name) {
        Ok(owner) => Ok(Some(owner.to_string())),
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The desktop's shelf, as the program `owner` serves it.
pub(super) struct Service<'a> {
    pub(super) bus: &'a Connection,
    pub(super) owner: &'a str,
    pub(super) stop: &'a CancelToken,
}

impl Service<'_> {
    /// One call, none once stopped: what was to be told in several is left
    /// at those made.
    fn call<B>(&self, method: &str, body: &B) -> anyhow::Result<zbus::Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        anyhow::ensure!(!self.stop.is_cancelled(), "stopped");
        Ok(self
            .bus
            .call_method(Some(self.owner), PATH, Some(NAME), method, body)?)
    }

    /// What is on its shelves, one after another.
    pub(super) fn list(&self) -> anyhow::Result<Holds> {
        let answer = self.call("List", &())?;
        let (revision, cut, shelves): (u64, bool, Vec<Listed>) = answer.body().deserialize()?;
        let count: usize = shelves.iter().map(|(.., files)| files.len()).sum();
        let items = shelves
            .into_iter()
            .flat_map(|(.., files)| files)
            .take(LISTED)
            .filter_map(|(id, uri, ..)| Some((id, uri::local_path_of(&uri)?)))
            .filter(|(_, path)| has_uri(path))
            .collect();
        Ok(Holds {
            revision,
            cut: cut || count > LISTED,
            items,
        })
    }

    /// Take items off, by their ids.
    pub(super) fn remove(&self, items: &[u64]) -> anyhow::Result<()> {
        self.call("Remove", &(items,)).map(drop)
    }

    /// Say where files are now: what became of each, in their order.
    pub(super) fn moved(&self, files: &[(u64, PathBuf, PathBuf)]) -> anyhow::Result<Vec<Became>> {
        let uris: Vec<(String, String)> = files
            .iter()
            .map(|(_, from, to)| (uri::file_uri(from), uri::file_uri(to)))
            .collect();
        let answer = self.call("Moved", &(uris,))?;
        let (_, said): (u64, Vec<String>) = answer.body().deserialize()?;
        let became = files
            .iter()
            .zip(said)
            .map(|((id, ..), said)| Became::of(&said, *id));
        whole(became.collect(), files.len())
    }

    /// Shelve files: what became of each, in their order.
    pub(super) fn add(&self, files: &[(PathBuf, u64)]) -> anyhow::Result<Vec<Became>> {
        let uris: Vec<String> = files.iter().map(|(path, _)| uri::file_uri(path)).collect();
        let answer = self.call("Add", &(0u64, uris))?;
        let (_, said): (u64, Vec<(String, u64, u64)>) = answer.body().deserialize()?;
        let became = said
            .into_iter()
            .map(|(said, _, item)| Became::of(&said, item));
        whole(became.collect(), files.len())
    }
}

/// An answer that does not say what became of each of `asked` files says
/// nothing.
fn whole(became: Vec<Became>, asked: usize) -> anyhow::Result<Vec<Became>> {
    anyhow::ensure!(
        became.len() == asked,
        "it answers for {} of {asked} files",
        became.len()
    );
    Ok(became)
}
