//! Radio's station (ADR-0035, ADR-0040): what plays next while Radio is on,
//! decided by the same rules in the core (`jf-core`) and in Jellyfesh Web
//! (`jf-web`).
//!
//! Plain data and rules: no I/O, no clock and no threads. The caller passes
//! the time, whether the network is up and how far Radio may reach
//! ([`Explore`]), fetches what the station asks for (from the library, or
//! from a source's `similar` export or an album's page), queues what it picks
//! and tells it what played and what failed.
//!
//! # The rules
//!
//! * **Seeds** ([`seeds`]): the person's liked songs: the library's
//!   Favourites, then each signed-in source's liked songs, each song once.
//!   A source's songs count only when its content policy allows mixed
//!   queues and it plays here ([`source_mixes`]): Spotify (`mixed_queue =
//!   false`, remote playback) and QQ Music's official plugin (links only)
//!   never join Radio.
//! * **Reach** ([`Reach`], ADR-0040): each song Radio adds is one of the
//!   liked songs, one of a liked song's artists' other songs, a song like a
//!   liked song (one hop), or a song like a song Radio found that way (a
//!   second hop). The Explore step ([`Explore::range`]) sets how often each
//!   comes, how long the same artist waits before it comes again, and
//!   whether the picks lean to the liked songs' artists or to others.
//! * **Picks** ([`Station::plan`], [`Station::pick`]): a liked song comes one
//!   time in [`Range::liked_one_in`] (a refill plans no more of them than
//!   liked songs that may be picked). Otherwise a reach is drawn and a seed
//!   for it: a liked song for an artist's songs or for songs like it, a
//!   found song ([`FOUND`] are kept) for a second hop. Its songs come from
//!   the library for a library song or a file (the same artists, a shared
//!   genre; the caller's query) and from the song's source for a source's
//!   song: `similar`, asked for [`ASK`] songs, or the other songs of its
//!   album (`browse`). Seeds not asked lately come first ([`ASKED`]), so Radio
//!   goes through more of the liked songs. Up to [`TRIES`] seeds are tried
//!   for a song; when none gives a song that may play, a liked song takes
//!   its place; when none may play either, a song of any answer the station
//!   has for its seeds (this refill's, or one kept from an earlier refill);
//!   and when there is none, the song is left out.
//! * **Artists**: a song by the artist of one of the latest songs Radio
//!   queued ([`Range::artist_gap`]) comes only when no other song may.
//! * **No repeats**: a song is not picked while it is among the station's
//!   latest songs (queued or played), compared by its identity and by its
//!   title and main artist as search merges them. The window holds
//!   [`RECENT`] songs, or all but one of the songs the station has seen when
//!   it has seen fewer, and while it picks, all but one of the songs that
//!   may play now: the liked songs and the songs of every answer it has for
//!   its seeds. So a small library or offline Radio never runs dry, and while
//!   songs it knows have not played, none comes back within the window; at
//!   least one: a song never follows itself, and a few songs take turns, each
//!   back only after all the others.
//! * **The queue**: Radio keeps [`AHEAD`] songs queued after the one playing,
//!   and refills once fewer than [`REFILL_BELOW`] are left ([`refill`]); one
//!   refill at a time, and after a refill that found nothing, none until the
//!   next song starts.
//! * **Calls**: at most [`CALLS`] source calls per refill, `similar` and
//!   album pages together, each answer kept for [`ANSWER_KEPT_MS`] (asking
//!   again uses it). Only sources that declare `similar` are asked anything
//!   ([`Context::suggest`]): the others' liked songs still play. A source
//!   whose `similar` answers `unsupported` is not asked again by this
//!   station; one that fails (or whose song fails to start) rests:
//!   [`REST_FIRST_MS`] after the first failure, doubling to
//!   [`REST_MAX_MS`]; while it rests, none of its songs is picked (a
//!   downloaded one still plays). A success ends the rest.
//! * **Offline**: only songs that play without the network: the library's,
//!   files, and source songs downloaded to the device. Sources are not
//!   asked.
//!
//! Randomness comes from the station's seed and a counter, so a station is
//! reproducible from its state, and the core and the web pick the same songs
//! from the same answers.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use jf_plugin_model::merge::{normalize_title, primary_artist};
use jf_plugin_model::{Capability, ContentPolicy, PlaybackMode};
use jf_session::TrackRef;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

