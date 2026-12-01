//! The Now Playing "Blurred Cover" background (ADR-0029 §6, `docs/ui.md`):
//! the cover downscaled, blurred in OKLab (σ at 8 % of its shorter side),
//! saturated 150 %, under a uniform layer of the field's `sky` at the theme's
//! hue (darkening in the dark appearance, lightening in the light) just
//! strong enough that ink-90 keeps 4.5:1 over every pixel, the backdrop's
//! rule. Apps draw it scaled up smoothly; they compute nothing.

use image::{DynamicImage, Rgba, RgbaImage};

use crate::PaletteError;
use crate::backdrop::{gaussian_blur, ink_reads, least_readable_ink, to_srgb8};
use crate::color::linear_srgb_to_oklab;
use crate::hue::extract_hue;
use crate::scale::{downscale_rgba, scaled_size, srgb8_to_linear};
use crate::theme::{Appearance, resolve_color};
use jf_tokens::brand;

/// Long edge of the baked image, in px: apps scale it up smoothly.
pub const BLURRED_COVER_EDGE: u32 = 96;

/// Gaussian sigma of the blur, as a share of the baked image's shorter side
/// (8 %: about 7.7 px at 96 px, the same share of the window once scaled).
pub const BLURRED_COVER_SIGMA: f32 = 0.08;

/// OKLCH chroma multiplier after the blur (150 %).
pub const BLURRED_COVER_SATURATION: f32 = 1.5;

/// Steps of the search for the smallest scrim (precision 1/2¹²).
const SCRIM_STEPS: u32 = 12;

/// A baked Blurred Cover and the scrim it needed (0 none … 1 solid).
#[derive(Debug, Clone, PartialEq)]
pub struct BlurredCover {
    pub image: RgbaImage,
    pub scrim: f32,
}

/// Bakes the Blurred Cover for `appearance`: an opaque image at most
/// [`BLURRED_COVER_EDGE`] px on its long edge (smaller covers keep their
/// size), blurred with [`BLURRED_COVER_SIGMA`] and saturated with
/// [`BLURRED_COVER_SATURATION`], under the smallest uniform layer of the
/// field's `sky` at `hue` that keeps ink-90, at any theme hue, at 4.5:1 or
/// more over every pixel.
pub fn bake_blurred_cover(img: &DynamicImage, appearance: Appearance, hue: f32) -> BlurredCover {
    let ink = least_readable_ink(appearance);
    let [r, g, b, _] = resolve_color(&jf_tokens::field::SKY, hue, appearance);
    let sky = [r, g, b];
    let Some((width, height, blurred)) = blurred_pixels(img, appearance) else {
        // No pixels: the field itself.
        return BlurredCover {
            image: RgbaImage::from_pixel(1, 1, Rgba([r, g, b, 255])),
            scrim: 1.0,
        };
    };
    let scrim = smallest_scrim(&blurred, sky, &ink);
    let mut image = RgbaImage::new(width, height);
    for (px, rgb) in image.pixels_mut().zip(&blurred) {
        let [r, g, b] = under_scrim(*rgb, scrim, sky);
        *px = Rgba([r, g, b, 255]);
    }
    BlurredCover { image, scrim }
}

/// The cover downscaled and blurred, before the scrim: its size and its
/// 8-bit sRGB pixels (transparent covers sit on black in the dark appearance
/// and white in the light). `None` for an image without pixels.
fn blurred_pixels(img: &DynamicImage, appearance: Appearance) -> Option<(u32, u32, Vec<[u8; 3]>)> {
    let behind = if appearance.is_dark() { 0.0 } else { 1.0 };
    let (width, height) = scaled_size(img.width(), img.height(), 1.0, BLURRED_COVER_EDGE)?;
    let (w, h) = (width as usize, height as usize);
    let linear = srgb8_to_linear();
    let mut planes = [vec![0.0f32; w * h], vec![0.0f32; w * h], vec![0.0f32; w * h]];
    for (i, px) in downscale_rgba(img, width, height).chunks_exact(4).enumerate() {
        let alpha = f64::from(px[3]) / 255.0;
        let rgb = [0, 1, 2].map(|c| linear[usize::from(px[c])] * alpha + behind * (1.0 - alpha));
        for (plane, v) in planes.iter_mut().zip(linear_srgb_to_oklab(rgb)) {
            plane[i] = v as f32;
        }
    }
    gaussian_blur(&mut planes, w, h, BLURRED_COVER_SIGMA * width.min(height) as f32);
    let saturation = f64::from(BLURRED_COVER_SATURATION);
    let pixels = (0..w * h)
        .map(|i| {
            to_srgb8(
                f64::from(planes[0][i]),
                f64::from(planes[1][i]) * saturation,
                f64::from(planes[2][i]) * saturation,
                0.0,
            )
        })
        .collect();
    Some((width, height, pixels))
}

/// Decodes a cover (JPEG or PNG), bakes it for `appearance` at the cover's
/// own hue (the fallback hue for a grey cover) and encodes it as an 8-bit
/// RGB PNG.
pub fn bake_blurred_cover_png(bytes: &[u8], appearance: Appearance) -> Result<Vec<u8>, PaletteError> {
    let img = image::load_from_memory(bytes)?;
    let hue = extract_hue(&img, brand::HUE_MIN_CHROMA, brand::HUE_FALLBACK).hue;
    let baked = bake_blurred_cover(&img, appearance, hue).image;
    let rgb: Vec<u8> = baked.pixels().flat_map(|px| [px[0], px[1], px[2]]).collect();
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, baked.width(), baked.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(png)
}

