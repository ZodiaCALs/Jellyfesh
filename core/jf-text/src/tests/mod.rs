//! A synthetic model in the published layout, and a plain 64-bit reference
//! of the encoder to check the converted model against. Every weight here is
//! made up from a fixed seed: no real model is needed.

mod pipeline;

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use crate::half::f16_to_f32;
use crate::quant::{BLOCK, dequantize_q4};
use crate::safetensors::{self, Dtype, Writer};

/// The synthetic model's sizes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dims {
    pub hidden: usize,
    pub heads: usize,
    pub intermediate: usize,
    pub layers: usize,
    pub vocab: usize,
    pub max_positions: usize,
}

pub(crate) const SMALL: Dims = Dims {
    hidden: 64,
    heads: 4,
    intermediate: 128,
    layers: 2,
    vocab: 24,
    max_positions: 40,
};

/// The tokenizer's pieces (ids 0–3: `<s>`, `<pad>`, `</s>`, `<unk>`; 18: `<mask>`).
pub(crate) const PIECES: &[(&str, f64)] = &[
    ("<s>", 0.0),
    ("<pad>", 0.0),
    ("</s>", 0.0),
    ("<unk>", 0.0),
    ("▁", -2.0),
    ("▁hello", -3.0),
    ("▁he", -4.0),
    ("llo", -4.5),
    ("h", -6.0),
    ("e", -6.0),
    ("l", -6.0),
    ("o", -6.0),
    ("▁world", -3.5),
    ("我", -5.0),
    ("爱", -5.0),
    ("你", -5.0),
    ("爱你", -6.0),
    ("▁我", -5.5),
    ("<mask>", 0.0),
    ("w", -6.0),
    ("r", -6.0),
    ("d", -6.0),
];

/// Pseudo-random numbers in [−1, 1) from a fixed seed (xorshift).
pub(crate) struct Noise(u64);

impl Noise {
    pub(crate) fn new(seed: u64) -> Noise {
        Noise(seed | 1)
    }

    pub(crate) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }

    fn values(&mut self, n: usize, scale: f32, centre: f32) -> Vec<f32> {
        (0..n).map(|_| centre + scale * self.next()).collect()
    }
}

/// Writes a published-style model into `dir` and answers its weights by name.
pub(crate) fn write_published(dir: &Path, d: Dims, pooling: &str, seed: u64) -> BTreeMap<String, Vec<f32>> {
    let mut noise = Noise::new(seed);
    let mut w = BTreeMap::new();
    let h = d.hidden;
    w.insert(
        "embeddings.word_embeddings.weight".to_owned(),
        noise.values(d.vocab * h, 0.5, 0.0),
    );
    w.insert(
        "embeddings.position_embeddings.weight".to_owned(),
        noise.values(d.max_positions * h, 0.1, 0.0),
    );
    w.insert(
        "embeddings.token_type_embeddings.weight".to_owned(),
        noise.values(h, 0.1, 0.0),
    );
    w.insert(
        "embeddings.LayerNorm.weight".to_owned(),
        noise.values(h, 0.1, 1.0),
    );
    w.insert("embeddings.LayerNorm.bias".to_owned(), noise.values(h, 0.05, 0.0));
    for i in 0..d.layers {
        let p = format!("encoder.layer.{i}");
        for (name, rows, cols) in [
            ("attention.self.query", h, h),
            ("attention.self.key", h, h),
            ("attention.self.value", h, h),
            ("attention.output.dense", h, h),
            ("intermediate.dense", d.intermediate, h),
            ("output.dense", h, d.intermediate),
        ] {
            let scale = 1.5 / (cols as f32).sqrt();
            w.insert(
                format!("{p}.{name}.weight"),
                noise.values(rows * cols, scale, 0.0),
            );
            w.insert(format!("{p}.{name}.bias"), noise.values(rows, 0.02, 0.0));
        }
        for norm in ["attention.output.LayerNorm", "output.LayerNorm"] {
            w.insert(format!("{p}.{norm}.weight"), noise.values(h, 0.1, 1.0));
            w.insert(format!("{p}.{norm}.bias"), noise.values(h, 0.05, 0.0));
        }
    }
    let mut file = Writer::new();
    for (name, values) in &w {
        let shape = published_shape(name, d);
        file.add_f32(name, &shape, values).unwrap();
    }
    file.write(&dir.join("model.safetensors")).unwrap();

    let config = json!({
        "model_type": "xlm-roberta",
        "architectures": ["XLMRobertaModel"],
        "hidden_size": h,
        "num_hidden_layers": d.layers,
        "num_attention_heads": d.heads,
        "intermediate_size": d.intermediate,
        "vocab_size": d.vocab,
        "max_position_embeddings": d.max_positions,
        "pad_token_id": 1,
        "layer_norm_eps": 1e-5,
        "hidden_act": "gelu",
        "position_embedding_type": "absolute",
        "type_vocab_size": 1
    });
    std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
    std::fs::create_dir_all(dir.join("1_Pooling")).unwrap();
    let pool = json!({
        "word_embedding_dimension": h,
        "pooling_mode_cls_token": pooling == "cls",
        "pooling_mode_mean_tokens": pooling == "mean"
    });
    std::fs::write(dir.join("1_Pooling").join("config.json"), pool.to_string()).unwrap();
    std::fs::write(dir.join("tokenizer.json"), tokenizer_json().to_string()).unwrap();
    w
}

