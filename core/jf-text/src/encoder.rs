//! The XLM-RoBERTa encoder: embeddings, then layers of self-attention and a
//! feed-forward block, each followed by a residual sum and layer norm
//! (post-norm), then pooling and normalisation.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::TextError;
use crate::math::{dot, dot_i8, gelu, layer_norm, normalize, softmax};
use crate::model::{EmbeddingRows, ModelConfig, Pooling};

/// A linear layer with 8-bit weights: y = W x + b, W row by row.
#[derive(Debug)]
pub(crate) struct Linear {
    pub(crate) out: usize,
    pub(crate) inp: usize,
    pub(crate) q: Vec<i8>,
    pub(crate) scales: Vec<f32>,
    pub(crate) bias: Vec<f32>,
}

impl Linear {
    /// Applies the layer to each row of `x` (rows of `inp` values) into `y`.
    fn apply(&self, x: &[f32], y: &mut Vec<f32>) {
        let rows = x.len() / self.inp;
        y.clear();
        y.resize(rows * self.out, 0.0);
        for (o, w) in self.q.chunks_exact(self.inp).enumerate() {
            let (scale, bias) = (self.scales[o], self.bias[o]);
            for (r, xr) in x.chunks_exact(self.inp).enumerate() {
                y[r * self.out + o] = dot_i8(xr, w) * scale + bias;
            }
        }
    }
}

/// A layer norm's weight and bias.
#[derive(Debug)]
pub(crate) struct Norm {
    pub(crate) weight: Vec<f32>,
    pub(crate) bias: Vec<f32>,
}

/// One encoder layer.
#[derive(Debug)]
pub(crate) struct Layer {
    pub(crate) query: Linear,
    pub(crate) key: Linear,
    pub(crate) value: Linear,
    pub(crate) attention_out: Linear,
    pub(crate) attention_norm: Norm,
    pub(crate) up: Linear,
    pub(crate) down: Linear,
    pub(crate) output_norm: Norm,
}

/// The whole encoder.
#[derive(Debug)]
pub(crate) struct Encoder {
    pub(crate) config: ModelConfig,
    pub(crate) rows: EmbeddingRows,
    pub(crate) positions: Vec<f32>,
    pub(crate) token_type: Vec<f32>,
    pub(crate) norm: Norm,
    pub(crate) layers: Vec<Layer>,
}

/// Buffers one thread reuses from text to text.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    x: Vec<f32>,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    context: Vec<f32>,
    sum: Vec<f32>,
    up: Vec<f32>,
    scores: Vec<f32>,
}

impl Encoder {
    /// The unit-length vector of one tokenized text.
    pub(crate) fn run(
        &self,
        ids: &[u32],
        s: &mut Scratch,
        cancel: &AtomicBool,
    ) -> Result<Vec<f32>, TextError> {
        let c = &self.config;
        let (h, t) = (c.hidden, ids.len());
        if t == 0 || t + c.position_offset > c.max_positions {
            return Err(TextError::format(
                "a text has no tokens or more than the model reads",
            ));
        }
        s.x.clear();
        s.x.resize(t * h, 0.0);
        for (i, (&id, x)) in ids.iter().zip(s.x.chunks_exact_mut(h)).enumerate() {
            let row = self.rows.row(id)?;
            let position = &self.positions[(c.position_offset + i) * h..][..h];
            for (((x, e), p), tt) in x.iter_mut().zip(row.iter()).zip(position).zip(&self.token_type) {
                *x = e + p + tt;
            }
        }
        layer_norm(&mut s.x, &self.norm.weight, &self.norm.bias, c.layer_norm_eps);
        for layer in &self.layers {
            if cancel.load(Ordering::Relaxed) {
                return Err(TextError::Cancelled);
            }
            layer.query.apply(&s.x, &mut s.q);
            layer.key.apply(&s.x, &mut s.k);
            layer.value.apply(&s.x, &mut s.v);
            attention(s, t, h, c.heads);
            layer.attention_out.apply(&s.context, &mut s.sum);
            add_norm(&mut s.x, &s.sum, &layer.attention_norm, c.layer_norm_eps);
            layer.up.apply(&s.x, &mut s.up);
            gelu(&mut s.up);
            layer.down.apply(&s.up, &mut s.sum);
            add_norm(&mut s.x, &s.sum, &layer.output_norm, c.layer_norm_eps);
        }
        let mut pooled = match c.pooling {
            Pooling::Cls => s.x[..h].to_vec(),
            Pooling::Mean => {
                let mut mean = vec![0f32; h];
                for row in s.x.chunks_exact(h) {
                    for (m, v) in mean.iter_mut().zip(row) {
                        *m += v;
                    }
                }
                mean.iter_mut().for_each(|m| *m /= t as f32);
                mean
            }
        };
        normalize(&mut pooled);
        Ok(pooled)
    }
}

/// x = LayerNorm(x + sum).
fn add_norm(x: &mut [f32], sum: &[f32], norm: &Norm, eps: f32) {
    for (x, a) in x.iter_mut().zip(sum) {
        *x += a;
    }
    layer_norm(x, &norm.weight, &norm.bias, eps);
}

/// Scaled dot-product self-attention over every token, head by head, from
/// `s.q`, `s.k` and `s.v` into `s.context`.
fn attention(s: &mut Scratch, t: usize, h: usize, heads: usize) {
    let d = h / heads;
    let scale = 1.0 / (d as f32).sqrt();
    s.context.clear();
    s.context.resize(t * h, 0.0);
    s.scores.resize(t, 0.0);
    for head in 0..heads {
        let span = head * d..(head + 1) * d;
        for i in 0..t {
            let qi = &s.q[i * h..][span.clone()];
            for (j, score) in s.scores.iter_mut().enumerate() {
                *score = dot(qi, &s.k[j * h..][span.clone()]) * scale;
            }
            softmax(&mut s.scores[..t]);
            let out = &mut s.context[i * h..][span.clone()];
            for (j, &p) in s.scores[..t].iter().enumerate() {
                for (o, v) in out.iter_mut().zip(&s.v[j * h..][span.clone()]) {
                    *o += p * v;
                }
            }
        }
    }
}
