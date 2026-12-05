//! What the browser computes from decoded artwork pixels must be what the
//! apps compute from the artwork file. Runs on the host only.

#![cfg(not(target_arch = "wasm32"))]

use jf_palette::Appearance;

fn artwork_png() -> Vec<u8> {
    let mut img = image::RgbaImage::new(96, 64);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([(x * 2) as u8, (y * 3) as u8, 160, 255]);
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

#[test]
fn backdrops_and_hues_match_the_native_bake() {
    let png = artwork_png();
    let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
    let artwork = jf_web_media::theme::image(decoded.width(), decoded.height(), decoded.into_raw()).unwrap();
    for appearance in [Appearance::Light, Appearance::Dark] {
        let ours = jf_web_media::theme::backdrop(&artwork, appearance);
        let native_png = jf_palette::bake_backdrop_png(&png, appearance).unwrap();
        let native = image::load_from_memory(&native_png).unwrap().to_rgba8();
        assert_eq!(ours.dimensions(), native.dimensions());
        assert_eq!(ours.into_raw(), native.into_raw(), "{appearance:?}");
    }
    let hue = jf_web_media::theme::for_artwork(&artwork).hue;
    assert_eq!(hue, jf_palette::extract_hue_from_bytes(&png).unwrap().hue);
}

#[test]
fn years_are_read_as_the_library_reads_them() {
    for text in [
        "2021",
        "2021-04-01",
        "2021/04",
        "(P) 2021",
        "12021",
        "0000",
        "",
        "Spring 1999 tour",
        "20210401",
    ] {
        assert_eq!(
            jf_web_media::tags::parse_year(text),
            jf_library::rules::parse_year(text),
            "{text:?}"
        );
    }
}

/// A 0.1 s mono 8 kHz silent WAV.
fn silent_wav() -> Vec<u8> {
    let data_len = 1600u32;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(4 + (8 + 16) + (8 + data_len)).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend(std::iter::repeat_n(0u8, data_len as usize));
    wav
}

#[test]
fn genres_and_languages_are_read_as_the_library_reads_them() {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::tag::{Accessor, ItemKey, ItemValue, Tag, TagExt, TagItem};

    let dir = std::env::temp_dir().join(format!("jf-web-media-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cases: [(&str, &[&str], Option<&str>); 4] = [
        ("two.wav", &["J-Pop", "Ballad"], Some("jpn")),
        ("one.wav", &["  Cantopop "], Some("yue")),
        ("blank.wav", &["", " "], None),
        ("none.wav", &[], None),
    ];
    for (name, genres, language) in cases {
        let path = dir.join(name);
        std::fs::write(&path, silent_wav()).unwrap();
        let mut file = lofty::read_from_path(&path).unwrap();
        let kind = file.primary_tag_type();
        if file.tag(kind).is_none() {
            file.insert_tag(Tag::new(kind));
        }
        let tag = file.tag_mut(kind).unwrap();
        tag.set_title("A Song".into());
        for genre in genres {
            tag.push(TagItem::new(ItemKey::Genre, ItemValue::Text((*genre).into())));
        }
        if let Some(language) = language {
            tag.insert_text(ItemKey::Language, language.into());
        }
        tag.save_to_path(&path, WriteOptions::default()).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        let ours = jf_web_media::tags::read(&bytes, name).unwrap();
        let library = jf_library::read_file_details(&path).unwrap();
        assert_eq!(ours.genre, library.genre, "{name}");
        assert_eq!(ours.language, library.language, "{name}");
        assert_eq!(ours.language.as_deref(), language, "{name}");
    }
    let two = jf_web_media::tags::read(&std::fs::read(dir.join("two.wav")).unwrap(), "two.wav").unwrap();
    assert_eq!(two.genre.as_deref(), Some("J-Pop; Ballad"));
    std::fs::remove_dir_all(&dir).unwrap();
}
