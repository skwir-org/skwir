pub(crate) use gpui_wgpu::CosmicTextSystem;

use fontconfig_sys::{
    Fc, FcCharSet, FcConfig, FcFontSet, FcMatchPattern, FcPattern, FcResultMatch, FcSetSystem,
    constants::*, statics::LIB_RESULT,
};
use gpui_wgpu::FontIndex;
use parking_lot::{Condvar, Mutex, MutexGuard};
use std::{
    collections::{HashMap, HashSet},
    ffi::{CStr, CString, OsStr, c_char},
    num::NonZero,
    os::unix::ffi::OsStrExt as _,
    panic::{self, AssertUnwindSafe},
    path::PathBuf,
    ptr,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    thread::JoinHandle,
    time::Instant,
};
use unicode_script::{Script, UnicodeScript as _};

/// The text system, reading the system's fonts as fontconfig's index names
/// them, as they are needed. Without fontconfig, or where its index lists
/// no font, every font is read, as gpui did before, the first time one is
/// needed. Its library is opened on the index's thread too: with the seven
/// it needs, 4 to 7 ms warm, 26 to 41 ms with their files out of memory.
pub(crate) fn text_system(system_font_fallback: &str) -> CosmicTextSystem {
    let index: Arc<dyn FontIndex> = match Made::spawn(Fontconfig::new, CosmicTextSystem::language())
    {
        Ok((made, _)) => Arc::new(made),
        Err(error) => {
            log::warn!("fontconfig's index made where it is asked: {error}");
            match Fontconfig::new() {
                Some(index) => Arc::new(index),
                None => return CosmicTextSystem::new(system_font_fallback),
            }
        }
    };
    CosmicTextSystem::with_index(system_font_fallback, index)
}

/// Fontconfig's index made on a thread of its own as the text system is
/// made: opening its library and loading its configuration (its files
/// parsed, the caches of its folders of fonts read: 12 to 40 ms warm) is no
/// longer the window's thread's, which goes on making the window meanwhile.
/// The first question waits for the index (or makes it, asked before the
/// thread began). The thread then ranks the fonts for the language the text
/// system asks characters in, and again for one set meanwhile or later
/// (`will_ask_in`): a question in that language waits for its ranking while
/// it is under way, one in another does not (`Fontconfig::rank`). A line is
/// laid out once, with the fonts it is drawn in.
struct Made {
    index: Arc<OnceLock<Option<Arc<Fontconfig>>>>,
    make: Arc<Mutex<Option<Make>>>,
    ahead: Arc<Mutex<Ahead>>,
}

type Make = Box<dyn FnOnce() -> Option<Fontconfig> + Send>;

/// The language to rank the fonts for ahead, and whether a thread is
/// ranking: it ranks the language again until the one it ranked is the
/// last set.
struct Ahead {
    language: String,
    ranking: bool,
}

impl Made {
    /// `make` called on a thread of its own, which then ranks the fonts for
    /// `language`; the thread's handle, for a test to wait for it.
    fn spawn(
        make: impl FnOnce() -> Option<Fontconfig> + Send + 'static,
        language: String,
    ) -> std::io::Result<(Self, JoinHandle<()>)> {
        let made = Self {
            index: Arc::default(),
            make: Arc::new(Mutex::new(Some(Box::new(make)))),
            ahead: Arc::new(Mutex::new(Ahead {
                language,
                ranking: true,
            })),
        };
        let thread = made.ranking()?;
        Ok((made, thread))
    }

    /// A thread making the index, unless made, and ranking its fonts for
    /// the language last set.
    fn ranking(&self) -> std::io::Result<JoinHandle<()>> {
        let (index, make, ahead) = (self.index.clone(), self.make.clone(), self.ahead.clone());
        std::thread::Builder::new()
            .name("fontconfig".into())
            .spawn(move || {
                let started = Instant::now();
                let Some(index) = index.get_or_init(|| Self::made(&make)) else {
                    ahead.lock().ranking = false;
                    return;
                };
                let making = started.elapsed();
                loop {
                    let language = ahead.lock().language.clone();
                    index.rank_ahead(&language);
                    log::debug!(
                        "fontconfig's index made in {making:?}; its fonts ranked for {language} \
                         {:?} later",
                        started.elapsed() - making
                    );
                    let mut ahead = ahead.lock();
                    if ahead.language == language {
                        ahead.ranking = false;
                        return;
                    }
                }
            })
    }

    /// The index made, by whichever thread asks first (`OnceLock` runs one).
    fn made(make: &Mutex<Option<Make>>) -> Option<Arc<Fontconfig>> {
        let make = make.lock().take();
        make.and_then(|make| make()).map(Arc::new)
    }

    /// The index, waited for (or made) the first time.
    fn index(&self) -> Option<&Fontconfig> {
        if let Some(index) = self.index.get() {
            return index.as_deref();
        }
        let asked = Instant::now();
        let index = self.index.get_or_init(|| Self::made(&self.make));
        log::debug!("fontconfig's index waited for {:?}", asked.elapsed());
        index.as_deref()
    }
}

impl FontIndex for Made {
    fn families(&self) -> Vec<String> {
        self.index().map_or_else(Vec::new, FontIndex::families)
    }

    fn files_of(&self, family: &str) -> Vec<PathBuf> {
        self.index()
            .map_or_else(Vec::new, |index| index.files_of(family))
    }

    fn covering(&self, characters: &[char], language: &str) -> Vec<PathBuf> {
        self.index()
            .map_or_else(Vec::new, |index| index.covering(characters, language))
    }

    fn lists(&self) -> bool {
        self.index().is_some()
    }

    fn prepare(&self, characters: &[char], language: &str) -> usize {
        self.index().map_or(characters.len(), |index| {
            index.prepare(characters, language)
        })
    }

    fn will_ask_in(&self, language: &str) {
        let mut ahead = self.ahead.lock();
        ahead.language = language.to_owned();
        // A thread ranking ranks it next; none where no index was made.
        if ahead.ranking || matches!(self.index.get(), Some(None)) {
            return;
        }
        ahead.ranking = true;
        drop(ahead);
        if let Err(error) = self.ranking() {
            log::warn!("fontconfig's fonts not ranked ahead for {language}: {error}");
            self.ahead.lock().ranking = false;
        }
    }
}

