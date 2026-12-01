//! EPUB 2/3: the package parsed by rbook, chapters read as XHTML, the
//! table of contents and printed pages, covers.
//!
//! Every byte decompressed from the container passes through one bounded
//! reader. rbook never touches the file: it parses a small in-memory package
//! holding only the entries it needs (container.xml, the OPF and its contents
//! documents), each extracted here with the same bound as every chapter.
use std::{collections::HashMap, io::Write, sync::Arc};

use skwir_core::{
    CancelToken,
    direction::Direction,
    inspection::{Picture, PrintedPage, Row},
    preview::FileSource,
    words,
    words::Words,
};
use skwir_platform::{
    inspection::{self, limits},
    package::normalize,
    rich_preview::{self, Markup},
};

use crate::book::{Book, ChapterRef, Sections, Sheets, Sizes, member_key, parse_xml, resolve};

#[cfg(test)]
mod tests;

/// A reflowing EPUB as reading mode reads it: its container, its package
/// and its spine.
pub(crate) struct EpubBook {
    container: Container,
    book: rbook::Epub,
    chapters: Vec<ChapterRef>,
    /// The way its pages turn, as its spine says.
    direction: Option<Direction>,
    /// The size each picture is shown at, read once.
    sizes: Sizes,
}

impl EpubBook {
    /// The book in `file`; `None` for one laid out in pages, a document
    /// (`pages::FixedBook`).
    pub(crate) fn open<S: FileSource + ?Sized>(
        file: &S,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Self>> {
        let (book, fixed) = Self::opened(file, cancel)?;
        Ok((!fixed).then_some(book))
    }

    /// The book in `file`, its pages read as reading mode reads chapters
    /// where it lays them out itself: what its text is read from
    /// (`keys::TEXT`), whatever shows it.
    pub(crate) fn open_any_layout<S: FileSource + ?Sized>(
        file: &S,
        cancel: &CancelToken,
    ) -> anyhow::Result<Self> {
        Ok(Self::opened(file, cancel)?.0)
    }

    /// The book in `file`, and whether it is laid out in pages.
    fn opened<S: FileSource + ?Sized>(
        file: &S,
        cancel: &CancelToken,
    ) -> anyhow::Result<(Self, bool)> {
        let mut container = Container::open(file, cancel)?;
        let (book, layout) = package(&mut container, cancel)?;
        let chapters = book
            .spine()
            .iter()
            .filter_map(|s| s.manifest_entry())
            .map(|c| ChapterRef {
                href: c.href().as_str().to_owned(),
                markup: if c.media_type() == "text/html" {
                    Markup::Html
                } else {
                    Markup::Xhtml
                },
            })
            .collect();
        Ok((
            Self {
                container,
                book,
                chapters,
                direction: layout.direction,
                sizes: Sizes::default(),
            },
            layout.fixed,
        ))
    }
}

impl Book for EpubBook {
    type Resources<'a> = Chapter<'a>;
    fn format(&self) -> &'static str {
        "EPUB"
    }
    const SOURCE: &'static str = "xhtml";
    fn chapters(&self) -> &[ChapterRef] {
        &self.chapters
    }
    fn text(&mut self, href: &str, cancel: &CancelToken) -> anyhow::Result<(String, Vec<Words>)> {
        let bytes = self.container.read(href, Part::Chapter, cancel)?;
        let (text, encoding) = inspection::decode(&bytes);
        Ok((text.into_owned(), encoding.notice().into_iter().collect()))
    }
    fn resources<'a>(
        &'a mut self,
        base: &'a str,
        images: bool,
        sheets: &'a mut Sheets,
        cancel: &'a CancelToken,
    ) -> Chapter<'a> {
        Chapter {
            container: &mut self.container,
            base,
            cancel,
            pictures: images.then_some(&self.sizes),
            sheets,
        }
    }
    fn contents(&mut self) -> Vec<Row> {
        table_of_contents(&self.book)
    }
    fn printed_pages(&mut self, sections: &Sections) -> Vec<PrintedPage> {
        printed_pages(&self.book, sections)
    }
    fn direction(&self) -> Option<Direction> {
        self.direction
    }
    /// What the package says about the book.
    fn details(&mut self) -> Vec<(Words, Option<String>)> {
        let metadata = self.book.metadata();
        let people = |names: Vec<&str>| names.join(", ");
        vec![
            (
                words!(
                    books_detail_title = "Title",
                    note = "A label in the preview's Properties: the book's title."
                ),
                metadata.title().map(|title| title.value().to_owned()),
            ),
            (
                words!(
                    books_detail_author = "Author",
                    note = "A label in the preview's Properties: who wrote the book."
                ),
                Some(people(metadata.creators().map(|c| c.value()).collect())),
            ),
            (
                words!(
                    books_detail_publisher = "Publisher",
                    note = "A label in the preview's Properties: who published the book."
                ),
                Some(people(metadata.publishers().map(|p| p.value()).collect())),
            ),
            (
                words!(
                    books_detail_language = "Language",
                    note =
                        "A label in the preview's Properties: the language the book is written in."
                ),
                metadata
                    .language()
                    .map(|language| language.value().to_owned()),
            ),
        ]
    }
}

