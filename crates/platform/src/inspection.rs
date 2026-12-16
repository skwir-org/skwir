//! Shared bounded reads and embedded image decoding, called only by workers.
use skwir_core::{
    CancelToken,
    inspection::{Block, Inspection, InspectionKind, Row},
    preview::{FileSource, ReadSeek},
    thumbs::Image,
    words,
    words::{Size, Words},
};
use std::{borrow::Cow, io::Read, path::Path};

/// Every preview bound, in one place. Plugins and helpers name these instead
/// of repeating literals, so a limit changes once and stays consistent across
/// the process boundary: the archive worker receives its member bound as an
/// argument rather than compiling its own copy.
pub mod limits {
    use std::time::Duration;

    /// Text inputs that are parsed whole: Markdown, tables, structured code.
    pub const TEXT_INPUT: usize = 2 * 1024 * 1024;
    /// Binary inputs read whole: fonts, mail, embedded images, container members.
    pub const BINARY_INPUT: usize = 16 * 1024 * 1024;
    /// Declared expansion of every resource in one EPUB container.
    pub const CONTAINER_EXPANSION: u64 = 128 * 1024 * 1024;
    /// Members listed from one container: archive entries, EPUB resources.
    pub const CONTAINER_MEMBERS: usize = 4000;
    /// Bytes of all listed member names together.
    pub const MEMBER_NAMES: usize = 256 * 1024;
    /// Fixed JSON fields per listed member (`index`, `size`, three flags, punctuation).
    pub const MEMBER_JSON_OVERHEAD: usize = 160;
    /// Helper listing output, derived from the name bound: JSON escaping expands
    /// a byte to at most six characters (`\u00XX`), plus fixed fields per entry.
    /// Full preview's listing is the largest (`WHOLE_MEMBER_NAMES`).
    pub const HELPER_OUTPUT: u64 =
        (WHOLE_MEMBER_NAMES * 6 + WHOLE_CONTAINER_MEMBERS * MEMBER_JSON_OVERHEAD) as u64;
    pub const HELPER_TIMEOUT: Duration = Duration::from_secs(15);
    /// One hexadecimal page.
    pub const HEX_PAGE: u64 = 4096;
    pub const HEX_NEEDLE: usize = 4096;
    /// Semantic blocks per rich document; rows per contents listing.
    pub const BLOCKS: usize = 2000;
    /// Bytes per logical line: code lines and split rich-text rows. Must match
    /// the row split in `skwir_core::inspection::split_blocks`.
    pub const LINE_BYTES: usize = skwir_core::inspection::LINE_BYTES;
    pub const CODE_LINES: usize = 10000;
    pub const CODE_NODES: usize = 10000;
    /// Nesting depth of parsed documents, contents trees and archive paths.
    pub const NESTING: usize = 64;
    /// Element depth of HTML read in reading mode.
    pub const HTML_DEPTH: usize = 128;
    /// Element depth a walk of a document's XML follows (Word's,
    /// `OpenDocument`'s, a page's SVG frame), wrappers included: what a
    /// file nests deeper is left out, rather than the walk's stack
    /// overflowing, which aborts the whole process.
    pub const XML_DEPTH: usize = 128;
    /// Element depth of an XML text that is parsed at all (`xml_depth`):
    /// the parser (roxmltree's, usvg's too) recurses once for each level,
    /// so a few kilobytes nested twenty thousand deep overflowed the stack
    /// and aborted the whole process. A worker's stack
    /// (`scheduler::WORKER_STACK`) holds four times this in a release
    /// build, twice in a debug one; no document a person made comes near.
    pub const XML_PARSED_DEPTH: usize = 512;
    /// Nodes of an XML text parsed whole (`xml_document`), what its
    /// entities expand to included.
    pub const XML_NODES: u32 = 1 << 20;
    /// Nesting of a stylesheet's functions and blocks that is read
    /// (`calc(var(--a, calc(…)))`, `:not(:is(…))`): the CSS parser and
    /// the selectors' recurse once a level, with no bound of their own,
    /// so a style attribute of a few hundred kilobytes nested a hundred
    /// thousand deep overflowed the stack and aborted the whole process.
    /// A value nested deeper is left out, a rule whose selector is is
    /// skipped; no stylesheet a person wrote comes near.
    pub const CSS_DEPTH: usize = 32;
    /// Style rules kept for one page, the built-in ones included; its
    /// stylesheets together are bounded by `TEXT_INPUT`.
    pub const STYLE_RULES: usize = 4000;
    pub const EMBEDDED_IMAGES: usize = 8;
    /// Decoded embedded images: pixel side, decoder allocation and display
    /// side. The side is as long as a page's part may be
    /// (`document::MAX_PART_SIDE`): what bounds a picture is its bytes
    /// (`IMAGE_ALLOC`), so a tall one (a webtoon's page, 800 × 12 000) is
    /// read as a square one of as many pixels is (ADR-147).
    pub const IMAGE_SIDE: u32 = skwir_core::document::MAX_PART_SIDE;
    pub const IMAGE_ALLOC: u64 = 128 * 1024 * 1024;
    pub const IMAGE_DISPLAY_SIDE: u32 = 1600;
    /// The largest side a picture shown zoomed in (a page, a comic's) is
    /// drawn or decoded at: about 45 MB of pixels for a page of a comic.
    /// Past it, a zoom enlarges these pixels.
    pub const PICTURE_SIDE: u32 = skwir_core::document::MAX_SIDE;
    /// The most pixels a picture the preview shows is held with, whole (64
    /// MiB of them, of what may be decoded, `PICTURE_PIXELS`): a tall or
    /// wide one as many as a square one, which a side alone held at a
    /// fraction (2000 × 11 500 at 712 × 4096). Past it, a zoom enlarges
    /// these pixels (ADR-146).
    pub const PICTURE_HELD: u64 = 4096 * 4096;
    /// Bytes of a picture read to learn its size before it is shown: a
    /// raster header, with room for the metadata a JPEG may put first.
    pub const PICTURE_HEADER: usize = 256 * 1024;
    pub const TABLE_ROWS: usize = 500;
    pub const TABLE_COLUMNS: usize = 64;
    /// Characters kept per table cell; longer cells are marked truncated.
    pub const TABLE_CELL: usize = 1024;
    /// Characters of one fact in the panel's Properties.
    pub const DETAIL_CHARS: usize = 256;
    pub const ATTACHMENTS: usize = 100;
    pub const ADDRESSES: usize = 50;
    /// Font specimen text and characters per character-sheet section.
    pub const SPECIMEN_CHARS: usize = 200;
    pub const SHEET_GLYPHS: usize = 192;

    /// The pixels of a picture the panel decodes (`width × height`).
    pub const PICTURE_PIXELS: u64 = 64 * 1024 * 1024;

    // Full preview's bounds (`Bounds`), past those above that keep a
    // preview quick: what a worker can still hold of one file the user
    // asked for, a few hundred megabytes at most.
    pub const WHOLE_TEXT_INPUT: usize = 32 * 1024 * 1024;
    pub const WHOLE_BINARY_INPUT: usize = 128 * 1024 * 1024;
    pub const WHOLE_BLOCKS: usize = 100_000;
    pub const WHOLE_CODE_LINES: usize = 100_000;
    pub const WHOLE_CODE_NODES: usize = 100_000;
    pub const WHOLE_CONTAINER_MEMBERS: usize = 64_000;
    pub const WHOLE_MEMBER_NAMES: usize = 4 * 1024 * 1024;
    /// A row draws every column it has (`inspector_rows`): a few hundred
    /// keep a scroll smooth.
    pub const WHOLE_TABLE_COLUMNS: usize = 256;
    /// What `image` decodes within its own allocation bound (512 MiB) at
    /// four bytes a pixel.
    pub const WHOLE_PICTURE_PIXELS: u64 = 128 * 1024 * 1024;

    /// What a preview of one file reads and shows at most, as the user
    /// asked: the bounds above that keep it quick, or, once they asked for
    /// all of the file (`InspectRequest::whole`, Full preview), Full
    /// preview's. Only those bounds are lifted: the ones that keep hostile
    /// input out (nesting, inflation, a decoder's allocation, a container's
    /// declared expansion, a cell, a line) stay as they are.
    ///
    /// A provider takes them from the request (`Bounds::of`) and reads every
    /// bound they hold through them. What it leaves out by them it says
    /// (`Inspection::whole_available`, set from `Bounds::cut`), and what it
    /// refuses by them it refuses with `Bounds::refuse`, so the panel
    /// offers Full preview for exactly what Full preview shows.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Bounds {
        whole: bool,
    }

    impl Bounds {
        /// The bounds that keep a preview quick: a thumbnail's, an agent's.
        pub const QUICK: Bounds = Bounds { whole: false };
        /// Full preview's.
        pub const WHOLE: Bounds = Bounds { whole: true };

        /// The bounds `view` asks for.
        pub fn of(view: &skwir_core::inspection::InspectRequest) -> Self {
            Bounds { whole: view.whole }
        }

        /// `quick` or `whole`, as asked: a bound of a provider's own (a
        /// circuit's input) chosen alike.
        pub fn choose<T>(self, quick: T, whole: T) -> T {
            if self.whole { whole } else { quick }
        }

        /// Text parsed whole: Markdown, a page, structured data.
        pub fn text_input(self) -> usize {
            self.choose(TEXT_INPUT, WHOLE_TEXT_INPUT)
        }
        /// A file read whole: a font, a message, a notebook, an archive's
        /// member written out. Not what a container's member inflates to,
        /// which keeps `BINARY_INPUT`.
        pub fn binary_input(self) -> usize {
            self.choose(BINARY_INPUT, WHOLE_BINARY_INPUT)
        }
        /// Blocks of a rich document, a playlist's tracks.
        pub fn blocks(self) -> usize {
            self.choose(BLOCKS, WHOLE_BLOCKS)
        }
        /// Lines and nodes of structured data shown as code.
        pub fn code_lines(self) -> usize {
            self.choose(CODE_LINES, WHOLE_CODE_LINES)
        }
        pub fn code_nodes(self) -> usize {
            self.choose(CODE_NODES, WHOLE_CODE_NODES)
        }
        /// An archive's members listed, and the bytes of their names.
        pub fn members(self) -> usize {
            self.choose(CONTAINER_MEMBERS, WHOLE_CONTAINER_MEMBERS)
        }
        pub fn member_names(self) -> usize {
            self.choose(MEMBER_NAMES, WHOLE_MEMBER_NAMES)
        }
        pub fn table_columns(self) -> usize {
            self.choose(TABLE_COLUMNS, WHOLE_TABLE_COLUMNS)
        }
        pub fn picture_pixels(self) -> u64 {
            self.choose(PICTURE_PIXELS, WHOLE_PICTURE_PIXELS)
        }

        /// Whether what these bounds left out Full preview shows:
        /// `Inspection::whole_available` for a preview cut by them.
        pub fn cut(self) -> bool {
            !self.whole
        }

        /// The refusal of a file past one of these bounds, saying
        /// `message`: one the panel offers Full preview for
        /// (`inspection::TooLarge`) while they are the quick ones. A whole
        /// message, its bound an argument of it (ADR-139), never a
        /// fragment the refusal is written around.
        pub fn refuse(self, message: impl Into<skwir_core::words::Words>) -> anyhow::Error {
            let message: skwir_core::words::Words = message.into();
            if self.whole {
                message.into()
            } else {
                skwir_core::inspection::TooLarge(message).into()
            }
        }
    }
}

