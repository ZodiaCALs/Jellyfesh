//! AI Sorting (ADR-0030 §6): the `AiSorting` slice, groupings and text
//! models.
//!
//! The AI Sorting plugin (the first enabled plugin that declares
//! `sort_songs`) decides Language, Style and Mood; the core decides Singer.
//! One grouping runs at a time, on a thread of its own: it reads each song's
//! lyrics (the file's, the source's or the ones AI Lyrics made), reuses
//! remembered verdicts (`jf_sorting::VerdictCache`), asks the plugin for the
//! rest in batches of 64 with the text model as the plugin's `text` import,
//! applies the artist consensus and orders the groups. Text models download
//! through the shared model store, from Jellyfesh's release.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crossbeam_channel::Sender;
use jf_plugin_host::{self as host, CallError, PluginHost, SortJob, TextAccess, TextFailure};
use jf_session::TrackRef;
use jf_sorting::{Basis, Facet, Keep, Sorted, VerdictCache};

use crate::actor::{Msg, Shared};
use crate::made::MadeLyrics;
use crate::types::{
    AiSortingFacet, AiSortingNeed, AiSortingSnapshot, Collection, CommandId, Event, GroupBasis, GroupBy,
    GroupedSong, Grouping, GroupingState, SongGroup, TextModelState, TextModelStatus,
};

/// Songs one grouping takes at most.
pub(crate) const MAX_SONGS: usize = 10_000;
/// Songs per `sorter.classify` call.
const BATCH: usize = 64;
/// The release text models are attached to.
const RELEASE: &str = "text-models-1";
/// Where verdicts are kept, in the data folder.
const VERDICTS: &str = "ai-sorting/verdicts.json";

/// What the AI Sorting helpers tell the actor.
#[derive(Debug)]
pub(crate) enum SortMsg {
    /// The plugin's plan (for the request `generation`).
    Plan {
        generation: u64,
        result: Result<host::SorterPlan, CallError>,
    },
    /// A grouping moved on.
    Progress { job: u64, progress: f32 },
    /// A grouping ended.
    Finished {
        job: u64,
        result: Result<Vec<SongGroup>, String>,
    },
    /// A model download moved on or ended, or a model was found ready.
    Model { id: String, status: TextModelStatus },
}

/// A song to group, resolved by the actor.
#[derive(Debug, Clone)]
pub(crate) struct SongInput {
    pub track: TrackRef,
    pub entry: Option<i64>,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genres: Vec<String>,
    /// The audio file (library and file songs): lyrics and the language tag.
    pub path: Option<PathBuf>,
}

/// The real text model: the downloaded file, opened on first use.
struct ModelAccess {
    store: jf_models::ModelStore<jf_text::TextModelInfo>,
    open: Mutex<Option<(String, Arc<jf_text::TextModel>)>>,
}

impl TextAccess for ModelAccess {
    fn embed(
        &self,
        model: &str,
        texts: &[String],
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<f32>>, TextFailure> {
        let loaded = {
            let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            match open.as_ref() {
                Some((id, m)) if id == model => m.clone(),
                _ => {
                    let path = self
                        .store
                        .path(model)
                        .ok_or_else(|| TextFailure::ModelMissing(model.to_owned()))?;
                    let m = Arc::new(
                        jf_text::TextModel::open(&path).map_err(|e| TextFailure::Failed(e.to_string()))?,
                    );
                    *open = Some((model.to_owned(), m.clone()));
                    m
                }
            }
        };
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        loaded.embed(&refs, None, cancel).map_err(|e| match e {
            jf_text::TextError::Cancelled => TextFailure::Cancelled,
            other => TextFailure::Failed(other.to_string()),
        })
    }
}

/// The download folder of `release` on the repository `update_url` (GitHub's
/// releases API) names: `https://github.com/{owner}/{repo}/releases/download/{release}`.
pub(crate) fn release_folder(update_url: &str, release: &str) -> Option<String> {
    let rest = update_url.strip_prefix("https://api.github.com/repos/")?;
    let mut parts = rest.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    (!owner.is_empty() && !repo.is_empty() && parts.next()?.starts_with("releases"))
        .then(|| format!("https://github.com/{owner}/{repo}/releases/download/{release}"))
}

/// The text-model store: `<data>/text-models`, downloading from the release.
pub(crate) fn default_store(
    data_dir: &Path,
    update_url: &str,
) -> jf_models::ModelStore<jf_text::TextModelInfo> {
    let dir = data_dir.join("text-models");
    match release_folder(update_url, RELEASE) {
        Some(base) => jf_models::ModelStore::with_base_url(dir, &base, jf_text::catalogue()),
        None => jf_models::ModelStore::new(dir, jf_text::catalogue()),
    }
}

/// The remembered verdicts, read from their file by the first grouping
/// rather than when the core starts: the file holds up to 100,000 of them,
/// and `Core::start` runs on the app's thread.
struct Verdicts {
    path: PathBuf,
    cache: Mutex<Option<VerdictCache>>,
}

impl Verdicts {
    fn new(path: PathBuf) -> Verdicts {
        Verdicts {
            path,
            cache: Mutex::new(None),
        }
    }

