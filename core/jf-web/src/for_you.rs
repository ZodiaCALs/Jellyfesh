//! For You in Jellyfesh Web (ADR-0031 §2), as the core makes it
//! (`jf-core/src/for_you.rs`, the reference). The browser's plugin workers
//! make the calls; this decides what to ask, puts the answers together and
//! keeps the page (the page stores [`ForYou::cache`] and loads it back with
//! [`ForYou::from_cache`]).
//!
//! * One shelf for each source that is ready and declares
//!   `recommendations`: the first page of `recommendations.for-user`
//!   ([`SOURCE_ITEMS`]), titled with its name, kept per account.
//! * Because You Played {artist}: the artists of the latest [`PLAYS`] plays,
//!   newest first ([`seeds`], at most [`SEEDS`]); for each, the library's
//!   albums by the artist (newest first), its songs on none of them, then
//!   the artist's page in the source the song came from (the page asks it
//!   with `catalog.browse` on the artist), less what the library showed and
//!   the song played ([`because`]). A shelf of fewer than [`MIN_ITEMS`] is
//!   left out; at most [`SHELVES`].
//! * [`ForYou::refresh`] says what to ask when the page opens: a source's
//!   shelf older than [`STALE_MS`], never loaded or failed; Because You
//!   Played after a play since it was made, or after [`STALE_MS`]. With a
//!   source (Try Again), that source at once.

use std::collections::{HashMap, HashSet};

use jf_plugin_model::merge::{SongKey, normalize_title, primary_artist, primary_artist_name};
use jf_plugin_model::{Item, ItemKind};
use serde::{Deserialize, Serialize};

use crate::collections::{ItemStats, LIBRARY};
use crate::library::{Library, normalize};

/// Items on a source's shelf.
pub const SOURCE_ITEMS: u32 = 20;
/// A shelf older than this is asked again when the page opens.
pub const STALE_MS: i64 = 30 * 60 * 1000;
/// How long a source has for its recommendations or an artist's page, ms.
pub const CALL_MS: u32 = 25_000;
/// Latest plays Because You Played looks at.
pub const PLAYS: usize = 50;
/// Artists Because You Played tries, newest first.
pub const SEEDS: usize = 8;
/// Because You Played shelves at most.
pub const SHELVES: usize = 4;
/// Items a Because You Played shelf needs.
pub const MIN_ITEMS: usize = 3;
/// Items on a Because You Played shelf at most.
pub const SHELF_ITEMS: usize = 20;

/// An artist a Because You Played shelf may be made for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seed {
    /// As the play names them ("Because You Played {artist}").
    pub artist: String,
    /// The source to ask for the artist's page, when the song came from one
    /// that gave the artist's id.
    pub page: Option<ArtistPage>,
    /// The song played, left out of the shelf (a library key, or the
    /// source's id).
    pub played: String,
}

/// Where an artist's page is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistPage {
    pub plugin: String,
    pub artist_id: String,
}

/// The artists of the latest plays, newest first, each once.
pub fn seeds(plays: &[ItemStats]) -> Vec<Seed> {
    let mut seen = HashSet::new();
    let mut seeds = Vec::new();
    for stats in plays.iter().take(PLAYS) {
        let Some(artist) = stats.item.artist.as_deref() else {
            continue;
        };
        let name = primary_artist_name(artist).to_owned();
        let key = primary_artist(&name);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        let page = (stats.plugin != LIBRARY)
            .then(|| stats.item.artist_id.clone())
            .flatten()
            .map(|artist_id| ArtistPage {
                plugin: stats.plugin.clone(),
                artist_id,
            });
        seeds.push(Seed {
            artist: name,
            page,
            played: stats.item.id.clone(),
        });
        if seeds.len() == SEEDS {
            break;
        }
    }
    seeds
}

/// An item of a Because You Played shelf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShelfItem {
    /// A library album, by its id.
    Album { id: String },
    /// A library song, by its key.
    Track { key: String },
    /// A source's item.
    Source { plugin: String, item: Box<Item> },
}

/// A Because You Played shelf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    pub artist: String,
    pub items: Vec<ShelfItem>,
}

