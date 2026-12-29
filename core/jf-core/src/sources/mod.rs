//! Online sources: the plugin host inside the core (ADR-0003, ADR-0004,
//! ADR-0012, ADR-0015; `docs/architecture.md` section 10).
//!
//! The actor owns a [`Sources`]: the [`PluginHost`] (plugins in
//! `<data>/plugins`, compiled plugins kept in `<cache>/plugins/compiled`), the
//! secret store selection, the consent file (Allow Unofficial Plugins'
//! warning, ADR-0033), the `Sources` slice and the logins in progress. Nothing here blocks the actor: plugin calls
//! answer on channels, and whoever waits for them is a helper thread.
//!
//! | Thread | Does |
//! | --- | --- |
//! | `jf-sources` | installs, uninstalls (compiling, keystore deletes) and logouts, in order |
//! | `jf-search` | fans a search out to the sources and merges the answers ([`search`]) |
//! | `jf-browse`, `jf-collection` (one per request) | catalogue pages, every page of an album or playlist |
//! | `jf-resolve` (one per track) | turns a source track into a stream URL for the engine |
//! | `jf-login` (one per login) | forwards a login's steps as `Event::Auth` |
//! | `jf-secrets` (once) | checks the keystore |
//!
//! Helpers report back to the actor with [`SourcesMsg`] when the actor has to
//! act (the queue, the slice), and emit events directly otherwise (search
//! results, browse pages, login steps).
//!
//! Plugins get their items back whole: every item the core lists is
//! remembered (by plugin and id, for this run), so `Browse` and
//! `Collection::Source` can pass a node id and the plugin still receives
//! the record it described, kind and all.

mod convert;
mod fetch;
mod search;

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use jf_engine::{HttpSource, StreamResolver};
use jf_lyrics::LyricDoc;
use jf_plugin_host::presets;
use jf_plugin_host::trust::TrustList;
use jf_plugin_host::{
    AuthFlow, CallError, Capability, FieldValue, HostConfig, HostError, ImageRef, Item, ItemKind as HostKind,
    PageRequest, PlaybackMode, PluginHost, Reply,
};
use jf_session::{SourceTrack, TrackRef};

pub(crate) use convert::{
    Answer, LIBRARY, http_source, library_answer, lyrics_format, ready, source_item, source_track,
    track_item, unplayable_reason,
};
pub(crate) use fetch::{agent as http_agent, image as fetch_image};

/// The core's kind for a plugin item's kind.
pub(crate) fn item_kind(kind: HostKind) -> crate::types::ItemKind {
    convert::kind(kind)
}

/// An item that only has an id and a kind (its title is the id).
pub(crate) fn bare_item(id: &str, kind: HostKind) -> Item {
    convert::bare(id, kind, id)
}
pub(crate) use search::{SearchJob, groups as search_groups};

use crate::CoreError;
use crate::actor::{Msg, Shared};
use crate::secrets::{Check, Selection};
use crate::types::{
    AuthMethod, AuthUpdate, BrowseUpdate, CommandId, Config, Event, SearchUpdate, SourcesSnapshot,
};

/// Longest the core waits for a stream URL (the plugin's own deadline is
/// 10 s; a call may also wait behind the plugin's other calls).
const RESOLVE_WAIT: Duration = Duration::from_secs(25);
/// Longest a browse page, lyrics or artwork call may take.
const CALL_WAIT: Duration = Duration::from_secs(25);
/// Longest a logout may take (a login step's budget is 30 s).
const LOGOUT_WAIT: Duration = Duration::from_secs(45);
/// Items per browse page.
const BROWSE_PAGE: u32 = 100;
/// Results per Show More page (ADR-0024 §4: 20 per kind).
const SEARCH_MORE_PAGE: u32 = 20;
/// Pages fetched to reach a page whose cursor is not known yet.
const MAX_CATCH_UP: usize = 20;
/// Items per page, pages and items when fetching a whole collection, and
/// albums of an artist.
const COLLECTION_PAGE: u32 = 200;
const COLLECTION_PAGES: usize = 50;
const COLLECTION_ITEMS: usize = 10_000;
const COLLECTION_ALBUMS: usize = 50;
/// Items remembered per generation (two generations are kept).
const ITEM_CACHE: usize = 10_000;
/// Resolved streams kept, and source items the URL refresher knows.
const STREAM_CACHE: usize = 32;
/// A stream URL that expires within this is resolved again before playing.
const EXPIRY_MARGIN_MS: i64 = 60_000;
/// Browse cursor tables kept.
const CURSOR_TABLES: usize = 64;
/// The artwork size asked of a plugin for theme colours and backdrops.
pub(crate) const ARTWORK_SIZE: u32 = 600;

/// Kinds a browse node is, most likely first (an id two kinds share).
const NODE_KINDS: &[HostKind] = &[
    HostKind::Album,
    HostKind::Playlist,
    HostKind::Artist,
    HostKind::Folder,
    HostKind::Track,
];

/// What source helpers tell the actor.
#[derive(Debug)]
pub(crate) enum SourcesMsg {
    /// A management job finished.
    Done {
        id: CommandId,
        result: Result<Done, String>,
    },
    /// Something may have changed the slice (a call that broke the plugin's
    /// limits, a plugin turned off): publish it if it did.
    Refresh,
    /// A login ended (logged in, failed or cancelled).
    LoginEnded { flow: u64 },
    /// A source track's stream URL, or why there is none.
    Resolved {
        uid: u64,
        /// The app's level when it was asked for: a result for a level
        /// changed meanwhile is asked for again.
        asked: crate::types::StreamingQuality,
        result: Result<(HttpSource, StreamFacts), String>,
    },
    /// The items of a collection to queue: all of them, or (to play) the
    /// first pages, with the rest following as `CollectionMore`.
    Collection {
        id: CommandId,
        plugin: String,
        then: Then,
        result: Result<Vec<Item>, String>,
        /// More follows as `CollectionMore` for this request.
        more: bool,
    },
    /// The first page of one of a source's lists (likes, playlists), or why
    /// there is none.
    LibraryList {
        plugin: String,
        /// The account active when the lists were asked for.
        account: Option<String>,
        part: crate::types::SourceLibraryPart,
        result: Result<crate::source_library::Page, crate::source_library::Failure>,
    },
    /// The songs of a source playlist to save as a Jellyfesh playlist.
    PlaylistCopy {
        request: CommandId,
        plugin: String,
        name: String,
        result: Result<Vec<Item>, String>,
    },
    /// More of a collection that started playing (`Collection` with `more`).
    CollectionMore {
        id: CommandId,
        plugin: String,
        items: Vec<Item>,
        /// The last of it.
        done: bool,
        /// Why the rest could not be had (what came stays queued).
        error: Option<String>,
    },
    /// The keystore check finished.
    SecretsChecked,
    /// What became of one of the packages the app ships.
    Bundled(Bundled),
}

/// What became of a package the app ships (`Config::bundled_plugins`).
#[derive(Debug)]
pub(crate) enum Bundled {
    /// Installed, or updated to the bundled version.
    Installed(String),
    /// Left alone: installed at this version or a newer one, uninstalled by
    /// the person, or a community package in a store build, which runs only
    /// official plugins (ADR-0021 §4).
    Kept(String),
    /// Unreadable, refused (its signature) or failed to install.
    Failed { path: PathBuf, error: String },
}

/// A management job that finished.
#[derive(Debug)]
pub(crate) enum Done {
    Installed(String),
    Uninstalled(String),
    /// Signed out; the plugin's own complaint, if it had one.
    LoggedOut {
        note: Option<String>,
    },
}

/// What a plugin said about a stream besides where it is (ADR-0026 §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StreamFacts {
    /// The level it was asked for (the app's, fitted to the plugin's levels).
    pub level: crate::types::StreamingQuality,
    /// Codec or container hint, for the format line.
    pub codec: Option<String>,
    /// Nominal bitrate, for the format line.
    pub bitrate_kbps: Option<u32>,
}

/// What to do with a fetched collection.
#[derive(Debug, Clone)]
pub(crate) enum Then {
    Play {
        start: usize,
        shuffle: bool,
    },
    Enqueue {
        play_next: bool,
    },
    /// Download its songs (ADR-0025), with the Download sheet's choices
    /// when it asked (ADR-0041).
    Download {
        choices: Option<crate::types::DownloadChoices>,
    },
    /// Add its playable songs to a playlist (ADR-0028 §1).
    AddToPlaylist {
        playlist: i64,
    },
    /// Group its songs with AI Sorting (ADR-0030); the collection waits in
    /// the AI Sorting state.
    Group {
        by: crate::types::GroupBy,
    },
}

enum Job {
    Install {
        id: CommandId,
        path: PathBuf,
    },
    Uninstall {
        id: CommandId,
        plugin: String,
    },
    /// Signs out of `account`, or of the active account when `None`.
    Logout {
        id: CommandId,
        plugin: String,
        account: Option<String>,
    },
    /// Installs the packages the app ships that are missing or older than
    /// the bundled ones, except those in `declined` and, in a store build
    /// (`official_only`), community ones.
    Bundled {
        paths: Vec<PathBuf>,
        declined: BTreeSet<String>,
        official_only: bool,
    },
}

/// A browse listing: (plugin, node); its cursor table holds the cursor of
/// each page fetched so far (`None` for the first).
type BrowseKey = (String, Option<String>);

/// What the helper threads share with the actor.
pub(crate) struct Ctx {
    pub(crate) host: PluginHost,
    shared: Arc<Shared>,
    tx: Sender<Msg>,
    items: Mutex<ItemCache>,
    cursors: Mutex<HashMap<BrowseKey, Vec<Option<String>>>>,
    latest_search: AtomicU64,
    /// The newest search's query, which Show More continues.
    latest_query: Mutex<String>,
    search_timeout: Duration,
    /// The sources' last Discover pages (ADR-0037).
    pub(crate) kept_pages: crate::discover::KeptPages,
}

impl std::fmt::Debug for Ctx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ctx")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

impl Ctx {
    /// Remembers listed items so they can be passed back whole.
    pub(crate) fn remember(&self, plugin: &str, items: &[Item]) {
        lock(&self.items).insert(plugin, items);
    }

    /// A listed item by id, or a bare one of `fallback` kind.
    fn node(&self, plugin: &str, id: &str, prefer: &[HostKind], fallback: HostKind) -> Item {
        lock(&self.items)
            .get(plugin, id, prefer)
            .unwrap_or_else(|| convert::bare(id, fallback, id))
    }

    /// A listed item of `kind` by id, or a bare one.
    pub(crate) fn item(&self, plugin: &str, id: &str, kind: HostKind) -> Item {
        self.node(plugin, id, &[kind], kind)
    }

    /// The core's finished downloads, for the Downloaded mark on rows.
    pub(crate) fn finished(&self) -> &crate::downloads::Finished {
        &self.shared.finished
    }

    /// The item to pass back for a source track.
    pub(crate) fn track_item(&self, track: &SourceTrack) -> Item {
        lock(&self.items)
            .get(&track.plugin, &track.id, &[HostKind::Track])
            .filter(|i| i.kind == HostKind::Track)
            .unwrap_or_else(|| convert::track_item(track))
    }

    /// A plugin's links (ADR-0018); none when it declares none.
    pub(crate) fn links(&self, plugin: &str) -> jf_plugin_host::links::Links {
        self.host
            .plugin(plugin)
            .map(|info| info.links)
            .unwrap_or_default()
    }

    /// A plugin's display name.
    fn name(&self, plugin: &str) -> String {
        self.host
            .plugin(plugin)
            .map_or_else(|| plugin.to_owned(), |info| info.name)
    }

    fn emit(&self, event: Event) {
        self.shared.emit(event);
    }

