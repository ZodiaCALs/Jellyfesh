//! The arithmetic of the encoder: dot products, layer norm, softmax, GELU.
//!
//! Plain loops over slices with several accumulators, which the compiler
//! turns into vector instructions on every target without `unsafe`.

/// Σ x·w over 32-bit floats.
pub(crate) fn dot(x: &[f32], w: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let mut xs = x.chunks_exact(8);
    let mut ws = w.chunks_exact(8);
    for (a, b) in (&mut xs).zip(&mut ws) {
        for k in 0..8 {
            acc[k] += a[k] * b[k];
        }
    }
    let tail: f32 = xs
        .remainder()
        .iter()
        .zip(ws.remainder())
        .map(|(a, b)| a * b)
        .sum();
    acc.iter().sum::<f32>() + tail
}

/// Σ x·w with 8-bit weights.
pub(crate) fn dot_i8(x: &[f32], w: &[i8]) -> f32 {
    let mut acc = [0f32; 8];
    let mut xs = x.chunks_exact(8);
    let mut ws = w.chunks_exact(8);
    for (a, b) in (&mut xs).zip(&mut ws) {
        for k in 0..8 {
            acc[k] += a[k] * f32::from(b[k]);
        }
    }
    let tail: f32 = xs
        .remainder()
        .iter()
        .zip(ws.remainder())
        .map(|(a, &b)| a * f32::from(b))
        .sum();
    acc.iter().sum::<f32>() + tail
}

/// Normalises each row of `x` (rows of `weight.len()` values) to zero mean
/// and unit variance, then scales and shifts it.
pub(crate) fn layer_norm(x: &mut [f32], weight: &[f32], bias: &[f32], eps: f32) {
    let n = weight.len();
    for row in x.chunks_exact_mut(n) {
        let mean = row.iter().sum::<f32>() / n as f32;
        let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n as f32;
        let inv = 1.0 / (var + eps).sqrt();
        for ((v, w), b) in row.iter_mut().zip(weight).zip(bias) {
            *v = (*v - mean) * inv * w + b;
        }
    }
}

/// Softmax in place.
pub(crate) fn softmax(x: &mut [f32]) {
    let max = x.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0;
    for v in x.iter_mut() {
        *v = (*v - max).exp();
        sum += *v;
    }
    let inv = 1.0 / sum;
    for v in x.iter_mut() {
        *v *= inv;
    }
}

/// GELU with the error function, as BERT and XLM-RoBERTa use it.
pub(crate) fn gelu(x: &mut [f32]) {
    for v in x.iter_mut() {
        let z = f64::from(*v);
        *v = (0.5 * z * (1.0 + erf(z / std::f64::consts::SQRT_2))) as f32;
    }
}

/// The error function, to within 1.5 × 10⁻⁷ (Abramowitz and Stegun 7.1.26):
/// the standard library's is not stable yet.
pub(crate) fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let poly = ((((1.061_405_429 * t - 1.453_152_027) * t + 1.421_413_741) * t - 0.284_496_736) * t
        + 0.254_829_592)
        * t;
    let y = 1.0 - poly * (-x * x).exp();
    if x < 0.0 { -y } else { y }
}

/// Scales `x` to unit length (leaves a zero vector alone).
pub(crate) fn normalize(x: &mut [f32]) {
    let norm = x.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in x.iter_mut() {
            *v /= norm;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_include_the_tail() {
        let x: Vec<f32> = (0..19).map(|i| i as f32 * 0.5).collect();
        let w: Vec<f32> = (0..19).map(|i| 1.0 - i as f32 * 0.1).collect();
        let expected: f32 = x.iter().zip(&w).map(|(a, b)| a * b).sum();
        assert!((dot(&x, &w) - expected).abs() < 1e-4);
        let wi: Vec<i8> = (0..19).map(|i| i as i8 - 9).collect();
        let expected: f32 = x.iter().zip(&wi).map(|(a, &b)| a * f32::from(b)).sum();
        assert!((dot_i8(&x, &wi) - expected).abs() < 1e-4);
    }

    #[test]
    fn erf_matches_known_values() {
        for (x, e) in [
            (0.0, 0.0),
            (0.5, 0.520_499_877_8),
            (1.0, 0.842_700_792_9),
            (2.0, 0.995_322_265),
            (-1.0, -0.842_700_792_9),
            (4.0, 0.999_999_984_6),
        ] {
            assert!((erf(x) - e).abs() < 2e-7, "erf({x}) = {}", erf(x));
        }
    }

    #[test]
    fn layer_norm_softmax_and_normalize() {
        let mut x = vec![1.0, 2.0, 3.0, 4.0, 10.0, 10.0, 10.0, 10.0];
        layer_norm(&mut x, &[1.0; 4], &[0.5; 4], 1e-5);
        assert!((x[..4].iter().sum::<f32>() / 4.0 - 0.5).abs() < 1e-6);
        assert!(
            x[4..].iter().all(|v| (v - 0.5).abs() < 1e-6),
            "a constant row becomes the bias"
        );
        let mut s = vec![1.0, 2.0, 3.0];
        softmax(&mut s);
        assert!((s.iter().sum::<f32>() - 1.0).abs() < 1e-6 && s[2] > s[1] && s[1] > s[0]);
        let mut v = vec![3.0, 4.0];
        normalize(&mut v);
        assert_eq!(v, [0.6, 0.8]);
        let mut g = vec![0.0, 1.0, -1.0];
        gelu(&mut g);
        assert!(g[0] == 0.0 && (g[1] - 0.841_344_7).abs() < 1e-6 && (g[2] + 0.158_655_3).abs() < 1e-6);
    }
}
