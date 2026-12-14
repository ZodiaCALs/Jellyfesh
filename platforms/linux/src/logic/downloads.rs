//! The Downloads page (docs/ui.md, "Downloads"; ADR-0025), from the core's
//! `Downloads` slice: In Progress (each "Waiting", its percentage, or why it
//! failed), why downloads wait when they do, then the downloaded songs by
//! album. The core keeps the downloads and their order; this only arranges
//! them. And Download itself (ADR-0041): at once, or the Download sheet's
//! choices first.

use std::path::Path;

use jf_core::{
    Command, DownloadChoices, DownloadError, DownloadItem, DownloadQuality, DownloadSettings, DownloadState,
    DownloadTarget, DownloadsPaused, DownloadsSnapshot, ItemKind, SourceItem, TrackRef,
};

/// The downloads that have not finished, in the core's queue order.
pub fn in_progress(d: &DownloadsSnapshot) -> Vec<&DownloadItem> {
    d.items
        .iter()
        .filter(|i| i.state != DownloadState::Done)
        .collect()
}

/// The finished downloads, album by album as the core lists them.
pub fn finished(d: &DownloadsSnapshot) -> Vec<&DownloadItem> {
    d.items
        .iter()
        .filter(|i| i.state == DownloadState::Done)
        .collect()
}

/// Where a download in progress is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// "Waiting": its turn has not come, or the network keeps it.
    Waiting,
    /// Fetching: its percentage, when its size is known.
    Downloading(Option<u8>),
    /// It failed: the reason and Try Again.
    Failed(DownloadError),
}

pub fn progress(item: &DownloadItem) -> Progress {
    match &item.state {
        DownloadState::Queued | DownloadState::Done => Progress::Waiting,
        DownloadState::Downloading => Progress::Downloading(
            item.bytes_total
                .filter(|t| *t > 0)
                .map(|t| (item.bytes_done.min(t) * 100 / t) as u8),
        ),
        DownloadState::Failed { error } => Progress::Failed(error.clone()),
    }
}

/// Why queued downloads wait, while some do: Offline ("Downloads resume
/// when you're back online.") or Metered, with Pause on Metered Connections
/// on ("Downloads resume when you're off a metered connection.").
pub fn waiting_because(d: &DownloadsSnapshot) -> Option<DownloadsPaused> {
    d.paused
        .filter(|_| d.items.iter().any(|i| i.state == DownloadState::Queued))
}

/// The downloaded songs of one album.
#[derive(Debug, Clone, PartialEq)]
pub struct Album<'a> {
    /// `None` for songs the source gave no album.
    pub title: Option<String>,
    /// The artist all its songs share, if they do.
    pub artist: Option<String>,
    pub songs: Vec<&'a DownloadItem>,
}

/// The finished downloads by album: songs next to each other with the same
/// source and album make one.
pub fn albums(d: &DownloadsSnapshot) -> Vec<Album<'_>> {
    let mut albums: Vec<(String, Album<'_>)> = Vec::new();
    for item in finished(d) {
        let same = albums
            .last()
            .is_some_and(|(plugin, a)| *plugin == item.track.plugin && a.title == item.track.album);
        if same {
            let (_, album) = albums.last_mut().expect("an album");
            if album.artist != item.track.artist {
                album.artist = None;
            }
            album.songs.push(item);
        } else {
            albums.push((
                item.track.plugin.clone(),
                Album {
                    title: item.track.album.clone(),
                    artist: item.track.artist.clone(),
                    songs: vec![item],
                },
            ));
        }
    }
    albums.into_iter().map(|(_, a)| a).collect()
}

/// What Download downloads from a source's item, where the source offers
/// downloads: a song not downloaded yet, or an album's or a playlist's
/// songs.
pub fn target_of(item: &SourceItem, offered: bool) -> Option<DownloadTarget> {
    if !offered || item.source == crate::logic::search::LIBRARY {
        return None;
    }
    match item.kind {
        ItemKind::Track if !item.downloaded => match &item.track {
            Some(track @ TrackRef::Source(_)) => Some(DownloadTarget::Track { track: track.clone() }),
            _ => None,
        },
        ItemKind::Album | ItemKind::Playlist => Some(DownloadTarget::Collection {
            plugin: item.source.clone(),
            id: item.id.clone(),
            item_kind: item.kind,
        }),
        _ => None,
    }
}