    /// Runs `f` on the verdicts, reading the file on first use.
    fn with<T>(&self, f: impl FnOnce(&mut VerdictCache) -> T) -> T {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        f(cache.get_or_insert_with(|| VerdictCache::open(&self.path)))
    }

    /// Clear Sorting Results: forgets the verdicts and deletes the file,
    /// without reading it first.
    fn clear(&self) -> std::io::Result<()> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cache) = cache.as_mut() {
            return cache.clear();
        }
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// The AI Sorting state the actor keeps.
pub(crate) struct AiSorting {
    tx: Sender<Msg>,
    host: Option<PluginHost>,
    /// The plugin, and what identifies its build and settings in the remembered
    /// verdicts' fingerprints (`jf_sorting::plugin_key`).
    plugin: Option<(String, String)>,
    pro: bool,
    plan: Option<host::SorterPlan>,
    generation: u64,
    version: u64,
    store: jf_models::ModelStore<jf_text::TextModelInfo>,
    models: Vec<TextModelState>,
    downloads: HashMap<String, Arc<AtomicBool>>,
    access: Arc<dyn TextAccess>,
    cache: Arc<Verdicts>,
    made: MadeLyrics,
    grouping: Option<Arc<Grouping>>,
    running: Option<(u64, Arc<AtomicBool>)>,
    /// What a grouping offers once done: Sort Playlist, Make a Playlist for Each Group.
    finished_flags: HashMap<u64, (bool, bool)>,
    /// A source's collection being fetched for a grouping.
    pending: Option<(CommandId, Collection)>,
    next_job: u64,
}

impl std::fmt::Debug for AiSorting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiSorting")
            .field("plugin", &self.plugin)
            .field("pro", &self.pro)
            .finish_non_exhaustive()
    }
}

impl AiSorting {
    pub(crate) fn new(
        tx: Sender<Msg>,
        data_dir: &Path,
        store: jf_models::ModelStore<jf_text::TextModelInfo>,
        access: Option<Arc<dyn TextAccess>>,
        host: Option<PluginHost>,
        made: MadeLyrics,
    ) -> AiSorting {
        let models = jf_text::catalogue()
            .iter()
            .map(|m| TextModelState {
                id: m.id.into(),
                name: m.name.into(),
                bytes: m.approx_bytes,
                state: TextModelStatus::NotDownloaded,
            })
            .collect();
        // Whether each model is here (hashing a new file takes a moment).
        let check = store.clone();
        let check_tx = tx.clone();
        let _ = std::thread::Builder::new()
            .name("jf-text-models".into())
            .spawn(move || {
                for m in check.models() {
                    if check.path(m.id).is_some() {
                        let _ = check_tx.send(Msg::Sorting(SortMsg::Model {
                            id: m.id.into(),
                            status: TextModelStatus::Ready,
                        }));
                    }
                }
            });
        let access = access.unwrap_or_else(|| {
            Arc::new(ModelAccess {
                store: store.clone(),
                open: Mutex::new(None),
            })
        });
        AiSorting {
            tx,
            host,
            plugin: None,
            pro: false,
            plan: None,
            generation: 0,
            version: 0,
            store,
            models,
            downloads: HashMap::new(),
            access,
            cache: Arc::new(Verdicts::new(data_dir.join(VERDICTS))),
            made,
            grouping: None,
            running: None,
            finished_flags: HashMap::new(),
            pending: None,
            next_job: 1,
        }
    }