/// The picture a chapter named by its member, read through the same
/// bounded reader, never outside the container.
pub(crate) fn picture<S: FileSource + ?Sized>(
    file: &S,
    key: &str,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<u8>> {
    Container::open(file, cancel)?.read(key, Part::Picture, cancel)
}

/// The book's cover picture, as the package names it: nothing for a book
/// that names none, or encrypts it.
pub(crate) fn cover_picture<S: FileSource + ?Sized>(
    file: &S,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Vec<u8>>> {
    let mut container = Container::open(file, cancel)?;
    let Some(href) = cover(&mut container, cancel)? else {
        return Ok(None);
    };
    Ok(container.file(&href, cancel))
}

/// Only a picture: a cover page is a chapter, not a thumbnail.
fn cover(container: &mut Container, cancel: &CancelToken) -> anyhow::Result<Option<String>> {
    let (_, opf_path, opf) = package_document(container, cancel)?;
    let opf_dir = opf_path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let text = inspection::decode(&opf).0;
    let doc = parse_xml(&text)?;
    let items: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("item"))
        .filter(|n| {
            n.attribute("media-type")
                .is_some_and(|m| m.starts_with("image/"))
        })
        .collect();
    let property = items.iter().find(|n| {
        n.attribute("properties")
            .is_some_and(|p| p.split_whitespace().any(|p| p == "cover-image"))
    });
    let named = || {
        let name = doc
            .descendants()
            .find(|n| n.has_tag_name("meta") && n.attribute("name") == Some("cover"))?
            .attribute("content")?;
        items
            .iter()
            .find(|n| n.attribute("id") == Some(name))
            .or_else(|| items.iter().find(|n| n.attribute("href") == Some(name)))
    };
    Ok(property
        .or_else(named)
        .and_then(|n| n.attribute("href"))
        .map(|href| resolve(opf_dir, href)))
}

/// What a chapter names inside the container, read through its bounded
/// reader: pictures (unless only the text is wanted) and stylesheets.
/// Nothing outside the container is ever named.
pub(crate) struct Chapter<'a> {
    pub(crate) container: &'a mut Container,
    pub(crate) base: &'a str,
    pub(crate) cancel: &'a CancelToken,
    /// The size each picture is shown at, read once; `None` when only the
    /// text is wanted.
    pub(crate) pictures: Option<&'a Sizes>,
    /// The book's stylesheets parsed, by member and the folder their URLs
    /// are found at: a search parses each once, not once a chapter.
    pub(crate) sheets: &'a mut Sheets,
}

