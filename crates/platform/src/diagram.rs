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
    inspection::{Block, DiagramLook, Picture, Vector},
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
    /// Set where the diagram names its own theme, drawn in it alone:
    /// whether that theme is dark.
    pub dark: Option<bool>,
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
    dark: Option<bool>,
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
                dark,
                ..
            } if width > 0. && height > 0. => Ok(Drawn {
                svg,
                width,
                height,
                dark,
            }),
            Answered { error, .. } => Err(error.unwrap_or_default()),
        };
    }
    Ok(drawn)
}

/// What a diagram is drawn on: white under a light theme of Mermaid's,
/// whose dark words a dark page would swallow, as GitHub shows it; the
/// page itself under its dark theme while the window is dark, and under
/// the window's colors, made for it. A diagram naming its own theme
/// (`dark`, as the helper read it) is drawn on that theme's ground.
fn ground(look: &DiagramLook, dark: Option<bool>) -> Option<[u8; 3]> {
    match dark {
        Some(true) if look.dark => None,
        Some(true) => Some(DARK_GROUND),
        Some(false) => Some(LIGHT_GROUND),
        None if look.own.is_none() && !look.dark => Some(LIGHT_GROUND),
        None => None,
    }
}

/// Mermaid's grounds: its light themes' white, its dark theme's
/// `background`.
const LIGHT_GROUND: [u8; 3] = [0xff, 0xff, 0xff];
const DARK_GROUND: [u8; 3] = [0x33, 0x33, 0x33];

/// Mermaid's configuration for `look`, as a site gives it: its classic
/// light theme (the one GitHub draws), its dark one, or its `base` theme
/// with the window's colors.
fn config(look: &DiagramLook) -> serde_json::Value {
    let Some(colors) = &look.own else {
        return serde_json::json!({ "theme": if look.dark { "dark" } else { "default" } });
    };
    let mut variables = serde_json::Map::new();
    let mut set = |name: String, color: [u8; 3]| {
        let [r, g, b] = color;
        variables.insert(name, format!("#{r:02x}{g:02x}{b:02x}").into());
    };
    let c = colors;
    // Mermaid's names for each, as its `base` theme takes them. What
    // `base` would derive from them, and what it holds fixed for a light
    // page, is named too.
    for (name, color) in [
        ("background", c.ground),
        ("primaryColor", c.surface),
        ("primaryTextColor", c.text),
        ("primaryBorderColor", c.line),
        ("secondaryColor", c.fill),
        ("secondaryTextColor", c.text),
        ("secondaryBorderColor", c.line),
        ("tertiaryColor", c.fill),
        ("tertiaryTextColor", c.text),
        ("tertiaryBorderColor", c.line),
        ("lineColor", c.line),
        ("arrowheadColor", c.line),
        ("textColor", c.text),
        ("mainBkg", c.surface),
        ("nodeBorder", c.line),
        ("nodeTextColor", c.text),
        ("clusterBkg", c.fill),
        ("clusterBorder", c.line),
        ("titleColor", c.text),
        ("edgeLabelBackground", c.ground),
        ("noteBkgColor", c.note),
        ("noteBorderColor", c.line),
        ("noteTextColor", c.text),
        ("actorBkg", c.surface),
        ("actorBorder", c.line),
        ("actorTextColor", c.text),
        ("actorLineColor", c.muted),
        ("labelBoxBkgColor", c.surface),
        ("labelBoxBorderColor", c.line),
        ("labelTextColor", c.text),
        ("loopTextColor", c.text),
        ("signalColor", c.line),
        ("signalTextColor", c.text),
        ("activationBkgColor", c.fill),
        ("activationBorderColor", c.line),
        ("sequenceNumberColor", c.ground),
        ("labelColor", c.text),
        ("attributeBackgroundColorOdd", c.surface),
        ("attributeBackgroundColorEven", c.fill),
        ("pieTitleTextColor", c.text),
        ("pieSectionTextColor", c.text),
        ("pieLegendTextColor", c.text),
        ("pieStrokeColor", c.line),
        ("pieOuterStrokeColor", c.line),
        ("commitLabelColor", c.text),
        ("commitLabelBackground", c.surface),
        ("taskBkgColor", c.surface),
        ("taskBorderColor", c.line),
        ("taskTextColor", c.text),
        ("taskTextOutsideColor", c.text),
        ("taskTextLightColor", c.text),
        ("taskTextDarkColor", c.text),
        ("taskTextClickableColor", c.link),
        ("activeTaskBkgColor", c.active),
        ("activeTaskBorderColor", c.accent),
        ("doneTaskBkgColor", c.fill),
        ("doneTaskBorderColor", c.line),
        ("critBkgColor", c.critical),
        ("critBorderColor", c.critical_line),
        ("excludeBkgColor", c.fill),
        ("gridColor", c.muted),
        ("sectionBkgColor", c.fill),
        ("sectionBkgColor2", c.surface),
        ("altSectionBkgColor", c.ground),
        ("todayLineColor", c.accent),
        ("vertLineColor", c.accent),
        ("archEdgeColor", c.line),
        ("archGroupBorderColor", c.line),
    ] {
        set(name.to_owned(), color);
    }
    // What tells parts apart by color is named one by one: `base` would
    // turn `primaryColor`'s hue, which a gray has none of.
    let palette = |k: usize| c.palette[k % c.palette.len()];
    for k in 0..12 {
        set(format!("pie{}", k + 1), palette(k));
        set(format!("cScale{k}"), palette(k));
        set(
            format!("cScaleLabel{k}"),
            c.on_palette[k % c.on_palette.len()],
        );
    }
    for k in 0..8 {
        set(format!("fillType{k}"), palette(k));
        set(format!("venn{}", k + 1), palette(k));
        set(format!("git{k}"), c.lanes[k]);
        // A branch's name is drawn on its color: in that color's ink, the
        // lanes being the tags' colors (`Theme::lanes`).
        set(format!("gitBranchLabel{k}"), c.on_palette[k]);
    }
    variables.insert("darkMode".to_owned(), look.dark.into());
    serde_json::json!({ "theme": "base", "themeVariables": variables })
}