    /// The AI Sorting plugin, if one is installed and on.
    pub(crate) fn plugin(&self) -> Option<&str> {
        self.plugin.as_ref().map(|(id, _)| id.as_str())
    }

    /// The text model the plugin can use now (`text` offers it once it is downloaded and
    /// verified), by its id and checksum: verdicts for Mood and Style are fingerprinted with it,
    /// so that a new or different model sorts those songs again.
    fn ready_model(&self) -> Option<String> {
        let ready = |id: &str| {
            self.models
                .iter()
                .any(|m| m.id == id && m.state == TextModelStatus::Ready)
        };
        self.store
            .models()
            .iter()
            .find(|m| m.id == jf_text::DEFAULT_MODEL && ready(m.id))
            .map(|m| format!("{}\n{}", m.id, m.sha256.unwrap_or(m.release)))
    }

    /// Looks for the plugin again and follows Pro; true when something changed,
    /// its settings included (they change its answers, so they are part of
    /// the key its verdicts are remembered under).
    pub(crate) fn plugins_changed(&mut self, pro: bool, force: bool) -> bool {
        let found = self.host.as_ref().and_then(|host| {
            host.plugins()
                .into_iter()
                .find(|p| p.enabled && p.capabilities.contains(&host::Capability::SortSongs))
                .map(|p| {
                    let key = jf_sorting::plugin_key(&p.version, &p.api_version, &p.settings);
                    (p.id, key)
                })
        });
        if !force && found == self.plugin && pro == self.pro {
            return false;
        }
        if self.pro && !pro {
            // Turning Pro off stops a grouping; nothing is deleted.
            self.cancel();
        }
        self.plugin = found;
        self.pro = pro;
        self.refresh_plan();
        true
    }

    /// Asks the plugin for its plan again (its settings changed, a model arrived).
    pub(crate) fn refresh_plan(&mut self) {
        self.generation += 1;
        self.plan = None;
        let (Some(host), Some(plugin), true) =
            (self.host.clone(), self.plugin().map(str::to_owned), self.pro)
        else {
            return;
        };
        let generation = self.generation;
        let tx = self.tx.clone();
        let _ = std::thread::Builder::new()
            .name("jf-sorter-plan".into())
            .spawn(move || {
                let result = host::wait(&host.sorter_plan(&plugin));
                let _ = tx.send(Msg::Sorting(SortMsg::Plan { generation, result }));
            });
    }

    fn need(&self, by: GroupBy) -> AiSortingNeed {
        if self.plugin.is_none() {
            return AiSortingNeed::Unavailable {
                reason: "AI Sorting is not installed or is turned off".into(),
            };
        }
        if !self.pro {
            return AiSortingNeed::Pro;
        }
        if by == GroupBy::Mood {
            let model = jf_text::model(jf_text::DEFAULT_MODEL);
            let ready = self
                .models
                .iter()
                .any(|m| m.id == jf_text::DEFAULT_MODEL && m.state == TextModelStatus::Ready);
            if let (Some(m), false) = (model, ready) {
                return AiSortingNeed::Model {
                    id: m.id.into(),
                    name: m.name.into(),
                    bytes: m.approx_bytes,
                };
            }
        }
        AiSortingNeed::Nothing
    }

    /// Starts grouping `songs` of `collection` by `by`, replacing a running grouping.
    #[allow(clippy::too_many_arguments, reason = "one grouping's parts")]
    pub(crate) fn start(
        &mut self,
        collection: Collection,
        by: GroupBy,
        songs: Vec<SongInput>,
        ctx: Option<Arc<crate::sources::Ctx>>,
        can_sort_playlist: bool,
        can_make_playlists: bool,
    ) -> Result<u64, String> {
        match self.need(by) {
            AiSortingNeed::Nothing => {}
            AiSortingNeed::Pro => return Err("AI Sorting needs Jellyfesh Pro".into()),
            AiSortingNeed::Model { name, .. } => return Err(format!("download the {name} text model first")),
            AiSortingNeed::Unavailable { reason } => {
                return Err(format!("AI Sorting is unavailable: {reason}"));
            }
        }
        if songs.len() > MAX_SONGS {
            return Err(format!("at most {MAX_SONGS} songs can be sorted at once"));
        }
        self.cancel();
        let job = self.next_job;
        self.next_job += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.running = Some((job, cancel.clone()));
        self.grouping = Some(Arc::new(Grouping {
            id: job,
            collection,
            by,
            state: GroupingState::Running { progress: 0.0 },
            can_sort_playlist: false,
            can_make_playlists: false,
            groups: Vec::new(),
        }));
        let (plugin, key) = self.plugin.clone().unwrap_or_default();
        let run = Run {
            job,
            by,
            plugin,
            key,
            model: self.ready_model(),
            wants_lyrics: self.plan.as_ref().is_none_or(|p| p.lyrics),
            songs,
            ctx,
            made: self.made.clone(),
            host: self.host.clone(),
            access: self.access.clone(),
            cache: self.cache.clone(),
            cancel,
            tx: self.tx.clone(),
            patience: std::cell::RefCell::new(host::patience::Patience::brief()),
        };
        let tx = self.tx.clone();
        let spawned = std::thread::Builder::new()
            .name("jf-sorting".into())
            .spawn(move || run.run());
        if spawned.is_err() {
            let _ = tx.send(Msg::Sorting(SortMsg::Finished {
                job,
                result: Err("could not start a thread".into()),
            }));
        }
        self.finished_flags
            .insert(job, (can_sort_playlist, can_make_playlists));
        Ok(job)
    }

