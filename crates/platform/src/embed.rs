//! The static embedding model of a search by meaning (ADR-094): a token
//! table and its matrix, one row a token, a text's vector the mean of its
//! tokens' rows (model2vec's layout, and sentence-transformers'
//! `StaticEmbedding`). Read in this process, microseconds a name: the
//! tokenizer held, the matrix read by offset, a row at a time, never
//! mapped nor read whole unless asked ([`StaticModel::hold`]), so a model
//! of 500 MB costs what its tokenizer holds.
//!
//! A model is a folder: `tokenizer.json` (Hugging Face's), the matrix in
//! a safetensors file, and what says how they are read ([`Layout`], or
//! model2vec's `config.json`, [`StaticModel::model2vec`]). The matrix is
//! of f32, or of int8 with one f32 scale a row (a pack made smaller,
//! `packs::Made`), each row read back as its values times its scale as it
//! is read; the scales, 4 bytes a token, are held.

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use skwir_core::fs::file::read_exact_at;

use crate::packs::safetensors::Header;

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
    /// The tensor of its scales, one f32 a row, where the matrix is of int8;
    /// none where it is of f32.
    pub scales: Option<String>,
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

/// The matrix: its values, read by offset from its file or held, and how
/// they are kept.
struct Rows {
    bytes: Bytes,
    values: Values,
    count: usize,
    /// Values of a row, as stored.
    width: usize,
}

enum Bytes {
    File {
        file: File,
        /// Where the first row starts.
        at: u64,
    },
    Held(Vec<u8>),
}

/// How a matrix keeps its values.
enum Values {
    F32,
    /// A byte a value, and a scale a row.
    I8 {
        scales: Vec<f32>,
    },
}

impl Values {
    /// The bytes a value takes.
    fn width(&self) -> usize {
        match self {
            Values::F32 => 4,
            Values::I8 { .. } => 1,
        }
    }
}

