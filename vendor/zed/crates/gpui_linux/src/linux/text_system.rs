pub(crate) use gpui_wgpu::CosmicTextSystem;

use fontconfig_sys::{
    Fc, FcCharSet, FcConfig, FcFontSet, FcMatchPattern, FcPattern, FcResultMatch, FcSetSystem,
    constants::*, statics::LIB_RESULT,
};
use gpui_wgpu::FontIndex;
use parking_lot::Mutex;
use std::{
    ffi::{CStr, CString, OsStr, c_char},
    os::unix::ffi::OsStrExt as _,
    path::PathBuf,
    ptr,
    sync::Arc,
};

/// The text system, reading the system's fonts as fontconfig's index names
/// them, as they are needed. Without fontconfig, or where its index lists
/// no font, every font is read as it is made, as gpui did before.
pub(crate) fn text_system(system_font_fallback: &str) -> CosmicTextSystem {
    match Fontconfig::new() {
        Some(index) => CosmicTextSystem::with_index(system_font_fallback, Arc::new(index)),
        None => CosmicTextSystem::new(system_font_fallback),
    }
}

/// Fontconfig's index of the system's fonts, the one GTK's and Qt's
/// applications ask: a font found without opening its file, from the
/// caches fontconfig keeps for each folder of fonts. Its library is opened
/// as gpui starts (`dlopen`), so gpui runs where it is not installed.
pub(crate) struct Fontconfig {
    fc: &'static Fc,
    config: Mutex<Config>,
}

/// Fontconfig's configuration, the fonts it lists with it.
struct Config(*mut FcConfig);

// SAFETY: fontconfig's configuration is used under `Fontconfig::config`'s
// lock alone, and fontconfig keeps no state of a thread's.
unsafe impl Send for Config {}

impl Drop for Config {
    fn drop(&mut self) {
        if let Ok(fc) = LIB_RESULT.as_ref() {
            // SAFETY: made by fontconfig, destroyed once.
            unsafe { (fc.FcConfigDestroy)(self.0) };
        }
    }
}

/// The formats fontdb reads: TrueType and OpenType (CFF), collections
/// included. Type 1 and bitmap fonts are left out, as fontdb's own scan
/// leaves them.
const READ: [&CStr; 2] = [c"TrueType", c"CFF"];

impl Fontconfig {
    /// Fontconfig's index, where its library opens and its configuration
    /// lists a font.
    pub(crate) fn new() -> Option<Self> {
        let fc = LIB_RESULT.as_ref().ok()?;
        // SAFETY: fontconfig's own setup; a null configuration is checked.
        let config = unsafe { (fc.FcInitLoadConfigAndFonts)() };
        Self::listing(fc, config)
    }

    /// The index of `config`, where it lists a font.
    fn listing(fc: &'static Fc, config: *mut FcConfig) -> Option<Self> {
        if config.is_null() {
            return None;
        }
        let config = Config(config);
        // SAFETY: the configuration's own set, not to be freed, read while
        // the configuration lives.
        let fonts: *mut FcFontSet = unsafe { (fc.FcConfigGetFonts)(config.0, FcSetSystem) };
        if fonts.is_null() || unsafe { (*fonts).nfont } == 0 {
            return None;
        }
        Some(Self {
            fc,
            config: Mutex::new(config),
        })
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
        let config = self.config.lock();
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
                let fonts = (fc.FcFontList)(config.0, pattern, set);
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

    /// The fonts fontconfig ranks for `character` in `language`, as Pango
    /// asks: the user's preferred families first (`sans-serif`), those that
    /// add nothing to what the ones before draw left out. Null where none.
    ///
    /// # Safety
    /// `config` is this index's, held locked until the set is freed.
    unsafe fn sorted(
        &self,
        config: &Config,
        character: char,
        language: Option<&CStr>,
    ) -> *mut FcFontSet {
        let fc = self.fc;
        // SAFETY: the pattern and character set made here are freed here;
        // the pattern holds its own reference to the set.
        unsafe {
            let pattern = (fc.FcPatternCreate)();
            let characters = (fc.FcCharSetCreate)();
            let mut fonts = ptr::null_mut();
            if !pattern.is_null() && !characters.is_null() {
                (fc.FcCharSetAddChar)(characters, u32::from(character));
                (fc.FcPatternAddCharSet)(pattern, FC_CHARSET.as_ptr(), characters);
                if let Some(language) = language {
                    (fc.FcPatternAddString)(pattern, FC_LANG.as_ptr(), language.as_ptr().cast());
                }
                (fc.FcConfigSubstitute)(config.0, pattern, FcMatchPattern);
                (fc.FcDefaultSubstitute)(pattern);
                let mut result = FcResultMatch;
                fonts = (fc.FcFontSort)(config.0, pattern, 1, ptr::null_mut(), &mut result);
            }
            if !characters.is_null() {
                (fc.FcCharSetDestroy)(characters);
            }
            if !pattern.is_null() {
                (fc.FcPatternDestroy)(pattern);
            }
            fonts
        }
    }
}

impl FontIndex for Fontconfig {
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
        let language = CString::new(language)
            .ok()
            .filter(|language| !language.is_empty());
        let config = self.config.lock();
        // The sets sorted, kept until every character is answered: a font
        // found for one is tried first for the next.
        let mut sets = Vec::new();
        let mut found: Vec<*mut FcPattern> = Vec::new();
        let mut files = Vec::new();
        for &character in characters {
            // SAFETY: the patterns found belong to sets freed below.
            if found
                .iter()
                .any(|&font| unsafe { draws(fc, font, character) })
            {
                continue;
            }
            // SAFETY: under the configuration's lock, held to the end.
            let fonts = unsafe { self.sorted(&config, character, language.as_deref()) };
            if fonts.is_null() {
                continue;
            }
            sets.push(fonts);
            // SAFETY: the patterns of a set kept until the end.
            let drawing = unsafe { patterns(fonts) }
                .find(|&font| unsafe { readable(fc, font) && draws(fc, font, character) });
            if let Some(font) = drawing
                // SAFETY: as above.
                && let Some(path) = unsafe { file(fc, font) }
            {
                found.push(font);
                files.push(path);
            }
        }
        for fonts in sets {
            // SAFETY: each set sorted above, freed once, nothing read of it
            // after.
            unsafe { (fc.FcFontSetDestroy)(fonts) };
        }
        files
    }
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

/// Whether `font`'s characters include `character`.
///
/// # Safety
/// `font` is a pattern of a set that lives through the call.
unsafe fn draws(fc: &Fc, font: *mut FcPattern, character: char) -> bool {
    let mut characters: *mut FcCharSet = ptr::null_mut();
    // SAFETY: as the caller says; the set read is the pattern's own.
    unsafe {
        (fc.FcPatternGetCharSet)(font, FC_CHARSET.as_ptr(), 0, &mut characters) == FcResultMatch
            && !characters.is_null()
            && (fc.FcCharSetHasChar)(characters, u32::from(character)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fontconfig's index of a folder of two families, as it indexes the
    /// system's: every family listed, a family's files, the font drawing a
    /// character the other lacks, nothing for one none draws.
    #[test]
    fn fontconfig_lists_families_and_files_and_a_character_s_font() {
        let Ok(fc) = LIB_RESULT.as_ref() else {
            eprintln!("no fontconfig to open: nothing to check");
            return;
        };
        let fonts = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/fonts")
            .canonicalize()
            .unwrap();
        let cache = std::env::temp_dir().join(format!("gpui-fontconfig-{}", std::process::id()));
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
}
