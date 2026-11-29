//! Mermaid diagrams, laid out by `skwir-mermaid-worker` in a process of its
//! own: the layout engine is large, and skwir carries it only where the
//! helper is installed. What comes back is SVG made for resvg, drawn like
//! any drawing in a document (`inspection::image`).
use std::path::{Path, PathBuf};

use skwir_core::CancelToken;

use crate::inspection::limits;

/// A diagram's source handed over at most; the helper refuses more.
pub const SOURCE: usize = 64 * 1024;

/// The helper. Plugins that require it name this, not the literals.
pub const WORKER: crate::process::Worker = crate::process::Worker {
    variable: "SKWIR_MERMAID_WORKER",
    executable: "skwir-mermaid-worker",
};

/// Where the helper is, if it is.
pub fn worker_path() -> Option<PathBuf> {
    WORKER.find()
}

/// The SVG of the diagram `source` describes. An error when the helper is
/// missing, or says `source` is not a diagram it can draw.
pub fn mermaid(source: &str, cancel: &CancelToken) -> anyhow::Result<String> {
    anyhow::ensure!(
        source.len() <= SOURCE,
        skwir_core::words!(
            diagram_too_long = "The diagram is too long to draw",
            note = "Why a Mermaid diagram in a document is shown as its text: it is longer than is drawn."
        )
    );
    let worker = WORKER.require(match crate::packaged::install(WORKER.executable) {
        crate::packaged::Install::NixFlag(flag) => skwir_core::words!(
            diagram_install_nix = "Turn on { $flag } in Skwir's Nix package to draw diagrams",
            flag = flag,
            note = "What to do to see a document's Mermaid diagrams drawn, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the diagram helper (withMermaid), a name kept as written."
        ),
        crate::packaged::Install::Package(name) | crate::packaged::Install::Program(name) => {
            skwir_core::words!(
                diagram_install = "Install { $program } to draw diagrams",
                program = name,
                note = "What to do to see a document's Mermaid diagrams drawn. program: what to install, the package holding the diagram helper (skwir-documents), or the helper's own name (skwir-mermaid-worker) where no package does."
            )
        }
    })?;
    drawn(&worker, source, cancel).map_err(|error| crate::process::explain(&worker, cancel, error))
}

/// [`mermaid`], drawn by the helper at `worker`.
fn drawn(worker: &Path, source: &str, cancel: &CancelToken) -> anyhow::Result<String> {
    // Isolated as the other helpers reading what a file holds are: the
    // diagram, a page's text, comes on its standard input, and is the
    // input it may read too.
    let work = tempfile::tempdir()?;
    let input = work.path().join("diagram.mmd");
    std::fs::write(&input, source)?;
    let mut run =
        crate::sandbox::untrusted(worker, &input, work.path(), crate::sandbox::Otherwise::Run)?;
    let finished = crate::process::run_to_exit(
        &mut run.command,
        Some(source.as_bytes()),
        cancel,
        limits::HELPER_TIMEOUT,
    )?;
    anyhow::ensure!(
        finished.status.success(),
        skwir_core::words!(
            diagram_failed = "The diagram cannot be drawn: { $said }",
            said = finished.stderr.trim(),
            note = "said: what the diagram helper wrote of why (often the diagram's mistake), as it wrote it."
        )
    );
    Ok(String::from_utf8(finished.stdout)?)
}
