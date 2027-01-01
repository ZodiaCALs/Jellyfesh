//! Downloads from the person's own servers (ADR-0025): a queue in the core.
//!
//! * Only plugins with the `download` capability download, through their
//!   `download` export (where to fetch the file, never a stream URL).
//! * The queue survives a restart (`<data_dir>/downloads.json`), resumes
//!   with HTTP ranges where the server allows (`<file>.part`), retries
//!   network errors with backoff, and waits while the network is off, or
//!   metered with Wi-Fi Only on. At most `at_once` run together.
//! * Files are named by the template, made safe, and never overwrite another
//!   (" (2)"). A converted file gets the checked tags; an original stays byte
//!   for byte unless Add Missing Tags is on, and then gains only the checked
//!   tags it lacks (ADR-0034 §3). Synced lyrics and the cover can be saved
//!   beside it as files (§2); a download remembers them and Remove
//!   Download… deletes them with it.
//! * Finished files join the library (the downloads folder is a library
//!   root), linked to their source songs: those play the file, offline too,
//!   and rows show the Downloaded mark ([`Finished`]).
//! * A download asked with the Download sheet's choices (ADR-0041) keeps
//!   them, across a restart too: its folder, quality, tags and files are
//!   those, the rest Settings › Downloads'.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use jf_plugin_host::filenames::{self, CoverPlace, NameFields, render, unique_file_name};
use jf_plugin_host::patience::Patience;
use jf_plugin_host::{CallError, PluginError};
use jf_session::SourceTrack;
use serde::{Deserialize, Serialize};

use crate::actor::Msg;
use crate::sources::Ctx;
use crate::types::{
    DownloadChoices, DownloadError, DownloadItem, DownloadQuality, DownloadSettings, DownloadState,
    DownloadTags, DownloadsPaused,
};

/// Attempts at a download before it fails (network errors only).
const ATTEMPTS: u32 = 5;
/// The first wait before trying again; it doubles each time.
const BACKOFF: Duration = Duration::from_secs(1);
/// Longest wait for the plugin's answer.
const CALL_WAIT: Duration = Duration::from_secs(25);
/// Progress goes to the actor at most this often.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
/// Redirect hops followed (same origin only, so the headers stay there).
const MAX_REDIRECTS: usize = 3;

/// One core's finished downloads by (plugin, item id), with their files, for
/// playback and for the threads that make rows. Each core has its own: in a
/// process with several (the tests), one core starting must not make another
/// forget its downloads and stream them instead.
#[derive(Debug, Clone, Default)]
pub(crate) struct Finished(Arc<RwLock<HashMap<(String, String), PathBuf>>>);

impl Finished {
    /// The file of a source song's finished download, when it is still
    /// there: the song plays it (offline too).
    pub(crate) fn file(&self, plugin: &str, id: &str) -> Option<PathBuf> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(plugin.to_owned(), id.to_owned()))
            .filter(|path| path.is_file())
            .cloned()
    }

    /// Whether a source song has a finished download (the Downloaded mark).
    pub(crate) fn has(&self, plugin: &str, id: &str) -> bool {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&(plugin.to_owned(), id.to_owned()))
    }
}

/// Why a download failed, as kept on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Failure {
    NotAllowed { service: String },
    NotOffered { service: String },
    Network { message: String },
    Storage { message: String },
    Other { message: String },
    Preview { service: String },
    Protected { service: String },
}

impl Failure {
    fn error(&self) -> DownloadError {
        match self.clone() {
            Failure::NotAllowed { service } => DownloadError::NotAllowed { service },
            Failure::NotOffered { service } => DownloadError::NotOffered { service },
            Failure::Network { message } => DownloadError::Network { message },
            Failure::Storage { message } => DownloadError::Storage { message },
            Failure::Other { message } => DownloadError::Other { message },
            Failure::Preview { service } => DownloadError::Preview { service },
            Failure::Protected { service } => DownloadError::Protected { service },
        }
    }
}

/// Where a download is, as kept on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Status {
    Queued,
    /// Running; queued again after a restart (it resumes).
    Downloading,
    Done,
    Failed {
        failure: Failure,
    },
}

/// One download.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    id: u64,
    track: SourceTrack,
    status: Status,
    bytes_done: u64,
    bytes_total: Option<u64>,
    /// The file: where it goes while it downloads (`.part` beside it), and
    /// where it is once finished.
    path: Option<PathBuf>,
    library_id: Option<i64>,
    original: bool,
    /// The source's name when it was asked for (ADR-0029 §3).
    #[serde(default)]
    source: Option<String>,
    /// The files it saved beside its song (ADR-0034 §2).
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    extras: Extras,
    /// The Download sheet's choices it was asked with (ADR-0041); `None`
    /// follows Settings › Downloads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    choices: Option<DownloadChoices>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    next_id: u64,
    items: Vec<Entry>,
}

/// What a download's thread tells the actor.
#[derive(Debug)]
pub(crate) enum DownloadMsg {
    /// The file it goes to, and whether it is the server's original.
    Started {
        id: u64,
        path: PathBuf,
        original: bool,
    },
    Progress {
        id: u64,
        done: u64,
        total: Option<u64>,
    },
    Finished {
        id: u64,
        path: PathBuf,
        extras: Extras,
    },
    Failed {
        id: u64,
        failure: Failure,
    },
    /// Cancelled, or paused (the network went): it stops where it is.
    Stopped {
        id: u64,
    },
}

/// A download for its thread.
struct Job {
    id: u64,
    plugin: String,
    service: String,
    /// From a community plugin (ADR-0029 §3): the file must be plain audio
    /// and the whole song.
    community: bool,
    item: jf_plugin_host::Item,
    track: SourceTrack,
    settings: DownloadSettings,
    folder: PathBuf,
    /// The file chosen before (a restart resumes it).
    path: Option<PathBuf>,
    stop: Arc<AtomicBool>,
}

/// The download queue.
#[derive(Debug)]
pub(crate) struct Downloads {
    file: PathBuf,
    next_id: u64,
    items: Vec<Entry>,
    /// Running downloads' stop flags.
    running: HashMap<u64, Arc<AtomicBool>>,
    /// The finished ones, as playback and rows see them.
    finished: Finished,
}