/// Refuse an XML text whose elements nest deeper than
/// `limits::XML_PARSED_DEPTH`, before it is parsed: read as the parser
/// reads it, without building anything, comments, character data,
/// processing instructions and a document type passed over, and quoted
/// attribute values within a tag.
///
/// # Errors
/// When it nests too deep.
pub fn xml_depth(text: &[u8]) -> anyhow::Result<()> {
    anyhow::ensure!(
        nesting(text, limits::XML_PARSED_DEPTH) <= limits::XML_PARSED_DEPTH,
        too_deep()
    );
    Ok(())
}

/// Why an XML text nested past `limits::XML_PARSED_DEPTH` is not read.
fn too_deep() -> Words {
    words!(
        inspection_xml_too_deep = "it nests its elements deeper than { $count ->
                [one] { $count } level
               *[other] { $count } levels
            }",
        count = limits::XML_PARSED_DEPTH,
        note = "Why an XML file is not shown, after what could not be read. count: the most levels read (512)."
    )
}

/// How deep `text` nests its elements, counted up to just past `most`.
fn nesting(text: &[u8], most: usize) -> usize {
    let find = |from: usize, what: &[u8]| {
        text.get(from..)
            .and_then(|rest| rest.windows(what.len()).position(|w| w == what))
            .map(|at| from + at + what.len())
    };
    let (mut depth, mut deepest, mut i) = (0usize, 0usize, 0usize);
    while let Some(at) = text
        .get(i..)
        .and_then(|rest| rest.iter().position(|&b| b == b'<'))
    {
        i += at;
        let rest = &text[i..];
        let next = if rest.starts_with(b"<!--") {
            find(i + 4, b"-->")
        } else if rest.starts_with(b"<![CDATA[") {
            find(i + 9, b"]]>")
        } else if rest.starts_with(b"<?") {
            find(i + 2, b"?>")
        } else if rest.starts_with(b"<!") {
            // A document type, its internal subset in brackets.
            let mut brackets = 0usize;
            rest.iter()
                .enumerate()
                .skip(2)
                .find(|&(_, &b)| match b {
                    b'[' => {
                        brackets += 1;
                        false
                    }
                    b']' => {
                        brackets = brackets.saturating_sub(1);
                        false
                    }
                    b'>' => brackets == 0,
                    _ => false,
                })
                .map(|(n, _)| i + n + 1)
        } else {
            // A tag, its attributes' values quoted.
            let mut quote = None;
            let end = rest
                .iter()
                .enumerate()
                .skip(1)
                .find(|&(_, &b)| match quote {
                    Some(q) => {
                        if b == q {
                            quote = None;
                        }
                        false
                    }
                    None if b == b'"' || b == b'\'' => {
                        quote = Some(b);
                        false
                    }
                    None => b == b'>',
                });
            let Some((n, _)) = end else {
                break;
            };
            if rest.get(1) == Some(&b'/') {
                depth = depth.saturating_sub(1);
            } else if rest[n - 1] != b'/' {
                depth += 1;
                deepest = deepest.max(depth);
                if deepest > most {
                    break;
                }
            }
            Some(i + n + 1)
        };
        let Some(next) = next else {
            break;
        };
        i = next;
    }
    deepest
}

/// An XML text that may declare entities in its document type (an FB2, a
/// book's XHTML, a property list), parsed once it is known to stay within
/// what is parsed whole: its elements nest at most
/// `limits::XML_PARSED_DEPTH` deep, what its entities hold included; what
/// naming its entities adds is at most `limits::TEXT_INPUT` bytes, counted
/// before anything is expanded; it makes at most `limits::XML_NODES` nodes.
/// roxmltree bounds how deep references nest and how many one reference
/// makes, not how many a text makes: a megabyte named a million times was a
/// terabyte, and the allocation that failed aborted the whole process.
///
/// # Errors
/// When it is past one of those bounds, declares its entities in a way
/// roxmltree does not read, or is not well-formed.
pub fn xml_document(text: &str) -> anyhow::Result<roxmltree::Document<'_>> {
    let declared = Declared::of(text.as_bytes())?;
    let body = &text.as_bytes()[declared.end..];
    let (added, deepest) = declared.named(body);
    anyhow::ensure!(
        nesting(body, limits::XML_PARSED_DEPTH).saturating_add(deepest) <= limits::XML_PARSED_DEPTH,
        too_deep()
    );
    anyhow::ensure!(
        added <= limits::TEXT_INPUT as u64,
        words!(
            inspection_xml_entities = "its entities expand past { $size }",
            size = Size(limits::TEXT_INPUT as u64),
            note = "Why an XML file is not shown: the entities its document type declares would make it larger than this. size: that bound (2 MB)."
        )
    );
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: limits::XML_NODES,
        ..roxmltree::ParsingOptions::default()
    };
    Ok(roxmltree::Document::parse_with_options(text, options)?)
}

/// The entities a text's document type declares, as roxmltree reads them:
/// each with what it expands to, and where the document type ends.
struct Declared<'a> {
    expanded: std::collections::HashMap<&'a [u8], Expansion>,
    /// Where what follows the document type starts: 0 without one.
    end: usize,
}

/// What an entity is, its own entities expanded: its bytes, and how deep
/// its elements nest.
#[derive(Clone, Copy)]
struct Expansion {
    bytes: u64,
    depth: usize,
}

impl Expansion {
    /// An entity that names itself, which roxmltree refuses where it is
    /// named.
    const ENDLESS: Expansion = Expansion {
        bytes: u64::MAX,
        depth: usize::MAX,
    };
}

impl<'a> Declared<'a> {
    fn of(text: &'a [u8]) -> anyhow::Result<Self> {
        let unread = || {
            anyhow::Error::from(words!(
                inspection_xml_doctype = "its document type is not read",
                note = "Why an XML file is not shown: its DOCTYPE declaration is written in a way the reader does not take."
            ))
        };
        let none = |end| Declared {
            expanded: std::collections::HashMap::new(),
            end,
        };
        // Before it: a byte order mark, the declaration, comments,
        // instructions.
        let mut c = Cursor {
            text,
            at: if text.starts_with(b"\xEF\xBB\xBF") {
                3
            } else {
                0
            },
        };
        loop {
            c.spaces();
            if c.eat(b"<?") {
                c.past(b"?>").ok_or_else(unread)?;
            } else if c.eat(b"<!--") {
                c.past(b"-->").ok_or_else(unread)?;
            } else if c.eat(b"<!DOCTYPE") {
                break;
            } else {
                return Ok(none(0));
            }
        }
        // Its name, an identifier outside (quoted), then what it declares
        // in brackets.
        c.spaces();
        c.word();
        c.spaces();
        if c.eat(b"SYSTEM") {
            c.spaces();
            c.quoted().ok_or_else(unread)?;
        } else if c.eat(b"PUBLIC") {
            c.spaces();
            c.quoted().ok_or_else(unread)?;
            c.spaces();
            c.quoted().ok_or_else(unread)?;
        }
        c.spaces();
        if c.eat(b">") {
            return Ok(none(c.at));
        }
        anyhow::ensure!(c.eat(b"["), unread());
        let mut values = std::collections::HashMap::new();
        loop {
            c.spaces();
            if c.eat(b"<!ENTITY") {
                c.spaces();
                // A parameter entity, which roxmltree names with `&` too.
                if c.eat(b"%") {
                    c.spaces();
                }
                let name = c.word();
                c.spaces();
                if let Some(value) = c.quoted() {
                    // The first declaration of a name binds.
                    values.entry(name).or_insert(value);
                } else {
                    // An external entity: nothing resolves it, and it is
                    // discarded.
                    loop {
                        c.spaces();
                        if c.rest().starts_with(b">") {
                            break;
                        }
                        if c.quoted().is_none() && c.word().is_empty() {
                            return Err(unread());
                        }
                    }
                }
                c.spaces();
                anyhow::ensure!(c.eat(b">"), unread());
            } else if c.eat(b"<!--") {
                c.past(b"-->").ok_or_else(unread)?;
            } else if c.eat(b"<?") {
                c.past(b"?>").ok_or_else(unread)?;
            } else if c.eat(b"<!ELEMENT") || c.eat(b"<!ATTLIST") || c.eat(b"<!NOTATION") {
                // As roxmltree reads them: up to the first `>`.
                c.past(b">").ok_or_else(unread)?;
            } else if c.eat(b"]") {
                c.spaces();
                anyhow::ensure!(c.eat(b">"), unread());
                return Ok(Declared {
                    expanded: expand(&values),
                    end: c.at,
                });
            } else {
                return Err(unread());
            }
        }
    }

    /// What naming its entities adds to `body`, in bytes, and how deep the
    /// elements of the deepest one named nest.
    fn named(&self, body: &[u8]) -> (u64, usize) {
        references(body)
            .filter_map(|name| Some((name, self.expanded.get(name)?)))
            .fold((0u64, 0usize), |(added, deepest), (name, entity)| {
                (
                    added.saturating_add(entity.bytes.saturating_sub(name.len() as u64 + 2)),
                    deepest.max(entity.depth),
                )
            })
    }
}

/// Each entity `values` declares, expanded: each after those it names,
/// once for each time it names them, so a chain or a tree of them is worked
/// out in one pass.
fn expand<'a>(
    values: &std::collections::HashMap<&'a [u8], &'a [u8]>,
) -> std::collections::HashMap<&'a [u8], Expansion> {
    let declared: Vec<&[u8]> = values.keys().copied().collect();
    let index: std::collections::HashMap<&[u8], usize> = declared
        .iter()
        .enumerate()
        .map(|(i, name)| (*name, i))
        .collect();
    // What each holds of its own, the entities it names, and those naming it.
    let mut own = Vec::with_capacity(declared.len());
    let mut named = vec![Vec::new(); declared.len()];
    let mut naming = vec![Vec::new(); declared.len()];
    for (i, name) in declared.iter().enumerate() {
        let value = values[name];
        let mut bytes = value.len() as u64;
        for reference in references(value) {
            if let Some(&j) = index.get(reference) {
                bytes -= reference.len() as u64 + 2;
                named[i].push(j);
                naming[j].push(i);
            }
        }
        own.push(Expansion {
            bytes,
            depth: nesting(value, limits::XML_PARSED_DEPTH),
        });
    }
    let mut waiting: Vec<usize> = named.iter().map(Vec::len).collect();
    let mut ready: Vec<usize> = (0..declared.len()).filter(|&i| waiting[i] == 0).collect();
    let mut done: Vec<Option<Expansion>> = vec![None; declared.len()];
    while let Some(i) = ready.pop() {
        let inner = named[i]
            .iter()
            .map(|&j| done[j].unwrap_or(Expansion::ENDLESS))
            .fold(Expansion { bytes: 0, depth: 0 }, |sum, e| Expansion {
                bytes: sum.bytes.saturating_add(e.bytes),
                depth: sum.depth.max(e.depth),
            });
        done[i] = Some(Expansion {
            bytes: own[i].bytes.saturating_add(inner.bytes),
            depth: own[i].depth.saturating_add(inner.depth),
        });
        for &user in &naming[i] {
            waiting[user] -= 1;
            if waiting[user] == 0 {
                ready.push(user);
            }
        }
    }
    declared
        .into_iter()
        .zip(done)
        .map(|(name, done)| (name, done.unwrap_or(Expansion::ENDLESS)))
        .collect()
}