/// Fontconfig's index of the system's fonts, the one GTK's and Qt's
/// applications ask: a font found without opening its file, from the
/// caches fontconfig keeps for each folder of fonts. Its library is opened
/// as the index is made (`dlopen`), so gpui runs where it is not installed.
/// Its configuration is fontconfig's of the process, loaded once by
/// whichever part of the application asks first, and shared with the
/// others.
pub(crate) struct Fontconfig {
    fc: &'static Fc,
    /// What was worked out for the languages characters were asked in,
    /// under a lock of its own, never held through a sort: listing the
    /// fonts (the families a settings dialog offers, on a worker) takes
    /// none, so the window's thread, which asks for characters as it lays
    /// a line out, never waits for a listing, nor for fonts ranked for a
    /// language it does not ask in. Before `config`: the sets sorted are
    /// freed first.
    worked: Mutex<Worked>,
    /// Told each time the fonts are ranked for a language, which a question
    /// in that language waits for while they are ranked elsewhere.
    sorted: Condvar,
    /// The fonts in a format fontdb reads, which every sort sorts, gathered
    /// once (`readable`). Before `config`, whose fonts it holds.
    readable: OnceLock<Readable>,
    /// How many languages are ranked at once (`prepare`): the cores but
    /// one, which the window keeps, and one at least.
    at_once: usize,
    config: Configuration,
}

/// A set of the configuration's fonts the index gathered, with its
/// references to them.
struct Readable(*mut FcFontSet);

// SAFETY: made once, then only read: fontconfig reads the sets it sorts
// (`FcFontSetSort`) and changes none, from any thread.
unsafe impl Send for Readable {}
// SAFETY: as above.
unsafe impl Sync for Readable {}

impl Drop for Readable {
    fn drop(&mut self) {
        if let Ok(fc) = LIB_RESULT.as_ref()
            && !self.0.is_null()
        {
            // SAFETY: the set made for the index, freed once, before the
            // configuration its fonts are of.
            unsafe { (fc.FcFontSetDestroy)(self.0) };
        }
    }
}

/// A reference of the index's own to fontconfig's configuration.
struct Configuration(*mut FcConfig);

// SAFETY: the configuration is the process's, which other parts of the
// application ask at once: fontconfig's calls on one are safe from several
// threads since its 2.10.91 (Pango sorts on it from a pool of threads), and
// it keeps no state of a thread's.
unsafe impl Send for Configuration {}
// SAFETY: as above.
unsafe impl Sync for Configuration {}

impl Drop for Configuration {
    fn drop(&mut self) {
        if let Ok(fc) = LIB_RESULT.as_ref() {
            // SAFETY: a reference of this index's, let go of once, after the
            // sets sorted of its fonts (`Fontconfig::worked`).
            unsafe { (fc.FcConfigDestroy)(self.0) };
        }
    }
}

/// What was worked out of the configuration's fonts for the languages
/// characters were asked in.
struct Worked {
    /// The fonts ranked for each language asked, sorted the first time;
    /// `None` while they are sorted, with the lock let go of.
    ranked: HashMap<CString, Option<Ranked>>,
    /// How many sorts were made, said in the log.
    sorts: usize,
    /// The scripts each language asked writes, as fontconfig's
    /// orthographies say; `None` for a language they do not know.
    writes: HashMap<CString, Option<HashSet<Script>>>,
}

// SAFETY: the sets sorted of the configuration's fonts are used under
// `Fontconfig::worked`'s lock alone.
unsafe impl Send for Worked {}

impl Drop for Worked {
    fn drop(&mut self) {
        if let Ok(fc) = LIB_RESULT.as_ref() {
            for ranked in self.ranked.values().flatten() {
                if !ranked.set.is_null() {
                    // SAFETY: a set fontconfig sorted, freed once, before the
                    // configuration its fonts are of.
                    unsafe { (fc.FcFontSetDestroy)(ranked.set) };
                }
            }
        }
    }
}

/// The fonts in a format fontdb reads as fontconfig ranks them for a
/// language, as Pango ranks a font description's: sorted once, the user's
/// preferred families first, those that add nothing to what the ones
/// before draw left out. The font for a character is then the first that
/// draws it, found without sorting again: a sort scores every font of the
/// system, milliseconds each, where a character none draws would be sorted
/// for every time it is asked.
struct Ranked {
    /// The sorted set, which holds its fonts; null where none was sorted.
    set: *mut FcFontSet,
    /// Its fonts in rank order, each with the characters it draws.
    fonts: Vec<(*mut FcPattern, *mut FcCharSet)>,
}

// SAFETY: a set sorted on one thread and handed to the index's lock, which
// alone uses it after: no two threads use it at once, and fontconfig's
// sets keep no state of a thread's.
unsafe impl Send for Ranked {}

/// The formats fontdb reads: TrueType and OpenType (CFF), collections
/// included. Type 1 and bitmap fonts are left out, as fontdb's own scan
/// leaves them.
const READ: [&CStr; 2] = [c"TrueType", c"CFF"];

impl Fontconfig {
    /// Fontconfig's index, where its library opens and its configuration
    /// lists a font.
    pub(crate) fn new() -> Option<Self> {
        let fc = LIB_RESULT.as_ref().ok()?;
        // SAFETY: fontconfig's configuration of the process, loaded the
        // first time it is asked (its configuration files and the caches of
        // its folders of fonts), a reference of the index's own taken; a
        // null one is checked.
        let config = unsafe {
            if (fc.FcInit)() == 0 {
                return None;
            }
            let config = (fc.FcConfigGetCurrent)();
            if config.is_null() {
                return None;
            }
            (fc.FcConfigReference)(config)
        };
        Self::listing(fc, config)
    }

