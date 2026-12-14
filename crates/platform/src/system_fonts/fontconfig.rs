//! Fontconfig's index of the system's fonts, asked through its library:
//! the files of a family, the family an alias stands for, the file
//! drawing a character, every file, each answered from the caches
//! fontconfig keeps for its folders of fonts, no font file opened. Its
//! library is opened as it is first asked (`dlopen`, the binding gpui
//! links), so skwir runs where it is not installed; its configuration is
//! fontconfig's of the process, the one the window's text system reads
//! through (vendored gpui's 0104), loaded once.

use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString, OsStr, c_char};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::ptr;

use fontconfig_sys::constants::{
    FC_CHARSET, FC_CHARSET_DONE, FC_CHARSET_MAP_SIZE, FC_FAMILY, FC_FILE, FC_FONTFORMAT, FC_LANG,
};
use fontconfig_sys::statics::LIB_RESULT;
use fontconfig_sys::{
    Fc, FcCharSet, FcConfig, FcFontSet, FcMatchPattern, FcPattern, FcResultMatch, FcSetSystem,
};
use unicode_script::{Script, UnicodeScript as _};

/// The formats fontdb reads: TrueType and OpenType (CFF), collections
/// included. Type 1 and bitmap fonts are left out, as fontdb's own scan
/// leaves them.
const READ: [&CStr; 2] = [c"TrueType", c"CFF"];

/// Fontconfig's index, over a configuration it holds a reference to.
pub(super) struct Fontconfig {
    fc: &'static Fc,
    config: *mut FcConfig,
    /// The fonts ranked for each language a character was asked in, sorted
    /// the first time.
    ranked: HashMap<CString, Ranked>,
    /// The scripts each language asked writes, as fontconfig's
    /// orthographies say; `None` for a language they do not know.
    writes: HashMap<CString, Option<HashSet<Script>>>,
}

// SAFETY: what the index keeps (the sets it sorted) is used by one thread
// at a time, the index being asked under `SystemFonts`' lock. The
// configuration is the process's, which the window's text system may ask
// at once: fontconfig's calls on one are safe from several threads since
// its 2.10.91 (Pango sorts on it from a pool of threads), and it keeps no
// state of a thread's.
unsafe impl Send for Fontconfig {}

