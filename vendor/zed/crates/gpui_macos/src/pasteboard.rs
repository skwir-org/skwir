use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use objc2::{
    AnyThread as _, ClassType as _, DefinedClass as _, Message, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, ProtocolObject},
};
#[expect(
    deprecated,
    reason = "Preserve the existing file-copy pasteboard format"
)]
use objc2_app_kit::NSFilenamesPboardType;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider, NSPasteboardNameFind,
    NSPasteboardType, NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeString,
    NSPasteboardTypeTIFF, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSObjectProtocol, NSString, NSURL};
use smallvec::SmallVec;
use strum::IntoEnumIterator as _;
#[cfg(any(test, feature = "test-support"))]
use uuid::Uuid;

use gpui::{
    ClipboardEntry, ClipboardFiles, ClipboardItem, ClipboardString, ExternalPaths, Image,
    ImageFormat, hash,
};

pub struct Pasteboard {
    inner: Retained<NSPasteboard>,
    text_hash_type: Retained<NSString>,
    metadata_type: Retained<NSString>,
}

impl Pasteboard {
    pub fn general() -> Self {
        Self::new(NSPasteboard::generalPasteboard())
    }

    pub fn find() -> Self {
        Self::new(NSPasteboard::pasteboardWithName(unsafe {
            NSPasteboardNameFind
        }))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn unique() -> Self {
        let name = NSString::from_str(&format!("zed-test-pasteboard-{}", Uuid::new_v4()));
        Self::new(NSPasteboard::pasteboardWithName(&name))
    }

    /// SKWIR: the pasteboard named `name`, as another process finds the
    /// one a test made ([`Pasteboard::unique`], [`Pasteboard::name`]).
    #[cfg(feature = "test-support")]
    pub fn named(name: &str) -> Self {
        Self::new(NSPasteboard::pasteboardWithName(&NSString::from_str(name)))
    }

    /// SKWIR: the pasteboard's name.
    #[cfg(feature = "test-support")]
    pub fn name(&self) -> String {
        self.inner.name().to_string()
    }

    fn new(inner: Retained<NSPasteboard>) -> Self {
        // These constructors return autoreleased objects, but a Pasteboard can
        // outlive the autorelease pool in which it was created.
        Self {
            inner,
            text_hash_type: NSString::from_str("zed-text-hash"),
            metadata_type: NSString::from_str("zed-metadata"),
        }
    }

    pub fn read(&self) -> Option<ClipboardItem> {
        unsafe {
            // Check for file paths first
            #[expect(
                deprecated,
                reason = "Preserve the existing file-copy pasteboard format"
            )]
            let filenames = self.inner.propertyListForType(NSFilenamesPboardType);
            if let Some(filenames) = filenames
                .as_ref()
                .and_then(|filenames| filenames.downcast_ref::<NSArray>())
            {
                let mut paths = SmallVec::new();
                for file in filenames {
                    if let Some(file) = file.downcast_ref::<NSString>() {
                        let path = file.UTF8String();
                        if path.is_null() {
                            continue;
                        }
                        let path = CStr::from_ptr(path).to_string_lossy().into_owned();
                        paths.push(PathBuf::from(path));
                    }
                }
                if !paths.is_empty() {
                    let mut entries = vec![ClipboardEntry::ExternalPaths(ExternalPaths(paths))];

                    // Also include the string representation so text editors can
                    // paste the path as text.
                    if let Some(string_item) = self.read_string_from_pasteboard() {
                        entries.push(string_item);
                    }

                    return Some(ClipboardItem { entries });
                }
            }

            // Next, check for a plain string.
            if let Some(string_entry) = self.read_string_from_pasteboard() {
                return Some(ClipboardItem {
                    entries: vec![string_entry],
                });
            }

            // Finally, try the various supported image types.
            for format in ImageFormat::iter() {
                if let Some(item) = self.read_image(format) {
                    return Some(item);
                }
            }
        }

