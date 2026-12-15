use anyhow::{Context as _, Ok, Result};
use collections::{HashMap, HashSet};
use cosmic_text::{
    Attrs, AttrsList, Ellipsize, Family, Font as CosmicTextFont,
    FontFeatures as CosmicFontFeatures, FontSystem, ShapeBuffer, ShapeLine, Stretch, Style, Weight,
};
use gpui::{
    Bounds, DevicePixels, FallbackFontClass, Font, FontFallbacks, FontFeatures, FontId,
    FontMetrics, FontRun, GlyphId, IsZero as _, LineLayout, MissingGlyph, MissingGlyphSink, Pixels,
    PlatformTextSystem, RenderGlyphParams, SUBPIXEL_VARIANTS_X, SUBPIXEL_VARIANTS_Y, ShapedGlyph,
    ShapedRun, SharedString, Size, TextRenderingMode, point, size,
};

use itertools::Itertools;
use parking_lot::RwLock;
use smallvec::SmallVec;
use std::{borrow::Cow, ops::Range, path::PathBuf, sync::Arc};
use swash::{
    scale::{Render, ScaleContext, Source, StrikeWith},
    zeno::{Format, Vector},
};
use unicode_segmentation::UnicodeSegmentation;

pub struct CosmicTextSystem(RwLock<CosmicTextSystemState>);

/// The system's fonts as an index of them lists them (fontconfig's, on
/// Linux), answered without opening a font file. A text system given one
/// reads a family's files once the family is asked for, and a file holding
/// a character once no font it read has that character, rather than every
/// font of the system as it starts (`CosmicTextSystem::with_index`).
pub trait FontIndex: Send + Sync {
    /// Every family the index lists, each by its first name.
    fn families(&self) -> Vec<String>;
    /// The files holding the faces of `family`.
    fn files_of(&self, family: &str) -> Vec<PathBuf>;
    /// Files whose fonts draw `characters`, for each the one fittest for
    /// `language`, or for its script's own where `language` is not written
    /// in it; each file named once. None for a character no font draws.
    fn covering(&self, characters: &[char], language: &str) -> Vec<PathBuf>;
    /// Whether the index lists the system's fonts. Where it does not (its
    /// configuration did not load, or lists no font), the text system reads
    /// every font, as `CosmicTextSystem::new` reads them, the first time it
    /// needs one. An index made on a thread of its own answers once made.
    fn lists(&self) -> bool {
        true
    }
    /// The language the text system asks characters in from now on
    /// (`set_language`): an index may rank its fonts for it ahead, off the
    /// window's thread.
    fn will_ask_in(&self, _language: &str) {}
    /// Makes the files drawing the first of `characters` ready to be found
    /// in `language` as `covering` finds them, on the calling thread, and
    /// says how many: what they are ranked by is worked out now where it
    /// was not, several languages at once where the index can (a round),
    /// so that `covering` sorts nothing for them. The rest are asked again
    /// once the files drawing those are read, which often draw some of
    /// them. All of them where nothing needs working out.
    fn prepare(&self, characters: &[char], _language: &str) -> usize {
        characters.len()
    }
}

/// A text system's `FontIndex`, what it was asked and the files it named
/// that are read: each is asked or read once.
struct Indexed {
    index: Arc<dyn FontIndex>,
    /// Whether the index said it lists the system's fonts, asked the first
    /// time a font is needed.
    lists: bool,
    families: HashSet<String>,
    characters: HashSet<char>,
    /// Characters prepared (`prepare_characters`) that a face read draws:
    /// not looked for again.
    drawn: HashSet<char>,
    files: HashSet<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FontKey {
    family: SharedString,
    features: FontFeatures,
    fallbacks: Option<FontFallbacks>,
}

impl FontKey {
    fn new(family: SharedString, features: FontFeatures, fallbacks: Option<FontFallbacks>) -> Self {
        Self {
            family,
            features,
            fallbacks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LoadedFontKey {
    database_id: cosmic_text::fontdb::ID,
    font: FontKey,
    /// The weight the face is drawn at: a variable face has one font per
    /// weight it is asked at (`LoadedFont::instance`).
    weight: Weight,
}

struct CosmicTextSystemState {
    font_system: FontSystem,
    scratch: ShapeBuffer,
    swash_scale_context: ScaleContext,
    pending_glyph_images: HashMap<RenderGlyphParams, swash::scale::image::Image>,
    /// Contains all already loaded fonts, including all faces. Indexed by `FontId`.
    loaded_fonts: Vec<LoadedFont>,
    loaded_font_ids_by_key: HashMap<LoadedFontKey, FontId>,
    /// Caches the `FontId`s associated with a specific family to avoid iterating the font database
    /// for every font face in a family.
    font_ids_by_family_cache: HashMap<FontKey, SmallVec<[FontId; 4]>>,
    system_font_fallback: String,
    missing_glyph_sink: Option<Arc<dyn MissingGlyphSink>>,
    /// The system's fonts, read as they are needed; `None` where they were
    /// all read as the text system was made, or none is.
    indexed: Option<Indexed>,
}

struct LoadedFont {
    font: Arc<CosmicTextFont>,
    features: CosmicFontFeatures,
    is_known_emoji_font: bool,
    /// resolved at load time so `layout_line` shares one chain across faces.
    /// `Arc` keeps clone cheap on the per-run hot path.
    user_fallback_chain: Arc<[(FontId, SharedString)]>,
    /// The weight it is shaped and drawn at: a face's own, or for a variable
    /// face, the one it was asked at within its weight axis.
    weight: Weight,
    /// A variable face's weight axis, its least and greatest weights; `None`
    /// for a face of one weight.
    weight_axis: Option<(f32, f32)>,
    /// The variation coordinates it is measured and drawn with: a variable
    /// face's at `weight`, none for a face of one weight.
    coords: SmallVec<[swash::NormalizedCoord; 4]>,
}

const WEIGHT_AXIS: swash::Tag = swash::Tag::from_be_bytes(*b"wght");

impl LoadedFont {
    fn new(
        font: Arc<CosmicTextFont>,
        weight: Weight,
        features: CosmicFontFeatures,
        is_known_emoji_font: bool,
        user_fallback_chain: Arc<[(FontId, SharedString)]>,
    ) -> Self {
        let weight_axis = weight_axis(&font);
        let coords = match weight_axis {
            Some(_) => font
                .as_swash()
                .variations()
                .normalized_coords([(WEIGHT_AXIS, f32::from(weight.0))])
                .collect(),
            None => SmallVec::new(),
        };
        Self {
            font,
            features,
            is_known_emoji_font,
            user_fallback_chain,
            weight,
            weight_axis,
            coords,
        }
    }

    /// The weight its face is drawn at when `weight` is asked: a variable
    /// face's within its weight axis, any other face's own.
    fn instance(&self, weight: Weight) -> Weight {
        instance_weight(self.weight_axis, self.weight, weight)
    }
}

/// A variable face's weight axis: its least and greatest weights. `None` for
/// a face of one weight.
fn weight_axis(font: &CosmicTextFont) -> Option<(f32, f32)> {
    let axis = font.as_swash().variations().find_by_tag(WEIGHT_AXIS)?;
    Some((axis.min_value(), axis.max_value()))
}

/// The weight a face is drawn at when `asked` is: within a variable face's
/// weight axis (`axis`), else the face's own (`own`). An axis whose least
/// is past its greatest (a font's mistake, which swash reads as it is)
/// spans the weights between them.
fn instance_weight(axis: Option<(f32, f32)>, own: Weight, asked: Weight) -> Weight {
    match axis {
        Some((one, other)) => Weight(
            f32::from(asked.0)
                .clamp(one.min(other), one.max(other))
                .round() as u16,
        ),
        None => own,
    }
}

struct FontMatchProperties {
    primary_family_name: SharedString,
    stretch: Stretch,
    style: Style,
    weight: Weight,
    features: CosmicFontFeatures,
    fallback_chain: Arc<[(FontId, SharedString)]>,
}

impl FontMatchProperties {
    fn attributes<'a>(&'a self, font_id: FontId, family_name: &'a str) -> Attrs<'a> {
        Attrs::new()
            .metadata(font_id.0)
            .family(Family::Name(family_name))
            .stretch(self.stretch)
            .style(self.style)
            .weight(self.weight)
            .font_features(self.features.clone())
    }
}

impl CosmicTextSystem {
    /// Returns the selected face's weight (a variable face's, the one it is
    /// drawn at) and style, which may differ from the request.
    pub fn font_weight_and_style(
        &self,
        font_id: FontId,
    ) -> Result<(gpui::FontWeight, gpui::FontStyle)> {
        let state = self.0.read();
        let font = state
            .loaded_fonts
            .get(font_id.0)
            .context("invalid font ID")?;
        let face = state
            .font_system
            .db()
            .face(font.font.id())
            .context("font face not found")?;
        let style = match face.style {
            cosmic_text::Style::Normal => gpui::FontStyle::Normal,
            cosmic_text::Style::Italic => gpui::FontStyle::Italic,
            cosmic_text::Style::Oblique => gpui::FontStyle::Oblique,
        };
        Ok((gpui::FontWeight(font.weight.0 as f32), style))
    }

    /// Builds reports for unresolved source indices after an outer text system
    /// has applied its own fallback.
    pub fn missing_glyphs(
        &self,
        text: &str,
        font_runs: &[FontRun],
        missing_text_indices: impl IntoIterator<Item = usize>,
    ) -> Vec<MissingGlyph> {
        self.0
            .read()
            .missing_glyphs(text, font_runs, missing_text_indices)
    }

    /// Every font of the system read as it is made: each file opened and
    /// parsed, on the thread that makes it. Where an index of the system's
    /// fonts can be asked, `with_index` reads only those it needs.
    pub fn new(system_font_fallback: &str) -> Self {
        // The system's fonts, its fallbacks picked by the locale's language
        // as cosmic-text names it for Chinese characters (`han_key`).
        let (locale, db) = FontSystem::new().into_locale_and_db();
        let font_system = FontSystem::new_with_locale_and_db(han_key(&locale), db);
        Self::with_font_system(font_system, system_font_fallback, None)
    }

    /// The system's fonts read as `index` names them, as they are needed: a
    /// family's files once it is asked for, a font for a character none
    /// read has once a line holds it. None is read as it is made.
    pub fn with_index(system_font_fallback: &str, index: Arc<dyn FontIndex>) -> Self {
        let mut db = cosmic_text::fontdb::Database::new();
        // The generic families `FontSystem::new` names.
        db.set_monospace_family("Noto Sans Mono");
        db.set_sans_serif_family("Open Sans");
        db.set_serif_family("DejaVu Serif");
        let font_system = FontSystem::new_with_locale_and_db(Self::language(), db);
        let indexed = Indexed {
            index,
            lists: false,
            families: HashSet::default(),
            characters: HashSet::default(),
            drawn: HashSet::default(),
            files: HashSet::default(),
        };
        Self::with_font_system(font_system, system_font_fallback, Some(indexed))
    }

    /// The language a text system made with an index asks characters'
    /// fonts in until another is set (`set_language`): the locale's, as
    /// cosmic-text names it for Chinese characters (`han_key`). An index
    /// may rank its fonts for it ahead, off the window's thread.
    pub fn language() -> String {
        han_key(&sys_locale::get_locale().unwrap_or_else(|| "en-US".to_string()))
    }

    pub fn new_without_system_fonts(system_font_fallback: &str) -> Self {
        let font_system = FontSystem::new_with_locale_and_db(
            "en-US".to_string(),
            cosmic_text::fontdb::Database::new(),
        );
        Self::with_font_system(font_system, system_font_fallback, None)
    }

    fn with_font_system(
        font_system: FontSystem,
        system_font_fallback: &str,
        indexed: Option<Indexed>,
    ) -> Self {
        Self(RwLock::new(CosmicTextSystemState {
            font_system,
            scratch: ShapeBuffer::default(),
            swash_scale_context: ScaleContext::new(),
            pending_glyph_images: HashMap::default(),
            loaded_fonts: Vec::new(),
            loaded_font_ids_by_key: HashMap::default(),
            font_ids_by_family_cache: HashMap::default(),
            system_font_fallback: system_font_fallback.to_string(),
            missing_glyph_sink: None,
            indexed,
        }))
    }
}

impl CosmicTextSystem {
    /// Whether the system's fonts are read as an index names them, found
    /// with the text system let go of, before a way in that reads them
    /// takes its lock: the first time, the index is asked whether it lists
    /// them (one made on a thread of its own answers once made). Where it
    /// does not, every font of the system is read into a database of its
    /// own, outside the lock too, and its faces added to the text system's,
    /// the index let go of: a window waits for the faces added, not for the
    /// files read.
    fn indexing(&self) -> bool {
        let index = match &self.0.read().indexed {
            None => return false,
            Some(indexed) if indexed.lists => return true,
            Some(indexed) => indexed.index.clone(),
        };
        if index.lists() {
            if let Some(indexed) = &mut self.0.write().indexed {
                indexed.lists = true;
            }
            return true;
        }
        let every = every_font();
        self.0.write().read_every_font(&every);
        false
    }
}

/// Every font of the system, read as `CosmicTextSystem::new` reads them.
fn every_font() -> cosmic_text::fontdb::Database {
    let mut every = cosmic_text::fontdb::Database::new();
    every.load_system_fonts();
    every
}

/// Those of `characters` no face of `db` has a glyph for: what a line
/// holding them would miss, as its fallbacks end with every face read.
fn undrawn_by(db: &cosmic_text::fontdb::Database, characters: &[char]) -> Vec<char> {
    let mut undrawn = characters.to_vec();
    for face in db.faces() {
        if undrawn.is_empty() {
            break;
        }
        db.with_face_data(face.id, |data, index| {
            let Some(font) = swash::FontRef::from_index(data, index as usize) else {
                return;
            };
            let charmap = font.charmap();
            undrawn.retain(|&character| charmap.map(character) == 0);
        });
    }
    undrawn
}

impl PlatformTextSystem for CosmicTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.write().add_fonts(fonts)
    }

    fn set_language(&self, language: &str) -> bool {
        let key = han_key(language);
        let mut state = self.0.write();
        if state.font_system.locale() == key {
            return false;
        }
        // A font system's fallbacks are chosen by its locale when it is made:
        // made again from its own database, which moves whole, so the faces
        // loaded from it keep their ids.
        let empty =
            FontSystem::new_with_locale_and_db(String::new(), cosmic_text::fontdb::Database::new());
        let (_, db) = std::mem::replace(&mut state.font_system, empty).into_locale_and_db();
        state.font_system = FontSystem::new_with_locale_and_db(key.clone(), db);
        state.font_ids_by_family_cache.clear();
        let index = state.indexed.as_ref().map(|indexed| indexed.index.clone());
        drop(state);
        if let Some(index) = index {
            index.will_ask_in(&key);
        }
        true
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.0.write().missing_glyph_sink = sink;
    }

    fn prepare_characters(&self, characters: &[char]) {
        if characters.is_empty() || !self.indexing() {
            return;
        }
        // What the window's lines holding them would do on its thread
        // (`read_covering`), done here, and no more: the characters no face
        // read draws, not asked before, have the fonts of their languages
        // ranked and the files drawing them read. Each character is looked
        // at once; the text system is held only to take what to look at and
        // the faces read (a face's id stays its own, and faces are only
        // added), and to add: the faces' files are opened and their
        // characters looked up with it let go of (`undrawn_by`), as a
        // character no face draws is looked for in each of them.
        let started = std::time::Instant::now();
        let (index, language, looked, faces, known) = {
            let state = self.0.read();
            let Some(indexed) = &state.indexed else {
                return;
            };
            let looked = characters
                .iter()
                .copied()
                .filter(|character| {
                    !indexed.characters.contains(character) && !indexed.drawn.contains(character)
                })
                .unique()
                .collect_vec();
            if looked.is_empty() {
                return;
            }
            (
                indexed.index.clone(),
                state.font_system.locale().to_owned(),
                looked,
                state.font_system.db().clone(),
                indexed.files.clone(),
            )
        };
        let mut undrawn = undrawn_by(&faces, &looked);
        drop(faces);
        // In rounds, with no lock of the text system held: the languages of
        // the first characters ranked at once, as many as the index ranks
        // together (`FontIndex::prepare`: Linux's, the cores but one; a
        // window asking in one being ranked waits for its sort); then the
        // files drawing those characters read one character after another,
        // as lines are laid out one after another: the file read for one
        // often draws others (a Japanese font, Korean and Chinese
        // characters), which then ask for nothing, in this round or the
        // next, whose languages are then not ranked. A round of one
        // language is what a character at a time would do.
        let mut asked = HashSet::default();
        let mut unread = HashSet::default();
        let mut read = cosmic_text::fontdb::Database::new();
        while !undrawn.is_empty() {
            let ready = index.prepare(&undrawn, &language).clamp(1, undrawn.len());
            let mut round = std::collections::VecDeque::from(undrawn.drain(..ready).collect_vec());
            while let Some(character) = round.pop_front() {
                asked.insert(character);
                let mut more = false;
                for file in index.covering(&[character], &language) {
                    if known.contains(&file) || !unread.insert(file.clone()) {
                        continue;
                    }
                    if let Err(error) = read.load_font_file(&file) {
                        log::warn!("failed to read the font {}: {error}", file.display());
                    }
                    more = true;
                }
                if more {
                    round = undrawn_by(&read, round.make_contiguous()).into();
                    undrawn = undrawn_by(&read, &undrawn);
                }
            }
        }
        let mut state = self.0.write();
        let state = &mut *state;
        let Some(indexed) = &mut state.indexed else {
            return;
        };
        let count = looked.len();
        indexed.drawn.extend(
            looked
                .into_iter()
                .filter(|character| !asked.contains(character)),
        );
        let asked_count = asked.len();
        indexed.characters.extend(asked);
        let fresh: HashSet<PathBuf> = unread
            .into_iter()
            .filter(|file| indexed.files.insert(file.clone()))
            .collect();
        log::debug!(
            "fonts prepared for {count} characters in {:?}: {asked_count} asked, {} files read",
            started.elapsed(),
            fresh.len()
        );
        if fresh.is_empty() {
            return;
        }
        // `db_mut` forgets the faces matched for each set of attributes.
        let db = state.font_system.db_mut();
        for face in read.faces() {
            let cosmic_text::fontdb::Source::File(path) = &face.source else {
                continue;
            };
            if fresh.contains(path) {
                db.push_face_info(face.clone());
            }
        }
    }

    fn all_font_names(&self) -> Vec<String> {
        // The families of the system's not read yet, listed with the text
        // system let go of: the index lists every font (and one made on a
        // thread of its own answers once made), while a window laying out a
        // line waits for the text system.
        let listed = self
            .indexing()
            .then(|| {
                self.0
                    .read()
                    .indexed
                    .as_ref()
                    .map(|indexed| indexed.index.clone())
            })
            .flatten()
            .map(|index| index.families());
        let mut result = self
            .0
            .read()
            .font_system
            .db()
            .faces()
            .filter_map(|face| face.families.first().map(|family| family.0.clone()))
            .collect_vec();
        result.extend(listed.into_iter().flatten());
        result.sort_unstable();
        result.dedup();
        result
    }

    fn font_id(&self, font: &Font) -> Result<FontId> {
        self.indexing();
        let mut state = self.0.write();
        let key = FontKey::new(
            font.family.clone(),
            font.features.clone(),
            font.fallbacks.clone(),
        );
        let candidates = if let Some(font_ids) = state.font_ids_by_family_cache.get(&key) {
            font_ids.as_slice()
        } else {
            let font_ids =
                state.load_family(&font.family, &font.features, font.fallbacks.as_ref())?;
            state.font_ids_by_family_cache.insert(key.clone(), font_ids);
            state.font_ids_by_family_cache[&key].as_ref()
        };

        let ix = find_best_match(font, candidates, &state)?;
        let chosen = candidates[ix];

        // A variable face is a candidate once, at its own weight: drawn at the
        // weight asked within its axis.
        Ok(state.at_weight(chosen, &key, font.weight))
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.0.write().prewarm_fonts(font_ids);
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        let lock = self.0.read();
        let loaded_font = lock.loaded_font(font_id);
        let metrics = loaded_font.font.as_swash().metrics(&loaded_font.coords);

        FontMetrics {
            units_per_em: metrics.units_per_em as u32,
            ascent: metrics.ascent,
            descent: -metrics.descent,
            line_gap: metrics.leading,
            underline_position: metrics.underline_offset,
            underline_thickness: metrics.stroke_size,
            cap_height: metrics.cap_height,
            x_height: metrics.x_height,
            bounding_box: Bounds {
                origin: point(0.0, 0.0),
                size: size(metrics.max_width, metrics.ascent + metrics.descent),
            },
        }
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        let lock = self.0.read();
        let loaded_font = lock.loaded_font(font_id);
        let glyph_metrics = loaded_font
            .font
            .as_swash()
            .glyph_metrics(&loaded_font.coords);
        let glyph_id = glyph_id.0 as u16;
        Ok(Bounds {
            origin: point(0.0, 0.0),
            size: size(
                glyph_metrics.advance_width(glyph_id),
                glyph_metrics.advance_height(glyph_id),
            ),
        })
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.0.read().advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.read().glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.0.write().raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.write().rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.indexing();
        self.0.write().layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(
        &self,
        _font_id: FontId,
        _font_size: Pixels,
    ) -> TextRenderingMode {
        TextRenderingMode::Subpixel
    }
}

impl CosmicTextSystemState {
    fn loaded_font(&self, font_id: FontId) -> &LoadedFont {
        &self.loaded_fonts[font_id.0]
    }

    fn font_match_properties(&self, font_id: FontId) -> Option<FontMatchProperties> {
        let loaded_font = self.loaded_font(font_id);
        let Some(face) = self.font_system.db().face(loaded_font.font.id()) else {
            log::warn!("font face not found in database for font_id {:?}", font_id);
            return None;
        };
        let Some(first_family) = face.families.first() else {
            log::warn!("font face has no family names for font_id {:?}", font_id);
            return None;
        };

        Some(FontMatchProperties {
            primary_family_name: first_family.0.clone().into(),
            stretch: face.stretch,
            style: face.style,
            weight: loaded_font.weight,
            features: loaded_font.features.clone(),
            fallback_chain: Arc::clone(&loaded_font.user_fallback_chain),
        })
    }

    fn prewarm_fonts(&mut self, font_ids: &[FontId]) {
        for &font_id in font_ids {
            let Some(properties) = self.font_match_properties(font_id) else {
                continue;
            };
            let primary_attributes =
                properties.attributes(font_id, &properties.primary_family_name);
            self.font_system.get_font_matches(&primary_attributes);

            for (fallback_id, fallback_name) in &*properties.fallback_chain {
                let fallback_attributes = properties.attributes(*fallback_id, fallback_name);
                self.font_system.get_font_matches(&fallback_attributes);
            }
        }
    }

    #[profiling::function]
    fn add_fonts(&mut self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.font_ids_by_family_cache.clear();
        let db = self.font_system.db_mut();
        for bytes in fonts {
            db.load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(bytes)));
        }
        Ok(())
    }

