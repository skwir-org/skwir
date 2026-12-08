//! The static embedding model of a search by meaning (ADR-094): a token
//! table and its matrix, one row a token, a text's vector the mean of its
//! tokens' rows (model2vec's layout, and sentence-transformers'
//! `StaticEmbedding`). Read in this process, microseconds a name: the
//! tokenizer held, the matrix read by offset, a row at a time, never
//! mapped nor read whole unless asked ([`StaticModel::hold`]), so a model
//! of 500 MB costs what its tokenizer holds.
//!
//! A model is a folder: `tokenizer.json` (Hugging Face's), the matrix in
//! a safetensors file (f32), and what says how they are read
//! ([`Layout`], or model2vec's `config.json`, [`StaticModel::model2vec`]).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

/// How a model's files are read.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Hugging Face's `tokenizer.json`.
    pub tokenizer: PathBuf,
    /// The safetensors file holding the matrix.
    pub matrix: PathBuf,
    /// The matrix's name in it: `embeddings` (model2vec),
    /// `embedding.weight` (sentence-transformers).
    pub tensor: String,
    /// Whether a text's vector is made of length 1 (model2vec's
    /// `normalize`). A search compares by cosine, which this changes not.
    pub normalize: bool,
    /// The dimensions kept, the first ones (a Matryoshka model's), or all.
    pub dims: Option<usize>,
}

/// A static embedding model, ready to embed.
pub struct StaticModel {
    tokenizer: tokenizers::Tokenizer,
    rows: Rows,
    /// The tokenizer's unknown token, left out of a text's mean as
    /// model2vec leaves it out.
    unknown: Option<u32>,
    normalize: bool,
    /// The dimensions a vector keeps (`Layout::dims`), of the row's.
    dims: usize,
}

/// The matrix: read by offset from its file, or held.
enum Rows {
    File {
        file: File,
        /// Where the first row starts.
        at: u64,
        count: usize,
        /// Of a row, as stored.
        width: usize,
    },
    Held {
        values: Vec<f32>,
        count: usize,
        width: usize,
    },
}

impl StaticModel {
    /// Opens a model as `layout` says: its tokenizer read, its matrix's
    /// shape checked, nothing of the matrix read.
    ///
    /// # Errors
    /// When a file cannot be read, or says otherwise than a static model
    /// does (a matrix not of f32, not of two dimensions, fewer rows than
    /// the tokenizer has tokens).
    pub fn open(layout: &Layout) -> Result<Self> {
        let tokenizer = tokenizers::Tokenizer::from_file(&layout.tokenizer)
            .map_err(|e| anyhow::anyhow!("{e}"))
            .with_context(|| format!("reading {}", layout.tokenizer.display()))?;
        let mut file = File::open(&layout.matrix)
            .with_context(|| format!("opening {}", layout.matrix.display()))?;
        let (at, count, width) = tensor_of(&mut file, &layout.tensor)?;
        ensure!(
            tokenizer.get_vocab_size(true) <= count,
            "the matrix has {count} rows for {} tokens",
            tokenizer.get_vocab_size(true)
        );
        let unknown = unknown_of(&tokenizer);
        let dims = layout.dims.map_or(width, |dims| dims.min(width));
        Ok(StaticModel {
            tokenizer,
            rows: Rows::File {
                file,
                at,
                count,
                width,
            },
            unknown,
            normalize: layout.normalize,
            dims,
        })
    }

