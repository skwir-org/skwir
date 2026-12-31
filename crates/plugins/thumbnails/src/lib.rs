//! skwir plugin: thumbnails. Registers, in order, the freedesktop cache
//! (read and write-back), the in-process image decoder, the desktop's
//! installed thumbnailers, and `ImageMagick` as the last resort, into the
//! core thumbnail service. The same thumbnailers (on macOS and Windows
//! the system's own: Quick Look, the shell's), then `ImageMagick`, preview
//! the pictures skwir does not decode (`Pictures`). Thumbnailers and
//! `ImageMagick` run isolated (ADR-031).
//!
//! Settings: `thumbnails.write_cache` (bool, default true; where the
//! desktop shares its cache, Linux's: on a Mac and Windows what Skwir
//! draws is kept in its own cache, always), `thumbnails.budget_mb`
//! (integer, default 64), `thumbnails.imagemagick` (bool, default
//! true) and `thumbnails.folder_covers` (what a folder is shown by:
//! `inside`, the default, `cover` or `off`; ADR-177, [`covers`]) and
//! `thumbnails.folder_cover_layout` (how its pictures are laid on the
//! folder's front: `pile`, the default, `fan` or `one`).

mod covers;

#[cfg(target_os = "linux")]
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use skwir_core::App;
use skwir_core::cancel::CancelToken;
use skwir_core::plugin::{Plugin, Requirement};
use skwir_core::preview::{Preview, PreviewInfo, PreviewProvider, PreviewRequest};
use skwir_core::scheduler::Priority;
use skwir_core::settings::SettingSpec;
use skwir_core::thumbs::{Image, Stage, ThumbRequest, ThumbnailProvider};
use skwir_core::words;
use skwir_platform::magick::Magick;
use skwir_platform::thumb_providers::{self, FreedesktopCache, ImageDecoder, Thumbnailers};
use skwir_platform::thumbnails::ThumbSize;

const ID: &str = "thumbnails";
const WRITE_CACHE: &str = "thumbnails.write_cache";
const BUDGET_MB: &str = "thumbnails.budget_mb";
const IMAGEMAGICK: &str = "thumbnails.imagemagick";

/// The plugin.
#[derive(Default)]
pub struct ThumbnailsPlugin {
    thumbnailers: Arc<Discovered>,
    /// Looks for encrypted volumes opened, while the plugin is on.
    #[cfg(target_os = "linux")]
    sweeping: std::sync::Mutex<Option<Sweeping>>,
}

/// Called as a mount comes or goes.
#[cfg(target_os = "linux")]
type Sweeping = Arc<dyn Fn() + Send + Sync>;

/// Remove from the desktop's cache, which anyone reads, the thumbnails
/// Skwir left there of the encrypted volumes open now, before it kept them
/// sealed (ADR-172, 6): once for each volume, as it is first seen. Each is
/// noted in `slot`, by its id, hashed as every key there.
#[cfg(target_os = "linux")]
fn sweep(
    cache: &skwir_platform::thumbnails::ThumbCache,
    slot: &skwir_core::cache::CacheSlot,
    cancel: &CancelToken,
) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let noted = |id: &str| format!("swept.{id}").into_bytes();
    // Left as any folder's now, it is looked for again once it no longer is.
    for (_, id) in slot.keeper().confidential_mounts().iter() {
        if slot.keeper().chosen(id) == skwir_core::sealed::Keeping::Open {
            let _ = slot.ours().remove(&noted(id));
        }
    }
    let mut open = slot.keeper().private_mounts();
    open.retain(|(_, id)| slot.ours().get(&noted(id)).is_none());
    if open.is_empty() {
        return;
    }
    let (points, ids): (Vec<_>, Vec<_>) = open.into_iter().unzip();
    let Some(removed) = cache.remove_ours_below(&points, cancel) else {
        return;
    };
    tracing::debug!(removed, "thumbnails of encrypted volumes removed");
    for id in ids {
        if let Err(error) = slot.ours().put(&noted(&id), b"1") {
            tracing::debug!(%error, "an encrypted volume looked at is not noted");
        }
    }
}

/// The desktop's thumbnailers and `ImageMagick`. Finding them reads every
/// `.thumbnailer` file and runs `ImageMagick`, which registration must not
/// do: a worker fills this once, and until then the providers accept
/// nothing; files asked for meanwhile are asked again once it is filled
/// (`Thumbnails::providers_changed`). Kept across settings changes and
/// re-enabling.
#[derive(Default)]
struct Discovered {
    started: AtomicBool,
    found: OnceLock<Thumbnailers>,
    magick: OnceLock<Option<Magick>>,
}

impl Discovered {
    fn magick(&self) -> Option<&Magick> {
        self.magick.get().and_then(Option::as_ref)
    }
}

impl ThumbnailProvider for Discovered {
    fn id(&self) -> &'static str {
        "thumbnailers"
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        self.found.get().is_some_and(|t| t.accepts(req))
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        match self.found.get() {
            Some(t) => t.thumbnail(req, cancel),
            None => Ok(None),
        }
    }
}

/// `ImageMagick`, the last resort: a picture nothing else drew (ADR-031).
struct Converted(Arc<Discovered>);

impl ThumbnailProvider for Converted {
    fn id(&self) -> &'static str {
        "imagemagick"
    }

    fn stage(&self) -> Stage {
        Stage::LastResort
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        self.0
            .magick()
            .zip(mime_of(req))
            .is_some_and(|(magick, mime)| magick.draws(&mime))
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let (Some(magick), Some(mime)) = (self.0.magick(), mime_of(req)) else {
            return Ok(None);
        };
        magick.thumbnail(&req.entry.path, &mime, req.size.pixels(), cancel)
    }
}

/// The type of a request: the caller's, else the name's.
fn mime_of(req: &ThumbRequest) -> Option<String> {
    match &req.mime {
        Some(mime) => Some(mime.to_string()),
        None => skwir_platform::mime::by_name(req.entry.path.file_name()?).map(|m| m.0),
    }
}

