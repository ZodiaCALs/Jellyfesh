//! Tag and audio-property reading with lofty.

use std::fmt;
use std::io::{self, BufReader, Read, Seek};
use std::ops::Range;
use std::path::Path;

use lofty::config::ParseOptions;
use lofty::error::FileParseError;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::id3::v2::Id3v2Tag;
use lofty::picture::{Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};

use crate::ReplayGain;
use crate::fs::FileSystem;
use crate::lyrics;

/// File extensions the scanner picks up (compared case-insensitively).
///
/// Some of these are read for tags only until the engine can decode them.
pub(crate) const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "m4a", "mp4", "aac", "wav", "aif", "aiff", "wv", "ape",
];

/// Whether `path` has one of the [`AUDIO_EXTENSIONS`].
pub(crate) fn is_audio_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
        AUDIO_EXTENSIONS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(ext))
    })
}

/// Everything the catalogue stores about one file, read from its tags and headers.
#[derive(Debug, Default)]
pub(crate) struct FileMeta {
    pub title: Option<String>,
    /// The artist tag as displayed (several values joined with "; ").
    pub artist: Option<String>,
    /// Individual artists for `track_artists`, see [`split_artists`].
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub duration_ms: Option<u64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub bit_depth: Option<u8>,
    pub codec: Option<String>,
    pub replaygain: ReplayGain,
    pub isrc: Option<String>,
    pub has_lyrics: bool,
}

/// A parsed file: lofty's generic view plus what only the concrete formats expose.
pub(crate) struct Parsed {
    pub file: TaggedFile,
    pub codec: Option<&'static str>,
    /// ID3v2 SYLT lyrics with millisecond stamps. lofty's generic tag drops SYLT
    /// frames, so they are taken from the concrete file before conversion.
    pub synced: Vec<Vec<(u32, String)>>,
}

/// Why a file could not be parsed.
#[derive(Debug)]
pub(crate) enum ReadError {
    Io(io::Error),
    Format(String),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => err.fmt(f),
            Self::Format(message) => f.write_str(message),
        }
    }
}

/// Opens `path` through `fs` and parses its tags and audio properties.
pub(crate) fn parse(fs: &dyn FileSystem, path: &Path, read_cover_art: bool) -> Result<Parsed, ReadError> {
    let reader = fs.open(path).map_err(ReadError::Io)?;
    let mut reader = BufReader::new(reader);
    let options = ParseOptions::new().read_cover_art(read_cover_art);

    // The extension is the fallback; the content decides when it is recognisable
    // (an .ogg holding Opus, an .m4a that is really ADTS, and .oga which lofty has no
    // extension mapping for).
    let guessed = {
        let mut probe = Probe::new(&mut reader).options(options);
        if let Some(from_ext) = path.extension().and_then(FileType::from_ext) {
            probe = probe.set_file_type(from_ext);
        }
        probe.guess_file_type().map_err(ReadError::Io)?.file_type()
    };
    let Some(file_type) = guessed else {
        return Err(ReadError::Format("unrecognised audio format".to_owned()));
    };
    read_as(&mut reader, file_type, options).map_err(|err| ReadError::Format(err.to_string()))
}

