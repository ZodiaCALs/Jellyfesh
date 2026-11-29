//! Our model file and the model it holds.
//!
//! A safetensors file whose metadata says `format = "jellyfesh-text-1"` and
//! describes the encoder; its tensors:
//!
//! | Tensor | Type | Shape |
//! | --- | --- | --- |
//! | `tokenizer.pieces` | U8 | the pieces' UTF-8, one after another |
//! | `tokenizer.offsets` | I32 | vocabulary + 1: where each piece starts, then the end |
//! | `tokenizer.scores` | F32 | vocabulary |
//! | `tokenizer.special` | I32 | the ids that never match text |
//! | `embeddings.word.q4` | U8 | vocabulary × hidden / 2 (4-bit, see `quant`) |
//! | `embeddings.word.scales` | F16 | vocabulary × hidden / 32 |
//! | `embeddings.position` | F32 | positions × hidden |
//! | `embeddings.token_type` | F32 | hidden |
//! | `embeddings.norm.{weight,bias}` | F32 | hidden |
//! | `layers.{i}.{query,key,value,attention_out,up,down}.q8` | I8 | out × in |
//! | `layers.{i}.{…}.scales`, `.bias` | F32 | out |
//! | `layers.{i}.{attention_norm,output_norm}.{weight,bias}` | F32 | hidden |
//!
//! Embedding rows stay in the file and are read as tokens need them, so the
//! model in memory is its layers (8-bit) and a cache of recent rows.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::encoder::{Encoder, Layer, Linear, Norm, Scratch};
use crate::quant::{BLOCK, dequantize_q4};
use crate::safetensors::{self, Dtype, Header, TensorInfo};
use crate::{TextError, Tokenizer, default_threads};

/// The `format` metadata value of our model files.
pub const FORMAT: &str = "jellyfesh-text-1";
/// Embedding rows kept in memory.
const ROW_CACHE: usize = 8192;

/// How a text's vector is taken from the encoder's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pooling {
    /// The first token's (`<s>`): Granite's.
    Cls,
    /// The mean over every token.
    Mean,
}

impl Pooling {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Pooling::Cls => "cls",
            Pooling::Mean => "mean",
        }
    }
}

/// What the model file says about the encoder.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelConfig {
    pub hidden: usize,
    pub layers: usize,
    pub heads: usize,
    pub intermediate: usize,
    pub vocab: usize,
    pub max_positions: usize,
    /// The position of the first token (XLM-RoBERTa counts from the padding id + 1).
    pub position_offset: usize,
    pub layer_norm_eps: f32,
    pub pooling: Pooling,
    /// The most tokens of one text the model reads, `<s>` and `</s>` included.
    pub max_tokens: usize,
    pub bos: u32,
    pub eos: u32,
    pub unk: u32,
    /// Where the weights came from.
    pub source: String,
}

