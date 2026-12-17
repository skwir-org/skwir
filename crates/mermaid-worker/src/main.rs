//! Mermaid diagrams laid out as SVG, in a process of its own: the layout
//! engine is large, and skwir pays for it on disk only where this helper
//! is installed. Reads a page's diagrams as JSON on standard input, with
//! the font their words are set in, by its files:
//!
//! ```json
//! {"family": "Inter", "fonts": ["/…/Inter-Regular.ttf"], "fallbacks": ["/…/NotoSansCJK.ttc"],
//!  "config": {"theme": "dark"}, "diagrams": [{"source": "flowchart LR\n A --> B"}]}
//! ```
//!
//! `config` is Mermaid's configuration as a site gives it (its theme, its
//! theme's variables): what a diagram's author asks in it
//! (`%%{init}%%`, `classDef`, `style`) comes first.
//!
//! and writes, for each in order, its drawing or why there is none:
//!
//! ```json
//! {"diagrams": [{"width": 120.5, "height": 40.0, "svg": "<svg…"}, {"error": "…"}]}
//! ```
//!
//! `page` is the color the diagrams are shown on, and `dark` whether the
//! window is: each is drawn on the page, or on the ground of a theme it
//! names where that theme is of the other kind (a light one in a dark
//! window), which it says (`"ground": [255, 255, 255]`). What reads too
//! faintly there, a word, a line, an arrow, is made to read
//! (`legible`).
//!
//! Sizes are in CSS pixels. Each word is measured in the font it is drawn
//! in, then drawn as its outlines: the boxes hold their words whatever
//! fonts the machine drawing it has. `fallbacks` draw what the family
//! does not; a font merman refuses is left out and the others read
//! again. Without fonts (none named, none read), words
//! are measured as Mermaid guesses and left as SVG text.
//! What is drawn is made for resvg: nothing that could read a file or a
//! URL. The answer holds `OUTPUT` at most: a drawing that would take it
//! past is refused, as one past the batch's `DEADLINE` is. A batch it
//! cannot read is an exit status of 1 and a reason on standard error.
//! Pure Rust: no browser, nothing written.
use merman::{OperationControl, RenderOutput, RenderRequest, Renderer, SvgRequest};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod legible;

/// A batch read at most: a page's diagrams.
const INPUT: u64 = 4 * 1024 * 1024;
/// Diagrams drawn at most in a batch; the caller asks no more.
const DIAGRAMS: usize = 512;
/// A diagram's source at most: a diagram is a few lines.
const SOURCE: usize = 64 * 1024;
/// Font files read at most: a family's styles and the fallbacks a page's
/// words need.
const FONTS: usize = 64;
/// How long a batch may take; what is left is refused, and the caller has
/// a deadline of its own.
const DEADLINE: Duration = Duration::from_secs(10);
/// What a batch's answer holds at most, its drawings' JSON together: each
/// that would take it past is refused, the others kept. Well within what
/// the caller reads of a helper's answer (`limits::HELPER_OUTPUT`, 33 MiB).
const OUTPUT: usize = 24 * 1024 * 1024;

#[derive(Deserialize)]
struct Batch {
    /// The family the words are set in, which `fonts` hold.
    #[serde(default)]
    family: Option<String>,
    /// Its files.
    #[serde(default)]
    fonts: Vec<PathBuf>,
    /// The files of the fonts drawing what it does not.
    #[serde(default)]
    fallbacks: Vec<PathBuf>,
    /// Mermaid's configuration, as a site gives it.
    #[serde(default)]
    config: serde_json::Map<String, serde_json::Value>,
    /// The color the diagrams are shown on; without it, they are left as
    /// their theme draws them.
    #[serde(default)]
    page: Option<[u8; 3]>,
    /// Whether the window is dark.
    #[serde(default)]
    dark: bool,
    /// Whether the desktop asks for more contrast: words and lines are
    /// made to read at higher floors (`legible::Floors::MORE`).
    #[serde(default)]
    more: bool,
    /// The time the diagrams are drawn at, in milliseconds since 1970,
    /// and the user's zone's offset from UTC then, in minutes: what a
    /// Gantt chart's today is (its marker, a task with no start). Without
    /// them, the start of 1970 in UTC, as merman's fixed clock has it.
    #[serde(default)]
    now: Option<i64>,
    #[serde(default)]
    offset: Option<i32>,
    diagrams: Vec<Diagram>,
}

