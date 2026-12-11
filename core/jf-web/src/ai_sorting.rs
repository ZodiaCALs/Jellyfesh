//! AI Sorting in Jellyfesh Web (ADR-0030 §10), as the core decides it (`jf-core/src/ai_sorting.rs`
//! and the actor's AI Sorting commands, the reference; `tests/ai_sorting.rs` compares the two):
//!
//! * what grouping by each facet needs first: the plugin, Pro, and for Mood the text model, which
//!   the browser does not have (the plugin's `text` import answers `unavailable`, so its plan says
//!   Mood is unavailable and Style groups by tags only);
//! * the songs of a Jellyfesh playlist or of a source's playlist, at most 10 000;
//! * the text a song is sorted by: its title, artist, album, genre and language tags, and its
//!   lyrics as plain text (`jf_sorting::plain_lyrics`: the file's or the source's, else the ones AI
//!   Lyrics made);
//! * the remembered verdicts (`jf_sorting::VerdictCache`, kept by the page in the browser), keyed
//!   by the song and fingerprinted by that text and the plugin's build;
//! * Singer, the artist consensus and the groups' order (`jf_sorting`);
//! * songs whose source keeps them out of AI (`content_policy.ai_processing = false`, ADR-0035
//!   §5): never sorted, last in Not Sorted, named after their sources;
//! * Sort Playlist and Make a Playlist for Each Group.
//!
//! The page calls the plugin (`sorter.plan`, `sorter.classify`) through its plugin host and reads
//! the songs' lyrics: a grouping asks for them one [`Step`] at a time ([`AiSorting::step`]), in the order the core's
//! grouping thread does them.

use std::collections::HashMap;

use jf_plugin_model::sanitize;
use jf_plugin_model::{
    ContentPolicy, Item, ItemKind, LibraryStorage, SortBasis, SortFacet, SortNeed, SortSong, SortVerdict,
    SorterPlan,
};
use jf_sorting::{Basis, Facet, Keep, Sorted, VerdictCache};
use serde::{Deserialize, Serialize};

use crate::collections::{CollectionError, Collections, LIBRARY, Saved};
use crate::library::Library;

/// Songs one grouping takes at most (the core's).
pub const MAX_SONGS: usize = 10_000;
/// Songs per `sorter.classify` call.
pub const BATCH: usize = 64;

/// Why there is nothing to group with (the core's words).
const NOT_INSTALLED: &str = "AI Sorting is not installed or is turned off";
/// The core's refusal without Pro.
const NEEDS_PRO: &str = "AI Sorting needs Jellyfesh Pro";
/// The plugin's plan has not come yet.
const GETTING_READY: &str = "AI Sorting is getting ready";
/// A facet that needs a text model to be downloaded (the web's `text` import says the same).
const NO_TEXT_MODEL: &str = "on-device text models are not available in Jellyfesh Web";
/// Sort Playlist after the playlist's entries changed (ADR-0030 §6).
const CHANGED: &str = "The playlist changed after it was grouped.";

// ---- the core's shapes (jf-core/src/types.rs) ---------------------------------------------------

/// A source's content policy and its name, as the page passes them (the policy's fields and
/// `name`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SourcePolicy {
    /// The source's name, for Not Sorted.
    #[serde(default)]
    pub name: String,
    #[serde(flatten)]
    pub policy: ContentPolicy,
}

/// What songs are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupBy {
    Language,
    Singer,
    Style,
    Mood,
}

/// Group By's choices, in order.
pub const FACETS: [GroupBy; 4] = [GroupBy::Language, GroupBy::Singer, GroupBy::Style, GroupBy::Mood];

/// What decided a song's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupBasis {
    /// The file's tags.
    Tag,
    /// What the song's source states.
    Source,
    Lyrics,
    Title,
    /// A guess of the text model (shown as a guess).
    Model,
    /// The same singer's other songs.
    Artist,
    /// The song's artist (Singer).
    Metadata,
}

impl From<Basis> for GroupBasis {
    fn from(basis: Basis) -> GroupBasis {
        match basis {
            Basis::Tag => GroupBasis::Tag,
            Basis::Source => GroupBasis::Source,
            Basis::Lyrics => GroupBasis::Lyrics,
            Basis::Title => GroupBasis::Title,
            Basis::Model => GroupBasis::Model,
            Basis::Artist => GroupBasis::Artist,
            Basis::Metadata => GroupBasis::Metadata,
        }
    }
}

/// What grouping by one facet needs first. The core's `Model` (download a text model first) is
/// never needed here: the browser has no text model to download.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AiSortingNeed {
    Nothing,
    /// Jellyfesh Pro is inactive: show the Pro sheet.
    Pro,
    Unavailable {
        reason: String,
    },
}

/// One facet and what it needs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiSortingFacet {
    pub by: GroupBy,
    pub need: AiSortingNeed,
}

/// What is grouped: a Jellyfesh playlist, or a source's playlist (the core's `Collection`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Collection {
    Playlist {
        id: i64,
    },
    Source {
        plugin: String,
        id: String,
        item_kind: ItemKind,
    },
}

/// One song of a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupedSong {
    /// Its position in the collection.
    pub position: u32,
    /// The song as the views list it (the core's `TrackRef`).
    pub song: Saved,
    /// Its playlist entry, for a Jellyfesh playlist.
    pub entry: Option<i64>,
    pub basis: GroupBasis,
    /// 0–1.
    pub confidence: f32,
}

/// One group. The page words `key`: a BCP 47 language (`yue` Cantonese, `zxx` Instrumental, `und`
/// Unknown Language), a style key (`und` Unknown Style), a mood (`calm`, `upbeat`, `sad`,
/// `romantic`, `unclear`, `zxx`, `no-lyrics`), or a singer (empty: Unknown Singer). Singers and
/// tags as written come with `name`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongGroup {
    pub key: String,
    pub name: Option<String>,
    pub songs: Vec<GroupedSong>,
}

/// Where a grouping is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GroupingState {
    /// "Sorting… 42%".
    Running {
        progress: f32,
    },
    Done,
    Failed {
        message: String,
    },
    Cancelled,
}

/// The current grouping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grouping {
    pub id: u64,
    pub collection: Collection,
    pub by: GroupBy,
    pub state: GroupingState,
    /// Offer Sort Playlist (a Jellyfesh playlist, once done).
    pub can_sort_playlist: bool,
    /// Offer Make a Playlist for Each Group (once done).
    pub can_make_playlists: bool,
    /// Largest first, the special groups last; filled when it is done.
    pub groups: Vec<SongGroup>,
}

/// A name the page worded for one group's playlist ("{name} – {group}").
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GroupName {
    pub group: String,
    pub name: String,
}

// ---- the plugin ---------------------------------------------------------------------------------

/// The plugin's plan as the page has it (as `ai_lyrics::PlanState`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanState {
    /// Being asked.
    Asking,
    /// The plugin could not say (the error).
    Failed(String),
    Ready(SorterPlan),
}

/// The AI Sorting plugin the page found: the first enabled plugin that declares `sort_songs`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Sorter {
    pub plugin: String,
    /// Its version, plugin API version and settings (defaults filled in, as the page's plugin
    /// has them), which remembered verdicts are fingerprinted with, as the core fingerprints them.
    pub version: String,
    pub api_version: String,
    pub settings: serde_json::Value,
    pub plan: PlanState,
}

impl Sorter {
    /// What identifies the plugin's build and settings in a verdict's fingerprint.
    fn key(&self) -> String {
        jf_sorting::plugin_key(&self.version, &self.api_version, &self.settings)
    }

    /// Whether the plugin wants the songs' lyrics (yes until its plan says otherwise).
    fn wants_lyrics(&self) -> bool {
        match &self.plan {
            PlanState::Ready(plan) => plan.lyrics,
            _ => true,
        }
    }
}

/// Whether Pro is active: GroupSongs, Sort Playlist and Make a Playlist for Each Group refuse
/// without it, before anything else (as the core's commands do).
pub fn require_pro(pro: bool) -> Result<(), String> {
    if pro { Ok(()) } else { Err(NEEDS_PRO.into()) }
}

/// What grouping by `by` needs first: the plugin, then Pro; Language, Singer and Style nothing
/// more (as in the core); Mood what the plugin's plan says, which in the browser, without a text
/// model, is that it is unavailable.
pub fn need(sorter: Option<&Sorter>, pro: bool, by: GroupBy) -> AiSortingNeed {
    let Some(sorter) = sorter else {
        return AiSortingNeed::Unavailable {
            reason: NOT_INSTALLED.into(),
        };
    };
    if !pro {
        return AiSortingNeed::Pro;
    }
    if by != GroupBy::Mood {
        return AiSortingNeed::Nothing;
    }
    let unavailable = |reason: &str| AiSortingNeed::Unavailable {
        reason: reason.to_owned(),
    };
    match &sorter.plan {
        PlanState::Asking => unavailable(GETTING_READY),
        PlanState::Failed(reason) => unavailable(reason),
        PlanState::Ready(plan) => match plan.facets.iter().find(|f| f.facet == SortFacet::Mood) {
            Some(f) => match &f.need {
                SortNeed::Nothing => AiSortingNeed::Nothing,
                SortNeed::Unavailable(reason) => unavailable(reason),
                SortNeed::Model(_) => unavailable(NO_TEXT_MODEL),
            },
            None => unavailable(NO_TEXT_MODEL),
        },
    }
}