    /// A source's collection is being fetched to be grouped.
    pub(crate) fn set_pending(&mut self, request: CommandId, collection: Collection) {
        self.pending = Some((request, collection));
    }

    /// The collection fetched for a grouping.
    pub(crate) fn take_pending(&mut self) -> Option<Collection> {
        self.pending.take().map(|(_, collection)| collection)
    }

    /// Fetching the collection of the grouping `request` was cancelled.
    pub(crate) fn drop_pending(&mut self, request: CommandId) {
        self.pending.take_if(|(r, _)| *r == request);
    }

    /// Stops the running grouping.
    pub(crate) fn cancel(&mut self) {
        if let Some((job, cancel)) = self.running.take() {
            cancel.store(true, Ordering::Relaxed);
            self.set_state(job, GroupingState::Cancelled);
        }
    }

    fn set_state(&mut self, job: u64, state: GroupingState) {
        if let Some(g) = self.grouping.as_mut().filter(|g| g.id == job) {
            Arc::make_mut(g).state = state;
        }
    }

    /// The finished grouping, for Sort Playlist and Make a Playlist for Each Group.
    pub(crate) fn finished(&self) -> Result<Arc<Grouping>, String> {
        self.grouping
            .clone()
            .filter(|g| g.state == GroupingState::Done)
            .ok_or_else(|| "there is no finished grouping".into())
    }

    /// Whether Pro is active (the playlist commands refuse without it).
    pub(crate) fn require_pro(&self) -> Result<(), String> {
        if self.pro {
            Ok(())
        } else {
            Err("AI Sorting needs Jellyfesh Pro".into())
        }
    }

    /// Handles a helper's message.
    pub(crate) fn on_message(&mut self, msg: SortMsg) {
        match msg {
            SortMsg::Plan { generation, result } => {
                if generation == self.generation {
                    match result {
                        Ok(plan) => self.plan = Some(plan),
                        Err(error) => {
                            tracing::info!(%error, "no plan from the AI Sorting plugin");
                            self.plan = None;
                        }
                    }
                }
            }
            SortMsg::Progress { job, progress } => {
                if self.running.as_ref().is_some_and(|(j, _)| *j == job) {
                    self.set_state(job, GroupingState::Running { progress });
                }
            }
            SortMsg::Finished { job, result } => {
                if self.running.as_ref().is_some_and(|(j, _)| *j == job) {
                    self.running = None;
                    let flags = self.finished_flags.remove(&job).unwrap_or((false, false));
                    if let Some(g) = self.grouping.as_mut().filter(|g| g.id == job) {
                        let g = Arc::make_mut(g);
                        match result {
                            Ok(groups) => {
                                g.groups = groups;
                                g.state = GroupingState::Done;
                                (g.can_sort_playlist, g.can_make_playlists) = flags;
                            }
                            Err(message) => g.state = GroupingState::Failed { message },
                        }
                    }
                }
            }
            SortMsg::Model { id, status } => {
                let ready = status == TextModelStatus::Ready;
                let ended = !matches!(status, TextModelStatus::Downloading { .. });
                if let Some(m) = self.models.iter_mut().find(|m| m.id == id) {
                    m.state = status;
                }
                if ended {
                    self.downloads.remove(&id);
                }
                self.tell_host();
                if ready {
                    self.refresh_plan();
                }
            }
        }
    }