#[derive(Deserialize)]
struct Diagram {
    source: String,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Drawn {
    Drawing {
        width: f32,
        height: f32,
        svg: String,
        /// What it is drawn on: the page, or its own theme's ground.
        #[serde(skip_serializing_if = "Option::is_none")]
        ground: Option<[u8; 3]>,
    },
    Refused {
        error: String,
    },
}

fn main() {
    // `--build`, skwir asking which build of it this helper is, when a
    // call of it failed (`platform::process::explain`).
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--build")
    {
        println!("{}", env!("SKWIR_BUILD"));
        return;
    }
    // `--probe`, skwir's settings asking whether this helper works here
    // (`platform::process::probe`): being started at all says its
    // libraries are there.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--probe")
    {
        return;
    }
    if let Err(reason) = run() {
        eprintln!("{reason}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut input = Vec::new();
    std::io::stdin()
        .take(INPUT + 1)
        .read_to_end(&mut input)
        .map_err(|error| format!("reading the diagrams: {error}"))?;
    if input.len() as u64 > INPUT {
        return Err(format!("the diagrams are longer than {INPUT} bytes"));
    }
    let batch: Batch =
        serde_json::from_slice(&input).map_err(|error| format!("reading the diagrams: {error}"))?;
    if batch.diagrams.len() > DIAGRAMS {
        return Err(format!("more than {DIAGRAMS} diagrams"));
    }
    if batch.fonts.len() + batch.fallbacks.len() > FONTS {
        return Err(format!("more than {FONTS} font files"));
    }
    // A diagram the engine fails on is refused alone, the others kept.
    std::panic::set_hook(Box::new(|_| {}));
    let started = Instant::now();
    let fonts = Fonts::read(&batch);
    let mut out = b"{\"diagrams\":[".to_vec();
    for (n, diagram) in batch.diagrams.iter().enumerate() {
        let drawn = if started.elapsed() > DEADLINE {
            Err("the page's diagrams took too long".to_owned())
        } else {
            let left = DEADLINE.saturating_sub(started.elapsed());
            // What a panic leaves of the fonts is a cache of measures, and
            // the next diagram measures again what it lacks.
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                draw(&diagram.source, n, &batch, &fonts, left)
            }))
            .unwrap_or_else(|_| Err("the diagram could not be drawn".to_owned()))
        };
        let drawn = drawn.unwrap_or_else(|error| Drawn::Refused { error });
        let mut item = json(&drawn)?;
        if out.len() + item.len() + 2 > OUTPUT {
            item = json(&Drawn::Refused {
                error: "the page's diagrams are too large to answer".to_owned(),
            })?;
        }
        if n > 0 {
            out.push(b',');
        }
        out.extend_from_slice(&item);
    }
    out.extend_from_slice(b"]}");
    std::io::stdout()
        .lock()
        .write_all(&out)
        .map_err(|error| format!("writing the diagrams: {error}"))
}

fn json(value: &impl Serialize) -> Result<Vec<u8>, String> {
    serde_json::to_vec(value).map_err(|error| error.to_string())
}

/// The fonts a batch's words are measured and drawn in, read once for all
/// its diagrams.
struct Fonts {
    family: Option<String>,
    /// `None` where none could be read: words are measured as Mermaid
    /// guesses, and left as text.
    context: Option<merman::svg::export::NativeFontContext>,
}