/// The entities `text` names (`&name;`): not a character's number, nor
/// XML's five, which roxmltree reads as their characters.
fn references(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    memchr::memchr_iter(b'&', text).filter_map(move |at| {
        let rest = &text[at + 1..];
        let length = rest
            .iter()
            .take_while(|&&b| !is_space(b) && !b";&<>\"'#".contains(&b))
            .count();
        let name = &rest[..length];
        (length > 0
            && rest.get(length) == Some(&b';')
            && !matches!(name, b"lt" | b"gt" | b"amp" | b"quot" | b"apos"))
        .then_some(name)
    })
}

/// XML's white space.
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

/// Where a document type is read.
struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a [u8] {
        &self.text[self.at..]
    }

    fn spaces(&mut self) {
        self.at += self.rest().iter().take_while(|&&b| is_space(b)).count();
    }

    /// Past `what`, when it is next.
    fn eat(&mut self, what: &[u8]) -> bool {
        let next = self.rest().starts_with(what);
        if next {
            self.at += what.len();
        }
        next
    }

    /// Past the next `what`.
    fn past(&mut self, what: &[u8]) -> Option<()> {
        self.at += memchr::memmem::find(self.rest(), what)? + what.len();
        Some(())
    }

    /// A name, or another word of a declaration.
    fn word(&mut self) -> &'a [u8] {
        let rest = self.rest();
        let length = rest
            .iter()
            .take_while(|&&b| !is_space(b) && !b"[]>\"'".contains(&b))
            .count();
        self.at += length;
        &rest[..length]
    }

    /// A quoted literal, when one is next: what it holds.
    fn quoted(&mut self) -> Option<&'a [u8]> {
        let rest = self.rest();
        let quote = *rest.first().filter(|q| matches!(q, b'"' | b'\''))?;
        let length = memchr::memchr(quote, &rest[1..])?;
        self.at += length + 2;
        Some(&rest[1..=length])
    }
}

pub fn check(cancel: &CancelToken) -> anyhow::Result<()> {
    anyhow::ensure!(!cancel.is_cancelled(), "preview cancelled");
    Ok(())
}
/// What a failed open says: a named pipe or a device is refused
/// (`file::open_regular`) rather than blocking the worker.
fn opened<T>(result: std::io::Result<T>) -> anyhow::Result<T> {
    result.map_err(|error| {
        if error.kind() == std::io::ErrorKind::InvalidInput {
            words!(
                inspection_not_regular = "preview needs a regular file",
                note = "Why a pipe, a socket or a device is not previewed."
            )
            .into()
        } else {
            error.into()
        }
    })
}
/// A regular file read by a preview that streams it (a table, a byte
/// search): what the preview holds of it (`preview::Held`, ADR-101), or
/// its path opened through `file::open_regular`.
pub fn open<S: FileSource + ?Sized>(file: &S) -> anyhow::Result<Box<dyn ReadSeek + Send>> {
    opened(file.open_reader())
}
/// Up to `limit` bytes of a regular file from `offset`.
pub fn read<S: FileSource + ?Sized>(
    file: &S,
    offset: u64,
    limit: usize,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<u8>> {
    check(cancel)?;
    let out = opened(file.read_range(offset, limit, cancel))?.into_owned();
    check(cancel)?;
    Ok(out)
}
/// A whole file of at most `limit` bytes, a bound `bounds` chose (a font's
/// `binary_input`, a circuit's own): past it, refused by `bounds` saying
/// `refusal`, so the panel offers Full preview while they are the quick
/// ones. `refusal` is a whole message, the bound an argument of it
/// (`words::Size`). Its length is asked first: a file far past the bound
/// is refused unread.
pub fn read_within<'a, S: FileSource + ?Sized>(
    file: &'a S,
    limit: usize,
    bounds: limits::Bounds,
    refusal: impl Into<Words>,
    cancel: &CancelToken,
) -> anyhow::Result<Cow<'a, [u8]>> {
    whole_within(file, limit, cancel, move || bounds.refuse(refusal))
}
/// A whole file of at most `limit` bytes, else what `refuse` makes.
fn whole_within<'a, S: FileSource + ?Sized>(
    file: &'a S,
    limit: usize,
    cancel: &CancelToken,
    refuse: impl FnOnce() -> anyhow::Error,
) -> anyhow::Result<Cow<'a, [u8]>> {
    check(cancel)?;
    let bytes = opened(file.read_whole(limit as u64, cancel))?;
    check(cancel)?;
    bytes.ok_or_else(refuse)
}
/// A file read whole (a font, a message, a notebook) within `bounds`'
/// `binary_input`, refused past it saying `refusal` (`read_within`).
pub fn read_file<'a, S: FileSource + ?Sized>(
    file: &'a S,
    bounds: limits::Bounds,
    refusal: impl Into<Words>,
    cancel: &CancelToken,
) -> anyhow::Result<Cow<'a, [u8]>> {
    read_within(file, bounds.binary_input(), bounds, refusal, cancel)
}
/// A whole file of at most `limit` bytes, refused past it saying
/// `refusal`: a whole message, the bound an argument of it
/// (`words::Size`).
pub fn read_bounded<'a, S: FileSource + ?Sized>(
    file: &'a S,
    limit: usize,
    refusal: impl Into<Words>,
    cancel: &CancelToken,
) -> anyhow::Result<Cow<'a, [u8]>> {
    whole_within(file, limit, cancel, move || {
        anyhow::Error::from(Into::<Words>::into(refusal))
    })
}
/// Copy at most `limit` bytes from a stream; more is refused saying
/// `refusal` (a whole message, the bound an argument of it), never a
/// truncation.
pub fn copy_bounded(
    source: impl Read,
    limit: usize,
    refusal: impl Into<Words>,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<u8>> {
    copy_with(source, limit, cancel, move || {
        anyhow::Error::from(Into::<Words>::into(refusal))
    })
}
/// `copy_bounded`, refused past `limit` with what `refuse` makes.
fn copy_with(
    mut source: impl Read,
    limit: usize,
    cancel: &CancelToken,
    refuse: impl FnOnce() -> anyhow::Error,
) -> anyhow::Result<Vec<u8>> {
    check(cancel)?;
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let n = source.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        if out.len() + n > limit {
            return Err(refuse());
        }
        out.extend_from_slice(&chunk[..n]);
        check(cancel)?;
    }
    Ok(out)
}

/// How the bytes of a text were read. Anything but UTF-8 was an assumption,
/// and the preview says so (`notice`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8, with or without a byte order mark (which is dropped).
    Utf8,
    /// UTF-16, as its byte order mark said.
    Utf16Le,
    Utf16Be,
    /// Not UTF-8 and no mark: the Western legacy code page, which reads any
    /// byte (spreadsheet exports, old playlists and subtitles are written so).
    Windows1252,
}
impl Encoding {
    pub fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf16Le => "UTF-16LE",
            Self::Utf16Be => "UTF-16BE",
            Self::Windows1252 => "Windows-1252",
        }
    }
    /// Bytes read in this encoding, whatever they look like: a stream that
    /// was told its encoding once (a table's cells) reads every piece alike.
    pub fn decode(self, bytes: &[u8]) -> Cow<'_, str> {
        let encoding = match self {
            Self::Utf8 => return String::from_utf8_lossy(bytes),
            Self::Utf16Le => encoding_rs::UTF_16LE,
            Self::Utf16Be => encoding_rs::UTF_16BE,
            Self::Windows1252 => encoding_rs::WINDOWS_1252,
        };
        encoding.decode_without_bom_handling(bytes).0
    }
    /// What a preview says about the encoding, or nothing for UTF-8.
    pub fn notice(self) -> Option<Words> {
        (self != Self::Utf8).then(|| {
            words!(
                inspection_read_as = "Read as { $encoding }",
                encoding = self.name(),
                note = "A preview's notice: the text had no mark of its encoding and was read in this one. encoding: its name (Windows-1252, UTF-16LE)."
            )
        })
    }
}

/// Text from bytes: a byte order mark (UTF-8 or UTF-16) decides, else UTF-8,
/// else Windows-1252. Never fails: every byte means something in the last.
pub fn decode(bytes: &[u8]) -> (Cow<'_, str>, Encoding) {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _) = encoding.decode_with_bom_removal(bytes);
        let which = if encoding == encoding_rs::UTF_16LE {
            Encoding::Utf16Le
        } else if encoding == encoding_rs::UTF_16BE {
            Encoding::Utf16Be
        } else {
            Encoding::Utf8
        };
        return (text, which);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => (Cow::Borrowed(text), Encoding::Utf8),
        Err(_) => (
            encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0,
            Encoding::Windows1252,
        ),
    }
}

/// A whole text file parsed by a format (Markdown, tables, structured data),
/// within `bounds`' `text_input` (`read_within`), decoded by `decode`, with
/// the encoding it was read in.
pub fn read_text<S: FileSource + ?Sized>(
    file: &S,
    bounds: limits::Bounds,
    cancel: &CancelToken,
) -> anyhow::Result<(String, Encoding)> {
    let limit = bounds.text_input();
    let refusal = words!(
        inspection_text_too_large = "The text exceeds the { $size } preview limit",
        size = Size(limit as u64),
        note = "Why a text is not previewed: it is larger than the preview reads. size: that bound (2 MB)."
    );
    let bytes = read_within(file, limit, bounds, refusal, cancel)?;
    let (text, encoding) = decode(&bytes);
    Ok((text.into_owned(), encoding))
}
/// A file's own text behind a rendered presentation: what any text file
/// is (`plain`), with the switch back to the presentation.
pub fn source(
    held: &std::sync::Arc<skwir_core::preview::Held>,
    mime: Option<&str>,
    cancel: &CancelToken,
) -> anyhow::Result<Inspection> {
    let mut data = plain(held, mime, cancel)?;
    data.source_available = true;
    Ok(data)
}

