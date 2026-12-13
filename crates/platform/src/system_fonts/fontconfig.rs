//! Fontconfig's index of the system's fonts, asked through its library:
//! the files of a family, the family an alias stands for, the file
//! drawing a character, every file, each answered from the caches
//! fontconfig keeps for its folders of fonts, no font file opened. Its
//! library is opened as it is first asked (`dlopen`, the binding gpui
//! links), so skwir runs where it is not installed. `fonts` asks
//! fontconfig's programs instead: once a run, where this asks a page's
//! characters one by one.

use std::ffi::{CStr, CString, OsStr, c_char};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::ptr;

use fontconfig_sys::constants::{FC_CHARSET, FC_FAMILY, FC_FILE, FC_FONTFORMAT, FC_LANG};
use fontconfig_sys::statics::LIB_RESULT;
use fontconfig_sys::{
    Fc, FcCharSet, FcConfig, FcFontSet, FcMatchPattern, FcPattern, FcResultMatch, FcSetSystem,
};

/// The formats fontdb reads: TrueType and OpenType (CFF), collections
/// included. Type 1 and bitmap fonts are left out, as fontdb's own scan
/// leaves them.
const READ: [&CStr; 2] = [c"TrueType", c"CFF"];

/// Fontconfig's index, over a configuration of its own.
pub(super) struct Fontconfig {
    fc: &'static Fc,
    config: *mut FcConfig,
}

// SAFETY: the configuration is used by one thread at a time (the index
// is asked under `SystemFonts`' lock), and fontconfig keeps no state of a
// thread's.
unsafe impl Send for Fontconfig {}

impl Drop for Fontconfig {
    fn drop(&mut self) {
        // SAFETY: made by fontconfig for this index alone, destroyed once.
        unsafe { (self.fc.FcConfigDestroy)(self.config) };
    }
}

