//! A diagram made to read where it is shown, whatever colored it:
//! Mermaid's themes, the window's colors, a theme the diagram names, or
//! its author's `style` and `classDef`. Laid out, each of its words is
//! read against what is painted behind it (the shapes beneath, the
//! ground the diagram is shown on), and each line, arrow and outline
//! that tells a part from what is around it likewise; what reads too
//! faintly has its lightness moved toward black or white, its hue and
//! saturation kept, until it reads: words at WCAG's 4.5:1 (1.4.3),
//! lines at 3:1 (1.4.11). Nothing else changes: what reads already is
//! left as its theme drew it.
//!
//! The SVG is read as resvg will draw it (`usvg`: its styles resolved,
//! its words laid out in the fonts they are drawn in), each part given an
//! id where it had none (`mark`), and its colors set where resvg writes
//! it out again: there each part holds its colors as attributes, no
//! style sheet left to outrank its own `style` (Mermaid marks some of its
//! colors `!important`).
use std::collections::HashMap;
use std::fmt::Write as _;

use usvg::roxmltree;
use usvg::tiny_skia_path::{PathSegment, Point, Rect, Transform};

/// Words against what is behind them, at least: APCA's lightness
/// contrast for text read (Lc 60), which weighs light words on a dark
/// ground and dark on a light one as the eye does, where WCAG 2's ratio
/// takes dark words on a mid-tone (a Gantt chart's bar) for more legible
/// than white ones.
const TEXT: Floor = Floor {
    least: 60.,
    measure: Measure::Apca,
};
/// Lines, arrows and outlines, at least: WCAG 2.1's for what is not
/// text (1.4.11), 3:1.
const MARK: Floor = Floor {
    least: 3.,
    measure: Measure::Ratio,
};
/// Where the desktop asks for more contrast: words at APCA's level for
/// body text (Lc 75), lines at what WCAG asks of text (4.5:1), as the
/// window's own colors rise from 4.5:1 to 7:1 then (`theme::Contrast`).
const MORE_TEXT: Floor = Floor {
    least: 75.,
    measure: Measure::Apca,
};
const MORE_MARK: Floor = Floor {
    least: 4.5,
    measure: Measure::Ratio,
};

/// What words and lines are made to read at.
#[derive(Clone, Copy)]
pub struct Floors {
    text: Floor,
    mark: Floor,
}

impl Floors {
    pub const NORMAL: Floors = Floors {
        text: TEXT,
        mark: MARK,
    };
    /// Where the desktop asks for more contrast.
    pub const MORE: Floors = Floors {
        text: MORE_TEXT,
        mark: MORE_MARK,
    };
}

/// A shape's fill that tells it from what is around it, at least: a
/// broad area is seen at less than a line is, and its outline then need
/// not read.
const FILL: Floor = Floor {
    least: 2.,
    measure: Measure::Ratio,
};

/// How a contrast is measured.
#[derive(Clone, Copy)]
enum Measure {
    /// WCAG 2's ratio of luminances, the same either way round.
    Ratio,
    /// APCA's lightness contrast of a text on its ground (its draft
    /// 0.0.98G-4g constants), its size alone, either polarity.
    Apca,
}

/// A contrast to reach, as `measure` counts it.
#[derive(Clone, Copy)]
struct Floor {
    least: f64,
    measure: Measure,
}

impl Floor {
    /// The contrast of `color` drawn on `under`.
    fn of(self, color: [f64; 3], under: [f64; 3]) -> f64 {
        match self.measure {
            Measure::Ratio => ratio(color, under),
            Measure::Apca => apca(color, under).abs(),
        }
    }

    /// This floor aimed `by` above itself.
    fn aimed(self, by: f64) -> Floor {
        Floor {
            least: self.least * by,
            ..self
        }
    }
}
/// The ids given where a part had none.
const MARKED: &str = "skwir-legible-";
/// What SVG paints: what may be changed.
const PAINTED: [&str; 8] = [
    "text", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon",
];
/// How far above its floor a color moved is aimed: what is drawn moves a
/// little from what is read here (a drop shadow under a box, colors
/// blended at an edge), and a color moved should not fall back under.
const AIM: f64 = 1.05;
/// Points read along a line.
const ALONG: usize = 9;
/// Below this opacity a part is not meant to be seen, and stays so.
const UNSEEN: f64 = 0.05;

/// `written`, `tree` as resvg writes it out, with what reads too faintly
/// on `ground` made to read: the same text where all of it reads. `tree`
/// is `marked` read as it is drawn, in the fonts its words are drawn in.
pub fn legible(
    tree: &usvg::Tree,
    marked: &Marked,
    ground: [u8; 3],
    floors: Floors,
    written: &str,
) -> String {
    let mut survey = Survey {
        ground: unit(ground),
        floors,
        roles: &marked.roles,
        shapes: Vec::new(),
        changes: HashMap::new(),
        painted: 0,
        placed: HashMap::new(),
        in_marker: false,
        tint: Tint::default(),
    };
    survey.group(tree.root(), 1.);
    if survey.changes.is_empty() && survey.placed.is_empty() {
        return written.to_owned();
    }
    apply(written, &survey.changes, &survey.placed, survey.painted)
        .unwrap_or_else(|| written.to_owned())
}

/// The paths `group` holds, however deep: what resvg writes of it.
fn paths_in(group: &usvg::Group) -> usize {
    group
        .children()
        .iter()
        .map(|node| match node {
            usvg::Node::Group(inner) => paths_in(inner),
            usvg::Node::Path(_) => 1,
            usvg::Node::Text(text) => paths_in(text.flattened()),
            usvg::Node::Image(_) => 0,
        })
        .sum()
}