    /// Gives the plugin host the models `text.models` lists.
    fn tell_host(&self) {
        let Some(host) = &self.host else { return };
        host.set_text_models(
            jf_text::catalogue()
                .iter()
                .map(|m| host::TextModel {
                    id: m.id.into(),
                    name: m.name.into(),
                    bytes: m.approx_bytes,
                    ready: self
                        .models
                        .iter()
                        .any(|s| s.id == m.id && s.state == TextModelStatus::Ready),
                    dimensions: m.dimensions,
                    max_tokens: m.max_tokens,
                })
                .collect(),
        );
    }

    /// Downloads a text model, on a thread of its own.
    pub(crate) fn download(&mut self, id: &str) -> Result<(), String> {
        let model = jf_text::model(id).ok_or_else(|| format!("there is no text model {id:?}"))?;
        if self.downloads.contains_key(id) {
            return Ok(());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.downloads.insert(id.to_owned(), cancel.clone());
        if let Some(m) = self.models.iter_mut().find(|m| m.id == id) {
            m.state = TextModelStatus::Downloading { fraction: 0.0 };
        }
        let store = self.store.clone();
        let tx = self.tx.clone();
        let id = model.id.to_owned();
        let _ = std::thread::Builder::new()
            .name("jf-text-download".into())
            .spawn(move || {
                let mut last = -1.0f32;
                let result = store.download(
                    &id,
                    &mut |have, total| {
                        let fraction = if total > 0 {
                            have as f32 / total as f32
                        } else {
                            0.0
                        };
                        if fraction - last >= 0.01 {
                            last = fraction;
                            let _ = tx.send(Msg::Sorting(SortMsg::Model {
                                id: id.clone(),
                                status: TextModelStatus::Downloading { fraction },
                            }));
                        }
                    },
                    &cancel,
                );
                let status = match result {
                    Ok(_) => TextModelStatus::Ready,
                    Err(jf_models::ModelError::Cancelled) => TextModelStatus::NotDownloaded,
                    Err(jf_models::ModelError::Download(message)) => TextModelStatus::Failed { message },
                };
                let _ = tx.send(Msg::Sorting(SortMsg::Model { id, status }));
            });
        Ok(())
    }

    pub(crate) fn cancel_download(&mut self, id: &str) -> Result<(), String> {
        match self.downloads.get(id) {
            Some(cancel) => {
                cancel.store(true, Ordering::Relaxed);
                Ok(())
            }
            None => Err(format!("the text model {id:?} is not downloading")),
        }
    }

    pub(crate) fn delete_model(&mut self, id: &str) -> Result<(), String> {
        if self.downloads.contains_key(id) {
            return Err("the model is downloading; cancel the download first".into());
        }
        self.store.delete(id).map_err(|e| e.to_string())?;
        if let Some(m) = self.models.iter_mut().find(|m| m.id == id) {
            m.state = TextModelStatus::NotDownloaded;
        }
        self.tell_host();
        self.refresh_plan();
        Ok(())
    }

    /// Clear Sorting Results.
    pub(crate) fn clear_results(&mut self) -> Result<(), String> {
        self.cache.clear().map_err(|e| e.to_string())
    }

    /// Publishes the slice.
    pub(crate) fn publish(&mut self, shared: &Shared) {
        self.version += 1;
        let facets = [GroupBy::Language, GroupBy::Singer, GroupBy::Style, GroupBy::Mood]
            .into_iter()
            .map(|by| AiSortingFacet {
                by,
                need: self.need(by),
            })
            .collect();
        let snapshot = Arc::new(AiSortingSnapshot {
            version: self.version,
            available: self.plugin.is_some(),
            plugin: self.plugin().map(str::to_owned),
            engine: self.plan.as_ref().filter(|_| self.pro).map(|p| p.engine.clone()),
            facets,
            models: self.models.clone(),
            grouping: self.grouping.clone(),
        });
        shared.update(|s| s.ai_sorting = snapshot.clone());
        shared.emit(Event::AiSorting(snapshot));
    }
}

/// One grouping, on its own thread.
struct Run {
    job: u64,
    by: GroupBy,
    plugin: String,
    key: String,
    /// The text model the plugin can use, as verdicts are fingerprinted with it.
    model: Option<String>,
    wants_lyrics: bool,
    songs: Vec<SongInput>,
    ctx: Option<Arc<crate::sources::Ctx>>,
    made: MadeLyrics,
    host: Option<PluginHost>,
    access: Arc<dyn TextAccess>,
    cache: Arc<Verdicts>,
    cancel: Arc<AtomicBool>,
    tx: Sender<Msg>,
    /// For the lyrics of a busy source: one for all songs, so that a source that stays busy does
    /// not hold every song up.
    patience: std::cell::RefCell<host::patience::Patience>,
}

/// Seconds since the Unix epoch.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What identifies a song in the cache and the made-lyrics folder.
fn identity(song: &SongInput) -> String {
    match &song.track {
        TrackRef::Source(t) => crate::made::source_identity(&t.plugin, &t.id),
        _ => song
            .path
            .as_deref()
            .map(crate::made::file_identity)
            .unwrap_or_else(|| format!("title:{}", song.title)),
    }
}

impl Run {
    fn run(self) {
        let result = self.group();
        let _ = self.tx.send(Msg::Sorting(SortMsg::Finished {
            job: self.job,
            result,
        }));
    }