/// The Because You Played shelves for `seeds`, with the artist pages the
/// page asked for (`pages`: by seed index, the items `catalog.browse`
/// gave).
pub fn because(seeds: &[Seed], library: &mut Library, pages: &HashMap<usize, Vec<Item>>) -> Vec<Shelf> {
    let mut shelves = Vec::new();
    for (index, seed) in seeds.iter().enumerate() {
        if shelves.len() == SHELVES {
            break;
        }
        let mut items = Vec::new();
        let mut albums_shown = HashSet::new();
        let mut songs_shown = HashSet::new();
        if let Some((_, albums, tracks)) = library.artist(&normalize(&seed.artist)) {
            let album_ids: HashSet<String> = albums.iter().map(|a| a.id.clone()).collect();
            for album in albums.iter().rev().take(SHELF_ITEMS) {
                albums_shown.insert(normalize_title(&album.title));
                items.push(ShelfItem::Album { id: album.id.clone() });
            }
            for track in tracks {
                if items.len() >= SHELF_ITEMS {
                    break;
                }
                if track.key == seed.played || track.album_id.as_ref().is_some_and(|a| album_ids.contains(a))
                {
                    continue;
                }
                if let Some(key) = SongKey::new(&track.title, track.artist.as_deref(), None) {
                    songs_shown.insert(key);
                }
                items.push(ShelfItem::Track { key: track.key });
            }
        }
        if let (Some(page), Some(found)) = (&seed.page, pages.get(&index)) {
            for item in found {
                if items.len() >= SHELF_ITEMS {
                    break;
                }
                let repeated = match item.kind {
                    ItemKind::Track => {
                        item.id == seed.played
                            || SongKey::new(&item.title, item.artist.as_deref(), None)
                                .is_some_and(|k| songs_shown.contains(&k))
                    }
                    ItemKind::Album => albums_shown.contains(&normalize_title(&item.title)),
                    _ => false,
                };
                if !repeated {
                    items.push(ShelfItem::Source {
                        plugin: page.plugin.clone(),
                        item: Box::new(item.clone()),
                    });
                }
            }
        }
        if items.len() >= MIN_ITEMS {
            shelves.push(Shelf {
                artist: seed.artist.clone(),
                items,
            });
        }
    }
    shelves
}

/// A source the page covers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Covered {
    pub plugin: String,
    pub name: String,
    #[serde(default)]
    pub attribution: Option<String>,
    #[serde(default)]
    pub account: Option<String>,
    /// The plugin's version: a source that does not recommend is asked
    /// again once it changes.
    #[serde(default)]
    pub version: String,
}

/// A source whose `for-user` answered `unsupported`, for one account and
/// plugin version: no shelf and no asking until the version changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Unsupported {
    plugin: String,
    account: Option<String>,
    version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct KeptSource {
    plugin: String,
    account: Option<String>,
    items: Vec<Item>,
    refreshed_at_ms: i64,
}

/// A source's shelf as the page shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceShelf {
    pub plugin: String,
    pub name: String,
    pub attribution: Option<String>,
    pub items: Vec<Item>,
    pub refreshed_at_ms: Option<i64>,
    pub loading: bool,
    pub error: Option<String>,
}

/// The page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub sources: Vec<SourceShelf>,
    pub because: Vec<Shelf>,
    pub because_loading: bool,
    pub because_refreshed_at_ms: Option<i64>,
}

/// What a refresh should ask.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Start {
    /// Sources to ask `recommendations.for-user` of.
    pub sources: Vec<String>,
    /// Make Because You Played again ([`seeds`], the artist pages, [`because`]).
    pub because: bool,
}

/// For You's state, kept by the page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ForYou {
    #[serde(default)]
    sources: Vec<KeptSource>,
    #[serde(default)]
    because: Vec<Shelf>,
    #[serde(default)]
    because_made_at_ms: Option<i64>,
    #[serde(default)]
    because_from_ms: Option<i64>,
    #[serde(default)]
    unsupported: Vec<Unsupported>,
    /// Sources being asked, with the account and the plugin's version.
    #[serde(skip)]
    loading: HashMap<String, (Option<String>, String)>,
    #[serde(skip)]
    errors: HashMap<String, String>,
    #[serde(skip)]
    because_loading: bool,
}