fn read_as<R: Read + Seek>(
    reader: &mut R,
    file_type: FileType,
    options: ParseOptions,
) -> Result<Parsed, FileParseError> {
    use lofty::aac::AacFile;
    use lofty::iff::aiff::AiffFile;
    use lofty::iff::wav::{WavFile, WavFormat};
    use lofty::mp4::{Mp4Codec, Mp4File};
    use lofty::mpeg::{Layer, MpegFile};

    let parsed = match file_type {
        FileType::Mpeg => {
            let file = MpegFile::read_from(reader, options)?;
            let codec = match file.properties().layer() {
                Layer::Layer1 => "mp1",
                Layer::Layer2 => "mp2",
                Layer::Layer3 => "mp3",
            };
            Parsed {
                codec: Some(codec),
                synced: synced_lyrics(file.id3v2()),
                file: file.into(),
            }
        }
        FileType::Wav => {
            let file = WavFile::read_from(reader, options)?;
            let codec = match file.properties().format() {
                WavFormat::PCM => "pcm",
                WavFormat::IEEE_FLOAT => "pcm_float",
                WavFormat::Other(_) => "wav",
            };
            Parsed {
                codec: Some(codec),
                synced: synced_lyrics(file.id3v2()),
                file: file.into(),
            }
        }
        FileType::Aiff => {
            let file = AiffFile::read_from(reader, options)?;
            Parsed {
                codec: Some("pcm"),
                synced: synced_lyrics(file.id3v2()),
                file: file.into(),
            }
        }
        FileType::Aac => {
            let file = AacFile::read_from(reader, options)?;
            Parsed {
                codec: Some("aac"),
                synced: synced_lyrics(file.id3v2()),
                file: file.into(),
            }
        }
        FileType::Mp4 => {
            let file = Mp4File::read_from(reader, options)?;
            let codec = match file.properties().codec() {
                Some(Mp4Codec::AAC) => "aac",
                Some(Mp4Codec::ALAC) => "alac",
                Some(Mp4Codec::MP3) => "mp3",
                Some(Mp4Codec::FLAC) => "flac",
                _ => "mp4",
            };
            Parsed {
                codec: Some(codec),
                synced: Vec::new(),
                file: file.into(),
            }
        }
        other => Parsed {
            codec: codec_name(other),
            synced: Vec::new(),
            file: Probe::with_file_type(reader, other).options(options).read()?,
        },
    };
    Ok(parsed)
}

/// SYLT frames holding lyrics with millisecond timestamps. Frames stamped in MPEG
/// frames are skipped: converting them needs the frame duration.
fn synced_lyrics(tag: Option<&Id3v2Tag>) -> Vec<Vec<(u32, String)>> {
    use lofty::id3::v2::{Frame, SyncTextContentType, SynchronizedTextFrame, TimestampFormat};

    tag.into_iter()
        .flatten()
        .filter_map(|frame| match frame {
            Frame::Binary(binary) if binary.id().as_str() == "SYLT" => {
                SynchronizedTextFrame::parse(&binary.data, binary.flags()).ok()
            }
            _ => None,
        })
        .filter(|sylt| {
            sylt.timestamp_format == TimestampFormat::MS
                && matches!(
                    sylt.content_type,
                    SyncTextContentType::Lyrics
                        | SyncTextContentType::TextTranscription
                        | SyncTextContentType::Other
                )
                && !sylt.content.is_empty()
        })
        .map(|sylt| sylt.content)
        .collect()
}

fn codec_name(file_type: FileType) -> Option<&'static str> {
    Some(match file_type {
        FileType::Aac => "aac",
        FileType::Aiff | FileType::Wav => "pcm",
        FileType::Ape => "ape",
        FileType::Flac => "flac",
        FileType::Mpeg => "mp3",
        FileType::Mp4 => "mp4",
        FileType::Mpc => "musepack",
        FileType::Opus => "opus",
        FileType::Vorbis => "vorbis",
        FileType::Speex => "speex",
        FileType::WavPack => "wavpack",
        _ => return None,
    })
}

/// The container a file type is, as About This Song names it.
fn container_name(file_type: FileType) -> Option<&'static str> {
    Some(match file_type {
        FileType::Aac => "aac",
        FileType::Aiff => "aiff",
        FileType::Ape => "ape",
        FileType::Flac => "flac",
        FileType::Mpeg => "mp3",
        FileType::Mp4 => "mp4",
        FileType::Mpc => "mpc",
        FileType::Opus | FileType::Vorbis | FileType::Speex => "ogg",
        FileType::Wav => "wav",
        FileType::WavPack => "wavpack",
        _ => return None,
    })
}

