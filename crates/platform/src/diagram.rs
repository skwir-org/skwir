//! Mermaid diagrams, laid out by `skwir-mermaid-worker` in a process of its
//! own: the layout engine is large, and skwir carries it only where the
//! helper is installed. A page's diagrams go in one batch, with the font
//! their words are set in: each word is measured in it and comes back as
//! its outlines, so a box holds its words whatever fonts draw the page.
//! Each comes back as SVG made for resvg, kept as such in its block
//! (`inspection::Picture::Vector`) and drawn at the scale it is shown at.
//! Colored as the reader chose (`inspection::DiagramLook`): Mermaid's
//! theme for the window's look, the light one on white as GitHub shows
//! it, or the window's own colors; what the author asks comes first.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use skwir_core::{
    CancelToken,
    inspection::{Block, DiagramColors, DiagramLook, Picture, Vector},
};

use crate::inspection::limits;

/// A diagram's source handed over at most; the helper refuses more.
pub const SOURCE: usize = 64 * 1024;
/// Diagrams a page draws at most; past them each stays its source.
pub const DIAGRAMS: usize = 512;
/// What the helper reads of a batch at most (`skwir-mermaid-worker`'s
/// `INPUT`): its JSON, as it is handed over.
const INPUT: usize = 4 * 1024 * 1024;
/// Font files handed over at most (the helper's `FONTS`).
const FONTS: usize = 64;
/// Their bytes together at most: merman's own bound
/// (`NativeFontLimits::max_bytes`), past which it reads none of them.
const FONT_BYTES: u64 = 64 * 1024 * 1024;
/// The family a diagram's words are set in: Skwir's own (ADR-118), which
/// its packages carry, so a diagram looks alike everywhere.
const FAMILY: &str = "Inter";
/// The language a code block names for a diagram.
pub const LANGUAGE: &str = "mermaid";

/// The helper. Plugins that require it name this, not the literals.
pub const WORKER: crate::process::Worker = crate::process::Worker {
    variable: "SKWIR_MERMAID_WORKER",
    executable: "skwir-mermaid-worker",
};

/// Where the helper is, if it is.
pub fn worker_path() -> Option<PathBuf> {
    WORKER.find()
}

/// A diagram drawn: an SVG of outlines, and its size in CSS pixels.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub svg: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Serialize)]
struct Asked<'a> {
    source: &'a str,
}

#[derive(Deserialize)]
struct Answer {
    diagrams: Vec<Answered>,
}

#[derive(Deserialize)]
struct Answered {
    svg: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    error: Option<String>,
}