        None
    }

    /// The pasteboard's change count, which every change of what it holds
    /// moves.
    pub fn change_count(&self) -> isize {
        self.inner.changeCount()
    }

    /// Empties the pasteboard.
    pub fn clear(&self) {
        self.inner.clearContents();
    }

    /// Puts `paths` on the pasteboard as Finder does, an item for each
    /// file's URL, the first with `text` too, for the applications that take
    /// text. Each URL is promised (SKWIR): an item says it has one, and
    /// [`FileUrls`] makes it as a reader asks, so that a copy of many files
    /// does not make and hand every URL on the main thread. Returns the
    /// pasteboard's change count once it holds them, and the provider,
    /// which the caller keeps while the pasteboard may hold them.
    pub fn write_files(&self, paths: Arc<[PathBuf]>, text: &str) -> (isize, Retained<FileUrls>) {
        let (items, provider) = Self::promised_items(paths, text);
        (self.put(items), provider)
    }

    /// An item for each of `paths` that is absolute, its file URL promised
    /// by the provider returned, the first with `text` too; an item of the
    /// text alone where none is a file's.
    fn promised_items(
        paths: Arc<[PathBuf]>,
        text: &str,
    ) -> (
        Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>>,
        Retained<FileUrls>,
    ) {
        let provider = FileUrls::new(paths);
        let text = NSString::from_str(text);
        let kinds = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        let by: &ProtocolObject<dyn NSPasteboardItemDataProvider> =
            ProtocolObject::from_ref(&*provider);
        let ivars = provider.ivars();
        let mut items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = Vec::new();
        {
            let mut by_item = ivars.items.borrow_mut();
            for (n, path) in ivars.paths.iter().enumerate() {
                if path.as_os_str().as_bytes().first() != Some(&b'/') {
                    continue;
                }
                let item = NSPasteboardItem::new();
                if !item.setDataProvider_forTypes(by, &kinds) {
                    continue;
                }
                if items.is_empty() {
                    item.setString_forType(&text, unsafe { NSPasteboardTypeString });
                }
                by_item.insert(Retained::as_ptr(&item).addr(), n);
                items.push(ProtocolObject::from_retained(item));
            }
        }
        if items.is_empty() {
            let item = NSPasteboardItem::new();
            item.setString_forType(&text, unsafe { NSPasteboardTypeString });
            items.push(ProtocolObject::from_retained(item));
        }
        (items, provider)
    }

    /// SKWIR: `paths` put on the pasteboard as 0100 put them, each URL made
    /// at once, for a test to time beside the promised.
    #[cfg(feature = "test-support")]
    pub fn write_files_at_once(&self, paths: &[PathBuf], text: &str) -> isize {
        self.put(Self::file_items(paths, text))
    }

    /// An item for each of `paths`, its file URL made at once, the first
    /// with `text` too: how 0100 wrote them, timed beside the promised.
    #[cfg(any(test, feature = "test-support"))]
    fn file_items(
        paths: &[PathBuf],
        text: &str,
    ) -> Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
        let text = NSString::from_str(text);
        let mut items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = Vec::new();
        for url in paths.iter().filter_map(|path| file_url(path)) {
            let url = NSString::from_str(&url);
            let item = NSPasteboardItem::new();
            item.setString_forType(&url, unsafe { NSPasteboardTypeFileURL });
            if items.is_empty() {
                item.setString_forType(&text, unsafe { NSPasteboardTypeString });
            }
            items.push(ProtocolObject::from_retained(item));
        }
        if items.is_empty() {
            let item = NSPasteboardItem::new();
            item.setString_forType(&text, unsafe { NSPasteboardTypeString });
            items.push(ProtocolObject::from_retained(item));
        }
        items
    }

    /// Puts `items` on the pasteboard in place of what it held, and returns
    /// its change count once they are there.
    fn put(&self, items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>>) -> isize {
        self.inner.clearContents();
        self.inner
            .writeObjects(&NSArray::from_retained_slice(&items));
        self.inner.changeCount()
    }

    /// The URLs on the pasteboard, as they are there: read where gpui reads
    /// the pasteboard, on the main thread. What they name is found by
    /// [`Pasteboard::files_of`], off it.
    pub fn read_urls(&self) -> Vec<Retained<NSURL>> {
        let classes = NSArray::from_slice(&[NSURL::class()]);
        let Some(urls) = (unsafe { self.inner.readObjectsForClasses_options(&classes, None) })
        else {
            return Vec::new();
        };
        urls.iter()
            .filter_map(|object| object.downcast::<NSURL>().ok())
            .collect()
    }

    /// The files on the pasteboard, as [`Pasteboard::files_of`] finds them,
    /// on this thread.
    #[cfg(test)]
    pub fn read_files(&self) -> Option<ClipboardFiles> {
        Self::files_of(self.read_urls())
    }

    /// The files `urls` name, each file URL's path, and what they name that
    /// is no file (`others`, by its URL); `None` where they name nothing. A
    /// reference, as Finder writes them (`file:///.file/id=…`), is handed as
    /// it is (`references`, SKWIR): following it to its path asks the file
    /// system (on a network volume, its server), which may not answer, and
    /// nothing here can stop or set aside; the application follows it in
    /// its own time. Nothing is asked of the file system. A Mac's pasteboard
    /// says no cut: Finder moves what it copied as it is pasted (Option
    /// held).
    pub fn files_of(urls: Vec<Retained<NSURL>>) -> Option<ClipboardFiles> {
        objc2::rc::autoreleasepool(|_| {
            let mut files = ClipboardFiles::default();
            for url in urls {
                if url.isFileReferenceURL() {
                    if let Some(text) = url.absoluteString() {
                        files.references.push(text.to_string());
                    }
                } else if url.isFileURL() {
                    if let Some(path) = path_of(&url) {
                        files.paths.push(path);
                    }
                } else if let Some(url) = url.absoluteString() {
                    files.others.push(url.to_string());
                }
            }
            (!files.paths.is_empty() || !files.others.is_empty() || !files.references.is_empty())
                .then_some(files)
        })
    }

    fn read_image(&self, format: ImageFormat) -> Option<ClipboardItem> {
        let ut_type = UTType::from(format);

        let types = self.inner.types()?;
        if types.containsObject(ut_type.inner()) {
            self.data_for_type(ut_type.inner()).map(|bytes| {
                let id = hash(&bytes);

                ClipboardItem {
                    entries: vec![ClipboardEntry::Image(Image { format, bytes, id })],
                }
            })
        } else {
            None
        }
    }

    fn read_string_from_pasteboard(&self) -> Option<ClipboardEntry> {
        let pasteboard_types = self.inner.types()?;
        let string_type = NSString::from_str("public.utf8-plain-text");

        if !pasteboard_types.containsObject(&string_type) {
            return None;
        }

        let text_bytes = self.data_for_type(&string_type)?;

        let text = String::from_utf8_lossy(&text_bytes).to_string();
        let metadata = self
            .data_for_type(&self.text_hash_type)
            .and_then(|hash_bytes| {
                let hash_bytes = hash_bytes.as_slice().try_into().ok()?;
                let hash = u64::from_be_bytes(hash_bytes);
                let metadata = self.data_for_type(&self.metadata_type)?;

                if hash == ClipboardString::text_hash(&text) {
                    String::from_utf8(metadata).ok()
                } else {
                    None
                }
            });

        Some(ClipboardEntry::String(ClipboardString { text, metadata }))
    }

    fn data_for_type(&self, kind: &NSString) -> Option<Vec<u8>> {
        self.inner.dataForType(kind).map(|data| data.to_vec())
    }

    pub fn write(&self, item: ClipboardItem) {
        match item.entries.as_slice() {
            [] => {
                // Writing an empty list of entries just clears the clipboard.
                self.inner.clearContents();
            }
            [ClipboardEntry::String(string)] => {
                self.write_plaintext(string);
            }
            [ClipboardEntry::Image(image)] => {
                self.write_image(image);
            }
            [ClipboardEntry::ExternalPaths(_)] => {}
            _ => {
                // Agus NB: We're currently only writing string entries to the clipboard when we have more than one.
                //
                // This was the existing behavior before I refactored the outer clipboard code:
                // https://github.com/zed-industries/zed/blob/65f7412a0265552b06ce122655369d6cc7381dd6/crates/gpui/src/platform/mac/platform.rs#L1060-L1110
                //
                // Note how `any_images` is always `false`. We should fix that, but that's orthogonal to the refactor.

                let mut combined = ClipboardString {
                    text: String::new(),
                    metadata: None,
                };

                for entry in item.entries {
                    match entry {
                        ClipboardEntry::String(text) => {
                            combined.text.push_str(&text.text());
                            if combined.metadata.is_none() {
                                combined.metadata = text.metadata;
                            }
                        }
                        _ => {}
                    }
                }

                self.write_plaintext(&combined);
            }
        }
    }

    fn write_plaintext(&self, string: &ClipboardString) {
        unsafe {
            self.inner.clearContents();

            let text_bytes = NSData::with_bytes(string.text.as_bytes());
            self.inner
                .setData_forType(Some(&text_bytes), NSPasteboardTypeString);

            if let Some(metadata) = string.metadata.as_ref() {
                let hash_bytes = ClipboardString::text_hash(&string.text).to_be_bytes();
                let hash_bytes = NSData::with_bytes(&hash_bytes);
                self.inner
                    .setData_forType(Some(&hash_bytes), &self.text_hash_type);

                let metadata_bytes = NSData::with_bytes(metadata.as_bytes());
                self.inner
                    .setData_forType(Some(&metadata_bytes), &self.metadata_type);
            }
        }
    }

    fn write_image(&self, image: &Image) {
        self.inner.clearContents();

        let bytes = NSData::with_bytes(&image.bytes);

        self.inner
            .setData_forType(Some(&bytes), UTType::from(image.format).inner());
    }
}

