//! The patches a release publishes for installers that keep a copy of
//! skwir's Linux tarball unpacked and update it themselves (Mandara's
//! updater, issue #47): from each earlier release's tarball, a set of
//! patches of the files that changed, which turns the folder that release
//! unpacked to into this one's, and `update.json`, which lists them.
//! `docs/update-patches.md` is the format; ADR-169 the decision.
//!
//! A set is applied to the unpacked folder, not to the old tarball, which
//! an installer does not keep. Each file of the new folder comes from the
//! old folder as it is (`same`), from an old file and a patch (`patch`:
//! bidiff's delta, compressed by zstd), or whole (`whole`, compressed by
//! zstd); every result is checked against its SHA-256 and size. This crate
//! makes the sets, and applies each to the old tarball's files with the
//! decoders the updater uses (bipatch, ruzstd) before it is published.

use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The schema of `update.json` and of a set's `set.json`.
pub const SCHEMA: u32 = 1;
/// The platform of x86-64's tarball: its name's and `update.json`'s
/// target.
pub const TARGET: &str = "linux-x86_64";
/// Every platform a tarball is published for (ADR-171): a tarball's name
/// says which it is, and a release's `update.json` has a target for each.
pub const TARGETS: [&str; 2] = [TARGET, "linux-aarch64"];
/// The program an installer checks first, by `from_sha256`, before it
/// downloads a set: below the tarball's top folder.
pub const BINARY: &str = "usr/bin/skwir";
/// Files always carried whole: how a copy came (ADR-142's channel), which
/// an installer that updates its copy itself removes from it.
pub const ALWAYS_WHOLE: [&str; 1] = ["usr/share/skwir/channel"];
/// zstd's level for patches and whole files: bidiff's add stream is mostly
/// zero runs, which the strongest regular level packs best.
const LEVEL: i32 = 19;
/// The largest file a set may make, and a decompressed patch may be.
const LARGEST: u64 = 2 << 30;

/// A file, a folder or a link of an unpacked tarball, below its top folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Dir { mode: u32 },
    Link { target: String },
    File { mode: u32, data: Vec<u8> },
}

/// An unpacked tarball: its version, and what it holds by path.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub version: String,
    /// The platform its name says (`TARGETS`).
    pub target: String,
    pub nodes: BTreeMap<String, Node>,
}

impl Tree {
    /// A release's tarball, `skwir-<version>-<target>.tar.gz`, read
    /// whole: its top folder names the version and the platform.
    pub fn read_tar_gz(path: &Path) -> Result<Tree> {
        let file = std::fs::File::open(path).with_context(|| format!("{}", path.display()))?;
        Tree::read_tar(flate2::read::GzDecoder::new(std::io::BufReader::new(file)))
            .with_context(|| format!("{}", path.display()))
    }

    /// A tarball's entries, below its one top folder.
    pub fn read_tar(reader: impl Read) -> Result<Tree> {
        let mut archive = tar::Archive::new(reader);
        let mut tree = Tree::default();
        let mut top: Option<String> = None;
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry
                .path()?
                .to_str()
                .context("a name that is not UTF-8")?
                .to_owned();
            let path = path.trim_end_matches('/');
            let (head, rest) = path.split_once('/').unwrap_or((path, ""));
            match &top {
                None => top = Some(head.to_owned()),
                Some(top) => ensure!(top == head, "{path}: not below the top folder {top}"),
            }
            if rest.is_empty() {
                continue;
            }
            plain(rest)?;
            let mode = entry.header().mode()? & 0o7777;
            let node = match entry.header().entry_type() {
                tar::EntryType::Directory => Node::Dir { mode },
                tar::EntryType::Symlink => Node::Link {
                    target: entry
                        .link_name()?
                        .context("a link without a target")?
                        .to_str()
                        .context("a link target that is not UTF-8")?
                        .to_owned(),
                },
                tar::EntryType::Regular => {
                    // What the header says, up to a bound: it is read, not
                    // trusted, for the room it asks.
                    let mut data = Vec::with_capacity(usize::try_from(entry.size().min(1 << 26))?);
                    entry.read_to_end(&mut data)?;
                    Node::File { mode, data }
                }
                other => bail!("{path}: a {other:?}, which a release holds none of"),
            };
            ensure!(
                tree.nodes.insert(rest.to_owned(), node).is_none(),
                "{path}: twice"
            );
        }
        let top = top.context("an empty tarball")?;
        let (version, target) = top
            .strip_prefix("skwir-")
            .and_then(|rest| {
                TARGETS.iter().find_map(|target| {
                    rest.strip_suffix(&format!("-{target}"))
                        .map(|version| (version, *target))
                })
            })
            .with_context(|| format!("{top}: not skwir-<version>-<{}>", TARGETS.join("|")))?;
        version.clone_into(&mut tree.version);
        target.clone_into(&mut tree.target);
        Ok(tree)
    }

    fn file(&self, path: &str) -> Option<&[u8]> {
        match self.nodes.get(path) {
            Some(Node::File { data, .. }) => Some(data),
            _ => None,
        }
    }
}

