//! An `OpenDocument` spreadsheet's text (`keys::TEXT`, ADR-091): each sheet
//! a part, its cells as the sheet shows them, a tab between the cells of a
//! row and a line between rows, as an Excel workbook's text is
//! (`spreadsheet::read_text`).
//!
//! Its preview is `LibreOffice`'s pages, since calamine's reader builds
//! every sheet's grid whole (previews.md, "Bounds"); its text is streamed
//! instead: `content.xml` read once as it inflates, no further than
//! `limits::CONTAINER_EXPANSION`, each cell kept as it comes within the
//! preview's quick bounds (the columns a table shows, a cell's
//! characters) and the text field's (`fields::TEXT_MAX`). A cell or a row
//! repeated (`number-columns-repeated`, `number-rows-repeated`, where a
//! few bytes may claim a million) is written as often as it shows, within
//! those bounds; an empty one costs nothing.
use quick_xml::events::{BytesStart, Event};
use skwir_core::{CancelToken, preview::Held};
use skwir_platform::inspection::{self, limits};
use skwir_platform::mime::Types;
use std::collections::HashSet;
use std::io::{BufReader, Read};
use std::sync::Arc;

/// `OpenDocument` spreadsheets and their templates, packages both, by
/// type (AGENTS.md, "Types"): a flat one (`.fods`) is not a zip.
pub static TYPES: Types = Types::new(&[
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.oasis.opendocument.spreadsheet-template",
]);

const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const STYLE: &str = "urn:oasis:names:tc:opendocument:xmlns:style:1.0";
const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";
const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";

/// The most spaces one `text:s` stands for: a file may claim millions.
const SPACES: usize = 64;
/// A manifest's start, read for whether the document is encrypted.
const MANIFEST_HEAD: usize = 256 * 1024;

