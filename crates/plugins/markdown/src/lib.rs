//! Reading mode for Markdown and HTML files, and Jupyter notebooks; all
//! parsing and embedded image reads run on workers. All end as the same
//! semantic blocks, so they read alike, and all keep their source one
//! toggle away.
mod diagram;
mod markdown;
mod members;
mod notebook;
use skwir_core::{
    App, CancelToken,
    inspection::{InspectRequest, Inspection, InspectionKind},
    plugin::Plugin,
    preview::{Held, PreviewProvider, PreviewRequest},
    words,
};
use skwir_platform::mime::Types;
use skwir_platform::{inspection, inspection::limits::Bounds, rich_preview};
use std::path::Path;
use std::sync::Arc;
pub struct PreviewPlugin;
impl Plugin for PreviewPlugin {
    fn id(&self) -> &'static str {
        "markdown"
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(markdown_plugin_title = "Markdown, HTML and notebooks")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            markdown_plugin_description = "Read Markdown and HTML files and Jupyter notebooks as documents, with headings, tables, code, formulas, Mermaid diagrams and local images; switch to the source at any time. HTML is inert: no scripts, fonts or remote content"
        )
    }
    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Documents)
    }
    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        vec![
            skwir_platform::diagram::WORKER.requirement(words!(
                markdown_requirement_mermaid = "Mermaid diagrams drawn in Markdown",
                note = "What stops working without the Mermaid helper, in the settings' list of what a plugin needs."
            )),
            skwir_platform::math::WORKER.requirement(words!(
                markdown_requirement_math = "Formulas typeset in Markdown, notebooks and HTML",
                note = "What stops working without the formulas' helper, in the settings' list of what a plugin needs."
            )),
        ]
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Programs])
    }
    fn register(&self, app: &App) {
        app.previews.register(self.id(), Arc::new(Provider));
        app.thumbnails
            .register(self.id(), Arc::new(DiagramThumbnails));
    }
}

/// A Mermaid file's thumbnail: its diagram drawn in Mermaid's classic
/// colors, on white, as a file's picture looks the same in every window.
/// Only where nothing installed makes one.
struct DiagramThumbnails;
impl skwir_core::thumbs::ThumbnailProvider for DiagramThumbnails {
    fn id(&self) -> &'static str {
        "mermaid-files"
    }
    fn stage(&self) -> skwir_core::thumbs::Stage {
        skwir_core::thumbs::Stage::Fallback
    }
    /// By its name alone: asked on the window's thread, which looks for
    /// no helper (`thumbnail` does, on a worker).
    fn accepts(&self, req: &skwir_core::thumbs::ThumbRequest) -> bool {
        skwir_platform::diagram::is_named(&req.entry.path)
    }
    fn thumbnail(
        &self,
        req: &skwir_core::thumbs::ThumbRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<skwir_core::thumbs::Image>> {
        if skwir_platform::diagram::worker_path().is_none() {
            return Ok(None);
        }
        let path = req.entry.resolve()?;
        skwir_platform::thumb_providers::ensure_file(&path)?;
        let (source, _) = inspection::read_text(path.as_path(), Bounds::QUICK, cancel)?;
        let svg = skwir_platform::diagram::standalone(
            source.trim_end(),
            &skwir_core::inspection::DiagramLook::default(),
            cancel,
        )?;
        inspection::check(cancel)?;
        let drawn = inspection::drawing(&svg, Some(req.size.pixels()))?;
        Ok(Some(skwir_core::thumbs::Image {
            width: drawn.width,
            height: drawn.height,
            rgba: drawn.rgba.into(),
        }))
    }
}
/// What reading a document tells us for free: how long it is. What was left
/// out (an encoding assumed, blocks past `bounds`) is the notice.
fn measured(
    mut data: Inspection,
    encoding: inspection::Encoding,
    mut page: rich_preview::Page,
    bounds: Bounds,
) -> Inspection {
    // Each picture says what it opens as, alone (ADR-167).
    members::mark(&mut page.blocks);
    let words: usize = page
        .blocks
        .iter()
        .map(|block| block.text.split_whitespace().count())
        .sum();
    let headings = page.blocks.iter().filter(|block| block.heading > 0).count();
    data.details = inspection::details([
        (
            words!(
                markdown_detail_words = "Words",
                note = "A label in the preview's Properties: how many words the document holds."
            ),
            inspection::count(words),
        ),
        (
            words!(
                markdown_detail_headings = "Headings",
                note = "A label in the preview's Properties: how many headings the document holds."
            ),
            inspection::count(headings),
        ),
    ]);
    let own = std::mem::take(&mut data.notices);
    data.notices = encoding
        .notice()
        .into_iter()
        .chain(page.truncated.then(|| inspection::blocks_notice(bounds)))
        .chain(own)
        .collect();
    data.whole_available |= page.truncated && bounds.cut();
    data.direction = page.direction;
    data.blocks = page.blocks;
    data
}
/// What it reads, by the type the MIME database gives the file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Markdown,
    Html,
    Xhtml,
    Notebook,
    /// A file holding one Mermaid diagram (`diagram::is_named`).
    Diagram,
}

