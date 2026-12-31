//! A text document's words as core's text field (`keys::TEXT`, ADR-091),
//! read by the reading mode's own readers under its quick bounds: skwir's
//! for Word and `OpenDocument`, a part of the text for each part the
//! reading mode shows, its notes after the last; Pandoc's for RTF, and
//! for a file skwir does not read, in one part. The Text documents setting
//! changes how a document is shown, never its words: what skwir and Pandoc
//! both read is read by skwir, whatever it says. A presentation, which the
//! preview shows as pages, has its slides' text read by skwir (`slides`).
use crate::pandoc::ToHtml as _;
use std::{ffi::OsStr, path::Path, sync::Arc};

use skwir_core::{
    CancelToken,
    entry::{Value, keys},
    fields::{self, FieldProvider},
    inspection::Picture,
    preview::{self, Held},
};
use skwir_platform::{inspection::limits::Bounds, rich_preview};

use crate::{Engine, Format, builtin, docx, odt, package, pandoc, slides};

/// A Word, `OpenDocument` or RTF document's text, or a presentation's.
pub(crate) struct Text;

impl FieldProvider for Text {
    fn id(&self) -> &'static str {
        "documents-text"
    }
    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT]
    }
    /// The reading mode's rule (`Reading::accepts`), by the type its name
    /// says: a format it reads, or a presentation. Whether its reader is
    /// installed is asked when it is read.
    fn accepts(&self, key: &str, name: &OsStr) -> bool {
        let name = Path::new(name);
        key == keys::TEXT
            && (Format::of(name, None).is_some() || slides::Deck::of(name, None).is_some())
    }
    /// A presentation's slides, a document's sections as the reading
    /// mode parts them (ADR-178).
    fn parts(&self, name: &OsStr) -> Option<fields::Part> {
        Some(if slides::Deck::of(Path::new(name), None).is_some() {
            fields::Part::Slide
        } else {
            fields::Part::Section
        })
    }
    fn read(&self, key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        if key != keys::TEXT {
            return Ok(None);
        }
        text(&Arc::new(Held::open(path, preview::WHOLE)?), cancel)
    }
    /// Read from what was held, as the preview reads it (ADR-101): Pandoc
    /// alone is handed a path, the one what is held gives a program.
    fn read_held(
        &self,
        asked: &[&str],
        held: &Arc<Held>,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        asked
            .iter()
            .map(|key| {
                if *key == keys::TEXT {
                    text(held, cancel)
                } else {
                    Ok(None)
                }
            })
            .collect()
    }
}

/// The text of the document `held`, typed by its name: `None` for one
/// that holds none, or is not the document its type says (a `.docx` that
/// is no zip). An error where Pandoc, which it needs, is not installed: it
/// may be later.
fn text(held: &Arc<Held>, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
    if let Some(deck) = slides::Deck::of(held.path(), None) {
        if !package::is_zip(held) {
            return Ok(None);
        }
        return Ok(fields::text_of(slides::text(held, deck, cancel)?));
    }
    let Some(format) = Format::of(held.path(), None) else {
        return Ok(None);
    };
    let parts = match builtin(held, format) {
        Some(Engine::Word) => docx::text(held, cancel)?,
        Some(Engine::OpenDocument) => odt::text(held, cancel)?,
        Some(Engine::Pandoc(..)) | None => {
            if !format.starts(held) {
                return Ok(None);
            }
            let format = format.pandoc();
            let tool = pandoc::Pandoc::find()
                .filter(|tool| tool.reads(format))
                .ok_or_else(|| anyhow::anyhow!(crate::no_reader()))?;
            vec![by_pandoc(held, &tool, format, cancel)?]
        }
    };
    Ok(fields::text_of(parts))
}

/// What Pandoc reads of the document `held`, in `format`, as the reading
/// mode reads its HTML, its pictures left out.
fn by_pandoc(
    held: &Arc<Held>,
    tool: &pandoc::Pandoc,
    format: &str,
    cancel: &CancelToken,
) -> anyhow::Result<String> {
    let work = skwir_platform::file::memory_dir("skwir-work-")?;
    let source = held.path_for_program(cancel)?;
    let (html, _) = tool.convert(&source, format, work.path(), Bounds::QUICK, cancel)?;
    let page = rich_preview::html(
        &html,
        rich_preview::Markup::Html,
        Bounds::QUICK,
        cancel,
        rich_preview::named(|_: &str| None::<Picture>),
    )?;
    Ok(skwir_core::inspection::plain_text(&page.blocks))
}