/// Songs Radio keeps queued after the one playing, once it has refilled.
pub const AHEAD: usize = 5;
/// Radio refills once fewer songs than this are queued after the one playing.
pub const REFILL_BELOW: usize = 3;
/// One song in this many is one of the liked songs at the default step,
/// [`Explore::Balanced`] (as in v0.1.0).
pub const LIKED_ONE_IN: u32 = 4;
/// Seeds tried for one song before a liked song takes its place.
pub const TRIES: usize = 3;
/// Source calls one refill makes at most: `similar` calls and album pages
/// together.
pub const CALLS: usize = 3;
/// Songs asked of a source per call.
pub const ASK: u32 = 20;
/// The no-repeat window: the latest songs that are not picked again.
pub const RECENT: usize = 50;
/// How long a source's answer for a seed is used before it is asked again.
pub const ANSWER_KEPT_MS: i64 = 30 * 60 * 1000;
/// How long a source rests after its first failure; each failure in a row
/// doubles it, up to [`REST_MAX_MS`].
pub const REST_FIRST_MS: i64 = 2 * 60 * 1000;
pub const REST_MAX_MS: i64 = 30 * 60 * 1000;
/// Liked songs a station starts from at most.
pub const MAX_SEEDS: usize = 2000;
/// Songs found from the liked songs (an artist's songs, songs like them)
/// that a second hop may start from: the latest this many Radio picked.
pub const FOUND: usize = 30;
/// Seeds the station remembers asking: a seed among them is asked again
/// only once every other seed that could be has been.
pub const ASKED: usize = 200;
/// How often a step's lean decides a pick: this many times in [`LEAN_IN`],
/// the songs of the artists it leans to, when there are some.
pub const LEAN: u32 = 2;
pub const LEAN_IN: u32 = 3;

/// The distinct songs a station counts (to size the window).
const KNOWN: usize = 2 * RECENT;
/// The artists of the latest songs the station queued it remembers: the
/// widest artist gap.
const ARTISTS: usize = 8;

/// How far Radio reaches from the liked songs: Settings › Playback › Radio
/// › Explore (ADR-0040). Three steps, from Familiar to Adventurous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Explore {
    /// Close to the liked songs: more of them and of their artists' other
    /// songs, no second hop, and a lean to the liked songs' artists.
    Familiar,
    /// The default, wider than v0.1.0's Radio: a second hop now and then, an
    /// artist's songs now and then, and the same artist only after four
    /// other songs.
    #[default]
    Balanced,
    /// Further: fewer liked songs, a second hop for half of the songs like
    /// a song, and a lean to artists none of the liked songs is by.
    Adventurous,
}

impl Explore {
    /// The steps, from Familiar to Adventurous.
    pub const ALL: [Explore; 3] = [Explore::Familiar, Explore::Balanced, Explore::Adventurous];

    /// The step's numbers.
    pub fn range(self) -> Range {
        match self {
            Explore::Familiar => Range {
                liked_one_in: 3,
                artist_one_in: 3,
                hop: (0, 1),
                artist_gap: 2,
                lean: Lean::Known,
            },
            Explore::Balanced => Range {
                liked_one_in: LIKED_ONE_IN,
                artist_one_in: 8,
                hop: (1, 3),
                artist_gap: 4,
                lean: Lean::Neither,
            },
            Explore::Adventurous => Range {
                liked_one_in: 6,
                artist_one_in: 0,
                hop: (1, 2),
                artist_gap: ARTISTS,
                lean: Lean::New,
            },
        }
    }
}

/// The artists a step leans to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lean {
    /// The liked songs' artists.
    Known,
    /// Neither.
    Neither,
    /// Artists none of the liked songs is by.
    New,
}

/// What an Explore step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Range {
    /// One song in this many is a liked song.
    pub liked_one_in: u32,
    /// Of the other songs, one in this many is one of a liked song's
    /// artists' other songs (0: none).
    pub artist_one_in: u32,
    /// Of the songs like a song, `hop.0` in `hop.1` are like a song Radio
    /// found rather than like a liked song: a second hop.
    pub hop: (u32, u32),
    /// A song by the artist of one of the latest this many songs Radio
    /// queued comes only when no other song may.
    pub artist_gap: usize,
    /// The artists picks lean to ([`LEAN`] times in [`LEAN_IN`]).
    pub lean: Lean,
}

/// How far a song Radio picked is from the liked songs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// One of the liked songs.
    Liked,
    /// One of a liked song's artists' other songs.
    Artist,
    /// A song like a liked song.
    Like,
    /// A song like a song Radio found from the liked songs: a second hop.
    Hop,
}

impl Reach {
    /// What its seed is asked for.
    pub fn want(self) -> Want {
        match self {
            Reach::Artist => Want::Artist,
            Reach::Liked | Reach::Like | Reach::Hop => Want::Like,
        }
    }
}

/// What a seed is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// Songs like it: for a library song the library's songs by its artists
    /// and sharing a genre, for a file the library's by its artist, for a
    /// source's song its source's `similar`.
    #[default]
    Like,
    /// Its artists' other songs: for a library song the library's songs by
    /// its artists, for a file the library's by its artist, for a source's
    /// song the other songs of its album in that source (`browse`).
    Artist,
}

/// A song Radio can queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    /// What the queue plays.
    pub track: TrackRef,
    pub title: String,
    pub artist: Option<String>,
    /// It plays without the network: a library song, a file, or a source's
    /// song downloaded to the device.
    pub local: bool,
}