impl Drop for Fontconfig {
    fn drop(&mut self) {
        for ranked in self.ranked.values() {
            if !ranked.set.is_null() {
                // SAFETY: a set fontconfig sorted, freed once, before the
                // configuration its fonts are of.
                unsafe { (self.fc.FcFontSetDestroy)(ranked.set) };
            }
        }
        // SAFETY: this index's reference, let go of once.
        unsafe { (self.fc.FcConfigDestroy)(self.config) };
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

impl Fontconfig {
    /// The system's index, where fontconfig's library opens and its
    /// configuration lists a font.
    pub(super) fn new() -> Option<Self> {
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

    /// The index of the configuration file `conf`, its fonts read.
    #[cfg(test)]
    pub(super) fn of_file(conf: &std::path::Path) -> Option<Self> {
        let fc = LIB_RESULT.as_ref().ok()?;
        let conf = CString::new(conf.as_os_str().as_bytes()).ok()?;
        // SAFETY: a configuration made here, handed to the index, which
        // frees it, or freed here where it does not load.
        unsafe {
            let config = (fc.FcConfigCreate)();
            if config.is_null() {
                return None;
            }
            if (fc.FcConfigParseAndLoad)(config, conf.as_ptr().cast(), 1) == 0
                || (fc.FcConfigBuildFonts)(config) == 0
            {
                (fc.FcConfigDestroy)(config);
                return None;
            }
            Self::listing(fc, config)
        }
    }

    /// The index of `config`, a reference handed to it, where it lists a
    /// font; the reference let go of where it lists none.
    fn listing(fc: &'static Fc, config: *mut FcConfig) -> Option<Self> {
        if config.is_null() {
            return None;
        }
        let index = Self {
            fc,
            config,
            ranked: HashMap::new(),
            writes: HashMap::new(),
        };
        // SAFETY: the configuration's own set, not to be freed, read while
        // the configuration lives.
        let fonts = unsafe { (fc.FcConfigGetFonts)(config, FcSetSystem) };
        // SAFETY: as above.
        if fonts.is_null() || unsafe { (*fonts).nfont } == 0 {
            return None;
        }
        Some(index)
    }

    /// What `each` reads of every font fontconfig lists for `family`
    /// (every font where `None`) in a format fontdb reads.
    fn list<T>(
        &self,
        family: Option<&CStr>,
        mut each: impl FnMut(*mut FcPattern) -> Option<T>,
    ) -> Vec<T> {
        let fc = self.fc;
        let mut found = Vec::new();
        // SAFETY: the pattern, object set and font set made here are freed
        // here, after what `each` reads of the fonts is copied.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            let objects = (fc.FcObjectSetCreate)();
            if !pattern.is_null() && !objects.is_null() {
                if let Some(family) = family {
                    (fc.FcPatternAddString)(pattern, FC_FAMILY.as_ptr(), family.as_ptr().cast());
                }
                for object in [FC_FONTFORMAT, FC_FILE, FC_FAMILY] {
                    (fc.FcObjectSetAdd)(objects, object.as_ptr());
                }
                let fonts = (fc.FcFontList)(self.config, pattern, objects);
                found.extend(
                    patterns(fonts)
                        .filter(|&font| readable(fc, font))
                        .filter_map(&mut each),
                );
                if !fonts.is_null() {
                    (fc.FcFontSetDestroy)(fonts);
                }
            }
            if !objects.is_null() {
                (fc.FcObjectSetDestroy)(objects);
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
        }
        found
    }

    /// The configuration's fonts in a format fontdb reads, each referenced:
    /// the set is the caller's to free. Null where it cannot be made.
    ///
    /// # Safety
    /// Called on this index's configuration.
    unsafe fn readable_fonts(&self) -> *mut FcFontSet {
        let fc = self.fc;
        // SAFETY: the configuration's own set read, a reference to each
        // font taken for the set made here.
        unsafe {
            let all = (fc.FcConfigGetFonts)(self.config, FcSetSystem);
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

    /// `pattern` completed as Pango completes what it asks: the
    /// configuration's substitutions, the user's preferred families, the
    /// defaults.
    ///
    /// # Safety
    /// `pattern` is a pattern made for the caller.
    unsafe fn complete(&self, pattern: *mut FcPattern) {
        // SAFETY: as the caller says.
        unsafe {
            (self.fc.FcConfigSubstitute)(self.config, pattern, FcMatchPattern);
            (self.fc.FcDefaultSubstitute)(pattern);
        }
    }

    /// The files holding the faces of `family`.
    pub(super) fn files_of(&self, family: &str) -> Vec<PathBuf> {
        let Ok(family) = CString::new(family) else {
            return Vec::new();
        };
        let fc = self.fc;
        let mut files = self.list(Some(&family), |font| {
            // SAFETY: a pattern of the set `list` holds.
            unsafe { file(fc, font) }
        });
        // A variable font is listed once for each of its named instances.
        files.sort_unstable();
        files.dedup();
        files
    }

    /// The family fontconfig takes `alias` for (`sans-serif`, `monospace`):
    /// that of the font it matches it to among those in a format fontdb
    /// reads, the one it would rank first, found without ranking them.
    pub(super) fn matched(&self, alias: &str) -> Option<String> {
        let alias = CString::new(alias).ok()?;
        let fc = self.fc;
        // SAFETY: the pattern, the set of fonts read and the font matched
        // are made and freed here, after the family read of it is copied.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            let mut read = self.readable_fonts();
            let mut family = None;
            if !pattern.is_null() && !read.is_null() {
                (fc.FcPatternAddString)(pattern, FC_FAMILY.as_ptr(), alias.as_ptr().cast());
                self.complete(pattern);
                let mut result = FcResultMatch;
                let font =
                    (fc.FcFontSetMatch)(self.config, &raw mut read, 1, pattern, &raw mut result);
                if !font.is_null() {
                    family = string(fc, font, FC_FAMILY)
                        .map(|family| family.to_string_lossy().into_owned());
                    (fc.FcPatternDestroy)(font);
                }
            }
            if !read.is_null() {
                (fc.FcFontSetDestroy)(read);
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
            family
        }
    }

    /// For each of `characters`, the file of the font fontconfig ranks
    /// first for it among those in a format fontdb reads that draw it, in
    /// the first of `languages` written in its script (`asked_in`).
    pub(super) fn covering(
        &mut self,
        characters: &[char],
        languages: &[String],
    ) -> Vec<Option<PathBuf>> {
        let fc = self.fc;
        let languages: Vec<CString> = languages
            .iter()
            .filter_map(|language| CString::new(language_tag(language)).ok())
            .filter(|language| !language.is_empty())
            .collect();
        characters
            .iter()
            .map(|&character| {
                let asked = self.asked_in(character, &languages);
                self.ranked_for(asked).file_drawing(fc, character)
            })
            .collect()
    }

    /// The languages the fonts were ranked for, in order.
    #[cfg(test)]
    pub(super) fn ranked(&self) -> Vec<&CStr> {
        let mut ranked: Vec<&CStr> = self.ranked.keys().map(CString::as_c_str).collect();
        ranked.sort_unstable();
        ranked
    }

    /// The fonts ranked for `language`, sorted the first time it is asked.
    fn ranked_for(&mut self, language: &CStr) -> &Ranked {
        if !self.ranked.contains_key(language) {
            // SAFETY: this index's configuration.
            let ranked = unsafe { self.rank(language) };
            self.ranked.insert(language.to_owned(), ranked);
        }
        &self.ranked[language]
    }

    /// The fonts in a format fontdb reads, sorted for `language` as Pango
    /// sorts what it asks (`pango_fc_patterns_get_font_pattern`): no
    /// character asked; those that add nothing to what the ones before
    /// draw left out.
    ///
    /// # Safety
    /// Called on this index's configuration.
    unsafe fn rank(&self, language: &CStr) -> Ranked {
        let fc = self.fc;
        let mut ranked = Ranked {
            set: ptr::null_mut(),
            fonts: Vec::new(),
        };
        // SAFETY: the set of the fonts read and the pattern are made and
        // freed here; the set sorted holds its own references to its fonts,
        // and is the ranking's to free.
        unsafe {
            let mut read = self.readable_fonts();
            let pattern = (fc.FcPatternCreate)();
            if !read.is_null() && !pattern.is_null() {
                if !language.is_empty() {
                    (fc.FcPatternAddString)(pattern, FC_LANG.as_ptr(), language.as_ptr().cast());
                }
                self.complete(pattern);
                let mut result = FcResultMatch;
                ranked.set = (fc.FcFontSetSort)(
                    self.config,
                    &raw mut read,
                    1,
                    pattern,
                    1,
                    ptr::null_mut(),
                    &raw mut result,
                );
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
            if !read.is_null() {
                (fc.FcFontSetDestroy)(read);
            }
            ranked.fonts = patterns(ranked.set)
                .filter_map(|font| Some((font, characters(fc, font)?)))
                .collect();
        }
        ranked
    }

    /// The language `character` is asked in, as Pango derives a run's
    /// (`compute_derived_language`): the first of `languages` written in
    /// the character's script, or the first where the character is of
    /// every script (digits, punctuation, marks) or of none known; else the
    /// script's own (Arabic's `ar`, Hangul's `ko`); else `xx`, which no
    /// font says it draws, so that no language weighs (an empty one would
    /// be taken as the locale's). A Chinese character (or Bopomofo) is
    /// asked in the first that reads them in forms of its own
    /// (`reads_han`), as the window's text system asks them (gpui's 0104,
    /// its language chosen for them by 0074's `han_key`).
    fn asked_in<'a>(&mut self, character: char, languages: &'a [CString]) -> &'a CStr {
        let script = character.script();
        if matches!(script, Script::Common | Script::Inherited | Script::Unknown) {
            return languages.first().map_or(c"", CString::as_c_str);
        }
        let fc = self.fc;
        let han = matches!(script, Script::Han | Script::Bopomofo);
        for language in languages {
            if han && reads_han(language) {
                return language;
            }
            let writes = self
                .writes
                .entry(language.clone())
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

    /// Every file of a font in a format fontdb reads.
    pub(super) fn files(&self) -> Vec<PathBuf> {
        let fc = self.fc;
        let mut files = self.list(None, |font| {
            // SAFETY: a pattern of the set `list` holds.
            unsafe { file(fc, font) }
        });
        files.sort_unstable();
        files.dedup();
        files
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

/// `language`, a BCP 47 tag (`locale::languages`), as fontconfig names a
/// language: `fr-FR` is `fr-fr`, `pt_BR` `pt-br`.
pub(super) fn language_tag(language: &str) -> String {
    language.replace('_', "-").to_ascii_lowercase()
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
    let found = unsafe { (fc.FcPatternGetString)(font, object.as_ptr(), 0, &raw mut value) };
    if found != FcResultMatch || value.is_null() {
        return None;
    }
    // SAFETY: fontconfig's string, nul-terminated, the pattern's.
    Some(unsafe { CStr::from_ptr(value.cast::<c_char>()) })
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
    let found =
        unsafe { (fc.FcPatternGetCharSet)(font, FC_CHARSET.as_ptr(), 0, &raw mut characters) };
    (found == FcResultMatch && !characters.is_null()).then_some(characters)
}

/// Whether `language` (a BCP 47 tag) reads Chinese characters in forms of
/// its own: Japanese, Korean, Chinese, Cantonese. Fontconfig's orthography
/// of Korean holds no Chinese character, though Korean writes them (Hanja),
/// and the distributions' rules choose a Korean face for them by the
/// language asked.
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
    let mut base =
        unsafe { (fc.FcCharSetFirstPage)(orthography, page.as_mut_ptr(), &raw mut next) };
    while base != FC_CHARSET_DONE {
        for (word, bits) in (0..).zip(page) {
            for bit in (0..32).filter(|bit| bits & (1 << bit) != 0) {
                if let Some(character) = char::from_u32(base + word * 32 + bit) {
                    scripts.insert(character.script());
                }
            }
        }
        // SAFETY: as above.
        base = unsafe { (fc.FcCharSetNextPage)(orthography, page.as_mut_ptr(), &raw mut next) };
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

    /// A character is asked in the first of the user's languages written
    /// in its script, in the script's own where none is, and in the first
    /// for what every script shares.
    #[test]
    fn a_character_is_asked_in_its_script_s_language() {
        let Some(mut index) = Fontconfig::new() else {
            eprintln!("skipped: no fontconfig, or no font it lists");
            return;
        };
        let languages = |tags: &[&str]| -> Vec<CString> {
            tags.iter().map(|tag| CString::new(*tag).unwrap()).collect()
        };
        for (character, tags, asked) in [
            ('é', &["fr-fr"][..], c"fr-fr"),
            ('1', &["fr-fr", "ja"], c"fr-fr"),
            ('\u{3b1}', &["fr-fr"], c"el"),
            ('\u{627}', &["fr-fr"], c"ar"),
            ('\u{6f22}', &["fr-fr"], c"xx"),
            ('\u{6f22}', &["fr-fr", "ja"], c"ja"),
            ('\u{3042}', &["fr-fr", "ja"], c"ja"),
            ('\u{d55c}', &["ja"], c"ko"),
            // Korean writes Chinese characters (Hanja), which its
            // orthography leaves out: asked in Korean, for Korean forms.
            ('\u{6f22}', &["ko-kr"], c"ko-kr"),
            ('\u{6f22}', &["en-us", "ko-kr", "ja"], c"ko-kr"),
            ('\u{3105}', &["zh-tw"], c"zh-tw"),
            ('\u{6f22}', &["zh-tw"], c"zh-tw"),
            ('a', &[], c"en"),
            ('1', &[], c""),
        ] {
            assert_eq!(
                index.asked_in(character, &languages(tags)),
                asked,
                "{character} in {tags:?}"
            );
        }
    }

    /// Two indexes, as the window's text system and skwir's own fonts are,
    /// hold one configuration: fontconfig's of the process, loaded once.
    #[test]
    fn the_process_s_one_configuration_is_asked() {
        let (Some(first), Some(second)) = (Fontconfig::new(), Fontconfig::new()) else {
            eprintln!("skipped: no fontconfig, or no font it lists");
            return;
        };
        assert_eq!(first.config, second.config);
    }
}
