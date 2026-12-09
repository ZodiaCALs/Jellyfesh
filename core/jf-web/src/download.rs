//! Download in Jellyfesh Web (ADR-0025 §5, ADR-0034 §4): Download on a song
//! saves its original file, by the rules every app shares
//! (`jf_plugin_model::filenames`):
//!
//! * into the folder the person chose, where the browser lets a page write
//!   to one, in the folders the File Names template makes, with " (2)" for a
//!   taken name; or through the browser's own downloads, which make no
//!   folders, named by the template's last part;
//! * with its `.lrc` and cover image beside it when those settings are on
//!   (the cover in its album's folder as `cover.<ext>` when the template
//!   gives albums folders of their own; without a folder, named after the
//!   song);
//! * byte for byte, unless Add Missing Tags is on: then it gains the
//!   checked tags it lacks (the media worker writes them).

use jf_plugin_model::Item;
use jf_plugin_model::filenames::{self, CoverPlace, NameFields};
use serde::{Deserialize, Serialize};

use crate::settings::{DownloadTags, WebDownloadSettings};

/// The fields a song's names are made of: the album artist is its artist,
/// as the apps name downloads.
fn fields(item: &Item, source: &str) -> NameFields {
    NameFields {
        artist: item.artist.clone(),
        album_artist: item.artist.clone(),
        album: item.album.clone(),
        title: item.title.clone(),
        track: item.track_number,
        disc: item.disc_number,
        year: item.year,
        source: Some(source.to_owned()),
    }
}

/// What a song's file is called when the browser saves it: the last part of
/// `template` for `item` of the source named `source`, with the file's
/// extension (`container`).
pub fn browser_name(item: &Item, source: &str, container: &str, template: &str) -> String {
    let parts = filenames::render(template, &fields(item, source));
    let stem = parts.last().cloned().unwrap_or_default();
    filenames::file_name(&stem, container)
}

/// A song's own values for its tags, as the apps tag downloads (the page
/// adds the genre and lyrics it gets from the source).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SongTags {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub lyrics: Option<String>,
}

/// What to fetch for a download beside its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Needs {
    /// The source's lyrics (for the tags or the `.lrc`).
    pub lyrics: bool,
    /// The cover for the tags (600 px).
    pub tag_cover: bool,
    /// The cover file (1200 px).
    pub cover_file: bool,
    /// The genre (the source's details).
    pub genre: bool,
}

/// How one song is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DownloadPlan {
    /// The folders under the chosen folder; none without one.
    pub folders: Vec<String>,
    pub stem: String,
    pub extension: String,
    /// The first choice of name; a taken one gets " (2)" ([`unique_name`]).
    pub file: String,
    /// Save .lrc Files.
    pub lrc: bool,
    /// Save Cover Image: where the cover goes; `None` when it is off.
    pub cover: Option<Place>,
    /// The tags to add (originals: Add Missing Tags on and something
    /// checked); `None` keeps the file byte for byte.
    pub tags: Option<DownloadTags>,
    pub song: SongTags,
    pub needs: Needs,
}

/// Where a cover goes, as the page reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    AlbumFolder,
    BesideSong,
}

impl From<CoverPlace> for Place {
    fn from(place: CoverPlace) -> Place {
        match place {
            CoverPlace::AlbumFolder => Place::AlbumFolder,
            CoverPlace::BesideSong => Place::BesideSong,
        }
    }
}

impl From<Place> for CoverPlace {
    fn from(place: Place) -> CoverPlace {
        match place {
            Place::AlbumFolder => CoverPlace::AlbumFolder,
            Place::BesideSong => CoverPlace::BesideSong,
        }
    }
}

/// How `item` of the source named `source`, a file of `container`, is saved
/// with `settings`: into a chosen folder (`folder`) or through the browser.
pub fn plan(
    item: &Item,
    source: &str,
    container: &str,
    settings: &WebDownloadSettings,
    folder: bool,
) -> DownloadPlan {
    let fields = fields(item, source);
    let mut parts = filenames::render(&settings.name_template, &fields);
    let stem = parts.pop().unwrap_or_else(|| filenames::safe_part(&item.title));
    let folders = if folder { parts } else { Vec::new() };
    let file = filenames::file_name(&stem, container);
    let extension = match file.rsplit_once('.') {
        Some((_, extension)) => extension.to_owned(),
        None => String::new(),
    };
    // Without a folder there are no album folders: the cover is named after the song.
    let cover = settings.save_cover_image.then(|| {
        if folder {
            filenames::cover_place(&settings.name_template, &fields).into()
        } else {
            Place::BesideSong
        }
    });
    let tags = (settings.add_missing_tags && settings.tags.any()).then_some(settings.tags);
    let chosen = tags.unwrap_or(DownloadTags::NONE);
    DownloadPlan {
        folders,
        stem,
        extension,
        file,
        lrc: settings.save_lrc_files,
        cover,
        tags,
        song: SongTags {
            title: item.title.clone(),
            artist: item.artist.clone(),
            album: item.album.clone(),
            album_artist: item.artist.clone(),
            track: item.track_number,
            disc: item.disc_number,
            year: item.year,
            genre: None,
            lyrics: None,
        },
        needs: Needs {
            lyrics: chosen.lyrics || settings.save_lrc_files,
            tag_cover: chosen.cover,
            cover_file: cover.is_some(),
            genre: chosen.genre,
        },
    }
}

