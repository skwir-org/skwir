//! CSV/TSV, JSON Lines, spreadsheet and SQLite tables streamed from the file
//! a page at a time, every cell bounded.
use dialect::Dialect;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::{
    App, CancelToken,
    inspection::{InspectRequest, Inspection, Row},
    plugin::Plugin,
    preview::{Held, PreviewProvider, PreviewRequest},
    settings::SettingSpec,
};
use skwir_platform::inspection::{self, Encoding, limits};
use std::{io::Read, sync::Arc};

const ID: &str = "tables";
/// How a spreadsheet is shown: its cells as a table, or its pages as
/// `LibreOffice` prints them.
const SPREADSHEETS: &str = "tables.spreadsheets";

pub struct PreviewPlugin;
impl PreviewPlugin {
    /// The provider, with the spreadsheet presentation the settings name.
    fn provider(app: &App) {
        let pages = app.settings.get::<String>(SPREADSHEETS).as_deref() == Some("pages");
        app.previews.unregister(ID, ID);
        app.previews.register(ID, Arc::new(Provider { pages }));
    }
}
impl Plugin for PreviewPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(tables_plugin_title = "Tables")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            tables_plugin_description = "Show CSV, TSV and JSON Lines files, spreadsheets and SQLite databases as aligned tables"
        )
    }
    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Documents)
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read])
    }
    fn register(&self, app: &App) {
        app.settings.declare(SettingSpec::choice_words(
            SPREADSHEETS,
            words!(
                tables_spreadsheets = "Spreadsheets",
                note = "A setting's title: how spreadsheets are shown in the preview."
            ),
            (
                words!(
                    tables_spreadsheets_description = "Excel workbooks (.xlsx, .xlsm, .xlsb) show their cells as a table, a sheet after another.",
                    note = "Table and Pages are the setting's two choices."
                ),
                words!(
                    tables_spreadsheets_description_more = "Pages shows them as LibreOffice prints them, when it is installed.",
                    note = "Table and Pages are the setting's two choices."
                ),
            ),
            "table",
            vec![
                (
                    "table",
                    words!(
                        tables_spreadsheets_table = "Table",
                        note = "A choice of the Spreadsheets setting: a workbook's cells shown as a table."
                    ),
                ),
                (
                    "pages",
                    words!(
                        tables_spreadsheets_pages = "Pages",
                        note = "A choice of the Spreadsheets setting: a workbook shown as LibreOffice prints it, page by page."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::READING)
        .section(skwir_core::settings::section::SPREADSHEETS));
        Self::provider(app);
        app.fields.register(ID, Arc::new(Text));
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == SPREADSHEETS) {
            Self::provider(app);
        }
    }
}
mod dialect;
mod jsonl;
mod ods;
mod spreadsheet;
mod sqlite;
mod starts;

/// Tables written as text, by type.
static TEXT_TABLES: skwir_platform::mime::Types =
    skwir_platform::mime::Types::new(&["text/csv", "text/tab-separated-values"]);
/// Of them, those whose cells are split by tabs: by type too, never by
/// name (a `.tab` file the system types so is one).
static TAB_SEPARATED: skwir_platform::mime::Types =
    skwir_platform::mime::Types::new(&["text/tab-separated-values"]);

struct Provider {
    /// Spreadsheets are `LibreOffice`'s to draw as pages, when it is there.
    pages: bool,
}
impl PreviewProvider for Provider {
    fn id(&self) -> &'static str {
        ID
    }
    /// Before the document reader, which also claims spreadsheets.
    fn priority(&self) -> i32 {
        10
    }
    fn accepts(&self, req: &PreviewRequest) -> bool {
        match reader(&req.entry.path, req.mime.as_deref()) {
            Some(Reader::Workbook(_)) => {
                !(self.pages
                    && skwir_platform::preview::shown_as_pages(
                        &req.entry.path,
                        req.mime.as_deref(),
                    ))
            }
            Some(_) => true,
            None => false,
        }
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
        let held = req.held()?;
        let bounds = limits::Bounds::of(view);
        match reader(held.path(), req.mime.as_deref()) {
            // SQLite opens the database by its path: a remote's, as it was
            // read once (ADR-101).
            Some(Reader::Database) => {
                sqlite::table(&held.path_for_program(cancel)?, view.offset, bounds, cancel)
                    .map(Some)
            }
            Some(Reader::Lines) => jsonl::table(&held, view.offset, bounds, cancel).map(Some),
            Some(Reader::Workbook(mime)) => {
                spreadsheet::table(&held, mime.as_str(), view.offset, bounds, cancel).map(Some)
            }
            Some(Reader::Text { tabs }) => {
                table(&held, tabs, view.offset, bounds, cancel).map(Some)
            }
            None => Ok(None),
        }
    }
}

