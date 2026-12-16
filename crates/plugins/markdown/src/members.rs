//! A document's pictures looked at alone (ADR-167): each picture of a page
//! says the member it opens as (`Block::opens`), which `extract` gives the
//! picture viewer. A picture beside the document is the file it is; a
//! notebook's is written out as the notebook holds it; a diagram is drawn
//! again alone, in the colors asked, on the ground its page shows it on.
use skwir_core::{
    CancelToken,
    inspection::{Block, InspectRequest, Picture},
    preview::{Held, Member},
    words,
};
use skwir_platform::{diagram, inspection::limits::Bounds, rich_preview};
use std::path::Path;
use std::sync::Arc;

use crate::{Format, markdown, notebook};

/// What a picture a page names for later opens as: by its key.
const PICTURE: &str = "picture:";

/// Say what each picture of `blocks` opens as: those named for later by
/// their key (a diagram already says it, `diagram::draw`).
pub fn mark(blocks: &mut [Block]) {
    for block in blocks.iter_mut().filter(|block| block.opens.is_none()) {
        if let Some(Picture::Later { key, .. }) = &block.picture {
            block.opens = Some(format!("{PICTURE}{key}"));
        }
    }
}

/// The member `target` names in the document `held` holds, of `format`.
pub fn extract(
    held: &Arc<Held>,
    format: Format,
    view: &InspectRequest,
    target: &str,
    into: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Member>> {
    let base = held.path().parent().unwrap_or(Path::new("."));
    if let Some(key) = target.strip_prefix(PICTURE) {
        if format == Format::Notebook && notebook::holds(key) {
            let read = notebook::read(held, Bounds::WHOLE, cancel)?;
            let (extension, bytes) = notebook::original(&read, key).ok_or_else(missing)?;
            let name = format!("{}.{extension}", picture_name());
            let path = into.join(&name);
            std::fs::write(&path, bytes)?;
            return Ok(Some(Member {
                name,
                path,
                own_file: false,
            }));
        }
        let path = rich_preview::local_file(base, key).ok_or_else(missing)?;
        return Ok(Some(Member {
            name: path.file_name().map_or_else(
                || key.to_owned(),
                |name| name.to_string_lossy().into_owned(),
            ),
            path,
            own_file: true,
        }));
    }
    let Some(n) = diagram::numbered(target) else {
        return Ok(None);
    };
    // Found within Full preview's bounds, as far as the page may have
    // been shown (`previews.md`, "A member is found as it was shown").
    let bounds = Bounds::WHOLE;
    let sources = if format == Format::Diagram {
        let (source, _) = skwir_platform::inspection::read_text(held, bounds, cancel)?;
        vec![source.trim_end().to_owned()]
    } else if format == Format::Notebook {
        let read = notebook::read(held, bounds, cancel)?;
        markdown::sources(notebook::page(&read, bounds, None, cancel, |_| None)?.page)
    } else {
        let (source, _) = skwir_platform::inspection::read_text(held, bounds, cancel)?;
        markdown::diagrams(&source, bounds, cancel)?
    };
    let source = sources.get(n).ok_or_else(missing)?;
    let name = format!(
        "{}.svg",
        words!(
            markdown_diagram_name = "Diagram { $number }",
            number = n + 1,
            note = "The name a document's Mermaid diagram is shown under when it is looked at alone, as a picture: the preview's trail and the file written. number: its place among the page's diagrams, from 1."
        )
        .say_plain()
    );
    let path = into.join(&name);
    std::fs::write(&path, diagram::standalone(source, &view.diagrams, cancel)?)?;
    Ok(Some(Member {
        name,
        path,
        own_file: false,
    }))
}

/// The name a notebook's picture is written under.
fn picture_name() -> String {
    words!(
        markdown_picture_name = "Picture",
        note = "The name a picture a Jupyter notebook holds is shown under when it is looked at alone: the preview's trail and the file written, before its extension."
    )
    .say_plain()
}

/// The member a page named is not there: the file changed since.
fn missing() -> anyhow::Error {
    anyhow::anyhow!(words!(
        markdown_member_missing = "This picture is no longer in the document",
        note = "An error: a picture of a Markdown file or notebook was asked to be shown alone, and the file no longer holds it (it changed since it was shown)."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::preview::PreviewRequest;

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    fn png() -> Vec<u8> {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(PNG)
            .unwrap()
    }

    #[test]
    fn a_picture_beside_a_document_opens_as_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("notes");
        std::fs::create_dir_all(notes.join("shots it's")).unwrap();
        std::fs::write(notes.join("shots it's/caf\u{e9} 1.png"), png()).unwrap();
        // Outside the document's folder: never reached.
        std::fs::write(dir.path().join("secret.png"), png()).unwrap();
        let page = "![a shot](shots%20it's/caf%C3%A9%201.png)\n";
        let request = PreviewRequest::holding(
            notes.join("read me.md"),
            page.as_bytes().to_vec(),
            Some("text/markdown"),
        );
        let held = request.held().unwrap();
        let view = InspectRequest::default();
        let into = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let member = extract(
            &held,
            Format::Markdown,
            &view,
            "picture:shots%20it's/caf%C3%A9%201.png",
            into.path(),
            &cancel,
        )
        .unwrap()
        .unwrap();
        assert!(member.own_file);
        assert_eq!(member.name, "caf\u{e9} 1.png");
        assert_eq!(
            member.path,
            skwir_core::os_path::canonical(notes.join("shots it's/caf\u{e9} 1.png")).unwrap()
        );
        assert!(
            extract(
                &held,
                Format::Markdown,
                &view,
                "picture:../secret.png",
                into.path(),
                &cancel
            )
            .is_err(),
            "nothing above the document's folder"
        );
        assert!(
            extract(
                &held,
                Format::Markdown,
                &view,
                "other:1",
                into.path(),
                &cancel
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn a_notebook_s_picture_is_written_out_as_it_holds_it() {
        let document = serde_json::json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "cells": [
                {"cell_type": "markdown", "source": "![a shot](attachment:shot%20one.png)",
                 "attachments": {"shot one.png": {"image/png": PNG}}},
            ]
        });
        let dir = tempfile::tempdir().unwrap();
        let request = PreviewRequest::holding(
            dir.path().join("results.ipynb"),
            document.to_string().into_bytes(),
            Some("application/x-ipynb+json"),
        );
        let held = request.held().unwrap();
        let view = InspectRequest::default();
        let read = notebook::read(&held, Bounds::QUICK, &CancelToken::new()).unwrap();
        let mut page = notebook::page(&read, Bounds::QUICK, None, &CancelToken::new(), |_| None)
            .unwrap()
            .page;
        mark(&mut page.blocks);
        let opens: Vec<_> = page.blocks.iter().filter_map(|b| b.opens.clone()).collect();
        assert_eq!(opens.len(), 1, "the picture says what it opens as");
        let into = tempfile::tempdir().unwrap();
        let member = extract(
            &held,
            Format::Notebook,
            &view,
            &opens[0],
            into.path(),
            &CancelToken::new(),
        )
        .unwrap()
        .unwrap();
        assert!(!member.own_file);
        assert!(member.path.starts_with(into.path()));
        assert_eq!(
            member.path.extension().and_then(|e| e.to_str()),
            Some("png")
        );
        assert_eq!(std::fs::read(&member.path).unwrap(), png());
    }
}