/// `set.json`, the first member of a set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetDoc {
    pub schema: u32,
    pub name: String,
    pub target: String,
    pub from: String,
    pub to: String,
    /// Every entry of the new folder, a folder before what it holds: the
    /// new folder holds these and nothing else.
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entry {
    Dir {
        path: String,
        mode: String,
    },
    Link {
        path: String,
        target: String,
    },
    File {
        path: String,
        mode: String,
        size: u64,
        sha256: String,
        source: Source,
    },
}

/// Where a file of the new folder comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum Source {
    /// The old folder's file `from`, as it is.
    Same { from: String, from_sha256: String },
    /// The old folder's file `from`, patched by the member `data`.
    Patch {
        from: String,
        from_sha256: String,
        data: String,
    },
    /// The member `data`, decompressed.
    Whole { data: String },
}

/// A set made: its bytes, and what it says.
pub struct Set {
    pub doc: SetDoc,
    pub bytes: Vec<u8>,
}

impl Set {
    /// Its name as a release asset.
    pub fn file_name(&self) -> String {
        set_name(&self.doc.from, &self.doc.to, &self.doc.target)
    }
}

/// `skwir-0.9.3-to-0.10.0-linux-x86_64.patch.tar`.
pub fn set_name(from: &str, to: &str, target: &str) -> String {
    format!("skwir-{from}-to-{to}-{target}.patch.tar")
}

/// The set that turns `old`'s folder into `new`'s.
pub fn make_set(old: &Tree, new: &Tree) -> Result<Set> {
    ensure!(
        old.target == new.target,
        "{} is for {}, {} for {}: a set is made within one platform",
        old.version,
        old.target,
        new.version,
        new.target
    );
    let by_content: HashMap<[u8; 32], &str> = old
        .nodes
        .iter()
        .filter_map(|(path, node)| match node {
            Node::File { data, .. } => Some((sha256(data), path.as_str())),
            _ => None,
        })
        .collect();
    // What each file not taken as it is will be, worked out on every core:
    // a patch of the file of its path, where it is smaller, else the file
    // whole.
    let wanted: Vec<(&str, Option<&[u8]>, &[u8])> = new
        .nodes
        .iter()
        .filter_map(|(path, node)| match node {
            Node::File { data, .. } => {
                let whole = ALWAYS_WHOLE.contains(&path.as_str());
                (whole || !by_content.contains_key(&sha256(data))).then(|| {
                    (
                        path.as_str(),
                        old.file(path).filter(|_| !whole),
                        data.as_slice(),
                    )
                })
            }
            _ => None,
        })
        .collect();
    let made = in_parallel(&wanted, usize::MAX, |(_, before, after)| match before {
        Some(before) => smaller(before, after),
        None => Ok(Made::Whole(compress(after)?)),
    })?;
    let mut made: HashMap<&str, Made> = wanted.iter().map(|(path, ..)| *path).zip(made).collect();

    let mut members: Vec<(String, Vec<u8>)> = Vec::new();
    let mut entries = Vec::with_capacity(new.nodes.len());
    for (path, node) in &new.nodes {
        let path = path.clone();
        entries.push(match node {
            Node::Dir { mode } => Entry::Dir {
                path,
                mode: octal(*mode),
            },
            Node::Link { target } => Entry::Link {
                path,
                target: target.clone(),
            },
            Node::File { mode, data } => {
                let hash = sha256(data);
                let source = match made.remove(path.as_str()) {
                    None => Source::Same {
                        from: (*by_content.get(&hash).context("taken from nothing")?).to_owned(),
                        from_sha256: hex(&hash),
                    },
                    Some(Made::Patch(delta)) => {
                        let before = old.file(&path).context("patched from nothing")?;
                        let name = format!("data/{}.patch.zst", members.len());
                        members.push((name.clone(), delta));
                        Source::Patch {
                            from: path.clone(),
                            from_sha256: hex(&sha256(before)),
                            data: name,
                        }
                    }
                    Some(Made::Whole(whole)) => {
                        let name = format!("data/{}.zst", members.len());
                        members.push((name.clone(), whole));
                        Source::Whole { data: name }
                    }
                };
                Entry::File {
                    path,
                    mode: octal(*mode),
                    size: data.len() as u64,
                    sha256: hex(&hash),
                    source,
                }
            }
        });
    }
    let doc = SetDoc {
        schema: SCHEMA,
        name: "skwir".to_owned(),
        target: new.target.clone(),
        from: old.version.clone(),
        to: new.version.clone(),
        entries,
    };
    let mut builder = tar::Builder::new(Vec::new());
    let mut json = serde_json::to_vec_pretty(&doc)?;
    json.push(b'\n');
    append(&mut builder, "set.json", &json)?;
    for (name, bytes) in &members {
        append(&mut builder, name, bytes)?;
    }
    Ok(Set {
        doc,
        bytes: builder.into_inner()?,
    })
}