/// A workbook's text (`keys::TEXT`, ADR-091), read as its table is
/// whichever way the setting shows it, a sheet a part; an `OpenDocument`
/// spreadsheet's alike, streamed (`ods`). Tables written as text (CSV,
/// TSV, JSON Lines) are text files, whose bytes the text field reads
/// elsewhere; a database is no document.
struct Text;
impl skwir_core::fields::FieldProvider for Text {
    fn id(&self) -> &'static str {
        "tables-text"
    }
    fn keys(&self) -> &'static [&'static str] {
        &[skwir_core::entry::keys::TEXT]
    }
    fn accepts(&self, key: &str, name: &std::ffi::OsStr) -> bool {
        key == skwir_core::entry::keys::TEXT && workbook(name).is_some()
    }
    /// A sheet a part (ADR-178).
    fn parts(&self, _name: &std::ffi::OsStr) -> Option<skwir_core::fields::Part> {
        Some(skwir_core::fields::Part::Sheet)
    }
    fn read(
        &self,
        key: &str,
        path: &std::path::Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<skwir_core::Value>> {
        if key != skwir_core::entry::keys::TEXT {
            return Ok(None);
        }
        workbook_text(
            &Arc::new(Held::open(path, skwir_core::preview::WHOLE)?),
            cancel,
        )
    }
    /// Read from what was held, as the preview reads it (ADR-101).
    fn read_held(
        &self,
        asked: &[&str],
        held: &Arc<Held>,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<skwir_core::Value>>> {
        asked
            .iter()
            .map(|key| {
                if *key == skwir_core::entry::keys::TEXT {
                    workbook_text(held, cancel)
                } else {
                    Ok(None)
                }
            })
            .collect()
    }
}

/// The type of a workbook named `name`, one whose cells are read here:
/// an Excel workbook's, or an `OpenDocument` spreadsheet's.
fn workbook(name: &std::ffi::OsStr) -> Option<skwir_platform::mime::Mime> {
    skwir_platform::mime::by_name(name).filter(|mime| {
        spreadsheet::TYPES.contains(mime.as_str()) || ods::TYPES.contains(mime.as_str())
    })
}

/// The text of the workbook `held`, by the type its name gives it.
fn workbook_text(
    held: &Arc<Held>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<skwir_core::Value>> {
    let Some(mime) = held.path().file_name().and_then(workbook) else {
        return Ok(None);
    };
    if ods::TYPES.contains(mime.as_str()) {
        return ods::read_text(held, cancel);
    }
    spreadsheet::read_text(held, mime.as_str(), cancel)
}

/// What reads a table, chosen by its file's type.
#[derive(Debug, PartialEq)]
enum Reader {
    /// A SQLite database.
    Database,
    /// An Excel workbook, of its type.
    Workbook(skwir_platform::mime::Mime),
    /// Text: CSV, split as it reads best, or TSV, by tabs.
    Text { tabs: bool },
    /// JSON Lines.
    Lines,
}

/// The reader of a file asked about: by its type (`mime::of_request`, the
/// one it is asked with, read from its bytes where its name gives none),
/// never by its name (AGENTS.md, "Types"), but for JSON Lines, which has
/// no type (`jsonl::named`).
fn reader(path: &std::path::Path, mime: Option<&str>) -> Option<Reader> {
    let typed = skwir_platform::mime::of_request(path, mime);
    match typed {
        Some(typed) if sqlite::TYPES.contains(typed.as_str()) => Some(Reader::Database),
        Some(typed) if spreadsheet::TYPES.contains(typed.as_str()) => Some(Reader::Workbook(typed)),
        Some(typed) if TEXT_TABLES.contains(typed.as_str()) => Some(Reader::Text {
            tabs: TAB_SEPARATED.contains(typed.as_str()),
        }),
        _ => jsonl::named(path).then_some(Reader::Lines),
    }
}

/// What reading the start of a table says about its bytes. A mark decides;
/// otherwise text that is UTF-8 as far as it goes is UTF-8 (the prefix may
/// cut a character), and anything else is the legacy code page.
fn sniff(prefix: &[u8]) -> Encoding {
    match inspection::decode(prefix).1 {
        Encoding::Windows1252
            if std::str::from_utf8(prefix).is_err_and(|e| e.error_len().is_none()) =>
        {
            Encoding::Utf8
        }
        encoding => encoding,
    }
}

/// The bytes read since the last record ended, refused past
/// `TEXT_INPUT`: an unclosed quote, or a file without a line end, makes
/// the rest of the file one field, which the CSV reader would hold whole
/// (and decode into a second copy) before a cell is cut.
struct RecordBound<R> {
    inner: R,
    since: std::rc::Rc<std::cell::Cell<u64>>,
}

impl<R: Read> Read for RecordBound<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.since.get() > inspection::limits::TEXT_INPUT as u64 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                words!(
                    tables_row_too_long = "a row is longer than { $size }",
                    size = words::Size(inspection::limits::TEXT_INPUT as u64),
                    note = "Why a table could not be shown: a row (a quote never closed, a line never ended) runs past the bound. size: that bound (2 MB)."
                ),
            ));
        }
        let n = self.inner.read(buf)?;
        self.since.set(self.since.get() + n as u64);
        Ok(n)
    }
}

