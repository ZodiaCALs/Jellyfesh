//! An invented library of 50 000 songs to measure with: 6 000 albums by 2 000 artists as tagged
//! files in folders with covers, scanned in by the core's own scanner, with playlists (one of
//! 5 000 songs), favourites and plays. Every name is made of a few words and a number, the
//! covers are noise, and the songs are silence.
//!
//! The songs are sparse: each says it lasts minutes and takes one block (about 200 MB for all of
//! them, and as much again for the covers and the core's copies of them). It is made once, in the
//! folder `JF_PERF_DIR` names (`/dev/shm/jf-perf` when it is not set: memory, so that the disk
//! is not measured), and read by every measurement after that: the core's here, the Linux app's
//! in `tools/perf/linux.py`. Delete the folder when done.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use jf_library::{Library, PlaylistItem, TrackQuery};

pub const SONGS: usize = 50_000;
pub const ALBUMS: usize = 6_000;
pub const ARTISTS: usize = 2_000;
/// The songs of the longest playlist.
pub const LONG_PLAYLIST: usize = 5_000;

/// A small, deterministic random source, so every run has the same library.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }

    /// Skewed towards 0: a few artists have most of the albums.
    fn skewed(&mut self, n: usize) -> usize {
        let u = self.below(1_000_000) as f64 / 1_000_000.0;
        (u * u * n as f64) as usize
    }
}

const WORDS: &[&str] = &[
    "Love",
    "Night",
    "Moon",
    "River",
    "Blue",
    "Fire",
    "Dream",
    "Light",
    "Summer",
    "Rain",
    "Heart",
    "City",
    "Gold",
    "Wild",
    "Home",
    "Storm",
    "Echo",
    "Glass",
    "Paper",
    "Silver",
    "晴天",
    "夜曲",
    "さくら",
    "사랑",
    "Été",
    "Señor",
    "Ångström",
    "Zero",
    "Alpha",
    "Omega",
];

const GENRES: &[&str] = &[
    "Rock",
    "Pop",
    "Jazz",
    "Classical",
    "Electronic",
    "Folk",
    "Ambient",
];

fn words(dice: &mut Dice, count: usize) -> String {
    let words: Vec<&str> = (0..count.max(1))
        .map(|_| WORDS[dice.below(WORDS.len())])
        .collect();
    words.join(" ")
}

/// A song's tags.
pub struct Tags<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub album_artist: &'a str,
    pub track: usize,
    pub year: usize,
    pub genre: &'a str,
}

/// Writes a song of silence: a WAV file whose tags come first and whose `seconds` of samples are
/// a hole in the file.
pub fn write_song(path: &Path, tags: &Tags<'_>, seconds: u32) {
    let mut frames = Vec::new();
    for (id, value) in [
        ("TIT2", tags.title),
        ("TPE1", tags.artist),
        ("TALB", tags.album),
        ("TPE2", tags.album_artist),
        ("TRCK", &tags.track.to_string()),
        ("TDRC", &tags.year.to_string()),
        ("TCON", tags.genre),
    ] {
        frames.extend_from_slice(id.as_bytes());
        // An ID3v2.4 frame: its size seven bits a byte, no flags, UTF-8 text.
        frames.extend_from_slice(&seven_bits(value.len() + 1));
        frames.extend_from_slice(&[0, 0, 3]);
        frames.extend_from_slice(value.as_bytes());
    }
    let mut tag = b"ID3\x04\0\0".to_vec();
    tag.extend_from_slice(&seven_bits(frames.len()));
    tag.extend_from_slice(&frames);
    if tag.len() % 2 == 1 {
        tag.push(0);
    }
    let samples = seconds * 44_100 * 4;
    let mut file = Vec::with_capacity(tag.len() + 52);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(4 + 24 + 8 + tag.len() as u32 + 8 + samples).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend_from_slice(&44_100_u32.to_le_bytes());
    file.extend_from_slice(&(44_100_u32 * 4).to_le_bytes());
    file.extend_from_slice(b"\x04\0\x10\0id3 ");
    file.extend_from_slice(&(tag.len() as u32).to_le_bytes());
    file.extend_from_slice(&tag);
    file.extend_from_slice(b"data");
    file.extend_from_slice(&samples.to_le_bytes());
    let mut out = std::fs::File::create(path).unwrap();
    out.write_all(&file).unwrap();
    out.set_len(file.len() as u64 + u64::from(samples)).unwrap();
}

/// A number of ID3v2, which leaves out the top bit of each byte.
fn seven_bits(value: usize) -> [u8; 4] {
    [21, 14, 7, 0].map(|shift| ((value >> shift) & 0x7f) as u8)
}