/// What a set carries of a file.
enum Made {
    Patch(Vec<u8>),
    Whole(Vec<u8>),
}

/// A patch of `before` into `after`, or `after` whole, whichever is
/// smaller. zstd's strongest level takes minutes on a large program: a
/// patch under half its fastest compression is taken without it, which
/// the strongest level never shrinks to half of that.
fn smaller(before: &[u8], after: &[u8]) -> Result<Made> {
    let delta = diff(before, after)?;
    let quick = zstd::stream::encode_all(Cursor::new(after), 1)?;
    if delta.len() * 2 < quick.len() {
        return Ok(Made::Patch(delta));
    }
    let whole = compress(after)?;
    Ok(if delta.len() < whole.len() {
        Made::Patch(delta)
    } else {
        Made::Whole(whole)
    })
}

/// A member of a set: owned by nobody, of no time, read by all.
fn append(builder: &mut tar::Builder<Vec<u8>>, name: &str, bytes: &[u8]) -> Result<()> {
    let mut header = tar::Header::new_ustar();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_uid(0);
    header.set_gid(0);
    header.set_entry_type(tar::EntryType::Regular);
    builder.append_data(&mut header, name, bytes)?;
    Ok(())
}

/// What an installer holds of the old folder: each file's bytes by path,
/// `None` where it holds none (it removed it, or it is no file).
pub trait Old {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>>;
}

impl Old for Tree {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        Ok(Tree::file(self, path).map(<[u8]>::to_vec))
    }
}

/// A folder an installer unpacked a release to. Its files are read with
/// the standard library rather than core's readers: this is release
/// tooling that depends on no crate of Skwir's, and a file is read only
/// where it and every folder above it below the root is no link, a
/// regular file.
pub struct Folder<'a>(pub &'a Path);

impl Old for Folder<'_> {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        plain(path)?;
        let mut at = self.0.to_path_buf();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            at.push(part);
            if parts.peek().is_some() {
                match std::fs::symlink_metadata(&at) {
                    Ok(meta) if meta.is_dir() => {}
                    Ok(_) => return Ok(None),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(error) => return Err(error.into()),
                }
            }
        }
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_file() => Ok(Some(std::fs::read(&at)?)),
            Ok(_) => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