/// What a part is for, beyond its colors: read from where it is.
#[derive(Clone, Copy, Default)]
struct Role {
    /// Drawn in a `marker`: an arrow's head, a line's end.
    marker: bool,
    /// Drawn in a grid (a class named so): lines to read values by, meant
    /// to stay faint behind what is read.
    grid: bool,
    /// Ends in markers (`marker-start`, `-mid`, `-end`): resvg draws them
    /// as a group of their own just after it.
    marked: bool,
}

/// An SVG with an id on each part it paints, and what each is for.
pub struct Marked {
    pub svg: String,
    roles: HashMap<String, Role>,
}

/// `svg` with an id on each painted part lacking one, and what each is
/// for. `None` where it is no XML.
pub fn mark(svg: &str) -> Option<Marked> {
    let document = parse(svg)?;
    let mut svg_out = String::with_capacity(svg.len() + svg.len() / 8);
    let mut roles = HashMap::new();
    let mut copied = 0;
    let mut given = 0usize;
    let markers: std::collections::HashSet<&str> = document
        .descendants()
        .filter(|node| node.has_tag_name(svg_tag("marker")))
        .filter_map(|node| node.attribute("id"))
        .collect();
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        if !PAINTED.contains(&node.tag_name().name()) {
            continue;
        }
        let role = Role {
            marker: node
                .ancestors()
                .any(|above| above.has_tag_name(svg_tag("marker"))),
            grid: node.ancestors().any(|above| {
                above
                    .attribute("class")
                    .is_some_and(|class| class.split_whitespace().any(|name| name.contains("grid")))
            }),
            marked: names_a_marker(node, &markers),
        };
        if let Some(id) = node.attribute("id") {
            roles.insert(id.to_owned(), role);
            continue;
        }
        let at = node.range().start + 1 + tag_length(&svg[node.range().start + 1..]);
        let id = format!("{MARKED}{given}");
        given += 1;
        svg_out.push_str(&svg[copied..at]);
        let _ = write!(svg_out, " id=\"{id}\"");
        copied = at;
        roles.insert(id, role);
    }
    svg_out.push_str(&svg[copied..]);
    Some(Marked {
        svg: svg_out,
        roles,
    })
}

/// Whether `node` ends in a marker of its own: one of its marker
/// attributes, or its style's, names a `marker` of the document, which
/// resvg then draws as a group just after it. `none`, or a link to
/// nothing, draws none.
fn names_a_marker(node: roxmltree::Node, markers: &std::collections::HashSet<&str>) -> bool {
    const NAMES: [&str; 3] = ["marker-start", "marker-mid", "marker-end"];
    let names = |value: &str| {
        value
            .trim()
            .strip_prefix("url(")
            .and_then(|rest| rest.split(')').next())
            .map(|link| link.trim().trim_matches(['"', '\'']))
            .and_then(|link| link.strip_prefix('#'))
            .is_some_and(|id| markers.contains(id))
    };
    NAMES
        .iter()
        .filter_map(|name| node.attribute(*name))
        .any(names)
        || node.attribute("style").is_some_and(|style| {
            style.split(';').any(|declaration| {
                declaration
                    .split_once(':')
                    .is_some_and(|(name, value)| NAMES.contains(&name.trim()) && names(value))
            })
        })
}

fn parse(svg: &str) -> Option<roxmltree::Document<'_>> {
    roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        },
    )
    .ok()
}

fn svg_tag(name: &str) -> (&'static str, &str) {
    ("http://www.w3.org/2000/svg", name)
}

/// The length of the tag name `after` (what follows a `<`) begins with.
fn tag_length(after: &str) -> usize {
    after
        .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .unwrap_or(after.len())
}

/// The colors a part is given.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Change {
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
}

impl Change {
    fn declarations(self) -> String {
        let mut said = String::new();
        if let Some([r, g, b]) = self.fill {
            let _ = write!(said, "fill:#{r:02x}{g:02x}{b:02x};fill-opacity:1;");
        }
        if let Some([r, g, b]) = self.stroke {
            let _ = write!(said, "stroke:#{r:02x}{g:02x}{b:02x};stroke-opacity:1;");
        }
        said
    }
}

/// A shape painted, what later parts may be painted on.
struct Shape {
    outlines: Vec<Vec<Point>>,
    even_odd: bool,
    bounds: Rect,
    color: [f64; 3],
    alpha: f64,
}

struct Survey<'a> {
    ground: [f64; 3],
    roles: &'a HashMap<String, Role>,
    /// What is painted so far, in the order it is.
    shapes: Vec<Shape>,
    changes: HashMap<String, Change>,
    /// The paths painted so far, words' outlines included: where the next
    /// is in what resvg writes out, outside its `defs`.
    painted: usize,
    /// The changes of parts without an id, by that place: the copies
    /// resvg makes (a marker's, a `use`'s), which it names none of.
    placed: HashMap<usize, Change>,
    /// Within the markers resvg draws after a line.
    in_marker: bool,
    /// What words and lines are made to read at.
    floors: Floors,
    /// What the filters of the groups around change of a color as it is
    /// drawn (Mermaid's timeline lightens its boxes, `brightness(120%)`).
    tint: Tint,
}

/// What filters change of a color as it is drawn: their component
/// transfers, in the order they apply. What else a filter does (a blur, a
/// shadow) leaves a color as it is here.
#[derive(Clone, Default)]
struct Tint(Vec<Transfer>);

/// One `feComponentTransfer` of linear functions: each channel times
/// `slope`, plus `intercept`, in sRGB or in linear light.
#[derive(Clone, Copy)]
struct Transfer {
    slope: [f64; 3],
    intercept: [f64; 3],
    linear: bool,
}