    /// Publishes search results unless a newer search has started.
    fn emit_search(&self, update: SearchUpdate) {
        let request = update.request.0;
        self.shared.emit_if(
            || self.latest_search.load(Ordering::SeqCst) == request,
            Event::SearchResults(Arc::new(update)),
        );
    }

    fn send(&self, msg: SourcesMsg) {
        let _ = self.tx.send(Msg::Sources(msg));
    }

    /// After a failed call: a limit violation or a plugin turned off changes
    /// the slice.
    fn note(&self, error: &CallError) {
        if error.is_violation() || matches!(error, CallError::Disabled(_)) {
            self.send(SourcesMsg::Refresh);
        }
    }

    /// Lyrics for a source track from its plugin, and whether they may be
    /// shown synced (the plugin's content policy).
    pub(crate) fn lyrics(&self, plugin: &str, item: &Item) -> Option<(LyricDoc, bool)> {
        let payload = match wait(&self.host.lyrics(plugin, item.clone()), CALL_WAIT) {
            Ok(Some(payload)) => payload,
            Ok(None) | Err(CallError::NotDeclared(_)) => return None,
            Err(error) => {
                self.note(&error);
                tracing::warn!(%plugin, %error, "no lyrics from the plugin");
                return None;
            }
        };
        let Some(format) = convert::lyrics_format(payload.format) else {
            tracing::info!(%plugin, "the plugin's lyrics are in a format the core does not read");
            return None;
        };
        let mut doc = match jf_lyrics::parse(&payload.text, Some(format)) {
            Ok(doc) => doc,
            Err(error) => {
                tracing::warn!(%plugin, %error, "the plugin's lyrics could not be read");
                return None;
            }
        };
        let info = self.host.plugin(plugin);
        doc.source.origin = Some(
            payload
                .attribution
                .or_else(|| info.as_ref().map(|i| i.name.clone()))
                .unwrap_or_else(|| plugin.to_owned()),
        );
        if doc.language.is_none() {
            doc.language = payload.language;
        }
        let synced = info.is_none_or(|i| i.content_policy.lyrics_sync);
        if !synced {
            doc.timing = jf_lyrics::Timing::Unsynced;
        }
        Some((doc, synced))
    }

    /// A source track's artwork bytes: the plugin's `artwork` answer at
    /// `size` px (by default the size themes and tags use), or the picture it
    /// listed the track with.
    pub(crate) fn artwork(
        &self,
        plugin: &str,
        item: &Item,
        listed: Option<ImageRef>,
        size: Option<u32>,
    ) -> Option<Vec<u8>> {
        let size = size.unwrap_or(ARTWORK_SIZE);
        let image = match wait(&self.host.artwork(plugin, item.clone(), size), CALL_WAIT) {
            Ok(Some(image)) => Some(image),
            Ok(None) | Err(CallError::NotDeclared(_)) => listed,
            Err(error) => {
                self.note(&error);
                tracing::warn!(%plugin, %error, "no artwork from the plugin");
                listed
            }
        }?;
        match fetch::image(&image) {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                tracing::warn!(%plugin, %error, "could not fetch artwork");
                None
            }
        }
    }

    /// A source track's genre, as the plugin's `details` give it
    /// (`FactKey::Genre`); none when it declares no details or names none.
    pub(crate) fn genre(&self, plugin: &str, item: &Item) -> Option<String> {
        match wait(&self.host.details(plugin, item.clone()), CALL_WAIT) {
            Ok(details) => details
                .facts
                .into_iter()
                .find(|fact| fact.key == jf_plugin_host::FactKey::Genre)
                .map(|fact| fact.value.trim().to_owned())
                .filter(|genre| !genre.is_empty()),
            Err(CallError::NotDeclared(_)) => None,
            Err(error) => {
                self.note(&error);
                tracing::warn!(%plugin, %error, "no details from the plugin");
                None
            }
        }
    }
}

/// Listed items by plugin and id, newest first per id; two generations of
/// [`ITEM_CACHE`] entries, so the oldest are forgotten in bulk.
#[derive(Debug, Default)]
struct ItemCache {
    current: HashMap<(String, String), Vec<Item>>,
    previous: HashMap<(String, String), Vec<Item>>,
}

impl ItemCache {
    fn insert(&mut self, plugin: &str, items: &[Item]) {
        for item in items {
            if self.current.len() >= ITEM_CACHE {
                self.previous = std::mem::take(&mut self.current);
            }
            let list = self
                .current
                .entry((plugin.to_owned(), item.id.clone()))
                .or_default();
            list.retain(|i| i.kind != item.kind);
            list.insert(0, item.clone());
        }
    }

    fn get(&self, plugin: &str, id: &str, prefer: &[HostKind]) -> Option<Item> {
        let key = (plugin.to_owned(), id.to_owned());
        let all: Vec<&Item> = self
            .current
            .get(&key)
            .into_iter()
            .chain(self.previous.get(&key))
            .flatten()
            .collect();
        prefer
            .iter()
            .find_map(|kind| all.iter().find(|i| i.kind == *kind))
            .or(all.first())
            .map(|i| (*i).clone())
    }
}

/// Whether the person accepted Allow Unofficial Plugins' one warning
/// (ADR-0033), in `<data>/plugins/consent.json`: remembered for good, so the
/// switch turns on again without it. The per-plugin disclosures (ADR-0012)
/// and downloads warnings (ADR-0029 §3) earlier versions kept there are
/// read no more: the one warning replaces them.
#[derive(Debug)]
struct Consent {
    path: PathBuf,
    warning_accepted: bool,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct ConsentFile {
    #[serde(default)]
    unofficial_warning_accepted: bool,
}

impl Consent {
    fn load(path: PathBuf) -> Consent {
        let file = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ConsentFile>(&bytes).ok())
            .unwrap_or_default();
        Consent {
            path,
            warning_accepted: file.unofficial_warning_accepted,
        }
    }

    /// Records the warning as accepted, for good.
    fn accept(&mut self) -> Result<(), CoreError> {
        if !self.warning_accepted {
            let file = ConsentFile {
                unofficial_warning_accepted: true,
            };
            let json = serde_json::to_vec_pretty(&file).map_err(std::io::Error::other)?;
            write_atomic(&self.path, &json)?;
            self.warning_accepted = true;
        }
        Ok(())
    }
}

/// Allow Unofficial Plugins as kept from an earlier run (ADR-0033): `on` as
/// the settings saved it, kept only when its warning was accepted and this
/// is not a store build.
pub(crate) fn restored_switch(config: &Config, on: bool) -> bool {
    let consent = Consent::load(config.data_dir.join("plugins").join("consent.json"));
    jf_plugin_host::community::Switch {
        on,
        warning_accepted: consent.warning_accepted,
    }
    .restored(config.distribution.store().is_some())
    .on
}

/// Plugin icons as PNG files in `<cache>/plugin-icons`, named by content.
#[derive(Debug)]
struct Icons {
    dir: PathBuf,
    /// Plugin id → (version, file).
    known: HashMap<String, (String, Option<PathBuf>)>,
}

impl Icons {
    fn path(&mut self, host: &PluginHost, id: &str, version: &str, has_icon: bool) -> Option<PathBuf> {
        if !has_icon {
            return None;
        }
        if let Some((known, path)) = self.known.get(id)
            && known == version
        {
            return path.clone();
        }
        let path = host.icon(id).and_then(|png| {
            let name = format!("{}.png", &blake3::hash(&png).to_hex()[..16]);
            let path = self.dir.join(name);
            if path.is_file() {
                return Some(path);
            }
            match write_atomic(&path, &png) {
                Ok(()) => Some(path),
                Err(e) => {
                    tracing::warn!("could not cache the icon of {id}: {e}");
                    None
                }
            }
        });
        self.known
            .insert(id.to_owned(), (version.to_owned(), path.clone()));
        path
    }

    fn forget(&mut self, id: &str) {
        if let Some((_, Some(path))) = self.known.remove(id)
            && !self.known.values().any(|(_, p)| p.as_ref() == Some(&path))
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A login in progress, under the number of the command that started it
/// ([`Sources::begin_login`]). Dropping it cancels the flow.
struct Login {
    plugin: String,
    flow: AuthFlow,
}

/// Online sources as the actor holds them.
pub(crate) struct Sources {
    ctx: Option<Arc<Ctx>>,
    /// Why there are no sources, when there are none.
    unavailable: Option<String>,
    secrets: Option<Arc<Selection>>,
    trust: TrustList,
    /// Allow Unofficial Plugins' warning (ADR-0033).
    consent: Consent,
    icons: Icons,
    /// By flow number: the id of the command that started the login.
    logins: HashMap<u64, Login>,
    searches: Option<Sender<SearchJob>>,
    jobs: Option<Sender<Job>>,
    refresher: Option<Arc<Refresher>>,
    /// Resolved stream URLs by queue uid, oldest first in `stream_order`,
    /// with what their plugin said about them.
    streams: HashMap<u64, (HttpSource, StreamFacts)>,
    stream_order: VecDeque<u64>,
    /// The level streams are asked for (ADR-0026 §1): the app's, Auto
    /// resolved for the network.
    level: crate::types::StreamingQuality,
    /// Queue uids whose stream is being resolved.
    resolving: HashSet<u64>,
    version: u64,
    published: Option<Arc<SourcesSnapshot>>,
    /// The core's finished downloads, for rows made without a plugin host.
    finished: crate::downloads::Finished,
    /// The "sign-ins last for this session" error went out.
    warned_secrets: bool,
    /// Installs, uninstalls and logouts sent to the sources thread and not
    /// finished yet. Meanwhile only forced publishes go out, so the slice
    /// never shows a plugin the host has half added or removed (before its
    /// consent turned it on, or its icon went).
    jobs_in_flight: usize,
    /// Ids of the packages the app ships (`Config::bundled_plugins`), as
    /// the sources thread found them.
    bundled: BTreeSet<String>,
    /// Bundled plugins the person uninstalled: never installed again until
    /// they install one themselves.
    declined: BTreeSet<String>,
    /// A store build (ADR-0021 §4): no plugins from files, no community
    /// plugins, bundled or not.
    store_build: bool,
    /// This release's Community Plugins download (ADR-0029 §5).
    community_plugins_url: Option<String>,
}

impl std::fmt::Debug for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sources")
            .field("available", &self.ctx.is_some())
            .field("logins", &self.logins.len())
            .finish_non_exhaustive()
    }
}

