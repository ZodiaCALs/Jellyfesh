//! The library at scale: the queries behind the apps' pages on a synthetic
//! catalogue of 50 000 tracks (invented names, no audio files), generated in
//! the test. Timings are printed, not asserted: run
//! `cargo test --release -p jf-library --test library scale:: -- --ignored --nocapture`.
//! `JF_SCALE_KEEP=<dir>` keeps the database there for a closer look.

use std::time::{Duration, Instant};

use jf_library::{AlbumSort, Library, PlaylistItem, TrackQuery, TrackSort};
use rusqlite::{Connection, params};

/// A small, deterministic random source (an LCG), so every run has the same catalogue.
pub struct Lcg(u64);

impl Lcg {
    pub fn new(seed: u64) -> Lcg {
        Lcg(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// Uniform in `0..n`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    /// Skewed towards 0 (a few artists have most of the albums).
    pub fn skewed(&mut self, n: u64) -> u64 {
        let u = self.below(1_000_000) as f64 / 1_000_000.0;
        ((u * u * u) * n as f64) as u64
    }
}

const WORDS: &[&str] = &[
    "love",
    "night",
    "moon",
    "river",
    "blue",
    "fire",
    "dream",
    "light",
    "summer",
    "rain",
    "heart",
    "city",
    "gold",
    "wild",
    "home",
    "storm",
    "echo",
    "glass",
    "paper",
    "silver",
    "晴天",
    "夜曲",
    "さくら",
    "사랑",
    "Été",
    "Señor",
    "Ångström",
    "zero",
    "alpha",
    "omega",
];

fn words(rng: &mut Lcg, count: u64) -> String {
    (0..count.max(1))
        .map(|_| WORDS[rng.below(WORDS.len() as u64) as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the generated catalogue holds.
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub albums: i64,
    pub artists: i64,
    /// The artist with the most albums.
    pub big_artist: i64,
    /// An artist with one album.
    pub small_artist: i64,
    /// A playlist of 5 000 entries.
    pub big_playlist: i64,
    pub album: i64,
}

/// Writes a catalogue of about `tracks` tracks into the library at `db`
/// (already migrated), as the scanner would have: albums of 6 to 20 tracks
/// by 2 500 artists (skewed, with compilations and featured artists),
/// covers for most albums, 20 playlists and play statistics.
pub fn generate(db: &std::path::Path, root_dir: &std::path::Path, tracks: i64) -> Shape {
    let lib = Library::open(db, &root_dir.join("cache")).unwrap();
    let root = lib.add_root(root_dir).unwrap();
    drop(lib);
    let mut rng = Lcg::new(0x5eed);
    let mut conn = Connection::open(db).unwrap();
    let tx = conn.transaction().unwrap();
    let artists = 2_500_i64;
    for a in 0..artists {
        let name_words = 1 + rng.below(2);
        let name = format!("{} {}", words(&mut rng, name_words), a);
        tx.execute(
            "INSERT INTO artists (name, name_norm) VALUES (?1, ?2)",
            params![name, name.to_lowercase()],
        )
        .unwrap();
    }
    let various = artists + 1;
    tx.execute(
        "INSERT INTO artists (name, name_norm) VALUES ('Various Artists', 'various artists')",
        [],
    )
    .unwrap();
    let artist_name = |tx: &rusqlite::Transaction<'_>, id: i64| -> String {
        tx.query_row("SELECT name FROM artists WHERE id = ?1", [id], |r| r.get(0))
            .unwrap()
    };
    let (mut track_id, mut album_id) = (0_i64, 0_i64);
    let mut album_count_by_artist = vec![0_i64; artists as usize + 2];
    while track_id < tracks {
        album_id += 1;
        let compilation = rng.below(100) < 5;
        let album_artist = if compilation {
            various
        } else {
            1 + rng.skewed(artists as u64) as i64
        };
        album_count_by_artist[album_artist as usize] += 1;
        let album_artist_name = artist_name(&tx, album_artist);
        let title_words = 1 + rng.below(3);
        let title = format!("{} {album_id}", words(&mut rng, title_words));
        tx.execute(
            "INSERT INTO albums (id, title, album_artist, title_norm, artist_norm) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                album_id,
                title,
                album_artist_name,
                title.to_lowercase(),
                album_artist_name.to_lowercase()
            ],
        )
        .unwrap();
        let year = (rng.below(100) >= 5).then(|| 1960 + rng.below(67) as i64);
        let hash = (rng.below(100) >= 10).then(|| blake3::hash(&album_id.to_le_bytes()).to_hex().to_string());
        if let Some(hash) = &hash {
            tx.execute(
                "INSERT INTO artwork (hash, file_name, mime, byte_len) VALUES (?1, ?2, 'image/jpeg', 100000)",
                params![hash, format!("{hash}.jpg")],
            )
            .unwrap();
        }
        let added_at = 1_700_000_000 + rng.below(100_000_000) as i64;
        let discs = if rng.below(100) < 10 { 2 } else { 1 };
        let count = 6 + rng.below(15) as i64;
        for n in 0..count {
            if track_id >= tracks {
                break;
            }
            track_id += 1;
            let artist = if compilation {
                1 + rng.below(artists as u64) as i64
            } else {
                album_artist
            };
            let artist_text = artist_name(&tx, artist);
            let featured = (rng.below(100) < 10).then(|| 1 + rng.below(artists as u64) as i64);
            let shown_artist = match featured {
                Some(f) if f != artist => format!("{artist_text} feat. {}", artist_name(&tx, f)),
                _ => artist_text.clone(),
            };
            let song_words = 1 + rng.below(4);
            let song = format!("{} {track_id}", words(&mut rng, song_words));
            tx.execute(
                "INSERT INTO tracks (id, root_id, path, file_size, mtime_ns, title, artist, album, album_artist,
                    album_id, track_no, disc_no, year, genre, duration_ms, sample_rate, channels, codec,
                    artwork_hash, title_norm, artist_norm, album_norm, added_at, updated_at)
                 VALUES (?1, ?2, ?3, 30000000, 1, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 44100, 2, 'flac',
                    ?14, ?15, ?16, ?17, ?18, ?18)",
                params![
                    track_id,
                    root,
                    format!("{}/m/{album_id}/{n:02}.flac", root_dir.display()),
                    song,
                    shown_artist,
                    title,
                    album_artist_name,
                    album_id,
                    n % (count / discs).max(1) + 1,
                    n / (count / discs).max(1) + 1,
                    year,
                    ["Rock", "Pop", "Jazz", "Classical", "Electronic"][rng.below(5) as usize],
                    90_000 + rng.below(510_000) as i64,
                    hash,
                    song.to_lowercase(),
                    shown_artist.to_lowercase(),
                    title.to_lowercase(),
                    added_at + n,
                ],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?1, ?2, 0)",
                params![track_id, artist],
            )
            .unwrap();
            if let Some(f) = featured.filter(|f| *f != artist) {
                tx.execute(
                    "INSERT INTO track_artists (track_id, artist_id, position) VALUES (?1, ?2, 1)",
                    params![track_id, f],
                )
                .unwrap();
            }
        }
    }
    // Play statistics: 8 000 tracks played, 2 000 favourites.
    for n in 0..8_000_i64 {
        let id = 1 + rng.below(tracks as u64) as i64;
        let path: String = tx
            .query_row("SELECT path FROM tracks WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        tx.execute(
            "INSERT OR IGNORE INTO item_stats (kind, path, track_id, play_count, last_played_ms, favorite_at_ms)
             VALUES (0, ?1, ?2, ?3, ?4, ?5)",
            params![
                path,
                id,
                1 + rng.below(40) as i64,
                1_700_000_000_000 + n * 60_000,
                (n % 4 == 0).then_some(1_700_000_000_000 + n),
            ],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    drop(conn);
    let big_artist = album_count_by_artist
        .iter()
        .enumerate()
        .take(artists as usize + 1)
        .max_by_key(|(_, n)| **n)
        .map(|(i, _)| i as i64)
        .unwrap();
    let small_artist = album_count_by_artist
        .iter()
        .enumerate()
        .take(artists as usize + 1)
        .skip(1)
        .find(|(_, n)| **n == 1)
        .map(|(i, _)| i as i64)
        .unwrap();
    // Playlists through the library, as the apps make them.
    let lib = Library::open(db, &root_dir.join("cache")).unwrap();
    let mut big_playlist = 0;
    for p in 0..20_i64 {
        let id = lib.create_playlist(&format!("playlist {p}")).unwrap();
        let size = if p == 0 { 5_000 } else { 10 + p * 37 };
        let items: Vec<PlaylistItem> = (0..size)
            .map(|n| PlaylistItem::Library(1 + (n * 7919 + p) % tracks))
            .collect();
        lib.add_to_playlist(id, &items, None).unwrap();
        if p == 0 {
            big_playlist = id;
        }
    }
    Shape {
        albums: album_id,
        artists: artists + 1,
        big_artist,
        small_artist,
        big_playlist,
        album: album_id / 2,
    }
}

/// The median of `runs` timed runs after one warm-up; `rows` from the last.
fn median(runs: usize, mut run: impl FnMut() -> usize) -> (Duration, usize) {
    let mut rows = run();
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let started = Instant::now();
            rows = run();
            started.elapsed()
        })
        .collect();
    times.sort();
    (times[times.len() / 2], rows)
}