impl Downloads {
    /// The queue kept in `file`, noting its finished downloads in
    /// `finished`; downloads that were running are queued again (they
    /// resume).
    pub(crate) fn load(file: PathBuf, finished: Finished) -> Downloads {
        let stored: Stored = std::fs::read(&file)
            .ok()
            .and_then(|bytes| match serde_json::from_slice(&bytes) {
                Ok(stored) => Some(stored),
                Err(e) => {
                    tracing::warn!(path = %file.display(), "ignoring an unreadable download queue: {e}");
                    None
                }
            })
            .unwrap_or_default();
        let mut items = stored.items;
        for entry in &mut items {
            if entry.status == Status::Downloading {
                entry.status = Status::Queued;
            }
        }
        let downloads = Downloads {
            file,
            next_id: stored.next_id.max(1),
            items,
            running: HashMap::new(),
            finished,
        };
        downloads.note_finished();
        downloads
    }

    fn save(&self) {
        let stored = Stored {
            next_id: self.next_id,
            items: self.items.clone(),
        };
        let written = serde_json::to_vec(&stored)
            .map_err(std::io::Error::other)
            .and_then(|bytes| crate::sources::write_atomic(&self.file, &bytes));
        if let Err(e) = written {
            tracing::warn!("could not keep the download queue: {e}");
        }
    }

    /// Updates the finished downloads the rows and playback see.
    fn note_finished(&self) {
        let map: HashMap<(String, String), PathBuf> = self
            .items
            .iter()
            .filter(|e| e.status == Status::Done)
            .filter_map(|e| Some(((e.track.plugin.clone(), e.track.id.clone()), e.path.clone()?)))
            .collect();
        *self.finished.0.write().unwrap_or_else(|e| e.into_inner()) = map;
    }

    /// Queues songs, with the Download sheet's `choices` when it asked
    /// (ADR-0041); one already queued, running or done is left as it is,
    /// and a failed one is queued again with these choices. Returns how many
    /// were added.
    pub(crate) fn add(
        &mut self,
        tracks: Vec<SourceTrack>,
        source: String,
        choices: Option<DownloadChoices>,
    ) -> usize {
        // Kept with each download: only what it downloads with.
        let choices = choices.map(|c| DownloadChoices {
            use_next_time: false,
            dont_ask_again: false,
            ..c
        });
        let mut added = 0;
        for track in tracks {
            let known = self
                .items
                .iter_mut()
                .find(|e| e.track.plugin == track.plugin && e.track.id == track.id);
            match known {
                Some(entry) => {
                    if matches!(entry.status, Status::Failed { .. }) {
                        entry.status = Status::Queued;
                        entry.source = Some(source.clone());
                        if entry.choices != choices {
                            // Another folder or kind of file: named afresh,
                            // and what came before goes.
                            if let Some(path) = entry.path.take() {
                                let _ = std::fs::remove_file(partial(&path));
                            }
                            entry.bytes_done = 0;
                            entry.bytes_total = None;
                        }
                        entry.choices = choices.clone();
                        added += 1;
                    }
                }
                None => {
                    self.items.push(Entry {
                        id: self.next_id,
                        track,
                        status: Status::Queued,
                        bytes_done: 0,
                        bytes_total: None,
                        path: None,
                        library_id: None,
                        original: false,
                        source: Some(source.clone()),
                        extras: Extras::default(),
                        choices: choices.clone(),
                    });
                    self.next_id += 1;
                    added += 1;
                }
            }
        }
        self.save();
        added
    }

    /// Starts queued downloads while fewer than `at_once` run (none while
    /// `paused`). Each runs with `settings` and `folder`, or with the
    /// choices it was asked with over them.
    pub(crate) fn pump(
        &mut self,
        ctx: Option<&Arc<Ctx>>,
        settings: &DownloadSettings,
        folder: &Path,
        paused: bool,
        tx: &Sender<Msg>,
    ) {
        let Some(ctx) = ctx else {
            return;
        };
        if paused {
            return;
        }
        let at_once = settings.at_once.clamp(1, 4) as usize;
        while self.running.len() < at_once {
            let Some(entry) = self.items.iter_mut().find(|e| e.status == Status::Queued) else {
                break;
            };
            let stop = Arc::new(AtomicBool::new(false));
            let job = Job {
                id: entry.id,
                plugin: entry.track.plugin.clone(),
                service: ctx
                    .host
                    .plugin(&entry.track.plugin)
                    .map_or_else(|| entry.track.plugin.clone(), |info| info.name),
                community: ctx
                    .host
                    .plugin(&entry.track.plugin)
                    .is_none_or(|info| !info.official),
                item: ctx.track_item(&entry.track),
                track: entry.track.clone(),
                settings: entry
                    .choices
                    .as_ref()
                    .map_or_else(|| settings.clone(), |c| c.applied_to(settings)),
                folder: entry_folder(entry, folder),
                path: entry.path.clone(),
                stop: stop.clone(),
            };
            entry.status = Status::Downloading;
            self.running.insert(entry.id, stop);
            let (ctx, tx) = (ctx.clone(), tx.clone());
            let spawned = std::thread::Builder::new()
                .name("jf-download".into())
                .spawn(move || run(&ctx, job, &tx));
            if let Err(e) = spawned {
                let id = entry.id;
                entry.status = Status::Failed {
                    failure: Failure::Other {
                        message: e.to_string(),
                    },
                };
                self.running.remove(&id);
                break;
            }
        }
    }

    /// A message from a download's thread; `true` when a file finished.
    pub(crate) fn on_msg(&mut self, msg: DownloadMsg, offline: bool) -> bool {
        let id = match &msg {
            DownloadMsg::Started { id, .. }
            | DownloadMsg::Progress { id, .. }
            | DownloadMsg::Finished { id, .. }
            | DownloadMsg::Failed { id, .. }
            | DownloadMsg::Stopped { id } => *id,
        };
        let Some(entry) = self.items.iter_mut().find(|e| e.id == id) else {
            // Cancelled meanwhile.
            self.running.remove(&id);
            return false;
        };
        let mut finished = false;
        match msg {
            DownloadMsg::Started { path, original, .. } => {
                entry.path = Some(path);
                entry.original = original;
            }
            DownloadMsg::Progress { done, total, .. } => {
                entry.bytes_done = done;
                entry.bytes_total = total;
                return false; // not kept on disk each time
            }
            DownloadMsg::Finished { path, extras, .. } => {
                self.running.remove(&id);
                entry.status = Status::Done;
                entry.bytes_total = Some(entry.bytes_done.max(file_size(&path)));
                entry.bytes_done = entry.bytes_total.unwrap_or_default();
                entry.path = Some(path);
                entry.extras = extras;
                finished = true;
            }
            DownloadMsg::Failed { failure, .. } => {
                self.running.remove(&id);
                // The network went: it waits for it rather than failing.
                entry.status = if offline && matches!(failure, Failure::Network { .. }) {
                    Status::Queued
                } else {
                    Status::Failed { failure }
                };
            }
            DownloadMsg::Stopped { .. } => {
                self.running.remove(&id);
                if entry.status == Status::Downloading {
                    entry.status = Status::Queued;
                }
            }
        }
        self.save();
        if finished {
            self.note_finished();
        }
        finished
    }