/// Any text file that has no presentation of its own, read where it is
/// shown (ADR-051): its first rows, and the file (`Inspection::text`) for
/// the view to read on from. It is the same view as `source`, so every
/// text file is read, searched and copied the same way. `mime` is its type
/// as settled, for what it is colored as (`highlight::language_of`).
pub fn plain(
    held: &std::sync::Arc<skwir_core::preview::Held>,
    mime: Option<&str>,
    cancel: &CancelToken,
) -> anyhow::Result<Inspection> {
    use crate::text_rows::{Form, STRIDE, origin, read};
    let form = Form::of(held.head());
    // One more than shown says whether there is more.
    let mut rows = read(held, form, (0, origin(form)), 0..STRIDE + 1, cancel)?;
    let path = held.path();
    let whole = rows.len() as u64 <= STRIDE;
    rows.truncate(STRIDE as usize);
    let language = crate::highlight::language_of(path, mime);
    let lines = rows.iter().filter(|row| row.first).count();
    Ok(Inspection {
        kind: InspectionKind::Code,
        // Counted by the view, as it reads, unless this is all of it.
        title: if whole {
            words!(
                inspection_lines = "{ $count ->
                        [one] { $count } line
                       *[other] { $count } lines
                    }",
                count = lines,
                note = "A text preview's title: how many lines the file has."
            )
        } else {
            Words::default()
        },
        blocks: rows
            .into_iter()
            .map(|row| Block {
                text: row.text,
                code: true,
                language: language.clone(),
                ..Block::default()
            })
            .collect(),
        notices: form.encoding.notice().into_iter().collect(),
        text: Some(skwir_core::inspection::TextFile {
            path: path.to_path_buf(),
            language,
            whole,
            held: Some(std::sync::Arc::clone(held)),
        }),
        ..Inspection::default()
    })
}

/// The code view of `text`: a block per line in `language` (a file
/// extension or name, as the highlighter takes it). Text the view's bounds
/// do not hold (a minified file is one endless line) stays one block of
/// plain text. Formats that show a text of their own as source (a book's
/// chapter) use this rather than one big block.
pub fn code_lines(text: &str, language: Option<String>) -> Inspection {
    let bounded = text.lines().count() <= limits::CODE_LINES
        && text.lines().all(|line| line.len() <= limits::LINE_BYTES);
    let (kind, blocks) = if bounded {
        let blocks = text
            .lines()
            .map(|line| Block {
                text: line.to_owned(),
                code: true,
                language: language.clone(),
                ..Block::default()
            })
            .collect();
        (InspectionKind::Code, blocks)
    } else {
        let block = Block {
            text: text.to_owned(),
            code: true,
            language,
            ..Block::default()
        };
        (InspectionKind::Text, vec![block])
    };
    Inspection {
        kind,
        blocks,
        ..Inspection::default()
    }
}

/// What a picture embedded in a file may ask the decoder for: its sides
/// and its pixels' bytes (`limits::IMAGE_SIDE`, `IMAGE_ALLOC`), checked
/// before anything is allocated. Every decoder of such a picture is given
/// them, a bitmap read from a header of its own too.
pub fn image_limits() -> image::Limits {
    let mut image_limits = image::Limits::default();
    image_limits.max_image_width = Some(limits::IMAGE_SIDE);
    image_limits.max_image_height = Some(limits::IMAGE_SIDE);
    image_limits.max_alloc = Some(limits::IMAGE_ALLOC);
    image_limits
}

pub fn image(bytes: &[u8]) -> anyhow::Result<Image> {
    picture(bytes, limits::IMAGE_DISPLAY_SIDE).map(|decoded| Image {
        width: decoded.width,
        height: decoded.height,
        rgba: decoded.rgba.into(),
    })
}
/// A picture decoded (`picture`): its pixels, and its own size.
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub own: (u32, u32),
}
/// Why a picture a document names (beside it, or inside its package) is not
/// read: it is larger than `limit` bytes (`read_bounded`'s refusal).
pub fn image_too_large(limit: usize) -> Words {
    words!(
        inspection_embedded_image_limit = "An embedded image exceeds the { $size } preview limit",
        size = Size(limit as u64),
        note = "Why a picture a document names is not shown. size: the largest read (16 MB)."
    )
}
/// A picture decoded with at most `side` pixels on its longer side, never
/// enlarged, with its own size, what 100% is: a page of a comic as the
/// reader asks for it. Bounded by `limits::PICTURE_SIDE`, or, for a tall
/// or wide picture, as many pixels as a page may hold
/// (`document::held_side`, ADR-147): a webtoon's page as long as it is.
pub fn picture(bytes: &[u8], side: u32) -> anyhow::Result<Decoded> {
    crate::picture::formats();
    let asked = side;
    let side = side.clamp(64, limits::PICTURE_SIDE);
    anyhow::ensure!(
        bytes.len() <= limits::BINARY_INPUT,
        words!(
            inspection_image_too_large = "Embedded image exceeds { $size }",
            size = Size(limits::BINARY_INPUT as u64),
            note = "Why a picture inside a document is not shown. size: the largest read (16 MB)."
        )
    );
    if is_svg(bytes) {
        return svg(bytes, side);
    }
    let reader = || -> anyhow::Result<_> {
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        reader.limits(image_limits());
        Ok(reader)
    };
    let first = reader()?;
    let jpeg = first.format() == Some(image::ImageFormat::Jpeg);
    // Its own size, from its header, checked against the limits.
    let own = crate::picture::size(reader()?)?;
    let held = skwir_core::document::held_side(
        own.0 as f32,
        own.1 as f32,
        skwir_core::document::MAX_PART_SIDE,
    );
    let side = asked.clamp(64, limits::PICTURE_SIDE.max(held));
    // A JPEG larger than asked is decoded at the least of its reduced
    // scales that still covers `side` (`picture::jpeg_fitted`): a comic's
    // page asked small, or drawn small first while it is drawn sharp,
    // computes a fraction of its pixels, as a thumbnail does. Only where
    // what that decode holds is within the bound: a progressive JPEG's
    // coefficients at a quarter or a half can be more than its pixels
    // whole. Any other picture is decoded whole, within the limits.
    let fitted = if jpeg {
        crate::picture::jpeg_fitted(
            &mut std::io::Cursor::new(bytes),
            side,
            crate::picture::Threads::Caller,
            limits::IMAGE_ALLOC,
        )?
    } else {
        None
    };
    let img = if let Some(img) = fitted {
        img
    } else {
        // Only shrunk: a tiny icon is never scaled up to the display side,
        // which would hand the UI megabytes of pixels per embedded image.
        crate::picture::shrink(crate::picture::decode(first, image_limits())?, side)
    };
    let img = img.into_rgba8();
    Ok(Decoded {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
        own,
    })
}
/// The part `part` of a picture (a comic's page zoomed past what is held
/// of it whole, ADR-147): only that region decoded, at the scale where the
/// whole's longer side is `side` (`picture::decode_region`), read as
/// [`picture`] reads it, within its limits. With its own size, and the
/// part exactly as decoded. A drawing has none: its whole is drawn.
pub fn picture_part(
    bytes: &[u8],
    part: skwir_core::document::Part,
    side: u32,
) -> anyhow::Result<(Decoded, skwir_core::document::Part)> {
    anyhow::ensure!(
        bytes.len() <= limits::BINARY_INPUT && !is_svg(bytes),
        "no part of this picture is decoded alone"
    );
    let reader = || -> anyhow::Result<_> {
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        reader.limits(image_limits());
        Ok(reader)
    };
    let own = crate::picture::size(reader()?)?;
    anyhow::ensure!(
        u64::from(own.0) * u64::from(own.1) <= limits::PICTURE_PIXELS,
        "the picture is larger than a page may be"
    );
    let region = part.pixels(own.0, own.1);
    let img = crate::picture::decode_region(
        reader()?,
        own,
        region,
        side.clamp(64, skwir_core::document::MAX_PART_SIDE),
        crate::picture::Threads::Caller,
    )?
    .into_rgba8();
    Ok((
        Decoded {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
            own,
        },
        skwir_core::document::Part::of_pixels(region, own.0, own.1),
    ))
}

/// The size a picture of `width` × `height` is shown at: its own, or
/// shrunk to fit `side`.
fn shown(width: u32, height: u32, side: u32) -> (u32, u32) {
    let side = f64::from(side);
    let scale = (side / f64::from(width.max(1)))
        .min(side / f64::from(height.max(1)))
        .min(1.);
    let fit = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    (fit(width), fit(height))
}
/// The size `image` would show a picture at, read from as much of the file
/// as `bytes` holds: a raster format's header is enough, an SVG needs the
/// whole document. `None` when `bytes` do not tell.
pub fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let (width, height) = if is_svg(bytes) {
        let size = svg_tree(bytes).ok()?.size();
        (
            size.width().round().max(1.) as u32,
            size.height().round().max(1.) as u32,
        )
    } else {
        crate::picture::size(
            image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()?,
        )
        .ok()?
    };
    shown_size(width, height)
}

