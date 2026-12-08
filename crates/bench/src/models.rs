//! `skwir-bench models`: Skwir's copies of the model packs the plugins
//! offer made smaller (ADR-093 as amended), each made from its authors'
//! files by the platform's own code (`skwir_platform::packs::shrink`), the
//! code a fetch falls back to, and checked against the hashes its manifest
//! pins: the copy Skwir hosts is the one anyone makes from the original.
//!
//! Under `--dir`: the original, `<id>/`, fetched once from the addresses
//! its manifest pins and kept; the pack made, `<id>/` with its manifest
//! (a pack `skwir-bench embed --model` opens); and what its release holds,
//! to upload, `skwir-models/<tag>/`. Prints JSON lines: each file's size
//! and hash and whether they are the pinned ones, and how long each step
//! took. Exits with an error where one is not pinned, its `[[files]]` as
//! the manifest would say them on the error output.
//!
//! With `--fetch`: the pack the plugin offers fetched as the plugin fetches
//! it, from the servers `--fetch` names (`skwir`, its release, or
//! `original`, its authors', made smaller here), into `<dir>/fetched/`:
//! what the plugin's own download does against the real servers. Prints
//! each step and the server it read, and each file's size and hash. Skwir's
//! copy fetched by falling back to its original fails: the server that
//! answered is what is checked.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use skwir_core::cancel::CancelToken;
use skwir_platform::packs::{self, Manifest, Pack};

/// What to check.
pub struct Options {
    /// Where the originals are kept and the packs made.
    pub dir: PathBuf,
    /// Instead of making the packs: the plugin's fetched from these
    /// servers.
    pub fetch: Option<Servers>,
}

/// The servers a fetch reads, as the plugin's setting names them
/// (`semantic.source`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Servers {
    /// Skwir's release of the pack.
    Skwir,
    /// Its authors' original, made smaller here.
    Original,
}

pub fn run(opts: &Options) -> Result<()> {
    std::fs::create_dir_all(&opts.dir)?;
    if let Some(from) = opts.fetch {
        return fetched(&opts.dir, from);
    }
    let mut pinned = true;
    for offer in &offered() {
        pinned &= check(&opts.dir, offer)?;
    }
    ensure!(
        pinned,
        "a pack made is not the pack offered: its manifest pins other hashes than those printed"
    );
    Ok(())
}

/// The packs the plugins offer made smaller.
fn offered() -> Vec<Manifest> {
    vec![skwir_plugin_semantic::pack::offered()]
}

/// The pack the plugin offers, fetched into `dir/fetched/` as the plugin
/// fetches it (`fetch::from_servers`: its client, its runtime, its
/// request), from where `from` says. Fails where Skwir's copy was asked and
/// the original was read.
fn fetched(dir: &Path, from: Servers) -> Result<()> {
    use skwir_plugin_semantic::fetch;
    use std::sync::Mutex;

    let own = dir.join("fetched");
    if own.exists() {
        std::fs::remove_dir_all(&own)?;
    }
    let source = match from {
        Servers::Skwir => packs::Source::Offered,
        Servers::Original => packs::Source::Original,
    };
    let cancel = CancelToken::new();
    // Each step and server read, as told, and why it fell back.
    let steps = Mutex::new(Vec::<(packs::Step, Option<String>)>::new());
    let fell_back = Mutex::new(None::<String>);
    let progress = |fetched: &packs::Fetched| {
        let now = (fetched.step, fetched.server.clone());
        let mut steps = steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if steps.last() != Some(&now) {
            eprintln!("{:?} from {}", now.0, now.1.as_deref().unwrap_or("here"));
            steps.push(now);
        }
        if let Some(why) = &fetched.fell_back {
            *fell_back
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(why.english());
        }
    };
    let started = Instant::now();
    let pack = fetch::from_servers(&own, source, &cancel, &progress)?;
    let fetch_ms = started.elapsed().as_millis();
    let fell_back = fell_back
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let steps = steps
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let mut pinned = true;
    for file in &pack.manifest.files {
        let (size, sha256) = packs::pin(&pack.path(&file.path), &cancel)?;
        let same = size == file.size && sha256 == file.sha256;
        pinned &= same;
        println!(
            "{}",
            serde_json::json!({
                "pack": pack.manifest.id,
                "file": file.path,
                "size": size,
                "sha256": sha256,
                "pinned": same,
            })
        );
    }
    println!(
        "{}",
        serde_json::json!({
            "pack": pack.manifest.id,
            "fetched_from": match from {
                Servers::Skwir => fetch::FROM_SKWIR,
                Servers::Original => fetch::FROM_ORIGINAL,
            },
            "steps": steps
                .iter()
                .map(|(step, server)| serde_json::json!({
                    "step": format!("{step:?}"),
                    "server": server,
                }))
                .collect::<Vec<_>>(),
            "fell_back": fell_back,
            "bytes": pack.manifest.files.iter().map(|file| file.size).sum::<u64>(),
            "fetch_ms": fetch_ms,
        })
    );
    ensure!(pinned, "a file fetched is not the one its manifest pins");
    if let Some(why) = fell_back {
        anyhow::bail!("Skwir's copy could not be had, its original was read: {why}");
    }
    Ok(())
}