    /// The index of `config`, a reference handed to it, where it lists a
    /// font.
    fn listing(fc: &'static Fc, config: *mut FcConfig) -> Option<Self> {
        if config.is_null() {
            return None;
        }
        let config = Configuration(config);
        // SAFETY: the configuration's own set, not to be freed, read while
        // the configuration lives.
        let fonts: *mut FcFontSet = unsafe { (fc.FcConfigGetFonts)(config.0, FcSetSystem) };
        if fonts.is_null() || unsafe { (*fonts).nfont } == 0 {
            return None;
        }
        Some(Self {
            fc,
            worked: Mutex::new(Worked {
                ranked: HashMap::new(),
                sorts: 0,
                writes: HashMap::new(),
            }),
            sorted: Condvar::new(),
            readable: OnceLock::new(),
            at_once: std::thread::available_parallelism()
                .map_or(1, |cores| cores.get().saturating_sub(1).max(1)),
            config,
        })
    }

    /// The fonts every sort sorts, gathered the first time one is sorted:
    /// a reference to each is taken under fontconfig's lock of its caches,
    /// which sorts on several threads at once, each gathering its own,
    /// waited for in turn (each sort five times as long, fifteen at once).
    fn readable(&self) -> *mut FcFontSet {
        let fc = self.fc;
        self.readable
            .get_or_init(|| {
                // SAFETY: the index's configuration, which it holds.
                Readable(unsafe { Worked::readable(fc, self.config.0) })
            })
            .0
    }

    /// The fonts ranked for `language` ahead, as a character asked in it
    /// would have them ranked (`covering`).
    fn rank_ahead(&self, language: &str) {
        let Ok(language) = CString::new(language) else {
            return;
        };
        self.rank(&mut self.worked.lock(), &language);
    }

    /// The fonts ranked for `language`, in `worked` once this returns:
    /// sorted the first time it is asked, with the lock let go of, so that
    /// a question in another language goes on meanwhile; one in this
    /// language waits for the sort under way, said in the log.
    fn rank(&self, worked: &mut MutexGuard<'_, Worked>, language: &CStr) {
        let mut waited = None;
        loop {
            match worked.ranked.get(language) {
                Some(Some(_)) => break,
                Some(None) => {
                    waited.get_or_insert_with(Instant::now);
                    self.sorted.wait(worked);
                }
                None => {
                    worked.ranked.insert(language.to_owned(), None);
                    let (fc, config) = (self.fc, self.config.0);
                    let started = Instant::now();
                    let sorted = MutexGuard::unlocked(worked, || {
                        panic::catch_unwind(AssertUnwindSafe(|| {
                            let read = self.readable();
                            // SAFETY: the index's configuration, which it
                            // holds, and the fonts it gathered of it.
                            unsafe { Worked::rank(fc, config, read, language) }
                        }))
                    });
                    match sorted {
                        Ok(ranked) => {
                            worked.ranked.insert(language.to_owned(), Some(ranked));
                            worked.sorts += 1;
                            self.sorted.notify_all();
                            log::debug!(
                                "fontconfig's fonts ranked for {language:?} in {:?} on the {:?} \
                                 thread, sort {}",
                                started.elapsed(),
                                std::thread::current().name().unwrap_or("unnamed"),
                                worked.sorts
                            );
                        }
                        Err(panic) => {
                            // Sorted again by the next question; those
                            // waiting sort it themselves.
                            worked.ranked.remove(language);
                            self.sorted.notify_all();
                            panic::resume_unwind(panic);
                        }
                    }
                    break;
                }
            }
        }
        if let Some(waited) = waited {
            log::debug!(
                "fontconfig's fonts for {language:?} waited for {:?}, ranked elsewhere",
                waited.elapsed()
            );
        }
    }

    /// The fonts ranked for each of `languages` (`rank`), those no thread
    /// ranks yet at once: each sort on a thread of its own as far as there
    /// are cores, this one among them (`together`), with the lock let go
    /// of; those ranked elsewhere waited for. Characters in many scripts
    /// wait for about one sort a core, not one a language.
    fn rank_together(&self, worked: &mut MutexGuard<'_, Worked>, languages: &[&CStr]) {
        let claimed: Vec<&CStr> = languages
            .iter()
            .copied()
            .filter(|&language| !worked.ranked.contains_key(language))
            .collect();
        if claimed.len() > 1 {
            for &language in &claimed {
                worked.ranked.insert(language.to_owned(), None);
            }
            let (fc, config) = (self.fc, &self.config);
            let sorted = MutexGuard::unlocked(worked, || {
                together(&claimed, |&language| {
                    let started = Instant::now();
                    let ranked = panic::catch_unwind(AssertUnwindSafe(|| {
                        let read = self.readable();
                        // SAFETY: the index's configuration, which it
                        // holds, and the fonts it gathered of it.
                        unsafe { Worked::rank(fc, config.0, read, language) }
                    }));
                    let thread = std::thread::current();
                    let thread = thread.name().unwrap_or("unnamed").to_owned();
                    (ranked, started.elapsed(), thread)
                })
            });
            let mut panicked = None;
            for (&language, sorted) in claimed.iter().zip(sorted) {
                match sorted {
                    Some((Ok(ranked), took, thread)) => {
                        worked.ranked.insert(language.to_owned(), Some(ranked));
                        worked.sorts += 1;
                        log::debug!(
                            "fontconfig's fonts ranked for {language:?} in {took:?} on the \
                             {thread:?} thread, sort {}",
                            worked.sorts
                        );
                    }
                    // Sorted again by the next question; those waiting
                    // sort it themselves.
                    Some((Err(panic), ..)) => {
                        worked.ranked.remove(language);
                        panicked.get_or_insert(panic);
                    }
                    None => {
                        worked.ranked.remove(language);
                    }
                }
            }
            self.sorted.notify_all();
            if let Some(panic) = panicked {
                panic::resume_unwind(panic);
            }
        }
        for &language in languages {
            self.rank(worked, language);
        }
    }