/// The size a picture of `width` by `height` is shown at, within the
/// display side; `None` for a size no picture shown can have.
pub fn shown_size(width: u32, height: u32) -> Option<(u32, u32)> {
    (width > 0 && height > 0 && width <= limits::IMAGE_SIDE && height <= limits::IMAGE_SIDE)
        .then(|| shown(width, height, limits::IMAGE_DISPLAY_SIDE))
}
/// Whether `bytes` are an SVG document rather than a raster image.
fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let head = String::from_utf8_lossy(head);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    (head.starts_with("<?xml") || head.starts_with("<svg") || head.starts_with("<!--"))
        && head.contains("<svg")
}
/// Rasterize an SVG picture at its own size, no larger than the display
/// side. It is inert: nothing it names outside itself (a file, a URL) is
/// read, only pictures embedded in it as data.
fn svg(bytes: &[u8], side: u32) -> anyhow::Result<Decoded> {
    let tree = svg_tree(bytes)?;
    let own = own_size(&tree);
    let (width, height) = shown(own.0, own.1, side);
    render_svg(&tree, own, (width, height))
}
/// A drawing file (SVG, or SVG compressed as `.svgz`) read whole, within
/// `bounds`' `binary_input` before and after inflating.
pub fn read_drawing<'a, S: FileSource + ?Sized>(
    file: &'a S,
    bounds: limits::Bounds,
    cancel: &CancelToken,
) -> anyhow::Result<Cow<'a, [u8]>> {
    let refusal = || {
        words!(
            inspection_drawing_too_large = "The drawing exceeds the { $size } preview limit",
            size = Size(bounds.binary_input() as u64),
            note = "Why an SVG drawing is not previewed: it is larger than the preview reads. size: that bound (16 MB)."
        )
    };
    let bytes = read_file(file, bounds, refusal(), cancel)?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        // Larger inflated than read: refused as a larger file would be.
        let inflated = flate2::read::GzDecoder::new(&bytes[..]);
        return copy_with(inflated, bounds.binary_input(), cancel, || {
            bounds.refuse(refusal())
        })
        .map(Cow::Owned);
    }
    Ok(bytes)
}
/// The size a drawing (`read_drawing`) declares: what 100% is.
pub fn drawing_size(bytes: &[u8]) -> anyhow::Result<(u32, u32)> {
    Ok(own_size(&svg_tree(bytes)?))
}
/// A drawing (`read_drawing`) rasterized for the preview, as inert as a
/// picture in a document. Without `side` it is drawn at its own size,
/// within the display side; with one, fitted to it on its longer side, and
/// enlarged too: a drawing has as many pixels as it is asked for, within
/// `limits::PICTURE_HELD`.
pub fn drawing(bytes: &[u8], side: Option<u32>) -> anyhow::Result<Decoded> {
    drawing_at(bytes, |_| side)
}
/// A drawing rasterized as `drawing` does, at the side `side_for` asks
/// from its own size (what the room it is fitted in gives it, ADR-146).
pub fn drawing_at(
    bytes: &[u8],
    side_for: impl FnOnce((u32, u32)) -> Option<u32>,
) -> anyhow::Result<Decoded> {
    let tree = svg_tree(bytes)?;
    let own = own_size(&tree);
    let drawn = match side_for(own) {
        None => shown(own.0, own.1, limits::IMAGE_DISPLAY_SIDE),
        Some(side) => {
            let most = crate::picture::side_within(own.0, own.1, limits::PICTURE_HELD);
            let side = f64::from(side.max(64).min(most));
            let scale = side / f64::from(own.0.max(own.1));
            let fit = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
            (fit(own.0), fit(own.1))
        }
    };
    render_svg(&tree, own, drawn)
}
/// A picture kept as its SVG (`Picture::Vector`) drawn `scale` times its
/// size at 100 % (the screen's pixels to the page's, a zoom, a printer's
/// resolution), within `limits::PICTURE_HELD` pixels, laid on its ground
/// where it has one.
pub fn vector(vector: &skwir_core::inspection::Vector, scale: f32) -> anyhow::Result<Image> {
    let tree = svg_tree(&vector.svg)?;
    let own = own_size(&tree);
    let asked = |length: f32| (f64::from(length * scale.max(0.01))).ceil().max(1.);
    let (width, height) = (asked(vector.width), asked(vector.height));
    let most = f64::from(crate::picture::side_within(
        width as u32,
        height as u32,
        limits::PICTURE_HELD,
    ));
    let fit = (most / width.max(height)).min(1.);
    let drawn = (
        ((width * fit).round() as u32).max(1),
        ((height * fit).round() as u32).max(1),
    );
    let mut decoded = render_svg(&tree, own, drawn)?;
    if let Some(ground) = vector.ground {
        for pixel in decoded.rgba.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            for (channel, under) in pixel[..3].iter_mut().zip(ground) {
                *channel =
                    ((u32::from(*channel) * alpha + u32::from(under) * (255 - alpha)) / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    Ok(Image {
        width: decoded.width,
        height: decoded.height,
        rgba: decoded.rgba.into(),
    })
}
/// A drawing (`read_drawing`) fitted within `side` pixels on its longer
/// side, however small: an icon, drawn at the size it is shown (`drawing`
/// keeps a preview's least). At most `limits::PICTURE_SIDE`.
pub fn drawing_within(bytes: &[u8], side: u32) -> anyhow::Result<Decoded> {
    drawing_styled(bytes, side, None)
}
/// A drawing fitted within `side` pixels as `drawing_within` fits it, with
/// `style_sheet` (CSS) laid under its own: what an icon theme's stylesheet
/// leaves for its users to fill (KDE's `current-color-scheme`), its rules
/// marked `!important` to win over the file's own.
pub fn drawing_styled(
    bytes: &[u8],
    side: u32,
    style_sheet: Option<&str>,
) -> anyhow::Result<Decoded> {
    let tree = svg_tree_styled(bytes, style_sheet)?;
    let own = own_size(&tree);
    let side = f64::from(side.clamp(1, limits::PICTURE_SIDE));
    let scale = side / f64::from(own.0.max(own.1));
    let fit = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    render_svg(&tree, own, (fit(own.0), fit(own.1)))
}
fn own_size(tree: &resvg::usvg::Tree) -> (u32, u32) {
    let drawn = tree.size();
    (
        drawn.width().round().max(1.) as u32,
        drawn.height().round().max(1.) as u32,
    )
}
fn render_svg(
    tree: &resvg::usvg::Tree,
    own: (u32, u32),
    (width, height): (u32, u32),
) -> anyhow::Result<Decoded> {
    use resvg::tiny_skia;
    let drawn = tree.size();
    let scale = (width as f32 / drawn.width()).min(height as f32 / drawn.height());
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or_else(|| {
        anyhow::Error::from(words!(
            inspection_svg_no_size = "SVG picture has no size",
            note = "Why a drawing is not shown: it declares a width or height of zero."
        ))
    })?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgba: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    Ok(Decoded {
        width,
        height,
        rgba,
        own,
    })
}
/// An SVG document parsed with every reference outside itself refused, its
/// text set in the system's fonts, those it names read as it asks
/// (`system_fonts`): a drawing without text reads none.
fn svg_tree(bytes: &[u8]) -> anyhow::Result<resvg::usvg::Tree> {
    svg_tree_styled(bytes, None)
}
/// `svg_tree`, with `style_sheet` laid under the document's own sheets.
fn svg_tree_styled(bytes: &[u8], style_sheet: Option<&str>) -> anyhow::Result<resvg::usvg::Tree> {
    // Compressed (SVGZ), as usvg would read it, within the input's bound.
    let unpacked;
    let text = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(
                flate2::read::GzDecoder::new(bytes),
                limits::BINARY_INPUT as u64 + 1,
            ),
            &mut out,
        )?;
        anyhow::ensure!(
            out.len() <= limits::BINARY_INPUT,
            words!(
                inspection_drawing_inflated = "The drawing is too large to read",
                note = "Why a compressed drawing (.svgz) is not shown: unpacked, it is larger than the preview reads."
            )
        );
        unpacked = out;
        unpacked.as_slice()
    } else {
        bytes
    };
    xml_depth(text)?;
    let mut options = resvg::usvg::Options::default();
    if text.windows(5).any(|window| window == b"<text") {
        let fonts = crate::system_fonts::system();
        options.fontdb = fonts.snapshot();
        options.font_resolver = fonts.resolver();
    }
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options.style_sheet = style_sheet.map(str::to_owned);
    Ok(resvg::usvg::Tree::from_data(text, &options)?)
}
/// How a list or its notes count: `1.`, `01`, `b)`, `xiv`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Numbering {
    #[default]
    Decimal,
    DecimalZero,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
    /// Counted, but no number shown.
    None,
}

impl Numbering {
    /// HTML's `<ol type>`: `1`, `a`, `A`, `i`, `I`.
    pub fn of_html(kind: &str) -> Self {
        match kind {
            "a" => Self::LowerLetter,
            "A" => Self::UpperLetter,
            "i" => Self::LowerRoman,
            "I" => Self::UpperRoman,
            _ => Self::Decimal,
        }
    }

    /// `n` (from 1) as this counts it.
    pub fn number(self, n: u32) -> String {
        match self {
            Self::Decimal => n.to_string(),
            Self::DecimalZero => format!("{n:02}"),
            Self::LowerLetter => letters(n),
            Self::UpperLetter => letters(n).to_uppercase(),
            Self::LowerRoman => roman(n),
            Self::UpperRoman => roman(n).to_uppercase(),
            Self::None => String::new(),
        }
    }
}

/// a, b, … z, aa, bb, … as word processors and browsers letter a list;
/// past `LETTERS_MAX` letters a number, as `roman` past 3999: a list's
/// start comes from the file, and `zzz…` four billion long is no marker.
fn letters(n: u32) -> String {
    if n == 0 || (n - 1) / 26 >= LETTERS_MAX {
        return n.to_string();
    }
    let letter = char::from(b'a' + u8::try_from((n - 1) % 26).unwrap_or(0));
    std::iter::repeat_n(letter, ((n - 1) / 26 + 1) as usize).collect()
}

/// The most letters a lettered list's marker repeats: `hhhhhhhh.`.
const LETTERS_MAX: u32 = 8;

fn roman(mut n: u32) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, digits) in [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ] {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    out
}
/// One fact for the panel's Properties, or nothing when the format left it
/// blank. Bounded: a title can be a whole abstract. Its label a message
/// (`words!`), said in the reader's language where Properties shows it.
pub fn detail(
    label: impl Into<Words>,
    value: impl AsRef<str>,
) -> Option<skwir_core::inspection::Detail> {
    detail_value(value.as_ref()).map(|text| skwir_core::inspection::Detail::new(label, text))
}
/// A fact's value as Properties shows it, bounded; nothing when blank.
fn detail_value(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| {
        let mut text: String = value.chars().take(limits::DETAIL_CHARS).collect();
        if text.len() < value.len() {
            text.push('…');
        }
        text
    })
}
/// What a rich document cut at `bounds`' `blocks` says in its notice.
pub fn blocks_notice(bounds: limits::Bounds) -> Words {
    words!(
        inspection_blocks_notice = "{ $count ->
                [1] Only the first block is shown · Source shows the rest
               *[other] Only the first { $count } blocks are shown · Source shows the rest
            }",
        count = bounds.blocks(),
        note = "A preview's notice: only the beginning of a long document is shown; Source is the button that shows the file's own text."
    )
}
/// The facts of `Inspection::details` from `(label, value)` pairs, in order,
/// leaving out what is blank or `None` (`count` makes a zero blank); each
/// label a message (`words!`).
pub fn details<V: Into<Option<String>>>(
    facts: impl IntoIterator<Item = (Words, V)>,
) -> Vec<skwir_core::inspection::Detail> {
    facts
        .into_iter()
        .filter_map(|(label, value)| detail(label, value.into()?))
        .collect()
}
/// The Map view's id (the `geo` plugin's lens): a position shown in
/// Properties leads to it, and the view opens on the selected file.
pub const MAP_VIEW: &str = "map";

/// A position row that shows the file on the map, through the shell's
/// `ui.view`: when the Maps plugin is off, the link fails as any command
/// of a disabled plugin does.
#[must_use]
pub fn on_map(detail: skwir_core::inspection::Detail) -> skwir_core::inspection::Detail {
    detail.with_action(
        words!(
            inspection_show_on_map = "Show on map",
            note = "A link after a picture's position in Properties: it opens the Map view."
        ),
        skwir_core::command::Invocation::with_args(
            "ui.view",
            &serde_json::json!({ "id": MAP_VIEW }),
        ),
    )
}

/// A count worth stating, written as the reader's language writes numbers
/// (1,234; « 1 234 »): nothing for zero, where a Properties row would only
/// say that something is absent.
pub fn count(n: usize) -> Option<String> {
    (n > 0).then(|| {
        words!(
            inspection_count = "{ $count }",
            count = n,
            note = "A count alone, as the value of a row in a preview's Properties (Pages: 1,234)."
        )
        .say()
    })
}
/// A size the way the file list shows one: `512 B`, `1.5 KB`, `3.2 GB`, in
/// binary multiples (the core's, which its own words use too).
pub use skwir_core::fs::size_said as size;
pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

/// The longest prefix of `bytes` that is valid UTF-8 text without NUL bytes,
/// so a cut through a multibyte character does not turn text into a hex dump.
pub fn text_prefix(bytes: &[u8]) -> Option<&str> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            // Only an incomplete trailing sequence is a cut; other errors are binary.
            if error.error_len().is_some() {
                return None;
            }
            std::str::from_utf8(&bytes[..error.valid_up_to()]).ok()?
        }
    };
    (!text.contains('\0')).then_some(text)
}