    /// Opens a model2vec folder: `config.json` (its `normalize`),
    /// `tokenizer.json` and `model.safetensors`.
    ///
    /// # Errors
    /// As [`StaticModel::open`], and when `config.json` cannot be read.
    pub fn model2vec(dir: &Path) -> Result<Self> {
        let config: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("config.json"))
                .with_context(|| format!("reading {}", dir.join("config.json").display()))?,
        )?;
        let normalize = config
            .get("normalize")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        Self::open(&Layout {
            tokenizer: dir.join("tokenizer.json"),
            matrix: dir.join("model.safetensors"),
            tensor: "embeddings".to_owned(),
            normalize,
            dims: None,
        })
    }

    /// The length of the vectors it makes.
    pub fn dims(&self) -> usize {
        self.dims
    }

    /// How many tokens its table holds.
    pub fn tokens(&self) -> usize {
        match &self.rows {
            Rows::File { count, .. } | Rows::Held { count, .. } => *count,
        }
    }

    /// Reads the whole matrix into memory: for a run that embeds many
    /// texts at once, where a read a token would cost more than the
    /// matrix's room. [`StaticModel::let_go`] reads by offset again.
    ///
    /// # Errors
    /// When the matrix cannot be read.
    pub fn hold(&mut self) -> Result<()> {
        if let Rows::File {
            file,
            at,
            count,
            width,
        } = &self.rows
        {
            let mut bytes = vec![0; count * width * 4];
            read_exact_at(file, &mut bytes, *at)?;
            let values = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            self.rows = Rows::Held {
                values,
                count: *count,
                width: *width,
            };
        }
        Ok(())
    }

    /// The tokens of `text`, as its vector is made of them: the
    /// tokenizer's, without the special tokens nor the unknown one.
    ///
    /// # Errors
    /// When the tokenizer fails.
    pub fn token_ids(&self, text: &str) -> Result<Vec<u32>> {
        let encoding = self
            .tokenizer
            .encode_fast(text, false)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(encoding
            .get_ids()
            .iter()
            .copied()
            .filter(|id| Some(*id) != self.unknown)
            .collect())
    }

    /// The vector of `text`: the mean of its tokens' rows, of length 1
    /// where the model says so. `None` where it holds no token the table
    /// knows (nothing but unknown words, or nothing).
    ///
    /// # Errors
    /// When the tokenizer fails or a row cannot be read.
    pub fn embed(&self, text: &str) -> Result<Option<Vec<f32>>> {
        let ids = self.token_ids(text)?;
        if ids.is_empty() {
            return Ok(None);
        }
        let mut sum = vec![0f32; self.dims];
        let mut row = vec![0f32; self.dims];
        let mut bytes = Vec::new();
        for id in &ids {
            self.row(*id, &mut row, &mut bytes)?;
            for (s, r) in sum.iter_mut().zip(&row) {
                *s += r;
            }
        }
        // Dimensions of 256 to 1024, rows of a few tokens: exact as f32.
        #[allow(clippy::cast_precision_loss)]
        let n = ids.len() as f32;
        for s in &mut sum {
            *s /= n;
        }
        if self.normalize {
            unit(&mut sum);
        }
        Ok(Some(sum))
    }

    /// Row `id`'s first [`StaticModel::dims`] values into `out`.
    fn row(&self, id: u32, out: &mut [f32], bytes: &mut Vec<u8>) -> Result<()> {
        let id = id as usize;
        match &self.rows {
            Rows::Held {
                values,
                count,
                width,
            } => {
                ensure!(id < *count, "token {id} past the matrix");
                out.copy_from_slice(&values[id * width..id * width + out.len()]);
            }
            Rows::File {
                file,
                at,
                count,
                width,
            } => {
                ensure!(id < *count, "token {id} past the matrix");
                bytes.resize(out.len() * 4, 0);
                read_exact_at(file, bytes, at + (id * width * 4) as u64)?;
                for (o, b) in out.iter_mut().zip(bytes.as_chunks::<4>().0) {
                    *o = f32::from_le_bytes(*b);
                }
            }
        }
        Ok(())
    }
}

/// Makes `v` of length 1, where it has a length.
pub fn unit(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in v {
            *x /= norm;
        }
    }
}

/// The unknown token's id, where the tokenizer's model names one.
fn unknown_of(tokenizer: &tokenizers::Tokenizer) -> Option<u32> {
    // WordPiece's `[UNK]`, a SentencePiece model's `<unk>` or `[UNK]`.
    ["[UNK]", "<unk>"]
        .iter()
        .find_map(|token| tokenizer.token_to_id(token))
}

/// Where `name`'s values start in a safetensors file, and its shape (rows,
/// width): a header's length (8 bytes, little-endian), the header (JSON),
/// then the data its offsets name.
fn tensor_of(file: &mut File, name: &str) -> Result<(u64, usize, usize)> {
    let mut len = [0u8; 8];
    file.read_exact(&mut len)?;
    let len = u64::from_le_bytes(len);
    ensure!(len <= 100 << 20, "a safetensors header of {len} bytes");
    let mut header = vec![0; usize::try_from(len)?];
    file.read_exact(&mut header)?;
    let header: serde_json::Value = serde_json::from_slice(&header)?;
    let Some(tensor) = header.get(name) else {
        bail!("no tensor {name}");
    };
    let dtype = tensor.get("dtype").and_then(serde_json::Value::as_str);
    ensure!(dtype == Some("F32"), "tensor {name} is {dtype:?}, not F32");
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
    let [count, width] = shape[..] else {
        bail!("tensor {name} is not a matrix");
    };
    let offsets: Vec<u64> = tensor
        .get("data_offsets")
        .and_then(serde_json::Value::as_array)
        .map(|o| o.iter().filter_map(serde_json::Value::as_u64).collect())
        .unwrap_or_default();
    let [begin, end] = offsets[..] else {
        bail!("tensor {name} says not where it is");
    };
    ensure!(
        end - begin == (count * width * 4) as u64,
        "tensor {name}'s data is not its shape"
    );
    let at = 8 + len + begin;
    ensure!(
        file.metadata()?.len() >= at + (end - begin),
        "tensor {name} runs past the file"
    );
    Ok((at, count, width))
}