    /// What `each` reads of every font fontconfig lists for `family` (every
    /// font where `None`) in a format fontdb reads, with `objects`.
    fn list<T>(
        &self,
        family: Option<&CStr>,
        objects: &[&CStr],
        mut each: impl FnMut(*mut FcPattern) -> Option<T>,
    ) -> Vec<T> {
        let fc = self.fc;
        let mut found = Vec::new();
        // SAFETY: each pattern, object set and font set made here is freed
        // here, after what `each` reads of it is copied.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            let set = (fc.FcObjectSetCreate)();
            if !pattern.is_null() && !set.is_null() {
                if let Some(family) = family {
                    (fc.FcPatternAddString)(pattern, FC_FAMILY.as_ptr(), family.as_ptr().cast());
                }
                (fc.FcObjectSetAdd)(set, FC_FONTFORMAT.as_ptr());
                for object in objects {
                    (fc.FcObjectSetAdd)(set, object.as_ptr());
                }
                let fonts = (fc.FcFontList)(self.config.0, pattern, set);
                found.extend(
                    patterns(fonts)
                        .filter(|&font| readable(fc, font))
                        .filter_map(&mut each),
                );
                if !fonts.is_null() {
                    (fc.FcFontSetDestroy)(fonts);
                }
            }
            if !set.is_null() {
                (fc.FcObjectSetDestroy)(set);
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
        }
        found
    }
}

impl Worked {
    /// The configuration's fonts in a format fontdb reads, in a set of
    /// their own holding a reference to each; null where none could be
    /// made.
    ///
    /// # Safety
    /// `config` is a configuration held.
    unsafe fn readable(fc: &Fc, config: *mut FcConfig) -> *mut FcFontSet {
        // SAFETY: the configuration's own set, read; the set made holds a
        // reference to each font it adds, its maker's to free.
        unsafe {
            let all = (fc.FcConfigGetFonts)(config, FcSetSystem);
            let read = (fc.FcFontSetCreate)();
            if !read.is_null() {
                for font in patterns(all).filter(|&font| readable(fc, font)) {
                    (fc.FcPatternReference)(font);
                    if (fc.FcFontSetAdd)(read, font) == 0 {
                        (fc.FcPatternDestroy)(font);
                    }
                }
            }
            read
        }
    }

    /// The fonts in a format fontdb reads, sorted for `language` as Pango
    /// sorts what it asks (`pango_fc_patterns_get_font_pattern`): the
    /// configuration's substitutions, the user's preferred families, the
    /// defaults, no character asked; those that add nothing to what the
    /// ones before draw left out.
    ///
    /// # Safety
    /// `config` is a configuration held, and `read` null or a set of its
    /// fonts (`Worked::readable`), which is only read.
    unsafe fn rank(
        fc: &Fc,
        config: *mut FcConfig,
        mut read: *mut FcFontSet,
        language: &CStr,
    ) -> Ranked {
        let mut ranked = Ranked {
            set: ptr::null_mut(),
            fonts: Vec::new(),
        };
        // SAFETY: the pattern is made and freed here; the set sorted holds
        // its own references, and is the ranking's to free.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            if !read.is_null() && !pattern.is_null() {
                if !language.is_empty() {
                    (fc.FcPatternAddString)(pattern, FC_LANG.as_ptr(), language.as_ptr().cast());
                }
                (fc.FcConfigSubstitute)(config, pattern, FcMatchPattern);
                (fc.FcDefaultSubstitute)(pattern);
                let mut result = FcResultMatch;
                ranked.set = (fc.FcFontSetSort)(
                    config,
                    &mut read,
                    1,
                    pattern,
                    1,
                    ptr::null_mut(),
                    &mut result,
                );
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
            ranked.fonts = patterns(ranked.set)
                .filter_map(|font| Some((font, characters(fc, font)?)))
                .collect();
        }
        ranked
    }

    /// The language `character` is asked in, as Pango derives a run's
    /// (`compute_derived_language`): `language` where it writes the
    /// character's script, or where the character is of every script
    /// (digits, punctuation, marks) or of none known; else the script's
    /// own (Arabic's `ar`, Hangul's `ko`); else `xx`, which no font says
    /// it draws, so that no language weighs (an empty one would be taken
    /// as the locale's). A Chinese character (or Bopomofo) is asked in
    /// `language` where it reads them in forms of its own (`reads_han`),
    /// as the text system's language is chosen for them (`han_key`).
    fn asked_in<'a>(&mut self, fc: &Fc, character: char, language: &'a CStr) -> &'a CStr {
        let script = character.script();
        if matches!(script, Script::Common | Script::Inherited | Script::Unknown) {
            return language;
        }
        if matches!(script, Script::Han | Script::Bopomofo) && reads_han(language) {
            return language;
        }
        if !language.is_empty() {
            let writes = self
                .writes
                .entry(language.to_owned())
                // SAFETY: fontconfig's own table, read here.
                .or_insert_with(|| unsafe { scripts_of(fc, language) });
            if writes
                .as_ref()
                .is_none_or(|scripts| scripts.contains(&script))
            {
                return language;
            }
        }
        sample_language(script).unwrap_or(c"xx")
    }
}

impl Ranked {
    /// The file of the first font that draws `character`.
    fn file_drawing(&self, fc: &Fc, character: char) -> Option<PathBuf> {
        let (font, _) = self.fonts.iter().find(|&&(_, characters)| {
            // SAFETY: a character set of a font the sorted set holds.
            unsafe { (fc.FcCharSetHasChar)(characters, u32::from(character)) != 0 }
        })?;
        // SAFETY: as above.
        unsafe { file(fc, *font) }
    }
}

