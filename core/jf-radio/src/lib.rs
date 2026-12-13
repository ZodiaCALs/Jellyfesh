//! Radio's station (ADR-0035): what plays next while Radio is on, decided by
//! the same rules in the core (`jf-core`) and in Jellyfesh Web (`jf-web`).
//!
//! Plain data and rules: no I/O, no clock and no threads. The caller passes
//! the time and whether the network is up, fetches the similar songs the
//! station asks for (from the library, or from a source's `similar` export),
//! queues what it picks and tells it what played and what failed.
//!
//! # The rules
//!
//! * **Seeds** ([`seeds`]): the person's liked songs: the library's
//!   Favourites, then each signed-in source's liked songs, each song once.
//!   A source's songs count only when its content policy allows mixed
//!   queues and it plays here ([`source_mixes`]): Spotify (`mixed_queue =
//!   false`, remote playback) and QQ Music's official plugin (links only)
//!   never join Radio.
//! * **Picks** ([`Station::plan`], [`Station::pick`]): each song Radio adds is,
//!   one time in [`LIKED_ONE_IN`], one of the liked songs (a refill plans no
//!   more of them than liked songs that may be picked); otherwise a random
//!   seed is taken and one of the songs like it is picked at random: for a
//!   library song (or a file) from the library (the same artist, a shared
//!   genre; the caller's query), for a source's song from that source's
//!   `similar` export, asked for [`ASK`] songs. Up to [`TRIES`] seeds are
//!   tried for a song; when none gives a song that may play, a liked song
//!   takes its place; when none may play either, a song of any answer the
//!   station has for its seeds (this refill's, or one kept from an earlier
//!   refill); and when there is none, the song is left out.
//! * **No repeats**: a song is not picked while it is among the station's
//!   latest songs (queued or played), compared by its identity and by its
//!   title and main artist as search merges them. The window holds
//!   [`RECENT`] songs, or all but one of the songs the station has seen when
//!   it has seen fewer, and while it picks, all but one of the songs that
//!   may play now: the liked songs and the songs of every answer it has for
//!   them. So a small library or offline Radio never runs dry, and while
//!   songs it knows have not played, none comes back within the window; at
//!   least one: a song never follows itself, and a few songs take turns, each
//!   back only after all the others.
//! * **The queue**: Radio keeps [`AHEAD`] songs queued after the one playing,
//!   and refills once fewer than [`REFILL_BELOW`] are left ([`refill`]); one
//!   refill at a time, and after a refill that found nothing, none until the
//!   next song starts.
//! * **Calls**: at most [`CALLS`] `similar` calls per refill, each answer kept
//!   for [`ANSWER_KEPT_MS`] (asking for the same seed again uses it). A
//!   source that answers `unsupported` is not asked again by this station;
//!   one that fails (or whose song fails to start) rests:
//!   [`REST_FIRST_MS`] after the first failure, doubling to
//!   [`REST_MAX_MS`]; while it rests, neither its similar songs nor its liked
//!   songs are picked (a downloaded one still plays). A success ends the rest.
//! * **Offline**: only songs that play without the network: the library's,
//!   files, and source songs downloaded to the device. Sources are not
//!   asked.
//!
//! Randomness comes from the station's seed and a counter, so a station is
//! reproducible from its state, and the core and the web pick the same songs
//! from the same answers.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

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
/// One song in this many is one of the liked songs, mixed in.
pub const LIKED_ONE_IN: u32 = 4;
/// Seeds tried for one song before a liked song takes its place.
pub const TRIES: usize = 3;
/// `similar` calls one refill makes at most.
pub const CALLS: usize = 3;
/// Songs asked of a source per `similar` call.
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

/// The distinct songs a station counts (to size the window).
const KNOWN: usize = 2 * RECENT;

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
        format!(
            "{}\u{1f}{}",
            normalize_title(&self.title),
            self.artist.as_deref().map(primary_artist).unwrap_or_default()
        )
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
}

/// One song of a refill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Slot {
    /// One of the liked songs.
    Liked,
    /// A song like one of these seeds (their ids), tried in order; a liked
    /// song when none gives one.
    Similar { seeds: Vec<String> },
}

/// What a refill asks for: the songs to pick, and the seeds whose similar
/// songs the caller fetches first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub slots: Vec<Slot>,
    /// Seeds to answer: from the library for library songs and files, from
    /// the source's `similar` export for a source's songs (at most
    /// [`CALLS`] of those, each asked for [`ASK`] songs).
    pub asks: Vec<Song>,
    /// The picks' random numbers.
    rng: u64,
}

/// Why a seed's similar songs could not be had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Failure {
    /// The source has no similar songs for this account or server
    /// (`unsupported`): not asked again by this station.
    Unsupported,
    /// The call failed (an error, a timeout, a broken limit): the source
    /// rests.
    Failed(String),
}

