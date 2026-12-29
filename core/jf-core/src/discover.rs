//! Discover pages (ADR-0022 §2).
//!
//! A source with a `discover` export gives its own shelves. For one
//! without, the core puts a page together from what the source has: "For
//! You" from `recommendations.for-user`, then a shelf for each of the first
//! folders, playlists and albums its browse root lists (See All browses
//! them). The library's page has Recently Added, Most Played and
//! Rediscover (songs played often, but not for a while). Each source's page
//! holds only its own items, as its content policy asks; items the service
//! will not play here stay marked unplayable.
//!
//! A source's last page is kept ([`KeptPages`], ADR-0037) and answers the
//! next `Discover` at once; the fresh page follows when it differs, and a
//! refresh that fails leaves the last page showing.

use std::collections::HashSet;
use std::time::Duration;

use jf_library::{Library, PlaylistItem};
use jf_plugin_host::patience::{Hold, Patience};
use jf_plugin_host::{self as host, CallError, Capability};

use crate::sources::{Ctx, LIBRARY, source_item};
use crate::types::{CommandId, DiscoverPage, ItemKind, Shelf, ShelfStyle, SourceItem};

/// How long one plugin call for a Discover page may take.
const CALL_WAIT: Duration = Duration::from_secs(25);
/// Items on a shelf the core puts together.
const SHELF_ITEMS: u32 = 20;
/// Root folders made into shelves.
const ROOT_SHELVES: usize = 6;
/// Songs not played for this long can be rediscovered.
const REDISCOVER_AFTER_MS: i64 = 60 * 24 * 60 * 60 * 1000;

/// Asks a source, and again for a few seconds while it is busy or out of reach (ADR-0053).
fn ask<T>(
    ctx: &Ctx,
    plugin: &str,
    patience: &mut Patience,
    call: impl Fn(&host::PluginHost) -> host::Reply<T>,
) -> Result<T, CallError> {
    let ask = || {
        call(&ctx.host)
            .recv_timeout(CALL_WAIT)
            .unwrap_or(Err(CallError::Timeout))
    };
    ctx.patiently(plugin, patience, || false, ask)
}

fn shelf_style(style: host::ShelfStyle) -> ShelfStyle {
    match style {
        host::ShelfStyle::Row => ShelfStyle::Row,
        host::ShelfStyle::Grid => ShelfStyle::Grid,
        host::ShelfStyle::Chart => ShelfStyle::Chart,
    }
}

/// A source's shelves as its plugin gave them (or as the core made them
/// from its recommendations and browse root), with the page's error when
/// there are none to show. Blocks on the plugin's calls.
pub(crate) fn source_shelves(ctx: &Ctx, plugin: &str) -> (Vec<host::Shelf>, Option<String>) {
    let host = &ctx.host;
    let Some(info) = host.plugin(plugin) else {
        return (Vec::new(), Some(format!("the source {plugin} is not installed")));
    };
    let mut patience = Patience::short();
    if info.capabilities.contains(&Capability::Discover) {
        match ask(ctx, plugin, &mut patience, |host| host.discover(plugin)) {
            Ok(shelves) => {
                return (
                    shelves.into_iter().filter(|s| !s.items.is_empty()).collect(),
                    None,
                );
            }
            // Making one takes many more requests, of a source that has too many already.
            Err(e) if Hold::of(&e).is_some() => return (Vec::new(), Some(ctx.failure(plugin, &e))),
            Err(e) => tracing::info!(%plugin, error = %e, "no Discover page from the plugin; making one"),
        }
    }
    let mut shelves = Vec::new();
    let mut errors = Vec::new();
    let first = |limit| host::PageRequest { cursor: None, limit };
    if info.capabilities.contains(&Capability::Recommendations) {
        match ask(ctx, plugin, &mut patience, |host| {
            host.recommendations_for_user(plugin, first(SHELF_ITEMS))
        }) {
            Ok(found) if !found.items.is_empty() => shelves.push(host::Shelf {
                id: "for_you".into(),
                title: "For You".into(),
                style: host::ShelfStyle::Row,
                items: found.items,
                more: None,
            }),
            Ok(_) => {}
            Err(e) => errors.push(ctx.failure(plugin, &e)),
        }
    }
    if info.capabilities.contains(&Capability::Browse) {
        match ask(ctx, plugin, &mut patience, |host| {
            host.browse(plugin, None, first(50))
        }) {
            Ok(root) => {
                ctx.remember(plugin, &root.items);
                let (folders, loose): (Vec<host::Item>, Vec<host::Item>) = root
                    .items
                    .into_iter()
                    .partition(|i| matches!(i.kind, host::ItemKind::Folder | host::ItemKind::Playlist));
                for folder in folders.into_iter().take(ROOT_SHELVES) {
                    match ask(ctx, plugin, &mut patience, |host| {
                        host.browse(plugin, Some(folder.clone()), first(SHELF_ITEMS))
                    }) {
                        Ok(found) if !found.items.is_empty() => shelves.push(host::Shelf {
                            id: folder.id.clone(),
                            title: folder.title.clone(),
                            style: host::ShelfStyle::Row,
                            items: found.items,
                            more: Some(folder.id),
                        }),
                        Ok(_) => {}
                        Err(e) => errors.push(ctx.failure(plugin, &e)),
                    }
                }
                if !loose.is_empty() {
                    shelves.push(host::Shelf {
                        id: "browse".into(),
                        title: info.name.clone(),
                        style: host::ShelfStyle::Grid,
                        items: loose,
                        more: None,
                    });
                }
            }
            Err(e) => errors.push(ctx.failure(plugin, &e)),
        }
    }
    let error = shelves.is_empty().then(|| {
        errors
            .into_iter()
            .next()
            .unwrap_or_else(|| format!("{} has nothing to discover", info.name))
    });
    (shelves, error)
}

