//! `ImageMagick`, when installed, draws the pictures nothing else draws
//! (ADR-031): the last resort for thumbnails, and for the preview of a
//! picture skwir does not decode. It runs only isolated
//! (`crate::sandbox`), under a policy written for each run: it reads the
//! one format named and writes PAM, runs no other program, and holds
//! bounded memory, on one thread.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use skwir_core::CancelToken;
use skwir_core::thumbs::Image;

use crate::inspection::limits;
use crate::{process, sandbox};

/// Formats never asked for, whatever a file's type says: they read more
/// than the file's pixels. `PostScript` and PDF are programs run by
/// Ghostscript; drawings and scripts read other files; text and web pages
/// are typeset; video goes through another program; the rest read the
/// network, the screen, or what their name says.
pub const REFUSED: &[&str] = &[
    "AI",
    "EPDF",
    "EPI",
    "EPS",
    "EPS2",
    "EPS3",
    "EPSF",
    "EPSI",
    "EPT",
    "EPT2",
    "EPT3",
    "PCL",
    "PDF",
    "PDFA",
    "POCKETMOD",
    "PS",
    "PS2",
    "PS3",
    "XPS",
    "MSL",
    "MVG",
    "MSVG",
    "RSVG",
    "SVG",
    "SVGZ",
    "CAPTION",
    "FTXT",
    "HTM",
    "HTML",
    "LABEL",
    "PANGO",
    "SHTML",
    "TEXT",
    "TXT",
    "3G2",
    "3GP",
    "APNG",
    "AVI",
    "FLV",
    "M2V",
    "M4V",
    "MKV",
    "MOV",
    "MP4",
    "MPEG",
    "MPG",
    "VID",
    "WEBM",
    "WMV",
    "FILE",
    "FTP",
    "HTTP",
    "HTTPS",
    "INLINE",
    "SCREENSHOT",
    "STEGANO",
    "TILE",
    "URL",
    "X",
];

/// At most this many run at once, whatever the number of workers: each
/// holds a picture's pixels in floating point, about 200 MB for 12
/// megapixels.
pub const RUNNING: usize = 2;

/// How long one may take, decoding a large raw file included.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What a run writes, inside the sandbox.
const OUTPUT: &str = "picture.pam";

/// What a run converting a picture writes, inside the sandbox.
const CONVERTED: &str = "converted.png";

/// What a writing run writes, in the format it was asked.
const WRITTEN: &str = "written";

/// How long converting one may take: a camera's raw file of a hundred
/// megapixels, decoded whole on one thread of a slow machine.
const CONVERTING: Duration = Duration::from_mins(10);

/// The installed `ImageMagick` and the formats it reads.
#[derive(Clone, Debug)]
pub struct Magick {
    path: PathBuf,
    /// Readable formats, by `ImageMagick`'s own names (`HEIC`, `CR2`).
    formats: Arc<HashSet<String>>,
    /// Writable formats, by its own names (`AVIF`, `JXL`).
    writable: Arc<HashSet<String>>,
    /// The module of each format that is another's (`AVIF` is `HEIC`'s,
    /// a camera's raw `DNG`'s, `PAM` `PNM`'s), from its `-list coder`:
    /// since 7.1.2-38 its policy holds a format to its module's coder
    /// rules too, so the policy names both.
    modules: Arc<HashMap<String, String>>,
}

impl Magick {
    /// `ImageMagick` 7's `magick`, else `ImageMagick` 6's `convert` when it
    /// says it is `ImageMagick`, if it can run isolated and reads the policy
    /// it is given. Runs it two or three times: call on a worker, once.
    pub fn find() -> Option<Magick> {
        if !sandbox::available() {
            return None;
        }
        let path = ["magick", "convert"].into_iter().find_map(|name| {
            let path = process::required(name).ok()?;
            let version = ask(crate::process::command(&path).arg("-version"))?;
            version.contains("ImageMagick").then_some(path)
        })?;
        let listing = ask(crate::process::command(&path).args(["-list", "format"]))?;
        let coders = ask(crate::process::command(&path).args(["-list", "coder"]));
        let magick = Magick::listing(path, &listing).with_coders(coders.as_deref().unwrap_or(""));
        if magick.reads_its_policy() {
            Some(magick)
        } else {
            tracing::debug!("ImageMagick ignores the policy it is given: not used");
            None
        }
    }