    /// Reads the files the index lists for `family`, the first time it is
    /// asked for.
    fn read_family(&mut self, family: &str) {
        if !self.indexing() {
            return;
        }
        let Some(indexed) = &mut self.indexed else {
            return;
        };
        if !indexed.families.insert(family.to_owned()) {
            return;
        }
        let files = indexed.index.files_of(family);
        self.read_files(files);
    }

    /// For each character of `text` no glyph was found for in `lines`, and
    /// not asked of the index before, reads the file the index names for
    /// it. Whether a file was read: the line is to be shaped again.
    fn read_covering(&mut self, text: &str, lines: &[cosmic_text::LayoutLine]) -> bool {
        if !self.indexing() {
            return false;
        }
        let Some(indexed) = &mut self.indexed else {
            return false;
        };
        let missing = lines
            .iter()
            .flat_map(|line| &line.glyphs)
            .filter(|glyph| glyph.glyph_id == 0)
            .flat_map(|glyph| text.get(glyph.start..glyph.end).unwrap_or("").chars())
            .filter(|&character| indexed.characters.insert(character))
            .collect_vec();
        if missing.is_empty() {
            return false;
        }
        let files = indexed.index.covering(&missing, self.font_system.locale());
        log::debug!(
            "fonts asked on the laying out thread for {} characters: {} files",
            missing.len(),
            files.len()
        );
        self.read_files(files)
    }

    /// Whether the system's fonts are read as an index names them, as the
    /// way in found before taking the lock (`CosmicTextSystem::indexing`);
    /// found here, under the lock, by one that did not.
    fn indexing(&mut self) -> bool {
        let Some(indexed) = &mut self.indexed else {
            return false;
        };
        if indexed.lists {
            return true;
        }
        if indexed.index.lists() {
            indexed.lists = true;
            return true;
        }
        self.read_every_font(&every_font());
        false
    }

    /// The faces of `every` font of the system added to the text system's,
    /// the index let go of; nothing where another thread did so first.
    fn read_every_font(&mut self, every: &cosmic_text::fontdb::Database) {
        if self.indexed.take().is_none() {
            return;
        }
        log::info!("no index of the system's fonts: every font read");
        let db = self.font_system.db_mut();
        for face in every.faces() {
            db.push_face_info(face.clone());
        }
    }

    /// Reads into the font database each of `files` not read before: their
    /// faces become what a family is chosen among and a missing glyph is
    /// looked for in. Whether one was.
    fn read_files(&mut self, files: Vec<PathBuf>) -> bool {
        let Some(indexed) = &mut self.indexed else {
            return false;
        };
        let new = files
            .into_iter()
            .filter(|file| indexed.files.insert(file.clone()))
            .collect_vec();
        if new.is_empty() {
            return false;
        }
        // `db_mut` forgets the faces matched for each set of attributes.
        let db = self.font_system.db_mut();
        for file in &new {
            if let Err(error) = db.load_font_file(file) {
                log::warn!("failed to read the font {}: {error}", file.display());
            }
        }
        true
    }

