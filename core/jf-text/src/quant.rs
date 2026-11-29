//! The model file's 8-bit and 4-bit weights.
//!
//! * Linear layers: signed 8-bit values, one `f32` scale per output row
//!   (value ≈ q × scale, q in −127…127).
//! * Embedding rows: 4-bit values in blocks of 32, each block with a
//!   half-precision scale (value ≈ (nibble − 8) × scale, nibbles 1…15), two
//!   values per byte with the first in the low nibble.

use crate::half::{f16_to_f32, f32_to_f16};

/// Values per 4-bit block.
pub(crate) const BLOCK: usize = 32;

/// `values`, rows of `cols`, as 8-bit integers with one scale per row.
pub(crate) fn quantize_rows_i8(values: &[f32], cols: usize) -> (Vec<i8>, Vec<f32>) {
    let mut q = Vec::with_capacity(values.len());
    let mut scales = Vec::with_capacity(values.len() / cols.max(1));
    for row in values.chunks_exact(cols) {
        let max = row.iter().fold(0f32, |m, v| m.max(v.abs()));
        let scale = max / 127.0;
        scales.push(scale);
        q.extend(row.iter().map(|&v| {
            if scale > 0.0 {
                (v / scale).round().clamp(-127.0, 127.0) as i8
            } else {
                0
            }
        }));
    }
    (q, scales)
}

/// Appends one row (a multiple of [`BLOCK`] values) as packed nibbles and
/// half-precision block scales.
pub(crate) fn quantize_q4(row: &[f32], packed: &mut Vec<u8>, scales: &mut Vec<u16>) {
    for block in row.chunks_exact(BLOCK) {
        let max = block.iter().fold(0f32, |m, v| m.max(v.abs()));
        let bits = f32_to_f16(max / 7.0);
        let scale = f16_to_f32(bits);
        scales.push(bits);
        let nibble = |v: f32| -> u8 {
            if scale > 0.0 {
                ((v / scale).round().clamp(-7.0, 7.0) as i8 + 8) as u8
            } else {
                8
            }
        };
        for pair in block.chunks_exact(2) {
            packed.push(nibble(pair[0]) | (nibble(pair[1]) << 4));
        }
    }
}

/// One row back from its packed nibbles and block scales.
pub(crate) fn dequantize_q4(packed: &[u8], scales: &[u16], out: &mut [f32]) {
    for ((bytes, &bits), dst) in packed
        .chunks_exact(BLOCK / 2)
        .zip(scales)
        .zip(out.chunks_exact_mut(BLOCK))
    {
        let scale = f16_to_f32(bits);
        for (pair, &byte) in dst.chunks_exact_mut(2).zip(bytes) {
            pair[0] = (f32::from(byte & 0x0f) - 8.0) * scale;
            pair[1] = (f32::from(byte >> 4) - 8.0) * scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(len: usize, amplitude: f32) -> Vec<f32> {
        (0..len)
            .map(|i| amplitude * ((i as f32) * 0.37).sin() * if i % 7 == 0 { 3.0 } else { 1.0 })
            .collect()
    }

    #[test]
    fn eight_bit_rows_round_trip_within_half_a_step() {
        let values = wave(4 * 48, 0.2);
        let (q, scales) = quantize_rows_i8(&values, 48);
        assert_eq!((q.len(), scales.len()), (values.len(), 4));
        for (row, (qs, &scale)) in values.chunks_exact(48).zip(q.chunks_exact(48).zip(&scales)) {
            let max = row.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(
                qs.iter().any(|&v| v.abs() == 127),
                "the largest value uses the full range"
            );
            for (&v, &qv) in row.iter().zip(qs) {
                assert!((v - f32::from(qv) * scale).abs() <= scale / 2.0 + max * 1e-6);
            }
        }
    }

    #[test]
    fn a_zero_row_stays_zero() {
        let (q, scales) = quantize_rows_i8(&[0.0; 8], 8);
        assert_eq!(scales, [0.0]);
        assert!(q.iter().all(|&v| v == 0));
        let (mut packed, mut s) = (Vec::new(), Vec::new());
        quantize_q4(&[0.0; BLOCK], &mut packed, &mut s);
        let mut back = [1.0; BLOCK];
        dequantize_q4(&packed, &s, &mut back);
        assert!(back.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn four_bit_rows_round_trip_within_half_a_step() {
        let row = wave(3 * BLOCK, 0.8);
        let (mut packed, mut scales) = (Vec::new(), Vec::new());
        quantize_q4(&row, &mut packed, &mut scales);
        assert_eq!((packed.len(), scales.len()), (row.len() / 2, 3));
        let mut back = vec![0.0; row.len()];
        dequantize_q4(&packed, &scales, &mut back);
        for (block, (orig, got)) in scales
            .iter()
            .zip(row.chunks_exact(BLOCK).zip(back.chunks_exact(BLOCK)))
        {
            let scale = f16_to_f32(*block);
            let max = orig.iter().fold(0f32, |m, v| m.max(v.abs()));
            for (&o, &g) in orig.iter().zip(got) {
                // Half a step, and the half-precision scale's own rounding at the ends.
                assert!((o - g).abs() <= scale / 2.0 + max * 2e-3, "{o} {g}");
            }
        }
        // Low nibble first: the first value of the row.
        let first = (f32::from(packed[0] & 0x0f) - 8.0) * f16_to_f32(scales[0]);
        assert_eq!(first, back[0]);
    }
}