/// The release that holds `offer`'s files, by its tag: every file at
/// `…/releases/download/<tag>/<path>`, one tag for all.
fn release_tag(offer: &Manifest) -> Result<String> {
    let mut tags = offer.files.iter().map(|file| {
        let url = file.url.as_deref().unwrap_or_default();
        url.strip_suffix(&file.path)
            .and_then(|url| url.strip_suffix('/'))
            .and_then(|url| url.rsplit_once("/releases/download/"))
            .map(|(_, tag)| tag.to_owned())
            .with_context(|| format!("{url} is not a release's file"))
    });
    let tag = tags.next().context("a pack of no file")??;
    for other in tags {
        ensure!(other? == tag, "a pack's files in several releases");
    }
    Ok(tag)
}

/// Makes `offer` from its original in `dir` (fetched there first where it
/// is not), and says whether it is the pack its manifest pins.
fn check(dir: &Path, offer: &Manifest) -> Result<bool> {
    let made = offer.made.as_ref().context("not a pack made smaller")?;
    let tag = release_tag(offer)?;
    let cancel = CancelToken::new();
    let original = original(dir, &made.from, &cancel)?;

    let pack_dir = dir.join(&offer.id);
    if pack_dir.exists() {
        std::fs::remove_dir_all(&pack_dir)?;
    }
    let started = Instant::now();
    packs::shrink(&original, offer, &pack_dir, &cancel, &mut |_, _| {})?;
    let shrink_ms = started.elapsed().as_millis();

    let mut pinned = true;
    let mut lines = String::new();
    for file in &offer.files {
        let (size, sha256) = packs::pin(&pack_dir.join(&file.path), &cancel)?;
        let same = size == file.size && sha256 == file.sha256;
        pinned &= same;
        println!(
            "{}",
            serde_json::json!({
                "pack": offer.id,
                "file": file.path,
                "size": size,
                "sha256": sha256,
                "pinned": same,
            })
        );
        let _ = write!(
            lines,
            "[[files]]\npath = {:?}\nsize = {size}\nsha256 = {sha256:?}\nurl = {:?}\n\n",
            file.path,
            file.url.as_deref().unwrap_or_default()
        );
    }
    println!(
        "{}",
        serde_json::json!({
            "pack": offer.id,
            "made_from": original.manifest.id,
            "shrink_ms": shrink_ms,
            "release": tag,
        })
    );
    if !pinned {
        eprintln!(
            "{}: the files made, as its manifest would pin them:\n\n{lines}",
            offer.id
        );
        return Ok(false);
    }

    // A pack found where it is, which `skwir-bench embed` opens.
    let mut manifest = offer.clone();
    for file in &mut manifest.files {
        file.url = None;
    }
    if let Some(made) = &mut manifest.made {
        for file in &mut made.from.files {
            file.url = None;
        }
    }
    std::fs::write(pack_dir.join(packs::MANIFEST), toml::to_string(&manifest)?)?;
    let found = packs::find_in(&[dir.to_owned()], None, &offer.id)
        .context("the pack made is not found whole")?;
    packs::verify(&found, &cancel)?;

    // What the release holds: the pack's files, linked.
    let release = dir.join("skwir-models").join(&tag);
    if release.exists() {
        std::fs::remove_dir_all(&release)?;
    }
    std::fs::create_dir_all(&release)?;
    for file in &offer.files {
        ensure!(!file.path.contains('/'), "a release holds no folder");
        std::fs::hard_link(pack_dir.join(&file.path), release.join(&file.path))?;
    }
    Ok(true)
}

/// The original `from` in `dir`, whole and of its pinned hashes: the one
/// there, or fetched there from the addresses its manifest pins
/// (`packs::fetch`, as a plugin fetches a pack) and kept for the next run.
fn original(dir: &Path, from: &Manifest, cancel: &CancelToken) -> Result<Pack> {
    use std::sync::atomic::{AtomicU64, Ordering};
    let started = Instant::now();
    let found = packs::find_in(&[dir.to_owned()], None, &from.id).filter(|pack| {
        pack.manifest.files.len() == from.files.len()
            && pack
                .manifest
                .files
                .iter()
                .zip(&from.files)
                .all(|(a, b)| a.path == b.path && a.sha256 == b.sha256)
            && packs::verify(pack, cancel).is_ok()
    });
    if let Some(pack) = found {
        println!(
            "{}",
            serde_json::json!({
                "original": pack.manifest.id,
                "fetched": false,
                "verify_ms": started.elapsed().as_millis(),
            })
        );
        return Ok(pack);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let http = skwir_platform::http::Http::system("skwir-bench")?;
    // A line on the error output at each tenth read.
    let told = AtomicU64::new(u64::MAX);
    let progress = |fetched: &packs::Fetched| {
        let tenth = fetched.done * 10 / fetched.total.max(1);
        if told.swap(tenth, Ordering::Relaxed) != tenth {
            eprintln!(
                "{}: {} of {} bytes from {}",
                from.id,
                fetched.done,
                fetched.total,
                fetched.server.as_deref().unwrap_or("?")
            );
        }
    };
    let started = Instant::now();
    let pack = runtime
        .block_on(packs::fetch(
            &http,
            from,
            dir,
            packs::Source::Offered,
            cancel,
            &progress,
        ))
        .with_context(|| format!("fetching {}", from.id))?;
    println!(
        "{}",
        serde_json::json!({
            "original": pack.manifest.id,
            "fetched": true,
            "bytes": pack.manifest.files.iter().map(|file| file.size).sum::<u64>(),
            "fetch_ms": started.elapsed().as_millis(),
        })
    );
    Ok(pack)
}