    #[profiling::function]
    fn load_family(
        &mut self,
        name: &str,
        features: &FontFeatures,
        fallbacks: Option<&FontFallbacks>,
    ) -> Result<SmallVec<[FontId; 4]>> {
        let loaded_font_key = FontKey::new(
            SharedString::from(name.to_owned()),
            features.clone(),
            fallbacks.cloned(),
        );

        // recurse with `fallbacks = None` so a fallback family cannot pull in
        // another chain. missing fallback families are dropped so a typo in
        // settings still lets the primary family load.
        let user_fallback_chain: Arc<[(FontId, SharedString)]> = match fallbacks {
            Some(fallbacks) if !fallbacks.fallback_list().is_empty() => {
                let mut chain: Vec<(FontId, SharedString)> = Vec::new();
                for fallback_name in fallbacks.fallback_list() {
                    let fb_key = FontKey::new(
                        SharedString::from(fallback_name.clone()),
                        features.clone(),
                        None,
                    );
                    let fb_ids = if let Some(cached) = self.font_ids_by_family_cache.get(&fb_key) {
                        cached.clone()
                    } else {
                        let loaded = self.load_family(fallback_name, features, None)?;
                        self.font_ids_by_family_cache
                            .insert(fb_key.clone(), loaded.clone());
                        loaded
                    };
                    let Some(&fb_id) = fb_ids.first() else {
                        continue;
                    };
                    let db_id = self.loaded_fonts[fb_id.0].font.id();
                    if let Some(face) = self.font_system.db().face(db_id)
                        && let Some(family) = face.families.first()
                    {
                        chain.push((fb_id, SharedString::from(family.0.clone())));
                    }
                }
                Arc::from(chain)
            }
            _ => Arc::from(Vec::new()),
        };

        let name = gpui::font_name_with_fallbacks(name, &self.system_font_fallback).to_owned();
        self.read_family(&name);

        let families = self
            .font_system
            .db()
            .faces()
            .filter(|face| face.families.iter().any(|family| *name == family.0))
            .map(|face| (face.id, face.post_script_name.clone(), face.weight))
            .collect::<SmallVec<[_; 4]>>();

        let cosmic_features = cosmic_font_features(features)?;

        let mut loaded_font_ids = SmallVec::new();
        for (database_id, postscript_name, weight) in families {
            let key = LoadedFontKey {
                database_id,
                font: loaded_font_key.clone(),
                weight,
            };
            if let Some(&font_id) = self.loaded_font_ids_by_key.get(&key) {
                self.loaded_fonts[font_id.0].user_fallback_chain = Arc::clone(&user_fallback_chain);
                loaded_font_ids.push(font_id);
                continue;
            }

            // At its own weight: a variable face's default instance.
            let font = self
                .font_system
                .get_font(database_id, weight)
                .context("Could not load font")?;

            // HACK: To let the storybook run and render Windows caption icons. We should actually do better font fallback.
            let allowed_bad_font_names = [
                "SegoeFluentIcons", // NOTE: Segoe fluent icons postscript name is inconsistent
                "Segoe Fluent Icons",
            ];

            // This only decides whether a face can be a primary font. The
            // editor measures layout with the width of 'm' and would panic
            // without it.
            //
            // Don't remove the face from the font database. Arabic, Devanagari
            // and emoji fonts often have no Latin glyphs, and they are exactly
            // what cosmic-text falls back to when the primary font lacks a
            // glyph.
            if font.as_swash().charmap().map('m') == 0
                && !allowed_bad_font_names.contains(&postscript_name.as_str())
            {
                continue;
            };

            let font_id = FontId(self.loaded_fonts.len());
            loaded_font_ids.push(font_id);
            self.loaded_fonts.push(LoadedFont::new(
                font,
                weight,
                cosmic_features.clone(),
                check_is_known_emoji_font(&postscript_name),
                Arc::clone(&user_fallback_chain),
            ));
            self.loaded_font_ids_by_key.insert(key, font_id);
        }

        Ok(loaded_font_ids)
    }

    /// `font_id`'s face drawn at `weight`: itself, or for a variable face
    /// whose weight axis holds another weight, its instance there, loaded
    /// once per weight (cosmic-text shapes it there: `get_font`).
    fn at_weight(&mut self, font_id: FontId, key: &FontKey, weight: gpui::FontWeight) -> FontId {
        let loaded = self.loaded_font(font_id);
        let instance = loaded.instance(Weight(weight.0.round().clamp(1., 1000.) as u16));
        if instance == loaded.weight {
            return font_id;
        }
        let instance_key = LoadedFontKey {
            database_id: loaded.font.id(),
            font: key.clone(),
            weight: instance,
        };
        let chain = Arc::clone(&loaded.user_fallback_chain);
        if let Some(&id) = self.loaded_font_ids_by_key.get(&instance_key) {
            // As `load_family` does when a family is loaded again.
            self.loaded_fonts[id.0].user_fallback_chain = chain;
            return id;
        }
        let Some(font) = self
            .font_system
            .get_font(instance_key.database_id, instance)
        else {
            return font_id;
        };
        let loaded = self.loaded_font(font_id);
        let instance_font = LoadedFont::new(
            font,
            instance,
            loaded.features.clone(),
            loaded.is_known_emoji_font,
            chain,
        );
        let id = FontId(self.loaded_fonts.len());
        self.loaded_fonts.push(instance_font);
        self.loaded_font_ids_by_key.insert(instance_key, id);
        id
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        let loaded_font = self.loaded_font(font_id);
        let glyph_metrics = loaded_font
            .font
            .as_swash()
            .glyph_metrics(&loaded_font.coords);
        Ok(Size {
            width: glyph_metrics.advance_width(glyph_id.0 as u16),
            height: glyph_metrics.advance_height(glyph_id.0 as u16),
        })
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        let glyph_id = self.loaded_font(font_id).font.as_swash().charmap().map(ch);
        if glyph_id == 0 {
            None
        } else {
            Some(GlyphId(glyph_id.into()))
        }
    }

    fn raster_bounds(&mut self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        let image = self.render_glyph_image(params)?;
        let bounds = Bounds {
            origin: point(image.placement.left.into(), (-image.placement.top).into()),
            size: size(image.placement.width.into(), image.placement.height.into()),
        };
        if !bounds.is_zero() {
            self.pending_glyph_images.insert(params.clone(), image);
        }
        Ok(bounds)
    }

    #[profiling::function]
    fn rasterize_glyph(
        &mut self,
        params: &RenderGlyphParams,
        glyph_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        if glyph_bounds.size.width.0 == 0 || glyph_bounds.size.height.0 == 0 {
            anyhow::bail!("glyph bounds are empty");
        }

        let mut image = match self.pending_glyph_images.remove(params) {
            Some(image) => image,
            None => self.render_glyph_image(params)?,
        };
        let bitmap_size = glyph_bounds.size;
        match image.content {
            swash::scale::image::Content::Color | swash::scale::image::Content::SubpixelMask => {
                // Convert from RGBA to BGRA.
                for pixel in image.data.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                }
                Ok((bitmap_size, image.data))
            }
            swash::scale::image::Content::Mask => {
                if params.subpixel_rendering {
                    // We must always return RGBA data when subpixel rendering is requested.
                    let expanded = image.data.iter().flat_map(|&a| [a, a, a, a]).collect();
                    Ok((bitmap_size, expanded))
                } else {
                    Ok((bitmap_size, image.data))
                }
            }
        }
    }

    fn render_glyph_image(
        &mut self,
        params: &RenderGlyphParams,
    ) -> Result<swash::scale::image::Image> {
        let loaded_font = &self.loaded_fonts[params.font_id.0];
        let font_ref = loaded_font.font.as_swash();
        let pixel_size = f32::from(params.font_size);

        let subpixel_offset = Vector::new(
            params.subpixel_variant.x as f32 / SUBPIXEL_VARIANTS_X as f32 / params.scale_factor,
            params.subpixel_variant.y as f32 / SUBPIXEL_VARIANTS_Y as f32 / params.scale_factor,
        );

        // A variable face at the weight it was asked at. A face of one
        // weight has no coordinates, which clears those of the face drawn
        // before: swash's context keeps them from one builder to the next.
        let mut scaler = self
            .swash_scale_context
            .builder(font_ref)
            .size(pixel_size * params.scale_factor)
            .hint(true)
            .normalized_coords(&loaded_font.coords)
            .build();

        let sources: &[Source] = if params.is_emoji {
            &[
                Source::ColorOutline(0),
                Source::ColorBitmap(StrikeWith::BestFit),
                Source::Outline,
            ]
        } else {
            &[Source::Bitmap(StrikeWith::ExactSize), Source::Outline]
        };

        let mut renderer = Render::new(sources);
        if params.subpixel_rendering {
            // There seems to be a bug in Swash where the B and R values are swapped.
            renderer
                .format(Format::subpixel_bgra())
                .offset(subpixel_offset);
        } else {
            renderer.format(Format::Alpha).offset(subpixel_offset);
        }

        let glyph_id: u16 = params.glyph_id.0.try_into()?;
        renderer
            .render(&mut scaler, glyph_id)
            .with_context(|| format!("unable to render glyph via swash for {params:?}"))
    }

    /// This is used when cosmic_text has chosen a fallback font instead of using the requested
    /// font, typically to handle some unicode characters. When this happens, `loaded_fonts` may not
    /// yet have an entry for this fallback font, and so one is added.
    ///
    /// Note that callers shouldn't use this `FontId` somewhere that will retrieve the corresponding
    /// `LoadedFont.features`, as it will have an arbitrarily chosen or empty value. The only
    /// current use of this field is for the *input* of `layout_line`, and so it's fine to use
    /// `font_id_for_cosmic_id` when computing the *output* of `layout_line`.
    ///
    /// cosmic-text shaped it at `weight`: a variable face is drawn there too.
    fn font_id_for_cosmic_id(
        &mut self,
        id: cosmic_text::fontdb::ID,
        weight: Weight,
    ) -> Result<FontId> {
        if let Some(ix) = self.loaded_fonts.iter().position(|loaded_font| {
            loaded_font.font.id() == id && loaded_font.instance(weight) == loaded_font.weight
        }) {
            Ok(FontId(ix))
        } else {
            let face = self
                .font_system
                .db()
                .face(id)
                .context("fallback font face not found in cosmic-text database")?;
            let is_known_emoji_font = check_is_known_emoji_font(&face.post_script_name);
            let own = face.weight;
            let font = self
                .font_system
                .get_font(id, weight)
                .context("failed to get fallback font from cosmic-text font system")?;
            let instance = instance_weight(weight_axis(&font), own, weight);
            let font = if instance == weight {
                font
            } else {
                self.font_system
                    .get_font(id, instance)
                    .context("failed to get fallback font from cosmic-text font system")?
            };

            let font_id = FontId(self.loaded_fonts.len());
            self.loaded_fonts.push(LoadedFont::new(
                font,
                instance,
                CosmicFontFeatures::new(),
                is_known_emoji_font,
                Arc::from(Vec::new()),
            ));

            Ok(font_id)
        }
    }

    #[profiling::function]
    fn layout_line(&mut self, text: &str, font_size: Pixels, font_runs: &[FontRun]) -> LineLayout {
        if contains_paragraph_separator(text) {
            self.layout_line_with_separators(text, font_size, font_runs)
        } else {
            self.layout_line_no_separators(text, font_size, font_runs)
        }
    }

    fn layout_line_with_separators(
        &mut self,
        text: &str,
        font_size: Pixels,
        font_runs: &[FontRun],
    ) -> LineLayout {
        let mut layout = LineLayout {
            font_size,
            len: text.len(),
            ..Default::default()
        };
        let mut paragraph_start = 0;

        for (separator_start, separator) in text
            .char_indices()
            .filter(|(_, character)| is_paragraph_separator(*character))
        {
            let separator_end = separator_start + separator.len_utf8();
            self.shape_segment(
                text,
                paragraph_start..separator_start,
                font_size,
                font_runs,
                &mut layout,
            );
            self.shape_segment(
                text,
                separator_start..separator_end,
                font_size,
                font_runs,
                &mut layout,
            );
            paragraph_start = separator_end;
        }

        self.shape_segment(
            text,
            paragraph_start..text.len(),
            font_size,
            font_runs,
            &mut layout,
        );

        layout
    }

    fn shape_segment(
        &mut self,
        text: &str,
        range: Range<usize>,
        font_size: Pixels,
        font_runs: &[FontRun],
        layout: &mut LineLayout,
    ) {
        if range.is_empty() {
            return;
        }

        let segment_font_runs = clip_font_runs(font_runs, range.clone());
        let segment =
            self.layout_line_no_separators(&text[range.clone()], font_size, &segment_font_runs);

        let mut segment_runs = segment.runs;
        for run in &mut segment_runs {
            for glyph in &mut run.glyphs {
                glyph.index += range.start;
                glyph.position.x += layout.width;
            }
        }

        for mut run in segment_runs {
            if let Some(same_run) = layout
                .runs
                .last_mut()
                .filter(|last| last.font_id == run.font_id)
            {
                same_run.glyphs.append(&mut run.glyphs);
            } else {
                layout.runs.push(run);
            }
        }

        layout.width += segment.width;
        layout.ascent = layout.ascent.max(segment.ascent);
        layout.descent = layout.descent.max(segment.descent);
    }