impl FontIndex for Fontconfig {
    /// The characters' languages ranked at once (`rank_together`), as many
    /// as there are cores but one (`at_once`; a machine of two ranks one
    /// at a time, as a window's lines would: sorts at once there take as
    /// long as one after another, and a round ranks languages the files
    /// read for its first may draw), in the order the characters ask: one
    /// character of each script is asked its language, as the language a
    /// character is asked in follows from its script (`asked_in`). Those
    /// ranked are left out of the count, and the characters up to the first
    /// whose language would be one too many are the round's. A check a
    /// character once they are; the lock never held through a sort.
    fn prepare(&self, characters: &[char], language: &str) -> usize {
        let fc = self.fc;
        let language = CString::new(language).unwrap_or_default();
        let mut worked = self.worked.lock();
        let mut languages = HashMap::new();
        let mut seen = HashSet::new();
        let mut asked = Vec::new();
        let mut round = characters.len();
        for (at, &character) in characters.iter().enumerate() {
            let language = *languages
                .entry(character.script())
                .or_insert_with(|| worked.asked_in(fc, character, &language));
            if worked.ranked.contains_key(language) || seen.contains(language) {
                continue;
            }
            if asked.len() == self.at_once {
                round = at;
                break;
            }
            seen.insert(language);
            asked.push(language);
        }
        self.rank_together(&mut worked, &asked);
        round
    }

    fn families(&self) -> Vec<String> {
        let fc = self.fc;
        self.list(None, &[FC_FAMILY], |font| {
            // SAFETY: a pattern of the set `list` holds.
            let family = unsafe { string(fc, font, FC_FAMILY) }?;
            Some(family.to_string_lossy().into_owned())
        })
    }

    fn files_of(&self, family: &str) -> Vec<PathBuf> {
        let Ok(family) = CString::new(family) else {
            return Vec::new();
        };
        let fc = self.fc;
        let mut files = self.list(Some(&family), &[FC_FILE], |font| {
            // SAFETY: a pattern of the set `list` holds.
            unsafe { file(fc, font) }
        });
        // A variable font is listed once for each of its named instances.
        files.sort_unstable();
        files.dedup();
        files
    }

    fn covering(&self, characters: &[char], language: &str) -> Vec<PathBuf> {
        let fc = self.fc;
        let language = CString::new(language).unwrap_or_default();
        let mut worked = self.worked.lock();
        let mut files = Vec::new();
        let mut named = HashSet::new();
        for &character in characters {
            let asked = worked.asked_in(fc, character, &language);
            self.rank(&mut worked, asked);
            if let Some(file) = worked
                .ranked
                .get(asked)
                .and_then(Option::as_ref)
                .and_then(|ranked| ranked.file_drawing(fc, character))
                && named.insert(file.clone())
            {
                files.push(file);
            }
        }
        files
    }
}

/// `each` of `items` at once: on threads of their own as far as there are
/// cores, this one among them; the answers in the order of `items`, `None`
/// for one never answered (a thread that panicked on another).
fn together<I: Sync, T: Send>(items: &[I], each: impl Fn(&I) -> T + Sync) -> Vec<Option<T>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(items.len());
    if threads <= 1 {
        return items.iter().map(|item| Some(each(item))).collect();
    }
    let next = AtomicUsize::new(0);
    let answers: Mutex<Vec<Option<T>>> = Mutex::new(items.iter().map(|_| None).collect());
    let work = || {
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else {
                break;
            };
            let answer = each(item);
            answers.lock()[at] = Some(answer);
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..threads {
            // One that cannot be made leaves its share to the others.
            let _ = std::thread::Builder::new()
                .name("fontconfig sort".into())
                .spawn_scoped(scope, &work);
        }
        work();
    });
    answers.into_inner()
}

/// The patterns of `fonts`, none where it is null.
///
/// # Safety
/// `fonts` is null or a font set that outlives what is read of it.
unsafe fn patterns(fonts: *mut FcFontSet) -> impl Iterator<Item = *mut FcPattern> {
    let (count, first) = if fonts.is_null() {
        (0, ptr::null_mut())
    } else {
        // SAFETY: a font set fontconfig made.
        unsafe { (usize::try_from((*fonts).nfont).unwrap_or(0), (*fonts).fonts) }
    };
    // SAFETY: `count` patterns from `first`, as the set says.
    (0..count).map(move |at| unsafe { *first.add(at) })
}

/// The first value of `object` in `font`, a string.
///
/// # Safety
/// `font` is a pattern that outlives the string.
unsafe fn string<'a>(fc: &Fc, font: *mut FcPattern, object: &CStr) -> Option<&'a CStr> {
    let mut value: *mut u8 = ptr::null_mut();
    // SAFETY: as the caller says.
    let found = unsafe { (fc.FcPatternGetString)(font, object.as_ptr(), 0, &mut value) };
    if found != FcResultMatch || value.is_null() {
        return None;
    }
    // SAFETY: fontconfig's string, nul-terminated, the pattern's.
    Some(unsafe { CStr::from_ptr(value as *const c_char) })
}

