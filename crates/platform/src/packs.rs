//! Model packs (ADR-093 as amended 2026-12-08): a model is a folder
//! `skwir/models/<id>/` in the user's or the system's data folders, or in
//! what a package carries beside the program, holding `model.toml` (its
//! [`Manifest`]) and the files it names. Here they are found, verified,
//! removed and, with the `http` feature, fetched; what a pack is for is
//! its user's (the `semantic` plugin's static model, through
//! [`crate::embed`]). The core has no network layer: a plugin offers the
//! packs it needs and fetches one when the user asks (`fetch`), the one
//! download of a model.
//!
//! A pack in the user's data folder is the user's to remove; one the
//! system or a package put elsewhere is never removed by Skwir.
//!
//! A pack may be made from another, its original ([`Made`]): fewer columns
//! of its matrix, its values made int8 ([`shrink`]), the same bytes
//! wherever it is made. Such a pack is fetched from its own addresses, or
//! from its original's and made here ([`Source`]), and checked against its
//! own hashes either way.

pub mod safetensors;
mod shrink;

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use skwir_core::cancel::CancelToken;
use skwir_core::words;

pub use shrink::{LICENCE_FILE, NOTICE_FILE, licence_text, quantize, shrink};

/// The name of a pack's manifest in its folder.
pub const MANIFEST: &str = "model.toml";
/// The layout of the manifests this Skwir reads: one of another layout is
/// not found.
pub const LAYOUT: u32 = 1;

/// What `model.toml` says of a pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Its id, the name of its folder ([`check_id`]).
    pub id: String,
    /// Its name, as the settings show it.
    pub title: String,
    /// What it does: `text-embedding`.
    pub task: String,
    /// How its files are read: `static` (a token table and a matrix,
    /// [`Static`]).
    pub format: String,
    /// The length of the vectors it makes: a matrix of more columns is
    /// read for its first ones (a Matryoshka model's).
    pub dimension: usize,
    /// The languages it reads, as BCP 47 tags, or `multilingual`.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Its licence, as SPDX names it.
    pub licence: String,
    /// Where it comes from: the page of its authors.
    pub source: String,
    /// The layout of this manifest ([`LAYOUT`]).
    pub layout: u32,
    /// How a `static` pack's files are read.
    #[serde(default, rename = "static", skip_serializing_if = "Option::is_none")]
    pub static_model: Option<Static>,
    /// How it is made from its original, where it is one made smaller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
    /// Its files.
    pub files: Vec<File>,
}

/// How a pack is made from its original (the `[made]` table of its
/// manifest, [`shrink`]): the first columns of the original's matrix kept,
/// its values made int8, its tokenizer copied, the licence's text
/// ([`LICENCE_FILE`]) and a notice of what was changed ([`NOTICE_FILE`])
/// beside them. The pack's files are those four; its hashes are those of
/// what the original makes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    /// The columns of the original's matrix kept, its first ones: the
    /// pack's dimension.
    pub columns: usize,
    /// How the values are kept.
    pub values: Values,
    /// The original, as its authors offer it: each file with its address
    /// in a pack offered.
    pub from: Box<Manifest>,
}

/// How a pack made smaller keeps its matrix's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Values {
    /// A byte each, with one f32 scale a row ([`quantize`]).
    Int8,
}

/// How a `static` pack's files are read (model2vec's layout, and
/// sentence-transformers' static embeddings).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Static {
    /// The tokenizer (`tokenizer.json`), a path in the pack.
    pub tokenizer: String,
    /// The matrix, a safetensors file in the pack.
    pub matrix: String,
    /// The matrix's tensor in it (`embeddings`, `embedding.weight`).
    pub tensor: String,
    /// The tensor of the matrix's scales, one f32 a row, where its values
    /// are int8 (a pack made smaller, [`Made`]): a value is its integer
    /// times its row's scale. None for a matrix of f32.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scales: Option<String>,
    /// Whether vectors are made of unit length.
    #[serde(default)]
    pub normalize: bool,
}

/// A file of a pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Its path in the pack, its folders separated by `/`.
    pub path: String,
    /// Its size, in bytes.
    pub size: u64,
    /// Its SHA-256, in lowercase hexadecimal.
    pub sha256: String,
    /// Where it is fetched from, in a pack a plugin offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A pack found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    /// Its folder.
    pub dir: PathBuf,
    pub manifest: Manifest,
    /// Whose folder it is in: the user's alone are the user's to remove.
    pub place: Place,
}

/// Whose folder a pack is in ([`placed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The user's data folder ([`own_folder`]): fetched there, the user's
    /// to remove.
    Own,
    /// A data folder of the system's: put there by the system, a package
    /// or whoever looks after the computer.
    System,
    /// What a package carries beside the program.
    Carried,
}

impl Place {
    /// How it is told to agents and scripts: `own`, `system`, `package`.
    pub fn as_str(self) -> &'static str {
        match self {
            Place::Own => "own",
            Place::System => "system",
            Place::Carried => "package",
        }
    }
}

/// Whether `id` names a pack: lowercase letters, digits, `.`, `-` and `_`,
/// begun by a letter or a digit, 64 at most.
pub fn check_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

/// Whether `path` is a path within a pack: relative, its parts neither
/// empty, `.` nor `..`, no `\`.
fn check_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && !Path::new(path).is_absolute()
}

/// Whether `hash` is a SHA-256 in lowercase hexadecimal.
fn check_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The path `path` of a pack (its folders separated by `/`) in `dir`.
fn joined(dir: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(dir.to_path_buf(), |dir, part| dir.join(part))
}

impl Manifest {
    /// Whether it holds together: its id, its layout, its files' paths,
    /// hashes and addresses (`https` alone), a `static` pack's files among
    /// them, and what a pack made smaller says of its original.
    ///
    /// # Errors
    /// What does not hold.
    pub fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.holds(),
            words!(
                packs_manifest_broken = "the model's description does not hold together",
                note = "Why a model is not used: its model.toml names an id, a layout, a file or a hash Skwir cannot take."
            )
        );
        Ok(())
    }

    /// The file `path` of the pack.
    pub fn file(&self, path: &str) -> Option<&File> {
        self.files.iter().find(|file| file.path == path)
    }

    fn holds(&self) -> bool {
        let paths: std::collections::HashSet<&str> =
            self.files.iter().map(|file| file.path.as_str()).collect();
        check_id(&self.id)
            && self.layout == LAYOUT
            && self.dimension > 0
            && paths.len() == self.files.len()
            && self.files.iter().all(|file| {
                check_path(&file.path)
                    && check_hash(&file.sha256)
                    && file
                        .url
                        .as_deref()
                        .is_none_or(|url| url.starts_with("https://"))
            })
            && self.static_model.as_ref().is_none_or(|model| {
                [&model.tokenizer, &model.matrix]
                    .iter()
                    .all(|path| paths.contains(path.as_str()))
            })
            && self.made.as_ref().is_none_or(|made| made.holds(self))
    }
}

impl Made {
    /// Whether `pack`, made so, holds together with its original: a
    /// static model's of as many columns as kept, at most the original's,
    /// with its scales; the original's licence, whose text Skwir carries;
    /// the original's tokenizer; and the four files a pack made smaller
    /// holds, no other.
    fn holds(&self, pack: &Manifest) -> bool {
        let from = &*self.from;
        let (Some(model), Some(original)) = (&pack.static_model, &from.static_model) else {
            return false;
        };
        let same_tokenizer = match (pack.file(&model.tokenizer), from.file(&original.tokenizer)) {
            (Some(ours), Some(theirs)) => ours.size == theirs.size && ours.sha256 == theirs.sha256,
            _ => false,
        };
        let made_files = [
            model.tokenizer.as_str(),
            model.matrix.as_str(),
            LICENCE_FILE,
            NOTICE_FILE,
        ];
        from.made.is_none()
            && from.holds()
            && pack.format == "static"
            && from.format == "static"
            && self.columns == pack.dimension
            && self.columns <= from.dimension
            && original.scales.is_none()
            && model
                .scales
                .as_ref()
                .is_some_and(|scales| *scales != model.tensor)
            && pack.licence == from.licence
            && licence_text(&from.licence).is_some()
            && same_tokenizer
            && pack.files.len() == made_files.len()
            && made_files.iter().all(|path| pack.file(path).is_some())
    }
}