impl ModelConfig {
    pub(crate) fn to_metadata(&self) -> BTreeMap<&'static str, String> {
        BTreeMap::from([
            ("format", FORMAT.to_owned()),
            ("architecture", "xlm-roberta".to_owned()),
            ("hidden", self.hidden.to_string()),
            ("layers", self.layers.to_string()),
            ("heads", self.heads.to_string()),
            ("intermediate", self.intermediate.to_string()),
            ("vocab", self.vocab.to_string()),
            ("max_positions", self.max_positions.to_string()),
            ("position_offset", self.position_offset.to_string()),
            ("layer_norm_eps", self.layer_norm_eps.to_string()),
            ("pooling", self.pooling.name().to_owned()),
            ("max_tokens", self.max_tokens.to_string()),
            ("bos", self.bos.to_string()),
            ("eos", self.eos.to_string()),
            ("unk", self.unk.to_string()),
            ("source", self.source.clone()),
        ])
    }

    fn from_metadata(meta: &BTreeMap<String, String>) -> Result<ModelConfig, TextError> {
        let text = |key: &str| {
            meta.get(key)
                .map(String::as_str)
                .ok_or_else(|| TextError::format(format!("the model file has no {key}")))
        };
        let number = |key: &str| -> Result<usize, TextError> {
            text(key)?
                .parse()
                .map_err(|_| TextError::format(format!("the model file's {key} is not a number")))
        };
        let id = |key: &str| -> Result<u32, TextError> {
            u32::try_from(number(key)?).map_err(|_| TextError::format(format!("{key} is too large")))
        };
        if text("format")? != FORMAT {
            return Err(TextError::format(format!(
                "not a Jellyfesh text model (format {:?})",
                text("format")?
            )));
        }
        if text("architecture")? != "xlm-roberta" {
            return Err(TextError::format(
                "the model's architecture is not one this version runs",
            ));
        }
        let pooling = match text("pooling")? {
            "cls" => Pooling::Cls,
            "mean" => Pooling::Mean,
            other => return Err(TextError::format(format!("unknown pooling {other:?}"))),
        };
        let config = ModelConfig {
            hidden: number("hidden")?,
            layers: number("layers")?,
            heads: number("heads")?,
            intermediate: number("intermediate")?,
            vocab: number("vocab")?,
            max_positions: number("max_positions")?,
            position_offset: number("position_offset")?,
            layer_norm_eps: text("layer_norm_eps")?
                .parse()
                .map_err(|_| TextError::format("layer_norm_eps is not a number"))?,
            pooling,
            max_tokens: number("max_tokens")?,
            bos: id("bos")?,
            eos: id("eos")?,
            unk: id("unk")?,
            source: text("source").unwrap_or_default().to_owned(),
        };
        config.check()?;
        Ok(config)
    }

    /// Whether the numbers fit together.
    pub(crate) fn check(&self) -> Result<(), TextError> {
        let ok = self.hidden > 0
            && self.heads > 0
            && self.hidden.is_multiple_of(self.heads)
            && self.hidden.is_multiple_of(BLOCK)
            && self.intermediate > 0
            && self.vocab > 0
            && self.max_tokens >= 2
            && self.max_tokens + self.position_offset <= self.max_positions
            && self.layer_norm_eps > 0.0
            && [self.bos, self.eos, self.unk]
                .iter()
                .all(|&id| (id as usize) < self.vocab);
        if ok {
            Ok(())
        } else {
            Err(TextError::format("the model's sizes do not fit together"))
        }
    }
}

/// A text model, open and ready to embed.
#[derive(Debug)]
pub struct TextModel {
    config: ModelConfig,
    tokenizer: Tokenizer,
    encoder: Encoder,
}

impl TextModel {
    /// Opens our model file at `path`. Reads the layers into memory (8-bit);
    /// embedding rows are read later, as texts need them.
    pub fn open(path: &Path) -> Result<TextModel, TextError> {
        let mut file =
            File::open(path).map_err(|e| TextError::io(format!("opening {}", path.display()), &e))?;
        let header = safetensors::read_header(&mut file)?;
        let config = ModelConfig::from_metadata(&header.metadata)?;
        let (h, v) = (config.hidden, config.vocab);
        let mut read = Reader {
            file: &mut file,
            header: &header,
        };

        let tokenizer = read.tokenizer(&config)?;
        let q4 = read.expect("embeddings.word.q4", Dtype::U8, &[v, h / 2])?.start;
        let scales = read
            .expect("embeddings.word.scales", Dtype::F16, &[v, h / BLOCK])?
            .start;
        let positions = read.f32("embeddings.position", &[config.max_positions, h])?;
        let token_type = read.f32("embeddings.token_type", &[h])?;
        let norm = read.norm("embeddings.norm", h)?;
        let layers = (0..config.layers)
            .map(|i| {
                let p = format!("layers.{i}");
                Ok(Layer {
                    query: read.linear(&format!("{p}.query"), h, h)?,
                    key: read.linear(&format!("{p}.key"), h, h)?,
                    value: read.linear(&format!("{p}.value"), h, h)?,
                    attention_out: read.linear(&format!("{p}.attention_out"), h, h)?,
                    attention_norm: read.norm(&format!("{p}.attention_norm"), h)?,
                    up: read.linear(&format!("{p}.up"), config.intermediate, h)?,
                    down: read.linear(&format!("{p}.down"), h, config.intermediate)?,
                    output_norm: read.norm(&format!("{p}.output_norm"), h)?,
                })
            })
            .collect::<Result<Vec<_>, TextError>>()?;
        let rows = EmbeddingRows {
            file: Mutex::new(file),
            q4_start: q4,
            scales_start: scales,
            hidden: h,
            vocab: v,
            cache: Mutex::new(HashMap::new()),
        };
        let encoder = Encoder {
            config: config.clone(),
            rows,
            positions,
            token_type,
            norm,
            layers,
        };
        Ok(TextModel {
            config,
            tokenizer,
            encoder,
        })
    }