/// The similar songs of one seed the plan asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The seed's [`Song::id`].
    pub seed: String,
    pub result: Result<Vec<Song>, Failure>,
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
        ) == (
            other.seed,
            other.draws,
            &other.recent,
            &other.known,
            &other.resting,
            &other.silent,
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
            answers: HashMap::new(),
            cap: None,
        }
    }

    /// The first song: a random liked song that may play now. `None` when
    /// there is none (no liked songs, or none that plays offline).
    pub fn start(&mut self, seeds: &[Song], ctx: &Context) -> Option<Song> {
        self.see(seeds);
        let mut rng = self.next_rng();
        let song = self.liked(seeds, &[], ctx, &mut rng)?;
        self.remember(&song);
        Some(song)
    }

    /// What a refill of `need` songs asks for. Draws the slots and the seeds
    /// to try, leaving out sources that may not be asked now (offline,
    /// resting, silent, not suggesting). A liked slot is drawn one time in
    /// [`LIKED_ONE_IN`] while liked songs that may be picked (usable, not
    /// among the latest) outnumber the liked slots drawn; the others are
    /// similar slots. Once [`CALLS`] sources' seeds are
    /// to be asked, later tries take the seeds already asked, the library's
    /// or those whose answer is kept from an earlier refill, which is used
    /// instead of asking again.
    pub fn plan(&mut self, seeds: &[Song], need: usize, ctx: &Context) -> Plan {
        self.see(seeds);
        let mut rng = self.next_rng();
        let askable: Vec<&Song> = seeds.iter().filter(|s| self.askable(s, ctx)).collect();
        // No more liked slots than liked songs that may be picked: past them,
        // a slot asks for similar songs rather than bring a liked one back.
        let mut liked_left = seeds
            .iter()
            .filter(|s| self.usable(s, ctx) && !self.recent(s))
            .count();
        let mut calls = 0;
        let mut asks: Vec<Song> = Vec::new();
        let mut slots = Vec::with_capacity(need);
        for _ in 0..need {
            let liked = rng.random_ratio(1, LIKED_ONE_IN) && liked_left > 0;
            if askable.is_empty() || liked {
                liked_left = liked_left.saturating_sub(1);
                slots.push(Slot::Liked);
                continue;
            }
            let mut tried: Vec<String> = Vec::new();
            for _ in 0..TRIES {
                // Past the calls, only seeds that cost none.
                let free = |s: &&Song| {
                    s.source().is_none()
                        || self.kept(&s.id(), ctx).is_some()
                        || asks.iter().any(|a| a.id() == s.id())
                };
                let pool: Vec<&Song> = if calls < CALLS {
                    askable.clone()
                } else {
                    askable.iter().copied().filter(free).collect()
                };
                if pool.is_empty() {
                    break;
                }
                let seed = pool[rng.random_range(0..pool.len())];
                let id = seed.id();
                if tried.contains(&id) {
                    continue;
                }
                let kept = self.kept(&id, ctx).is_some();
                if !kept && !asks.iter().any(|a| a.id() == id) {
                    if seed.source().is_some() {
                        calls += 1;
                    }
                    asks.push(seed.clone());
                }
                tried.push(id);
            }
            slots.push(if tried.is_empty() {
                Slot::Liked
            } else {
                Slot::Similar { seeds: tried }
            });
        }
        Plan {
            slots,
            asks,
            rng: rng.random(),
        }
    }

    /// The songs of a refill, from the plan and the answers to its asks:
    /// fewer than the plan's slots when the station runs out of songs it may
    /// play. Each song is remembered as queued. Failed answers put their
    /// source to rest, `unsupported` ones silence it.
    pub fn pick(&mut self, plan: Plan, answers: Vec<Answer>, seeds: &[Song], ctx: &Context) -> Vec<Song> {
        let by_id: HashMap<String, &Song> = seeds.iter().map(|s| (s.id(), s)).collect();
        let mut fresh: HashMap<String, Vec<Song>> = HashMap::new();
        // Each source's outcome counts once per refill: failed when any of
        // its calls failed, else answered.
        let mut outcome: BTreeMap<String, bool> = BTreeMap::new();
        for answer in answers {
            let source = by_id
                .get(&answer.seed)
                .and_then(|seed| seed.source())
                .map(str::to_owned);
            match answer.result {
                Ok(songs) => {
                    self.see(&songs);
                    if let Some(source) = source {
                        outcome.entry(source).or_insert(true);
                        self.answers.insert(
                            answer.seed.clone(),
                            Kept {
                                at_ms: ctx.now_ms,
                                songs: songs.clone(),
                            },
                        );
                    }
                    fresh.insert(answer.seed, songs);
                }
                Err(Failure::Unsupported) => {
                    if let Some(source) = source {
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
        // Every answer the station has for the seeds now: this refill's, and
        // those kept from earlier refills, whichever seeds this plan tried. A
        // liked slot with no liked song left takes a song from any of them.
        let mut answered: BTreeMap<String, Vec<Song>> = self
            .answers
            .iter()
            .filter(|(seed, kept)| by_id.contains_key(*seed) && ctx.now_ms - kept.at_ms < ANSWER_KEPT_MS)
            .map(|(seed, kept)| (seed.clone(), kept.songs.clone()))
            .collect();
        answered.extend(fresh);
        // The window never holds every song that may play now (the liked
        // songs and all those answers): with a few of them (a small library,
        // offline) they take turns instead of none coming back, and with
        // many, none comes back while others have not played.
        let mut pool: BTreeSet<String> = BTreeSet::new();
        for song in seeds.iter().chain(answered.values().flatten()) {
            if self.usable(song, ctx) {
                pool.insert(song.key());
            }
        }
        self.cap = Some(pool.len().saturating_sub(1));
        let mut rng = StdRng::seed_from_u64(plan.rng);
        let mut picked: Vec<Song> = Vec::new();
        for slot in plan.slots {
            let mut song = None;
            if let Slot::Similar { seeds: tried } = slot {
                for id in tried {
                    let Some(seed) = by_id.get(&id) else {
                        continue;
                    };
                    let Some(answer) = answered.get(&id) else {
                        continue;
                    };
                    let key = seed.key();
                    let candidates: Vec<&Song> = answer
                        .iter()
                        .filter(|s| s.id() != id && s.key() != key)
                        .filter(|s| self.may_pick(s, &picked, ctx))
                        .collect();
                    if !candidates.is_empty() {
                        song = Some(candidates[rng.random_range(0..candidates.len())].clone());
                        break;
                    }
                }
            }
            if song.is_none() {
                song = self.liked(seeds, &picked, ctx, &mut rng);
            }
            if song.is_none() {
                // No liked song may play now (few of them, all recent): any
                // song the station's answers gave.
                song = self.answered(&answered, &by_id, &picked, ctx, &mut rng);
            }
            if let Some(song) = song {
                self.remember(&song);
                picked.push(song);
            }
        }
        self.cap = None;
        picked
    }

    /// A random song of the answers the station has for its seeds that may
    /// be picked, other than the seeds asked about and their songs by title
    /// and artist; the answers in their seeds' order, so the same answers
    /// pick the same song.
    fn answered(
        &self,
        answered: &BTreeMap<String, Vec<Song>>,
        by_id: &HashMap<String, &Song>,
        picked: &[Song],
        ctx: &Context,
        rng: &mut StdRng,
    ) -> Option<Song> {
        let candidates: Vec<&Song> = answered
            .iter()
            .flat_map(|(id, songs)| {
                let key = by_id.get(id).map(|seed| seed.key()).unwrap_or_default();
                songs.iter().filter(move |s| s.id() != *id && s.key() != key)
            })
            .filter(|s| self.may_pick(s, picked, ctx))
            .collect();
        (!candidates.is_empty()).then(|| candidates[rng.random_range(0..candidates.len())].clone())
    }

    /// A song started playing while Radio was on (one it picked, or one the
    /// person queued): it joins the window.
    pub fn played(&mut self, song: &Song) {
        self.see(std::slice::from_ref(song));
        self.remember(song);
    }

    /// A source failed: its `similar` call, or one of its songs that would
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

    /// Whether a song may play now: online, or it plays without the
    /// network; and its source is not resting (unless it is downloaded).
    pub fn usable(&self, song: &Song, ctx: &Context) -> bool {
        (ctx.online || song.local)
            && (song.local || song.source().is_none_or(|s| !self.resting(s, ctx.now_ms)))
    }

    fn may_pick(&self, song: &Song, picked: &[Song], ctx: &Context) -> bool {
        let (id, key) = (song.id(), song.key());
        self.usable(song, ctx) && !self.recent(song) && !picked.iter().any(|p| p.id() == id || p.key() == key)
    }

    /// A random liked song that may be picked.
    fn liked(&self, seeds: &[Song], picked: &[Song], ctx: &Context, rng: &mut StdRng) -> Option<Song> {
        let candidates: Vec<&Song> = seeds.iter().filter(|s| self.may_pick(s, picked, ctx)).collect();
        (!candidates.is_empty()).then(|| candidates[rng.random_range(0..candidates.len())].clone())
    }

    /// Whether a seed's similar songs may be had now.
    fn askable(&self, seed: &Song, ctx: &Context) -> bool {
        match seed.source() {
            // The library answers offline too.
            None => true,
            Some(source) => {
                ctx.online
                    && ctx.suggest.iter().any(|s| s == source)
                    && !self.silent.contains(source)
                    && !self.resting(source, ctx.now_ms)
            }
        }
    }

    fn kept(&self, seed: &str, ctx: &Context) -> Option<&Kept> {
        self.answers
            .get(seed)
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

    fn next_rng(&mut self) -> StdRng {
        let rng = StdRng::seed_from_u64(mix(self.seed, self.draws));
        self.draws += 1;
        rng
    }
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
