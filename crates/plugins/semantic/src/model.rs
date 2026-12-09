//! The model in use: how its vectors are kept ([`Shape`]) and the model
//! itself, read from its pack when a run or a search first needs it and
//! let go of once unused for a while ([`IDLE`]), so that a Skwir idle
//! holds nothing of it (`just idle-pss`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use skwir_platform::embed::StaticModel;
use skwir_platform::packs::Pack;

use crate::vectors::Shape;

/// How long a model stays read unused: as long as an index stays open
/// (`plugin::IDLE`), which a search or a run opens with it.
pub const IDLE: Duration = Duration::from_secs(180);

/// What makes the vector of a text: a static model, or a stand-in in
/// tests.
pub trait Embed: Send + Sync {
    /// The vector of `text`, of the model's length; `None` where nothing
    /// in it is known to the model.
    ///
    /// # Errors
    /// Where it could not be made (a read of the model that failed).
    fn embed(&self, text: &str) -> anyhow::Result<Option<Vec<f32>>>;
}

/// Its rows are read from its file as they are asked: a read that fails
/// there is the model's ([`Unread`]), never the text's.
impl Embed for StaticModel {
    fn embed(&self, text: &str) -> anyhow::Result<Option<Vec<f32>>> {
        StaticModel::embed(self, text).map_err(|error| {
            if error
                .chain()
                .any(<dyn std::error::Error>::is::<std::io::Error>)
            {
                anyhow::Error::new(Unread(error))
            } else {
                error
            }
        })
    }
}

/// The vector of `chunk`, made of the name of the file at `path`, as an
/// index keeps it: `None` where the model knows nothing of it, fails on it
/// or makes of it what is not numbers (logged): that file is left out
/// alone, never the files read with it.
///
/// # Errors
/// The model's file could not be read ([`Unread`]): the model failed.
pub fn vector_of(
    model: &dyn Embed,
    chunk: &str,
    path: &std::path::Path,
) -> anyhow::Result<Option<Vec<f32>>> {
    match model.embed(chunk) {
        Ok(Some(vector)) if vector.iter().all(|x| x.is_finite()) => Ok(Some(vector)),
        Ok(Some(_)) => {
            tracing::info!(path = %path.display(), "a name's vector is not made of numbers: left out");
            Ok(None)
        }
        Ok(None) => Ok(None),
        Err(error) if error.is::<Unread>() => Err(error),
        Err(error) => {
            tracing::info!(error = %format!("{error:#}"), path = %path.display(), "no vector made of a name: left out");
            Ok(None)
        }
    }
}

/// A model's file that could not be read as a text's vector was made (its
/// rows, read from the file as they are asked): the model failed, not the
/// text. What failed is its source, said link by link where it is shown.
#[derive(Debug)]
pub struct Unread(pub anyhow::Error);

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            skwir_core::words!(
                semantic_model_rows_unread = "its rows could not be read",
                note = "Why the model that searches by meaning failed, said after what failed before it: the rows of its matrix could not be read from its file."
            )
        )
    }
}

impl std::error::Error for Unread {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(AsRef::<dyn std::error::Error>::as_ref(&self.0))
    }
}

/// An error said in the window and handed on too (to the harvest, which
/// logs it): the same error, shared, its links as they were, so that where
/// it is said each says itself in the reader's language
/// (`Words::of_error_from`).
#[derive(Debug)]
pub struct Shared(pub Arc<anyhow::Error>);

