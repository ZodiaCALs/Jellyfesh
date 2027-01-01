//! Read queries: rows to public types.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{Album, AlbumSort, Artist, LibraryError, ReplayGain, Track, TrackId, TrackQuery, TrackSort};

/// The [`Track`] columns of `tracks t`, in the order [`track_at`] reads them.
pub(crate) const TRACK_COLUMNS: &str = "t.id, t.path, t.title, t.artist, t.album, t.album_artist, t.album_id,
    t.track_no, t.disc_no, t.year, t.genre, t.duration_ms, t.sample_rate, t.channels, t.bit_depth,
    t.codec, t.rg_track_gain, t.rg_track_peak, t.rg_album_gain, t.rg_album_peak, t.isrc,
    t.has_embedded_lyrics, t.artwork_hash, t.file_size, t.mtime_ns";

fn track_from_row(row: &Row<'_>) -> rusqlite::Result<Track> {
    track_at(row, 0)
}

/// A track from [`TRACK_COLUMNS`] starting at column `base`.
pub(crate) fn track_at(row: &Row<'_>, base: usize) -> rusqlite::Result<Track> {
    let col = |offset: usize| base + offset;
    Ok(Track {
        id: row.get(col(0))?,
        path: row.get::<_, String>(col(1))?.into(),
        title: row.get(col(2))?,
        artist: row.get(col(3))?,
        album: row.get(col(4))?,
        album_artist: row.get(col(5))?,
        album_id: row.get(col(6))?,
        track_no: row.get(col(7))?,
        disc_no: row.get(col(8))?,
        year: row.get(col(9))?,
        genre: row.get(col(10))?,
        duration_ms: row.get::<_, Option<i64>>(col(11))?.map(non_negative),
        sample_rate: row.get(col(12))?,
        channels: row.get(col(13))?,
        bit_depth: row.get(col(14))?,
        codec: row.get(col(15))?,
        replaygain: ReplayGain {
            track_gain_db: row.get::<_, Option<f64>>(col(16))?.map(|v| v as f32),
            track_peak: row.get::<_, Option<f64>>(col(17))?.map(|v| v as f32),
            album_gain_db: row.get::<_, Option<f64>>(col(18))?.map(|v| v as f32),
            album_peak: row.get::<_, Option<f64>>(col(19))?.map(|v| v as f32),
        },
        isrc: row.get(col(20))?,
        has_embedded_lyrics: row.get(col(21))?,
        artwork_hash: row.get(col(22))?,
        file_size: non_negative(row.get(col(23))?),
        mtime_ns: row.get(col(24))?,
    })
}

/// Like [`track_at`] for a `LEFT JOIN tracks t`: `None` when no track matched.
pub(crate) fn joined_track_at(row: &Row<'_>, base: usize) -> rusqlite::Result<Option<Track>> {
    match row.get::<_, Option<i64>>(base)? {
        Some(_) => track_at(row, base).map(Some),
        None => Ok(None),
    }
}

pub(crate) fn track(conn: &Connection, id: TrackId) -> Result<Option<Track>, LibraryError> {
    Ok(conn
        .prepare_cached(&format!("SELECT {TRACK_COLUMNS} FROM tracks t WHERE t.id = ?1"))?
        .query_row([id], track_from_row)
        .optional()?)
}

/// How [`tracks`] orders a [`TrackSort`]: tracks whose `unknown` expression
/// holds (no artist, say) come last in both directions, and the `keys`
/// follow the direction asked for.
struct TrackOrder {
    /// True for the tracks that sort last; an index (`schema::READ_INDEXES`)
    /// starts with it, so known and unknown tracks are two ranges of it.
    unknown: Option<&'static str>,
    keys: &'static [&'static str],
}