/// A square JPEG cover that compresses like a photograph; `seed` makes it another's.
pub fn cover(side: u32, seed: u64) -> Vec<u8> {
    let mut dice = Dice(seed);
    let picture = image::RgbImage::from_fn(side, side, |x, y| {
        let noise = dice.below(12) as u32;
        image::Rgb([
            (x * 200 / side + noise) as u8,
            (y * 160 / side + 40 + noise / 2) as u8,
            ((x + y) * 90 / side + 30 + noise / 3) as u8,
        ])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .expect("a JPEG");
    bytes.into_inner()
}

/// Writes `songs` songs in `albums` albums by `artists` artists below `music`; `first` numbers
/// them, so another call's are others.
pub fn write_albums(music: &Path, first: usize, songs: usize, albums: usize, artists: usize) {
    let mut dice = Dice(0x5eed + first as u64);
    let cover = cover(500, 7);
    let names: Vec<String> = (0..artists)
        .map(|n| {
            let count = 1 + dice.below(2);
            format!("{} {}", words(&mut dice, count), first + n)
        })
        .collect();
    let mut written = 0;
    let mut swing = 0;
    for album in 0..albums {
        // As many songs as are left over the albums that are left, a few more or fewer in turn.
        let share = (songs - written) / (albums - album);
        swing = if album % 2 == 0 {
            dice.below(share.min(5))
        } else {
            swing
        };
        let count = match (album + 1 == albums, album % 2 == 0) {
            (true, _) => songs - written,
            (false, true) => share + swing,
            (false, false) => (share - swing.min(share)).max(1),
        }
        .min(songs - written);
        let various = dice.below(100) < 3;
        let album_artist = if various {
            "Various Artists"
        } else {
            &names[dice.skewed(artists)]
        };
        let count_of_words = 1 + dice.below(3);
        let title = format!("{} {}", words(&mut dice, count_of_words), first + album);
        let folder = music.join(album_artist).join(&title);
        std::fs::create_dir_all(&folder).unwrap();
        // The same picture for all, and other bytes after its end: each album has its own.
        let mut picture = cover.clone();
        picture.extend_from_slice(&((first + album) as u64).to_le_bytes());
        std::fs::write(folder.join("cover.jpg"), picture).unwrap();
        let year = 1960 + dice.below(67);
        for track in 1..=count {
            let artist = if various {
                names[dice.below(artists)].clone()
            } else {
                album_artist.to_owned()
            };
            let artist = if dice.below(100) < 10 {
                format!("{artist} feat. {}", names[dice.below(artists)])
            } else {
                artist
            };
            let count_of_words = 1 + dice.below(4);
            let song = format!("{} {}", words(&mut dice, count_of_words), first + written + track);
            write_song(
                &folder.join(format!("{track:02} {song}.wav")),
                &Tags {
                    title: &song,
                    artist: &artist,
                    album: &title,
                    album_artist,
                    track,
                    year,
                    genre: GENRES[dice.below(GENRES.len())],
                },
                120 + dice.below(240) as u32,
            );
        }
        written += count;
    }
}

/// The invented library's folders.
#[derive(Debug, Clone)]
pub struct Made {
    /// The songs.
    pub music: PathBuf,
    /// `library.sqlite`, with the songs, playlists, favourites and plays.
    pub data: PathBuf,
    /// The covers as the scan kept them.
    pub cache: PathBuf,
}

/// Where the library is made.
pub fn folder() -> PathBuf {
    std::env::var_os("JF_PERF_DIR").map_or_else(|| PathBuf::from("/dev/shm/jf-perf"), PathBuf::from)
}

/// The invented library, made now when it is not there yet (about half a minute).
pub fn made() -> Made {
    let dir = folder();
    let made = Made {
        music: dir.join("music"),
        data: dir.join("data"),
        cache: dir.join("cache"),
    };
    let done = dir.join("made");
    if done.is_file() {
        return made;
    }
    let _ = std::fs::remove_dir_all(&dir);
    let started = Instant::now();
    std::fs::create_dir_all(&made.music).unwrap();
    write_albums(&made.music, 1, SONGS, ALBUMS, ARTISTS);
    println!(
        "wrote {SONGS} songs to {} in {:?}",
        made.music.display(),
        started.elapsed()
    );
    let library = Library::open(&made.data.join("library.sqlite"), &made.cache).unwrap();
    library.add_root(&made.music).unwrap();
    let (report, scan) = super::cost(|| library.scan(&mut |_| {}).unwrap());
    assert_eq!((report.added as usize, report.errors.len()), (SONGS, 0));
    println!(
        "first scan: {:?} of processor time, {:?} on the clock",
        scan.processor, scan.wall
    );
    fill(&library);
    println!("made in {:?}", started.elapsed());
    drop(library);
    std::fs::write(done, "").unwrap();
    made
}

/// Playlists, favourites and plays, as a person makes them over the years.
fn fill(library: &Library) {
    let ids: Vec<i64> = library
        .tracks(&TrackQuery {
            limit: usize::MAX,
            ..TrackQuery::default()
        })
        .unwrap()
        .iter()
        .map(|track| track.id)
        .collect();
    let mut dice = Dice(99);
    let mut some = |count: usize| -> Vec<PlaylistItem> {
        (0..count)
            .map(|_| PlaylistItem::Library(ids[dice.below(ids.len())]))
            .collect()
    };
    for n in 0..20 {
        let playlist = library.create_playlist(&format!("Playlist {n}")).unwrap();
        let count = if n < 2 { LONG_PLAYLIST } else { 20 * n };
        library.add_to_playlist(playlist, &some(count), None).unwrap();
    }
    for (n, item) in some(4_000).iter().enumerate() {
        library
            .record_play(item, 1_700_000_000_000 + n as i64 * 60_000, n % 5 != 0)
            .unwrap();
        if n % 4 == 0 {
            library.set_favorite(item, true).unwrap();
        }
    }
}

/// A copy of the library to measure in, so that what is changed there is not in the next run's:
/// the data copied, the covers linked. The songs are the same files.
pub fn copy(made: &Made, into: &Path) -> Made {
    let copy = Made {
        music: made.music.clone(),
        data: into.join("data"),
        cache: into.join("cache"),
    };
    std::fs::create_dir_all(&copy.data).unwrap();
    std::fs::copy(made.data.join("library.sqlite"), copy.data.join("library.sqlite")).unwrap();
    link(&made.cache, &copy.cache);
    copy
}

fn link(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            link(&entry.path(), &target);
        } else {
            std::fs::hard_link(entry.path(), target).unwrap();
        }
    }
}
