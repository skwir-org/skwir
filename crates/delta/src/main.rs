//! `skwir-delta`: the patches a release publishes from earlier releases
//! (docs/update-patches.md), run by `tools/release/release.py`.
//!
//! ```text
//! skwir-delta release --new NEW.tar.gz [--archive FILE]... [--previous OLD.tar.gz]... --out DIR
//! skwir-delta apply --folder INSTALLED --set SET.patch.tar --out NEW
//! ```
//!
//! `release` writes into DIR a set from each earlier tarball, each checked
//! by applying it, and `update.json`, which lists them with the archives
//! (the `.tar.gz` and each other compression of the same tarball). `apply`
//! does what an installer does with a set: the new folder, made of an
//! unpacked one, every file checked.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("skwir-delta: {error:#}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage: skwir-delta release --new NEW.tar.gz [--archive FILE]... \
    [--previous OLD.tar.gz]... --out DIR | apply --folder INSTALLED --set SET --out NEW";

fn run(args: &[String]) -> Result<()> {
    let (command, rest) = args.split_first().context(USAGE)?;
    let mut options: Vec<(String, PathBuf)> = Vec::new();
    let mut rest = rest.iter();
    while let Some(flag) = rest.next() {
        let value = rest
            .next()
            .with_context(|| format!("{flag}: no value; {USAGE}"))?;
        options.push((flag.clone(), PathBuf::from(value)));
    }
    let all = |flag: &str| {
        options
            .iter()
            .filter(|(f, _)| f == flag)
            .map(|(_, p)| p.as_path())
            .collect::<Vec<&Path>>()
    };
    let one = |flag: &str| -> Result<&Path> {
        match all(flag).as_slice() {
            [path] => Ok(path),
            _ => bail!("{flag} once; {USAGE}"),
        }
    };
    match command.as_str() {
        "release" => {
            if let Some((flag, _)) = options
                .iter()
                .find(|(f, _)| !["--new", "--archive", "--previous", "--out"].contains(&f.as_str()))
            {
                bail!("{flag}: no such option; {USAGE}");
            }
            let manifest = skwir_delta::release(
                one("--new")?,
                &all("--archive"),
                &all("--previous"),
                one("--out")?,
            )?;
            eprintln!(
                "skwir-delta: update.json of {}: {} sets",
                manifest.version,
                manifest
                    .targets
                    .values()
                    .map(|t| t.patches.len())
                    .sum::<usize>()
            );
            Ok(())
        }
        "apply" => apply(one("--folder")?, one("--set")?, one("--out")?),
        _ => bail!("{command}: no such command; {USAGE}"),
    }
}

#[cfg(unix)]
fn apply(folder: &Path, set: &Path, out: &Path) -> Result<()> {
    let bytes = std::fs::read(set).with_context(|| format!("{}", set.display()))?;
    let tree = skwir_delta::apply_set(&skwir_delta::Folder(folder), &bytes)?;
    skwir_delta::write_tree(&tree, out)?;
    eprintln!("skwir-delta: {} made in {}", tree.version, out.display());
    Ok(())
}

// A set rebuilds a Linux folder, links and modes included.
#[cfg(not(unix))]
fn apply(_folder: &Path, _set: &Path, _out: &Path) -> Result<()> {
    bail!("a set is applied on Linux, where its tarball unpacks")
}