/// Whether a file beginning with `head` is text: the one text-or-binary
/// rule (`mime::by_content`, the preview's check of a declared type), and
/// what it calls text is what `decode` reads. UTF-8 without NUL is, cut
/// through its last character or not. Otherwise the bytes are read as
/// `decode` would (UTF-16 by its mark, else Windows-1252) and are text while
/// that reads no control character a text holds none of: binary bytes read
/// so give one within a few hundred bytes, a text in a legacy code page
/// none. DOS's end-of-file mark (0x1A) and escapes are a text's.
pub fn is_text(head: &[u8]) -> bool {
    let marked = encoding_rs::Encoding::for_bom(head).is_some();
    if !marked && text_prefix(head).is_some() {
        return true;
    }
    !decode(head)
        .0
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r' | '\x0c' | '\x1a' | '\x1b'))
}

/// Bytes per hexadecimal row and the group separator used by every byte viewer.
pub const HEX_ROW: usize = 16;
const HEX_GROUP: usize = 8;

/// `00 01 … 07  08 … 0F`: pairs separated by a space, groups by two.
pub fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
            if i % HEX_GROUP == 0 {
                out.push(' ');
            }
        }
        let _ = write!(out, "{b:02X}");
    }
    out
}

/// Header cells: offset, byte positions in row layout, ASCII.
pub fn hex_columns() -> Vec<Words> {
    vec![
        words!(
            inspection_hex_offset = "Offset",
            note = "A column's header in the hexadecimal view: where each row of bytes is in the file."
        ),
        Words::as_written(hex_bytes(&(0..HEX_ROW as u8).collect::<Vec<_>>())),
        // The character set's name, as written.
        Words::as_written("ASCII"),
    ]
}

/// One row per 16 bytes, offsets counted from `base`.
pub fn hex_rows(bytes: &[u8], base: u64) -> Vec<Row> {
    bytes
        .chunks(HEX_ROW)
        .enumerate()
        .map(|(i, chunk)| Row {
            cells: vec![
                format!("{:016X}", base + (i * HEX_ROW) as u64),
                hex_bytes(chunk),
                chunk
                    .iter()
                    .map(|b| {
                        if b.is_ascii_graphic() || *b == b' ' {
                            char::from(*b)
                        } else {
                            '.'
                        }
                    })
                    .collect(),
            ],
            ..Row::default()
        })
        .collect()
}