fn track_order(sort: TrackSort) -> TrackOrder {
    let (unknown, keys): (Option<&'static str>, &'static [&'static str]) = match sort {
        TrackSort::Title => (None, &["t.title_norm", "t.id"]),
        TrackSort::Artist => (
            Some("t.artist IS NULL"),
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
            Some("t.album IS NULL"),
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
            Some("t.year IS NULL"),
            &[
                "t.year",
                "t.album_norm",
                "t.disc_no",
                "t.track_no",
                "t.title_norm",
                "t.id",
            ],
        ),
        TrackSort::Duration => (Some("t.duration_ms IS NULL"), &["t.duration_ms", "t.id"]),
        TrackSort::Path => (None, &["t.path"]),
        TrackSort::Added => (None, &["t.added_at", "t.id"]),
    };
    TrackOrder { unknown, keys }
}

/// The statement behind [`tracks`] and [`track_ids`], which differ in their
/// `columns`, for one part of the list: `part` `None` is the whole list in
/// one statement, `Some(false)` the tracks whose sort key is known,
/// `Some(true)` the others. Parameters: the album and artist filters the
/// query has (in that order), then the limit and the offset.
fn tracks_sql(columns: &str, q: &TrackQuery, part: Option<bool>) -> String {
    let order = track_order(q.sort);
    let dir = if q.descending { "DESC" } else { "ASC" };
    let mut filters: Vec<String> = Vec::new();
    // Only the filters the query has, so each is an index search; a
    // `?1 IS NULL OR …` term would make every filtered list scan the table.
    if q.album_id.is_some() {
        filters.push(format!("t.album_id = ?{}", filters.len() + 1));
    }
    if q.artist_id.is_some() {
        filters.push(format!(
            "t.id IN (SELECT track_id FROM track_artists WHERE artist_id = ?{})",
            filters.len() + 1
        ));
    }
    let mut keys: Vec<String> = Vec::new();
    match (order.unknown, part) {
        (Some(unknown), Some(last)) => filters.push(format!("({unknown}) = {}", u8::from(last))),
        // Unknown values sort last in both directions; the keys follow `dir`.
        (Some(unknown), None) => keys.push(unknown.to_owned()),
        (None, _) => {}
    }
    keys.extend(order.keys.iter().map(|key| format!("{key} {dir}")));
    let filter = if filters.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", filters.join(" AND "))
    };
    let n = filters.iter().filter(|f| f.contains('?')).count();
    format!(
        "SELECT {columns} FROM tracks t {filter} ORDER BY {} LIMIT ?{} OFFSET ?{}",
        keys.join(", "),
        n + 1,
        n + 2
    )
}