#[test]
#[ignore = "timings on 50k synthetic tracks; run with --release -- --ignored --nocapture"]
fn pages_at_scale() {
    let kept = std::env::var_os("JF_SCALE_KEEP").map(std::path::PathBuf::from);
    let temp = tempfile::tempdir().unwrap();
    let dir = kept.clone().unwrap_or_else(|| temp.path().to_path_buf());
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("library.db");
    let _ = std::fs::remove_file(&db);
    let started = Instant::now();
    let shape = generate(&db, &dir, 50_000);
    println!("generated {shape:?} in {:?}", started.elapsed());
    let lib = Library::open(&db, &dir.join("cache")).unwrap();
    let mut table: Vec<(String, Duration, usize)> = Vec::new();
    let mut time = |what: &str, run: &mut dyn FnMut() -> usize| {
        let (took, rows) = median(7, run);
        println!("{what:>58}: {rows:>6} rows in {took:>12.3?}");
        table.push((what.to_owned(), took, rows));
    };
    let last = |n: i64| (n as usize).saturating_sub(100);

    for sort in [
        AlbumSort::Title,
        AlbumSort::Artist,
        AlbumSort::Year,
        AlbumSort::Added,
    ] {
        for offset in [0, shape.albums as usize / 2, last(shape.albums)] {
            time(&format!("albums_sorted {sort:?} desc from {offset}"), &mut || {
                lib.albums_sorted(sort, true, offset, 100).unwrap().len()
            });
        }
    }
    for offset in [0, shape.artists as usize / 2, last(shape.artists)] {
        time(&format!("artists from {offset}"), &mut || {
            lib.artists(offset, 100).unwrap().len()
        });
    }
    for sort in [
        TrackSort::Title,
        TrackSort::Artist,
        TrackSort::Album,
        TrackSort::Year,
        TrackSort::Duration,
        TrackSort::Added,
        TrackSort::Path,
    ] {
        for offset in [0, 25_000, 49_900] {
            time(&format!("tracks {sort:?} from {offset}"), &mut || {
                lib.tracks(&TrackQuery {
                    sort,
                    offset,
                    limit: 100,
                    ..TrackQuery::default()
                })
                .unwrap()
                .len()
            });
        }
    }
    time("album page: album + album_tracks", &mut || {
        lib.album(shape.album).unwrap().unwrap();
        lib.album_tracks(shape.album).unwrap().len()
    });
    for (name, artist) in [("big", shape.big_artist), ("small", shape.small_artist)] {
        time(&format!("artist page ({name}): artist + albums"), &mut || {
            lib.artist(artist).unwrap().unwrap();
            lib.artist_albums(artist).unwrap().len()
        });
        time(
            &format!("artist page ({name}): tracks by artist, 1000"),
            &mut || {
                lib.tracks(&TrackQuery {
                    artist_id: Some(artist),
                    sort: TrackSort::Artist,
                    limit: 1_000,
                    ..TrackQuery::default()
                })
                .unwrap()
                .len()
            },
        );
        time(
            &format!("artist page ({name}): + is_favorite each (N+1)"),
            &mut || {
                let tracks = lib
                    .tracks(&TrackQuery {
                        artist_id: Some(artist),
                        sort: TrackSort::Artist,
                        limit: 1_000,
                        ..TrackQuery::default()
                    })
                    .unwrap();
                tracks
                    .iter()
                    .filter(|t| lib.is_favorite(&PlaylistItem::Library(t.id)).unwrap())
                    .count()
                    + tracks.len()
            },
        );
    }
    time("artists 0..100000 (to find one name)", &mut || {
        lib.artists(0, 100_000).unwrap().len()
    });
    time("playlists", &mut || lib.playlists().unwrap().len());
    time("playlist (one)", &mut || {
        usize::from(lib.playlist(shape.big_playlist).unwrap().is_some())
    });
    for offset in [0, 4_900] {
        time(
            &format!("playlist entries from {offset}, 100, + favourites (2 queries)"),
            &mut || {
                let entries = lib.playlist_entries(shape.big_playlist, offset, 100).unwrap();
                let favorites = lib.playlist_favorites(shape.big_playlist, offset, 100).unwrap();
                entries.len() + favorites.iter().filter(|f| **f).count()
            },
        );
        time(&format!("playlist entries from {offset}, 100"), &mut || {
            lib.playlist_entries(shape.big_playlist, offset, 100)
                .unwrap()
                .len()
        });
        time(
            &format!("playlist entries from {offset} + is_favorite each (N+1)"),
            &mut || {
                let entries = lib.playlist_entries(shape.big_playlist, offset, 100).unwrap();
                entries
                    .iter()
                    .filter(|e| lib.is_favorite(&e.item).unwrap())
                    .count()
                    + entries.len()
            },
        );
    }
    time("playlist entries, all 5000", &mut || {
        lib.playlist_entries(shape.big_playlist, 0, usize::MAX)
            .unwrap()
            .len()
    });
    time("songs page of 100 + is_favorite each (N+1)", &mut || {
        let tracks = lib
            .tracks(&TrackQuery {
                sort: TrackSort::Title,
                offset: 25_000,
                limit: 100,
                ..TrackQuery::default()
            })
            .unwrap();
        tracks
            .iter()
            .filter(|t| lib.is_favorite(&PlaylistItem::Library(t.id)).unwrap())
            .count()
            + tracks.len()
    });
    time("favorites 100", &mut || lib.favorites(0, 100).unwrap().len());
    time("recently played 100", &mut || {
        lib.recently_played(100).unwrap().len()
    });
    time("most played 100", &mut || lib.most_played(100).unwrap().len());
    time("recently added 100", &mut || {
        lib.recently_added(100).unwrap().len()
    });
    time("recently added 200 (Discover)", &mut || {
        lib.recently_added(200).unwrap().len()
    });
    time("stats", &mut || {
        usize::try_from(lib.stats().unwrap().tracks).unwrap()
    });
    for text in ["love", "moon river", "晴天", "artist 17", "zz", "Ångström 12"] {
        time(&format!("search {text:?}"), &mut || {
            let found = lib.search(text, 50).unwrap();
            found.tracks.len() + found.albums.len() + found.artists.len()
        });
    }
    let total: Duration = table.iter().map(|(_, took, _)| *took).sum();
    println!("total of medians: {total:?}");
    if kept.is_some() {
        println!("kept {}", db.display());
    }
}

