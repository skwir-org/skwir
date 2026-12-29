//! Toolkit-independent previews shared by document and media plugins.
//! Providers run only on workers, once per request, never while painting rows.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::{CancelToken, op::EntryRef, thumbs::Image};

mod held;
pub use held::{FileSource, HEAD, Held, HeldSlot, ReadSeek, Reader, TAIL, WHOLE, WHOLE_FULL};

#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PreviewRequest {
    pub entry: EntryRef,
    pub mime: Option<String>,
    /// One-based document page.
    pub page: u32,
    /// Seek position; `None` asks for a representative video frame.
    pub seconds: Option<f64>,
    /// Bound both image dimensions; backends impose their own upper limit too.
    pub max_side: u32,
    /// The size body text is read at, in pixels, for a provider that lays
    /// text out into pages (a book laid out by `MuPDF`); `None` is its own
    /// default. Pictures and fixed pages ignore it: they are zoomed instead.
    #[serde(default)]
    pub text_size: Option<f32>,
    /// The box the picture is shown in, width by height in device pixels,
    /// for a provider that knows a picture's shape before decoding it (a
    /// film's frame): it asks no more than the picture covers there, so a
    /// landscape film in a tall panel is as wide as the panel, not as tall.
    /// `max_side` bounds it still; `None` is `max_side` alone.
    #[serde(default)]
    pub fit: Option<(u32, u32)>,
    /// What was read of the file (ADR-101), shared by the request's clones
    /// and read on the first ask ([`PreviewRequest::held`]): providers read
    /// it, never the path. A request an agent sends gets one on the worker.
    #[serde(skip)]
    #[schemars(skip)]
    pub held: HeldSlot,
}

impl PreviewRequest {
    /// What is held of the file asked about: its first bytes read now if
    /// nothing was, one open (on a worker, in its lane). Name it by
    /// [`Held::path`], read it through the platform's readers, which take
    /// it as they take a path.
    ///
    /// # Errors
    /// When the entry is gone, is not a regular file, or cannot be read.
    pub fn held(&self) -> std::io::Result<Arc<Held>> {
        self.held.of(&self.entry)
    }

    /// What lives exactly as long as the preview shows the file asked
    /// about: a provider ties to it what it keeps for that file (an
    /// archive's helper, which holds the archive open), so nothing
    /// outlives the preview or keeps a file on a drive being ejected busy.
    /// Cancelled once the last clone of the request's slot goes; a
    /// retargeted request (`retarget`) has its own.
    pub fn shown(&self) -> &crate::CancelToken {
        self.held.shown()
    }

    /// Ask about another file (a member, a converted file): what was held
    /// and answered of the one before stays with the requests that carry
    /// it.
    pub fn retarget(&mut self, entry: EntryRef, mime: Option<String>) {
        self.entry = entry;
        self.mime = mime;
        self.held = self.held.emptied();
    }

    /// A request about a file named `path` whose bytes are `bytes`, never
    /// read from it: `path` may lead nowhere. What a test gives a provider
    /// to prove it reads what is held (ADR-101), and nothing else.
    pub fn holding(
        path: impl Into<std::path::PathBuf>,
        bytes: impl Into<Arc<[u8]>>,
        mime: Option<&str>,
    ) -> PreviewRequest {
        let path = path.into();
        let entry = EntryRef {
            id: crate::FileId::new(0, 0),
            path: path.clone(),
            only_name: false,
        };
        let held = Arc::new(Held::of_bytes(path, bytes));
        PreviewRequest {
            held: HeldSlot::holding(entry.clone(), held),
            entry,
            mime: mime.map(str::to_owned),
            page: 1,
            seconds: None,
            max_side: 1024,
            text_size: None,
            fit: None,
        }
    }

