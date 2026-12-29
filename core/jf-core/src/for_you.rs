//! For You (ADR-0031 §2): the `ForYou` slice. One page of the sources'
//! recommendations and the person's own listening, made only of what the
//! sources and the library hold.
//!
//! * **The sources' shelves.** One for each source that is ready, on and
//!   signed in, and declares `recommendations`, in the `Sources` order:
//!   the first page of its `recommendations.for-user` (at most
//!   [`SOURCE_ITEMS`]), in its order, titled with its name. Kept per
//!   account, so switching accounts shows that account's at once.
//! * **Because You Played {artist}.** From the latest plays
//!   ([`PLAYS`]), the artists of the newest first ([`SEEDS`] of them, one
//!   shelf each, at most [`SHELVES`]): the library's albums by the artist (newest first), then its
//!   songs on none of those albums, then, when the song played came from a
//!   source that can browse an artist, that artist's page in the source
//!   (what the library already showed left out). The song played itself is
//!   left out. A shelf with fewer than [`MIN_ITEMS`] is not shown: there
//!   are fewer shelves, never padded ones.
//! * **Kept on disk** (`<data_dir>/for-you.json`), so the page shows the
//!   last shelves at once, offline too, with their age. Library items are
//!   kept by id and looked up again; one that has gone is left out. A
//!   source that keeps nothing (`library_storage = "none"`) is kept in
//!   memory only, and nothing of a source is shown, or kept, longer than its
//!   `metadata_ttl` ([`crate::keep`], ADR-0037); what an older version wrote
//!   for such a source goes when the page is read at start.
//! * **Refreshing** (`RefreshForYou`): the apps send it when the page
//!   opens. A source's shelf older than [`STALE_MS`] (or never loaded) is
//!   loaded again, and so is Because You Played when there have been plays
//!   since it was made, or it is older than [`STALE_MS`]. `RefreshForYou {
//!   plugin }` (Try Again) loads that source's shelf at once. Switching
//!   accounts loads the new account's. The page's Refresh (ADR-0044,
//!   [`ForYou::refresh_everything`]) loads every shelf and Because You Played,
//!   however new.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use jf_library::{Library, PlaylistItem, TrackQuery};
use jf_plugin_host::merge::{SongKey, normalize_title, primary_artist, primary_artist_name};
use jf_plugin_host::{Capability, Item, ItemKind as HostKind, PageRequest};
use jf_session::TrackRef;
use serde::{Deserialize, Serialize};

use crate::keep::Policies;
use crate::sources::{Ctx, source_item};
use crate::types::{BecauseYouPlayed, ForYouSnapshot, ForYouSource, SourceItem};

/// Items on a source's shelf.
pub(crate) const SOURCE_ITEMS: u32 = 20;
/// A shelf older than this is loaded again when the page opens.
pub(crate) const STALE_MS: i64 = 30 * 60 * 1000;
/// How long a source has for its recommendations, or an artist's page.
const CALL_WAIT: Duration = Duration::from_secs(25);
/// Latest plays Because You Played looks at.
pub(crate) const PLAYS: usize = 50;
/// Artists Because You Played tries, newest first.
pub(crate) const SEEDS: usize = 8;
/// Because You Played shelves at most.
pub(crate) const SHELVES: usize = 4;
/// Items a Because You Played shelf needs to be shown.
pub(crate) const MIN_ITEMS: usize = 3;
/// Items on a Because You Played shelf at most.
pub(crate) const SHELF_ITEMS: usize = 20;

/// An item of a Because You Played shelf, as kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum KeptItem {
    LibraryAlbum { id: i64 },
    LibraryTrack { id: i64 },
    Source { plugin: String, item: Box<Item> },
}

/// A Because You Played shelf, as kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct KeptShelf {
    pub artist: String,
    pub items: Vec<KeptItem>,
}

/// A source's shelf, as kept, for one account (`None`: a source without
/// accounts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct KeptSource {
    plugin: String,
    account: Option<String>,
    items: Vec<Item>,
    refreshed_at_ms: i64,
}

/// A source whose `for-user` answered `unsupported` (it declares
/// `recommendations` for `for-item` only), for one account and plugin
/// version: it is not asked again, and has no shelf, until the plugin's
/// version changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Unsupported {
    plugin: String,
    account: Option<String>,
    version: String,
}

/// What `for-you.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    sources: Vec<KeptSource>,
    #[serde(default)]
    unsupported: Vec<Unsupported>,
    #[serde(default)]
    because: Vec<KeptShelf>,
    /// When Because You Played was made.
    #[serde(default)]
    because_made_at_ms: Option<i64>,
    /// The newest play it was made from.
    #[serde(default)]
    because_from_ms: Option<i64>,
}

