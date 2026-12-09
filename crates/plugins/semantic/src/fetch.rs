//! The one download (ADR-093 as amended 2026-12-08): the pack the plugin
//! offers, fetched when the user asks (`semantic.fetch`), from the server
//! its setting names (`semantic.source`): Skwir's copy, the original where
//! that cannot be had, or the original alone, made smaller here. Every
//! file is checked against its pinned size and hash as it comes, the pack
//! put in place once whole (`packs::fetch`), and nothing else is asked of
//! either server. Activity shows it while it runs, with Cancel, its title
//! saying which server is read.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::settings::{RecordField, RecordSource, SettingSpec, page, section};
use skwir_core::task::Task;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::packs::{Fetched, Manifest, Pack, Source, Step};

/// The setting naming the server the pack is fetched from.
pub const SOURCE: &str = "semantic.source";
/// Its values: Skwir's copy (falling back to the original), or the
/// original alone.
pub const FROM_SKWIR: &str = "skwir";
pub const FROM_ORIGINAL: &str = "original";
/// The command fetching the pack.
pub const FETCH: &str = "semantic.fetch";
/// The list of the plugin's models on the Index page, and the command
/// answering it.
pub const MODELS: &str = "semantic.models";
/// The model's line on the AI page (ADR-093 as amended 2026-12-09), and
/// the command answering it: the pack's id, which the window reads as
/// this plugin's, so the page lists it nowhere else.
pub const PACKS: &str = "semantic.packs";
/// Its line's Remove, of the pack in the user's own folder.
pub const REMOVE: &str = "semantic.remove";
/// What a request says it is: no version, nothing of the user's.
const USER_AGENT: &str = "skwir";

/// How the pack is put in place: fetched from its servers, or as a test
/// makes it. Told as it goes; cancelled with the token.
pub type Fetcher = dyn Fn(Source, &CancelToken, &(dyn Fn(&Fetched) + Send + Sync)) -> anyhow::Result<()>
    + Send
    + Sync;

/// The pack offered, fetched into `own` from its servers as `source`
/// says, on a runtime of this thread's own: blocks until it is in place,
/// failed or cancelled.
///
/// # Errors
/// What `packs::fetch` answers: no answer, a file not as pinned, a folder
/// that could not be written, a cancel.
pub fn from_servers(
    own: &Path,
    source: Source,
    cancel: &CancelToken,
    progress: &(dyn Fn(&Fetched) + Send + Sync),
) -> anyhow::Result<Pack> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let http = skwir_platform::http::Http::system(USER_AGENT)?;
    let offer = crate::pack::offered();
    let fetched = runtime.block_on(skwir_platform::packs::fetch(
        &http, &offer, own, source, cancel, progress,
    ));
    // Nothing it still runs is waited for (a name the system is asked).
    runtime.shutdown_background();
    fetched
}

/// The source the setting names.
pub fn source_of(app: &App) -> Source {
    match app.settings.get::<String>(SOURCE).as_deref() {
        Some(FROM_ORIGINAL) => Source::Original,
        _ => Source::Offered,
    }
}

/// The server `manifest`'s files are read from: the host its first
/// address names (`github.com`).
pub fn server_of(manifest: &Manifest) -> String {
    manifest
        .files
        .iter()
        .find_map(|file| file.url.as_deref())
        .and_then(|url| url.strip_prefix("https://"))
        .and_then(|rest| rest.split(['/', ':']).next())
        .unwrap_or_default()
        .to_owned()
}

/// How many bytes `manifest`'s files hold.
pub fn size_of(manifest: &Manifest) -> u64 {
    manifest.files.iter().map(|file| file.size).sum()
}

/// What fetching from `source` reads first: how many bytes, from which
/// server (Skwir's copy, or the original, larger).
pub fn read_from(source: Source) -> (u64, String) {
    let offer = crate::pack::offered();
    match (&offer.made, source) {
        (Some(made), Source::Original) => (size_of(&made.from), server_of(&made.from)),
        _ => (size_of(&offer), server_of(&offer)),
    }
}

