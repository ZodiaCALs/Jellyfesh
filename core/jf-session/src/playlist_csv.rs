//! CSV playlists (ADR-0031 §1): the songs of a playlist as rows of text, for
//! Import Playlist… and Export Playlist… in every app, Jellyfesh Web too. It
//! only reads and writes rows; finding each row's song is the core's (and
//! `jf-web`'s) work.
//!
//! **Writing** ([`write`]):
//! * UTF-8 with a byte-order mark: Excel reads a CSV file as UTF-8 only when
//!   it starts with one, and in the system's ANSI code page otherwise;
//!   Numbers, Google Sheets and LibreOffice read either;
//! * the header row `Title,Artist,Album,Duration,ISRC,Source,Link`, then one
//!   row per song, every line ending in CRLF (RFC 4180);
//! * a field holding a comma, a quote, CR or LF is quoted, its quotes doubled;
//! * a field starting with `=`, `+`, `-`, `@`, a tab or CR gets a leading `'`,
//!   so a spreadsheet shows it as text instead of running it as a formula
//!   (OWASP, "CSV Injection"); [`read`] takes the `'` off again;
//! * the duration as `m:ss`, or `h:mm:ss` from an hour.
//!
//! **Reading** ([`read`]), for files from other apps too:
//! * UTF-8 with or without a byte-order mark, or UTF-16 with one; at most
//!   [`MAX_BYTES`];
//! * the delimiter is the one of `,` `;` and tab that the header row uses
//!   most (a comma when it uses none): spreadsheets in countries with a
//!   decimal comma save `;`, and tab-separated text reads too;
//! * RFC 4180 quoting, with delimiters, quotes and line breaks inside quoted
//!   fields; CRLF, LF or CR line ends; blank lines skipped. A row shorter
//!   than the header has its last fields empty;
//! * the first row is the header. Its names are matched without regard to
//!   case, spaces, `_` or `-`, with the names other services' exports use
//!   ([`column`]): Exportify's "Track Name", "Artist Name(s)", "Album Name",
//!   "Track Duration (ms)" and "ISRC"; TuneMyMusic's "Track name", "Artist
//!   name" and "Album"; Soundiiz's "title", "artist", "album", "isrc",
//!   "platform", "duration" and "url". Other columns are left out. A file
//!   with neither a Title nor a Link column is refused;
//! * a duration in milliseconds under a header that says so ("Duration
//!   (ms)"), in seconds under one that says seconds, and otherwise `m:ss`,
//!   `h:mm:ss` or a number of seconds;
//! * Exportify writes several artists as `A, B` with commas inside names as
//!   `\,`; the `\` is taken off;
//! * a row with neither a title nor a link is skipped.

use serde::{Deserialize, Serialize};

/// The largest playlist file read (as the M3U reader).
pub const MAX_BYTES: usize = 16 << 20;

/// The header row written, in order.
pub const COLUMNS: [&str; 7] = ["Title", "Artist", "Album", "Duration", "ISRC", "Source", "Link"];

/// One song of a CSV playlist.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvSong {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    /// A source's song: the source's name (or its plugin id).
    pub source: Option<String>,
    /// A source's song: its link in that source.
    pub link: Option<String>,
}

/// Why a file is not a CSV playlist.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CsvError {
    #[error("the playlist file is larger than 16 MiB")]
    TooLarge,
    #[error("the file has no header row with a Title column")]
    NoTitleColumn,
}

/// A field of [`CsvSong`] a column fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Title,
    Artist,
    Album,
    Duration(DurationUnit),
    Isrc,
    Source,
    Link,
}

/// How a duration column counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationUnit {
    /// `m:ss`, `h:mm:ss`, or a number of seconds.
    Clock,
    Seconds,
    Milliseconds,
}