/// Fills `buf` from `file` at `offset`, whatever the file's position, so
/// that threads read one file at once.
fn read_exact_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
    }
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < buf.len() {
            let n = std::os::windows::fs::FileExt::seek_read(
                file,
                &mut buf[done..],
                offset + done as u64,
            )?;
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            done += n;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `WordPiece` tokenizer of a few words, and a matrix of a row each.
    fn model(dir: &Path, normalize: bool) -> StaticModel {
        let vocab = ["[PAD]", "[UNK]", "summer", "note", "##s", "été", "bill"];
        let vocab_json: serde_json::Map<String, serde_json::Value> = vocab
            .iter()
            .enumerate()
            .map(|(i, t)| ((*t).to_owned(), serde_json::json!(i)))
            .collect();
        let tokenizer = serde_json::json!({
            "version": "1.0",
            "truncation": null,
            "padding": null,
            "added_tokens": [],
            "normalizer": {"type": "BertNormalizer", "clean_text": true,
                "handle_chinese_chars": true, "strip_accents": null, "lowercase": true},
            "pre_tokenizer": {"type": "BertPreTokenizer"},
            "post_processor": null,
            "decoder": null,
            "model": {"type": "WordPiece", "unk_token": "[UNK]",
                "continuing_subword_prefix": "##", "max_input_chars_per_word": 100,
                "vocab": vocab_json}
        });
        std::fs::write(dir.join("tokenizer.json"), tokenizer.to_string()).unwrap();
        // Row i: (i, 2i, 3i).
        let width = 3;
        let mut data = Vec::new();
        for i in 0..vocab.len() {
            for j in 1..=width {
                #[allow(clippy::cast_precision_loss)]
                data.extend_from_slice(&((i * j) as f32).to_le_bytes());
            }
        }
        let header = serde_json::json!({
            "embeddings": {"dtype": "F32", "shape": [vocab.len(), width],
                "data_offsets": [0, data.len()]}
        })
        .to_string();
        let mut file = (header.len() as u64).to_le_bytes().to_vec();
        file.extend_from_slice(header.as_bytes());
        file.extend_from_slice(&data);
        std::fs::write(dir.join("model.safetensors"), file).unwrap();
        std::fs::write(
            dir.join("config.json"),
            serde_json::json!({"normalize": normalize}).to_string(),
        )
        .unwrap();
        StaticModel::model2vec(dir).unwrap()
    }

    /// A text's vector is the mean of its known tokens' rows, the unknown
    /// left out; one of no known token has none; held or read by offset
    /// alike.
    #[test]
    fn a_vector_is_the_mean_of_the_known_tokens_rows() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = model(dir.path(), false);
        assert_eq!(m.dims(), 3);
        assert_eq!(m.tokens(), 7);
        // "Summer notes": summer (2), note (3), ##s (4); "zzz" unknown.
        assert_eq!(m.token_ids("Summer notes zzz").unwrap(), [2, 3, 4]);
        let v = m.embed("Summer notes zzz").unwrap().unwrap();
        assert_eq!(v, [3.0, 6.0, 9.0]);
        assert_eq!(m.embed("zzz qqq").unwrap(), None);
        assert_eq!(m.embed("").unwrap(), None);
        m.hold().unwrap();
        assert_eq!(m.embed("Summer notes zzz").unwrap().unwrap(), v);
    }

    /// A model that says so makes vectors of length 1.
    #[test]
    fn a_normalized_model_makes_unit_vectors() {
        let dir = tempfile::tempdir().unwrap();
        let m = model(dir.path(), true);
        let v = m.embed("été bill").unwrap().unwrap();
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }

    /// A matrix of another type, or shorter than its file says, is
    /// refused when opened.
    #[test]
    fn a_matrix_not_as_said_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        model(dir.path(), false);
        let path = dir.path().join("model.safetensors");
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 4]).unwrap();
        assert!(StaticModel::model2vec(dir.path()).is_err());
        let header = serde_json::json!({
            "embeddings": {"dtype": "F16", "shape": [7, 3], "data_offsets": [0, 42]}
        })
        .to_string();
        let mut file = (header.len() as u64).to_le_bytes().to_vec();
        file.extend_from_slice(header.as_bytes());
        file.extend_from_slice(&[0; 42]);
        std::fs::write(&path, file).unwrap();
        assert!(StaticModel::model2vec(dir.path()).is_err());
    }
}