/// Language, Singer, Style and Mood, each with what it needs.
pub fn facets(sorter: Option<&Sorter>, pro: bool) -> Vec<AiSortingFacet> {
    FACETS
        .iter()
        .map(|by| AiSortingFacet {
            by: *by,
            need: need(sorter, pro, *by),
        })
        .collect()
}

// ---- the songs ----------------------------------------------------------------------------------

/// A song to group, as AI Sorting reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct SongInput {
    pub song: Saved,
    /// Its playlist entry (a Jellyfesh playlist's song).
    pub entry: Option<i64>,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// As tagged (a library song's genre).
    pub genres: Vec<String>,
    /// The file's language tag (a library song's).
    pub language: Option<String>,
}

impl SongInput {
    /// A song by the item the views listed (a source's song; a library song whose folder went).
    fn of_item(song: Saved, entry: Option<i64>) -> SongInput {
        SongInput {
            title: song.item.title.clone(),
            artist: song.item.artist.clone(),
            album: song.item.album.clone(),
            genres: Vec::new(),
            language: None,
            song,
            entry,
        }
    }

    fn is_source(&self) -> bool {
        self.song.plugin != LIBRARY
    }
}

/// The songs of the Jellyfesh playlist `id`: a library song as the library has it (its title,
/// artist, album, genre and language tags), a source's song as the playlist keeps it.
pub fn playlist_songs(
    collections: &Collections,
    library: &Library,
    id: i64,
) -> Result<Vec<SongInput>, CollectionError> {
    collections.playlist(id).ok_or(CollectionError::NoPlaylist)?;
    Ok(collections
        .entries(id, 0, MAX_SONGS + 1)
        .into_iter()
        .map(|e| {
            let song = Saved {
                plugin: e.plugin,
                item: e.item,
            };
            let track = (song.plugin == LIBRARY)
                .then(|| library.track(&song.item.id))
                .flatten();
            match track {
                Some(t) => SongInput {
                    title: t.shown_title(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    genres: t.genre.iter().cloned().collect(),
                    language: t.language.clone(),
                    song,
                    entry: Some(e.entry_id),
                },
                None => SongInput::of_item(song, Some(e.entry_id)),
            }
        })
        .collect())
}

/// The songs of a source's collection (its items as the plugin listed them): every song, as the
/// core keeps them.
pub fn source_songs(plugin: &str, items: Vec<Item>) -> Vec<SongInput> {
    items
        .into_iter()
        .filter(|i| i.kind == ItemKind::Track)
        .map(|item| {
            SongInput::of_item(
                Saved {
                    plugin: plugin.to_owned(),
                    item,
                },
                None,
            )
        })
        .collect()
}

/// What identifies a song's verdicts: the source and item, or the library's file (its key stands
/// for the core's path).
fn identity(song: &SongInput) -> String {
    if song.is_source() {
        format!("source\n{}\n{}", song.song.plugin, song.song.item.id)
    } else {
        format!("file\n{}", song.song.item.id)
    }
}

/// Lyrics as the page hands them over (`{doc: {lines: [{text}]}}`, the rest ignored).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LyricsText {
    pub doc: LyricsDoc,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LyricsDoc {
    pub lines: Vec<LyricsLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LyricsLine {
    pub text: String,
}

// ---- a grouping, step by step ---------------------------------------------------------------------

/// What the page does next for the running grouping.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum Step {
    /// Read this song's lyrics: its own (its lyrics file or tags, or its source's `lyrics`) and
    /// those AI Lyrics made; then [`AiSorting::lyrics`].
    Lyrics {
        job: u64,
        index: usize,
        song: Box<Saved>,
    },
    /// Ask the plugin, `sorter.classify(facet, songs)`; then [`AiSorting::classified`], or
    /// [`AiSorting::failed`] with the call's error.
    Classify {
        job: u64,
        facet: SortFacet,
        songs: Vec<SortSong>,
    },
    /// Nothing: no grouping runs.
    Idle,
}

/// A song the plugin is asked about.
#[derive(Debug, Clone)]
struct Pending {
    index: usize,
    song: SortSong,
    identity: String,
    fingerprint: String,
    keep: Keep,
    ttl: Option<u64>,
}

/// One grouping's work.
#[derive(Debug)]
struct Run {
    job: u64,
    by: GroupBy,
    plugin: String,
    key: String,
    wants_lyrics: bool,
    songs: Vec<SongInput>,
    /// The content policies of the songs' sources, by plugin.
    policies: HashMap<String, SourcePolicy>,
    /// Sort Playlist and Make a Playlist for Each Group, once done.
    flags: (bool, bool),
    /// When it started, in seconds since the epoch.
    stamp: u64,
    /// The next song to gather.
    next: usize,
    sorted: Vec<Sorted<usize>>,
    pending: Vec<Pending>,
    /// Batches of `pending` answered.
    batches: usize,
    /// What the page was asked and has not answered.
    asked: Option<Step>,
}

impl Run {
    fn facet(&self) -> (Facet, SortFacet) {
        match self.by {
            GroupBy::Language => (Facet::Language, SortFacet::Language),
            GroupBy::Style => (Facet::Style, SortFacet::Style),
            _ => (Facet::Mood, SortFacet::Mood),
        }
    }

    /// Whether song `i`'s lyrics are read: Style reads them only for songs without a genre.
    fn wants(&self, i: usize) -> bool {
        self.wants_lyrics && (self.by != GroupBy::Style || self.songs[i].genres.is_empty())
    }

    /// Where a song's verdict may be kept: in memory only for a source that keeps nothing (or
    /// one not installed), until its metadata expires for the others; a library song's for good.
    fn keep(&self, song: &SongInput) -> (Keep, Option<u64>) {
        if !song.is_source() {
            return (Keep::Disk, None);
        }
        match self.policies.get(&song.song.plugin).map(|p| &p.policy) {
            Some(p) if p.library_storage == LibraryStorage::None => (Keep::Memory, None),
            Some(p) => (Keep::Disk, p.metadata_ttl_secs),
            None => (Keep::Memory, None),
        }
    }

    /// The name of song `i`'s source when its terms keep its songs out of AI (as the core: a
    /// source not installed says nothing).
    fn kept_out(&self, i: usize) -> Option<&str> {
        let song = &self.songs[i];
        if !song.is_source() {
            return None;
        }
        let source = self.policies.get(&song.song.plugin)?;
        (!source.policy.ai_processing).then(|| {
            let name = source.name.trim();
            if name.is_empty() {
                song.song.plugin.as_str()
            } else {
                name
            }
        })
    }

    /// Song `i`, with its lyrics as plain text: a remembered verdict, or one to ask for.
    fn gather(&mut self, i: usize, lyrics: Option<String>, cache: &VerdictCache) {
        let (facet, _) = self.facet();
        let song = &self.songs[i];
        let language = if self.by == GroupBy::Language {
            song.language.clone()
        } else {
            None
        };
        let identity = identity(song);
        // As the core fingerprints verdicts, with no text model: the browser has none.
        let fingerprint = jf_sorting::verdict_fingerprint(
            facet,
            &self.plugin,
            &self.key,
            None,
            &jf_sorting::SongText {
                title: &song.title,
                artist: song.artist.as_deref().unwrap_or(""),
                album: song.album.as_deref().unwrap_or(""),
                genres: &song.genres,
                language: language.as_deref().unwrap_or(""),
                lyrics: lyrics.as_deref().unwrap_or(""),
            },
        );
        let singer = jf_sorting::singer(song.artist.as_deref());
        match cache.get(&identity, facet, &fingerprint, self.stamp) {
            Some((group, basis, confidence)) => self.sorted.push(Sorted {
                position: i,
                item: i,
                singer,
                group,
                basis,
                confidence,
            }),
            None => {
                let (keep, ttl) = self.keep(song);
                let song = SortSong {
                    key: i as u32,
                    title: song.title.clone(),
                    artist: song.artist.clone(),
                    album: song.album.clone(),
                    genres: song.genres.clone(),
                    language,
                    lyrics,
                };
                self.pending.push(Pending {
                    index: i,
                    song,
                    identity,
                    fingerprint,
                    keep,
                    ttl,
                });
            }
        }
        self.next = i + 1;
    }

    /// Progress after gathering song `i`, at every eighth song as the core reports it.
    fn gathered_progress(&self, i: usize) -> Option<f32> {
        let total = self.songs.len().max(1) as f32;
        i.is_multiple_of(8).then(|| 0.5 * (i + 1) as f32 / total)
    }

    /// The groups: Singer from the artists, the others from the verdicts with the artist
    /// consensus; names for singers and tags as written; Not Sorted last.
    fn groups(&mut self) -> Vec<SongGroup> {
        let mut names = HashMap::new();
        if self.by == GroupBy::Singer {
            names = jf_sorting::singer_names(
                (0..self.songs.len())
                    .filter(|i| self.kept_out(*i).is_none())
                    .filter_map(|i| self.songs[i].artist.as_deref()),
            );
            self.sorted = self
                .songs
                .iter()
                .enumerate()
                .filter(|(i, _)| self.kept_out(*i).is_none())
                .map(|(i, s)| Sorted {
                    position: i,
                    item: i,
                    singer: jf_sorting::singer(s.artist.as_deref()),
                    group: jf_sorting::singer(s.artist.as_deref()),
                    basis: Basis::Metadata,
                    confidence: 1.0,
                })
                .collect();
        } else {
            jf_sorting::consensus(self.facet().0, &mut self.sorted);
        }
        for s in &self.sorted {
            if let Some(tag) = s.group.strip_prefix("tag:") {
                names.insert(s.group.clone(), tag.to_owned());
            }
        }
        // Not Sorted, named after its sources in the collection's order.
        let mut services: Vec<String> = Vec::new();
        for i in 0..self.songs.len() {
            let Some(name) = self.kept_out(i).map(str::to_owned) else {
                continue;
            };
            if !services.contains(&name) {
                services.push(name);
            }
            self.sorted.push(Sorted {
                position: i,
                item: i,
                singer: jf_sorting::singer(self.songs[i].artist.as_deref()),
                group: jf_sorting::NOT_SORTED.to_owned(),
                basis: Basis::Source,
                confidence: 1.0,
            });
        }
        if !services.is_empty() {
            names.insert(jf_sorting::NOT_SORTED.to_owned(), services.join(", "));
        }
        jf_sorting::group(std::mem::take(&mut self.sorted), &names)
            .into_iter()
            .map(|g| SongGroup {
                key: g.key,
                name: g.name,
                songs: g
                    .songs
                    .into_iter()
                    .map(|s| GroupedSong {
                        position: s.position as u32,
                        song: self.songs[s.item].song.clone(),
                        entry: self.songs[s.item].entry,
                        basis: s.basis.into(),
                        confidence: s.confidence,
                    })
                    .collect(),
            })
            .collect()
    }
}

/// AI Sorting's state in the page: the remembered verdicts, the current grouping and the work of
/// the running one.
#[derive(Debug, Default)]
pub struct AiSorting {
    cache: VerdictCache,
    /// The verdicts changed since the page last kept them.
    dirty: bool,
    grouping: Option<Grouping>,
    run: Option<Run>,
    last_job: u64,
}

impl AiSorting {
    pub fn new() -> AiSorting {
        AiSorting::default()
    }

    /// With the verdicts the page kept ([`AiSorting::take_cache`]).
    pub fn with_cache(json: &[u8]) -> AiSorting {
        AiSorting {
            cache: VerdictCache::from_json(json),
            ..AiSorting::default()
        }
    }

    /// The verdicts to keep (not the memory-only ones), when they changed since the last call.
    pub fn take_cache(&mut self) -> Option<Vec<u8>> {
        std::mem::take(&mut self.dirty).then(|| self.cache.to_json())
    }

    /// How many verdicts are remembered.
    pub fn remembered(&self) -> usize {
        self.cache.len()
    }

    /// Clear Sorting Results: forgets every verdict (a running grouping goes on).
    pub fn clear_results(&mut self) {
        // No file: nothing on disk to fail.
        let _ = self.cache.clear();
        self.dirty = true;
    }

    /// The current grouping.
    pub fn grouping(&self) -> Option<&Grouping> {
        self.grouping.as_ref()
    }

    /// Whether a grouping runs.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// GroupSongs: starts grouping `songs` of `collection` by `by`, cancelling a running grouping;
    /// returns the grouping's id. `policies` are the content policies and names of the songs'
    /// sources; `now` is in seconds since the epoch.
    #[allow(clippy::too_many_arguments, reason = "one grouping's parts")]
    pub fn start(
        &mut self,
        collection: Collection,
        by: GroupBy,
        songs: Vec<SongInput>,
        sorter: Option<&Sorter>,
        pro: bool,
        policies: HashMap<String, SourcePolicy>,
        now: u64,
    ) -> Result<u64, String> {
        require_pro(pro)?;
        let sorter = match (need(sorter, pro, by), sorter) {
            (AiSortingNeed::Nothing, Some(sorter)) => sorter,
            (AiSortingNeed::Pro, _) => return Err(NEEDS_PRO.into()),
            (AiSortingNeed::Unavailable { reason }, _) => {
                return Err(format!("AI Sorting is unavailable: {reason}"));
            }
            (AiSortingNeed::Nothing, None) => {
                return Err(format!("AI Sorting is unavailable: {NOT_INSTALLED}"));
            }
        };
        if songs.len() > MAX_SONGS {
            return Err(format!("at most {MAX_SONGS} songs can be sorted at once"));
        }
        self.cancel();
        self.last_job += 1;
        let job = self.last_job;
        let flags = match collection {
            Collection::Playlist { .. } => (true, true),
            // Jellyfesh Web has no remote sources, whose songs no playlist takes.
            Collection::Source { .. } => (false, true),
        };
        self.grouping = Some(Grouping {
            id: job,
            collection,
            by,
            state: GroupingState::Running { progress: 0.0 },
            can_sort_playlist: false,
            can_make_playlists: false,
            groups: Vec::new(),
        });
        self.run = Some(Run {
            job,
            by,
            plugin: sorter.plugin.clone(),
            key: sorter.key(),
            wants_lyrics: sorter.wants_lyrics(),
            songs,
            policies,
            flags,
            stamp: now,
            next: 0,
            sorted: Vec::new(),
            pending: Vec::new(),
            batches: 0,
            asked: None,
        });
        Ok(job)
    }

    /// What the page does next for the running grouping. Songs whose lyrics are not needed are
    /// gathered on the way; asked again before an answer, it asks the same.
    pub fn step(&mut self) -> Step {
        loop {
            let Some(run) = self.run.as_mut() else {
                return Step::Idle;
            };
            if let Some(asked) = &run.asked {
                return asked.clone();
            }
            if run.by == GroupBy::Singer {
                let groups = run.groups();
                self.finish(Ok(groups));
                continue;
            }
            if run.next < run.songs.len() {
                let i = run.next;
                if run.kept_out(i).is_some() {
                    // Nothing of it is read or asked about: Not Sorted.
                    run.next = i + 1;
                    continue;
                }
                if run.wants(i) {
                    let step = Step::Lyrics {
                        job: run.job,
                        index: i,
                        song: Box::new(run.songs[i].song.clone()),
                    };
                    run.asked = Some(step.clone());
                    return step;
                }
                run.gather(i, None, &self.cache);
                if let Some(progress) = run.gathered_progress(i) {
                    self.progress(progress);
                }
                continue;
            }
            let from = run.batches * BATCH;
            if from < run.pending.len() {
                let to = (from + BATCH).min(run.pending.len());
                let songs = run.pending[from..to].iter().map(|p| p.song.clone()).collect();
                match sanitize::sort_songs(songs) {
                    Ok(songs) => {
                        let step = Step::Classify {
                            job: run.job,
                            facet: run.facet().1,
                            songs,
                        };
                        run.asked = Some(step.clone());
                        return step;
                    }
                    Err(error) => {
                        self.finish(Err(error.to_string()));
                        continue;
                    }
                }
            }
            let groups = run.groups();
            self.finish(Ok(groups));
        }
    }

    /// The lyrics read for song `index` of grouping `job` (each `None` when it has none): its
    /// own, else the ones AI Lyrics made. An answer to anything else is ignored.
    pub fn lyrics(&mut self, job: u64, index: usize, own: Option<LyricsText>, made: Option<LyricsText>) {
        let Some(run) = self.run.as_mut() else { return };
        if !matches!(&run.asked, Some(Step::Lyrics { job: j, index: i, .. }) if *j == job && *i == index) {
            return;
        }
        run.asked = None;
        let lyrics = own
            .or(made)
            .and_then(|l| jf_sorting::plain_lyrics(l.doc.lines.iter().map(|line| line.text.as_str())));
        run.gather(index, lyrics, &self.cache);
        if let Some(progress) = run.gathered_progress(index) {
            self.progress(progress);
        }
    }

    /// The plugin's verdicts for the batch grouping `job` asked about; checked against the songs
    /// sent. An answer to anything else is ignored.
    pub fn classified(&mut self, job: u64, verdicts: Vec<SortVerdict>) {
        let Some(run) = self.run.as_mut() else { return };
        let Some(Step::Classify {
            job: asked, songs, ..
        }) = &run.asked
        else {
            return;
        };
        if *asked != job {
            return;
        }
        let verdicts = match sanitize::verdicts(verdicts, songs) {
            Ok(verdicts) => verdicts,
            Err(error) => {
                self.finish(Err(error.to_string()));
                return;
            }
        };
        run.asked = None;
        let (facet, _) = run.facet();
        let from = run.batches * BATCH;
        let batch = &run.pending[from..(from + verdicts.len()).min(run.pending.len())];
        for (p, v) in batch.iter().zip(verdicts) {
            let basis = match v.basis {
                SortBasis::Stated if run.songs[p.index].is_source() => Basis::Source,
                SortBasis::Stated => Basis::Tag,
                SortBasis::Lyrics => Basis::Lyrics,
                SortBasis::Title => Basis::Title,
                SortBasis::Model => Basis::Model,
            };
            self.cache.put(
                &p.identity,
                facet,
                &p.fingerprint,
                (&v.group, basis, v.confidence),
                p.keep,
                p.ttl,
                run.stamp,
            );
            run.sorted.push(Sorted {
                position: p.index,
                item: p.index,
                singer: jf_sorting::singer(run.songs[p.index].artist.as_deref()),
                group: v.group,
                basis,
                confidence: v.confidence,
            });
        }
        self.dirty = true;
        run.batches += 1;
        let asked = run.pending.len().max(1) as f32;
        let progress = 0.5 + 0.5 * (run.batches * BATCH) as f32 / asked;
        self.progress(progress);
    }

    /// The plugin's `sorter.classify` call for grouping `job` failed: the grouping fails with
    /// `message`.
    pub fn failed(&mut self, job: u64, message: &str) {
        if self.run.as_ref().is_some_and(|r| r.job == job) {
            self.finish(Err(message.to_owned()));
        }
    }

    /// CancelGrouping: stops the running grouping. The verdicts it got stay remembered.
    pub fn cancel(&mut self) {
        if let Some(run) = self.run.take() {
            self.set_state(run.job, GroupingState::Cancelled);
        }
    }

    fn progress(&mut self, progress: f32) {
        if let Some(job) = self.run.as_ref().map(|r| r.job) {
            self.set_state(
                job,
                GroupingState::Running {
                    progress: progress.clamp(0.0, 1.0),
                },
            );
        }
    }

    fn set_state(&mut self, job: u64, state: GroupingState) {
        if let Some(g) = self.grouping.as_mut().filter(|g| g.id == job) {
            g.state = state;
        }
    }

    /// The running grouping ended.
    fn finish(&mut self, result: Result<Vec<SongGroup>, String>) {
        let Some(run) = self.run.take() else { return };
        if let Some(g) = self.grouping.as_mut().filter(|g| g.id == run.job) {
            match result {
                Ok(groups) => {
                    g.groups = groups;
                    g.state = GroupingState::Done;
                    (g.can_sort_playlist, g.can_make_playlists) = run.flags;
                }
                Err(message) => g.state = GroupingState::Failed { message },
            }
        }
    }

    /// The finished grouping, for Sort Playlist and Make a Playlist for Each Group.
    fn finished(&self) -> Result<&Grouping, String> {
        self.grouping
            .as_ref()
            .filter(|g| g.state == GroupingState::Done)
            .ok_or_else(|| "there is no finished grouping".into())
    }

    /// Sort Playlist: the playlist's entries in the finished grouping's order, at once.
    pub fn sort_playlist(
        &self,
        collections: &mut Collections,
        id: i64,
        pro: bool,
        now_ms: i64,
    ) -> Result<(), String> {
        require_pro(pro)?;
        let grouping = self.finished()?;
        if grouping.collection != (Collection::Playlist { id }) || !grouping.can_sort_playlist {
            return Err("the finished grouping is not of this playlist".into());
        }
        let order: Vec<i64> = grouping
            .groups
            .iter()
            .flat_map(|g| g.songs.iter().filter_map(|s| s.entry))
            .collect();
        collections
            .reorder_playlist(id, &order, now_ms)
            .map_err(|e| match e {
                CollectionError::Changed => CHANGED.to_owned(),
                other => other.to_string(),
            })
    }

    /// Make a Playlist for Each Group, with the names the page worded: one Jellyfesh playlist per
    /// group, in group order, its songs in the collection's order; the new playlists' ids.
    pub fn make_playlists(
        &self,
        collections: &mut Collections,
        names: &[GroupName],
        pro: bool,
        now_ms: i64,
    ) -> Result<Vec<i64>, String> {
        require_pro(pro)?;
        let grouping = self.finished()?;
        if !grouping.can_make_playlists {
            return Err("these songs cannot be added to playlists".into());
        }
        let named: HashMap<&str, &str> = names
            .iter()
            .map(|n| (n.group.as_str(), n.name.as_str()))
            .collect();
        let mut planned = Vec::new();
        for group in &grouping.groups {
            let name = named
                .get(group.key.as_str())
                .map(|n| n.trim())
                .filter(|n| !n.is_empty())
                .ok_or_else(|| format!("no name for the group {:?}", group.key))?;
            planned.push((
                name,
                group.songs.iter().map(|s| s.song.clone()).collect::<Vec<_>>(),
            ));
        }
        let mut made = Vec::new();
        for (name, songs) in planned {
            let id = collections
                .create_playlist(name, now_ms)
                .map_err(|e| e.to_string())?;
            if !songs.is_empty() {
                collections
                    .add_to_playlist(id, songs, None, now_ms)
                    .map_err(|e| e.to_string())?;
            }
            made.push(id);
        }
        Ok(made)
    }

    /// The facet of the grouping kept for `collection`, which its sheet shows again.
    pub fn kept_by(&self, collection: &Collection) -> Option<GroupBy> {
        self.grouping
            .as_ref()
            .filter(|g| &g.collection == collection)
            .map(|g| g.by)
    }

    /// Where the sheet of `collection` is, with `by` chosen (the Linux app's
    /// `logic::aisorting::step`).
    pub fn sheet(
        &self,
        collection: &Collection,
        by: Option<GroupBy>,
        sorter: Option<&Sorter>,
        pro: bool,
    ) -> SheetStep {
        let Some(by) = by else {
            return SheetStep::Choose;
        };
        match need(sorter, pro, by) {
            AiSortingNeed::Pro => return SheetStep::Pro,
            AiSortingNeed::Unavailable { reason } => return SheetStep::Unavailable { reason },
            AiSortingNeed::Nothing => {}
        }
        let Some(grouping) = self
            .grouping
            .as_ref()
            .filter(|g| &g.collection == collection && g.by == by)
        else {
            return SheetStep::Starting;
        };
        match &grouping.state {
            GroupingState::Running { progress } => SheetStep::Running {
                percent: percent(*progress),
            },
            GroupingState::Failed { message } => SheetStep::Failed {
                message: message.clone(),
            },
            GroupingState::Cancelled => SheetStep::Cancelled,
            GroupingState::Done => SheetStep::Done {
                groups: grouping
                    .groups
                    .iter()
                    .map(|g| GroupView {
                        key: g.key.clone(),
                        word: group_word(by, g),
                        songs: g.songs.len(),
                        guessed: g.songs.iter().any(|s| s.basis == GroupBasis::Model),
                    })
                    .collect(),
                can_sort_playlist: grouping.can_sort_playlist
                    && matches!(collection, Collection::Playlist { .. }),
                can_make_playlists: grouping.can_make_playlists && !grouping.groups.is_empty(),
            },
        }
    }
}

// ---- the sheet ----------------------------------------------------------------------------------

/// Where the sheet is, for the facet chosen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum SheetStep {
    /// No facet chosen yet.
    Choose,
    /// Jellyfesh Pro is inactive: the Pro sheet.
    Pro,
    /// The facet cannot be grouped by here: the reason.
    Unavailable { reason: String },
    /// Asked to group; the grouping has not started yet.
    Starting,
    /// "Sorting… 42%" and Cancel.
    Running { percent: u32 },
    /// "Couldn't sort: {message}" and Try Again.
    Failed { message: String },
    /// Cancelled: choosing a facet again starts again.
    Cancelled,
    /// The groups, then Sort Playlist and Make a Playlist for Each Group where offered.
    Done {
        groups: Vec<GroupView>,
        can_sort_playlist: bool,
        can_make_playlists: bool,
    },
}

