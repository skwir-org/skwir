use std::{
    io::{ErrorKind, Write},
    os::fd::{AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd},
};

use calloop::{LoopHandle, PostAction};
use filedescriptor::{FileDescriptor, Pipe};
use strum::IntoEnumIterator;
use wayland_client::{Connection, protocol::wl_data_offer::WlDataOffer};
use wayland_protocols::wp::primary_selection::zv1::client::zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1;

use crate::linux::{
    clipboard_files,
    platform::{CLIPBOARD_READ_LIMIT, PIPE_READ_TIMEOUT, read_fd_until, read_fd_with_timeout},
};
use gpui::{ClipboardEntry, ClipboardFiles, ClipboardItem, Image, ImageFormat, hash};
use gpui_util::ResultExt as _;

/// Text mime types that we'll offer to other programs.
pub(crate) const TEXT_MIME_TYPES: [&str; 3] =
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
pub(crate) const FILE_LIST_MIME_TYPE: &str = "text/uri-list";

/// Text mime types that we'll accept from other programs.
pub(crate) const ALLOWED_TEXT_MIME_TYPES: [&str; 2] = ["text/plain;charset=utf-8", "UTF8_STRING"];

pub(crate) struct Clipboard {
    connection: Connection,
    loop_handle: LoopHandle<'static, ()>,
    self_mime: String,

    // Internal clipboard
    contents: Option<ClipboardItem>,
    primary_contents: Option<ClipboardItem>,
    /// Files this application put on the clipboard, beside `contents`'s
    /// text, until another application's offer takes their place.
    files: Option<ClipboardFiles>,

    // External clipboard
    cached_read: Option<ClipboardItem>,
    current_offer: Option<DataOffer<WlDataOffer>>,
    cached_primary_read: Option<ClipboardItem>,
    current_primary_offer: Option<DataOffer<ZwpPrimarySelectionOfferV1>>,
}

pub(crate) trait ReceiveData {
    fn receive_data(&self, mime_type: String, fd: BorrowedFd<'_>);
}

impl ReceiveData for WlDataOffer {
    fn receive_data(&self, mime_type: String, fd: BorrowedFd<'_>) {
        self.receive(mime_type, fd);
    }
}

impl ReceiveData for ZwpPrimarySelectionOfferV1 {
    fn receive_data(&self, mime_type: String, fd: BorrowedFd<'_>) {
        self.receive(mime_type, fd);
    }
}

#[derive(Clone, Debug)]
/// Wrapper for `WlDataOffer` and `ZwpPrimarySelectionOfferV1`, used to help track mime types.
pub(crate) struct DataOffer<T: ReceiveData> {
    pub inner: T,
    mime_types: Vec<String>,
}

impl<T: ReceiveData> DataOffer<T> {
    pub fn new(offer: T) -> Self {
        Self {
            inner: offer,
            mime_types: Vec::new(),
        }
    }

    pub fn add_mime_type(&mut self, mime_type: String) {
        self.mime_types.push(mime_type)
    }

    pub(crate) fn has_mime_type(&self, mime_type: &str) -> bool {
        self.mime_types.iter().any(|t| t == mime_type)
    }

    /// Ask for `mime_type` through a pipe, read off the main thread once the
    /// connection is flushed.
    fn receive_pipe(&self, mime_type: &str) -> Option<filedescriptor::FileDescriptor> {
        let pipe = Pipe::new().ok()?;
        self.inner.receive_data(mime_type.to_string(), unsafe {
            BorrowedFd::borrow_raw(pipe.write.as_raw_fd())
        });
        Some(pipe.read)
    }

