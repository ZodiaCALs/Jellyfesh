//! Makes our model file from the published files (ADR-0030 §5).
//!
//! The input is a folder as Hugging Face publishes a sentence-transformers
//! model: `config.json` (an XLM-RoBERTa encoder), `model.safetensors`,
//! `tokenizer.json` (SentencePiece unigram) and `1_Pooling/config.json`.
//! The output holds the same model with 8-bit layers and 4-bit embedding
//! rows ([`crate::model`]). The same input always gives the same bytes:
//! fixed rounding, tensors and metadata in name order, no time stamps.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use serde_json::Value;

use crate::TextError;
use crate::model::{ModelConfig, Pooling};
use crate::quant::{quantize_q4, quantize_rows_i8};
use crate::safetensors::{self, Header, TensorInfo, Writer};

/// What a conversion needs besides the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// Where the files came from, kept in the output:
    /// `ibm-granite/granite-embedding-107m-multilingual@<revision>`.
    pub source: String,
    /// The most tokens of one text the converted model reads (256).
    pub max_tokens: usize,
}

/// Converts the published model in `input` into our file at `output`, and
/// answers what it wrote.
pub fn convert(input: &Path, output: &Path, options: &Conversion) -> Result<ModelConfig, TextError> {
    let config_json = read_json(&input.join("config.json"))?;
    let pooling = pooling(&input.join("1_Pooling").join("config.json"))?;
    let tokenizer = read_json(&input.join("tokenizer.json"))?;
    let tokens = TokenizerParts::from_json(&tokenizer)?;
    let config = model_config(&config_json, pooling, &tokens, options)?;

    let path = input.join("model.safetensors");
    let mut file = File::open(&path).map_err(|e| TextError::io(format!("opening {}", path.display()), &e))?;
    let header = safetensors::read_header(&mut file)?;
    let mut weights = Weights::new(&mut file, &header);
    let (h, inter) = (config.hidden, config.intermediate);

    let mut out = Writer::new();
    for (key, value) in config.to_metadata() {
        out.metadata(key, value);
    }
    tokens.write(&mut out)?;

    let word = weights.get("embeddings.word_embeddings.weight", &[config.vocab, h])?;
    let (mut packed, mut scales) = (Vec::new(), Vec::new());
    for row in word.chunks_exact(h) {
        quantize_q4(row, &mut packed, &mut scales);
    }
    if scales.iter().any(|&s| s & 0x7c00 == 0x7c00) {
        return Err(TextError::format(
            "an embedding row is too large for half-precision scales",
        ));
    }
    drop(word);
    out.add(
        "embeddings.word.q4",
        safetensors::Dtype::U8,
        &[config.vocab, h / 2],
        packed,
    )?;
    out.add_f16(
        "embeddings.word.scales",
        &[config.vocab, h / crate::quant::BLOCK],
        &scales,
    )?;
    let positions = weights.get(
        "embeddings.position_embeddings.weight",
        &[config.max_positions, h],
    )?;
    out.add_f32("embeddings.position", &[config.max_positions, h], &positions)?;
    let token_type = weights.get_rows("embeddings.token_type_embeddings.weight", h)?;
    out.add_f32("embeddings.token_type", &[h], &token_type[..h])?;
    weights.norm(&mut out, "embeddings.LayerNorm", "embeddings.norm", h)?;

    for i in 0..config.layers {
        let from = format!("encoder.layer.{i}");
        let to = format!("layers.{i}");
        for (src, dst, rows, cols) in [
            ("attention.self.query", "query", h, h),
            ("attention.self.key", "key", h, h),
            ("attention.self.value", "value", h, h),
            ("attention.output.dense", "attention_out", h, h),
            ("intermediate.dense", "up", inter, h),
            ("output.dense", "down", h, inter),
        ] {
            let w = weights.get(&format!("{from}.{src}.weight"), &[rows, cols])?;
            let (q, s) = quantize_rows_i8(&w, cols);
            out.add_i8(&format!("{to}.{dst}.q8"), &[rows, cols], &q)?;
            out.add_f32(&format!("{to}.{dst}.scales"), &[rows], &s)?;
            let b = weights.get(&format!("{from}.{src}.bias"), &[rows])?;
            out.add_f32(&format!("{to}.{dst}.bias"), &[rows], &b)?;
        }
        weights.norm(
            &mut out,
            &format!("{from}.attention.output.LayerNorm"),
            &format!("{to}.attention_norm"),
            h,
        )?;
        weights.norm(
            &mut out,
            &format!("{from}.output.LayerNorm"),
            &format!("{to}.output_norm"),
            h,
        )?;
    }
    out.write(output)?;
    Ok(config)
}