impl rich_preview::Resources for Chapter<'_> {
    /// Named by its member for the view to decode when it shows it, with
    /// the size it will be shown at, read once; nothing for one the book
    /// encrypts.
    fn picture(&mut self, src: &str) -> Option<Picture> {
        let sizes = self.pictures.filter(|_| !src.contains(':'))?;
        let key =
            member_key(&resolve(self.base, src)).filter(|key| !self.container.protected(key))?;
        let (container, cancel) = (&mut *self.container, self.cancel);
        sizes.picture(key, cancel, |key, limit| {
            container.read_head(key, limit, cancel).ok()
        })
    }
    fn file(&mut self, href: &str) -> Option<Vec<u8>> {
        if href.contains(':') {
            return None;
        }
        self.container.file(&resolve(self.base, href), self.cancel)
    }
    fn parsed_stylesheet(&mut self, href: &str, base: &str) -> Option<Arc<rich_preview::Parsed>> {
        if href.contains(':') {
            return None;
        }
        let key = (resolve(self.base, href), base.to_owned());
        if let Some(parsed) = self.sheets.get(&key) {
            return parsed.clone();
        }
        let parsed = self
            .stylesheet(href)
            .map(|css| Arc::new(rich_preview::Parsed::new(&css, base)));
        // A sheet unread for a cancel is not one the book lacks.
        if !self.cancel.is_cancelled() {
            self.sheets.insert(key, parsed.clone());
        }
        parsed
    }
    fn stylesheet(&mut self, href: &str) -> Option<String> {
        if href.contains(':') {
            return None;
        }
        let bytes = self
            .container
            .read(&resolve(self.base, href), Part::Stylesheet, self.cancel)
            .ok()?;
        (bytes.len() <= limits::TEXT_INPUT).then(|| inspection::decode(&bytes).0.into_owned())
    }
}

/// What a read of the container is for: said whole where it unpacks too
/// far (`Part::too_large`) and where the book encrypts it
/// (`Part::protected`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Chapter,
    Page,
    Picture,
    Stylesheet,
    /// `META-INF/encryption.xml`.
    Encryption,
    /// What a chapter names (a font, a file).
    Resource,
    /// `META-INF/container.xml`.
    Container,
    /// The package document (the OPF).
    Package,
    /// A contents document (the nav, the NCX).
    Contents,
}

impl Part {
    /// The refusal of a part that unpacks past `limits::BINARY_INPUT`.
    fn too_large(self) -> Words {
        let size = words::Size(limits::BINARY_INPUT as u64);
        match self {
            Part::Chapter => words!(
                books_epub_too_large_chapter = "A chapter exceeds the { $size } preview limit",
                size = size,
                note = "Why a book is not shown: a chapter of an EPUB book unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Page => words!(
                books_epub_too_large_page = "A page exceeds the { $size } preview limit",
                size = size,
                note = "Why a book is not shown: a page of a fixed-layout EPUB book unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Picture => words!(
                books_epub_too_large_picture =
                    "An embedded image exceeds the { $size } preview limit",
                size = size,
                note = "Why a picture of an EPUB book is not shown: it unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Stylesheet => words!(
                books_epub_too_large_stylesheet =
                    "A stylesheet exceeds the { $size } preview limit",
                size = size,
                note = "Why a stylesheet of an EPUB book is not read: it unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Encryption => words!(
                books_epub_too_large_encryption =
                    "The EPUB's list of encrypted parts exceeds the { $size } preview limit",
                size = size,
                note = "Why a book is not shown: its list of what it encrypts (META-INF/encryption.xml) unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Resource => words!(
                books_epub_too_large_resource =
                    "A resource of the EPUB exceeds the { $size } preview limit",
                size = size,
                note = "Why what a chapter of an EPUB book names (a font, a file) is not read: it unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Container => words!(
                books_epub_too_large_container =
                    "The EPUB's container exceeds the { $size } preview limit",
                size = size,
                note = "Why a book is not shown: the file that names its package (META-INF/container.xml) unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Package => words!(
                books_epub_too_large_package =
                    "The EPUB's package exceeds the { $size } preview limit",
                size = size,
                note = "Why a book is not shown: its package document (the OPF), which lists its chapters, unpacks past what the preview reads. size: that bound (16 MB)."
            ),
            Part::Contents => words!(
                books_epub_too_large_contents =
                    "The EPUB's table of contents exceeds the { $size } preview limit",
                size = size,
                note = "Why a book's contents are not shown: its table of contents unpacks past what the preview reads. size: that bound (16 MB)."
            ),
        }
    }