    fn progress(&self, progress: f32) {
        let _ = self.tx.send(Msg::Sorting(SortMsg::Progress {
            job: self.job,
            progress: progress.clamp(0.0, 1.0),
        }));
    }

    fn cancelled(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    }

    /// The song's lyrics as AI Sorting reads them.
    fn lyrics(&self, song: &SongInput) -> Option<String> {
        let doc = match &song.track {
            TrackRef::Source(track) => {
                let own = self.ctx.as_ref().and_then(|ctx| {
                    let item = ctx.track_item(track);
                    let stop = || self.cancel.load(Ordering::Relaxed);
                    let found = ctx.lyrics(&track.plugin, &item, &mut self.patience.borrow_mut(), stop);
                    found.ok().flatten().map(|(doc, _)| doc)
                });
                own.or_else(|| self.made.get(&identity(song)).map(|(doc, _)| doc))
            }
            _ => {
                let path = song.path.as_deref()?;
                crate::lyrics::find_lyrics_for_file(path)
                    .map(|(doc, _)| doc)
                    .or_else(|| {
                        self.made
                            .get(&crate::made::file_identity(path))
                            .map(|(doc, _)| doc)
                    })
            }
        }?;
        jf_sorting::plain_lyrics(doc.lines.iter().map(|l| l.text.as_str()))
    }

    /// The sources whose songs AI may not use (`content_policy.ai_processing
    /// = false`, ADR-0035 §5): their names, by plugin. A source not
    /// installed says nothing, as for where its verdicts are kept.
    fn kept_out(&self) -> HashMap<String, String> {
        let host = self
            .host
            .clone()
            .or_else(|| self.ctx.as_ref().map(|ctx| ctx.host.clone()));
        host.map(|h| h.plugins())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.content_policy.ai_processing)
            .map(|p| (p.id, p.name))
            .collect()
    }