impl Song {
    /// Its identity: the library id, the file's path, or the source and the
    /// source's id.
    pub fn id(&self) -> String {
        match &self.track {
            TrackRef::Library(id) => format!("library:{id}"),
            TrackRef::File(path) => format!("file:{}", path.to_string_lossy()),
            TrackRef::Source(t) => format!("source:{}:{}", t.plugin, t.id),
        }
    }

    /// Its title and main artist, folded as search merges them ("Song
    /// (Live)" by "A feat. B" is "song" by "a"): the same song from two
    /// sources has one key.
    pub fn key(&self) -> String {
        format!("{}\u{1f}{}", normalize_title(&self.title), self.main_artist())
    }

    /// Its main artist, folded as search merges it ("A feat. B" is "a");
    /// empty without one.
    pub fn main_artist(&self) -> String {
        self.artist.as_deref().map(primary_artist).unwrap_or_default()
    }

    /// The source it comes from (a plugin id); `None` for the library and
    /// files.
    pub fn source(&self) -> Option<&str> {
        match &self.track {
            TrackRef::Source(t) => Some(&t.plugin),
            TrackRef::Library(_) | TrackRef::File(_) => None,
        }
    }
}

/// Whether a source's songs may join Radio: its content policy allows them
/// in a queue with other sources' songs, and it plays here (streams through
/// Jellyfesh's engine). Spotify (`mixed_queue = false`, remote playback) and
/// QQ Music's official plugin (no streams) never do. Whether it is ready
/// (on, and signed in) is the caller's to check.
pub fn source_mixes(policy: &ContentPolicy, mode: PlaybackMode, capabilities: &[Capability]) -> bool {
    policy.mixed_queue && mode == PlaybackMode::Stream && capabilities.contains(&Capability::ResolveStream)
}

/// Whether Radio asks a source that mixes for songs like its own: it
/// declares `similar` (API 1.5).
pub fn source_suggests(capabilities: &[Capability]) -> bool {
    capabilities.contains(&Capability::Similar)
}

/// Whether Radio asks a source that mixes for the other songs of a song's
/// album (ADR-0040): it suggests ([`source_suggests`]) and browses. The
/// unofficial plugins declare no `similar`, so only their liked songs play.
pub fn source_browses(capabilities: &[Capability]) -> bool {
    source_suggests(capabilities) && capabilities.contains(&Capability::Browse)
}

/// The seeds of a station: the library's favourites, then each source's
/// liked songs (sources in the caller's order, each already allowed by
/// [`source_mixes`]), each song once, at most [`MAX_SEEDS`].
pub fn seeds(favourites: Vec<Song>, sources: Vec<Vec<Song>>) -> Vec<Song> {
    let mut seen = BTreeSet::new();
    favourites
        .into_iter()
        .chain(sources.into_iter().flatten())
        .filter(|song| seen.insert(song.id()))
        .take(MAX_SEEDS)
        .collect()
}

/// How many songs a refill should add with `ahead` songs queued after the
/// one playing: none while enough are queued, none while a refill is
/// running, and none while `quiet` (the last refill found nothing, and no
/// song has started since).
pub fn refill(ahead: usize, running: bool, quiet: bool) -> usize {
    if running || quiet || ahead >= REFILL_BELOW {
        0
    } else {
        AHEAD - ahead
    }
}

/// What the station needs to know at the moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    /// Milliseconds since the Unix epoch.
    pub now_ms: i64,
    /// The network is up.
    pub online: bool,
    /// The sources Radio may ask for similar songs ([`source_suggests`]).
    pub suggest: Vec<String>,
    /// The sources Radio may ask for an album's songs ([`source_browses`]);
    /// only those that also suggest are asked.
    #[serde(default)]
    pub browse: Vec<String>,
    /// How far Radio reaches (Settings › Playback › Radio › Explore).
    #[serde(default)]
    pub explore: Explore,
}

/// A seed whose songs a refill needs: the caller answers it with an
/// [`Answer`] of the same seed and want.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub seed: Song,
    pub want: Want,
}

impl Ask {
    /// Its album, for an artist's songs from a source: the source's id of
    /// the seed's album.
    pub fn album(&self) -> Option<&str> {
        match (&self.seed.track, self.want) {
            (TrackRef::Source(t), Want::Artist) => t.album_id.as_deref(),
            _ => None,
        }
    }
}

/// What an answer is kept and found under: songs like a seed under its id;
/// a library song's or a file's artists' songs under its id after
/// `artist`; a source song's album under the album, so the liked songs of
/// one album share one call.
fn ask_key(seed: &Song, want: Want) -> String {
    match (&seed.track, want) {
        (_, Want::Like) => seed.id(),
        (TrackRef::Source(t), Want::Artist) => {
            format!(
                "album\u{1f}{}\u{1f}{}",
                t.plugin,
                t.album_id.as_deref().unwrap_or_default()
            )
        }
        (TrackRef::Library(_) | TrackRef::File(_), Want::Artist) => format!("artist\u{1f}{}", seed.id()),
    }
}