/// What a list of tracks is read as: its columns, and a row of them.
struct Shape<T> {
    columns: &'static str,
    read: fn(&Row<'_>) -> rusqlite::Result<T>,
}

/// Runs one statement of [`tracks_sql`].
fn tracks_part<T>(
    conn: &Connection,
    shape: &Shape<T>,
    q: &TrackQuery,
    part: Option<bool>,
    limit: usize,
    offset: usize,
) -> Result<Vec<T>, LibraryError> {
    let mut values: Vec<i64> = [q.album_id, q.artist_id].into_iter().flatten().collect();
    values.extend([to_i64(limit), to_i64(offset)]);
    let rows = conn
        .prepare_cached(&tracks_sql(shape.columns, q, part))?
        .query_map(rusqlite::params_from_iter(values), shape.read)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// A page of tracks. A filtered list (an album's, an artist's) is small and
/// sorted at once. The whole library is read in index order, never sorted
/// whole: for orders whose unknown values go last (no artist, album, year
/// or length), the known tracks and then the unknown ones are each one
/// range of an index, in either direction.
pub(crate) fn tracks(conn: &Connection, q: &TrackQuery) -> Result<Vec<Track>, LibraryError> {
    let whole = Shape {
        columns: TRACK_COLUMNS,
        read: track_from_row,
    };
    listed(conn, &whole, q)
}

/// The ids of the tracks [`tracks`] gives, in its order. A whole library's
/// come out of the order's index alone.
pub(crate) fn track_ids(conn: &Connection, q: &TrackQuery) -> Result<Vec<TrackId>, LibraryError> {
    let id = Shape {
        columns: "t.id",
        read: |row| row.get(0),
    };
    listed(conn, &id, q)
}

fn listed<T>(conn: &Connection, shape: &Shape<T>, q: &TrackQuery) -> Result<Vec<T>, LibraryError> {
    let filtered = q.album_id.is_some() || q.artist_id.is_some();
    if filtered || track_order(q.sort).unknown.is_none() {
        return tracks_part(conn, shape, q, None, q.limit, q.offset);
    }
    let mut rows = tracks_part(conn, shape, q, Some(false), q.limit, q.offset)?;
    if rows.len() >= q.limit {
        return Ok(rows);
    }
    // The page reaches past the known tracks: how many there are is the
    // offset plus what came, or, when none came, has to be counted.
    let known = if rows.is_empty() {
        let unknown = track_order(q.sort).unknown.unwrap_or("0");
        let counted: i64 = conn
            .prepare_cached(&format!("SELECT COUNT(*) FROM tracks t WHERE ({unknown}) = 0"))?
            .query_row([], |row| row.get(0))?;
        usize::try_from(counted).unwrap_or(0)
    } else {
        q.offset + rows.len()
    };
    let rest = tracks_part(
        conn,
        shape,
        q,
        Some(true),
        q.limit - rows.len(),
        q.offset.saturating_sub(known),
    )?;
    rows.extend(rest);
    Ok(rows)
}

/// The latest-added tracks first.
pub(crate) fn recently_added(conn: &Connection, limit: usize) -> Result<Vec<Track>, LibraryError> {
    let sql = format!("SELECT {TRACK_COLUMNS} FROM tracks t ORDER BY t.added_at DESC, t.id DESC LIMIT ?1");
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([to_i64(limit)], track_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// An album's tracks by disc (none counts as disc 1), track number (none last) and title.
pub(crate) fn album_tracks(conn: &Connection, album_id: i64) -> Result<Vec<Track>, LibraryError> {
    let sql = format!(
        "SELECT {TRACK_COLUMNS} FROM tracks t WHERE t.album_id = ?1
         ORDER BY IFNULL(t.disc_no, 1), t.track_no IS NULL, t.track_no, t.title_norm, t.id"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([album_id], track_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The [`Album`] columns of `albums a`, as [`album_from_row`] reads them;
/// `year` is the earliest year among the album's tracks, and ORDER BY clauses
/// use the alias.
macro_rules! album_columns {
    () => {
        "a.id, a.title, a.album_artist,
        (SELECT MIN(year) FROM tracks WHERE album_id = a.id) AS year,
        (SELECT COUNT(*) FROM tracks WHERE album_id = a.id),
        (SELECT artwork_hash FROM tracks WHERE album_id = a.id AND artwork_hash IS NOT NULL
            ORDER BY disc_no, track_no, id LIMIT 1)"
    };
}

const ALBUM_SELECT: &str = concat!("SELECT ", album_columns!(), " FROM albums a");

/// Albums with a track credited to the artist, or grouped under the artist's
/// name (the album artist, or the primary track artist without one); by year
/// (unknown last), then title.
pub(crate) fn artist_albums(conn: &Connection, artist_id: i64) -> Result<Vec<Album>, LibraryError> {
    let sql = format!(
        "{ALBUM_SELECT}
         WHERE a.id IN (SELECT t.album_id FROM track_artists ta JOIN tracks t ON t.id = ta.track_id
                        WHERE ta.artist_id = ?1)
            OR a.artist_norm = (SELECT name_norm FROM artists WHERE id = ?1)
         ORDER BY year IS NULL, year, a.title_norm, a.id"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([artist_id], album_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// A page of albums by title, which is read in the order of an index.
pub(crate) fn albums_by_title(
    conn: &Connection,
    descending: bool,
    offset: usize,
    limit: usize,
) -> Result<Vec<Album>, LibraryError> {
    let d = if descending { "DESC" } else { "ASC" };
    let sql =
        format!("{ALBUM_SELECT} ORDER BY a.title_norm {d}, a.artist_norm {d}, a.id {d} LIMIT ?1 OFFSET ?2");
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(params![to_i64(limit), to_i64(offset)], album_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Every album's id in this order. Unknown artists and years sort last in both
/// directions. The artist, year and added orders look up a sort key `k` for
/// every album and sort them all, whatever page is wanted:
/// [`crate::Library::albums_sorted`] keeps what comes of it for the next page.
pub(crate) fn album_order(
    conn: &Connection,
    sort: AlbumSort,
    descending: bool,
) -> Result<Vec<i64>, LibraryError> {
    const YEAR: &str = "(SELECT MIN(year) FROM tracks WHERE album_id = a.id)";
    const ADDED: &str = "(SELECT MIN(added_at) FROM tracks WHERE album_id = a.id)";
    let d = if descending { "DESC" } else { "ASC" };
    let (key, order) = match sort {
        AlbumSort::Title => ("NULL", format!("k_title {d}, k_artist {d}, k_id {d}")),
        AlbumSort::Artist => (
            YEAR,
            format!("k_artist = '', k_artist {d}, k IS NULL, k {d}, k_title {d}, k_id {d}"),
        ),
        AlbumSort::Year => (
            YEAR,
            format!("k IS NULL, k {d}, k_title {d}, k_artist {d}, k_id {d}"),
        ),
        AlbumSort::Added => (ADDED, format!("k {d}, k_id {d}")),
    };
    let sql = format!(
        "SELECT k_id FROM (
            SELECT a.id AS k_id, a.title_norm AS k_title, a.artist_norm AS k_artist, {key} AS k
            FROM albums a
         ) ORDER BY {order}"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn album_from_row(row: &Row<'_>) -> rusqlite::Result<Album> {
    Ok(Album {
        id: row.get(0)?,
        title: row.get(1)?,
        album_artist: row.get(2)?,
        year: row.get(3)?,
        track_count: row.get(4)?,
        artwork_hash: row.get(5)?,
    })
}

pub(crate) fn album(conn: &Connection, id: i64) -> Result<Option<Album>, LibraryError> {
    Ok(conn
        .prepare_cached(&format!("{ALBUM_SELECT} WHERE a.id = ?1"))?
        .query_row([id], album_from_row)
        .optional()?)
}

const ARTIST_SELECT: &str = "SELECT ar.id, ar.name,
        (SELECT COUNT(*) FROM track_artists WHERE artist_id = ar.id)
    FROM artists ar";

fn artist_from_row(row: &Row<'_>) -> rusqlite::Result<Artist> {
    Ok(Artist {
        id: row.get(0)?,
        name: row.get(1)?,
        track_count: row.get(2)?,
    })
}

pub(crate) fn artists(conn: &Connection, offset: usize, limit: usize) -> Result<Vec<Artist>, LibraryError> {
    let sql = format!("{ARTIST_SELECT} ORDER BY ar.name_norm, ar.id LIMIT ?1 OFFSET ?2");
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(params![to_i64(limit), to_i64(offset)], artist_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub(crate) fn artist(conn: &Connection, id: i64) -> Result<Option<Artist>, LibraryError> {
    Ok(conn
        .prepare_cached(&format!("{ARTIST_SELECT} WHERE ar.id = ?1"))?
        .query_row([id], artist_from_row)
        .optional()?)
}

/// A track's artists, in the order its tag names them.
pub(crate) fn track_artists(conn: &Connection, track: i64) -> Result<Vec<Artist>, LibraryError> {
    let rows = conn
        .prepare_cached(
            "SELECT ar.id, ar.name, (SELECT COUNT(*) FROM track_artists WHERE artist_id = ar.id)
             FROM track_artists ta JOIN artists ar ON ar.id = ta.artist_id
             WHERE ta.track_id = ?1 ORDER BY ta.position, ar.id",
        )?
        .query_map([track], artist_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The artist whose normalised name is `name_norm`.
pub(crate) fn artist_named(conn: &Connection, name_norm: &str) -> Result<Option<Artist>, LibraryError> {
    Ok(conn
        .prepare_cached(&format!(
            "{ARTIST_SELECT} WHERE ar.name_norm = ?1 ORDER BY ar.id LIMIT 1"
        ))?
        .query_row([name_norm], artist_from_row)
        .optional()?)
}

/// Every track's names, ISRC and length, in id order.
pub(crate) fn track_names(conn: &Connection) -> Result<Vec<crate::TrackNames>, LibraryError> {
    let rows = conn
        .prepare_cached("SELECT id, title, artist, album, duration_ms, isrc FROM tracks ORDER BY id")?
        .query_map([], |row| {
            Ok(crate::TrackNames {
                id: row.get(0)?,
                title: row.get(1)?,
                artist: row.get(2)?,
                album: row.get(3)?,
                duration_ms: row.get::<_, Option<i64>>(4)?.map(non_negative),
                isrc: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The genres of a genre tag: split at `;`, `/`, `,`, `|` and NUL, trimmed
/// and lowercased, each once (Radio's songs like a song; Jellyfesh Web
/// splits them the same way).
pub fn genres(tag: &str) -> Vec<String> {
    let mut genres: Vec<String> = Vec::new();
    for genre in tag.split([';', '/', ',', '|', '\0']) {
        let genre = genre.trim().to_lowercase();
        if !genre.is_empty() && !genres.contains(&genre) {
            genres.push(genre);
        }
    }
    genres
}

/// Radio's songs like a library track (ADR-0035): other tracks credited to
/// one of its artists, and other tracks that share one of its genres, each
/// part at random and at most `limit` long; together in id order, each once.
pub(crate) fn tracks_like(conn: &Connection, id: TrackId, limit: usize) -> Result<Vec<Track>, LibraryError> {
    let Some(seed) = track(conn, id)? else {
        return Ok(Vec::new());
    };
    let mut found = by_artists_of(conn, id, limit)?;
    let limit = to_i64(limit);
    let wanted = seed.genre.as_deref().map(genres).unwrap_or_default();
    for genre in &wanted {
        // `instr` narrows the rows down; the tag's own genres decide.
        let rows = conn
            .prepare_cached(&format!(
                "SELECT {TRACK_COLUMNS} FROM tracks t
                 WHERE t.id != ?1 AND t.genre IS NOT NULL AND instr(lower(t.genre), ?2) > 0
                 ORDER BY random() LIMIT ?3"
            ))?
            .query_map(params![id, genre, limit], track_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        found.extend(
            rows.into_iter()
                .filter(|t| t.genre.as_deref().is_some_and(|g| genres(g).contains(genre))),
        );
    }
    found.sort_by_key(|t| t.id);
    found.dedup_by_key(|t| t.id);
    Ok(found)
}

/// Radio's songs by a library track's artists (ADR-0040): other tracks
/// credited to one of its artists, at random, at most `limit`, in id order.
pub(crate) fn tracks_of_artists(
    conn: &Connection,
    id: TrackId,
    limit: usize,
) -> Result<Vec<Track>, LibraryError> {
    let mut found = by_artists_of(conn, id, limit)?;
    found.sort_by_key(|t| t.id);
    Ok(found)
}

/// Other tracks credited to one of track `id`'s artists, at random, at most
/// `limit`.
fn by_artists_of(conn: &Connection, id: TrackId, limit: usize) -> Result<Vec<Track>, LibraryError> {
    Ok(conn
        .prepare_cached(&format!(
            "SELECT {TRACK_COLUMNS} FROM tracks t
             WHERE t.id != ?1 AND t.id IN (
                 SELECT track_id FROM track_artists WHERE artist_id IN (
                     SELECT artist_id FROM track_artists WHERE track_id = ?1))
             ORDER BY random() LIMIT ?2"
        ))?
        .query_map(params![id, to_i64(limit)], track_from_row)?
        .collect::<Result<Vec<_>, _>>()?)
}

/// Radio's songs like a song outside the catalogue (a file): tracks
/// credited to the artist called `name_norm`, at random, at most `limit`, in
/// id order.
pub(crate) fn tracks_by_artist(
    conn: &Connection,
    name_norm: &str,
    limit: usize,
) -> Result<Vec<Track>, LibraryError> {
    let mut found: Vec<Track> = conn
        .prepare_cached(&format!(
            "SELECT {TRACK_COLUMNS} FROM tracks t
             WHERE t.id IN (
                 SELECT ta.track_id FROM track_artists ta JOIN artists ar ON ar.id = ta.artist_id
                 WHERE ar.name_norm = ?1)
             ORDER BY random() LIMIT ?2"
        ))?
        .query_map(params![name_norm, to_i64(limit)], track_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    found.sort_by_key(|t| t.id);
    Ok(found)
}

/// SQLite integers are signed; sizes and durations are stored non-negative.
pub(crate) fn non_negative(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub(crate) fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A migrated, empty catalogue in memory, with the read indexes.
    pub(crate) fn catalogue() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::schema::migrate_to(&conn, crate::schema::SCHEMA_VERSION).unwrap();
        crate::schema::ensure_read_indexes(&conn).unwrap();
        conn
    }

    /// SQLite's plan for `sql`, one step per line; every `?N` bound to 1.
    pub(crate) fn plan(conn: &Connection, sql: &str) -> String {
        let count = (1..=9).filter(|n| sql.contains(&format!("?{n}"))).count();
        let mut statement = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let steps: Vec<String> = statement
            .query_map(rusqlite::params_from_iter(vec![1_i64; count]), |row| row.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        steps.join("\n")
    }

    const SORTS: [TrackSort; 7] = [
        TrackSort::Artist,
        TrackSort::Title,
        TrackSort::Album,
        TrackSort::Year,
        TrackSort::Duration,
        TrackSort::Path,
        TrackSort::Added,
    ];

    #[test]
    fn the_whole_library_is_read_in_index_order_never_sorted() {
        let conn = catalogue();
        for sort in SORTS {
            for descending in [false, true] {
                let q = TrackQuery {
                    sort,
                    descending,
                    ..TrackQuery::default()
                };
                let parts = match track_order(sort).unknown {
                    Some(_) => vec![Some(false), Some(true)],
                    None => vec![None],
                };
                for part in parts {
                    let plan = plan(&conn, &tracks_sql(TRACK_COLUMNS, &q, part));
                    assert!(
                        !plan.contains("TEMP B-TREE") && plan.contains("USING INDEX"),
                        "{sort:?} descending {descending} part {part:?}:\n{plan}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_whole_librarys_ids_come_out_of_an_index_alone() {
        let conn = catalogue();
        for sort in SORTS {
            let q = TrackQuery {
                sort,
                ..TrackQuery::default()
            };
            let part = track_order(sort).unknown.map(|_| false);
            let plan = plan(&conn, &tracks_sql("t.id", &q, part));
            assert!(
                plan.contains("USING COVERING INDEX") && !plan.contains("TEMP B-TREE"),
                "{sort:?}:\n{plan}"
            );
        }
    }

    #[test]
    fn filtered_lists_search_an_index_instead_of_scanning_the_library() {
        let conn = catalogue();
        for sort in SORTS {
            for descending in [false, true] {
                for (album_id, artist_id) in [(Some(1), None), (None, Some(1)), (Some(1), Some(1))] {
                    let q = TrackQuery {
                        sort,
                        descending,
                        album_id,
                        artist_id,
                        ..TrackQuery::default()
                    };
                    let plan = plan(&conn, &tracks_sql(TRACK_COLUMNS, &q, None));
                    assert!(
                        !plan.lines().any(|step| step.starts_with("SCAN")),
                        "{sort:?} descending {descending} album {album_id:?} artist {artist_id:?}:\n{plan}"
                    );
                }
            }
        }
    }
}