    fn group(&self) -> Result<Vec<SongGroup>, String> {
        // Songs whose source keeps them out of AI are not sorted, whatever
        // the grouping: nothing of theirs reaches the plugin or the model.
        let kept_out = self.kept_out();
        let barred: Vec<Option<&str>> = self
            .songs
            .iter()
            .map(|s| match &s.track {
                TrackRef::Source(t) => kept_out.get(&t.plugin).map(String::as_str),
                _ => None,
            })
            .collect();
        let names = jf_sorting::singer_names(
            self.songs
                .iter()
                .zip(&barred)
                .filter(|(_, barred)| barred.is_none())
                .filter_map(|(s, _)| s.artist.as_deref()),
        );
        let mut sorted: Vec<Sorted<usize>> = if self.by == GroupBy::Singer {
            self.songs
                .iter()
                .enumerate()
                .filter(|(i, _)| barred[*i].is_none())
                .map(|(i, s)| Sorted {
                    position: i,
                    item: i,
                    singer: jf_sorting::singer(s.artist.as_deref()),
                    group: jf_sorting::singer(s.artist.as_deref()),
                    basis: Basis::Metadata,
                    confidence: 1.0,
                })
                .collect()
        } else {
            self.classify(&barred)?
        };
        let mut group_names = HashMap::new();
        if self.by == GroupBy::Singer {
            group_names = names;
        }
        // Not Sorted, named after its sources in the collection's order.
        let mut services: Vec<&str> = Vec::new();
        for (i, name) in barred.iter().enumerate() {
            let Some(name) = name else { continue };
            if !services.contains(name) {
                services.push(name);
            }
            sorted.push(Sorted {
                position: i,
                item: i,
                singer: jf_sorting::singer(self.songs[i].artist.as_deref()),
                group: jf_sorting::NOT_SORTED.to_owned(),
                basis: Basis::Source,
                confidence: 1.0,
            });
        }
        if !services.is_empty() {
            group_names.insert(jf_sorting::NOT_SORTED.to_owned(), services.join(", "));
        }
        for s in &sorted {
            if let Some(tag) = s.group.strip_prefix("tag:") {
                group_names.insert(s.group.clone(), tag.to_owned());
            }
        }
        Ok(jf_sorting::group(sorted, &group_names)
            .into_iter()
            .map(|g| SongGroup {
                key: g.key,
                name: g.name,
                songs: g
                    .songs
                    .into_iter()
                    .map(|s| GroupedSong {
                        position: s.position as u32,
                        track: self.songs[s.item].track.clone(),
                        entry: self.songs[s.item].entry,
                        basis: match s.basis {
                            Basis::Tag => GroupBasis::Tag,
                            Basis::Source => GroupBasis::Source,
                            Basis::Lyrics => GroupBasis::Lyrics,
                            Basis::Title => GroupBasis::Title,
                            Basis::Model => GroupBasis::Model,
                            Basis::Artist => GroupBasis::Artist,
                            Basis::Metadata => GroupBasis::Metadata,
                        },
                        confidence: s.confidence,
                    })
                    .collect(),
            })
            .collect())
    }

