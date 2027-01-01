//! Colour: OKLCH conversion, Misty theme resolution from one hue, artwork hue extraction and baked backdrops.
//!
//! * Every themed colour is defined in OKLCH from one hue ([`jf_tokens::THEME_COLORS`]).
//!   [`resolve_theme`] converts them with the CSS Color 4 OKLab matrices (per-channel clipping,
//!   Misty's rounding), so every platform shows the same sRGB.
//! * [`extract_hue`] finds that hue in the artwork, or falls back to `brand.hue-fallback` when
//!   the artwork is nearly grey.
//! * [`bake_backdrop`] turns the artwork into the blurred Now Playing backdrop, tone-mapped so
//!   ink-90 keeps 4.5:1 on every pixel.
//! * [`bake_blurred_cover`] makes the "Blurred Cover" background: the cover at 96 px, blurred,
//!   under the smallest scrim that keeps the same contrast (ADR-0029 §6).
//! * [`glass_recipe`] says how each glass style (ADR-0039) draws Misty's grades, and
//!   [`fluid_palette`] and [`fluid_spec`] give the Fluid backdrop's colours and motion.

mod backdrop;
mod blurred;
mod color;
mod fluid;
mod hue;
mod scale;
mod styles;
mod theme;

pub use backdrop::{
    BACKDROP_MAX_EDGE, BACKDROP_MIN_CONTRAST, BackdropParams, backdrop_png, bake_backdrop, bake_backdrop_png,
};
pub use blurred::{
    BLURRED_COVER_EDGE, BLURRED_COVER_SATURATION, BLURRED_COVER_SIGMA, BlurredCover, bake_blurred_cover,
    bake_blurred_cover_png, blurred_cover_png,
};
pub use color::{
    Oklch, composite, contrast_ratio, hex, oklch_to_srgb, relative_luminance, srgb_to_oklch, to_rgba8,
};
pub use fluid::{
    FLUID_COLORS, FLUID_STOPS, FluidGlow, FluidKeyframe, FluidMotion, FluidPalette, FluidSpec, fluid_offset,
    fluid_palette, fluid_palette_for_hue, fluid_palette_from_bytes, fluid_spec,
};
pub use hue::{HuePick, extract_hue, extract_hue_from_bytes};
pub use styles::{GlassRecipe, GlassStyle, glass_recipe, styled_alpha};
pub use theme::{Appearance, GLASS_TINTS, Theme, glass_alpha, resolve_color, resolve_theme};

/// The `image` crate this API takes and returns images from.
pub use image;

/// Artwork (JPEG or PNG) decoded once for everything that is made of it: its hue, the Fluid
/// colours, the backdrops. As RGBA8, which each of them reads without a copy of its own.
pub fn rgba8(bytes: &[u8]) -> Result<image::DynamicImage, PaletteError> {
    let decoded = image::load_from_memory(bytes)?;
    Ok(image::DynamicImage::ImageRgba8(decoded.into_rgba8()))
}

/// Errors from decoding artwork or encoding a backdrop.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PaletteError {
    /// The bytes are not an image this build decodes (JPEG or PNG).
    #[error("cannot decode the artwork: {0}")]
    Decode(#[from] image::ImageError),
    /// The backdrop could not be encoded as PNG.
    #[error("cannot encode the backdrop PNG: {0}")]
    Encode(#[from] png::EncodingError),
}