impl StaticModel {
    /// Opens a model as `layout` says: its tokenizer read, its matrix's
    /// shape checked, nothing of the matrix read but an int8 matrix's
    /// scales.
    ///
    /// # Errors
    /// When a file cannot be read, or says otherwise than a static model
    /// does (a matrix not of f32, or of int8 without its scales, not of two
    /// dimensions, fewer rows than the tokenizer has tokens, fewer columns
    /// than `layout.dims`).
    pub fn open(layout: &Layout) -> Result<Self> {
        let tokenizer = tokenizers::Tokenizer::from_file(&layout.tokenizer)
            .map_err(|e| anyhow::anyhow!("{e}"))
            .with_context(|| format!("reading {}", layout.tokenizer.display()))?;
        let mut file = File::open(&layout.matrix)
            .with_context(|| format!("opening {}", layout.matrix.display()))?;
        let header = Header::read(&mut file)?;
        let matrix = header.tensor(&layout.tensor)?;
        let (values, (count, width)) = match &layout.scales {
            None => (Values::F32, matrix.matrix("F32")?),
            Some(scales) => {
                let shape = matrix.matrix("I8")?;
                let scales = header.tensor(scales)?;
                ensure!(
                    scales.vector("F32")? == shape.0,
                    "{} scales for {} rows",
                    scales.shape[0],
                    shape.0
                );
                let mut bytes = vec![0; usize::try_from(scales.len)?];
                read_exact_at(&file, &mut bytes, scales.at)?;
                let scales = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .collect();
                (Values::I8 { scales }, shape)
            }
        };
        ensure!(
            tokenizer.get_vocab_size(true) <= count,
            "the matrix has {count} rows for {} tokens",
            tokenizer.get_vocab_size(true)
        );
        let unknown = unknown_of(&tokenizer);
        // Never fewer than asked: an index keeps vectors of the length its
        // pack says, and one shorter would fail every vector it is given.
        let dims = layout.dims.unwrap_or(width);
        ensure!(
            (1..=width).contains(&dims),
            "the matrix has {width} columns, where its vectors are to keep {dims}"
        );
        Ok(StaticModel {
            tokenizer,
            rows: Rows {
                bytes: Bytes::File {
                    file,
                    at: matrix.at,
                },
                values,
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
            scales: None,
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
        self.rows.count
    }

    /// Reads the whole matrix into memory: for a run that embeds many
    /// texts at once, where a read a token would cost more than the
    /// matrix's room. [`StaticModel::let_go`] reads by offset again.
    ///
    /// # Errors
    /// When the matrix cannot be read.
    pub fn hold(&mut self) -> Result<()> {
        let rows = &mut self.rows;
        if let Bytes::File { file, at } = &rows.bytes {
            let mut bytes = vec![0; rows.count * rows.width * rows.values.width()];
            read_exact_at(file, &mut bytes, *at)?;
            rows.bytes = Bytes::Held(bytes);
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
        let rows = &self.rows;
        let id = id as usize;
        ensure!(id < rows.count, "token {id} past the matrix");
        let value = rows.values.width();
        let start = id * rows.width * value;
        let len = out.len() * value;
        let read = match &rows.bytes {
            Bytes::Held(held) => &held[start..start + len],
            Bytes::File { file, at } => {
                bytes.resize(len, 0);
                read_exact_at(file, bytes, at + start as u64)?;
                &bytes[..]
            }
        };
        match &rows.values {
            Values::F32 => {
                for (o, b) in out.iter_mut().zip(read.as_chunks::<4>().0) {
                    *o = f32::from_le_bytes(*b);
                }
            }
            Values::I8 { scales } => {
                let scale = scales[id];
                for (o, b) in out.iter_mut().zip(read) {
                    *o = f32::from(b.cast_signed()) * scale;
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

    /// A matrix of int8 with a scale a row reads each row back as its
    /// values times its scale, held or read by offset alike; one whose
    /// scales are missing, or of another length, is refused.
    #[test]
    fn an_int8_matrix_is_read_back_by_its_scales() {
        let dir = tempfile::tempdir().unwrap();
        model(dir.path(), false);
        // Rows (i, 2i, 3i), made int8 as a pack made smaller keeps them.
        let (count, width) = (7, 3);
        let mut scales = Vec::new();
        let mut values = Vec::new();
        let mut expected = Vec::new();
        for i in 0..count {
            #[allow(clippy::cast_precision_loss)]
            let row: Vec<f32> = (1..=width).map(|j| (i * j) as f32).collect();
            let mut q = vec![0i8; width];
            let scale = crate::packs::quantize(&row, &mut q);
            scales.extend_from_slice(&scale.to_le_bytes());
            values.extend(q.iter().map(|v| v.cast_unsigned()));
            expected.push(q.iter().map(|v| f32::from(*v) * scale).collect::<Vec<_>>());
        }
        let mut file = crate::packs::safetensors::header_of(&[
            ("scales", "F32", &[count]),
            ("embeddings", "I8", &[count, width]),
        ])
        .unwrap();
        file.extend_from_slice(&scales);
        file.extend_from_slice(&values);
        let matrix = dir.path().join("int8.safetensors");
        std::fs::write(&matrix, file).unwrap();
        let layout = Layout {
            tokenizer: dir.path().join("tokenizer.json"),
            matrix,
            tensor: "embeddings".to_owned(),
            scales: Some("scales".to_owned()),
            normalize: false,
            dims: None,
        };
        let mut m = StaticModel::open(&layout).unwrap();
        // "summer bill": rows 2 and 6.
        let v = m.embed("summer bill").unwrap().unwrap();
        let mean: Vec<f32> = (0..width)
            .map(|j| [expected[2][j], expected[6][j]].iter().sum::<f32>() / 2.0)
            .collect();
        assert_eq!(v, mean);
        m.hold().unwrap();
        assert_eq!(m.embed("summer bill").unwrap().unwrap(), mean);
        let narrower = StaticModel::open(&Layout {
            dims: Some(2),
            ..layout.clone()
        })
        .unwrap();
        assert_eq!(narrower.embed("summer bill").unwrap().unwrap(), mean[..2]);
        // More columns than the matrix has, or none: refused, never
        // narrowed to what it has.
        for dims in [width + 1, 0] {
            assert!(
                StaticModel::open(&Layout {
                    dims: Some(dims),
                    ..layout.clone()
                })
                .is_err(),
                "{dims} of {width}"
            );
        }

        // Read as f32, or without its scales: refused.
        assert!(
            StaticModel::open(&Layout {
                scales: None,
                ..layout.clone()
            })
            .is_err()
        );
        assert!(
            StaticModel::open(&Layout {
                scales: Some("weights".to_owned()),
                ..layout
            })
            .is_err()
        );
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
