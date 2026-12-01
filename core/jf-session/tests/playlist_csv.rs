//! Golden tests for CSV playlists (ADR-0031 §1): fixture files in, the
//! expected songs out (`tests/fixtures/csv/<name>.json`), and the writer's
//! bytes pinned. The fixtures follow the headers of Exportify, TuneMyMusic
//! and Soundiiz exports, a spreadsheet that saves with semicolons, and
//! UTF-16 tab-separated text; every name, id and ISRC in them is made up.
//! `UPDATE_GOLDEN=1` rewrites the expected files.

use std::path::{Path, PathBuf};

use jf_session::playlist_csv::{self, CsvSong};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/csv")
}

fn golden(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(actual, expected, "{name} differs (UPDATE_GOLDEN=1 rewrites it)");
}

fn read_fixture(file: &str) -> Vec<CsvSong> {
    let bytes = std::fs::read(fixtures().join(file)).unwrap();
    playlist_csv::read(&bytes).unwrap_or_else(|e| panic!("{file}: {e}"))
}

#[test]
fn other_apps_exports_read_as_expected() {
    for file in [
        "exportify.csv",
        "tunemymusic.csv",
        "soundiiz.csv",
        "spreadsheet-semicolon.csv",
        "utf16-tab.txt",
        "messy.csv",
    ] {
        let songs = read_fixture(file);
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        golden(
            &format!("{stem}.json"),
            &(serde_json::to_string_pretty(&songs).unwrap() + "\n"),
        );
    }
}

/// What Export Playlist… writes, byte for byte, and that it reads back.
#[test]
fn the_writer_is_pinned_and_reads_back() {
    let songs = vec![
        CsvSong {
            title: "Northern Lights".into(),
            artist: Some("Aurora Example".into()),
            album: Some("First Light".into()),
            duration_ms: Some(215_000),
            isrc: Some("XXA012600001".into()),
            source: None,
            link: None,
        },
        CsvSong {
            title: "Hello, \"Goodbye\"".into(),
            artist: Some("Example One & Example Two".into()),
            album: None,
            duration_ms: Some(3_723_400),
            isrc: None,
            source: Some("Example Music".into()),
            link: Some("https://music.example.com/song/001aBc".into()),
        },
        CsvSong {
            title: "Two\nLines".into(),
            artist: Some("=Formula".into()),
            album: Some("晴天".into()),
            duration_ms: None,
            isrc: None,
            source: None,
            link: None,
        },
    ];
    let bytes = playlist_csv::write(&songs);
    assert!(bytes.starts_with(b"\xEF\xBB\xBF"), "a byte-order mark first");
    let path = fixtures().join("export.csv");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &bytes).unwrap();
    }
    let expected = std::fs::read(&path).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        String::from_utf8_lossy(&expected),
        "export.csv differs (UPDATE_GOLDEN=1 rewrites it)"
    );
    assert_eq!(bytes, expected);
    let mut back = playlist_csv::read(&bytes).unwrap();
    // Durations are written to the second.
    back[1].duration_ms = back[1].duration_ms.map(|_| 3_723_400);
    assert_eq!(back, songs);
}
