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

/// A 0.1 s mono 8 kHz FLAC (flacenc).
fn flac() -> Vec<u8> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let samples: Vec<i32> = (0..800).map(|i| ((i % 40) * 200) - 4000).collect();
    let config = flacenc::config::Encoder::default().into_verified().unwrap();
    let source = flacenc::source::MemSource::from_samples(&samples, 1, 16, 8000);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).unwrap();
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).unwrap();
    sink.as_slice().to_vec()
}

/// The same file with tags of its own: a title, a genre, lyrics and a cover.
fn tagged(bytes: &[u8], name: &str) -> Vec<u8> {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::tag::{Accessor, ItemKey, Tag, TagExt};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    let mut file = lofty::read_from_path(&path).unwrap();
    let kind = file.primary_tag_type();
    if file.tag(kind).is_none() {
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.tag_mut(kind).unwrap();
    tag.set_title("Its Own Title".into());
    tag.insert_text(ItemKey::Genre, "Its Genre".into());
    tag.insert_text(ItemKey::UnsyncLyrics, "Its lyrics".into());
    tag.insert_text(ItemKey::Lyrics, "Its lyrics".into());
    tag.push_picture(
        Picture::unchecked(artwork_png())
            .pic_type(PictureType::CoverFront)
            .mime_type(MimeType::Png)
            .build(),
    );
    tag.save_to_path(&path, WriteOptions::default()).unwrap();
    std::fs::read(&path).unwrap()
}

/// Every item and picture of a file's main tag, in a stable order.
fn tag_items(bytes: &[u8], name: &str) -> Vec<String> {
    use lofty::file::{FileType, TaggedFileExt};
    use lofty::probe::Probe;
    let ext = name
        .rsplit_once('.')
        .and_then(|(_, ext)| FileType::from_ext(ext))
        .unwrap();
    let file = Probe::new(std::io::Cursor::new(bytes))
        .set_file_type(ext)
        .read()
        .unwrap();
    let Some(tag) = file.primary_tag() else {
        return Vec::new();
    };
    let mut items: Vec<String> = tag
        .items()
        .map(|item| format!("{:?}={:?}", item.key(), item.value()))
        .chain(
            tag.pictures()
                .iter()
                .map(|p| format!("picture {:?} {:?}", p.pic_type(), p.data())),
        )
        .collect();
    items.sort();
    items
}

/// Downloads' tags (ADR-0034 §3): the media worker writes the tags the library writes, into a file
/// of the same size, and leaves a file nothing changes in as it is.
#[test]
fn download_tags_are_written_as_the_library_writes_them() {
    use jf_library::{TagMode as LibraryMode, TagSelection as LibrarySelection};
    use jf_web_media::write::{SongTags, TagMode, TagSelection};
    let cover = artwork_png();
    let ours = SongTags {
        title: "Invented Song".into(),
        artist: Some("Invented Artist".into()),
        album: Some("Invented Album".into()),
        album_artist: Some("Invented Artist".into()),
        track: Some(3),
        disc: Some(1),
        year: Some(2026),
        genre: Some("Ambient".into()),
        cover: Some(cover.clone()),
        lyrics: Some("[00:01.00]A line".into()),
    };
    let library = jf_library::SongTags {
        title: ours.title.clone(),
        artist: ours.artist.clone(),
        album: ours.album.clone(),
        album_artist: ours.album_artist.clone(),
        track: ours.track,
        disc: ours.disc,
        year: ours.year,
        genre: ours.genre.clone(),
        cover: Some(cover),
        lyrics: ours.lyrics.clone(),
    };
    let selections = [
        (TagSelection::default(), LibrarySelection::ALL),
        (
            TagSelection {
                genre: false,
                cover: false,
                lyrics: false,
                ..TagSelection::default()
            },
            LibrarySelection {
                genre: false,
                cover: false,
                lyrics: false,
                ..LibrarySelection::ALL
            },
        ),
        (
            TagSelection {
                title: false,
                artist: false,
                album: false,
                album_artist: false,
                track: false,
                disc: false,
                year: false,
                genre: false,
                cover: false,
                lyrics: false,
            },
            LibrarySelection::NONE,
        ),
    ];
    let mut written = 0;
    let mut kept = 0;
    for (name, file) in [("song.flac", flac()), ("song.wav", silent_wav())] {
        for bytes in [file.clone(), tagged(&file, name)] {
            for (ours_selected, library_selected) in &selections {
                for (mode, library_mode) in [
                    (TagMode::AddMissing, LibraryMode::AddMissing),
                    (TagMode::Replace, LibraryMode::Replace),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let path = dir.path().join(name);
                    std::fs::write(&path, &bytes).unwrap();
                    let changed =
                        jf_library::write_song_tags(&path, &library, library_selected, library_mode).unwrap();
                    let theirs = std::fs::read(&path).unwrap();
                    let mine = jf_web_media::write::write(&bytes, name, &ours, ours_selected, mode).unwrap();
                    match mine {
                        Some(mine) => {
                            assert!(changed, "{name} {mode:?}: the library wrote nothing");
                            // ID3v2 frames may come out in another order: the same tags, the same size.
                            assert_eq!(mine.len(), theirs.len(), "{name} {mode:?} {ours_selected:?}");
                            assert_eq!(
                                tag_items(&mine, name),
                                tag_items(&theirs, name),
                                "{name} {mode:?} {ours_selected:?}: different tags"
                            );
                            written += 1;
                        }
                        None => {
                            assert!(!changed, "{name} {mode:?}: the library wrote");
                            assert!(theirs == bytes, "{name}: byte for byte");
                            kept += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(written > 0 && kept > 0, "{written} written, {kept} kept");
    // The page's JSON.
    let selection: TagSelection = serde_json::from_str(r#"{"genre": false}"#).unwrap();
    assert!(!selection.genre && selection.title && selection.lyrics);
    let tags: SongTags = serde_json::from_str(r#"{"title": "A", "track": 2}"#).unwrap();
    assert_eq!(
        (tags.title.as_str(), tags.track, tags.cover),
        ("A", Some(2), None)
    );
}