/// What a page's `n`th diagram opens as (`Block::opens`, ADR-167): the
/// member its provider writes out by drawing it alone (`standalone`).
pub fn target(n: usize) -> String {
    format!("{TARGET}{n}")
}

/// Which of a page's diagrams `target` names, if it names one.
pub fn numbered(target: &str) -> Option<usize> {
    target.strip_prefix(TARGET)?.parse().ok()
}

const TARGET: &str = "diagram:";

/// `source` drawn alone, colored as `look` says, as a file of its own
/// holds it: on the ground it is shown on in its page, so a viewer shows
/// it as the page does.
pub fn standalone(
    source: &str,
    look: &DiagramLook,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<u8>> {
    let drawn = mermaid(&[source], look, cancel)?
        .pop()
        .unwrap_or_else(|| Err(String::new()))
        .map_err(|error| anyhow::Error::from(failed(&error)))?;
    Ok(grounded(drawn.svg, ground(look, drawn.dark)).into_bytes())
}

/// `svg` painted on `ground` first, where it has one: a file of its own
/// holds the ground the page drew it on.
fn grounded(mut svg: String, ground: Option<[u8; 3]>) -> String {
    let Some([r, g, b]) = ground else {
        return svg;
    };
    let Some((start, open)) = svg
        .find("<svg")
        .and_then(|at| Some((at, at + svg[at..].find('>')? + 1)))
    else {
        return svg;
    };
    // Where the picture is: its view box, which need not start at the
    // origin (a title above it, a history's labels left of it).
    let (x, y, width, height) = view_box(&svg[start..open]).map_or_else(
        || ("0".into(), "0".into(), "100%".into(), "100%".into()),
        |[x, y, width, height]| {
            (
                x.to_string(),
                y.to_string(),
                width.to_string(),
                height.to_string(),
            )
        },
    );
    svg.insert_str(
        open,
        &format!(
            r##"<rect x="{x}" y="{y}" width="{width}" height="{height}" fill="#{r:02x}{g:02x}{b:02x}"/>"##
        ),
    );
    svg
}

/// The `viewBox` an SVG's root tag names, if it names four numbers.
fn view_box(root: &str) -> Option<[f64; 4]> {
    let at = root.find("viewBox=")? + "viewBox=".len();
    let quote = root[at..]
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\''))?;
    let value = &root[at + 1..];
    let value = &value[..value.find(quote)?];
    let mut numbers = value
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<f64>);
    let mut four = [0.; 4];
    for slot in &mut four {
        *slot = numbers.next()?.ok()?;
    }
    (numbers.next().is_none() && four.iter().all(|n| n.is_finite())).then_some(four)
}

/// A diagram drawn, as an SVG file holds it: on the ground it is shown on.
pub fn as_svg(vector: &Vector) -> anyhow::Result<Vec<u8>> {
    let svg = std::str::from_utf8(&vector.svg)?.to_owned();
    Ok(grounded(svg, vector.ground).into_bytes())
}

/// A diagram drawn, as a PNG file holds it: `scale` pixels to its point,
/// on the ground it is shown on (clear where it has none).
pub fn as_png(vector: &Vector, scale: f32) -> anyhow::Result<Vec<u8>> {
    let image = crate::inspection::vector(vector, scale)?;
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&image.rgba)?;
    }
    Ok(bytes)
}