impl std::fmt::Display for Shared {
    /// Its first link, as an error's `Display` is; the others are its
    /// sources.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Shared {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// How a model is read: from its pack's files, as a test says.
type Load = dyn Fn() -> anyhow::Result<Arc<dyn Embed>> + Send + Sync;

/// A model, and what is read of it while it is used.
pub struct Model {
    /// Its id, as its pack names it.
    pub id: String,
    pub shape: Shape,
    /// Where it is read from, said where it does not load.
    pub dir: Option<PathBuf>,
    load: Box<Load>,
    loaded: Mutex<Option<Loaded>>,
    sweeping: AtomicBool,
    idle: Duration,
}

/// A model read, and when it was last used.
struct Loaded {
    model: Arc<dyn Embed>,
    used: Instant,
}

impl Model {
    /// The model of `pack`, read when first needed; `None` where its pack
    /// is no static model's. Read each time from the pack found, never
    /// another put in its place since (a package updated), whose vectors
    /// would be kept among this one's: its manifest is read again and its
    /// fingerprint compared, no file of it hashed.
    pub fn of_pack(pack: &Pack) -> Option<Model> {
        let layout = pack.static_layout()?;
        let print = pack.fingerprint();
        let (dir, id) = (pack.dir.clone(), pack.manifest.id.clone());
        Some(Model::with(
            pack.manifest.id.clone(),
            Shape::of(&print, pack.manifest.dimension),
            Some(pack.dir.clone()),
            move || {
                let folders = [dir.parent().unwrap_or(&dir).to_owned()];
                let now = skwir_platform::packs::find_in(&folders, None, &id);
                if now.is_none_or(|now| now.fingerprint() != print) {
                    anyhow::bail!(skwir_core::words!(
                        semantic_model_replaced = "{ $path } no longer holds the model Skwir found",
                        path = dir.as_path(),
                        note = "Why the model that searches by meaning could not be read, after \"The model could not be read:\": its folder was changed since Skwir found it (a package put another model there, or it was removed); it is looked for again when a window comes to the front. path: the model's folder."
                    ));
                }
                Ok(Arc::new(StaticModel::open(&layout)?) as Arc<dyn Embed>)
            },
        ))
    }

    /// A model of `shape` that `load` reads.
    pub fn with(
        id: String,
        shape: Shape,
        dir: Option<PathBuf>,
        load: impl Fn() -> anyhow::Result<Arc<dyn Embed>> + Send + Sync + 'static,
    ) -> Model {
        Model {
            id,
            shape,
            dir,
            load: Box::new(load),
            loaded: Mutex::default(),
            sweeping: AtomicBool::new(false),
            idle: IDLE,
        }
    }

    /// The model, read where it is not: once for all who ask meanwhile.
    ///
    /// # Errors
    /// Where it could not be read (its pack damaged or gone).
    pub fn embedder(self: &Arc<Self>) -> anyhow::Result<Arc<dyn Embed>> {
        let mut loaded = self.loaded.lock();
        if let Some(loaded) = loaded.as_mut() {
            loaded.used = Instant::now();
            return Ok(Arc::clone(&loaded.model));
        }
        let model = (self.load)()?;
        *loaded = Some(Loaded {
            model: Arc::clone(&model),
            used: Instant::now(),
        });
        drop(loaded);
        self.let_go_later();
        Ok(model)
    }

    /// Whether it is read now.
    pub fn is_loaded(&self) -> bool {
        self.loaded.lock().is_some()
    }

    /// Let go of what is read of it, whoever still holds it: they let go
    /// of it as they end.
    pub fn let_go(&self) {
        let gone = self.loaded.lock().take();
        if gone.is_some() {
            drop(gone);
            skwir_core::scheduler::release_now();
            skwir_core::scheduler::release_on_workers();
        }
    }