/// What a [`FileUrls`] provider holds: the paths copied, and which of them
/// each item it promised names, by the item's address (an item is on the
/// pasteboard, so alive, while the provider is asked for it).
pub struct FileUrlsIvars {
    paths: Arc<[PathBuf]>,
    items: RefCell<HashMap<usize, usize>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements, and `FileUrls`
    // does not implement `Drop`; `define_class!` manages destruction of its
    // ivars.
    /// SKWIR: gives an item's file URL as a reader asks for it, on the main
    /// thread, where AppKit asks: another application pasting, or this one
    /// reading the pasteboard. Kept by the application while the pasteboard
    /// may hold its items; AppKit asks for what is left as the application
    /// quits normally, so that the pasteboard outlives it.
    #[unsafe(super(NSObject))]
    #[ivars = FileUrlsIvars]
    pub struct FileUrls;

    unsafe impl NSObjectProtocol for FileUrls {}

    unsafe impl NSPasteboardItemDataProvider for FileUrls {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(
            &self,
            _pasteboard: Option<&NSPasteboard>,
            item: &NSPasteboardItem,
            kind: &NSPasteboardType,
        ) {
            let ivars = self.ivars();
            let at = std::ptr::from_ref(item).addr();
            let n = ivars.items.borrow().get(&at).copied();
            if let Some(url) = n.and_then(|n| file_url(&ivars.paths[n])) {
                item.setString_forType(&NSString::from_str(&url), kind);
            }
        }
    }
);