/// One song of a refill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Slot {
    /// One of the liked songs.
    Liked,
    /// A song reached from one of these seeds (their ids), tried in order:
    /// liked songs for [`Reach::Artist`] and [`Reach::Like`], found songs
    /// for [`Reach::Hop`]; a liked song when none gives one.
    Similar { reach: Reach, seeds: Vec<String> },
}

/// What a refill asks for: the songs to pick, and the seeds whose songs the
/// caller fetches first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub slots: Vec<Slot>,
    /// Seeds to answer: from the library for library songs and files, from
    /// the song's source for a source's songs (at most [`CALLS`] of those:
    /// `similar`, asked for [`ASK`] songs, or the album's page).
    pub asks: Vec<Ask>,
    /// The picks' random numbers.
    rng: u64,
}

/// Why a seed's songs could not be had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Failure {
    /// The source has no such songs for this account or server
    /// (`unsupported`): a source whose `similar` says so is not asked again
    /// by this station.
    Unsupported,
    /// The call failed (an error, a timeout, a broken limit): the source
    /// rests.
    Failed(String),
}

/// The songs of one seed the plan asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The seed's [`Song::id`].
    pub seed: String,
    /// What it was asked for.
    #[serde(default)]
    pub want: Want,
    pub result: Result<Vec<Song>, Failure>,
}

/// A song a refill picked, and how far it is from the liked songs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub song: Song,
    pub reach: Reach,
}

/// A source resting after failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Rest {
    failures: u32,
    until_ms: i64,
}

/// A song the station queued or saw play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Recent {
    id: String,
    key: String,
}

/// An answer kept for later refills.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    at_ms: i64,
    songs: Vec<Song>,
}

/// The songs the station has for one ask while it picks.
#[derive(Debug)]
struct Answered<'a> {
    /// The seed it answers (the first, for an album several share).
    seed: &'a Song,
    /// Its songs' reach.
    reach: Reach,
    songs: Vec<Song>,
}

/// A station: Radio's memory between refills. Keep it with the queue
/// (it serialises; the answers it keeps for a while do not).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Station {
    seed: u64,
    draws: u64,
    /// The latest songs queued or played, oldest first.
    recent: VecDeque<Recent>,
    /// Distinct songs seen (seeds and answers), up to `KNOWN`.
    known: BTreeSet<String>,
    /// Sources resting after failures.
    resting: BTreeMap<String, Rest>,
    /// Sources whose `similar` answered `unsupported`.
    silent: BTreeSet<String>,
    /// Songs found from the liked songs, oldest first: a second hop's seeds.
    #[serde(default)]
    found: VecDeque<Song>,
    /// What refills asked lately (answers' keys), oldest first.
    #[serde(default)]
    asked: VecDeque<String>,
    /// The main artists of the latest songs queued, oldest first.
    #[serde(default)]
    artists: VecDeque<String>,
    #[serde(skip)]
    answers: HashMap<String, Kept>,
    /// While a refill picks: all but one of the songs that may play now, the
    /// most the window holds then.
    #[serde(skip)]
    cap: Option<usize>,
}

impl PartialEq for Station {
    fn eq(&self, other: &Station) -> bool {
        (
            self.seed,
            self.draws,
            &self.recent,
            &self.known,
            &self.resting,
            &self.silent,
            (&self.found, &self.asked, &self.artists),
        ) == (
            other.seed,
            other.draws,
            &other.recent,
            &other.known,
            &other.resting,
            &other.silent,
            (&other.found, &other.asked, &other.artists),
        )
    }
}

impl Station {
    /// A station whose picks follow from `seed`.
    pub fn new(seed: u64) -> Station {
        Station {
            seed,
            draws: 0,
            recent: VecDeque::new(),
            known: BTreeSet::new(),
            resting: BTreeMap::new(),
            silent: BTreeSet::new(),
            found: VecDeque::new(),
            asked: VecDeque::new(),
            artists: VecDeque::new(),
            answers: HashMap::new(),
            cap: None,
        }
    }

    /// The first song: a random liked song that may play now. `None` when
    /// there is none (no liked songs, or none that plays offline).
    pub fn start(&mut self, seeds: &[Song], ctx: &Context) -> Option<Song> {
        self.see(seeds);
        let mut rng = self.next_rng();
        let song = self.liked(seeds, &[], ctx, 0, &mut rng)?;
        self.remember(&song);
        self.queued(&song);
        Some(song)
    }