    /// Let go of it once unused for its idle time, on a thread of its own
    /// while it is read (as `harvest::Rooted` lets go of its indexes).
    fn let_go_later(self: &Arc<Self>) {
        if self.sweeping.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak: Weak<Model> = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("skwir-semantic-idle".to_owned())
            .spawn(move || {
                loop {
                    let Some(model) = weak.upgrade() else {
                        return;
                    };
                    let Some(wait) = model.next_unused() else {
                        model.sweeping.store(false, Ordering::Release);
                        // Read again as it ended: carry on.
                        if !model.is_loaded() || model.sweeping.swap(true, Ordering::AcqRel) {
                            return;
                        }
                        continue;
                    };
                    drop(model);
                    std::thread::sleep(wait);
                    let Some(model) = weak.upgrade() else {
                        return;
                    };
                    let unused = model
                        .loaded
                        .lock()
                        .as_ref()
                        .is_some_and(|loaded| loaded.used.elapsed() >= model.idle);
                    if unused {
                        model.let_go();
                    }
                }
            });
        if spawned.is_err() {
            self.sweeping.store(false, Ordering::Release);
        }
    }

    /// How long until it may be let go of; `None` where it is not read.
    fn next_unused(&self) -> Option<Duration> {
        let loaded = self.loaded.lock();
        let used = loaded.as_ref()?.used;
        let left = (used + self.idle).saturating_duration_since(Instant::now());
        Some(if left.is_zero() { self.idle } else { left })
    }

    /// The same model, let go of once unused for `idle`: tests.
    #[cfg(test)]
    pub fn idle_for(mut self, idle: Duration) -> Model {
        self.idle = idle;
        self
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A stand-in model: a text's vector counts its words, each word one of
    /// `dims` columns by its letters' sum, a French word and its English
    /// one alike where `alike` says so; of length 1.
    pub(crate) struct Words {
        pub(crate) dims: usize,
        pub(crate) alike: Vec<(&'static str, &'static str)>,
    }

    impl Embed for Words {
        fn embed(&self, text: &str) -> anyhow::Result<Option<Vec<f32>>> {
            let mut v = vec![0f32; self.dims];
            let mut any = false;
            for word in text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
            {
                let word = word.to_lowercase();
                let word = self
                    .alike
                    .iter()
                    .find(|(fr, _)| *fr == word)
                    .map_or(word.as_str(), |(_, en)| en);
                let column = word.chars().map(|c| c as usize).sum::<usize>() % self.dims;
                v[column] += 1.0;
                any = true;
            }
            if !any {
                return Ok(None);
            }
            skwir_platform::embed::unit(&mut v);
            Ok(Some(v))
        }
    }

    /// A model is read once while used, and let go of once unused.
    #[test]
    fn a_model_is_read_once_and_let_go_of_unused() {
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let model = Arc::new(
            Model::with("words".into(), Shape::of("words", 8), None, move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(Arc::new(Words {
                    dims: 8,
                    alike: Vec::new(),
                }) as Arc<dyn Embed>)
            })
            .idle_for(Duration::from_millis(50)),
        );
        let a = model.embedder().unwrap();
        let b = model.embedder().unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        drop((a, b));
        let deadline = Instant::now() + Duration::from_secs(10);
        while model.is_loaded() {
            assert!(Instant::now() < deadline, "never let go of");
            std::thread::park_timeout(Duration::from_millis(10));
        }
        model.embedder().unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    /// A model's rows unread say what failed link by link, each in the
    /// reader's language (the pseudo-language here): never its English
    /// flattened into one text; handed on shared, the same.
    #[test]
    fn a_model_unread_says_what_failed_link_by_link() {
        use skwir_core::words::{PSEUDO, Words};
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let english = denied.to_string();
        let unread = anyhow::Error::new(Unread(anyhow::Error::new(denied)));
        assert_eq!(
            format!("{unread:#}"),
            format!("its rows could not be read: {english}")
        );
        let shared = Arc::new(unread);
        for said in [
            Words::of_error_from(&shared, 0),
            Words::of_error(anyhow::Error::new(Shared(Arc::clone(&shared)))),
        ] {
            let pseudo = said.say_in(&[PSEUDO.to_owned()]);
            assert!(!pseudo.contains(&english), "{pseudo}");
            assert!(!pseudo.contains("its rows could not be read"), "{pseudo}");
            assert_eq!(
                said.english(),
                format!("its rows could not be read: {english}")
            );
        }
    }
}