/// The new folder a set makes of `old`, every file checked, as an
/// installer makes it: an error wherever it would download the tarball
/// instead.
pub fn apply_set(old: &impl Old, set: &[u8]) -> Result<Tree> {
    let mut members: HashMap<String, Vec<u8>> = HashMap::new();
    let mut archive = tar::Archive::new(Cursor::new(set));
    for member in archive.entries()? {
        let mut member = member?;
        let name = member
            .path()?
            .to_str()
            .context("a member's name")?
            .to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes)?;
        ensure!(
            members.insert(name.clone(), bytes).is_none(),
            "{name}: twice in the set"
        );
    }
    let doc: SetDoc = serde_json::from_slice(members.get("set.json").context("no set.json")?)?;
    ensure!(doc.schema == SCHEMA, "a set of schema {}", doc.schema);
    let member = |name: &str| {
        members
            .get(name)
            .with_context(|| format!("no member {name}"))
    };
    let mut tree = Tree {
        version: doc.to.clone(),
        target: doc.target.clone(),
        nodes: BTreeMap::new(),
    };
    for entry in &doc.entries {
        let path = match entry {
            Entry::Dir { path, .. } | Entry::Link { path, .. } | Entry::File { path, .. } => path,
        };
        plain(path)?;
        if let Some((above, _)) = path.rsplit_once('/') {
            ensure!(
                matches!(tree.nodes.get(above), Some(Node::Dir { .. })),
                "{path}: not below a folder the set made before it"
            );
        }
        let (path, node) = match entry {
            Entry::Dir { path, mode } => (
                path,
                Node::Dir {
                    mode: mode_of(mode)?,
                },
            ),
            Entry::Link { path, target } => {
                ensure!(
                    stays_inside(path, target),
                    "{path}: a link leading out of the folder"
                );
                (
                    path,
                    Node::Link {
                        target: target.clone(),
                    },
                )
            }
            Entry::File {
                path,
                mode,
                size,
                sha256: want,
                source,
            } => {
                let from = |from: &str, from_sha256: &str| -> Result<Vec<u8>> {
                    plain(from)?;
                    let data = old
                        .file(from)?
                        .with_context(|| format!("{from}: not held"))?;
                    ensure!(hex(&sha256(&data)) == from_sha256, "{from}: another file");
                    Ok(data)
                };
                let data = match source {
                    Source::Same {
                        from: path,
                        from_sha256,
                    } => from(path, from_sha256)?,
                    Source::Patch {
                        from: path,
                        from_sha256,
                        data,
                    } => {
                        let before = from(path, from_sha256)?;
                        let delta = decompress(member(data)?, LARGEST)?;
                        patched(&before, &delta, *size)?
                    }
                    Source::Whole { data } => decompress(member(data)?, *size)?,
                };
                ensure!(
                    data.len() as u64 == *size && hex(&sha256(&data)) == *want,
                    "{path}: not the file the set names"
                );
                (
                    path,
                    Node::File {
                        mode: mode_of(mode)?,
                        data,
                    },
                )
            }
        };
        ensure!(
            tree.nodes.insert(path.clone(), node).is_none(),
            "{path}: twice"
        );
    }
    Ok(tree)
}

/// The new folder written below `out`, which must not exist yet: whole,
/// each file on disk (synced), each folder given its mode once what it
/// holds is written (as tar does: a folder of 555 holds what it was given).
/// A folder only partly written is removed, `out` with it.
#[cfg(unix)]
pub fn write_tree(tree: &Tree, out: &Path) -> Result<()> {
    std::fs::create_dir(out).with_context(|| format!("{}", out.display()))?;
    let written = write_below(tree, out);
    if written.is_err() {
        // `out` is ours: made just above, and nothing else writes there.
        // Its folders made writable again first, a mode given (`555`)
        // keeping what they hold.
        use std::os::unix::fs::PermissionsExt;
        for path in tree.nodes.keys() {
            let at = out.join(path);
            if std::fs::symlink_metadata(&at).is_ok_and(|meta| meta.is_dir()) {
                let _ = std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700));
            }
        }
        let _ = std::fs::remove_dir_all(out);
    }
    written
}

#[cfg(unix)]
fn write_below(tree: &Tree, out: &Path) -> Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;
    let mut folders = Vec::new();
    for (path, node) in &tree.nodes {
        plain(path)?;
        if let Some((above, _)) = path.rsplit_once('/') {
            ensure!(
                matches!(tree.nodes.get(above), Some(Node::Dir { .. })),
                "{path}: not below a folder"
            );
        }
        let at = out.join(path);
        match node {
            Node::Dir { mode } => {
                std::fs::create_dir(&at)?;
                folders.push((at, *mode));
            }
            Node::Link { target } => {
                ensure!(
                    stays_inside(path, target),
                    "{path}: a link leading out of the folder"
                );
                std::os::unix::fs::symlink(target, &at)?;
            }
            Node::File { mode, data } => {
                let mut file = std::fs::File::create_new(&at)?;
                file.write_all(data)?;
                file.set_permissions(std::fs::Permissions::from_mode(*mode))?;
                file.sync_all()?;
            }
        }
    }
    // The deepest first, so a folder's mode never stops what is below it.
    for (at, mode) in folders.iter().rev() {
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(*mode))?;
    }
    for (at, _) in folders.iter().rev() {
        std::fs::File::open(at)?.sync_all()?;
    }
    std::fs::File::open(out)?.sync_all()?;
    Ok(())
}

