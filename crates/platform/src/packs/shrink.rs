//! A pack made smaller from its original (ADR-093 as amended 2026-12-08):
//! the first columns of the original's matrix kept, each row as int8 with
//! one f32 scale, its tokenizer copied as it is, the licence's text and a
//! notice of what was changed beside them (the Apache License's section
//! 4). Every step is exact and defined to the bit (IEEE 754 single
//! precision, rounded half to even), and the matrix's file is laid out as
//! the safetensors library lays it out: the same original makes the same
//! bytes wherever it is made, so a pack made here from its authors' files
//! is the pack Skwir offers, and its pinned hashes check both.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use skwir_core::cancel::CancelToken;
use skwir_core::words;

use super::safetensors::{Header, header_of};
use super::{Manifest, Pack, joined};

/// The file holding the licence's text, in a pack made smaller.
pub const LICENCE_FILE: &str = "LICENSE";
/// The file saying what was changed, in a pack made smaller.
pub const NOTICE_FILE: &str = "NOTICE";

/// Rows of the original read between two looks at the cancel, and two
/// reports of progress.
const ROWS_A_LOOK: usize = 1024;

/// The text of a licence Skwir carries, by its SPDX name: a pack is made
/// only from an original under one of them, the text put beside it.
pub fn licence_text(spdx: &str) -> Option<&'static str> {
    match spdx {
        "Apache-2.0" => Some(include_str!("Apache-2.0.txt")),
        _ => None,
    }
}

/// `row` made int8 into `out` (as long), and its scale returned. The scale
/// is the largest magnitude of the row's values divided by 127; each value
/// is divided by the scale, rounded to the nearest integer, half to even,
/// and kept within −127 and 127. A row whose scale is 0 (zeros, or values
/// so small their scale is none) is kept as zeros. A value is read back as
/// its integer times its row's scale. The values are finite (the caller's
/// to check).
pub fn quantize(row: &[f32], out: &mut [i8]) -> f32 {
    let largest = row.iter().fold(0f32, |m, x| m.max(x.abs()));
    let scale = largest / 127.0;
    if scale == 0.0 {
        out.fill(0);
        return 0.0;
    }
    for (q, x) in out.iter_mut().zip(row) {
        // Kept within ±127, a whole number: the cast loses nothing.
        #[allow(clippy::cast_possible_truncation)]
        {
            *q = (x / scale).round_ties_even().clamp(-127.0, 127.0) as i8;
        }
    }
    scale
}

/// Makes the pack `offer` describes (its `made`) into the folder `into`
/// from `original`, the original it names, found whole (its hashes the
/// caller's to verify): the original's tokenizer copied, its matrix made
/// smaller ([`quantize`]), the licence's text and the notice beside them.
/// `progress` is told the bytes of the original's matrix read, and their
/// sum. Reads and writes for a while (the original's matrix, whole): off
/// the window's thread.
///
/// # Errors
/// A manifest that does not hold together or names another original, an
/// original's matrix not as a static model's, a file that could not be
/// read or written, a cancel.
pub fn shrink(
    original: &Pack,
    offer: &Manifest,
    into: &Path,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    offer.check()?;
    let (Some(made), Some(model)) = (&offer.made, &offer.static_model) else {
        anyhow::bail!(words!(
            packs_manifest_broken = "the model's description does not hold together"
        ));
    };
    let from = &original.manifest;
    let Some(source) = &from.static_model else {
        anyhow::bail!(words!(
            packs_manifest_broken = "the model's description does not hold together"
        ));
    };
    ensure!(
        from.id == made.from.id
            && from.files.len() == made.from.files.len()
            && from
                .files
                .iter()
                .zip(&made.from.files)
                .all(|(a, b)| a.path == b.path && a.sha256 == b.sha256),
        words!(packs_manifest_broken = "the model's description does not hold together")
    );
    let Some(scales) = &model.scales else {
        anyhow::bail!(words!(
            packs_manifest_broken = "the model's description does not hold together"
        ));
    };
    std::fs::create_dir_all(into).with_context(|| into.display().to_string())?;

    let tokenizer = joined(into, &model.tokenizer);
    if let Some(parent) = tokenizer.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(original.path(&source.tokenizer), &tokenizer)
        .with_context(|| tokenizer.display().to_string())?;

    let (rows, width) = matrix(
        &original.path(&source.matrix),
        &source.tensor,
        made.columns,
        &joined(into, &model.matrix),
        (&model.tensor, scales),
        cancel,
        progress,
    )?;

    let Some(licence) = licence_text(&from.licence) else {
        anyhow::bail!(words!(
            packs_manifest_broken = "the model's description does not hold together"
        ));
    };
    let path = joined(into, LICENCE_FILE);
    std::fs::write(&path, licence).with_context(|| path.display().to_string())?;
    let path = joined(into, NOTICE_FILE);
    std::fs::write(&path, notice(offer, rows, width))
        .with_context(|| path.display().to_string())?;
    Ok(())
}