/// The text of the spreadsheet `held`: `None` for one of no words, one
/// that is no zip, or one whose content is encrypted.
pub fn read_text(
    held: &Arc<Held>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<skwir_core::Value>> {
    if !skwir_platform::package::is_zip(held) {
        return Ok(None);
    }
    let too_many = crate::spreadsheet::too_many();
    let mut package = skwir_platform::package::Package::open(held, too_many, false, cancel)?;
    if package
        .head("META-INF/manifest.xml", MANIFEST_HEAD)
        .is_some_and(|manifest| {
            let marker = b"encryption-data";
            manifest.windows(marker.len()).any(|w| w == marker)
        })
    {
        return Ok(None);
    }
    let Some(content) = package.reader("content.xml") else {
        return Ok(None);
    };
    let content = content.take(limits::CONTAINER_EXPANSION);
    Ok(skwir_core::fields::text_of(sheets(content, cancel)?))
}

/// Where the walk of `content.xml` is.
#[derive(Default)]
struct Walk {
    /// The table styles that hide a sheet (`table:display="false"`).
    hidden_styles: HashSet<String>,
    /// The style being read, while within its `style:style`.
    style: Option<String>,
    /// Tables open: a table within a sheet's cell is the cell's.
    tables: usize,
    /// The sheet being read: whether it is hidden, its rows so far.
    sheet: Option<(bool, String)>,
    /// The row being read: its cells so far, the column next, and how
    /// many times it repeats.
    row: Option<(String, usize, usize)>,
    /// The cell being read: its text, and how many columns it spans.
    cell: Option<(String, usize)>,
    /// Paragraphs open within the cell, and comments: only the words of
    /// the first are the cell's.
    paragraphs: usize,
    comments: usize,
    /// The sheets read, visible then hidden, and their text together.
    visible: Vec<String>,
    hidden: Vec<String>,
    kept: usize,
    /// Cells cut to what a table shows of one.
    cut: usize,
}

impl Walk {
    /// Whether no more is kept: the text field holds no more.
    fn full(&self) -> bool {
        let reading = self.sheet.as_ref().map_or(0, |(_, sheet)| sheet.len());
        self.kept + reading >= skwir_core::fields::TEXT_MAX
    }

    /// An element begun; `empty`, it ends at once (`end` is called next).
    fn start(&mut self, ns: &str, e: &BytesStart<'_>, empty: bool) {
        let local = e.local_name();
        match (ns, local.as_ref()) {
            (STYLE, "style") => self.style = attribute(e, "name"),
            (STYLE, "table-properties") => {
                if attribute(e, "display").as_deref() == Some("false")
                    && let Some(style) = self.style.clone()
                {
                    self.hidden_styles.insert(style);
                }
            }
            (TABLE, "table") => {
                self.tables += 1;
                if self.tables == 1 {
                    let hidden = attribute(e, "style-name")
                        .is_some_and(|style| self.hidden_styles.contains(&style));
                    self.sheet = Some((hidden, String::new()));
                }
            }
            (TABLE, "table-row") if self.tables == 1 && self.row.is_none() => {
                // An empty row, however often repeated, writes nothing.
                if !empty {
                    let repeats = repeats(e, "number-rows-repeated");
                    self.row = Some((String::new(), 0, repeats));
                }
            }
            (TABLE, "table-cell" | "covered-table-cell")
                if self.tables == 1 && self.cell.is_none() =>
            {
                let repeats = repeats(e, "number-columns-repeated");
                if empty {
                    if let Some((_, column, _)) = &mut self.row {
                        *column = column.saturating_add(repeats);
                    }
                } else {
                    self.cell = Some((String::new(), repeats));
                }
            }
            (OFFICE, "annotation") if self.cell.is_some() => self.comments += 1,
            (TEXT, "p" | "h") if self.comments == 0 => {
                // A cell's paragraphs, a line each.
                if let Some((text, _)) = &mut self.cell {
                    if self.paragraphs == 0 && !text.is_empty() {
                        text.push('\n');
                    }
                    self.paragraphs += 1;
                }
            }
            (TEXT, "s") => {
                let count = attribute(e, "c")
                    .and_then(|c| c.parse::<usize>().ok())
                    .unwrap_or(1)
                    .min(SPACES);
                self.write(&" ".repeat(count));
            }
            (TEXT, "tab") => self.write("\t"),
            (TEXT, "line-break") => self.write("\n"),
            _ => {}
        }
    }

    fn end(&mut self, ns: &str, local: &str) {
        match (ns, local) {
            (STYLE, "style") => self.style = None,
            (OFFICE, "annotation") if self.cell.is_some() => {
                self.comments = self.comments.saturating_sub(1);
            }
            (TEXT, "p" | "h") if self.comments == 0 && self.cell.is_some() => {
                self.paragraphs = self.paragraphs.saturating_sub(1);
            }
            (TABLE, "table-cell" | "covered-table-cell") if self.tables == 1 => {
                let Some((text, repeats)) = self.cell.take() else {
                    return;
                };
                (self.paragraphs, self.comments) = (0, 0);
                let Some((row, column, _)) = &mut self.row else {
                    return;
                };
                let most = limits::Bounds::QUICK.table_columns();
                let shown = repeats.min(most.saturating_sub(*column));
                *column = column.saturating_add(repeats);
                if text.trim().is_empty() {
                    return;
                }
                let text = crate::bounded_cell(&text, &mut self.cut);
                for _ in 0..shown {
                    if !row.is_empty() {
                        row.push('\t');
                    }
                    row.push_str(&text);
                }
            }
            (TABLE, "table-row") if self.tables == 1 => {
                let Some((row, _, repeats)) = self.row.take() else {
                    return;
                };
                let Some((_, sheet)) = &mut self.sheet else {
                    return;
                };
                if row.is_empty() {
                    return;
                }
                // Repeated, the row is written as often as it shows, no
                // further than the text field keeps.
                for _ in 0..repeats {
                    if self.kept + sheet.len() >= skwir_core::fields::TEXT_MAX {
                        break;
                    }
                    if !sheet.is_empty() {
                        sheet.push('\n');
                    }
                    sheet.push_str(&row);
                }
            }
            (TABLE, "table") => {
                self.tables = self.tables.saturating_sub(1);
                if self.tables > 0 {
                    return;
                }
                let Some((hidden, sheet)) = self.sheet.take() else {
                    return;
                };
                self.kept += sheet.len();
                if hidden {
                    self.hidden.push(sheet);
                } else {
                    self.visible.push(sheet);
                }
            }
            _ => {}
        }
    }

    /// Words of a paragraph of the cell being read (none outside one, nor
    /// in its comments), no more than a table shows of one and a
    /// character (`bounded_cell` cuts it there).
    fn write(&mut self, words: &str) {
        if self.paragraphs == 0 || self.comments > 0 {
            return;
        }
        if let Some((text, _)) = &mut self.cell
            && text.len() <= limits::TABLE_CELL * 4
        {
            text.push_str(words);
        }
    }
}

/// How many times an element repeats, from its attribute `name`: once
/// where it says nothing, or nothing a number.
fn repeats(e: &BytesStart<'_>, name: &str) -> usize {
    attribute(e, name)
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1)
}