/// A JPEG cover of `side` pixels: a gradient with noise, so it compresses
/// like a photograph rather than a flat colour.
pub fn noisy_jpeg(side: u32, quality: u8) -> Vec<u8> {
    let mut rng = Lcg::new(u64::from(side));
    let picture = image::RgbImage::from_fn(side, side, |x, y| {
        let noise = rng.below(48) as u8;
        image::Rgb([
            ((x * 255 / side) as u8).saturating_add(noise),
            ((y * 255 / side) as u8).saturating_add(noise / 2),
            (((x + y) * 127 / side) as u8).saturating_add(noise / 3),
        ])
    });
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode(picture.as_raw(), side, side, image::ExtendedColorType::Rgb8)
        .unwrap();
    bytes
}

#[test]
#[ignore = "timings of thumbnail making; run with --release -- --ignored --nocapture"]
fn thumbnails_at_scale() {
    let dir = tempfile::tempdir().unwrap();
    for side in [600, 1400, 3000] {
        let cover = noisy_jpeg(side, 90);
        for size in [64, 128, 256, 512, 1024] {
            let target = dir.path().join(format!("{side}-{size}.jpg"));
            let (took, _) = median(5, || {
                let _ = std::fs::remove_file(&target);
                jf_library::make_thumbnail(&cover, size, &target).unwrap();
                1
            });
            println!(
                "thumbnail {size:>4} px from a {side} px JPEG ({:>4} KiB): {took:>10.3?}",
                cover.len() / 1024
            );
        }
    }
}