    /// What a refill of `need` songs asks for. Draws the slots and the seeds
    /// to try, leaving out sources that may not be asked now (offline,
    /// resting, silent, not suggesting). A liked slot is drawn one time in
    /// [`Range::liked_one_in`] while liked songs that may be picked (usable,
    /// not among the latest) outnumber the liked slots drawn. Each other slot
    /// draws its reach (an artist's songs, a second hop, or songs like a
    /// liked song; another when the drawn one has no seed to ask) and up to
    /// [`TRIES`] seeds, those not asked lately first. Once [`CALLS`] source
    /// calls are to be made, later tries take the seeds already asked, the
    /// library's or those whose answer is kept from an earlier refill, which
    /// is used instead of asking again.
    pub fn plan(&mut self, seeds: &[Song], need: usize, ctx: &Context) -> Plan {
        self.see(seeds);
        let range = ctx.explore.range();
        let mut rng = self.next_rng();
        let liked: HashSet<String> = seeds.iter().map(Song::id).collect();
        let found: Vec<Song> = self
            .found
            .iter()
            .filter(|s| !liked.contains(&s.id()))
            .cloned()
            .collect();
        let pool = |reach: Reach| -> Vec<&Song> {
            let from: &[Song] = if reach == Reach::Hop { &found } else { seeds };
            from.iter()
                .filter(|s| self.askable(s, reach.want(), ctx))
                .collect()
        };
        let pools: HashMap<Reach, Vec<&Song>> = [Reach::Artist, Reach::Like, Reach::Hop]
            .into_iter()
            .map(|reach| (reach, pool(reach)))
            .collect();
        let lately: HashSet<&str> = self.asked.iter().map(String::as_str).collect();
        // No more liked slots than liked songs that may be picked: past them,
        // a slot asks for other songs rather than bring a liked one back.
        let mut liked_left = seeds
            .iter()
            .filter(|s| self.usable(s, ctx) && !self.recent(s))
            .count();
        let mut calls = 0;
        let mut asks: Vec<Ask> = Vec::new();
        let mut used: Vec<String> = Vec::new();
        let mut slots = Vec::with_capacity(need);
        for _ in 0..need {
            let liked_slot = rng.random_ratio(1, range.liked_one_in) && liked_left > 0;
            let drawn = if range.artist_one_in > 0 && rng.random_ratio(1, range.artist_one_in) {
                Reach::Artist
            } else if range.hop.0 > 0 && rng.random_ratio(range.hop.0, range.hop.1) {
                Reach::Hop
            } else {
                Reach::Like
            };
            // The drawn reach, or another with a seed it may ask now.
            let reach = [drawn, Reach::Like, Reach::Hop, Reach::Artist]
                .into_iter()
                .find(|r| !self.affordable(&pools[r], r.want(), calls, &asks, ctx).is_empty());
            let Some(reach) = reach.filter(|_| !liked_slot) else {
                liked_left = liked_left.saturating_sub(1);
                slots.push(Slot::Liked);
                continue;
            };
            let want = reach.want();
            let mut tried: Vec<String> = Vec::new();
            for _ in 0..TRIES {
                let affordable = self.affordable(&pools[&reach], want, calls, &asks, ctx);
                if affordable.is_empty() {
                    break;
                }
                // More of the liked songs: seeds not asked lately come first.
                let fresh: Vec<&Song> = affordable
                    .iter()
                    .copied()
                    .filter(|s| {
                        let key = ask_key(s, want);
                        !tried.contains(&s.id()) && !lately.contains(key.as_str()) && !used.contains(&key)
                    })
                    .collect();
                let from = if fresh.is_empty() { &affordable } else { &fresh };
                let seed = from[rng.random_range(0..from.len())];
                let id = seed.id();
                if tried.contains(&id) {
                    continue;
                }
                let key = ask_key(seed, want);
                if self.kept(&key, ctx).is_none() && !asks.iter().any(|a| ask_key(&a.seed, a.want) == key) {
                    if seed.source().is_some() {
                        calls += 1;
                    }
                    asks.push(Ask {
                        seed: seed.clone(),
                        want,
                    });
                }
                if !used.contains(&key) {
                    used.push(key);
                }
                tried.push(id);
            }
            slots.push(if tried.is_empty() {
                Slot::Liked
            } else {
                Slot::Similar { reach, seeds: tried }
            });
        }
        for key in used {
            self.asked.retain(|k| *k != key);
            self.asked.push_back(key);
        }
        while self.asked.len() > ASKED {
            self.asked.pop_front();
        }
        Plan {
            slots,
            asks,
            rng: rng.random(),
        }
    }

