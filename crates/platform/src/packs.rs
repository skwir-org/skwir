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

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};
use skwir_core::cancel::CancelToken;
use skwir_core::words;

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
    /// Its files.
    pub files: Vec<File>,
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
    /// Whether it is in the user's data folder: the user's to remove.
    pub own: bool,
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

impl Manifest {
    /// Whether it holds together: its id, its layout, its files' paths and
    /// hashes, a `static` pack's files among them.
    ///
    /// # Errors
    /// What does not hold.
    pub fn check(&self) -> anyhow::Result<()> {
        let holds = check_id(&self.id)
            && self.layout == LAYOUT
            && self.dimension > 0
            && self.files.iter().all(|file| {
                check_path(&file.path)
                    && file.sha256.len() == 64
                    && file
                        .sha256
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            && self.static_model.as_ref().is_none_or(|model| {
                [&model.tokenizer, &model.matrix]
                    .iter()
                    .all(|path| self.files.iter().any(|file| file.path == **path))
            });
        anyhow::ensure!(
            holds,
            words!(
                packs_manifest_broken = "the model's description does not hold together",
                note = "Why a model is not used: its model.toml names an id, a layout, a file or a hash Skwir cannot take."
            )
        );
        Ok(())
    }
}

impl Pack {
    /// The path of the pack's file `path` (as its manifest names it).
    pub fn path(&self, path: &str) -> PathBuf {
        path.split('/')
            .fold(self.dir.clone(), |dir, part| dir.join(part))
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
            normalize: model.normalize,
            dims: Some(self.manifest.dimension),
        })
    }
}

/// The user's folder of packs: where a pack is fetched to.
pub fn own_folder() -> Option<PathBuf> {
    skwir_core::xdg::data_home().map(|dir| dir.join("skwir").join("models"))
}

/// Where packs are looked for, in order: the user's data folder, the
/// system's, then what a package carries beside the program.
pub fn folders() -> Vec<PathBuf> {
    let carried = skwir_core::folders::program()
        .and_then(|bin| crate::carried::beside(bin, "models", Path::is_dir));
    skwir_core::xdg::data_search()
        .into_iter()
        .map(|dir| dir.join("skwir").join("models"))
        .chain(carried)
        .collect()
}

/// The pack `id`, the first found in [`folders`]: reads them, off the
/// window's thread.
pub fn find(id: &str) -> Option<Pack> {
    find_in(&folders(), own_folder().as_deref(), id)
}

/// Every pack found in [`folders`], the first of each id, by id.
pub fn all() -> Vec<Pack> {
    all_in(&folders(), own_folder().as_deref())
}

/// The pack `id` in `folders`, the first whose manifest holds together,
/// names it, and whose files are there at their sizes (their hashes are
/// [`verify`]'s); `own` is the user's folder.
pub fn find_in(folders: &[PathBuf], own: Option<&Path>, id: &str) -> Option<Pack> {
    if !check_id(id) {
        return None;
    }
    folders
        .iter()
        .find_map(|folder| read(&folder.join(id), own == Some(folder.as_path())))
}

/// Every pack in `folders`, the first of each id, by id.
pub fn all_in(folders: &[PathBuf], own: Option<&Path>) -> Vec<Pack> {
    let mut found: std::collections::BTreeMap<String, Pack> = std::collections::BTreeMap::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| check_id(name) && !found.contains_key(name))
            .collect();
        names.sort_unstable();
        for name in names {
            if let Some(pack) = read(&folder.join(&name), own == Some(folder.as_path())) {
                found.insert(name, pack);
            }
        }
    }
    found.into_values().collect()
}

/// The pack in `dir`, where it holds together.
fn read(dir: &Path, own: bool) -> Option<Pack> {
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
        own,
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
    use std::io::Read as _;
    for file in &pack.manifest.files {
        let path = pack.path(&file.path);
        let mut hash = Hashing::default();
        let mut reader = std::fs::File::open(&path).with_context(|| path.display().to_string())?;
        let mut buffer = vec![0; 1 << 20];
        loop {
            anyhow::ensure!(!cancel.is_cancelled(), cancelled());
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hash.update(&buffer[..read]);
        }
        hash.check(file)?;
    }
    Ok(())
}

/// Removes `pack` from the user's folder `own` ([`own_folder`]): never a
/// pack elsewhere.
///
/// # Errors
/// A pack not the user's, or one that could not be removed.
pub fn remove(pack: &Pack, own: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        pack.own && pack.dir.parent() == Some(own) && pack.dir.join(MANIFEST).is_file(),
        words!(
            packs_not_own = "this model was installed by the system or a package, not by you",
            note = "Why a model is not removed: only one fetched into the user's own folder is."
        )
    );
    std::fs::remove_dir_all(&pack.dir).with_context(|| pack.dir.display().to_string())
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
            words!(
                packs_file_altered = "{ $file } is not the file the model names",
                file = file.path.clone(),
                note = "Why a model is not used, or a fetch failed: one of its files is not of the size or hash its description says. file: the file's path in the model."
            )
        );
        Ok(())
    }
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