/// The page query before v0.1.0, kept as the reference for what each page holds.
fn reference_page(conn: &Connection, q: &TrackQuery) -> Vec<i64> {
    let dir = if q.descending { "DESC" } else { "ASC" };
    let (nulls_last, keys): (&str, &[&str]) = match q.sort {
        TrackSort::Title => ("", &["t.title_norm", "t.id"]),
        TrackSort::Artist => (
            "t.artist IS NULL, ",
            &[
                "t.artist_norm",
                "t.album_norm",
                "t.disc_no",
                "t.track_no",
                "t.title_norm",
                "t.id",
            ],
        ),
        TrackSort::Album => (
            "t.album IS NULL, ",
            &[
                "t.album_norm",
                "t.album_id",
                "t.disc_no",
                "t.track_no",
                "t.title_norm",
                "t.id",
            ],
        ),
        TrackSort::Year => (
            "t.year IS NULL, ",
            &[
                "t.year",
                "t.album_norm",
                "t.disc_no",
                "t.track_no",
                "t.title_norm",
                "t.id",
            ],
        ),
        TrackSort::Duration => ("t.duration_ms IS NULL, ", &["t.duration_ms", "t.id"]),
        TrackSort::Path => ("", &["t.path"]),
        TrackSort::Added => ("", &["t.added_at", "t.id"]),
    };
    let order: Vec<String> = keys.iter().map(|key| format!("{key} {dir}")).collect();
    let sql = format!(
        "SELECT t.id FROM tracks t
         WHERE (?1 IS NULL OR t.album_id = ?1)
           AND (?2 IS NULL OR t.id IN (SELECT track_id FROM track_artists WHERE artist_id = ?2))
         ORDER BY {nulls_last}{}
         LIMIT ?3 OFFSET ?4",
        order.join(", ")
    );
    let limit = i64::try_from(q.limit).unwrap_or(i64::MAX);
    let offset = i64::try_from(q.offset).unwrap_or(i64::MAX);
    conn.prepare(&sql)
        .unwrap()
        .query_map(params![q.album_id, q.artist_id, limit, offset], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn pages_hold_what_they_held_before_the_read_indexes() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("library.db");
    let shape = generate(&db, dir.path(), 1_500);
    // Unknown values for every order that puts them last, some shared.
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "UPDATE tracks SET artist = NULL, artist_norm = '' WHERE id % 13 = 0;
         UPDATE tracks SET album = NULL, album_norm = '', album_id = NULL WHERE id % 17 = 0;
         UPDATE tracks SET duration_ms = NULL WHERE id % 11 = 0;
         UPDATE tracks SET disc_no = NULL, track_no = NULL WHERE id % 7 = 0;",
    )
    .unwrap();
    let lib = Library::open(&db, &dir.path().join("cache")).unwrap();
    let total = 1_500_usize;
    for sort in [
        TrackSort::Artist,
        TrackSort::Title,
        TrackSort::Album,
        TrackSort::Year,
        TrackSort::Duration,
        TrackSort::Path,
        TrackSort::Added,
    ] {
        let unknown = match sort {
            TrackSort::Artist => "artist IS NULL",
            TrackSort::Album => "album IS NULL",
            TrackSort::Year => "year IS NULL",
            TrackSort::Duration => "duration_ms IS NULL",
            _ => "0",
        };
        let known: usize = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM tracks WHERE NOT ({unknown})"),
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap() as usize;
        for descending in [false, true] {
            for (album_id, artist_id) in [
                (None, None),
                (Some(shape.album), None),
                (None, Some(shape.big_artist)),
                (Some(shape.album), Some(shape.big_artist)),
            ] {
                for offset in [
                    0,
                    1,
                    99,
                    known.saturating_sub(5),
                    known.saturating_sub(1),
                    known,
                    known + 1,
                    total - 3,
                    total,
                    total + 5,
                ] {
                    for limit in [0, 1, 10, 100, usize::MAX] {
                        let q = TrackQuery {
                            offset,
                            limit,
                            sort,
                            descending,
                            album_id,
                            artist_id,
                        };
                        let got: Vec<i64> = lib.tracks(&q).unwrap().iter().map(|t| t.id).collect();
                        assert_eq!(got, reference_page(&conn, &q), "{q:?}");
                        assert_eq!(got, lib.track_ids(&q).unwrap(), "{q:?}");
                    }
                }
            }
        }
    }
}