    /// The refusal of a part the book encrypts.
    fn protected(self) -> Words {
        match self {
            Part::Chapter => words!(
                books_epub_protected_chapter = "This EPUB is protected: a chapter is encrypted",
                note = "Why a book, or a chapter of it, is not shown: the book is protected (DRM)."
            ),
            Part::Page => words!(
                books_epub_protected_page = "This EPUB is protected: a page is encrypted",
                note =
                    "Why a page of a fixed-layout book is not shown: the book is protected (DRM)."
            ),
            Part::Picture => words!(
                books_epub_protected_picture =
                    "This EPUB is protected: an embedded image is encrypted",
                note = "Why a picture of a book is not shown: the book is protected (DRM)."
            ),
            Part::Stylesheet => words!(
                books_epub_protected_stylesheet =
                    "This EPUB is protected: a stylesheet is encrypted",
                note = "Why a book's styles are not read: the book is protected (DRM)."
            ),
            Part::Encryption => words!(
                books_epub_protected_encryption =
                    "This EPUB is protected: even its list of encrypted parts is encrypted",
                note =
                    "Its list of what it encrypts (META-INF/encryption.xml) is itself encrypted."
            ),
            Part::Resource => words!(
                books_epub_protected_resource =
                    "This EPUB is protected: a resource a chapter uses is encrypted",
                note = "What a chapter names (a font, a file) is encrypted."
            ),
            Part::Container => words!(
                books_epub_protected_container =
                    "This EPUB is protected: its container is encrypted",
                note =
                    "The file that names the book's package (META-INF/container.xml) is encrypted."
            ),
            Part::Package => words!(
                books_epub_protected_package = "This EPUB is protected: its package is encrypted",
                note = "The book's package document (the OPF), which lists its chapters, is encrypted."
            ),
            Part::Contents => words!(
                books_epub_protected_contents =
                    "This EPUB is protected: its table of contents is encrypted",
                note = "The book's table of contents is encrypted."
            ),
        }
    }
}

/// The ZIP container, read as every package is
/// (`skwir_platform::package`: bounded, members by normalized name, so
/// hrefs never become archive lookups through a path the ZIP library
/// interprets).
pub(crate) struct Container {
    package: skwir_platform::package::Package,
    /// Members `META-INF/encryption.xml` lists, by the algorithm named.
    encrypted: HashMap<String, String>,
    /// The package's unique identifier, which obfuscated fonts are keyed
    /// by: read by `package`, else when a font first needs it (a
    /// fixed-layout page drawn, a search, a cover read without the rest).
    identifier: Option<String>,
}

/// How EPUB obfuscates embedded fonts: not encryption, a key every reading
/// system knows. Anything else `encryption.xml` names is DRM, and unread.
const IDPF_OBFUSCATION: &str = "http://www.idpf.org/2008/embedding";
const ADOBE_OBFUSCATION: &str = "http://ns.adobe.com/pdf/enc#RC";