    /// The verdicts of the songs not `barred` (kept out of AI).
    fn classify(&self, barred: &[Option<&str>]) -> Result<Vec<Sorted<usize>>, String> {
        let (facet, sort_facet) = match self.by {
            GroupBy::Language => (Facet::Language, host::SortFacet::Language),
            GroupBy::Style => (Facet::Style, host::SortFacet::Style),
            _ => (Facet::Mood, host::SortFacet::Mood),
        };
        let host = self.host.clone().ok_or("plugins are not available here")?;
        let info = host.plugins();
        let policy = |plugin: &str| {
            info.iter()
                .find(|p| p.id == plugin)
                .map(|p| p.content_policy.clone())
        };
        let total = self.songs.len().max(1) as f32;
        let mut sorted = Vec::new();
        // Songs not remembered: (index, song for the plugin, identity, fingerprint, keep, ttl).
        let mut pending: Vec<(usize, host::SortSong, String, String, Keep, Option<u64>)> = Vec::new();
        let stamp = now();
        for (i, song) in self.songs.iter().enumerate() {
            self.cancelled()?;
            if barred[i].is_some() {
                continue;
            }
            let wants = self.wants_lyrics && (self.by != GroupBy::Style || song.genres.is_empty());
            let lyrics = if wants { self.lyrics(song) } else { None };
            let language = (self.by == GroupBy::Language)
                .then(|| {
                    song.path
                        .as_deref()
                        .and_then(|p| jf_library::read_file_details(p).ok()?.language)
                })
                .flatten();
            let id = identity(song);
            let fingerprint = jf_sorting::verdict_fingerprint(
                facet,
                &self.plugin,
                &self.key,
                self.model.as_deref(),
                &jf_sorting::SongText {
                    title: &song.title,
                    artist: song.artist.as_deref().unwrap_or(""),
                    album: song.album.as_deref().unwrap_or(""),
                    genres: &song.genres,
                    language: language.as_deref().unwrap_or(""),
                    lyrics: lyrics.as_deref().unwrap_or(""),
                },
            );
            let cached = self
                .cache
                .with(|cache| cache.get(&id, facet, &fingerprint, stamp));
            let singer = jf_sorting::singer(song.artist.as_deref());
            match cached {
                Some((group, basis, confidence)) => sorted.push(Sorted {
                    position: i,
                    item: i,
                    singer,
                    group,
                    basis,
                    confidence,
                }),
                None => {
                    let (keep, ttl) = match &song.track {
                        TrackRef::Source(t) => match policy(&t.plugin) {
                            Some(p) if p.library_storage == host::LibraryStorage::None => {
                                (Keep::Memory, None)
                            }
                            Some(p) => (Keep::Disk, p.metadata_ttl_secs),
                            None => (Keep::Memory, None),
                        },
                        _ => (Keep::Disk, None),
                    };
                    pending.push((
                        i,
                        host::SortSong {
                            key: i as u32,
                            title: song.title.clone(),
                            artist: song.artist.clone(),
                            album: song.album.clone(),
                            genres: song.genres.clone(),
                            language,
                            lyrics,
                        },
                        id,
                        fingerprint,
                        keep,
                        ttl,
                    ));
                }
            }
            if i % 8 == 0 {
                self.progress(0.5 * (i + 1) as f32 / total);
            }
        }
        let asked = pending.len().max(1) as f32;
        for (done, batch) in pending.chunks(BATCH).enumerate() {
            self.cancelled()?;
            let job = SortJob {
                facet: sort_facet,
                songs: batch.iter().map(|p| p.1.clone()).collect(),
                access: self.access.clone(),
                cancel: self.cancel.clone(),
            };
            let verdicts = host::wait(&host.sort_songs(&self.plugin, job)).map_err(|e| match e {
                CallError::Cancelled => "cancelled".to_owned(),
                other => other.to_string(),
            })?;
            self.cache.with(|cache| {
                for (p, v) in batch.iter().zip(verdicts) {
                    let source = matches!(self.songs[p.0].track, TrackRef::Source(_));
                    let basis = match v.basis {
                        host::SortBasis::Stated if source => Basis::Source,
                        host::SortBasis::Stated => Basis::Tag,
                        host::SortBasis::Lyrics => Basis::Lyrics,
                        host::SortBasis::Title => Basis::Title,
                        host::SortBasis::Model => Basis::Model,
                    };
                    cache.put(
                        &p.2,
                        facet,
                        &p.3,
                        (&v.group, basis, v.confidence),
                        p.4,
                        p.5,
                        stamp,
                    );
                    sorted.push(Sorted {
                        position: p.0,
                        item: p.0,
                        singer: jf_sorting::singer(self.songs[p.0].artist.as_deref()),
                        group: v.group,
                        basis,
                        confidence: v.confidence,
                    });
                }
            });
            self.progress(0.5 + 0.5 * ((done + 1) * BATCH) as f32 / asked);
        }
        if let Err(error) = self.cache.with(|cache| cache.save()) {
            tracing::warn!(%error, "could not keep the sorting results");
        }
        jf_sorting::consensus(facet, &mut sorted);
        Ok(sorted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_folder_comes_from_the_update_url() {
        assert_eq!(
            release_folder(
                "https://api.github.com/repos/someone/Project/releases?per_page=10",
                "text-models-1"
            )
            .as_deref(),
            Some("https://github.com/someone/Project/releases/download/text-models-1")
        );
        assert_eq!(release_folder("http://127.0.0.1:9/releases", "x"), None);
        assert_eq!(release_folder("https://api.github.com/repos/someone", "x"), None);
    }

    #[test]
    fn verdicts_are_read_on_first_use_and_cleared_unread() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ai-sorting").join("verdicts.json");
        let mut kept = VerdictCache::open(&path);
        let verdict = ("sad", Basis::Lyrics, 0.5);
        kept.put("song:1", Facet::Mood, "f1", verdict, Keep::Disk, None, 100);
        kept.save().unwrap();
        let unread = |v: &Verdicts| v.cache.lock().unwrap().is_none();

        // Read by the first grouping, not when the core starts.
        let verdicts = Verdicts::new(path.clone());
        assert!(unread(&verdicts));
        assert_eq!(
            verdicts.with(|c| c.get("song:1", Facet::Mood, "f1", 100)),
            Some(("sad".to_owned(), Basis::Lyrics, 0.5))
        );
        verdicts.clear().unwrap();
        assert!(!path.exists());
        assert!(verdicts.with(|c| c.is_empty()));

        // Clear Sorting Results deletes the file without reading it.
        kept.save().unwrap();
        let verdicts = Verdicts::new(path.clone());
        verdicts.clear().unwrap();
        assert!(unread(&verdicts) && !path.exists());
        assert!(verdicts.with(|c| c.is_empty()));
    }
}