/// A group as the sheet lists it: its name and number of songs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupView {
    pub key: String,
    pub word: GroupWord,
    pub songs: usize,
    /// The text model placed some of its songs ("Guessed").
    pub guessed: bool,
}

/// A style the page words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleWord {
    Pop,
    Rock,
    Metal,
    HipHop,
    #[serde(rename = "rnb")]
    RnB,
    Electronic,
    Jazz,
    Blues,
    Classical,
    Folk,
    Country,
    Latin,
    Reggae,
    Soundtrack,
    World,
    EasyListening,
}

/// A mood the page words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MoodWord {
    Calm,
    Upbeat,
    Sad,
    Romantic,
    Unclear,
    NoLyrics,
}

/// What a group is called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum GroupWord {
    Cantonese,
    Instrumental,
    UnknownLanguage,
    /// A language by its BCP 47 tag, named as the platform names it.
    Language {
        tag: String,
    },
    UnknownSinger,
    UnknownStyle,
    Style {
        style: StyleWord,
    },
    Mood {
        mood: MoodWord,
    },
    /// A singer, a tag as written, or a key the page does not know, as written.
    Name {
        name: String,
    },
    /// Songs whose sources (`name`, their names) keep them out of AI: "Not Sorted", and "{name}
    /// doesn't allow its songs to be used with AI."
    NotSorted {
        name: String,
    },
}

