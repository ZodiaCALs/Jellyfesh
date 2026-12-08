//! Tags for downloaded songs (ADR-0025 §2, ADR-0034 §3): the person chooses
//! which tags Jellyfesh writes. A converted file gets the chosen tags in
//! place of its own and loses the others; an original keeps its own and,
//! when the person asks, gains only the chosen tags it lacks. A file nothing
//! changes in is not written at all, so it stays byte for byte.

use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemKey, Tag, TagExt};

use crate::LibraryError;

/// What a downloaded song's tags say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SongTags {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    /// The genre as the source names it ("Ambient, Folk").
    pub genre: Option<String>,
    /// The front cover (JPEG or PNG bytes).
    pub cover: Option<Vec<u8>>,
    /// Lyrics: plain text, or synced lyrics as LRC text.
    pub lyrics: Option<String>,
}

/// The tags Jellyfesh writes (Settings › Downloads › Tags): all of them by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

impl TagSelection {
    /// Every tag.
    pub const ALL: TagSelection = TagSelection {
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
    };

    /// No tag.
    pub const NONE: TagSelection = TagSelection {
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
    };
}

impl Default for TagSelection {
    fn default() -> Self {
        TagSelection::ALL
    }
}

/// How a file takes its tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagMode {
    /// A converted file: each chosen tag Jellyfesh knows replaces the file's
    /// own; the tags not chosen are removed.
    Replace,
    /// An original with Add Missing Tags on: the chosen tags it lacks are
    /// added, and nothing it has changes.
    AddMissing,
}

/// One text tag: the keys it is written under (the first the file's tag
/// takes: ID3v2 keeps lyrics as `UnsyncLyrics`, others as `Lyrics`), the
/// keys that say it is there (and go when it is written over), and the keys
/// removed with it when it is not chosen.
struct TextTag {
    chosen: bool,
    value: Option<String>,
    write: &'static [ItemKey],
    present: &'static [ItemKey],
    removed: &'static [ItemKey],
}

/// Writes `tags` into the audio file at `path` (MP3, FLAC, Opus, Vorbis,
/// M4A and the other formats the library reads), as `selection` and `mode`
/// say, in the file's main tag. Returns whether the file was written: a file
/// nothing changes in is left as it is.
pub fn write_song_tags(
    path: &Path,
    tags: &SongTags,
    selection: &TagSelection,
    mode: TagMode,
) -> Result<bool, LibraryError> {
    let failed = |message: String| LibraryError::TagsNotWritten {
        path: path.to_path_buf(),
        message,
    };
    let file = lofty::read_from_path(path).map_err(|e| failed(e.to_string()))?;
    let tag_type = file.primary_tag_type();
    let mut tag = file.tag(tag_type).cloned().unwrap_or_else(|| Tag::new(tag_type));
    if !apply_song_tags(&mut tag, tags, selection, mode) {
        return Ok(false);
    }
    tag.save_to_path(path, WriteOptions::default())
        .map_err(|e| failed(e.to_string()))?;
    Ok(true)
}

/// Changes `tag` as [`write_song_tags`] describes; returns whether anything
/// changed. Jellyfesh Web's media worker mirrors it (`jf_web_media::tags`).
pub fn apply_song_tags(tag: &mut Tag, tags: &SongTags, selection: &TagSelection, mode: TagMode) -> bool {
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
                // Written over: the value alone, under the key written.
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
            // Chosen but not known, or the file's tag does not take it (the
            // file keeps its own); or not chosen on an original.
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

/// A front cover picture of JPEG or PNG bytes.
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
