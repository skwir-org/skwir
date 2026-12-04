//! A presentation's text (`keys::TEXT`, ADR-091): its slides' words, a part
//! each, in the order they are shown. `PowerPoint`'s (`.pptx` and its kin)
//! and Impress's (`.odp`), which the preview shows as pages
//! (`LibreOffice`), are read here from the XML in their zip, as Word's and
//! `OpenDocument`'s texts are: each member within `limits::BINARY_INPUT`
//! and parsed within the node limit every document shares, the slides read
//! no further than the text field keeps, nor past
//! `limits::CONTAINER_EXPANSION` inflated together. What a slide show
//! leaves out is not read: a hidden slide, the speaker's notes, comments.
use crate::docx;
use crate::package::{self, Package, Part};
use roxmltree::Node;
use skwir_core::CancelToken;
use skwir_core::preview::FileSource;
use skwir_platform::inspection::{self, limits};
use skwir_platform::mime::Types;
use std::path::Path;

/// `PowerPoint`'s presentations, shows and templates, with macros or
/// without.
pub(crate) const POWERPOINT_TYPES: &[&str] = &[
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
    "application/vnd.openxmlformats-officedocument.presentationml.template",
    "application/vnd.ms-powerpoint.presentation.macroEnabled.12",
    "application/vnd.ms-powerpoint.slideshow.macroEnabled.12",
    "application/vnd.ms-powerpoint.template.macroEnabled.12",
];
/// Impress's presentations and templates, packages both.
pub(crate) const IMPRESS_TYPES: &[&str] = &[
    "application/vnd.oasis.opendocument.presentation",
    "application/vnd.oasis.opendocument.presentation-template",
];
static POWERPOINT: Types = Types::new(POWERPOINT_TYPES);
static IMPRESS: Types = Types::new(IMPRESS_TYPES);

/// A presentation's format, by type (AGENTS.md, "Types").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Deck {
    PowerPoint,
    Impress,
}

impl Deck {
    /// The format of the presentation at `path`, typed `mime`, else by its
    /// name (`mime::of_request`).
    pub(crate) fn of(path: &Path, mime: Option<&str>) -> Option<Deck> {
        let mime = skwir_platform::mime::of_request(path, mime)?;
        if POWERPOINT.contains(mime.as_str()) {
            Some(Deck::PowerPoint)
        } else if IMPRESS.contains(mime.as_str()) {
            Some(Deck::Impress)
        } else {
            None
        }
    }
}