impl FileUrls {
    fn new(paths: Arc<[PathBuf]>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(FileUrlsIvars {
            paths,
            items: RefCell::default(),
        });
        unsafe { msg_send![super(this), init] }
    }
}

impl From<ImageFormat> for UTType {
    fn from(value: ImageFormat) -> Self {
        match value {
            ImageFormat::Png => Self::png(),
            ImageFormat::Jpeg => Self::jpeg(),
            ImageFormat::Tiff => Self::tiff(),
            ImageFormat::Webp => Self::webp(),
            ImageFormat::Gif => Self::gif(),
            ImageFormat::Bmp => Self::bmp(),
            ImageFormat::Svg => Self::svg(),
            ImageFormat::Ico => Self::ico(),
            ImageFormat::Pnm => Self::pnm(),
        }
    }
}

// See https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/
pub struct UTType(Retained<NSString>);

impl UTType {
    pub fn png() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/png
        Self(unsafe { NSPasteboardTypePNG }.retain()) // This is a rare case where there's a built-in NSPasteboardType
    }

    pub fn jpeg() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/jpeg
        Self(NSString::from_str("public.jpeg"))
    }

    pub fn gif() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/gif
        Self(NSString::from_str("com.compuserve.gif"))
    }

    pub fn webp() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/webp
        Self(NSString::from_str("org.webmproject.webp"))
    }

    pub fn bmp() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/bmp
        Self(NSString::from_str("com.microsoft.bmp"))
    }

    pub fn svg() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/svg
        Self(NSString::from_str("public.svg-image"))
    }

    pub fn ico() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/ico
        Self(NSString::from_str("com.microsoft.ico"))
    }

    pub fn tiff() -> Self {
        // https://developer.apple.com/documentation/uniformtypeidentifiers/uttype-swift.struct/tiff
        Self(unsafe { NSPasteboardTypeTIFF }.retain()) // This is a rare case where there's a built-in NSPasteboardType
    }

    pub fn pnm() -> Self {
        //https://en.wikipedia.org/w/index.php?title=Netpbm&oldid=1336679433 under Uniform Type Identifier
        Self(NSString::from_str("public.pbm"))
    }

    fn inner(&self) -> &NSString {
        &self.0
    }
}