impl Pack {
    /// The path of the pack's file `path` (as its manifest names it).
    pub fn path(&self, path: &str) -> PathBuf {
        joined(&self.dir, path)
    }

    /// Whether it is in the user's data folder: the user's to remove.
    pub fn is_own(&self) -> bool {
        self.place == Place::Own
    }

    /// What it takes on disk: its files, each found at the size its
    /// manifest says.
    pub fn size(&self) -> u64 {
        self.manifest.files.iter().map(|file| file.size).sum()
    }

    /// What its line in Settings › AI says under its name: what it does,
    /// what it takes, and whose folder it is in.
    pub fn line(&self) -> skwir_core::words::Words {
        let task = task_words(&self.manifest.task);
        let size = skwir_core::words::Size(self.size());
        match self.place {
            Place::Own => words!(
                packs_line_own = "{ $task } · { $size } · in your data folder",
                task = task,
                size = size,
                note = "Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: in the user's own data folder, where it was fetched, so the user may remove it."
            ),
            Place::System => words!(
                packs_line_system =
                    "{ $task } · { $size } · installed for every user of this computer",
                task = task,
                size = size,
                note = "Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: in a data folder of the system's, put there by the system, a package or whoever looks after the computer; only they remove it."
            ),
            Place::Carried => words!(
                packs_line_carried = "{ $task } · { $size } · carried by Skwir's package",
                task = task,
                size = size,
                note = "Under a model's name in Settings › AI: what it does (task: a phrase of its own, such as Reads what texts mean), what it takes on disk, and where it is: beside the program, in the package Skwir was installed from; removed with it."
            ),
        }
    }

    /// What tells this pack's vectors apart from another's: its id, its
    /// dimension and its files' hashes, in 16 hexadecimal digits. An index
    /// of vectors keeps it, so another model's never pass for its own.
    pub fn fingerprint(&self) -> String {
        use sha2::Digest as _;
        let mut hash = sha2::Sha256::new();
        hash.update(self.manifest.id.as_bytes());
        hash.update(self.manifest.dimension.to_le_bytes());
        for file in &self.manifest.files {
            hash.update(file.path.as_bytes());
            hash.update(file.sha256.as_bytes());
        }
        hex(&hash.finalize()[..8])
    }

    /// How [`crate::embed`] reads a `static` pack.
    #[cfg(feature = "embed")]
    pub fn static_layout(&self) -> Option<crate::embed::Layout> {
        let model = self.manifest.static_model.as_ref()?;
        Some(crate::embed::Layout {
            tokenizer: self.path(&model.tokenizer),
            matrix: self.path(&model.matrix),
            tensor: model.tensor.clone(),
            scales: model.scales.clone(),
            normalize: model.normalize,
            dims: Some(self.manifest.dimension),
        })
    }
}

/// The user's folder of packs: where a pack is fetched to, in what Skwir
/// keeps installed (`folders::installed`: `~/.local/share/skwir` on
/// Linux, the system's own folder elsewhere).
pub fn own_folder() -> Option<PathBuf> {
    skwir_core::folders::installed().map(|dir| dir.join("models"))
}

/// Where packs are looked for, in order: the user's data folder, the
/// system's, then what a package carries beside the program.
pub fn folders() -> Vec<PathBuf> {
    placed().into_iter().map(|(folder, _)| folder).collect()
}

/// [`folders`], each with whose it is: the user's, the system's data
/// folders on Linux (a distribution's package), what a package carries.
pub fn placed() -> Vec<(PathBuf, Place)> {
    let own = own_folder();
    let carried = skwir_core::folders::program()
        .and_then(|bin| crate::carried::beside(bin, "models", Path::is_dir));
    // The system's data folders on Linux (a distribution's package), the
    // user's among them; a Mac's and Windows' packages carry theirs
    // beside the program.
    #[cfg(target_os = "linux")]
    let folders: Vec<PathBuf> = skwir_core::xdg::data_search()
        .into_iter()
        .map(|dir| dir.join("skwir").join("models"))
        .collect();
    #[cfg(not(target_os = "linux"))]
    let folders: Vec<PathBuf> = own.iter().cloned().collect();
    folders
        .into_iter()
        .map(|folder| {
            let place = if own.as_ref() == Some(&folder) {
                Place::Own
            } else {
                Place::System
            };
            (folder, place)
        })
        .chain(carried.map(|folder| (folder, Place::Carried)))
        .collect()
}

/// The pack `id`, the first found in [`folders`]: reads them, off the
/// window's thread.
pub fn find(id: &str) -> Option<Pack> {
    find_placed(&placed(), id)
}

/// Every pack found in [`folders`], the first of each id, by id: reads
/// them, off the window's thread.
pub fn all() -> Vec<Pack> {
    all_placed(&placed())
}

/// `folders`, `own` the user's among them, the others the system's.
fn placed_in(folders: &[PathBuf], own: Option<&Path>) -> Vec<(PathBuf, Place)> {
    folders
        .iter()
        .map(|folder| {
            let place = if own == Some(folder.as_path()) {
                Place::Own
            } else {
                Place::System
            };
            (folder.clone(), place)
        })
        .collect()
}

/// The pack `id` in `folders`, the first whose manifest holds together,
/// names it, and whose files are there at their sizes (their hashes are
/// [`verify`]'s); `own` is the user's folder.
pub fn find_in(folders: &[PathBuf], own: Option<&Path>, id: &str) -> Option<Pack> {
    find_placed(&placed_in(folders, own), id)
}

/// The pack `id` in `placed`'s folders, as [`find_in`].
pub fn find_placed(placed: &[(PathBuf, Place)], id: &str) -> Option<Pack> {
    if !check_id(id) {
        return None;
    }
    placed
        .iter()
        .find_map(|(folder, place)| read(&folder.join(id), *place))
}

/// Every pack in `folders`, the first of each id, by id.
pub fn all_in(folders: &[PathBuf], own: Option<&Path>) -> Vec<Pack> {
    all_placed(&placed_in(folders, own))
}

/// Every pack in `placed`'s folders, as [`all_in`].
pub fn all_placed(placed: &[(PathBuf, Place)]) -> Vec<Pack> {
    let mut found: std::collections::BTreeMap<String, Pack> = std::collections::BTreeMap::new();
    for (folder, place) in placed {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| check_id(name) && !found.contains_key(name))
            .collect();
        names.sort_unstable();
        for name in names {
            if let Some(pack) = read(&folder.join(&name), *place) {
                found.insert(name, pack);
            }
        }
    }
    found.into_values().collect()
}

/// What a pack's task says it does, as its line says it: a task this
/// Skwir knows by words of its own, another as one it does not know, never
/// by the manifest's id for it (`docs/invariants/words.md`: no label made
/// from an id).
pub fn task_words(task: &str) -> skwir_core::words::Words {
    match task {
        "text-embedding" => words!(
            packs_task_text_embedding = "Reads what texts mean",
            note = "What a model does, on its line in Settings › AI: it turns words into numbers saying what they mean, for searches by meaning."
        ),
        _ => words!(
            packs_task_unknown = "For a task this Skwir does not know",
            note = "What a model does, on its line in Settings › AI, where it was made for a task this version of Skwir knows nothing of (a model a later version uses, found in the same folder)."
        ),
    }
}