/// A path below the folder, of plain names: none empty, `.` or `..`, no
/// leading `/`, no `\` or NUL. A set naming another is refused.
fn plain(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty()
            && !path.contains(['\\', '\0'])
            && path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != ".."),
        "{path}: not a plain path"
    );
    Ok(())
}

/// Whether the link at `path` leads to a place inside the folder:
/// relative, its `..` all at its start and never above the folder's top.
/// A `..` after a name is refused, as that name may be a link, which the
/// system follows before it goes up (`d/x -> y/../..` where `d/y -> ../d`
/// leaves the folder): going up through folders the set made, then down
/// through names that are folders or links checked alike, it stays inside.
fn stays_inside(path: &str, target: &str) -> bool {
    if target.is_empty() || target.starts_with('/') || target.contains('\0') {
        return false;
    }
    let mut depth = path.matches('/').count();
    let mut descended = false;
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." if descended => return false,
            ".." => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return false,
            },
            _ => descended = true,
        }
    }
    true
}

/// A release asset, as `update.json` names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRef {
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

/// A file inside the tarball, below its top folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binary {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

/// A set from an earlier release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub from: String,
    /// The earlier release's `BINARY`: an installed copy whose program is
    /// another is not that release, and downloads no set.
    pub from_sha256: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    /// `tree`: a set of `docs/update-patches.md`, applied to the folder.
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// The tarball as it always was, `.tar.gz`.
    pub archive: FileRef,
    /// Every compression of the same tarball, the smallest first.
    pub archives: Vec<FileRef>,
    pub binary: Binary,
    pub patches: Vec<Patch>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub name: String,
    pub version: String,
    pub targets: BTreeMap<String, Target>,
}

/// A release asset on disk, described.
pub fn file_ref(path: &Path) -> Result<FileRef> {
    let bytes = std::fs::read(path).with_context(|| format!("{}", path.display()))?;
    Ok(FileRef {
        file: path
            .file_name()
            .and_then(|n| n.to_str())
            .context("an asset's name")?
            .to_owned(),
        sha256: hex(&sha256(&bytes)),
        size: bytes.len() as u64,
    })
}

/// `update.json` of a release: its tarball in each compression (the
/// `.tar.gz` among them), and the sets made, each beside the SHA-256 of
/// the `BINARY` of the release it is from.
pub fn manifest(
    new: &Tree,
    mut archives: Vec<FileRef>,
    sets: &[(String, Set)],
) -> Result<Manifest> {
    archives.sort_by_key(|archive| archive.size);
    let gz = format!("skwir-{}-{}.tar.gz", new.version, new.target);
    let archive = archives
        .iter()
        .find(|archive| archive.file == gz)
        .with_context(|| format!("no {gz}"))?
        .clone();
    let binary = new
        .file(BINARY)
        .with_context(|| format!("{BINARY}: not in the tarball"))?;
    let mut patches = Vec::new();
    for (from_sha256, set) in sets {
        ensure!(set.doc.to == new.version, "a set to another release");
        patches.push(Patch {
            from: set.doc.from.clone(),
            from_sha256: from_sha256.clone(),
            file: set.file_name(),
            sha256: hex(&sha256(&set.bytes)),
            size: set.bytes.len() as u64,
            kind: "tree".to_owned(),
        });
    }
    Ok(Manifest {
        schema: SCHEMA,
        name: "skwir".to_owned(),
        version: new.version.clone(),
        targets: BTreeMap::from([(
            new.target.clone(),
            Target {
                archive,
                archives,
                binary: Binary {
                    path: BINARY.to_owned(),
                    sha256: hex(&sha256(binary)),
                    size: binary.len() as u64,
                },
                patches,
            },
        )]),
    })
}