/// Undo a font's obfuscation: its first bytes combined (exclusive or) with a key derived from
/// the package's unique identifier (IDPF: the SHA-1 of the identifier
/// without whitespace, over 1040 bytes; Adobe: the 16 bytes of its UUID,
/// over 1024).
fn deobfuscate(bytes: &mut [u8], algorithm: &str, identifier: &str) -> Option<()> {
    let (key, length): (Vec<u8>, usize) = match algorithm {
        IDPF_OBFUSCATION => {
            let identifier: String = identifier
                .chars()
                .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
                .collect();
            (
                sha1_smol::Sha1::from(identifier).digest().bytes().to_vec(),
                1040,
            )
        }
        ADOBE_OBFUSCATION => {
            let hex: String = identifier
                .trim()
                .trim_start_matches("urn:uuid:")
                .chars()
                .filter(char::is_ascii_hexdigit)
                .collect();
            let key: Vec<u8> = (0..hex.len() / 2)
                .filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok())
                .collect();
            if key.len() != 16 {
                return None;
            }
            (key, 1024)
        }
        _ => return None,
    };
    for (i, byte) in bytes.iter_mut().take(length).enumerate() {
        *byte ^= key[i % key.len()];
    }
    Some(())
}
impl Container {
    /// The book `file`: what a preview holds of it, or its path (a
    /// cover's).
    pub(crate) fn open<S: FileSource + ?Sized>(
        file: &S,
        cancel: &CancelToken,
    ) -> anyhow::Result<Self> {
        // Declared sizes are not checked here: a book's pictures, audio or
        // video are never read unless a chapter shows them, and `read`
        // bounds the bytes each read actually produces.
        let mut container = Self {
            package: skwir_platform::package::Package::open(
                file,
                words!(
                    books_epub_members = "{ $count ->
                       *[other] This EPUB holds more than { $count } members
                    }",
                    count = limits::CONTAINER_MEMBERS,
                    note = "Why a book is not shown: its package holds more files than the preview reads (4,000)."
                ),
                false,
                cancel,
            )?,
            encrypted: HashMap::new(),
            identifier: None,
        };
        if let Ok(xml) = container.read("META-INF/encryption.xml", Part::Encryption, cancel) {
            let text = inspection::decode(&xml).0;
            if let Ok(doc) = parse_xml(&text) {
                for data in doc
                    .descendants()
                    .filter(|n| n.has_tag_name("EncryptedData"))
                {
                    let algorithm = data
                        .descendants()
                        .find(|n| n.has_tag_name("EncryptionMethod"))
                        .and_then(|n| n.attribute("Algorithm"));
                    let uri = data
                        .descendants()
                        .find(|n| n.has_tag_name("CipherReference"))
                        .and_then(|n| n.attribute("URI"))
                        .and_then(member_key);
                    if let (Some(algorithm), Some(uri)) = (algorithm, uri) {
                        container.encrypted.insert(uri, algorithm.to_owned());
                    }
                }
            }
        }
        Ok(container)
    }
    /// A resource as a reading system reads it: an obfuscated font restored,
    /// and nothing for what is encrypted.
    fn file(&mut self, href: &str, cancel: &CancelToken) -> Option<Vec<u8>> {
        let mut bytes = self.read(href, Part::Resource, cancel).ok()?;
        if let Some(algorithm) = member_key(href).and_then(|key| self.encrypted.get(&key).cloned())
        {
            let identifier = self.identifier(cancel)?;
            deobfuscate(&mut bytes, &algorithm, &identifier)?;
        }
        Some(bytes)
    }
    /// The package's unique identifier, read from its package document the
    /// first time it is needed.
    fn identifier(&mut self, cancel: &CancelToken) -> Option<String> {
        if self.identifier.is_none() {
            let (_, _, opf) = package_document(self, cancel).ok()?;
            let text = inspection::decode(&opf).0;
            self.identifier = Some(unique_identifier(&parse_xml(&text).ok()?)?);
        }
        self.identifier.clone()
    }
    /// The first `limit` bytes of a resource, or all of it if it is shorter:
    /// enough to learn a picture's size without inflating the rest.
    fn read_head(
        &mut self,
        href: &str,
        limit: usize,
        cancel: &CancelToken,
    ) -> anyhow::Result<Vec<u8>> {
        inspection::check(cancel)?;
        member_key(href)
            .and_then(|name| self.package.head(&name, limit))
            .ok_or_else(|| anyhow::anyhow!(missing(href)))
    }
    /// Whether `encryption.xml` lists the member `name` as encrypted, not
    /// only obfuscated.
    fn protected(&self, name: &str) -> bool {
        self.encrypted.get(name).is_some_and(|algorithm| {
            ![IDPF_OBFUSCATION, ADOBE_OBFUSCATION].contains(&algorithm.as_str())
        })
    }
    /// Read one resource by container href (absolute or root-relative, percent-encoded or not).
    /// One `encryption.xml` lists as encrypted (a protected book's
    /// chapters) is refused, saying so: read raw, it showed as garbage. A
    /// font only obfuscated is read, for `file` to restore.
    pub(crate) fn read(
        &mut self,
        href: &str,
        what: Part,
        cancel: &CancelToken,
    ) -> anyhow::Result<Vec<u8>> {
        let name = member_key(href).ok_or_else(|| anyhow::anyhow!(missing(href)))?;
        anyhow::ensure!(self.package.has(&name), missing(href));
        if self.protected(&name) {
            anyhow::bail!(what.protected());
        }
        self.package.read(
            &name,
            limits::BINARY_INPUT,
            missing(href),
            what.too_large(),
            cancel,
        )
    }
}

