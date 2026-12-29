//! Pandoc, when installed, reads text documents skwir does not (RTF), or
//! all of them when asked (ADR-030). It runs in its own sandbox
//! (`--sandbox`: it reads the file it is named and nothing else, and
//! fetches nothing), and in the converters' where the system has one; a
//! Pandoc too old for its own runs only in the system's (ADR-039). It
//! writes HTML, which the reading mode reads like any page; the pictures
//! it extracts are kept in the cache, so they can be shown when scrolled
//! to, after its folder is gone.
use skwir_core::CancelToken;
use skwir_core::inspection::Picture;
use skwir_platform::inspection::{self, limits};
use skwir_platform::{rich_preview, sandbox};
use std::path::Path;

pub(crate) use skwir_platform::pandoc::Pandoc;

/// Where a picture Pandoc extracted is, under the folder it wrote in.
const MEDIA: &str = "media";

/// What the reading mode asks of Pandoc.
pub(crate) trait ToHtml {
    /// Pandoc run as `run` is set (isolated or not), in its own sandbox
    /// when it has one.
    #[cfg(test)]
    fn run_in(
        &self,
        run: sandbox::Untrusted,
        format: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<()>;

    /// `source` converted to HTML in `work`, read within `bounds`'
    /// `text_input`: the page, and whether it was cut.
    fn convert(
        &self,
        source: &Path,
        format: &str,
        work: &Path,
        bounds: limits::Bounds,
        cancel: &CancelToken,
    ) -> anyhow::Result<(String, bool)>;
}

/// `run`, Pandoc's as it is set: `run.input` read as `format`, written
/// as HTML in its working folder, its pictures under `media/`, both
/// named from that folder, so the page names them as `media/…` wherever
/// it ran.
fn to_html(mut run: sandbox::Untrusted, format: &str, cancel: &CancelToken) -> anyhow::Result<()> {
    run.command
        .args(["--from", format, "--to", "html5"])
        .arg(format!("--extract-media={MEDIA}"))
        .args(["--output", "document.html"])
        .arg(&run.input);
    skwir_platform::process::run(
        &mut run.command,
        cancel,
        skwir_platform::preview::CONVERT_TIMEOUT,
    )?;
    Ok(())
}

impl ToHtml for Pandoc {
    #[cfg(test)]
    fn run_in(
        &self,
        run: sandbox::Untrusted,
        format: &str,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        to_html(self.within(run), format, cancel)
    }

    fn convert(
        &self,
        source: &Path,
        format: &str,
        work: &Path,
        bounds: limits::Bounds,
        cancel: &CancelToken,
    ) -> anyhow::Result<(String, bool)> {
        let most = bounds.text_input();
        to_html(self.untrusted(source, work)?, format, cancel)?;
        let bytes = inspection::read(&work.join("document.html"), 0, most + 1, cancel)?;
        let cut = bytes.len() > most;
        let bytes = &bytes[..bytes.len().min(most)];
        Ok((String::from_utf8_lossy(bytes).into_owned(), cut))
    }
}

/// The name a picture Pandoc wrote has, from where its page says it is
/// (`media/…`, from its working folder): within its pictures' folder, or
/// none.
pub(crate) fn media_name(src: &str) -> Option<String> {
    let name = crate::package::normalize(src)?;
    name.starts_with(&format!("{MEDIA}/")).then_some(name)
}

/// The pictures of a page Pandoc wrote in `work`: each named for later,
/// handed to `keep` to be read again by its name once `work` is gone.
pub(crate) struct Media<'a, K: FnMut(&str, &[u8])> {
    pub work: &'a Path,
    pub keep: K,
    pub cancel: &'a CancelToken,
}

impl<K: FnMut(&str, &[u8])> rich_preview::Resources for Media<'_, K> {
    fn picture(&mut self, src: &str) -> Option<Picture> {
        let name = media_name(src)?;
        let file = self.work.join(&name);
        let refusal = inspection::image_too_large(limits::BINARY_INPUT);
        let bytes =
            inspection::read_bounded(&file, limits::BINARY_INPUT, refusal, self.cancel).ok()?;
        let (width, height) = inspection::picture_size(&bytes)?;
        (self.keep)(&name, &bytes);
        Some(Picture::Later {
            key: name,
            width,
            height,
        })
    }
}

/// The pictures of a page Pandoc wrote before, by the sizes kept of them:
/// a page shown again from its kept HTML reads no picture.
pub(crate) struct Sized<'a>(pub &'a std::collections::HashMap<String, (u32, u32)>);

impl rich_preview::Resources for Sized<'_> {
    fn picture(&mut self, src: &str) -> Option<Picture> {
        let name = media_name(src)?;
        let &(width, height) = self.0.get(&name)?;
        Some(Picture::Later {
            key: name,
            width,
            height,
        })
    }
}

/// Each file Pandoc extracted into `work`'s pictures' folder, by the name
/// its page gives it.
pub(crate) fn extracted(work: &Path) -> Vec<(String, std::path::PathBuf)> {
    let mut found = Vec::new();
    let mut folders = vec![work.join(MEDIA)];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if let Some(name) = path
                .strip_prefix(work)
                .ok()
                .and_then(|relative| relative.to_str())
                .and_then(media_name)
            {
                found.push((name, path));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_only_those_pandoc_extracted() {
        assert_eq!(
            media_name("media/media/rId11.png").as_deref(),
            Some("media/media/rId11.png")
        );
        assert_eq!(media_name("media/../document.html"), None);
        assert_eq!(media_name("../etc/passwd"), None);
        assert_eq!(media_name("/etc/passwd"), None);
        assert_eq!(media_name("document.html"), None);
        assert_eq!(media_name("https://example.invalid/a.png"), None);
        assert_eq!(media_name("file:///media/a.png"), None);
    }

    /// Pandoc as it runs where the system isolates nothing (Windows, a
    /// Linux without bubblewrap): in its own sandbox alone. Needs Pandoc,
    /// which the dev shell has.
    #[test]
    #[ignore = "runs Pandoc"]
    fn without_the_systems_sandbox_pandoc_keeps_to_its_own() {
        let pandoc = Pandoc::find().expect("Pandoc installed");
        assert!(pandoc.sandboxes(), "a Pandoc of 2.15 or later");
        let dir = tempfile::tempdir().unwrap();
        let rtf = dir.path().join("a note [draft] été.rtf");
        std::fs::write(&rtf, br"{\rtf1\ansi{\b Bold} text\par}").unwrap();
        let work = tempfile::tempdir().unwrap();
        let run = sandbox::plain(&pandoc.path, &rtf, work.path());
        pandoc.run_in(run, "rtf", &CancelToken::new()).unwrap();
        let html = std::fs::read_to_string(work.path().join("document.html")).unwrap();
        assert!(html.contains("<strong>Bold</strong>"), "{html}");
    }
}