/// A source the page covers: id, name, attribution and active account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Covered {
    pub plugin: String,
    pub name: String,
    pub attribution: Option<String>,
    pub account: Option<String>,
    /// The plugin's version: a source that does not recommend is asked
    /// again once it changes.
    pub version: String,
}

/// Why a source's recommendations could not be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Its `for-user` answered `unsupported`: no shelf.
    Unsupported,
    /// Any other failure: an error shelf with Try Again.
    Error(String),
}

impl From<String> for Failure {
    fn from(error: String) -> Failure {
        Failure::Error(error)
    }
}

/// What a For You helper thread tells the actor.
#[derive(Debug)]
pub(crate) enum ForYouMsg {
    Source {
        plugin: String,
        account: Option<String>,
        result: Result<Vec<Item>, Failure>,
    },
    Because {
        shelves: Vec<KeptShelf>,
        from_ms: Option<i64>,
    },
}

/// What a refresh should start.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Start {
    /// Sources to ask, each with the account asked for.
    pub sources: Vec<(String, Option<String>)>,
    pub because: bool,
}

/// The slice's state, owned by the actor.
#[derive(Debug)]
pub(crate) struct ForYou {
    file: PathBuf,
    kept: Kept,
    /// Sources being asked, with the account asked for and the plugin's
    /// version.
    loading: HashMap<String, (Option<String>, String)>,
    /// Why a source's last refresh failed.
    errors: HashMap<String, String>,
    because_loading: bool,
    version: u64,
    /// The sources the slice last covered.
    last: Vec<Covered>,
    /// What each source lets the page keep (memory or disk, how long).
    policies: Policies,
}

/// The sources For You covers: ready, declaring `recommendations`, in the
/// `Sources` order, each with its active account.
pub(crate) fn covered(ctx: &Ctx) -> Vec<Covered> {
    let community = ctx.host.allow_community();
    ctx.host
        .plugins()
        .into_iter()
        .filter(|p| {
            crate::sources::ready(p, community) && p.capabilities.contains(&Capability::Recommendations)
        })
        .map(|p| Covered {
            account: p.accounts.iter().find(|a| a.active).map(|a| a.id.clone()),
            attribution: p.content_policy.attribution.clone(),
            version: p.version.clone(),
            plugin: p.id,
            name: p.name,
        })
        .collect()
}

impl ForYou {
    /// The page kept in `<data_dir>/for-you.json` (empty when there is none
    /// or it cannot be read), less what the sources' content policies do not
    /// let it keep: what an older version wrote for a source that keeps
    /// nothing, and what is older than a source's `metadata_ttl`, goes from
    /// the file too.
    pub(crate) fn new(data_dir: &Path, policies: Policies, now_ms: i64) -> ForYou {
        let file = data_dir.join("for-you.json");
        let kept = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut page = ForYou {
            file,
            kept,
            loading: HashMap::new(),
            errors: HashMap::new(),
            because_loading: false,
            version: 0,
            last: Vec::new(),
            policies,
        };
        let before = page.kept.clone();
        let policies = &page.policies;
        page.kept.sources.retain(|s| {
            policies.get(&s.plugin).disk && policies.get(&s.plugin).fresh(s.refreshed_at_ms, now_ms)
        });
        let made = page.kept.because_made_at_ms.unwrap_or(i64::MIN);
        for shelf in &mut page.kept.because {
            shelf.items.retain(|item| match item {
                KeptItem::Source { plugin, .. } => {
                    policies.get(plugin).disk && policies.get(plugin).fresh(made, now_ms)
                }
                _ => true,
            });
        }
        if page.kept != before {
            page.save();
        }
        page
    }

    /// What the sources let the page keep, as their plugins say now.
    pub(crate) fn set_policies(&mut self, policies: Policies) {
        self.policies = policies;
    }

    /// Whether the slice has gone out: the apps asked for it.
    pub(crate) fn shown(&self) -> bool {
        self.version > 0
    }

    /// Whether the sources covered changed since the slice last went out,
    /// and those whose active account changed.
    pub(crate) fn covered_changed(&self, covered: &[Covered]) -> (bool, Vec<String>) {
        let switched = covered
            .iter()
            .filter(|c| {
                self.last
                    .iter()
                    .any(|l| l.plugin == c.plugin && l.account != c.account)
            })
            .map(|c| c.plugin.clone())
            .collect();
        (self.last != covered, switched)
    }