/// The refusal of a resource `href` names that the book lacks.
fn missing(href: &str) -> Words {
    words!(
        books_epub_missing = "Missing EPUB resource { $href }",
        href = href,
        note = "An error: a book names a part of itself it does not hold. href: the part's name in the book."
    )
}
const CONTAINER: &str = "META-INF/container.xml";
/// The container document, the package document's path, and the package
/// document (the OPF) it names.
fn package_document(
    container: &mut Container,
    cancel: &CancelToken,
) -> anyhow::Result<(Vec<u8>, String, Vec<u8>)> {
    let container_xml = container.read(CONTAINER, Part::Container, cancel)?;
    let opf_path = {
        let text = inspection::decode(&container_xml).0;
        let doc = parse_xml(&text)?;
        doc.descendants()
            .find(|n| n.has_tag_name("rootfile"))
            .and_then(|n| n.attribute("full-path"))
            .ok_or_else(|| {
                anyhow::anyhow!(words!(
                    books_epub_no_package = "EPUB container names no package",
                    note = "An error: the book's META-INF/container.xml names no package document."
                ))
            })?
            .to_owned()
    };
    let opf = container.read(&opf_path, Part::Package, cancel)?;
    Ok((container_xml, opf_path, opf))
}
/// The identifier obfuscated fonts are keyed by: the one the package
/// document names as its unique identifier.
fn unique_identifier(doc: &roxmltree::Document<'_>) -> Option<String> {
    let unique = doc.root_element().attribute("unique-identifier");
    doc.descendants()
        .find(|n| n.has_tag_name("identifier") && n.attribute("id") == unique)
        .and_then(|n| n.text())
        .map(|identifier| identifier.trim().to_owned())
}
/// How the package document says its book is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Layout {
    /// In fixed pages (`rendition:layout` is `pre-paginated`): a document
    /// (`pages::FixedBook`), not reading mode's.
    pub fixed: bool,
    /// The way its pages turn: the spine's `page-progression-direction`,
    /// `ltr` or `rtl`. `default`, or none, says nothing.
    pub direction: Option<Direction>,
}

impl Layout {
    /// What the package document `doc` says.
    fn of(doc: &roxmltree::Document<'_>) -> Self {
        let fixed = doc.descendants().any(|n| {
            n.has_tag_name("meta")
                && n.attribute("property") == Some("rendition:layout")
                && n.text().map(str::trim) == Some("pre-paginated")
        });
        let direction = doc
            .descendants()
            .find(|n| n.has_tag_name("spine"))
            .and_then(|spine| spine.attribute("page-progression-direction"))
            .and_then(|direction| match direction.trim() {
                "ltr" => Some(Direction::LeftToRight),
                "rtl" => Some(Direction::RightToLeft),
                _ => None,
            });
        Self { fixed, direction }
    }
}