    fn layout_line_no_separators(
        &mut self,
        text: &str,
        font_size: Pixels,
        font_runs: &[FontRun],
    ) -> LineLayout {
        let mut attrs_list = AttrsList::new(&Attrs::new());
        let mut offs = 0;
        for run in font_runs {
            let run_end = offs + run.len;

            let Some(properties) = self.font_match_properties(run.font_id) else {
                offs = run_end;
                continue;
            };

            let primary_attrs = properties.attributes(run.font_id, &properties.primary_family_name);
            let fallback_attrs: SmallVec<[Attrs<'_>; 4]> = properties
                .fallback_chain
                .iter()
                .map(|(font_id, family_name)| properties.attributes(*font_id, family_name))
                .collect();

            let spans = if properties.fallback_chain.is_empty() {
                let mut spans = SmallVec::<[RunSpan; 4]>::new();
                spans.push(RunSpan {
                    start: offs,
                    end: run_end,
                    slot: None,
                    font_id: run.font_id,
                });
                spans
            } else {
                let loaded_fonts = &self.loaded_fonts;
                let covers = |id: FontId, ch: char| charmap_covers(loaded_fonts, id, ch);
                compute_run_spans(
                    text,
                    offs,
                    run.len,
                    run.font_id,
                    &properties.fallback_chain,
                    &covers,
                )
            };

            for span in spans {
                let attrs = match span.slot {
                    None => &primary_attrs,
                    Some(ix) => &fallback_attrs[ix],
                };
                attrs_list.add_span(span.start..span.end, attrs);
            }
            offs = run_end;
        }

        let mut layout_lines = self.shape_line(text, font_size, &attrs_list);
        // A character no font read draws: the font the index names for it,
        // read, and the line shaped again, once a character.
        if self.read_covering(text, &layout_lines) {
            layout_lines = self.shape_line(text, font_size, &attrs_list);
        }

        let Some(layout) = layout_lines.first() else {
            return LineLayout {
                font_size,
                width: Pixels::ZERO,
                ascent: Pixels::ZERO,
                descent: Pixels::ZERO,
                runs: Vec::new(),
                len: text.len(),
                bidi_levels: None,
                bidi_row: Default::default(),
            };
        };

        let missing_glyphs = self.missing_glyph_sink.as_ref().map(|_| {
            self.missing_glyphs(
                text,
                font_runs,
                layout
                    .glyphs
                    .iter()
                    .filter(|glyph| glyph.glyph_id == 0)
                    .map(|glyph| glyph.start),
            )
        });

        let mut runs: Vec<ShapedRun> = Vec::new();
        for glyph in &layout.glyphs {
            let mut font_id = FontId(glyph.metadata);
            let mut loaded_font = self.loaded_font(font_id);
            if loaded_font.font.id() != glyph.font_id
                || loaded_font.instance(glyph.font_weight) != loaded_font.weight
            {
                match self.font_id_for_cosmic_id(glyph.font_id, glyph.font_weight) {
                    std::result::Result::Ok(resolved_id) => {
                        font_id = resolved_id;
                        loaded_font = self.loaded_font(font_id);
                    }
                    Err(error) => {
                        log::warn!(
                            "failed to resolve cosmic font id {:?}: {error:#}",
                            glyph.font_id
                        );
                        continue;
                    }
                }
            }
            let is_emoji = loaded_font.is_known_emoji_font;

            // HACK: Prevent crash caused by variation selectors.
            if glyph.glyph_id == 3 && is_emoji {
                continue;
            }

            let shaped_glyph = ShapedGlyph {
                id: GlyphId(glyph.glyph_id as u32),
                position: point(glyph.x.into(), glyph.y.into()),
                index: glyph.start,
                is_emoji,
            };

            if let Some(last_run) = runs
                .last_mut()
                .filter(|last_run| last_run.font_id == font_id)
            {
                last_run.glyphs.push(shaped_glyph);
            } else {
                runs.push(ShapedRun {
                    font_id,
                    position: Default::default(),
                    glyphs: vec![shaped_glyph],
                });
            }
        }

        if let Some((sink, missing_glyphs)) = self.missing_glyph_sink.as_ref().zip(missing_glyphs) {
            sink.report(missing_glyphs);
        }

        LineLayout {
            font_size,
            width: layout.w.into(),
            ascent: layout.max_ascent.into(),
            descent: layout.max_descent.into(),
            runs,
            len: text.len(),
            bidi_levels: None,
            bidi_row: Default::default(),
        }
    }

    fn shape_line(
        &mut self,
        text: &str,
        font_size: Pixels,
        attrs_list: &AttrsList,
    ) -> Vec<cosmic_text::LayoutLine> {
        let line = ShapeLine::new(
            &mut self.font_system,
            text,
            attrs_list,
            cosmic_text::Shaping::Advanced,
            4,
        );
        let mut layout_lines = Vec::with_capacity(1);
        line.layout_to_buffer(
            &mut self.scratch,
            f32::from(font_size),
            None, // We do our own wrapping
            cosmic_text::Wrap::None,
            Ellipsize::None,
            None,
            &mut layout_lines,
            None,
            cosmic_text::Hinting::Disabled,
        );
        layout_lines
    }

    fn missing_glyphs(
        &self,
        text: &str,
        font_runs: &[FontRun],
        missing_text_indices: impl IntoIterator<Item = usize>,
    ) -> Vec<MissingGlyph> {
        let mut missing_text_indices = missing_text_indices.into_iter().peekable();
        if missing_text_indices.peek().is_none() {
            return Vec::new();
        }
        let mut missing_text_indices = missing_text_indices.collect::<Vec<_>>();
        missing_text_indices.sort_unstable();
        missing_text_indices.dedup();

        let mut font_run_index = 0;
        let mut font_run_end = font_runs.first().map_or(0, |font_run| font_run.len);
        let mut missing_glyphs = Vec::new();
        let mut missing_index = 0;
        for (grapheme_start, grapheme) in text.grapheme_indices(true) {
            let grapheme_end = grapheme_start + grapheme.len();
            while missing_text_indices
                .get(missing_index)
                .is_some_and(|text_index| *text_index < grapheme_start)
            {
                missing_index += 1;
            }
            let Some(&text_index) = missing_text_indices.get(missing_index) else {
                break;
            };
            if text_index >= grapheme_end {
                continue;
            }

            while font_run_end <= text_index && font_run_index + 1 < font_runs.len() {
                font_run_index += 1;
                let Some(font_run) = font_runs.get(font_run_index) else {
                    break;
                };
                font_run_end += font_run.len;
            }
            let font_class = self.fallback_font_class(
                font_runs
                    .get(font_run_index)
                    .or_else(|| font_runs.last())
                    .map(|font_run| font_run.font_id),
            );
            missing_glyphs.push(MissingGlyph::new(grapheme.into(), font_class));
            while missing_text_indices
                .get(missing_index)
                .is_some_and(|text_index| *text_index < grapheme_end)
            {
                missing_index += 1;
            }
        }
        missing_glyphs
    }

    fn fallback_font_class(&self, font_id: Option<FontId>) -> FallbackFontClass {
        let Some(font_id) = font_id else {
            return FallbackFontClass::Proportional;
        };
        let loaded_font = self.loaded_font(font_id);
        let is_monospace = self
            .font_system
            .db()
            .face(loaded_font.font.id())
            .is_some_and(|face| face.monospaced);
        if is_monospace {
            FallbackFontClass::Monospace
        } else {
            FallbackFontClass::Proportional
        }
    }
}

#[inline(always)]
fn is_paragraph_separator(character: char) -> bool {
    unicode_bidi::bidi_class(character) == unicode_bidi::BidiClass::B
}

fn contains_paragraph_separator(text: &str) -> bool {
    if text
        .bytes()
        .any(|byte| matches!(byte, b'\n' | b'\r' | 0x1c | 0x1d | 0x1e))
    {
        return true;
    }

    !text.is_ascii() && text.chars().any(is_paragraph_separator)
}

fn clip_font_runs(font_runs: &[FontRun], range: Range<usize>) -> SmallVec<[FontRun; 4]> {
    let mut clipped = SmallVec::new();
    let mut offs = 0;
    for run in font_runs {
        let run_start = offs;
        offs += run.len;
        if offs <= range.start {
            continue;
        }
        if run_start >= range.end {
            break;
        }
        let start = run_start.max(range.start);
        let end = offs.min(range.end);
        if start < end {
            clipped.push(FontRun {
                len: end - start,
                font_id: run.font_id,
                position: run.position,
            });
        }
    }
    clipped
}

#[cfg(feature = "font-kit")]
fn find_best_match(
    font: &Font,
    candidates: &[FontId],
    state: &CosmicTextSystemState,
) -> Result<usize> {
    let candidate_properties = candidates
        .iter()
        .map(|font_id| {
            let database_id = state.loaded_font(*font_id).font.id();
            let face_info = state
                .font_system
                .db()
                .face(database_id)
                .context("font face not found in database")?;
            Ok(face_info_into_properties(face_info))
        })
        .collect::<Result<SmallVec<[_; 4]>>>()?;

    let ix =
        font_kit::matching::find_best_match(&candidate_properties, &font_into_properties(font))
            .context("requested font family contains no font matching the other parameters")?;

    Ok(ix)
}

#[cfg(not(feature = "font-kit"))]
fn find_best_match(
    font: &Font,
    candidates: &[FontId],
    state: &CosmicTextSystemState,
) -> Result<usize> {
    if candidates.is_empty() {
        anyhow::bail!("requested font family contains no font matching the other parameters");
    }
    if candidates.len() == 1 {
        return Ok(0);
    }

    let target_weight = font.weight.0;
    let target_italic = matches!(
        font.style,
        gpui::FontStyle::Italic | gpui::FontStyle::Oblique
    );

    let mut best_index = 0;
    let mut best_score = u32::MAX;

    for (index, font_id) in candidates.iter().enumerate() {
        let database_id = state.loaded_font(*font_id).font.id();
        let face_info = state
            .font_system
            .db()
            .face(database_id)
            .context("font face not found in database")?;

        let is_italic = matches!(
            face_info.style,
            cosmic_text::Style::Italic | cosmic_text::Style::Oblique
        );
        let style_penalty: u32 = if is_italic == target_italic { 0 } else { 1000 };
        let weight_diff = (face_info.weight.0 as i32 - target_weight as i32).unsigned_abs();
        let score = style_penalty + weight_diff;

        if score < best_score {
            best_score = score;
            best_index = index;
        }
    }

    Ok(best_index)
}

/// one contiguous slice of a `FontRun` that maps to a single slot. `slot` is
/// `None` for the primary font and `Some(ix)` for `fallback_chain[ix]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunSpan {
    start: usize,
    end: usize,
    slot: Option<usize>,
    font_id: FontId,
}

/// walks `text[run_offset..run_offset + run_len]` and groups codepoints into
/// spans. inheriting codepoints stay in the current span so shaping clusters
/// like emoji zwj sequences and combining marks are not torn apart.
fn compute_run_spans(
    text: &str,
    run_offset: usize,
    run_len: usize,
    primary: FontId,
    fallback_chain: &[(FontId, SharedString)],
    covers: &impl Fn(FontId, char) -> bool,
) -> SmallVec<[RunSpan; 4]> {
    let mut spans = SmallVec::new();
    let run_end = run_offset + run_len;
    if run_end <= run_offset {
        return spans;
    }
    if fallback_chain.is_empty() {
        spans.push(RunSpan {
            start: run_offset,
            end: run_end,
            slot: None,
            font_id: primary,
        });
        return spans;
    }
    let run_text = &text[run_offset..run_end];
    let mut span_start = run_offset;
    let mut span_slot: Option<usize> = None;
    let mut span_font_id = primary;
    for (grapheme_idx, grapheme) in run_text.grapheme_indices(true) {
        let abs = run_offset + grapheme_idx;
        let ch = grapheme.chars().next().unwrap_or('\0');
        let next_slot = pick_covering_slot(ch, span_slot, primary, fallback_chain, covers);
        if next_slot == span_slot {
            continue;
        }
        if abs > span_start {
            spans.push(RunSpan {
                start: span_start,
                end: abs,
                slot: span_slot,
                font_id: span_font_id,
            });
        }
        span_start = abs;
        span_slot = next_slot;
        span_font_id = slot_font_id(next_slot, primary, fallback_chain);
    }
    if span_start < run_end {
        spans.push(RunSpan {
            start: span_start,
            end: run_end,
            slot: span_slot,
            font_id: span_font_id,
        });
    }
    spans
}

fn slot_font_id(
    slot: Option<usize>,
    primary: FontId,
    fallback_chain: &[(FontId, SharedString)],
) -> FontId {
    match slot {
        None => primary,
        Some(ix) => fallback_chain[ix].0,
    }
}

fn pick_covering_slot(
    ch: char,
    current: Option<usize>,
    primary: FontId,
    fallback_chain: &[(FontId, SharedString)],
    covers: &impl Fn(FontId, char) -> bool,
) -> Option<usize> {
    if (ch as u32) <= 0x7F {
        return None;
    }
    // A bidirectional mark is drawn by no font (harfrust hides it): it
    // stays in the span it is in, so neither one of the text's nor the one
    // set where a paragraph starts (`PlatformTextSystem::layout_line_in`)
    // splits a word's span or moves the letters after it to another font.
    if is_bidi_mark(ch) {
        return current;
    }
    if covers(primary, ch) {
        return None;
    }
    let current_id = slot_font_id(current, primary, fallback_chain);
    if covers(current_id, ch) {
        return current;
    }

    fallback_chain
        .iter()
        .position(|(fb_id, _)| covers(*fb_id, ch))
}

/// The marks that say a direction and nothing else: LRM, RLM and the
/// Arabic letter mark.
fn is_bidi_mark(ch: char) -> bool {
    matches!(ch, '\u{200E}' | '\u{200F}' | '\u{061C}')
}