/// Pictures skwir does not decode itself (HEIF and AVIF without the
/// HEIF helper, a raw file that carries no JPEG, told from its first
/// bytes: `thumb_providers::decodes_file`, ADR-148; a Photoshop file)
/// previewed as the desktop's thumbnailer draws them, or on macOS and
/// Windows the system (Quick Look, the shell's thumbnail handlers, which
/// no `.thumbnailer` file names: ADR-174), else as
/// `ImageMagick` does, at the largest size the thumbnail cache knows, and
/// kept there like any thumbnail so the next look, and other applications,
/// find it drawn. A 3D model is one too (`pictured`): what f3d or Blender
/// draws of it.
struct Pictures {
    thumbnailers: Arc<Discovered>,
    /// Whether the system draws thumbnails of its own
    /// (`system_thumbs::AVAILABLE`: macOS, Windows), asked after the
    /// desktop's thumbnailers and before `ImageMagick`, as the grid asks.
    system: bool,
    /// Whether `ImageMagick` may draw what no thumbnailer does.
    magick: bool,
    /// The thumbnails' cache: the desktop's on Linux, Skwir's own
    /// elsewhere (`FreedesktopCache::desktop`).
    cache: FreedesktopCache,
}

/// What the preview asks a thumbnailer to draw.
const PICTURE_SIZE: ThumbSize = ThumbSize::XXLarge;

/// Whether skwir decodes the file `req` asks of type `mime` itself: told
/// by its first bytes, which the preview holds, for a raw file
/// (`thumb_providers::decodes_file`); one that cannot be read is left to
/// the panel, which says why.
fn decoded(req: &PreviewRequest, mime: &str) -> bool {
    if !skwir_platform::raw::is_raw(mime) {
        return thumb_providers::decodes(mime);
    }
    req.held().map_or(true, |held| {
        thumb_providers::decodes_file(mime, held.head())
    })
}

impl PreviewProvider for Pictures {
    fn id(&self) -> &'static str {
        "desktop-pictures"
    }

    /// A fallback: a provider that reads the format itself goes first.
    fn priority(&self) -> i32 {
        -50
    }

    fn accepts(&self, req: &PreviewRequest) -> bool {
        req.mime.as_deref().is_some_and(|mime| {
            pictured(mime)
                && !decoded(req, mime)
                && (self.claimed(mime) || self.system || self.converted(mime).is_some())
        })
    }

    /// A picture skwir decodes but failed to (a photo the system's decoder
    /// refused in the HEIF helper, which decoded a sample: ADR-174), drawn
    /// as one it does not decode is.
    fn draws_instead(&self, req: &PreviewRequest) -> bool {
        req.mime.as_deref().is_some_and(|mime| {
            pictured(mime) && (self.claimed(mime) || self.system || self.converted(mime).is_some())
        })
    }

    fn render(&self, req: &PreviewRequest, cancel: &CancelToken) -> anyhow::Result<Preview> {
        let held = req.held()?;
        let path = held.path();
        let mime = req.mime.as_deref().unwrap_or_default();
        let cached = self.cache.load(path, PICTURE_SIZE);
        let image = if let Some(image) = cached {
            image
        } else {
            // A thumbnailer reads the file by its path: a remote's, as it
            // was read once (ADR-101). The cache keeps it by its own, and
            // the version read.
            let (_, modified) = held.version();
            self.draw(
                path,
                &held.path_for_program(cancel)?,
                modified,
                mime,
                cancel,
            )?
        };
        // Only a picture has a camera's size to read.
        let written = mime
            .starts_with("image/")
            .then(|| skwir_platform::exif::dimensions(&held))
            .flatten();
        let (width, height) = own_size(written, (image.width, image.height));
        Ok(Preview {
            image,
            info: PreviewInfo::Picture { width, height },
        })
    }
}

/// Whether a file of type `mime` is something to look at, which a
/// thumbnailer's picture shows: an image, a 3D model (the `model` media
/// type: STL, glTF, STEP, IGES), or what the MIME database draws as a
/// picture (`Kind::Image`: a Blender file, a 3MF package).
fn pictured(mime: &str) -> bool {
    mime.starts_with("image/")
        || mime.starts_with("model/")
        || skwir_platform::mime::is_kind(
            &skwir_platform::mime::Mime(mime.to_owned()),
            skwir_platform::mime::Kind::Image,
        )
}

impl Pictures {
    /// Whether a desktop thumbnailer draws pictures of type `mime`.
    fn claimed(&self, mime: &str) -> bool {
        self.thumbnailers
            .found
            .get()
            .is_some_and(|t| t.claims(mime))
    }

    /// `ImageMagick`, if it may draw pictures of type `mime`.
    fn converted(&self, mime: &str) -> Option<&Magick> {
        self.thumbnailers
            .magick()
            .filter(|magick| self.magick && magick.draws(mime))
    }