/// The first of "Title.flac", "Title (2).flac", … not in `taken` (the
/// folder's names, compared without case, as Windows and macOS folders do).
pub fn unique_name(stem: &str, extension: &str, taken: &[String]) -> String {
    let taken: Vec<String> = taken.iter().map(|name| name.to_lowercase()).collect();
    filenames::unique_file_name(stem, extension, |name| taken.contains(&name.to_lowercase()))
}

/// The cover file's name for the song saved as `song_file`, from the
/// picture's first bytes; `None` when they are no picture the library reads.
pub fn cover_name(place: Place, song_file: &str, head: &[u8]) -> Option<String> {
    let extension = filenames::image_extension(head)?;
    Some(filenames::cover_file_name(place.into(), song_file, extension))
}

/// Lyrics as text for tags and `.lrc` files, and whether they are synced
/// (only synced lyrics make an `.lrc`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LyricsText {
    pub text: String,
    pub synced: bool,
}

/// Lyrics as the page has them (`crate::lyrics::Lyrics`; its timeline is
/// left out).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GivenLyrics {
    pub doc: jf_lyrics::LyricDoc,
    /// False when the source's terms ask for unsynced lyrics.
    pub synced: bool,
}

/// The text of lyrics a source gave, as the apps write it
/// (`jf_lyrics::tag_text`).
pub fn lyrics_text(lyrics: &GivenLyrics) -> LyricsText {
    let synced = lyrics.synced && lyrics.doc.timing != jf_lyrics::Timing::Unsynced;
    LyricsText {
        text: jf_lyrics::tag_text(&lyrics.doc, synced),
        synced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_plugin_model::ItemKind;

    fn song(title: &str, track: Option<u32>) -> Item {
        Item {
            id: "7".into(),
            kind: ItemKind::Track,
            title: title.into(),
            artist: Some("Glass Harbour".into()),
            album: Some("Slow Tide".into()),
            album_id: None,
            artist_id: None,
            duration_ms: None,
            track_number: track,
            disc_number: None,
            year: Some(2025),
            child_count: None,
            isrc: None,
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        }
    }

    const DEFAULT: &str = filenames::DEFAULT_TEMPLATE;

    #[test]
    fn names_follow_the_templates_file_part() {
        assert_eq!(
            browser_name(&song("Lanterns", Some(3)), "Jellyfin", "flac", DEFAULT),
            "03 Lanterns.flac"
        );
        assert_eq!(
            browser_name(&song("Lanterns", None), "Jellyfin", ".FLAC", DEFAULT),
            "Lanterns.flac"
        );
        assert_eq!(
            browser_name(&song("What? / Why: <now>", Some(1)), "Jellyfin", "mp3", DEFAULT),
            "01 What_ _ Why_ _now_.mp3"
        );
        assert_eq!(
            browser_name(&song("CON", None), "Jellyfin", "opus", DEFAULT),
            "CON_.opus"
        );
        assert_eq!(
            browser_name(&song("  ", Some(2)), "Jellyfin", "m4a", DEFAULT),
            "02 Unknown Title.m4a"
        );
        assert_eq!(
            browser_name(
                &song("Lanterns", Some(3)),
                "Jellyfin",
                "flac",
                "{artist} - {title}"
            ),
            "Glass Harbour - Lanterns.flac",
            "the person's template"
        );
    }

    #[test]
    fn a_chosen_folder_gets_the_templates_folders_and_the_browser_only_the_name() {
        let settings = WebDownloadSettings::default();
        let into = plan(&song("Lanterns", Some(3)), "Subsonic", "wav", &settings, true);
        assert_eq!(into.folders, ["Glass Harbour", "Slow Tide"]);
        assert_eq!(
            (into.stem.as_str(), into.extension.as_str()),
            ("03 Lanterns", "wav")
        );
        assert_eq!(into.file, "03 Lanterns.wav");
        let browser = plan(&song("Lanterns", Some(3)), "Subsonic", "wav", &settings, false);
        assert!(browser.folders.is_empty());
        assert_eq!(browser.file, "03 Lanterns.wav");
        // Nothing beside it and no tags by default: the original stays byte for byte.
        assert!(!into.lrc && into.cover.is_none() && into.tags.is_none());
        assert_eq!(into.needs, Needs::default());
        assert_eq!(
            into.song.album_artist.as_deref(),
            Some("Glass Harbour"),
            "the artist"
        );
    }

    #[test]
    fn covers_go_in_album_folders_only_inside_a_chosen_folder() {
        let settings = WebDownloadSettings {
            save_cover_image: true,
            save_lrc_files: true,
            ..WebDownloadSettings::default()
        };
        let into = plan(&song("Lanterns", Some(3)), "Subsonic", "wav", &settings, true);
        assert_eq!(into.cover, Some(Place::AlbumFolder));
        assert!(into.lrc);
        assert_eq!(
            into.needs,
            Needs {
                lyrics: true,
                cover_file: true,
                ..Needs::default()
            }
        );
        let browser = plan(&song("Lanterns", Some(3)), "Subsonic", "wav", &settings, false);
        assert_eq!(
            browser.cover,
            Some(Place::BesideSong),
            "no folders: named after the song"
        );
        let flat = WebDownloadSettings {
            name_template: "{artist}/{title}".into(),
            ..settings
        };
        assert_eq!(
            plan(&song("Lanterns", Some(3)), "Subsonic", "wav", &flat, true).cover,
            Some(Place::BesideSong)
        );
        assert_eq!(
            cover_name(Place::AlbumFolder, "03 Lanterns.wav", b"\x89PNG\r\n\x1a\n").as_deref(),
            Some("cover.png")
        );
        assert_eq!(
            cover_name(
                Place::BesideSong,
                "03 Lanterns (2).wav",
                &[0xFF, 0xD8, 0xFF, 0xE0]
            )
            .as_deref(),
            Some("03 Lanterns (2).jpg")
        );
        assert_eq!(cover_name(Place::BesideSong, "03 Lanterns.wav", b"<html>"), None);
    }

    #[test]
    fn tags_are_added_only_with_add_missing_tags_on() {
        let off = WebDownloadSettings::default();
        assert_eq!(
            plan(&song("Lanterns", Some(3)), "S", "wav", &off, false).tags,
            None
        );
        let on = WebDownloadSettings {
            add_missing_tags: true,
            ..off.clone()
        };
        let added = plan(&song("Lanterns", Some(3)), "S", "wav", &on, false);
        assert_eq!(added.tags, Some(DownloadTags::default()));
        assert_eq!(
            added.needs,
            Needs {
                lyrics: true,
                tag_cover: true,
                genre: true,
                ..Needs::default()
            }
        );
        let nothing = WebDownloadSettings {
            tags: DownloadTags::NONE,
            ..on
        };
        assert_eq!(
            plan(&song("Lanterns", Some(3)), "S", "wav", &nothing, false).tags,
            None,
            "nothing checked: nothing to add"
        );
    }

    #[test]
    fn lyrics_are_written_as_the_apps_write_them() {
        let doc = jf_lyrics::parse("[00:01.50]First\n[01:02.03]Second\n", None).unwrap();
        let synced = lyrics_text(&GivenLyrics {
            doc: doc.clone(),
            synced: true,
        });
        assert_eq!(synced.text, "[00:01.50]First\n[01:02.03]Second");
        assert!(synced.synced);
        let unsynced = lyrics_text(&GivenLyrics { doc, synced: false });
        assert_eq!(
            (unsynced.text.as_str(), unsynced.synced),
            ("First\nSecond", false)
        );
        // As the page has them: the timeline is left out.
        let page = serde_json::json!({
            "doc": jf_lyrics::parse("plain words", None).unwrap(),
            "timeline": {},
            "synced": true,
        });
        let given: GivenLyrics = serde_json::from_value(page).unwrap();
        assert!(!lyrics_text(&given).synced, "plain lyrics are not synced");
    }

    #[test]
    fn taken_names_get_a_number_whatever_their_case() {
        let taken = vec!["03 lanterns.WAV".to_owned(), "03 Lanterns (2).wav".to_owned()];
        assert_eq!(unique_name("03 Lanterns", "wav", &taken), "03 Lanterns (3).wav");
        assert_eq!(unique_name("03 Lanterns", "wav", &[]), "03 Lanterns.wav");
    }
}