/// The file URL that names `path`, as text: each byte a URL may not hold
/// as it is percent-encoded, so that [`path_of_file_url`] gives the name
/// back byte for byte. Foundation's own conversions go through the file
/// system's representation, which decomposes a name (`é` comes back an
/// `e` and a combining accent), where APFS keeps a name as it was given.
/// `None` for a relative path.
fn file_url(path: &Path) -> Option<String> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let bytes = path.as_os_str().as_bytes();
    if bytes.first() != Some(&b'/') {
        return None;
    }
    let mut url = String::with_capacity(bytes.len() + 7);
    url.push_str("file://");
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push('%');
            url.push(char::from(HEX[usize::from(byte >> 4)]));
            url.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
    }
    Some(url)
}

/// The path a file URL's text names, its escapes decoded byte for byte, as
/// [`file_url`] or another application wrote them; `None` for a file on
/// another host, or a URL that is no file's.
fn path_of_file_url(url: &str) -> Option<PathBuf> {
    let scheme = url.get(..7)?;
    if !scheme.eq_ignore_ascii_case("file://") {
        return None;
    }
    let rest = &url[7..];
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if !path.starts_with('/') {
        return None;
    }
    let digit = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%'
            && let [high, low, after @ ..] = tail
            && let (Some(high), Some(low)) = (digit(*high), digit(*low))
        {
            bytes.push(high << 4 | low);
            rest = after;
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    Some(PathBuf::from(OsString::from_vec(bytes)))
}

/// The path a file URL names, as its text says ([`path_of_file_url`]),
/// else as Foundation reads it.
fn path_of(url: &NSURL) -> Option<PathBuf> {
    url.absoluteString()
        .and_then(|text| path_of_file_url(&text.to_string()))
        .or_else(|| url.to_file_path())
}

#[cfg(test)]
mod tests {
    use gpui::{ClipboardEntry, ClipboardItem, ClipboardString, ImageFormat};
    use objc2::rc::autoreleasepool;

    use super::*;

    #[test]
    fn test_string() {
        let pasteboard = Pasteboard::unique();
        assert_eq!(pasteboard.read(), None);

        let item = ClipboardItem::new_string("1".to_string());
        pasteboard.write(item.clone());
        assert_eq!(pasteboard.read(), Some(item));

        let item = ClipboardItem {
            entries: vec![ClipboardEntry::String(
                ClipboardString::new("2".to_string()).with_json_metadata(vec![3, 4]),
            )],
        };
        pasteboard.write(item.clone());
        assert_eq!(pasteboard.read(), Some(item));

        let text_from_other_app = "text from other app";
        unsafe {
            let bytes = NSData::with_bytes(text_from_other_app.as_bytes());
            pasteboard
                .inner
                .setData_forType(Some(&bytes), NSPasteboardTypeString);
        }
        assert_eq!(
            pasteboard.read(),
            Some(ClipboardItem::new_string(text_from_other_app.to_string()))
        );

        for text in ["", "héllo\0世界🦀"] {
            let item = ClipboardItem::new_string(text.to_string());
            pasteboard.write(item.clone());
            assert_eq!(pasteboard.read(), Some(item));
        }
    }

    #[test]
    fn clipboard_files_come_back_as_they_were_put_there() {
        let pasteboard = Pasteboard::unique();
        assert_eq!(pasteboard.read_files(), None);
        let paths = vec![
            PathBuf::from("/data/a b.txt"),
            PathBuf::from("/data/l’été ✓"),
            PathBuf::from("/data/50% #1?"),
        ];
        let (count, _provider) = pasteboard.write_files(paths.clone().into(), "the paths");
        assert_eq!(pasteboard.change_count(), count);
        // Their URLs promised, given by the provider as this thread reads.
        assert_eq!(
            answered("the promised URLs", || pasteboard.read_files()),
            Some(ClipboardFiles {
                paths: paths.clone(),
                ..ClipboardFiles::default()
            })
        );
        // The applications that take text read the text, and gpui's own
        // reading the paths.
        let item = answered("the promised paths", || pasteboard.read())
            .expect("the pasteboard holds them");
        assert_eq!(item.text().as_deref(), Some("the paths"));
        assert!(item.entries.iter().any(|entry| matches!(
            entry,
            ClipboardEntry::ExternalPaths(files) if files.paths() == paths.as_slice()
        )));
        pasteboard.clear();
        assert_ne!(pasteboard.change_count(), count);
        assert_eq!(pasteboard.read_files(), None);
    }

    /// A name comes back from its file URL byte for byte: composed or
    /// decomposed as it was, what a URL may not hold escaped, a byte that
    /// is no UTF-8 kept; another application's URL is read as it says.
    #[test]
    fn file_urls_keep_a_name_byte_for_byte() {
        let composed = PathBuf::from("/data/l’\u{e9}t\u{e9} ✓");
        let decomposed = PathBuf::from("/data/l’e\u{301}te\u{301} ✓");
        let not_utf8 = PathBuf::from(OsString::from_vec(b"/data/\xff 50% #1?".to_vec()));
        for path in [&composed, &decomposed, &not_utf8] {
            let url = file_url(path).expect("an absolute path");
            assert!(url.is_ascii(), "{url}");
            assert_eq!(path_of_file_url(&url).as_ref(), Some(path), "{url}");
        }
        assert_ne!(file_url(&composed), file_url(&decomposed));
        assert_eq!(file_url(Path::new("relative")), None);
        assert_eq!(
            path_of_file_url("file://localhost/a%20b/c%C3%A9/"),
            Some(PathBuf::from("/a b/c\u{e9}/"))
        );
        assert_eq!(
            path_of_file_url("FILE:///a%2/b%zz?query#part"),
            Some(PathBuf::from("/a%2/b%zz"))
        );
        assert_eq!(path_of_file_url("file://server/share/a"), None);
        assert_eq!(path_of_file_url("sftp://host/a"), None);
    }

    /// How long 100,000 files take to be written, an item each, as the
    /// window's thread writes them, and to be read back there, by a paste
    /// of files and by a paste of text: said, not checked (a shared runner
    /// holds no budget). A copy's time is said in its parts: each file's
    /// URL made, the items holding them made, the items put on the
    /// pasteboard; and the same files promised, as `write_files` puts them,
    /// each item saying it has a file URL that [`FileUrls`] gives as a
    /// reader asks (another application's paste of them is timed by
    /// `tests/promised_paste.rs`). Skwir's ADR-062 keeps these numbers; the
    /// full workflow's Mac job runs it (`check.py gpui_macos`). A pasteboard
    /// of its own: the user's is not touched.
    #[test]
    fn many_files_are_timed_on_the_pasteboard() {
        const FILES: usize = 100_000;
        let pasteboard = Pasteboard::unique();
        let paths: Vec<PathBuf> = (0..FILES)
            .map(|n| PathBuf::from(format!("/data/many/file {n}.txt")))
            .collect();
        // The text Skwir writes beside them: the paths, one a line.
        let text = paths
            .iter()
            .map(|path| path.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        let (urls_made, urls) = timed(|| paths.iter().filter_map(|path| file_url(path)).count());
        assert_eq!(urls, FILES);
        let (items_made, items) = timed(|| Pasteboard::file_items(&paths, &text));
        let (put, count) = timed(|| pasteboard.put(items));
        assert_eq!(pasteboard.change_count(), count);
        let (read, read_urls) = timed(|| pasteboard.read_urls().len());
        assert_eq!(read_urls, FILES);
        let (pasted, text_read) = timed(|| pasteboard.read().and_then(|item| item.text()));
        assert_eq!(text_read.as_deref(), Some(text.as_str()));

        // Promised, as `write_files` puts them. Not read here: AppKit
        // gives a promise to a reader of this process from a background
        // thread, a tenth of a second each, not as it gives another
        // application's paste (`tests/promised_paste.rs` times that).
        let (promised_made, (items, _provider)) =
            timed(|| Pasteboard::promised_items(paths.into(), &text));
        let (promised_put, _) = timed(|| pasteboard.put(items));
        println!(
            "pasteboard: {FILES} files, their URLs made in {urls_made:?}, their items in \
             {items_made:?}, put on the pasteboard in {put:?}; their URLs read in {read:?}, \
             read by a text paste in {pasted:?}; promised, their items made in \
             {promised_made:?}, put on the pasteboard in {promised_put:?}"
        );
        pasteboard.clear();
    }

    /// `work`'s time and answer, what it autoreleased let go of in it.
    fn timed<T>(work: impl FnOnce() -> T) -> (std::time::Duration, T) {
        autoreleasepool(|_| {
            let asked = std::time::Instant::now();
            let answer = work();
            (asked.elapsed(), answer)
        })
    }

    /// `work`'s answer; the test process ended, saying `what`, should it
    /// not answer within a minute. AppKit gives a promise to a reader of
    /// this process from a background thread, a tenth of a second each
    /// (GitHub's Mac runner, 2026-12-13): a few files only.
    fn answered<T>(what: &str, work: impl FnOnce() -> T) -> T {
        let (done, finished) = std::sync::mpsc::channel::<()>();
        let what = what.to_owned();
        std::thread::spawn(move || {
            if finished.recv_timeout(std::time::Duration::from_secs(60))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                eprintln!("{what}: no answer within a minute");
                std::process::exit(101);
            }
        });
        let answer = work();
        drop(done);
        answer
    }

    #[test]
    fn what_names_no_file_on_the_pasteboard_is_said_by_its_url() {
        let pasteboard = Pasteboard::unique();
        let url = NSURL::URLWithString(&NSString::from_str("sftp://host/a")).expect("a URL");
        pasteboard.inner.clearContents();
        pasteboard
            .inner
            .writeObjects(&NSArray::from_retained_slice(&[
                ProtocolObject::from_retained(url),
            ]));
        assert_eq!(
            pasteboard.read_files(),
            Some(ClipboardFiles {
                others: vec!["sftp://host/a".into()],
                ..ClipboardFiles::default()
            })
        );
    }

    /// Finder's references are handed as they are, for the application to
    /// follow: one to a file since deleted too, nothing asked of the file
    /// system.
    #[test]
    fn finders_references_are_handed_as_they_are() {
        let folder = std::env::temp_dir().join(format!("gpui-pasteboard-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let (kept, gone) = (folder.join("kept file.txt"), folder.join("gone.txt"));
        std::fs::write(&kept, "kept").unwrap();
        std::fs::write(&gone, "gone").unwrap();
        let reference =
            |path: &std::path::Path| -> Retained<ProtocolObject<dyn NSPasteboardWriting>> {
                let url = NSURL::from_file_path(path).expect("a file URL");
                let reference = url.fileReferenceURL().expect("a reference");
                assert!(reference.isFileReferenceURL());
                ProtocolObject::from_retained(reference)
            };
        let references = [reference(&kept), reference(&gone)];
        std::fs::remove_file(&gone).unwrap();
        let pasteboard = Pasteboard::unique();
        pasteboard.inner.clearContents();
        pasteboard
            .inner
            .writeObjects(&NSArray::from_retained_slice(&references));
        let files = pasteboard.read_files().expect("files named");
        assert!(files.paths.is_empty() && files.others.is_empty());
        assert_eq!(files.references.len(), 2);
        assert!(
            files
                .references
                .iter()
                .all(|url| url.starts_with("file:///.file/id=")),
            "{:?}",
            files.references
        );
        std::fs::remove_file(&kept).unwrap();
        std::fs::remove_dir(&folder).unwrap();
    }

    #[test]
    fn test_custom_types_survive_creation_autorelease_pool() {
        let pasteboard = autoreleasepool(|_| Pasteboard::unique());

        assert_eq!(pasteboard.text_hash_type.to_string(), "zed-text-hash");
        assert_eq!(pasteboard.metadata_type.to_string(), "zed-metadata");

        let item = ClipboardItem {
            entries: vec![ClipboardEntry::String(
                ClipboardString::new("retained pasteboard".to_string())
                    .with_json_metadata(vec![1, 2]),
            )],
        };
        autoreleasepool(|_| pasteboard.write(item.clone()));
        assert_eq!(autoreleasepool(|_| pasteboard.read()), Some(item));
    }

    #[test]
    fn test_read_external_path() {
        let pasteboard = Pasteboard::unique();

        unsafe {
            simulate_external_file_copy(&pasteboard, &["/test.txt"]);
        }

        let item = pasteboard.read().expect("should read clipboard item");

        // Test both ExternalPaths and String entries exist
        assert_eq!(item.entries.len(), 2);

        // Test first entry is ExternalPaths
        match &item.entries[0] {
            ClipboardEntry::ExternalPaths(ep) => {
                assert_eq!(ep.paths(), &[PathBuf::from("/test.txt")]);
            }
            other => panic!("expected ExternalPaths, got {:?}", other),
        }

        // Test second entry is String
        match &item.entries[1] {
            ClipboardEntry::String(s) => {
                assert_eq!(s.text(), "/test.txt");
            }
            other => panic!("expected String, got {:?}", other),
        }
    }

    #[test]
    fn test_read_external_paths_with_spaces() {
        let pasteboard = Pasteboard::unique();
        let paths = ["/some file with spaces.txt"];

        unsafe {
            simulate_external_file_copy(&pasteboard, &paths);
        }

        let item = pasteboard.read().expect("should read clipboard item");

        match &item.entries[0] {
            ClipboardEntry::ExternalPaths(ep) => {
                assert_eq!(ep.paths(), &[PathBuf::from("/some file with spaces.txt")]);
            }
            other => panic!("expected ExternalPaths, got {:?}", other),
        }
    }

    #[test]
    fn test_read_multiple_external_paths() {
        let pasteboard = Pasteboard::unique();
        let paths = ["/file.txt", "/image.png"];

        unsafe {
            simulate_external_file_copy(&pasteboard, &paths);
        }

        let item = pasteboard.read().expect("should read clipboard item");
        assert_eq!(item.entries.len(), 2);

        // Test both ExternalPaths and String entries exist
        match &item.entries[0] {
            ClipboardEntry::ExternalPaths(ep) => {
                assert_eq!(
                    ep.paths(),
                    &[PathBuf::from("/file.txt"), PathBuf::from("/image.png"),]
                );
            }
            other => panic!("expected ExternalPaths, got {:?}", other),
        }

        match &item.entries[1] {
            ClipboardEntry::String(s) => {
                assert_eq!(s.text(), "/file.txt\n/image.png");
                assert_eq!(s.metadata, None);
            }
            other => panic!("expected String, got {:?}", other),
        }
    }

    #[test]
    fn test_read_image() {
        let pasteboard = Pasteboard::unique();

        // Smallest valid PNG: 1x1 transparent pixel
        let png_bytes: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x62, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0xE5, 0x27, 0xDE, 0xFC, 0x00, 0x00,
            0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];

        unsafe {
            let ns_png_type = NSPasteboardTypePNG;
            let types_array = NSArray::from_slice(&[ns_png_type]);
            pasteboard.inner.declareTypes_owner(&types_array, None);

            let data = NSData::with_bytes(png_bytes);
            pasteboard.inner.setData_forType(Some(&data), ns_png_type);
        }

        let item = pasteboard.read().expect("should read PNG image");

        // Test Image entry exists
        assert_eq!(item.entries.len(), 1);
        match &item.entries[0] {
            ClipboardEntry::Image(img) => {
                assert_eq!(img.format, ImageFormat::Png);
                assert_eq!(img.bytes, png_bytes);
            }
            other => panic!("expected Image, got {:?}", other),
        }
    }

    unsafe fn simulate_external_file_copy(pasteboard: &Pasteboard, paths: &[&str]) {
        unsafe {
            let ns_paths = paths
                .iter()
                .map(|path| NSString::from_str(path))
                .collect::<Vec<_>>();
            let ns_array = NSArray::from_retained_slice(&ns_paths);

            #[expect(
                deprecated,
                reason = "Preserve the existing file-copy pasteboard format"
            )]
            let types_array = NSArray::from_slice(&[NSFilenamesPboardType, NSPasteboardTypeString]);
            pasteboard.inner.declareTypes_owner(&types_array, None);

            #[expect(
                deprecated,
                reason = "Preserve the existing file-copy pasteboard format"
            )]
            pasteboard
                .inner
                .setPropertyList_forType(&ns_array, NSFilenamesPboardType);

            let joined = paths.join("\n");
            let bytes = NSData::with_bytes(joined.as_bytes());
            pasteboard
                .inner
                .setData_forType(Some(&bytes), NSPasteboardTypeString);
        }
    }
}