/// The way the book in `file` says its pages turn (`Layout::direction`),
/// read from its package document alone: for a book another engine lays
/// out (`MuPDF`), which never reads it.
pub(crate) fn direction<S: FileSource + ?Sized>(
    file: &S,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Direction>> {
    let mut container = Container::open(file, cancel)?;
    let (_, _, opf) = package_document(&mut container, cancel)?;
    let text = inspection::decode(&opf).0;
    Ok(Layout::of(&parse_xml(&text)?).direction)
}

/// Build the in-memory package rbook parses: container.xml, the OPF and the
/// contents documents (EPUB 3 nav, EPUB 2 NCX) it may read, all stored after
/// passing through the bounded reader.
/// Also says how the book is laid out (`Layout`), read from the same
/// package document.
pub(crate) fn package(
    container: &mut Container,
    cancel: &CancelToken,
) -> anyhow::Result<(rbook::Epub, Layout)> {
    let (container_xml, opf_path, opf) = package_document(container, cancel)?;
    let opf_dir = opf_path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut contents = Vec::new();
    let layout;
    {
        let text = inspection::decode(&opf).0;
        let doc = parse_xml(&text)?;
        layout = Layout::of(&doc);
        if let Some(identifier) = unique_identifier(&doc) {
            container.identifier = Some(identifier);
        }
        let items: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("item"))
            .collect();
        let ncx_id = doc
            .descendants()
            .find(|n| n.has_tag_name("spine"))
            .and_then(|n| n.attribute("toc"));
        for item in items {
            let nav = item
                .attribute("properties")
                .is_some_and(|p| p.split_whitespace().any(|p| p == "nav"));
            let ncx = item.attribute("media-type") == Some("application/x-dtbncx+xml")
                || (ncx_id.is_some() && item.attribute("id") == ncx_id);
            if let Some(href) = item.attribute("href").filter(|_| nav || ncx) {
                contents.push(resolve(opf_dir, href));
            }
        }
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut written = std::collections::HashSet::new();
    for (name, bytes) in [(CONTAINER.to_owned(), container_xml), (opf_path, opf)] {
        let name = normalize(&name).unwrap_or(name);
        zip.start_file(&name, stored)?;
        zip.write_all(&bytes)?;
        written.insert(name);
    }
    for href in contents {
        inspection::check(cancel)?;
        let Some(name) = member_key(&href) else {
            continue;
        };
        if !written.insert(name.clone()) {
            continue;
        }
        // A contents document the container lacks is rbook's error to report;
        // one nested deeper than a parser's recursion can go is left out.
        if let Ok(bytes) = container.read(&href, Part::Contents, cancel)
            && inspection::xml_depth(&bytes).is_ok()
        {
            zip.start_file(&name, stored)?;
            zip.write_all(&bytes)?;
        }
    }
    let bytes = zip.finish()?.into_inner();
    Ok((rbook::Epub::read(std::io::Cursor::new(bytes))?, layout))
}

/// The book's table of contents, and only it: the EPUB 3 `toc` nav, else
/// the EPUB 2 NCX `navMap`. A book's navigation also lists its landmarks
/// and its printed pages (`landmarks`, `page-list`, the NCX `pageList`, the
/// OPF guide), and often the same chapters twice (nav and NCX): those are
/// not its contents. `rbook::Epub::toc` iterates all of them.
pub(crate) fn table_of_contents(book: &rbook::Epub) -> Vec<Row> {
    let mut rows = Vec::new();
    // The root is the `nav` (or the `navMap`) itself, its label the
    // contents' own heading: its entries are the book's.
    if let Some(root) = book.toc().contents() {
        for entry in root {
            contents(entry, 0, 1, &mut rows);
        }
    }
    rows
}

/// The printed book's pages, in order (`page-list`, else the NCX
/// `pageList`): each with the chapter that holds it, among `keys` (the
/// spine's members), and its link. A page in no chapter of the spine is
/// left out.
pub(crate) fn printed_pages(book: &rbook::Epub, sections: &Sections) -> Vec<PrintedPage> {
    /// Pages kept: more than any printed book has.
    const PAGES: usize = 20_000;
    fn walk(
        entry: rbook::epub::toc::EpubTocEntry<'_>,
        depth: usize,
        sections: &Sections,
        pages: &mut Vec<PrintedPage>,
    ) {
        if depth > limits::NESTING || pages.len() >= PAGES {
            return;
        }
        if let Some(href) = entry.href() {
            let target = href.as_str();
            let key = member_key(target);
            if let Some(section) = sections.of_key(key.as_deref()) {
                pages.push(PrintedPage {
                    label: entry.label().trim().to_owned(),
                    section: section as u64,
                    target: target.to_owned(),
                });
            }
        }
        for child in entry {
            walk(child, depth + 1, sections, pages);
        }
    }
    let mut pages = Vec::new();
    if let Some(root) = book.toc().page_list() {
        walk(root, 0, sections, &mut pages);
    }
    pages.retain(|page| !page.label.is_empty());
    pages
}

/// Flatten a contents tree. An entry that leads nowhere but is named (an
/// EPUB 3 heading over the chapters below it: a part) is a row without a
/// target, its entries nested under it; one with neither a target nor a
/// name only wraps its entries: no row, no indentation.
fn contents(
    entry: rbook::epub::toc::EpubTocEntry<'_>,
    depth: usize,
    level: usize,
    rows: &mut Vec<Row>,
) {
    // `depth` counts the entries shown; `level` every one walked, wrappers
    // too, so a contents nested deep in wrappers is not walked as deep as
    // it goes.
    if depth > limits::NESTING || level > limits::XML_DEPTH || rows.len() >= limits::BLOCKS {
        return;
    }
    let mut child_depth = depth;
    let target = entry.href().map(|href| href.as_str().to_owned());
    if target.is_some() || !entry.label().trim().is_empty() {
        rows.push(Row {
            cells: vec![entry.label().into()],
            target,
            depth,
            ..Row::default()
        });
        child_depth += 1;
    }
    for child in entry {
        contents(child, child_depth, level + 1, rows);
    }
}