pub(crate) fn tokenizer_json() -> serde_json::Value {
    let vocab: Vec<serde_json::Value> = PIECES.iter().map(|(p, s)| json!([p, s])).collect();
    let added: Vec<serde_json::Value> = [0, 1, 2, 3, 18]
        .iter()
        .map(|&id| json!({ "id": id, "content": PIECES[id].0, "special": true }))
        .collect();
    json!({
        "version": "1.0",
        "added_tokens": added,
        "normalizer": { "type": "Sequence", "normalizers": [] },
        "pre_tokenizer": { "type": "Metaspace", "replacement": "▁", "prepend_scheme": "always", "split": true },
        "model": { "type": "Unigram", "unk_id": 3, "vocab": vocab, "byte_fallback": false }
    })
}

fn published_shape(name: &str, d: Dims) -> Vec<usize> {
    let h = d.hidden;
    if name.ends_with("word_embeddings.weight") {
        vec![d.vocab, h]
    } else if name.ends_with("position_embeddings.weight") {
        vec![d.max_positions, h]
    } else if name.ends_with("token_type_embeddings.weight") {
        vec![1, h]
    } else if name.contains("LayerNorm") || (name.ends_with(".bias") && !name.contains("intermediate")) {
        vec![h]
    } else if name.contains("intermediate.dense.bias") {
        vec![d.intermediate]
    } else if name.contains("intermediate.dense.weight") {
        vec![d.intermediate, h]
    } else if name.contains("output.dense.weight") && !name.contains("attention") {
        vec![h, d.intermediate]
    } else {
        vec![h, h]
    }
}