impl Sources {
    /// Opens the plugin host (loading installed plugins; they compile on
    /// first use) and starts the helper threads. Never fails: without a host
    /// the slice says why and source commands fail with that reason.
    pub(crate) fn new(
        config: &Config,
        allow_community: bool,
        shared: &Arc<Shared>,
        tx: &Sender<Msg>,
    ) -> Sources {
        let plugins_dir = config.data_dir.join("plugins");
        let mut sources = Sources {
            ctx: None,
            unavailable: None,
            secrets: None,
            trust: config.sources.host.trust.clone(),
            consent: Consent::load(plugins_dir.join("consent.json")),
            icons: Icons {
                dir: config.cache_dir.join("plugin-icons"),
                known: HashMap::new(),
            },
            logins: HashMap::new(),
            searches: None,
            jobs: None,
            refresher: None,
            streams: HashMap::new(),
            stream_order: VecDeque::new(),
            level: crate::types::StreamingQuality::Lossless,
            resolving: HashSet::new(),
            version: 0,
            published: None,
            finished: shared.finished.clone(),
            warned_secrets: false,
            jobs_in_flight: 0,
            bundled: BTreeSet::new(),
            declined: BTreeSet::new(),
            store_build: config.distribution.store().is_some(),
            community_plugins_url: community_plugins_url(&config.update_url),
        };
        if !config.sources.enabled {
            sources.unavailable = Some("online sources are turned off in this app's configuration".into());
            return sources;
        }
        let secrets = Selection::for_platform(config.sources.secrets.clone());
        let host = PluginHost::with_options(
            HostConfig {
                dir: plugins_dir,
                cache_dir: config.cache_dir.join("plugins"),
                secrets: secrets.clone(),
                allow_community,
            },
            config.sources.host.clone(),
        );
        let host = match host {
            Ok(host) => host,
            Err(e) => {
                tracing::error!("the plugin host did not start: {e}");
                sources.unavailable = Some(format!("online sources could not start: {e}"));
                return sources;
            }
        };
        // A plugin's first call after a start loads its compiled code instead
        // of compiling it (ADR-0037).
        host.keep_compiled_components();
        let ctx = Arc::new(Ctx {
            host,
            shared: shared.clone(),
            tx: tx.clone(),
            items: Mutex::new(ItemCache::default()),
            cursors: Mutex::new(HashMap::new()),
            latest_search: AtomicU64::new(0),
            latest_query: Mutex::new(String::new()),
            search_timeout: config.sources.search_timeout,
            kept_pages: crate::discover::KeptPages::new(&config.cache_dir),
        });
        match search::spawn(ctx.clone()) {
            Ok(searches) => sources.searches = Some(searches),
            Err(e) => tracing::error!("the search thread did not start: {e}"),
        }
        match spawn_jobs(ctx.clone(), sources.trust.clone()) {
            Ok(jobs) => sources.jobs = Some(jobs),
            Err(e) => tracing::error!("the sources thread did not start: {e}"),
        }
        sources.refresher = Some(Arc::new(Refresher {
            ctx: ctx.clone(),
            items: Mutex::new(VecDeque::new()),
        }));
        // Check the keystore off the actor (D-Bus can be slow); secret calls
        // made meanwhile wait for the outcome.
        let check = {
            let (secrets, tx) = (secrets.clone(), tx.clone());
            std::thread::Builder::new()
                .name("jf-secrets".into())
                .spawn(move || {
                    secrets.run_check();
                    let _ = tx.send(Msg::Sources(SourcesMsg::SecretsChecked));
                })
        };
        if let Err(e) = check {
            tracing::error!("the keystore check did not start: {e}");
        }
        sources.secrets = Some(secrets);
        sources.ctx = Some(ctx);
        sources
    }

    /// Where the core keeps secrets: the keystore, or memory when it cannot
    /// be reached (`None` while online sources are off).
    pub(crate) fn secret_store(&self) -> Option<Arc<dyn jf_plugin_host::SecretStore>> {
        self.secrets
            .clone()
            .map(|s| s as Arc<dyn jf_plugin_host::SecretStore>)
    }

    /// The shared context, for the media worker.
    pub(crate) fn ctx(&self) -> Option<Arc<Ctx>> {
        self.ctx.clone()
    }

    /// The engine's URL refresher for source streams.
    pub(crate) fn refresher(&self) -> Option<Arc<dyn StreamResolver>> {
        self.refresher.clone().map(|r| r as Arc<dyn StreamResolver>)
    }

    fn require(&self) -> Result<&Arc<Ctx>, CoreError> {
        self.ctx.as_ref().ok_or_else(|| {
            CoreError::Other(
                self.unavailable
                    .clone()
                    .unwrap_or_else(|| "online sources are not available".into()),
            )
        })
    }

    /// The plugin, if it is installed, declares `capability` and may be
    /// called now.
    fn usable(&self, plugin: &str, capability: Capability) -> Result<jf_plugin_host::PluginInfo, CoreError> {
        let ctx = self.require()?;
        let info = ctx
            .host
            .plugin(plugin)
            .ok_or_else(|| CoreError::Other(format!("no source plugin {plugin} is installed")))?;
        if !info.capabilities.contains(&capability) {
            return Err(CoreError::Other(format!(
                "{} does not offer {}",
                info.name,
                jf_plugin_host::capability_name(capability).replace('_', " ")
            )));
        }
        if !info.official && !ctx.host.allow_community() {
            return Err(CoreError::Other(format!(
                "{} is an unofficial plugin, and unofficial plugins are turned off",
                info.name
            )));
        }
        if !info.enabled {
            return Err(CoreError::Other(match &info.disabled_reason {
                Some(reason) => format!("{} is turned off: {reason}", info.name),
                None => format!("{} is turned off", info.name),
            }));
        }
        Ok(info)
    }

    // ---- remote sessions --------------------------------------------------

    /// Whether `plugin` is a remote source (`playback_mode = "remote"`).
    pub(crate) fn is_remote(&self, plugin: &str) -> bool {
        self.ctx.as_ref().is_some_and(|ctx| {
            ctx.host
                .plugin(plugin)
                .is_some_and(|info| info.playback_mode == PlaybackMode::Remote)
        })
    }

    /// A plugin's name, or its id when it is not installed.
    pub(crate) fn display_name(&self, plugin: &str) -> String {
        self.ctx
            .as_ref()
            .map_or_else(|| plugin.to_owned(), |ctx| ctx.name(plugin))
    }

    /// What a remote session needs to control `plugin`: it must be usable
    /// and declare `remote`.
    pub(crate) fn remote_backend(
        &self,
        plugin: &str,
    ) -> Result<(crate::remote::PluginBackend, crate::remote::Source), CoreError> {
        let info = self.usable(plugin, Capability::Remote)?;
        let ctx = self.require()?;
        Ok((
            crate::remote::PluginBackend {
                host: ctx.host.clone(),
                plugin: plugin.to_owned(),
            },
            crate::remote::Source {
                id: plugin.to_owned(),
                name: info.name,
                links: info.links,
            },
        ))
    }

    /// The item to hand a remote source for one of its tracks.
    pub(crate) fn remote_track(&self, track: &jf_session::SourceTrack) -> Result<Item, CoreError> {
        Ok(self.require()?.track_item(track))
    }

    /// The container `node` of a remote source, of `kind` (the app says
    /// which: the id alone is ambiguous, and a bare item of the wrong kind
    /// plays nothing), to play as a context.
    pub(crate) fn remote_node(
        &self,
        plugin: &str,
        node: &str,
        kind: crate::types::ItemKind,
    ) -> Result<Item, CoreError> {
        let kind = crate::remote::host_kind(kind);
        Ok(self.require()?.node(plugin, node, &[kind], kind))
    }

    // ---- the slice ------------------------------------------------------

    /// Publishes the `Sources` slice: always with `force`, otherwise only
    /// when something in it changed.
    /// Publishes the `Sources` slice. `unsupported` names the lists of likes
    /// and playlists a source said it does not keep, for its active account
    /// (for [`PluginSummary::offers`]).
    pub(crate) fn publish(
        &mut self,
        allow_community: bool,
        shared: &Shared,
        force: bool,
        unsupported: &mut dyn FnMut(&str, Option<&str>) -> Vec<crate::types::SourceLibraryPart>,
    ) {
        if !force && self.jobs_in_flight > 0 {
            return; // the job's end publishes
        }
        let mut plugins = Vec::new();
        if let Some(ctx) = &self.ctx {
            for info in ctx.host.plugins() {
                crate::artwork::note_covers(&info.id, info.capabilities.contains(&Capability::Artwork));
                let icon = self.icons.path(&ctx.host, &info.id, &info.version, info.has_icon);
                let active = info.accounts.iter().find(|a| a.active).map(|a| a.id.clone());
                let known = convert::Known {
                    unsupported: unsupported(&info.id, active.as_deref()),
                    icon,
                };
                plugins.push(convert::summary(&info, allow_community, known));
            }
        }
        let presets = convert::presets(&plugins);
        let mut snapshot = SourcesSnapshot {
            version: self.version,
            plugins,
            presets,
            allow_community,
            community_warning: self.switch(allow_community).warning_due(self.store_build),
            secret_storage: self
                .secrets
                .as_ref()
                .map(|s| s.status().storage())
                .unwrap_or_default(),
            unavailable: self.unavailable.clone(),
            can_install_plugins: !self.store_build,
            community_plugins_url: self.community_plugins_url.clone(),
        };
        if !force && self.published.as_deref() == Some(&snapshot) {
            return;
        }
        self.version += 1;
        snapshot.version = self.version;
        let snapshot = Arc::new(snapshot);
        shared.update(|s| s.sources = snapshot.clone());
        shared.emit(Event::Sources(snapshot.clone()));
        self.published = Some(snapshot);
        self.warn_about_secrets(shared);
    }

    /// Says once that sign-ins last for this session only, when the keystore
    /// is out of reach and a plugin that signs in is installed.
    fn warn_about_secrets(&mut self, shared: &Shared) {
        if self.warned_secrets {
            return;
        }
        let (Some(secrets), Some(ctx)) = (&self.secrets, &self.ctx) else {
            return;
        };
        let Check::SessionOnly(reason) = secrets.status() else {
            return;
        };
        if !ctx
            .host
            .plugins()
            .iter()
            .any(|p| p.capabilities.contains(&Capability::Auth))
        {
            return;
        }
        self.warned_secrets = true;
        shared.emit(Event::Error {
            message: format!(
                "Sign-ins to online sources last until Jellyfesh quits: no keystore can be reached ({reason})."
            ),
        });
    }

    // ---- management -----------------------------------------------------

    /// Whether this is a store build, which installs no plugins from files.
    pub(crate) fn store_build(&self) -> bool {
        self.store_build
    }

    /// Allow Unofficial Plugins (ADR-0033), `on` or off, with its warning as
    /// accepted so far.
    pub(crate) fn switch(&self, on: bool) -> jf_plugin_host::community::Switch {
        jf_plugin_host::community::Switch {
            on,
            warning_accepted: self.consent.warning_accepted,
        }
    }

    /// Records Allow Unofficial Plugins' warning as accepted, for good.
    pub(crate) fn accept_warning(&mut self) -> Result<(), CoreError> {
        self.consent.accept()
    }

    pub(crate) fn install(&mut self, id: CommandId, path: PathBuf) -> Result<(), CoreError> {
        if self.store_build {
            return Err(CoreError::Other(
                "plugins cannot be installed from files in this edition of Jellyfesh".into(),
            ));
        }
        self.job(Job::Install { id, path })
    }

    pub(crate) fn uninstall(&mut self, id: CommandId, plugin: String) -> Result<(), CoreError> {
        let ctx = self.require()?;
        if ctx.host.plugin(&plugin).is_none() {
            return Err(CoreError::Other(format!(
                "no source plugin {plugin} is installed"
            )));
        }
        self.job(Job::Uninstall { id, plugin })
    }

    /// Signs out of `account` (ADR-0029 §1), or of the active account.
    pub(crate) fn logout(
        &mut self,
        id: CommandId,
        plugin: String,
        account: Option<String>,
    ) -> Result<(), CoreError> {
        let ctx = self.require()?;
        let info = ctx
            .host
            .plugin(&plugin)
            .ok_or_else(|| CoreError::Other(format!("no source plugin {plugin} is installed")))?;
        if !info.capabilities.contains(&Capability::Auth) {
            return Err(CoreError::Other(format!("{} has no sign-in", info.name)));
        }
        if let Some(account) = &account
            && !info.accounts.iter().any(|a| &a.id == account)
        {
            return Err(CoreError::Other(format!(
                "{} has no account {account}",
                info.name
            )));
        }
        self.job(Job::Logout { id, plugin, account })
    }

    /// Makes `account` the source's active account (ADR-0029 §1).
    pub(crate) fn switch_account(&self, plugin: &str, account: &str) -> Result<(), CoreError> {
        self.require()?
            .host
            .switch_account(plugin, account)
            .map_err(host_error)
    }