/// How far a fetch went: bytes written of all its files, and their sum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub done: u64,
    pub total: u64,
}

/// Fetches the pack `offer` describes (each file from its `url`) into
/// `own` ([`own_folder`]), as the user asked: each file checked against
/// its size and hash as it comes, the pack put in place once whole (one
/// of its id there before replaced then), nothing left of a fetch that
/// failed. `progress` is told as bytes come.
///
/// # Errors
/// A manifest that does not hold together or names a file without its
/// address, a download that failed, a file not as the manifest says, a
/// cancel, or a folder that could not be written.
#[cfg(feature = "http")]
pub async fn fetch(
    http: &crate::http::Http,
    offer: &Manifest,
    own: &Path,
    cancel: &CancelToken,
    progress: &(dyn Fn(Fetched) + Send + Sync),
) -> anyhow::Result<Pack> {
    use std::io::Write as _;
    offer.check()?;
    anyhow::ensure!(
        offer.files.iter().all(|file| file.url.is_some()),
        words!(packs_manifest_broken = "the model's description does not hold together")
    );
    std::fs::create_dir_all(own).with_context(|| own.display().to_string())?;
    let staging = own.join(format!(".fetching-{}", offer.id));
    let _ = std::fs::remove_dir_all(&staging);
    let fetched = async {
        let staged = Pack {
            dir: staging.clone(),
            manifest: offer.clone(),
            own: true,
        };
        let total = offer.files.iter().map(|file| file.size).sum();
        let mut done = 0;
        progress(Fetched { done, total });
        for file in &offer.files {
            let path = staged.path(&file.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::io::BufWriter::with_capacity(
                1 << 20,
                std::fs::File::create(&path).with_context(|| path.display().to_string())?,
            );
            let mut hash = Hashing::default();
            let url = file.url.as_deref().unwrap_or_default();
            http.download(url, cancel, &mut |_| {}, &mut |piece| {
                anyhow::ensure!(!cancel.is_cancelled(), cancelled());
                hash.update(piece);
                anyhow::ensure!(
                    hash.size <= file.size,
                    words!(
                        packs_file_altered = "{ $file } is not the file the model names",
                        file = file.path.clone()
                    )
                );
                out.write_all(piece)?;
                done += piece.len() as u64;
                progress(Fetched { done, total });
                Ok(())
            })
            .await?;
            out.into_inner()
                .map_err(std::io::IntoInnerError::into_error)?
                .sync_all()?;
            hash.check(file)?;
        }
        let mut manifest = offer.clone();
        for file in &mut manifest.files {
            file.url = None;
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
            own: true,
        })
    }
    .await;
    if fetched.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    fetched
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
                normalize: true,
            }),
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
        assert!(!found.own);
        assert_eq!(
            found.path("matrix/model.safetensors"),
            system.join("words/matrix/model.safetensors")
        );
        put(&own, &manifest("words"));
        let found = find_in(&folders, Some(&own), "words").unwrap();
        assert!(found.own);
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
        assert!(!find_in(&folders, Some(&own), "words").unwrap().own);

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
        remove(&own_pack, &own).unwrap();
        assert!(!own.join("words").exists());
    }

    /// Two packs of one manifest's files are one model; another file, or
    /// another dimension, is another.
    #[test]
    fn a_fingerprint_tells_models_apart() {
        let pack = |manifest: Manifest| Pack {
            dir: PathBuf::new(),
            manifest,
            own: false,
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

    /// A fetched pack is put in place whole, its manifest without the
    /// addresses, and found; a file not as its manifest says leaves
    /// nothing behind, and the pack before stands.
    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_fetched_pack_is_put_in_place_once_whole() {
        let address = crate::http::tests::files(TEXT).await;
        let http = crate::http::tests::client();
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("models");
        let mut offer = manifest("words");
        for file in &mut offer.files {
            file.url = Some(format!("{address}/file"));
        }
        let told = std::sync::Mutex::new(Vec::new());
        let progress = |fetched: Fetched| told.lock().unwrap().push(fetched);
        let pack = fetch(&http, &offer, &own, &CancelToken::new(), &progress)
            .await
            .unwrap();
        assert_eq!(pack.dir, own.join("words"));
        let found = find_in(std::slice::from_ref(&own), Some(&own), "words").unwrap();
        assert_eq!(found, pack);
        assert!(found.manifest.files.iter().all(|file| file.url.is_none()));
        let total = 2 * TEXT.len() as u64;
        assert_eq!(
            told.lock().unwrap().last(),
            Some(&Fetched { done: total, total })
        );

        // Another hash than the file's: nothing left, the pack before kept.
        offer.files[1].sha256 = sha(b"another matrix");
        assert!(
            fetch(&http, &offer, &own, &CancelToken::new(), &progress)
                .await
                .is_err()
        );
        let names: Vec<_> = std::fs::read_dir(&own)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["words"]);
        assert_eq!(
            find_in(std::slice::from_ref(&own), Some(&own), "words").unwrap(),
            pack
        );
    }
}