    /// The folder a download goes to: the one its choices name, else
    /// `folder` (the downloads folder). `None` for no such download.
    pub(crate) fn folder_of(&self, id: u64, folder: &Path) -> Option<PathBuf> {
        self.items
            .iter()
            .find(|e| e.id == id)
            .map(|e| entry_folder(e, folder))
    }

    /// Notes the library tracks of finished files (after the library scanned
    /// them), with `id_of`; `true` when one was found.
    pub(crate) fn link(&mut self, id_of: impl Fn(&Path) -> Option<i64>) -> bool {
        let mut changed = false;
        for entry in &mut self.items {
            if entry.status == Status::Done
                && entry.library_id.is_none()
                && let Some(path) = &entry.path
                && let Some(id) = id_of(path)
            {
                entry.library_id = Some(id);
                changed = true;
            }
        }
        if changed {
            self.save();
        }
        changed
    }

    /// Stops the running downloads: they wait, and resume on the next pump.
    pub(crate) fn pause_all(&mut self) {
        for stop in self.running.values() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Cancels a download that has not finished; its partial file goes.
    pub(crate) fn cancel(&mut self, id: u64) -> Result<(), String> {
        let at = self
            .items
            .iter()
            .position(|e| e.id == id && e.status != Status::Done)
            .ok_or("no such download in progress")?;
        let entry = self.items.remove(at);
        if let Some(stop) = self.running.remove(&id) {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(path) = &entry.path {
            let _ = std::fs::remove_file(partial(path));
        }
        self.save();
        Ok(())
    }

    /// Queues a failed download again.
    pub(crate) fn retry(&mut self, id: u64) -> Result<(), String> {
        let entry = self
            .items
            .iter_mut()
            .find(|e| e.id == id && matches!(e.status, Status::Failed { .. }))
            .ok_or("no such failed download")?;
        entry.status = Status::Queued;
        self.save();
        Ok(())
    }

    /// Removes a finished download and deletes its file, its `.lrc` and the
    /// files it saved beside it; its album's cover goes with the last
    /// download in that folder (until then another one there keeps it).
    /// Returns the file for the library to forget.
    pub(crate) fn remove(&mut self, id: u64) -> Result<Option<PathBuf>, String> {
        let at = self
            .items
            .iter()
            .position(|e| e.id == id && e.status == Status::Done)
            .ok_or("no such finished download")?;
        let entry = self.items.remove(at);
        let path = entry.path.clone();
        if let Some(path) = &path {
            delete_file(path)?;
        }
        delete_extras(&entry.extras.files);
        if let Some(cover) = entry.extras.album_cover {
            let folder = cover.parent().map(Path::to_path_buf);
            let heir = self.items.iter_mut().find(|e| {
                e.status == Status::Done
                    && e.extras.album_cover.is_none()
                    && e.path.as_deref().and_then(Path::parent) == folder.as_deref()
            });
            match heir {
                Some(heir) => heir.extras.album_cover = Some(cover),
                None => delete_extras(&[cover]),
            }
        }
        self.save();
        self.note_finished();
        Ok(path)
    }

    /// Remove All Downloads: stops the running ones and deletes every file;
    /// returns the finished files for the library to forget.
    pub(crate) fn remove_all(&mut self) -> Result<Vec<PathBuf>, String> {
        for stop in self.running.values() {
            stop.store(true, Ordering::Relaxed);
        }
        self.running.clear();
        let mut removed = Vec::new();
        let mut failed = None;
        for entry in std::mem::take(&mut self.items) {
            let Some(path) = entry.path else { continue };
            if entry.status == Status::Done {
                delete_extras(&entry.extras.files);
                delete_extras(entry.extras.album_cover.as_slice());
                match delete_file(&path) {
                    Ok(()) => removed.push(path),
                    Err(e) => failed = Some(e),
                }
            } else {
                let _ = std::fs::remove_file(partial(&path));
            }
        }
        self.save();
        self.note_finished();
        match failed {
            Some(error) => Err(error),
            None => Ok(removed),
        }
    }

    /// The slice's items: downloads in progress in queue order, then the
    /// finished ones by album; and the space the finished ones take.
    /// The slice's items and the space finished ones take; `name_of` names a
    /// source for downloads kept from before their source was remembered.
    pub(crate) fn items(&self, name_of: impl Fn(&str) -> String) -> (Vec<DownloadItem>, u64) {
        let item = |e: &Entry| DownloadItem {
            id: e.id,
            track: e.track.clone(),
            source: e.source.clone().unwrap_or_else(|| name_of(&e.track.plugin)),
            state: match &e.status {
                Status::Queued => DownloadState::Queued,
                Status::Downloading => DownloadState::Downloading,
                Status::Done => DownloadState::Done,
                Status::Failed { failure } => DownloadState::Failed {
                    error: failure.error(),
                },
            },
            bytes_done: e.bytes_done,
            bytes_total: e.bytes_total,
            path: e.path.clone().filter(|_| e.status == Status::Done),
            library_id: e.library_id,
            original: e.original,
        };
        let mut items: Vec<DownloadItem> = self
            .items
            .iter()
            .filter(|e| e.status != Status::Done)
            .map(item)
            .collect();
        let mut done: Vec<&Entry> = self.items.iter().filter(|e| e.status == Status::Done).collect();
        done.sort_by(|a, b| {
            (a.track.album.as_deref(), a.track.title.as_str())
                .cmp(&(b.track.album.as_deref(), b.track.title.as_str()))
        });
        let used = done.iter().filter_map(|e| e.path.as_deref()).map(file_size).sum();
        items.extend(done.into_iter().map(item));
        (items, used)
    }
}

/// Why queued downloads cannot run now.
pub(crate) fn paused(online: bool, metered: bool, settings: &DownloadSettings) -> Option<DownloadsPaused> {
    if !online {
        Some(DownloadsPaused::Offline)
    } else if metered && settings.wifi_only {
        Some(DownloadsPaused::Metered)
    } else {
        None
    }
}

/// The folder `entry` downloads to: its choices', else `folder`.
fn entry_folder(entry: &Entry, folder: &Path) -> PathBuf {
    entry
        .choices
        .as_ref()
        .and_then(|c| c.folder.clone())
        .unwrap_or_else(|| folder.to_path_buf())
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Where a file downloads to before it is finished.
fn partial(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// Deletes files a download saved beside its song; one already gone is fine.
fn delete_extras(files: &[PathBuf]) {
    for file in files {
        if let Err(e) = std::fs::remove_file(file)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(path = %file.display(), "could not delete: {e}");
        }
    }
}

fn delete_file(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("could not delete {}: {e}", path.display())),
    }
    let _ = std::fs::remove_file(path.with_extension("lrc"));
    Ok(())
}

/// The plugin API's quality for a download.
fn host_quality(quality: DownloadQuality) -> jf_plugin_host::DownloadQuality {
    match quality {
        DownloadQuality::Original => jf_plugin_host::DownloadQuality::Original,
        DownloadQuality::High => jf_plugin_host::DownloadQuality::High,
        DownloadQuality::Normal => jf_plugin_host::DownloadQuality::Normal,
        DownloadQuality::Low => jf_plugin_host::DownloadQuality::Low,
    }
}

/// The file a song downloads to: the template's folders and name under
/// `folder`, never another file's name.
pub(crate) fn target(
    folder: &Path,
    template: &str,
    track: &SourceTrack,
    item: &jf_plugin_host::Item,
    service: &str,
    container: &str,
) -> PathBuf {
    let mut parts = render(template, &name_fields(track, item, service));
    let stem = parts.pop().unwrap_or_else(|| track.title.clone());
    let dir = parts
        .iter()
        .fold(folder.to_path_buf(), |dir, part| dir.join(part));
    let name = unique_file_name(&stem, container, |name| {
        let path = dir.join(name);
        path.exists() || partial(&path).exists()
    });
    dir.join(name)
}

/// Runs one download on its own thread.
fn run(ctx: &Ctx, job: Job, tx: &Sender<Msg>) {
    let send = |msg: DownloadMsg| {
        let _ = tx.send(Msg::Download(msg));
    };
    match download(ctx, &job, &send) {
        Ok((path, extras)) => send(DownloadMsg::Finished {
            id: job.id,
            path,
            extras,
        }),
        Err(None) => send(DownloadMsg::Stopped { id: job.id }),
        Err(Some(failure)) => send(DownloadMsg::Failed { id: job.id, failure }),
    }
}

/// Fetches, names and tags one file, with the files beside it; `Err(None)`
/// when it was stopped.
fn download(ctx: &Ctx, job: &Job, send: &dyn Fn(DownloadMsg)) -> Result<(PathBuf, Extras), Option<Failure>> {
    let quality = host_quality(job.settings.quality);
    // Nobody waits for it: a busy source may take its time (ADR-0053).
    let stop = || job.stop.load(Ordering::Relaxed);
    let info = ctx
        .patiently(&job.plugin, &mut Patience::long(), stop, || {
            ctx.host
                .in_background()
                .download(&job.plugin, job.item.clone(), quality)
                .recv_timeout(CALL_WAIT)
                .unwrap_or(Err(CallError::Timeout))
        })
        .map_err(|error| {
            if stop() {
                return None;
            }
            tracing::debug!(plugin = %job.plugin, %error, "no download from the plugin");
            Some(match error {
                CallError::Plugin(PluginError::Unsupported) => Failure::NotAllowed {
                    service: job.service.clone(),
                },
                CallError::NotDeclared(_) => Failure::NotOffered {
                    service: job.service.clone(),
                },
                CallError::Plugin(PluginError::Network(why)) => Failure::Network {
                    message: ctx.host.say(&job.plugin, &why),
                },
                error => Failure::Other {
                    message: ctx.words(&job.plugin, &error),
                },
            })
        })?;
    let path = match &job.path {
        // A restart resumes the file chosen before (same kind of file).
        Some(path) if path.extension().and_then(|e| e.to_str()) == Some(info.container.as_str()) => {
            path.clone()
        }
        _ => target(
            &job.folder,
            &job.settings.name_template,
            &job.track,
            &job.item,
            &job.service,
            &info.container,
        ),
    };
    send(DownloadMsg::Started {
        id: job.id,
        path: path.clone(),
        original: info.original,
    });
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Some(storage(&e)))?;
    }
    let part = partial(&path);
    let mut wait = BACKOFF;
    for attempt in 1..=ATTEMPTS {
        match fetch(&info, &part, job, send) {
            Ok(()) => break,
            Err(Fetch::Stopped) => return Err(None),
            Err(Fetch::Failed(failure)) => return Err(Some(failure)),
            Err(Fetch::Network(message)) => {
                if attempt == ATTEMPTS {
                    return Err(Some(Failure::Network { message }));
                }
                tracing::debug!(id = job.id, attempt, %message, "download interrupted; trying again");
                let until = Instant::now() + wait;
                while Instant::now() < until {
                    if job.stop.load(Ordering::Relaxed) {
                        return Err(None);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                wait *= 2;
            }
        }
    }
    if job.community
        && let Err(failure) = whole_plain_song(&part, job)
    {
        let _ = std::fs::remove_file(&part);
        return Err(Some(failure));
    }
    std::fs::rename(&part, &path).map_err(|e| Some(storage(&e)))?;
    let extras = finish(ctx, job, &path, info.original);
    Ok((path, extras))
}

/// A community download (ADR-0029 §3) must be a plain audio file Jellyfesh
/// plays, never a protected (encrypted) one, and the whole song, never a
/// preview: shorter than half the song's listed length (songs listed at a
/// minute or more) counts as a preview.
fn whole_plain_song(path: &Path, job: &Job) -> Result<(), Failure> {
    let mut head = [0u8; 12];
    let read = std::fs::File::open(path)
        .and_then(|mut file| file.read(&mut head))
        .map_err(|e| storage(&e))?;
    if !plain_audio(&head[..read]) {
        return Err(Failure::Protected {
            service: job.service.clone(),
        });
    }
    let listed = job.item.duration_ms.map(u64::from).or(job.track.duration_ms);
    if let (Some(listed), Some(found)) = (listed, audio_duration_ms(path))
        && listed >= 60_000
        && found.saturating_mul(2) < listed
    {
        return Err(Failure::Preview {
            service: job.service.clone(),
        });
    }
    Ok(())
}

/// Whether a file starts like the plain audio Jellyfesh plays: FLAC, MP3 (an
/// ID3 tag or a frame), ADTS AAC, Ogg, WAV, AIFF, CAF, Matroska or MP4.
fn plain_audio(head: &[u8]) -> bool {
    let at = |offset: usize, magic: &[u8]| head.get(offset..offset + magic.len()) == Some(magic);
    at(0, b"fLaC")
        || at(0, b"ID3")
        || at(0, b"OggS")
        || at(0, b"caff")
        || at(0, &[0x1A, 0x45, 0xDF, 0xA3])
        || (at(0, b"RIFF") && at(8, b"WAVE"))
        || (at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")))
        || at(4, b"ftyp")
        || (head.len() >= 2 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0)
}

/// How long an audio file plays, if its header says (the library's reader,
/// which knows a file by its content).
fn audio_duration_ms(path: &Path) -> Option<u64> {
    jf_library::read_file_tags(path, false).ok()?.duration_ms
}

fn storage(error: &std::io::Error) -> Failure {
    Failure::Storage {
        message: error.to_string(),
    }
}

enum Fetch {
    Stopped,
    Network(String),
    Failed(Failure),
}

/// Fetches the file into `part`, resuming what is there when the server
/// takes ranges.
fn fetch(
    info: &jf_plugin_host::DownloadInfo,
    part: &Path,
    job: &Job,
    send: &dyn Fn(DownloadMsg),
) -> Result<(), Fetch> {
    let have = file_size(part);
    let mut url = url::Url::parse(&info.url).map_err(|e| {
        Fetch::Failed(Failure::Other {
            message: e.to_string(),
        })
    })?;
    let mut response = None;
    for _ in 0..=MAX_REDIRECTS {
        let range = format!("bytes={have}-");
        let mut headers: Vec<(&str, &str)> = info
            .headers
            .iter()
            .map(|h| (h.name.as_str(), h.value.as_str()))
            .collect();
        if have > 0 {
            headers.push(("range", &range));
        }
        let answer = crate::sources::http_get_long(&url, &headers).map_err(Fetch::Network)?;
        let status = answer.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let next = answer
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .and_then(|location| url.join(location).ok())
                .filter(|next| matches!(next.scheme(), "http" | "https") && next.origin() == url.origin())
                .ok_or_else(|| {
                    Fetch::Failed(Failure::Other {
                        message: "the server redirected the download elsewhere".into(),
                    })
                })?;
            url = next;
            continue;
        }
        response = Some(answer);
        break;
    }
    let mut response = response.ok_or_else(|| {
        Fetch::Failed(Failure::Other {
            message: "the server redirected the download too often".into(),
        })
    })?;
    let status = response.status().as_u16();
    let resumed = status == 206 && have > 0;
    match status {
        200 | 206 => {}
        401 | 403 => {
            return Err(Fetch::Failed(Failure::NotAllowed {
                service: job.service.clone(),
            }));
        }
        // Gone past the end: the part is the whole file.
        416 if have > 0 => return Ok(()),
        500..=599 => return Err(Fetch::Network(format!("the server answered {status}"))),
        _ => {
            return Err(Fetch::Failed(Failure::Other {
                message: format!("the server answered {status}"),
            }));
        }
    }
    // A refusal in the body is no file: Subsonic answers 200 with its JSON
    // error 50 when the server decides the account may not download.
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ["application/json", "application/xml", "text/"]
        .iter()
        .any(|kind| content_type.starts_with(kind))
    {
        return Err(Fetch::Failed(Failure::NotAllowed {
            service: job.service.clone(),
        }));
    }
    let length = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let total = match (resumed, length) {
        (true, Some(rest)) => Some(have + rest),
        (false, Some(all)) => Some(all),
        _ => info.size,
    };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(part)
        .map_err(|e| Fetch::Failed(storage(&e)))?;
    let mut done = if resumed { have } else { 0 };
    let mut body = response.body_mut().as_reader();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut last = Instant::now();
    loop {
        if job.stop.load(Ordering::Relaxed) {
            return Err(Fetch::Stopped);
        }
        let read = body
            .read(&mut buffer)
            .map_err(|e| Fetch::Network(e.to_string()))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|e| Fetch::Failed(storage(&e)))?;
        done += read as u64;
        if last.elapsed() >= PROGRESS_EVERY {
            last = Instant::now();
            send(DownloadMsg::Progress {
                id: job.id,
                done,
                total,
            });
        }
    }
    file.flush().map_err(|e| Fetch::Failed(storage(&e)))?;
    if let Some(total) = total
        && done < total
    {
        return Err(Fetch::Network(format!(
            "the connection ended at {done} of {total} bytes"
        )));
    }
    send(DownloadMsg::Progress {
        id: job.id,
        done,
        total,
    });
    Ok(())
}