/// One page of `TABLE_ROWS` records from record `offset`, streamed from
/// what is held of the file (its start, then the file read on through it):
/// a table is as long as its file, and only the page is kept. Rows before
/// the page are parsed and dropped, so numbering stays exact. Its columns
/// are `asked`'s. `tsv`: its cells are split by tabs, else by what its
/// start shows (`Dialect`).
fn table(
    held: &Arc<Held>,
    tsv: bool,
    offset: u64,
    asked: limits::Bounds,
    cancel: &CancelToken,
) -> anyhow::Result<Inspection> {
    let encoding = sniff(held.head());
    // The CSV reader reads bytes that are ASCII-compatible; UTF-16 is not,
    // so it is decoded whole, within the bound for text read whole.
    let (mut input, dialect): (Box<dyn Read>, Dialect) = match encoding {
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let (text, _) = inspection::read_text(held, asked, cancel)?;
            let dialect = Dialect::of(tsv, text.as_bytes(), false);
            (Box::new(std::io::Cursor::new(text.into_bytes())), dialect)
        }
        _ => {
            let more = (held.head().len() as u64) < held.len();
            (
                Box::new(inspection::open(held)?),
                Dialect::of(tsv, held.head(), more),
            )
        }
    };
    let before = dialect.skip() as u64;
    std::io::copy(&mut input.by_ref().take(before), &mut std::io::sink())?;
    let cells_in = match encoding {
        Encoding::Windows1252 => Encoding::Windows1252,
        _ => Encoding::Utf8,
    };
    let since = std::rc::Rc::new(std::cell::Cell::new(0));
    let input = RecordBound {
        inner: input,
        since: std::rc::Rc::clone(&since),
    };
    let mut reader = dialect.reader(input);
    let mut bounds = Bounds::new(asked.table_columns());
    let mut record = csv::ByteRecord::new();
    let columns = if reader.read_byte_record(&mut record)? {
        since.set(0);
        bounds.row(&record, cells_in)
    } else {
        Vec::new()
    };
    let page = limits::TABLE_ROWS as u64;
    // From the nearest page start known before the page, past the header
    // (a file read as bytes: one decoded whole is read from its start).
    let (mut index, from) = match encoding {
        Encoding::Utf16Le | Encoding::Utf16Be => (0, 0),
        _ => starts::nearest(held, offset),
    };
    let mut base = before;
    if from > 0 {
        use std::io::Seek as _;
        let mut file = inspection::open(held)?;
        file.seek(std::io::SeekFrom::Start(from))?;
        reader = dialect.reader(RecordBound {
            inner: Box::new(file),
            since: std::rc::Rc::clone(&since),
        });
        base = from;
    }
    let mut rows = Vec::new();
    let mut more = false;
    loop {
        // Where each page begins, for the next turn.
        if index > 0
            && index.is_multiple_of(page)
            && !matches!(encoding, Encoding::Utf16Le | Encoding::Utf16Be)
        {
            starts::learn(held, index, base + reader.position().byte());
        }
        if !reader.read_byte_record(&mut record)? {
            break;
        }
        since.set(0);
        if index.is_multiple_of(1024) {
            inspection::check(cancel)?;
        }
        index += 1;
        if index <= offset {
            continue;
        }
        if rows.len() == limits::TABLE_ROWS {
            more = true;
            break;
        }
        rows.push(Row {
            cells: bounds.row(&record, cells_in),
            ..Row::default()
        });
    }
    let shown = offset + rows.len() as u64;
    let details = inspection::details([
        (detail_columns(), inspection::count(columns.len())),
        (
            detail_rows(),
            if more {
                Some(more_rows(shown))
            } else {
                inspection::count(shown as usize)
            },
        ),
        (
            words!(
                tables_detail_separator = "Separator",
                note = "A label in the preview's Properties: what splits a CSV's cells (Comma, Semicolon, Tab…)."
            ),
            (!columns.is_empty()).then(|| dialect.separator_name()),
        ),
    ]);
    let notices = encoding
        .notice()
        .into_iter()
        .chain(bounds.notices())
        .collect();
    Ok(Inspection {
        details,
        kind: skwir_core::inspection::InspectionKind::Table,
        title: if rows.is_empty() {
            words!(
                tables_title_table = "Table",
                note = "The title of a CSV or TSV file's preview, shown as a table."
            )
        } else {
            words!(
                tables_title_table_rows = "Table · rows { $first }–{ $last }",
                first = offset + 1,
                last = shown,
                note = "The title of a CSV or TSV file's preview: the rows shown, by number, from first to last."
            )
        },
        // The file's own header, as written.
        columns: columns.into_iter().map(Words::as_written).collect(),
        rows,
        position: offset,
        previous: (offset > 0).then(|| offset.saturating_sub(page)),
        next: more.then_some(offset + page),
        source_available: true,
        notices,
        whole_available: bounds.rows > 0 && asked.cut(),
        ..Inspection::default()
    })
}