fn read_json(path: &Path) -> Result<Value, TextError> {
    let text = std::fs::read(path).map_err(|e| TextError::io(format!("reading {}", path.display()), &e))?;
    serde_json::from_slice(&text)
        .map_err(|e| TextError::format(format!("{} is not JSON: {e}", path.display())))
}

/// The pooling sentence-transformers' `1_Pooling/config.json` names.
fn pooling(path: &Path) -> Result<Pooling, TextError> {
    let json = read_json(path)?;
    let on = |key: &str| json.get(key).and_then(Value::as_bool).unwrap_or(false);
    match (on("pooling_mode_cls_token"), on("pooling_mode_mean_tokens")) {
        (true, false) => Ok(Pooling::Cls),
        (false, true) => Ok(Pooling::Mean),
        _ => Err(TextError::format(
            "the model pools in a way this version does not run",
        )),
    }
}

fn model_config(
    json: &Value,
    pooling: Pooling,
    tokens: &TokenizerParts,
    options: &Conversion,
) -> Result<ModelConfig, TextError> {
    let text = |key: &str| json.get(key).and_then(Value::as_str);
    let number = |key: &str| -> Result<usize, TextError> {
        json.get(key)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| TextError::format(format!("config.json has no {key}")))
    };
    if text("model_type") != Some("xlm-roberta") {
        return Err(TextError::format(format!(
            "the model type {:?} is not one this version converts",
            text("model_type")
        )));
    }
    if text("hidden_act") != Some("gelu") || text("position_embedding_type").is_some_and(|p| p != "absolute")
    {
        return Err(TextError::format(
            "the model's activation or positions are not BERT's",
        ));
    }
    let vocab = number("vocab_size")?;
    if tokens.pieces.len() > vocab {
        return Err(TextError::format(
            "the tokenizer has more pieces than the model has rows",
        ));
    }
    let config = ModelConfig {
        hidden: number("hidden_size")?,
        layers: number("num_hidden_layers")?,
        heads: number("num_attention_heads")?,
        intermediate: number("intermediate_size")?,
        vocab,
        max_positions: number("max_position_embeddings")?,
        // XLM-RoBERTa numbers positions from the padding id + 1.
        position_offset: number("pad_token_id")? + 1,
        layer_norm_eps: json
            .get("layer_norm_eps")
            .and_then(Value::as_f64)
            .ok_or_else(|| TextError::format("config.json has no layer_norm_eps"))?
            as f32,
        pooling,
        max_tokens: options.max_tokens,
        bos: tokens.bos,
        eos: tokens.eos,
        unk: tokens.unk,
        source: options.source.clone(),
    };
    config.check()?;
    Ok(config)
}

/// The tokenizer as our file keeps it.
struct TokenizerParts {
    pieces: Vec<String>,
    scores: Vec<f32>,
    special: Vec<u32>,
    unk: u32,
    bos: u32,
    eos: u32,
}