/// The files a download saved beside its song (ADR-0034 §2), remembered so
/// Remove Download… deletes them with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Extras {
    /// Named after the song: its `.lrc` and its own cover image.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) files: Vec<PathBuf>,
    /// The album's `cover.<ext>` it saved in its folder: it goes with the
    /// last download there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) album_cover: Option<PathBuf>,
}

impl Extras {
    fn is_empty(&self) -> bool {
        self.files.is_empty() && self.album_cover.is_none()
    }
}

/// The size a cover file is asked for (ADR-0034 §2): as the source scales
/// it, never enlarged by Jellyfesh.
const COVER_FILE_SIZE: u32 = 1200;

/// The fields a song's names are made of: the album artist is its artist.
fn name_fields(track: &SourceTrack, item: &jf_plugin_host::Item, service: &str) -> NameFields {
    NameFields {
        artist: track.artist.clone(),
        album_artist: track.artist.clone(),
        album: track.album.clone(),
        title: track.title.clone(),
        track: item.track_number,
        disc: item.disc_number,
        year: item.year,
        source: Some(service.to_owned()),
    }
}

/// The tags the settings check, as the library takes them.
fn selection(tags: &DownloadTags) -> jf_library::TagSelection {
    jf_library::TagSelection {
        title: tags.title,
        artist: tags.artist,
        album: tags.album,
        album_artist: tags.album_artist,
        track: tags.track,
        disc: tags.disc,
        year: tags.year,
        genre: tags.genre,
        cover: tags.cover,
        lyrics: tags.lyrics,
    }
}

