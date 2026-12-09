//! The safetensors files a pack's matrix is kept in (Hugging Face's
//! format): the header's length (8 bytes, little-endian), the header
//! (JSON: each tensor's type, shape and where its bytes are, counted from
//! the header's end), then the tensors' bytes. Read for a tensor's place
//! ([`Header::tensor`]); written as the format's own library writes it
//! ([`header_of`]), so that a file made twice is the same bytes.

use std::fs::File;
use std::io::Read as _;

use anyhow::{Result, bail, ensure};

/// A header larger than this is no matrix's.
const LARGEST_HEADER: u64 = 100 << 20;

/// The bytes a value takes, of the types a pack's matrix is made of:
/// `F32`, and `I8` for one made smaller (`packs::Made`).
pub fn value_width(dtype: &str) -> Option<usize> {
    match dtype {
        "F32" => Some(4),
        "I8" => Some(1),
        _ => None,
    }
}

/// A tensor of a safetensors file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tensor {
    /// Its type: `F32`, `I8`.
    pub dtype: String,
    pub shape: Vec<usize>,
    /// Where its bytes start in the file.
    pub at: u64,
    /// How many bytes it holds.
    pub len: u64,
}

impl Tensor {
    /// Its rows and their width, where it is a matrix of `dtype`.
    ///
    /// # Errors
    /// Another type, or another shape.
    pub fn matrix(&self, dtype: &str) -> Result<(usize, usize)> {
        ensure!(
            self.dtype == dtype,
            "a tensor of {}, not {dtype}",
            self.dtype
        );
        let [rows, width] = self.shape[..] else {
            bail!("a tensor of {} dimensions, not a matrix", self.shape.len());
        };
        Ok((rows, width))
    }

    /// Its length, where it is a vector of `dtype`.
    ///
    /// # Errors
    /// Another type, or another shape.
    pub fn vector(&self, dtype: &str) -> Result<usize> {
        ensure!(
            self.dtype == dtype,
            "a tensor of {}, not {dtype}",
            self.dtype
        );
        let [len] = self.shape[..] else {
            bail!("a tensor of {} dimensions, not a vector", self.shape.len());
        };
        Ok(len)
    }
}

/// A safetensors file's header.
pub struct Header {
    tensors: serde_json::Map<String, serde_json::Value>,
    /// Where the tensors' bytes start: past the header.
    data: u64,
    /// The file's length.
    file_len: u64,
}

impl Header {
    /// The header of `file`, read from its start.
    ///
    /// # Errors
    /// A file too short, or a header that is not one.
    pub fn read(file: &mut File) -> Result<Header> {
        let mut len = [0u8; 8];
        file.read_exact(&mut len)?;
        let len = u64::from_le_bytes(len);
        ensure!(len <= LARGEST_HEADER, "a safetensors header of {len} bytes");
        let mut header = vec![0; usize::try_from(len)?];
        file.read_exact(&mut header)?;
        let serde_json::Value::Object(tensors) = serde_json::from_slice(&header)? else {
            bail!("a safetensors header that is not a map");
        };
        Ok(Header {
            tensors,
            data: 8 + len,
            file_len: file.metadata()?.len(),
        })
    }

    /// The tensor `name`: of a type a matrix is made of, its bytes its
    /// shape's and within the file.
    ///
    /// # Errors
    /// No such tensor, another type, or bytes not as its shape says.
    pub fn tensor(&self, name: &str) -> Result<Tensor> {
        let Some(tensor) = self.tensors.get(name) else {
            bail!("no tensor {name}");
        };
        let dtype = tensor
            .get("dtype")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let Some(width) = value_width(dtype) else {
            bail!("tensor {name} is of {dtype:?}");
        };
        let shape: Vec<usize> = tensor
            .get("shape")
            .and_then(serde_json::Value::as_array)
            .map(|dims| {
                dims.iter()
                    .filter_map(serde_json::Value::as_u64)
                    .filter_map(|d| usize::try_from(d).ok())
                    .collect()
            })
            .unwrap_or_default();
        let offsets: Vec<u64> = tensor
            .get("data_offsets")
            .and_then(serde_json::Value::as_array)
            .map(|o| o.iter().filter_map(serde_json::Value::as_u64).collect())
            .unwrap_or_default();
        let [begin, end] = offsets[..] else {
            bail!("tensor {name} says not where it is");
        };
        let values = shape
            .iter()
            .try_fold(1usize, |n, d| n.checked_mul(*d))
            .and_then(|n| n.checked_mul(width));
        ensure!(
            end >= begin && values.and_then(|n| u64::try_from(n).ok()) == Some(end - begin),
            "tensor {name}'s bytes are not its shape's"
        );
        // Offsets the file says, as large as it likes: checked, never
        // wrapped round to bytes elsewhere in it.
        let Some(at) = self.data.checked_add(begin).filter(|at| {
            at.checked_add(end - begin)
                .is_some_and(|past| past <= self.file_len)
        }) else {
            bail!("tensor {name} runs past the file");
        };
        Ok(Tensor {
            dtype: dtype.to_owned(),
            shape,
            at,
            len: end - begin,
        })
    }
}