impl Tint {
    /// `color` as drawn.
    fn of(&self, color: [f64; 3]) -> [f64; 3] {
        self.0.iter().fold(color, |color, step| {
            let color = if step.linear {
                color.map(to_linear)
            } else {
                color
            };
            let moved: [f64; 3] = std::array::from_fn(|k| {
                (color[k] * step.slope[k] + step.intercept[k]).clamp(0., 1.)
            });
            if step.linear {
                moved.map(from_linear)
            } else {
                moved
            }
        })
    }

    /// This tint, under `group`'s filters: they apply first, then this.
    fn within(&self, group: &usvg::Group) -> Tint {
        let mut steps: Vec<Transfer> = Vec::new();
        for filter in group.filters() {
            for primitive in filter.primitives() {
                let usvg::filter::Kind::ComponentTransfer(transfer) = primitive.kind() else {
                    continue;
                };
                let channel = |function: &usvg::filter::TransferFunction| match function {
                    usvg::filter::TransferFunction::Linear { slope, intercept } => {
                        Some((f64::from(*slope), f64::from(*intercept)))
                    }
                    usvg::filter::TransferFunction::Identity => Some((1., 0.)),
                    _ => None,
                };
                let (Some(r), Some(g), Some(b)) = (
                    channel(transfer.func_r()),
                    channel(transfer.func_g()),
                    channel(transfer.func_b()),
                ) else {
                    continue;
                };
                steps.push(Transfer {
                    slope: [r.0, g.0, b.0],
                    intercept: [r.1, g.1, b.1],
                    linear: primitive.color_interpolation()
                        == usvg::filter::ColorInterpolation::LinearRGB,
                });
            }
        }
        steps.extend(self.0.iter().copied());
        Tint(steps)
    }
}

impl Survey<'_> {
    fn group(&mut self, group: &usvg::Group, opacity: f64) {
        let mut after_marked = false;
        for node in group.children() {
            let follows_marked = std::mem::take(&mut after_marked);
            match node {
                usvg::Node::Group(inner) => {
                    // The group just after a line with markers is its
                    // markers, drawn by resvg; within, every part is one.
                    let was = self.in_marker;
                    self.in_marker |= follows_marked;
                    let tint = self.tint.within(inner);
                    let outer = std::mem::replace(&mut self.tint, tint);
                    self.group(inner, opacity * f64::from(inner.opacity().get()));
                    self.tint = outer;
                    self.in_marker = was;
                }
                usvg::Node::Path(path) => {
                    after_marked = self.roles.get(path.id()).is_some_and(|role| role.marked);
                    self.path(path, opacity);
                    self.painted += 1;
                }
                usvg::Node::Text(text) => {
                    self.text(text, opacity);
                    self.painted += paths_in(text.flattened());
                }
                usvg::Node::Image(_) => {}
            }
        }
    }

    fn path(&mut self, path: &usvg::Path, opacity: f64) {
        if !path.is_visible() {
            return;
        }
        // A part without an id is a copy resvg made (a marker's, a
        // `use`'s), which it names none of: a marker's where it is drawn
        // among a line's markers, nothing more known otherwise.
        let mut role = self.roles.get(path.id()).copied().unwrap_or_default();
        role.marker |= self.in_marker;
        let outlines = flattened(path.data(), path.abs_transform());
        let fill = path.fill().and_then(|fill| {
            Some((
                solid(fill.paint())?,
                f64::from(fill.opacity().get()) * opacity,
                fill.rule() == usvg::FillRule::EvenOdd,
            ))
        });
        let stroke = path.stroke().and_then(|stroke| {
            Some((
                solid(stroke.paint())?,
                f64::from(stroke.opacity().get()) * opacity,
            ))
        });
        let points = along(&outlines, ALONG);
        let behind: Vec<[f64; 3]> = points.iter().map(|&point| self.behind(point)).collect();
        let tint = self.tint.clone();
        let mut change = Change::default();
        let mut fill = fill;
        // An arrow's head reads as its line does, judged by what draws
        // it: its fill where seen, its edge then in the fill's color
        // (Mermaid colors both alike); its edge alone where it is hollow
        // (a class diagram's inheritance, an aggregation's diamond).
        if role.marker {
            match (fill, stroke) {
                (Some((color, alpha, even_odd)), _) if alpha >= UNSEEN => {
                    if let Some(new) =
                        needed(color, alpha, &behind, self.floors.mark, opacity, &tint)
                    {
                        change.fill = Some(new);
                        change.stroke = stroke.map(|_| new);
                        fill = Some((unit(new), opacity, even_odd));
                    }
                }
                (_, Some((color, alpha))) => {
                    change.stroke = needed(color, alpha, &behind, self.floors.mark, opacity, &tint);
                }
                _ => {}
            }
        }
        if let Some((color, alpha)) = stroke
            && !role.grid
            && !role.marker
        {
            // An outline matters where the fill does not already tell the
            // shape from what is around it; a line, everywhere it runs.
            let told = fill.is_some_and(|(fill, fill_alpha, _)| {
                worst(fill, fill_alpha, &behind, FILL, &tint) >= FILL.least
            });
            let around = held(&behind);
            if !told
                && let Some(new) = needed(color, alpha, &around, self.floors.mark, opacity, &tint)
            {
                change.stroke = Some(new);
            }
        }
        if change != Change::default() {
            self.change(path.id(), change);
        }
        if let Some((color, alpha, even_odd)) = fill
            && alpha >= UNSEEN
            && !outlines.is_empty()
        {
            self.shapes.push(Shape {
                outlines,
                even_odd,
                bounds: path.abs_bounding_box(),
                color: tint.of(color),
                alpha,
            });
        }
    }

    fn text(&mut self, text: &usvg::Text, opacity: f64) {
        let bounds = text.abs_bounding_box();
        if bounds.width() <= 0. || bounds.height() <= 0. {
            return;
        }
        let y = bounds.top() + bounds.height() / 2.;
        let behind: Vec<[f64; 3]> = [0.1, 0.5, 0.9]
            .iter()
            .map(|&at| self.behind(Point::from_xy(bounds.left() + bounds.width() * at, y)))
            .collect();
        let new = text
            .chunks()
            .iter()
            .flat_map(usvg::TextChunk::spans)
            .filter_map(|span| {
                let fill = span.fill()?;
                Some((
                    solid(fill.paint())?,
                    f64::from(fill.opacity().get()) * opacity,
                ))
            })
            .find_map(|(color, alpha)| {
                needed(color, alpha, &behind, self.floors.text, opacity, &self.tint)
            });
        if let Some(new) = new {
            self.change(
                text.id(),
                Change {
                    fill: Some(new),
                    stroke: None,
                },
            );
        }
    }

    /// Changes `id` as `change` says; a part drawn more than once (a
    /// marker at each end of each line) keeps the first change asked.
    fn change(&mut self, id: &str, change: Change) {
        let kept = if id.is_empty() {
            self.placed.entry(self.painted).or_default()
        } else {
            self.changes.entry(id.to_owned()).or_default()
        };
        kept.fill = kept.fill.or(change.fill);
        kept.stroke = kept.stroke.or(change.stroke);
    }

    /// The color painted at `point` so far, over the ground.
    fn behind(&self, point: Point) -> [f64; 3] {
        self.shapes
            .iter()
            .filter(|shape| contains(shape.bounds, point) && inside(shape, point))
            .fold(self.ground, |under, shape| {
                over(shape.color, shape.alpha, under)
            })
    }
}