/// The weights our converted file holds, back in 64 bits under the
/// published names (the 8-bit and 4-bit values times their scales).
pub(crate) fn dequantized(path: &Path, d: Dims) -> BTreeMap<String, Vec<f64>> {
    let mut file = std::fs::File::open(path).unwrap();
    let header = safetensors::read_header(&mut file).unwrap();
    let mut f32s = |name: &str| safetensors::read_f32(&mut file, header.tensor(name).unwrap()).unwrap();
    let mut out: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let wide = |v: Vec<f32>| v.into_iter().map(f64::from).collect::<Vec<f64>>();
    out.insert(
        "embeddings.position_embeddings.weight".into(),
        wide(f32s("embeddings.position")),
    );
    out.insert(
        "embeddings.token_type_embeddings.weight".into(),
        wide(f32s("embeddings.token_type")),
    );
    out.insert(
        "embeddings.LayerNorm.weight".into(),
        wide(f32s("embeddings.norm.weight")),
    );
    out.insert(
        "embeddings.LayerNorm.bias".into(),
        wide(f32s("embeddings.norm.bias")),
    );
    for i in 0..d.layers {
        for (to, from) in [
            ("attention.output.LayerNorm", "attention_norm"),
            ("output.LayerNorm", "output_norm"),
        ] {
            for part in ["weight", "bias"] {
                out.insert(
                    format!("encoder.layer.{i}.{to}.{part}"),
                    wide(f32s(&format!("layers.{i}.{from}.{part}"))),
                );
            }
        }
        for (to, from) in [
            ("attention.self.query", "query"),
            ("attention.self.key", "key"),
            ("attention.self.value", "value"),
            ("attention.output.dense", "attention_out"),
            ("intermediate.dense", "up"),
            ("output.dense", "down"),
        ] {
            out.insert(
                format!("encoder.layer.{i}.{to}.bias"),
                wide(f32s(&format!("layers.{i}.{from}.bias"))),
            );
            let scales = f32s(&format!("layers.{i}.{from}.scales"));
            out.insert(format!("encoder.layer.{i}.{to}.scales"), wide(scales));
        }
    }
    for i in 0..d.layers {
        for (to, from) in [
            ("attention.self.query", "query"),
            ("attention.self.key", "key"),
            ("attention.self.value", "value"),
            ("attention.output.dense", "attention_out"),
            ("intermediate.dense", "up"),
            ("output.dense", "down"),
        ] {
            let info = header.tensor(&format!("layers.{i}.{from}.q8")).unwrap();
            let cols = info.shape[1];
            let q = safetensors::read_bytes(&mut file, info).unwrap();
            let scales = out.remove(&format!("encoder.layer.{i}.{to}.scales")).unwrap();
            let w: Vec<f64> = q
                .iter()
                .enumerate()
                .map(|(k, &b)| f64::from(b as i8) * scales[k / cols])
                .collect();
            out.insert(format!("encoder.layer.{i}.{to}.weight"), w);
        }
    }
    let q4 = header.tensor("embeddings.word.q4").unwrap();
    assert_eq!(q4.dtype, Dtype::U8);
    let packed = safetensors::read_bytes(&mut file, q4).unwrap();
    let scale_bytes =
        safetensors::read_bytes(&mut file, header.tensor("embeddings.word.scales").unwrap()).unwrap();
    let scales: Vec<u16> = scale_bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    let mut word = vec![0f32; d.vocab * d.hidden];
    for (r, row) in word.chunks_exact_mut(d.hidden).enumerate() {
        dequantize_q4(
            &packed[r * d.hidden / 2..(r + 1) * d.hidden / 2],
            &scales[r * d.hidden / BLOCK..(r + 1) * d.hidden / BLOCK],
            row,
        );
    }
    assert!(f16_to_f32(scales[0]) > 0.0);
    out.insert("embeddings.word_embeddings.weight".into(), wide(word));
    out
}

/// The published weights in 64 bits.
pub(crate) fn widened(weights: &BTreeMap<String, Vec<f32>>) -> BTreeMap<String, Vec<f64>> {
    weights
        .iter()
        .map(|(k, v)| (k.clone(), v.iter().map(|&x| f64::from(x)).collect()))
        .collect()
}