    /// The source's active account, if it is signed in.
    pub(crate) fn active_account(&self, plugin: &str) -> Option<String> {
        self.ctx
            .as_ref()?
            .host
            .plugin(plugin)?
            .accounts
            .into_iter()
            .find(|a| a.active)
            .map(|a| a.id)
    }

    fn job(&mut self, job: Job) -> Result<(), CoreError> {
        self.require()?;
        self.jobs
            .as_ref()
            .ok_or_else(|| CoreError::Other("the sources thread is not running".into()))?
            .send(job)
            .map_err(|_| CoreError::Other("the sources thread has stopped".into()))?;
        self.jobs_in_flight += 1;
        Ok(())
    }

    /// A job sent with [`Sources::job`] finished.
    pub(crate) fn job_done(&mut self) {
        self.jobs_in_flight = self.jobs_in_flight.saturating_sub(1);
    }

    /// Installs, uninstalls and logouts not finished yet.
    pub(crate) fn jobs_in_flight(&self) -> usize {
        self.jobs_in_flight
    }

    /// After an install: a community plugin installed while Allow
    /// Unofficial Plugins is on turns on with it (ADR-0033), whether the
    /// person installed it or the app ships it; while it is off, the plugin
    /// waits off. One the person installed (`by_person`) is no longer
    /// declined as a bundled plugin; returns whether that changed
    /// [`Sources::declined`].
    pub(crate) fn installed(&mut self, plugin: &str, by_person: bool) -> bool {
        if let Some(ctx) = &self.ctx
            && let Some(info) = ctx.host.plugin(plugin)
            && !info.official
            && !info.enabled
            && ctx.host.allow_community()
            && let Err(e) = ctx.host.set_enabled(plugin, true)
        {
            tracing::warn!("could not turn on {plugin}: {e}");
        }
        by_person && self.declined.remove(plugin)
    }

    /// After an uninstall: forget its icon and logins; a bundled plugin is
    /// declined from now on. Returns whether that changed
    /// [`Sources::declined`].
    pub(crate) fn uninstalled(&mut self, plugin: &str) -> bool {
        self.icons.forget(plugin);
        self.logins.retain(|_, l| l.plugin != plugin);
        if let Some(ctx) = &self.ctx {
            ctx.kept_pages.forget_plugin(plugin);
        }
        self.bundled.contains(plugin) && self.declined.insert(plugin.to_owned())
    }

    /// Installs or updates the packages the app ships, off the actor
    /// (installing compiles the plugin), skipping the bundled plugins the
    /// person uninstalled (`declined`). Verification and trust are those of
    /// any package. Community packages install while Allow Unofficial
    /// Plugins is off too, and wait off until it is on (ADR-0033); a store
    /// build installs none. Each outcome comes back as
    /// [`SourcesMsg::Bundled`].
    pub(crate) fn install_bundled(&mut self, paths: Vec<PathBuf>, declined: BTreeSet<String>) {
        self.declined = declined;
        if paths.is_empty() {
            return;
        }
        let Some(jobs) = &self.jobs else {
            return; // no host: the slice says why
        };
        let declined = self.declined.clone();
        let official_only = self.store_build;
        if jobs
            .send(Job::Bundled {
                paths,
                declined,
                official_only,
            })
            .is_err()
        {
            tracing::error!("the sources thread has stopped; bundled plugins are not installed");
        }
    }

    /// Notes what became of a bundled package; returns the plugin to treat
    /// as installed, if one was.
    pub(crate) fn bundled_outcome(&mut self, outcome: &Bundled) -> Option<String> {
        match outcome {
            Bundled::Installed(id) => {
                self.bundled.insert(id.clone());
                self.installed(id, false);
                Some(id.clone())
            }
            Bundled::Kept(id) => {
                self.bundled.insert(id.clone());
                None
            }
            Bundled::Failed { .. } => None,
        }
    }

    /// The bundled plugins the person uninstalled, to remember.
    pub(crate) fn declined(&self) -> &BTreeSet<String> {
        &self.declined
    }

    /// Turns a plugin on or off. A community plugin turns on only while
    /// Allow Unofficial Plugins is on, with no question of its own
    /// (ADR-0033).
    pub(crate) fn set_enabled(&mut self, plugin: &str, enabled: bool) -> Result<(), CoreError> {
        let ctx = self.require()?;
        let info = ctx
            .host
            .plugin(plugin)
            .ok_or_else(|| CoreError::Other(format!("no source plugin {plugin} is installed")))?;
        if enabled && !info.official && !ctx.host.allow_community() {
            return Err(CoreError::Other(format!(
                "{} is an unofficial plugin, and unofficial plugins are turned off: turn on Allow Unofficial Plugins first",
                info.name
            )));
        }
        ctx.host.set_enabled(plugin, enabled).map_err(host_error)
    }

    /// Restores a plugin's settings to its schema's defaults.
    pub(crate) fn reset_settings(&self, plugin: &str) -> Result<(), CoreError> {
        let ctx = self.require()?;
        let info = ctx
            .host
            .plugin(plugin)
            .ok_or_else(|| CoreError::Other(format!("no plugin {plugin} is installed")))?;
        let defaults = jf_plugin_host::schema::SettingsSchema::parse_with(
            &info.settings_schema_text,
            jf_plugin_host::schema::Profile::LATEST,
        )
        .map(|schema| schema.defaults())
        .unwrap_or_else(|_| serde_json::json!({}));
        ctx.host
            .set_settings(plugin, &defaults.to_string())
            .map_err(host_error)
    }

    pub(crate) fn set_settings(&self, plugin: &str, json: &str) -> Result<(), CoreError> {
        self.require()?
            .host
            .set_settings(plugin, json)
            .map_err(host_error)
    }

    /// Allow Unofficial Plugins turned on or off (ADR-0033). Turned on,
    /// every community plugin turns on too, whichever was off (bundled and
    /// never on, turned off by hand, or by the host for breaking its
    /// limits); turned off, they all stop, keeping their accounts and
    /// settings.
    pub(crate) fn set_allow_community(&self, allow: bool) {
        let Some(ctx) = &self.ctx else {
            return;
        };
        ctx.host.set_allow_community(allow);
        if !allow {
            return;
        }
        for info in ctx.host.plugins() {
            if !info.official
                && !info.enabled
                && let Err(e) = ctx.host.set_enabled(&info.id, true)
            {
                tracing::warn!(plugin = %info.id, "could not turn on: {e}");
            }
        }
    }

    // ---- logins ---------------------------------------------------------

    /// Starts a login: to the active account (or a source's first), or,
    /// `adding`, one that adds an account (ADR-0029 §1).
    ///
    /// The flow's number is `request`, the id of the command that started it
    /// (`BeginLogin`, `AddAccount` or `ConnectSource`): the app knows it as
    /// soon as it sends the command, so it follows its own flow from the
    /// start, cancels it even before the first step, and never takes the
    /// steps of another flow (one this login replaces, which ends with
    /// `cancelled` under its own number) for its own.
    pub(crate) fn begin_login(
        &mut self,
        request: CommandId,
        plugin: &str,
        method: AuthMethod,
        adding: bool,
    ) -> Result<(), CoreError> {
        let ctx = self.require()?.clone();
        // One login per source: a new one replaces the one in progress
        // (dropping its flow cancels it).
        self.logins.retain(|_, l| l.plugin != plugin);
        let kind = convert::auth_kind(method);
        let flow = if adding {
            ctx.host.begin_auth_adding(plugin, kind)
        } else {
            ctx.host.begin_auth(plugin, kind)
        }
        .map_err(|e| CoreError::Other(e.to_string()))?;
        let number = request.0;
        let steps = flow.steps().clone();
        let name = plugin.to_owned();
        std::thread::Builder::new()
            .name("jf-login".into())
            .spawn(move || {
                for step in steps.iter() {
                    let last = step.is_final();
                    ctx.emit(Event::Auth(AuthUpdate {
                        plugin: name.clone(),
                        flow: number,
                        step: convert::auth_step(step),
                    }));
                    if last {
                        break;
                    }
                }
                ctx.send(SourcesMsg::LoginEnded { flow: number });
            })?;
        self.logins.insert(
            number,
            Login {
                plugin: plugin.to_owned(),
                flow,
            },
        );
        Ok(())
    }

    /// `Command::ConnectSource` (`request`): the server's address (for
    /// self-hosted servers), the plugin on, then a login as `begin_login`
    /// starts it, numbered `request`.
    pub(crate) fn connect(
        &mut self,
        request: CommandId,
        preset: &str,
        address: Option<&str>,
        method: AuthMethod,
    ) -> Result<(), CoreError> {
        let preset = presets::preset(preset)
            .ok_or_else(|| CoreError::Other(format!("there is no service {preset:?} to connect to")))?;
        let ctx = self.require()?.clone();
        let info = ctx
            .host
            .plugin(preset.plugin)
            .filter(|info| info.official)
            .ok_or_else(|| {
                CoreError::Other(format!(
                    "{} needs its plugin, which is not installed",
                    preset.name
                ))
            })?;
        if let Some(key) = preset.address_setting {
            let address = address.map(str::trim).filter(|a| !a.is_empty()).ok_or_else(|| {
                CoreError::Other(format!("Enter the address of your {} server.", preset.name))
            })?;
            let mut settings = info.settings.as_object().cloned().unwrap_or_default();
            settings.insert(key.to_owned(), serde_json::Value::String(address.to_owned()));
            ctx.host
                .set_settings(preset.plugin, &serde_json::Value::Object(settings).to_string())
                .map_err(host_error)?;
        }
        if !info.enabled {
            ctx.host.set_enabled(preset.plugin, true).map_err(host_error)?;
        }
        self.begin_login(request, preset.plugin, method, false)
    }

    fn login(&self, plugin: &str, flow: u64) -> Result<&Login, CoreError> {
        self.logins
            .get(&flow)
            .filter(|l| l.plugin == plugin)
            .ok_or_else(|| CoreError::Other(format!("there is no login {flow} to {plugin} in progress")))
    }

    pub(crate) fn submit_login(
        &self,
        plugin: &str,
        flow: u64,
        fields: Vec<(String, String)>,
    ) -> Result<(), CoreError> {
        let login = self.login(plugin, flow)?;
        login.flow.submit(
            fields
                .into_iter()
                .map(|(name, value)| FieldValue { name, value })
                .collect(),
        );
        Ok(())
    }

    pub(crate) fn cancel_login(&self, plugin: &str, flow: u64) -> Result<(), CoreError> {
        self.login(plugin, flow)?.flow.cancel();
        Ok(())
    }

    pub(crate) fn login_ended(&mut self, flow: u64) {
        self.logins.remove(&flow);
    }

    // ---- search and browse ------------------------------------------------

    /// Plugins a search of everything asks ([`convert::searchable`], which
    /// `PluginSummary::searchable` shows): on, callable, searchable and
    /// ready, that is signed in when they need a sign-in (ADR-0027 §3, the
    /// rule `library_sources` uses: a source that isn't set up yet is left
    /// out instead of answering with an error). Each comes with whether its
    /// terms allow merging its results with others' (ADR-0024 §4: the others
    /// answer in sections of their own).
    pub(crate) fn search_plugins(&self) -> Vec<(String, bool)> {
        let Some(ctx) = &self.ctx else {
            return Vec::new();
        };
        let community = ctx.host.allow_community();
        ctx.host
            .plugins()
            .into_iter()
            .filter(|p| convert::searchable(p, community))
            .map(|p| (p.id, p.content_policy.unified_search))
            .collect()
    }

    /// Whether a plugin's results may merge with others' (its terms).
    pub(crate) fn merges(&self, plugin: &str) -> bool {
        self.ctx
            .as_ref()
            .and_then(|ctx| ctx.host.plugin(plugin))
            .is_none_or(|info| info.content_policy.unified_search)
    }