    /// Whether `provider` accepts this request, asked once per file, type
    /// and registry revision: every stage of a preview shares the answer.
    /// A way of looking (`PreviewProvider::way`) is never chosen by type:
    /// only when named (`InspectRequest::provider`).
    fn accepted_by(&self, provider: &dyn PreviewProvider, revision: u64) -> bool {
        provider.way().is_none()
            && self.held.accepted(
                &self.entry,
                self.mime.as_deref(),
                provider.id(),
                revision,
                || provider.accepts(self),
            )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum PreviewInfo {
    Document {
        page: u32,
        pages: u32,
    },
    Video {
        seconds: f64,
        duration: Option<f64>,
        /// The film's own size, when the picture was asked smaller (at the
        /// size it is shown at): what it is laid out by and can be had at.
        #[serde(default)]
        size: Option<(u32, u32)>,
    },
    /// A picture another program drew at a size of its choosing (a desktop
    /// thumbnailer, for a format skwir does not decode): what it drew is all
    /// there is. `width` × `height` is the picture's own size when the file
    /// says it, else the size drawn.
    Picture {
        width: u32,
        height: u32,
    },
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub image: Image,
    pub info: PreviewInfo,
}

/// A member of a container, written out as a file of its own so that it can
/// be previewed as what it is.
#[derive(Clone, Debug)]
pub struct Member {
    /// The member's own name: a label for the panel, never a path.
    pub name: String,
    /// Where the provider wrote it, inside the directory it was given; or,
    /// with `own_file`, where it already is.
    pub path: std::path::PathBuf,
    /// The member is a file of its own that the container only names (a
    /// playlist's track): nothing was written, and nothing is removed.
    pub own_file: bool,
}

/// A file shown in another's place: one of a format skwir shows (a PDF,
/// a picture, Markdown, a table), which a provider made of the file asked
/// for (ADR-047). The panel previews it as it would that file.
#[derive(Clone, Debug)]
pub struct Converted {
    /// Where it is: kept by the provider for as long as it may be shown.
    pub path: std::path::PathBuf,
    /// Its type, read from its name and bytes as any file's is.
    pub mime: Option<String>,
    /// Why its links are not followed, when they are not: a plugin from
    /// outside skwir that may not use the network made it, and a link the
    /// user clicks would carry what it read where it pleases. Said where
    /// a click on one is refused.
    pub closed_links: Option<crate::words::Words>,
}

/// Another way of looking at what a provider accepts, offered beside the
/// entry's own preview by a button of its own (ADR-133: a history of
/// commits): asked by role, never by a plugin's name (`Previews::ways`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// The button's label, said where it is drawn.
    pub label: crate::words::Words,
    /// What its tooltip says it shows, its source named (a history read
    /// from Git), said where it is drawn.
    pub tip: crate::words::Words,
    /// The button's icon, by the toolbar's name.
    pub icon: &'static str,
    /// Whether it looks at folders too, not only at files.
    pub folders: bool,
}

pub trait PreviewProvider: Send + Sync {
    fn id(&self) -> &'static str;
    /// Another way of looking at what it accepts, offered by a button
    /// (`Way`): such a provider shows only what it is asked for by name,
    /// and `accepts` says whether it looks at the entry, on a worker,
    /// without reading what the file holds (a folder has nothing to read).
    fn way(&self) -> Option<Way> {
        None
    }
    /// Fallback providers sort after format-specific providers, including on re-enable.
    fn priority(&self) -> i32 {
        0
    }
    /// Whether it shows any file as its bytes, whatever the file is: the
    /// view a preview offers for every file (View as hex), asked by role,
    /// never by a plugin's name (`Previews::bytes_view`).
    fn shows_bytes(&self) -> bool {
        false
    }
    /// Whether it shows what it accepts as media, a film or a track: a
    /// still of it (`render`), and a player when one opens (`open_media`).
    /// The panel asks for the picture while the player opens, so neither
    /// waits for the other.
    fn media(&self) -> bool {
        false
    }
    fn accepts(&self, request: &PreviewRequest) -> bool;
    /// Whether it draws `request`'s picture where the panel, which decodes
    /// it itself and so is not offered to `accepts`, failed to (a photo
    /// the system's decoder refused in the HEIF helper, a JPEG XL its
    /// decoder does not read): asked only then (`Previews::instead_of_own`,
    /// ADR-174), on a worker.
    fn draws_instead(&self, _request: &PreviewRequest) -> bool {
        false
    }
    fn render(&self, _request: &PreviewRequest, _cancel: &CancelToken) -> anyhow::Result<Preview> {
        anyhow::bail!("This provider uses structured previews")
    }
    fn inspect(
        &self,
        _request: &PreviewRequest,
        _view: &crate::inspection::InspectRequest,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<crate::inspection::Inspection>> {
        Ok(None)
    }
    /// Decode a picture an inspection named for later
    /// (`inspection::Picture::Later`), when the view shows it. `request` and
    /// `view` are those the inspection answered; `key` is the provider's own
    /// and never a filesystem path it has not checked.
    fn picture(
        &self,
        _request: &PreviewRequest,
        _view: &crate::inspection::InspectRequest,
        _key: &str,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<crate::thumbs::Image>> {
        Ok(None)
    }
    /// Whether what [`Self::extract`] writes is private whatever holds the
    /// container: a decrypted file's (ADR-172, 5). The caller then gives
    /// `into` in the session's runtime folder, never the cache.
    fn members_private(&self) -> bool {
        false
    }
    /// A container writes the member its rows call `target` into `into`, a
    /// private directory the caller owns and removes, under a name of the
    /// provider's choosing: a member's own name is a label, never a path.
    /// The caller previews the file like any other, so an archived picture
    /// zooms and an attached PDF opens in the reader. `None` means targets are
    /// not files here (a book's chapters) and `inspect` handles them. `view`
    /// is how the member is to be looked at: written out whole past the
    /// quick bounds when the user asked (`InspectRequest::whole`).
    fn extract(
        &self,
        _request: &PreviewRequest,
        _view: &crate::inspection::InspectRequest,
        _target: &str,
        _into: &std::path::Path,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Member>> {
        Ok(None)
    }
    /// A player for the file; its frames as `accepts` says the window
    /// draws them (ADR-180).
    fn open_media(
        &self,
        _request: &PreviewRequest,
        _accepts: crate::media::Accepts,
        _lifetime: &CancelToken,
        _wake: crate::location::Waker,
    ) -> anyhow::Result<Option<Arc<dyn crate::media::MediaSession>>> {
        Ok(None)
    }
    fn open_document(
        &self,
        _request: &PreviewRequest,
        _lifetime: &CancelToken,
    ) -> anyhow::Result<Option<Arc<dyn crate::document::DocumentSession>>> {
        Ok(None)
    }
    /// The file shown in this one's place (ADR-047), asked before anything
    /// else: the panel previews it, by whichever provider shows its type,
    /// once. `None`: the provider shows the file itself.
    fn converted(
        &self,
        _request: &PreviewRequest,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Converted>> {
        Ok(None)
    }
}

/// The provider an inspection goes to, and the pictures it names come back
/// to: the one `view.provider` names, or the first that accepts.
fn inspector<'a>(
    request: &'a PreviewRequest,
    view: &'a crate::inspection::InspectRequest,
) -> impl Fn(&dyn PreviewProvider, u64) -> bool + 'a {
    |p, revision| {
        view.provider
            .as_deref()
            .map_or_else(|| request.accepted_by(p, revision), |id| p.id() == id)
    }
}

#[derive(Clone)]
struct Registered {
    owner: String,
    provider: Arc<dyn PreviewProvider>,
    lifetime: CancelToken,
}

#[derive(Default)]
pub struct Previews {
    providers: RwLock<Vec<Registered>>,
    revision: AtomicU64,
}

impl Previews {
    /// The one dispatch every call shares: the first provider `chosen`
    /// picks (in priority order) runs `call` under a token that also
    /// follows the provider's registration, and a result that arrives after
    /// cancellation is refused, so a disabled provider cannot answer late.
    /// The first chosen provider owns the presentation: a reader without a
    /// result must not be displaced by a lower-priority fallback.
    fn dispatch<T>(
        &self,
        cancel: &CancelToken,
        chosen: impl Fn(&dyn PreviewProvider, u64) -> bool,
        call: impl FnOnce(&dyn PreviewProvider, &CancelToken) -> anyhow::Result<T>,
    ) -> anyhow::Result<Option<T>> {
        anyhow::ensure!(!cancel.is_cancelled(), "preview cancelled");
        let (providers, revision) = self.providers();
        let Some(p) = providers
            .into_iter()
            .find(|p| chosen(&*p.provider, revision))
        else {
            return Ok(None);
        };
        let cancel = cancel.linked(&p.lifetime);
        anyhow::ensure!(!cancel.is_cancelled(), "preview cancelled");
        let result = call(&*p.provider, &cancel)?;
        anyhow::ensure!(!cancel.is_cancelled(), "preview cancelled");
        Ok(Some(result))
    }

    /// Blocking worker entry point. Disabling a provider cancels its active
    /// requests; re-enabling gets a fresh lifetime and cannot revive old jobs.
    pub fn render(
        &self,
        request: &PreviewRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Preview>> {
        self.dispatch(
            cancel,
            |p, revision| request.accepted_by(p, revision),
            |p, cancel| p.render(request, cancel),
        )
    }

    /// `request`'s picture drawn by the first provider that draws one the
    /// panel failed to decode itself (`PreviewProvider::draws_instead`),
    /// `None` where none does. Blocking, on a worker.
    pub fn instead_of_own(
        &self,
        request: &PreviewRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Preview>> {
        self.dispatch(
            cancel,
            |p, _| p.way().is_none() && p.draws_instead(request),
            |p, cancel| p.render(request, cancel),
        )
    }

    /// The provider `view.provider` names, or the first that accepts.
    pub fn inspect(
        &self,
        request: &PreviewRequest,
        view: &crate::inspection::InspectRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<crate::inspection::Inspection>> {
        let inspection = self
            .dispatch(cancel, inspector(request, view), |p, cancel| {
                p.inspect(request, view, cancel)
            })?
            .flatten();
        if let Some(inspection) = &inspection {
            inspection.prepare_fonts();
        }
        Ok(inspection)
    }

    /// The provider that answered the inspection decodes the picture it
    /// named: the same choice as `inspect`.
    pub fn picture(
        &self,
        request: &PreviewRequest,
        view: &crate::inspection::InspectRequest,
        key: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        Ok(self
            .dispatch(cancel, inspector(request, view), |p, cancel| {
                p.picture(request, view, key, cancel)
            })?
            .flatten())
    }

    /// Whether what the provider that showed the container writes out of
    /// it is private whatever the container's drive: a decrypted file's
    /// (`PreviewProvider::members_private`).
    pub fn members_private(
        &self,
        request: &PreviewRequest,
        view: &crate::inspection::InspectRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<bool> {
        Ok(self
            .dispatch(cancel, inspector(request, view), |p, _| {
                Ok(p.members_private())
            })?
            .unwrap_or(false))
    }

    /// The provider that showed the container extracts from it: the one
    /// `view.provider` names, or the first that accepts.
    pub fn extract(
        &self,
        request: &PreviewRequest,
        view: &crate::inspection::InspectRequest,
        target: &str,
        into: &std::path::Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Member>> {
        // The provider that showed the container: the one its view names
        // (a way of looking, chosen by name), or the type's.
        Ok(self
            .dispatch(cancel, inspector(request, view), |p, cancel| {
                p.extract(request, view, target, into, cancel)
            })?
            .flatten())
    }

    /// The file the provider that owns `request` shows in its place
    /// (`PreviewProvider::converted`), if it shows another.
    pub fn converted(
        &self,
        request: &PreviewRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Converted>> {
        Ok(self
            .dispatch(
                cancel,
                |p, revision| request.accepted_by(p, revision),
                |p, cancel| p.converted(request, cancel),
            )?
            .flatten())
    }

    /// Whether the provider that shows `request` shows it as media
    /// (`PreviewProvider::media`): the one `open_media` and `render` go to.
    pub fn media(&self, request: &PreviewRequest) -> bool {
        let (providers, revision) = self.providers();
        providers
            .iter()
            .find(|p| request.accepted_by(&*p.provider, revision))
            .is_some_and(|p| p.provider.media())
    }

    /// Blocking startup on a scheduler worker; subsequent controls are nonblocking.
    pub fn open_media(
        &self,
        request: &PreviewRequest,
        accepts: crate::media::Accepts,
        lifetime: &CancelToken,
        wake: crate::location::Waker,
    ) -> anyhow::Result<Option<Arc<dyn crate::media::MediaSession>>> {
        Ok(self
            .dispatch(
                lifetime,
                |p, revision| request.accepted_by(p, revision),
                |p, lifetime| p.open_media(request, accepts, lifetime, wake),
            )?
            .flatten())
    }

    /// Open an optional reader session on a worker. Its lifetime follows both
    /// the preview and the provider registration, independent of page requests.
    pub fn open_document(
        &self,
        request: &PreviewRequest,
        lifetime: &CancelToken,
    ) -> anyhow::Result<Option<Arc<dyn crate::document::DocumentSession>>> {
        Ok(self
            .dispatch(
                lifetime,
                |p, revision| request.accepted_by(p, revision),
                |p, lifetime| p.open_document(request, lifetime),
            )?
            .flatten())
    }

    pub fn register(&self, owner: &str, provider: Arc<dyn PreviewProvider>) {
        let mut providers = self.providers.write();
        providers.push(Registered {
            owner: owner.into(),
            provider,
            lifetime: CancelToken::new(),
        });
        providers.sort_by_key(|p| std::cmp::Reverse(p.provider.priority()));
        self.revision.fetch_add(1, Ordering::Release);
    }

    /// Withdraw one of `owner`'s providers, `id`, leaving its others (and
    /// the sessions they opened) as they are: an owner of several refreshes
    /// only the one a changed preference concerns.
    pub fn unregister(&self, owner: &str, id: &str) {
        self.providers.write().retain(|p| {
            if p.owner == owner && p.provider.id() == id {
                p.lifetime.cancel();
                false
            } else {
                true
            }
        });
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn unregister_owner(&self, owner: &str) {
        self.providers.write().retain(|p| {
            if p.owner == owner {
                p.lifetime.cancel();
                false
            } else {
                true
            }
        });
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    /// The providers as registered, with the revision they are at: an
    /// answer kept for one revision is not one for the next.
    fn providers(&self) -> (Vec<Registered>, u64) {
        let providers = self.providers.read();
        (providers.clone(), self.revision.load(Ordering::Acquire))
    }

    /// The ways of looking (`PreviewProvider::way`) that look at
    /// `request`'s entry, a folder's (`folder`) or a file's, in priority
    /// order: each asked whether it accepts it, which may read the disk
    /// (where a repository is), so on a worker.
    pub fn ways(
        &self,
        request: &PreviewRequest,
        folder: bool,
        cancel: &CancelToken,
    ) -> Vec<(&'static str, Way)> {
        let (providers, _) = self.providers();
        let mut ways = Vec::new();
        for registered in providers {
            if cancel.is_cancelled() {
                break;
            }
            if registered.lifetime.is_cancelled() {
                continue;
            }
            let provider = &*registered.provider;
            if let Some(way) = provider.way()
                && (way.folders || !folder)
                && provider.accepts(request)
            {
                ways.push((provider.id(), way));
            }
        }
        ways
    }

    /// Whether the way of looking `id` looks at `request`'s entry: its
    /// provider accepts it. On a worker, as `ways`.
    pub fn offers(&self, request: &PreviewRequest, id: &str) -> bool {
        let (providers, _) = self.providers();
        providers.iter().any(|registered| {
            let provider = &*registered.provider;
            !registered.lifetime.is_cancelled()
                && provider.id() == id
                && provider.way().is_some()
                && provider.accepts(request)
        })
    }

    /// Whether a provider shows `request`'s file as what it is: one that
    /// takes it by its type, as a preview chooses, other than the view of
    /// any file's bytes (View as hex). Asked once per file and type, as
    /// every stage of its preview is (`PreviewRequest::accepted_by`), so
    /// the preview that follows asks nothing again. Reads the file as
    /// `accepts` may: on a worker.
    pub fn shows(&self, request: &PreviewRequest) -> bool {
        let (providers, revision) = self.providers();
        providers.iter().any(|registered| {
            !registered.lifetime.is_cancelled()
                && !registered.provider.shows_bytes()
                && request.accepted_by(&*registered.provider, revision)
        })
    }

    /// The provider that shows any file as its bytes (View as hex), if one
    /// is registered (`PreviewProvider::shows_bytes`).
    pub fn bytes_view(&self) -> Option<&'static str> {
        self.providers
            .read()
            .iter()
            .find(|p| p.provider.shows_bytes())
            .map(|p| p.provider.id())
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.providers
            .read()
            .iter()
            .map(|p| p.provider.id())
            .collect()
    }

    /// Every provider that takes `request`'s file by its type, first the
    /// one that shows it, with its owner and priority: which of them
    /// competes for a file. Asked as a preview asks (`accepted_by`): a way
    /// of looking (a history), which looks at any file it finds in its
    /// place, competes for none. Reads the file as `accepts` may: call
    /// from a worker.
    pub fn accepting(&self, request: &PreviewRequest) -> Vec<(String, &'static str, i32)> {
        let (providers, revision) = self.providers();
        providers
            .iter()
            .filter(|p| !p.lifetime.is_cancelled() && request.accepted_by(&*p.provider, revision))
            .map(|p| (p.owner.clone(), p.provider.id(), p.provider.priority()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Words;
    use std::time::Duration;

    struct SlowProvider(crossbeam_channel::Sender<()>);
    impl PreviewProvider for SlowProvider {
        fn inspect(
            &self,
            req: &PreviewRequest,
            _: &crate::inspection::InspectRequest,
            cancel: &CancelToken,
        ) -> anyhow::Result<Option<crate::inspection::Inspection>> {
            self.render(req, cancel)?;
            Ok(Some(crate::inspection::Inspection::default()))
        }
        fn id(&self) -> &'static str {
            "slow"
        }
        fn accepts(&self, _: &PreviewRequest) -> bool {
            true
        }
        fn open_media(
            &self,
            request: &PreviewRequest,
            _: crate::media::Accepts,
            lifetime: &CancelToken,
            _: crate::location::Waker,
        ) -> anyhow::Result<Option<Arc<dyn crate::media::MediaSession>>> {
            self.render(request, lifetime)?;
            Ok(None)
        }
        fn open_document(
            &self,
            request: &PreviewRequest,
            lifetime: &CancelToken,
        ) -> anyhow::Result<Option<Arc<dyn crate::document::DocumentSession>>> {
            self.render(request, lifetime)?;
            Ok(None)
        }
        fn render(&self, _: &PreviewRequest, cancel: &CancelToken) -> anyhow::Result<Preview> {
            self.0.send(()).unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !cancel.is_cancelled() && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            anyhow::ensure!(cancel.is_cancelled(), "cancellation never arrived");
            // Even if a provider returns late, the registry rejects this result.
            Ok(Preview {
                image: Image {
                    width: 1,
                    height: 1,
                    rgba: vec![0; 4].into(),
                },
                info: PreviewInfo::Document { page: 1, pages: 1 },
            })
        }
    }

    /// A provider that accepts every file: by its type, or as a way of
    /// looking (`way`).
    struct Everything(&'static str, bool);
    impl PreviewProvider for Everything {
        fn id(&self) -> &'static str {
            self.0
        }
        fn way(&self) -> Option<Way> {
            self.1.then(|| Way {
                label: Words::as_written("History"),
                tip: crate::words::Words::default(),
                icon: "history",
                folders: true,
            })
        }
        fn accepts(&self, _: &PreviewRequest) -> bool {
            true
        }
    }

    /// A way of looking at a file competes for no file: what takes it by
    /// its type is asked one way, everywhere (`accepted_by`), so a picture
    /// in a repository is still read ahead as one.
    #[test]
    fn a_way_of_looking_takes_no_file_by_its_type() {
        let previews = Previews::default();
        let request = PreviewRequest {
            entry: EntryRef::new(crate::FileId::new(1, 1), "/repo/a.png"),
            mime: Some("image/png".into()),
            page: 1,
            seconds: None,
            max_side: 128,
            text_size: None,
            fit: None,
            held: HeldSlot::default(),
        };
        previews.register("history", Arc::new(Everything("way", true)));
        assert!(previews.accepting(&request).is_empty());
        assert!(!previews.shows(&request));
        let ways = previews.ways(&request, false, &CancelToken::new());
        assert_eq!(ways.len(), 1);
        assert!(previews.offers(&request, "way"));
        previews.register("type", Arc::new(Everything("by-type", false)));
        let accepting = previews.accepting(&request);
        assert_eq!(accepting.len(), 1);
        assert_eq!(accepting[0].1, "by-type");
    }

    /// A provider that draws pictures the panel failed to decode, and
    /// accepts none (`draws_instead`).
    struct Instead;
    impl PreviewProvider for Instead {
        fn id(&self) -> &'static str {
            "instead"
        }
        fn accepts(&self, _: &PreviewRequest) -> bool {
            false
        }
        fn draws_instead(&self, request: &PreviewRequest) -> bool {
            request.mime.as_deref() == Some("image/heic")
        }
        fn render(&self, _: &PreviewRequest, _: &CancelToken) -> anyhow::Result<Preview> {
            Ok(Preview {
                image: Image {
                    width: 1,
                    height: 1,
                    rgba: Arc::from(vec![9u8, 9, 9, 255]),
                },
                info: PreviewInfo::Picture {
                    width: 1,
                    height: 1,
                },
            })
        }
    }

    /// What draws a picture the panel failed to decode is asked only then:
    /// it takes no file by its type, and draws only what it says it draws.
    #[test]
    fn a_picture_the_panel_failed_to_decode_is_drawn_instead() {
        let previews = Previews::default();
        let request = |mime: &str| PreviewRequest {
            entry: EntryRef::new(crate::FileId::new(1, 1), "/photos/a photo’s.heic"),
            mime: Some(mime.into()),
            page: 1,
            seconds: None,
            max_side: 128,
            text_size: None,
            fit: None,
            held: HeldSlot::default(),
        };
        previews.register("pictures", Arc::new(Instead));
        let cancel = CancelToken::new();
        let heic = request("image/heic");
        assert!(!previews.shows(&heic));
        assert!(previews.render(&heic, &cancel).unwrap().is_none());
        let drawn = previews.instead_of_own(&heic, &cancel).unwrap().unwrap();
        assert_eq!(&drawn.image.rgba[..], &[9, 9, 9, 255]);
        let png = request("image/png");
        assert!(previews.instead_of_own(&png, &cancel).unwrap().is_none());
        previews.unregister_owner("pictures");
        assert!(previews.instead_of_own(&heic, &cancel).unwrap().is_none());
    }

    #[test]
    fn disabling_cancels_in_flight_work_and_reenable_has_a_fresh_lifetime() {
        let previews = Arc::new(Previews::default());
        let (tx, rx) = crossbeam_channel::bounded(1);
        let provider = Arc::new(SlowProvider(tx));
        let request = PreviewRequest {
            entry: EntryRef::new(crate::FileId::new(1, 1), "/synthetic.pdf"),
            mime: None,
            page: 1,
            seconds: None,
            max_side: 128,
            text_size: None,
            fit: None,
            held: HeldSlot::default(),
        };
        for attempt in 0..8 {
            previews.register("test", provider.clone());
            let service = Arc::clone(&previews);
            let req = request.clone();
            let worker = std::thread::spawn(move || {
                if attempt < 2 {
                    service.render(&req, &CancelToken::new()).map(|_| ())
                } else if attempt < 4 {
                    service.open_document(&req, &CancelToken::new()).map(|_| ())
                } else if attempt < 6 {
                    service
                        .open_media(
                            &req,
                            crate::media::Accepts::default(),
                            &CancelToken::new(),
                            Arc::new(|| {}),
                        )
                        .map(|_| ())
                } else {
                    service
                        .inspect(
                            &req,
                            &crate::inspection::InspectRequest::default(),
                            &CancelToken::new(),
                        )
                        .map(|_| ())
                }
            });
            rx.recv_timeout(Duration::from_secs(2)).unwrap();
            previews.unregister_owner("test");
            assert!(
                worker
                    .join()
                    .unwrap()
                    .unwrap_err()
                    .to_string()
                    .contains("cancelled")
            );
            assert!(previews.ids().is_empty());
        }
        assert!(
            previews
                .render(&request, &CancelToken::new())
                .unwrap()
                .is_none()
        );
    }
}