/// The pack in `dir`, where it holds together.
fn read(dir: &Path, place: Place) -> Option<Pack> {
    let text = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
    let manifest: Manifest = match toml::from_str(&text) {
        Ok(manifest) => manifest,
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "a model's description could not be read");
            return None;
        }
    };
    if let Err(error) = manifest.check() {
        tracing::warn!(dir = %dir.display(), %error, "a model left out");
        return None;
    }
    if dir.file_name().and_then(|name| name.to_str()) != Some(manifest.id.as_str()) {
        tracing::warn!(dir = %dir.display(), "a model left out: its folder is not named by its id");
        return None;
    }
    let pack = Pack {
        dir: dir.to_owned(),
        manifest,
        place,
    };
    let whole = pack.manifest.files.iter().all(|file| {
        std::fs::metadata(pack.path(&file.path))
            .is_ok_and(|meta| meta.is_file() && meta.len() == file.size)
    });
    if !whole {
        tracing::warn!(dir = %dir.display(), "a model left out: a file is missing or not of its size");
        return None;
    }
    Some(pack)
}

/// Whether every file of `pack` has the hash its manifest says: reads
/// them whole, off the window's thread.
///
/// # Errors
/// The first file that does not, or could not be read; a cancel.
pub fn verify(pack: &Pack, cancel: &CancelToken) -> anyhow::Result<()> {
    for file in &pack.manifest.files {
        hashed(&pack.path(&file.path), cancel)?.check(file)?;
    }
    Ok(())
}

/// The size and SHA-256 (lowercase hexadecimal) of the file at `path`, as a
/// manifest pins them: reads it whole, off the window's thread.
///
/// # Errors
/// A file that could not be read; a cancel.
pub fn pin(path: &Path, cancel: &CancelToken) -> anyhow::Result<(u64, String)> {
    use sha2::Digest as _;
    let hash = hashed(path, cancel)?;
    Ok((hash.size, hex(&hash.hash.finalize())))
}

/// What the file at `path` hashes to.
fn hashed(path: &Path, cancel: &CancelToken) -> anyhow::Result<Hashing> {
    use std::io::Read as _;
    let mut hash = Hashing::default();
    let mut reader = std::fs::File::open(path).with_context(|| path.display().to_string())?;
    let mut buffer = vec![0; 1 << 20];
    loop {
        anyhow::ensure!(!cancel.is_cancelled(), cancelled());
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(hash);
        }
        hash.update(&buffer[..read]);
    }
}

/// Removes `pack` from the user's folder `own` ([`own_folder`]), as
/// [`begin_removal`] and [`Removal::remove`].
///
/// # Errors
/// As those.
pub fn remove(pack: &Pack, own: &Path) -> anyhow::Result<()> {
    begin_removal(pack, own)?.remove()
}

/// The removal of `pack` from the user's folder `own` begun: never a pack
/// elsewhere, nor one being fetched there (by this Skwir or another),
/// which would put it back. The fetch's hold ([`hold`]) is taken until it
/// ends, so that no fetch begins meanwhile: what uses the pack lets go of
/// it in between (a file held open is not removed on Windows). Where it
/// is put aside (`.removing-<id>`) is made at once, what an earlier
/// removal left there removed first: a fetch finding the hold taken says
/// the pack is being removed, not fetched.
///
/// # Errors
/// A pack not the user's, one being fetched, a hold that could not be
/// taken, or what an earlier removal left that could not be removed.
pub fn begin_removal(pack: &Pack, own: &Path) -> anyhow::Result<Removal> {
    anyhow::ensure!(
        pack.is_own() && pack.dir.parent() == Some(own) && pack.dir.join(MANIFEST).is_file(),
        words!(
            packs_not_own = "this model was installed by the system or a package, not by you",
            note = "Why a model is not removed: only one fetched into the user's own folder is."
        )
    );
    match take_hold(own, &pack.manifest.id)? {
        Hold::Taken(held) => {
            let aside = removing(own, &pack.manifest.id);
            if aside.exists() {
                std::fs::remove_dir_all(&aside).with_context(|| aside.display().to_string())?;
            }
            std::fs::create_dir(&aside).with_context(|| aside.display().to_string())?;
            Ok(Removal {
                dir: pack.dir.clone(),
                aside,
                _held: held,
            })
        }
        Hold::Busy => anyhow::bail!(words!(
            packs_remove_fetching =
                "the model is being fetched: remove it once its fetch has ended",
            note = "Why a model is not removed: it is being downloaded now, by this Skwir or another on this computer."
        )),
    }
}

/// Where the removal of the pack `id` from `own` puts it first, out of
/// sight of what looks for packs; there while a removal runs.
fn removing(own: &Path, id: &str) -> PathBuf {
    own.join(format!(".removing-{id}"))
}

/// A pack's removal begun ([`begin_removal`]), the fetch's hold held.
pub struct Removal {
    dir: PathBuf,
    /// Where it is put first, out of sight of what looks for packs: made
    /// as the removal begins, so that a fetch knows it for one.
    aside: PathBuf,
    _held: Option<std::fs::File>,
}

impl Drop for Removal {
    /// Where it was put, let go of just before the hold is: what the
    /// system would not let go of stays there, out of sight, until the
    /// next fetch or removal of the pack clears it.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.aside);
    }
}

impl Removal {
    /// Remove the pack: put aside into the folder made as the removal
    /// began, under its own name there (a rename onto a name that is not
    /// there, as every system takes it; a file held open refuses it on
    /// Windows, leaving the pack whole), then removed there.
    ///
    /// # Errors
    /// A pack that could not be put aside or removed.
    pub fn remove(self) -> anyhow::Result<()> {
        let inside = self.aside.join(self.dir.file_name().unwrap_or_default());
        std::fs::rename(&self.dir, &inside).with_context(|| self.dir.display().to_string())?;
        std::fs::remove_dir_all(&inside).with_context(|| inside.display().to_string())
    }
}

/// A SHA-256 being made, and the bytes it was given.
#[derive(Default)]
struct Hashing {
    hash: sha2::Sha256,
    size: u64,
}

impl Hashing {
    fn update(&mut self, bytes: &[u8]) {
        use sha2::Digest as _;
        self.hash.update(bytes);
        self.size += bytes.len() as u64;
    }

    /// Whether what it was given is `file`.
    fn check(self, file: &File) -> anyhow::Result<()> {
        use sha2::Digest as _;
        let size = self.size;
        anyhow::ensure!(
            size == file.size && hex(&self.hash.finalize()) == file.sha256,
            altered(file)
        );
        Ok(())
    }
}

fn altered(file: &File) -> skwir_core::words::Words {
    words!(
        packs_file_altered = "{ $file } is not the file the model names",
        file = file.path.clone(),
        note = "Why a model is not used, or a fetch failed: one of its files is not of the size or hash its description says. file: the file's path in the model."
    )
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn cancelled() -> skwir_core::words::Words {
    words!(
        packs_cancelled = "the model's fetch was stopped",
        note = "Why fetching a model ended: it was cancelled."
    )
}

/// Where a fetch reads a pack made from another ([`Made`]): the setting
/// of the plugin that offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// The pack from its own addresses; where they fail (no answer, an
    /// error, a file not as the manifest says), its original from its
    /// authors', made here.
    #[default]
    Offered,
    /// Its original alone, from its authors' addresses, made here.
    Original,
}

/// What a fetch is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Reading the pack's files from its own addresses.
    Offered,
    /// Reading its original's files from their authors' addresses.
    Original,
    /// Making the pack from its original, here.
    Making,
}

/// How far a fetch went, told as it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub step: Step,
    /// The server read while files are read: its host, as the file's
    /// address names it (`github.com`, `huggingface.co`).
    pub server: Option<String>,
    /// Bytes of the step done, and their sum: the files read, or the
    /// original's matrix read to make the pack.
    pub done: u64,
    pub total: u64,
    /// Why the pack's own addresses were left for its original's, once
    /// they were: what failed there.
    pub fell_back: Option<skwir_core::words::Words>,
}

/// Why reading a pack's files failed: what its server did (or what it
/// sent), which another server may not do; or what happened here (a file
/// not written, a cancel), which another server changes nothing of.
#[cfg(feature = "http")]
enum Failed {
    There(anyhow::Error),
    Here(anyhow::Error),
}

#[cfg(feature = "http")]
impl Failed {
    fn error(self) -> anyhow::Error {
        match self {
            Failed::There(error) | Failed::Here(error) => error,
        }
    }
}