/// Each of `sources` drawn, in order, or why it is not: too long, past the
/// batch's bounds, or what the helper says of it (often the diagram's
/// mistake). An error when the helper is missing or fails as a whole.
pub fn mermaid(
    sources: &[&str],
    look: &DiagramLook,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<Result<Drawn, String>>> {
    let mut drawn: Vec<Result<Drawn, String>> = sources
        .iter()
        .map(|_| Err(too_long().to_string()))
        .collect();
    let fonts = Faces::of(sources);
    let config = config(look);
    let asked = batch(sources, fonts.json_len()? + config.to_string().len())?;
    if asked.is_empty() {
        return Ok(drawn);
    }
    let worker = WORKER.require(match crate::packaged::install(WORKER.executable) {
        crate::packaged::Install::NixFlag(flag) => skwir_core::words!(
            diagram_install_nix = "Turn on { $flag } in Skwir's Nix package to draw diagrams",
            flag = flag,
            note = "What to do to see a document's Mermaid diagrams drawn, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the diagram helper (withMermaid), a name kept as written."
        ),
        crate::packaged::Install::Package(name) | crate::packaged::Install::Program(name) => {
            skwir_core::words!(
                diagram_install = "Install { $program } to draw diagrams",
                program = name,
                note = "What to do to see a document's Mermaid diagrams drawn. program: what to install, the package holding the diagram helper (skwir-documents), or the helper's own name (skwir-mermaid-worker) where no package does."
            )
        }
    })?;
    let batch: Vec<&str> = asked.iter().map(|&k| sources[k]).collect();
    let answer = drawn_by(&worker, &fonts, &config, &batch, cancel)
        .map_err(|error| crate::process::explain(&worker, cancel, error))?;
    anyhow::ensure!(
        answer.diagrams.len() == asked.len(),
        "The diagrams came back {} for {}",
        answer.diagrams.len(),
        asked.len()
    );
    for (answered, k) in answer.diagrams.into_iter().zip(asked) {
        drawn[k] = match answered {
            Answered {
                svg: Some(svg),
                width: Some(width),
                height: Some(height),
                ..
            } if width > 0. && height > 0. => Ok(Drawn { svg, width, height }),
            Answered { error, .. } => Err(error.unwrap_or_default()),
        };
    }
    Ok(drawn)
}

/// What a diagram is drawn on: white under Mermaid's light theme, whose
/// dark words a dark page would swallow, as GitHub shows it; the page
/// itself under its dark theme and the window's colors, made for it.
fn ground(look: &DiagramLook) -> Option<[u8; 3]> {
    (look.own.is_none() && !look.dark).then_some([255, 255, 255])
}

/// Mermaid's configuration for `look`, as a site gives it: its classic
/// light theme (the one GitHub draws), its dark one, or its `base` theme
/// with the window's colors.
fn config(look: &DiagramLook) -> serde_json::Value {
    let Some(colors) = &look.own else {
        return serde_json::json!({ "theme": if look.dark { "dark" } else { "default" } });
    };
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let DiagramColors {
        ground,
        surface,
        fill,
        line,
        text,
        muted,
        accent,
        note,
    } = colors.clone();
    let (ground, surface, fill, line, text, muted, accent, note) = (
        hex(ground),
        hex(surface),
        hex(fill),
        hex(line),
        hex(text),
        hex(muted),
        hex(accent),
        hex(note),
    );
    // Mermaid's names for each, as its `base` theme takes them.
    let variables: serde_json::Map<String, serde_json::Value> = [
        ("background", &ground),
        ("primaryColor", &surface),
        ("primaryTextColor", &text),
        ("primaryBorderColor", &line),
        ("secondaryColor", &fill),
        ("secondaryTextColor", &text),
        ("secondaryBorderColor", &line),
        ("tertiaryColor", &fill),
        ("tertiaryTextColor", &text),
        ("tertiaryBorderColor", &line),
        ("lineColor", &line),
        ("textColor", &text),
        ("mainBkg", &surface),
        ("nodeBorder", &line),
        ("nodeTextColor", &text),
        ("clusterBkg", &fill),
        ("clusterBorder", &line),
        ("titleColor", &text),
        ("edgeLabelBackground", &ground),
        ("noteBkgColor", &note),
        ("noteBorderColor", &line),
        ("noteTextColor", &text),
        ("actorBkg", &surface),
        ("actorBorder", &line),
        ("actorTextColor", &text),
        ("actorLineColor", &muted),
        ("labelBoxBkgColor", &surface),
        ("labelBoxBorderColor", &line),
        ("labelTextColor", &text),
        ("loopTextColor", &text),
        ("signalColor", &text),
        ("signalTextColor", &text),
        ("activationBkgColor", &fill),
        ("activationBorderColor", &line),
        ("sequenceNumberColor", &ground),
        ("labelColor", &text),
        ("attributeBackgroundColorOdd", &surface),
        ("attributeBackgroundColorEven", &fill),
        ("pie1", &accent),
        ("pieTitleTextColor", &text),
        ("pieSectionTextColor", &text),
        ("pieLegendTextColor", &text),
        ("pieStrokeColor", &line),
        ("pieOuterStrokeColor", &line),
        ("git0", &accent),
        ("commitLabelColor", &text),
        ("commitLabelBackground", &surface),
        ("taskBkgColor", &surface),
        ("taskBorderColor", &line),
        ("taskTextColor", &text),
        ("taskTextOutsideColor", &text),
        ("activeTaskBkgColor", &accent),
        ("activeTaskBorderColor", &line),
        ("gridColor", &muted),
        ("sectionBkgColor", &fill),
        ("altSectionBkgColor", &ground),
        ("todayLineColor", &accent),
    ]
    .into_iter()
    .map(|(name, color)| (name.to_owned(), serde_json::Value::from(color.as_str())))
    .chain([("darkMode".to_owned(), serde_json::Value::from(look.dark))])
    .collect();
    serde_json::json!({ "theme": "base", "themeVariables": variables })
}

fn too_long() -> skwir_core::words::Words {
    skwir_core::words!(
        diagram_too_long = "The diagram is too long to draw",
        note =
            "Why a Mermaid diagram in a document is shown as its text: it is longer than is drawn."
    )
}

/// Which of `sources` a batch asks for, within its bounds: measured as the
/// helper reads it, its fonts' JSON (`fonts`, in bytes), each diagram's
/// and a comma between, within its input. One that does not fit is left
/// out, and those after it still asked.
fn batch(sources: &[&str], fonts: usize) -> anyhow::Result<Vec<usize>> {
    let mut asked = Vec::new();
    let mut size = r#"{"diagrams":[]}"#.len() + fonts;
    for (k, source) in sources.iter().enumerate().take(DIAGRAMS) {
        if source.len() > SOURCE {
            continue;
        }
        let json = serde_json::to_string(&Asked { source })?.len() + 1;
        if size + json <= INPUT {
            size += json;
            asked.push(k);
        }
    }
    Ok(asked)
}

/// The fonts a batch's words are set in, by their files: the family's,
/// and those drawing what it does not. Their real paths: the helper reads
/// no link, and reads them where it runs isolated at those paths.
#[derive(Debug, Default, Serialize)]
struct Faces {
    family: String,
    fonts: Vec<PathBuf>,
    fallbacks: Vec<PathBuf>,
}

impl Faces {
    /// Skwir's own family, as its package carries it, else as the system
    /// has it, else the system's sans-serif; then the fonts drawing the
    /// characters `sources` write that are not ASCII, within `FONTS` files
    /// and `FONT_BYTES` (merman's own bound, past which it reads none):
    /// the family's files first, then the fallbacks smallest first, one
    /// that would cross it left out: the words of its script are drawn as
    /// boxes. A path not in UTF-8 is left out, as the helper is named its
    /// fonts in JSON. Without fontconfig (macOS,
    /// Windows) no fallback is named: what the family does not draw is
    /// left out of the outlines there, until the helper ships there
    /// (`docs/PORTING.md`).
    fn of(sources: &[&str]) -> Faces {
        let system = crate::system_fonts::system();
        let paths = |read: &crate::system_fonts::Read| -> Vec<PathBuf> {
            read.faces
                .iter()
                .filter_map(|&id| match &read.db.face(id)?.source {
                    resvg::usvg::fontdb::Source::File(path)
                    | resvg::usvg::fontdb::Source::SharedFile(path, _) => Some(path.clone()),
                    resvg::usvg::fontdb::Source::Binary(_) => None,
                })
                .collect()
        };
        let mut family = FAMILY.to_owned();
        let mut files = crate::fonts::bundled_files(&[FAMILY]);
        if files.is_empty() {
            files = paths(&system.families(&[FAMILY]));
        }
        if files.is_empty() {
            family = crate::fonts::unalias("sans-serif");
            files = paths(&system.families(&[&family]));
        }
        let others: BTreeSet<char> = sources
            .iter()
            .flat_map(|source| source.chars())
            .filter(|c| !c.is_ascii())
            .collect();
        let mut fallbacks = if others.is_empty() {
            Vec::new()
        } else {
            let others: Vec<char> = others.into_iter().collect();
            paths(&system.covering(&others))
        };
        // Smallest first: as many scripts as fit the budget.
        fallbacks.sort_by_cached_key(|path| std::fs::metadata(path).map_or(u64::MAX, |m| m.len()));
        let mut seen = BTreeSet::new();
        let mut bytes = 0u64;
        let mut within = |paths: Vec<PathBuf>| -> Vec<PathBuf> {
            paths
                .into_iter()
                .filter_map(|path| std::fs::canonicalize(path).ok())
                // The helper is named its fonts in JSON, in UTF-8.
                .filter(|path| path.to_str().is_some())
                .filter(|path| {
                    let size = std::fs::metadata(path).map_or(u64::MAX, |m| m.len());
                    let fits = seen.len() < FONTS
                        && bytes.saturating_add(size) <= FONT_BYTES
                        && seen.insert(path.clone());
                    if fits {
                        bytes += size;
                    }
                    fits
                })
                .collect()
        };
        let fonts = within(files);
        let fallbacks = within(fallbacks);
        Faces {
            family,
            fonts,
            fallbacks,
        }
    }

    /// What its JSON adds to a batch's.
    fn json_len(&self) -> anyhow::Result<usize> {
        Ok(serde_json::to_string(self)?.len())
    }
}

/// [`mermaid`], by the helper at `worker`.
fn drawn_by(
    worker: &Path,
    fonts: &Faces,
    config: &serde_json::Value,
    sources: &[&str],
    cancel: &CancelToken,
) -> anyhow::Result<Answer> {
    #[derive(Serialize)]
    struct Input<'a> {
        #[serde(flatten)]
        fonts: &'a Faces,
        config: &'a serde_json::Value,
        diagrams: Vec<Asked<'a>>,
    }
    let input = serde_json::to_vec(&Input {
        fonts,
        config,
        diagrams: sources.iter().map(|source| Asked { source }).collect(),
    })?;
    // Isolated as the other helpers reading what a file holds are: the
    // diagrams, a page's text, come on its standard input, and it reads
    // nothing else but the fonts named.
    let work = tempfile::tempdir()?;
    let readable: Vec<&Path> = fonts
        .fonts
        .iter()
        .chain(&fonts.fallbacks)
        .map(PathBuf::as_path)
        .collect();
    let mut run = crate::sandbox::fed_reading(
        worker,
        work.path(),
        crate::sandbox::Otherwise::Run,
        &readable,
    )?;
    let finished = crate::process::run_to_exit(
        &mut run.command,
        Some(&input),
        cancel,
        limits::HELPER_TIMEOUT,
    )?;
    anyhow::ensure!(
        finished.status.success(),
        skwir_core::words!(
            diagram_failed = "The diagram cannot be drawn: { $said }",
            said = finished.stderr.trim(),
            note = "said: what the diagram helper wrote of why (often the diagram's mistake), as it wrote it."
        )
    );
    Ok(serde_json::from_slice(&finished.stdout)?)
}