static MARKDOWN: Types = Types::new(&["text/markdown"]);
static HTML: Types = Types::new(&["text/html"]);
static XHTML: Types = Types::new(&["application/xhtml+xml"]);
static NOTEBOOK: Types = Types::new(&["application/x-ipynb+json"]);

fn format_of(req: &PreviewRequest) -> Option<Format> {
    let (path, mime) = (&req.entry.path, req.mime.as_deref());
    if skwir_platform::diagram::is_named(path) {
        return Some(Format::Diagram);
    }
    [
        (&MARKDOWN, Format::Markdown),
        (&HTML, Format::Html),
        (&XHTML, Format::Xhtml),
        (&NOTEBOOK, Format::Notebook),
    ]
    .into_iter()
    .find(|(types, _)| types.holds(path, mime))
    .map(|(_, format)| format)
}

struct Provider;
impl PreviewProvider for Provider {
    fn id(&self) -> &'static str {
        "markdown"
    }
    fn accepts(&self, req: &PreviewRequest) -> bool {
        format_of(req).is_some()
    }
    /// A picture the document named, beside it: the same containment as
    /// when it was named.
    fn picture(
        &self,
        req: &PreviewRequest,
        view: &InspectRequest,
        key: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<skwir_core::thumbs::Image>> {
        let held = req.held()?;
        if notebook::holds(key) && format_of(req) == Some(Format::Notebook) {
            let notebook = notebook::read(&held, Bounds::of(view), cancel)?;
            return Ok(notebook::decoded(&notebook, key));
        }
        let base = held.path().parent().unwrap_or(std::path::Path::new("."));
        // One a note embeds from its vault, from the vault's top.
        if let Some(below) = key.strip_prefix(markdown::IN_VAULT) {
            let top = markdown::Wiki::new(held.path()).and_then(|w| w.top().map(Path::to_owned));
            return Ok(top.and_then(|top| rich_preview::local_image(&top, below, cancel)));
        }
        Ok(rich_preview::local_image(base, key, cancel))
    }
    fn extract(
        &self,
        req: &PreviewRequest,
        view: &InspectRequest,
        target: &str,
        into: &std::path::Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<skwir_core::preview::Member>> {
        let Some(format) = format_of(req) else {
            return Ok(None);
        };
        members::extract(&req.held()?, format, view, target, into, cancel)
    }
    fn inspect(
        &self,
        req: &PreviewRequest,
        view: &InspectRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Inspection>> {
        // The source is the shared code view (the worker's fallback).
        if view.source {
            return Ok(None);
        }
        let Some(format) = format_of(req) else {
            return Ok(None);
        };
        let held = req.held()?;
        let bounds = Bounds::of(view);
        if format == Format::Notebook {
            return notebook(&held, bounds, &view.diagrams, cancel).map(Some);
        }
        let (source, encoding) = inspection::read_text(&held, bounds, cancel)?;
        if format == Format::Diagram {
            return Ok(Some(diagram_file(
                &source,
                encoding,
                bounds,
                &view.diagrams,
                cancel,
            )));
        }
        let path = held.path();
        let base = path.parent().unwrap_or(std::path::Path::new("."));
        // A format's name is its title, the same in every language.
        let (title, page, notices) = if format == Format::Markdown {
            let mut wiki = markdown::Wiki::new(path);
            let top = wiki.as_ref().and_then(|w| w.top().map(Path::to_owned));
            // A picture a note embeds from its vault is read from the
            // vault's top, and named as such for `picture`.
            let image = |href: &str| match href.strip_prefix(markdown::IN_VAULT) {
                Some(below) => match rich_preview::local_picture(top.as_deref()?, below, cancel)? {
                    skwir_core::inspection::Picture::Later { width, height, .. } => {
                        Some(skwir_core::inspection::Picture::Later {
                            key: href.to_owned(),
                            width,
                            height,
                        })
                    }
                    other => Some(other),
                },
                None => rich_preview::local_picture(base, href, cancel),
            };
            let page = markdown::parse_in(
                &source,
                bounds,
                &view.diagrams,
                cancel,
                image,
                wiki.as_mut(),
            )?;
            ("Markdown", page, Vec::new())
        } else {
            let markup = if format == Format::Xhtml {
                rich_preview::Markup::Xhtml
            } else {
                rich_preview::Markup::Html
            };
            (
                "HTML",
                rich_preview::html(
                    &source,
                    markup,
                    bounds,
                    cancel,
                    rich_preview::Local { base, cancel },
                )?,
                vec![words!(
                    markdown_html_reading_mode =
                        "Reading mode · scripts, fonts and remote content are not loaded",
                    note = "A note under an HTML file's preview: it is read as a document, inert."
                )],
            )
        };
        Ok(Some(measured(
            Inspection {
                kind: InspectionKind::Markdown,
                title: skwir_core::words::Words::as_written(title),
                source_available: true,
                notices,
                ..Inspection::default()
            },
            encoding,
            page,
            bounds,
        )))
    }
}

/// A file holding one Mermaid diagram, drawn as a page holding it alone:
/// its menu, its picture opened alone and why it is not drawn are a
/// page's; its source is one toggle away.
fn diagram_file(
    source: &str,
    encoding: inspection::Encoding,
    bounds: Bounds,
    look: &skwir_core::inspection::DiagramLook,
    cancel: &CancelToken,
) -> Inspection {
    let mut blocks = vec![skwir_core::inspection::Block {
        text: source.trim_end().to_owned(),
        code: true,
        language: Some(skwir_platform::diagram::LANGUAGE.into()),
        ..skwir_core::inspection::Block::default()
    }];
    skwir_platform::diagram::draw(&mut blocks, look, cancel);
    measured(
        Inspection {
            kind: InspectionKind::Markdown,
            title: words!(
                markdown_title_diagram = "Mermaid diagram",
                note = "The title of the preview of a file holding a Mermaid diagram (.mmd, .mermaid)."
            ),
            source_available: true,
            ..Inspection::default()
        },
        encoding,
        rich_preview::Page {
            blocks,
            truncated: false,
            direction: None,
        },
        bounds,
    )
}

/// A notebook read as a document: its Markdown, its code and outputs, and
/// its pictures beside it, pasted into its cells or drawn by its outputs.
fn notebook(
    held: &Arc<Held>,
    bounds: Bounds,
    look: &skwir_core::inspection::DiagramLook,
    cancel: &CancelToken,
) -> anyhow::Result<Inspection> {
    let value = notebook::read(held, bounds, cancel)?;
    let base = held.path().parent().unwrap_or(std::path::Path::new("."));
    let read = notebook::page(&value, bounds, Some(look), cancel, |href| {
        rich_preview::local_picture(base, href, cancel)
    })?;
    let mut data = measured(
        Inspection {
            kind: InspectionKind::Markdown,
            title: words!(
                markdown_title_notebook = "Notebook",
                note = "The title of a Jupyter notebook's preview."
            ),
            source_available: true,
            notices: if read.shortened > 0 {
                vec![words!(
                    markdown_outputs_shortened = "{ $count ->
                        [one] { $count } output
                       *[other] { $count } outputs
                    } shortened to their first lines",
                    count = read.shortened,
                    note = "A note under a notebook: the results of its cells that printed too many lines are cut."
                )]
            } else {
                Vec::new()
            },
            whole_available: read.shortened > 0 && bounds.cut(),
            ..Inspection::default()
        },
        inspection::Encoding::Utf8,
        read.page,
        bounds,
    );
    data.details.extend(inspection::details([
        (
            words!(
                markdown_detail_cells = "Cells",
                note = "A label in the preview's Properties: how many cells a Jupyter notebook holds."
            ),
            inspection::count(read.cells),
        ),
        (
            words!(
                markdown_detail_language = "Language",
                note = "A label in the preview's Properties: the programming language a notebook's code is in."
            ),
            read.language,
        ),
        (
            words!(
                markdown_detail_kernel = "Kernel",
                note = "A label in the preview's Properties: the Jupyter kernel a notebook runs on."
            ),
            read.kernel,
        ),
    ]));
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::inspection::DiagramLook;

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn formats_are_known_by_type() {
        let format = |name: &str| {
            format_of(&PreviewRequest {
                entry: skwir_core::op::EntryRef::new(skwir_core::FileId::new(1, 1), name),
                mime: None,
                page: 1,
                seconds: None,
                max_side: 64,
                text_size: None,
                fit: None,
                held: skwir_core::preview::HeldSlot::default(),
            })
        };
        assert!(format("a.md") == Some(Format::Markdown));
        assert!(format("a.mkd") == Some(Format::Markdown));
        assert!(format("a.htm") == Some(Format::Html));
        assert!(format("a.xhtml") == Some(Format::Xhtml));
        assert!(format("a.ipynb") == Some(Format::Notebook));
        assert!(format("a.txt").is_none());
    }

    /// `bytes` read as a Markdown file named `name`, from what the preview
    /// holds (ADR-101): its path leads nowhere, so a read of it fails.
    fn read_as(name: &str, bytes: &[u8], view: &InspectRequest) -> Option<Inspection> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gone").join(name);
        let request = PreviewRequest::holding(path, bytes, Some("text/markdown"));
        Provider
            .inspect(&request, view, &CancelToken::new())
            .unwrap()
    }
    fn read(name: &str, bytes: &[u8]) -> Inspection {
        read_as(name, bytes, &InspectRequest::default()).unwrap()
    }

    /// A picture a note embeds from its vault's top (`![[name]]`) is
    /// named for later from there, and decoded from there when seen: never
    /// read as beside the note, where it is not.
    #[test]
    fn a_picture_embedded_from_the_vault_is_decoded_from_its_top() {
        let png = [
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xda, 0x63, 0xfc, 0xcf, 0xc0, 0x50, 0x0f, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xa9,
            0x8c, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let vault = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(vault.path().join(".obsidian")).unwrap();
        std::fs::create_dir_all(vault.path().join("Notes")).unwrap();
        std::fs::write(vault.path().join("a dot's picture.png"), png).unwrap();
        let note = vault.path().join("Notes/a note.md");
        let request = PreviewRequest::holding(
            note,
            b"![[a dot's picture.png|8]]\n".to_vec(),
            Some("text/markdown"),
        );
        let data = Provider
            .inspect(&request, &InspectRequest::default(), &CancelToken::new())
            .unwrap()
            .unwrap();
        let Some(skwir_core::inspection::Picture::Later { key, width, height }) =
            &data.blocks[0].picture
        else {
            panic!("named for later: {:?}", data.blocks[0]);
        };
        assert_eq!((*width, *height), (8, 8), "at the width asked");
        assert_eq!(key, "obsidian-vault:a dot's picture.png");
        let image = Provider
            .picture(
                &request,
                &InspectRequest::default(),
                key,
                &CancelToken::new(),
            )
            .unwrap()
            .expect("decoded from the vault's top");
        assert_eq!((image.width, image.height), (1, 1));
    }

    #[test]
    fn a_marked_or_legacy_readme_still_starts_with_its_title() {
        let data = read("README.md", "\u{feff}# T\u{ed}tulo\n\nText.\n".as_bytes());
        assert_eq!(data.blocks[0].heading, 1);
        assert_eq!(data.blocks[0].text, "T\u{ed}tulo");
        assert!(data.notices.is_empty());
        let data = read("notes caf\u{e9}.md", b"# Caf\xe9\n");
        assert_eq!(data.blocks[0].text, "Caf\u{e9}");
        assert_eq!(
            data.notice().map(|said| said.english()).as_deref(),
            Some("Read as Windows-1252")
        );
    }

    #[test]
    fn a_long_changelog_shows_its_start_and_says_so() {
        let changelog = "- a change\n".repeat(3000);
        let data = read("CHANGELOG.md", changelog.as_bytes());
        assert_eq!(data.blocks.len(), inspection::limits::BLOCKS);
        assert_eq!(data.notices, [inspection::blocks_notice(Bounds::QUICK)]);
        assert!(data.whole_available, "Full preview shows the rest");
        let whole = InspectRequest {
            whole: true,
            ..InspectRequest::default()
        };
        let data = read_as("CHANGELOG.md", changelog.as_bytes(), &whole).unwrap();
        assert_eq!(data.blocks.len(), 3000);
        assert!(data.notices.is_empty() && !data.whole_available);
        let source = InspectRequest {
            source: true,
            ..InspectRequest::default()
        };
        assert!(
            read_as("CHANGELOG.md", changelog.as_bytes(), &source).is_none(),
            "the source is the shared code view"
        );
    }

    #[test]
    fn a_notebook_reads_as_its_markdown_code_and_outputs() {
        // A 1 × 1 PNG, as a notebook stores a plot.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {
                "kernelspec": {"name": "python3", "display_name": "Python 3", "language": "python"}
            },
            "cells": [
                {"cell_type": "markdown", "source": ["# Café results\n", "Some *text*."]},
                {"cell_type": "code", "execution_count": 1,
                 "source": "print('```')\nvalue = 1 + 1",
                 "outputs": [
                    {"output_type": "stream", "name": "stdout", "text": ["```\n"]},
                    {"output_type": "execute_result", "execution_count": 1,
                     "data": {"text/plain": ["2"]}, "metadata": {}},
                    {"output_type": "display_data",
                     "data": {"image/png": png, "text/plain": ["<Figure>"]}, "metadata": {}},
                    {"output_type": "error", "ename": "ValueError", "evalue": "bad",
                     "traceback": ["\u{1b}[0;31mValueError\u{1b}[0m", "bad value"]}
                 ]},
                {"cell_type": "raw", "source": "not for reading"}
            ]
        });
        // Held for a path that leads nowhere: the notebook and the plot it
        // drew are read from what the preview holds (ADR-101).
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("gone/a notebook’s name.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let data = notebook(
            &request.held().unwrap(),
            Bounds::QUICK,
            &DiagramLook::default(),
            &CancelToken::new(),
        )
        .unwrap();
        assert_eq!(data.blocks[0].heading, 1);
        assert_eq!(data.blocks[0].text, "Café results");
        let code: Vec<_> = data
            .blocks
            .iter()
            .filter(|block| block.code)
            .map(|block| (block.language.as_deref(), block.text.as_str()))
            .collect();
        assert_eq!(
            code,
            [
                (Some("python"), "print('```')\nvalue = 1 + 1"),
                // A printed fence stays text, and a traceback loses its colours.
                (Some("output"), "```"),
                (Some("output"), "2"),
                (Some("output"), "ValueError\nbad value"),
            ]
        );
        assert!(
            !data
                .blocks
                .iter()
                .any(|block| block.text.contains("not for reading"))
        );
        let key = data
            .blocks
            .iter()
            .find_map(|block| match &block.picture {
                Some(skwir_core::inspection::Picture::Later {
                    key,
                    width: 1,
                    height: 1,
                }) => Some(key.clone()),
                _ => None,
            })
            .expect("the plot is named for later");
        let image = Provider
            .picture(
                &request,
                &InspectRequest::default(),
                &key,
                &CancelToken::new(),
            )
            .unwrap()
            .expect("decoded when seen");
        assert_eq!((image.width, image.height), (1, 1));
        let fact = |label: &str| {
            data.details
                .iter()
                .find(|d| d.label.english() == label)
                .map(|d| d.value.clone())
        };
        assert_eq!(fact("Cells").as_deref(), Some("3"));
        assert_eq!(fact("Language").as_deref(), Some("python"));
        assert_eq!(fact("Kernel").as_deref(), Some("Python 3"));
    }

    /// A result shown as its HTML still counts among the bundles holding a
    /// picture, so the plot after it is the one named.
    #[test]
    fn a_plot_after_a_result_shown_otherwise_is_named_by_its_place() {
        let one = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let two = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAIGNIUk0AAHomAACAhAAA+gAAAIDoAAB1MAAA6mAAADqYAAAXcJy6UTwAAAAGYktHRAD/AP8A/6C9p5MAAAAPSURBVAjXY/zPwMDAwAAABggBAcOaYMUAAAAASUVORK5CYII=";
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {},
            "cells": [{"cell_type": "code", "source": "show()", "outputs": [
                {"output_type": "display_data",
                 "data": {"text/html": "<p>Shown as HTML</p>", "image/png": one}},
                {"output_type": "display_data", "data": {"image/png": two}}
            ]}]
        });
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("plots.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let data = notebook(
            &request.held().unwrap(),
            Bounds::QUICK,
            &DiagramLook::default(),
            &CancelToken::new(),
        )
        .unwrap();
        assert!(
            data.blocks
                .iter()
                .any(|block| block.text == "Shown as HTML")
        );
        let keys: Vec<_> = data
            .blocks
            .iter()
            .filter_map(|block| match &block.picture {
                Some(skwir_core::inspection::Picture::Later { key, .. }) => Some(key.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(keys.len(), 1);
        let image = Provider
            .picture(
                &request,
                &InspectRequest::default(),
                &keys[0],
                &CancelToken::new(),
            )
            .unwrap()
            .unwrap();
        assert_eq!((image.width, image.height), (2, 1), "the second plot");
    }

    /// What a cell returns is typeset as JupyterLab typesets it: HTML by its
    /// MathJax (`$` included, `\$` a dollar, what pandas marks
    /// `tex2jax_ignore` left alone), Markdown as cells are read.
    #[test]
    fn a_notebook_s_outputs_have_their_math_typeset_as_jupyterlab_does() {
        let Some(worker) = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file())
        else {
            eprintln!("skipped: skwir-math-worker is not built");
            return;
        };
        // SAFETY: no other thread of this test process reads the
        // environment; nextest runs each test in a process of its own.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("SKWIR_MATH_WORKER", worker);
        }
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {},
            "cells": [
                {"cell_type": "code", "source": "show()", "outputs": [
                    {"output_type": "display_data",
                     "data": {"text/html": "<p>A rate $r$ for \\$5.</p>", "text/plain": "rate"}},
                    {"output_type": "execute_result",
                     "data": {"text/html": "<table class=\"dataframe tex2jax_ignore\"><tr><td>$5</td><td>$10</td></tr></table>",
                              "text/plain": "prices"}},
                    {"output_type": "display_data",
                     "data": {"text/markdown": "Let \\\\(m\\\\) be.", "text/plain": "m"}}
                ]}
            ]
        });
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("outputs.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let data = notebook(
            &request.held().unwrap(),
            Bounds::QUICK,
            &DiagramLook::default(),
            &CancelToken::new(),
        )
        .unwrap();
        let shown: Vec<(String, usize)> = data
            .blocks
            .iter()
            .filter(|block| !block.code)
            .map(|block| {
                let drawn = block.runs.iter().filter(|run| {
                    run.drawing
                        .as_ref()
                        .is_some_and(|drawing| !drawing.svg.is_empty())
                });
                (block.said(0..block.text.len()).into_owned(), drawn.count())
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("A rate $r$ for $5.".to_owned(), 1),
                ("$5\t$10".to_owned(), 0),
                ("Let $m$ be.".to_owned(), 1),
            ]
        );
    }

    /// The math Jupyter shows, in cells and in what sympy prints, drawn where
    /// the helper is built; its TeX, as code, where it is not.
    #[test]
    fn a_notebook_s_formulas_are_jupyter_s() {
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {},
            "cells": [
                {"cell_type": "markdown",
                 "source": "Let \\\\(a\\\\) and $b$; `$c$` stays.\n\n\\begin{equation}x = 1\\end{equation}"},
                {"cell_type": "code", "source": "integrate(x**2)", "outputs": [
                    {"output_type": "execute_result",
                     "data": {"text/latex": "$\\displaystyle \\frac{x^{3}}{3}$", "text/plain": "x**3/3"}}
                ]}
            ]
        });
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("maths.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let read = || {
            notebook(
                &request.held().unwrap(),
                Bounds::QUICK,
                &DiagramLook::default(),
                &CancelToken::new(),
            )
            .unwrap()
        };
        let said = |data: &Inspection| -> Vec<String> {
            data.blocks
                .iter()
                .filter(|block| !block.code || block.language.as_deref() == Some("latex"))
                .map(|block| block.said(0..block.text.len()).into_owned())
                .collect()
        };
        let worker = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("skwir-math-worker")))
            .filter(|path| path.is_file());
        if let Some(worker) = &worker {
            // SAFETY: no other thread of this test process reads the
            // environment; nextest runs each test in a process of its own.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("SKWIR_MATH_WORKER", worker);
            }
            let data = read();
            let drawn = data
                .blocks
                .iter()
                .flat_map(|block| &block.runs)
                .filter(|run| run.drawing.is_some())
                .count();
            assert_eq!(drawn, 4, "a, b, the equation and the result");
            assert_eq!(
                said(&data),
                [
                    "Let $a$ and $b$; $c$ stays.",
                    "$$\\begin{equation}x = 1\\end{equation}$$",
                    "$\\displaystyle \\frac{x^{3}}{3}$",
                ]
            );
        } else {
            eprintln!("drawn: skipped, skwir-math-worker is not built");
        }
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("SKWIR_MATH_WORKER", "/nonexistent/skwir-math-worker");
        }
        let data = read();
        assert_eq!(
            said(&data),
            [
                "Let $a$ and $b$; $c$ stays.",
                "\\begin{equation}x = 1\\end{equation}",
                "$\\displaystyle \\frac{x^{3}}{3}$",
            ],
            "the TeX, as code, where nothing draws it"
        );
    }

    #[test]
    fn a_notebook_shows_html_results_and_pictures_pasted_into_cells() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        // A table as pandas writes one: a stylesheet with a blank line in
        // it, which would end an HTML block written into Markdown.
        let frame = "<div>\n<style scoped>\n    .dataframe tbody tr th {\n        vertical-align: top;\n    }\n\n    .dataframe thead th {\n        text-align: right;\n    }\n</style>\n<table border=\"1\" class=\"dataframe\">\n  <thead>\n    <tr style=\"text-align: right;\">\n      <th></th>\n      <th>café</th>\n    </tr>\n  </thead>\n  <tbody>\n    <tr>\n      <th>0</th>\n      <td>42</td>\n    </tr>\n  </tbody>\n</table>\n</div>";
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {"language_info": {"name": "python"}},
            "cells": [
                {"cell_type": "markdown", "source": "# Results\n\n![a shot](attachment:shot%20one.png)\n\n![](attachment:gone.png)",
                 "attachments": {"shot one.png": {"image/png": png}}},
                // A fence this cell leaves open never takes the next.
                {"cell_type": "markdown", "source": "```\nleft open"},
                {"cell_type": "markdown", "source": "# Results"},
                {"cell_type": "code", "source": "frame",
                 "outputs": [
                    {"output_type": "execute_result",
                     "data": {"text/html": frame, "text/plain": "   café\n0    42"}},
                    // Drawn by a script: nothing inert, its text stands for it.
                    {"output_type": "display_data",
                     "data": {"text/html": "<div id=\"chart\"></div><script>draw()</script>",
                              "text/plain": "<Chart>"}}
                 ]}
            ]
        });
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("results.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let data = notebook(
            &request.held().unwrap(),
            Bounds::QUICK,
            &DiagramLook::default(),
            &CancelToken::new(),
        )
        .unwrap();
        let headings: Vec<_> = data
            .blocks
            .iter()
            .filter(|block| block.heading > 0)
            .map(|block| (block.text.as_str(), block.anchors.clone()))
            .collect();
        assert_eq!(
            headings,
            [
                ("Results", vec!["results".to_owned()]),
                ("Results", vec!["results-1".to_owned()]),
            ],
            "each cell is read apart, its targets unique in the page"
        );
        let rows: Vec<_> = data
            .blocks
            .iter()
            .filter_map(|block| match &block.kind {
                skwir_core::inspection::BlockKind::TableRow { header, .. } => {
                    Some((*header, block.text.as_str()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(rows[0].0 && rows[0].1.contains("café"), "{rows:?}");
        assert!(rows[1].1.contains("42"), "{rows:?}");
        let code: Vec<_> = data
            .blocks
            .iter()
            .filter(|block| block.code)
            .map(|block| (block.language.as_deref(), block.text.as_str()))
            .collect();
        assert_eq!(
            code,
            [
                (None, "left open"),
                (Some("python"), "frame"),
                (Some("output"), "<Chart>"),
            ],
            "a table shown is not printed again; the stylesheet is not text"
        );
        let pictures: Vec<_> = data
            .blocks
            .iter()
            .filter_map(|block| match &block.picture {
                Some(skwir_core::inspection::Picture::Later { key, .. }) => Some(key.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            pictures.len(),
            1,
            "an attachment the cell lacks shows nothing"
        );
        let image = Provider
            .picture(
                &request,
                &InspectRequest::default(),
                &pictures[0],
                &CancelToken::new(),
            )
            .unwrap()
            .expect("decoded from the notebook when seen");
        assert_eq!((image.width, image.height), (1, 1));
        assert!(
            data.blocks.iter().any(|block| block.alt == "a shot"),
            "the picture keeps its description"
        );
    }
}