/// bidiff's delta from `before` to `after`, compressed.
pub fn diff(before: &[u8], after: &[u8]) -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    bidiff::simple_diff(before, after, &mut raw)?;
    compress(&raw)
}

pub fn compress(data: &[u8]) -> Result<Vec<u8>> {
    Ok(zstd::stream::encode_all(Cursor::new(data), LEVEL)?)
}

/// What a zstd frame holds, read by the decoder the updater links, refused
/// past `most` bytes.
pub fn decompress(data: &[u8], most: u64) -> Result<Vec<u8>> {
    let decoder = ruzstd::decoding::StreamingDecoder::new(Cursor::new(data))
        .map_err(|error| anyhow!("zstd: {error}"))?;
    let mut out = Vec::new();
    decoder.take(most + 1).read_to_end(&mut out)?;
    ensure!(out.len() as u64 <= most, "more than {most} bytes");
    Ok(out)
}

/// `before` patched by a decompressed bidiff delta, refused past `size`.
fn patched(before: &[u8], patch: &[u8], size: u64) -> Result<Vec<u8>> {
    let reader = bipatch::Reader::new(Cursor::new(patch), Cursor::new(before))
        .map_err(|error| anyhow!("bipatch: {error:?}"))?;
    let mut out = Vec::new();
    reader.take(size + 1).read_to_end(&mut out)?;
    Ok(out)
}

/// Each of `items` through `work`, on every core or `most` at once, in
/// order.
fn in_parallel<T: Sync, U: Send>(
    items: &[T],
    most: usize,
    work: impl Fn(&T) -> Result<U> + Sync,
) -> Result<Vec<U>> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Option<Result<U>>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(most)
        .min(items.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(at) else { break };
                    let result = work(item);
                    done.lock().unwrap_or_else(PoisonError::into_inner)[at] = Some(result);
                }
            });
        }
    });
    done.into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_iter()
        .map(|result| result.unwrap_or_else(|| Err(anyhow!("not made"))))
        .collect()
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn octal(mode: u32) -> String {
    format!("{mode:o}")
}

fn mode_of(text: &str) -> Result<u32> {
    let mode = u32::from_str_radix(text, 8).with_context(|| format!("{text}: not a mode"))?;
    ensure!(mode <= 0o777, "{text}: more than permissions");
    Ok(mode)
}

/// The sets and `update.json` of a release, into `out`: from each earlier
/// tarball in `previous`, a set, each applied to that tarball's files and
/// checked to make `new`'s before it is written.
pub fn release(new: &Path, archives: &[&Path], previous: &[&Path], out: &Path) -> Result<Manifest> {
    let new = Tree::read_tar_gz(new)?;
    // Two at a time: each holds its release unpacked in memory, and its
    // largest program's suffix array.
    let sets = in_parallel(previous, 2, |path| {
        let began = std::time::Instant::now();
        let old = Tree::read_tar_gz(path)?;
        ensure!(
            old.version != new.version,
            "{}: this release itself",
            path.display()
        );
        let set = make_set(&old, &new)?;
        let made = apply_set(&old, &set.bytes)
            .with_context(|| format!("the set from {} applied", old.version))?;
        ensure!(
            made == new,
            "the set from {} makes another folder",
            old.version
        );
        std::fs::File::create_new(out.join(set.file_name()))?.write_all(&set.bytes)?;
        eprintln!(
            "skwir-delta: {}: {} bytes, made and checked in {:.0?}",
            set.file_name(),
            set.bytes.len(),
            began.elapsed()
        );
        let binary = old
            .file(BINARY)
            .with_context(|| format!("{BINARY}: not in {}", old.version))?;
        Ok((hex(&sha256(binary)), set))
    })?;
    let archives = archives
        .iter()
        .map(|path| file_ref(path))
        .collect::<Result<Vec<_>>>()?;
    let manifest = manifest(&new, archives, &sets)?;
    let mut json = serde_json::to_vec_pretty(&manifest)?;
    json.push(b'\n');
    std::fs::File::create_new(out.join("update.json"))?.write_all(&json)?;
    Ok(manifest)
}

// A set rebuilds a Linux folder: its tests write links and modes.
#[cfg(all(test, unix))]
mod tests;