/// The file of `font`.
///
/// # Safety
/// `font` is a pattern of a set that lives through the call.
unsafe fn file(fc: &Fc, font: *mut FcPattern) -> Option<PathBuf> {
    // SAFETY: as the caller says.
    let path = unsafe { string(fc, font, FC_FILE) }?;
    Some(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

/// Whether `font` is in a format fontdb reads.
///
/// # Safety
/// `font` is a pattern of a set that lives through the call.
unsafe fn readable(fc: &Fc, font: *mut FcPattern) -> bool {
    // SAFETY: as the caller says.
    unsafe { string(fc, font, FC_FONTFORMAT) }.is_some_and(|format| READ.contains(&format))
}

/// The characters `font` draws, its own set.
///
/// # Safety
/// `font` is a pattern of a set that outlives the character set.
unsafe fn characters(fc: &Fc, font: *mut FcPattern) -> Option<*mut FcCharSet> {
    let mut characters: *mut FcCharSet = ptr::null_mut();
    // SAFETY: as the caller says; the set read is the pattern's own.
    let found = unsafe { (fc.FcPatternGetCharSet)(font, FC_CHARSET.as_ptr(), 0, &mut characters) };
    (found == FcResultMatch && !characters.is_null()).then_some(characters)
}

/// Whether `language` (a BCP 47 tag) reads Chinese characters in forms of
/// its own, as `han_key` names them: Japanese, Korean, Chinese, Cantonese.
/// Fontconfig's orthography of Korean holds no Chinese character, though
/// Korean writes them (Hanja), and the distributions' rules choose a
/// Korean face for them by the language asked.
fn reads_han(language: &CStr) -> bool {
    let primary = language
        .to_bytes()
        .split(|&byte| byte == b'-' || byte == b'_')
        .next()
        .unwrap_or_default();
    [&b"ja"[..], b"ko", b"zh", b"yue"]
        .iter()
        .any(|han| primary.eq_ignore_ascii_case(han))
}

/// The scripts `language` is written in, as fontconfig's orthography of it
/// holds them; `None` where fontconfig knows no such language.
///
/// # Safety
/// Fontconfig's library, opened.
unsafe fn scripts_of(fc: &Fc, language: &CStr) -> Option<HashSet<Script>> {
    // SAFETY: fontconfig's own table, not to be freed.
    let orthography = unsafe { (fc.FcLangGetCharSet)(language.as_ptr().cast()) };
    if orthography.is_null() {
        return None;
    }
    let mut scripts = HashSet::new();
    let mut page = [0u32; FC_CHARSET_MAP_SIZE as usize];
    let mut next = 0;
    // SAFETY: a page of the set at a time, as fontconfig walks one.
    let mut base = unsafe { (fc.FcCharSetFirstPage)(orthography, page.as_mut_ptr(), &mut next) };
    while base != FC_CHARSET_DONE {
        for (word, bits) in (0..).zip(page) {
            for bit in (0..32).filter(|bit| bits & (1 << bit) != 0) {
                if let Some(character) = char::from_u32(base + word * 32 + bit) {
                    scripts.insert(character.script());
                }
            }
        }
        // SAFETY: as above.
        base = unsafe { (fc.FcCharSetNextPage)(orthography, page.as_mut_ptr(), &mut next) };
    }
    Some(scripts)
}

/// A language written in `script`, as Pango names one
/// (`pango_script_get_sample_language`); none for a script no language
/// stands for (Han, which Chinese, Japanese and Korean share).
fn sample_language(script: Script) -> Option<&'static CStr> {
    Some(match script {
        Script::Arabic => c"ar",
        Script::Armenian => c"hy",
        Script::Bengali => c"bn",
        Script::Cherokee => c"chr",
        Script::Coptic => c"cop",
        Script::Cyrillic => c"ru",
        Script::Devanagari => c"hi",
        Script::Ethiopic => c"am",
        Script::Georgian => c"ka",
        Script::Greek => c"el",
        Script::Gujarati => c"gu",
        Script::Gurmukhi => c"pa",
        Script::Hangul => c"ko",
        Script::Hebrew => c"he",
        Script::Hiragana | Script::Katakana => c"ja",
        Script::Kannada => c"kn",
        Script::Khmer => c"km",
        Script::Lao => c"lo",
        Script::Latin => c"en",
        Script::Malayalam => c"ml",
        Script::Mongolian => c"mn",
        Script::Myanmar => c"my",
        Script::Oriya => c"or",
        Script::Sinhala => c"si",
        Script::Syriac => c"syr",
        Script::Tamil => c"ta",
        Script::Telugu => c"te",
        Script::Thaana => c"dv",
        Script::Thai => c"th",
        Script::Tibetan => c"bo",
        Script::Canadian_Aboriginal => c"iu",
        Script::Tagalog => c"tl",
        Script::Hanunoo => c"hnn",
        Script::Buhid => c"bku",
        Script::Tagbanwa => c"tbw",
        Script::Osmanya => c"so",
        Script::Ugaritic => c"uga",
        Script::Buginese => c"bug",
        Script::Syloti_Nagri => c"syl",
        Script::Old_Persian => c"peo",
        Script::Nko => c"nqo",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fontconfig's index of a folder of Zed's two families, Lilex and IBM
    /// Plex Sans, as it indexes the system's; `None` where fontconfig's
    /// library does not open. The folder it caches in is the caller's to
    /// remove.
    fn two_families() -> Option<(Fontconfig, PathBuf, PathBuf)> {
        let Ok(fc) = LIB_RESULT.as_ref() else {
            eprintln!("no fontconfig to open: nothing to check");
            return None;
        };
        let fonts = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/fonts")
            .canonicalize()
            .unwrap();
        let cache = std::env::temp_dir().join(format!(
            "gpui-fontconfig-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&cache).unwrap();
        let conf = cache.join("fonts.conf");
        std::fs::write(
            &conf,
            format!(
                "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
                 <fontconfig><dir>{}</dir><dir>{}</dir><cachedir>{}</cachedir></fontconfig>\n",
                fonts.join("lilex").display(),
                fonts.join("ibm-plex-sans").display(),
                cache.display(),
            ),
        )
        .unwrap();
        let conf = CString::new(conf.as_os_str().as_bytes()).unwrap();
        // SAFETY: a configuration of its own, read from the file written,
        // handed to the index, which frees it.
        let config = unsafe {
            let config = (fc.FcConfigCreate)();
            assert!((fc.FcConfigParseAndLoad)(config, conf.as_ptr().cast(), 1) != 0);
            assert!((fc.FcConfigBuildFonts)(config) != 0);
            config
        };
        let index = Fontconfig::listing(fc, config).expect("the folder's fonts listed");
        Some((index, fonts, cache))
    }

    /// Fontconfig's index of a folder of two families, as it indexes the
    /// system's: every family listed, a family's files, the font drawing a
    /// character the other lacks, nothing for one none draws.
    #[test]
    fn fontconfig_lists_families_and_files_and_a_character_s_font() {
        let Some((index, fonts, cache)) = two_families() else {
            return;
        };

        let families = index.families();
        assert!(
            families.iter().any(|family| family == "Lilex"),
            "{families:?}"
        );
        assert!(
            families.iter().any(|family| family == "IBM Plex Sans"),
            "{families:?}"
        );

        let lilex = index.files_of("Lilex");
        assert!(!lilex.is_empty());
        assert!(
            lilex
                .iter()
                .all(|file| file.starts_with(fonts.join("lilex"))),
            "{lilex:?}"
        );
        assert!(index.files_of("No Such Family").is_empty());

        // Box drawing, which Lilex draws and IBM Plex Sans does not: one
        // file for the two characters, the second drawn by the first's.
        let covering = index.covering(&['\u{2500}', '\u{2502}'], "en");
        assert_eq!(covering.len(), 1, "{covering:?}");
        assert!(covering[0].starts_with(fonts.join("lilex")), "{covering:?}");
        assert!(index.covering(&['\u{10fffd}'], "en").is_empty());

        drop(index);
        std::fs::remove_dir_all(&cache).ok();
    }

    /// However many characters are asked, the fonts are sorted once for
    /// each language they are asked in, not once a character: ten thousand
    /// characters no font draws (a sort scores every font of the system,
    /// milliseconds each where thousands are installed), the box drawing
    /// ones Lilex draws, a letter and a digit, asked in French, sort once;
    /// the Greek and Han ones, scripts French is not written in, are asked
    /// in Greek and in no language.
    #[test]
    fn fontconfig_lists_the_fonts_of_a_language_once() {
        let Some((index, fonts, cache)) = two_families() else {
            return;
        };
        let unseen: Vec<char> = (0xf0000..0xf2710).filter_map(char::from_u32).collect();
        assert_eq!(unseen.len(), 10_000);
        assert!(index.covering(&unseen, "fr-FR").is_empty());
        let covering = index.covering(&['\u{2500}', '\u{2502}'], "fr-FR");
        assert_eq!(covering.len(), 1, "{covering:?}");
        assert!(covering[0].starts_with(fonts.join("lilex")), "{covering:?}");
        assert!(!index.covering(&['a', '1'], "fr-FR").is_empty());
        let languages = |index: &Fontconfig| {
            let mut ranked: Vec<CString> = index.worked.lock().ranked.keys().cloned().collect();
            ranked.sort();
            ranked
        };
        assert_eq!(languages(&index), [c"fr-FR"]);

        index.covering(&['\u{3b1}', '\u{6f22}', '\u{3b2}'], "fr-FR");
        assert_eq!(languages(&index), [c"el", c"fr-FR", c"xx"]);

        drop(index);
        std::fs::remove_dir_all(&cache).ok();
    }

    /// Fontconfig's index made on a thread of its own, as the text system
    /// is: what it is asked answered once it is made, the fonts ranked there
    /// for the text system's language before any character is asked, and
    /// for a language set later; where no index is made, nothing listed,
    /// the text system to read every font.
    #[test]
    fn fontconfig_lists_from_a_thread_of_its_own() {
        let Some((index, fonts, cache)) = two_families() else {
            return;
        };
        let (made, thread) = Made::spawn(move || Some(index), "fr-FR".to_owned()).unwrap();
        thread.join().unwrap();
        let ranked = |made: &Made| {
            let mut ranked: Vec<CString> = made
                .index()
                .expect("the index made")
                .worked
                .lock()
                .ranked
                .keys()
                .cloned()
                .collect();
            ranked.sort();
            ranked
        };
        assert_eq!(ranked(&made), [c"fr-FR"], "ranked ahead");
        assert!(made.lists());
        assert!(made.families().iter().any(|family| family == "Lilex"));
        assert!(!made.files_of("Lilex").is_empty());
        let covering = made.covering(&['\u{2500}'], "fr-FR");
        assert_eq!(covering.len(), 1, "{covering:?}");
        assert!(covering[0].starts_with(fonts.join("lilex")), "{covering:?}");

        // A language set once the thread ended: ranked on another.
        made.will_ask_in("el");
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        while made.ahead.lock().ranking && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert_eq!(ranked(&made), [c"el", c"fr-FR"]);
        drop(made);
        std::fs::remove_dir_all(&cache).ok();

        // A language set while the index is made: ranked once it is.
        let Some((index, _, cache)) = two_families() else {
            return;
        };
        let (made, _) = Made::spawn(
            move || {
                std::thread::sleep(std::time::Duration::from_millis(50));
                Some(index)
            },
            "fr-FR".to_owned(),
        )
        .unwrap();
        made.will_ask_in("el");
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        while made.ahead.lock().ranking && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(
            ranked(&made).contains(&c"el".to_owned()),
            "{:?}",
            ranked(&made)
        );
        drop(made);
        std::fs::remove_dir_all(&cache).ok();

        // None made: asked before the thread made it, waited for.
        let (none, _) = Made::spawn(
            || {
                std::thread::sleep(std::time::Duration::from_millis(50));
                None
            },
            "fr-FR".to_owned(),
        )
        .unwrap();
        assert!(!none.lists());
        assert!(none.families().is_empty());
        assert!(none.covering(&['a'], "fr-FR").is_empty());
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        while none.ahead.lock().ranking && Instant::now() < deadline {
            std::thread::yield_now();
        }
        none.will_ask_in("el");
        assert!(!none.ahead.lock().ranking, "no thread for no index");
    }

    /// A question waits for the fonts ranked for its own language while
    /// they are sorted elsewhere, never for another language's: the index's
    /// lock is let go of through a sort.
    #[test]
    fn fontconfig_lists_while_another_language_is_ranked() {
        let Some((index, fonts, cache)) = two_families() else {
            return;
        };
        let index = Arc::new(index);
        // Greek's fonts being sorted elsewhere.
        index.worked.lock().ranked.insert(c"el".to_owned(), None);
        let ask = |characters: &'static [char], language: &'static str| {
            let index = index.clone();
            let (answer, answered) = std::sync::mpsc::channel();
            std::thread::spawn(move || answer.send(index.covering(characters, language)));
            answered
        };
        let long = std::time::Duration::from_secs(10);

        let covering = ask(&['\u{2500}'], "fr-FR")
            .recv_timeout(long)
            .expect("French's fonts, Greek's not waited for");
        assert_eq!(covering.len(), 1, "{covering:?}");
        assert!(covering[0].starts_with(fonts.join("lilex")), "{covering:?}");

        let greek = ask(&['\u{3b1}'], "el");
        assert!(
            greek
                .recv_timeout(std::time::Duration::from_millis(200))
                .is_err(),
            "waiting for Greek's fonts"
        );
        // The sort elsewhere ends.
        // SAFETY: the index's configuration, which it holds, and the fonts
        // it gathered of it.
        let ranked = unsafe { Worked::rank(index.fc, index.config.0, index.readable(), c"el") };
        index
            .worked
            .lock()
            .ranked
            .insert(c"el".to_owned(), Some(ranked));
        index.sorted.notify_all();
        greek
            .recv_timeout(long)
            .expect("Greek's fonts, once ranked");

        drop(index);
        std::fs::remove_dir_all(&cache).ok();
    }

    /// The fonts for characters prepared on another thread (a folder's
    /// names, on the worker listing it) are ranked there for the language
    /// each is asked in, each once, as many languages at once as there are
    /// cores, the characters of the next round left for the next call: the
    /// window's question then sorts nothing, nor does preparing them again.
    #[test]
    fn fontconfig_lists_what_was_prepared_without_sorting() {
        let Some((mut index, fonts, cache)) = two_families() else {
            return;
        };
        // Two at once, as on a machine of two cores: the characters up to
        // Hebrew, a third, are the first round's.
        index.at_once = 2;
        let index = Arc::new(index);
        let prepared = index.clone();
        let characters = [
            '\u{3b1}', '\u{2500}', '\u{e9}', '\u{5d0}', '\u{3b2}', '\u{e44}',
        ];
        let rounds = std::thread::spawn(move || {
            let first = prepared.prepare(&characters, "fr-FR");
            let (sorts, ranked) = {
                let worked = prepared.worked.lock();
                (worked.sorts, worked.ranked.len())
            };
            let second = prepared.prepare(&characters[first..], "fr-FR");
            (first, sorts, ranked, second)
        })
        .join()
        .unwrap();
        assert_eq!(rounds, (3, 2, 2, 3));
        let worked = || {
            let worked = index.worked.lock();
            let mut ranked: Vec<CString> = worked.ranked.keys().cloned().collect();
            ranked.sort();
            let sorted = worked.ranked.values().all(Option::is_some);
            (ranked, worked.sorts, sorted)
        };
        let languages = [c"el", c"fr-FR", c"he", c"th"].map(CStr::to_owned).to_vec();
        assert_eq!(worked(), (languages, 4, true));

        let covering = index.covering(&['\u{2500}', '\u{3b1}'], "fr-FR");
        assert!(
            covering
                .iter()
                .any(|file| file.starts_with(fonts.join("lilex"))),
            "{covering:?}"
        );
        assert_eq!(index.prepare(&['\u{3b3}', 'a', '\u{5d1}'], "fr-FR"), 3);
        assert_eq!(worked().1, 4, "sorted nothing more");

        drop(index);
        std::fs::remove_dir_all(&cache).ok();
    }

    /// Languages ranked together (`together`) are shared between threads
    /// as far as there are cores, each once, the answers in their order.
    #[test]
    fn fontconfig_lists_ranked_together_each_in_its_place() {
        let items: Vec<u32> = (0..16).collect();
        let answers = together(&items, |&item| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            (item * 2, std::thread::current().id())
        });
        let doubled: Vec<u32> = answers
            .iter()
            .flatten()
            .map(|&(doubled, _)| doubled)
            .collect();
        assert_eq!(
            doubled,
            items.iter().map(|item| item * 2).collect::<Vec<_>>()
        );
        let threads: HashSet<_> = answers
            .iter()
            .flatten()
            .map(|&(_, thread)| thread)
            .collect();
        let cores = std::thread::available_parallelism().map_or(1, NonZero::get);
        assert_eq!(threads.len() > 1, cores > 1, "{} threads", threads.len());
        assert!(together(&[] as &[u32], |&item| item).is_empty());
    }

    /// Two indexes of the system's fonts, as the window's and the
    /// application's own are, hold one configuration: fontconfig's of the
    /// process, loaded once.
    #[test]
    fn fontconfig_lists_through_the_process_s_one_configuration() {
        let (Some(first), Some(second)) = (Fontconfig::new(), Fontconfig::new()) else {
            eprintln!("no fontconfig, or no font it lists: nothing to check");
            return;
        };
        assert_eq!(first.config.0, second.config.0);
    }

    /// A character is asked in the text's language where that language is
    /// written in its script, in the script's own where it is not, and in
    /// the text's for what every script shares; a Chinese character in the
    /// text's where it reads them, Korean included.
    #[test]
    fn fontconfig_lists_a_character_in_its_script_s_language() {
        let Some((index, _, cache)) = two_families() else {
            return;
        };
        let fc = index.fc;
        let mut worked = index.worked.lock();
        for (character, language, asked) in [
            ('é', c"fr-FR", c"fr-FR"),
            ('1', c"fr-FR", c"fr-FR"),
            ('\u{2500}', c"fr-FR", c"fr-FR"),
            ('\u{3b1}', c"fr-FR", c"el"),
            ('\u{627}', c"fr-FR", c"ar"),
            ('\u{6f22}', c"fr-FR", c"xx"),
            ('\u{6f22}', c"ja", c"ja"),
            ('\u{3042}', c"ja", c"ja"),
            ('\u{d55c}', c"ja", c"ko"),
            // Korean writes Chinese characters (Hanja), which its
            // orthography leaves out: asked in Korean, for Korean forms.
            ('\u{6f22}', c"ko", c"ko"),
            ('\u{d55c}', c"ko", c"ko"),
            ('\u{3105}', c"zh-TW", c"zh-TW"),
            ('\u{6f22}', c"zh-TW", c"zh-TW"),
            ('\u{6f22}', c"zh-HK", c"zh-HK"),
            ('\u{3b1}', c"", c"el"),
            ('a', c"", c"en"),
            ('1', c"", c""),
            // A language fontconfig does not know is taken to write every
            // script, as Pango takes it.
            ('\u{3b1}', c"C", c"C"),
        ] {
            assert_eq!(
                worked.asked_in(fc, character, language),
                asked,
                "{character} in {language:?}"
            );
        }
        drop(worked);
        drop(index);
        std::fs::remove_dir_all(&cache).ok();
    }
}