/// Fetches the pack `offer` describes into `own` ([`own_folder`]), as the
/// user asked: each file checked against its size and hash as it comes,
/// the pack put in place once whole and checked (one of its id there
/// before replaced then), nothing left of a fetch that failed. A pack made
/// from another ([`Made`]) is read as `source` says: from its own
/// addresses, falling back to its original's where they fail, or from its
/// original's alone; an original read is made into the pack here
/// ([`shrink`]), and the pack checked against its own hashes, whichever
/// was read. Every address is `https`. `progress` is told as bytes come
/// and as the fetch moves on, which server it reads and, once it fell
/// back, why. Making a pack reads and writes for a while on the caller's
/// thread: a worker's runtime. One fetch of a pack at a time in `own`,
/// whoever fetches ([`hold`]).
///
/// # Errors
/// A manifest that does not hold together or names a file without its
/// address, another fetch of the pack under way, a download that failed
/// (the original's, where it fell back), a file not as the manifest says,
/// a cancel, or a folder that could not be written.
#[cfg(feature = "http")]
pub async fn fetch(
    http: &crate::http::Http,
    offer: &Manifest,
    own: &Path,
    source: Source,
    cancel: &CancelToken,
    progress: &(dyn Fn(&Fetched) + Send + Sync),
) -> anyhow::Result<Pack> {
    offer.check()?;
    let original_only = source == Source::Original && offer.made.is_some();
    let addressed = |manifest: &Manifest| manifest.files.iter().all(|file| file.url.is_some());
    anyhow::ensure!(
        (original_only || addressed(offer))
            && offer.made.as_ref().is_none_or(|made| addressed(&made.from)),
        words!(packs_manifest_broken = "the model's description does not hold together")
    );
    std::fs::create_dir_all(own).with_context(|| own.display().to_string())?;
    // Held until the fetch has ended, its staging folders removed or put
    // in place: they are this fetch's alone.
    let _held = hold(own, &offer.id)?;
    let staging = own.join(format!(".fetching-{}", offer.id));
    let original_dir = own.join(format!(".original-{}", offer.id));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&original_dir);
    // What a removal that ended midway left aside (a file the system would
    // not let go of): no removal runs while the hold is this fetch's.
    let _ = std::fs::remove_dir_all(removing(own, &offer.id));
    let fetched = async {
        let staged = Pack {
            dir: staging.clone(),
            manifest: offer.clone(),
            place: Place::Own,
        };
        let mut fell_back = None;
        let read_offered = if original_only {
            false
        } else {
            match read_files(http, &staged, Step::Offered, None, cancel, progress).await {
                Ok(()) => true,
                Err(Failed::There(error)) if offer.made.is_some() => {
                    tracing::info!(
                        pack = %offer.id,
                        error = %format!("{error:#}"),
                        "a model's own copy could not be had: its original is read"
                    );
                    fell_back = Some(skwir_core::words::Words::of_error(error));
                    false
                }
                Err(failed) => return Err(failed.error()),
            }
        };
        if !read_offered && let Some(made) = &offer.made {
            let _ = std::fs::remove_dir_all(&staging);
            let original = Pack {
                dir: original_dir.clone(),
                manifest: (*made.from).clone(),
                place: Place::Own,
            };
            read_files(
                http,
                &original,
                Step::Original,
                fell_back.clone(),
                cancel,
                progress,
            )
            .await
            .map_err(Failed::error)?;
            let mut told = Fetched {
                step: Step::Making,
                server: None,
                done: 0,
                total: 0,
                fell_back,
            };
            shrink(&original, offer, &staging, cancel, &mut |done, total| {
                told.done = done;
                told.total = total;
                progress(&told);
            })?;
            let _ = std::fs::remove_dir_all(&original_dir);
        }
        // One way from here, whichever copy was read: checked against the
        // pack's own hashes, then put in place.
        verify(&staged, cancel)?;
        let mut manifest = offer.clone();
        for file in &mut manifest.files {
            file.url = None;
        }
        if let Some(made) = &mut manifest.made {
            for file in &mut made.from.files {
                file.url = None;
            }
        }
        std::fs::write(staging.join(MANIFEST), toml::to_string(&manifest)?)?;
        let target = own.join(&offer.id);
        if target.exists() {
            let old = own.join(format!(".replaced-{}", offer.id));
            let _ = std::fs::remove_dir_all(&old);
            std::fs::rename(&target, &old)?;
            std::fs::rename(&staging, &target)?;
            let _ = std::fs::remove_dir_all(&old);
        } else {
            std::fs::rename(&staging, &target)?;
        }
        anyhow::Ok(Pack {
            dir: target,
            manifest,
            place: Place::Own,
        })
    }
    .await;
    if fetched.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&original_dir);
    }
    fetched
}

/// The fetch of the pack `id` into `own` held while it runs, whoever
/// fetches (another Skwir, a bench): one at a time, so that what it stages
/// beside the pack (`.fetching-<id>`, `.original-<id>`), which it removes
/// when it begins and when it fails, is never another's. A lock on a file
/// beside them, let go of when the file returned is dropped (or the
/// process ends); the file stays, as one removed could be held by two.
/// Where the folder's file system takes no lock, the fetch goes on unheld.
/// A removal takes it too ([`remove`]).
///
/// # Errors
/// Another fetch of the pack under way, or its removal; a file that could
/// not be made.
#[cfg(feature = "http")]
fn hold(own: &Path, id: &str) -> anyhow::Result<Option<std::fs::File>> {
    match take_hold(own, id)? {
        Hold::Taken(file) => Ok(file),
        // Held by a removal, which puts the pack aside first.
        Hold::Busy if removing(own, id).exists() => Err(anyhow::anyhow!(words!(
            packs_fetch_removing =
                "the model is being removed: fetch it once its removal has ended",
            note = "Why a fetch of a model did not begin: the same model is being removed from the user's folder now, by this Skwir or another on this computer."
        ))),
        Hold::Busy => Err(anyhow::anyhow!(words!(
            packs_fetch_under_way = "the model is being fetched already",
            note = "Why a fetch of a model did not begin: another fetch of the same model, by another Skwir on this computer, is under way."
        ))),
    }
}

/// What taking the hold of the pack `id`'s fetch found.
enum Hold {
    /// Held until the file is dropped; nothing where the folder takes no
    /// lock.
    Taken(Option<std::fs::File>),
    /// Held by a fetch under way.
    Busy,
}