    pub fn config(&self) -> &ModelConfig {
        &self.config
    }

    /// The length of the vectors.
    pub fn dimensions(&self) -> usize {
        self.config.hidden
    }

    /// The token ids the model reads for `text`.
    pub fn tokenize(&self, text: &str) -> Vec<u32> {
        self.tokenizer.encode(text, self.config.max_tokens)
    }

    /// One unit-length vector per text, in order. Texts longer than the
    /// model reads are cut. Runs on `threads` threads (by default
    /// [`default_threads`]), one text at a time each; setting `cancel` stops
    /// it with [`TextError::Cancelled`].
    pub fn embed(
        &self,
        texts: &[&str],
        threads: Option<usize>,
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextError> {
        let ids: Vec<Vec<u32>> = texts.iter().map(|t| self.tokenize(t)).collect();
        let n = ids.len();
        let threads = threads.unwrap_or_else(default_threads).clamp(1, n.max(1));
        if threads == 1 {
            let mut scratch = Scratch::default();
            return ids
                .iter()
                .map(|ids| self.encoder.run(ids, &mut scratch, cancel))
                .collect();
        }
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<Vec<f32>>>> = Mutex::new(vec![None; n]);
        let failure: Mutex<Option<TextError>> = Mutex::new(None);
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    let mut scratch = Scratch::default();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n || cancel.load(Ordering::Relaxed) {
                            return;
                        }
                        match self.encoder.run(&ids[i], &mut scratch, cancel) {
                            Ok(v) => results.lock().unwrap_or_else(PoisonError::into_inner)[i] = Some(v),
                            Err(e) => {
                                failure
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .get_or_insert(e);
                                next.store(n, Ordering::Relaxed);
                                return;
                            }
                        }
                    }
                });
            }
        });
        if let Some(e) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Err(e);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(TextError::Cancelled);
        }
        results
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
            .into_iter()
            .map(|v| v.ok_or(TextError::Cancelled))
            .collect()
    }
}

/// The embedding rows, read from the file as tokens need them.
#[derive(Debug)]
pub(crate) struct EmbeddingRows {
    file: Mutex<File>,
    q4_start: u64,
    scales_start: u64,
    hidden: usize,
    vocab: usize,
    cache: Mutex<HashMap<u32, Arc<[f32]>>>,
}

impl EmbeddingRows {
    /// Token `id`'s embedding.
    pub(crate) fn row(&self, id: u32) -> Result<Arc<[f32]>, TextError> {
        if id as usize >= self.vocab {
            return Err(TextError::format(format!("token {id} is outside the vocabulary")));
        }
        if let Some(row) = self.cache.lock().unwrap_or_else(PoisonError::into_inner).get(&id) {
            return Ok(Arc::clone(row));
        }
        let q_len = self.hidden / 2;
        let s_len = self.hidden / BLOCK * 2;
        let mut q = vec![0u8; q_len];
        let mut s = vec![0u8; s_len];
        {
            let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
            file.seek(SeekFrom::Start(self.q4_start + u64::from(id) * q_len as u64))
                .and_then(|_| file.read_exact(&mut q))
                .and_then(|()| file.seek(SeekFrom::Start(self.scales_start + u64::from(id) * s_len as u64)))
                .and_then(|_| file.read_exact(&mut s))
                .map_err(|e| TextError::io("reading an embedding row", &e))?;
        }
        let scales: Vec<u16> = s
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let mut row = vec![0f32; self.hidden];
        dequantize_q4(&q, &scales, &mut row);
        let row: Arc<[f32]> = row.into();
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= ROW_CACHE {
            cache.clear();
        }
        cache.insert(id, Arc::clone(&row));
        Ok(row)
    }
}