/// The downloads folder when the person chose none (ADR-0025 §2, ADR-0041
/// §5): `Jellyfesh` in the Music folder as the desktop names it (GLib's
/// `user_special_dir(Music)`, from `user-dirs.dirs`: `~/音楽` in Japanese,
/// `~/Musik` in German). In the Flatpak that is the folder its manifest
/// makes writable (`xdg-music/Jellyfesh:create`); Flatpak writes the real
/// Music folder into the sandbox's `user-dirs.dirs`. Without a Music folder
/// the core works one out.
pub fn default_folder(music: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    music.filter(|m| m.is_absolute()).map(|m| m.join("Jellyfesh"))
}

/// What choosing Download does (ADR-0041 §3).
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// Ask Each Time is off: this command, with the settings as they are.
    Now(Command),
    /// The Download sheet, starting from the settings.
    Ask(Sheet),
}

/// Download on `target`, named `name` (the song's, album's or playlist's).
pub fn start(target: DownloadTarget, name: String, settings: &DownloadSettings) -> Start {
    if settings.ask_each_time {
        Start::Ask(Sheet::new(target, name, settings))
    } else {
        Start::Now(Command::Download {
            target,
            choices: None,
        })
    }
}

/// The Download sheet (ADR-0041 §1): one download's folder, quality and
/// what to include, starting from Settings › Downloads; Use These Settings
/// Next Time and Don't Ask Again keep them as the settings too.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub target: DownloadTarget,
    /// The title's name: "Download “{name}”".
    pub name: String,
    pub choices: DownloadChoices,
}

impl Sheet {
    pub fn new(target: DownloadTarget, name: String, settings: &DownloadSettings) -> Sheet {
        Sheet {
            target,
            name,
            choices: DownloadChoices::from_settings(settings),
        }
    }

    /// The folder the row shows: the one chosen for this download, else the
    /// folder in use (`DownloadsSnapshot::folder`).
    pub fn folder<'a>(&'a self, in_use: &'a Path) -> &'a Path {
        self.choices.folder.as_deref().unwrap_or(in_use)
    }

    /// Whether the tags' checkboxes change anything, by Settings' rule
    /// (ADR-0034 §3): converted files take them always, originals only with
    /// Add Missing Tags on.
    pub fn tags_apply(&self) -> bool {
        self.choices.quality != DownloadQuality::Original || self.choices.add_missing_tags
    }

    /// Use These Settings Next Time as shown: ticked, and whether the
    /// person can untick it. Don't Ask Again ticks it and holds it: without
    /// the sheet, later downloads use the settings, so they must be these.
    pub fn use_next_time(&self) -> (bool, bool) {
        let locked = self.choices.dont_ask_again;
        (self.choices.use_next_time || locked, !locked)
    }

    /// The note under Don't Ask Again, while it is ticked.
    pub fn shows_dont_ask_note(&self) -> bool {
        self.choices.dont_ask_again
    }

    /// Download: the command, with these choices.
    pub fn command(&self) -> Command {
        Command::Download {
            target: self.target.clone(),
            choices: Some(Box::new(DownloadChoices {
                use_next_time: self.use_next_time().0,
                ..self.choices.clone()
            })),
        }
    }
}