    /// The picture of the file at `path` drawn by its thumbnailer, else by
    /// the system (Quick Look, the shell), else by `ImageMagick` (when the
    /// others failed too), each handed `program` to read, and kept in the
    /// cache for `path` as it was at `modified`.
    fn draw(
        &self,
        path: &std::path::Path,
        program: &std::path::Path,
        modified: Option<std::time::SystemTime>,
        mime: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<Image> {
        let pixels = PICTURE_SIZE.pixels();
        let mut failed = None;
        let mut drawn = None;
        if let Some(thumbnailers) = self.thumbnailers.found.get().filter(|t| t.claims(mime)) {
            match thumbnailers.draw(program, mime, pixels, cancel) {
                Ok(image) => drawn = Some(image),
                Err(error) => failed = Some(error),
            }
        }
        // The system's answer is a picture or none: none, unless cancelled,
        // leaves it to `ImageMagick`.
        if drawn.is_none() && self.system {
            match skwir_platform::system_thumbs::draw(program, pixels, cancel) {
                Ok(Some(image)) => drawn = Some(Some(image)),
                Ok(None) if cancel.is_cancelled() => drawn = Some(None),
                Ok(None) => {}
                Err(error) => failed = Some(error),
            }
        }
        if drawn.is_none()
            && let Some(magick) = self.converted(mime)
        {
            drawn = Some(magick.draw(program, mime, pixels, cancel)?);
        }
        let image = match (drawn, failed) {
            (Some(Some(image)), _) => image,
            (Some(None), _) => anyhow::bail!("cancelled"),
            (None, Some(error)) => return Err(error),
            (None, None) => anyhow::bail!(words!(
                thumbnails_none_draws = "No thumbnailer draws this picture",
                note = "An error in place of a picture's preview: no installed program (a thumbnailer, ImageMagick) draws its type."
            )),
        };
        if let Some(modified) = modified {
            self.cache.keep(path, PICTURE_SIZE, &image, modified);
        }
        Ok(image)
    }
}

/// The picture's own size, as its camera wrote it (`written`), standing the
/// way the thumbnailer drew it (`drawn`): a camera writes the sensor's
/// size, a thumbnailer turns the picture upright. Without one, what was
/// drawn.
fn own_size(written: Option<(u32, u32)>, drawn: (u32, u32)) -> (u32, u32) {
    let Some((width, height)) = written else {
        return drawn;
    };
    if (width > height) == (drawn.0 > drawn.1) || drawn.0 == drawn.1 {
        (width, height)
    } else {
        (height, width)
    }
}

fn budget(app: &App) {
    let budget_mb = app
        .settings
        .get::<i64>(BUDGET_MB)
        .unwrap_or(64)
        .clamp(4, 4096);
    app.thumbnails
        .set_budget(usize::try_from(budget_mb).unwrap_or(64) << 20);
}

/// Offer "Share generated thumbnails", where the desktop shares its
/// cache (`FreedesktopCache::desktop`): Linux.
#[cfg(target_os = "linux")]
fn declare_sharing(app: &App) {
    app.settings.declare(
        SettingSpec::toggle(
            WRITE_CACHE,
            words!(
                thumbnails_write_cache = "Share generated thumbnails",
                note = "A setting's title: whether thumbnails Skwir makes are kept where other applications find them."
            ),
            words!(
                thumbnails_write_cache_description = "Store new thumbnails in the desktop's thumbnail cache so other applications reuse them."
            ),
            true,
        )
        .page(skwir_core::settings::page::VIEWS)
        .section(skwir_core::settings::section::THUMBNAILS),
    );
}

impl ThumbnailsPlugin {
    /// The providers, in order: the cache first, then the decoder, then
    /// the system's thumbnails (macOS, Windows) or the desktop's
    /// thumbnailers (Linux), and `ImageMagick` last of all (its stage).
    fn providers(&self, app: &App) {
        let magick = app.settings.get::<bool>(IMAGEMAGICK).unwrap_or(true);
        app.thumbnails.unregister_owner(ID);
        // The desktop's cache, which other programs share, on Linux;
        // Skwir's own elsewhere, which keeps every thumbnail shown, the
        // system's too (`FreedesktopCache::desktop`).
        #[cfg(target_os = "linux")]
        let cache =
            FreedesktopCache::desktop(app.settings.get::<bool>(WRITE_CACHE).unwrap_or(true));
        #[cfg(not(target_os = "linux"))]
        let cache = FreedesktopCache::own(&app.cache.namespace(ID));
        // Whatever the cache, and whether or not it is written: a
        // confidential volume's go to Skwir's, sealed (ADR-172).
        let cache = cache.sealing_in(&app.cache.namespace(ID));
        app.thumbnails.register(ID, Arc::new(cache.clone()));
        // A folder's cover, made of what the others make (ADR-177).
        app.thumbnails.register(
            ID,
            Arc::new(covers::Covers {
                mode: covers::Mode::of(app.settings.get::<String>(covers::KEY).as_deref()),
                layout: covers::Layout::of(
                    app.settings.get::<String>(covers::LAYOUT_KEY).as_deref(),
                ),
                names: skwir_core::stand_ins::StandIns::of_settings(&app.settings),
                thumbnails: Arc::downgrade(&app.thumbnails),
            }),
        );
        app.thumbnails.register(ID, Arc::new(ImageDecoder));
        // The system's own (Quick Look, the Windows shell; ADR-041), where
        // a Linux desktop's thumbnailers are.
        if skwir_platform::system_thumbs::AVAILABLE {
            app.thumbnails.register(
                ID,
                Arc::new(skwir_platform::system_thumbs::SystemThumbnails),
            );
        }
        app.thumbnails.register(
            ID,
            Arc::clone(&self.thumbnailers) as Arc<dyn ThumbnailProvider>,
        );
        if magick {
            app.thumbnails
                .register(ID, Arc::new(Converted(Arc::clone(&self.thumbnailers))));
        }
        app.previews.unregister(ID, "desktop-pictures");
        app.previews.register(
            ID,
            Arc::new(Pictures {
                thumbnailers: Arc::clone(&self.thumbnailers),
                system: skwir_platform::system_thumbs::AVAILABLE,
                magick,
                cache,
            }),
        );
    }
}

impl Plugin for ThumbnailsPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(thumbnails_plugin_title = "Thumbnails")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            thumbnails_plugin_description = "Thumbnails from their cache, an image decoder, the system's thumbnailers and ImageMagick"
        )
    }

    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn requirements(&self) -> Vec<Requirement> {
        vec![Requirement::program(
            "magick",
            words!(
                thumbnails_requirement_magick = "Pictures no thumbnailer draws (Photoshop and GIMP images, some raw files…)",
                note = "What stops working without ImageMagick, in the settings' list of what a plugin needs. Photoshop and GIMP are programs' names."
            ),
        )]
        .into_iter()
        .chain(skwir_platform::sandbox::PROGRAM.map(|program| {
            Requirement::program(
                program,
                words!(
                    thumbnails_requirement_sandbox = "Thumbnailers and ImageMagick run isolated",
                    note = "What stops working without the sandbox program (bubblewrap), in the settings' list of what a plugin needs: thumbnailers and ImageMagick are not run without it."
                ),
            )
        }))
        .collect()
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|k| k == BUDGET_MB) {
            budget(app);
        }
        // Only some providers depend on them, but the order matters, so
        // the list is registered again; nothing is discovered again.
        if keys.iter().any(|k| k == WRITE_CACHE || k == IMAGEMAGICK) {
            self.providers(app);
        }
        // What covers are made of: each made again (ADR-177).
        if keys
            .iter()
            .any(|k| k == covers::KEY || k == covers::LAYOUT_KEY || k == skwir_core::stand_ins::KEY)
        {
            self.providers(app);
            app.thumbnails.covers_changed();
        }
    }

    fn follows_settings(&self) -> &'static [&'static str] {
        &[skwir_core::stand_ins::KEY]
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Programs])
    }
    fn register(&self, app: &App) {
        // Offered where the desktop shares its cache: elsewhere nothing
        // else would read what is shared, and Skwir keeps its own.
        #[cfg(target_os = "linux")]
        declare_sharing(app);
        app.settings.declare(
            SettingSpec::integer(
                BUDGET_MB,
                words!(
                    thumbnails_budget = "Memory budget",
                    note = "A setting's title: how much memory thumbnails may take, in megabytes."
                ),
                (
                    words!(
                        thumbnails_budget_description = "Decoded thumbnails kept in memory."
                    ),
                    words!(
                        thumbnails_budget_description_more = "Higher values scroll large image folders more smoothly.",
                        note = "What a setting's description says after its first sentence, in its tooltip."
                    ),
                ),
                64,
                (4, 4096),
            )
            .unit(skwir_core::settings::unit::megabytes)
            .step(16)
            .page(skwir_core::settings::page::VIEWS)
            .section(skwir_core::settings::section::THUMBNAILS),
        );
        app.settings.declare(
            SettingSpec::toggle(
                IMAGEMAGICK,
                words!(
                    thumbnails_imagemagick = "Use ImageMagick",
                    note = "A setting's title. ImageMagick is a program's name."
                ),
                (
                    words!(
                        thumbnails_imagemagick_description = "Draw with ImageMagick, when it is installed, the thumbnails and previews of the pictures no thumbnailer draws.",
                        note = "ImageMagick is a program's name."
                    ),
                    words!(
                        thumbnails_imagemagick_description_more = "It reads Photoshop and GIMP images, the camera raw files Skwir does not read, HEIC and AVIF where Skwir's HEIF helper is not installed, and more, isolated from your files and the network.",
                        note = "Photoshop and GIMP are programs' names; HEIC and AVIF are formats' names. Skwir's HEIF helper is the program Skwir reads HEIC and AVIF pictures with, installed apart (skwir-heif)."
                    ),
                ),
                true,
            )
            .page(skwir_core::settings::page::VIEWS)
            .section(skwir_core::settings::section::THUMBNAILS),
        );
        app.settings.declare(
            SettingSpec::choice_words(
                covers::KEY,
                words!(
                    thumbnails_folder_covers = "Folders",
                    note = "A setting's title, among the thumbnails': what a folder is shown by in the grid."
                ),
                (
                    words!(
                        thumbnails_folder_covers_description = "In the grid, show a folder by pictures from inside it."
                    ),
                    words!(
                        thumbnails_folder_covers_description_more = "The pictures are laid on the folder's icon: its cover in front, a file of a name the folder preview looks for (cover.jpg, folder.png), then its first pictures; where it holds folders alone, its first folder's. A folder with an icon of its own keeps it.",
                        note = "What a setting's description says after its first sentence, in its tooltip. The folder preview: the setting naming the files a folder's preview shows."
                    ),
                ),
                covers::INSIDE,
                vec![
                    (
                        covers::INSIDE,
                        words!(
                            thumbnails_folder_covers_inside = "Pictures from inside",
                            note = "A choice of what a folder is shown by in the grid: its cover, else pictures it holds."
                        ),
                    ),
                    (
                        covers::COVER,
                        words!(
                            thumbnails_folder_covers_cover = "Its cover only",
                            note = "A choice of what a folder is shown by in the grid: only a file named as its cover (cover.jpg, folder.png)."
                        ),
                    ),
                    (
                        covers::OFF,
                        words!(
                            thumbnails_folder_covers_off = "Its icon",
                            note = "A choice of what a folder is shown by in the grid: the folder's icon, no picture."
                        ),
                    ),
                ],
            )
            .page(skwir_core::settings::page::VIEWS)
            .section(skwir_core::settings::section::THUMBNAILS),
        );
        app.settings.declare(
            SettingSpec::choice_words(
                covers::LAYOUT_KEY,
                words!(
                    thumbnails_folder_cover_layout = "Pictures on folders",
                    note = "A setting's title, among the thumbnails': how the pictures a folder is shown by are laid on its icon in the grid."
                ),
                (
                    words!(
                        thumbnails_folder_cover_layout_description = "How a folder's pictures are laid on its icon."
                    ),
                    words!(
                        thumbnails_folder_cover_layout_description_more = "Pile lays its first picture on two more, each a little higher; Fan holds it in front of two more leaning out to either side; One shows it alone. A folder with fewer than three pictures shows one.",
                        note = "What a setting's description says after its first sentence, in its tooltip. Pile, Fan and One are the setting's choices."
                    ),
                ),
                covers::PILE,
                vec![
                    (
                        covers::PILE,
                        words!(
                            thumbnails_folder_cover_layout_pile = "Pile",
                            note = "A choice of how a folder's pictures are laid on its icon: the first on two more, each a little higher."
                        ),
                    ),
                    (
                        covers::FAN,
                        words!(
                            thumbnails_folder_cover_layout_fan = "Fan",
                            note = "A choice of how a folder's pictures are laid on its icon: the first in front of two more leaning out to either side."
                        ),
                    ),
                    (
                        covers::ONE,
                        words!(
                            thumbnails_folder_cover_layout_one = "One",
                            note = "A choice of how a folder's pictures are laid on its icon: its first picture alone."
                        ),
                    ),
                ],
            )
            // A folder's cover alone is one picture.
            .under_choice(covers::KEY, &[covers::INSIDE])
            .page(skwir_core::settings::page::VIEWS)
            .section(skwir_core::settings::section::THUMBNAILS),
        );
        budget(app);
        self.providers(app);
        #[cfg(target_os = "linux")]
        if let Some(cache) = skwir_platform::thumbnails::ThumbCache::desktop() {
            let (scheduler, slot) = (app.scheduler.clone(), app.cache.namespace(ID));
            let lifetime = app.lifetime().child();
            let look: Sweeping = Arc::new(move || {
                let (cache, slot, cancel) = (cache.clone(), slot.clone(), lifetime.child());
                scheduler.spawn(
                    Priority::Background,
                    "thumbnails.sweep",
                    cancel.clone(),
                    move || sweep(&cache, &slot, &cancel),
                );
            });
            app.cache.keeper().tell_of_mounts(&look);
            look();
            let mut sweeping = (self.sweeping.lock()).unwrap_or_else(PoisonError::into_inner);
            *sweeping = Some(look);
        }
        if !self.thumbnailers.started.swap(true, Ordering::AcqRel) {
            let discovered = Arc::clone(&self.thumbnailers);
            let service = Arc::clone(&app.thumbnails);
            let kept = app.cache.namespace(ID);
            app.scheduler.spawn(
                Priority::Background,
                "thumbnailers.discover",
                app.lifetime().child(),
                move || {
                    // Whether Skwir's HEIF helper works here, which decides
                    // whose its pictures are (ADR-148): asked first, and
                    // what was asked meanwhile asked again.
                    if skwir_platform::heif::probe() {
                        service.providers_changed();
                    }
                    // The desktop's `.thumbnailer` files, Linux's: a
                    // Mac's and Windows' thumbnails are the system's
                    // (`system_thumbs`).
                    #[cfg(target_os = "linux")]
                    let found = Thumbnailers::from_system();
                    #[cfg(not(target_os = "linux"))]
                    let found = Thumbnailers::new(Vec::new());
                    let any = !found.is_empty();
                    let _ = discovered.found.set(found);
                    if any {
                        service.providers_changed();
                    }
                    let magick = Magick::find_kept(Some(&kept));
                    let any = magick.is_some();
                    let _ = discovered.magick.set(magick);
                    if any {
                        service.providers_changed();
                    }
                },
            );
        }
    }

    #[cfg(target_os = "linux")]
    fn on_disable(&self, _app: &App) {
        let mut sweeping = (self.sweeping.lock()).unwrap_or_else(PoisonError::into_inner);
        *sweeping = None;
    }
}