    /// Writes the page, less the items of sources that keep nothing on disk
    /// (they stay in memory for this run).
    fn save(&self) {
        let mut kept = self.kept.clone();
        kept.sources.retain(|s| self.policies.get(&s.plugin).disk);
        for shelf in &mut kept.because {
            shelf.items.retain(|item| match item {
                KeptItem::Source { plugin, .. } => self.policies.get(plugin).disk,
                _ => true,
            });
        }
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let temp = self.file.with_extension("json.part");
            std::fs::write(&temp, serde_json::to_vec(&kept).unwrap_or_default())?;
            std::fs::rename(&temp, &self.file)
        };
        if let Err(e) = write() {
            tracing::warn!(error = %e, "For You could not be kept");
        }
    }

    /// Whether the source answered `unsupported` for this account and
    /// version of the plugin.
    fn unsupported(&self, source: &Covered) -> bool {
        self.kept
            .unsupported
            .iter()
            .any(|u| u.plugin == source.plugin && u.account == source.account && u.version == source.version)
    }

    fn kept_source(&self, plugin: &str, account: Option<&str>) -> Option<&KeptSource> {
        self.kept
            .sources
            .iter()
            .find(|s| s.plugin == plugin && s.account.as_deref() == account)
    }

    /// The source's kept shelf, unless it is older than the source's
    /// `metadata_ttl`.
    fn showable_source(&self, plugin: &str, account: Option<&str>, now_ms: i64) -> Option<&KeptSource> {
        self.kept_source(plugin, account)
            .filter(|k| self.policies.get(plugin).fresh(k.refreshed_at_ms, now_ms))
    }

    /// What `RefreshForYou { plugin }` starts: that source at once (Try
    /// Again), or, for the whole page, what is stale. Marks it loading.
    pub(crate) fn refresh(
        &mut self,
        plugin: Option<&str>,
        covered: &[Covered],
        newest_play_ms: Option<i64>,
        now_ms: i64,
    ) -> Start {
        self.start(plugin, covered, newest_play_ms, now_ms, false)
    }

    /// What the page's Refresh starts (ADR-0044): every source's shelf and
    /// Because You Played, however new, except what is loading already (it
    /// is waited for) and the sources that do not recommend for the person.
    pub(crate) fn refresh_everything(&mut self, covered: &[Covered], now_ms: i64) -> Start {
        self.start(None, covered, None, now_ms, true)
    }

    /// Something is loading: a source's shelf, or Because You Played.
    pub(crate) fn busy(&self) -> bool {
        !self.loading.is_empty() || self.because_loading
    }

    /// Why a source's last refresh failed, the first in the page's order.
    pub(crate) fn first_error(&self) -> Option<String> {
        self.last
            .iter()
            .find_map(|c| self.errors.get(&c.plugin).cloned())
            .or_else(|| self.errors.values().next().cloned())
    }

    fn start(
        &mut self,
        plugin: Option<&str>,
        covered: &[Covered],
        newest_play_ms: Option<i64>,
        now_ms: i64,
        everything: bool,
    ) -> Start {
        let mut start = Start::default();
        for source in covered {
            if plugin.is_some_and(|p| p != source.plugin)
                || self.loading.contains_key(&source.plugin)
                || self.unsupported(source)
            {
                continue;
            }
            let fresh = self
                .showable_source(&source.plugin, source.account.as_deref(), now_ms)
                .is_some_and(|k| now_ms - k.refreshed_at_ms < STALE_MS);
            let failed = self.errors.contains_key(&source.plugin);
            if everything || plugin.is_some() || !fresh || failed {
                start
                    .sources
                    .push((source.plugin.clone(), source.account.clone()));
                self.loading.insert(
                    source.plugin.clone(),
                    (source.account.clone(), source.version.clone()),
                );
            }
        }
        if plugin.is_none() && !self.because_loading {
            let stale = self
                .kept
                .because_made_at_ms
                .is_none_or(|made| now_ms - made >= STALE_MS);
            let played = newest_play_ms != self.kept.because_from_ms;
            start.because = everything || stale || played;
        }
        for (plugin, _) in &start.sources {
            self.errors.remove(plugin);
        }
        self.because_loading |= start.because;
        start
    }

    /// A source answered. Kept only when it answered for the account still
    /// shown (a switch meanwhile asks again). `unsupported` is remembered
    /// for the account and the plugin's version asked for: no shelf, and
    /// no asking again until the version changes.
    pub(crate) fn on_source<E: Into<Failure>>(
        &mut self,
        plugin: &str,
        account: Option<String>,
        result: Result<Vec<Item>, E>,
        active: Option<&str>,
        now_ms: i64,
    ) {
        let version = match self.loading.get(plugin) {
            Some((asked, version)) if *asked == account => {
                let version = version.clone();
                self.loading.remove(plugin);
                Some(version)
            }
            _ => None,
        };
        if account.as_deref() != active {
            return;
        }
        match result.map_err(Into::into) {
            Ok(mut items) => {
                items.truncate(SOURCE_ITEMS as usize);
                self.errors.remove(plugin);
                self.kept
                    .sources
                    .retain(|s| !(s.plugin == plugin && s.account == account));
                self.kept.sources.push(KeptSource {
                    plugin: plugin.to_owned(),
                    account,
                    items,
                    refreshed_at_ms: now_ms,
                });
                self.save();
            }
            Err(Failure::Unsupported) => {
                self.errors.remove(plugin);
                let Some(version) = version else {
                    return;
                };
                self.kept
                    .sources
                    .retain(|s| !(s.plugin == plugin && s.account == account));
                self.kept
                    .unsupported
                    .retain(|u| !(u.plugin == plugin && u.account == account));
                self.kept.unsupported.push(Unsupported {
                    plugin: plugin.to_owned(),
                    account,
                    version,
                });
                self.save();
            }
            Err(Failure::Error(error)) => {
                self.errors.insert(plugin.to_owned(), error);
            }
        }
    }

    /// Because You Played was made.
    pub(crate) fn on_because(&mut self, shelves: Vec<KeptShelf>, from_ms: Option<i64>, now_ms: i64) {
        self.because_loading = false;
        self.kept.because = shelves;
        self.kept.because_made_at_ms = Some(now_ms);
        self.kept.because_from_ms = from_ms;
        self.save();
    }

    /// A source switched accounts: forget its loading state, so the new
    /// account's shelf is asked for.
    pub(crate) fn account_switched(&mut self, plugin: &str) {
        self.loading.remove(plugin);
        self.errors.remove(plugin);
    }

    /// Drops what is kept for accounts (or sources) that are gone.
    pub(crate) fn prune(&mut self, gone: &dyn Fn(&str, Option<&str>) -> bool) {
        let before = (self.kept.sources.len(), self.kept.unsupported.len());
        self.kept
            .sources
            .retain(|s| !gone(&s.plugin, s.account.as_deref()));
        self.kept
            .unsupported
            .retain(|u| !gone(&u.plugin, u.account.as_deref()));
        if (self.kept.sources.len(), self.kept.unsupported.len()) != before {
            self.save();
        }
    }

    /// The slice, for the sources covered now. Remembers the source items
    /// shown, so playing and browsing them pass them back whole.
    pub(crate) fn snapshot(
        &mut self,
        covered: &[Covered],
        library: &Library,
        ctx: Option<&Ctx>,
        now_ms: i64,
    ) -> ForYouSnapshot {
        self.version += 1;
        self.last = covered.to_vec();
        let links = |plugin: &str| ctx.map(|c| c.links(plugin)).unwrap_or_default();
        let finished = ctx.map(|c| c.finished().clone()).unwrap_or_default();
        let rows = |plugin: &str, items: &[Item]| -> Vec<SourceItem> {
            if let Some(ctx) = ctx {
                ctx.remember(plugin, items);
            }
            let links = links(plugin);
            items
                .iter()
                .map(|i| source_item(plugin, i, &links, &finished))
                .collect()
        };
        let sources = covered
            .iter()
            .filter(|source| !self.unsupported(source))
            .map(|source| {
                let kept = self.showable_source(&source.plugin, source.account.as_deref(), now_ms);
                ForYouSource {
                    plugin: source.plugin.clone(),
                    name: source.name.clone(),
                    attribution: source.attribution.clone(),
                    items: kept.map(|k| rows(&k.plugin, &k.items)).unwrap_or_default(),
                    refreshed_at_ms: kept.map(|k| k.refreshed_at_ms),
                    loading: self.loading.contains_key(&source.plugin),
                    error: self.errors.get(&source.plugin).cloned(),
                }
            })
            .collect();
        let because = self
            .kept
            .because
            .iter()
            .filter_map(|shelf| {
                let items: Vec<SourceItem> = shelf
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        KeptItem::LibraryAlbum { id } => library
                            .album(*id)
                            .ok()
                            .flatten()
                            .map(|a| crate::discover::album_row(&a)),
                        KeptItem::LibraryTrack { id } => library
                            .track(*id)
                            .ok()
                            .flatten()
                            .map(|t| crate::discover::track_row(&t)),
                        KeptItem::Source { plugin, item } => self
                            .policies
                            .get(plugin)
                            .fresh(self.kept.because_made_at_ms.unwrap_or(i64::MIN), now_ms)
                            .then(|| rows(plugin, std::slice::from_ref(item.as_ref())).pop())
                            .flatten(),
                    })
                    .collect();
                (items.len() >= MIN_ITEMS).then(|| BecauseYouPlayed {
                    artist: shelf.artist.clone(),
                    items,
                })
            })
            .collect();
        ForYouSnapshot {
            version: self.version,
            sources,
            because,
            because_loading: self.because_loading,
            because_refreshed_at_ms: self.kept.because_made_at_ms,
        }
    }
}