    /// The levels the quality menu offers while one of `plugin`'s songs
    /// plays (ADR-0026 §2): `Auto` and the manifest's levels, best first; or
    /// none, with the note "Quality is set in {Service}." when it declares
    /// none.
    pub(crate) fn offered_qualities(
        &self,
        plugin: &str,
    ) -> (
        Vec<crate::types::StreamingQuality>,
        Option<crate::types::QualityNote>,
    ) {
        let info = self.ctx.as_ref().and_then(|ctx| ctx.host.plugin(plugin));
        let levels: Vec<crate::types::StreamingQuality> = info
            .as_ref()
            .map(|info| {
                info.content_policy
                    .qualities
                    .iter()
                    .map(|q| convert::streaming_quality(*q))
                    .collect()
            })
            .unwrap_or_default();
        if levels.is_empty() {
            let service = info.map_or_else(|| plugin.to_owned(), |info| info.name);
            return (
                Vec::new(),
                Some(crate::types::QualityNote::SetInService { service }),
            );
        }
        let mut qualities = vec![crate::types::StreamingQuality::Auto];
        qualities.extend(levels);
        (qualities, None)
    }

    /// The sources the `SourceLibrary` slice covers (ADR-0024 §2), in the
    /// `Sources` order: on, callable, signed in (or without sign-in) and
    /// declaring `library`. Each as (id, name, attribution).
    pub(crate) fn library_sources(&self) -> Vec<(String, String, Option<String>)> {
        let Some(ctx) = &self.ctx else {
            return Vec::new();
        };
        let community = ctx.host.allow_community();
        ctx.host
            .plugins()
            .into_iter()
            .filter(|p| convert::ready(p, community) && p.capabilities.contains(&Capability::Library))
            .map(|p| (p.id, p.name, p.content_policy.attribution))
            .collect()
    }

    /// A plugin's item as a row; the core knows it from now on (to play and
    /// browse it).
    pub(crate) fn known_item(&self, plugin: &str, item: &Item) -> crate::types::SourceItem {
        let links = match &self.ctx {
            Some(ctx) => {
                ctx.remember(plugin, std::slice::from_ref(item));
                ctx.links(plugin)
            }
            None => jf_plugin_host::links::Links::default(),
        };
        convert::source_item(plugin, item, &links, &self.finished)
    }

    /// Whether a source's kept likes and playlists must go: it is
    /// uninstalled, or signed out.
    pub(crate) fn library_gone(&self, plugin: &str) -> bool {
        let Some(ctx) = &self.ctx else {
            return false;
        };
        match ctx.host.plugin(plugin) {
            None => true,
            Some(info) => info.capabilities.contains(&Capability::Auth) && info.account.is_none(),
        }
    }

    /// Whether `account`'s kept lists belong to no account of `plugin` any
    /// more (it signed out); `None` is the lists kept before accounts, which
    /// only the first account (`a1`) adopts.
    pub(crate) fn account_gone(&self, plugin: &str, account: Option<&str>) -> bool {
        let Some(info) = self.ctx.as_ref().and_then(|ctx| ctx.host.plugin(plugin)) else {
            return true;
        };
        if !info.capabilities.contains(&Capability::Auth) {
            return account.is_some();
        }
        let id = account.unwrap_or("a1");
        !info.accounts.iter().any(|a| a.id == id)
    }

    /// Loads the first page of each of a source's lists (liked songs, albums
    /// and artists, playlists) on a thread of its own; each answers as
    /// `SourcesMsg::LibraryList`.
    pub(crate) fn fetch_library(&self, plugin: &str) -> Result<(), CoreError> {
        self.usable(plugin, Capability::Library)?;
        let ctx = self.require()?.clone();
        let account = self.active_account(plugin);
        let plugin = plugin.to_owned();
        std::thread::Builder::new()
            .name("jf-source-library".into())
            .spawn(move || {
                for part in crate::source_library::PARTS {
                    let result = library_page(&ctx, &plugin, part, None);
                    ctx.send(SourcesMsg::LibraryList {
                        plugin: plugin.clone(),
                        account: account.clone(),
                        part,
                        result,
                    });
                }
            })?;
        Ok(())
    }

    /// `SourceLibraryMore`: the next page of a source's list, answered by
    /// `Event::SourceLibraryPage`.
    pub(crate) fn library_more(
        &self,
        request: CommandId,
        plugin: String,
        part: crate::types::SourceLibraryPart,
        cursor: String,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Library)?;
        let ctx = self.require()?.clone();
        std::thread::Builder::new()
            .name("jf-source-library".into())
            .spawn(move || {
                let (entries, next, error) = match library_page(&ctx, &plugin, part, Some(cursor)) {
                    Ok(page) => {
                        let links = ctx.links(&plugin);
                        let entries = page
                            .entries
                            .iter()
                            .map(|e| crate::types::SourceLibraryEntry {
                                item: convert::source_item(&plugin, &e.item, &links, ctx.finished()),
                                owned: e.owned,
                                songs_listed: e.songs_listed,
                            })
                            .collect();
                        (entries, page.next, None)
                    }
                    Err(crate::source_library::Failure::Unsupported) => (
                        Vec::new(),
                        None,
                        Some(format!("{} does not keep this list", ctx.name(&plugin))),
                    ),
                    Err(crate::source_library::Failure::Error(error)) => (Vec::new(), None, Some(error)),
                };
                ctx.emit(Event::SourceLibraryPage(Arc::new(
                    crate::types::SourceLibraryPage {
                        request,
                        plugin,
                        part,
                        entries,
                        next,
                        error,
                    },
                )));
            })?;
        Ok(())
    }

    /// Save as Playlist…: fetches every song of a source playlist (its
    /// pages, as Play does), answered by `SourcesMsg::PlaylistCopy`.
    pub(crate) fn copy_playlist(
        &self,
        request: CommandId,
        plugin: String,
        playlist: String,
        name: String,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Browse)?;
        let ctx = self.require()?.clone();
        let node = ctx.node(&plugin, &playlist, &[HostKind::Playlist], HostKind::Playlist);
        std::thread::Builder::new()
            .name("jf-playlist-copy".into())
            .spawn(move || {
                let result = all_pages(&ctx, &plugin, &Pages::Browse(Box::new(node)))
                    .map(|items| items.into_iter().filter(|i| i.kind == HostKind::Track).collect());
                ctx.send(SourcesMsg::PlaylistCopy {
                    request,
                    plugin,
                    name,
                    result,
                });
            })?;
        Ok(())
    }

    /// Checks that a source offers downloads (the `download` capability,
    /// ADR-0025 §1) and may be used now: a community plugin while Allow
    /// Unofficial Plugins is on, whose warning covers its downloads too
    /// (ADR-0033).
    pub(crate) fn check_download(&self, plugin: &str) -> Result<(), CoreError> {
        let info = self
            .require()?
            .host
            .plugin(plugin)
            .ok_or_else(|| CoreError::Other(format!("its source plugin {plugin} is not installed")))?;
        if !info.capabilities.contains(&Capability::Download) {
            return Err(CoreError::Other(format!("{} offers no downloads", info.name)));
        }
        self.usable(plugin, Capability::Download)?;
        Ok(())
    }

    /// Checks that a song may download (ADR-0029 §3): its source offers
    /// downloads and may be used, and the source lists the song as playable
    /// for the account; never an unplayable song.
    pub(crate) fn check_download_song(&self, track: &jf_session::SourceTrack) -> Result<(), CoreError> {
        self.check_download(&track.plugin)?;
        let item = self.require()?.track_item(track);
        if !item.playable || item.unplayable.is_some() {
            let reason =
                convert::unplayable_reason(&item).unwrap_or_else(|| "it cannot play here".to_owned());
            return Err(CoreError::Other(format!(
                "{} can't be downloaded: {reason}",
                track.title
            )));
        }
        Ok(())
    }

    /// Checks that a plugin can be searched now.
    pub(crate) fn check_search(&self, plugin: &str) -> Result<(), CoreError> {
        self.usable(plugin, Capability::Search).map(|_| ())
    }

    /// Makes `request` the newest search: results of older ones still on
    /// their way are dropped.
    pub(crate) fn begin_search(&self, request: CommandId, query: &str) {
        if let Some(ctx) = &self.ctx {
            ctx.latest_search.store(request.0, Ordering::SeqCst);
            query.clone_into(&mut lock(&ctx.latest_query));
        }
    }

    /// Show More: the next page of one kind of a source's results for the
    /// newest search, answered by `Event::SearchPage`.
    pub(crate) fn search_more(
        &self,
        request: CommandId,
        plugin: String,
        kind: crate::types::ItemKind,
        cursor: String,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Search)?;
        let ctx = self.require()?.clone();
        let query = lock(&ctx.latest_query).clone();
        std::thread::Builder::new()
            .name("jf-search-more".into())
            .spawn(move || {
                let reply = ctx.host.search(
                    &plugin,
                    &query,
                    jf_plugin_host::SearchFilters {
                        kinds: vec![crate::remote::host_kind(kind)],
                    },
                    PageRequest {
                        cursor: Some(cursor),
                        limit: SEARCH_MORE_PAGE,
                    },
                );
                let (items, next, error) = match wait(&reply, CALL_WAIT) {
                    Ok(page) => {
                        ctx.remember(&plugin, &page.items);
                        let links = ctx.links(&plugin);
                        let items = page
                            .items
                            .iter()
                            .filter(|i| convert::kind(i.kind) == kind)
                            .map(|i| convert::source_item(&plugin, i, &links, ctx.finished()))
                            .collect();
                        (items, page.next, None)
                    }
                    Err(error) => {
                        ctx.note(&error);
                        (Vec::new(), None, Some(error.to_string()))
                    }
                };
                ctx.emit(Event::SearchPage(Arc::new(crate::types::SearchPage {
                    request,
                    query,
                    source: plugin,
                    kind,
                    items,
                    next,
                    error,
                })));
            })?;
        Ok(())
    }

    /// Publishes search results (the library's answer) unless a newer
    /// search has begun.
    pub(crate) fn emit_search(&self, shared: &Shared, update: SearchUpdate) {
        match &self.ctx {
            Some(ctx) => ctx.emit_search(update),
            None => shared.emit(Event::SearchResults(Arc::new(update))),
        }
    }

    /// Hands a search to the search thread.
    pub(crate) fn start_search(&self, job: SearchJob) -> Result<(), CoreError> {
        self.searches
            .as_ref()
            .ok_or_else(|| CoreError::Other("the search thread is not running".into()))?
            .send(job)
            .map_err(|_| CoreError::Other("the search thread has stopped".into()))
    }

    pub(crate) fn browse(
        &self,
        request: CommandId,
        plugin: String,
        node: Option<String>,
        page: u32,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Browse)?;
        let ctx = self.require()?.clone();
        let item = node
            .as_deref()
            .map(|id| ctx.node(&plugin, id, NODE_KINDS, HostKind::Folder));
        std::thread::Builder::new()
            .name("jf-browse".into())
            .spawn(move || {
                let update = browse_page(&ctx, request, plugin, node, item, page);
                ctx.emit(Event::BrowsePage(Arc::new(update)));
            })?;
        Ok(())
    }

    /// Fetches every page of a source container of `kind` (the app says
    /// which; the listed item, when the core still has it, is passed back
    /// whole), then tells the actor. A Shuffle with no song chosen
    /// (`Then::Play { start: 0, shuffle: true }`) gathers the whole list
    /// first (ADR-0044) and stops when `cancel` says so.
    pub(crate) fn fetch_collection(
        &self,
        id: CommandId,
        plugin: String,
        node: String,
        kind: crate::types::ItemKind,
        then: Then,
        cancel: Option<jf_plugin_host::Cancel>,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Browse)?;
        let ctx = self.require()?.clone();
        let kind = crate::remote::host_kind(kind);
        let item = ctx.node(&plugin, &node, &[kind], kind);
        spawn_collection(ctx, id, plugin, Pages::Browse(Box::new(item)), then, cancel)
    }

    /// The same for a source's liked songs (`Collection::LikedSongs`,
    /// ADR-0044): every page of its `library.likes` of songs.
    pub(crate) fn fetch_liked_songs(
        &self,
        id: CommandId,
        plugin: String,
        then: Then,
        cancel: Option<jf_plugin_host::Cancel>,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Library)?;
        let ctx = self.require()?.clone();
        spawn_collection(ctx, id, plugin, Pages::LikedSongs, then, cancel)
    }

    /// A source page's Refresh (ADR-0044): its first page afresh, as
    /// `Browse` page 0 (the cursors kept for its later pages are dropped),
    /// then `Event::Refreshed`.
    pub(crate) fn refresh_browse(
        &self,
        request: CommandId,
        plugin: String,
        node: Option<String>,
        kind: Option<crate::types::ItemKind>,
    ) -> Result<(), CoreError> {
        self.usable(&plugin, Capability::Browse)?;
        let ctx = self.require()?.clone();
        lock(&ctx.cursors).remove(&(plugin.clone(), node.clone()));
        let item = node.as_deref().map(|id| match kind {
            Some(kind) => {
                let kind = crate::remote::host_kind(kind);
                ctx.node(&plugin, id, &[kind], kind)
            }
            None => ctx.node(&plugin, id, NODE_KINDS, HostKind::Folder),
        });
        std::thread::Builder::new()
            .name("jf-browse".into())
            .spawn(move || {
                let update = browse_page(&ctx, request, plugin, node, item, 0);
                let error = update.error.clone();
                ctx.emit(Event::BrowsePage(Arc::new(update)));
                ctx.emit(Event::Refreshed { request, error });
            })?;
        Ok(())
    }

    // ---- streams ----------------------------------------------------------

    /// The stream URL of a source track in the queue when it is resolved;
    /// otherwise starts resolving it (once) and returns `None`. Fails when
    /// its plugin cannot stream at all.
    pub(crate) fn stream(&mut self, uid: u64, track: &SourceTrack) -> Result<Option<HttpSource>, CoreError> {
        let ctx = self.require()?.clone();
        if let Some((source, facts)) = self.streams.get(&uid)
            && !expiring(source)
        {
            let (source, level) = (source.clone(), facts.level);
            self.register(&ctx, uid, track, level);
            return Ok(Some(source));
        }
        let info = ctx.host.plugin(&track.plugin).ok_or_else(|| {
            CoreError::Other(format!("its source plugin {} is not installed", track.plugin))
        })?;
        if info.playback_mode != PlaybackMode::Stream
            || !info.capabilities.contains(&Capability::ResolveStream)
        {
            return Err(CoreError::Other(format!(
                "{} does not stream audio to Jellyfesh",
                info.name
            )));
        }
        if !self.resolving.insert(uid) {
            return Ok(None);
        }
        let item = ctx.track_item(track);
        let plugin = track.plugin.clone();
        let asked = self.level;
        let level = self.level_for(&track.plugin);
        let spawned = std::thread::Builder::new().name("jf-resolve".into()).spawn({
            let ctx = ctx.clone();
            move || {
                let result = wait(
                    &ctx.host
                        .resolve_stream(&plugin, item, crate::quality::host_quality(level)),
                    RESOLVE_WAIT,
                )
                .map(|info| {
                    // The codec and bitrate hints are kept for the format line.
                    let facts = StreamFacts {
                        level,
                        codec: info.codec.clone(),
                        bitrate_kbps: info.bitrate_kbps,
                    };
                    (convert::http_source(info), facts)
                })
                .map_err(|e| {
                    ctx.note(&e);
                    e.to_string()
                });
                ctx.send(SourcesMsg::Resolved { uid, asked, result });
            }
        });
        if let Err(e) = spawned {
            self.resolving.remove(&uid);
            return Err(e.into());
        }
        Ok(None)
    }

    /// Keeps a resolved stream for its queue entry.
    pub(crate) fn resolved(
        &mut self,
        uid: u64,
        result: Result<(HttpSource, StreamFacts), String>,
    ) -> Result<(), String> {
        self.resolving.remove(&uid);
        let resolved = result?;
        if self.streams.insert(uid, resolved).is_none() {
            self.stream_order.push_back(uid);
        }
        while self.stream_order.len() > STREAM_CACHE {
            if let Some(old) = self.stream_order.pop_front() {
                self.streams.remove(&old);
            }
        }
        Ok(())
    }

    /// A stream asked for at a level that changed since: it is not kept, and
    /// the entry may be resolved again.
    pub(crate) fn drop_resolving(&mut self, uid: u64) {
        self.resolving.remove(&uid);
    }

    /// What the plugin said about the stream of a queue entry.
    pub(crate) fn facts(&self, uid: u64) -> Option<&StreamFacts> {
        self.streams.get(&uid).map(|(_, facts)| facts)
    }

    /// The app's level streams are asked for (Auto resolved).
    pub(crate) fn level(&self) -> crate::types::StreamingQuality {
        self.level
    }

    /// Sets the level streams are asked for; `false` when it is the same.
    /// Streams resolved at another level are forgotten (the engine keeps
    /// what it plays), so the next ones are asked for at this one.
    pub(crate) fn set_level(&mut self, level: crate::types::StreamingQuality) -> bool {
        if self.level == level {
            return false;
        }
        self.level = level;
        self.streams.clear();
        self.stream_order.clear();
        true
    }

    /// The level asked of a plugin: the app's, fitted to the levels the
    /// plugin offers (ADR-0026 §2).
    pub(crate) fn level_for(&self, plugin: &str) -> crate::types::StreamingQuality {
        let offered: Vec<crate::types::StreamingQuality> = self
            .ctx
            .as_ref()
            .and_then(|ctx| ctx.host.plugin(plugin))
            .map(|info| {
                info.content_policy
                    .qualities
                    .iter()
                    .map(|q| convert::streaming_quality(*q))
                    .collect()
            })
            .unwrap_or_default();
        crate::quality::fit(self.level, &offered)
    }

    /// Tells the URL refresher which plugin item a queue entry is, and the
    /// level its stream was asked for (a new URL keeps it).
    fn register(&self, ctx: &Ctx, uid: u64, track: &SourceTrack, level: crate::types::StreamingQuality) {
        if let Some(refresher) = &self.refresher {
            let mut items = lock(&refresher.items);
            items.retain(|(u, ..)| *u != uid);
            items.push_back((uid, track.plugin.clone(), ctx.track_item(track), level));
            while items.len() > STREAM_CACHE {
                items.pop_front();
            }
        }
    }
}

