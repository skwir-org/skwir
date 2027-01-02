//! The tags of the files inside an archive (`keys::PART_TAGS`, ADR-186),
//! kept there beside each as a store of notes keeps a file's beside it on a
//! disk (`notes::MemberNotes`: `TagSpaces`' `.ts/page.jpg.json`). One pass
//! over the archive lists it and reads what keeps notes, nothing else of it;
//! an archive with none costs its listing. What a part is, and which members
//! are parts, is the plugin's that shows the archive: a comic's pages, any
//! other's files.
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use skwir_core::CancelToken;
use skwir_core::entry::Value;
use skwir_core::fields::TaggedPart;
use skwir_core::notes::{NoteStores, Notes};

use super::{Bounds, Member, MemberUnread, Session};

/// The most one member that keeps notes is read to: more than any tool
/// writes of one file.
const NOTES_BYTES: i64 = 1 << 20;

/// Whether the tags of files inside archives are read at all: a store that
/// keeps them there is among those read.
pub fn are_read(notes: &NoteStores) -> bool {
    !notes.in_archives().is_empty()
}

/// What an answer is kept as, changed with what is read or how it is kept.
const FORMAT: u8 = 1;

/// What an answer depends on beside the archive itself, for
/// `FieldProvider::version`: which stores are read, the order names are
/// counted in, and what else its parts depend on (`parts`: the pictures a
/// comic's pages can be). The same number for the same ones from one run to
/// the next (FNV-1a, which no release changes).
pub fn version(notes: &NoteStores, parts: &[u8]) -> u32 {
    let stores = notes.in_archives();
    let order = skwir_core::collate::current().locale().unwrap_or_default();
    std::iter::once(FORMAT)
        .chain(
            stores
                .iter()
                .flat_map(|store| store.id().bytes().chain([0])),
        )
        .chain(order.bytes().chain([0]))
        .chain(parts.iter().copied())
        .fold(0x811c_9dc5, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
}

/// The tags of the parts of the archive at `path`, as `keys::PART_TAGS`
/// holds them: `parts` says which members are parts, in the order they are
/// counted in, of those the archive's preview shows (its quick listing);
/// `named` where a part is said by its name. `None` where none has a tag.
/// An error where the archive could not be read far enough to know: it is
/// not kept, and the file stays unread. On a worker, in the archive's lane.
pub fn read(
    path: &Path,
    notes: &NoteStores,
    named: bool,
    parts: impl FnOnce(&[Member]) -> Vec<Member>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Value>> {
    let stores = notes.in_archives();
    if stores.is_empty() {
        return Ok(None);
    }
    let lifetime = cancel.child();
    let session = Session::open(path, &lifetime)?;
    let listing = session.list(Bounds::QUICK, cancel)?;
    let parts = parts(&listing.members);
    if parts.is_empty() {
        return Ok(None);
    }
    // A long archive's notes may be past what its preview lists: a tool adds
    // them after the files.
    let whole = if listing.complete {
        Arc::clone(&listing)
    } else {
        session.list(Bounds::WHOLE, cancel)?
    };
    anyhow::ensure!(
        whole.complete,
        "an archive too long to list whole: its tags are not known"
    );
    let members: HashMap<&str, &Member> = whole
        .members
        .iter()
        .filter(|m| m.regular && !m.encrypted && m.size <= NOTES_BYTES)
        .map(|m| (m.name.as_str(), m))
        .collect();
    // Of several parts with one name, the last: the one extracting the
    // archive leaves beside what keeps its notes. So each is read for one
    // part, however often a name is repeated.
    let named_last: HashMap<&str, usize> = parts
        .iter()
        .enumerate()
        .map(|(p, part)| (part.name.as_str(), p))
        .collect();
    // What keeps notes, in the archive's order: read on from one to the
    // next, a compressed archive is read once. Each with the part and the
    // store it is of.
    let mut wanted: Vec<(&Member, usize, usize)> = Vec::new();
    for (&name, &p) in &named_last {
        for (s, store) in stores.iter().enumerate() {
            if let Some(kept) = store.in_archives()
                && let Some(&member) = members.get(kept.beside(name).as_str())
            {
                wanted.push((member, p, s));
            }
        }
    }
    wanted.sort_unstable_by_key(|(member, p, s)| (member.index, *p, *s));
    let mut each: Vec<Vec<(usize, Notes)>> = vec![Vec::new(); parts.len()];
    let mut left = Bounds::WHOLE.binary_input();
    for (member, p, s) in wanted {
        let bytes = match session.read_one(member, Bounds::QUICK, cancel) {
            Ok(bytes) => bytes,
            // One damaged: the others say what they say.
            Err(error) if error.is::<MemberUnread>() => {
                tracing::debug!(%error, "notes in an archive not read");
                continue;
            }
            Err(error) => return Err(error),
        };
        left = left
            .checked_sub(bytes.len())
            .ok_or_else(|| anyhow::anyhow!("more notes in an archive than are read"))?;
        // A format that gives no size is measured here.
        if bytes.len() as u64 > NOTES_BYTES.unsigned_abs() {
            continue;
        }
        if let Some(mut found) = stores[s].in_archives().and_then(|kept| kept.read(&bytes)) {
            found.clean_tags();
            each[p].push((s, found));
        }
    }
    let tagged: Vec<TaggedPart> = (1u32..)
        .zip(&parts)
        .zip(each)
        .map(|((number, part), mut each)| {
            // Together, in the order the stores are read, as a file's on a
            // disk are.
            each.sort_by_key(|(s, _)| *s);
            let mut all = Notes::default();
            for (_, notes) in each {
                all.merge(notes);
            }
            TaggedPart {
                part: number,
                name: Arc::from(part.name.as_str()),
                tags: all.tags.into_iter().map(|tag| tag.name.into()).collect(),
            }
        })
        .collect();
    Ok(TaggedPart::value(&tagged, named))
}

/// Whether the member `name` is no file of the archive's own but what a tool
/// left in it: in a Mac's `__MACOSX`, or hidden (an `AppleDouble` twin, a
/// thumbnail, a cache, what keeps notes).
pub fn left_beside(name: &str) -> bool {
    name.split('/')
        .any(|part| (part.starts_with('.') && part != "." && part != "..") || part == "__MACOSX")
}