fn charmap_covers(loaded_fonts: &[LoadedFont], id: FontId, ch: char) -> bool {
    loaded_fonts
        .get(id.0)
        .is_some_and(|loaded| loaded.font.as_swash().charmap().map(ch) != 0)
}

fn cosmic_font_features(features: &FontFeatures) -> Result<CosmicFontFeatures> {
    let mut result = CosmicFontFeatures::new();
    for feature in features.0.iter() {
        let name_bytes: [u8; 4] = feature
            .0
            .as_bytes()
            .try_into()
            .context("Incorrect feature flag format")?;

        let tag = cosmic_text::FeatureTag::new(&name_bytes);

        result.set(tag, feature.1);
    }
    Ok(result)
}

#[cfg(feature = "font-kit")]
fn font_into_properties(font: &gpui::Font) -> font_kit::properties::Properties {
    font_kit::properties::Properties {
        style: match font.style {
            gpui::FontStyle::Normal => font_kit::properties::Style::Normal,
            gpui::FontStyle::Italic => font_kit::properties::Style::Italic,
            gpui::FontStyle::Oblique => font_kit::properties::Style::Oblique,
        },
        weight: font_kit::properties::Weight(font.weight.0),
        stretch: Default::default(),
    }
}

#[cfg(feature = "font-kit")]
fn face_info_into_properties(
    face_info: &cosmic_text::fontdb::FaceInfo,
) -> font_kit::properties::Properties {
    font_kit::properties::Properties {
        style: match face_info.style {
            cosmic_text::Style::Normal => font_kit::properties::Style::Normal,
            cosmic_text::Style::Italic => font_kit::properties::Style::Italic,
            cosmic_text::Style::Oblique => font_kit::properties::Style::Oblique,
        },
        weight: font_kit::properties::Weight(face_info.weight.0.into()),
        stretch: match face_info.stretch {
            cosmic_text::Stretch::Condensed => font_kit::properties::Stretch::CONDENSED,
            cosmic_text::Stretch::Expanded => font_kit::properties::Stretch::EXPANDED,
            cosmic_text::Stretch::ExtraCondensed => font_kit::properties::Stretch::EXTRA_CONDENSED,
            cosmic_text::Stretch::ExtraExpanded => font_kit::properties::Stretch::EXTRA_EXPANDED,
            cosmic_text::Stretch::Normal => font_kit::properties::Stretch::NORMAL,
            cosmic_text::Stretch::SemiCondensed => font_kit::properties::Stretch::SEMI_CONDENSED,
            cosmic_text::Stretch::SemiExpanded => font_kit::properties::Stretch::SEMI_EXPANDED,
            cosmic_text::Stretch::UltraCondensed => font_kit::properties::Stretch::ULTRA_CONDENSED,
            cosmic_text::Stretch::UltraExpanded => font_kit::properties::Stretch::ULTRA_EXPANDED,
        },
    }
}

fn check_is_known_emoji_font(postscript_name: &str) -> bool {
    // TODO: Include other common emoji fonts
    postscript_name == "NotoColorEmoji"
}

use han::han_key;