/// Makes the matrix `to` (the tensors `names`: the values, then their
/// scales) of the first `columns` of the f32 matrix `tensor` of `from`,
/// and says the original's rows and their width.
fn matrix(
    from: &Path,
    tensor: &str,
    columns: usize,
    to: &Path,
    (values, scales): (&str, &str),
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(usize, usize)> {
    let not_static = || {
        words!(
            packs_original_not_static =
                "the original model's matrix is not one Skwir can make smaller",
            note = "Why a model could not be made from its authors' files: their matrix is not of the type or shape its description says."
        )
    };
    let mut file = File::open(from).with_context(|| from.display().to_string())?;
    let original = Header::read(&mut file)
        .and_then(|header| header.tensor(tensor))
        .map_err(|error| {
            tracing::warn!(%error, "the original model's matrix could not be read");
            anyhow::anyhow!(not_static())
        })?;
    let (rows, width) = original.matrix("F32").map_err(|error| {
        tracing::warn!(%error, "the original model's matrix is not one of f32");
        anyhow::anyhow!(not_static())
    })?;
    ensure!(columns > 0 && columns <= width, not_static());

    let header = header_of(&[(scales, "F32", &[rows]), (values, "I8", &[rows, columns])])?;
    let mut out = File::create(to).with_context(|| to.display().to_string())?;
    out.write_all(&header)?;
    let scales_at = header.len() as u64;
    // The scales first, as the library lays them out, known once every
    // row is read: the values written past their room, and they after.
    out.seek(SeekFrom::Start(scales_at + rows as u64 * 4))?;
    let mut written = BufWriter::with_capacity(1 << 20, &mut out);
    file.seek(SeekFrom::Start(original.at))?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut bytes = vec![0u8; width * 4];
    let mut row = vec![0f32; columns];
    let mut quantized = vec![0i8; columns];
    let mut kept = vec![0u8; columns];
    let mut scales_bytes = Vec::with_capacity(rows * 4);
    let total = original.len;
    let row_len = width as u64 * 4;
    for r in 0..rows {
        if r % ROWS_A_LOOK == 0 {
            ensure!(!cancel.is_cancelled(), super::cancelled());
            progress(r as u64 * row_len, total);
        }
        reader.read_exact(&mut bytes)?;
        for (x, b) in row.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *x = f32::from_le_bytes(*b);
        }
        if !row.iter().all(|x| x.is_finite()) {
            tracing::warn!(
                row = r,
                "the original model's matrix holds a value not finite"
            );
            anyhow::bail!(not_static());
        }
        let scale = quantize(&row, &mut quantized);
        scales_bytes.extend_from_slice(&scale.to_le_bytes());
        for (k, q) in kept.iter_mut().zip(&quantized) {
            *k = q.cast_unsigned();
        }
        written.write_all(&kept)?;
    }
    written.flush()?;
    drop(written);
    out.seek(SeekFrom::Start(scales_at))?;
    out.write_all(&scales_bytes)?;
    out.sync_all()?;
    progress(total, total);
    Ok((rows, width))
}