/// A group's name as written: the plugin's or the core's, or its key without `prefix`.
fn written(group: &SongGroup, prefix: &str) -> String {
    group
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            let key = group.key.trim();
            key.strip_prefix(prefix).unwrap_or(key)
        })
        .to_owned()
}

/// The word for a group of songs grouped by `by`.
pub fn group_word(by: GroupBy, group: &SongGroup) -> GroupWord {
    let key = group.key.trim();
    if key == jf_sorting::NOT_SORTED {
        return GroupWord::NotSorted {
            name: written(group, ""),
        };
    }
    match by {
        GroupBy::Language => match key {
            "yue" => GroupWord::Cantonese,
            "zxx" => GroupWord::Instrumental,
            "und" | "" => GroupWord::UnknownLanguage,
            _ => GroupWord::Language { tag: key.to_owned() },
        },
        GroupBy::Singer if key.is_empty() => GroupWord::UnknownSinger,
        GroupBy::Singer => GroupWord::Name {
            name: written(group, ""),
        },
        GroupBy::Style => {
            let style = match key {
                "pop" => StyleWord::Pop,
                "rock" => StyleWord::Rock,
                "metal" => StyleWord::Metal,
                "hip-hop" => StyleWord::HipHop,
                "rnb" => StyleWord::RnB,
                "electronic" => StyleWord::Electronic,
                "jazz" => StyleWord::Jazz,
                "blues" => StyleWord::Blues,
                "classical" => StyleWord::Classical,
                "folk" => StyleWord::Folk,
                "country" => StyleWord::Country,
                "latin" => StyleWord::Latin,
                "reggae" => StyleWord::Reggae,
                "soundtrack" => StyleWord::Soundtrack,
                "world" => StyleWord::World,
                "easy-listening" => StyleWord::EasyListening,
                "und" | "" => return GroupWord::UnknownStyle,
                _ => {
                    return GroupWord::Name {
                        name: written(group, "tag:"),
                    };
                }
            };
            GroupWord::Style { style }
        }
        GroupBy::Mood => {
            let mood = match key {
                "calm" => MoodWord::Calm,
                "upbeat" => MoodWord::Upbeat,
                "sad" => MoodWord::Sad,
                "romantic" => MoodWord::Romantic,
                "unclear" => MoodWord::Unclear,
                "no-lyrics" => MoodWord::NoLyrics,
                "zxx" => return GroupWord::Instrumental,
                _ => {
                    return GroupWord::Name {
                        name: written(group, ""),
                    };
                }
            };
            GroupWord::Mood { mood }
        }
    }
}