/// A module of its own, away from the `anyhow::Ok` imported above, which
/// ICU4X's subtag macros would take for the `Ok` they match.
mod han {
    /// The locale cosmic-text is given for `language`, a BCP 47 tag, so that its
    /// fallback for Chinese characters, which it looks up by an exact tag ("ja",
    /// "ko", "zh-HK", "zh-TW", Simplified Chinese otherwise), takes their forms
    /// in the language: what its script and region are, likely where it says
    /// none (ICU4X's likely subtags), names the forms. Any other language is
    /// given as it is.
    pub(super) fn han_key(language: &str) -> String {
        use icu_locale::{
            LanguageIdentifier, LocaleExpander,
            subtags::{Language, Region, Script, language, region, script},
        };
        const JA: Language = language!("ja");
        const KO: Language = language!("ko");
        const YUE: Language = language!("yue");
        const HANT: Script = script!("Hant");
        const HANS: Script = script!("Hans");
        const HK: Region = region!("HK");
        const MO: Region = region!("MO");
        // A POSIX locale's encoding and modifier are no part of its tag.
        let tag = language
            .split(['.', '@'])
            .next()
            .unwrap_or(language)
            .replace('_', "-");
        let Ok(mut id) = LanguageIdentifier::try_from_str(&tag) else {
            return language.to_string();
        };
        match id.language {
            JA => return "ja".to_string(),
            KO => return "ko".to_string(),
            _ => {}
        }
        let cantonese = id.language == YUE;
        LocaleExpander::new_common().maximize(&mut id);
        match id.script {
            Some(HANT) if cantonese || matches!(id.region, Some(HK | MO)) => "zh-HK".to_string(),
            Some(HANT) => "zh-TW".to_string(),
            Some(HANS) => "zh-CN".to_string(),
            _ => language.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "test-support")]
    use std::{cell::RefCell, rc::Rc};
    use std::{
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn all_font_names_tracks_available_families() -> Result<()> {
        let text_system = gpui::TextSystem::new(Arc::new(
            CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"),
        ));
        assert!(text_system.all_font_names().is_empty());

        text_system.add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/lilex/Lilex-Regular.ttf"
        ))])?;
        assert_eq!(text_system.all_font_names(), ["Lilex"]);

        text_system.add_fonts(vec![
            Cow::Borrowed(IBM_PLEX),
            Cow::Borrowed(include_bytes!("../../../assets/fonts/lilex/Lilex-Bold.ttf")),
        ])?;
        assert_eq!(text_system.all_font_names(), ["IBM Plex Sans", "Lilex"]);
        Ok(())
    }

    /// An index of fonts written to a folder of their own, saying what it
    /// is asked.
    struct Listed {
        folder: std::path::PathBuf,
        families: Vec<(&'static str, &'static str)>,
        covers: Vec<(char, &'static str)>,
        asked: parking_lot::Mutex<Vec<String>>,
    }

    impl Listed {
        /// `fonts` written as the files `families` and `covers` name.
        fn new(
            name: &str,
            fonts: &[(&'static str, &[u8])],
            families: Vec<(&'static str, &'static str)>,
            covers: Vec<(char, &'static str)>,
        ) -> Self {
            let folder =
                std::env::temp_dir().join(format!("gpui-font-index-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            for (file, bytes) in fonts {
                std::fs::write(folder.join(file), bytes).unwrap();
            }
            Self {
                folder,
                families,
                covers,
                asked: Default::default(),
            }
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().clone()
        }
    }

    impl Drop for Listed {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.folder).ok();
        }
    }

    impl FontIndex for Listed {
        fn families(&self) -> Vec<String> {
            self.families
                .iter()
                .map(|(family, _)| family.to_string())
                .collect()
        }

        fn files_of(&self, family: &str) -> Vec<PathBuf> {
            self.asked.lock().push(format!("family {family}"));
            self.families
                .iter()
                .filter(|(listed, _)| *listed == family)
                .map(|(_, file)| self.folder.join(file))
                .collect()
        }

        fn covering(&self, characters: &[char], _language: &str) -> Vec<PathBuf> {
            self.asked.lock().push(format!(
                "covering {}",
                characters.iter().collect::<String>()
            ));
            let mut files = characters
                .iter()
                .filter_map(|character| self.covers.iter().find(|(c, _)| c == character))
                .map(|(_, file)| self.folder.join(file))
                .collect_vec();
            files.dedup();
            files
        }

        fn will_ask_in(&self, language: &str) {
            self.asked.lock().push(format!("asks in {language}"));
        }

        /// A round of one character, as an index ranking one language at a
        /// time for characters of a language each.
        fn prepare(&self, characters: &[char], language: &str) -> usize {
            self.asked.lock().push(format!(
                "prepare {} in {language}",
                characters.iter().collect::<String>()
            ));
            1
        }
    }

    /// The system's fonts read from an index as they are needed: none as
    /// the text system is made, a family's files once it is asked for, a
    /// file drawing a character no font read draws once a line holds it,
    /// the line shaped again with it; each asked of the index once.
    #[test]
    fn an_index_s_fonts_are_read_as_they_are_needed() -> Result<()> {
        let listed = Arc::new(Listed::new(
            "needed",
            &[("plex.ttf", IBM_PLEX), ("lilex.ttf", LILEX)],
            vec![("IBM Plex Sans", "plex.ttf"), ("Lilex", "lilex.ttf")],
            vec![('\u{2500}', "lilex.ttf")],
        ));
        let platform = CosmicTextSystem::with_index("IBM Plex Sans", listed.clone());
        let read = || platform.0.read().font_system.db().len();
        assert_eq!(read(), 0, "none read as it is made");
        assert_eq!(platform.all_font_names(), ["IBM Plex Sans", "Lilex"]);
        assert_eq!(read(), 0, "the families listed, none read");

        let plex = platform.font_id(&gpui::font("IBM Plex Sans"))?;
        assert_eq!(listed.asked(), ["family IBM Plex Sans"]);
        assert_eq!(read(), 1);
        assert_eq!(platform.all_font_names(), ["IBM Plex Sans", "Lilex"]);

        let layout = |text: &str| {
            platform.layout_line(
                text,
                gpui::px(16.),
                &[FontRun {
                    len: text.len(),
                    font_id: plex,
                    position: Default::default(),
                }],
            )
        };
        layout("abc");
        assert_eq!(listed.asked(), ["family IBM Plex Sans"], "drawn by Plex");

        // Box drawing, which Plex lacks and Lilex draws.
        let line = layout("a\u{2500}b");
        assert_eq!(
            listed.asked(),
            ["family IBM Plex Sans", "covering \u{2500}"]
        );
        assert_eq!(read(), 2);
        let glyphs = line
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |glyph| (run.font_id, glyph)))
            .collect_vec();
        assert_eq!(glyphs.len(), 3);
        assert!(glyphs.iter().all(|(_, glyph)| glyph.id.0 != 0), "all drawn");
        assert_ne!(glyphs[1].0, plex, "in the font read for it");

        layout("\u{2500}\u{2500}");
        // A character no font draws, asked once.
        layout("\u{10fffd}");
        layout("\u{10fffd}");
        assert_eq!(
            listed.asked(),
            [
                "family IBM Plex Sans",
                "covering \u{2500}",
                "covering \u{10fffd}"
            ]
        );
        assert_eq!(read(), 2);
        Ok(())
    }

    /// Characters prepared from another thread (a folder's names, on the
    /// worker listing it) are those lines holding them would ask the index
    /// for, no face read drawing them: handed to it with the language the
    /// text system asks in, a round at a time, and the files drawing them
    /// read there one after another, one read for a character drawing those
    /// after it, which ask for nothing, in its round or the next. A line
    /// holding them then asks nothing and finds their glyphs, shaped once.
    /// Nothing is asked for none, for a character a face read draws, for
    /// one prepared before, nor without an index.
    #[test]
    fn characters_prepared_are_those_no_font_read_draws() -> Result<()> {
        let listed = Arc::new(Listed::new(
            "prepared",
            &[("plex.ttf", IBM_PLEX), ("lilex.ttf", LILEX)],
            vec![("IBM Plex Sans", "plex.ttf"), ("Lilex", "lilex.ttf")],
            vec![('\u{2500}', "lilex.ttf")],
        ));
        let platform = Arc::new(CosmicTextSystem::with_index(
            "IBM Plex Sans",
            listed.clone(),
        ));
        platform.set_language("ja");
        let plex = platform.font_id(&gpui::font("IBM Plex Sans"))?;
        let read = || platform.0.read().font_system.db().len();
        assert_eq!(read(), 1);
        // An accent Plex draws, a box Lilex draws, a character none draws,
        // another box, which Lilex read for the first draws too.
        let prepared = platform.clone();
        std::thread::spawn(move || {
            prepared.prepare_characters(&[
                '\u{e9}',
                '\u{2500}',
                '\u{10fffd}',
                '\u{2500}',
                '\u{2502}',
            ]);
        })
        .join()
        .unwrap();
        let asked = [
            "asks in ja",
            "family IBM Plex Sans",
            "prepare \u{2500}\u{10fffd}\u{2502} in ja",
            "covering \u{2500}",
            "prepare \u{10fffd} in ja",
            "covering \u{10fffd}",
        ];
        assert_eq!(listed.asked(), asked);
        assert_eq!(read(), 2, "Lilex read where they were prepared");

        let text = "\u{e9}\u{2500}\u{2502}\u{10fffd}";
        let line = platform.layout_line(
            text,
            gpui::px(16.),
            &[FontRun {
                len: text.len(),
                font_id: plex,
                position: Default::default(),
            }],
        );
        assert_eq!(listed.asked(), asked, "the line asks nothing");
        let glyphs = line
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |glyph| (run.font_id, glyph)))
            .collect_vec();
        assert_eq!(glyphs.len(), 4);
        assert!(
            glyphs[..3].iter().all(|(_, glyph)| glyph.id.0 != 0),
            "drawn"
        );
        assert_ne!(glyphs[1].0, plex, "the box in the font read for it");
        assert_eq!(glyphs[2].0, glyphs[1].0, "the other box in it too");

        platform.prepare_characters(&['\u{2500}', '\u{2502}', '\u{e9}', '\u{10fffd}', 'z']);
        platform.prepare_characters(&[]);
        assert_eq!(listed.asked(), asked, "nothing asked again");
        CosmicTextSystem::new_without_system_fonts("Lilex").prepare_characters(&['\u{3042}']);
        Ok(())
    }

    /// An index that lists no font (fontconfig's configuration loaded none,
    /// found once the index made on a thread of its own is): the first time
    /// a font is needed, every font of the system is read, as a text system
    /// made without an index reads them, and the index is asked nothing.
    #[test]
    fn an_index_that_lists_nothing_has_every_font_read() -> Result<()> {
        struct Nothing(parking_lot::Mutex<usize>);
        impl FontIndex for Nothing {
            fn families(&self) -> Vec<String> {
                *self.0.lock() += 1;
                Vec::new()
            }
            fn files_of(&self, _: &str) -> Vec<PathBuf> {
                *self.0.lock() += 1;
                Vec::new()
            }
            fn covering(&self, _: &[char], _: &str) -> Vec<PathBuf> {
                *self.0.lock() += 1;
                Vec::new()
            }
            fn lists(&self) -> bool {
                false
            }
        }
        let nothing = Arc::new(Nothing(Default::default()));
        let platform = CosmicTextSystem::with_index("IBM Plex Sans", nothing.clone());
        platform.add_fonts(vec![Cow::Borrowed(IBM_PLEX)])?;
        assert!(platform.0.read().indexed.is_some());
        assert!(
            platform
                .all_font_names()
                .iter()
                .any(|family| family == "IBM Plex Sans")
        );
        assert!(platform.0.read().indexed.is_none(), "the index let go of");
        platform.font_id(&gpui::font("IBM Plex Sans"))?;
        assert_eq!(*nothing.0.lock(), 0, "asked nothing");
        Ok(())
    }

    /// A family asked for again, or one the index does not list, is not
    /// asked of it again; a language set keeps what was read, and is told
    /// the index once, as cosmic-text names it.
    #[test]
    fn an_index_is_asked_a_family_once() -> Result<()> {
        let listed = Arc::new(Listed::new(
            "family",
            &[("lilex.ttf", LILEX), ("lilex-bold.ttf", LILEX_BOLD)],
            vec![("Lilex", "lilex.ttf"), ("Lilex", "lilex-bold.ttf")],
            vec![],
        ));
        let platform = CosmicTextSystem::with_index("Lilex", listed.clone());
        let regular = platform.font_id(&gpui::font("Lilex"))?;
        let bold = platform.font_id(&gpui::Font {
            weight: gpui::FontWeight::BOLD,
            ..gpui::font("Lilex")
        })?;
        assert_ne!(regular, bold, "both of the family's files read");
        assert!(platform.font_id(&gpui::font("Unlisted")).is_err());
        assert!(platform.font_id(&gpui::font("Unlisted")).is_err());
        assert!(platform.set_language("ja-JP"));
        assert!(!platform.set_language("ja"));
        assert_eq!(platform.0.read().font_system.db().len(), 2);
        assert_eq!(
            listed.asked(),
            ["family Lilex", "family Unlisted", "asks in ja"]
        );
        Ok(())
    }

    fn fid(i: usize) -> FontId {
        FontId(i)
    }

    fn chain(ids: &[usize]) -> SmallVec<[(FontId, SharedString); 4]> {
        ids.iter()
            .map(|&i| (fid(i), SharedString::from(format!("fb{i}"))))
            .collect()
    }

    fn span(start: usize, end: usize, slot: Option<usize>, font_id: FontId) -> RunSpan {
        RunSpan {
            start,
            end,
            slot,
            font_id,
        }
    }

    const IBM_PLEX: &[u8] =
        include_bytes!("../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");
    const LILEX: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Regular.ttf");
    const LILEX_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Bold.ttf");
    /// One variable face, its weights 100 to 900 (Inter's, which Zed does not
    /// carry: Skwir's check takes it from Inter's release).
    const INTER_VARIABLE: &[u8] = include_bytes!("../../../assets/fonts/inter/InterVariable.ttf");

    /// Every code point of `Bidi_Class=B`, each of which starts a new bidi
    /// paragraph and so can split one line into mixed-direction paragraphs.
    const SEPARATORS: &[char] = &[
        '\u{000a}', '\u{000d}', '\u{001c}', '\u{001d}', '\u{001e}', '\u{0085}', '\u{2029}',
    ];

    fn text_system() -> Result<CosmicTextSystem> {
        let text_system = CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
        text_system.add_fonts(vec![Cow::Borrowed(IBM_PLEX)])?;
        Ok(text_system)
    }

    /// The locale cosmic-text picks Chinese characters' fallback by: one of
    /// the exact tags it knows, by the language's script and region.
    #[test]
    fn han_key_names_the_forms_of_chinese_characters() {
        for (language, key) in [
            ("ja-JP", "ja"),
            ("ja", "ja"),
            ("ja_JP.UTF-8", "ja"),
            ("ko-KR", "ko"),
            ("zh-Hant", "zh-TW"),
            ("zh-TW", "zh-TW"),
            ("zh-HK", "zh-HK"),
            ("zh-MO", "zh-HK"),
            ("zh-Hant-HK", "zh-HK"),
            ("yue", "zh-HK"),
            ("zh", "zh-CN"),
            ("zh-SG", "zh-CN"),
            ("zh-CN", "zh-CN"),
            ("zh-Hans-HK", "zh-CN"),
            ("fr-FR", "fr-FR"),
            ("en-US", "en-US"),
            ("C", "C"),
        ] {
            assert_eq!(han_key(language), key, "{language}");
        }
    }

    /// A language set anew makes the font system again by it, its faces kept;
    /// the same one changes nothing, and the text system lays out again only
    /// where it changed.
    #[test]
    fn a_language_set_picks_its_fallbacks_and_keeps_the_faces() -> Result<()> {
        let platform = Arc::new(text_system()?);
        let text_system = gpui::TextSystem::new(platform.clone());
        let font_id = text_system.resolve_font(&gpui::font("IBM Plex Sans"));
        let metrics = platform.font_metrics(font_id);
        assert_eq!(platform.0.read().font_system.locale(), "en-US");

        assert!(platform.set_language("ja-JP"));
        assert_eq!(platform.0.read().font_system.locale(), "ja");
        assert!(!platform.set_language("ja"), "the same forms");
        assert_eq!(
            platform.font_metrics(font_id).units_per_em,
            metrics.units_per_em
        );
        assert_eq!(platform.all_font_names(), ["IBM Plex Sans"]);
        text_system.set_language("zh-HK");
        assert_eq!(platform.0.read().font_system.locale(), "zh-HK");
        let layout = platform.layout_line(
            "abc",
            gpui::px(16.),
            &[FontRun {
                len: 3,
                font_id,
                position: Default::default(),
            }],
        );
        assert_eq!(
            layout
                .runs
                .iter()
                .map(|run| run.glyphs.len())
                .sum::<usize>(),
            3
        );
        Ok(())
    }

    #[test]
    fn cached_font_resolution_does_not_wait_for_cold_lookups() -> Result<()> {
        for family in [".ZedSans", "Missing Font"] {
            let platform_text_system = Arc::new(text_system()?);
            let text_system = gpui::TextSystem::new(platform_text_system.clone());
            let cached = gpui::font(family);
            let expected = platform_text_system.font_id(&gpui::font(".ZedSans"))?;
            assert_eq!(text_system.resolve_font(&cached), expected);
            let (sender, receiver) = mpsc::channel();

            thread::scope(|scope| {
                let backend = platform_text_system.0.read();
                let deadline = Instant::now() + Duration::from_secs(5);
                let cold = scope.spawn(|| text_system.resolve_font(&cached.clone().bold()));
                while !platform_text_system.0.is_locked_exclusive() && Instant::now() < deadline {
                    thread::yield_now();
                }
                let cold_waiting = platform_text_system.0.is_locked_exclusive();
                let warm = scope.spawn(|| sender.send(text_system.resolve_font(&cached)));
                let result =
                    receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()));
                drop(backend);
                let cold_result = cold.join();
                let warm_result = warm.join();

                assert!(cold_waiting);
                assert_eq!(result.expect("cached lookup blocked"), expected);
                assert_eq!(cold_result.expect("cold lookup panicked"), expected);
                warm_result
                    .expect("warm lookup panicked")
                    .expect("receiver dropped");
            });
        }
        Ok(())
    }

    #[test]
    fn adding_fonts_retries_cached_font_failures() -> Result<()> {
        let platform_text_system = Arc::new(CosmicTextSystem::new_without_system_fonts("Lilex"));
        let text_system = gpui::TextSystem::new(platform_text_system.clone());
        text_system.add_fonts(vec![Cow::Borrowed(IBM_PLEX)])?;
        let original_fallback = platform_text_system.font_id(&gpui::font(".ZedSans"))?;
        let requests = [
            gpui::Font::default(),
            gpui::font("Lilex"),
            gpui::font("Missing Font"),
        ];
        for requested in &requests {
            assert_eq!(text_system.resolve_font(requested), original_fallback);
        }
        assert_eq!(
            text_system.get_font_for_id(original_fallback),
            Some(gpui::font(".ZedSans"))
        );

        text_system.add_fonts(vec![Cow::Borrowed(LILEX)])?;
        for (requested, resolved) in requests.iter().zip([".SystemUIFont", "Lilex", ".ZedMono"]) {
            let installed = platform_text_system.font_id(&gpui::font(resolved))?;
            assert_ne!(installed, original_fallback);
            assert_eq!(text_system.resolve_font(requested), installed);
        }
        Ok(())
    }

    #[test]
    fn font_properties_describe_the_selected_face() -> Result<()> {
        let text_system = text_system()?;
        let regular = gpui::font("IBM Plex Sans");
        let regular_id = text_system.font_id(&regular)?;
        for (weight, style) in [
            (gpui::FontWeight::MEDIUM, gpui::FontStyle::Normal),
            (gpui::FontWeight::BOLD, gpui::FontStyle::Italic),
            (gpui::FontWeight::NORMAL, gpui::FontStyle::Oblique),
        ] {
            let requested = Font {
                weight,
                style,
                ..regular.clone()
            };
            let font_id = text_system.font_id(&requested)?;
            assert_eq!(font_id, regular_id);
            assert_eq!(
                text_system.font_weight_and_style(font_id)?,
                (gpui::FontWeight::NORMAL, gpui::FontStyle::Normal)
            );
        }
        Ok(())
    }

    fn inked(text_system: &CosmicTextSystem, font_id: FontId, glyph_id: GlyphId) -> Result<u64> {
        let params = RenderGlyphParams {
            font_id,
            glyph_id,
            font_size: gpui::px(32.),
            subpixel_variant: Default::default(),
            scale_factor: 1.,
            is_emoji: false,
            subpixel_rendering: false,
            dilation: 0,
        };
        let bounds = text_system.glyph_raster_bounds(&params)?;
        let (_, pixels) = text_system.rasterize_glyph(&params, bounds)?;
        Ok(pixels.iter().map(|&alpha| u64::from(alpha)).sum())
    }

    #[test]
    fn a_variable_face_is_shaped_measured_and_drawn_at_the_weight_asked() -> Result<()> {
        let text_system = CosmicTextSystem::new_without_system_fonts("Inter Variable");
        text_system.add_fonts(vec![Cow::Borrowed(INTER_VARIABLE)])?;
        let at = |weight| {
            text_system.font_id(&Font {
                weight,
                ..gpui::font("Inter Variable")
            })
        };
        let regular = at(gpui::FontWeight::NORMAL)?;
        let semibold = at(gpui::FontWeight::SEMIBOLD)?;
        let bold = at(gpui::FontWeight::BOLD)?;
        // One face, a font for each weight asked, kept.
        assert_ne!(regular, semibold);
        assert_ne!(semibold, bold);
        assert_eq!(at(gpui::FontWeight::BOLD)?, bold);
        for (font_id, weight) in [
            (regular, gpui::FontWeight::NORMAL),
            (semibold, gpui::FontWeight::SEMIBOLD),
            (bold, gpui::FontWeight::BOLD),
            // Past its axis: its heaviest.
            (at(gpui::FontWeight(1000.))?, gpui::FontWeight::BLACK),
        ] {
            assert_eq!(
                text_system.font_weight_and_style(font_id)?,
                (weight, gpui::FontStyle::Normal)
            );
        }

        // Shaped there: a heavier line is wider, its glyphs the font asked's.
        let width = |font_id| {
            let text = "Hamburgefonstiv";
            let runs = [FontRun {
                len: text.len(),
                font_id,
                position: Default::default(),
            }];
            let layout = text_system.layout_line(text, gpui::px(14.), &runs);
            assert!(layout.runs.iter().all(|run| run.font_id == font_id));
            layout.width
        };
        assert!(width(regular) < width(semibold));
        assert!(width(semibold) < width(bold));

        // Measured there.
        let h = text_system.glyph_for_char(bold, 'H').context("an H")?;
        assert!(text_system.advance(regular, h)?.width < text_system.advance(bold, h)?.width);

        // Drawn there: a bold H holds more ink than a regular one.
        let (thin, heavy) = (
            inked(&text_system, regular, h)?,
            inked(&text_system, bold, h)?,
        );
        assert!(thin * 5 < heavy * 4, "regular {thin}, bold {heavy}");
        Ok(())
    }

    #[test]
    fn a_weight_axis_read_backwards_spans_the_weights_between_its_ends() {
        let asked = |axis, weight| instance_weight(axis, Weight(400), Weight(weight));
        assert_eq!(asked(Some((100., 900.)), 1000), Weight(900));
        assert_eq!(asked(Some((900., 100.)), 1000), Weight(900));
        assert_eq!(asked(Some((900., 100.)), 50), Weight(100));
        assert_eq!(asked(Some((700., 700.)), 400), Weight(700));
        assert_eq!(asked(None, 700), Weight(400));
    }

    #[test]
    fn a_variable_fallback_is_drawn_at_the_weight_its_run_was_shaped_at() -> Result<()> {
        let text_system = CosmicTextSystem::new_without_system_fonts("Lilex");
        text_system.add_fonts(vec![
            Cow::Borrowed(LILEX),
            Cow::Borrowed(LILEX_BOLD),
            Cow::Borrowed(INTER_VARIABLE),
        ])?;
        let bold = text_system.font_id(&Font {
            weight: gpui::FontWeight::BOLD,
            fallbacks: Some(FontFallbacks::from_fonts(vec!["Inter Variable".into()])),
            ..gpui::font("Lilex")
        })?;
        assert_eq!(
            text_system.font_weight_and_style(bold)?.0,
            gpui::FontWeight::BOLD,
            "Lilex's bold face"
        );
        let inter = text_system.font_id(&gpui::font("Inter Variable"))?;
        let only_inter = ['⌘', '⌥', '⇧', '⎋', '␣', 'ǅ', 'ꝏ']
            .into_iter()
            .find(|&ch| {
                text_system.glyph_for_char(bold, ch).is_none()
                    && text_system.glyph_for_char(inter, ch).is_some()
            })
            .context("a character Inter has and Lilex has not")?;
        let text = format!("a{only_inter}");
        let runs = [FontRun {
            len: text.len(),
            font_id: bold,
            position: Default::default(),
        }];
        let layout = text_system.layout_line(&text, gpui::px(14.), &runs);
        let fallen = layout
            .runs
            .iter()
            .find(|run| run.font_id != bold)
            .context("a run in the fallback")?;
        assert_ne!(fallen.font_id, inter, "not Inter's regular instance");
        assert_eq!(
            text_system.font_weight_and_style(fallen.font_id)?.0,
            gpui::FontWeight::BOLD
        );
        Ok(())
    }

    fn layout_text(text_system: &CosmicTextSystem, text: &str) -> Result<LineLayout> {
        let font_id = text_system.font_id(&gpui::font("IBM Plex Sans"))?;
        let runs = [FontRun {
            len: text.len(),
            font_id,
            position: Default::default(),
        }];
        Ok(text_system.layout_line(text, gpui::px(14.0), &runs))
    }

    /// Mirrors the original crash: mixed-direction text reaching the shaper
    /// through `shape_text`, which only splits lines on `\n`.
    #[test]
    fn shape_text_with_mixed_direction_paragraphs() -> Result<()> {
        let platform_text_system = Arc::new(text_system()?);
        let text_system = Arc::new(gpui::TextSystem::new(platform_text_system));
        let window_text_system = gpui::WindowTextSystem::new(text_system);

        let text: SharedString = "first line\n\u{05d0}\u{001c}A".into();
        let runs = [gpui::TextRun {
            len: text.len(),
            font: gpui::font("IBM Plex Sans"),
            ..Default::default()
        }];

        let lines = window_text_system.shape_text(text, gpui::px(14.0), &runs, None, None)?;

        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].len(), "\u{05d0}\u{001c}A".len());
        assert!(lines[1].width() > Pixels::ZERO);
        Ok(())
    }

    #[cfg(feature = "test-support")]
    #[test]
    fn reports_graphemes_that_exhaust_font_fallback() -> Result<()> {
        let platform_text_system = Arc::new(text_system()?);
        let dispatcher = gpui::TestDispatcher::new(0);
        let cx =
            gpui::TestAppContext::build_with_text_system(dispatcher, None, platform_text_system);
        let observed = Rc::new(RefCell::new(Vec::new()));
        let _subscription = cx.update(|cx| {
            let observed = observed.clone();
            cx.on_missing_glyphs(move |missing_glyphs, _| {
                observed.borrow_mut().extend_from_slice(missing_glyphs);
            })
        });
        let text: SharedString = "界".into();

        cx.update(|cx| {
            let text_system = gpui::WindowTextSystem::new(cx.text_system().clone());
            let runs = [gpui::TextRun {
                len: text.len(),
                font: gpui::font("IBM Plex Sans"),
                ..Default::default()
            }];
            text_system.shape_line(text, gpui::px(14.0), &runs, None);
        });
        cx.run_until_parked();

        let observed = observed.borrow();
        assert_eq!(observed.len(), 1);
        assert_eq!(observed[0].grapheme(), "界");
        assert_eq!(
            observed[0].font_class(),
            gpui::FallbackFontClass::Proportional
        );
        Ok(())
    }

    #[test]
    fn combines_missing_glyphs_from_one_grapheme() -> Result<()> {
        let text_system = text_system()?;
        let font_id = text_system.font_id(&gpui::font("IBM Plex Sans"))?;
        let text = "x\u{0301}";
        let runs = [FontRun {
            len: text.len(),
            font_id,
            position: Default::default(),
        }];

        let missing_glyphs = text_system
            .0
            .read()
            .missing_glyphs(text, &runs, [0, "x".len()]);

        assert_eq!(missing_glyphs.len(), 1);
        assert_eq!(missing_glyphs[0].grapheme(), text);
        Ok(())
    }

    #[test]
    fn adding_fonts_invalidates_cached_line_layouts() -> Result<()> {
        let platform_text_system = Arc::new(text_system()?);
        let text_system = Arc::new(gpui::TextSystem::new(platform_text_system.clone()));
        let window_text_system = gpui::WindowTextSystem::new(text_system.clone());
        let text: SharedString = "cached text".into();
        let runs = [gpui::TextRun {
            len: text.len(),
            font: gpui::font("IBM Plex Sans"),
            ..Default::default()
        }];

        let first_layout = window_text_system.shape_line(text.clone(), gpui::px(14.0), &runs, None);
        let cached_layout =
            window_text_system.shape_line(text.clone(), gpui::px(14.0), &runs, None);
        assert!(std::ptr::eq::<LineLayout>(
            &**first_layout,
            &**cached_layout
        ));
        let loaded_font_count = platform_text_system.0.read().loaded_fonts.len();

        text_system.add_fonts(vec![Cow::Borrowed(LILEX)])?;

        let refreshed_layout = window_text_system.shape_line(text, gpui::px(14.0), &runs, None);
        assert!(!std::ptr::eq::<LineLayout>(
            &**first_layout,
            &**refreshed_layout
        ));
        assert_eq!(
            platform_text_system.0.read().loaded_fonts.len(),
            loaded_font_count
        );
        Ok(())
    }

    #[test]
    fn layout_line_with_mixed_direction_paragraphs() -> Result<()> {
        let text_system = text_system()?;

        for separator in SEPARATORS {
            for text in [
                format!("\u{05d0}{separator}A"),
                format!("A{separator}\u{05d0}"),
            ] {
                let layout = layout_text(&text_system, &text)?;

                assert_eq!(layout.len, text.len(), "{text:?}");
                assert!(layout.width > Pixels::ZERO, "{text:?}");
                assert!(
                    layout.runs.iter().any(|run| !run.glyphs.is_empty()),
                    "{text:?}"
                );
            }
        }

        Ok(())
    }

    #[test]
    fn layout_line_with_separators_at_line_edges() -> Result<()> {
        let text_system = text_system()?;

        for text in [
            "\u{001c}",
            "\u{001c}\u{001c}",
            "\u{001c}\u{05d0}",
            "\u{05d0}\u{001c}",
            "\u{05d0}\u{001c}\u{001c}A",
            "\u{001c}\u{05d0}\u{001c}A\u{001c}",
        ] {
            let layout = layout_text(&text_system, text)?;
            assert_eq!(layout.len, text.len(), "{text:?}");
        }

        Ok(())
    }

    /// Glyph indices must stay absolute and positions ordered across segment
    /// boundaries, otherwise cursor placement and hit testing desync. Uses
    /// single-direction text so visual order matches logical order.
    #[test]
    fn layout_line_keeps_indices_and_positions_ordered_across_paragraphs() -> Result<()> {
        let text_system = text_system()?;
        let text = "ab\u{001c}cd\u{2029}ef";
        let layout = layout_text(&text_system, text)?;

        let glyphs: Vec<_> = layout.runs.iter().flat_map(|run| &run.glyphs).collect();
        assert!(!glyphs.is_empty());

        for glyph in &glyphs {
            assert!(glyph.index < text.len(), "{:?}", glyph.index);
            assert!(text.is_char_boundary(glyph.index), "{:?}", glyph.index);
        }
        for pair in glyphs.windows(2) {
            assert!(pair[0].index < pair[1].index);
            assert!(pair[0].position.x <= pair[1].position.x);
        }

        // Every segment contributes width, so the whole line is wider than its
        // leading paragraph alone.
        assert!(layout.width > layout_text(&text_system, "ab")?.width);
        Ok(())
    }

    /// A font run boundary that does not line up with a paragraph boundary must
    /// still be clipped to the right segments.
    #[test]
    fn layout_line_with_font_run_straddling_a_separator() -> Result<()> {
        let text_system = text_system()?;
        let font_id = text_system.font_id(&gpui::font("IBM Plex Sans"))?;
        let text = "ab\u{001c}\u{05d0}\u{05d1}";

        // The run boundary falls inside the trailing RTL paragraph.
        let runs = [
            FontRun {
                len: "ab\u{001c}\u{05d0}".len(),
                font_id,
                position: Default::default(),
            },
            FontRun {
                len: "\u{05d1}".len(),
                font_id,
                position: Default::default(),
            },
        ];
        let layout = text_system.layout_line(text, gpui::px(14.0), &runs);

        assert_eq!(layout.len, text.len());
        assert!(layout.width > Pixels::ZERO);
        Ok(())
    }

    /// Lines with no separator take the fast path and must be shaped exactly as
    /// they were before paragraph splitting existed.
    #[test]
    fn layout_line_without_separators_takes_fast_path() -> Result<()> {
        let text_system = text_system()?;

        for text in [
            "hello world",
            "\u{05d0}\u{05d1}\u{05d2}",
            "mixed \u{05d0}\u{05d1}",
        ] {
            assert!(!contains_paragraph_separator(text), "{text:?}");
            let layout = layout_text(&text_system, text)?;
            assert_eq!(layout.len, text.len(), "{text:?}");
            assert!(layout.width > Pixels::ZERO, "{text:?}");
        }

        Ok(())
    }

    /// cosmic-text sums word widths to get a line's width but accumulates glyph
    /// advances to position glyphs, so a trailing zero-advance glyph (here a
    /// zero-width space) can land a few ulps past the width. When that glyph is a
    /// wrap boundary, the row before it extends past the line's width, and hit
    /// testing in that sliver used to panic (ZED-BW8, ZED-75K, ZED-81Z).
    #[test]
    fn index_for_position_past_line_width() -> Result<()> {
        let text_system = Arc::new(gpui::TextSystem::new(Arc::new(text_system()?)));
        let window_text_system = gpui::WindowTextSystem::new(text_system);
        let text: SharedString = "Warning: this will delete files\u{200b}".into();
        let runs = [gpui::TextRun {
            len: text.len(),
            font: gpui::font("IBM Plex Sans"),
            ..Default::default()
        }];
        let lines =
            window_text_system.shape_text(text, gpui::px(14.), &runs, Some(gpui::px(4.)), None)?;
        let line = &lines[0];
        let width = line.unwrapped_layout.width;
        let boundary_glyph = |row: usize| {
            let boundary = line.wrap_boundaries()[row];
            &line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix]
        };
        let row = (1..line.wrap_boundaries().len())
            .find(|row| boundary_glyph(*row).position.x > width)
            .expect("trailing zero-width space should be a wrap boundary past the line width");
        let row_start_x = f32::from(boundary_glyph(row - 1).position.x);
        let row_end = boundary_glyph(row);

        let mut x = f32::from(width) - row_start_x;
        while x + row_start_x < f32::from(width) {
            x = x.next_up();
        }
        assert!(gpui::px(x + row_start_x) < row_end.position.x);

        let line_height = gpui::px(20.);
        let position = gpui::point(gpui::px(x), line_height * row as f32 + gpui::px(1.));
        assert_eq!(
            line.index_for_position(position, line_height),
            Err(row_end.index)
        );
        Ok(())
    }

    /// A line read right to left comes out of cosmic-text from its right
    /// end; gpui takes it from its left, so it is drawn, wrapped and pointed
    /// at as it reads (`text_system::bidi`).
    #[test]
    fn a_right_to_left_line_is_taken_from_its_left() -> Result<()> {
        let text_system = Arc::new(gpui::TextSystem::new(Arc::new(text_system()?)));
        let window_text_system = gpui::WindowTextSystem::new(text_system);
        // "אבג abc": the Hebrew first, so the line reads right to left.
        let text: SharedString = "\u{5d0}\u{5d1}\u{5d2} abc".into();
        let runs = [gpui::TextRun {
            len: text.len(),
            font: gpui::font("IBM Plex Sans"),
            ..Default::default()
        }];
        let line = window_text_system.shape_line(text.clone(), gpui::px(14.), &runs, None);
        let glyphs: Vec<&gpui::ShapedGlyph> =
            line.runs.iter().flat_map(|run| run.glyphs.iter()).collect();
        assert!(
            glyphs
                .windows(2)
                .all(|pair| pair[0].position.x <= pair[1].position.x)
        );
        // "abc" on the left, then the space, then "גבא".
        let indices: Vec<usize> = glyphs.iter().map(|glyph| glyph.index).collect();
        assert_eq!(indices, [7, 8, 9, 6, 4, 2, 0]);
        assert!(line.is_right_to_left());
        // The start at the right end, the end where "abc" ends.
        assert_eq!(line.x_for_index(0), line.width);
        assert_eq!(line.closest_index_for_x(line.width), 0);
        assert_eq!(line.x_for_index(text.len()), glyphs[3].position.x);
        // A Latin line is handed as it always was.
        let latin_runs = [gpui::TextRun {
            len: 3,
            font: gpui::font("IBM Plex Sans"),
            ..Default::default()
        }];
        let latin = window_text_system.shape_line("abc".into(), gpui::px(14.), &latin_runs, None);
        assert!(!latin.has_right_to_left());
        Ok(())
    }

    /// A line said to read left to right (code, 0084) is laid out so whatever
    /// its first strong character: cosmic-text, which takes a paragraph's
    /// direction from that alone, is handed a mark of the direction before
    /// it, whose glyph gpui leaves out; and one said to read right to left
    /// is too.
    #[test]
    fn a_line_reads_in_the_direction_it_is_said_to() -> Result<()> {
        let text_system = Arc::new(gpui::TextSystem::new(Arc::new(text_system()?)));
        let window_text_system = gpui::WindowTextSystem::new(text_system);
        let shape = |direction, text: &str| {
            let runs = [gpui::TextRun {
                len: text.len(),
                font: gpui::font("IBM Plex Sans"),
                ..Default::default()
            }];
            window_text_system.shape_line_in(
                text.to_string().into(),
                gpui::px(14.),
                &runs,
                None,
                direction,
            )
        };
        let indices = |line: &gpui::ShapedLine| -> Vec<usize> {
            line.runs
                .iter()
                .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.index))
                .collect()
        };
        let drawn_in_order = |line: &gpui::ShapedLine| {
            line.runs
                .iter()
                .flat_map(|run| run.glyphs.iter())
                .collect::<Vec<_>>()
                .windows(2)
                .all(|pair| pair[0].position.x <= pair[1].position.x)
        };
        // "// אבג x": a comment in Hebrew. By its first strong letter it
        // reads right to left, "//" at its right end.
        let text = "// \u{5d0}\u{5d1}\u{5d2} x";
        let auto = shape(gpui::TextDirection::Auto, text);
        assert!(auto.is_right_to_left());
        assert_eq!(indices(&auto), [10, 9, 7, 5, 3, 2, 1, 0]);
        // Said left to right: "// " on the left, "גבא" drawn reversed after
        // it, then " x"; nothing of the mark, the line starting at 0.
        let code = shape(gpui::TextDirection::LeftToRight, text);
        assert!(!code.is_right_to_left());
        assert!(drawn_in_order(&code));
        assert_eq!(indices(&code), [0, 1, 2, 7, 5, 3, 9, 10]);
        assert_eq!(code.len(), text.len());
        assert_eq!(
            code.runs
                .first()
                .and_then(|run| run.glyphs.first())
                .map(|glyph| glyph.position.x),
            Some(gpui::px(0.))
        );
        assert!((code.width - auto.width).abs() < gpui::px(0.5));
        assert_eq!(code.x_for_index(0), gpui::px(0.));
        assert_eq!(code.x_for_index(text.len()), code.width);
        assert_eq!(code.closest_index_for_x(gpui::px(0.)), 0);
        // "abc אבג" said right to left: the Hebrew word at the right, read
        // from there, "abc" at the left.
        let text = "abc \u{5d0}\u{5d1}\u{5d2}";
        let rtl = shape(gpui::TextDirection::RightToLeft, text);
        assert!(rtl.is_right_to_left());
        assert!(drawn_in_order(&rtl));
        assert_eq!(indices(&rtl), [8, 6, 4, 3, 0, 1, 2]);
        let first = |line: &gpui::ShapedLine, k: usize| {
            line.runs
                .iter()
                .flat_map(|run| run.glyphs.iter())
                .nth(k)
                .map(|glyph| glyph.position.x)
        };
        // From its left (cosmic-text places a line read right to left from
        // its right end, a few millionths of a pixel off).
        assert!(first(&rtl, 0).is_some_and(|x| x.abs() < gpui::px(0.01)));
        // Its start where "abc" starts, the turn to it from the Hebrew.
        assert_eq!(Some(rtl.x_for_index(0)), first(&rtl, 4));
        // A Latin line said left to right is the line it always was.
        let latin = shape(gpui::TextDirection::LeftToRight, "abc");
        let before = shape(gpui::TextDirection::Auto, "abc");
        assert!(!latin.has_right_to_left());
        assert_eq!(latin.width, before.width);
        assert_eq!(indices(&latin), [0, 1, 2]);
        Ok(())
    }

    /// A bidirectional mark keeps the span it is in: the one set where a
    /// paragraph starts moves no letter after it to another font.
    #[test]
    fn a_bidi_mark_keeps_the_span_it_is_in() {
        let primary = fid(0);
        let fb = chain(&[1, 2]);
        // The first fallback draws Hebrew, the second Hebrew and the marks.
        let covers = |id: FontId, ch: char| match id.0 {
            0 => ch.is_ascii(),
            1 => ('\u{5d0}'..='\u{5ea}').contains(&ch),
            _ => ('\u{5d0}'..='\u{5ea}').contains(&ch) || is_bidi_mark(ch),
        };
        let marked = "\u{200e}\u{5d0}\u{5d1}";
        let spans = compute_run_spans(marked, 0, marked.len(), primary, &fb, &covers);
        assert_eq!(
            spans.as_slice(),
            &[span(0, 3, None, primary), span(3, 7, Some(0), fid(1))]
        );
        // Between two Hebrew letters, it stays with them.
        let text = "\u{5d0}\u{200f}\u{5d1}";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        assert_eq!(spans.as_slice(), &[span(0, text.len(), Some(0), fid(1))]);
    }

    #[test]
    fn paragraph_separator_detection() {
        for separator in SEPARATORS {
            assert!(is_paragraph_separator(*separator), "{separator:?}");
            assert!(contains_paragraph_separator(&format!("a{separator}b")));
        }

        for text in [
            "",
            "plain ascii",
            "\u{05d0}",
            "tab\there",
            "emoji \u{1f600}",
        ] {
            assert!(!contains_paragraph_separator(text), "{text:?}");
        }
    }

    #[test]
    fn font_runs_are_clipped_to_segment() {
        let runs = [
            FontRun {
                len: 3,
                font_id: fid(1),
                position: Default::default(),
            },
            FontRun {
                len: 4,
                font_id: fid(2),
                position: Default::default(),
            },
        ];

        assert_eq!(clip_font_runs(&runs, 0..7).as_slice(), &runs);
        assert_eq!(
            clip_font_runs(&runs, 2..5).as_slice(),
            &[
                FontRun {
                    len: 1,
                    font_id: fid(1),
                    position: Default::default(),
                },
                FontRun {
                    len: 2,
                    font_id: fid(2),
                    position: Default::default(),
                },
            ]
        );
        assert_eq!(
            clip_font_runs(&runs, 3..7).as_slice(),
            &[FontRun {
                len: 4,
                font_id: fid(2),
                position: Default::default(),
            }]
        );
        assert!(clip_font_runs(&runs, 5..5).is_empty());
    }

    #[test]
    fn primary_wins_over_current_fallback_when_primary_covers() {
        let primary = fid(0);
        let fb = chain(&[1, 2]);
        let covers = |id: FontId, _: char| id == fid(0) || id == fid(1);
        assert_eq!(
            pick_covering_slot('a', Some(0), primary, &fb, &covers),
            None
        );
    }

    #[test]
    fn primary_preferred_over_fallback_when_both_cover() {
        let primary = fid(0);
        let fb = chain(&[1]);
        let covers = |_: FontId, _: char| true;
        assert_eq!(pick_covering_slot('a', None, primary, &fb, &covers), None);
    }

    #[test]
    fn falls_through_chain_in_order() {
        let primary = fid(0);
        let fb = chain(&[1, 2, 3]);
        // only fallback 2 at index 1 covers.
        let covers = |id: FontId, _: char| id == fid(2);
        assert_eq!(
            pick_covering_slot('字', None, primary, &fb, &covers),
            Some(1)
        );
    }

    #[test]
    fn no_coverage_returns_primary() {
        let primary = fid(0);
        let fb = chain(&[1, 2]);
        let covers = |_: FontId, _: char| false;
        // nothing covers. return `None` so the `cosmic-text` built in script
        // fallback can take over during shaping.
        assert_eq!(
            pick_covering_slot('\u{1F600}', Some(1), primary, &fb, &covers),
            None
        );
    }

    #[test]
    fn empty_chain_always_returns_primary() {
        let primary = fid(0);
        let fb: SmallVec<[(FontId, SharedString); 4]> = SmallVec::new();
        let covers = |_: FontId, _: char| false;
        assert_eq!(pick_covering_slot('a', None, primary, &fb, &covers), None);
    }

    #[test]
    fn slot_font_id_resolution() {
        let primary = fid(7);
        let fb = chain(&[10, 20]);
        assert_eq!(slot_font_id(None, primary, &fb), fid(7));
        assert_eq!(slot_font_id(Some(0), primary, &fb), fid(10));
        assert_eq!(slot_font_id(Some(1), primary, &fb), fid(20));
    }

    #[test]
    fn run_spans_with_no_chain_emit_one_primary_span() {
        let primary = fid(0);
        let fb: SmallVec<[(FontId, SharedString); 4]> = SmallVec::new();
        let covers = |_: FontId, _: char| false;
        let text = "hello";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        assert_eq!(spans.as_slice(), &[span(0, text.len(), None, primary)]);
    }

    #[test]
    fn run_spans_use_byte_offsets_for_multibyte_chars() {
        let primary = fid(0);
        let fb = chain(&[1]);
        // primary covers ascii. fallback covers cjk.
        let covers = |id: FontId, ch: char| {
            if id == primary {
                ch.is_ascii()
            } else {
                !ch.is_ascii()
            }
        };
        let text = "a字b";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        // '字' is 3 bytes so split is at 1 then 4.
        assert_eq!(
            spans.as_slice(),
            &[
                span(0, 1, None, primary),
                span(1, 4, Some(0), fid(1)),
                span(4, 5, None, primary),
            ]
        );
    }

    #[test]
    fn run_spans_respect_run_offset() {
        let primary = fid(0);
        let fb = chain(&[1]);
        let covers = |id: FontId, ch: char| {
            if id == primary {
                ch.is_ascii()
            } else {
                !ch.is_ascii()
            }
        };
        // outer text has a prefix that is not part of this run.
        let text = "xx字y";
        let run_offset = 2;
        let run_len = text.len() - run_offset;
        let spans = compute_run_spans(text, run_offset, run_len, primary, &fb, &covers);
        assert_eq!(
            spans.as_slice(),
            &[span(2, 5, Some(0), fid(1)), span(5, 6, None, primary)]
        );
    }

    #[test]
    fn run_spans_keep_combining_marks_with_base_in_fallback() {
        let primary = fid(0);
        let fb = chain(&[1]);
        // primary covers ascii only. fallback covers the base char.
        // combining mark must stay in the fallback span even when fallback
        // does not advertise coverage of it.
        let covers = |id: FontId, ch: char| {
            if id == primary {
                ch.is_ascii()
            } else {
                ch == '\u{0905}'
            }
        };
        // \u{0905} devanagari short a + \u{0902} candrabindu mark.
        let text = "\u{0905}\u{0902}";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        assert_eq!(spans.as_slice(), &[span(0, text.len(), Some(0), fid(1))]);
    }

    #[test]
    fn run_spans_keep_zwj_inside_emoji_cluster() {
        let primary = fid(0);
        let fb = chain(&[1]);
        // only fallback covers the emoji codepoints. zwj must not split.
        let covers = |id: FontId, ch: char| id == fid(1) && ch != '\u{200D}';
        // family zwj sequence woman zwj girl.
        let text = "\u{1F469}\u{200D}\u{1F467}";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        assert_eq!(spans.as_slice(), &[span(0, text.len(), Some(0), fid(1))]);
    }

    #[test]
    fn run_spans_collapse_adjacent_same_slot() {
        let primary = fid(0);
        let fb = chain(&[1]);
        let covers = |id: FontId, ch: char| {
            if id == primary {
                ch.is_ascii()
            } else {
                !ch.is_ascii()
            }
        };
        let text = "字字字";
        let spans = compute_run_spans(text, 0, text.len(), primary, &fb, &covers);
        assert_eq!(spans.as_slice(), &[span(0, text.len(), Some(0), fid(1))]);
    }

    #[test]
    fn run_spans_empty_run_returns_no_spans() {
        let primary = fid(0);
        let fb = chain(&[1]);
        let covers = |_: FontId, _: char| true;
        let spans = compute_run_spans("anything", 3, 0, primary, &fb, &covers);
        assert!(spans.is_empty());
    }
}