/// Refreshes the stream URL of a source track for the engine (before it
/// expires, and after the server refused it), through the plugin that owns
/// it. Called on the stream's own thread, so it may wait for the plugin.
pub(crate) struct Refresher {
    ctx: Arc<Ctx>,
    /// (queue uid, plugin, item, level) of the source streams handed to the
    /// engine.
    items: Mutex<VecDeque<(u64, String, Item, crate::types::StreamingQuality)>>,
}

impl StreamResolver for Refresher {
    fn resolve(&self, id: u64) -> Result<HttpSource, String> {
        let (plugin, item, level) = lock(&self.items)
            .iter()
            .find(|(uid, ..)| *uid == id)
            .map(|(_, plugin, item, level)| (plugin.clone(), item.clone(), *level))
            .ok_or_else(|| "this stream is not from an online source".to_owned())?;
        tracing::debug!(%plugin, uid = id, "resolving a stream again");
        // At the level it plays at: the engine goes on where it is in the same file.
        wait(
            &self
                .ctx
                .host
                .resolve_stream(&plugin, item, crate::quality::host_quality(level)),
            RESOLVE_WAIT,
        )
        .map(convert::http_source)
        .map_err(|e| {
            self.ctx.note(&e);
            e.to_string()
        })
    }
}

/// Runs installs, uninstalls and logouts in order.
fn spawn_jobs(ctx: Arc<Ctx>, trust: TrustList) -> std::io::Result<Sender<Job>> {
    let (tx, rx) = unbounded::<Job>();
    std::thread::Builder::new()
        .name("jf-sources".into())
        .spawn(move || {
            for job in rx.iter() {
                let (id, result) = match job {
                    Job::Install { id, path } => {
                        let result = match ctx.host.install(&path) {
                            Ok(info) => Ok(Done::Installed(info.id)),
                            Err(HostError::CommunityDisabled) => Err(community_refusal(&path, &trust)),
                            Err(e) => Err(e.to_string()),
                        };
                        (id, result)
                    }
                    Job::Uninstall { id, plugin } => (
                        id,
                        ctx.host
                            .uninstall(&plugin)
                            .map(|()| Done::Uninstalled(plugin))
                            .map_err(|e| e.to_string()),
                    ),
                    Job::Bundled {
                        paths,
                        declined,
                        official_only,
                    } => {
                        for path in paths {
                            let outcome = install_bundled(&ctx.host, &trust, &path, &declined, official_only);
                            ctx.send(SourcesMsg::Bundled(outcome));
                        }
                        continue;
                    }
                    Job::Logout { id, plugin, account } => {
                        let reply = match &account {
                            Some(account) => ctx.host.logout_account(&plugin, account),
                            None => ctx.host.logout(&plugin),
                        };
                        let result = match wait(&reply, LOGOUT_WAIT) {
                            Ok(()) => Ok(Done::LoggedOut { note: None }),
                            // Signed out here; the plugin could not tell the service.
                            Err(CallError::Plugin(error)) => Ok(Done::LoggedOut {
                                note: Some(format!(
                                    "Signed out of {}; the service said: {}",
                                    ctx.name(&plugin),
                                    jf_plugin_host::plugin_error_text(&error)
                                )),
                            }),
                            Err(e) if e.is_violation() => {
                                ctx.note(&e);
                                Ok(Done::LoggedOut {
                                    note: Some(format!(
                                        "Signed out of {}; the plugin failed: {e}",
                                        ctx.name(&plugin)
                                    )),
                                })
                            }
                            Err(e) => Err(e.to_string()),
                        };
                        (id, result)
                    }
                };
                ctx.send(SourcesMsg::Done { id, result });
            }
        })?;
    Ok(tx)
}

/// Installs one package the app ships unless the person uninstalled it,
/// the same or a newer version is installed, or it is a community package
/// and `official_only` (a store build, ADR-0021 §4). A community package
/// installs while Allow Unofficial Plugins is off too, and stays off until
/// it is on (ADR-0033).
fn install_bundled(
    host: &PluginHost,
    trust: &TrustList,
    path: &Path,
    declined: &BTreeSet<String>,
    official_only: bool,
) -> Bundled {
    let failed = |error: String| Bundled::Failed {
        path: path.to_owned(),
        error,
    };
    let package = match std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| jf_plugin_host::package::read(&bytes, trust).map_err(|e| e.to_string()))
    {
        Ok(package) => package,
        Err(error) => return failed(error),
    };
    let id = package.manifest.id.clone();
    if official_only && !matches!(package.signature, jf_plugin_host::SignatureStatus::Trusted { .. }) {
        tracing::info!(plugin = %id, "a store build installs no community plugin");
        return Bundled::Kept(id);
    }
    if declined.contains(&id) {
        tracing::info!(plugin = %id, "not installing a bundled plugin the person uninstalled");
        return Bundled::Kept(id);
    }
    if let Some(installed) = host.plugin(&id) {
        if !jf_plugin_host::install::bundled_updates(&installed.version, &package.manifest.version) {
            return Bundled::Kept(id);
        }
        tracing::info!(plugin = %id, from = %installed.version, to = %package.manifest.version, "updating a bundled plugin");
    }
    match host.install_bundled(path) {
        Ok(info) => Bundled::Installed(info.id),
        Err(e) => failed(e.to_string()),
    }
}