impl Parsed {
    /// Tags in priority order: the format's primary tag first, then the others
    /// (an MP3's ID3v1 or APE tag only fills fields its ID3v2 tag lacks).
    fn tags(&self) -> Vec<&Tag> {
        let primary = self.file.primary_tag_type();
        let mut tags: Vec<&Tag> = self.file.tags().iter().collect();
        tags.sort_by_key(|tag| tag.tag_type() != primary);
        tags
    }

    /// Reads the catalogue fields.
    pub(crate) fn meta(&self) -> FileMeta {
        let tags = self.tags();
        let properties = self.file.properties();

        let artist_values = texts(&tags, ItemKey::TrackArtist);
        let explicit_artists = texts(&tags, ItemKey::TrackArtists);
        // Shown as tagged; without an ARTIST tag, the ARTISTS list stands in.
        let artist = joined(&artist_values).or_else(|| joined(&explicit_artists));
        let artists = if !explicit_artists.is_empty() {
            explicit_artists
        } else if artist_values.len() > 1 {
            artist_values
        } else {
            artist_values
                .first()
                .map(|one| split_artists(one))
                .unwrap_or_default()
        };

        let duration = properties.duration();
        FileMeta {
            title: text(&tags, ItemKey::TrackTitle),
            artist,
            artists: dedupe(artists),
            album: text(&tags, ItemKey::AlbumTitle),
            album_artist: joined(&texts(&tags, ItemKey::AlbumArtist)),
            track_no: text(&tags, ItemKey::TrackNumber).and_then(|s| leading_number(&s)),
            disc_no: text(&tags, ItemKey::DiscNumber).and_then(|s| leading_number(&s)),
            year: [
                ItemKey::RecordingDate,
                ItemKey::Year,
                ItemKey::OriginalReleaseDate,
                ItemKey::ReleaseDate,
            ]
            .into_iter()
            .find_map(|key| text(&tags, key).and_then(|s| parse_year(&s))),
            genre: joined(&texts(&tags, ItemKey::Genre)),
            duration_ms: (!duration.is_zero())
                .then(|| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)),
            sample_rate: properties.sample_rate().filter(|&rate| rate > 0),
            channels: properties.channels().filter(|&n| n > 0),
            bit_depth: properties.bit_depth().filter(|&bits| bits > 0),
            codec: self.codec.map(str::to_owned),
            replaygain: ReplayGain {
                track_gain_db: text(&tags, ItemKey::ReplayGainTrackGain).and_then(|s| parse_gain(&s)),
                track_peak: text(&tags, ItemKey::ReplayGainTrackPeak).and_then(|s| parse_peak(&s)),
                album_gain_db: text(&tags, ItemKey::ReplayGainAlbumGain).and_then(|s| parse_gain(&s)),
                album_peak: text(&tags, ItemKey::ReplayGainAlbumPeak).and_then(|s| parse_peak(&s)),
            },
            isrc: text(&tags, ItemKey::Isrc),
            has_lyrics: !self.synced.is_empty() || text_lyrics(&tags).is_some(),
        }
    }

    /// Everything About This Song shows from the file: the catalogue fields
    /// and the credits, dates and numbers the catalogue does not keep.
    pub(crate) fn details(&self) -> crate::FileDetails {
        let tags = self.tags();
        let meta = self.meta();
        let properties = self.file.properties();
        let first = |key| text(&tags, key);
        let all = |key| joined(&texts(&tags, key));
        let total = |key, number_key| {
            first(key)
                .and_then(|s| leading_number(&s))
                // "3/12" in the number itself.
                .or_else(|| {
                    first(number_key).and_then(|s| s.split_once('/').and_then(|(_, t)| leading_number(t)))
                })
        };
        crate::FileDetails {
            title: meta.title,
            artist: meta.artist,
            album: meta.album,
            album_artist: meta.album_artist,
            subtitle: first(ItemKey::TrackSubtitle),
            genre: meta.genre,
            language: first(ItemKey::Language),
            released: [
                ItemKey::ReleaseDate,
                ItemKey::RecordingDate,
                ItemKey::OriginalReleaseDate,
                ItemKey::Year,
            ]
            .into_iter()
            .find_map(first),
            label: first(ItemKey::Label).or_else(|| first(ItemKey::Publisher)),
            composer: all(ItemKey::Composer),
            lyricist: all(ItemKey::Lyricist),
            arranger: all(ItemKey::Arranger),
            producer: all(ItemKey::Producer),
            isrc: meta.isrc,
            track_no: meta.track_no,
            track_total: total(ItemKey::TrackTotal, ItemKey::TrackNumber),
            disc_no: meta.disc_no,
            disc_total: total(ItemKey::DiscTotal, ItemKey::DiscNumber),
            codec: meta.codec,
            container: container_name(self.file.file_type()).map(str::to_owned),
            sample_rate: meta.sample_rate,
            bit_depth: meta.bit_depth,
            channels: meta.channels,
            bitrate_kbps: properties
                .audio_bitrate()
                .or_else(|| properties.overall_bitrate())
                .filter(|&kbps| kbps > 0),
            duration_ms: meta.duration_ms,
            file_size: None,
            replaygain: meta.replaygain,
        }
    }

    /// Embedded lyrics as LRC text: text lyrics (USLT, Vorbis LYRICS, MP4 ©lyr) that
    /// carry LRC time tags first, then SYLT converted to LRC, then unsynced text.
    pub(crate) fn lyrics(&self) -> Option<String> {
        let text = text_lyrics(&self.tags());
        if text.as_deref().is_some_and(lyrics::looks_like_lrc) {
            return text;
        }
        if let Some(synced) = self.synced.first() {
            return Some(lyrics::sylt_to_lrc(synced));
        }
        text
    }

    /// The embedded front cover; failing that, a picture typed "other", then any picture.
    pub(crate) fn front_cover(&self) -> Option<&Picture> {
        let tags = self.tags();
        let pictures = || tags.iter().copied().flat_map(Tag::pictures);
        pictures()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| pictures().find(|p| p.pic_type() == PictureType::Other))
            .or_else(|| pictures().next())
            .filter(|p| !p.data().is_empty())
    }
}