/// A source's shelves as the page the apps show; the items are remembered,
/// so playing them and See All pass them back whole.
pub(crate) fn page_of(ctx: &Ctx, plugin: &str, request: CommandId, shelves: &[host::Shelf]) -> DiscoverPage {
    let links = ctx.links(plugin);
    let shelves = shelves
        .iter()
        .map(|s| {
            ctx.remember(plugin, &s.items);
            Shelf {
                id: s.id.clone(),
                title: s.title.clone(),
                style: shelf_style(s.style),
                items: s
                    .items
                    .iter()
                    .map(|i| source_item(plugin, i, &links, ctx.finished()))
                    .collect(),
                more: s.more.clone(),
            }
        })
        .collect();
    DiscoverPage {
        request,
        source: plugin.to_owned(),
        shelves,
        error: None,
    }
}

/// The last Discover page of each source and account (ADR-0037), shown at
/// once the next time it is asked for while a fresh one is fetched: in
/// memory, and on disk (`<cache_dir>/discover/<plugin>/<account>.json`)
/// unless the source's content policy keeps nothing (`library_storage =
/// "none"`). A page older than the source's `metadata_ttl` is never shown.
/// A source signed out of, or uninstalled, loses its pages.
#[derive(Debug)]
pub(crate) struct KeptPages {
    dir: std::path::PathBuf,
    memory: std::sync::Mutex<std::collections::HashMap<(String, String), KeptPage>>,
}

/// A source's shelves, and when they came (ms since the epoch).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeptPage {
    pub shelves: Vec<host::Shelf>,
    pub at_ms: i64,
}

/// The file name of the pages of a source without accounts.
const NO_ACCOUNT: &str = "none";

impl KeptPages {
    pub(crate) fn new(cache_dir: &std::path::Path) -> KeptPages {
        KeptPages {
            dir: cache_dir.join("discover"),
            memory: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// The source's active account (`none` without accounts), its content
    /// policy, and its accounts.
    fn account(info: &host::PluginInfo) -> String {
        info.accounts
            .iter()
            .find(|a| a.active)
            .map_or_else(|| NO_ACCOUNT.to_owned(), |a| a.id.clone())
    }

    fn file(&self, plugin: &str, account: &str) -> std::path::PathBuf {
        self.dir.join(plugin).join(format!("{account}.json"))
    }

    /// The page kept for the source's active account, if one may be shown.
    pub(crate) fn get(&self, info: &host::PluginInfo, now_ms: i64) -> Option<KeptPage> {
        self.forget_gone(info);
        let account = Self::account(info);
        let key = (info.id.clone(), account.clone());
        let mut memory = self.memory.lock().unwrap_or_else(|e| e.into_inner());
        let kept = match memory.get(&key) {
            Some(kept) => Some(kept.clone()),
            None if info.content_policy.library_storage != host::LibraryStorage::None => {
                let read = std::fs::read(self.file(&info.id, &account))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<KeptPage>(&bytes).ok());
                if let Some(page) = &read {
                    memory.insert(key.clone(), page.clone());
                }
                read
            }
            None => None,
        }?;
        let fresh = info.content_policy.metadata_ttl_secs.is_none_or(|ttl| {
            now_ms.saturating_sub(kept.at_ms) < i64::try_from(ttl).unwrap_or(i64::MAX).saturating_mul(1000)
        });
        if !fresh {
            memory.remove(&key);
            let _ = std::fs::remove_file(self.file(&info.id, &account));
            return None;
        }
        Some(kept)
    }

    /// Keeps the source's page for its active account.
    pub(crate) fn put(&self, info: &host::PluginInfo, page: KeptPage) {
        let account = Self::account(info);
        if info.content_policy.library_storage != host::LibraryStorage::None {
            match serde_json::to_vec(&page) {
                Ok(bytes) => {
                    if let Err(error) = crate::sources::write_atomic(&self.file(&info.id, &account), &bytes) {
                        tracing::info!(%error, "a Discover page could not be kept");
                    }
                }
                Err(error) => tracing::info!(%error, "a Discover page could not be kept"),
            }
        }
        self.memory
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((info.id.clone(), account), page);
    }

    /// Drops the pages of accounts the source no longer has (signed out).
    fn forget_gone(&self, info: &host::PluginInfo) {
        let known = |account: &str| account == NO_ACCOUNT || info.accounts.iter().any(|a| a.id == account);
        self.memory
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(plugin, account), _| plugin != &info.id || known(account));
        let Ok(entries) = std::fs::read_dir(self.dir.join(&info.id)) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let account = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            if !known(&account) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    /// Drops a source's pages (it was uninstalled).
    pub(crate) fn forget_plugin(&self, plugin: &str) {
        self.memory
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(kept, _), _| kept != plugin);
        let _ = std::fs::remove_dir_all(self.dir.join(plugin));
    }
}