    /// The seeds of `pool` a refill may try for `want` after `calls` source
    /// calls: all of them within [`CALLS`], past them only those that cost
    /// none (the library's, those whose answer is kept or asked already).
    fn affordable<'s>(
        &self,
        pool: &[&'s Song],
        want: Want,
        calls: usize,
        asks: &[Ask],
        ctx: &Context,
    ) -> Vec<&'s Song> {
        if calls < CALLS {
            return pool.to_vec();
        }
        pool.iter()
            .copied()
            .filter(|s| {
                let key = ask_key(s, want);
                s.source().is_none()
                    || self.kept(&key, ctx).is_some()
                    || asks.iter().any(|a| ask_key(&a.seed, a.want) == key)
            })
            .collect()
    }

    /// The songs of a refill, from the plan and the answers to its asks:
    /// fewer than the plan's slots when the station runs out of songs it may
    /// play. Each song is remembered as queued; those found from the liked
    /// songs may start a second hop. Failed answers put their source to
    /// rest; an `unsupported` `similar` silences it.
    pub fn pick(&mut self, plan: Plan, answers: Vec<Answer>, seeds: &[Song], ctx: &Context) -> Vec<Pick> {
        let range = ctx.explore.range();
        let liked: HashSet<String> = seeds.iter().map(Song::id).collect();
        let found: Vec<Song> = self.found.iter().cloned().collect();
        // The seeds a slot may name: the liked songs, then the songs found.
        let mut by_id: HashMap<String, &Song> = HashMap::new();
        for song in seeds.iter().chain(&found) {
            by_id.entry(song.id()).or_insert(song);
        }
        let mut fresh: HashMap<String, Vec<Song>> = HashMap::new();
        // Each source's outcome counts once per refill: failed when any of
        // its calls failed, else answered.
        let mut outcome: BTreeMap<String, bool> = BTreeMap::new();
        for answer in answers {
            let Some(seed) = by_id.get(&answer.seed) else {
                continue;
            };
            let key = ask_key(seed, answer.want);
            let source = seed.source().map(str::to_owned);
            match answer.result {
                Ok(songs) => {
                    self.see(&songs);
                    if let Some(source) = source {
                        outcome.entry(source).or_insert(true);
                        self.answers.insert(
                            key.clone(),
                            Kept {
                                at_ms: ctx.now_ms,
                                songs: songs.clone(),
                            },
                        );
                    }
                    fresh.insert(key, songs);
                }
                Err(Failure::Unsupported) => {
                    // An album it cannot list leaves its `similar` alone.
                    if let Some(source) = source
                        && answer.want == Want::Like
                    {
                        self.silent.insert(source);
                    }
                }
                Err(Failure::Failed(_)) => {
                    if let Some(source) = source {
                        outcome.insert(source, false);
                    }
                }
            }
        }
        for (source, answered) in outcome {
            if answered {
                self.succeeded(&source);
            } else {
                self.failed(&source, ctx.now_ms);
            }
        }
        // Every answer the station has for its seeds now: this refill's, and
        // those kept from earlier refills, whichever seeds this plan tried. A
        // liked slot with no liked song left takes a song from any of them.
        let mut answered: BTreeMap<String, Answered> = BTreeMap::new();
        let asked_of = seeds
            .iter()
            .flat_map(|s| [(s, Reach::Like), (s, Reach::Artist)])
            .chain(
                found
                    .iter()
                    .filter(|s| !liked.contains(&s.id()))
                    .map(|s| (s, Reach::Hop)),
            );
        for (seed, reach) in asked_of {
            let key = ask_key(seed, reach.want());
            if answered.contains_key(&key) {
                continue;
            }
            let songs = match fresh.remove(&key) {
                Some(songs) => songs,
                None => match self.kept(&key, ctx) {
                    Some(kept) => kept.songs.clone(),
                    None => continue,
                },
            };
            answered.insert(key, Answered { seed, reach, songs });
        }
        // The window never holds every song that may play now (the liked
        // songs and all those answers): with a few of them (a small library,
        // offline) they take turns instead of none coming back, and with
        // many, none comes back while others have not played.
        let mut pool: BTreeSet<String> = BTreeSet::new();
        for song in seeds.iter().chain(answered.values().flat_map(|a| &a.songs)) {
            if self.usable(song, ctx) {
                pool.insert(song.key());
            }
        }
        self.cap = Some(pool.len().saturating_sub(1));
        let known: HashSet<String> = match range.lean {
            Lean::Neither => HashSet::new(),
            Lean::Known | Lean::New => seeds
                .iter()
                .map(Song::main_artist)
                .filter(|a| !a.is_empty())
                .collect(),
        };
        let choosing = Choosing {
            range,
            answered: &answered,
            by_id: &by_id,
            seeds,
            known: &known,
            ctx,
        };
        let mut rng = StdRng::seed_from_u64(plan.rng);
        let mut picked: Vec<Pick> = Vec::new();
        for slot in &plan.slots {
            // An artist of the latest songs comes only when no other may.
            let pick = self
                .choose(&choosing, slot, &picked, true, &mut rng)
                .or_else(|| self.choose(&choosing, slot, &picked, false, &mut rng));
            if let Some(pick) = pick {
                self.remember(&pick.song);
                self.queued(&pick.song);
                if matches!(pick.reach, Reach::Artist | Reach::Like) && !liked.contains(&pick.song.id()) {
                    self.find(&pick.song);
                }
                picked.push(pick);
            }
        }
        self.cap = None;
        picked
    }

    /// The song for one slot: from its seeds' answers, else a liked song,
    /// else a song of any answer the station has; with `spaced`, none by an
    /// artist of the latest songs queued.
    fn choose(
        &self,
        c: &Choosing,
        slot: &Slot,
        picked: &[Pick],
        spaced: bool,
        rng: &mut StdRng,
    ) -> Option<Pick> {
        let gap = if spaced { c.range.artist_gap } else { 0 };
        let allowed = |s: &Song| self.may_pick(s, picked, c.ctx) && !self.artist_recent(s, gap);
        if let Slot::Similar { reach, seeds: tried } = slot {
            for id in tried {
                let Some(seed) = c.by_id.get(id) else {
                    continue;
                };
                let Some(answer) = c.answered.get(&ask_key(seed, reach.want())) else {
                    continue;
                };
                let candidates: Vec<&Song> = answer
                    .songs
                    .iter()
                    .filter(|s| !same_song(s, seed) && allowed(s))
                    .collect();
                if let Some(song) = lean(candidates, |s| s, c.range.lean, c.known, rng) {
                    return Some(Pick {
                        song: song.clone(),
                        reach: *reach,
                    });
                }
            }
        }
        if let Some(song) = self.liked(c.seeds, picked, c.ctx, gap, rng) {
            return Some(Pick {
                song,
                reach: Reach::Liked,
            });
        }
        // No liked song may play now (few of them, all recent): any song the
        // station's answers gave, the answers in their keys' order, so the
        // same answers pick the same song.
        let candidates: Vec<(&Song, Reach)> = c
            .answered
            .values()
            .flat_map(|a| {
                a.songs
                    .iter()
                    .filter(move |s| !same_song(s, a.seed))
                    .map(move |s| (s, a.reach))
            })
            .filter(|(s, _)| allowed(s))
            .collect();
        lean(candidates, |(s, _)| s, c.range.lean, c.known, rng).map(|(song, reach)| Pick {
            song: song.clone(),
            reach,
        })
    }

    /// A song started playing while Radio was on (one it picked, or one the
    /// person queued): it joins the window.
    pub fn played(&mut self, song: &Song) {
        self.see(std::slice::from_ref(song));
        self.remember(song);
    }

    /// A source failed: one of its calls, or one of its songs that would
    /// not start. It rests ([`REST_FIRST_MS`], doubling with each failure in
    /// a row, to [`REST_MAX_MS`]).
    pub fn failed(&mut self, source: &str, now_ms: i64) {
        let rest = self.resting.entry(source.to_owned()).or_insert(Rest {
            failures: 0,
            until_ms: now_ms,
        });
        rest.failures = rest.failures.saturating_add(1);
        let shift = rest.failures.saturating_sub(1).min(16);
        rest.until_ms = now_ms.saturating_add((REST_FIRST_MS << shift).min(REST_MAX_MS));
    }

    /// A source answered, or one of its songs started: its rest ends.
    pub fn succeeded(&mut self, source: &str) {
        self.resting.remove(source);
    }

    /// Whether a source rests at `now_ms`.
    pub fn resting(&self, source: &str, now_ms: i64) -> bool {
        self.resting.get(source).is_some_and(|r| now_ms < r.until_ms)
    }

    /// Whether a source answered `unsupported` to this station.
    pub fn silent(&self, source: &str) -> bool {
        self.silent.contains(source)
    }

    /// The songs found from the liked songs that a second hop may start
    /// from, oldest first.
    pub fn found(&self) -> impl Iterator<Item = &Song> {
        self.found.iter()
    }

    /// How many of the latest songs are not picked again: all but one of the
    /// songs the station has seen, and while it picks, all but one of the
    /// songs that may play now; at least one, at most [`RECENT`].
    pub fn window(&self) -> usize {
        let seen = self.known.len().saturating_sub(1);
        seen.min(self.cap.unwrap_or(usize::MAX)).clamp(1, RECENT)
    }

    /// Whether a song is among the latest ones (by identity or by its title
    /// and main artist).
    pub fn recent(&self, song: &Song) -> bool {
        let (id, key) = (song.id(), song.key());
        self.recent
            .iter()
            .rev()
            .take(self.window())
            .any(|r| r.id == id || r.key == key)
    }

    /// Whether a song's main artist is the artist of one of the latest `gap`
    /// songs the station queued. A song without an artist never is.
    pub fn artist_recent(&self, song: &Song, gap: usize) -> bool {
        let artist = song.main_artist();
        !artist.is_empty() && self.artists.iter().rev().take(gap).any(|a| *a == artist)
    }

    /// Whether a song may play now: online, or it plays without the
    /// network; and its source is not resting (unless it is downloaded).
    pub fn usable(&self, song: &Song, ctx: &Context) -> bool {
        (ctx.online || song.local)
            && (song.local || song.source().is_none_or(|s| !self.resting(s, ctx.now_ms)))
    }

    fn may_pick(&self, song: &Song, picked: &[Pick], ctx: &Context) -> bool {
        let (id, key) = (song.id(), song.key());
        self.usable(song, ctx)
            && !self.recent(song)
            && !picked.iter().any(|p| p.song.id() == id || p.song.key() == key)
    }

    /// A random liked song that may be picked, none by the artist of one of
    /// the latest `gap` songs queued.
    fn liked(
        &self,
        seeds: &[Song],
        picked: &[Pick],
        ctx: &Context,
        gap: usize,
        rng: &mut StdRng,
    ) -> Option<Song> {
        let candidates: Vec<&Song> = seeds
            .iter()
            .filter(|s| self.may_pick(s, picked, ctx) && !self.artist_recent(s, gap))
            .collect();
        (!candidates.is_empty()).then(|| candidates[rng.random_range(0..candidates.len())].clone())
    }

    /// Whether a seed's songs may be had now for `want`. Sources are asked
    /// only online, when they suggest and are not resting; `similar` only
    /// while it has not answered `unsupported`, an album only from a source
    /// that browses, for a song with an album.
    fn askable(&self, seed: &Song, want: Want, ctx: &Context) -> bool {
        match &seed.track {
            // The library answers offline too.
            TrackRef::Library(_) | TrackRef::File(_) => match want {
                Want::Like => true,
                Want::Artist => !seed.main_artist().is_empty(),
            },
            TrackRef::Source(track) => {
                let source = &track.plugin;
                ctx.online
                    && ctx.suggest.contains(source)
                    && !self.resting(source, ctx.now_ms)
                    && match want {
                        Want::Like => !self.silent.contains(source),
                        Want::Artist => ctx.browse.contains(source) && track.album_id.is_some(),
                    }
            }
        }
    }

    fn kept(&self, key: &str, ctx: &Context) -> Option<&Kept> {
        self.answers
            .get(key)
            .filter(|k| ctx.now_ms - k.at_ms < ANSWER_KEPT_MS)
    }

    fn see(&mut self, songs: &[Song]) {
        for song in songs {
            if self.known.len() >= KNOWN {
                return;
            }
            self.known.insert(song.id());
        }
    }

    fn remember(&mut self, song: &Song) {
        let id = song.id();
        self.recent.retain(|r| r.id != id);
        self.recent.push_back(Recent { id, key: song.key() });
        while self.recent.len() > RECENT {
            self.recent.pop_front();
        }
    }

    /// A song the station queued: its artist joins the latest artists.
    fn queued(&mut self, song: &Song) {
        self.artists.push_back(song.main_artist());
        while self.artists.len() > ARTISTS {
            self.artists.pop_front();
        }
    }

    /// A song found from the liked songs: a second hop may start from it.
    fn find(&mut self, song: &Song) {
        let id = song.id();
        self.found.retain(|s| s.id() != id);
        self.found.push_back(song.clone());
        while self.found.len() > FOUND {
            self.found.pop_front();
        }
    }

    fn next_rng(&mut self) -> StdRng {
        let rng = StdRng::seed_from_u64(mix(self.seed, self.draws));
        self.draws += 1;
        rng
    }
}