/// Why a diagram is not drawn, as one line under its code: the first line
/// the helper wrote of it (Mermaid's parser says where, then quotes the
/// line), cut at a length a line holds.
fn reason(said: &str) -> String {
    const LONGEST: usize = 200;
    let line = said
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    match line.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

/// Why a diagram is not drawn, as the helper `said` it.
pub fn failed(said: &str) -> skwir_core::words::Words {
    skwir_core::words!(
        diagram_failed = "The diagram cannot be drawn: { $said }",
        said = said,
        note = "said: what the diagram helper wrote of why (often the diagram's mistake), as it wrote it."
    )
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
    anyhow::ensure!(finished.status.success(), failed(finished.stderr.trim()));
    Ok(serde_json::from_slice(&finished.stdout)?)
}

/// What tells one SVG from another, for a view to keep its raster by.
fn id_of(svg: &[u8], ground: Option<[u8; 3]>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut hasher);
    ground.hash(&mut hasher);
    hasher.finish()
}

/// What a screen reader names a diagram by, as its source says it
/// (Mermaid's `accTitle`, else its `accDescr`, on one line or in braces,
/// else the title its front matter gives, which Mermaid draws): empty
/// where it says none, the UI then naming it a diagram.
pub fn named(source: &str) -> String {
    let mut description = None;
    let mut lines = source.lines();
    let mut title = None;
    if lines
        .clone()
        .next()
        .is_some_and(|line| line.trim() == "---")
    {
        lines.next();
        for line in lines.by_ref() {
            let line = line.trim();
            if line == "---" {
                break;
            }
            if let Some(said) = line.strip_prefix("title:") {
                let said = said.trim().trim_matches(['"', '\'']).trim();
                title = (!said.is_empty()).then(|| said.to_owned());
            }
        }
    }
    while let Some(line) = lines.next() {
        let line = line.trim();
        if let Some(title) = after(line, "accTitle")
            .and_then(|rest| rest.strip_prefix(':'))
            .map(str::trim)
            .filter(|title| !title.is_empty())
        {
            return title.to_owned();
        }
        let Some(rest) = after(line, "accDescr") else {
            continue;
        };
        if description.is_some() {
            continue;
        }
        if let Some(one) = rest.strip_prefix(':') {
            description = Some(one.trim().to_owned());
        } else if let Some(open) = rest.strip_prefix('{') {
            let mut said: Vec<&str> = Vec::new();
            let mut rest = Some(open);
            while let Some(part) = rest {
                if let Some((before, _)) = part.split_once('}') {
                    said.push(before.trim());
                    break;
                }
                said.push(part.trim());
                rest = lines.next();
            }
            description = Some(
                said.into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
    }
    description.or(title).unwrap_or_default()
}

/// What follows `key` at the start of `line`, its spaces left out.
fn after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key).map(str::trim_start)
}