/// The table's bounds, applied alike to the header and every row, and what
/// they left out, for the notice.
struct Bounds {
    /// Fields kept of a row: `limits::Bounds::table_columns`.
    columns: usize,
    /// Cells cut to `TABLE_CELL` characters.
    cells: usize,
    /// Rows (the header included) cut to `columns` fields.
    rows: usize,
}
impl Bounds {
    fn new(columns: usize) -> Self {
        Bounds {
            columns,
            cells: 0,
            rows: 0,
        }
    }
    fn row(&mut self, record: &csv::ByteRecord, encoding: Encoding) -> Vec<String> {
        if record.len() > self.columns {
            self.rows += 1;
        }
        record
            .iter()
            .take(self.columns)
            .map(|cell| bounded_cell(&encoding.decode(cell), &mut self.cells))
            .collect()
    }
    /// What they left out, each a notice of its own.
    fn notices(&self) -> Vec<Words> {
        [
            (self.rows > 0).then(|| {
                words!(
                    tables_rows_cut = "{ $count ->
                        [one] { $count } row
                       *[other] { $count } rows
                    } cut to { $columns ->
                       *[other] { $columns } columns
                    }",
                    count = self.rows,
                    columns = self.columns,
                    note = "A note under a table: rows with more cells than are shown. columns: how many are shown (64)."
                )
            }),
            (self.cells > 0).then(|| cells_cut(self.cells)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// The Properties' label for how many columns a table has.
pub(crate) fn detail_columns() -> Words {
    words!(
        tables_detail_columns = "Columns",
        note = "A label in the preview's Properties: how many columns the table has."
    )
}

/// The Properties' label for how many rows a table has.
pub(crate) fn detail_rows() -> Words {
    words!(
        tables_detail_rows = "Rows",
        note = "A label in the preview's Properties: how many rows the table has."
    )
}

/// The Properties' rows of a table read no further than its page: more
/// than the `shown` rows read.
pub(crate) fn more_rows(shown: u64) -> String {
    words!(
        tables_rows_more = "{ $count ->
           *[other] more than { $count }
        }",
        count = shown,
        note = "The value beside Rows in the preview's Properties, for a table read only as far as the page shown: more than that many rows."
    )
    .say()
}

/// The notice of `count` cells cut to `TABLE_CELL` characters.
pub(crate) fn cells_cut(count: usize) -> Words {
    words!(
        tables_cells_cut = "{ $count ->
            [one] { $count } cell
           *[other] { $count } cells
        } longer than { $characters ->
           *[other] { $characters } characters
        } shortened",
        count = count,
        characters = limits::TABLE_CELL,
        note = "A note under a table: cells whose text is cut. characters: the bound (1,024)."
    )
}

/// The notice of a table showing only its first `count` columns.
pub(crate) fn columns_cut(count: usize) -> Words {
    words!(
        tables_columns_cut = "{ $count ->
           *[other] Only the first { $count } columns are shown
        }",
        count = count,
        note = "A note under a table that has more columns than are shown."
    )
}

