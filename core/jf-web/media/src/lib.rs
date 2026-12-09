//! Jellyfesh Web's media worker: theme colours, baked backdrops and Blurred Covers from
//! artwork (`jf-palette`), and the tags of files the person drags in
//! (lofty). The page loads it on demand in a Web Worker, as the apps bake
//! on their media thread (`docs/architecture.md`, section 4).
//!
//! JavaScript API: [`Artwork`] (themes and backdrops from RGBA pixels the
//! browser decoded), [`Tags`] (a file's tags and cover), [`write_tags`]
//! (tags written into a downloaded file, ADR-0034 §3), structured values as
//! JSON text.

pub mod tags;
pub mod theme;
pub mod write;

use serde::Serialize;
use wasm_bindgen::prelude::*;

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

fn error(message: impl std::fmt::Display) -> JsError {
    JsError::new(&message.to_string())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// Reports Rust panics on the console instead of an opaque trap.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| console_error(&format!("jf-web-media: {info}"))));
}

/// An RGBA image.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

#[wasm_bindgen]
impl Image {
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, RGBA, row by row.
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }
}

/// Decoded artwork: its themes and backdrops.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Artwork {
    image: jf_palette::image::DynamicImage,
}

#[wasm_bindgen]
impl Artwork {
    /// Artwork from RGBA pixels the browser decoded.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Artwork, JsError> {
        let image =
            theme::image(width, height, rgba).ok_or_else(|| error("the pixels do not fit the size"))?;
        Ok(Artwork { image })
    }

    /// The artwork's hue and themes: `{hue, from_artwork, light, dark}`.
    pub fn themes(&self) -> String {
        json(&theme::for_artwork(&self.image))
    }

    /// The baked Blurred Cover for `light` or `dark` (docs/ui.md, ADR-0029 §6): the cover at most
    /// 96 px on its long edge, blurred at 8 % of its short side and saturated 150 %, under the
    /// smallest layer of the field's sky, at the artwork's hue, that keeps ink-90 at 4.5:1.
    pub fn blurred_cover(&self, appearance: &str) -> Result<Image, JsError> {
        let appearance = theme::appearance(appearance).ok_or_else(|| error("appearance is light or dark"))?;
        let hue = theme::for_artwork(&self.image).hue;
        let baked = jf_palette::bake_blurred_cover(&self.image, appearance, hue).image;
        Ok(Image {
            width: baked.width(),
            height: baked.height(),
            pixels: baked.into_raw(),
        })
    }

    /// The baked backdrop for `light` or `dark`.
    pub fn backdrop(&self, appearance: &str) -> Result<Image, JsError> {
        let appearance = theme::appearance(appearance).ok_or_else(|| error("appearance is light or dark"))?;
        let baked = theme::backdrop(&self.image, appearance);
        Ok(Image {
            width: baked.width(),
            height: baked.height(),
            pixels: baked.into_raw(),
        })
    }
}

/// A dragged-in file's tags.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Tags {
    tags: tags::FileTags,
}

#[wasm_bindgen]
impl Tags {
    /// Reads the tags of a file's bytes.
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8], name: &str) -> Result<Tags, JsError> {
        Ok(Tags {
            tags: tags::read(bytes, name).map_err(error)?,
        })
    }

    /// `FileTags` as JSON (without the cover).
    pub fn json(&self) -> String {
        json(&self.tags)
    }

    /// The embedded cover's bytes, if any.
    pub fn cover(&self) -> Option<Vec<u8>> {
        self.tags.cover.clone()
    }
}

/// Writes tags into a downloaded file's bytes (ADR-0034 §3–4): `tags` is a
/// `write::SongTags` as JSON, `cover` the front cover's bytes, `selection`
/// the settings' `downloads.tags` as JSON, and `mode` `add_missing` or
/// `replace`. Gives the new bytes, or nothing when nothing changes (the file
/// stays byte for byte).
#[wasm_bindgen]
pub fn write_tags(
    bytes: &[u8],
    name: &str,
    tags: &str,
    cover: Option<Vec<u8>>,
    selection: &str,
    mode: &str,
) -> Result<Option<Vec<u8>>, JsError> {
    let mut tags: write::SongTags = serde_json::from_str(tags).map_err(error)?;
    tags.cover = cover;
    let selection: write::TagSelection = serde_json::from_str(selection).map_err(error)?;
    let mode: write::TagMode =
        serde_json::from_value(serde_json::Value::String(mode.to_owned())).map_err(error)?;
    write::write(bytes, name, &tags, &selection, mode).map_err(error)
}