/// What goes beside a finished file and into its tags (ADR-0034): synced
/// lyrics in a `.lrc` with Save .lrc Files; the cover with Save Cover Image;
/// and the checked tags, always into a converted file, into an original
/// only with Add Missing Tags on (and only those it lacks). An original
/// stays byte for byte otherwise. Returns the files saved beside the song.
fn finish(ctx: &Ctx, job: &Job, path: &Path, original: bool) -> Extras {
    let settings = &job.settings;
    let mut extras = Extras::default();
    let mode = tag_mode(original, settings);
    let tag_lyrics = mode.is_some() && settings.tags.lyrics;
    let lyrics = (tag_lyrics || settings.save_lrc_files)
        .then(|| {
            let stop = || job.stop.load(Ordering::Relaxed);
            let found = ctx.lyrics(&job.plugin, &job.item, &mut Patience::brief(), stop);
            found.ok().flatten()
        })
        .flatten();
    let synced = lyrics
        .as_ref()
        .is_some_and(|(doc, synced)| *synced && doc.timing != jf_lyrics::Timing::Unsynced);
    let text = lyrics.as_ref().map(|(doc, _)| jf_lyrics::tag_text(doc, synced));
    if settings.save_lrc_files
        && synced
        && let Some(text) = &text
    {
        let lrc = path.with_extension("lrc");
        match std::fs::write(&lrc, text) {
            Ok(()) => extras.files.push(lrc),
            Err(e) => tracing::warn!(path = %path.display(), "could not write the .lrc file: {e}"),
        }
    }
    if settings.save_cover_image {
        save_cover(ctx, job, path, &mut extras);
    }
    if let Some(mode) = mode {
        let tags = jf_library::SongTags {
            title: job.track.title.clone(),
            artist: job.track.artist.clone(),
            album: job.track.album.clone(),
            album_artist: job.track.artist.clone(),
            track: job.item.track_number,
            disc: job.item.disc_number,
            year: job.item.year,
            genre: settings
                .tags
                .genre
                .then(|| ctx.genre(&job.plugin, &job.item))
                .flatten(),
            cover: settings
                .tags
                .cover
                .then(|| ctx.artwork(&job.plugin, &job.item, job.item.artwork.clone(), None))
                .flatten(),
            lyrics: tag_lyrics.then_some(text).flatten(),
        };
        if let Err(e) = jf_library::write_song_tags(path, &tags, &selection(&settings.tags), mode) {
            tracing::warn!(path = %path.display(), "could not tag the download: {e}");
        }
    }
    extras
}