/// Attribute `name` of `e`, by its local name, unescaped.
fn attribute(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(std::borrow::Cow::into_owned)
        })
}

/// Each sheet's text, read from `content`: the visible sheets, or every
/// sheet where all are hidden. What the content holds past its bound is
/// not read.
fn sheets<R: Read>(content: std::io::Take<R>, cancel: &CancelToken) -> anyhow::Result<Vec<String>> {
    let mut reader = quick_xml::NsReader::from_reader(BufReader::new(content));
    let mut walk = Walk::default();
    let mut buf = Vec::new();
    let mut events = 0usize;
    let mut failed = None;
    loop {
        events += 1;
        if events.is_multiple_of(4096) {
            inspection::check(cancel)?;
        }
        if walk.full() {
            break;
        }
        let event = match reader.read_resolved_event_into(&mut buf) {
            Ok(event) => event,
            Err(error) => {
                failed = Some(error);
                break;
            }
        };
        match event {
            (namespace, Event::Start(e)) => {
                walk.start(namespace_of(&namespace), &e, false);
            }
            (namespace, Event::Empty(e)) => {
                walk.start(namespace_of(&namespace), &e, true);
                let local = e.local_name();
                walk.end(namespace_of(&namespace), local.as_ref());
            }
            (namespace, Event::End(e)) => {
                let local = e.local_name();
                walk.end(namespace_of(&namespace), local.as_ref());
            }
            (_, Event::Text(text)) => walk.write(&text.xml10_content()),
            (_, Event::CData(text)) => walk.write(&text.xml10_content()),
            (_, Event::GeneralRef(reference)) => {
                let resolved = if reference.is_char_ref() {
                    reference.resolve_char_ref().ok().flatten()
                } else {
                    match &*reference.xml10_content() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        // A document's own entities are not expanded.
                        _ => None,
                    }
                };
                if let Some(c) = resolved {
                    walk.write(c.encode_utf8(&mut [0; 4]));
                }
            }
            (_, Event::Eof) => break,
            _ => {}
        }
        buf.clear();
    }
    // Cut at its bound, the content ends where it was cut; any other
    // failure is the file's.
    if let Some(error) = failed
        && reader.get_ref().get_ref().limit() > 0
    {
        return Err(error.into());
    }
    // A sheet cut at the content's end is read as far as it went.
    if let Some((hidden, sheet)) = walk.sheet.take() {
        if hidden {
            walk.hidden.push(sheet);
        } else {
            walk.visible.push(sheet);
        }
    }
    Ok(if walk.visible.is_empty() {
        walk.hidden
    } else {
        walk.visible
    })
}