    fn read_bytes(&self, connection: &Connection, mime_type: &str) -> Option<Vec<u8>> {
        let pipe = Pipe::new().unwrap();
        self.inner.receive_data(mime_type.to_string(), unsafe {
            BorrowedFd::borrow_raw(pipe.write.as_raw_fd())
        });
        let fd = pipe.read;
        drop(pipe.write);

        // SKWIR: a full socket or a connection gone is no reason to panic
        // on a paste: the read below finds nothing and times out. From
        // Mandara's gpui (Apache-2.0).
        connection.flush().log_err();

        match read_fd_with_timeout(fd, PIPE_READ_TIMEOUT) {
            Ok(bytes) => Some(bytes),
            Err(err) => {
                log::error!("error reading clipboard pipe: {err:?}");
                None
            }
        }
    }

    fn read_text(&self, connection: &Connection) -> Option<ClipboardItem> {
        let mime_type = self.mime_types.iter().find(|&mime_type| {
            ALLOWED_TEXT_MIME_TYPES
                .iter()
                .any(|&allowed| allowed == mime_type)
        })?;
        text_item(self.read_bytes(connection, mime_type)?)
    }

    fn read_image(&self, connection: &Connection) -> Option<ClipboardItem> {
        for format in ImageFormat::iter() {
            let mime_type = format.mime_type();
            if !self.has_mime_type(mime_type) {
                continue;
            }

            if let Some(bytes) = self.read_bytes(connection, mime_type) {
                return Some(image_item(format, bytes));
            }
        }
        None
    }
}

fn text_item(bytes: Vec<u8>) -> Option<ClipboardItem> {
    let text_content = match String::from_utf8(bytes) {
        Ok(content) => content,
        Err(e) => {
            log::error!("Failed to convert clipboard content to UTF-8: {}", e);
            return None;
        }
    };

    // Normalize the text to unix line endings, otherwise
    // copying from eg: firefox inserts a lot of blank
    // lines, and that is super annoying.
    let result = text_content.replace("\r\n", "\n");
    Some(ClipboardItem::new_string(result))
}

/// SKWIR: a text as it was written, its line ends kept: what a paste makes a
/// file of is what was copied (the read of a text for a field makes them
/// Unix's, [`text_item`]).
fn text_as_written(bytes: Vec<u8>) -> Option<ClipboardItem> {
    String::from_utf8(bytes)
        .map_err(|e| log::error!("Failed to convert clipboard content to UTF-8: {}", e))
        .ok()
        .map(ClipboardItem::new_string)
}

fn image_item(format: ImageFormat, bytes: Vec<u8>) -> ClipboardItem {
    let id = hash(&bytes);
    ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image { format, bytes, id })],
    }
}

/// SKWIR: how the clipboard's text or picture is read off the main thread.
pub(crate) enum ItemRequest {
    /// At hand: this application's own, or read already.
    Ready(Option<ClipboardItem>),
    /// Another application's text, through a pipe.
    Text(FileDescriptor),
    /// Another application's picture, through a pipe.
    Image(ImageFormat, FileDescriptor),
}

/// The type of `offered` a paste reads: a text where there is one, else the
/// first kind of picture gpui knows (`None`: the text's).
fn item_type(offered: &[String]) -> Option<(Option<ImageFormat>, &str)> {
    let text = offered
        .iter()
        .find(|&offered| ALLOWED_TEXT_MIME_TYPES.contains(&offered.as_str()));
    if let Some(text) = text {
        return Some((None, text));
    }
    ImageFormat::iter()
        .find(|format| offered.iter().any(|offered| offered == format.mime_type()))
        .map(|format| (Some(format), format.mime_type()))
}

impl ItemRequest {
    /// Read off the main thread: another application's pipe until it
    /// closes, within `CLIPBOARD_READ_LIMIT` all of it; past that, or
    /// broken, `Unavailable`, not `None`. A text keeps its line ends.
    pub fn read(self) -> Result<Option<ClipboardItem>, gpui::ClipboardReadError> {
        self.read_by(std::time::Instant::now() + CLIPBOARD_READ_LIMIT)
    }