/// A source's recommendations: the first page of `recommendations.for-user`.
/// Blocks on the plugin.
pub(crate) fn fetch_source(ctx: &Ctx, plugin: &str) -> Result<Vec<Item>, Failure> {
    let page = PageRequest {
        cursor: None,
        limit: SOURCE_ITEMS,
    };
    let ask = || {
        ctx.host
            .recommendations_for_user(plugin, page.clone())
            .recv_timeout(CALL_WAIT)
            .unwrap_or(Err(jf_plugin_host::CallError::Timeout))
    };
    let patience = &mut jf_plugin_host::patience::Patience::short();
    match ctx.patiently(plugin, patience, || false, ask) {
        Ok(found) => {
            ctx.remember(plugin, &found.items);
            Ok(found.items)
        }
        Err(jf_plugin_host::CallError::Plugin(jf_plugin_host::PluginError::Unsupported)) => {
            Err(Failure::Unsupported)
        }
        Err(e) => Err(Failure::Error(ctx.failure(plugin, &e))),
    }
}

/// The artist a play is by, and where its artist page may be.
struct Seed {
    name: String,
    key: String,
    played: Played,
}

enum Played {
    Library(i64),
    Source {
        plugin: String,
        id: String,
        artist_id: Option<String>,
    },
}

/// Makes the Because You Played shelves from the latest plays: see the
/// module docs. Returns them with the newest play's time. Blocks on the
/// sources' artist pages.
pub(crate) fn make_because(library: &Library, ctx: Option<&Ctx>) -> (Vec<KeptShelf>, Option<i64>) {
    let plays = match library.recently_played(PLAYS) {
        Ok(plays) => plays,
        Err(e) => {
            tracing::warn!(error = %e, "Because You Played could not read the plays");
            return (Vec::new(), None);
        }
    };
    let from_ms = plays.first().and_then(|p| p.last_played_ms);
    let mut seen = HashSet::new();
    let mut shelves = Vec::new();
    for stats in &plays {
        if shelves.len() == SHELVES {
            break;
        }
        let Some(seed) = seed(&stats.item, stats.track.as_ref()) else {
            continue;
        };
        if !seen.insert(seed.key.clone()) {
            continue;
        }
        if seen.len() > SEEDS {
            break;
        }
        let items = shelf_items(library, ctx, &seed);
        if items.len() >= MIN_ITEMS {
            shelves.push(KeptShelf {
                artist: seed.name,
                items,
            });
        }
    }
    (shelves, from_ms)
}