/// Reads and checks tensors of one file.
struct Reader<'a> {
    file: &'a mut File,
    header: &'a Header,
}

impl Reader<'_> {
    fn expect(&self, name: &str, dtype: Dtype, shape: &[usize]) -> Result<&TensorInfo, TextError> {
        let info = self.header.tensor(name)?;
        if info.dtype != dtype || info.shape != shape {
            return Err(TextError::format(format!(
                "tensor {name} is {} {:?}, not {} {shape:?}",
                info.dtype.name(),
                info.shape,
                dtype.name()
            )));
        }
        Ok(info)
    }

    fn f32(&mut self, name: &str, shape: &[usize]) -> Result<Vec<f32>, TextError> {
        let info = self.expect(name, Dtype::F32, shape)?.clone();
        safetensors::read_f32(self.file, &info)
    }

    fn i32(&mut self, name: &str, len: Option<usize>) -> Result<Vec<i32>, TextError> {
        let info = self.header.tensor(name)?.clone();
        if info.dtype != Dtype::I32 || info.shape.len() != 1 || len.is_some_and(|l| info.shape[0] != l) {
            return Err(TextError::format(format!(
                "tensor {name} has the wrong type or shape"
            )));
        }
        let bytes = safetensors::read_bytes(self.file, &info)?;
        Ok(bytes
            .chunks_exact(4)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect())
    }

    fn linear(&mut self, name: &str, out: usize, inp: usize) -> Result<Linear, TextError> {
        let info = self
            .expect(&format!("{name}.q8"), Dtype::I8, &[out, inp])?
            .clone();
        let q = safetensors::read_bytes(self.file, &info)?
            .into_iter()
            .map(|b| b as i8)
            .collect();
        Ok(Linear {
            out,
            inp,
            q,
            scales: self.f32(&format!("{name}.scales"), &[out])?,
            bias: self.f32(&format!("{name}.bias"), &[out])?,
        })
    }

    fn norm(&mut self, name: &str, hidden: usize) -> Result<Norm, TextError> {
        Ok(Norm {
            weight: self.f32(&format!("{name}.weight"), &[hidden])?,
            bias: self.f32(&format!("{name}.bias"), &[hidden])?,
        })
    }

    fn tokenizer(&mut self, config: &ModelConfig) -> Result<Tokenizer, TextError> {
        let info = self.header.tensor("tokenizer.pieces")?.clone();
        if info.dtype != Dtype::U8 {
            return Err(TextError::format("tokenizer.pieces is not bytes"));
        }
        let bytes = safetensors::read_bytes(self.file, &info)?;
        let offsets = self.i32("tokenizer.offsets", None)?;
        let pieces = offsets
            .windows(2)
            .map(|w| {
                let (a, b) = (usize::try_from(w[0]).ok()?, usize::try_from(w[1]).ok()?);
                String::from_utf8(bytes.get(a..b)?.to_vec()).ok()
            })
            .collect::<Option<Vec<String>>>()
            .filter(|p| {
                offsets.last().and_then(|&l| usize::try_from(l).ok()) == Some(bytes.len()) && !p.is_empty()
            })
            .ok_or_else(|| TextError::format("the tokenizer's pieces are damaged"))?;
        if pieces.len() > config.vocab {
            return Err(TextError::format(
                "the tokenizer has more pieces than the model has rows",
            ));
        }
        let scores = self.f32("tokenizer.scores", &[pieces.len()])?;
        let special: Vec<u32> = self
            .i32("tokenizer.special", None)?
            .into_iter()
            .map(|id| u32::try_from(id).unwrap_or(u32::MAX))
            .collect();
        Tokenizer::new(&pieces, &scores, &special, config.unk, config.bos, config.eos)
    }
}