/// What a downloaded song plays: its library track once the library has
/// it, else the source's song, which plays the file too (ADR-0025 §4).
pub fn track(item: &DownloadItem) -> TrackRef {
    match item.library_id {
        Some(id) => TrackRef::Library(id),
        None => TrackRef::Source(item.track.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::SourceTrack;
    use std::path::PathBuf;

    fn song(id: u64, plugin: &str, album: Option<&str>, artist: &str, state: DownloadState) -> DownloadItem {
        DownloadItem {
            id,
            track: SourceTrack {
                plugin: plugin.into(),
                id: format!("t{id}"),
                title: format!("Song {id}"),
                artist: Some(artist.into()),
                album: album.map(String::from),
                duration_ms: None,
                artwork_url: None,
                isrc: None,
                artist_id: None,
                album_id: None,
            },
            source: plugin.into(),
            state,
            bytes_done: 0,
            bytes_total: None,
            path: None,
            library_id: None,
            original: true,
        }
    }

    fn snapshot(items: Vec<DownloadItem>, paused: Option<DownloadsPaused>) -> DownloadsSnapshot {
        DownloadsSnapshot {
            version: 1,
            folder: PathBuf::from("/music"),
            items,
            bytes_used: 0,
            paused,
        }
    }

    #[test]
    fn splits_what_is_in_progress_from_what_is_downloaded() {
        let d = snapshot(
            vec![
                song(1, "j", Some("A"), "X", DownloadState::Downloading),
                song(2, "j", Some("A"), "X", DownloadState::Queued),
                song(3, "j", Some("B"), "Y", DownloadState::Done),
            ],
            None,
        );
        let ids = |v: Vec<&DownloadItem>| v.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(in_progress(&d)), [1, 2]);
        assert_eq!(ids(finished(&d)), [3]);
    }

    #[test]
    fn says_waiting_a_percentage_or_why_it_failed() {
        let mut item = song(1, "j", None, "X", DownloadState::Queued);
        assert_eq!(progress(&item), Progress::Waiting);
        item.state = DownloadState::Downloading;
        assert_eq!(progress(&item), Progress::Downloading(None));
        item.bytes_total = Some(400);
        item.bytes_done = 100;
        assert_eq!(progress(&item), Progress::Downloading(Some(25)));
        item.bytes_done = 900;
        assert_eq!(progress(&item), Progress::Downloading(Some(100)));
        let error = DownloadError::NotAllowed {
            service: "Jellyfin".into(),
        };
        item.state = DownloadState::Failed { error: error.clone() };
        assert_eq!(progress(&item), Progress::Failed(error));
    }

    #[test]
    fn says_why_downloads_wait_only_while_some_wait() {
        let queued = || vec![song(1, "j", None, "X", DownloadState::Queued)];
        assert_eq!(
            waiting_because(&snapshot(queued(), Some(DownloadsPaused::Metered))),
            Some(DownloadsPaused::Metered)
        );
        assert_eq!(waiting_because(&snapshot(queued(), None)), None);
        let done = vec![song(1, "j", None, "X", DownloadState::Done)];
        assert_eq!(
            waiting_because(&snapshot(done, Some(DownloadsPaused::Offline))),
            None
        );
    }

    #[test]
    fn groups_downloaded_songs_by_source_and_album() {
        let d = snapshot(
            vec![
                song(1, "j", Some("A"), "X", DownloadState::Done),
                song(2, "j", Some("A"), "X", DownloadState::Done),
                song(3, "s", Some("A"), "X", DownloadState::Done),
                song(4, "s", Some("B"), "X", DownloadState::Done),
                song(5, "s", Some("B"), "Z", DownloadState::Done),
                song(6, "s", None, "Z", DownloadState::Queued),
            ],
            None,
        );
        let albums = albums(&d);
        let shape: Vec<(Option<&str>, Option<&str>, Vec<u64>)> = albums
            .iter()
            .map(|a| {
                (
                    a.title.as_deref(),
                    a.artist.as_deref(),
                    a.songs.iter().map(|s| s.id).collect(),
                )
            })
            .collect();
        assert_eq!(
            shape,
            [
                (Some("A"), Some("X"), vec![1, 2]),
                (Some("A"), Some("X"), vec![3]),
                (Some("B"), None, vec![4, 5]),
            ]
        );
    }

    fn item(kind: ItemKind, downloaded: bool) -> SourceItem {
        let track = (kind == ItemKind::Track)
            .then(|| TrackRef::Source(song(1, "j", None, "X", DownloadState::Done).track));
        SourceItem {
            source: "j".into(),
            kind,
            id: "x".into(),
            title: "X".into(),
            subtitle: None,
            album: None,
            duration_ms: None,
            artwork: None,
            artwork_hash: None,
            playable: true,
            unplayable_reason: None,
            track,
            also_in: Vec::new(),
            link: None,
            artist_id: None,
            album_id: None,
            downloaded,
        }
    }

    #[test]
    fn download_is_offered_for_songs_albums_and_playlists_of_sources_that_allow_it() {
        assert!(matches!(
            target_of(&item(ItemKind::Track, false), true),
            Some(DownloadTarget::Track { .. })
        ));
        assert_eq!(
            target_of(&item(ItemKind::Track, true), true),
            None,
            "downloaded already"
        );
        assert_eq!(
            target_of(&item(ItemKind::Track, false), false),
            None,
            "not offered"
        );
        assert_eq!(
            target_of(&item(ItemKind::Album, false), true),
            Some(DownloadTarget::Collection {
                plugin: "j".into(),
                id: "x".into(),
                item_kind: ItemKind::Album,
            })
        );
        assert!(target_of(&item(ItemKind::Playlist, false), true).is_some());
        assert_eq!(target_of(&item(ItemKind::Artist, false), true), None);
        let mut library = item(ItemKind::Album, false);
        library.source = crate::logic::search::LIBRARY.into();
        assert_eq!(target_of(&library, true), None);
    }

    fn album() -> DownloadTarget {
        DownloadTarget::Collection {
            plugin: "j".into(),
            id: "al-1".into(),
            item_kind: ItemKind::Album,
        }
    }

    #[test]
    fn download_asks_first_while_ask_each_time_is_on() {
        let settings = DownloadSettings::default();
        assert!(settings.ask_each_time, "on by default");
        let Start::Ask(sheet) = start(album(), "Slow Tide".into(), &settings) else {
            panic!("asks");
        };
        assert_eq!(sheet.name, "Slow Tide");
        assert_eq!(sheet.choices, DownloadChoices::from_settings(&settings));
        let quiet = DownloadSettings {
            ask_each_time: false,
            ..settings
        };
        assert_eq!(
            start(album(), "Slow Tide".into(), &quiet),
            Start::Now(Command::Download {
                target: album(),
                choices: None
            })
        );
    }

    #[test]
    fn the_sheet_starts_from_the_settings_and_sends_its_choices() {
        let settings = DownloadSettings {
            quality: DownloadQuality::High,
            save_lrc_files: true,
            ..DownloadSettings::default()
        };
        let mut sheet = Sheet::new(album(), "Slow Tide".into(), &settings);
        let in_use = PathBuf::from("/home/ann/Music/Jellyfesh");
        assert_eq!(sheet.folder(&in_use), in_use.as_path(), "the folder in use");
        assert!(sheet.tags_apply(), "a converted file takes the tags");
        sheet.choices.quality = DownloadQuality::Original;
        assert!(
            !sheet.tags_apply(),
            "an original without Add Missing Tags: greyed"
        );
        sheet.choices.add_missing_tags = true;
        assert!(sheet.tags_apply());
        sheet.choices.folder = Some("/media/usb/Music".into());
        assert_eq!(sheet.folder(&in_use), Path::new("/media/usb/Music"));
        let Command::Download { target, choices } = sheet.command() else {
            panic!("a download");
        };
        assert_eq!(target, album());
        let choices = choices.expect("the sheet's");
        assert_eq!(choices.folder.as_deref(), Some(Path::new("/media/usb/Music")));
        assert_eq!(choices.quality, DownloadQuality::Original);
        assert!(choices.add_missing_tags && choices.save_lrc_files);
        assert!(
            !choices.use_next_time && !choices.dont_ask_again,
            "for this download only"
        );
    }

    #[test]
    fn dont_ask_again_keeps_the_choices_too() {
        let mut sheet = Sheet::new(album(), "Slow Tide".into(), &DownloadSettings::default());
        assert_eq!(sheet.use_next_time(), (false, true));
        assert!(!sheet.shows_dont_ask_note());
        sheet.choices.dont_ask_again = true;
        assert_eq!(sheet.use_next_time(), (true, false), "ticked and held");
        assert!(sheet.shows_dont_ask_note());
        let Command::Download { choices, .. } = sheet.command() else {
            panic!("a download");
        };
        let choices = choices.unwrap();
        assert!(choices.use_next_time && choices.dont_ask_again);
        // Unticked again, Use These Settings Next Time is as the person left it.
        sheet.choices.dont_ask_again = false;
        assert_eq!(sheet.use_next_time(), (false, true));
        sheet.choices.use_next_time = true;
        assert_eq!(sheet.use_next_time(), (true, true));
    }

    #[test]
    fn downloads_go_to_jellyfesh_in_the_music_folder_by_its_own_name() {
        assert_eq!(
            default_folder(Some(PathBuf::from("/home/ann/音楽"))),
            Some(PathBuf::from("/home/ann/音楽/Jellyfesh"))
        );
        assert_eq!(
            default_folder(Some(PathBuf::from("/home/ann/Music"))),
            Some(PathBuf::from("/home/ann/Music/Jellyfesh"))
        );
        assert_eq!(default_folder(None), None, "the core works one out");
        assert_eq!(
            default_folder(Some(PathBuf::from("Music"))),
            None,
            "never a relative folder"
        );
    }

    #[test]
    fn a_downloaded_song_plays_from_the_library_once_it_is_there() {
        let mut item = song(1, "j", None, "X", DownloadState::Done);
        assert!(matches!(track(&item), TrackRef::Source(s) if s.id == "t1"));
        item.library_id = Some(42);
        assert_eq!(track(&item), TrackRef::Library(42));
    }
}