    /// [`Magick::find`], its answer kept in `kept` (skwir's cache) by the
    /// programs' paths, sizes and modification times: a start asks
    /// nothing of an `ImageMagick` that did not change, where each ran it
    /// three times and bubblewrap once. Call on a worker.
    pub fn find_kept(kept: Option<&skwir_core::cache::CacheSlot>) -> Option<Magick> {
        const KEY: &[u8] = b"imagemagick.3";
        let stamp = installed_stamp();
        if let Some(text) = kept
            .and_then(|slot| slot.ours().get(KEY))
            .and_then(|bytes| String::from_utf8(bytes).ok())
        {
            let mut lines = text.splitn(5, '\n');
            if lines.next() == Some(stamp.as_str()) {
                let set = |line: &str| Arc::new(line.split(' ').map(str::to_owned).collect());
                return match (lines.next(), lines.next(), lines.next(), lines.next()) {
                    (Some(path), Some(formats), Some(writable), Some(modules))
                        if !path.is_empty() =>
                    {
                        Some(Magick {
                            path: PathBuf::from(path),
                            formats: set(formats),
                            writable: set(writable),
                            modules: Arc::new(
                                modules
                                    .split(' ')
                                    .filter_map(|pair| pair.split_once('='))
                                    .map(|(format, module)| (format.to_owned(), module.to_owned()))
                                    .collect(),
                            ),
                        })
                    }
                    _ => None,
                };
            }
        }
        let found = Magick::find();
        let record = match &found {
            Some(magick) => magick.path.to_str().map(|path| {
                let sorted = |set: &HashSet<String>| {
                    let mut names: Vec<&str> = set.iter().map(String::as_str).collect();
                    names.sort_unstable();
                    names.join(" ")
                };
                let mut modules: Vec<String> = magick
                    .modules
                    .iter()
                    .map(|(format, module)| format!("{format}={module}"))
                    .collect();
                modules.sort_unstable();
                format!(
                    "{stamp}\n{path}\n{}\n{}\n{}",
                    sorted(&magick.formats),
                    sorted(&magick.writable),
                    modules.join(" ")
                )
            }),
            None => Some(format!("{stamp}\n\n\n\n")),
        };
        if let (Some(slot), Some(record)) = (kept, record)
            && let Err(error) = slot.ours().put(KEY, record.as_bytes())
        {
            tracing::debug!("ImageMagick's probe not kept: {error:#}");
        }
        found
    }

    /// `path`, reading what its `-list format` said.
    pub fn listing(path: PathBuf, listing: &str) -> Magick {
        Magick {
            path,
            formats: Arc::new(with_mode(listing, 0, b'r')),
            writable: Arc::new(with_mode(listing, 1, b'w')),
            modules: Arc::default(),
        }
    }

    /// It, knowing each format's module from what its `-list coder` said.
    #[must_use]
    pub fn with_coders(mut self, listing: &str) -> Magick {
        self.modules = Arc::new(modules(listing));
        self
    }