/// Whether `path` is named as a file holding one Mermaid diagram: `.mmd`
/// or `.mermaid`, as Mermaid's own tools and GitHub name them. The type
/// database has no type for either (shared-mime-info 2.4), so the name is
/// all there is to go by, as for G-code (the models plugin).
pub fn is_named(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("mmd") || extension.eq_ignore_ascii_case("mermaid")
        })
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
    let drawn = match mermaid(&sources, look, cancel) {
        Ok(drawn) => drawn,
        Err(error) => {
            tracing::debug!("diagrams left as code: {error:#}");
            return;
        }
    };
    for (n, (k, drawn)) in at.into_iter().zip(drawn).enumerate() {
        let drawn = match drawn {
            Ok(drawn) => drawn,
            Err(error) => {
                tracing::debug!("a diagram left as code: {error}");
                blocks[k].not_drawn = Some(reason(&error));
                continue;
            }
        };
        let block = &mut blocks[k];
        let ground = ground(look, drawn.dark);
        let svg: Arc<[u8]> = Arc::from(drawn.svg.into_bytes());
        let written: Arc<str> = Arc::from(std::mem::take(&mut block.text));
        block.runs.clear();
        block.code = false;
        block.language = None;
        let named = named(&written);
        let vector = Vector {
            id: id_of(&svg, ground),
            svg,
            width: drawn.width,
            height: drawn.height,
            ground,
            written,
        };
        block.set_picture(Some(Picture::Vector(vector)), &named);
        // Looked at alone, the provider drawing it again (ADR-167).
        block.opens = Some(target(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::inspection::DiagramColors;

    /// A diagram is named by its title, else its description, as its
    /// source says them; one saying neither is named by the UI.
    #[test]
    fn a_diagram_is_named_as_its_source_says() {
        assert_eq!(
            named("flowchart LR\n  accTitle: Opening a folder\n  accDescr: How\n  A --> B"),
            "Opening a folder"
        );
        assert_eq!(
            named("pie\n accDescr: Where the space goes\n \"a\": 1"),
            "Where the space goes"
        );
        assert_eq!(
            named("flowchart LR\naccDescr {\n  What a listing\n  goes through\n}\nA --> B"),
            "What a listing goes through"
        );
        assert_eq!(
            named("flowchart LR\naccDescr { On one line }\nA --> B"),
            "On one line"
        );
        assert_eq!(named("flowchart LR\n  A --> B"), "");
        let titled = "---\ntitle: \"Where it goes\"\n---\nflowchart LR\n  A --> B";
        assert_eq!(named(titled), "Where it goes");
        assert_eq!(
            named("---\ntitle: T\n---\nflowchart LR\naccTitle: Own\nA --> B"),
            "Own"
        );
    }

    fn own(dark: bool) -> DiagramLook {
        let gray = |v: u8| [v, v, v];
        DiagramLook {
            dark,
            own: Some(DiagramColors {
                ground: gray(30),
                surface: gray(40),
                fill: gray(36),
                line: gray(150),
                text: gray(230),
                muted: gray(80),
                accent: [0x4c, 0x8d, 0xff],
                link: [0x80, 0xb0, 0xff],
                note: [60, 55, 30],
                active: [40, 55, 85],
                critical: [80, 35, 35],
                critical_line: [220, 60, 60],
                palette: std::array::from_fn(|k| [20 * k as u8, 100, 200 - 20 * k as u8]),
                on_palette: [gray(255); 8],
                lanes: std::array::from_fn(|k| [200 - 20 * k as u8, 20 * k as u8, 120]),
            }),
        }
    }

    /// A ground covers the picture where its view box is, which need not
    /// start at the origin (a title above, a history's labels at its left).
    #[test]
    fn a_ground_covers_the_view_box() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-91.72 -21.5 299.72 260.8"><g/></svg>"#;
        let drawn = grounded(svg.to_owned(), Some([0x33, 0x33, 0x33]));
        assert!(
            drawn.contains(
                r##"<rect x="-91.72" y="-21.5" width="299.72" height="260.8" fill="#333333"/>"##
            ),
            "{drawn}"
        );
        // Without a view box, the whole viewport.
        let drawn = grounded(
            r#"<svg width="10" height="10"><g/></svg>"#.to_owned(),
            Some([255, 255, 255]),
        );
        assert!(
            drawn.contains(r#"x="0" y="0" width="100%" height="100%""#),
            "{drawn}"
        );
        assert_eq!(
            view_box(r"<svg viewBox='0 -50 399.6 114'>"),
            Some([0., -50., 399.6, 114.])
        );
        assert_eq!(view_box(r#"<svg viewBox="0 0 1">"#), None);
        assert_eq!(grounded(svg.to_owned(), None), svg);
    }

    /// A light theme's ground is white, a dark one's the page while the
    /// window is dark: the site's, or the one the diagram names.
    #[test]
    fn a_diagram_is_drawn_on_the_ground_of_its_theme() {
        let mermaid = |dark| DiagramLook { dark, own: None };
        assert_eq!(ground(&mermaid(false), None), Some(LIGHT_GROUND));
        assert_eq!(ground(&mermaid(true), None), None);
        assert_eq!(ground(&own(true), None), None);
        // A theme of the author's, whatever the reader chose.
        assert_eq!(ground(&mermaid(true), Some(false)), Some(LIGHT_GROUND));
        assert_eq!(ground(&own(true), Some(false)), Some(LIGHT_GROUND));
        assert_eq!(ground(&mermaid(false), Some(true)), Some(DARK_GROUND));
        assert_eq!(ground(&mermaid(true), Some(true)), None);
    }

    /// Parts told apart by color are apart in the window's colors: `base`
    /// would turn a gray's hue, which changes nothing.
    #[test]
    fn the_window_s_colors_tell_parts_apart() {
        let config = config(&own(true));
        let named = |name: &str| config["themeVariables"][name].as_str().unwrap().to_owned();
        assert_eq!(config["theme"], "base");
        assert_ne!(named("pie2"), named("pie3"));
        assert_ne!(named("git0"), named("git1"));
        assert_ne!(named("cScale1"), named("cScale2"));
        assert_eq!(named("arrowheadColor"), named("lineColor"));
        // A branch's name in the ink of the color it is drawn on.
        assert_eq!(named("gitBranchLabel2"), "#ffffff");
        assert_eq!(config["themeVariables"]["darkMode"], true);
        let mermaid = |dark| super::config(&DiagramLook { dark, own: None });
        assert_eq!(mermaid(false)["theme"], "default");
        assert_eq!(mermaid(true)["theme"], "dark");
    }
}