/// A paint's color, where it is one (not a gradient or a pattern).
fn solid(paint: &usvg::Paint) -> Option<[f64; 3]> {
    match paint {
        usvg::Paint::Color(color) => Some(unit([color.red, color.green, color.blue])),
        _ => None,
    }
}

fn unit([r, g, b]: [u8; 3]) -> [f64; 3] {
    [
        f64::from(r) / 255.,
        f64::from(g) / 255.,
        f64::from(b) / 255.,
    ]
}

fn bytes(color: [f64; 3]) -> [u8; 3] {
    // In 0..=255 once clamped: the cast loses nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8)
}

/// `color` at `alpha` over `under`, as resvg blends them.
fn over(color: [f64; 3], alpha: f64, under: [f64; 3]) -> [f64; 3] {
    let alpha = alpha.clamp(0., 1.);
    std::array::from_fn(|k| color[k] * alpha + under[k] * (1. - alpha))
}

/// WCAG's relative luminance.
fn luminance(color: [f64; 3]) -> f64 {
    let [r, g, b] = color.map(to_linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG's contrast ratio of two colors.
fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The least contrast of `color` at `alpha` against each of `behind`.
fn worst(color: [f64; 3], alpha: f64, behind: &[[f64; 3]], floor: Floor, tint: &Tint) -> f64 {
    let color = tint.of(color);
    behind
        .iter()
        .map(|&under| floor.of(over(color, alpha, under), under))
        .fold(f64::INFINITY, f64::min)
}

/// APCA's lightness contrast (Lc) of a text `text` on `ground`, from its
/// published draft (0.0.98G-4g): positive for dark words on a light
/// ground, negative for light on dark, about 0 to 106.
fn apca(text: [f64; 3], ground: [f64; 3]) -> f64 {
    let screen = |[r, g, b]: [f64; 3]| {
        let y = 0.212_672_9 * r.powf(2.4) + 0.715_152_2 * g.powf(2.4) + 0.072_175 * b.powf(2.4);
        // Near black, the screen's flare.
        if y < 0.022 {
            y + (0.022 - y).powf(1.414)
        } else {
            y
        }
    };
    let (t, g) = (screen(text), screen(ground));
    if (g - t).abs() < 0.000_5 {
        return 0.;
    }
    if g > t {
        let s = (g.powf(0.56) - t.powf(0.57)) * 1.14;
        if s < 0.1 { 0. } else { (s - 0.027) * 100. }
    } else {
        let s = (g.powf(0.65) - t.powf(0.62)) * 1.14;
        if s > -0.1 { 0. } else { (s + 0.027) * 100. }
    }
}

/// The colors a line runs over: each that a third of `behind` at least
/// holds (a line split between two grounds, a message across a loop's
/// tint), never one it only crosses on its way (a shape passed, its ends
/// at the shapes it joins); where none holds a third, the most held.
fn held(behind: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut counted: Vec<([u8; 3], usize, [f64; 3])> = Vec::new();
    for &color in behind {
        let key = bytes(color);
        match counted.iter_mut().find(|(seen, ..)| *seen == key) {
            Some((_, count, _)) => *count += 1,
            None => counted.push((key, 1, color)),
        }
    }
    let third = behind.len().div_ceil(3);
    let held: Vec<[f64; 3]> = counted
        .iter()
        .filter(|&&(_, count, _)| count >= third)
        .map(|&(.., color)| color)
        .collect();
    if !held.is_empty() {
        return held;
    }
    counted
        .into_iter()
        .max_by_key(|&(_, count, _)| count)
        .map(|(.., color)| vec![color])
        .unwrap_or_default()
}

/// The color `color` (at `alpha`) is drawn in instead to read at `least`
/// against each of `behind`, its paint made opaque: what still lets
/// `behind` through is `kept`, the groups' opacity above it, which resvg
/// applies whatever its paint says. `None` where it reads already, or is
/// not meant to be seen.
fn needed(
    color: [f64; 3],
    alpha: f64,
    behind: &[[f64; 3]],
    floor: Floor,
    kept: f64,
    tint: &Tint,
) -> Option<[u8; 3]> {
    if behind.is_empty()
        || alpha < UNSEEN
        || worst(color, alpha, behind, floor, tint) >= floor.least
    {
        return None;
    }
    Some(moved(color, behind, floor.aimed(AIM), kept, tint))
}

/// `color` with its lightness moved the least toward black or white that
/// makes it read at `least` against each of `behind`, drawn at `kept`;
/// where neither reaches it, black or white, whichever reads better.
/// Lightness is moved as the eye sees it (OKLCH), its hue and chroma
/// kept as far as the screen's colors reach: a near black stays a gray
/// as it lightens, never a vivid color its hue would name.
fn moved(color: [f64; 3], behind: &[[f64; 3]], floor: Floor, kept: f64, tint: &Tint) -> [u8; 3] {
    const STEPS: u32 = 256;
    let [lightness, chroma, hue] = oklch(color);
    let at = |l: f64| bytes(from_oklch(l, chroma, hue));
    let reads = |l: f64| worst(unit(at(l)), kept, behind, floor, tint) >= floor.least;
    let step = |k: u32| f64::from(k) / f64::from(STEPS);
    let lighter = (0..=STEPS)
        .map(|k| lightness + (1. - lightness) * step(k))
        .find(|&l| reads(l));
    let darker = (0..=STEPS)
        .map(|k| lightness * (1. - step(k)))
        .find(|&l| reads(l));
    match (lighter, darker) {
        (Some(up), Some(down)) if up - lightness <= lightness - down => at(up),
        (_, Some(down)) => at(down),
        (Some(up), None) => at(up),
        (None, None) => {
            let (white, black) = ([1.; 3], [0.; 3]);
            if worst(white, kept, behind, floor, tint) >= worst(black, kept, behind, floor, tint) {
                bytes(white)
            } else {
                bytes(black)
            }
        }
    }
}

/// sRGB's transfer: from what is written to light, and back.
fn to_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    }
}