/// Each slide's text, in the order the presentation shows them: a
/// paragraph a line. Empty for a zip that holds no presentation, or one
/// whose text is encrypted.
pub(crate) fn text<S: FileSource + ?Sized>(
    file: &S,
    deck: Deck,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<String>> {
    let mut package = Package::open(file, cancel)?;
    let mut read = Read::default();
    match deck {
        Deck::PowerPoint => powerpoint(&mut package, &mut read, cancel)?,
        Deck::Impress => impress(&mut package, &mut read, cancel)?,
    }
    Ok(read.slides)
}

/// What was read so far: the slides' texts, and how much was inflated
/// and kept, which ends the reading at its bounds.
#[derive(Default)]
struct Read {
    slides: Vec<String>,
    inflated: usize,
    kept: usize,
}

impl Read {
    /// Whether no more is read: the text field keeps no more, or the
    /// members read together inflated past what a container may.
    fn done(&self) -> bool {
        self.kept >= skwir_core::fields::TEXT_MAX
            || self.inflated as u64 >= limits::CONTAINER_EXPANSION
    }

    /// Member `name` as text, counted, if it is there.
    fn member(
        &mut self,
        package: &mut Package,
        name: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<String>> {
        let text = package.text(name, Part::Text, cancel)?;
        self.inflated += text.as_ref().map_or(0, String::len);
        Ok(text)
    }

    fn slide(&mut self, text: String) {
        self.kept += text.len();
        self.slides.push(text);
    }
}

const P: [&str; 2] = [
    "http://schemas.openxmlformats.org/presentationml/2006/main",
    "http://purl.oclc.org/ooxml/presentationml/main",
];

/// A `PowerPoint` presentation's slides, in the order its slide list names
/// them (`p:sldIdLst`), each through its relationship.
fn powerpoint(package: &mut Package, read: &mut Read, cancel: &CancelToken) -> anyhow::Result<()> {
    let main = docx::related(package, "", "officeDocument", cancel)
        .unwrap_or_else(|| "ppt/presentation.xml".into());
    let Some(presentation) = read.member(package, &main, cancel)? else {
        return Ok(());
    };
    let rels = docx::rels(package, &main, cancel)?;
    let doc = package::xml(&presentation)?;
    let slides: Vec<String> = docx::child(doc.root_element(), &P, "sldIdLst")
        .into_iter()
        .flat_map(|list| list.children().filter(|c| docx::is(*c, &P, "sldId")))
        .filter_map(|slide| {
            let (target, external) = rels.get(docx::attr(slide, &docx::R, "id")?)?;
            (!external && !target.is_empty()).then(|| target.clone())
        })
        .collect();
    // A slide listed twice is shown twice, but read once.
    let mut seen = std::collections::HashSet::new();
    for name in slides {
        inspection::check(cancel)?;
        if read.done() {
            break;
        }
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(xml) = read.member(package, &name, cancel)? else {
            continue;
        };
        let doc = package::xml(&xml)?;
        let root = doc.root_element();
        // `show` is a boolean, written either way.
        if matches!(root.attribute("show"), Some("0" | "false")) {
            continue;
        }
        let mut lines = Vec::new();
        drawn(root, 0, &mut lines);
        read.slide(lines.join("\n"));
    }
    Ok(())
}

/// The paragraphs (`a:p`) drawn below `node`, in order, a line each: what
/// another program would draw instead of a choice is not read twice
/// (`mc:Fallback`). What nests past `limits::XML_DEPTH` is left out.
fn drawn(node: Node<'_, '_>, depth: usize, lines: &mut Vec<String>) {
    if depth > limits::XML_DEPTH {
        return;
    }
    for child in node.children().filter(Node::is_element) {
        if docx::is(child, &docx::A, "p") {
            let mut line = String::new();
            runs(child, depth + 1, &mut line);
            if !line.trim().is_empty() {
                lines.push(line);
            }
        } else if !docx::is(child, &docx::MC, "Fallback") {
            drawn(child, depth + 1, lines);
        }
    }
}

/// The text of a paragraph's runs and fields (`a:t`), a break a line.
fn runs(node: Node<'_, '_>, depth: usize, line: &mut String) {
    if depth > limits::XML_DEPTH {
        return;
    }
    for child in node.children().filter(Node::is_element) {
        if docx::is(child, &docx::A, "t") {
            line.push_str(child.text().unwrap_or_default());
        } else if docx::is(child, &docx::A, "br") {
            line.push('\n');
        } else if !docx::is(child, &docx::MC, "Fallback") {
            runs(child, depth + 1, line);
        }
    }
}

const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const STYLE: &str = "urn:oasis:names:tc:opendocument:xmlns:style:1.0";
const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const DRAW: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";
const PRESENTATION: &str = "urn:oasis:names:tc:opendocument:xmlns:presentation:1.0";

fn is(node: Node<'_, '_>, ns: &str, local: &str) -> bool {
    node.is_element() && node.tag_name().name() == local && node.tag_name().namespace() == Some(ns)
}

fn child<'a, 'i>(node: Node<'a, 'i>, ns: &str, local: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| is(*c, ns, local))
}

/// An Impress presentation's slides (`draw:page`), in their order, but
/// those its page style hides.
fn impress(package: &mut Package, read: &mut Read, cancel: &CancelToken) -> anyhow::Result<()> {
    if let Some(manifest) = package.text("META-INF/manifest.xml", Part::Manifest, cancel)?
        && manifest.contains("encryption-data")
    {
        return Ok(());
    }
    let Some(content) = read.member(package, "content.xml", cancel)? else {
        return Ok(());
    };
    let doc = package::xml(&content)?;
    let root = doc.root_element();
    // The page styles that hide a slide.
    let hidden: std::collections::HashSet<&str> = child(root, OFFICE, "automatic-styles")
        .into_iter()
        .flat_map(|styles| styles.children().filter(|s| is(*s, STYLE, "style")))
        .filter(|style| {
            child(*style, STYLE, "drawing-page-properties")
                .is_some_and(|p| p.attribute((PRESENTATION, "visibility")) == Some("hidden"))
        })
        .filter_map(|style| style.attribute((STYLE, "name")))
        .collect();
    let pages = child(root, OFFICE, "body")
        .and_then(|body| child(body, OFFICE, "presentation"))
        .into_iter()
        .flat_map(|shown| shown.children().filter(|p| is(*p, DRAW, "page")));
    for page in pages {
        inspection::check(cancel)?;
        if read.done() {
            break;
        }
        if page
            .attribute((DRAW, "style-name"))
            .is_some_and(|style| hidden.contains(style))
        {
            continue;
        }
        let mut lines = Vec::new();
        paragraphs(page, 0, &mut lines);
        read.slide(lines.join("\n"));
    }
    Ok(())
}

/// The paragraphs and headings below `node`, in order, a line each: not
/// the speaker's notes, nor a comment.
fn paragraphs(node: Node<'_, '_>, depth: usize, lines: &mut Vec<String>) {
    if depth > limits::XML_DEPTH {
        return;
    }
    for child in node.children().filter(Node::is_element) {
        if is(child, TEXT, "p") || is(child, TEXT, "h") {
            let mut line = String::new();
            spans(child, depth + 1, &mut line);
            if !line.trim().is_empty() {
                lines.push(line);
            }
        } else if !is(child, PRESENTATION, "notes") && !is(child, OFFICE, "annotation") {
            paragraphs(child, depth + 1, lines);
        }
    }
}

/// The most spaces one `text:s` stands for: a file may claim millions.
const SPACES: usize = 64;

/// A paragraph's text: its words, spans and links, spaces, tabs and
/// breaks as they are written (`text:s`, `text:tab`, `text:line-break`).
fn spans(node: Node<'_, '_>, depth: usize, line: &mut String) {
    if depth > limits::XML_DEPTH {
        return;
    }
    for child in node.children() {
        if child.is_text() {
            line.push_str(child.text().unwrap_or_default());
        } else if is(child, TEXT, "s") {
            let count = child
                .attribute((TEXT, "c"))
                .and_then(|c| c.parse::<usize>().ok())
                .unwrap_or(1);
            line.extend(std::iter::repeat_n(' ', count.min(SPACES)));
        } else if is(child, TEXT, "tab") {
            line.push('\t');
        } else if is(child, TEXT, "line-break") {
            line.push('\n');
        } else if child.is_element() && !is(child, OFFICE, "annotation") {
            spans(child, depth + 1, line);
        }
    }
}