/// The field a header names, if any: see the module docs.
pub fn column(header: &str) -> Option<Column> {
    let name = header_key(header);
    Some(match name.as_str() {
        "title" | "track name" | "track title" | "track" | "name" | "song" | "song name" | "song title" => {
            Column::Title
        }
        "artist" | "artists" | "artist name" | "artist names" | "artist name(s)" | "artist(s)"
        | "track artist" => Column::Artist,
        "album" | "album name" | "album title" => Column::Album,
        "duration" | "length" | "time" | "track duration" => Column::Duration(DurationUnit::Clock),
        "duration (ms)" | "track duration (ms)" | "duration ms" | "length (ms)" | "duration in ms" => {
            Column::Duration(DurationUnit::Milliseconds)
        }
        "duration (s)"
        | "duration (sec)"
        | "duration (secs)"
        | "duration (seconds)"
        | "duration seconds"
        | "duration in seconds"
        | "length (seconds)"
        | "seconds" => Column::Duration(DurationUnit::Seconds),
        "isrc" | "track isrc" => Column::Isrc,
        "source" | "platform" | "service" => Column::Source,
        "link" | "url" | "track url" | "song url" => Column::Link,
        _ => return None,
    })
}

/// A header for matching: lowercase, `_` and `-` as spaces, spaces collapsed.
fn header_key(header: &str) -> String {
    let spaced: String = header
        .trim_start_matches('\u{FEFF}')
        .chars()
        .map(|c| if c == '_' || c == '-' { ' ' } else { c })
        .collect::<String>()
        .to_lowercase();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The songs a CSV playlist lists, in order: see the module docs.
pub fn read(bytes: &[u8]) -> Result<Vec<CsvSong>, CsvError> {
    if bytes.len() > MAX_BYTES {
        return Err(CsvError::TooLarge);
    }
    let text = decode(bytes);
    let delimiter = delimiter(&text);
    let mut rows = records(&text, delimiter).into_iter();
    let header = rows.next().unwrap_or_default();
    let mut columns: Vec<Option<Column>> = Vec::with_capacity(header.len());
    for name in &header {
        // The first column naming a field fills it.
        let found = column(name).filter(|c| !names_field(&columns, *c));
        columns.push(found);
    }
    let has = |wanted: fn(&Column) -> bool| columns.iter().flatten().any(wanted);
    if !has(|c| matches!(c, Column::Title)) && !has(|c| matches!(c, Column::Link)) {
        return Err(CsvError::NoTitleColumn);
    }
    let mut songs = Vec::new();
    for row in rows {
        let mut song = CsvSong::default();
        for (column, raw) in columns.iter().zip(row.iter()) {
            let Some(column) = column else {
                continue;
            };
            let value = unguard(raw.trim());
            let text = (!value.is_empty()).then(|| value.to_owned());
            match column {
                Column::Title => song.title = value.to_owned(),
                Column::Artist => song.artist = text.map(|a| a.replace("\\,", ",")),
                Column::Album => song.album = text,
                Column::Duration(unit) => song.duration_ms = parse_duration(value, *unit),
                Column::Isrc => song.isrc = text,
                Column::Source => song.source = text,
                Column::Link => song.link = text,
            }
        }
        if !song.title.is_empty() || song.link.is_some() {
            songs.push(song);
        }
    }
    Ok(songs)
}

/// Whether another column already fills `wanted`'s field (two duration
/// columns in different units, say).
fn names_field(columns: &[Option<Column>], wanted: Column) -> bool {
    let same = |a: &Column, b: &Column| std::mem::discriminant(a) == std::mem::discriminant(b);
    columns.iter().flatten().any(|c| same(c, &wanted))
}

/// UTF-8 (with or without a byte-order mark) or UTF-16 with one; bytes
/// that are not UTF-8 become U+FFFD.
fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        utf16(rest, u16::from_le_bytes)
    } else if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        utf16(rest, u16::from_be_bytes)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The delimiter the header row uses most, outside quotes: `,`, `;` or tab.
fn delimiter(text: &str) -> char {
    let mut counts = [0usize; 3];
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\r' | '\n' if !quoted => break,
            ',' if !quoted => counts[0] += 1,
            ';' if !quoted => counts[1] += 1,
            '\t' if !quoted => counts[2] += 1,
            _ => {}
        }
    }
    let best = (0..3)
        .max_by_key(|&i| (counts[i], std::cmp::Reverse(i)))
        .unwrap_or(0);
    if counts[best] == 0 {
        ','
    } else {
        [',', ';', '\t'][best]
    }
}