pub(crate) fn track_row(track: &jf_library::Track) -> SourceItem {
    SourceItem {
        source: LIBRARY.into(),
        kind: ItemKind::Track,
        id: track.id.to_string(),
        title: track.title.clone(),
        subtitle: track.artist.clone(),
        album: track.album.clone(),
        duration_ms: track.duration_ms,
        artwork: None,
        artwork_hash: track.artwork_hash.clone(),
        playable: true,
        unplayable_reason: None,
        track: Some(jf_session::TrackRef::Library(track.id)),
        also_in: Vec::new(),
        link: None,
        artist_id: None,
        album_id: None,
        downloaded: false,
    }
}

pub(crate) fn album_row(album: &jf_library::Album) -> SourceItem {
    SourceItem {
        source: LIBRARY.into(),
        kind: ItemKind::Album,
        id: album.id.to_string(),
        title: album.title.clone(),
        subtitle: album.album_artist.clone(),
        album: None,
        duration_ms: None,
        artwork: None,
        artwork_hash: album.artwork_hash.clone(),
        playable: true,
        unplayable_reason: None,
        track: None,
        also_in: Vec::new(),
        link: None,
        artist_id: None,
        album_id: None,
        downloaded: false,
    }
}

/// The library's Discover page.
pub(crate) fn library_page(library: &Library, request: CommandId, now_ms: i64) -> DiscoverPage {
    let mut shelves = Vec::new();
    let mut error = None;
    // Recently Added: the albums of the newest songs, newest first.
    match library.recently_added(200) {
        Ok(tracks) => {
            let mut seen = HashSet::new();
            let mut items = Vec::new();
            for track in &tracks {
                let row = match track.album_id {
                    Some(album) if seen.insert(album) => match library.album(album) {
                        Ok(Some(album)) => album_row(&album),
                        _ => continue,
                    },
                    Some(_) => continue,
                    None => track_row(track),
                };
                items.push(row);
                if items.len() == SHELF_ITEMS as usize {
                    break;
                }
            }
            if !items.is_empty() {
                shelves.push(Shelf {
                    id: "recently_added".into(),
                    title: "Recently Added".into(),
                    style: ShelfStyle::Row,
                    items,
                    more: None,
                });
            }
        }
        Err(e) => error = Some(e.to_string()),
    }
    match library.most_played(200) {
        Ok(stats) => {
            let library_track = |s: &jf_library::ItemStats| match (&s.item, &s.track) {
                (PlaylistItem::Library(_), Some(track)) | (PlaylistItem::File(_), Some(track)) => {
                    Some(track.clone())
                }
                _ => None,
            };
            let most: Vec<SourceItem> = stats
                .iter()
                .filter(|s| s.play_count > 0)
                .filter_map(library_track)
                .take(SHELF_ITEMS as usize)
                .map(|t| track_row(&t))
                .collect();
            // Rediscover: played at least twice, but not in the last two months.
            let rediscover: Vec<SourceItem> = stats
                .iter()
                .filter(|s| s.play_count >= 2)
                .filter(|s| {
                    s.last_played_ms
                        .is_some_and(|at| now_ms - at > REDISCOVER_AFTER_MS)
                })
                .filter_map(library_track)
                .map(|t| track_row(&t))
                .take(SHELF_ITEMS as usize)
                .collect();
            if !most.is_empty() {
                shelves.push(Shelf {
                    id: "most_played".into(),
                    title: "Most Played".into(),
                    style: ShelfStyle::Chart,
                    items: most,
                    more: None,
                });
            }
            if !rediscover.is_empty() {
                shelves.push(Shelf {
                    id: "rediscover".into(),
                    title: "Rediscover".into(),
                    style: ShelfStyle::Row,
                    items: rediscover,
                    more: None,
                });
            }
        }
        Err(e) => error = error.or(Some(e.to_string())),
    }
    DiscoverPage {
        request,
        source: LIBRARY.into(),
        shelves,
        error,
    }
}