impl ForYou {
    /// The page kept as `text` (empty when unreadable).
    pub fn from_cache(text: &str) -> ForYou {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// What to store.
    pub fn cache(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn unsupported(&self, source: &Covered) -> bool {
        self.unsupported
            .iter()
            .any(|u| u.plugin == source.plugin && u.account == source.account && u.version == source.version)
    }

    fn kept(&self, plugin: &str, account: Option<&str>) -> Option<&KeptSource> {
        self.sources
            .iter()
            .find(|s| s.plugin == plugin && s.account.as_deref() == account)
    }

    /// What to ask now: see the module docs. Marks it loading.
    pub fn refresh(
        &mut self,
        plugin: Option<&str>,
        covered: &[Covered],
        newest_play_ms: Option<i64>,
        now_ms: i64,
    ) -> Start {
        self.start(plugin, covered, newest_play_ms, now_ms, false)
    }

    /// What the page's Refresh asks (ADR-0044), as the core's: every source's shelf and Because
    /// You Played, however new, except what is loading already and the sources that do not
    /// recommend for the person.
    pub fn refresh_everything(&mut self, covered: &[Covered], now_ms: i64) -> Start {
        self.start(None, covered, None, now_ms, true)
    }

    /// Something is loading: a source's shelf, or Because You Played.
    pub fn busy(&self) -> bool {
        !self.loading.is_empty() || self.because_loading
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
                .kept(&source.plugin, source.account.as_deref())
                .is_some_and(|k| now_ms - k.refreshed_at_ms < STALE_MS);
            if everything || plugin.is_some() || !fresh || self.errors.contains_key(&source.plugin) {
                start.sources.push(source.plugin.clone());
                self.loading.insert(
                    source.plugin.clone(),
                    (source.account.clone(), source.version.clone()),
                );
                self.errors.remove(&source.plugin);
            }
        }
        if plugin.is_none() && !self.because_loading {
            start.because = everything
                || self
                    .because_made_at_ms
                    .is_none_or(|made| now_ms - made >= STALE_MS)
                || newest_play_ms != self.because_from_ms;
            self.because_loading = start.because;
        }
        start
    }

    /// A source answered for `account` (dropped when another account is
    /// shown by now).
    pub fn on_source(
        &mut self,
        plugin: &str,
        account: Option<String>,
        result: Result<Vec<Item>, String>,
        active: Option<&str>,
        now_ms: i64,
    ) {
        if self
            .loading
            .get(plugin)
            .is_some_and(|(asked, _)| *asked == account)
        {
            self.loading.remove(plugin);
        }
        if account.as_deref() != active {
            return;
        }
        match result {
            Ok(mut items) => {
                items.truncate(SOURCE_ITEMS as usize);
                self.errors.remove(plugin);
                self.sources
                    .retain(|s| !(s.plugin == plugin && s.account == account));
                self.sources.push(KeptSource {
                    plugin: plugin.to_owned(),
                    account,
                    items,
                    refreshed_at_ms: now_ms,
                });
            }
            Err(error) => {
                self.errors.insert(plugin.to_owned(), error);
            }
        }
    }

    /// A source's `for-user` answered `unsupported` for `account`: it has no
    /// shelf, and is not asked again until its plugin's version changes.
    pub fn on_unsupported(&mut self, plugin: &str, account: Option<String>, active: Option<&str>) {
        let version = match self.loading.get(plugin) {
            Some((asked, version)) if *asked == account => version.clone(),
            _ => return,
        };
        self.loading.remove(plugin);
        self.errors.remove(plugin);
        if account.as_deref() != active {
            return;
        }
        self.sources
            .retain(|s| !(s.plugin == plugin && s.account == account));
        self.unsupported
            .retain(|u| !(u.plugin == plugin && u.account == account));
        self.unsupported.push(Unsupported {
            plugin: plugin.to_owned(),
            account,
            version,
        });
    }

    /// Because You Played was made from plays up to `from_ms`.
    pub fn on_because(&mut self, shelves: Vec<Shelf>, from_ms: Option<i64>, now_ms: i64) {
        self.because_loading = false;
        self.because = shelves;
        self.because_made_at_ms = Some(now_ms);
        self.because_from_ms = from_ms;
    }

    /// Drops a signed-out account's shelf.
    pub fn forget(&mut self, plugin: &str, account: Option<&str>) {
        self.sources
            .retain(|s| !(s.plugin == plugin && s.account.as_deref() == account));
        self.unsupported
            .retain(|u| !(u.plugin == plugin && u.account.as_deref() == account));
    }

    /// The page for the sources covered now.
    pub fn view(&self, covered: &[Covered]) -> View {
        View {
            sources: covered
                .iter()
                .filter(|source| !self.unsupported(source))
                .map(|source| {
                    let kept = self.kept(&source.plugin, source.account.as_deref());
                    SourceShelf {
                        plugin: source.plugin.clone(),
                        name: source.name.clone(),
                        attribution: source.attribution.clone(),
                        items: kept.map(|k| k.items.clone()).unwrap_or_default(),
                        refreshed_at_ms: kept.map(|k| k.refreshed_at_ms),
                        loading: self.loading.contains_key(&source.plugin),
                        error: self.errors.get(&source.plugin).cloned(),
                    }
                })
                .collect(),
            because: self.because.clone(),
            because_loading: self.because_loading,
            because_refreshed_at_ms: self.because_made_at_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: ItemKind, title: &str, artist: Option<&str>, artist_id: Option<&str>) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": kind, "title": title, "artist": artist, "album": null, "album_id": null,
            "artist_id": artist_id, "duration_ms": null, "track_number": null, "disc_number": null,
            "year": null, "child_count": null, "isrc": null, "artwork": null, "explicit": false,
            "playable": true, "unplayable": null
        }))
        .unwrap()
    }

    fn played(plugin: &str, item: Item, at: i64) -> ItemStats {
        ItemStats {
            plugin: plugin.into(),
            item,
            favorite: false,
            favorited_at_ms: None,
            play_count: 1,
            skip_count: 0,
            last_played_ms: Some(at),
        }
    }

    #[test]
    fn seeds_are_the_newest_artists_once() {
        let plays = vec![
            played(
                "p",
                item("s1", ItemKind::Track, "A", Some("Main feat. Guest"), Some("ar1")),
                3,
            ),
            played(
                LIBRARY,
                item("m/x.flac", ItemKind::Track, "B", Some("MAIN"), None),
                2,
            ),
            played(
                LIBRARY,
                item("m/y.flac", ItemKind::Track, "C", Some("Other"), None),
                1,
            ),
            played(LIBRARY, item("m/z.flac", ItemKind::Track, "D", None, None), 0),
        ];
        let seeds = seeds(&plays);
        assert_eq!(seeds.len(), 2);
        assert_eq!(seeds[0].artist, "Main");
        assert_eq!(
            seeds[0].page,
            Some(ArtistPage {
                plugin: "p".into(),
                artist_id: "ar1".into()
            })
        );
        assert_eq!(
            (seeds[1].artist.as_str(), seeds[1].page.is_none()),
            ("Other", true)
        );
    }

    #[test]
    fn shelves_come_from_the_artist_page_less_repeats_and_never_padded() {
        let mut library = Library::new();
        let seeds = vec![
            Seed {
                artist: "Main".into(),
                page: Some(ArtistPage {
                    plugin: "p".into(),
                    artist_id: "ar1".into(),
                }),
                played: "s1".into(),
            },
            Seed {
                artist: "Lonely".into(),
                page: None,
                played: "m/q.flac".into(),
            },
        ];
        let page = vec![
            item("s1", ItemKind::Track, "Played", Some("Main"), None),
            item("s2", ItemKind::Track, "Two", Some("Main"), None),
            item("s3", ItemKind::Track, "Three", Some("Main"), None),
            item("al1", ItemKind::Album, "Album", Some("Main"), None),
        ];
        let shelves = because(&seeds, &mut library, &HashMap::from([(0, page)]));
        assert_eq!(shelves.len(), 1, "the second artist has nothing: no shelf");
        assert_eq!(shelves[0].artist, "Main");
        let ids: Vec<&str> = shelves[0]
            .items
            .iter()
            .map(|i| match i {
                ShelfItem::Source { item, .. } => item.id.as_str(),
                _ => "library",
            })
            .collect();
        assert_eq!(ids, ["s2", "s3", "al1"]);
    }

    #[test]
    fn a_source_that_does_not_recommend_has_no_shelf_until_it_changes() {
        let covered = |version: &str| Covered {
            plugin: "jellyfin".into(),
            name: "Jellyfin".into(),
            attribution: None,
            account: Some("a1".into()),
            version: version.into(),
        };
        let mut page = ForYou::default();
        assert_eq!(
            page.refresh(None, &[covered("1.0.0")], None, 1_000).sources.len(),
            1
        );
        page.on_unsupported("jellyfin", Some("a1".into()), Some("a1"));
        assert!(page.view(&[covered("1.0.0")]).sources.is_empty(), "no shelf");
        let mut kept = ForYou::from_cache(&page.cache());
        assert!(
            kept.refresh(None, &[covered("1.0.0")], None, 1_000 + STALE_MS)
                .sources
                .is_empty()
        );
        // A new version is asked again, and another error keeps its shelf with Try Again.
        let start = kept.refresh(None, &[covered("1.1.0")], None, 2_000);
        assert_eq!(start.sources, vec!["jellyfin".to_owned()]);
        kept.on_source(
            "jellyfin",
            Some("a1".into()),
            Err("offline".into()),
            Some("a1"),
            2_000,
        );
        let view = kept.view(&[covered("1.1.0")]);
        assert_eq!(view.sources[0].error.as_deref(), Some("offline"));
    }

    #[test]
    fn refreshes_what_is_stale_per_account() {
        let covered = vec![Covered {
            plugin: "p".into(),
            name: "P".into(),
            attribution: None,
            account: Some("a1".into()),
            version: "1.0.0".into(),
        }];
        let mut page = ForYou::default();
        let start = page.refresh(None, &covered, None, 1_000);
        assert_eq!(
            start,
            Start {
                sources: vec!["p".into()],
                because: true
            }
        );
        page.on_source(
            "p",
            Some("a1".into()),
            Ok(vec![item("1", ItemKind::Track, "S", None, None)]),
            Some("a1"),
            1_000,
        );
        page.on_because(Vec::new(), None, 1_000);
        assert_eq!(page.refresh(None, &covered, None, 2_000), Start::default());
        let kept = ForYou::from_cache(&page.cache());
        assert_eq!(kept.view(&covered).sources[0].items.len(), 1);
        assert!(
            page.refresh(None, &covered, Some(5), 2_000).because,
            "a play since"
        );
        assert_eq!(
            page.refresh(Some("p"), &covered, Some(5), 2_000).sources,
            vec!["p".to_owned()]
        );
    }

    /// The page's Refresh (ADR-0044) asks everything, however new, but not what is loading; it
    /// is busy until every part answered, as the core's.
    #[test]
    fn the_pages_refresh_asks_everything_however_new() {
        let covered = vec![Covered {
            plugin: "p".into(),
            name: "P".into(),
            attribution: None,
            account: None,
            version: "1.0.0".into(),
        }];
        let mut page = ForYou::default();
        page.refresh(None, &covered, None, 1_000);
        assert!(page.busy());
        page.on_source("p", None, Ok(Vec::new()), None, 1_000);
        page.on_because(Vec::new(), None, 1_000);
        assert!(!page.busy());
        assert_eq!(
            page.refresh(None, &covered, None, 2_000),
            Start::default(),
            "new: nothing"
        );
        let start = page.refresh_everything(&covered, 2_000);
        assert_eq!(
            start,
            Start {
                sources: vec!["p".into()],
                because: true
            }
        );
        assert!(page.busy());
        assert_eq!(
            page.refresh_everything(&covered, 2_001),
            Start::default(),
            "what is loading is waited for, not asked again"
        );
    }
}