/// Why a community package was refused, naming it when it can be read.
fn community_refusal(path: &Path, trust: &TrustList) -> String {
    let package = std::fs::read(path)
        .ok()
        .and_then(|bytes| jf_plugin_host::package::read(&bytes, trust).ok());
    jf_plugin_host::install::community_refusal(
        package
            .as_ref()
            .map(|p| (p.manifest.name.as_str(), p.manifest.id.as_str())),
    )
}

/// One browse page, fetching the pages before it when their cursors are
/// not known yet.
fn browse_page(
    ctx: &Ctx,
    request: CommandId,
    plugin: String,
    node: Option<String>,
    item: Option<Item>,
    page: u32,
) -> BrowseUpdate {
    let failed = |error: String| BrowseUpdate {
        request,
        plugin: plugin.clone(),
        node: node.clone(),
        items: Vec::new(),
        next_page: None,
        error: Some(error),
    };
    let key = (plugin.clone(), node.clone());
    let mut cursors = lock(&ctx.cursors)
        .get(&key)
        .cloned()
        .unwrap_or_else(|| vec![None]);
    let wanted = page as usize;
    let mut at = wanted.min(cursors.len() - 1);
    let first = at;
    loop {
        let reply = ctx.host.browse(
            &plugin,
            item.clone(),
            PageRequest {
                cursor: cursors[at].clone(),
                limit: BROWSE_PAGE,
            },
        );
        let answer = match wait(&reply, CALL_WAIT) {
            Ok(answer) => answer,
            Err(error) => {
                ctx.note(&error);
                return failed(error.to_string());
            }
        };
        ctx.remember(&plugin, &answer.items);
        cursors.truncate(at + 1);
        if let Some(next) = &answer.next {
            cursors.push(Some(next.clone()));
        }
        {
            let mut tables = lock(&ctx.cursors);
            if tables.len() >= CURSOR_TABLES && !tables.contains_key(&key) {
                tables.clear();
            }
            tables.insert(key.clone(), cursors.clone());
        }
        if at == wanted {
            let links = ctx.links(&plugin);
            return BrowseUpdate {
                request,
                plugin: plugin.clone(),
                node: node.clone(),
                items: answer
                    .items
                    .iter()
                    .map(|i| convert::source_item(&plugin, i, &links, ctx.finished()))
                    .collect(),
                next_page: answer.next.map(|_| page.saturating_add(1)),
                error: None,
            };
        }
        if answer.next.is_none() {
            return failed(format!("there is no page {page}"));
        }
        at += 1;
        if at - first > MAX_CATCH_UP {
            return failed(format!("page {page} is too far ahead; browse the pages in order"));
        }
    }
}

/// What a collection's pages come from: a container's `browse`, or the
/// source's liked songs (`library.likes` of songs).
#[derive(Debug, Clone)]
enum Pages {
    Browse(Box<Item>),
    LikedSongs,
}

impl Pages {
    /// One page, its items remembered; of liked songs, the songs only.
    fn page(
        &self,
        ctx: &Ctx,
        plugin: &str,
        cursor: Option<String>,
        limit: u32,
    ) -> Result<jf_plugin_host::ItemPage, CallError> {
        let request = PageRequest { cursor, limit };
        let reply = match self {
            Pages::Browse(node) => ctx.host.browse(plugin, Some((**node).clone()), request),
            Pages::LikedSongs => ctx.host.library_likes(plugin, HostKind::Track, request),
        };
        let mut page = wait(&reply, CALL_WAIT).inspect_err(|e| ctx.note(e))?;
        if matches!(self, Pages::LikedSongs) {
            page.items.retain(|i| i.kind == HostKind::Track);
        }
        ctx.remember(plugin, &page.items);
        Ok(page)
    }
}

/// Fetches a collection on a thread of its own, for what `then` does.
fn spawn_collection(
    ctx: Arc<Ctx>,
    id: CommandId,
    plugin: String,
    pages: Pages,
    then: Then,
    cancel: Option<jf_plugin_host::Cancel>,
) -> Result<(), CoreError> {
    std::thread::Builder::new()
        .name("jf-collection".into())
        .spawn(move || match then {
            // Shuffle with no song chosen: the whole list first (ADR-0044).
            Then::Play {
                start: 0,
                shuffle: true,
            } => {
                let cancel = cancel.unwrap_or_default();
                gather_collection(&ctx, id, &plugin, &pages, &cancel, then);
            }
            // Playing starts with the first page (the one with `start`); the rest follows.
            Then::Play { start, .. } => stream_collection(&ctx, id, &plugin, &pages, start, then),
            Then::Enqueue { .. }
            | Then::Download { .. }
            | Then::AddToPlaylist { .. }
            | Then::Group { .. } => {
                let result = collection_items(&ctx, &plugin, &pages);
                ctx.send(SourcesMsg::Collection {
                    id,
                    plugin,
                    then,
                    result,
                    more: false,
                });
            }
        })?;
    Ok(())
}

/// Every child of a collection, in order. An artist (or anything that holds
/// albums and no tracks) gives its albums' tracks.
fn collection_items(ctx: &Ctx, plugin: &str, pages: &Pages) -> Result<Vec<Item>, String> {
    let children = all_pages(ctx, plugin, pages)?;
    if children.iter().any(|i| i.kind == HostKind::Track) {
        return Ok(children);
    }
    let mut tracks = Vec::new();
    for album in children
        .iter()
        .filter(|i| i.kind == HostKind::Album)
        .take(COLLECTION_ALBUMS)
    {
        tracks.extend(
            all_pages(ctx, plugin, &Pages::Browse(Box::new(album.clone())))?
                .into_iter()
                .filter(|i| i.kind == HostKind::Track),
        );
        if tracks.len() >= COLLECTION_ITEMS {
            break;
        }
    }
    Ok(tracks)
}

/// Gathers a whole list for a Shuffle (ADR-0044), by the rules of
/// [`jf_plugin_host::gather`]: page after page (an artist's albums album by
/// album), at most `gather::SONGS` songs, saying how far it got
/// (`Event::CollectionLoading`) whenever a page came and more are to come,
/// and once it is done (a list of one page says only that). Then the actor
/// gets the list, shuffles all of it and plays. A page that fails ends the list: what
/// came plays, and an `Error` says the rest could not be had. Stopped by
/// `cancel` (a newer play, or `CancelCollectionLoading`) it sends nothing
/// more: the actor has said it is done.
fn gather_collection(
    ctx: &Ctx,
    id: CommandId,
    plugin: &str,
    pages: &Pages,
    cancel: &jf_plugin_host::Cancel,
    then: Then,
) {
    use jf_plugin_host::gather::{Gather, PAGE, SONGS};
    let progress = |gather: &Gather, done: bool| {
        ctx.emit(Event::CollectionLoading(Arc::new(
            crate::types::CollectionLoadingUpdate {
                request: id,
                loaded: gather.songs(),
                total: gather.total().map(|t| t as usize),
                limit: SONGS,
                done,
                capped: gather.capped(),
            },
        )));
    };
    // One list into `gather`, page by page; false when gathering was stopped.
    let read = |gather: &mut Gather, pages: &Pages, error: &mut Option<String>| -> bool {
        gather.next_list();
        let mut cursor: Option<String> = None;
        loop {
            if cancel.is_cancelled() {
                return false;
            }
            gather.asking(cursor.as_deref());
            match pages.page(ctx, plugin, cursor.take(), PAGE) {
                Ok(_) | Err(_) if cancel.is_cancelled() => return false,
                Ok(page) => {
                    cursor = gather.add(page);
                    if cursor.is_none() {
                        return true;
                    }
                    progress(gather, false);
                }
                Err(e) => {
                    *error = Some(e.to_string());
                    return true;
                }
            }
        }
    };
    let mut error = None;
    let mut gather = Gather::new();
    if !read(&mut gather, pages, &mut error) {
        return;
    }
    // Albums and no songs (an artist): each album's songs, album by album.
    if error.is_none() && matches!(pages, Pages::Browse(_)) && gather.songs() == 0 {
        let albums: Vec<Item> = gather
            .items()
            .iter()
            .filter(|i| i.kind == HostKind::Album)
            .cloned()
            .collect();
        let mut songs = Gather::new();
        if albums.len() > COLLECTION_ALBUMS {
            songs.more_left();
        }
        let count = albums.len().min(COLLECTION_ALBUMS);
        for (n, album) in albums.iter().take(COLLECTION_ALBUMS).enumerate() {
            if songs.full() {
                songs.more_left();
                break;
            }
            if !read(&mut songs, &Pages::Browse(Box::new(album.clone())), &mut error) {
                return;
            }
            if error.is_some() {
                break;
            }
            if n + 1 < count {
                progress(&songs, false);
            }
        }
        gather = songs;
    }
    if cancel.is_cancelled() {
        return;
    }
    progress(&gather, true);
    let items = gather.into_items();
    let nothing = !items.iter().any(|i| i.kind == HostKind::Track);
    let result = match error {
        // Nothing came: the command fails with the reason.
        Some(error) if nothing => Err(error),
        Some(error) => {
            ctx.emit(Event::Error {
                message: format!(
                    "Only part of the list could be loaded from {}: {error}",
                    ctx.name(plugin)
                ),
            });
            Ok(items)
        }
        None => Ok(items),
    };
    ctx.send(SourcesMsg::Collection {
        id,
        plugin: plugin.to_owned(),
        then,
        result,
        more: false,
    });
}