/// A fraction as a whole percent, 0 to 100.
pub fn percent(fraction: f32) -> u32 {
    if fraction.is_nan() {
        return 0;
    }
    (fraction.clamp(0.0, 1.0) * 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_plugin_model::SortFacetPlan;

    fn item(id: &str, title: &str, artist: Option<&str>) -> Item {
        Item {
            id: id.into(),
            kind: ItemKind::Track,
            title: title.into(),
            artist: artist.map(Into::into),
            album: None,
            album_id: None,
            artist_id: None,
            duration_ms: Some(180_000),
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: None,
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        }
    }

    fn plan(mood: SortNeed, lyrics: bool) -> SorterPlan {
        SorterPlan {
            engine: "AI Sorting".into(),
            facets: vec![
                SortFacetPlan {
                    facet: SortFacet::Language,
                    need: SortNeed::Nothing,
                },
                SortFacetPlan {
                    facet: SortFacet::Style,
                    need: SortNeed::Nothing,
                },
                SortFacetPlan {
                    facet: SortFacet::Mood,
                    need: mood,
                },
            ],
            lyrics,
        }
    }

    /// The plugin as the browser has it: Mood unavailable without a text model.
    fn sorter() -> Sorter {
        Sorter {
            plugin: "org.jellyfesh.ai-sorting".into(),
            version: "0.0.10".into(),
            api_version: "1.4".into(),
            settings: serde_json::json!({ "cantonese": true, "use_lyrics": true }),
            plan: PlanState::Ready(plan(
                SortNeed::Unavailable("there is no text model on this device".into()),
                true,
            )),
        }
    }

    fn source(plugin: &str, id: &str, title: &str, artist: Option<&str>) -> SongInput {
        SongInput::of_item(
            Saved {
                plugin: plugin.into(),
                item: item(id, title, artist),
            },
            None,
        )
    }

    const SOURCE: Collection = Collection::Playlist { id: 1 };

    fn verdict(key: u32, group: &str, basis: SortBasis, confidence: f32) -> SortVerdict {
        SortVerdict {
            key,
            group: group.into(),
            basis,
            confidence,
        }
    }

    #[test]
    fn needs_follow_the_plugin_pro_and_the_plan() {
        let s = sorter();
        assert_eq!(
            need(None, true, GroupBy::Language),
            AiSortingNeed::Unavailable {
                reason: "AI Sorting is not installed or is turned off".into()
            }
        );
        assert_eq!(need(Some(&s), false, GroupBy::Singer), AiSortingNeed::Pro);
        for by in [GroupBy::Language, GroupBy::Singer, GroupBy::Style] {
            assert_eq!(need(Some(&s), true, by), AiSortingNeed::Nothing, "{by:?}");
        }
        // Mood: the plan's reason; a model to download is not offered in the browser.
        assert_eq!(
            need(Some(&s), true, GroupBy::Mood),
            AiSortingNeed::Unavailable {
                reason: "there is no text model on this device".into()
            }
        );
        let with = |plan| Sorter { plan, ..sorter() };
        assert_eq!(
            need(
                Some(&with(PlanState::Ready(plan(
                    SortNeed::Model("granite".into()),
                    true
                )))),
                true,
                GroupBy::Mood
            ),
            AiSortingNeed::Unavailable {
                reason: "on-device text models are not available in Jellyfesh Web".into()
            }
        );
        assert_eq!(
            need(
                Some(&with(PlanState::Ready(plan(SortNeed::Nothing, true)))),
                true,
                GroupBy::Mood
            ),
            AiSortingNeed::Nothing
        );
        assert_eq!(
            need(Some(&with(PlanState::Asking)), true, GroupBy::Mood),
            AiSortingNeed::Unavailable {
                reason: "AI Sorting is getting ready".into()
            }
        );
        assert_eq!(
            need(
                Some(&with(PlanState::Failed("no answer".into()))),
                true,
                GroupBy::Mood
            ),
            AiSortingNeed::Unavailable {
                reason: "no answer".into()
            }
        );
        let listed: Vec<GroupBy> = facets(Some(&s), true).iter().map(|f| f.by).collect();
        assert_eq!(listed, FACETS);
    }

    #[test]
    fn refusals_are_the_cores() {
        let mut sorting = AiSorting::new();
        let s = sorter();
        let start = |sorting: &mut AiSorting, sorter: Option<&Sorter>, pro, by, songs| {
            sorting.start(SOURCE, by, songs, sorter, pro, HashMap::new(), 0)
        };
        assert_eq!(
            start(&mut sorting, Some(&s), false, GroupBy::Singer, Vec::new()),
            Err("AI Sorting needs Jellyfesh Pro".into())
        );
        assert_eq!(
            start(&mut sorting, None, true, GroupBy::Language, Vec::new()),
            Err("AI Sorting is unavailable: AI Sorting is not installed or is turned off".into())
        );
        assert_eq!(
            start(&mut sorting, Some(&s), true, GroupBy::Mood, Vec::new()),
            Err("AI Sorting is unavailable: there is no text model on this device".into())
        );
        let many = vec![source("p", "1", "A", None); MAX_SONGS + 1];
        assert_eq!(
            start(&mut sorting, Some(&s), true, GroupBy::Singer, many),
            Err("at most 10000 songs can be sorted at once".into())
        );
        assert!(sorting.grouping().is_none(), "nothing started");
        let mut c = Collections::new();
        assert_eq!(
            sorting.sort_playlist(&mut c, 1, true, 0),
            Err("there is no finished grouping".into())
        );
        assert_eq!(
            sorting.make_playlists(&mut c, &[], false, 0),
            Err("AI Sorting needs Jellyfesh Pro".into())
        );
    }

    #[test]
    fn singers_group_at_once_with_their_names() {
        let mut sorting = AiSorting::new();
        let songs = vec![
            source("p", "1", "One", Some("Lin Yue")),
            source("p", "2", "Two", None),
            source("p", "3", "Three", Some("LIN YUE feat. Bo")),
            source("p", "4", "Four", Some("Bo")),
            source("p", "5", "Five", Some("Lin Yue")),
        ];
        let id = sorting
            .start(
                SOURCE,
                GroupBy::Singer,
                songs,
                Some(&sorter()),
                true,
                HashMap::new(),
                0,
            )
            .unwrap();
        assert_eq!(sorting.step(), Step::Idle, "nothing to ask");
        let g = sorting.grouping().unwrap();
        assert_eq!((g.id, &g.state), (id, &GroupingState::Done));
        let groups: Vec<(&str, Option<&str>, Vec<u32>)> = g
            .groups
            .iter()
            .map(|g| {
                (
                    g.key.as_str(),
                    g.name.as_deref(),
                    g.songs.iter().map(|s| s.position).collect(),
                )
            })
            .collect();
        // The spelling most of the singer's songs use.
        assert_eq!(groups[0].1, Some("Lin Yue"));
        assert_eq!(groups[0].2, [0, 2, 4]);
        assert_eq!((groups[1].1, &groups[1].2[..]), (Some("Bo"), &[3][..]));
        assert_eq!(groups.last().unwrap().0, "", "Unknown Singer last");
        assert!(
            g.groups
                .iter()
                .flat_map(|g| &g.songs)
                .all(|s| s.basis == GroupBasis::Metadata && s.confidence == 1.0)
        );
        assert_eq!(sorting.take_cache(), None, "Singer is never remembered");
    }

    #[test]
    fn songs_kept_out_of_ai_are_never_read_or_asked_about_and_come_last() {
        let kept_out = |name: &str| SourcePolicy {
            name: name.into(),
            policy: ContentPolicy {
                ai_processing: false,
                ..ContentPolicy::default()
            },
        };
        let policies = HashMap::from([
            ("p".to_owned(), SourcePolicy::default()),
            ("s".to_owned(), kept_out("Spotify")),
            ("q".to_owned(), kept_out(" ")),
        ]);
        let songs = vec![
            source("s", "1", "Kept", Some("Lin Yue")),
            source("p", "2", "Asked", Some("Lin Yue")),
            source("q", "3", "Also Kept", None),
            source("s", "4", "Kept Too", Some("Bo")),
        ];
        let mut sorting = AiSorting::new();
        sorting
            .start(
                SOURCE,
                GroupBy::Language,
                songs.clone(),
                Some(&sorter()),
                true,
                policies.clone(),
                100,
            )
            .unwrap();
        let mut asked = Vec::new();
        drive(
            &mut sorting,
            |i| {
                assert_eq!(i, 1, "only the other source's lyrics are read");
                None
            },
            |_, songs| {
                asked.extend(songs.iter().map(|s| s.title.clone()));
                songs
                    .iter()
                    .map(|s| verdict(s.key, "ja", SortBasis::Title, 0.9))
                    .collect()
            },
        );
        assert_eq!(asked, ["Asked"]);
        let g = sorting.grouping().unwrap();
        assert_eq!(g.state, GroupingState::Done);
        let keys: Vec<&str> = g.groups.iter().map(|g| g.key.as_str()).collect();
        assert_eq!(keys, ["ja", jf_sorting::NOT_SORTED]);
        let last = &g.groups[1];
        assert_eq!(last.name.as_deref(), Some("Spotify, q"), "its sources, in order");
        assert_eq!(
            last.songs.iter().map(|s| s.position).collect::<Vec<_>>(),
            [0, 2, 3]
        );
        assert!(last.songs.iter().all(|s| s.basis == GroupBasis::Source));
        assert_eq!(
            group_word(GroupBy::Language, last),
            GroupWord::NotSorted {
                name: "Spotify, q".into()
            }
        );
        assert_eq!(sorting.remembered(), 1, "nothing of theirs is remembered");

        // Singer too, and their artists name no group.
        let mut sorting = AiSorting::new();
        sorting
            .start(SOURCE, GroupBy::Singer, songs, Some(&sorter()), true, policies, 0)
            .unwrap();
        assert_eq!(sorting.step(), Step::Idle);
        let g = sorting.grouping().unwrap();
        let groups: Vec<(&str, Option<&str>)> = g
            .groups
            .iter()
            .map(|g| (g.key.as_str(), g.name.as_deref()))
            .collect();
        let lin = jf_sorting::singer(Some("Lin Yue"));
        assert_eq!(
            groups,
            [
                (lin.as_str(), Some("Lin Yue")),
                (jf_sorting::NOT_SORTED, Some("Spotify, q"))
            ]
        );
        assert_eq!(
            group_word(GroupBy::Singer, &g.groups[1]),
            GroupWord::NotSorted {
                name: "Spotify, q".into()
            }
        );
    }

    /// Runs the grouping, answering lyrics with `lyrics(index)` and each batch with `answer`.
    fn drive(
        sorting: &mut AiSorting,
        lyrics: impl Fn(usize) -> Option<&'static str>,
        mut answer: impl FnMut(SortFacet, &[SortSong]) -> Vec<SortVerdict>,
    ) -> (usize, usize) {
        let (mut read, mut calls) = (0, 0);
        loop {
            match sorting.step() {
                Step::Idle => return (read, calls),
                Step::Lyrics { job, index, .. } => {
                    read += 1;
                    let text = lyrics(index).map(|t| LyricsText {
                        doc: LyricsDoc {
                            lines: t.lines().map(|l| LyricsLine { text: l.into() }).collect(),
                        },
                    });
                    sorting.lyrics(job, index, text, None);
                }
                Step::Classify { job, facet, songs } => {
                    calls += 1;
                    assert!(songs.len() <= BATCH);
                    let verdicts = answer(facet, &songs);
                    sorting.classified(job, verdicts);
                }
            }
        }
    }

    #[test]
    fn languages_are_asked_in_batches_then_remembered() {
        let mut sorting = AiSorting::new();
        let mut songs: Vec<SongInput> = (0..70)
            .map(|i| source("p", &i.to_string(), &format!("Song {i}"), Some("Lin Yue")))
            .collect();
        songs.push(source("p", "x", "Unsure", Some("Lin Yue")));
        let mut policies = HashMap::new();
        policies.insert("p".to_owned(), SourcePolicy::default());
        let start = |sorting: &mut AiSorting| {
            sorting
                .start(
                    SOURCE,
                    GroupBy::Language,
                    songs.clone(),
                    Some(&sorter()),
                    true,
                    policies.clone(),
                    100,
                )
                .unwrap()
        };
        start(&mut sorting);
        let mut sizes = Vec::new();
        let (read, calls) = drive(
            &mut sorting,
            |i| (i % 2 == 0).then_some("君の声が\n君の声が\n聞こえる"),
            |facet, songs| {
                assert_eq!(facet, SortFacet::Language);
                sizes.push(songs.len());
                songs
                    .iter()
                    .map(|s| {
                        if s.title == "Unsure" {
                            verdict(s.key, "und", SortBasis::Title, 0.2)
                        } else {
                            verdict(s.key, "ja", SortBasis::Lyrics, 0.9)
                        }
                    })
                    .collect()
            },
        );
        assert_eq!((read, calls), (71, 2));
        assert_eq!(sizes, [64, 7]);
        let g = sorting.grouping().unwrap();
        assert_eq!(g.state, GroupingState::Done);
        // The unsure song follows its singer's other songs.
        assert_eq!(g.groups.len(), 1);
        assert_eq!(g.groups[0].key, "ja");
        let unsure = g.groups[0].songs.iter().find(|s| s.position == 70).unwrap();
        assert_eq!((unsure.basis, unsure.confidence), (GroupBasis::Artist, 0.6));
        let groups = g.groups.clone();
        let kept = sorting.take_cache().expect("the verdicts to keep");
        assert_eq!(sorting.take_cache(), None, "kept once");

        // Again, from what the page kept: nothing to ask, the same groups.
        let mut again = AiSorting::with_cache(&kept);
        assert_eq!(again.remembered(), 71);
        start(&mut again);
        let (read, calls) = drive(
            &mut again,
            |i| (i % 2 == 0).then_some("君の声が\n君の声が\n聞こえる"),
            |_, _| panic!("remembered"),
        );
        assert_eq!((read, calls), (71, 0));
        assert_eq!(again.grouping().unwrap().groups, groups);

        // Changed lyrics are asked about again; Clear Sorting Results forgets everything.
        start(&mut again);
        let (_, calls) = drive(
            &mut again,
            |_| Some("other words"),
            |_, songs| {
                songs
                    .iter()
                    .map(|s| verdict(s.key, "en", SortBasis::Lyrics, 0.9))
                    .collect()
            },
        );
        assert_eq!(calls, 2);
        again.clear_results();
        assert_eq!(again.remembered(), 0);
        assert!(again.take_cache().is_some());
    }

    #[test]
    fn a_change_in_the_plugins_settings_asks_again() {
        // Invented lyrics, written in Cantonese.
        const CANTONESE: &str = "佢哋喺海邊唱緊歌\n我哋唔使返屋企";
        let mut sorting = AiSorting::new();
        let mut policies = HashMap::new();
        policies.insert("p".to_owned(), SourcePolicy::default());
        let songs = vec![source("p", "1", "海邊", None)];
        let with = |cantonese: bool| Sorter {
            settings: serde_json::json!({ "cantonese": cantonese, "use_lyrics": true }),
            ..sorter()
        };
        // Groups the song as the plugin would: Cantonese apart from Mandarin only with the
        // setting on. Returns the plugin's calls and the groups.
        let group = |sorting: &mut AiSorting, sorter: &Sorter| {
            sorting
                .start(
                    SOURCE,
                    GroupBy::Language,
                    songs.clone(),
                    Some(sorter),
                    true,
                    policies.clone(),
                    100,
                )
                .unwrap();
            let cantonese = sorter.settings["cantonese"] == true;
            let (_, calls) = drive(
                sorting,
                |_| Some(CANTONESE),
                |_, songs| {
                    let group = if cantonese { "yue" } else { "zh" };
                    songs
                        .iter()
                        .map(|s| verdict(s.key, group, SortBasis::Lyrics, 0.7))
                        .collect()
                },
            );
            let keys: Vec<String> = sorting
                .grouping()
                .unwrap()
                .groups
                .iter()
                .map(|g| g.key.clone())
                .collect();
            (calls, keys)
        };
        assert_eq!(group(&mut sorting, &with(false)), (1, vec!["zh".to_owned()]));
        // The same settings, as the page may write them: remembered.
        let same = Sorter {
            settings: serde_json::from_str(r#"{"use_lyrics":true,"cantonese":false}"#).unwrap(),
            ..sorter()
        };
        assert_eq!(group(&mut sorting, &same), (0, vec!["zh".to_owned()]));
        // Cantonese on: the remembered verdict no longer counts.
        assert_eq!(group(&mut sorting, &with(true)), (1, vec!["yue".to_owned()]));
    }

    #[test]
    fn style_reads_lyrics_only_without_a_genre_and_sources_state() {
        let mut sorting = AiSorting::new();
        let mut tagged = source("library", "1/a.flac", "A", None);
        tagged.genres = vec!["J-Pop".into()];
        let songs = vec![tagged, source("p", "2", "B", None)];
        sorting
            .start(
                SOURCE,
                GroupBy::Style,
                songs,
                Some(&sorter()),
                true,
                HashMap::new(),
                0,
            )
            .unwrap();
        let (read, _) = drive(
            &mut sorting,
            |_| None,
            |_, songs| {
                assert_eq!(songs[0].genres, ["J-Pop"]);
                vec![
                    verdict(songs[0].key, "pop", SortBasis::Stated, 1.0),
                    verdict(songs[1].key, "tag:city pop", SortBasis::Stated, 1.0),
                ]
            },
        );
        assert_eq!(read, 1, "only the song without a genre");
        let g = sorting.grouping().unwrap();
        let bases: Vec<(&str, Option<&str>, GroupBasis)> = g
            .groups
            .iter()
            .map(|g| (g.key.as_str(), g.name.as_deref(), g.songs[0].basis))
            .collect();
        assert_eq!(
            bases,
            [
                ("pop", None, GroupBasis::Tag),
                ("tag:city pop", Some("city pop"), GroupBasis::Source)
            ]
        );
        // A source not installed keeps nothing beyond this visit; the library song is kept.
        let kept = sorting.take_cache().unwrap();
        assert_eq!(AiSorting::with_cache(&kept).remembered(), 1);
    }

    #[test]
    fn answers_are_checked_and_stale_ones_ignored() {
        let mut sorting = AiSorting::new();
        let songs = vec![source("p", "1", "A", None), source("p", "2", "B", None)];
        let start = |sorting: &mut AiSorting| {
            sorting
                .start(
                    SOURCE,
                    GroupBy::Language,
                    songs.clone(),
                    Some(&sorter()),
                    true,
                    HashMap::new(),
                    0,
                )
                .unwrap()
        };
        let job = start(&mut sorting);
        let Step::Lyrics { index: 0, .. } = sorting.step() else {
            panic!("lyrics first")
        };
        assert_eq!(sorting.step(), sorting.step(), "asked again, the same");
        sorting.lyrics(job + 1, 0, None, None);
        sorting.lyrics(job, 1, None, None);
        assert!(matches!(sorting.step(), Step::Lyrics { index: 0, .. }), "ignored");
        sorting.lyrics(job, 0, None, None);
        assert!(matches!(sorting.step(), Step::Lyrics { index: 1, .. }));
        sorting.lyrics(job, 1, None, None);
        let Step::Classify { songs: sent, .. } = sorting.step() else {
            panic!("then the plugin")
        };
        assert_eq!(sent.len(), 2);
        // One verdict for two songs: the grouping fails as the core's host refuses it.
        sorting.classified(job, vec![verdict(0, "en", SortBasis::Title, 0.5)]);
        assert_eq!(
            sorting.grouping().unwrap().state,
            GroupingState::Failed {
                message: "the plugin answered with invalid data: 1 verdicts for 2 songs".into()
            }
        );
        assert_eq!(sorting.step(), Step::Idle);

        // A call that failed; a cancelled grouping ignores late answers.
        let job = start(&mut sorting);
        drive_lyrics(&mut sorting, job);
        sorting.failed(job, "The plugin did not answer in time.");
        assert_eq!(
            sorting.grouping().unwrap().state,
            GroupingState::Failed {
                message: "The plugin did not answer in time.".into()
            }
        );
        let job = start(&mut sorting);
        drive_lyrics(&mut sorting, job);
        sorting.cancel();
        sorting.classified(job, vec![verdict(0, "en", SortBasis::Title, 0.5)]);
        assert_eq!(sorting.grouping().unwrap().state, GroupingState::Cancelled);
        assert_eq!(sorting.take_cache(), None);
    }

    /// Answers every lyrics step with none, up to the first batch.
    fn drive_lyrics(sorting: &mut AiSorting, job: u64) {
        while let Step::Lyrics { index, .. } = sorting.step() {
            sorting.lyrics(job, index, None, None);
        }
    }

    #[test]
    fn progress_counts_gathering_then_classifying() {
        let mut sorting = AiSorting::new();
        let songs: Vec<SongInput> = (0..17).map(|i| source("p", &i.to_string(), "S", None)).collect();
        let job = sorting
            .start(
                SOURCE,
                GroupBy::Language,
                songs,
                Some(&sorter()),
                true,
                HashMap::new(),
                0,
            )
            .unwrap();
        let progress = |s: &AiSorting| match s.grouping().unwrap().state {
            GroupingState::Running { progress } => progress,
            ref other => panic!("{other:?}"),
        };
        assert_eq!(progress(&sorting), 0.0);
        let mut seen = Vec::new();
        while let Step::Lyrics { index, .. } = sorting.step() {
            sorting.lyrics(job, index, None, None);
            seen.push(progress(&sorting));
        }
        // Every eighth song, half the way when all are gathered.
        assert_eq!(seen[0], 0.5 / 17.0);
        assert_eq!(seen[8], 0.5 * 9.0 / 17.0);
        assert_eq!(seen[16], 0.5);
        let Step::Classify { songs, .. } = sorting.step() else {
            panic!()
        };
        sorting.classified(
            job,
            songs
                .iter()
                .map(|s| verdict(s.key, "en", SortBasis::Title, 0.9))
                .collect(),
        );
        assert_eq!(sorting.step(), Step::Idle);
        assert_eq!(sorting.grouping().unwrap().state, GroupingState::Done);
    }

    #[test]
    fn playlists_sort_and_split_by_the_groups() {
        let mut c = Collections::new();
        let mut library = Library::new();
        library.load(vec![
            serde_json::from_value(serde_json::json!({
                "key": "1/a.flac", "folder": 1, "path": "a.flac", "title": null, "artist": "Lin Yue",
                "album": "Sky", "album_artist": null, "year": null, "track_no": null, "disc_no": null,
                "duration_ms": 1000, "replaygain": null, "artwork": null, "lyrics_path": null,
                "size": 1.0, "modified_ms": 0.0, "added_ms": 0.0, "genre": "J-Pop; Ballad",
                "language": "jpn"
            }))
            .unwrap(),
        ]);
        let id = c.create_playlist("Mix", 1).unwrap();
        let library_song = Saved {
            plugin: LIBRARY.into(),
            item: item("1/a.flac", "kept title", None),
        };
        let gone_song = Saved {
            plugin: LIBRARY.into(),
            item: item("1/gone.flac", "Gone", Some("Bo")),
        };
        let source_song = Saved {
            plugin: "p".into(),
            item: item("s1", "Night Ferry", Some("Tidal Choir")),
        };
        let entries = c
            .add_to_playlist(
                id,
                vec![source_song.clone(), library_song.clone(), gone_song.clone()],
                None,
                1,
            )
            .unwrap();
        let songs = playlist_songs(&c, &library, id).unwrap();
        // The library's song as the library has it now; the others as the playlist keeps them.
        assert_eq!(songs[1].title, "a");
        assert_eq!(songs[1].artist.as_deref(), Some("Lin Yue"));
        assert_eq!(songs[1].genres, ["J-Pop; Ballad"]);
        assert_eq!(songs[1].language.as_deref(), Some("jpn"));
        assert_eq!(songs[0].title, "Night Ferry");
        assert_eq!(songs[2].title, "Gone");
        assert_eq!(
            songs.iter().map(|s| s.entry).collect::<Vec<_>>(),
            entries.iter().map(|e| Some(*e)).collect::<Vec<_>>()
        );
        assert_eq!(identity(&songs[0]), "source\np\ns1");
        assert_eq!(identity(&songs[1]), "file\n1/a.flac");
        assert_eq!(playlist_songs(&c, &library, 99), Err(CollectionError::NoPlaylist));

        let mut sorting = AiSorting::new();
        let collection = Collection::Playlist { id };
        sorting
            .start(
                collection.clone(),
                GroupBy::Singer,
                songs,
                Some(&sorter()),
                true,
                HashMap::new(),
                0,
            )
            .unwrap();
        assert_eq!(sorting.step(), Step::Idle);
        assert_eq!(sorting.kept_by(&collection), Some(GroupBy::Singer));
        let SheetStep::Done {
            groups,
            can_sort_playlist: true,
            can_make_playlists: true,
        } = sorting.sheet(&collection, Some(GroupBy::Singer), Some(&sorter()), true)
        else {
            panic!("done")
        };
        let words: Vec<&GroupWord> = groups.iter().map(|g| &g.word).collect();
        assert_eq!(
            words,
            [
                &GroupWord::Name { name: "Bo".into() },
                &GroupWord::Name {
                    name: "Lin Yue".into()
                },
                &GroupWord::Name {
                    name: "Tidal Choir".into()
                },
            ]
        );

        // Sort Playlist: the entries in the groups' order.
        sorting.sort_playlist(&mut c, id, true, 2).unwrap();
        let titles: Vec<String> = c.entries(id, 0, 10).into_iter().map(|e| e.item.title).collect();
        assert_eq!(titles, ["Gone", "kept title", "Night Ferry"]);
        assert_eq!(
            sorting.sort_playlist(&mut c, 99, true, 2),
            Err("the finished grouping is not of this playlist".into())
        );
        c.remove_from_playlist(id, &[entries[0]], 3).unwrap();
        assert_eq!(
            sorting.sort_playlist(&mut c, id, true, 4),
            Err("The playlist changed after it was grouped.".into())
        );

        // Make a Playlist for Each Group: one per group, named as the page worded them.
        let names: Vec<GroupName> = groups
            .iter()
            .map(|g| GroupName {
                group: g.key.clone(),
                name: format!("Mix – {}", g.key),
            })
            .collect();
        assert_eq!(
            sorting.make_playlists(&mut c, &names[1..], true, 5),
            Err(format!("no name for the group {:?}", groups[0].key))
        );
        let made = sorting.make_playlists(&mut c, &names, true, 5).unwrap();
        assert_eq!(made.len(), 3);
        for (g, playlist) in groups.iter().zip(&made) {
            assert_eq!(c.playlist(*playlist).unwrap().name, format!("Mix – {}", g.key));
            assert_eq!(c.entries(*playlist, 0, 10).len(), g.songs);
        }
    }

    #[test]
    fn the_sheet_follows_the_need_and_the_grouping() {
        let s = sorter();
        let mut sorting = AiSorting::new();
        let collection = Collection::Source {
            plugin: "p".into(),
            id: "list".into(),
            item_kind: ItemKind::Playlist,
        };
        assert_eq!(
            sorting.sheet(&collection, None, Some(&s), true),
            SheetStep::Choose
        );
        assert_eq!(
            sorting.sheet(&collection, Some(GroupBy::Language), Some(&s), false),
            SheetStep::Pro
        );
        assert_eq!(
            sorting.sheet(&collection, Some(GroupBy::Mood), Some(&s), true),
            SheetStep::Unavailable {
                reason: "there is no text model on this device".into()
            }
        );
        assert_eq!(
            sorting.sheet(&collection, Some(GroupBy::Language), Some(&s), true),
            SheetStep::Starting
        );
        let songs = source_songs(
            "p",
            vec![
                item("1", "One", None),
                Item {
                    kind: ItemKind::Album,
                    ..item("2", "Album", None)
                },
            ],
        );
        assert_eq!(songs.len(), 1, "songs only");
        sorting
            .start(
                collection.clone(),
                GroupBy::Language,
                songs,
                Some(&s),
                true,
                HashMap::new(),
                0,
            )
            .unwrap();
        assert_eq!(
            sorting.sheet(&collection, Some(GroupBy::Language), Some(&s), true),
            SheetStep::Running { percent: 0 }
        );
        // Another facet, or another collection, is not this sheet's.
        assert_eq!(
            sorting.sheet(&collection, Some(GroupBy::Style), Some(&s), true),
            SheetStep::Starting
        );
        let job = sorting.grouping().unwrap().id;
        drive_lyrics(&mut sorting, job);
        sorting.classified(job, vec![verdict(0, "zxx", SortBasis::Title, 0.9)]);
        assert_eq!(sorting.step(), Step::Idle);
        let SheetStep::Done {
            groups,
            can_sort_playlist,
            can_make_playlists,
        } = sorting.sheet(&collection, Some(GroupBy::Language), Some(&s), true)
        else {
            panic!("done")
        };
        assert!(
            !can_sort_playlist && can_make_playlists,
            "a source's playlist is not sorted"
        );
        assert_eq!(groups[0].word, GroupWord::Instrumental);
        assert_eq!((groups[0].songs, groups[0].guessed), (1, false));
    }

    #[test]
    fn groups_are_worded_by_their_keys() {
        let group = |key: &str, name: Option<&str>| SongGroup {
            key: key.into(),
            name: name.map(Into::into),
            songs: Vec::new(),
        };
        let word = |by, key, name| group_word(by, &group(key, name));
        assert_eq!(word(GroupBy::Language, "yue", None), GroupWord::Cantonese);
        assert_eq!(word(GroupBy::Language, "zxx", None), GroupWord::Instrumental);
        assert_eq!(word(GroupBy::Language, "und", None), GroupWord::UnknownLanguage);
        assert_eq!(
            word(GroupBy::Language, "ja", None),
            GroupWord::Language { tag: "ja".into() }
        );
        assert_eq!(word(GroupBy::Singer, "", None), GroupWord::UnknownSinger);
        assert_eq!(
            word(GroupBy::Singer, "lin yue", Some("Lin Yue")),
            GroupWord::Name {
                name: "Lin Yue".into()
            }
        );
        assert_eq!(
            word(GroupBy::Style, "rnb", None),
            GroupWord::Style {
                style: StyleWord::RnB
            }
        );
        assert_eq!(word(GroupBy::Style, "und", None), GroupWord::UnknownStyle);
        assert_eq!(
            word(GroupBy::Style, "tag:city pop", None),
            GroupWord::Name {
                name: "city pop".into()
            }
        );
        assert_eq!(word(GroupBy::Mood, "zxx", None), GroupWord::Instrumental);
        assert_eq!(
            word(GroupBy::Mood, "no-lyrics", None),
            GroupWord::Mood {
                mood: MoodWord::NoLyrics
            }
        );
        assert_eq!(
            serde_json::to_value(word(GroupBy::Style, "easy-listening", None)).unwrap(),
            serde_json::json!({"type": "Style", "style": "easy-listening"})
        );
        assert_eq!(
            serde_json::to_value(word(GroupBy::Style, "rnb", None)).unwrap(),
            serde_json::json!({"type": "Style", "style": "rnb"})
        );
        assert_eq!(percent(0.354), 35);
        assert_eq!(percent(1.7), 100);
        assert_eq!(percent(f32::NAN), 0);
    }

    #[test]
    fn sorters_read_from_the_pages_json() {
        let s: Sorter = serde_json::from_value(serde_json::json!({
            "plugin": "org.jellyfesh.ai-sorting", "version": "0.0.10", "api_version": "1.4",
            "settings": {"use_lyrics": false, "cantonese": true},
            "plan": {"ready": {"engine": "AI Sorting", "lyrics": false, "facets": [
                {"facet": "Mood", "need": {"Unavailable": "there is no text model on this device"}}
            ]}}
        }))
        .unwrap();
        assert!(!s.wants_lyrics());
        // Its build and its settings, written as the core writes them.
        assert_eq!(s.key(), "0.0.10\n1.4\n{\"cantonese\":true,\"use_lyrics\":false}");
        let asking: Sorter = serde_json::from_value(serde_json::json!({
            "plugin": "x", "version": "1", "api_version": "1.4", "settings": {}, "plan": "asking"
        }))
        .unwrap();
        assert!(asking.wants_lyrics());
    }
}