    /// The policy's lines letting a run read the coder `read` and write the
    /// coder `write`, each with its module where it is another's: one line a
    /// name, as the last line naming a coder is the one that counts (`PFM`
    /// read and `PAM` written are both `PNM`'s, which is read and written).
    fn coders(&self, read: &str, write: &str) -> String {
        let with_module = |format: &str| {
            let module = self.modules.get(format).cloned();
            [Some(format.to_owned()), module].into_iter().flatten()
        };
        let mut rights: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for name in with_module(read) {
            rights.entry(name).or_default().push("read");
        }
        for name in with_module(write) {
            rights.entry(name).or_default().push("write");
        }
        let lines: Vec<String> = rights
            .into_iter()
            .map(|(name, rights)| {
                let rights = rights.join("|");
                format!(r#"  <policy domain="coder" rights="{rights}" pattern="{name}"/>"#)
            })
            .collect();
        lines.join("\n")
    }

    /// The private folder made ready for a run reading `format`: its
    /// policy, and the folder `ImageMagick` keeps pixels in beyond its
    /// memory. Returns the policy's path.
    fn prepare(&self, work: &Path, format: &str) -> anyhow::Result<PathBuf> {
        prepare_with(work, &self.policy_for(format))
    }

    /// The security policy of a run reading `format`.
    fn policy_for(&self, format: &str) -> String {
        let coders = self.coders(format, "PAM");
        format!(
            r#"<policymap>
  <policy domain="resource" name="memory" value="256MiB"/>
  <policy domain="resource" name="map" value="512MiB"/>
  <policy domain="resource" name="disk" value="1GiB"/>
  <policy domain="resource" name="thread" value="1"/>
  <policy domain="resource" name="time" value="30"/>
  <policy domain="delegate" rights="none" pattern="*"/>
  <policy domain="path" rights="none" pattern="@*"/>
  <policy domain="coder" rights="none" pattern="*"/>
{coders}
</policymap>
"#
        )
    }

    /// The security policy of a run converting a picture of `format`
    /// (ADR-179, 5): as [`Magick::policy_for`]'s, but writing PNG alone,
    /// and room for a whole picture of a hundred megapixels at 16 bits a
    /// sample, kept on disk past its memory, for as long as
    /// [`CONVERTING`].
    fn converting_policy(&self, format: &str) -> String {
        self.coders_policy(format, "PNG")
    }

    /// A converting run's policy: `read` read, `write` written, nothing
    /// else.
    fn coders_policy(&self, read: &str, write: &str) -> String {
        let seconds = CONVERTING.as_secs();
        let coders = self.coders(read, write);
        format!(
            r#"<policymap>
  <policy domain="resource" name="memory" value="1GiB"/>
  <policy domain="resource" name="map" value="2GiB"/>
  <policy domain="resource" name="disk" value="8GiB"/>
  <policy domain="resource" name="thread" value="1"/>
  <policy domain="resource" name="time" value="{seconds}"/>
  <policy domain="delegate" rights="none" pattern="*"/>
  <policy domain="path" rights="none" pattern="@*"/>
  <policy domain="coder" rights="none" pattern="*"/>
{coders}
</policymap>
"#
        )
    }

    /// Whether it writes `format`, by its own name (`AVIF`).
    pub fn writes(&self, format: &str) -> bool {
        self.writable.contains(format)
    }

    /// The PNG `png` (Skwir's engine's, the picture upright, its profile
    /// and metadata in it) written by it as `format` (`AVIF`, `HEIC`,
    /// `JXL`) at `quality`, in `work`, a private folder: isolated, under a
    /// policy that reads PNG and writes that format alone. The picture
    /// written, or `None` when cancelled.
    ///
    /// # Errors
    /// Where it does not write the format, or wrote nothing.
    pub fn written(
        &self,
        png: &Path,
        format: &str,
        quality: u8,
        work: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<PathBuf>> {
        anyhow::ensure!(
            self.writes(format),
            "ImageMagick does not write {format} here"
        );
        let Some(_turn) = TURNS.take(cancel) else {
            return Ok(None);
        };
        prepare_with(work, &self.coders_policy("PNG", format))?;
        let mut run = sandbox::command(&self.path, png, work)?;
        let (Some(input), Some(folder)) = (run.input.to_str(), run.work.to_str()) else {
            anyhow::bail!("the picture's path inside the sandbox is not text");
        };
        let arguments = [
            format!("PNG:{input}"),
            "-quality".to_owned(),
            quality.to_string(),
            format!("{format}:{folder}/{WRITTEN}"),
        ];
        run.command.envs(environment(&run.work)).args(arguments);
        let result = process::run(&mut run.command, cancel, CONVERTING);
        if cancel.is_cancelled() {
            return Ok(None);
        }
        result?;
        let written = work.join(WRITTEN);
        anyhow::ensure!(
            std::fs::symlink_metadata(&written)?.is_file(),
            "ImageMagick wrote no picture"
        );
        Ok(Some(written))
    }

    /// Whether it draws files of type `mime`: a picture of a type skwir
    /// does not decode itself (`thumb_providers::decodes`; a raw file, which
    /// skwir reads where it carries a JPEG, asked after skwir's decoder),
    /// in a format it reads.
    pub fn draws(&self, mime: &str) -> bool {
        !crate::thumb_providers::decodes(mime) && self.format(mime, None).is_some()
    }

    /// The format to read a file of type `mime` as: the first of the
    /// extensions the MIME database names the type by (`path`'s own first,
    /// when it is one of them) that `ImageMagick` reads and is not refused.
    /// Whether Skwir shows the type itself is not asked (`draws`): Convert
    /// To has it read a HEIC, which Skwir's engine converts not, whatever
    /// draws it.
    pub fn format(&self, mime: &str, path: Option<&Path>) -> Option<String> {
        if !mime.starts_with("image/") {
            return None;
        }
        let extensions = crate::mime::extensions(&crate::mime::Mime(mime.to_owned()));
        let own = path
            .map(crate::inspection::extension)
            .filter(|own| extensions.contains(own));
        own.into_iter()
            .chain(extensions)
            .map(|extension| extension.to_ascii_uppercase())
            .find(|format| {
                format.chars().all(|c| c.is_ascii_alphanumeric())
                    && self.formats.contains(format)
                    && !REFUSED.contains(&format.as_str())
            })
    }

    /// The picture at `path`, of type `mime`, at most `pixels` on its
    /// longer side. `None` when cancelled, waiting its turn or running.
    pub fn draw(
        &self,
        path: &Path,
        mime: &str,
        pixels: u32,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        let format = self.readable(path, mime)?;
        let Some(turn) = TURNS.take(cancel) else {
            return Ok(None);
        };
        self.run(turn, path, &format, pixels, cancel)
    }

    /// The thumbnail of the picture at `path`, as [`draw`] would draw it,
    /// but never waiting for a turn: with none free it answers
    /// [`skwir_core::thumbs::Busy`], and the thumbnails take it again once
    /// one is, their worker going on with other files meanwhile.
    ///
    /// [`draw`]: Magick::draw
    pub fn thumbnail(
        &self,
        path: &Path,
        mime: &str,
        pixels: u32,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        let format = self.readable(path, mime)?;
        let Some(turn) = TURNS.try_take() else {
            return Err(skwir_core::thumbs::Busy::new(|then| TURNS.when_free(then)).into());
        };
        self.run(turn, path, &format, pixels, cancel)
    }

    /// The picture at `path`, of type `mime`, written whole as a PNG in
    /// `work` (a folder of its own, which the caller removes) to be
    /// converted by Skwir's engine (ADR-179, 5): its first frame (a GIMP
    /// image's layers flattened), upright, at its own depth, its colour
    /// profile, EXIF and XMP kept. Waits for a turn; `None` when
    /// cancelled meanwhile or while it runs.
    pub fn converted(
        &self,
        path: &Path,
        mime: &str,
        work: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<PathBuf>> {
        let format = self.readable(path, mime)?;
        let Some(_turn) = TURNS.take(cancel) else {
            return Ok(None);
        };
        prepare_with(work, &self.converting_policy(&format))?;
        let mut run = sandbox::command(&self.path, path, work)?;
        let (Some(input), Some(folder)) = (run.input.to_str(), run.work.to_str()) else {
            anyhow::bail!("the picture's path inside the sandbox is not text");
        };
        let mut arguments = first_frame(&format, input);
        arguments.push("-auto-orient".to_owned());
        arguments.push(format!("PNG:{folder}/{CONVERTED}"));
        run.command.envs(environment(&run.work)).args(arguments);
        let result = process::run(&mut run.command, cancel, CONVERTING);
        if cancel.is_cancelled() {
            return Ok(None);
        }
        result?;
        // What it wrote, itself: never a link it could have left there to
        // a file the next helper, given it, would read.
        let written = work.join(CONVERTED);
        anyhow::ensure!(
            std::fs::symlink_metadata(&written)?.is_file(),
            "ImageMagick wrote no picture"
        );
        Ok(Some(written))
    }

    /// The format `ImageMagick` reads the regular file at `path` as.
    fn readable(&self, path: &Path, mime: &str) -> anyhow::Result<String> {
        let format = self
            .format(mime, Some(path))
            .context("ImageMagick does not read this picture")?;
        crate::thumb_providers::ensure_file(path)?;
        Ok(format)
    }

    fn run(
        &self,
        _turn: process::Turn<'_>,
        path: &Path,
        format: &str,
        pixels: u32,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        let work = crate::file::memory_dir("skwir-work-")?;
        self.prepare(work.path(), format)?;
        let mut run = sandbox::command(&self.path, path, work.path())?;
        let (Some(input), Some(folder)) = (run.input.to_str(), run.work.to_str()) else {
            anyhow::bail!("the picture's path inside the sandbox is not text");
        };
        let arguments = arguments(format, input, folder, pixels);
        run.command.envs(environment(&run.work)).args(arguments);
        let result = process::run(&mut run.command, cancel, TIMEOUT);
        if cancel.is_cancelled() {
            return Ok(None);
        }
        result?;
        crate::thumb_providers::drawn(&work.path().join(OUTPUT), pixels).map(Some)
    }

    /// Whether `ImageMagick` reads the policy it is pointed at: a build that
    /// did not would read any format it was handed.
    fn reads_its_policy(&self) -> bool {
        let check = || -> anyhow::Result<bool> {
            let work = tempfile::tempdir()?;
            let policy = self.prepare(work.path(), "PAM")?;
            let mut run = sandbox::command(&self.path, &policy, work.path())?;
            let expected = run.work.join("policy").join("policy.xml");
            let listed = process::run(
                run.command
                    .envs(environment(&run.work))
                    .args(["-list", "policy"]),
                &CancelToken::new(),
                limits::HELPER_TIMEOUT,
            )?;
            Ok(String::from_utf8_lossy(&listed).contains(&*expected.to_string_lossy()))
        };
        check().unwrap_or_else(|error| {
            tracing::debug!("ImageMagick's policy check failed: {error:#}");
            false
        })
    }
}

/// Which `ImageMagick` programs are installed, and bubblewrap, each by its
/// path, size and modification time: what its probe is kept by.
fn installed_stamp() -> String {
    // Bubblewrap too: it isolates every run.
    ["magick", "convert", "bwrap"]
        .into_iter()
        .map(|name| {
            process::required(name)
                .ok()
                .and_then(|path| {
                    let meta = std::fs::metadata(&path).ok()?;
                    let changed = meta
                        .modified()
                        .ok()?
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()?;
                    Some(format!(
                        "{}:{}:{}",
                        path.display(),
                        meta.len(),
                        changed.as_nanos()
                    ))
                })
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// What a program said, run outside the sandbox: it reads no file of
/// anyone's.
fn ask(command: &mut Command) -> Option<String> {
    let said = process::run(command, &CancelToken::new(), limits::HELPER_TIMEOUT).ok()?;
    Some(String::from_utf8_lossy(&said).into_owned())
}

/// The formats a `-list format` listing says can be read (`at` 0, `mode`
/// `r`) or written (1, `w`): lines of a name (marked `*` when read from
/// memory), a mode (`rw+`, `r--`) and a description, among headers and
/// descriptions running onto more lines.
fn with_mode(listing: &str, at: usize, mode_letter: u8) -> HashSet<String> {
    listing
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?.trim_end_matches('*');
            let mode = words.next()?.as_bytes();
            let is_mode = mode.len() == 3
                && matches!(mode[0], b'r' | b'-')
                && matches!(mode[1], b'w' | b'-')
                && matches!(mode[2], b'+' | b'-');
            (is_mode && mode[at] == mode_letter && !name.is_empty())
                .then(|| name.to_ascii_uppercase())
        })
        .collect()
}

/// Each format's module where it is another's, from a `-list coder`
/// listing: lines of a format and its module (`AVIF HEIC`) under a header,
/// both in capitals.
fn modules(listing: &str) -> HashMap<String, String> {
    listing
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (format, module) = (words.next()?, words.next()?);
            let named = |word: &str| {
                !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            };
            (words.next().is_none()
                && named(format)
                && named(module)
                && format != "Magick"
                && format != module)
                .then(|| (format.to_ascii_uppercase(), module.to_ascii_uppercase()))
        })
        .collect()
}

/// The private folder made ready for a run under `policy`, and the folder
/// `ImageMagick` keeps pixels in beyond its memory. Returns the policy's
/// path.
fn prepare_with(work: &Path, policy: &str) -> anyhow::Result<PathBuf> {
    let folder = work.join("policy");
    std::fs::create_dir(&folder)?;
    std::fs::create_dir(work.join("tmp"))?;
    let path = folder.join("policy.xml");
    std::fs::write(&path, policy)?;
    Ok(path)
}

/// Where `ImageMagick` finds the policy, and keeps what does not fit in
/// memory: in the private folder, `work` as the run sees it.
fn environment(work: &Path) -> [(&'static str, PathBuf); 2] {
    [
        ("MAGICK_CONFIGURE_PATH", work.join("policy")),
        ("MAGICK_TEMPORARY_PATH", work.join("tmp")),
    ]
}

/// The arguments that draw `inside`, read as `format`: its first frame
/// (a GIMP image's layers flattened, as they are its frames), upright, in
/// sRGB, shrunk by averaging to at most `pixels`, as 8-bit PAM, written
/// in `work` as the run sees it.
fn arguments(format: &str, inside: &str, work: &str, pixels: u32) -> Vec<String> {
    let mut arguments = first_frame(format, inside);
    arguments.extend(["-auto-orient", "-colorspace", "sRGB", "-scale"].map(String::from));
    arguments.push(format!("{pixels}x{pixels}>"));
    arguments.extend(["-depth", "8"].map(String::from));
    arguments.push(format!("PAM:{work}/{OUTPUT}"));
    arguments
}

/// The arguments that read `inside` as `format`: its first frame, or a
/// GIMP image's layers flattened, as they are its frames.
fn first_frame(format: &str, inside: &str) -> Vec<String> {
    if format == "XCF" {
        let flattened = ["-background", "none", "-layers", "flatten"].map(String::from);
        std::iter::once(format!("{format}:{inside}"))
            .chain(flattened)
            .collect()
    } else {
        vec![format!("{format}:{inside}[0]")]
    }
}

/// The turns to run `ImageMagick`: at most `RUNNING` at once.
static TURNS: process::Turns = process::Turns::new(RUNNING);

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "   Format  Mode  Description
-------------------------------------------------------------------------------
      ARW  r--   Sony Alpha Raw Format (0.22.1-Release)
     AVIF  rw+   AV1 Image File Format (1.23.5)
     DJVU* r--   Deja vu
             DJVU 1.2 specification is available there and at
      EPS  rw-   Encapsulated PostScript
     HEIC  rw+   High Efficiency Image Format (1.23.5)
      ORA  ---   OpenRaster format
      ORF  r--   Olympus camera raw format (0.22.1-Release)
      PAM* rw+   Common 2-dimensional bitmap format
      PNG* rw-   Portable Network Graphics (libpng 1.6.58)
      SVG  rw+   Scalable Vector Graphics (RSVG 2.62.3)
      XCF* r--   GIMP image
";

    #[test]
    fn the_listing_says_what_it_reads() {
        let formats = with_mode(LISTING, 0, b'r');
        for format in [
            "ARW", "AVIF", "DJVU", "EPS", "HEIC", "ORF", "PAM", "PNG", "SVG", "XCF",
        ] {
            assert!(formats.contains(format), "{format}");
        }
        assert!(!formats.contains("ORA"), "listed, not readable");
        assert!(!formats.contains("FORMAT") && !formats.contains("DJVU 1.2"));
        assert_eq!(formats.len(), 10);
        let writable = with_mode(LISTING, 1, b'w');
        assert!(
            writable.contains("PNG") && !writable.contains("XCF"),
            "{writable:?}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_picture_is_read_as_the_format_its_type_names() {
        let magick = Magick::listing(PathBuf::from("/x/magick"), LISTING);
        assert_eq!(magick.format("image/avif", None).as_deref(), Some("AVIF"));
        assert_eq!(
            magick
                .format("image/heif", Some(Path::new("/p/IMG_1.HEIC")))
                .as_deref(),
            Some("HEIC")
        );
        assert_eq!(
            magick.format("image/x-olympus-orf", None).as_deref(),
            Some("ORF")
        );
        assert!(
            magick.draws("image/x-sony-arw"),
            "asked after skwir's decoder, for one that carries no JPEG (ADR-148)"
        );
        assert!(magick.draws("image/x-xcf"));
        assert!(
            magick.format("image/png", None).is_some()
                && magick.format("image/svg+xml", None).is_none(),
            "read, though skwir draws it, but what is refused"
        );
        assert!(!magick.draws("image/png"), "skwir decodes it");
        assert!(!magick.draws("image/svg+xml"), "skwir draws it");
        assert!(!magick.draws("image/x-eps"), "PostScript is refused");
        assert!(!magick.draws("image/jxl"), "this one does not read it");
        assert!(!magick.draws("application/pdf"), "not a picture");
    }

    #[test]
    fn a_run_reads_one_format_and_writes_pam_on_one_thread() {
        // As 7.1.2-38 says it, each format of another's module beside it.
        let coders = "Path: [built-in]\n\nMagick          Coder\n\
            -------------------------------------------------------------------------------\n\
            ARW             DNG\nAVIF            HEIC\nPAM             PNM\n";
        let magick = Magick::listing(PathBuf::from("/x/magick"), LISTING).with_coders(coders);
        assert_eq!(magick.modules.get("AVIF").map(String::as_str), Some("HEIC"));
        assert_eq!(magick.modules.len(), 3, "{:?}", magick.modules);
        let policy = magick.policy_for("AVIF");
        assert!(policy.contains(r#"<policy domain="coder" rights="none" pattern="*"/>"#));
        assert!(policy.contains(r#"rights="read" pattern="AVIF""#));
        assert!(policy.contains(r#"rights="read" pattern="HEIC""#));
        assert!(policy.contains(r#"rights="write" pattern="PAM""#));
        assert!(policy.contains(r#"rights="write" pattern="PNM""#));
        let png = magick.policy_for("PNG");
        assert!(!png.contains("HEIC") && !png.contains("DNG"), "{png}");
        // What is read and what is written of one module: it does both, by
        // one line, as only the last naming it counts.
        let magick =
            magick.with_coders("PAM             PNM\nPFM             PNM\nJNG             PNG\n");
        let floats = magick.policy_for("PFM");
        assert!(
            floats.contains(r#"rights="read" pattern="PFM""#),
            "{floats}"
        );
        assert!(floats.contains(r#"rights="write" pattern="PAM""#));
        assert!(floats.contains(r#"rights="read|write" pattern="PNM""#));
        assert_eq!(floats.matches(r#"pattern="PNM""#).count(), 1);
        let jng = magick.converting_policy("JNG");
        assert!(
            jng.contains(r#"rights="read|write" pattern="PNG""#),
            "{jng}"
        );
        let magick = magick.with_coders(coders);
        let written = magick.coders_policy("PNG", "AVIF");
        assert!(written.contains(r#"rights="write" pattern="HEIC""#));
        assert!(!written.contains(r#"rights="read" pattern="HEIC""#));
        assert!(policy.contains(r#"<policy domain="delegate" rights="none" pattern="*"/>"#));
        assert!(policy.contains(r#"name="thread" value="1""#));
        assert_eq!(
            arguments("AVIF", "/input/document.avif", "/work", 256),
            [
                "AVIF:/input/document.avif[0]",
                "-auto-orient",
                "-colorspace",
                "sRGB",
                "-scale",
                "256x256>",
                "-depth",
                "8",
                "PAM:/work/picture.pam"
            ]
        );
        assert_eq!(
            arguments("XCF", "/input/document.xcf", "/work", 64)[..4],
            ["XCF:/input/document.xcf", "-background", "none", "-layers"]
        );
    }

    #[test]
    fn a_turn_waits_for_one_to_end_and_gives_way_when_cancelled() {
        let cancel = CancelToken::new();
        let taken: Vec<_> = (0..RUNNING)
            .map(|_| TURNS.take(&cancel).expect("free"))
            .collect();
        let waiting = CancelToken::new();
        let waiter = {
            let waiting = waiting.clone();
            std::thread::spawn(move || TURNS.take(&waiting).is_some())
        };
        std::thread::sleep(Duration::from_millis(120));
        waiting.cancel();
        assert!(!waiter.join().unwrap(), "a cancelled wait takes no turn");
        // A thumbnail takes none without waiting, and is told when one is
        // given back.
        assert!(TURNS.try_take().is_none());
        let (told, free) = std::sync::mpsc::channel();
        TURNS.when_free(Box::new(move || told.send(()).unwrap()));
        assert!(free.try_recv().is_err(), "not while all are taken");
        drop(taken);
        assert!(free.try_recv().is_ok(), "told as one is given back");
        assert!(TURNS.try_take().is_some());
        assert!(TURNS.take(&cancel).is_some(), "turns come back");
    }

    /// `ImageMagick` and bubblewrap as installed: run by hand
    /// (`cargo nextest run -p skwir-platform --run-ignored only magick`).
    #[test]
    #[ignore = "needs ImageMagick with libheif, and bubblewrap"]
    fn magick_draws_an_avif_isolated_and_refuses_what_it_was_not_asked() {
        let magick = Magick::find().expect("ImageMagick, isolated");
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("made.png");
        image::RgbaImage::from_fn(300, 200, |x, _| {
            image::Rgba([(x % 256) as u8, 90, 200, 128])
        })
        .save(&png)
        .unwrap();
        // Written by ImageMagick itself, outside the sandbox: a test fixture.
        let avif = dir.path().join("a photo’s [name].avif");
        let made = Command::new(&magick.path)
            .arg(&png)
            .arg(format!("AVIF:{}", avif.display()))
            .status()
            .unwrap();
        assert!(made.success());
        let image = magick
            .draw(&avif, "image/avif", 128, &CancelToken::new())
            .unwrap()
            .expect("drawn");
        assert_eq!((image.width, image.height), (128, 85));
        let alpha = image.rgba[3];
        assert!((120..=136).contains(&alpha), "transparency kept: {alpha}");
        // Bytes that say something else are still read as the type said.
        let lying = dir.path().join("text.avif");
        std::fs::write(&lying, "not a picture").unwrap();
        assert!(
            magick
                .draw(&lying, "image/avif", 128, &CancelToken::new())
                .is_err()
        );
    }
}