/// How a finished file takes its tags: a converted one always (the checked
/// tags replace its own, the others go); an original only with Add Missing
/// Tags on (the checked tags it lacks). `None`: the file is not touched.
fn tag_mode(original: bool, settings: &DownloadSettings) -> Option<jf_library::TagMode> {
    match (original, settings.add_missing_tags) {
        (false, _) => Some(jf_library::TagMode::Replace),
        (true, true) => Some(jf_library::TagMode::AddMissing),
        (true, false) => None,
    }
}

/// Save Cover Image (ADR-0034 §2): the song's cover beside it, in its
/// album's folder or named after it. Nothing when the album's folder has a
/// cover already (a second song of the album, or the person's own), when
/// the source has none, or when it is not a picture the library reads.
fn save_cover(ctx: &Ctx, job: &Job, path: &Path, extras: &mut Extras) {
    let (Some(folder), Some(song_file)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return;
    };
    let fields = name_fields(&job.track, &job.item, &job.service);
    let place = filenames::cover_place(&job.settings.name_template, &fields);
    if place == CoverPlace::AlbumFolder && has_folder_art(folder) {
        return;
    }
    let listed = job.item.artwork.clone();
    let Some(bytes) = ctx.artwork(&job.plugin, &job.item, listed, Some(COVER_FILE_SIZE)) else {
        return;
    };
    let Some(cover) = cover_path(place, folder, song_file, &bytes) else {
        tracing::info!(path = %path.display(), "the source's cover is not a picture the library reads");
        return;
    };
    match write_new(&cover, &bytes) {
        Ok(true) => match place {
            CoverPlace::AlbumFolder => extras.album_cover = Some(cover),
            CoverPlace::BesideSong => extras.files.push(cover),
        },
        Ok(false) => {}
        Err(e) => tracing::warn!(path = %cover.display(), "could not save the cover: {e}"),
    }
}

/// Where the cover of the song saved as `song_file` in `folder` goes, by its
/// picture's format.
fn cover_path(place: CoverPlace, folder: &Path, song_file: &str, picture: &[u8]) -> Option<PathBuf> {
    let extension = filenames::image_extension(picture)?;
    Some(folder.join(filenames::cover_file_name(place, song_file, extension)))
}

/// Whether `folder` has a cover the library reads (`cover.jpg`, `folder.png`, …).
fn has_folder_art(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_str().is_some_and(filenames::is_folder_art))
    })
}