/// `rgb` under a layer of `sky` at opacity `scrim`, composited in sRGB as
/// the platforms composite.
fn under_scrim(rgb: [u8; 3], scrim: f32, sky: [u8; 3]) -> [u8; 3] {
    let mut out = rgb;
    for (v, s) in out.iter_mut().zip(sky) {
        *v = (f32::from(*v) * (1.0 - scrim) + f32::from(s) * scrim)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    out
}

/// Whether ink reads over every pixel under `scrim`.
fn reads_everywhere(pixels: &[[u8; 3]], scrim: f32, sky: [u8; 3], ink: &[u8; 4]) -> bool {
    pixels
        .iter()
        .all(|px| ink_reads(ink, under_scrim(*px, scrim, sky)))
}

/// The smallest scrim under which ink reads everywhere: a binary search,
/// since the field's sky reads with ink-90 (Misty's contrast table) and a
/// stronger layer only moves each pixel towards it.
fn smallest_scrim(pixels: &[[u8; 3]], sky: [u8; 3], ink: &[u8; 4]) -> f32 {
    if reads_everywhere(pixels, 0.0, sky, ink) {
        return 0.0;
    }
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..SCRIM_STEPS {
        let mid = (low + high) / 2.0;
        if reads_everywhere(pixels, mid, sky, ink) {
            high = mid;
        } else {
            low = mid;
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BACKDROP_MIN_CONTRAST, composite, contrast_ratio};

    /// Misty's default hue.
    const HUE: f32 = 250.0;

    /// A colourful cover: bands of hue with a bright and a dark corner.
    fn cover(width: u32, height: u32) -> DynamicImage {
        let img = RgbaImage::from_fn(width, height, |x, y| {
            let t = (x * 255 / width.max(1)) as u8;
            match (x < width / 4, y < height / 4) {
                (true, true) => Rgba([255, 255, 250, 255]),
                (false, true) if x > width * 3 / 4 => Rgba([4, 2, 10, 255]),
                _ => Rgba([t, 255 - t, (y * 255 / height.max(1)) as u8, 255]),
            }
        });
        DynamicImage::ImageRgba8(img)
    }

    #[test]
    fn it_is_96_px_on_its_long_edge_and_keeps_the_aspect() {
        let baked = bake_blurred_cover(&cover(600, 300), Appearance::Dark, HUE).image;
        assert_eq!(baked.dimensions(), (96, 48));
        let baked = bake_blurred_cover(&cover(250, 500), Appearance::Light, HUE).image;
        assert_eq!(baked.dimensions(), (48, 96));
        // A small cover keeps its size; the apps scale it up.
        assert_eq!(
            bake_blurred_cover(&cover(40, 40), Appearance::Dark, HUE)
                .image
                .dimensions(),
            (40, 40)
        );
        let png = bake_blurred_cover_png(&encode(&cover(300, 300)), Appearance::Dark).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 96);
    }

    fn encode(img: &DynamicImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn it_is_blurred() {
        // An 8-px checkerboard of black and white flattens to nearly one grey.
        let board = DynamicImage::ImageRgba8(RgbaImage::from_fn(192, 192, |x, y| {
            if (x / 8 + y / 8) % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        }));
        for appearance in [Appearance::Dark, Appearance::Light] {
            let baked = bake_blurred_cover(&board, appearance, HUE).image;
            assert_eq!(baked.dimensions(), (96, 96));
            // Away from the edges (three sigmas), where the blur repeats the
            // border pixels.
            let greens: Vec<u8> = baked
                .enumerate_pixels()
                .filter(|(x, y, _)| (24..72).contains(x) && (24..72).contains(y))
                .map(|(_, _, p)| p[1])
                .collect();
            let (low, high) = (*greens.iter().min().unwrap(), *greens.iter().max().unwrap());
            assert!(high - low <= 2, "{appearance:?}: {low}..{high}");
        }
    }

    #[test]
    fn ink_keeps_its_contrast_under_the_smallest_scrim() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let ink = least_readable_ink(appearance);
            let [r, g, b, _] = resolve_color(&jf_tokens::field::SKY, HUE, appearance);
            let baked = bake_blurred_cover(&cover(320, 320), appearance, HUE);
            for px in baked.image.pixels() {
                let bg = [px[0], px[1], px[2]].map(|v| f32::from(v) / 255.0);
                let ratio = contrast_ratio(composite(ink, bg), bg);
                assert!(ratio >= BACKDROP_MIN_CONTRAST, "{appearance:?}: {ratio}");
            }
            // The scrim is no stronger than it must be: a little less fails.
            assert!(
                baked.scrim > 0.0 && baked.scrim < 1.0,
                "{appearance:?}: {}",
                baked.scrim
            );
            let (_, _, blurred) = blurred_pixels(&cover(320, 320), appearance).unwrap();
            assert!(reads_everywhere(&blurred, baked.scrim, [r, g, b], &ink));
            assert!(!reads_everywhere(&blurred, baked.scrim - 0.01, [r, g, b], &ink));
        }
        // A cover that already reads needs no scrim.
        let calm = DynamicImage::ImageRgba8(RgbaImage::from_pixel(64, 64, Rgba([20, 24, 30, 255])));
        assert_eq!(bake_blurred_cover(&calm, Appearance::Dark, HUE).scrim, 0.0);
    }
}