/// What the notice of a pack made smaller says: what it is made from,
/// under which licence, what was changed and how, and the original's
/// files by their hashes. A document beside the model, in English as its
/// licence is, made of the manifest alone (never its addresses, which may
/// move) and of the original's shape: the same for the same pack.
fn notice(offer: &Manifest, rows: usize, width: usize) -> String {
    use std::fmt::Write as _;
    let (Some(made), Some(model)) = (&offer.made, &offer.static_model) else {
        return String::new();
    };
    let from = &made.from;
    let source = from.static_model.as_ref();
    let columns = made.columns;
    let mut text = format!(
        "{id}\n\
         \n\
         Made by Skwir (https://github.com/skwir-org/skwir) from the model\n\
         {from_id} by its authors,\n\
         {from_source},\n\
         which they offer under the licence {licence}: its text is in {LICENCE_FILE}.\n\
         \n\
         What was changed (the Apache License, Version 2.0, section 4):\n\
         \n\
         - {matrix} holds the first {columns} of the {width} values of each of\n\
         \x20 the {rows} rows of the original's tensor {from_tensor}: each row's\n\
         \x20 values as int8 in the tensor {tensor}, and its scale as f32 in the\n\
         \x20 tensor {scales}. A row's scale is the largest magnitude of its values\n\
         \x20 divided by 127; each value is divided by the scale, rounded to the\n\
         \x20 nearest integer (half to even) and kept between -127 and 127, in\n\
         \x20 single precision (IEEE 754). A row whose scale is 0 holds zeros. A\n\
         \x20 value is read back as its integer times its row's scale.\n\
         - {tokenizer} is the original's, unchanged.\n\
         \n\
         The original's files, by their SHA-256:\n\
         \n",
        id = offer.id,
        from_id = from.id,
        from_source = from.source,
        licence = from.licence,
        matrix = model.matrix,
        from_tensor = source.map_or("", |s| s.tensor.as_str()),
        tensor = model.tensor,
        scales = model.scales.as_deref().unwrap_or_default(),
        tokenizer = model.tokenizer,
    );
    for file in &from.files {
        let _ = writeln!(text, "{}  {}", file.sha256, file.path);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rounding at its edges: the largest magnitude is ±127, halves go
    /// to the even integer, a row of zeros (or of values whose scale is
    /// none) is zeros with a scale of 0, and a value is read back within
    /// half a step.
    #[test]
    fn a_row_is_rounded_half_to_even_within_127() {
        let mut q = [0i8; 6];
        // Halves exactly: a scale of 1 (127 the largest), then of 0.5
        // (63.5 the largest, negative: −127, never −128).
        let scale = quantize(&[127.0, 2.5, 3.5, -2.5, -3.5, 0.5], &mut q);
        assert_eq!(scale, 1.0);
        assert_eq!(q, [127, 2, 4, -2, -4, 0]);
        let scale = quantize(&[-63.5, 1.25, 1.75, 0.25, -0.75, 63.5], &mut q);
        assert_eq!(scale, 0.5);
        assert_eq!(q, [-127, 2, 4, 0, -2, 127]);
        // Any row: its largest ±127, each value read back within half a
        // step.
        let row = [0.031f32, -0.2, 0.0007, 0.19, -0.05, 0.0];
        let scale = quantize(&row, &mut q);
        assert_eq!(scale, 0.2f32 / 127.0);
        assert_eq!(q[1], -127);
        for (x, q) in row.iter().zip(q) {
            assert!(
                (f32::from(q) * scale - x).abs() <= scale / 2.0 * 1.0001,
                "{x}"
            );
        }
        // Zeros, and values too small for a scale.
        assert_eq!(quantize(&[0.0, -0.0, 0.0, 0.0, 0.0, 0.0], &mut q), 0.0);
        assert_eq!(q, [0; 6]);
        let tiny = f32::from_bits(1);
        q = [9; 6];
        assert_eq!(quantize(&[tiny, -tiny, 0.0, 0.0, 0.0, 0.0], &mut q), 0.0);
        assert_eq!(q, [0; 6]);
    }

    /// The licence carried is Apache-2.0's text as the Apache Software
    /// Foundation publishes it, the repository's own.
    #[test]
    fn the_licence_carried_is_apache_s_text() {
        use sha2::Digest as _;
        let text = licence_text("Apache-2.0").unwrap();
        assert_eq!(
            super::super::hex(&sha2::Sha256::digest(text.as_bytes())),
            "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"
        );
        assert_eq!(licence_text("MIT"), None);
    }
}