/// The start of a safetensors file of `tensors` (name, type, shape), whose
/// bytes follow it in this order: the header's length and the header, as
/// the format's library writes them. Its order is the library's (the
/// widest type first, then by name, which for `F32` and `I8` is the
/// library's order of types), the header is padded with spaces to a
/// multiple of 8 bytes, and it holds no metadata: two files of the same
/// tensors begin with the same bytes.
///
/// # Errors
/// Tensors not in that order, a type a matrix is not made of, or a name
/// JSON would escape.
pub fn header_of(tensors: &[(&str, &str, &[usize])]) -> Result<Vec<u8>> {
    use std::fmt::Write as _;
    let order = |(name, dtype, _): &(&str, &str, &[usize])| {
        (std::cmp::Reverse(value_width(dtype)), (*name).to_owned())
    };
    ensure!(
        tensors.is_sorted_by_key(order),
        "tensors not in the order the library writes them"
    );
    let mut json = String::from("{");
    let mut at = 0usize;
    for (i, (name, dtype, shape)) in tensors.iter().enumerate() {
        let Some(width) = value_width(dtype) else {
            bail!("a tensor of {dtype:?}");
        };
        ensure!(
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')),
            "a tensor named {name:?}"
        );
        let len = shape.iter().product::<usize>() * width;
        let dims = shape
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = write!(
            json,
            "{comma}\"{name}\":{{\"dtype\":\"{dtype}\",\"shape\":[{dims}],\"data_offsets\":[{at},{end}]}}",
            comma = if i == 0 { "" } else { "," },
            end = at + len,
        );
        at += len;
    }
    json.push('}');
    let padded = json.len().next_multiple_of(8);
    let mut out = (padded as u64).to_le_bytes().to_vec();
    out.extend_from_slice(json.as_bytes());
    out.resize(8 + padded, b' ');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header written is read back: each tensor where it is, of its
    /// type and shape; the header padded with spaces to 8 bytes; tensors
    /// out of the library's order refused.
    #[test]
    fn a_header_written_is_read_back() {
        let header = header_of(&[("scales", "F32", &[3]), ("embeddings", "I8", &[3, 4])]).unwrap();
        let json = r#"{"scales":{"dtype":"F32","shape":[3],"data_offsets":[0,12]},"embeddings":{"dtype":"I8","shape":[3,4],"data_offsets":[12,24]}}"#;
        assert_eq!(header.len() % 8, 0);
        assert_eq!(&header[8..8 + json.len()], json.as_bytes());
        assert!(header[8 + json.len()..].iter().all(|b| *b == b' '));
        assert_eq!(
            u64::from_le_bytes(header[..8].try_into().unwrap()),
            (header.len() - 8) as u64
        );

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.safetensors");
        let mut bytes = header.clone();
        bytes.extend_from_slice(&[0; 24]);
        std::fs::write(&path, &bytes).unwrap();
        let read = Header::read(&mut File::open(&path).unwrap()).unwrap();
        let scales = read.tensor("scales").unwrap();
        assert_eq!(scales.vector("F32").unwrap(), 3);
        assert_eq!((scales.at, scales.len), (header.len() as u64, 12));
        let matrix = read.tensor("embeddings").unwrap();
        assert_eq!(matrix.matrix("I8").unwrap(), (3, 4));
        assert_eq!(matrix.at, header.len() as u64 + 12);
        assert!(matrix.matrix("F32").is_err());
        assert!(read.tensor("weights").is_err());

        // A file cut short of its last tensor.
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        let read = Header::read(&mut File::open(&path).unwrap()).unwrap();
        assert!(read.tensor("embeddings").is_err());

        assert!(header_of(&[("embeddings", "I8", &[3, 4]), ("scales", "F32", &[3])]).is_err());
        assert!(header_of(&[("a\"b", "F32", &[3])]).is_err());
        assert!(header_of(&[("a", "F16", &[3])]).is_err());
    }

    /// Offsets past what a file can hold (a damaged file's, or a made one's)
    /// are refused, never wrapped round to bytes elsewhere in the file.
    #[test]
    fn offsets_past_any_file_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.safetensors");
        let json = |begin: u64| {
            format!(
                r#"{{"scales":{{"dtype":"F32","shape":[2],"data_offsets":[{begin},{}]}}}}"#,
                begin + 8
            )
        };
        // Where the tensors' bytes start, for offsets of twenty digits.
        let data = 8 + json(u64::MAX - 8).len() as u64;
        // The start past the largest offset; the start within it, the end
        // past it; both within it, past the file.
        for begin in [u64::MAX - 8, u64::MAX - data - 4, u64::MAX / 2] {
            let json = json(begin);
            let mut bytes = (json.len() as u64).to_le_bytes().to_vec();
            bytes.extend_from_slice(json.as_bytes());
            bytes.extend_from_slice(&[0; 64]);
            std::fs::write(&path, &bytes).unwrap();
            let read = Header::read(&mut File::open(&path).unwrap()).unwrap();
            let said = read.tensor("scales").unwrap_err().to_string();
            assert_eq!(said, "tensor scales runs past the file", "{begin}");
        }
    }
}