/// `color` (sRGB) as OKLCH: lightness, chroma, hue in radians.
fn oklch(color: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = color.map(to_linear);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let lightness = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    [lightness, a.hypot(b), b.atan2(a)]
}

/// The sRGB color of `lightness`, `chroma` and `hue` (OKLCH), its chroma
/// lessened until the screen can show it.
fn from_oklch(lightness: f64, chroma: f64, hue: f64) -> [f64; 3] {
    let shown = |chroma: f64| {
        let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
        let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
        [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
        ]
    };
    let within = |linear: [f64; 3]| linear.iter().all(|c| (-1e-6..=1. + 1e-6).contains(c));
    let (mut low, mut high) = (0., chroma);
    if !within(shown(high)) {
        for _ in 0..24 {
            let middle = f64::midpoint(low, high);
            if within(shown(middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        high = low;
    }
    shown(high).map(|c| from_linear(c.clamp(0., 1.)))
}

/// `path`'s outlines as polygons where it is drawn: its curves in short
/// lines.
fn flattened(path: &usvg::tiny_skia_path::Path, at: Transform) -> Vec<Vec<Point>> {
    const PIECES: u16 = 8;
    let place = |point: Point| {
        Point::from_xy(
            at.sx * point.x + at.kx * point.y + at.tx,
            at.ky * point.x + at.sy * point.y + at.ty,
        )
    };
    let mut outlines: Vec<Vec<Point>> = Vec::new();
    let mut last = Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(to) => {
                outlines.push(vec![place(to)]);
                last = to;
            }
            PathSegment::LineTo(to) => {
                push(&mut outlines, place(to));
                last = to;
            }
            PathSegment::QuadTo(control, to) => {
                for k in 1..=PIECES {
                    let t = f32::from(k) / f32::from(PIECES);
                    let u = 1. - t;
                    push(
                        &mut outlines,
                        place(Point::from_xy(
                            u * u * last.x + 2. * u * t * control.x + t * t * to.x,
                            u * u * last.y + 2. * u * t * control.y + t * t * to.y,
                        )),
                    );
                }
                last = to;
            }
            PathSegment::CubicTo(first, second, to) => {
                for k in 1..=PIECES {
                    let t = f32::from(k) / f32::from(PIECES);
                    let u = 1. - t;
                    let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
                    push(
                        &mut outlines,
                        place(Point::from_xy(
                            a * last.x + b * first.x + c * second.x + d * to.x,
                            a * last.y + b * first.y + c * second.y + d * to.y,
                        )),
                    );
                }
                last = to;
            }
            PathSegment::Close => {
                if let Some(start) = outlines.last().and_then(|outline| outline.first()) {
                    // Where the next part starts, without a move.
                    let start = *start;
                    let inverse = at.invert().unwrap_or_default();
                    last = Point::from_xy(
                        inverse.sx * start.x + inverse.kx * start.y + inverse.tx,
                        inverse.ky * start.x + inverse.sy * start.y + inverse.ty,
                    );
                }
            }
        }
    }
    outlines.retain(|outline| outline.len() > 1);
    outlines
}

fn push(outlines: &mut Vec<Vec<Point>>, point: Point) {
    match outlines.last_mut() {
        Some(outline) => outline.push(point),
        None => outlines.push(vec![point]),
    }
}

/// `count` points spread evenly along `outlines`.
fn along(outlines: &[Vec<Point>], count: usize) -> Vec<Point> {
    let pieces: Vec<(Point, Point)> = outlines
        .iter()
        .flat_map(|outline| outline.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();
    let length = |(a, b): (Point, Point)| a.distance(b);
    let total: f32 = pieces.iter().copied().map(length).sum();
    if total <= 0. {
        return outlines
            .iter()
            .filter_map(|outline| outline.first().copied())
            .take(1)
            .collect();
    }
    let mut points = Vec::with_capacity(count);
    let mut walked = 0.;
    let mut pieces = pieces.into_iter().peekable();
    for k in 0..count {
        #[allow(clippy::cast_precision_loss)] // a handful of points
        let wanted = total * (k as f32 + 0.5) / count as f32;
        while let Some(&piece) = pieces.peek() {
            let long = length(piece);
            if walked + long >= wanted {
                let t = if long > 0. {
                    (wanted - walked) / long
                } else {
                    0.
                };
                let (a, b) = piece;
                points.push(Point::from_xy(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                break;
            }
            walked += long;
            pieces.next();
        }
    }
    points
}

fn contains(bounds: Rect, point: Point) -> bool {
    point.x >= bounds.left()
        && point.x <= bounds.right()
        && point.y >= bounds.top()
        && point.y <= bounds.bottom()
}

/// Whether `point` is within `shape`, by its fill rule.
fn inside(shape: &Shape, point: Point) -> bool {
    let mut winding = 0i32;
    for outline in &shape.outlines {
        let closing = [outline[outline.len() - 1], outline[0]];
        for pair in outline.windows(2).chain(std::iter::once(&closing[..])) {
            let (a, b) = (pair[0], pair[1]);
            let side = (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y);
            if a.y <= point.y {
                if b.y > point.y && side > 0. {
                    winding += 1;
                }
            } else if b.y <= point.y && side < 0. {
                winding -= 1;
            }
        }
    }
    if shape.even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    }
}

/// `written` with each part `changes` names given its colors, in its own
/// `style`, and what it holds too (a text's words, a group of outlines
/// once written, each holding its own colors). `None` where it is no XML.
fn apply(
    written: &str,
    changes: &HashMap<String, Change>,
    placed: &HashMap<usize, Change>,
    painted: usize,
) -> Option<String> {
    let document = parse(written)?;
    // Each element's colors, once: two parts named may meet in one (a
    // part within another, an id given twice), and a later name's come
    // last, outranking the earlier's.
    let mut said: std::collections::BTreeMap<usize, String> = std::collections::BTreeMap::new();
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        let Some(change) = node.attribute("id").and_then(|id| changes.get(id)) else {
            continue;
        };
        for part in node.descendants().filter(roxmltree::Node::is_element) {
            said.entry(part.range().start)
                .or_default()
                .push_str(&change.declarations());
        }
    }
    // A part without an id, by its place among the paths painted: as
    // resvg writes them, one `path` outside `defs` for each. Where the
    // count differs, its writer changed, and none is colored rather than
    // the wrong one.
    let written_paths: Vec<roxmltree::Node> = document
        .descendants()
        .filter(|node| {
            node.has_tag_name(svg_tag("path"))
                && !node
                    .ancestors()
                    .any(|above| above.has_tag_name(svg_tag("defs")))
        })
        .collect();
    let counted = written_paths.len() == painted;
    for (place, node) in written_paths.into_iter().enumerate() {
        if let Some(change) = placed.get(&place).filter(|_| counted) {
            said.entry(node.range().start)
                .or_default()
                .push_str(&change.declarations());
        }
    }
    let mut edits: Vec<(usize, String)> = said
        .iter()
        .map(|(&start, said)| styled(written, start, said))
        .collect();
    edits.sort_by_key(|(at, _)| *at);
    let mut out = String::with_capacity(written.len() + edits.len() * 48);
    let mut copied = 0;
    for (at, insert) in edits {
        out.push_str(&written[copied..at]);
        out.push_str(&insert);
        copied = at;
    }
    out.push_str(&written[copied..]);
    // What resvg would refuse is not handed on: the diagram as written.
    parse(&out)?;
    Some(out)
}

/// Where to insert `said` in the start tag at `start`, and what: at the
/// end of its `style`, which then comes last, or a `style` of its own.
fn styled(written: &str, start: usize, said: &str) -> (usize, String) {
    let tag = &written[start..];
    let name_end = 1 + tag_length(&tag[1..]);
    let mut at = name_end;
    let bytes = tag.as_bytes();
    loop {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] == b'>' || bytes[at] == b'/' {
            break;
        }
        let name_start = at;
        while at < bytes.len() && bytes[at] != b'=' && !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let name = &tag[name_start..at];
        while at < bytes.len() && bytes[at] != b'"' && bytes[at] != b'\'' {
            at += 1;
        }
        let Some(&quote) = bytes.get(at) else { break };
        let value_start = at + 1;
        let Some(length) = tag[value_start..].find(char::from(quote)) else {
            break;
        };
        let value_end = value_start + length;
        if name == "style" {
            let value = tag[value_start..value_end].trim_end();
            let joint = if value.is_empty() || value.ends_with(';') {
                ""
            } else {
                ";"
            };
            return (start + value_end, format!("{joint}{said}"));
        }
        at = value_end + 1;
    }
    (start + name_end, format!(" style=\"{said}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `svg` drawn on `ground` as the helper draws it: read, written out
    /// again, made legible.
    fn made(svg: &str, ground: [u8; 3]) -> String {
        let marked = mark(svg).unwrap();
        let tree = usvg::Tree::from_str(&marked.svg, &usvg::Options::default()).unwrap();
        let written = tree.to_string(&usvg::WriteOptions::default());
        legible(&tree, &marked, ground, Floors::NORMAL, &written)
    }

    /// The start tag of the part named `id` in `svg`.
    fn tag<'a>(svg: &'a str, id: &str) -> &'a str {
        let at = svg.find(&format!("id=\"{id}\"")).unwrap();
        let start = svg[..at].rfind('<').unwrap();
        &svg[start..start + svg[start..].find('>').unwrap()]
    }

    #[test]
    fn a_faint_line_is_made_to_read_and_one_that_reads_is_left() {
        // Mermaid's way: a class's color, marked `!important`.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<style>.edge { stroke: #333333 !important }</style>
<path id="edge" class="edge" d="M 0 50 L 100 50" fill="none"/>
<path id="white" d="M 0 20 L 100 20" stroke="#ffffff" fill="none"/>
<g class="grid"><path id="grid" d="M 0 80 L 100 80" stroke="#303030" fill="none"/></g>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        // The edge, its class's color too dark on a dark page.
        let edge = tag(&made, "edge");
        let stroke = edge.split("stroke:#").nth(1).expect(&made);
        let color = u32::from_str_radix(&stroke[..6], 16).unwrap().to_be_bytes();
        let color = unit([color[1], color[2], color[3]]);
        assert!(ratio(color, unit([0x26; 3])) >= MARK.least, "{made}");
        // White reads, and a grid stays faint.
        assert!(!tag(&made, "white").contains("style"), "{made}");
        assert!(!tag(&made, "grid").contains("style"), "{made}");
    }

    #[test]
    fn an_outline_is_left_where_the_fill_tells_the_shape() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<rect id="blue" x="10" y="10" width="30" height="30" fill="#1060c0" stroke="#1060c0"/>
<rect id="dark" x="60" y="10" width="30" height="30" fill="#262626" stroke="#303030"/>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        assert!(!tag(&made, "blue").contains("style"), "{made}");
        assert!(tag(&made, "dark").contains("style=\"stroke:#"), "{made}");
    }

    #[test]
    fn a_style_is_added_to_or_made() {
        let tag = r#"<rect id="a" style="fill: red" x="1"/>"#;
        let (at, said) = styled(tag, 0, "fill:#000000;");
        let mut out = tag.to_owned();
        out.insert_str(at, &said);
        assert_eq!(
            out,
            r#"<rect id="a" style="fill: red;fill:#000000;" x="1"/>"#
        );
        let tag = r"<path d='M 0 0'/>";
        let (at, said) = styled(tag, 0, "stroke:#ffffff;");
        let mut out = tag.to_owned();
        out.insert_str(at, &said);
        assert_eq!(out, r#"<path style="stroke:#ffffff;" d='M 0 0'/>"#);
    }

    #[test]
    fn lightness_moves_the_least_toward_what_reads() {
        // Gray words on a dark page lighten; white on a pale slice
        // darkens, there being no lighter; white on a mid-tone one (a
        // pie's salmon) reads already, as APCA weighs it.
        let none = Tint::default();
        let dark = [unit([0x26; 3])];
        let new = unit(moved(unit([0x55; 3]), &dark, TEXT, 1., &none));
        assert!(apca(new, dark[0]).abs() >= TEXT.least && new[0] > 0.33);
        let pale = [unit([0xf0, 0xb0, 0xa8])];
        let new = unit(moved([1.; 3], &pale, TEXT, 1., &none));
        assert!(apca(new, pale[0]).abs() >= TEXT.least && new[0] < 0.5);
        assert_eq!(
            needed([1.; 3], 1., &[unit([0xbd, 0x62, 0x5a])], TEXT, 1., &none),
            None
        );
        // Where the desktop asks for more contrast, a light gray on a
        // dark page that reads (Lc 66) lightens to Lc 75; where no color
        // reaches it (a mid-tone bar), the better of black and white.
        let none = Tint::default();
        let dark = [unit([0x26; 3])];
        let gray = unit([0xc0; 3]);
        assert_eq!(
            needed(gray, 1., &dark, Floors::NORMAL.text, 1., &none),
            None
        );
        let more = unit(needed(gray, 1., &dark, Floors::MORE.text, 1., &none).unwrap());
        assert!(
            apca(more, dark[0]).abs() >= Floors::MORE.text.least,
            "{more:?}"
        );
        let bar = [unit([0x8a, 0x90, 0xdd])];
        let more = needed(unit([0x33; 3]), 1., &bar, Floors::MORE.text, 1., &none);
        assert_eq!(more, Some([0xff; 3]));
        // White words on a mid-tone read better than dark ones, as APCA
        // weighs them (WCAG 2's ratio says the reverse): Mermaid's white
        // on its Gantt bars stays white, and dark words there lighten.
        let bar = [unit([0x8a, 0x90, 0xdd])];
        assert_eq!(needed([1.; 3], 1., &bar, TEXT, 1., &Tint::default()), None);
        let new = unit(needed(unit([0x33; 3]), 1., &bar, TEXT, 1., &Tint::default()).unwrap());
        assert!(new[0] > 0.9, "{new:?}");
        // Hue kept: a red line stays red.
        let [r, g, b] = unit(moved(
            unit([0x60, 0x10, 0x10]),
            &dark,
            MARK,
            1.,
            &Tint::default(),
        ));
        assert!(r > 1.8 * g && r > 1.8 * b, "{r} {g} {b}");
        // A near black with a tint lightens to a gray, not to its hue
        // made vivid (a pie's darkest slice edged in red).
        let [r, g, b] = unit(moved(
            unit([0x1a, 0x0b, 0x0b]),
            &dark,
            MARK,
            1.,
            &Tint::default(),
        ));
        assert!(r - g.min(b) < 0.12, "{r} {g} {b}");
    }

    /// The color written in `tag`'s style for `what` (`fill`, `stroke`).
    fn styled_color(tag: &str, what: &str) -> [f64; 3] {
        let said = tag.split(&format!("{what}:#")).nth(1).expect(tag);
        let value = u32::from_str_radix(&said[..6], 16).unwrap().to_be_bytes();
        unit([value[1], value[2], value[3]])
    }

    #[test]
    fn what_a_group_fades_is_made_to_read_as_drawn() {
        // A line in a group at half opacity: its paint made opaque, the
        // group still fades it, and it must read so.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<g opacity="0.5"><path id="faded" d="M 0 50 L 100 50" stroke="#404040" fill="none"/></g>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        let color = styled_color(tag(&made, "faded"), "stroke");
        let ground = unit([0x26; 3]);
        assert!(
            ratio(over(color, 0.5, ground), ground) >= MARK.least,
            "{made}"
        );
    }

    #[test]
    fn an_arrow_s_head_reads_as_its_line_whatever_its_edge() {
        // Mermaid's marker: fill and stroke alike, at 2.5:1 on the page.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<defs><marker id="head" markerWidth="10" markerHeight="10" refX="5" refY="5" orient="auto">
<path id="tip" d="M 0 0 L 10 5 L 0 10 Z" fill="#666666" stroke="#666666"/></marker></defs>
<path id="line" d="M 0 50 L 90 50" stroke="#666666" fill="none" marker-end="url(#head)"/>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        // Its copy has no id: found by its outline.
        let at = made.find(r#"d="M 0 0 L 10 5 L 0 10 Z""#).expect(&made);
        let start = made[..at].rfind('<').unwrap();
        let tip = &made[start..at];
        assert_eq!(
            styled_color(tip, "fill"),
            styled_color(tip, "stroke"),
            "{made}"
        );
        assert!(
            ratio(styled_color(tip, "fill"), unit([0x26; 3])) >= MARK.least,
            "{made}"
        );
    }

    #[test]
    fn a_line_split_between_two_grounds_reads_on_both() {
        // Half on the page, half over a light band: what reads on one
        // alone is not enough.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<rect x="50" y="0" width="50" height="100" fill="#d0d0d0"/>
<path id="split" d="M 0 50 L 100 50" stroke="#e0e0e0" fill="none"/>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        let color = styled_color(tag(&made, "split"), "stroke");
        let page = unit([0x26; 3]);
        let band = unit([0xd0; 3]);
        // Both cannot reach 3:1 here; it reads on the page and is no
        // fainter on the band than it was.
        assert!(ratio(color, page) >= MARK.least, "{made}");
        assert!(ratio(color, band) >= ratio(unit([0xe0; 3]), band), "{made}");
    }

    #[test]
    fn a_hollow_arrow_s_head_reads_as_its_line() {
        // A class diagram's inheritance: a head drawn by its edge alone,
        // its fill clear, faint on a dark page.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<defs><marker id="head" markerWidth="10" markerHeight="10" refX="5" refY="5" orient="auto">
<path d="M 0 0 L 10 5 L 0 10 Z" fill="transparent" stroke="#444444"/></marker></defs>
<path d="M 0 50 L 90 50" stroke="#444444" fill="none" marker-end="url(#head)"/>
</svg>"##;
        let made = made(svg, [0x26; 3]);
        let at = made.find(r#"d="M 0 0 L 10 5 L 0 10 Z""#).expect(&made);
        let start = made[..at].rfind('<').unwrap();
        let head = &made[start..at];
        assert!(
            ratio(styled_color(head, "stroke"), unit([0x26; 3])) >= MARK.least,
            "{made}"
        );
    }

    #[test]
    fn no_part_is_colored_by_a_count_that_does_not_hold() {
        // Where the paths written are not those painted, nothing is
        // colored by its place.
        let written = r#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M 0 0 L 1 1"/></svg>"#;
        let placed = HashMap::from([(
            0,
            Change {
                stroke: Some([0, 0, 0]),
                ..Change::default()
            },
        )]);
        let out = apply(written, &HashMap::new(), &placed, 2);
        assert!(out.is_none_or(|out| !out.contains("style")));
        let out = apply(written, &HashMap::new(), &placed, 1).unwrap();
        assert!(out.contains("stroke:#000000"), "{out}");
    }

    #[test]
    fn a_label_drawn_through_use_keeps_its_box() {
        // Mermaid draws a label through `use`, whose copies resvg names
        // none of: its pale box is no arrow's head, and stays as it is;
        // its word still reads.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
<defs><g id="label"><rect x="0" y="0" width="40" height="24" fill="#e8e8e8" fill-opacity="0.8"/></g></defs>
<path d="M 0 50 L 90 50" stroke="#333333" fill="none"/>
<use href="#label" x="20" y="38"/>
</svg>"##;
        let made = made(svg, [0xfa; 3]);
        assert!(made.contains(r##"fill="#e8e8e8""##), "{made}");
        let at = made.find(r##"fill="#e8e8e8""##).unwrap();
        let start = made[..at].rfind('<').unwrap();
        assert!(!made[start..at].contains("style"), "{made}");
    }

    #[test]
    fn a_line_without_markers_lends_none_to_what_follows() {
        // `none`, or a link to nothing: resvg draws no markers, and the
        // label drawn next is no arrow's head.
        for end in [
            r#"marker-end="none""#,
            r#"marker-end="url(#gone)""#,
            r#"style="marker-end:none""#,
        ] {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
<defs><g id="label"><rect x="0" y="0" width="40" height="24" fill="#e8e8e8" fill-opacity="0.8"/></g></defs>
<path d="M 0 50 L 90 50" stroke="#333333" fill="none" {end}/>
<use href="#label" x="20" y="38"/>
</svg>"##
            );
            let made = made(&svg, [0xfa; 3]);
            let at = made.find(r##"fill="#e8e8e8""##).expect(&made);
            let start = made[..at].rfind('<').unwrap();
            assert!(!made[start..at].contains("style"), "{end}: {made}");
        }
    }
}