/// Fetches a collection to play page by page: the pages up to the one that
/// holds the listing's entry `start` go to the actor at once (playback starts
/// with them), every later page (an artist: every later album) follows as
/// `CollectionMore`. A page that fails ends the collection; what came stays.
fn stream_collection(ctx: &Ctx, id: CommandId, plugin: &str, pages: &Pages, start: usize, then: Then) {
    let mut first: Option<Vec<Item>> = Some(Vec::new());
    // Hands a batch on: into the first one until that holds a playable track
    // at the listing's entry `start` or after it (where play starts), as
    // more afterwards. The first batch holds the listing from its start, so
    // its positions are the listing's.
    let mut deliver = |items: Vec<Item>, last: bool, error: Option<String>| {
        match first.as_mut() {
            Some(batch) => {
                batch.extend(items);
                let ready = batch
                    .iter()
                    .skip(start)
                    .any(|i| i.kind == HostKind::Track && i.playable);
                if ready || last {
                    let batch = first.take().unwrap_or_default();
                    if batch.is_empty()
                        && let Some(error) = error
                    {
                        // Nothing came: the command fails with the reason.
                        ctx.send(SourcesMsg::Collection {
                            id,
                            plugin: plugin.to_owned(),
                            then: then.clone(),
                            result: Err(error),
                            more: false,
                        });
                        return;
                    }
                    // What came plays; a failure after it is reported as for later pages.
                    let failed = error.is_some();
                    ctx.send(SourcesMsg::Collection {
                        id,
                        plugin: plugin.to_owned(),
                        then: then.clone(),
                        result: Ok(batch),
                        more: !last || failed,
                    });
                    if failed {
                        ctx.send(SourcesMsg::CollectionMore {
                            id,
                            plugin: plugin.to_owned(),
                            items: Vec::new(),
                            done: true,
                            error,
                        });
                    }
                }
            }
            None => ctx.send(SourcesMsg::CollectionMore {
                id,
                plugin: plugin.to_owned(),
                items,
                done: last,
                error,
            }),
        }
    };
    // The node's own children, page by page; pages before the first track
    // wait, so the listing's positions (`start`) stay as they are.
    let mut cursor = None;
    let mut albums = Vec::new();
    let mut waiting: Vec<Item> = Vec::new();
    let mut has_tracks = false;
    let mut total = 0usize;
    for page_number in 0..COLLECTION_PAGES {
        let page = match pages.page(ctx, plugin, cursor.take(), COLLECTION_PAGE) {
            Ok(page) => page,
            Err(e) => {
                deliver(Vec::new(), true, Some(e.to_string()));
                return;
            }
        };
        total += page.items.len();
        has_tracks |= page.items.iter().any(|i| i.kind == HostKind::Track);
        albums.extend(page.items.iter().filter(|i| i.kind == HostKind::Album).cloned());
        let next = page
            .next
            .filter(|_| total < COLLECTION_ITEMS && page_number + 1 < COLLECTION_PAGES);
        if has_tracks {
            let last = next.is_none();
            let mut items = std::mem::take(&mut waiting);
            items.extend(page.items);
            deliver(items, last, None);
            if last {
                return;
            }
        } else {
            waiting.extend(page.items);
        }
        match next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    // Albums and no tracks (an artist): each album's tracks, album by album.
    let albums: Vec<Item> = albums.into_iter().take(COLLECTION_ALBUMS).collect();
    if albums.is_empty() {
        deliver(Vec::new(), true, None);
        return;
    }
    let count = albums.len();
    let mut tracks_so_far = 0usize;
    for (n, album) in albums.iter().enumerate() {
        let last = n + 1 == count;
        match all_pages(ctx, plugin, &Pages::Browse(Box::new(album.clone()))) {
            Ok(items) => {
                let tracks: Vec<Item> = items.into_iter().filter(|i| i.kind == HostKind::Track).collect();
                tracks_so_far += tracks.len();
                let last = last || tracks_so_far >= COLLECTION_ITEMS;
                deliver(tracks, last, None);
                if last {
                    return;
                }
            }
            Err(error) => {
                deliver(Vec::new(), true, Some(error));
                return;
            }
        }
    }
}

/// A page of one of a source's lists: liked songs, albums or artists
/// (`library.likes`), or playlists (`library.playlists`).
fn library_page(
    ctx: &Ctx,
    plugin: &str,
    part: crate::types::SourceLibraryPart,
    cursor: Option<String>,
) -> Result<crate::source_library::Page, crate::source_library::Failure> {
    use crate::source_library::{Entry, FIRST_PAGE, Failure, Page};
    use crate::types::SourceLibraryPart;
    let request = PageRequest {
        cursor,
        limit: FIRST_PAGE,
    };
    let failure = |error: CallError| {
        ctx.note(&error);
        match error {
            CallError::Plugin(jf_plugin_host::PluginError::Unsupported) => Failure::Unsupported,
            error => Failure::Error(error.to_string()),
        }
    };
    let kind = match part {
        SourceLibraryPart::LikedSongs => HostKind::Track,
        SourceLibraryPart::LikedAlbums => HostKind::Album,
        SourceLibraryPart::LikedArtists => HostKind::Artist,
        SourceLibraryPart::Playlists => {
            let page = wait(&ctx.host.library_playlists(plugin, request), CALL_WAIT).map_err(failure)?;
            let items: Vec<Item> = page.entries.iter().map(|e| e.item.clone()).collect();
            ctx.remember(plugin, &items);
            return Ok(Page {
                entries: page
                    .entries
                    .into_iter()
                    .map(|e| Entry {
                        item: e.item,
                        owned: e.owned,
                        songs_listed: e.songs_listed,
                    })
                    .collect(),
                next: page.next,
                total: page.total,
            });
        }
    };
    let page = wait(&ctx.host.library_likes(plugin, kind, request), CALL_WAIT).map_err(failure)?;
    ctx.remember(plugin, &page.items);
    Ok(Page {
        entries: page
            .items
            .into_iter()
            .filter(|i| i.kind == kind)
            .map(|item| Entry {
                item,
                owned: false,
                songs_listed: true,
            })
            .collect(),
        next: page.next,
        total: page.total,
    })
}

fn all_pages(ctx: &Ctx, plugin: &str, pages: &Pages) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    let mut cursor = None;
    for _ in 0..COLLECTION_PAGES {
        let page = pages
            .page(ctx, plugin, cursor, COLLECTION_PAGE)
            .map_err(|e| e.to_string())?;
        items.extend(page.items);
        match page.next {
            Some(next) if items.len() < COLLECTION_ITEMS => cursor = Some(next),
            _ => break,
        }
    }
    items.truncate(COLLECTION_ITEMS);
    Ok(items)
}

/// Waits at most `timeout` for a plugin's answer.
fn wait<T>(reply: &Reply<T>, timeout: Duration) -> Result<T, CallError> {
    match reply.recv_timeout(timeout) {
        Ok(result) => result,
        Err(crossbeam_channel::RecvTimeoutError::Timeout) => Err(CallError::Timeout),
        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => Err(CallError::Shutdown),
    }
}

fn expiring(source: &HttpSource) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    source
        .expires_at_ms
        .is_some_and(|at| at <= now.saturating_add(EXPIRY_MARGIN_MS))
}

fn host_error(error: HostError) -> CoreError {
    CoreError::Other(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Writes a file through a temporary file in the same folder.
/// This release's Community Plugins download, from the GitHub releases
/// address the build checks for updates
/// (`https://api.github.com/repos/<owner>/<repo>/releases…`); `None` for any
/// other address (ADR-0029 §5).
pub(crate) fn community_plugins_url(update_url: &str) -> Option<String> {
    let rest = update_url.strip_prefix("https://api.github.com/repos/")?;
    let mut parts = rest.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let valid = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    if !valid(owner) || !valid(repo) || !parts.next()?.starts_with("releases") {
        return None;
    }
    let version = env!("CARGO_PKG_VERSION");
    Some(format!(
        "https://github.com/{owner}/{repo}/releases/download/v{version}/Jellyfesh-{version}-Community-Plugins.zip"
    ))
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// The playable tracks of more of a collection, as queue entries.
pub(crate) fn collection_more(plugin: &str, items: &[Item]) -> Vec<TrackRef> {
    items
        .iter()
        .filter(|i| i.kind == HostKind::Track && i.playable)
        .map(|i| TrackRef::Source(source_track(plugin, i)))
        .collect()
}

/// The songs of a fetched collection that Add to Playlist… adds (ADR-0028
/// §1): its playable tracks, in order. Fails, with the service's reason when
/// it gave one, when none can play here.
pub(crate) fn collection_songs(plugin: &str, items: &[Item]) -> Result<Vec<TrackRef>, CoreError> {
    let songs = collection_more(plugin, items);
    if songs.is_empty() {
        let reason = items
            .iter()
            .filter(|i| i.kind == HostKind::Track)
            .find_map(unplayable_reason);
        return Err(CoreError::Other(match reason {
            Some(reason) => format!("nothing to add: {reason}"),
            None => "nothing to add".into(),
        }));
    }
    Ok(songs)
}

/// The queue entries for a fetched collection: its playable tracks, and the
/// index among them of the listing's entry `start` (or the first playable
/// one after it). Fails, with the service's reason when it gave one, when
/// nothing can play.
pub(crate) fn collection_queue(
    plugin: &str,
    items: &[Item],
    start: usize,
) -> Result<(Vec<TrackRef>, usize), CoreError> {
    let mut tracks = Vec::new();
    let mut start_at = None;
    let mut reason = None;
    for (i, item) in items.iter().enumerate() {
        if item.kind != HostKind::Track {
            continue;
        }
        if !item.playable {
            reason = reason.or_else(|| unplayable_reason(item));
            continue;
        }
        if i >= start && start_at.is_none() {
            start_at = Some(tracks.len());
        }
        tracks.push(TrackRef::Source(source_track(plugin, item)));
    }
    if tracks.is_empty() {
        return Err(CoreError::Other(match reason {
            Some(reason) => format!("nothing to play: {reason}"),
            None => "nothing to play".into(),
        }));
    }
    let start = start_at.unwrap_or(tracks.len() - 1);
    Ok((tracks, start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: HostKind) -> Item {
        convert::bare(id, kind, id)
    }

    #[test]
    fn the_community_plugins_download_is_on_the_release_page() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            community_plugins_url("https://api.github.com/repos/example/Jellyfesh/releases?per_page=10"),
            Some(format!(
                "https://github.com/example/Jellyfesh/releases/download/v{version}/Jellyfesh-{version}-Community-Plugins.zip"
            ))
        );
        for elsewhere in [
            "http://127.0.0.1:9/releases",
            "https://api.github.com/repos/example",
            "https://api.github.com/repos/ex ample/x/releases",
            "https://example.com/repos/a/b/releases",
        ] {
            assert_eq!(community_plugins_url(elsewhere), None, "{elsewhere}");
        }
    }

    #[test]
    fn the_item_cache_prefers_the_kind_asked_for_and_forgets_in_bulk() {
        let mut cache = ItemCache::default();
        cache.insert("p", &[item("5", HostKind::Artist), item("5", HostKind::Album)]);
        assert_eq!(cache.get("p", "5", NODE_KINDS).unwrap().kind, HostKind::Album);
        assert_eq!(
            cache.get("p", "5", &[HostKind::Artist]).unwrap().kind,
            HostKind::Artist
        );
        assert_eq!(
            cache.get("p", "5", &[HostKind::Track]).unwrap().kind,
            HostKind::Album,
            "newest"
        );
        assert!(cache.get("q", "5", NODE_KINDS).is_none());
        let many: Vec<Item> = (0..ITEM_CACHE * 2 + 1)
            .map(|i| item(&i.to_string(), HostKind::Track))
            .collect();
        cache.insert("p", &many);
        assert!(
            cache.get("p", "0", &[]).is_none(),
            "the oldest generation is gone"
        );
        assert!(cache.get("p", &(ITEM_CACHE * 2).to_string(), &[]).is_some());
    }

    #[test]
    fn collections_queue_playable_tracks_and_keep_the_reason_otherwise() {
        let mut locked = item("t1", HostKind::Track);
        locked.playable = false;
        locked.unplayable = Some(jf_plugin_host::Unplayable {
            reason: jf_plugin_host::UnplayableReason::Region,
            message: None,
        });
        let items = vec![
            item("disc", HostKind::Folder),
            locked.clone(),
            item("t2", HostKind::Track),
            item("t3", HostKind::Track),
        ];
        let (tracks, start) = collection_queue("p", &items, 1).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(start, 0, "the locked entry starts at the next playable one");
        assert_eq!(collection_queue("p", &items, 3).unwrap().1, 1);
        assert_eq!(
            collection_queue("p", &items, 9).unwrap().1,
            1,
            "past the end: the last"
        );
        let error = collection_queue("p", &[locked], 0).unwrap_err().to_string();
        assert_eq!(error, "nothing to play: Not available in your region");
    }

    #[test]
    fn the_warning_is_kept_on_disk_once_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plugins").join("consent.json");
        let mut consent = Consent::load(path.clone());
        assert!(!consent.warning_accepted, "not accepted by default");
        consent.accept().unwrap();
        assert!(consent.warning_accepted);
        assert!(Consent::load(path.clone()).warning_accepted, "kept for good");
        // Accepting again writes nothing new.
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        consent.accept().unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written);
        // An earlier version's per-plugin consents are not this warning.
        std::fs::write(
            &path,
            r#"{"acknowledged": ["community.unofficial.qqmusic"], "downloads": ["community.unofficial.qqmusic"]}"#,
        )
        .unwrap();
        assert!(!Consent::load(path).warning_accepted);
    }
}