impl Fontconfig {
    /// The system's index, where fontconfig's library opens and its
    /// configuration lists a font.
    pub(super) fn new() -> Option<Self> {
        let fc = LIB_RESULT.as_ref().ok()?;
        // SAFETY: fontconfig's own setup; a null configuration is checked.
        let config = unsafe { (fc.FcInitLoadConfigAndFonts)() };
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

    /// The index of `config`, where it lists a font; `config` freed where
    /// it lists none.
    fn listing(fc: &'static Fc, config: *mut FcConfig) -> Option<Self> {
        if config.is_null() {
            return None;
        }
        let index = Self { fc, config };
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

    /// The fonts fontconfig ranks for `pattern`, completed as Pango
    /// completes what it asks (the configuration's substitutions, the
    /// user's preferred families, the defaults): those that add nothing
    /// to what the ones before draw left out. Null where none; `pattern`
    /// freed.
    ///
    /// # Safety
    /// `pattern` is a pattern made for this call alone.
    unsafe fn sorted(&self, pattern: *mut FcPattern) -> *mut FcFontSet {
        let fc = self.fc;
        // SAFETY: as the caller says; the set is the caller's to free.
        unsafe {
            (fc.FcConfigSubstitute)(self.config, pattern, FcMatchPattern);
            (fc.FcDefaultSubstitute)(pattern);
            let mut result = FcResultMatch;
            let fonts = (fc.FcFontSort)(self.config, pattern, 1, ptr::null_mut(), &raw mut result);
            (fc.FcPatternDestroy)(pattern);
            fonts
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
    /// that of the first font it ranks for it in a format fontdb reads.
    pub(super) fn matched(&self, alias: &str) -> Option<String> {
        let alias = CString::new(alias).ok()?;
        let fc = self.fc;
        // SAFETY: the pattern is handed to `sorted`, which frees it; the
        // set is freed here, after the family read of it is copied.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            if pattern.is_null() {
                return None;
            }
            (fc.FcPatternAddString)(pattern, FC_FAMILY.as_ptr(), alias.as_ptr().cast());
            let fonts = self.sorted(pattern);
            let family = patterns(fonts)
                .find(|&font| readable(fc, font))
                .and_then(|font| string(fc, font, FC_FAMILY))
                .map(|family| family.to_string_lossy().into_owned());
            if !fonts.is_null() {
                (fc.FcFontSetDestroy)(fonts);
            }
            family
        }
    }

    /// For each of `characters`, the file of the font fontconfig ranks
    /// first for it in `language` among those in a format fontdb reads
    /// that draw it; a font found for one is taken for the next it draws.
    pub(super) fn covering(&self, characters: &[char], language: &str) -> Vec<Option<PathBuf>> {
        let fc = self.fc;
        let language = CString::new(language)
            .ok()
            .filter(|language| !language.is_empty());
        // The sets sorted, kept until every character is answered: the
        // fonts found are patterns of theirs.
        let mut sets = Vec::new();
        let mut found: Vec<(*mut FcPattern, PathBuf)> = Vec::new();
        let mut files = Vec::with_capacity(characters.len());
        for &character in characters {
            // SAFETY: the patterns found belong to sets freed below.
            if let Some((_, path)) = found
                .iter()
                .find(|(font, _)| unsafe { draws(fc, *font, character) })
            {
                files.push(Some(path.clone()));
                continue;
            }
            // SAFETY: the pattern and character set made here are handed
            // on (the pattern to `sorted`, which frees it) or freed here;
            // the pattern holds its own reference to the set.
            let fonts = unsafe {
                let pattern = (fc.FcPatternCreate)();
                let wanted = (fc.FcCharSetCreate)();
                if pattern.is_null() || wanted.is_null() {
                    if !wanted.is_null() {
                        (fc.FcCharSetDestroy)(wanted);
                    }
                    if !pattern.is_null() {
                        (fc.FcPatternDestroy)(pattern);
                    }
                    files.push(None);
                    continue;
                }
                (fc.FcCharSetAddChar)(wanted, u32::from(character));
                (fc.FcPatternAddCharSet)(pattern, FC_CHARSET.as_ptr(), wanted);
                (fc.FcCharSetDestroy)(wanted);
                if let Some(language) = &language {
                    (fc.FcPatternAddString)(pattern, FC_LANG.as_ptr(), language.as_ptr().cast());
                }
                self.sorted(pattern)
            };
            if fonts.is_null() {
                files.push(None);
                continue;
            }
            sets.push(fonts);
            // SAFETY: the patterns of a set kept until the end.
            let drawing = unsafe { patterns(fonts) }.find_map(|font| unsafe {
                if readable(fc, font) && draws(fc, font, character) {
                    file(fc, font).map(|path| (font, path))
                } else {
                    None
                }
            });
            files.push(drawing.as_ref().map(|(_, path)| path.clone()));
            found.extend(drawing);
        }
        for fonts in sets {
            // SAFETY: each set sorted above, freed once, nothing read of it
            // after.
            unsafe { (fc.FcFontSetDestroy)(fonts) };
        }
        files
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

/// `language` as fontconfig names a language: `fr_FR.UTF-8@euro` is
/// `fr-fr`.
pub(super) fn language_tag(language: &str) -> String {
    language
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('_', "-")
        .to_ascii_lowercase()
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

/// Whether `font`'s characters include `character`.
///
/// # Safety
/// `font` is a pattern of a set that lives through the call.
unsafe fn draws(fc: &Fc, font: *mut FcPattern, character: char) -> bool {
    let mut characters: *mut FcCharSet = ptr::null_mut();
    // SAFETY: as the caller says; the set read is the pattern's own.
    unsafe {
        (fc.FcPatternGetCharSet)(font, FC_CHARSET.as_ptr(), 0, &raw mut characters) == FcResultMatch
            && !characters.is_null()
            && (fc.FcCharSetHasChar)(characters, u32::from(character)) != 0
    }
}