/// The settings of the fetch, in the plugin's section of the Index page:
/// the list of its models (what is there, why not, Fetch), then where the
/// model is fetched from.
pub fn declare(app: &App, models: &RecordSource, section: (&str, Words)) {
    let offer = crate::pack::offered();
    let mut choices = vec![(
        FROM_SKWIR,
        words!(
            semantic_source_skwir = "Skwir's copy, { $size } from { $server }",
            size = words::Size(size_of(&offer)),
            server = server_of(&offer),
            note = "A choice of where the model of searches by meaning is fetched from: Skwir's own copy of it, made smaller, the original read where it cannot be had. size: what it downloads; server: a website's name, as written (github.com)."
        ),
    )];
    if let Some(made) = &offer.made {
        choices.push((
            FROM_ORIGINAL,
            words!(
                semantic_source_original = "The original, { $size } from { $server }, made smaller here",
                size = words::Size(size_of(&made.from)),
                server = server_of(&made.from),
                note = "A choice of where the model of searches by meaning is fetched from: its authors' original, larger, made smaller on this computer. size: what it downloads; server: a website's name, as written (huggingface.co)."
            ),
        ));
    }
    app.settings.declare(
        SettingSpec::records(
            MODELS,
            words!(
                semantic_models = "Model",
                note = "A setting's title on the Index page: the model that makes the index of meaning, with whether it is on this computer and a button fetching it."
            ),
            (
                words!(
                    semantic_models_description_first = "Searches by meaning need this model on this computer.",
                    note = "What the Index page says of the model of searches by meaning."
                ),
                words!(
                    semantic_models_description_more = "It is fetched once, when you ask, from the server chosen below: nothing else is sent or fetched.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            Words::default(),
            vec![
                RecordField::text(
                    "name",
                    words!(
                        semantic_models_name = "Model",
                        note = "A field of a line in the list of models: the model's name."
                    ),
                    Words::default(),
                    Words::default(),
                ),
                RecordField::text(
                    "state",
                    words!(
                        semantic_models_state = "State",
                        note = "A field of a line in the list of models: whether the model is on this computer, being fetched, or could not be read."
                    ),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .records_kept_by(models.clone())
        .page(page::INDEX)
        .section_of(section.0, section.1.clone()),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            SOURCE,
            words!(
                semantic_source = "Where the model comes from",
                note = "A setting's title on the Index page: which server the model of searches by meaning is fetched from."
            ),
            (
                words!(
                    semantic_source_description_first = "Either way the model is the same, checked file by file.",
                    note = "What the setting of where the model is fetched from says first."
                ),
                words!(
                    semantic_source_description_more = "Where Skwir's copy cannot be had, the original is read and made smaller here.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            FROM_SKWIR,
            choices,
        )
        .page(page::INDEX)
        .section_of(section.0, section.1),
    );
}

/// The model's line on the AI page: its name, then what it does, what it
/// takes and whose folder it is in, or how it stands; what `packs`
/// lists (`State::line`).
pub fn declare_line(app: &App, packs: &RecordSource) {
    app.settings.declare(
        SettingSpec::records(
            PACKS,
            words!(
                semantic_packs = "Model of the index of meaning",
                note = "A setting's title on the AI page of the settings: the model that makes the index of meaning, with what it does, what it takes on disk and where it is."
            ),
            (
                words!(
                    semantic_packs_description_first = "Searches by meaning need it on this computer, where it reads what files' names and texts mean.",
                    note = "What the AI page of the settings says of the model of searches by meaning."
                ),
                words!(
                    semantic_packs_description_more = "It is fetched once, when you ask, into your data folder: nothing else is sent or fetched.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            Words::default(),
            vec![
                RecordField::text(
                    "name",
                    words!(
                        semantic_packs_name = "Model",
                        note = "A field of the model's line on the AI page: its name."
                    ),
                    Words::default(),
                    Words::default(),
                ),
                RecordField::text(
                    "state",
                    words!(
                        semantic_packs_state = "Where it is",
                        note = "A field of the model's line on the AI page: what it does, what it takes and whose folder it is in, or that it is not on this computer."
                    ),
                    Words::default(),
                    Words::default(),
                ),
            ],
        )
        .records_kept_by(packs.clone())
        .page(page::AI)
        .section(section::AI_MODELS),
    );
}

/// The words of the offered model's line: its name, how it stands, and
/// what may be done there.
pub fn record(state: &Words, fetch: bool) -> serde_json::Value {
    let offer = crate::pack::offered();
    let actions: Vec<serde_json::Value> = if fetch {
        vec![serde_json::json!({
            "label": words!(
                semantic_fetch_button = "Fetch",
                note = "A button on the model's line in Settings › Index: download the model of searches by meaning."
            )
            .to_data(),
            "command": FETCH,
            "args": {},
        })]
    } else {
        Vec::new()
    };
    serde_json::json!({
        "id": offer.id,
        "name": Words::name_alone(offer.title).to_data(),
        "state": state.to_data(),
        "actions": actions,
        "fixed": true,
    })
}

/// What a fetch from a source reads, as an offer says it: every server
/// it may read, and how much from each.
enum Offer {
    /// Skwir's copy, its original read where it cannot be had.
    Copy {
        size: u64,
        server: String,
        original_size: u64,
        original: String,
    },
    /// The original alone, made smaller here.
    Original { size: u64, server: String },
    /// A pack made from none: its own files alone.
    Alone { size: u64, server: String },
}

fn offer_of(source: Source) -> Offer {
    let offer = crate::pack::offered();
    match (&offer.made, source) {
        (Some(made), Source::Original) => Offer::Original {
            size: size_of(&made.from),
            server: server_of(&made.from),
        },
        (Some(made), Source::Offered) => Offer::Copy {
            size: size_of(&offer),
            server: server_of(&offer),
            original_size: size_of(&made.from),
            original: server_of(&made.from),
        },
        (None, _) => Offer::Alone {
            size: size_of(&offer),
            server: server_of(&offer),
        },
    }
}

/// How the model stands where it is not on this computer: what fetching
/// it from `source` reads, every server it may read named.
pub fn absent(source: Source) -> Words {
    match offer_of(source) {
        Offer::Copy {
            size,
            server,
            original_size,
            original,
        } => words!(
            semantic_model_absent = "Not on this computer: { $size } from { $server }, or, where Skwir's copy cannot be had, its original, { $original_size } from { $original }",
            size = words::Size(size),
            server = server,
            original_size = words::Size(original_size),
            original = original,
            note = "How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. It comes from Skwir's copy, or, where that fails, from its authors' original, larger, made smaller here. size and original_size: what each downloads; server and original: the websites, as written (github.com, huggingface.co)."
        ),
        Offer::Original { size, server } => words!(
            semantic_model_absent_original =
                "Not on this computer: { $size } from { $server }, made smaller here",
            size = words::Size(size),
            server = server,
            note = "How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. It comes from its authors' original, made smaller on this computer, as the setting chooses. size: what it downloads; server: the website, as written (huggingface.co)."
        ),
        Offer::Alone { size, server } => words!(
            semantic_model_absent_alone = "Not on this computer: { $size } from { $server }",
            size = words::Size(size),
            server = server,
            note = "How the model of searches by meaning stands, on its line in Settings › Index, beside its Fetch button: not fetched yet. size: what fetching it downloads; server: the website, as written (github.com)."
        ),
    }
}

/// What the user is asked, once a start, while no model is there: what
/// fetching it from `source` reads, every server it may read named.
pub fn question(source: Source) -> Words {
    match offer_of(source) {
        Offer::Copy {
            size,
            server,
            original_size,
            original,
        } => words!(
            semantic_question = "Searches by meaning need a model, { $size } from { $server }, or, where Skwir's copy cannot be had, its original, { $original_size } from { $original }: fetch it now?",
            size = words::Size(size),
            server = server,
            original_size = words::Size(original_size),
            original = original,
            note = "A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. It comes from Skwir's copy, or, where that fails, from its authors' original, larger, made smaller here. size and original_size: what each downloads; server and original: the websites, as written (github.com, huggingface.co)."
        ),
        Offer::Original { size, server } => words!(
            semantic_question_original = "Searches by meaning need a model, { $size } from { $server }, made smaller here: fetch it now?",
            size = words::Size(size),
            server = server,
            note = "A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. It comes from its authors' original, made smaller on this computer, as the setting chooses. size: what it downloads; server: the website, as written (huggingface.co)."
        ),
        Offer::Alone { size, server } => words!(
            semantic_question_alone =
                "Searches by meaning need a model, { $size } from { $server }: fetch it now?",
            size = words::Size(size),
            server = server,
            note = "A question in a toast that stays, while the plugin of searches by meaning is on and its model is not on this computer. size: what fetching it downloads; server: the website, as written (github.com)."
        ),
    }
}

/// What Activity shows of a fetch under way: a task a step and server,
/// its title saying which is read, Cancel there stopping it all.
pub struct Shown<'a> {
    app: &'a App,
    cancel: CancelToken,
    current: Mutex<Option<(Step, Option<String>, Task)>>,
    /// Whether falling back was said.
    said: Mutex<bool>,
}

impl<'a> Shown<'a> {
    pub fn new(app: &'a App, cancel: CancelToken) -> Self {
        Shown {
            app,
            cancel,
            current: Mutex::default(),
            said: Mutex::default(),
        }
    }

    /// The fetch moved on: its task for that step and server, how far.
    pub fn tell(&self, fetched: &Fetched) {
        let mut current = self.current.lock();
        let same = current
            .as_ref()
            .is_some_and(|(step, server, _)| *step == fetched.step && *server == fetched.server);
        if !same {
            // The one before gone first: one line in Activity.
            current.take();
            let task = self.app.tasks.start(
                title(fetched.step, fetched.server.as_deref()),
                self.cancel.clone(),
            );
            *current = Some((fetched.step, fetched.server.clone(), task));
        }
        if let Some((_, _, task)) = current.as_ref()
            && fetched.total > 0
        {
            #[allow(clippy::cast_precision_loss, reason = "a fraction shown")]
            task.went(fetched.done as f64 / fetched.total as f64);
        }
        drop(current);
        if let Some(why) = &fetched.fell_back {
            let mut said = self.said.lock();
            if !*said {
                *said = true;
                self.app.notify_from(
                    crate::plugin::ID,
                    NotifyLevel::Info,
                    words!(
                        semantic_fell_back = "Skwir's copy of the model could not be had ({ $error }): its original is read from { $server }",
                        error = why.clone(),
                        server = fetched.server.clone().unwrap_or_default(),
                        note = "Said while the model of searches by meaning is fetched: Skwir's copy failed, so the authors' original is downloaded instead and made smaller here. error: what failed; server: the website read now, as written (huggingface.co)."
                    ),
                    Vec::new(),
                );
            }
        }
    }
}

/// What Activity calls a fetch's step.
fn title(step: Step, server: Option<&str>) -> Words {
    let server = server.unwrap_or_default().to_owned();
    match step {
        Step::Offered => words!(
            semantic_fetching = "Fetch the model of searches by meaning from { $server }",
            server = server,
            note = "A task in Activity: the model of searches by meaning downloaded from Skwir's copy. server: the website, as written (github.com)."
        ),
        Step::Original => words!(
            semantic_fetching_original =
                "Fetch the original of the model of searches by meaning from { $server }",
            server = server,
            note = "A task in Activity: the authors' original of the model of searches by meaning downloaded, to be made smaller here. server: the website, as written (huggingface.co)."
        ),
        Step::Making => words!(
            semantic_making = "Make the model of searches by meaning smaller",
            note = "A task in Activity: the original model, downloaded, is made smaller on this computer."
        ),
    }
}

/// A fetch's state for whoever started it: one at a time, a fetch stopped
/// included until its thread ends, as it writes in the folder of packs
/// until it sees the cancel.
#[derive(Default)]
pub struct Fetching {
    under_way: Mutex<Option<(u64, CancelToken)>>,
    begun: AtomicU64,
}

/// A fetch begun ([`Fetching::begin`]): what stops it, and what tells it
/// from another.
#[derive(Clone)]
pub struct Begun {
    pub cancel: CancelToken,
    id: u64,
}

/// A fetch's thread running ([`Fetching::ending`]): ends it when dropped,
/// a panic included.
pub struct Ending<'a> {
    fetching: &'a Fetching,
    begun: &'a Begun,
}

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.fetching.end(self.begun);
    }
}

impl Fetching {
    /// Begin one, cancelled with `lifetime` and by Activity's Cancel:
    /// `None` while one is under way, or stopped and not yet ended.
    pub fn begin(&self, lifetime: &CancelToken) -> Option<Begun> {
        let mut under_way = self.under_way.lock();
        if under_way.is_some() {
            return None;
        }
        let id = self.begun.fetch_add(1, Ordering::Relaxed);
        let cancel = lifetime.child();
        *under_way = Some((id, cancel.clone()));
        Some(Begun { cancel, id })
    }

    /// `begun` came to its end: no longer under way.
    pub fn end(&self, begun: &Begun) {
        let mut under_way = self.under_way.lock();
        if under_way.as_ref().is_some_and(|(id, _)| *id == begun.id) {
            *under_way = None;
        }
    }

    /// What ends `begun` once dropped: held while its thread fetches.
    pub fn ending<'a>(&'a self, begun: &'a Begun) -> Ending<'a> {
        Ending {
            fetching: self,
            begun,
        }
    }

    pub fn is_under_way(&self) -> bool {
        self.under_way.lock().is_some()
    }

    /// Stop the one under way: under way still until its thread ends
    /// ([`Fetching::end`]), so that no other begins meanwhile.
    pub fn cancel(&self) {
        if let Some((_, cancel)) = self.under_way.lock().as_ref() {
            cancel.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the user is offered names every server a fetch may read, and
    /// how much it reads from each: Skwir's copy and, where it fails, the
    /// original; the original alone where the setting chooses it.
    #[test]
    fn an_offer_names_every_server_it_may_read() {
        let offer = crate::pack::offered();
        let made = offer.made.as_ref().unwrap();
        let (copy, original) = (server_of(&offer), server_of(&made.from));
        assert!(!copy.is_empty() && !original.is_empty() && copy != original);
        for said in [absent(Source::Offered), question(Source::Offered)] {
            let said = said.say();
            assert!(said.contains(&copy) && said.contains(&original), "{said}");
            let sizes = [size_of(&offer), size_of(&made.from)]
                .map(|bytes| skwir_core::fs::size_words(bytes).say());
            assert!(
                sizes.iter().all(|size| said.contains(size)),
                "{said}: {sizes:?}"
            );
        }
        for said in [absent(Source::Original), question(Source::Original)] {
            let said = said.say();
            assert!(said.contains(&original) && !said.contains(&copy), "{said}");
        }
    }

    /// A fetch stopped (the plugin turned off) is under way until its
    /// thread ends: no other begins while it may still write in the folder
    /// of packs. Ended, another begins; one that ended before ends nothing.
    #[test]
    fn a_fetch_stopped_is_under_way_until_its_thread_ends() {
        let fetching = Fetching::default();
        let lifetime = CancelToken::new();
        let first = fetching.begin(&lifetime).unwrap();
        fetching.cancel();
        assert!(first.cancel.is_cancelled());
        assert!(
            fetching.is_under_way() && fetching.begin(&lifetime).is_none(),
            "another fetch begins while the one stopped still runs"
        );
        // The first one's thread comes to its end, even by a panic.
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ending = fetching.ending(&first);
            panic!("the fetch's thread panics");
        }));
        assert!(ended.is_err() && !fetching.is_under_way());
        let second = fetching.begin(&lifetime).unwrap();
        fetching.end(&first);
        assert!(fetching.is_under_way(), "the first ended the second");
        fetching.cancel();
        assert!(second.cancel.is_cancelled());
        drop(fetching.ending(&second));
        assert!(!fetching.is_under_way());
    }
}