/// The records of a CSV text (RFC 4180, leniently): see the module docs.
/// Blank lines are left out.
fn records(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    // The field began with a quote (so an empty quoted field still counts).
    let mut seen = false;
    let end_record =
        |record: &mut Vec<String>, field: &mut String, records: &mut Vec<Vec<String>>, seen: bool| {
            record.push(std::mem::take(field));
            let blank = record.len() == 1 && record[0].trim().is_empty() && !seen;
            let done = std::mem::take(record);
            if !blank {
                records.push(done);
            }
        };
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() && !seen => {
                quoted = true;
                seen = true;
            }
            c if c == delimiter => {
                record.push(std::mem::take(&mut field));
                seen = false;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                end_record(&mut record, &mut field, &mut records, seen);
                seen = false;
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() || seen {
        end_record(&mut record, &mut field, &mut records, seen);
    }
    records
}

/// A field without the `'` [`write`] puts before text a spreadsheet would
/// take for a formula.
fn unguard(field: &str) -> &str {
    match field.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@', '\t', '\r']) => rest,
        _ => field,
    }
}

/// A duration in milliseconds, read as `unit` says; `None` for text that
/// is no duration, or one of 100 hours or more.
pub fn parse_duration(text: &str, unit: DurationUnit) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let number = |text: &str| -> Option<f64> {
        // A decimal comma ("215,5") as spreadsheets in many countries write it.
        let text = if text.contains('.') {
            text.to_owned()
        } else {
            text.replace(',', ".")
        };
        let value: f64 = text.parse().ok()?;
        (value.is_finite() && value >= 0.0).then_some(value)
    };
    let ms = match unit {
        DurationUnit::Milliseconds => number(text)?,
        DurationUnit::Seconds => number(text)? * 1000.0,
        DurationUnit::Clock if text.contains(':') => {
            let parts: Vec<&str> = text.split(':').collect();
            if parts.len() > 3 || parts.iter().any(|p| p.trim().is_empty()) {
                return None;
            }
            let mut seconds = 0.0;
            for (index, part) in parts.iter().enumerate() {
                let value = number(part.trim())?;
                // Every part after the first is below 60, and only the last has a fraction.
                if (index > 0 && value >= 60.0) || (index + 1 < parts.len() && value.fract() != 0.0) {
                    return None;
                }
                seconds = seconds * 60.0 + value;
            }
            seconds * 1000.0
        }
        DurationUnit::Clock => number(text)? * 1000.0,
    };
    let ms = ms.round();
    (ms < 100.0 * 3600.0 * 1000.0).then_some(ms as u64)
}

/// `m:ss`, or `h:mm:ss` from an hour, rounded to the second.
pub fn format_duration(ms: u64) -> String {
    let seconds = (ms + 500) / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A CSV playlist of `songs`: see the module docs.
pub fn write(songs: &[CsvSong]) -> Vec<u8> {
    let mut out = String::from("\u{FEFF}");
    push_row(&mut out, COLUMNS.iter().map(|c| (*c).to_owned()));
    for song in songs {
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        push_row(
            &mut out,
            [
                song.title.clone(),
                text(&song.artist),
                text(&song.album),
                song.duration_ms.map(format_duration).unwrap_or_default(),
                text(&song.isrc),
                text(&song.source),
                text(&song.link),
            ]
            .into_iter(),
        );
    }
    out.into_bytes()
}

fn push_row(out: &mut String, fields: impl Iterator<Item = String>) {
    for (index, field) in fields.enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&escape(&field));
    }
    out.push_str("\r\n");
}

