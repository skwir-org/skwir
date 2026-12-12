//! Where a download came from on Windows: the mark a browser, or Windows
//! itself, gives a downloaded file (the "mark of the web"), its
//! `Zone.Identifier` stream, an INI text of one section, `[ZoneTransfer]`:
//! `HostUrl`, the file's address, and `ReferrerUrl`, the page's. What Linux
//! and a Mac keep in attributes (`xdg.rs`, `finder.rs`), read with the
//! file's notes; this one only when Properties asks (a field, ADR-023), as
//! Explorer reads it: a stream opened for every file listed would cost an
//! open each, a share's a round trip each.

use skwir_core::entry::keys;

/// What a file's mark says of where it came from, each where it says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Marked {
    /// The file's own address (`HostUrl`).
    pub host: Option<String>,
    /// The page that led to it (`ReferrerUrl`).
    pub referrer: Option<String>,
}

/// What the stream's `bytes` say: in UTF-8 (or the code page's ASCII), or
/// UTF-16 after its mark. A value that names no address (`about:internet`,
/// what is written where the address was not kept) is none.
pub(crate) fn parse(bytes: &[u8]) -> Marked {
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    let mut marked = Marked::default();
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_section = section.trim().eq_ignore_ascii_case("ZoneTransfer");
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_section) else {
            continue;
        };
        let value = value.trim();
        let address = (!value.is_empty() && !value.starts_with("about:")).then(|| value.to_owned());
        match key.trim() {
            key if key.eq_ignore_ascii_case("HostUrl") => marked.host = address,
            key if key.eq_ignore_ascii_case("ReferrerUrl") => marked.referrer = address,
            _ => {}
        }
    }
    marked
}

/// What a file's mark says of `key` (`keys::ORIGIN`, `keys::REFERRER`).
pub(crate) fn value_of(marked: &Marked, key: &str) -> Option<String> {
    match key {
        keys::ORIGIN => marked.host.clone(),
        keys::REFERRER => marked.referrer.clone(),
        _ => None,
    }
}

/// The field: a file's mark, read when asked.
#[cfg(windows)]
pub(crate) struct Downloaded;

#[cfg(windows)]
impl skwir_core::fields::FieldProvider for Downloaded {
    fn id(&self) -> &'static str {
        "tags.zone"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::ORIGIN, keys::REFERRER]
    }

    fn label(&self, key: &str) -> Option<skwir_core::words::Words> {
        // Properties draws these as it draws them from attributes, with
        // their way back there; the words are for whatever else lists them.
        match key {
            keys::ORIGIN => Some(skwir_core::words!(
                tags_zone_origin = "Downloaded from",
                note = "A field's label on Windows: the web address a file was downloaded from, as the browser marked it."
            )),
            keys::REFERRER => Some(skwir_core::words!(
                tags_zone_referrer = "Found on",
                note = "A field's label on Windows: the web page that led to a file's download, as the browser marked it."
            )),
            _ => None,
        }
    }

    fn accepts(&self, key: &str, _name: &std::ffi::OsStr) -> bool {
        matches!(key, keys::ORIGIN | keys::REFERRER)
    }

    /// Read again whenever asked: the mark goes with Properties' Unblock,
    /// which leaves the file's times as they were.
    fn keeps(&self, _key: &str) -> bool {
        false
    }

    fn read(
        &self,
        key: &str,
        path: &std::path::Path,
        cancel: &skwir_core::CancelToken,
    ) -> anyhow::Result<Option<skwir_core::Value>> {
        Ok(self
            .read_keys(&[key], path, cancel)
            .pop()
            .transpose()?
            .flatten())
    }

    fn read_keys(
        &self,
        asked: &[&str],
        path: &std::path::Path,
        _cancel: &skwir_core::CancelToken,
    ) -> Vec<anyhow::Result<Option<skwir_core::Value>>> {
        /// A mark is a few lines; a stream past this is no mark.
        const LARGEST: u64 = 64 << 10;
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let marked =
            match skwir_core::fs::file::read_regular(std::path::Path::new(&stream), LARGEST) {
                Ok(bytes) => parse(&bytes),
                // No mark (not downloaded, or a drive that keeps no streams).
                Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound) => {
                    Marked::default()
                }
                Err(error) => {
                    return asked
                        .iter()
                        .map(|_| Err(std::io::Error::from(error.kind()).into()))
                        .collect();
                }
            };
        asked
            .iter()
            .map(|key| {
                Ok(value_of(&marked, key)
                    .map(|address| skwir_core::Value::Text(std::sync::Arc::from(address))))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mark as Edge and Chrome write it: the file's address and the
    /// page's; a mark that kept no address says none.
    #[test]
    fn a_marks_addresses_are_read_as_browsers_write_them() {
        let mark = b"[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://example.org/page?q=caf%C3%A9\r\nHostUrl=https://dl.example.org/l'\xC3\xA9t\xC3\xA9.zip\r\n";
        let marked = parse(mark);
        assert_eq!(
            marked.host.as_deref(),
            Some("https://dl.example.org/l'été.zip")
        );
        assert_eq!(
            marked.referrer.as_deref(),
            Some("https://example.org/page?q=caf%C3%A9")
        );
        assert_eq!(value_of(&marked, keys::ORIGIN), marked.host);
        assert_eq!(value_of(&marked, keys::REFERRER), marked.referrer);
        assert_eq!(value_of(&marked, keys::COMMENT), None);
        // Windows' own mark where the address is not kept.
        let bare = parse(b"[ZoneTransfer]\nZoneId=3\nHostUrl=about:internet\n");
        assert_eq!(bare, Marked::default());
        // In UTF-16, its mark first; another section's keys are not its.
        let wide: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "[Other]\r\nHostUrl=https://no.example\r\n[ZoneTransfer]\r\nhosturl = https://example.net/a b.pdf\r\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        assert_eq!(
            parse(&wide).host.as_deref(),
            Some("https://example.net/a b.pdf")
        );
        assert_eq!(parse(b"not a mark").host, None);
    }
}
