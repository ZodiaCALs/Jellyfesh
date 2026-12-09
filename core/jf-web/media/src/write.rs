//! Tags written into a downloaded file's bytes before the browser saves it
//! (ADR-0034 §3–4), by the rules `jf_library::write_song_tags` writes the
//! apps' downloads with (`jf-library` needs the file system, so the rules
//! are mirrored here and a test compares the two byte for byte):
//!
//! * [`TagMode::Replace`]: each chosen tag Jellyfesh knows replaces the
//!   file's own, and the tags not chosen are removed (converted files);
//! * [`TagMode::AddMissing`]: only the chosen tags the file lacks are added
//!   (originals with Add Missing Tags on: all Jellyfesh Web downloads);
//! * lyrics go under the first key the tag takes (`UnsyncLyrics` in ID3v2);
//! * a file nothing changes in is not written: [`write`] gives `None`.

use std::io::Cursor;

use lofty::config::WriteOptions;
use lofty::file::{FileType, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag, TagExt};
use serde::Deserialize;

/// What a downloaded song's tags say (the page's JSON; the cover comes as
/// bytes of its own).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SongTags {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    #[serde(skip)]
    pub cover: Option<Vec<u8>>,
    pub lyrics: Option<String>,
}

/// The tags Jellyfesh writes: the settings' `downloads.tags`, all on by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TagSelection {
    pub title: bool,
    pub artist: bool,
    pub album: bool,
    pub album_artist: bool,
    pub track: bool,
    pub disc: bool,
    pub year: bool,
    pub genre: bool,
    pub cover: bool,
    pub lyrics: bool,
}

impl Default for TagSelection {
    fn default() -> Self {
        TagSelection {
            title: true,
            artist: true,
            album: true,
            album_artist: true,
            track: true,
            disc: true,
            year: true,
            genre: true,
            cover: true,
            lyrics: true,
        }
    }
}

/// How a file takes its tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagMode {
    Replace,
    AddMissing,
}

struct TextTag {
    chosen: bool,
    value: Option<String>,
    write: &'static [ItemKey],
    present: &'static [ItemKey],
    removed: &'static [ItemKey],
}

/// The file's bytes with `tags` written into its main tag as `selection`
/// and `mode` say; `None` when nothing changes (the file stays as it is).
/// `name` (its file name) helps when the content alone does not tell the
/// format.
pub fn write(
    bytes: &[u8],
    name: &str,
    tags: &SongTags,
    selection: &TagSelection,
    mode: TagMode,
) -> Result<Option<Vec<u8>>, String> {
    let from_ext = name.rsplit_once('.').and_then(|(_, ext)| FileType::from_ext(ext));
    let mut probe = Probe::new(Cursor::new(bytes));
    if let Some(file_type) = from_ext {
        probe = probe.set_file_type(file_type);
    }
    let file = probe
        .guess_file_type()
        .map_err(|e| e.to_string())?
        .read()
        .map_err(|e| e.to_string())?;
    let tag_type = file.primary_tag_type();
    let mut tag = file.tag(tag_type).cloned().unwrap_or_else(|| Tag::new(tag_type));
    if !apply(&mut tag, tags, selection, mode) {
        return Ok(None);
    }
    let mut out = Cursor::new(bytes.to_vec());
    tag.save_to(&mut out, WriteOptions::default())
        .map_err(|e| e.to_string())?;
    Ok(Some(out.into_inner()))
}