/// A paged hexadecimal presentation of `page` (the bytes at `offset` of a
/// `len`-byte source). `offset` must be row aligned; `position` reports where
/// the caller landed (a search match keeps its exact byte) so the next search
/// can resume after it.
pub fn hex_page(
    title: impl Into<Words>,
    page: &[u8],
    len: u64,
    offset: u64,
    position: u64,
) -> Inspection {
    let size = limits::HEX_PAGE;
    Inspection {
        kind: InspectionKind::Hex,
        title: title.into(),
        rows: hex_rows(page, offset),
        columns: hex_columns(),
        position,
        previous: (offset > 0).then(|| offset.saturating_sub(size)),
        next: (offset + size < len).then_some(offset + size),
        ..Inspection::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a preview holds of the file at `path` (ADR-101).
    fn held(path: &Path) -> std::sync::Arc<skwir_core::preview::Held> {
        std::sync::Arc::new(
            skwir_core::preview::Held::open(path, skwir_core::preview::WHOLE).unwrap(),
        )
    }

    /// A text's own entities are expanded in a count before it is parsed:
    /// small ones however often they are named, refused once naming them
    /// would add more than is parsed whole, however they are spread over
    /// declarations, and counted in how deep it nests.
    #[test]
    fn a_text_s_entities_are_bounded_before_they_expand() {
        let declaring = |entities: &str, body: &str| {
            format!("<?xml version=\"1.0\"?><!-- a --><!DOCTYPE r [{entities}]><r>{body}</r>")
        };
        // Small, named often, and declared as books and pages do.
        let small = declaring(
            "<!ENTITY nbsp \"&#160;\"><!ENTITY % p 'x'><!ELEMENT r ANY><!-- c --><!ATTLIST r a CDATA #IMPLIED><?pi ?><!ENTITY ext SYSTEM \"x.ent\" NDATA gif>",
            &"a&nbsp;b&amp;&#60;".repeat(200_000),
        );
        let doc = xml_document(&small).unwrap();
        assert!(doc.root_element().text().unwrap().starts_with("a\u{a0}b&<"));
        let public = "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist/>";
        assert!(xml_document(public).is_ok());
        assert!(xml_document("<r/>").is_ok());
        // An entity adding a kilobyte each time it is named, named until
        // what is parsed whole is past; a chain of ten entities each naming
        // the next ten times (a hundred billion bytes, which roxmltree let
        // through, its references few at a time).
        let named = |times: usize| {
            let kilobyte = "x".repeat(1024 + "&k;".len());
            declaring(&format!("<!ENTITY k \"{kilobyte}\">"), &"&k;".repeat(times))
        };
        assert!(xml_document(&named(limits::TEXT_INPUT / 1024)).is_ok());
        let refused = xml_document(&named(limits::TEXT_INPUT / 1024 + 1)).unwrap_err();
        assert!(refused.to_string().contains("entities expand"), "{refused}");
        let chain: String = (0..10)
            .map(|i| format!("<!ENTITY e{i} \"{}\">", format!("&e{};", i + 1).repeat(10)))
            .chain(std::iter::once("<!ENTITY e10 \"xxxxxxxxxx\">".to_owned()))
            .collect();
        assert!(xml_document(&declaring(&chain, "&e0;")).is_err());
        assert!(xml_document(&declaring(&chain, "&e9;")).is_ok());
        // One that names itself is refused where it is named.
        let endless = "<!ENTITY a \"&b;\"><!ENTITY b \"&a;\">";
        assert!(xml_document(&declaring(endless, "&a;")).is_err());
        assert!(xml_document(&declaring(endless, "x")).is_ok());
        // What its entities hold nests too.
        let deep = |n: usize| {
            declaring(
                &format!("<!ENTITY d \"{}{}\">", "<a>".repeat(n), "</a>".repeat(n)),
                "&d;",
            )
        };
        assert!(xml_document(&deep(limits::XML_PARSED_DEPTH - 1)).is_ok());
        assert!(xml_document(&deep(limits::XML_PARSED_DEPTH)).is_err());
        // A bracket in a value hid the rest from `xml_depth`.
        let hidden = declaring(
            "<!ENTITY h \"[\">",
            &format!("{}{}", "<a>".repeat(600), "</a>".repeat(600)),
        );
        assert!(xml_depth(hidden.as_bytes()).is_ok());
        assert!(xml_document(&hidden).is_err());
        // Nodes, as many as are parsed whole.
        let wide = format!("<r>{}</r>", "<a/>".repeat(limits::XML_NODES as usize));
        assert!(xml_document(&wide).is_err());
        // A document type roxmltree does not read either.
        assert!(xml_document("<!DOCTYPE r [<!FOO>]><r/>").is_err());
        assert!(xml_document("<!DOCTYPE r [<!ENTITY a \"x\"").is_err());
    }

    #[test]
    fn xml_nested_past_the_parsers_reach_is_refused_before_parsing() {
        let deep = |n: usize| format!("{}x{}", "<a>".repeat(n), "</a>".repeat(n));
        assert!(xml_depth(deep(limits::XML_PARSED_DEPTH).as_bytes()).is_ok());
        assert!(xml_depth(deep(limits::XML_PARSED_DEPTH + 1).as_bytes()).is_err());
        // Twenty thousand deep: refused, where parsing it overflowed the stack.
        assert!(xml_depth(deep(20_000).as_bytes()).is_err());
        // Siblings, closed and self-closed elements count once.
        let wide = "<a/><b x='>'/><c></c>".repeat(5000);
        assert!(xml_depth(format!("<r>{wide}</r>").as_bytes()).is_ok());
        // What is no element is not counted: comments, character data,
        // instructions, a document type, `>` in a quoted value.
        let text = format!(
            "<?xml version=\"1.0\"?><!DOCTYPE r [<!ENTITY e \"<a>\">]><r a=\"<b>\" b='/>'>{}{}{}</r>",
            "<!-- <a><a><a> -->".repeat(2000),
            "<![CDATA[<a><a>]]>".repeat(2000),
            "<?pi <a> ?>".repeat(2000),
        );
        assert_eq!(nesting(text.as_bytes(), usize::MAX), 1);
        assert_eq!(nesting(b"<a><b/><c><d></d></c></a>", usize::MAX), 3);
        // As deep as is let through parses on a worker's stack: XML, and
        // an SVG of groups in groups.
        let parsed = std::thread::Builder::new()
            .stack_size(skwir_core::scheduler::WORKER_STACK)
            .spawn(move || {
                let most = deep(limits::XML_PARSED_DEPTH);
                assert!(roxmltree::Document::parse(&most).is_ok());
                let groups = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\">{}<rect width=\"4\" height=\"4\"/>{}</svg>",
                    "<g>".repeat(limits::XML_PARSED_DEPTH - 1),
                    "</g>".repeat(limits::XML_PARSED_DEPTH - 1),
                );
                assert!(svg_tree(groups.as_bytes()).is_ok());
                let too_deep = groups.replacen("<g>", "<g><g>", 1).replacen("</g>", "</g></g>", 1);
                assert!(svg_tree(too_deep.as_bytes()).is_err());
            })
            .unwrap()
            .join();
        assert!(parsed.is_ok());
    }

    #[test]
    fn a_picture_is_decoded_at_the_side_asked_within_bounds() {
        let mut bytes = Vec::new();
        image::RgbImage::new(5000, 1000)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let at = |side| {
            let decoded = picture(&bytes, side).unwrap();
            assert_eq!(decoded.own, (5000, 1000), "100% is the picture's own size");
            assert_eq!(
                decoded.rgba.len() as u32,
                decoded.width * decoded.height * 4
            );
            (decoded.width, decoded.height)
        };
        assert_eq!(at(1000), (1000, 200));
        assert_eq!(at(2400), (2400, 480));
        // A wide picture of fewer pixels than a page may hold: its own,
        // past `PICTURE_SIDE` (ADR-147).
        assert_eq!(at(u32::MAX), (5000, 1000), "its own");
        assert_eq!(image(&bytes).map(|i| i.width).unwrap(), 1600);
        // Past what a page may hold: as many pixels as an A4 page has.
        let mut wide = Vec::new();
        image::GrayImage::new(16_000, 1000)
            .write_to(
                &mut std::io::Cursor::new(&mut wide),
                image::ImageFormat::Png,
            )
            .unwrap();
        let decoded = picture(&wide, u32::MAX).unwrap();
        assert!(decoded.width < 16_000 && decoded.width > limits::PICTURE_SIDE);
        assert!(
            u64::from(decoded.width) * u64::from(decoded.height)
                <= skwir_core::document::PAGE_PIXELS + 16_000,
            "{}×{}",
            decoded.width,
            decoded.height
        );
    }

    /// A JPEG asked smaller than it is decodes reduced (a page of a comic
    /// drawn small): at the side asked, its own size what 100% is, its
    /// colors where they were; asked larger, whole and never enlarged.
    #[test]
    fn a_jpeg_asked_small_is_decoded_reduced_at_the_side_asked() {
        let pixels = image::RgbImage::from_fn(2400, 1200, |x, _| {
            if x < 1200 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
            .encode_image(&pixels)
            .unwrap();
        let small = picture(&bytes, 512).unwrap();
        assert_eq!(small.own, (2400, 1200));
        assert_eq!((small.width, small.height), (512, 256));
        assert_eq!(small.rgba.len() as u32, 512 * 256 * 4);
        let at = |x: u32, y: u32| {
            let i = ((y * small.width + x) * 4) as usize;
            [small.rgba[i], small.rgba[i + 1], small.rgba[i + 2]]
        };
        let [r, _, b] = at(100, 128);
        assert!(r > 200 && b < 60, "left should be red");
        let [r, _, b] = at(400, 128);
        assert!(r < 60 && b > 200, "right should be blue");
        let whole = picture(&bytes, 4096).unwrap();
        assert_eq!((whole.width, whole.height), (2400, 1200));
    }

    /// A baseline JPEG of `width` × `height` (multiples of 32), written by
    /// hand: three components, every block flat, mid grey; each table of
    /// one code, so that each block is two bits, both zero.
    fn flat_jpeg(width: u16, height: u16) -> Vec<u8> {
        fn segment(jpeg: &mut Vec<u8>, marker: u8, body: &[u8]) {
            jpeg.extend_from_slice(&[0xFF, marker]);
            jpeg.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
            jpeg.extend_from_slice(body);
        }
        let mut jpeg = vec![0xFF, 0xD8];
        // A table of quantization, every step 1.
        segment(&mut jpeg, 0xDB, &[[0].as_slice(), &[1; 64]].concat());
        let mut frame = vec![8];
        frame.extend_from_slice(&height.to_be_bytes());
        frame.extend_from_slice(&width.to_be_bytes());
        frame.push(3);
        for id in 1..=3 {
            frame.extend_from_slice(&[id, 0x11, 0]);
        }
        segment(&mut jpeg, 0xC0, &frame);
        // DC's and AC's code `0`: no difference, and the end of the block.
        for class in [0x00, 0x10] {
            let mut table = vec![class, 1];
            table.extend_from_slice(&[0; 15]);
            table.push(0);
            segment(&mut jpeg, 0xC4, &table);
        }
        segment(&mut jpeg, 0xDA, &[3, 1, 0, 2, 0, 3, 0, 0, 63, 0]);
        let blocks = usize::from(width / 8) * usize::from(height / 8) * 3;
        jpeg.resize(jpeg.len() + blocks * 2 / 8, 0);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    /// A large JPEG asked small is decoded reduced, whatever its size, as
    /// long as that decode holds little: 48 megapixels (a comic's cover),
    /// whole beyond what an embedded picture may ask for, at an eighth
    /// 4.5 MB. Only a progressive JPEG at a quarter or a half holds more
    /// than its pixels (`picture`'s tests).
    #[test]
    fn a_large_jpeg_asked_small_is_decoded_at_an_eighth() {
        let bytes = flat_jpeg(8000, 6000);
        let mut whole = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .unwrap();
        whole.limits(image_limits());
        assert!(
            crate::picture::decode(whole, image_limits()).is_err(),
            "too large whole"
        );
        let small = picture(&bytes, 512).unwrap();
        assert_eq!(small.own, (8000, 6000));
        assert_eq!((small.width, small.height), (512, 384));
        for pixel in small.rgba.chunks(4) {
            assert!(pixel[..3].iter().all(|c| c.abs_diff(128) <= 1), "{pixel:?}");
        }
    }

    const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
        <rect width="40" height="20" fill="#ff0000"/></svg>"##;

    #[test]
    fn a_drawing_is_drawn_at_its_own_size_or_the_side_asked() {
        let at = |side| {
            let decoded = drawing(DRAWING.as_bytes(), side).unwrap();
            assert_eq!(decoded.own, (40, 20), "100% is the drawing's own size");
            assert_eq!(&decoded.rgba[..4], &[255, 0, 0, 255]);
            (decoded.width, decoded.height)
        };
        assert_eq!(at(None), (40, 20));
        assert_eq!(at(Some(800)), (800, 400), "a drawing is enlarged");
        // Bounded by its pixels, not a side (ADR-146): a drawing twice as
        // wide as tall is held as many as a square one.
        let (width, height) = at(Some(u32::MAX));
        assert_eq!((width, height), (5792, 2896), "bounded");
        assert!(u64::from(width) * u64::from(height) <= limits::PICTURE_HELD);
        assert_eq!(drawing_size(DRAWING.as_bytes()).unwrap(), (40, 20));
    }

    #[test]
    fn a_style_sheet_laid_under_a_drawing_wins_where_it_is_important() {
        // KDE's icons: a sheet of their own naming colors for others to fill.
        let icon = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 1"><style type="text/css" id="current-color-scheme">.ColorScheme-Text { color:#232629; } .ColorScheme-Accent { color:#3daee9; }</style><rect width="1" height="1" style="fill:currentColor" class="ColorScheme-Text"/><rect x="1" width="1" height="1" style="fill:currentColor;fill-opacity:0.5" class="ColorScheme-Accent"/></svg>"#;
        let pixels = |sheet: Option<&str>| {
            let drawn = drawing_styled(icon, 2, sheet).unwrap();
            assert_eq!((drawn.width, drawn.height), (2, 1));
            drawn.rgba
        };
        // Half covered, a channel may round a step either way.
        let near = |got: &[u8], want: [u8; 4]| {
            got.iter()
                .zip(want)
                .all(|(got, want)| got.abs_diff(want) <= 1)
        };
        let own = pixels(None);
        assert_eq!(own[..4], [0x23, 0x26, 0x29, 255], "the file's own");
        assert!(near(&own[4..], [0x3d, 0xae, 0xe9, 128]), "{own:?}");
        let filled = pixels(Some(
            ".ColorScheme-Text{color:#ff0000 !important}\
             .ColorScheme-Accent{color:#00ff00 !important}",
        ));
        assert_eq!(filled[..4], [255, 0, 0, 255], "the sheet's");
        assert!(
            near(&filled[4..], [0, 255, 0, 128]),
            "the file's opacity kept: {filled:?}"
        );
        assert_eq!(
            pixels(Some(".ColorScheme-Text{color:#ff0000}"))[..4],
            [0x23, 0x26, 0x29, 255],
            "not important: the file's own win"
        );
    }

    #[test]
    #[ignore = "needs the system's fonts"]
    fn a_drawings_text_is_set_in_the_systems_fonts() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60">
            <text x="10" y="40" font-family="sans-serif" font-size="32">Hello</text></svg>"#;
        let decoded = drawing(svg.as_bytes(), None).unwrap();
        assert!(
            decoded.rgba.chunks(4).any(|pixel| pixel[3] > 0),
            "text is drawn"
        );
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_compressed_drawings_text_is_set_as_the_plain_drawings() {
        // Equal with the system's fonts or without: text was looked for in
        // the compressed bytes, so a compressed drawing's was never drawn.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60">
            <text x="10" y="40" font-family="sans-serif" font-size="32">Hello</text></svg>"#;
        let plain = drawing(svg.as_bytes(), None).unwrap();
        let compressed = drawing(&gzip(svg.as_bytes()), None).unwrap();
        assert!(plain.rgba == compressed.rgba, "the same text, drawn alike");
    }

    /// A drawing's text is set in the system's fonts, read as it names
    /// them: a generic family is the one the system's configuration
    /// chooses, the text drawn as when that family is named.
    #[test]
    fn a_drawing_s_text_is_set_in_the_system_s_fonts() {
        let read = crate::system_fonts::system().families(&["sans-serif"]);
        let Some(chosen) = read
            .faces
            .first()
            .and_then(|&face| read.db.face(face))
            .map(|face| face.families[0].0.clone())
        else {
            eprintln!("skipped: the system has no sans-serif font");
            return;
        };
        let drawn = |family: &str, text: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60"><text x="10" y="40" font-family="{family}" font-size="32">{text}</text></svg>"#
            );
            drawing(svg.as_bytes(), None).unwrap().rgba
        };
        let inked = |rgba: &[u8]| rgba.chunks(4).filter(|pixel| pixel[3] != 0).count();
        assert_eq!(inked(&drawn("sans-serif", "")), 0);
        let generic = drawn("sans-serif", "Hello");
        assert!(inked(&generic) > 100, "the text drawn");
        assert!(
            generic == drawn(&format!("'{chosen}'"), "Hello"),
            "sans-serif drawn as {chosen}, the family the system chooses"
        );
    }

    #[test]
    fn a_compressed_drawing_is_inflated_within_bounds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drawing.svgz");
        std::fs::write(&path, gzip(DRAWING.as_bytes())).unwrap();
        let cancel = CancelToken::new();
        let bytes = read_drawing(&path, limits::Bounds::QUICK, &cancel).unwrap();
        assert_eq!(drawing_size(&bytes).unwrap(), (40, 20));

        let mut bomb = DRAWING.as_bytes().to_vec();
        bomb.resize(limits::BINARY_INPUT + 1, b' ');
        std::fs::write(&path, gzip(&bomb)).unwrap();
        let error = read_drawing(&path, limits::Bounds::QUICK, &cancel).unwrap_err();
        assert!(error.to_string().contains("exceeds"), "{error}");
        assert!(
            skwir_core::inspection::TooLarge::is(&error),
            "past the quick bound, as a larger file"
        );
    }

    #[test]
    fn full_preview_reads_past_the_quick_bounds_and_no_further() {
        use skwir_core::inspection::TooLarge;
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let path = dir.path().join("long.md");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(limits::TEXT_INPUT as u64 + 1).unwrap();
        let error = read_text(&path, limits::Bounds::QUICK, &cancel).unwrap_err();
        assert!(TooLarge::is(&error), "Full preview is offered: {error}");
        let (text, _) = read_text(&path, limits::Bounds::WHOLE, &cancel).unwrap();
        assert_eq!(text.len(), limits::TEXT_INPUT + 1, "and reads it");

        // Past Full preview's bound, refused unread, and not offered again.
        file.set_len(limits::WHOLE_TEXT_INPUT as u64 + 1).unwrap();
        let error = read_text(&path, limits::Bounds::WHOLE, &cancel).unwrap_err();
        assert!(!TooLarge::is(&error), "{error}");
        assert!(error.to_string().contains("33.6\u{a0}MB"), "{error}");
        let font = || Words::as_written("Font too large");
        let error = read_file(&path, limits::Bounds::QUICK, font(), &cancel).unwrap_err();
        assert!(TooLarge::is(&error), "{error}");
        assert!(read_file(&path, limits::Bounds::WHOLE, font(), &cancel).is_ok());
    }

    #[test]
    fn hex_rows_group_bytes_and_align_headers() {
        let bytes: Vec<u8> = (0u8..20).collect();
        let rows = hex_rows(&bytes, 4096);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].cells[0], "0000000000001000");
        assert_eq!(rows[1].cells[0], "0000000000001010");
        assert_eq!(
            rows[0].cells[1],
            "00 01 02 03 04 05 06 07  08 09 0A 0B 0C 0D 0E 0F"
        );
        assert_eq!(rows[1].cells[1], "10 11 12 13");
        assert_eq!(rows[0].cells[2], "................");
        assert_eq!(hex_columns()[1].english(), rows[0].cells[1]);
        assert_eq!(hex_rows(b"Hi there!\0\xff", 0)[0].cells[2], "Hi there!..");
    }

    #[test]
    fn text_is_its_first_rows_and_the_file_to_read_on() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let path = dir.path().join("it's a café.rs");
        std::fs::write(&path, "fn main() {\r\n    let x = 1;\n}\n").unwrap();
        let data = plain(&held(&path), None, &cancel).unwrap();
        assert_eq!(data.kind, InspectionKind::Code);
        assert_eq!(data.title.english(), "3 lines");
        assert_eq!(data.blocks[0].text, "fn main() {");
        assert_eq!(data.blocks[1].language.as_deref(), Some("rs"));
        assert!(data.notices.is_empty() && !data.source_available);
        let file = data.text.unwrap();
        assert!(file.whole && file.path == path);
        let shown = source(&held(&path), None, &cancel).unwrap();
        assert!(shown.source_available);
        assert_eq!(
            shown.title.english(),
            "3 lines",
            "said as any text is, never by offset"
        );

        // A longer file: its first rows, counted by the view as it reads.
        let long = dir.path().join("Makefile");
        let line = "target: dependency # comment\n";
        std::fs::write(&long, line.repeat(1000)).unwrap();
        let first = plain(&held(&long), None, &cancel).unwrap();
        assert_eq!(first.blocks[0].language.as_deref(), Some("Makefile"));
        assert_eq!(first.blocks.len() as u64, crate::text_rows::STRIDE);
        assert!(first.title.is_empty() && !first.text.unwrap().whole);
        assert!(first.notices.is_empty(), "nothing said of pages");

        // One endless line is rows of the code view, a line's number once.
        let minified = dir.path().join("app.min.js");
        std::fs::write(&minified, "x".repeat(limits::LINE_BYTES + 1)).unwrap();
        let data = plain(&held(&minified), None, &cancel).unwrap();
        assert_eq!((data.kind, data.blocks.len()), (InspectionKind::Code, 2));
        assert_eq!(data.title.english(), "1 line");
    }

    /// The name's grammar first; where none knows the name, what the
    /// database has as XML is colored as XML.
    #[test]
    fn what_is_xml_reads_as_xml_where_no_grammar_knows_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let language = |name: &str, mime: Option<&str>| {
            let path = dir.path().join(name);
            std::fs::write(&path, "<a><b>1</b></a>\n").unwrap();
            let data = plain(&held(&path), mime, &cancel).unwrap();
            assert_eq!(
                data.blocks[0].language,
                data.text.as_ref().unwrap().language
            );
            data.text.unwrap().language
        };
        let xml = Some("xml".to_owned());
        assert_eq!(language("l'été.ofx", Some("application/xml")), xml);
        assert_eq!(
            language("export", Some("application/xml")),
            xml,
            "no extension"
        );
        assert_eq!(
            language("a.ofx", Some("text/xml")),
            xml,
            "by another of its names"
        );
        assert_eq!(
            language("a.xliff", Some("application/xliff+xml")),
            xml,
            "a dialect"
        );
        // What is not XML, or not known to be, is as it was.
        assert_eq!(
            language("a.ofx", Some("text/plain")).as_deref(),
            Some("ofx")
        );
        assert_eq!(language("a.ofx", None).as_deref(), Some("ofx"));
        // A name a grammar knows keeps it: bytes that declare XML in a file
        // named as code do not recolor it.
        assert_eq!(
            language("a.rs", Some("application/xml")).as_deref(),
            Some("rs")
        );
    }

    /// Where no grammar knows a name, a type's nearest extension that one
    /// colors and the database gives to that very type.
    #[test]
    fn where_no_grammar_knows_a_name_its_type_says_how_it_reads() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let language = |name: &str, mime: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, "text\n").unwrap();
            plain(&held(&path), Some(mime), &cancel)
                .unwrap()
                .text
                .unwrap()
                .language
        };
        let script = "application/x-shellscript";
        assert_eq!(language("l'été", script).as_deref(), Some("sh"));
        assert_eq!(
            language("map.geojson", "application/geo+json").as_deref(),
            Some("json"),
            "through what it descends from"
        );
        assert_eq!(
            language("show.smil", "application/smil+xml").as_deref(),
            Some("xml"),
            "XML before an extension of its own, `.sml`"
        );
        // `.t` is what a grammar knows of troff, and the database's for Perl.
        assert_eq!(language("a.roff", "text/troff").as_deref(), Some("roff"));
        // Plain text has nothing to say.
        assert_eq!(language("a.cfg", "text/plain").as_deref(), Some("cfg"));
        // A name a grammar knows is never recolored.
        assert_eq!(language("a.rs", script).as_deref(), Some("rs"));
    }

    #[test]
    fn text_is_decoded_by_its_mark_else_utf8_else_windows_1252() {
        assert_eq!(decode(b"plain"), (Cow::Borrowed("plain"), Encoding::Utf8));
        assert_eq!(
            decode("\u{feff}# T\u{ed}tulo".as_bytes()).0,
            "# T\u{ed}tulo"
        );
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("a,\u{e9}".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(
            decode(&utf16),
            (Cow::Owned("a,\u{e9}".into()), Encoding::Utf16Le)
        );
        assert_eq!(
            decode(b"caf\xe9;\x80"),
            (
                Cow::Owned("caf\u{e9};\u{20ac}".into()),
                Encoding::Windows1252
            )
        );
        assert_eq!(Encoding::Utf8.notice(), None);
        assert_eq!(
            Encoding::Windows1252.notice().map(|said| said.english()),
            Some("Read as Windows-1252".to_owned())
        );

        let dir = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let path = dir.path().join("export.csv");
        std::fs::write(&path, b"name;price\ncaf\xe9;3\n").unwrap();
        assert_eq!(
            read_text(&path, limits::Bounds::QUICK, &cancel).unwrap(),
            ("name;price\ncaf\u{e9};3\n".into(), Encoding::Windows1252)
        );
        let data = plain(&held(&path), None, &cancel).unwrap();
        assert_eq!(data.blocks[1].text, "caf\u{e9};3");
        assert_eq!(
            data.notice().map(|said| said.english()).as_deref(),
            Some("Read as Windows-1252")
        );
    }

    #[test]
    fn code_lines_and_details() {
        let code = code_lines("a\n\nb", Some("rs".into()));
        assert_eq!(code.kind, InspectionKind::Code);
        assert_eq!(code.blocks.len(), 3);
        assert!(code_lines("", None).blocks.is_empty());
        let label = Words::as_written;
        let facts = details([
            (label("Words"), count(12)),
            (label("Headings"), count(0)),
            (label("Author"), Some("  ".into())),
            (label("Title"), None),
        ]);
        assert_eq!(
            facts,
            [skwir_core::inspection::Detail::new(label("Words"), "12")]
        );
        assert_eq!(
            details([(label("Size"), size(1536))])[0].value,
            "1.5\u{a0}kB"
        );
        assert_eq!(size(512), "512\u{a0}B");
    }

    // Pipes are made with mknodat, Linux's alone here (ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_named_pipe_is_refused_not_waited_on() {
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("x.csv");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &fifo,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        let error = read_text(&fifo, limits::Bounds::QUICK, &CancelToken::new()).unwrap_err();
        assert_eq!(error.to_string(), "preview needs a regular file");
    }

    #[test]
    fn hex_page_navigates_by_row_aligned_offsets() {
        let page = hex_page(Words::as_written("Hex"), &[0; 4096], 10000, 4096, 4100);
        assert_eq!(page.kind, InspectionKind::Hex);
        assert_eq!(page.previous, Some(0));
        assert_eq!(page.next, Some(8192));
        assert_eq!(page.position, 4100);
        assert_eq!(page.rows.len(), 256);
        assert_eq!(hex_page(Words::as_written("Hex"), &[1], 1, 0, 0).next, None);
    }

    #[test]
    fn text_prefix_keeps_a_cut_multibyte_character_out_of_hex() {
        let text = "café".repeat(3);
        let cut = &text.as_bytes()[..text.len() - 1];
        assert_eq!(text_prefix(cut), Some("cafécafécaf"));
        assert_eq!(text_prefix(b"plain"), Some("plain"));
        assert_eq!(text_prefix(b"nul\0byte"), None);
        assert_eq!(text_prefix(&[0xff, 0xfe, b'a']), None);
    }

    #[test]
    fn lists_count_as_word_processors_and_browsers_write_them() {
        assert_eq!(Numbering::Decimal.number(3), "3");
        assert_eq!(Numbering::DecimalZero.number(3), "03");
        assert_eq!(Numbering::LowerLetter.number(28), "bb");
        assert_eq!(Numbering::of_html("A").number(2), "B");
        assert_eq!(Numbering::of_html("i").number(14), "xiv");
        assert_eq!(Numbering::UpperRoman.number(1999), "MCMXCIX");
        assert_eq!(Numbering::None.number(4), "");
        // A start the file chose, far past any list: a number, not
        // hundreds of megabytes of letters.
        assert_eq!(Numbering::LowerLetter.number(208), "zzzzzzzz");
        assert_eq!(Numbering::UpperLetter.number(u32::MAX), "4294967295");
    }

    #[test]
    fn text_is_what_decode_reads_without_a_control_character() {
        // UTF-8, cut through its last character or not.
        let text = "café".repeat(3);
        assert!(is_text(&text.as_bytes()[..text.len() - 1]));
        assert!(is_text(b""));
        // A legacy code page: "mappa \xe8 pensata", a DOS end mark.
        assert!(is_text(b"Questa mappa \xe8 pensata\r\nper l'uso\r\n\x1a"));
        // UTF-16 by its mark, either order, cut through a code unit or not.
        let le: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("l\u{e9}gende\n".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let be: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain("l\u{e9}gende\n".encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        assert!(is_text(&le) && is_text(&be) && is_text(&le[..le.len() - 1]));
        // Binary bytes, however they begin.
        assert!(!is_text(b"nul\0byte"));
        assert!(!is_text(b"\xe8\x01\x02\x03 not UTF-8, controls"));
        assert!(!is_text(&[0xFF, 0xFE, 0x00, 0x00, 0x01, 0x00]));
        assert!(!is_text(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F']));
    }

    #[test]
    fn copy_bounded_rejects_streams_beyond_the_limit() {
        let cancel = CancelToken::new();
        let refusal = || Words::as_written("Sample exceeds its limit");
        let ok = copy_bounded(&b"12345"[..], 5, refusal(), &cancel).unwrap();
        assert_eq!(ok, b"12345");
        let error = copy_bounded(&b"123456"[..], 5, refusal(), &cancel).unwrap_err();
        assert!(error.to_string().contains("Sample exceeds"));
        let big = std::io::repeat(0).take(200_000);
        assert!(copy_bounded(big, 100_000, refusal(), &cancel).is_err());
        cancel.cancel();
        assert!(copy_bounded(&b"1"[..], 5, refusal(), &cancel).is_err());
    }
}