/// What tells one SVG from another, for a view to keep its raster by.
fn id_of(svg: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut hasher);
    hasher.finish()
}

/// Whether `block` is a diagram's source: code in a block that names it.
pub fn is_diagram(block: &Block) -> bool {
    block.code && block.picture.is_none() && block.language.as_deref() == Some(LANGUAGE)
}

/// Draw the diagrams `blocks` hold (`is_diagram`), those of the page kept,
/// in one batch: each drawn becomes its picture, kept as it is drawn
/// (`Picture::Vector`), on `ground`; one that cannot be drawn stays the
/// code it is written in.
pub fn draw(blocks: &mut [Block], look: &DiagramLook, cancel: &CancelToken) {
    let at: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| is_diagram(block))
        .map(|(k, _)| k)
        .take(DIAGRAMS)
        .collect();
    if at.is_empty() || worker_path().is_none() {
        return;
    }
    let sources: Vec<&str> = at.iter().map(|&k| blocks[k].text.as_str()).collect();
    let ground = ground(look);
    let drawn = match mermaid(&sources, look, cancel) {
        Ok(drawn) => drawn,
        Err(error) => {
            tracing::debug!("diagrams left as code: {error:#}");
            return;
        }
    };
    for (k, drawn) in at.into_iter().zip(drawn) {
        let drawn = match drawn {
            Ok(drawn) => drawn,
            Err(error) => {
                tracing::debug!("a diagram left as code: {error}");
                continue;
            }
        };
        let block = &mut blocks[k];
        let svg: Arc<[u8]> = Arc::from(drawn.svg.into_bytes());
        let written: Arc<str> = Arc::from(std::mem::take(&mut block.text));
        block.runs.clear();
        block.code = false;
        block.language = None;
        let vector = Vector {
            id: id_of(&svg),
            svg,
            width: drawn.width,
            height: drawn.height,
            ground,
            written,
        };
        block.set_picture(Some(Picture::Vector(vector)), "");
    }
}