impl Fonts {
    /// The family's fonts and the fallbacks, read together. merman reads a
    /// set whole or not at all: a file it refuses (its error names it) is
    /// left out and the rest read again, once a file, so a refused
    /// fallback costs only the words of its own script (drawn as boxes);
    /// a refusal naming no file leaves the family's alone.
    fn read(batch: &Batch) -> Fonts {
        let load = |paths: &[&PathBuf]| {
            paths
                .iter()
                .copied()
                .fold(
                    merman::svg::export::NativeFontOptions::default(),
                    merman::svg::export::NativeFontOptions::with_font_file,
                )
                .load(&OperationControl::new())
        };
        let mut paths: Vec<&PathBuf> = batch.fonts.iter().chain(&batch.fallbacks).collect();
        let mut context = None;
        while !paths.is_empty() {
            match load(&paths) {
                Ok(read) => {
                    context = Some(read);
                    break;
                }
                Err(error) => {
                    eprintln!("the fonts are not read: {error}");
                    let refused = match &error {
                        merman::svg::export::NativeFontError::Source { path, .. } => {
                            paths.iter().position(|named| *named == path)
                        }
                        _ => None,
                    };
                    if let Some(at) = refused {
                        paths.remove(at);
                    } else {
                        // The family's files not refused already.
                        let own: Vec<&PathBuf> = batch
                            .fonts
                            .iter()
                            .filter(|font| paths.contains(font))
                            .collect();
                        if own.len() < paths.len() && !own.is_empty() {
                            context = load(&own).ok();
                        }
                        break;
                    }
                }
            }
        }
        Fonts {
            family: batch.family.clone(),
            context,
        }
    }
}

/// `with` laid over `config`, object by object.
fn merge(config: &mut serde_json::Value, with: &serde_json::Map<String, serde_json::Value>) {
    for (key, value) in with {
        match (&mut config[key.as_str()], value) {
            (serde_json::Value::Object(_), serde_json::Value::Object(inner)) => {
                merge(&mut config[key.as_str()], inner);
            }
            (slot, value) => *slot = value.clone(),
        }
    }
}

/// The drawing of `source`, the `n`th of its page, within `left`, in
/// `site`'s configuration.
fn draw(
    source: &str,
    n: usize,
    batch: &Batch,
    fonts: &Fonts,
    left: Duration,
) -> Result<Drawn, String> {
    let site = &batch.config;
    if source.len() > SOURCE {
        return Err(format!("the diagram is longer than {SOURCE} bytes"));
    }
    let mut config = serde_json::json!({
        // Labels as SVG text that wraps, which the raster-safe pipeline
        // makes of Mermaid's HTML labels.
        "htmlLabels": true,
        "flowchart": { "htmlLabels": true },
    });
    // A diagram naming its own theme is drawn in it alone: Mermaid keeps
    // a site's theme variables over any theme, which would color the
    // author's choice with the reader's.
    let own_theme = merman_core::preprocess_diagram(source, &merman::DetectorRegistry::default())
        .ok()
        .and_then(|read| {
            let asked = read.config.as_value();
            let theme = asked.get("theme")?;
            // `darkMode` turns only `base` dark; the other light themes
            // stay light whatever it says.
            Some(
                theme.as_str() == Some("dark")
                    || (theme.as_str() == Some("base")
                        && asked.pointer("/themeVariables/darkMode") == Some(&true.into())),
            )
        });
    if own_theme.is_some() {
        let mut site = site.clone();
        site.remove("theme");
        site.remove("themeVariables");
        merge(&mut config, &site);
    } else {
        merge(&mut config, site);
    }
    if let Some(family) = fonts.family.as_deref().filter(|_| fonts.context.is_some()) {
        config["fontFamily"] = family.into();
        config["themeVariables"]["fontFamily"] = family.into();
    }
    // Drawn alike each time, but at the time and in the zone Skwir says:
    // a Gantt chart's today is the user's, as Mermaid draws it in the
    // reader's, not the start of 1970 in UTC (its marker left of every
    // chart, or across one counted in seconds from then).
    let mut runtime = merman::model::runtime::RuntimePolicy::deterministic();
    if let Some(now) = batch.now {
        runtime = runtime.with_fixed_unix_millis(now);
    }
    if let Some(offset) = batch.offset {
        runtime = runtime
            .clone()
            .try_with_fixed_local_offset_minutes(offset)
            .unwrap_or(runtime);
    }
    let renderer = Renderer::new()
        .with_presentation_engine(
            merman::MermaidEngine::new()
                .with_site_config(merman::SourcePresentationConfig::from_value(config)),
        )
        .with_runtime_policy(runtime);
    let mut environment = merman::svg::SvgEnvironment::deterministic();
    if let Some(context) = &fonts.context {
        environment = environment
            .with_native_font_context(context.clone())
            .map_err(|error| error.to_string())?;
    }
    let request = SvgRequest {
        environment,
        pipeline: Some(merman::svg::SvgPipeline::resvg_safe()),
        options: merman::svg::SvgRenderOptions {
            // Each of a page's diagrams has its own ids.
            diagram_id: Some(format!("skwir-diagram-{n}")),
            ..Default::default()
        },
        ..SvgRequest::default()
    };
    let control = OperationControl::new().with_deadline(left);
    let svg = match renderer.render(RenderRequest::svg(source, control, request)) {
        Ok(RenderOutput::Svg(Some(svg))) => svg.svg().to_owned(),
        Ok(_) => return Err("no Mermaid diagram found".into()),
        Err(error) => return Err(error.to_string()),
    };
    let ground = ground(own_theme, batch);
    let options = options(fonts.context.as_ref());
    let floors = if batch.more {
        legible::Floors::MORE
    } else {
        legible::Floors::NORMAL
    };
    outlined(&svg, &options, fonts.context.is_some(), ground, floors).map(|drawn| match drawn {
        Drawn::Drawing {
            width, height, svg, ..
        } => Drawn::Drawing {
            width,
            height,
            svg,
            ground,
        },
        refused @ Drawn::Refused { .. } => refused,
    })
}