impl TokenizerParts {
    fn from_json(json: &Value) -> Result<TokenizerParts, TextError> {
        let model = &json["model"];
        if model["type"].as_str() != Some("Unigram") {
            return Err(TextError::format(
                "the tokenizer is not a SentencePiece unigram tokenizer",
            ));
        }
        if !has_metaspace(&json["pre_tokenizer"]) {
            return Err(TextError::format("the tokenizer does not mark spaces with ▁"));
        }
        let vocab = model["vocab"]
            .as_array()
            .ok_or_else(|| TextError::format("the tokenizer has no vocabulary"))?;
        let mut pieces = Vec::with_capacity(vocab.len());
        let mut scores = Vec::with_capacity(vocab.len());
        for entry in vocab {
            let piece = entry[0].as_str();
            let score = entry[1].as_f64();
            let (Some(piece), Some(score)) = (piece, score) else {
                return Err(TextError::format("a vocabulary entry is not a piece and a score"));
            };
            pieces.push(piece.to_owned());
            scores.push(score as f32);
        }
        let id_of = |piece: &str| {
            pieces
                .iter()
                .position(|p| p == piece)
                .map(|i| i as u32)
                .ok_or_else(|| TextError::format(format!("the tokenizer has no {piece}")))
        };
        let unk = model["unk_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| TextError::format("the tokenizer names no unknown token"))?;
        let mut special: Vec<u32> = json["added_tokens"]
            .as_array()
            .map(|added| {
                added
                    .iter()
                    .filter(|t| t["special"].as_bool() == Some(true))
                    .filter_map(|t| t["id"].as_u64().and_then(|id| u32::try_from(id).ok()))
                    .collect()
            })
            .unwrap_or_default();
        special.sort_unstable();
        special.dedup();
        Ok(TokenizerParts {
            bos: id_of("<s>")?,
            eos: id_of("</s>")?,
            pieces,
            scores,
            special,
            unk,
        })
    }

    fn write(&self, out: &mut Writer) -> Result<(), TextError> {
        // The check runs the same code the app will.
        crate::Tokenizer::new(
            &self.pieces,
            &self.scores,
            &self.special,
            self.unk,
            self.bos,
            self.eos,
        )?;
        let mut bytes = Vec::new();
        let mut offsets = vec![0i32];
        for piece in &self.pieces {
            bytes.extend_from_slice(piece.as_bytes());
            offsets.push(
                i32::try_from(bytes.len()).map_err(|_| TextError::format("the vocabulary is too large"))?,
            );
        }
        let special: Vec<i32> = self.special.iter().map(|&id| id as i32).collect();
        out.add("tokenizer.pieces", safetensors::Dtype::U8, &[bytes.len()], bytes)?;
        out.add_i32("tokenizer.offsets", &[offsets.len()], &offsets)?;
        out.add_f32("tokenizer.scores", &[self.scores.len()], &self.scores)?;
        out.add_i32("tokenizer.special", &[special.len()], &special)
    }
}

/// Whether a pre-tokenizer (or a sequence of them) marks spaces with `▁`.
fn has_metaspace(value: &Value) -> bool {
    match value["type"].as_str() {
        Some("Metaspace") => value["replacement"].as_str() == Some("\u{2581}"),
        Some("Sequence") => value["pretokenizers"]
            .as_array()
            .is_some_and(|all| all.iter().any(has_metaspace)),
        _ => false,
    }
}

/// The published weights, by their names without a model prefix.
struct Weights<'a> {
    file: &'a mut File,
    names: BTreeMap<String, TensorInfo>,
}

impl<'a> Weights<'a> {
    fn new(file: &'a mut File, header: &Header) -> Weights<'a> {
        const PREFIXES: [&str; 3] = ["roberta.", "model.", "0.auto_model."];
        let names = header
            .tensors
            .iter()
            .map(|(name, info)| {
                let bare = PREFIXES.iter().find_map(|p| name.strip_prefix(p)).unwrap_or(name);
                (bare.to_owned(), info.clone())
            })
            .collect();
        Weights { file, names }
    }

    fn info(&self, name: &str) -> Result<TensorInfo, TextError> {
        self.names
            .get(name)
            .cloned()
            .ok_or_else(|| TextError::format(format!("the model has no tensor {name}")))
    }

    /// A tensor of exactly this shape, as `f32`, every value finite.
    fn get(&mut self, name: &str, shape: &[usize]) -> Result<Vec<f32>, TextError> {
        let info = self.info(name)?;
        if info.shape != shape {
            return Err(TextError::format(format!(
                "the tensor {name} is {:?}, not {shape:?}",
                info.shape
            )));
        }
        self.read(name, &info)
    }

    /// A tensor of rows of `width` values (any number of rows, at least one).
    fn get_rows(&mut self, name: &str, width: usize) -> Result<Vec<f32>, TextError> {
        let info = self.info(name)?;
        if info.shape.len() != 2 || info.shape[1] != width || info.shape[0] == 0 {
            return Err(TextError::format(format!(
                "the tensor {name} is {:?}",
                info.shape
            )));
        }
        self.read(name, &info)
    }

    fn read(&mut self, name: &str, info: &TensorInfo) -> Result<Vec<f32>, TextError> {
        let values = safetensors::read_f32(self.file, info)?;
        if values.iter().any(|v| !v.is_finite()) {
            return Err(TextError::format(format!(
                "the tensor {name} holds a value that is not a number"
            )));
        }
        Ok(values)
    }

    fn norm(&mut self, out: &mut Writer, from: &str, to: &str, hidden: usize) -> Result<(), TextError> {
        for part in ["weight", "bias"] {
            let values = self.get(&format!("{from}.{part}"), &[hidden])?;
            out.add_f32(&format!("{to}.{part}"), &[hidden], &values)?;
        }
        Ok(())
    }
}