    fn read_by(
        self,
        deadline: std::time::Instant,
    ) -> Result<Option<ClipboardItem>, gpui::ClipboardReadError> {
        let bytes = |fd| {
            read_fd_until(fd, deadline).map_err(|err| {
                log::error!("error reading clipboard pipe: {err:?}");
                gpui::ClipboardReadError::Unavailable
            })
        };
        Ok(match self {
            ItemRequest::Ready(item) => item,
            ItemRequest::Text(fd) => text_as_written(bytes(fd)?),
            ItemRequest::Image(format, fd) => Some(image_item(format, bytes(fd)?)),
        })
    }
}

/// How the files on the clipboard are read.
pub(crate) enum FilesRequest {
    /// This application's own.
    Own(ClipboardFiles),
    /// Another application's lists, through pipes.
    Pipes {
        copied: Option<filedescriptor::FileDescriptor>,
        uri_list: Option<filedescriptor::FileDescriptor>,
        kde_cut: Option<filedescriptor::FileDescriptor>,
    },
    /// No files.
    Nothing,
}

impl FilesRequest {
    /// Read off the main thread: another application's pipes until they
    /// close, or until `CLIPBOARD_READ_LIMIT` has passed for them all. A
    /// list offered and not read is said so (`unread`), not taken for none.
    pub fn read(self) -> Option<ClipboardFiles> {
        self.read_by(std::time::Instant::now() + CLIPBOARD_READ_LIMIT)
    }

    fn read_by(self, deadline: std::time::Instant) -> Option<ClipboardFiles> {
        match self {
            FilesRequest::Own(files) => Some(files),
            FilesRequest::Nothing => None,
            FilesRequest::Pipes {
                copied,
                uri_list,
                kde_cut,
            } => {
                let unread = std::cell::Cell::new(false);
                let read = |fd: Option<filedescriptor::FileDescriptor>| {
                    read_fd_until(fd?, deadline)
                        .map_err(|err| {
                            log::error!("error reading clipboard files: {err:?}");
                            unread.set(true);
                        })
                        .ok()
                };
                let copied = read(copied);
                let uri_list = read(uri_list);
                let kde_cut = read(kde_cut);
                clipboard_files::files_from(
                    copied.as_deref(),
                    uri_list.as_deref(),
                    kde_cut.as_deref(),
                )
                .or_else(|| {
                    unread.get().then(|| ClipboardFiles {
                        unread: true,
                        ..ClipboardFiles::default()
                    })
                })
            }
        }
    }
}

impl Clipboard {
    pub fn new(connection: Connection, loop_handle: LoopHandle<'static, ()>) -> Self {
        Self {
            connection,
            loop_handle,
            self_mime: format!("pid/{}", std::process::id()),

            contents: None,
            primary_contents: None,
            files: None,

            cached_read: None,
            current_offer: None,
            cached_primary_read: None,
            current_primary_offer: None,
        }
    }

    /// This application's text on the clipboard; true when it took the
    /// place of files this application had put there.
    pub fn set(&mut self, item: ClipboardItem) -> bool {
        self.contents = Some(item);
        self.files.take().is_some()
    }

    /// This application's files on the clipboard, with a text.
    pub fn set_files(&mut self, files: ClipboardFiles, text: String) {
        self.contents = Some(ClipboardItem::new_string(text));
        self.files = Some(files);
    }

    /// The files this application put on the clipboard, while they are there.
    pub fn files(&self) -> Option<&ClipboardFiles> {
        self.files.as_ref()
    }

    /// Nothing of this application's is on the clipboard any more: it emptied it.
    pub fn clear(&mut self) {
        self.contents = None;
        self.files = None;
    }

    /// The offer the clipboard holds, another application's, by its
    /// object: a new one for each selection.
    pub fn offer_id(&self) -> Option<wayland_client::backend::ObjectId> {
        use wayland_client::Proxy as _;
        self.current_offer.as_ref().map(|offer| offer.inner.id())
    }