/// Mermaid's grounds for a theme a diagram names: its light themes'
/// white, its dark theme's `background`.
const LIGHT_GROUND: [u8; 3] = [0xff, 0xff, 0xff];
const DARK_GROUND: [u8; 3] = [0x33, 0x33, 0x33];

/// What a diagram is drawn on: the page, unless it names a theme of the
/// other kind than the window (`own_theme`, whether it is dark), whose
/// colors were chosen for a ground of their own: it is drawn on that, as
/// a card on the page.
fn ground(own_theme: Option<bool>, batch: &Batch) -> Option<[u8; 3]> {
    match own_theme {
        Some(dark) if dark != batch.dark || batch.page.is_none() => {
            Some(if dark { DARK_GROUND } else { LIGHT_GROUND })
        }
        _ => batch.page,
    }
}

/// How resvg reads a diagram: nothing fetched, its words in `fonts`.
fn options(fonts: Option<&merman::svg::export::NativeFontContext>) -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
    if let Some(fonts) = fonts {
        fonts.apply_to_usvg_options(&mut options);
    }
    options
}

/// `svg` read as resvg reads it (`options`), its words drawn as their
/// outlines in the fonts they were measured in where it has `fonts`, and
/// its size; what reads too faintly on `ground` made to read where it is
/// known (`legible`), which only words laid out in their fonts let it
/// tell.
fn outlined(
    svg: &str,
    options: &usvg::Options,
    fonts: bool,
    ground: Option<[u8; 3]>,
    floors: legible::Floors,
) -> Result<Drawn, String> {
    let marked = ground.filter(|_| fonts).and_then(|_| legible::mark(svg));
    let read = marked.as_ref().map_or(svg, |marked| marked.svg.as_str());
    let tree = usvg::Tree::from_str(read, options).map_err(|error| error.to_string())?;
    let size = tree.size();
    let svg = if fonts {
        let written = tree.to_string(&usvg::WriteOptions::default());
        match (ground, &marked) {
            (Some(ground), Some(marked)) => {
                legible::legible(&tree, marked, ground, floors, &written)
            }
            _ => written,
        }
    } else {
        svg.to_owned()
    };
    Ok(Drawn::Drawing {
        width: size.width(),
        height: size.height(),
        svg,
        ground: None,
    })
}