/// Keep at most `TABLE_CELL` characters of a cell and mark the cut visibly.
pub(crate) fn bounded_cell(cell: &str, truncated: &mut usize) -> String {
    match cell.char_indices().nth(limits::TABLE_CELL) {
        Some((end, _)) => {
            *truncated += 1;
            format!("{}…", &cell[..end])
        }
        None => cell.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` as English writes a count, its thousands grouped (`1,024`).
    pub(crate) fn grouped(n: u64) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        out
    }

    /// What a preview holds of a file named `name` whose bytes are
    /// `bytes`.
    fn held(name: &str, bytes: &[u8]) -> Arc<Held> {
        Arc::new(Held::of_bytes(name, bytes))
    }

    fn read(name: &str, bytes: &[u8], offset: u64) -> Inspection {
        let held = held(name, bytes);
        // As the database types these names.
        let tabs = TAB_SEPARATED.holds(held.path(), None);
        table(
            &held,
            tabs,
            offset,
            limits::Bounds::QUICK,
            &CancelToken::new(),
        )
        .unwrap()
    }

    fn asked(path: &std::path::Path, mime: Option<&str>) -> PreviewRequest {
        PreviewRequest {
            entry: skwir_core::op::EntryRef::from_path(path).unwrap(),
            mime: mime.map(str::to_owned),
            page: 1,
            seconds: None,
            max_side: 0,
            text_size: None,
            fit: None,
            held: skwir_core::preview::HeldSlot::default(),
        }
    }

    fn shown(provider: &Provider, request: &PreviewRequest) -> Inspection {
        provider
            .inspect(request, &InspectRequest::default(), &CancelToken::new())
            .unwrap()
            .expect("a table")
    }

    /// Each reader is chosen by the type a file is asked about with, else
    /// its name's type, never by its extension: Excel's binary workbooks
    /// by theirs, a file asked about as CSV as CSV whatever it is called.
    #[test]
    fn readers_are_chosen_by_type() {
        let workbook = |name: &str| match reader(std::path::Path::new(name), None) {
            Some(Reader::Workbook(mime)) => mime.0.to_ascii_lowercase(),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(
            workbook("l'été.xlsb"),
            "application/vnd.ms-excel.sheet.binary.macroenabled.12"
        );
        assert_eq!(
            workbook("l'été.XLSM"),
            "application/vnd.ms-excel.sheet.macroenabled.12"
        );
        let path = std::path::Path::new("totals.xlsx");
        assert_eq!(
            reader(path, Some("text/csv")),
            Some(Reader::Text { tabs: false })
        );
        assert_eq!(
            reader(path, Some("application/x-sqlite3")),
            Some(Reader::Database)
        );
        assert_eq!(
            reader(std::path::Path::new("a.ndjson"), None),
            Some(Reader::Lines)
        );
        assert_eq!(reader(std::path::Path::new("a.db3"), None), None);
    }

    /// A workbook is read as one by its type whatever its name says: one
    /// without its extension, asked about as a workbook (as an attachment
    /// declares it), is read cell by cell.
    #[test]
    fn a_workbook_is_read_by_its_type_not_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let made = spreadsheet::tests::workbook(
            dir.path(),
            &[("Data", r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>"#)],
            &["l'été"],
        );
        let path = dir.path().join("it's budget");
        std::fs::rename(&made, &path).unwrap();
        let provider = Provider { pages: false };
        let request = asked(&path, Some(spreadsheet::tests::XLSX));
        assert!(provider.accepts(&request));
        assert_eq!(shown(&provider, &request).rows[0].cells[0], "l'été");
    }

    /// A table, a JSON Lines log and a workbook are read from what the
    /// preview holds (ADR-101), never from their paths, which lead nowhere
    /// here.
    #[test]
    fn tables_are_read_from_what_is_held() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone");
        let provider = Provider { pages: false };
        let previewed = |name: &str, bytes: &[u8], mime: Option<&str>| {
            let request = PreviewRequest::holding(gone.join(name), bytes, mime);
            assert!(provider.accepts(&request), "{name}");
            shown(&provider, &request)
        };
        let csv = previewed("l'été.csv", b"name,note\ncaf\xe9,a b\n", Some("text/csv"));
        assert_eq!(columns(&csv), ["name", "note"]);
        assert_eq!(csv.rows[0].cells, ["caf\u{e9}", "a b"]);
        assert_eq!(notice(&csv), "Read as Windows-1252");
        let tsv = previewed(
            "it's data.tsv",
            b"a\tb\n1\t2\n",
            Some("text/tab-separated-values"),
        );
        assert_eq!(tsv.rows[0].cells, ["1", "2"]);
        let lines = previewed("a log’s name.jsonl", b"{\"n\": 1}\n{\"n\": 2}\n", None);
        assert_eq!(columns(&lines), ["n"]);
        assert_eq!(lines.rows.len(), 2);
        let made = spreadsheet::tests::workbook(
            dir.path(),
            &[("Data", r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>"#)],
            &["l'été"],
        );
        let bytes = std::fs::read(&made).unwrap();
        let book = previewed(
            "a budget’s name.xlsx",
            &bytes,
            Some(spreadsheet::tests::XLSX),
        );
        assert_eq!(book.rows[0].cells[0], "l'été");
    }

    /// A database is one by its type, read from its bytes where its name
    /// gives none (`.db3`), never by a list of names: a file named as one
    /// whose bytes are another format's is left to another preview, and
    /// one asked about without its bytes typed is not taken. SQLite opens
    /// it by its path (`Held::path_for_program`), so it is read from a
    /// file, never from bytes held for a path that leads nowhere.
    #[test]
    fn a_database_is_read_by_its_type_not_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("l'été.db3");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE plage (nom TEXT); INSERT INTO plage VALUES ('sable');")
            .unwrap();
        drop(db);
        // As the panel asks: its bytes typed before any provider is.
        let typed = |path: &std::path::Path| skwir_platform::mime::by_content(path).map(|m| m.0);
        let mime = typed(&path);
        assert!(
            mime.as_deref().is_some_and(|m| sqlite::TYPES.contains(m)),
            "{mime:?}"
        );
        let provider = Provider { pages: false };
        let request = asked(&path, mime.as_deref());
        assert!(provider.accepts(&request));
        assert_eq!(shown(&provider, &request).rows[0].cells, ["sable"]);
        assert!(!provider.accepts(&asked(&path, None)), "no name says it");
        let older = dir.path().join("an older store.sqlite");
        std::fs::write(
            &older,
            b"** This file contains an SQLite 2.1 database **\0\0\0\0",
        )
        .unwrap();
        let mime = typed(&older);
        assert!(
            !provider.accepts(&asked(&older, mime.as_deref())),
            "{mime:?}"
        );
    }

    /// A file the system types as tab-separated is split by tabs whatever
    /// its name.
    #[test]
    fn tabs_split_cells_by_type_not_name() {
        assert!(TAB_SEPARATED.holds(
            std::path::Path::new("data.tab"),
            Some("text/tab-separated-values")
        ));
        assert!(!TAB_SEPARATED.holds(std::path::Path::new("data.tab"), Some("text/csv")));
        let tab = held("it's data.tab", b"name\tnote\na,b\tc\n");
        let t = table(&tab, true, 0, limits::Bounds::QUICK, &CancelToken::new()).unwrap();
        assert_eq!(columns(&t), ["name", "note"]);
        assert_eq!(t.rows[0].cells, ["a,b", "c"]);
    }

    fn detail(data: &Inspection, label: &str) -> Option<String> {
        data.details
            .iter()
            .find(|d| d.label.english() == label)
            .map(|d| d.value.clone())
    }

    /// Its columns' headers, in English.
    pub(crate) fn columns(data: &Inspection) -> Vec<String> {
        data.columns.iter().map(Words::english).collect()
    }

    /// Its notices together, in English; empty for none.
    pub(crate) fn notice(data: &Inspection) -> String {
        data.notice().map(|said| said.english()).unwrap_or_default()
    }

    /// Asked about as the panel asks, a CSV split by semicolons, a comma
    /// in some of its cells, reads as its columns, and says how.
    #[test]
    fn a_csv_is_split_by_what_it_is_separated_by() {
        let dir = tempfile::tempdir().unwrap();
        let provider = Provider { pages: false };
        let request = PreviewRequest::holding(
            dir.path().join("gone").join("l'été; 2026.csv"),
            "nom;adresse;total\nÉa;1, rue d'ici;12,50\nBé;2 rue là;3\n".as_bytes(),
            Some("text/csv"),
        );
        assert!(provider.accepts(&request));
        let data = shown(&provider, &request);
        assert_eq!(columns(&data), ["nom", "adresse", "total"]);
        assert_eq!(data.rows[0].cells, ["Éa", "1, rue d'ici", "12,50"]);
        assert_eq!(detail(&data, "Separator").as_deref(), Some("Semicolon"));
        // What the type names stays: a TSV is split by its tabs alone.
        let tsv = PreviewRequest::holding(
            dir.path().join("gone").join("it's data.tsv"),
            &b"a;b\tc\n1;2\t3\n"[..],
            Some("text/tab-separated-values"),
        );
        let data = shown(&provider, &tsv);
        assert_eq!(columns(&data), ["a;b", "c"]);
        assert_eq!(detail(&data, "Separator").as_deref(), Some("Tab"));
    }

    #[test]
    fn a_separator_is_read_in_every_encoding() {
        let data = read("export.csv", b"nom;prix\ncaf\xe9;3,50\nth\xe9;2,10\n", 0);
        assert_eq!(columns(&data), ["nom", "prix"]);
        assert_eq!(data.rows[0].cells, ["caf\u{e9}", "3,50"]);
        assert_eq!(notice(&data), "Read as Windows-1252");
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "nom;prix\n\u{e9};3,50\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let data = read("unicode.csv", &utf16, 0);
        assert_eq!(columns(&data), ["nom", "prix"]);
        assert_eq!(data.rows[0].cells, ["\u{e9}", "3,50"]);
        assert_eq!(notice(&data), "Read as UTF-16LE");
    }

    /// A `sep=` line is no row, and pages are counted as if it were not
    /// there, read from where they were seen to begin as from the start.
    #[test]
    fn a_line_naming_the_separator_is_not_shown_and_pages_read_past_it() {
        use std::fmt::Write as _;
        let mut text = String::from("sep=;\r\nn;name\r\n");
        for n in 1..=1200 {
            let _ = write!(text, "{n};\"row; {n}\"\r\n");
        }
        let long = held("sep's line.csv", text.as_bytes());
        let cancel = CancelToken::new();
        let page = |offset| table(&long, false, offset, limits::Bounds::QUICK, &cancel).unwrap();
        let first = page(0);
        assert_eq!(columns(&first), ["n", "name"]);
        assert_eq!(first.rows[0].cells, ["1", "row; 1"]);
        assert_eq!(detail(&first, "Separator").as_deref(), Some("Semicolon"));
        let unseen = page(1000);
        assert_eq!(unseen.rows[0].cells, ["1001", "row; 1001"]);
        page(500);
        assert_eq!(starts::nearest(&long, 1000).0, 1000);
        let seen = page(1000);
        assert_eq!(columns(&seen), ["n", "name"]);
        assert_eq!(seen.rows[0].cells, unseen.rows[0].cells);
        assert_eq!(seen.rows.len(), 200);
        assert_eq!(detail(&seen, "Rows").as_deref(), Some("1,200"));
    }

    /// A file past what a preview holds of its start is read past it by
    /// the separator that start showed, and its pages agree.
    #[test]
    fn a_long_file_keeps_the_separator_of_its_start() {
        let line = format!("{};{},\n", "x".repeat(40), "y".repeat(40));
        let rows = 2 * 64 * 1024 / line.len();
        let text = format!("a;b\n{}", line.repeat(rows));
        let data = read("long one.csv", text.as_bytes(), 500);
        assert_eq!(columns(&data), ["a", "b"]);
        assert_eq!(data.rows[0].cells.len(), 2);
    }

    #[test]
    fn a_spreadsheet_export_is_read_in_its_encoding() {
        // Latin-1 from a spreadsheet, with a mark-less legacy byte.
        let data = read("export.csv", b"name,price\ncaf\xe9,3\n", 0);
        assert_eq!(data.rows[0].cells, ["caf\u{e9}", "3"]);
        assert_eq!(notice(&data), "Read as Windows-1252");
        // A UTF-8 mark is not part of the first column's name.
        let data = read(
            "marked.csv",
            "\u{feff}id,note\n1,\u{e9}t\u{e9}\n".as_bytes(),
            0,
        );
        assert_eq!(columns(&data), ["id", "note"]);
        assert_eq!(data.rows[0].cells[1], "\u{e9}t\u{e9}");
        assert!(data.notices.is_empty());
        // UTF-16, as a spreadsheet's "Unicode text" writes it.
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "a\tb\n1\t\u{e9}\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let data = read("unicode.tsv", &utf16, 0);
        assert_eq!(columns(&data), ["a", "b"]);
        assert_eq!(data.rows[0].cells, ["1", "\u{e9}"]);
        assert_eq!(notice(&data), "Read as UTF-16LE");
    }

    #[test]
    fn wide_rows_are_cut_like_the_header_and_said() {
        let wide = (0..limits::TABLE_COLUMNS + 6)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let data = read("wide.csv", format!("{wide}\n{wide}\nshort\n").as_bytes(), 0);
        assert_eq!(data.columns.len(), limits::TABLE_COLUMNS);
        assert_eq!(data.rows[0].cells.len(), limits::TABLE_COLUMNS);
        assert_eq!(data.rows[1].cells, ["short"]);
        assert_eq!(notice(&data), "2 rows cut to 64 columns");
        assert!(data.whole_available, "Full preview shows the rest");
        let two = held("wide.csv", format!("{wide}\n{wide}\n").as_bytes());
        let all = table(&two, false, 0, limits::Bounds::WHOLE, &CancelToken::new()).unwrap();
        assert_eq!(all.columns.len(), limits::TABLE_COLUMNS + 6);
        assert!(all.notices.is_empty() && !all.whole_available);
    }

    /// A page turned to is read from where the pages before it were seen
    /// to begin in the version of the file held, and says the same as one
    /// read from the file's start.
    #[test]
    fn pages_turned_to_start_where_they_were_seen_to_begin() {
        use std::fmt::Write as _;
        let rows = 2600;
        let mut text = String::from("n,name\n");
        for n in 1..=rows {
            let _ = writeln!(text, "{n},\"row, {n}\"");
        }
        let long = held("long.csv", text.as_bytes());
        let cancel = CancelToken::new();
        let fresh = |offset| table(&long, false, offset, limits::Bounds::QUICK, &cancel).unwrap();
        let first_last = fresh(2500);
        assert_eq!(first_last.rows[0].cells[0], "2501");
        // Read in turn, each page's start is learned.
        for offset in (0..=2000).step_by(500) {
            table(&long, false, offset, limits::Bounds::QUICK, &cancel).unwrap();
        }
        assert_eq!(starts::nearest(&long, 2500).0, 2500);
        // The file read again later, as it was, knows them; another
        // version of it (a row more) knows none.
        assert_eq!(
            starts::nearest(&held("long.csv", text.as_bytes()), 2500).0,
            2500
        );
        let longer = format!("{text}{},\"row, {}\"\n", rows + 1, rows + 1);
        assert_eq!(
            starts::nearest(&held("long.csv", longer.as_bytes()), 2500),
            (0, 0)
        );
        let again = fresh(2500);
        assert_eq!(again.rows.len(), first_last.rows.len());
        assert_eq!(again.rows[0].cells, first_last.rows[0].cells);
        assert_eq!(again.title, first_last.title);
        // JSON Lines alike, blank lines counting for nothing.
        let mut lines = String::new();
        for n in 1..=1200 {
            let _ = writeln!(lines, "{{\"n\":{n}}}");
            if n % 7 == 0 {
                lines.push('\n');
            }
        }
        let long = held("long.jsonl", lines.as_bytes());
        let before = jsonl::table(&long, 1000, limits::Bounds::QUICK, &cancel).unwrap();
        jsonl::table(&long, 0, limits::Bounds::QUICK, &cancel).unwrap();
        jsonl::table(&long, 500, limits::Bounds::QUICK, &cancel).unwrap();
        assert_eq!(starts::nearest(&long, 1000).0, 1000);
        let after = jsonl::table(&long, 1000, limits::Bounds::QUICK, &cancel).unwrap();
        assert_eq!(after.rows[0].cells, before.rows[0].cells);
        assert_eq!(after.rows.len(), before.rows.len());
    }

    #[test]
    fn a_long_table_pages_past_the_text_bound_and_counts_exactly() {
        let line = format!("{},{}\n", "x".repeat(40), "y".repeat(40));
        let rows = inspection::limits::TEXT_INPUT / line.len() + 10;
        let mut text = String::from("a,b\n");
        text.push_str(&line.repeat(rows));
        let first = read("long.csv", text.as_bytes(), 0);
        assert_eq!(first.rows.len(), limits::TABLE_ROWS);
        assert_eq!(first.next, Some(limits::TABLE_ROWS as u64));
        let rows_detail = |data: &Inspection| {
            data.details
                .iter()
                .find(|d| d.label.english() == "Rows")
                .map(|d| d.value.clone())
        };
        assert_eq!(rows_detail(&first).as_deref(), Some("more than 500"));
        let last_page = (rows as u64 - 1) / 500 * 500;
        let last = read("long.csv", text.as_bytes(), last_page);
        assert_eq!(last.next, None);
        assert_eq!(rows_detail(&last), Some(grouped(rows as u64)));
        assert_eq!(
            last.title.english(),
            format!(
                "Table · rows {}–{}",
                grouped(last_page + 1),
                grouped(rows as u64)
            )
        );
        let empty = read("empty.csv", b"", 0);
        assert!(empty.columns.is_empty() && empty.rows.is_empty() && empty.details.is_empty());
    }

    /// A quote never closed, past the bound for a row: refused, never the
    /// rest of the file held as one field. A tab-separated cell starting
    /// with a quote is that text.
    #[test]
    fn a_row_is_bounded_and_tab_separated_values_have_no_quotes() {
        let mut text = String::from("a,\"b\n");
        text.push_str(&"x\n".repeat(inspection::limits::TEXT_INPUT / 2 + 1024));
        let unclosed = held("unclosed.csv", text.as_bytes());
        let cancel = CancelToken::new();
        assert!(table(&unclosed, false, 0, limits::Bounds::QUICK, &cancel).is_err());
        let data = read("quoted.tsv", b"name\tnote\n\"it\ta\n", 0);
        assert_eq!(data.rows[0].cells, ["\"it", "a"]);
    }

    #[test]
    fn cells_are_cut_at_the_limit_and_counted() {
        let mut truncated = 0;
        let short = "é".repeat(limits::TABLE_CELL);
        assert_eq!(bounded_cell(&short, &mut truncated), short);
        assert_eq!(truncated, 0);
        let long = "é".repeat(limits::TABLE_CELL + 1);
        let cut = bounded_cell(&long, &mut truncated);
        assert_eq!(cut.chars().count(), limits::TABLE_CELL + 1);
        assert!(cut.ends_with('…'));
        assert_eq!(truncated, 1);
    }
}