/// The namespace an element is bound to; none, empty.
fn namespace_of<'a>(resolved: &'a quick_xml::name::ResolveResult<'_>) -> &'a str {
    match resolved {
        quick_xml::name::ResolveResult::Bound(namespace) => namespace.as_ref(),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::path::Path;

    const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0""#;

    /// An `OpenDocument` spreadsheet written by hand: `styles` its
    /// automatic styles, `body` its tables.
    fn spreadsheet(path: &Path, styles: &str, body: &str, manifest: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("mimetype", stored).unwrap();
        zip.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .unwrap();
        let deflated = zip::write::SimpleFileOptions::default();
        zip.start_file("META-INF/manifest.xml", deflated).unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.start_file("content.xml", deflated).unwrap();
        write!(
            zip,
            r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content {NS}><office:automatic-styles>{styles}</office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"#
        )
        .unwrap();
        zip.finish().unwrap();
    }

    const HIDING: &str = r#"<style:style style:name="ta2" style:family="table"><style:table-properties table:display="false"/></style:style>"#;

    /// What the text field holds of the spreadsheet at `path`, read at its
    /// path and from what was held, which must agree.
    fn text_field(path: &Path) -> Option<String> {
        use skwir_core::{entry::keys::TEXT, fields::FieldProvider};
        let cancel = CancelToken::new();
        let read = crate::Text.read(TEXT, path, &cancel).unwrap();
        let held = Arc::new(Held::open(path, skwir_core::preview::WHOLE).unwrap());
        let from_held = crate::Text
            .read_held(&[TEXT], &held, &cancel)
            .pop()
            .unwrap()
            .unwrap();
        assert_eq!(read, from_held, "read at its path and from what was held");
        read.map(|value| value.as_str().unwrap().to_owned())
    }

    /// A sheet a part, a row a line, cells by a tab, as an Excel workbook's
    /// text is: a cell or a row repeated as often as it shows, an empty one
    /// nothing, a comment and a hidden sheet unread.
    #[test]
    fn a_spreadsheet_s_text_is_its_sheets_a_part_each() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("l’été accounts.ods");
        spreadsheet(
            &path,
            HIDING,
            r#"<table:table table:name="Data"><table:table-column table:number-columns-repeated="3"/>
<table:table-row><table:table-cell office:value-type="string"><text:p>name</text:p></table:table-cell><table:table-cell><text:p>when</text:p></table:table-cell></table:table-row>
<table:table-row table:number-rows-repeated="1048000"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
<table:table-row><table:table-cell><text:p>quokka<text:s text:c="3"/>caf&#233; &amp; tea</text:p><office:annotation><text:p>a secret note</text:p></office:annotation></table:table-cell><table:covered-table-cell/><table:table-cell office:value-type="date"><text:p>2025-10-13</text:p></table:table-cell></table:table-row>
<table:table-row table:number-rows-repeated="2"><table:table-cell table:number-columns-repeated="2"><text:p>x</text:p></table:table-cell></table:table-row>
<table:table-row><table:table-cell><text:p>two</text:p><text:p>lines</text:p></table:table-cell></table:table-row>
</table:table>
<table:table table:name="Hidden" table:style-name="ta2"><table:table-row><table:table-cell><text:p>unseen</text:p></table:table-cell></table:table-row></table:table>
<table:table table:name="Other"><table:table-row><table:table-cell office:value-type="boolean"><text:p>TRUE</text:p></table:table-cell></table:table-row></table:table>"#,
            "<manifest/>",
        );
        assert_eq!(
            text_field(&path).as_deref(),
            Some("name\twhen\nquokka   café & tea\t2025-10-13\nx\tx\nx\tx\ntwo\nlines\u{c}TRUE")
        );

        // Every sheet hidden, every sheet is read.
        let hidden = dir.path().join("hidden.ods");
        spreadsheet(
            &hidden,
            HIDING,
            r#"<table:table table:name="A" table:style-name="ta2"><table:table-row><table:table-cell><text:p>first</text:p></table:table-cell></table:table-row></table:table><table:table table:name="B" table:style-name="ta2"><table:table-row><table:table-cell><text:p>second</text:p></table:table-cell></table:table-row></table:table>"#,
            "<manifest/>",
        );
        assert_eq!(text_field(&hidden).as_deref(), Some("first\u{c}second"));

        // No words, no text; encrypted, nor; a text named as one, nor.
        let empty = dir.path().join("empty.ods");
        spreadsheet(
            &empty,
            "",
            r#"<table:table table:name="A"/>"#,
            "<manifest/>",
        );
        assert_eq!(text_field(&empty), None);
        let locked = dir.path().join("locked.ods");
        spreadsheet(
            &locked,
            "",
            r#"<table:table table:name="A"><table:table-row><table:table-cell><text:p>locked</text:p></table:table-cell></table:table-row></table:table>"#,
            r#"<manifest:manifest><manifest:file-entry manifest:full-path="content.xml"><manifest:encryption-data/></manifest:file-entry></manifest:manifest>"#,
        );
        assert_eq!(text_field(&locked), None);
        let named = dir.path().join("named.ods");
        std::fs::write(&named, "words in a text named as a spreadsheet").unwrap();
        assert_eq!(text_field(&named), None);
    }

    /// A few bytes claiming a filled sheet of a million rows and every
    /// column write no more than the text field keeps, the columns a table
    /// shows a row.
    #[test]
    fn a_repeated_cell_costs_no_more_than_what_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("claims.ods");
        spreadsheet(
            &path,
            "",
            r#"<table:table table:name="A"><table:table-row table:number-rows-repeated="1048576"><table:table-cell table:number-columns-repeated="16384"><text:p>v</text:p></table:table-cell></table:table-row></table:table>"#,
            "<manifest/>",
        );
        let text = text_field(&path).unwrap();
        assert!(text.len() <= skwir_core::fields::TEXT_MAX, "{}", text.len());
        let most = limits::Bounds::QUICK.table_columns();
        let row = vec!["v"; most].join("\t");
        assert!(text.starts_with(&format!("{row}\n{row}\n")));
        assert!(
            text.lines()
                .all(|line| line == row || row.starts_with(line))
        );
    }
}