fn seed(item: &PlaylistItem, track: Option<&jf_library::Track>) -> Option<Seed> {
    let (artist, played) = match (item, track) {
        (PlaylistItem::Source { plugin, id, .. }, _) => {
            let TrackRef::Source(t) = crate::items::track_for(item, None) else {
                return None;
            };
            (
                t.artist?,
                Played::Source {
                    plugin: plugin.clone(),
                    id: id.clone(),
                    artist_id: t.artist_id,
                },
            )
        }
        (_, Some(track)) => (track.artist.clone()?, Played::Library(track.id)),
        (_, None) => return None,
    };
    let name = primary_artist_name(&artist).to_owned();
    let key = primary_artist(&name);
    (!key.is_empty()).then_some(Seed { name, key, played })
}

/// A seed's shelf: the library's albums and songs by the artist, then the
/// source's artist page.
fn shelf_items(library: &Library, ctx: Option<&Ctx>, seed: &Seed) -> Vec<KeptItem> {
    let mut items = Vec::new();
    // Titles already on the shelf, so the source does not repeat them.
    let mut albums_shown: HashSet<String> = HashSet::new();
    let mut songs_shown: HashSet<SongKey> = HashSet::new();
    let played_track = match seed.played {
        Played::Library(id) => Some(id),
        _ => None,
    };
    if let Ok(Some(artist)) = library.artist_named(&seed.name) {
        let mut albums = library.artist_albums(artist.id).unwrap_or_default();
        albums.reverse();
        let album_ids: HashSet<i64> = albums.iter().map(|a| a.id).collect();
        for album in albums.iter().take(SHELF_ITEMS) {
            albums_shown.insert(normalize_title(&album.title));
            items.push(KeptItem::LibraryAlbum { id: album.id });
        }
        let query = TrackQuery {
            artist_id: Some(artist.id),
            limit: 200,
            ..TrackQuery::default()
        };
        for track in library.tracks(&query).unwrap_or_default() {
            if items.len() >= SHELF_ITEMS {
                break;
            }
            if Some(track.id) == played_track || track.album_id.is_some_and(|a| album_ids.contains(&a)) {
                continue;
            }
            if let Some(key) = SongKey::new(&track.title, track.artist.as_deref(), None) {
                songs_shown.insert(key);
            }
            items.push(KeptItem::LibraryTrack { id: track.id });
        }
    }
    if let (
        Some(ctx),
        Played::Source {
            plugin,
            id,
            artist_id: Some(artist_id),
        },
    ) = (ctx, &seed.played)
        && items.len() < SHELF_ITEMS
        && ctx
            .host
            .plugin(plugin)
            .is_some_and(|info| info.enabled && info.capabilities.contains(&Capability::Browse))
    {
        let artist = ctx.item(plugin, artist_id, HostKind::Artist);
        let page = PageRequest {
            cursor: None,
            limit: SHELF_ITEMS as u32,
        };
        let answer = ctx
            .host
            .browse(plugin, Some(artist), page)
            .recv_timeout(CALL_WAIT)
            .unwrap_or(Err(jf_plugin_host::CallError::Timeout));
        match answer {
            Ok(found) => {
                ctx.remember(plugin, &found.items);
                for item in found.items {
                    if items.len() >= SHELF_ITEMS {
                        break;
                    }
                    let repeated = match item.kind {
                        HostKind::Track => {
                            item.id == *id
                                || SongKey::new(&item.title, item.artist.as_deref(), None)
                                    .is_some_and(|k| songs_shown.contains(&k))
                        }
                        HostKind::Album => albums_shown.contains(&normalize_title(&item.title)),
                        _ => false,
                    };
                    if !repeated {
                        items.push(KeptItem::Source {
                            plugin: plugin.clone(),
                            item: Box::new(item),
                        });
                    }
                }
            }
            Err(e) => tracing::info!(%plugin, error = %e, "no artist page for Because You Played"),
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(plugin: &str, account: Option<&str>) -> Covered {
        Covered {
            plugin: plugin.into(),
            name: format!("Name of {plugin}"),
            attribution: None,
            account: account.map(str::to_owned),
            version: "1.0.0".into(),
        }
    }

    #[test]
    fn a_source_that_does_not_recommend_has_no_shelf_until_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(&dir.path().join("library.sqlite"), &dir.path().join("cache")).unwrap();
        let mut page = ForYou::new(dir.path(), Policies::default(), 0);
        let sources = [covered("jellyfin", Some("a1")), covered("other", None)];
        assert_eq!(page.refresh(None, &sources, None, 1_000).sources.len(), 2);
        page.on_source(
            "jellyfin",
            Some("a1".into()),
            Err(Failure::Unsupported),
            Some("a1"),
            1_000,
        );
        page.on_source("other", None, Err(Failure::Error("offline".into())), None, 1_000);
        let shown = page.snapshot(&sources, &library, None, 0);
        let plugins: Vec<&str> = shown.sources.iter().map(|s| s.plugin.as_str()).collect();
        assert_eq!(
            plugins,
            ["other"],
            "no shelf for the source that does not recommend"
        );
        assert_eq!(
            shown.sources[0].error.as_deref(),
            Some("offline"),
            "other errors keep Try Again"
        );
        // Not asked again, later or after a restart; another account is asked.
        let mut page = ForYou::new(dir.path(), Policies::default(), 0);
        let start = page.refresh(None, &sources, None, 1_000 + STALE_MS);
        assert_eq!(start.sources, vec![("other".into(), None)]);
        let other_account = [covered("jellyfin", Some("a2"))];
        assert_eq!(page.refresh(None, &other_account, None, 1_000).sources.len(), 1);
        page.account_switched("jellyfin");
        // A new version of the plugin is asked again, and shows its shelf.
        let mut updated = covered("jellyfin", Some("a1"));
        updated.version = "1.1.0".into();
        let start = page.refresh(None, std::slice::from_ref(&updated), None, 2_000);
        assert_eq!(start.sources, vec![("jellyfin".into(), Some("a1".into()))]);
        page.on_source(
            "jellyfin",
            Some("a1".into()),
            Ok::<_, Failure>(vec![item("1")]),
            Some("a1"),
            2_000,
        );
        let shown = page.snapshot(std::slice::from_ref(&updated), &library, None, 0);
        assert_eq!(shown.sources[0].items.len(), 1);
    }

    fn item(id: &str) -> Item {
        let mut item = crate::sources::bare_item(id, HostKind::Track);
        item.title = format!("Song {id}");
        item
    }

    #[test]
    fn refreshes_what_is_stale_and_keeps_shelves_per_account() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(&dir.path().join("library.sqlite"), &dir.path().join("cache")).unwrap();
        let mut page = ForYou::new(dir.path(), Policies::default(), 0);
        let sources = [covered("p", Some("a1")), covered("q", None)];
        let start = page.refresh(None, &sources, None, 1_000);
        assert_eq!(
            start.sources,
            vec![("p".into(), Some("a1".into())), ("q".into(), None)]
        );
        assert!(start.because, "never made");
        let shown = page.snapshot(&sources, &library, None, 0);
        assert!(shown.sources.iter().all(|s| s.loading && s.items.is_empty()));
        assert!(shown.because_loading);
        // Asked again while loading: nothing new starts.
        assert_eq!(page.refresh(None, &sources, None, 1_001), Start::default());

        page.on_source(
            "p",
            Some("a1".into()),
            Ok::<_, Failure>(vec![item("1"), item("2")]),
            Some("a1"),
            2_000,
        );
        page.on_source("q", None, Err(Failure::Error("offline".into())), None, 2_000);
        page.on_because(Vec::new(), None, 2_000);
        let shown = page.snapshot(&sources, &library, None, 0);
        assert_eq!(shown.sources[0].items.len(), 2);
        assert_eq!(shown.sources[0].refreshed_at_ms, Some(2_000));
        assert_eq!(shown.sources[1].error.as_deref(), Some("offline"));
        assert!(!shown.because_loading && shown.because.is_empty());

        // Fresh: only the failed source is asked again; after 30 minutes both.
        let start = page.refresh(None, &sources, None, 3_000);
        assert_eq!(start.sources, vec![("q".into(), None)]);
        assert!(!start.because);
        page.on_source("q", None, Ok::<_, Failure>(vec![item("3")]), None, 3_000);
        let start = page.refresh(None, &sources, None, 2_000 + STALE_MS);
        assert_eq!(start.sources, vec![("p".into(), Some("a1".into()))]);
        assert!(start.because);
        page.on_source(
            "p",
            Some("a1".into()),
            Ok::<_, Failure>(vec![item("1")]),
            Some("a1"),
            2_000 + STALE_MS,
        );
        page.on_because(Vec::new(), Some(5), 2_000 + STALE_MS);
        // A play since: Because You Played again. Try Again: that source at once.
        assert!(page.refresh(None, &sources, Some(6), 2_001 + STALE_MS).because);
        page.on_because(Vec::new(), Some(6), 2_001 + STALE_MS);
        let start = page.refresh(Some("q"), &sources, Some(6), 2_002 + STALE_MS);
        assert_eq!(
            start,
            Start {
                sources: vec![("q".into(), None)],
                because: false
            }
        );

        // Kept on disk, per account: another account shows nothing of a1's.
        let again = ForYou::new(dir.path(), Policies::default(), 0);
        assert_eq!(again.kept_source("p", Some("a1")).unwrap().items.len(), 1);
        let mut again = again;
        let switched = [covered("p", Some("a2"))];
        assert!(
            again.snapshot(&switched, &library, None, 0).sources[0]
                .items
                .is_empty()
        );
        // An answer for the account no longer shown is dropped.
        again.on_source(
            "p",
            Some("a1".into()),
            Ok::<_, Failure>(vec![item("9")]),
            Some("a2"),
            9_000,
        );
        assert!(again.kept_source("p", Some("a2")).is_none());
        again.prune(&|plugin, account| plugin == "p" && account == Some("a1"));
        assert!(again.kept_source("p", Some("a1")).is_none());
    }

    /// The file as it is on disk.
    fn on_disk(dir: &Path) -> Kept {
        serde_json::from_slice(&std::fs::read(dir.join("for-you.json")).unwrap()).unwrap()
    }

    fn source_shelf(plugin: &str, item: &Item) -> KeptShelf {
        KeptShelf {
            artist: "Someone".into(),
            items: vec![
                KeptItem::LibraryTrack { id: 1 },
                KeptItem::Source {
                    plugin: plugin.into(),
                    item: Box::new(item.clone()),
                },
            ],
        }
    }

    /// A source that keeps nothing (`library_storage = "none"`) has its
    /// shelf, and its items on Because You Played, in memory only; what an
    /// older version wrote for it goes at the next start; and nothing of a
    /// source is shown or kept past its `metadata_ttl` (ADR-0037).
    #[test]
    fn sources_that_keep_nothing_stay_in_memory_and_metadata_ttl_holds() {
        use crate::keep::Keep;
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(&dir.path().join("library.sqlite"), &dir.path().join("cache")).unwrap();
        let none = Keep {
            disk: false,
            ttl_ms: Some(60 * 60 * 1000),
        };
        let hour = Keep {
            disk: true,
            ttl_ms: Some(60 * 60 * 1000),
        };
        let policies = Policies::from_rules(&[("spotify", none), ("hourly", hour)]);
        let mut page = ForYou::new(dir.path(), policies.clone(), 0);
        let sources = [
            covered("spotify", None),
            covered("hourly", None),
            covered("full", None),
        ];
        page.refresh(None, &sources, None, 1_000);
        for plugin in ["spotify", "hourly", "full"] {
            page.on_source(plugin, None, Ok::<_, Failure>(vec![item(plugin)]), None, 1_000);
        }
        page.on_because(
            vec![
                source_shelf("spotify", &item("s")),
                source_shelf("full", &item("f")),
            ],
            None,
            1_000,
        );
        // Shown from memory, all of it.
        let shown = page.snapshot(&sources, &library, None, 2_000);
        assert!(shown.sources.iter().all(|s| s.items.len() == 1), "{shown:?}");
        // On disk, nothing of the source that keeps nothing.
        let kept = on_disk(dir.path());
        let plugins: Vec<&str> = kept.sources.iter().map(|s| s.plugin.as_str()).collect();
        assert_eq!(plugins, ["hourly", "full"]);
        let shelf_items: Vec<usize> = kept.because.iter().map(|s| s.items.len()).collect();
        assert_eq!(shelf_items, [1, 2], "its item left out of the shelf on disk");
        assert!(
            !std::fs::read_to_string(dir.path().join("for-you.json"))
                .unwrap()
                .contains("\"spotify\""),
            "no item of it anywhere in the file"
        );

        // An hour later: the hourly source's shelf is neither shown nor fresh.
        let later = 1_000 + 60 * 60 * 1000;
        let shown = page.snapshot(&sources, &library, None, later);
        let counts: Vec<(&str, usize)> = shown
            .sources
            .iter()
            .map(|s| (s.plugin.as_str(), s.items.len()))
            .collect();
        assert_eq!(counts, [("spotify", 0), ("hourly", 0), ("full", 1)]);
        let start = page.refresh(None, &sources, None, later);
        assert!(start.sources.contains(&("hourly".into(), None)), "{start:?}");

        // A file an older version wrote, with the source that keeps nothing in
        // it: that source goes from the file at the next start, and the
        // expired shelf too.
        let mut old = on_disk(dir.path());
        old.sources.push(KeptSource {
            plugin: "spotify".into(),
            account: None,
            items: vec![item("old")],
            refreshed_at_ms: 1_000,
        });
        old.because.push(source_shelf("spotify", &item("old")));
        std::fs::write(dir.path().join("for-you.json"), serde_json::to_vec(&old).unwrap()).unwrap();
        let restarted = ForYou::new(dir.path(), policies, later);
        assert!(restarted.kept_source("spotify", None).is_none());
        assert!(
            restarted.kept_source("hourly", None).is_none(),
            "past its metadata_ttl"
        );
        assert!(restarted.kept_source("full", None).is_some());
        let kept = on_disk(dir.path());
        let plugins: Vec<&str> = kept.sources.iter().map(|s| s.plugin.as_str()).collect();
        assert_eq!(plugins, ["full"], "rewritten without them");
        assert!(kept.because.iter().all(|shelf| {
            shelf
                .items
                .iter()
                .all(|i| !matches!(i, KeptItem::Source { plugin, .. } if plugin == "spotify"))
        }));
    }

    #[test]
    fn because_you_played_needs_real_plays() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(&dir.path().join("library.sqlite"), &dir.path().join("cache")).unwrap();
        // A source song played, with no source to ask and nothing in the
        // library by its artist: no shelf rather than a padded one.
        let played = PlaylistItem::Source {
            plugin: "org.example.source".into(),
            id: "s1".into(),
            meta_json:
                r#"{"plugin":"org.example.source","id":"s1","title":"Song","artist":"Main Artist feat. Guest",
                "album":null,"duration_ms":null,"artwork_url":null,"isrc":null,"artist_id":"ar1"}"#
                    .into(),
        };
        library.record_play(&played, 1_000, true).unwrap();
        let (shelves, from) = make_because(&library, None);
        assert!(shelves.is_empty());
        assert_eq!(from, Some(1_000));
        let seed = seed(&played, None).unwrap();
        assert_eq!(
            (seed.name.as_str(), seed.key.as_str()),
            ("Main Artist", "main artist")
        );
    }
}