/// The Songs list's pages before and after the read indexes, on the same
/// 50 000 tracks: the page query before v0.1.0 on a copy of the database
/// without the indexes, then [`Library::tracks`].
#[test]
#[ignore = "timings on 50k synthetic tracks; run with --release -- --ignored --nocapture"]
fn songs_pages_before_and_after() {
    const COLUMNS: &str = "t.id, t.path, t.title, t.artist, t.album, t.album_artist, t.album_id,
        t.track_no, t.disc_no, t.year, t.genre, t.duration_ms, t.sample_rate, t.channels, t.bit_depth,
        t.codec, t.rg_track_gain, t.rg_track_peak, t.rg_album_gain, t.rg_album_peak, t.isrc,
        t.has_embedded_lyrics, t.artwork_hash, t.file_size, t.mtime_ns";
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("library.db");
    let shape = generate(&db, dir.path(), 50_000);
    let lib = Library::open(&db, &dir.path().join("cache")).unwrap();
    let before_db = dir.path().join("before.db");
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(&format!("VACUUM INTO '{}'", before_db.display()))
            .unwrap();
    }
    let before = Connection::open(&before_db).unwrap();
    before
        .execute_batch(
            "DROP INDEX tracks_sort_artist; DROP INDEX tracks_sort_album;
             DROP INDEX tracks_sort_year; DROP INDEX tracks_sort_duration;",
        )
        .unwrap();
    let old = |q: &TrackQuery| -> usize {
        let dir = if q.descending { "DESC" } else { "ASC" };
        let (nulls_last, keys): (&str, &[&str]) = match q.sort {
            TrackSort::Title => ("", &["t.title_norm", "t.id"]),
            TrackSort::Artist => (
                "t.artist IS NULL, ",
                &[
                    "t.artist_norm",
                    "t.album_norm",
                    "t.disc_no",
                    "t.track_no",
                    "t.title_norm",
                    "t.id",
                ],
            ),
            TrackSort::Album => (
                "t.album IS NULL, ",
                &[
                    "t.album_norm",
                    "t.album_id",
                    "t.disc_no",
                    "t.track_no",
                    "t.title_norm",
                    "t.id",
                ],
            ),
            TrackSort::Year => (
                "t.year IS NULL, ",
                &[
                    "t.year",
                    "t.album_norm",
                    "t.disc_no",
                    "t.track_no",
                    "t.title_norm",
                    "t.id",
                ],
            ),
            TrackSort::Duration => ("t.duration_ms IS NULL, ", &["t.duration_ms", "t.id"]),
            TrackSort::Path => ("", &["t.path"]),
            TrackSort::Added => ("", &["t.added_at", "t.id"]),
        };
        let order: Vec<String> = keys.iter().map(|key| format!("{key} {dir}")).collect();
        let sql = format!(
            "SELECT {COLUMNS} FROM tracks t
             WHERE (?1 IS NULL OR t.album_id = ?1)
               AND (?2 IS NULL OR t.id IN (SELECT track_id FROM track_artists WHERE artist_id = ?2))
             ORDER BY {nulls_last}{} LIMIT ?3 OFFSET ?4",
            order.join(", ")
        );
        let limit = i64::try_from(q.limit).unwrap_or(i64::MAX);
        let offset = i64::try_from(q.offset).unwrap_or(i64::MAX);
        let mut statement = before.prepare_cached(&sql).unwrap();
        let mut rows = statement
            .query(params![q.album_id, q.artist_id, limit, offset])
            .unwrap();
        let mut count = 0;
        while let Some(row) = rows.next().unwrap() {
            for column in 0..25 {
                let _: rusqlite::types::Value = row.get(column).unwrap();
            }
            count += 1;
        }
        count
    };
    println!(
        "{:>44} {:>12} {:>12}",
        "page of 100 (or the artist's 1000)", "before", "after"
    );
    let mut queries: Vec<(String, TrackQuery)> = Vec::new();
    for sort in [
        TrackSort::Artist,
        TrackSort::Album,
        TrackSort::Year,
        TrackSort::Duration,
        TrackSort::Title,
    ] {
        for descending in [false, true] {
            for offset in [0, 25_000, 49_900] {
                queries.push((
                    format!("{sort:?}{} from {offset}", if descending { " desc" } else { "" }),
                    TrackQuery {
                        sort,
                        descending,
                        offset,
                        ..TrackQuery::default()
                    },
                ));
            }
        }
    }
    for (name, artist) in [("big", shape.big_artist), ("small", shape.small_artist)] {
        queries.push((
            format!("artist's songs ({name})"),
            TrackQuery {
                artist_id: Some(artist),
                limit: 1_000,
                ..TrackQuery::default()
            },
        ));
    }
    for (name, q) in queries {
        let (was, rows_before) = median(5, || old(&q));
        let (now, rows_after) = median(5, || lib.tracks(&q).unwrap().len());
        assert_eq!(rows_before, rows_after, "{name}");
        println!("{name:>44} {was:>12.3?} {now:>12.3?}");
    }
}