    /// What reading the files on the clipboard takes: this application's
    /// own, or pipes from the application whose offer it is.
    pub fn request_files(&self) -> FilesRequest {
        if let Some(files) = &self.files {
            return FilesRequest::Own(files.clone());
        }
        let Some(offer) = self.current_offer.as_ref() else {
            return FilesRequest::Nothing;
        };
        let pipe = |mime_type: &str| {
            offer
                .has_mime_type(mime_type)
                .then(|| offer.receive_pipe(mime_type))
                .flatten()
        };
        let copied = pipe(clipboard_files::GNOME_COPIED_FILES)
            .or_else(|| pipe(clipboard_files::MATE_COPIED_FILES));
        let uri_list = pipe(clipboard_files::URI_LIST);
        let kde_cut = pipe(clipboard_files::KDE_CUT_SELECTION);
        if copied.is_none() && uri_list.is_none() {
            return FilesRequest::Nothing;
        }
        self.connection.flush().ok();
        FilesRequest::Pipes {
            copied,
            uri_list,
            kde_cut,
        }
    }

    pub fn set_primary(&mut self, item: ClipboardItem) {
        self.primary_contents = Some(item);
    }

    /// The clipboard's new offer. True when it is another application's
    /// and takes the place of files this one had put there (an offer that
    /// carries this application's own type is still its own, re-offered by
    /// a clipboard manager).
    pub fn set_offer(&mut self, data_offer: Option<DataOffer<WlDataOffer>>) -> bool {
        self.cached_read = None;
        let own = data_offer
            .as_ref()
            .is_some_and(|offer| offer.has_mime_type(&self.self_mime));
        self.current_offer = data_offer;
        !own && self.files.take().is_some()
    }

    pub fn set_primary_offer(&mut self, data_offer: Option<DataOffer<ZwpPrimarySelectionOfferV1>>) {
        self.cached_primary_read = None;
        self.current_primary_offer = data_offer;
    }

    pub fn self_mime(&self) -> String {
        self.self_mime.clone()
    }

    /// SKWIR: the type an image alone on the clipboard is offered as.
    pub fn image_mime(&self) -> Option<&'static str> {
        match self.contents.as_ref()?.entries() {
            [ClipboardEntry::Image(image)] => Some(image.format.mime_type()),
            _ => None,
        }
    }

    pub fn send(&self, mime_type: String, fd: OwnedFd) {
        if let Some(bytes) = self
            .files
            .as_ref()
            .and_then(|files| clipboard_files::bytes_for(files, &mime_type))
        {
            self.send_bytes(fd, bytes);
        } else if let Some(image) =
            self.contents
                .as_ref()
                .and_then(|contents| match contents.entries() {
                    [ClipboardEntry::Image(image)] if image.format.mime_type() == mime_type => {
                        Some(image)
                    }
                    _ => None,
                })
        {
            self.send_bytes(fd, image.bytes.clone());
        } else if let Some(text) = self.contents.as_ref().and_then(|contents| contents.text()) {
            self.send_bytes(fd, text.as_bytes().to_owned());
        }
    }

    pub fn send_primary(&self, _mime_type: String, fd: OwnedFd) {
        if let Some(text) = self
            .primary_contents
            .as_ref()
            .and_then(|contents| contents.text())
        {
            self.send_bytes(fd, text.as_bytes().to_owned());
        }
    }

    pub fn read(&mut self) -> Option<ClipboardItem> {
        let offer = self.current_offer.as_ref()?;
        if let Some(cached) = self.cached_read.clone() {
            return Some(cached);
        }

        if offer.has_mime_type(&self.self_mime) {
            return self.contents.clone();
        }

        let item = offer
            .read_text(&self.connection)
            .or_else(|| offer.read_image(&self.connection))?;

        self.cached_read = Some(item.clone());
        Some(item)
    }

    /// SKWIR: what reading the clipboard as [`Self::read`] does takes, off
    /// the main thread: what is at hand, or a pipe from the application
    /// whose offer it is.
    pub fn request_item(&self) -> ItemRequest {
        let Some(offer) = self.current_offer.as_ref() else {
            return ItemRequest::Ready(None);
        };
        if self.cached_read.is_some() {
            return ItemRequest::Ready(self.cached_read.clone());
        }
        if offer.has_mime_type(&self.self_mime) {
            return ItemRequest::Ready(self.contents.clone());
        }
        let Some((picture, mime_type)) = item_type(&offer.mime_types) else {
            return ItemRequest::Ready(None);
        };
        let Some(pipe) = offer.receive_pipe(mime_type) else {
            return ItemRequest::Ready(None);
        };
        self.connection.flush().log_err();
        match picture {
            None => ItemRequest::Text(pipe),
            Some(format) => ItemRequest::Image(format, pipe),
        }
    }

    pub fn read_primary(&mut self) -> Option<ClipboardItem> {
        let offer = self.current_primary_offer.as_ref()?;
        if let Some(cached) = self.cached_primary_read.clone() {
            return Some(cached);
        }

        if offer.has_mime_type(&self.self_mime) {
            return self.primary_contents.clone();
        }

        let item = offer
            .read_text(&self.connection)
            .or_else(|| offer.read_image(&self.connection))?;

        self.cached_primary_read = Some(item.clone());
        Some(item)
    }

    /// Writes `bytes` to `fd` as the receiver reads them; see
    /// [`write_when_writable`].
    pub fn send_bytes(&self, fd: OwnedFd, bytes: Vec<u8>) {
        write_when_writable(&self.loop_handle, fd, bytes);
    }
}