/// What a refill's picks choose from.
struct Choosing<'a> {
    range: Range,
    answered: &'a BTreeMap<String, Answered<'a>>,
    by_id: &'a HashMap<String, &'a Song>,
    seeds: &'a [Song],
    /// The liked songs' main artists.
    known: &'a HashSet<String>,
    ctx: &'a Context,
}

/// Whether `song` is `seed` itself, or the same song by title and artist.
fn same_song(song: &Song, seed: &Song) -> bool {
    song.id() == seed.id() || song.key() == seed.key()
}

/// A random one of `candidates`. A step that leans to some artists takes,
/// [`LEAN`] times in [`LEAN_IN`], one of their songs when there are some
/// among others.
fn lean<T: Copy>(
    candidates: Vec<T>,
    song: impl Fn(&T) -> &Song,
    lean: Lean,
    known: &HashSet<String>,
    rng: &mut StdRng,
) -> Option<T> {
    if candidates.is_empty() {
        return None;
    }
    let leaning: Vec<T> = match lean {
        Lean::Neither => Vec::new(),
        Lean::Known => candidates
            .iter()
            .copied()
            .filter(|c| known.contains(&song(c).main_artist()))
            .collect(),
        Lean::New => candidates
            .iter()
            .copied()
            .filter(|c| {
                let artist = song(c).main_artist();
                !artist.is_empty() && !known.contains(&artist)
            })
            .collect(),
    };
    let from = if !leaning.is_empty() && leaning.len() < candidates.len() && rng.random_ratio(LEAN, LEAN_IN) {
        &leaning
    } else {
        &candidates
    };
    Some(from[rng.random_range(0..from.len())])
}

/// SplitMix64's finaliser, as the queue's shuffle uses: decorrelates the
/// draws' seeds.
fn mix(seed: u64, n: u64) -> u64 {
    let mut z = seed ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests;