/// The encoder in plain 64-bit arithmetic, straight from the published
/// architecture: the vector for `ids`, unit length.
pub(crate) fn reference(w: &BTreeMap<String, Vec<f64>>, d: Dims, ids: &[u32], mean: bool) -> Vec<f64> {
    let h = d.hidden;
    let t = ids.len();
    let get = |name: &str| w.get(name).unwrap_or_else(|| panic!("{name}"));
    let mut x = vec![0f64; t * h];
    for (i, &id) in ids.iter().enumerate() {
        for k in 0..h {
            x[i * h + k] = get("embeddings.word_embeddings.weight")[id as usize * h + k]
                + get("embeddings.position_embeddings.weight")[(i + 2) * h + k]
                + get("embeddings.token_type_embeddings.weight")[k];
        }
    }
    norm(
        &mut x,
        get("embeddings.LayerNorm.weight"),
        get("embeddings.LayerNorm.bias"),
        h,
    );
    for l in 0..d.layers {
        let p = |n: &str| format!("encoder.layer.{l}.{n}");
        let lin = |x: &[f64], name: &str, out: usize, inp: usize| -> Vec<f64> {
            let wt = get(&p(&format!("{name}.weight")));
            let b = get(&p(&format!("{name}.bias")));
            let rows = x.len() / inp;
            let mut y = vec![0f64; rows * out];
            for r in 0..rows {
                for o in 0..out {
                    y[r * out + o] = b[o] + (0..inp).map(|j| x[r * inp + j] * wt[o * inp + j]).sum::<f64>();
                }
            }
            y
        };
        let q = lin(&x, "attention.self.query", h, h);
        let k = lin(&x, "attention.self.key", h, h);
        let v = lin(&x, "attention.self.value", h, h);
        let dh = h / d.heads;
        let mut ctx = vec![0f64; t * h];
        for head in 0..d.heads {
            for i in 0..t {
                let mut s: Vec<f64> = (0..t)
                    .map(|j| {
                        (0..dh)
                            .map(|c| q[i * h + head * dh + c] * k[j * h + head * dh + c])
                            .sum::<f64>()
                            / (dh as f64).sqrt()
                    })
                    .collect();
                let m = s.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                s.iter_mut().for_each(|e| *e = (*e - m).exp());
                let z: f64 = s.iter().sum();
                for j in 0..t {
                    for c in 0..dh {
                        ctx[i * h + head * dh + c] += s[j] / z * v[j * h + head * dh + c];
                    }
                }
            }
        }
        let a = lin(&ctx, "attention.output.dense", h, h);
        x.iter_mut().zip(&a).for_each(|(x, a)| *x += a);
        norm(
            &mut x,
            get(&p("attention.output.LayerNorm.weight")),
            get(&p("attention.output.LayerNorm.bias")),
            h,
        );
        let mut u = lin(&x, "intermediate.dense", d.intermediate, h);
        u.iter_mut()
            .for_each(|z| *z = 0.5 * *z * (1.0 + erf(*z / std::f64::consts::SQRT_2)));
        let o = lin(&u, "output.dense", h, d.intermediate);
        x.iter_mut().zip(&o).for_each(|(x, o)| *x += o);
        norm(
            &mut x,
            get(&p("output.LayerNorm.weight")),
            get(&p("output.LayerNorm.bias")),
            h,
        );
    }
    let mut pooled: Vec<f64> = if mean {
        (0..h)
            .map(|k| (0..t).map(|i| x[i * h + k]).sum::<f64>() / t as f64)
            .collect()
    } else {
        x[..h].to_vec()
    };
    let n = pooled.iter().map(|v| v * v).sum::<f64>().sqrt();
    pooled.iter_mut().for_each(|v| *v /= n);
    pooled
}

fn norm(x: &mut [f64], w: &[f64], b: &[f64], h: usize) {
    for row in x.chunks_exact_mut(h) {
        let mean = row.iter().sum::<f64>() / h as f64;
        let var = row.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / h as f64;
        for (k, v) in row.iter_mut().enumerate() {
            *v = (*v - mean) / (var + 1e-5).sqrt() * w[k] + b[k];
        }
    }
}

/// The error function by its series below 3 and its asymptotic expansion
/// above: independent of the crate's approximation.
fn erf(x: f64) -> f64 {
    let a = x.abs();
    let y = if a < 3.0 {
        let mut term = a;
        let mut sum = a;
        for n in 1..80 {
            term *= -a * a / n as f64;
            sum += term / (2 * n + 1) as f64;
        }
        sum * 2.0 / std::f64::consts::PI.sqrt()
    } else {
        let z = 1.0 / (a * a);
        let erfc = (-a * a).exp() / (a * std::f64::consts::PI.sqrt())
            * (1.0 - 0.5 * z + 0.75 * z * z - 1.875 * z * z * z + 6.5625 * z.powi(4));
        1.0 - erfc
    };
    if x < 0.0 { -y } else { y }
}

pub(crate) fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    dot / (na * nb)
}