/// Changes `tag`; returns whether anything changed
/// (`jf_library::apply_song_tags`).
pub fn apply(tag: &mut Tag, tags: &SongTags, selection: &TagSelection, mode: TagMode) -> bool {
    let number = |n: Option<u32>| n.map(|n| n.to_string());
    let texts = [
        TextTag {
            chosen: selection.title,
            value: Some(tags.title.clone()),
            write: &[ItemKey::TrackTitle],
            present: &[ItemKey::TrackTitle],
            removed: &[ItemKey::TrackTitle],
        },
        TextTag {
            chosen: selection.artist,
            value: tags.artist.clone(),
            write: &[ItemKey::TrackArtist],
            present: &[ItemKey::TrackArtist],
            removed: &[ItemKey::TrackArtist, ItemKey::TrackArtists],
        },
        TextTag {
            chosen: selection.album,
            value: tags.album.clone(),
            write: &[ItemKey::AlbumTitle],
            present: &[ItemKey::AlbumTitle],
            removed: &[ItemKey::AlbumTitle],
        },
        TextTag {
            chosen: selection.album_artist,
            value: tags.album_artist.clone(),
            write: &[ItemKey::AlbumArtist],
            present: &[ItemKey::AlbumArtist],
            removed: &[ItemKey::AlbumArtist, ItemKey::AlbumArtists],
        },
        TextTag {
            chosen: selection.track,
            value: number(tags.track),
            write: &[ItemKey::TrackNumber],
            present: &[ItemKey::TrackNumber],
            removed: &[ItemKey::TrackNumber, ItemKey::TrackTotal],
        },
        TextTag {
            chosen: selection.disc,
            value: number(tags.disc),
            write: &[ItemKey::DiscNumber],
            present: &[ItemKey::DiscNumber],
            removed: &[ItemKey::DiscNumber, ItemKey::DiscTotal],
        },
        TextTag {
            chosen: selection.year,
            value: number(tags.year),
            write: &[ItemKey::RecordingDate],
            present: &[ItemKey::RecordingDate, ItemKey::Year],
            removed: &[ItemKey::RecordingDate, ItemKey::Year],
        },
        TextTag {
            chosen: selection.genre,
            value: tags.genre.clone(),
            write: &[ItemKey::Genre],
            present: &[ItemKey::Genre],
            removed: &[ItemKey::Genre],
        },
        TextTag {
            chosen: selection.lyrics,
            value: tags.lyrics.clone(),
            write: &[ItemKey::Lyrics, ItemKey::UnsyncLyrics],
            present: &[ItemKey::Lyrics, ItemKey::UnsyncLyrics],
            removed: &[ItemKey::Lyrics, ItemKey::UnsyncLyrics],
        },
    ];
    let mut changed = false;
    let supported = ItemKey::supported_keys(tag.tag_type());
    for text in texts {
        let value = text.value.filter(|v| !v.trim().is_empty());
        let write = text.write.iter().copied().find(|key| supported.contains(key));
        match (text.chosen, value, write, mode) {
            (true, Some(value), Some(write), TagMode::Replace) => {
                let alone = text.present.iter().all(|&key| {
                    let values: Vec<&str> = tag.get_strings(key).collect();
                    if key == write {
                        values == [value.as_str()]
                    } else {
                        values.is_empty()
                    }
                });
                if !alone {
                    for &key in text.present {
                        tag.remove_key(key);
                    }
                    tag.insert_text(write, value);
                    changed = true;
                }
            }
            (true, Some(value), Some(write), TagMode::AddMissing) => {
                let has = text
                    .present
                    .iter()
                    .any(|&key| tag.get_strings(key).any(|v| !v.trim().is_empty()));
                if !has && tag.insert_text(write, value) {
                    changed = true;
                }
            }
            (false, _, _, TagMode::Replace)
                if text
                    .removed
                    .iter()
                    .any(|&key| tag.get_items(key).next().is_some()) =>
            {
                for &key in text.removed {
                    tag.remove_key(key);
                }
                changed = true;
            }
            _ => {}
        }
    }
    let cover = tags.cover.as_ref().filter(|c| !c.is_empty());
    match (selection.cover, cover, mode) {
        (true, Some(cover), TagMode::Replace) => {
            let same = tag
                .get_picture_type(PictureType::CoverFront)
                .is_some_and(|p| p.data() == cover.as_slice());
            if !same {
                tag.remove_picture_type(PictureType::CoverFront);
                tag.push_picture(front_cover(cover));
                changed = true;
            }
        }
        (true, Some(cover), TagMode::AddMissing) => {
            if tag.pictures().is_empty() {
                tag.push_picture(front_cover(cover));
                changed = true;
            }
        }
        (false, _, TagMode::Replace) if !tag.pictures().is_empty() => {
            while !tag.pictures().is_empty() {
                tag.remove_picture(0);
            }
            changed = true;
        }
        _ => {}
    }
    changed
}

fn front_cover(bytes: &[u8]) -> Picture {
    let mime = if bytes.starts_with(b"\x89PNG") {
        MimeType::Png
    } else {
        MimeType::Jpeg
    };
    Picture::unchecked(bytes.to_vec())
        .pic_type(PictureType::CoverFront)
        .mime_type(mime)
        .build()
}