/// Writes a file that must not exist yet: `false` when one does (it is never
/// replaced). Two downloads that finish together cannot both write it.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e),
    };
    if let Err(e) = file.write_all(bytes).and_then(|()| file.flush()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> SourceTrack {
        SourceTrack {
            plugin: "org.example.server".into(),
            id: id.into(),
            title: format!("Song {id}"),
            artist: Some("Someone".into()),
            album: Some("Album".into()),
            duration_ms: None,
            artwork_url: None,
            isrc: None,
            artist_id: None,
            album_id: None,
        }
    }

    #[test]
    fn the_queue_survives_a_restart_and_running_downloads_resume() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("downloads.json");
        let finished = Finished::default();
        let mut queue = Downloads::load(file.clone(), finished.clone());
        assert_eq!(queue.add(vec![song("a"), song("b")], "Server".into(), None), 2);
        assert_eq!(queue.add(vec![song("a")], "Server".into(), None), 0, "once");
        queue.items[0].status = Status::Downloading;
        let done = dir.path().join("Song b.flac");
        std::fs::write(&done, b"fLaC").unwrap();
        queue.items[1].status = Status::Done;
        queue.items[1].path = Some(done.clone());
        queue.save();
        queue.note_finished();
        // Another core's queue has its own: loading it forgets none of these.
        let _other = Downloads::load(dir.path().join("other.json"), Finished::default());
        assert!(finished.has("org.example.server", "b"));
        assert!(!finished.has("org.example.server", "a"), "not finished");
        assert_eq!(finished.file("org.example.server", "b"), Some(done.clone()));

        let mut again = Downloads::load(file, Finished::default());
        assert_eq!(again.items[0].status, Status::Queued, "resumes");
        let (items, used) = again.items(|plugin| format!("{plugin}?"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].state, DownloadState::Queued);
        assert_eq!(items[1].state, DownloadState::Done);
        assert_eq!(used, 4);
        // Each says which source it came from, kept with it (ADR-0029 §3).
        assert!(items.iter().all(|i| i.source == "Server"));
        again.items[0].source = None;
        let (items, _) = again.items(|plugin| format!("{plugin}?"));
        assert_eq!(
            items[0].source, "org.example.server?",
            "kept from before: the plugin's name now"
        );
    }

    #[test]
    fn downloads_keep_the_choices_they_were_asked_with() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("downloads.json");
        let default_folder = dir.path().join("Jellyfesh");
        let mut queue = Downloads::load(file.clone(), Finished::default());
        let chosen = DownloadChoices {
            folder: Some(dir.path().join("Elsewhere")),
            quality: DownloadQuality::High,
            save_cover_image: true,
            use_next_time: true,
            dont_ask_again: true,
            ..DownloadChoices::default()
        };
        assert_eq!(
            queue.add(vec![song("a")], "Server".into(), Some(chosen.clone())),
            1
        );
        assert_eq!(queue.add(vec![song("b")], "Server".into(), None), 1);
        let (a, b) = (queue.items[0].id, queue.items[1].id);
        // Kept across a restart, without what was only for the settings.
        let again = Downloads::load(file.clone(), Finished::default());
        let kept = again.items[0].choices.clone().expect("kept with it");
        assert_eq!(
            kept,
            DownloadChoices {
                use_next_time: false,
                dont_ask_again: false,
                ..chosen.clone()
            }
        );
        assert_eq!(again.items[1].choices, None, "follows the settings");
        // Its folder is the chosen one; the other goes to the downloads folder.
        assert_eq!(
            again.folder_of(a, &default_folder),
            Some(dir.path().join("Elsewhere"))
        );
        assert_eq!(again.folder_of(b, &default_folder), Some(default_folder.clone()));
        assert_eq!(again.folder_of(99, &default_folder), None);
        // A queue kept before v0.1.1 has no choices and reads as before.
        let old = r#"{"next_id":2,"items":[{"id":1,"track":{"plugin":"p","id":"t","title":"T","artist":null,"album":null,"duration_ms":null,"artwork_url":null,"isrc":null},"status":{"state":"queued"},"bytes_done":0,"bytes_total":null,"path":null,"library_id":null,"original":false}]}"#;
        std::fs::write(&file, old).unwrap();
        let read = Downloads::load(file, Finished::default());
        assert_eq!(read.items.len(), 1);
        assert_eq!(read.items[0].choices, None);
    }

    #[test]
    fn a_failed_download_asked_again_takes_the_new_choices() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = Downloads::load(dir.path().join("downloads.json"), Finished::default());
        queue.add(vec![song("a")], "Server".into(), None);
        let path = dir.path().join("Someone/Album/Song a.flac");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(partial(&path), b"half").unwrap();
        queue.items[0].path = Some(path.clone());
        queue.items[0].bytes_done = 4;
        queue.items[0].status = Status::Failed {
            failure: Failure::Network {
                message: "gone".into(),
            },
        };
        // The same choices resume what came.
        assert_eq!(queue.add(vec![song("a")], "Server".into(), None), 1);
        assert_eq!(queue.items[0].status, Status::Queued);
        assert_eq!(queue.items[0].path.as_deref(), Some(path.as_path()));
        assert!(partial(&path).exists());
        // Other choices: another folder, so the file is named afresh.
        queue.items[0].status = Status::Failed {
            failure: Failure::Network {
                message: "gone".into(),
            },
        };
        let elsewhere = DownloadChoices {
            folder: Some(dir.path().join("Elsewhere")),
            ..DownloadChoices::default()
        };
        assert_eq!(
            queue.add(vec![song("a")], "Server".into(), Some(elsewhere.clone())),
            1
        );
        assert_eq!(queue.items[0].choices, Some(elsewhere));
        assert_eq!(queue.items[0].path, None);
        assert_eq!(queue.items[0].bytes_done, 0);
        assert!(!partial(&path).exists(), "the partial file goes");
        // One queued already keeps its own choices.
        assert_eq!(queue.add(vec![song("a")], "Server".into(), None), 0);
        assert!(queue.items[0].choices.is_some());
    }

    #[test]
    fn community_downloads_must_be_plain_audio() {
        for (head, plain) in [
            (&b"fLaC\0\0\0\x22"[..], true),
            (b"ID3\x04\0\0", true),
            (&[0xFF, 0xFB, 0x90, 0x64][..], true),
            (&[0xFF, 0xF1, 0x50, 0x80][..], true),
            (b"OggS\0\x02", true),
            (b"RIFF\x24\0\0\0WAVEfmt ", true),
            (b"FORM\0\0\0\0AIFF", true),
            (b"caff\0\x01", true),
            (&[0x1A, 0x45, 0xDF, 0xA3, 0x01][..], true),
            (b"\0\0\0\x20ftypM4A ", true),
            // NetEase's encrypted .ncm and arbitrary bytes, as QQ Music's
            // encrypted files start, are refused.
            (b"CTENFDAM\x01\x70", false),
            (&[0xA6, 0x5F, 0x31, 0x08, 0x9C, 0x44][..], false),
            (b"", false),
            (b"<html>", false),
        ] {
            assert_eq!(plain_audio(head), plain, "{head:?}");
        }
    }

    /// A WAV file of `seconds` of silence at 8 kHz, mono, 8-bit.
    fn wav(seconds: u32) -> Vec<u8> {
        let data = 8_000 * seconds;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8_000u32.to_le_bytes());
        bytes.extend_from_slice(&8_000u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        bytes.resize(bytes.len() + data as usize, 0x80);
        bytes
    }

    fn job(listed_ms: u32) -> Job {
        let mut item = crate::sources::bare_item("p1", jf_plugin_host::ItemKind::Track);
        item.duration_ms = Some(listed_ms);
        Job {
            id: 1,
            plugin: "community.example".into(),
            service: "Example Music".into(),
            community: true,
            item,
            track: song("p1"),
            settings: DownloadSettings::default(),
            folder: PathBuf::new(),
            path: None,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn a_community_preview_or_protected_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("song.part");
        std::fs::write(&path, wav(30)).unwrap();
        assert_eq!(audio_duration_ms(&path), Some(30_000));
        // Thirty seconds of a four-minute song: a preview.
        assert_eq!(
            whole_plain_song(&path, &job(240_000)),
            Err(Failure::Preview {
                service: "Example Music".into()
            })
        );
        // The whole song; and a short song is never judged.
        assert_eq!(whole_plain_song(&path, &job(31_000)), Ok(()));
        assert_eq!(whole_plain_song(&path, &job(50_000)), Ok(()));
        std::fs::write(&path, b"CTENFDAM\x01\x70 encrypted").unwrap();
        assert_eq!(
            whole_plain_song(&path, &job(31_000)),
            Err(Failure::Protected {
                service: "Example Music".into()
            })
        );
        assert_eq!(
            Failure::Protected { service: "X".into() }.error(),
            DownloadError::Protected { service: "X".into() }
        );
    }

    #[test]
    fn files_follow_the_template_and_never_clash() {
        let dir = tempfile::tempdir().unwrap();
        let mut item = crate::sources::bare_item("t1", jf_plugin_host::ItemKind::Track);
        item.track_number = Some(7);
        let first = target(dir.path(), "", &song("t1"), &item, "Server", "flac");
        assert_eq!(
            first,
            dir.path().join("Someone").join("Album").join("07 Song t1.flac")
        );
        std::fs::create_dir_all(first.parent().unwrap()).unwrap();
        std::fs::write(&first, b"x").unwrap();
        let second = target(dir.path(), "", &song("t1"), &item, "Server", "flac");
        assert_eq!(
            second,
            dir.path()
                .join("Someone")
                .join("Album")
                .join("07 Song t1 (2).flac")
        );
        assert_eq!(
            target(
                dir.path(),
                "{source}/{title}",
                &song("x/y"),
                &item,
                "My: Server",
                "opus"
            ),
            dir.path().join("My_ Server").join("Song x_y.opus")
        );
    }

    #[test]
    fn originals_are_tagged_only_when_the_person_asks() {
        let off = DownloadSettings::default();
        assert_eq!(tag_mode(true, &off), None, "an original stays byte for byte");
        assert_eq!(tag_mode(false, &off), Some(jf_library::TagMode::Replace));
        let on = DownloadSettings {
            add_missing_tags: true,
            ..DownloadSettings::default()
        };
        assert_eq!(tag_mode(true, &on), Some(jf_library::TagMode::AddMissing));
        assert_eq!(tag_mode(false, &on), Some(jf_library::TagMode::Replace));
        let chosen = selection(&DownloadTags {
            genre: false,
            ..DownloadTags::default()
        });
        assert!(chosen.title && chosen.cover && chosen.lyrics && !chosen.genre);
    }

    #[test]
    fn cover_files_are_named_by_place_and_format_and_never_replace_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10];
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        assert_eq!(
            cover_path(CoverPlace::AlbumFolder, dir.path(), "07 Song.flac", &jpeg),
            Some(dir.path().join("cover.jpg"))
        );
        assert_eq!(
            cover_path(CoverPlace::BesideSong, dir.path(), "07 Song (2).flac", png),
            Some(dir.path().join("07 Song (2).png"))
        );
        assert_eq!(
            cover_path(CoverPlace::BesideSong, dir.path(), "07 Song.flac", b"<html>"),
            None,
            "not a picture the library reads"
        );
        // A folder's cover: the person's own counts too, in any case.
        assert!(!has_folder_art(dir.path()));
        std::fs::write(dir.path().join("07 Song.flac"), b"fLaC").unwrap();
        assert!(!has_folder_art(dir.path()));
        std::fs::write(dir.path().join("Folder.JPG"), jpeg).unwrap();
        assert!(has_folder_art(dir.path()));
        // Written once; never over a file that is there.
        let cover = dir.path().join("cover.png");
        assert!(write_new(&cover, png).unwrap());
        assert!(!write_new(&cover, &jpeg).unwrap(), "a second song saves nothing");
        assert_eq!(std::fs::read(&cover).unwrap(), png.to_vec());
        assert!(write_new(&dir.path().join("missing/cover.png"), png).is_err());
    }

    #[test]
    fn removing_downloads_deletes_their_files_and_the_last_takes_the_albums_cover() {
        let dir = tempfile::tempdir().unwrap();
        let album = dir.path().join("Someone").join("Album");
        std::fs::create_dir_all(&album).unwrap();
        let mut queue = Downloads::load(dir.path().join("downloads.json"), Finished::default());
        queue.add(vec![song("a"), song("b"), song("c")], "Server".into(), None);
        let file = |name: &str| {
            let path = album.join(name);
            std::fs::write(&path, b"x").unwrap();
            path
        };
        let (a, b, c) = (file("01 a.flac"), file("02 b.flac"), dir.path().join("c.flac"));
        std::fs::write(&c, b"x").unwrap();
        let (cover, lrc_a, own_c) = (file("cover.jpg"), file("01 a.lrc"), dir.path().join("c.jpg"));
        std::fs::write(&own_c, b"x").unwrap();
        let ids: Vec<u64> = queue.items.iter().map(|e| e.id).collect();
        for (entry, (path, extras)) in queue.items.iter_mut().zip([
            (
                a.clone(),
                Extras {
                    files: vec![lrc_a.clone()],
                    album_cover: Some(cover.clone()),
                },
            ),
            (b.clone(), Extras::default()),
            (
                c.clone(),
                Extras {
                    files: vec![own_c.clone()],
                    album_cover: None,
                },
            ),
        ]) {
            entry.status = Status::Done;
            entry.path = Some(path);
            entry.extras = extras;
        }
        queue.save();
        // What each saved beside its song is kept with it, across a restart.
        let mut queue = Downloads::load(dir.path().join("downloads.json"), Finished::default());
        assert_eq!(
            queue.items[0].extras.album_cover.as_deref(),
            Some(cover.as_path())
        );

        // The first song goes with its .lrc; the album's cover stays for the second.
        assert_eq!(queue.remove(ids[0]).unwrap(), Some(a.clone()));
        assert!(!a.exists() && !lrc_a.exists());
        assert!(cover.exists(), "another download in the folder keeps it");
        assert_eq!(
            queue.items[0].extras.album_cover.as_deref(),
            Some(cover.as_path())
        );
        // The last song of the album takes it with it.
        queue.remove(ids[1]).unwrap();
        assert!(!b.exists() && !cover.exists());
        // A song's own cover goes with it.
        queue.remove(ids[2]).unwrap();
        assert!(!c.exists() && !own_c.exists());
    }

    #[test]
    fn remove_all_deletes_the_files_beside_the_songs() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = Downloads::load(dir.path().join("downloads.json"), Finished::default());
        queue.add(vec![song("a")], "Server".into(), None);
        let (song_file, cover, lrc) = (
            dir.path().join("a.flac"),
            dir.path().join("cover.png"),
            dir.path().join("a.lrc"),
        );
        let theirs = dir.path().join("folder.jpg");
        for path in [&song_file, &cover, &lrc, &theirs] {
            std::fs::write(path, b"x").unwrap();
        }
        queue.items[0].status = Status::Done;
        queue.items[0].path = Some(song_file.clone());
        queue.items[0].extras = Extras {
            files: vec![lrc.clone()],
            album_cover: Some(cover.clone()),
        };
        assert_eq!(queue.remove_all().unwrap(), std::slice::from_ref(&song_file));
        assert!(!song_file.exists() && !cover.exists() && !lrc.exists());
        assert!(theirs.exists(), "a cover Jellyfesh did not save stays");
    }

    #[test]
    fn downloads_wait_for_the_network() {
        let wifi_only = DownloadSettings::default();
        assert_eq!(paused(false, false, &wifi_only), Some(DownloadsPaused::Offline));
        assert_eq!(paused(true, true, &wifi_only), Some(DownloadsPaused::Metered));
        assert_eq!(paused(true, false, &wifi_only), None);
        let any = DownloadSettings {
            wifi_only: false,
            ..DownloadSettings::default()
        };
        assert_eq!(paused(true, true, &any), None);
    }
}