/// The hold of the pack `id`'s fetch in `own`, taken where no fetch holds
/// it ([`hold`]).
fn take_hold(own: &Path, id: &str) -> anyhow::Result<Hold> {
    let path = own.join(format!(".fetching-{id}.lock"));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .with_context(|| path.display().to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(Hold::Taken(Some(file))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(Hold::Busy),
        Err(std::fs::TryLockError::Error(error))
            if error.kind() == std::io::ErrorKind::Unsupported =>
        {
            tracing::info!(path = %path.display(), "a model's fetch is not held: the folder takes no lock");
            Ok(Hold::Taken(None))
        }
        Err(std::fs::TryLockError::Error(error)) => {
            Err(anyhow::Error::new(error).context(path.display().to_string()))
        }
    }
}

/// Reads `pack`'s files from their addresses into its folder, each
/// checked against its size and hash as it comes, `progress` told as
/// `step`.
#[cfg(feature = "http")]
async fn read_files(
    http: &crate::http::Http,
    pack: &Pack,
    step: Step,
    fell_back: Option<skwir_core::words::Words>,
    cancel: &CancelToken,
    progress: &(dyn Fn(&Fetched) + Send + Sync),
) -> Result<(), Failed> {
    use std::io::Write as _;
    let mut told = Fetched {
        step,
        server: None,
        done: 0,
        total: pack.manifest.files.iter().map(|file| file.size).sum(),
        fell_back,
    };
    for file in &pack.manifest.files {
        let url = file.url.as_deref().unwrap_or_default();
        told.server = url
            .parse::<hyper::Uri>()
            .ok()
            .and_then(|uri| uri.host().map(str::to_owned));
        progress(&told);
        let path = pack.path(&file.path);
        let create = || -> anyhow::Result<std::fs::File> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::File::create(&path).with_context(|| path.display().to_string())
        };
        let mut out = std::io::BufWriter::with_capacity(1 << 20, create().map_err(Failed::Here)?);
        let mut hash = Hashing::default();
        let mut not_written = false;
        let read = http
            .download(url, cancel, &mut |_| {}, &mut |piece| {
                hash.update(piece);
                anyhow::ensure!(hash.size <= file.size, altered(file));
                if let Err(error) = out.write_all(piece) {
                    not_written = true;
                    return Err(anyhow::Error::new(error).context(path.display().to_string()));
                }
                told.done += piece.len() as u64;
                progress(&told);
                Ok(())
            })
            .await;
        match read {
            Err(error) if not_written => return Err(Failed::Here(error)),
            Err(_) if cancel.is_cancelled() => {
                return Err(Failed::Here(anyhow::anyhow!(cancelled())));
            }
            Err(error) => return Err(Failed::There(error)),
            Ok(_) => {}
        }
        out.into_inner()
            .map_err(std::io::IntoInnerError::into_error)
            .and_then(|file| file.sync_all())
            .map_err(|error| Failed::Here(error.into()))?;
        hash.check(file).map_err(Failed::There)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &[u8] = b"a tokenizer";

    fn sha(bytes: &[u8]) -> String {
        use sha2::Digest as _;
        hex(&sha2::Sha256::digest(bytes))
    }

    fn manifest(id: &str) -> Manifest {
        Manifest {
            id: id.into(),
            title: "A model".into(),
            task: "text-embedding".into(),
            format: "static".into(),
            dimension: 4,
            languages: vec!["en".into(), "fr".into()],
            licence: "MIT".into(),
            source: "https://example.org/a-model".into(),
            layout: LAYOUT,
            static_model: Some(Static {
                tokenizer: "tokenizer.json".into(),
                matrix: "matrix/model.safetensors".into(),
                tensor: "embeddings".into(),
                scales: None,
                normalize: true,
            }),
            made: None,
            files: ["tokenizer.json", "matrix/model.safetensors"]
                .map(|path| File {
                    path: path.into(),
                    size: TEXT.len() as u64,
                    sha256: sha(TEXT),
                    url: None,
                })
                .to_vec(),
        }
    }

    /// Writes the pack `manifest` describes in `folder`.
    fn put(folder: &Path, manifest: &Manifest) -> PathBuf {
        let dir = folder.join(&manifest.id);
        for file in &manifest.files {
            let path = dir.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, TEXT).unwrap();
        }
        std::fs::write(dir.join(MANIFEST), toml::to_string(manifest).unwrap()).unwrap();
        dir
    }

    /// Every pack found says whose folder it is in, what it takes and
    /// what it does, a task this Skwir does not know by words of its own,
    /// never by the manifest's id for it (`docs/invariants/words.md`).
    #[test]
    fn every_pack_says_where_it_is_and_what_it_takes() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = |name: &str| tmp.path().join(name);
        let placed = [
            (folder("own"), Place::Own),
            (folder("system"), Place::System),
            (folder("carried"), Place::Carried),
        ];
        put(&folder("own"), &manifest("words"));
        put(&folder("system"), &manifest("words"));
        put(&folder("system"), &manifest("names"));
        let mut other = manifest("pictures");
        other.task = "image-embedding".into();
        put(&folder("carried"), &other);
        let found = all_placed(&placed);
        let said: Vec<(&str, Place, u64, String)> = found
            .iter()
            .map(|pack| {
                (
                    pack.manifest.id.as_str(),
                    pack.place,
                    pack.size(),
                    pack.line().english(),
                )
            })
            .collect();
        let size = 2 * TEXT.len() as u64;
        let said_size = skwir_core::fs::size_words(size).english();
        assert_eq!(
            said,
            [
                (
                    "names",
                    Place::System,
                    size,
                    format!(
                        "Reads what texts mean · {said_size} · installed for every user of this computer"
                    )
                ),
                (
                    "pictures",
                    Place::Carried,
                    size,
                    format!(
                        "For a task this Skwir does not know · {said_size} · carried by Skwir's package"
                    )
                ),
                (
                    "words",
                    Place::Own,
                    size,
                    format!("Reads what texts mean · {said_size} · in your data folder")
                ),
            ]
        );
        assert_eq!(find_placed(&placed, "words").unwrap().place, Place::Own);
    }

    /// A pack is found in the first folder that holds it whole, the
    /// user's first; one whose file is missing, or whose manifest names
    /// another id or a path out of the pack, is not; the user's alone is
    /// theirs to remove.
    #[test]
    fn a_pack_is_found_whole_and_only_the_user_s_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let (own, system) = (tmp.path().join("own"), tmp.path().join("system"));
        let folders = [own.clone(), system.clone()];
        put(&system, &manifest("words"));
        let found = find_in(&folders, Some(&own), "words").unwrap();
        assert!(!found.is_own());
        assert_eq!(
            found.path("matrix/model.safetensors"),
            system.join("words/matrix/model.safetensors")
        );
        put(&own, &manifest("words"));
        let found = find_in(&folders, Some(&own), "words").unwrap();
        assert!(found.is_own());
        assert_eq!(all_in(&folders, Some(&own)), std::slice::from_ref(&found));
        verify(&found, &CancelToken::new()).unwrap();

        // A file altered: found (its size holds), refused by `verify`.
        std::fs::write(own.join("words/tokenizer.json"), b"a tokenizeR").unwrap();
        let altered = find_in(&folders, Some(&own), "words").unwrap();
        let said =
            skwir_core::words::Words::of_error(verify(&altered, &CancelToken::new()).unwrap_err());
        assert_eq!(
            said.english(),
            "tokenizer.json is not the file the model names"
        );
        // A file missing: the system's is found.
        std::fs::remove_file(own.join("words/tokenizer.json")).unwrap();
        assert!(!find_in(&folders, Some(&own), "words").unwrap().is_own());

        // Another id than its folder's, a path out of it, an id not one.
        let mut other = manifest("other");
        put(&own, &other);
        std::fs::rename(own.join("other"), own.join("renamed")).unwrap();
        assert_eq!(find_in(&folders, Some(&own), "renamed"), None);
        other.files[0].path = "../tokenizer.json".into();
        assert!(other.check().is_err());
        assert_eq!(find_in(&folders, Some(&own), "../words"), None);

        let system_pack = find_in(&folders, Some(&own), "words").unwrap();
        assert!(remove(&system_pack, &own).is_err());
        assert!(system.join("words").is_dir());
        put(&own, &manifest("words"));
        let own_pack = find_in(&folders, Some(&own), "words").unwrap();
        // Being fetched (another Skwir holds the fetch): kept.
        let fetching = std::fs::File::create(own.join(".fetching-words.lock")).unwrap();
        fetching.lock().unwrap();
        let said = skwir_core::words::Words::of_error(remove(&own_pack, &own).unwrap_err());
        assert_eq!(
            said.english(),
            "the model is being fetched: remove it once its fetch has ended"
        );
        assert!(own.join("words").is_dir());
        drop(fetching);
        // What a removal that ended midway left aside: removed with it.
        std::fs::create_dir_all(own.join(".removing-words/left")).unwrap();
        remove(&own_pack, &own).unwrap();
        assert!(!own.join("words").exists());
        assert!(!own.join(".removing-words").exists());
        assert_eq!(
            find_in(&folders, Some(&own), "words").unwrap().place,
            Place::System
        );
    }

    /// Two packs of one manifest's files are one model; another file, or
    /// another dimension, is another.
    #[test]
    fn a_fingerprint_tells_models_apart() {
        let pack = |manifest: Manifest| Pack {
            dir: PathBuf::new(),
            manifest,
            place: Place::System,
        };
        let one = pack(manifest("words")).fingerprint();
        assert_eq!(one.len(), 16);
        assert_eq!(pack(manifest("words")).fingerprint(), one);
        let mut narrower = manifest("words");
        narrower.dimension = 2;
        assert_ne!(pack(narrower).fingerprint(), one);
        let mut another = manifest("words");
        another.files[1].sha256 = sha(b"another matrix");
        assert_ne!(pack(another).fingerprint(), one);
    }

    /// The original of the tests' packs made smaller: a tokenizer, and a
    /// matrix of f32 of 4 rows of 6 values, a row of zeros among them.
    fn original_files(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("tokenizer.json"), TEXT).unwrap();
        let rows: [[f32; 6]; 4] = [
            [1.0, -2.0, 0.5, 9.0, 9.0, 9.0],
            [0.0; 6],
            [127.0, 2.5, 3.5, -1.0, -1.0, -1.0],
            [0.031, -0.2, 0.0007, 0.19, -0.05, 0.0],
        ];
        let mut bytes = safetensors::header_of(&[("embedding.weight", "F32", &[4, 6])]).unwrap();
        for value in rows.as_flattened() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(dir.join("model.safetensors"), bytes).unwrap();
    }

    /// The original's manifest, its files at `address`'s `/original/`.
    fn original(dir: &Path, address: &str) -> Manifest {
        let file = |path: &str| {
            let bytes = std::fs::read(dir.join(path)).unwrap();
            File {
                path: path.into(),
                size: bytes.len() as u64,
                sha256: sha(&bytes),
                url: Some(format!("{address}/original/{path}")),
            }
        };
        Manifest {
            id: "words".into(),
            title: "A model".into(),
            task: "text-embedding".into(),
            format: "static".into(),
            dimension: 6,
            languages: vec!["multilingual".into()],
            licence: "Apache-2.0".into(),
            source: "https://example.org/a-model".into(),
            layout: LAYOUT,
            static_model: Some(Static {
                tokenizer: "tokenizer.json".into(),
                matrix: "model.safetensors".into(),
                tensor: "embedding.weight".into(),
                scales: None,
                normalize: true,
            }),
            made: None,
            files: vec![file("tokenizer.json"), file("model.safetensors")],
        }
    }

    /// The pack made of `from`'s first 3 columns, its files at `address`'s
    /// `/offered/`, its hashes unknown (`super::pin` gives them).
    fn made_of(from: &Manifest, address: &str) -> Manifest {
        let mut files: Vec<File> = [
            "tokenizer.json",
            "model.safetensors",
            LICENCE_FILE,
            NOTICE_FILE,
        ]
        .map(|path| File {
            path: path.into(),
            size: 0,
            sha256: "0".repeat(64),
            url: Some(format!("{address}/offered/{path}")),
        })
        .to_vec();
        files[0].size = from.files[0].size;
        files[0].sha256.clone_from(&from.files[0].sha256);
        Manifest {
            id: "words-3-int8".into(),
            dimension: 3,
            static_model: Some(Static {
                tokenizer: "tokenizer.json".into(),
                matrix: "model.safetensors".into(),
                tensor: "embeddings".into(),
                scales: Some("scales".into()),
                normalize: true,
            }),
            made: Some(Made {
                columns: 3,
                values: Values::Int8,
                from: Box::new(from.clone()),
            }),
            files,
            ..from.clone()
        }
    }

    /// The original found as a pack in `dir`.
    fn original_pack(dir: &Path, address: &str) -> Pack {
        Pack {
            dir: dir.to_owned(),
            manifest: original(dir, address),
            place: Place::System,
        }
    }

    /// A pack made smaller holds together only as such: its columns its
    /// dimension, at most the original's; its scales; the original's
    /// tokenizer and licence (one whose text Skwir carries); the four
    /// files, no other; every address `https`.
    #[test]
    fn a_made_manifest_holds_together_only_as_made() {
        let tmp = tempfile::tempdir().unwrap();
        original_files(tmp.path());
        let from = original(tmp.path(), "https://example.org");
        let made = made_of(&from, "https://example.org");
        made.check().unwrap();
        let text = toml::to_string(&made).unwrap();
        assert_eq!(toml::from_str::<Manifest>(&text).unwrap(), made);

        let broken: [fn(&mut Manifest); 9] = [
            |m| m.dimension = 4,
            |m| {
                m.dimension = 7;
                m.made.as_mut().unwrap().columns = 7;
            },
            |m| m.static_model.as_mut().unwrap().scales = None,
            |m| m.files[0].sha256 = "1".repeat(64),
            |m| m.files.truncate(3),
            |m| {
                let extra = File {
                    path: "extra".into(),
                    ..m.files[3].clone()
                };
                m.files.push(extra);
            },
            |m| {
                m.licence = "MIT".into();
                m.made.as_mut().unwrap().from.licence = "MIT".into();
            },
            |m| m.files[1].url = Some("http://example.org/offered/model.safetensors".into()),
            |m| m.made.as_mut().unwrap().from.files[1].url = Some("http://example.org/m".into()),
        ];
        for (i, breaks) in broken.iter().enumerate() {
            let mut manifest = made.clone();
            breaks(&mut manifest);
            assert!(manifest.check().is_err(), "{i}");
        }
    }

    /// The same original makes the same bytes, laid out as said: the
    /// tokenizer as it is, the matrix's scales then its values, the
    /// licence's text, a notice naming the original's files; a matrix
    /// holding a value not finite is refused, and a cancel stops it.
    #[test]
    fn shrinking_twice_makes_the_same_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("original");
        original_files(&dir);
        let original = original_pack(&dir, "https://example.org");
        let offer = made_of(&original.manifest, "https://example.org");
        let (one, two) = (tmp.path().join("one"), tmp.path().join("two"));
        let mut told = Vec::new();
        shrink(
            &original,
            &offer,
            &one,
            &CancelToken::new(),
            &mut |done, total| {
                told.push((done, total));
            },
        )
        .unwrap();
        shrink(&original, &offer, &two, &CancelToken::new(), &mut |_, _| {}).unwrap();
        assert_eq!(told.last(), Some(&(96, 96)));
        for file in &offer.files {
            let bytes = std::fs::read(one.join(&file.path)).unwrap();
            assert_eq!(
                bytes,
                std::fs::read(two.join(&file.path)).unwrap(),
                "{}",
                file.path
            );
        }
        assert_eq!(std::fs::read(one.join("tokenizer.json")).unwrap(), TEXT);
        assert_eq!(
            std::fs::read_to_string(one.join(LICENCE_FILE)).unwrap(),
            licence_text("Apache-2.0").unwrap()
        );
        let notice = std::fs::read_to_string(one.join(NOTICE_FILE)).unwrap();
        for file in &original.manifest.files {
            assert!(
                notice.contains(&format!("{}  {}\n", file.sha256, file.path)),
                "{notice}"
            );
        }
        assert!(
            notice.contains("the first 3 of the 6 values of each of\n  the 4 rows"),
            "{notice}"
        );

        let matrix = std::fs::read(one.join("model.safetensors")).unwrap();
        let header =
            safetensors::header_of(&[("scales", "F32", &[4]), ("embeddings", "I8", &[4, 3])])
                .unwrap();
        assert_eq!(&matrix[..header.len()], header.as_slice());
        let (scales, values) = matrix[header.len()..].split_at(16);
        let scales: Vec<f32> = scales
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(scales, [2.0 / 127.0, 0.0, 1.0, 0.2 / 127.0]);
        let values: Vec<i8> = values.iter().map(|b| b.cast_signed()).collect();
        assert_eq!(&values[..9], [64, -127, 32, 0, 0, 0, 127, 2, 4]);
        assert_eq!(values[10], -127);

        // A value not finite; a cancel.
        let mut bytes = std::fs::read(dir.join("model.safetensors")).unwrap();
        // Row 3's first value, one of those kept.
        let at = bytes.len() - 6 * 4;
        bytes[at..at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        std::fs::write(dir.join("model.safetensors"), &bytes).unwrap();
        let refused = shrink(
            &original,
            &offer,
            &tmp.path().join("nan"),
            &CancelToken::new(),
            &mut |_, _| {},
        );
        assert_eq!(
            skwir_core::words::Words::of_error(refused.unwrap_err()).english(),
            "the original model's matrix is not one Skwir can make smaller"
        );
        let cancel = CancelToken::new();
        cancel.cancel();
        let stopped = shrink(
            &original,
            &offer,
            &tmp.path().join("stopped"),
            &cancel,
            &mut |_, _| {},
        );
        assert_eq!(
            skwir_core::words::Words::of_error(stopped.unwrap_err()).english(),
            "the model's fetch was stopped"
        );
    }

    /// A local HTTPS server (the test's certificate) answering each path of
    /// `files` with its bytes and any other with 404, noting the paths
    /// asked.
    #[cfg(feature = "http")]
    async fn serve(
        files: std::collections::HashMap<String, Vec<u8>>,
    ) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::sync::{Arc, Mutex};

        use hyper::service::service_fn;
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
        let certs: Vec<_> = CertificateDer::pem_slice_iter(include_bytes!("testdata/server.pem"))
            .collect::<Result<_, _>>()
            .unwrap();
        let key = PrivateKeyDer::from_pem_slice(include_bytes!("testdata/server.key")).unwrap();
        // ring, as the client's own (`http::tls_provider`).
        #[allow(deprecated, reason = "the provider the client uses")]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!(
            "https://localhost:{}",
            listener.local_addr().unwrap().port()
        );
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (files, noted) = (Arc::new(files), Arc::clone(&asked));
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let (acceptor, files, noted) =
                    (acceptor.clone(), Arc::clone(&files), Arc::clone(&noted));
                tokio::spawn(async move {
                    let Ok(stream) = acceptor.accept(stream).await else {
                        return;
                    };
                    let service =
                        service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                            let path = request.uri().path().to_owned();
                            noted.lock().unwrap().push(path.clone());
                            let answer = match files.get(&path) {
                                Some(body) => hyper::Response::builder().status(200).body(
                                    http_body_util::Full::new(bytes::Bytes::from(body.clone())),
                                ),
                                None => hyper::Response::builder()
                                    .status(404)
                                    .body(http_body_util::Full::new(bytes::Bytes::new())),
                            };
                            async move { Ok::<_, std::convert::Infallible>(answer.unwrap()) }
                        });
                    let _ = hyper_util::server::conn::auto::Builder::new(
                        hyper_util::rt::TokioExecutor::new(),
                    )
                    .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                    .await;
                });
            }
        });
        (address, asked)
    }

    /// A stand-in for both servers: the original's files under
    /// `/original/`, the pack's (as `made` alters them) under `/offered/`;
    /// the offer, pinned to the pack's true bytes, its own files at
    /// `offered` (the server's address unless given).
    #[cfg(feature = "http")]
    struct Servers {
        offer: Manifest,
        asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        /// The pack's true files.
        made: PathBuf,
        own: PathBuf,
        _tmp: tempfile::TempDir,
    }

    #[cfg(feature = "http")]
    impl Servers {
        async fn new(alter: impl Fn(&str, &mut Vec<u8>), offered: Option<&str>) -> Servers {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path().join("original");
            original_files(&dir);
            let made = tmp.path().join("made");
            let pack = original_pack(&dir, "https://example.org");
            shrink(
                &pack,
                &made_of(&pack.manifest, "https://example.org"),
                &made,
                &CancelToken::new(),
                &mut |_, _| {},
            )
            .unwrap();
            let mut files = std::collections::HashMap::new();
            for (prefix, from) in [("original", &dir), ("offered", &made)] {
                for entry in std::fs::read_dir(from).unwrap() {
                    let entry = entry.unwrap();
                    let name = entry.file_name().into_string().unwrap();
                    let mut bytes = std::fs::read(entry.path()).unwrap();
                    if prefix == "offered" {
                        alter(&name, &mut bytes);
                    }
                    files.insert(format!("/{prefix}/{name}"), bytes);
                }
            }
            let (address, asked) = serve(files).await;
            let from = original(&dir, &address);
            let mut offer = made_of(&from, offered.unwrap_or(&address));
            for file in &mut offer.files {
                (file.size, file.sha256) =
                    super::pin(&made.join(&file.path), &CancelToken::new()).unwrap();
            }
            let own = tmp.path().join("models");
            Servers {
                offer,
                asked,
                made,
                own,
                _tmp: tmp,
            }
        }

        /// Fetches the offer from `source`, `cancel` told each step: what
        /// it gave, and each step told.
        async fn fetch(
            &self,
            source: Source,
            cancel: &CancelToken,
            on: impl Fn(&Fetched) + Send + Sync,
        ) -> (anyhow::Result<Pack>, Vec<Fetched>) {
            let told = std::sync::Mutex::new(Vec::new());
            let progress = |fetched: &Fetched| {
                on(fetched);
                told.lock().unwrap().push(fetched.clone());
            };
            let http = crate::http::tests::client();
            let fetched = fetch(&http, &self.offer, &self.own, source, cancel, &progress).await;
            (fetched, told.into_inner().unwrap())
        }

        /// Whether a path under `prefix` was asked.
        fn asked(&self, prefix: &str) -> bool {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .any(|path| path.starts_with(prefix))
        }

        /// The pack fetched is the pack made, found where it was put, its
        /// manifest without addresses, nothing else left in the folder.
        fn check_fetched(&self, pack: &Pack) {
            assert_eq!(pack.dir, self.own.join(&self.offer.id));
            for file in &self.offer.files {
                assert_eq!(
                    std::fs::read(pack.path(&file.path)).unwrap(),
                    std::fs::read(self.made.join(&file.path)).unwrap(),
                    "{}",
                    file.path
                );
            }
            let found = find_in(
                std::slice::from_ref(&self.own),
                Some(&self.own),
                &self.offer.id,
            )
            .unwrap();
            assert_eq!(&found, pack);
            verify(&found, &CancelToken::new()).unwrap();
            assert!(found.manifest.files.iter().all(|file| file.url.is_none()));
            let made = found.manifest.made.as_ref().unwrap();
            assert!(made.from.files.iter().all(|file| file.url.is_none()));
            assert_eq!(self.left(), std::slice::from_ref(&self.offer.id));
        }

        /// What the folder of packs holds, but the fetches' locks, which
        /// stay ([`super::hold`]).
        fn left(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.own)
                .map(|entries| {
                    entries
                        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                        .filter(|name| {
                            !(name.starts_with(".fetching-")
                                && Path::new(name).extension() == Some("lock".as_ref()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        }
    }

    /// The steps told, each once, in order.
    #[cfg(feature = "http")]
    fn steps(told: &[Fetched]) -> Vec<Step> {
        let mut steps: Vec<Step> = told.iter().map(|fetched| fetched.step).collect();
        steps.dedup();
        steps
    }

    /// A pack fetched from its own addresses is put in place whole and
    /// found, its manifest without the addresses; its original is never
    /// asked. Fetched again with a file not as its manifest says, and no
    /// original to fall back to, nothing is left and the pack before stands.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_pack_is_fetched_from_its_own_addresses() {
        let servers = Servers::new(|_, _| {}, None).await;
        let (fetched, told) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        let pack = fetched.unwrap();
        servers.check_fetched(&pack);
        assert!(!servers.asked("/original/"));
        assert_eq!(steps(&told), [Step::Offered]);
        let last = told.last().unwrap();
        assert_eq!(last.server.as_deref(), Some("localhost"));
        assert_eq!((last.done, last.fell_back.is_some()), (last.total, false));
        let total: u64 = servers.offer.files.iter().map(|file| file.size).sum();
        assert_eq!(last.total, total);

        // A pack that is no made one fails as it is: nothing to fall back to.
        let mut plain = servers.offer.clone();
        plain.made = None;
        plain.id = "plain".into();
        plain.files[1].sha256 = sha(b"another matrix");
        let http = crate::http::tests::client();
        let failed = fetch(
            &http,
            &plain,
            &servers.own,
            Source::Offered,
            &CancelToken::new(),
            &|_| {},
        )
        .await;
        assert_eq!(
            skwir_core::words::Words::of_error(failed.unwrap_err()).english(),
            "model.safetensors is not the file the model names"
        );
        assert_eq!(servers.left(), std::slice::from_ref(&servers.offer.id));
        assert!(!servers.asked("/original/"));
    }

    /// Where its own addresses fail (no server, a file not as the manifest
    /// says, an error), a pack is made from its original, says why it fell
    /// back and which server it reads, and is the same pack.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_pack_falls_back_to_its_original_where_its_own_fail() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let down = format!("https://localhost:{}", closed.local_addr().unwrap().port());
        drop(closed);
        let altered = |name: &str, bytes: &mut Vec<u8>| {
            if name == "model.safetensors" {
                let last = bytes.len() - 1;
                bytes[last] ^= 1;
            }
        };
        let cases: [(Servers, &str); 3] = [
            (
                Servers::new(|_, _| {}, Some(&down)).await,
                "the server refused the connection",
            ),
            (
                Servers::new(altered, None).await,
                "model.safetensors is not the file the model names",
            ),
            (
                Servers::new(
                    |name, bytes| {
                        if name == "NOTICE" {
                            bytes.extend_from_slice(b"more");
                        }
                    },
                    None,
                )
                .await,
                "NOTICE is not the file the model names",
            ),
        ];
        for (servers, why) in cases {
            let (fetched, told) = servers
                .fetch(Source::Offered, &CancelToken::new(), |_| {})
                .await;
            servers.check_fetched(&fetched.unwrap());
            assert!(servers.asked("/original/"), "{why}");
            assert_eq!(steps(&told), [Step::Offered, Step::Original, Step::Making]);
            let original = told.iter().find(|f| f.step == Step::Original).unwrap();
            assert_eq!(original.server.as_deref(), Some("localhost"));
            let said = original.fell_back.as_ref().unwrap().english();
            assert_eq!(said, why);
            let making = told.last().unwrap();
            assert_eq!((making.step, making.done), (Step::Making, making.total));
            assert!(making.fell_back.is_some());
        }
        // A server that answers an error.
        let servers = Servers::new(|_, _| {}, None).await;
        let mut offer = servers.offer.clone();
        offer.files[2].url = offer.files[2].url.as_ref().map(|url| format!("{url}-gone"));
        let told = std::sync::Mutex::new(Vec::new());
        let http = crate::http::tests::client();
        let pack = fetch(
            &http,
            &offer,
            &servers.own,
            Source::Offered,
            &CancelToken::new(),
            &|f: &Fetched| {
                told.lock().unwrap().push(f.clone());
            },
        )
        .await
        .unwrap();
        servers.check_fetched(&pack);
        let told = told.into_inner().unwrap();
        let fell_back = told.iter().find_map(|f| f.fell_back.clone()).unwrap();
        assert_eq!(fell_back.english(), "the server answered 404");
    }

    /// Asked to read the original alone, a fetch never asks the pack's own
    /// addresses, and makes the same pack.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_pack_is_made_from_its_original_alone_when_asked() {
        let servers = Servers::new(|_, _| {}, None).await;
        let (fetched, told) = servers
            .fetch(Source::Original, &CancelToken::new(), |_| {})
            .await;
        servers.check_fetched(&fetched.unwrap());
        assert!(!servers.asked("/offered/"));
        assert_eq!(steps(&told), [Step::Original, Step::Making]);
        assert!(told.iter().all(|f| f.fell_back.is_none()));
    }

    /// Two fetches of a pack at once (one stopped still ending as another
    /// begins, or another Skwir's): while one holds the pack's fetch, with
    /// a file of its half written, another does not begin, asks nothing
    /// and leaves its staging alone; once it is let go of, a fetch goes on
    /// and puts the pack in place.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_second_fetch_of_a_pack_under_way_does_not_begin() {
        let servers = Servers::new(|_, _| {}, None).await;
        let id = &servers.offer.id;
        // The first fetch, as another process holds it.
        let staging = servers.own.join(format!(".fetching-{id}"));
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("tokenizer.json"), b"a tok").unwrap();
        let lock = std::fs::File::create(servers.own.join(format!(".fetching-{id}.lock"))).unwrap();
        lock.try_lock().unwrap();

        let (second, told) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        assert_eq!(
            skwir_core::words::Words::of_error(second.unwrap_err()).english(),
            "the model is being fetched already"
        );
        assert!(told.is_empty());
        assert!(servers.asked.lock().unwrap().is_empty());
        assert_eq!(
            std::fs::read(staging.join("tokenizer.json")).unwrap(),
            b"a tok",
            "the first fetch's staging was touched"
        );
        assert!(!servers.own.join(id).exists());

        // The first ended (its staging gone with it): a fetch goes on.
        std::fs::remove_dir_all(&staging).unwrap();
        drop(lock);
        let (fetched, _) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        servers.check_fetched(&fetched.unwrap());
    }

    /// A fetch while the pack is being removed (by this Skwir or another)
    /// does not begin, and says the pack is being removed, not fetched;
    /// what a removal that ended midway left aside goes once a fetch has
    /// the folder to itself.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_fetch_while_the_pack_is_removed_says_so_and_clears_what_a_removal_left() {
        let servers = Servers::new(|_, _| {}, None).await;
        let id = servers.offer.id.clone();
        let (fetched, _) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        let pack = fetched.unwrap();
        let removal = begin_removal(&pack, &servers.own).unwrap();
        servers.asked.lock().unwrap().clear();
        let (during, told) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        assert_eq!(
            skwir_core::words::Words::of_error(during.unwrap_err()).english(),
            "the model is being removed: fetch it once its removal has ended"
        );
        assert!(told.is_empty());
        assert!(servers.asked.lock().unwrap().is_empty());
        removal.remove().unwrap();
        assert!(!servers.own.join(&id).exists());

        // A removal that ended midway (a file the system would not let go
        // of): what it put aside goes with the next fetch.
        let left = servers.own.join(format!(".removing-{id}"));
        std::fs::create_dir_all(left.join("matrix")).unwrap();
        std::fs::write(left.join("matrix/model.safetensors"), b"left").unwrap();
        let (fetched, _) = servers
            .fetch(Source::Offered, &CancelToken::new(), |_| {})
            .await;
        servers.check_fetched(&fetched.unwrap());
    }

    /// A cancel in any step ends the fetch, never falls back, and leaves
    /// nothing; the pack fetched before stands.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_cancel_in_each_step_leaves_nothing() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let down = format!("https://localhost:{}", closed.local_addr().unwrap().port());
        drop(closed);
        for (source, step, offered) in [
            (Source::Offered, Step::Offered, None),
            (Source::Offered, Step::Original, Some(down.as_str())),
            (Source::Offered, Step::Making, Some(down.as_str())),
            (Source::Original, Step::Original, None),
            (Source::Original, Step::Making, None),
        ] {
            let servers = Servers::new(|_, _| {}, offered).await;
            let before = servers
                .fetch(Source::Original, &CancelToken::new(), |_| {})
                .await
                .0
                .unwrap();
            servers.asked.lock().unwrap().clear();
            let cancel = CancelToken::new();
            let (fetched, told) = servers
                .fetch(source, &cancel, |fetched| {
                    if fetched.step == step && (fetched.done > 0 || step == Step::Making) {
                        cancel.cancel();
                    }
                })
                .await;
            let said = skwir_core::words::Words::of_error(fetched.unwrap_err()).english();
            assert_eq!(said, "the model's fetch was stopped", "{step:?}");
            assert!(
                steps(&told).ends_with(&[step]),
                "{step:?}: {:?}",
                steps(&told)
            );
            if step == Step::Offered {
                assert!(!servers.asked("/original/"));
            }
            servers.check_fetched(&before);
        }
    }
}