#[cfg(test)]
// Helpers of the tests that run on Linux alone (ADR-035).
#[cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::op::EntryRef;
    use skwir_core::scheduler::{Priority, Scheduler};
    use skwir_core::thumbs::{
        Image, ThumbRequest, ThumbSize, ThumbState, ThumbnailProvider, Thumbnails,
    };
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    /// What Skwir left in the desktop's cache of an encrypted volume goes
    /// as the volume is first seen open, and is looked for once; not of one
    /// the user leaves as any folder.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_encrypted_volumes_old_thumbnails_go_once() {
        use skwir_core::sealed::Keeping;
        let tmp = tempfile::tempdir().unwrap();
        let cache = skwir_platform::thumbnails::ThumbCache::at(tmp.path().join("thumbnails"));
        let drive = tmp.path().join("a drive");
        std::fs::create_dir(&drive).unwrap();
        let photo = drive.join("photo.jpg");
        std::fs::write(&photo, "x").unwrap();
        let at = std::fs::metadata(&photo).unwrap().modified().unwrap();
        let store = || cache.store_failed(&photo, at, "tools").unwrap();
        let ours = skwir_core::cache::Cache::new(tmp.path().join("cache"));
        let slot = ours.namespace(ID);
        let cancel = CancelToken::new();
        store();
        sweep(&cache, &slot, &cancel);
        assert!(cache.failed(&photo, "tools"), "nothing told it apart");
        (ours.keeper()).stand_in_at([(drive.clone(), "a-drive".to_owned())]);
        ours.keeper().choose_by(|_| Keeping::Open);
        sweep(&cache, &slot, &cancel);
        assert!(cache.failed(&photo, "tools"), "left as any folder's");
        ours.keeper().choose_by(|_| Keeping::Drive);
        sweep(&cache, &slot, &cancel);
        assert!(!cache.failed(&photo, "tools"), "gone");
        store();
        sweep(&cache, &slot, &cancel);
        assert!(cache.failed(&photo, "tools"), "looked for once");
        ours.keeper().choose_by(|_| Keeping::Open);
        sweep(&cache, &slot, &cancel);
        ours.keeper().choose_by(|_| Keeping::Drive);
        sweep(&cache, &slot, &cancel);
        assert!(!cache.failed(&photo, "tools"), "left readable meanwhile");
    }

    fn images10k() -> Option<PathBuf> {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../bench-data/images10k");
        p.join("img-00000.png").exists().then_some(p)
    }

    fn wait_ready(t: &Arc<Thumbnails>, req: &ThumbRequest) -> Arc<Image> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match t.get(req.clone(), Priority::Visible) {
                ThumbState::Ready(img) => return img,
                ThumbState::Unavailable => panic!("unavailable: {}", req.entry.path.display()),
                ThumbState::Pending => {
                    assert!(Instant::now() < deadline, "timed out");
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    /// Whether the cache's file `cached` is written: a worker writes it
    /// once the thumbnail is shown, a moment after it is `Ready`.
    #[cfg(target_os = "linux")]
    fn written(cached: &std::path::Path) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !cached.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        cached.exists()
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(unsafe_code)]
    fn decodes_and_writes_back_to_the_cache() {
        let Some(images) = images10k() else {
            eprintln!("bench-data/images10k missing; run `just bench-gen images10k`");
            return;
        };
        let cache = tempfile::tempdir().unwrap();
        // SAFETY: one test per process under nextest; the env is ours.
        unsafe { std::env::set_var("XDG_CACHE_HOME", cache.path()) };
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(ThumbnailsPlugin::default()), &app);
        assert!(app.thumbnails.provider_ids().starts_with(&[
            "freedesktop-cache",
            "folder-covers",
            "image-decoder"
        ]));

        let src = skwir_core::os_path::canonical(images.join("img-00042.png")).unwrap();
        let req = ThumbRequest {
            entry: EntryRef::from_path(&src).unwrap(),
            mime: None,
            mtime: None,
            size: ThumbSize::Normal,
        };
        let img = wait_ready(&app.thumbnails, &req);
        assert!(img.width <= 128 && img.height <= 128);
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
        let cached = cache
            .path()
            .join("thumbnails/normal")
            .join(format!("{}.png", skwir_platform::thumbnails::key(&src)));
        assert!(
            written(&cached),
            "generated thumbnail was written back to the cache"
        );
        assert_eq!(
            skwir_platform::thumbnails::png_text_chunk(&cached, "Software").as_deref(),
            Some("skwir")
        );
        assert!(app.plugins.set_enabled(ID, false, &app));
        assert!(app.thumbnails.provider_ids().is_empty());
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(unsafe_code)]
    fn draws_a_drawing_and_writes_it_back_to_the_cache() {
        let cache = tempfile::tempdir().unwrap();
        // SAFETY: one test per process under nextest; the env is ours.
        unsafe { std::env::set_var("XDG_CACHE_HOME", cache.path()) };
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(ThumbnailsPlugin::default()), &app);
        let drawing = tmp.path().join("a drawing’s name.svg");
        std::fs::write(
            &drawing,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
                <rect width="40" height="20" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        let src = skwir_core::os_path::canonical(&drawing).unwrap();
        // Typed by its name, as a row asks.
        let req = ThumbRequest {
            entry: EntryRef::from_path(&src).unwrap(),
            mime: None,
            mtime: None,
            size: ThumbSize::Normal,
        };
        let img = wait_ready(&app.thumbnails, &req);
        assert_eq!((img.width, img.height), (128, 64), "drawn to the side");
        assert_eq!(&img.rgba[..4], &[255, 0, 0, 255]);
        let cached = cache
            .path()
            .join("thumbnails/normal")
            .join(format!("{}.png", skwir_platform::thumbnails::key(&src)));
        assert!(written(&cached), "drawn once, for every application");
    }

    /// A provider slow enough that ordering is observable, logging completions.
    struct Slow(parking_lot::Mutex<Vec<u64>>);

    impl ThumbnailProvider for Slow {
        fn id(&self) -> &'static str {
            "slow"
        }
        fn accepts(&self, _: &ThumbRequest) -> bool {
            true
        }
        fn thumbnail(
            &self,
            req: &ThumbRequest,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Image>> {
            std::thread::sleep(Duration::from_millis(3));
            self.0.lock().push(req.entry.id.ino);
            Ok(Some(Image {
                width: 1,
                height: 1,
                rgba: vec![0; 4].into(),
            }))
        }
    }

    #[test]
    fn visible_requests_finish_before_the_background_backlog() {
        let t = Thumbnails::new(Scheduler::new(2));
        let slow = Arc::new(Slow(parking_lot::Mutex::new(Vec::new())));
        t.register("test", slow.clone());
        let req = |ino: u64| ThumbRequest {
            entry: EntryRef::new(skwir_core::FileId::new(1, ino), format!("/x/{ino}")),
            mime: None,
            mtime: None,
            size: ThumbSize::Normal,
        };
        for ino in 1000..1300 {
            t.get(req(ino), Priority::Background);
        }
        for ino in 1..=20 {
            t.get(req(ino), Priority::Visible);
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while (1..=20).any(|ino| matches!(t.get(req(ino), Priority::Visible), ThumbState::Pending))
        {
            assert!(
                Instant::now() < deadline,
                "visible thumbnails never completed"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        let log = slow.0.lock();
        let last_visible = log.iter().rposition(|ino| *ino <= 20).unwrap();
        let background_before = log[..=last_visible]
            .iter()
            .filter(|ino| **ino >= 1000)
            .count();
        assert!(
            background_before <= 40,
            "{background_before} background thumbnails completed before the visible ones"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_picture_skwir_cannot_decode_is_previewed_as_its_thumbnailer_draws_it() {
        use skwir_platform::thumb_providers::ThumbnailerEntry;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        // A "HEIF" photo that is a PNG inside, and a thumbnailer that
        // draws it by copying it, as `heif-thumbnailer -s %s %i %o` would.
        let photo = dir.path().join("a photo’s name.heic");
        image::RgbImage::from_pixel(30, 20, image::Rgb([0, 128, 255]))
            .save_with_format(&photo, image::ImageFormat::Png)
            .unwrap();
        let tool = dir.path().join("draw");
        std::fs::write(&tool, "#!/bin/sh\ncp \"$2\" \"$3\"\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let discovered = Arc::new(Discovered::default());
        let _ = discovered
            .found
            .set(Thumbnailers::new(vec![ThumbnailerEntry {
                name: "heif".into(),
                try_exec: None,
                exec: format!("{} %s %i %o", tool.display()),
                mime_types: ["image/heif", "image/png", "model/stl", "text/plain"]
                    .map(str::to_owned)
                    .to_vec(),
            }]));
        let cache = skwir_platform::thumbnails::ThumbCache::at(dir.path().join("cache"));
        let pictures = Pictures {
            thumbnailers: discovered,
            system: false,
            magick: false,
            cache: FreedesktopCache::at(cache.clone(), true),
        };
        let request = |mime: &str| PreviewRequest {
            entry: EntryRef::from_path(&photo).unwrap(),
            mime: Some(mime.into()),
            page: 1,
            seconds: None,
            max_side: 2048,
            text_size: None,
            fit: None,
            held: skwir_core::preview::HeldSlot::default(),
        };
        assert!(
            !pictures.accepts(&request("image/png")),
            "skwir decodes a PNG itself"
        );
        assert!(!pictures.accepts(&request("image/jxl")), "nothing draws it");
        assert!(
            pictures.accepts(&request("model/stl")),
            "a 3D model is shown as its thumbnailer draws it"
        );
        assert!(
            !pictures.accepts(&request("text/plain")),
            "text is read, not pictured, whatever claims it"
        );
        let heif = request("image/heif");
        assert!(pictures.accepts(&heif));
        let preview = pictures.render(&heif, &CancelToken::new()).unwrap();
        assert_eq!((preview.image.width, preview.image.height), (30, 20));
        assert_eq!(
            preview.info,
            PreviewInfo::Picture {
                width: 30,
                height: 20
            }
        );
        assert!(
            cache.lookup(&photo, PICTURE_SIZE).is_some(),
            "kept in the desktop's cache"
        );
    }

    /// On macOS and Windows a picture Skwir reads no other way is previewed
    /// as the system draws its thumbnail (Quick Look, the shell; ADR-174),
    /// with no thumbnailer or `ImageMagick` installed: a HEIC no helper
    /// reads, as in issue 51, the archive's member alike (it is handed by
    /// a path as any file). Quick Look draws one on every Mac Skwir runs
    /// on; Windows only with Microsoft's HEIF extension, and without it the
    /// error that nothing drew it is right too. Wine's shell answers any
    /// file with one blank pixel (its `GetImage` is a stub).
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_picture_skwir_cannot_decode_is_previewed_as_the_system_draws_it() {
        // SAFETY: set before anything of this test's process reads its
        // environment on another thread: nextest runs each test in a
        // process of its own. No HEIF helper reads the HEIC.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("SKWIR_HEIF_WORKER", "/nonexistent/skwir-heif-worker");
        }
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("a photo’s name \u{e9}t\u{e9}.heic");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../heif-worker/tests/data/synthetic-gradient.heic"),
            &photo,
        )
        .unwrap();
        let cache = skwir_platform::thumbnails::ThumbCache::at(dir.path().join("cache"));
        let pictures = Pictures {
            thumbnailers: Arc::new(Discovered::default()),
            system: true,
            magick: false,
            cache: FreedesktopCache::at(cache.clone(), true),
        };
        let request = |mime: &str| PreviewRequest {
            entry: EntryRef::from_path(&photo).unwrap(),
            mime: Some(mime.into()),
            page: 1,
            seconds: None,
            max_side: 2048,
            text_size: None,
            fit: None,
            held: skwir_core::preview::HeldSlot::default(),
        };
        assert!(
            !pictures.accepts(&request("image/png")),
            "skwir decodes a PNG itself"
        );
        assert!(
            !pictures.accepts(&request("text/plain")),
            "text is read, not pictured"
        );
        let heic = request("image/heic");
        assert!(pictures.accepts(&heic), "the system is asked");
        if skwir_core::system::under_wine("a shell drawing thumbnails") {
            return;
        }
        let preview = match pictures.render(&heic, &CancelToken::new()) {
            Ok(preview) => preview,
            Err(error) if cfg!(windows) => {
                eprintln!("the shell drew no HEIC here: {error:#}");
                return;
            }
            Err(error) => panic!("Quick Look drew no HEIC: {error:#}"),
        };
        let (width, height) = (preview.image.width, preview.image.height);
        assert!(width.max(height) <= PICTURE_SIZE.pixels());
        assert!(
            width.abs_diff(height * 3 / 2) <= 2,
            "the picture's proportions, 3:2: {width} × {height}"
        );
        let rgba = &preview.image.rgba;
        let at = |x: u32, y: u32| {
            let i = ((y * width + x) * 4) as usize;
            [rgba[i], rgba[i + 2]]
        };
        let [r, b] = at(width / 2, 1);
        assert!(r > 150 && b < 110, "the top is red: {r} {b}");
        let [r, b] = at(width / 2, height - 2);
        assert!(r < 110 && b > 150, "the bottom is blue: {r} {b}");
        assert!(
            cache.lookup(&photo, PICTURE_SIZE).is_some(),
            "kept in the cache, as the next look finds it"
        );
    }

    /// A camera's raw file is skwir's where it may carry a JPEG, and the
    /// thumbnailer's where its directories name none, as a phone's DNG of
    /// uncompressed pictures (ADR-148 amended): told file by file.
    #[test]
    fn a_raw_file_without_a_jpeg_is_previewed_as_its_thumbnailer_draws_it() {
        use skwir_platform::thumb_providers::ThumbnailerEntry;
        let dir = tempfile::tempdir().unwrap();
        // IFD0 alone, naming a JPEG (its frame header at 1024: 64 × 48) or
        // an uncompressed strip.
        let raw = |name: &str, tags: [(u16, u32); 2]| {
            let mut bytes = b"II*\0\x08\0\0\0".to_vec();
            bytes.extend_from_slice(&2u16.to_le_bytes());
            for (tag, value) in tags {
                bytes.extend_from_slice(&tag.to_le_bytes());
                bytes.extend_from_slice(&4u16.to_le_bytes());
                bytes.extend_from_slice(&1u32.to_le_bytes());
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&0u32.to_le_bytes());
            bytes.resize(4096, 0);
            bytes[1024..1037]
                .copy_from_slice(&[0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0, 48, 0, 64, 3, 1]);
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let with = raw("a photo’s name.nef", [(0x0201, 1024), (0x0202, 2048)]);
        let without = raw("a phone’s photo.nef", [(0x0103, 1), (0x0111, 64)]);
        let discovered = Arc::new(Discovered::default());
        let _ = discovered
            .found
            .set(Thumbnailers::new(vec![ThumbnailerEntry {
                name: "raw".into(),
                try_exec: None,
                exec: "true %i %o".into(),
                mime_types: vec!["image/x-nikon-nef".into()],
            }]));
        let pictures = Pictures {
            thumbnailers: discovered,
            system: false,
            magick: false,
            cache: FreedesktopCache::none(),
        };
        let request = |path: &std::path::Path| PreviewRequest {
            entry: EntryRef::from_path(path).unwrap(),
            mime: Some("image/x-nikon-nef".into()),
            page: 1,
            seconds: None,
            max_side: 2048,
            text_size: None,
            fit: None,
            held: skwir_core::preview::HeldSlot::default(),
        };
        assert!(!pictures.accepts(&request(&with)), "skwir shows its JPEG");
        assert!(pictures.accepts(&request(&without)), "it carries none");
    }

    /// A picture's own size is read from what the preview holds
    /// (ADR-101), and its thumbnailer, a program, is handed a path to read
    /// (`Held::path_for_program`). Held here are bytes whose metadata says
    /// what size a camera wrote, for a file on the disk whose bytes say
    /// none: the size shown is the held one's, the picture the file's.
    #[cfg(unix)]
    #[test]
    fn a_pictures_own_size_is_read_from_what_is_held() {
        use skwir_platform::thumb_providers::ThumbnailerEntry;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("a photo’s name.heic");
        image::RgbImage::from_pixel(30, 20, image::Rgb([0, 128, 255]))
            .save_with_format(&photo, image::ImageFormat::Png)
            .unwrap();
        let tool = dir.path().join("draw");
        std::fs::write(&tool, "#!/bin/sh\ncp \"$1\" \"$2\"\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let discovered = Arc::new(Discovered::default());
        let _ = discovered
            .found
            .set(Thumbnailers::new(vec![ThumbnailerEntry {
                name: "heif".into(),
                try_exec: None,
                exec: format!("{} %i %o", tool.display()),
                mime_types: vec!["image/heif".into()],
            }]));
        let pictures = Pictures {
            thumbnailers: discovered,
            system: false,
            magick: false,
            cache: FreedesktopCache::none(),
        };
        // A TIFF of one directory pointing at an Exif one: 300 × 200.
        let entry = |data: &mut Vec<u8>, tag: u16, kind: u16, value: u32| {
            data.extend(tag.to_le_bytes());
            data.extend(kind.to_le_bytes());
            data.extend(1u32.to_le_bytes());
            data.extend(value.to_le_bytes());
        };
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        tiff.extend(1u16.to_le_bytes());
        entry(&mut tiff, 0x8769, 4, 26); // the Exif directory, at 26
        tiff.extend(0u32.to_le_bytes());
        tiff.extend(2u16.to_le_bytes());
        entry(&mut tiff, 0xa002, 4, 300); // PixelXDimension
        entry(&mut tiff, 0xa003, 4, 200); // PixelYDimension
        tiff.extend(0u32.to_le_bytes());
        // A PNG of its metadata alone (checks left zero).
        let chunk = |kind: &[u8], data: &[u8]| {
            let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
            out.extend(kind);
            out.extend(data);
            out.extend([0; 4]);
            out
        };
        let mut held = b"\x89PNG\r\n\x1a\n".to_vec();
        held.extend(chunk(b"eXIf", &tiff));
        held.extend(chunk(b"IEND", &[]));
        let request = PreviewRequest::holding(&photo, held, Some("image/heif"));
        assert!(pictures.accepts(&request));
        let preview = pictures.render(&request, &CancelToken::new()).unwrap();
        assert_eq!((preview.image.width, preview.image.height), (30, 20));
        assert_eq!(
            preview.info,
            PreviewInfo::Picture {
                width: 300,
                height: 200
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn imagemagick_draws_last_what_no_thumbnailer_could() {
        use skwir_platform::thumb_providers::ThumbnailerEntry;
        use std::os::unix::fs::PermissionsExt;
        if !skwir_platform::sandbox::available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("a photo’s [name].heic");
        std::fs::write(&photo, b"not read by the fakes").unwrap();
        let executable = |name: &str, script: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        // A thumbnailer that fails, and an ImageMagick that draws a 3×2
        // picture where its last argument says, whatever it is asked.
        let failing = executable("thumbnail", "#!/bin/sh\nexit 1\n");
        let magick = executable(
            "magick",
            "#!/bin/sh\nfor last; do :; done\nprintf 'P3\\n3 2\\n255\\n0 0 255 0 0 255 0 0 255 0 0 255 0 0 255 0 0 255\\n' > \"${last#PAM:}\"\n",
        );
        let discovered = Arc::new(Discovered::default());
        let _ = discovered
            .found
            .set(Thumbnailers::new(vec![ThumbnailerEntry {
                name: "heif".into(),
                try_exec: None,
                exec: format!("{} %i %o", failing.display()),
                mime_types: vec!["image/heif".into()],
            }]));
        let _ = discovered.magick.set(Some(Magick::listing(
            magick,
            "     HEIC  rw+   High Efficiency Image Format\n",
        )));
        let converted = Converted(Arc::clone(&discovered));
        assert_eq!(converted.stage(), Stage::LastResort);
        let thumb = ThumbRequest {
            entry: EntryRef::from_path(&photo).unwrap(),
            mime: Some("image/heif".into()),
            mtime: None,
            size: ThumbSize::Normal,
        };
        assert!(converted.accepts(&thumb));
        let image = converted
            .thumbnail(&thumb, &CancelToken::new())
            .unwrap()
            .expect("drawn");
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(&image.rgba[..4], &[0, 0, 255, 255]);

        let pictures = |magick| Pictures {
            thumbnailers: Arc::clone(&discovered),
            system: false,
            magick,
            cache: FreedesktopCache::none(),
        };
        let preview = PreviewRequest {
            entry: EntryRef::from_path(&photo).unwrap(),
            mime: Some("image/heif".into()),
            page: 1,
            seconds: None,
            max_side: 2048,
            text_size: None,
            fit: None,
            held: skwir_core::preview::HeldSlot::default(),
        };
        assert!(
            pictures(false)
                .render(&preview, &CancelToken::new())
                .is_err(),
            "the thumbnailer fails, and ImageMagick is off"
        );
        let shown = pictures(true)
            .render(&preview, &CancelToken::new())
            .unwrap();
        assert_eq!((shown.image.width, shown.image.height), (3, 2));
        let jxl = PreviewRequest {
            mime: Some("image/jxl".into()),
            ..preview
        };
        assert!(
            !pictures(true).accepts(&jxl),
            "this ImageMagick does not read it"
        );
    }

    #[test]
    fn a_pictures_own_size_stands_the_way_it_was_drawn() {
        assert_eq!(own_size(None, (1024, 768)), (1024, 768));
        assert_eq!(own_size(Some((4032, 3024)), (1024, 768)), (4032, 3024));
        // The camera wrote the sensor's size; the thumbnailer turned it up.
        assert_eq!(own_size(Some((4032, 3024)), (768, 1024)), (3024, 4032));
        assert_eq!(own_size(Some((4032, 3024)), (512, 512)), (4032, 3024));
    }
}