fn text_lyrics(tags: &[&Tag]) -> Option<String> {
    [ItemKey::Lyrics, ItemKey::UnsyncLyrics]
        .into_iter()
        .find_map(|key| text(tags, key))
}

/// Parses a ReplayGain gain: "-6.20 dB", "+3.5 dB", "-6,20 dB" (decimal comma), "1.5".
/// Values beyond ±64 dB are treated as garbage.
pub(crate) fn parse_gain(text: &str) -> Option<f32> {
    let text = text.trim();
    let number = match text.len().checked_sub(2) {
        Some(at) if text.is_char_boundary(at) && text[at..].eq_ignore_ascii_case("db") => {
            text[..at].trim_end()
        }
        _ => text,
    };
    parse_decimal(number).filter(|gain| gain.abs() <= 64.0)
}

/// Parses a ReplayGain peak (linear amplitude, 1.0 = full scale).
pub(crate) fn parse_peak(text: &str) -> Option<f32> {
    parse_decimal(text.trim()).filter(|peak| (0.0..=64.0).contains(peak))
}

fn parse_decimal(text: &str) -> Option<f32> {
    text.replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
}

/// The first non-empty value for `key`, trimmed.
fn text(tags: &[&Tag], key: ItemKey) -> Option<String> {
    tags.iter().find_map(|tag| {
        tag.get_strings(key)
            .map(str::trim)
            .find(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

/// All non-empty values for `key` from the first tag that has any.
fn texts(tags: &[&Tag], key: ItemKey) -> Vec<String> {
    tags.iter()
        .map(|tag| {
            tag.get_strings(key)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .find(|values| !values.is_empty())
        .unwrap_or_default()
}

fn joined(values: &[String]) -> Option<String> {
    (!values.is_empty()).then(|| values.join("; "))
}

fn dedupe(names: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(crate::normalize::normalize(name)))
        .collect()
}

/// "3", "03", "3/12" and " 3 " all give 3.
fn leading_number(text: &str) -> Option<u32> {
    let digits: String = text.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|&n| n > 0)
}

/// The first four-digit run: "2021", "2021-04-01", "2021/04" and "(P) 2021" give 2021.
pub fn parse_year(text: &str) -> Option<i32> {
    let bytes = text.as_bytes();
    bytes
        .windows(4)
        .enumerate()
        .find(|(start, window)| {
            window.iter().all(u8::is_ascii_digit)
                && !bytes.get(start + 4).is_some_and(u8::is_ascii_digit)
                && (*start == 0 || !bytes[start - 1].is_ascii_digit())
        })
        .and_then(|(_, window)| std::str::from_utf8(window).ok()?.parse().ok())
        .filter(|&year| year > 0)
}

/// Splits an artist tag into individual artists, conservatively.
///
/// Splits on:
/// * `;` and the full-width `；`,
/// * ` / ` with spaces on both sides (so "AC/DC" stays one artist),
/// * featuring markers `feat.`, `feat`, `ft.` and `featuring` as whole words,
///   optionally inside `(…)` or `[…]`: "A feat. B" and "A (feat. B)" give A and B.
///
/// Never splits on `&`, `,`, `and`, `x` or `vs.`, which occur inside names
/// ("Simon & Garfunkel", "Earth, Wind & Fire"). A tag with several values, or an
/// explicit ARTISTS tag, is used as given instead.
pub fn split_artists(text: &str) -> Vec<String> {
    split_artist_spans(text)
        .into_iter()
        .map(|span| text[span].to_owned())
        .collect()
}

/// [`split_artists`] as byte ranges of `text`: where each artist's name is in
/// the tag, in order, so the text between them can be kept as written (Now
/// Playing links each name, ADR-0038 §3).
pub fn split_artist_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let (main, featured) = split_featuring(text);
    for piece in [Some(main), featured].into_iter().flatten() {
        for name in piece.split([';', '；']).flat_map(|chunk| chunk.split(" / ")) {
            let name = name.trim();
            if !name.is_empty() {
                let start = offset_within(text, name);
                spans.push(start..start + name.len());
            }
        }
    }
    spans
}

/// Where `part`, a slice of `text`, starts in it.
fn offset_within(text: &str, part: &str) -> usize {
    (part.as_ptr() as usize) - (text.as_ptr() as usize)
}

/// One piece of a track's artist tag as Now Playing shows it (ADR-0038 §3):
/// an artist's name with the library artist it names, or the text around and
/// between the names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistPiece {
    pub text: String,
    /// The library artist (`Artist::id`) the piece names; `None` for the text
    /// between names and for a name none of the track's artists has.
    pub artist: Option<i64>,
}

/// `text`, a track's artist tag, cut into pieces: each name [`split_artist_spans`]
/// finds, with the one of `artists` (the track's, as id and name, in order)
/// whose name it is as search compares them, and the text between the names,
/// as written. Adjacent plain pieces are one piece, so the pieces' texts
/// joined give `text` back. When no name matches: the whole text for a single
/// artist, else the artists' names joined by ", " (an ARTISTS tag the text
/// does not spell out). Empty without text and artists.
pub fn artist_pieces(text: Option<&str>, artists: &[(i64, String)]) -> Vec<ArtistPiece> {
    fn push(pieces: &mut Vec<ArtistPiece>, text: &str, artist: Option<i64>) {
        if text.is_empty() {
            return;
        }
        match pieces.last_mut() {
            Some(last) if artist.is_none() && last.artist.is_none() => last.text.push_str(text),
            _ => pieces.push(ArtistPiece {
                text: text.to_owned(),
                artist,
            }),
        }
    }
    let mut pieces: Vec<ArtistPiece> = Vec::new();
    let text = text.map(str::trim).filter(|t| !t.is_empty());
    let mut linked = 0;
    if let Some(text) = text {
        let mut used = vec![false; artists.len()];
        let mut at = 0;
        for span in split_artist_spans(text) {
            let norm = crate::normalize::normalize(&text[span.clone()]);
            let found = artists
                .iter()
                .enumerate()
                .find(|(i, (_, name))| !used[*i] && crate::normalize::normalize(name) == norm);
            let Some((index, (id, _))) = found else {
                continue;
            };
            used[index] = true;
            linked += 1;
            push(&mut pieces, &text[at..span.start], None);
            push(&mut pieces, &text[span.clone()], Some(*id));
            at = span.end;
        }
        push(&mut pieces, &text[at..], None);
    }
    if linked > 0 {
        return pieces;
    }
    match (text, artists) {
        (_, []) => pieces,
        (Some(text), [(id, _)]) => vec![ArtistPiece {
            text: text.to_owned(),
            artist: Some(*id),
        }],
        (_, artists) => {
            let mut joined = Vec::new();
            for (index, (id, name)) in artists.iter().enumerate() {
                if index > 0 {
                    push(&mut joined, ", ", None);
                }
                push(&mut joined, name, Some(*id));
            }
            joined
        }
    }
}

fn split_featuring(text: &str) -> (&str, Option<&str>) {
    const MARKERS: &[&str] = &["feat.", "feat", "ft.", "featuring"];
    // ASCII lowercasing keeps byte offsets aligned with `text`.
    let lower = text.to_ascii_lowercase();
    let mut best: Option<(usize, usize, Option<char>)> = None;
    for marker in MARKERS {
        for (start, _) in lower.match_indices(marker) {
            let end = start + marker.len();
            let before = lower[..start].chars().next_back();
            let after = lower[end..].chars().next();
            let opener = match before {
                Some(c @ ('(' | '[')) => Some(c),
                Some(c) if c.is_whitespace() => None,
                _ => continue,
            };
            if !after.is_some_and(char::is_whitespace) {
                continue;
            }
            if best.is_none_or(|(best_start, ..)| start < best_start) {
                best = Some((start, end, opener));
            }
        }
    }
    let Some((start, end, opener)) = best else {
        return (text, None);
    };
    let main_end = if opener.is_some() { start - 1 } else { start };
    let mut featured = text[end..].trim();
    if let Some(open) = opener {
        let close = if open == '(' { ')' } else { ']' };
        featured = featured.strip_suffix(close).unwrap_or(featured).trim_end();
    }
    let main = text[..main_end].trim_end();
    if main.is_empty() || featured.is_empty() {
        return (text, None);
    }
    (main, Some(featured))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_artists_conservatively() {
        assert_eq!(split_artists("A; B"), ["A", "B"]);
        assert_eq!(split_artists("A；B"), ["A", "B"]);
        assert_eq!(split_artists("A / B"), ["A", "B"]);
        assert_eq!(split_artists("AC/DC"), ["AC/DC"]);
        assert_eq!(split_artists("A feat. B"), ["A", "B"]);
        assert_eq!(split_artists("A Feat B"), ["A", "B"]);
        assert_eq!(split_artists("A ft. B; C"), ["A", "B", "C"]);
        assert_eq!(split_artists("A (feat. B)"), ["A", "B"]);
        assert_eq!(split_artists("A [featuring B / C]"), ["A", "B", "C"]);
        assert_eq!(split_artists("Simon & Garfunkel"), ["Simon & Garfunkel"]);
        assert_eq!(split_artists("Earth, Wind & Fire"), ["Earth, Wind & Fire"]);
        assert_eq!(split_artists("Defeated"), ["Defeated"]);
        assert_eq!(split_artists("Soft Cell"), ["Soft Cell"]);
        assert_eq!(split_artists("feat. B"), ["feat. B"]);
        assert_eq!(split_artists(" ; "), Vec::<String>::new());
    }

    #[test]
    fn artist_spans_point_into_the_tag() {
        let text = "A [featuring B / C]";
        let names: Vec<&str> = split_artist_spans(text).into_iter().map(|s| &text[s]).collect();
        assert_eq!(names, ["A", "B", "C"]);
        let text = " 周杰倫；Lara ";
        let names: Vec<&str> = split_artist_spans(text).into_iter().map(|s| &text[s]).collect();
        assert_eq!(names, ["周杰倫", "Lara"]);
        assert!(split_artist_spans(" ; ").is_empty());
    }

    fn piece(text: &str, artist: Option<i64>) -> ArtistPiece {
        ArtistPiece {
            text: text.into(),
            artist,
        }
    }

    #[test]
    fn artist_pieces_link_each_name_and_keep_the_text_between() {
        let artists = [(1, "A".to_owned()), (2, "B".to_owned())];
        assert_eq!(
            artist_pieces(Some("A feat. B"), &artists),
            [piece("A", Some(1)), piece(" feat. ", None), piece("B", Some(2))]
        );
        assert_eq!(
            artist_pieces(Some("A (feat. b)"), &artists),
            [
                piece("A", Some(1)),
                piece(" (feat. ", None),
                piece("b", Some(2)),
                piece(")", None)
            ],
            "names compare as search compares them; the text stays as written"
        );
        // A name without an artist stays plain, beside the others.
        assert_eq!(
            artist_pieces(Some("A; X"), &artists),
            [piece("A", Some(1)), piece("; X", None)]
        );
        // One artist the text spells differently: the whole text.
        assert_eq!(
            artist_pieces(Some("The A"), &artists[..1]),
            [piece("The A", Some(1))]
        );
        // Several the text does not spell out (an ARTISTS tag): their names.
        assert_eq!(
            artist_pieces(Some("Various"), &artists),
            [piece("A", Some(1)), piece(", ", None), piece("B", Some(2))]
        );
        assert_eq!(
            artist_pieces(Some("Simon & Garfunkel"), &[]),
            [piece("Simon & Garfunkel", None)]
        );
        assert_eq!(artist_pieces(None, &artists[1..]), [piece("B", Some(2))]);
        assert!(artist_pieces(None, &[]).is_empty());
        assert!(artist_pieces(Some("  "), &[]).is_empty());
    }

    #[test]
    fn parses_replaygain_strings() {
        assert_eq!(parse_gain("-6.20 dB"), Some(-6.2));
        assert_eq!(parse_gain("+3.5 dB"), Some(3.5));
        assert_eq!(parse_gain(" -6,20 DB "), Some(-6.2));
        assert_eq!(parse_gain("-7.03dB"), Some(-7.03));
        assert_eq!(parse_gain("1.5"), Some(1.5));
        assert_eq!(parse_gain("loud"), None);
        assert_eq!(parse_gain("dB"), None);
        assert_eq!(parse_gain("-120 dB"), None);
        assert_eq!(parse_gain("NaN dB"), None);
        assert_eq!(parse_peak("0.988525"), Some(0.988_525));
        assert_eq!(parse_peak("1,000000"), Some(1.0));
        assert_eq!(parse_peak("-1"), None);
        assert_eq!(parse_peak("inf"), None);
    }

    #[test]
    fn parses_numbers_and_years() {
        assert_eq!(leading_number("03"), Some(3));
        assert_eq!(leading_number("3/12"), Some(3));
        assert_eq!(leading_number("x"), None);
        assert_eq!(leading_number("0"), None);
        assert_eq!(parse_year("2021-04-01"), Some(2021));
        assert_eq!(parse_year("(P) 1999 Label"), Some(1999));
        assert_eq!(parse_year("12345"), None);
        assert_eq!(parse_year("n/a"), None);
    }

    #[test]
    fn knows_audio_extensions() {
        assert!(is_audio_path(Path::new("/m/a.FLAC")));
        assert!(is_audio_path(Path::new("/m/a.oga")));
        assert!(!is_audio_path(Path::new("/m/a.lrc")));
        assert!(!is_audio_path(Path::new("/m/flac")));
    }
}