/// A field as written: guarded against formulas, then quoted if needed.
fn escape(field: &str) -> String {
    let guarded = if field.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{field}")
    } else {
        field.to_owned()
    };
    if guarded.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_match_other_exports() {
        assert_eq!(column("Track Name"), Some(Column::Title));
        assert_eq!(column(" ARTIST NAME(S) "), Some(Column::Artist));
        assert_eq!(column("album_name"), Some(Column::Album));
        assert_eq!(
            column("Track Duration (ms)"),
            Some(Column::Duration(DurationUnit::Milliseconds))
        );
        assert_eq!(
            column("duration_ms"),
            Some(Column::Duration(DurationUnit::Milliseconds))
        );
        assert_eq!(
            column("Duration (seconds)"),
            Some(Column::Duration(DurationUnit::Seconds))
        );
        assert_eq!(column("Duration"), Some(Column::Duration(DurationUnit::Clock)));
        assert_eq!(column("platform"), Some(Column::Source));
        assert_eq!(column("URL"), Some(Column::Link));
        assert_eq!(column("\u{FEFF}Title"), Some(Column::Title));
        assert_eq!(column("Playlist name"), None);
        assert_eq!(column("Spotify - id"), None);
        assert_eq!(column("Track URI"), None);
    }

    #[test]
    fn durations_by_unit() {
        use DurationUnit::*;
        assert_eq!(parse_duration("3:45", Clock), Some(225_000));
        assert_eq!(parse_duration("1:02:03", Clock), Some(3_723_000));
        assert_eq!(parse_duration("03:45.5", Clock), Some(225_500));
        assert_eq!(parse_duration("225", Clock), Some(225_000));
        assert_eq!(parse_duration("215,5", Seconds), Some(215_500));
        assert_eq!(parse_duration("225000", Milliseconds), Some(225_000));
        assert_eq!(parse_duration("3:75", Clock), None);
        assert_eq!(parse_duration("1:2:3:4", Clock), None);
        assert_eq!(parse_duration(":30", Clock), None);
        assert_eq!(parse_duration("-3", Seconds), None);
        assert_eq!(parse_duration("soon", Clock), None);
        assert_eq!(parse_duration("400000", Seconds), None, "over 100 hours");
        assert_eq!(format_duration(225_000), "3:45");
        assert_eq!(format_duration(59_600), "1:00");
        assert_eq!(format_duration(3_723_000), "1:02:03");
        assert_eq!(format_duration(0), "0:00");
    }

    #[test]
    fn records_follow_rfc_4180() {
        let text = "a,\"b,1\",\"say \"\"hi\"\"\"\r\n\"two\nlines\",,x\n\n\"\"\rlast";
        assert_eq!(
            records(text, ','),
            vec![
                vec!["a".to_owned(), "b,1".into(), "say \"hi\"".into()],
                vec!["two\nlines".to_owned(), String::new(), "x".into()],
                vec![String::new()],
                vec!["last".to_owned()],
            ]
        );
        // A quote inside an unquoted field is text; an unclosed one runs to the end.
        assert_eq!(
            records("5\" single,b", ','),
            vec![vec!["5\" single".to_owned(), "b".into()]]
        );
        assert_eq!(records("\"open,end", ','), vec![vec!["open,end".to_owned()]]);
    }

    #[test]
    fn the_delimiter_is_the_headers() {
        assert_eq!(delimiter("Title;Artist;Album\n1,2,3"), ';');
        assert_eq!(delimiter("Name\tArtist\tTime"), '\t');
        assert_eq!(delimiter("\"Title, the song\";Artist"), ';');
        assert_eq!(delimiter("Title"), ',');
    }

    #[test]
    fn formulas_are_written_as_text_and_read_back() {
        let songs = vec![CsvSong {
            title: "=1+1".into(),
            artist: Some("+44".into()),
            album: Some("-ish, \"live\"".into()),
            ..CsvSong::default()
        }];
        let bytes = write(&songs);
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.contains("'=1+1,'+44,\"'-ish, \"\"live\"\"\""), "{text}");
        assert_eq!(read(&bytes).unwrap(), songs);
        // A leading ' before anything else is the title's own.
        assert_eq!(unguard("'Til Tuesday"), "'Til Tuesday");
    }

    #[test]
    fn files_without_a_title_column_are_refused() {
        assert_eq!(read(b"Artist,Album\nA,B\n"), Err(CsvError::NoTitleColumn));
        assert_eq!(read(b""), Err(CsvError::NoTitleColumn));
        assert_eq!(read(&vec![b' '; MAX_BYTES + 1]), Err(CsvError::TooLarge));
        let links = read(b"URL\nhttps://open.example/track/1\n").unwrap();
        assert_eq!(links[0].link.as_deref(), Some("https://open.example/track/1"));
    }
}