/// SKWIR: writes `bytes` to `fd` from the event loop as the receiver reads
/// them. The pipe a receiver hands over blocks: written as it came, a payload
/// larger than the pipe holds (thousands of files copied, a picture) held the
/// event loop, and with it the window, until the receiver had read it all,
/// for good if it never did. Made non-blocking, a write takes what the pipe
/// holds and the loop waits for room. From Mandara's gpui (Apache-2.0).
pub(crate) fn write_when_writable<D: 'static>(
    loop_handle: &LoopHandle<'static, D>,
    fd: OwnedFd,
    bytes: Vec<u8>,
) {
    // SAFETY: `into_raw_fd` hands over the one owner of an open descriptor.
    let mut fd = unsafe { FileDescriptor::from_raw_fd(fd.into_raw_fd()) };
    if let Err(err) = fd.set_non_blocking(true) {
        log::error!("cannot make the data pipe non-blocking: {err:#}");
        return;
    }
    let mut written = 0;
    if let Err(err) = loop_handle.insert_source(
        calloop::generic::Generic::new(fd, calloop::Interest::WRITE, calloop::Mode::Level),
        move |_, fd, _| {
            // SAFETY: the descriptor is written to, never replaced.
            let fd = unsafe { fd.get_mut() };
            loop {
                if written == bytes.len() {
                    break Ok(PostAction::Remove);
                }
                match fd.write(&bytes[written..]) {
                    Ok(0) => break Ok(PostAction::Remove),
                    Ok(n) => written += n,
                    Err(err) if err.kind() == ErrorKind::Interrupted => {}
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        break Ok(PostAction::Continue);
                    }
                    Err(_) => break Ok(PostAction::Remove),
                }
            }
        },
    ) {
        log::error!("cannot send data through the pipe: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, time::Duration};

    fn pipe_holding(bytes: &[u8]) -> FileDescriptor {
        let mut pipe = Pipe::new().unwrap();
        pipe.write.write_all(bytes).unwrap();
        pipe.read
    }

    /// Text is taken before a picture of it (a spreadsheet offers both), a
    /// picture where it stands alone (a browser's, beside its HTML), and
    /// nothing gpui does not know.
    #[test]
    fn a_text_is_read_before_its_picture() {
        let offered = |types: &[&str]| types.iter().map(ToString::to_string).collect::<Vec<_>>();
        let cells = offered(&["image/png", "text/html", "text/plain;charset=utf-8"]);
        assert_eq!(item_type(&cells), Some((None, "text/plain;charset=utf-8")));
        let picture = offered(&["text/html", "image/bmp", "image/png"]);
        assert_eq!(
            item_type(&picture),
            Some((Some(ImageFormat::Png), "image/png"))
        );
        assert_eq!(item_type(&offered(&["text/html", "audio/ogg"])), None);
    }

    /// What a pipe brings is the text, its lines ended as Unix's, or the
    /// picture's bytes as they came; a text that is no UTF-8 is nothing.
    #[test]
    fn a_pipe_brings_the_text_or_the_picture() {
        let text = ItemRequest::Text(pipe_holding(b"one\r\ntwo")).read();
        assert_eq!(
            text,
            Ok(Some(ClipboardItem::new_string("one\r\ntwo".into()))),
            "its line ends as written"
        );
        assert_eq!(ItemRequest::Text(pipe_holding(b"\xff")).read(), Ok(None));
        let png = b"\x89PNG\r\n\x1a\nbytes";
        let picture = ItemRequest::Image(ImageFormat::Png, pipe_holding(png))
            .read()
            .unwrap();
        let Some([ClipboardEntry::Image(image)]) =
            picture.as_ref().map(|picture| picture.entries())
        else {
            panic!("a picture: {picture:?}");
        };
        assert_eq!(
            (image.format, &image.bytes[..]),
            (ImageFormat::Png, &png[..])
        );
    }

    /// An owner that never ends what it writes is given up on by the
    /// deadline: the text or the picture is unavailable, and a list of
    /// files is said unread, never taken for none.
    #[test]
    fn an_owner_that_never_ends_is_said_unread() {
        let soon = || std::time::Instant::now() + Duration::from_millis(100);
        let mut open = Pipe::new().unwrap();
        open.write.write_all(b"half a pic").unwrap();
        let began = std::time::Instant::now();
        assert_eq!(
            ItemRequest::Image(ImageFormat::Png, open.read).read_by(soon()),
            Err(gpui::ClipboardReadError::Unavailable)
        );
        assert!(began.elapsed() < Duration::from_secs(2));
        let mut list = Pipe::new().unwrap();
        list.write.write_all(b"file:///a").unwrap();
        let files = FilesRequest::Pipes {
            copied: None,
            uri_list: Some(list.read),
            kde_cut: None,
        }
        .read_by(soon());
        assert_eq!(
            files,
            Some(ClipboardFiles {
                unread: true,
                ..ClipboardFiles::default()
            })
        );
        drop((open.write, list.write));
    }

    /// A payload far larger than a pipe holds is written as the reader
    /// reads it, and a reader that reads nothing yet never holds the loop.
    #[test]
    fn a_large_payload_never_blocks_the_event_loop() {
        let payload: Vec<u8> = (0..2 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
        let mut event_loop = calloop::EventLoop::<()>::try_new().unwrap();
        let pipe = Pipe::new().unwrap();
        // SAFETY: the pipe's write end is owned and handed over here.
        let write = unsafe { OwnedFd::from_raw_fd(pipe.write.into_raw_fd()) };
        write_when_writable(&event_loop.handle(), write, payload.clone());

        // Nobody reads yet: the loop fills the pipe, then returns.
        for _ in 0..4 {
            event_loop
                .dispatch(Some(Duration::from_millis(10)), &mut ())
                .unwrap();
        }

        let mut read = pipe.read;
        read.set_non_blocking(true).unwrap();
        let mut received = Vec::with_capacity(payload.len());
        let mut chunk = [0u8; 16 * 1024];
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while received.len() < payload.len() {
            assert!(
                std::time::Instant::now() < deadline,
                "the payload never arrived"
            );
            event_loop
                .dispatch(Some(Duration::from_millis(10)), &mut ())
                .unwrap();
            loop {
                match read.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => received.extend_from_slice(&chunk[..n]),
                    Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                    Err(err) => panic!("read failed: {err}"),
                }
            }
        }
        assert_eq!(received, payload);
        // Done, the writer closed its end: the reader sees the end.
        event_loop
            .dispatch(Some(Duration::from_millis(10)), &mut ())
            .unwrap();
        assert_eq!(read.read(&mut chunk).unwrap(), 0);
    }
}
