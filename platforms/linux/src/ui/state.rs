//! What the app mirrors from the core, and who is told when it changes.
//!
//! The app state is a plain copy of the core's slices, replaced whole when
//! an event brings a new version (a UI never edits a mirror on its own,
//! ADR-0001). Views register listeners; bursts of events are applied
//! together and each changed slice is announced once.
//!
//! While the `Remote` slice has a source (ADR-0018), the player shows the
//! remote session instead of the engine: [`App::is_playing`], the drawn
//! position and the shuffle and repeat states follow the session, and the
//! transport commands go to the core as usual (it routes them).

use std::cell::{Cell, RefCell, RefMut};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{
    AiLyricsSnapshot, AiSortingSnapshot, AuthUpdate, BrowseUpdate, CollectionLoadingUpdate, Command,
    CommandId, CommentsPage, DetailsPage, DevicesSnapshot, DiscoverPage, DisplayClock, DownloadsSnapshot,
    Event, ForYouSnapshot, LibraryRevisions, LookSnapshot, LyricsSnapshot, NowPlaying, PlaybackSnapshot,
    PlaylistImportUpdate, ProSnapshot, QueueSnapshot, RadioSnapshot, RemoteSnapshot, RepeatMode, ScanStatus,
    SearchPage, SearchUpdate, Settings, Snapshot, SourceLibrarySnapshot, SourcesSnapshot, Status,
    ThemeSnapshot, TrialSnapshot, UpdateSnapshot, monotonic_now_ns,
};

use crate::logic::motion::Side;
use crate::logic::queue::Played;
use crate::logic::remote::{self, RemoteView};
use crate::ui::bridge::Bridge;
use crate::ui::clock::Scheduler;
use crate::ui::thumbs::Thumbs;

/// What changed, for listeners.
#[derive(Debug)]
pub enum Change<'a> {
    Playback,
    Queue,
    NowPlaying,
    Lyrics,
    Theme,
    Settings,
    Devices,
    Sources,
    /// The remote session changed (its track, state, device or devices).
    Remote,
    /// The library changed, in these parts.
    Library(Parts),
    Muted,
    Scan(&'a ScanStatus),
    Search(&'a Arc<SearchUpdate>),
    /// Show More's answer (ADR-0024 §4).
    SearchPage(&'a Arc<SearchPage>),
    Browse(&'a Arc<BrowseUpdate>),
    /// An item's details, answering `Command::Details`.
    Details(&'a Arc<DetailsPage>),
    /// A page of comments, answering `Command::Comments`.
    Comments(&'a Arc<CommentsPage>),
    /// A source's Discover page, answering `Command::Discover`.
    Discover(&'a Arc<DiscoverPage>),
    Auth(&'a AuthUpdate),
    Buffering,
    /// A playlist was made by the command with this id.
    PlaylistCreated(CommandId, i64),
    Failed(CommandId, &'a str),
    Error,
    /// The AI Lyrics slice changed.
    AiLyrics,
    /// The AI Sorting slice changed (ADR-0030).
    AiSorting,
    /// The look changed.
    Look,
    /// Jellyfesh Pro changed.
    Pro,
    /// The update check changed.
    Update,
    /// The downloads changed (ADR-0025).
    Downloads,
    /// The sources' likes and playlists changed (ADR-0024).
    SourceLibrary,
    /// The `ForYou` slice changed (ADR-0031 §2).
    ForYou,
    /// The `Radio` slice changed (ADR-0035).
    Radio,
    /// The `Trial` slice changed (ADR-0046).
    Trial,
    /// How a CSV import goes, and how it ended (ADR-0031 §1).
    PlaylistImport(&'a Arc<PlaylistImportUpdate>),
    /// A page's Refresh ended (ADR-0044): the command, and the first part
    /// that failed.
    Refreshed(CommandId, Option<&'a str>),
    /// How a Shuffle gathering a source's whole list goes (ADR-0044).
    CollectionLoading(&'a Arc<CollectionLoadingUpdate>),
    /// The window switched between the phone layout and the sidebar panel.
    Layout,
    /// The space pages leave after their last row changed
    /// (`window::page_end`).
    PageEnd,
}

/// The parts of the library a change was about, so that a page reads again
/// only what it shows: a song played changes the plays alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    /// Songs, albums, artists, covers and the folders.
    pub songs: bool,
    pub playlists: bool,
    pub favorites: bool,
    /// Play and skip counts.
    pub plays: bool,
}

impl Parts {
    /// What changed between two of the core's answers.
    fn between(before: LibraryRevisions, now: LibraryRevisions) -> Parts {
        Parts {
            songs: before.songs != now.songs,
            playlists: before.playlists != now.playlists,
            favorites: before.favorites != now.favorites,
            plays: before.plays != now.plays,
        }
    }

    fn any(self) -> bool {
        self.songs || self.playlists || self.favorites || self.plays
    }
}

type Listener = Rc<dyn Fn(&Change)>;

/// The app's mirror of the core and its shared services.
pub struct App {
    bridge: RefCell<Option<Bridge>>,
    pub thumbs: Thumbs,
    pub scheduler: Scheduler,
    /// The engine's clock, fed with the playback slice's anchors.
    pub clock: RefCell<DisplayClock>,
    /// The remote session's clock, fed with the `Remote` slice's anchors.
    pub remote_clock: RefCell<DisplayClock>,
    pub playback: RefCell<PlaybackSnapshot>,
    pub queue: RefCell<QueueSnapshot>,
    pub now: RefCell<Option<Arc<NowPlaying>>>,
    pub lyrics: RefCell<Option<Arc<LyricsSnapshot>>>,
    pub theme: RefCell<Option<Arc<ThemeSnapshot>>>,
    pub settings: RefCell<Arc<Settings>>,
    pub devices: RefCell<Arc<DevicesSnapshot>>,
    pub sources: RefCell<Arc<SourcesSnapshot>>,
    pub remote: RefCell<Arc<RemoteSnapshot>>,
    pub ai_lyrics: RefCell<Arc<AiLyricsSnapshot>>,
    /// The `AiSorting` slice (ADR-0030).
    pub ai_sorting: RefCell<Arc<AiSortingSnapshot>>,
    pub look: RefCell<Arc<LookSnapshot>>,
    pub pro: RefCell<Arc<ProSnapshot>>,
    pub update: RefCell<Arc<UpdateSnapshot>>,
    /// The `Downloads` slice (ADR-0025).
    pub downloads: RefCell<Arc<DownloadsSnapshot>>,
    /// The `SourceLibrary` slice (ADR-0024): the sources' likes and playlists.
    pub source_library: RefCell<Arc<SourceLibrarySnapshot>>,
    /// The `ForYou` slice (ADR-0031 §2), once the core has sent it: it is
    /// not in the snapshot, and comes when For You first asks.
    pub for_you: RefCell<Option<Arc<ForYouSnapshot>>>,
    /// The `Radio` slice (ADR-0035).
    pub radio: RefCell<Arc<RadioSnapshot>>,
    /// The `Trial` slice (ADR-0046): looks being tried.
    pub trial: RefCell<Arc<TrialSnapshot>>,
    pub muted: Cell<bool>,
    /// What has played, and the side the song playing came from.
    played: RefCell<Played>,
    pub song_side: Cell<Side>,
    /// When each part of the library last changed, as last announced.
    library_revisions: Cell<LibraryRevisions>,
    pub scanning: Cell<bool>,
    /// How the last scan ended (finished or failed) in this run, for
    /// Settings › Library's Last Scan.
    pub last_scan: RefCell<Option<ScanStatus>>,
    pub buffering: Cell<bool>,
    /// The main window, for toasts and dialogs.
    pub window: RefCell<glib::WeakRef<adw::ApplicationWindow>>,
    pub toasts: RefCell<glib::WeakRef<adw::ToastOverlay>>,
    listeners: RefCell<Vec<(u64, Listener)>>,
    next_listener: Cell<u64>,
    /// Commands whose failure a view reports itself (no toast).
    quiet: RefCell<Vec<CommandId>>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// The running app (main thread only).
pub fn app() -> Rc<App> {
    APP.with(|a| a.borrow().clone())
        .expect("the app state is created at startup")
}

/// The running app, or `None` before startup and after shutdown.
pub fn try_app() -> Option<Rc<App>> {
    APP.with(|a| a.borrow().clone())
}

#[derive(Default)]
struct Dirty {
    playback: bool,
    queue: bool,
    now: bool,
    lyrics: bool,
    theme: bool,
    settings: bool,
    devices: bool,
    sources: bool,
    remote: bool,
    library: bool,
    muted: bool,
    ai_lyrics: bool,
    ai_sorting: bool,
    look: bool,
    pro: bool,
    update: bool,
    downloads: bool,
    source_library: bool,
    for_you: bool,
    radio: bool,
    trial: bool,
}

impl App {
    /// Creates the app state from the core's snapshot and installs it.
    pub fn install(bridge: Bridge, thumbs: Thumbs, snapshot: Snapshot) -> Rc<App> {
        let mut clock = DisplayClock::new();
        clock.update(snapshot.playback.anchor, monotonic_now_ns());
        let mut remote_clock = DisplayClock::new();
        remote_clock.update(snapshot.remote.anchor, monotonic_now_ns());
        let library_revisions = Cell::new(bridge.core().library_revisions());
        let app = Rc::new(App {
            bridge: RefCell::new(Some(bridge)),
            thumbs,
            scheduler: Scheduler::default(),
            clock: RefCell::new(clock),
            remote_clock: RefCell::new(remote_clock),
            playback: RefCell::new(snapshot.playback),
            queue: RefCell::new(snapshot.queue),
            now: RefCell::new(snapshot.now_playing),
            lyrics: RefCell::new(snapshot.lyrics),
            theme: RefCell::new(snapshot.theme),
            settings: RefCell::new(snapshot.settings),
            devices: RefCell::new(snapshot.devices),
            sources: RefCell::new(snapshot.sources),
            remote: RefCell::new(snapshot.remote),
            ai_lyrics: RefCell::new(snapshot.ai_lyrics),
            ai_sorting: RefCell::new(snapshot.ai_sorting),
            look: RefCell::new(snapshot.look),
            pro: RefCell::new(snapshot.pro),
            update: RefCell::new(snapshot.update),
            downloads: RefCell::new(snapshot.downloads),
            source_library: RefCell::new(snapshot.source_library),
            for_you: RefCell::new(None),
            radio: RefCell::new(snapshot.radio),
            trial: RefCell::new(snapshot.trial),
            played: RefCell::default(),
            song_side: Cell::new(Side::After),
            muted: Cell::new(snapshot.muted),
            library_revisions,
            scanning: Cell::new(snapshot.scanning),
            last_scan: RefCell::new(None),
            buffering: Cell::new(false),
            window: RefCell::new(glib::WeakRef::new()),
            toasts: RefCell::new(glib::WeakRef::new()),
            listeners: RefCell::new(Vec::new()),
            next_listener: Cell::new(1),
            quiet: RefCell::new(Vec::new()),
        });
        APP.with(|a| *a.borrow_mut() = Some(app.clone()));
        app
    }

    /// The core itself, for the few questions that are answered at once.
    pub fn core(&self) -> Option<std::sync::Arc<jf_core::Core>> {
        self.bridge.borrow().as_ref().map(|b| b.core().clone())
    }

    /// Removes the app state and returns the bridge for shutdown.
    pub fn uninstall() -> Option<Bridge> {
        let app = APP.with(|a| a.borrow_mut().take())?;
        app.listeners.borrow_mut().clear();
        app.thumbs.stop();
        app.bridge.borrow_mut().take()
    }

    /// Sends a command to the core.
    pub fn send(&self, command: Command) -> CommandId {
        if let Command::SetFavorite { track, .. } = &command {
            crate::ui::rowhearts::clicked(track);
        }
        match self.bridge.borrow().as_ref() {
            Some(b) => b.send(command),
            None => CommandId(0),
        }
    }

    /// Sends a command whose failure the caller shows itself.
    pub fn send_quiet(&self, command: Command) -> CommandId {
        let id = self.send(command);
        self.quiet.borrow_mut().push(id);
        id
    }

    /// Runs a query on the query thread; `None` once the app is shutting down.
    pub async fn query<R: Send + 'static>(
        &self,
        f: impl FnOnce(&jf_core::Core) -> R + Send + 'static,
    ) -> Option<R> {
        let (tx, rx) = async_channel::bounded(1);
        {
            let bridge = self.bridge.borrow();
            bridge.as_ref()?.run(move |core| {
                let _ = tx.send_blocking(f(core));
            });
        }
        rx.recv().await.ok()
    }

    /// Calls `f` on every change until the returned id is removed.
    pub fn listen(&self, f: impl Fn(&Change) + 'static) -> u64 {
        let id = self.next_listener.get();
        self.next_listener.set(id + 1);
        self.listeners.borrow_mut().push((id, Rc::new(f)));
        id
    }

    pub fn unlisten(&self, id: u64) {
        self.listeners.borrow_mut().retain(|(i, _)| *i != id);
    }

    /// Calls `f` on every change while `widget` exists.
    pub fn listen_for(&self, widget: &impl IsA<gtk::Widget>, f: impl Fn(&Change) + 'static) {
        let id = self.listen(f);
        widget.as_ref().connect_destroy(move |_| {
            if let Some(app) = try_app() {
                app.unlisten(id);
            }
        });
    }

    /// Tells the listeners about a change that is the window's, not the
    /// core's (`Change::Layout`, `Change::PageEnd`).
    pub fn announce(&self, change: &Change) {
        self.emit(change);
    }

    fn emit(&self, change: &Change) {
        let listeners: Vec<Listener> = self.listeners.borrow().iter().map(|(_, l)| l.clone()).collect();
        for l in listeners {
            l(change);
        }
    }

    /// Applies a burst of events, then announces each changed slice once.
    pub fn apply_events(&self, events: impl IntoIterator<Item = Event>) {
        let mut dirty = Dirty::default();
        for event in events {
            self.apply(event, &mut dirty);
        }
        let Dirty {
            playback,
            queue,
            now,
            lyrics,
            theme,
            settings,
            devices,
            sources,
            remote,
            library,
            muted,
            ai_lyrics,
            ai_sorting,
            look,
            pro,
            update,
            downloads,
            source_library,
            for_you,
            radio,
            trial,
        } = dirty;
        if settings {
            self.emit(&Change::Settings);
        }
        if pro {
            self.emit(&Change::Pro);
        }
        if look {
            self.emit(&Change::Look);
        }
        if theme {
            self.emit(&Change::Theme);
        }
        if now {
            if let Some(uid) = self.now.borrow().as_ref().map(|n| n.uid) {
                let next = self.queue.borrow().up_next.first().map(|entry| entry.uid);
                self.song_side.set(self.played.borrow_mut().begins(uid, next));
            }
            self.emit(&Change::NowPlaying);
        }
        if lyrics {
            self.emit(&Change::Lyrics);
        }
        if queue {
            self.emit(&Change::Queue);
        }
        if playback {
            self.emit(&Change::Playback);
        }
        if muted {
            self.emit(&Change::Muted);
        }
        if devices {
            self.emit(&Change::Devices);
        }
        if sources {
            self.emit(&Change::Sources);
        }
        if remote {
            self.emit(&Change::Remote);
        }
        if library && let Some(core) = self.core() {
            let now = core.library_revisions();
            let parts = Parts::between(self.library_revisions.replace(now), now);
            if parts.any() {
                self.emit(&Change::Library(parts));
            }
        }
        if ai_lyrics {
            self.emit(&Change::AiLyrics);
        }
        if ai_sorting {
            self.emit(&Change::AiSorting);
        }
        if update {
            self.emit(&Change::Update);
        }
        if downloads {
            self.emit(&Change::Downloads);
        }
        if source_library {
            self.emit(&Change::SourceLibrary);
        }
        if for_you {
            self.emit(&Change::ForYou);
        }
        if radio {
            self.emit(&Change::Radio);
        }
        if trial {
            self.emit(&Change::Trial);
        }
        if playback || now || lyrics || remote {
            self.scheduler.refresh();
        }
    }

    fn apply(&self, event: Event, dirty: &mut Dirty) {
        match event {
            Event::Playback(p) => {
                self.clock.borrow_mut().update(p.anchor, monotonic_now_ns());
                *self.playback.borrow_mut() = p;
                dirty.playback = true;
            }
            Event::Queue(q) => {
                *self.queue.borrow_mut() = q;
                dirty.queue = true;
            }
            Event::NowPlaying(n) => {
                *self.now.borrow_mut() = n;
                dirty.now = true;
            }
            Event::Lyrics(l) => {
                *self.lyrics.borrow_mut() = Some(l);
                dirty.lyrics = true;
            }
            Event::Theme(t) => {
                *self.theme.borrow_mut() = Some(t);
                dirty.theme = true;
            }
            Event::Settings(s) => {
                *self.settings.borrow_mut() = s;
                dirty.settings = true;
            }
            Event::Devices(d) => {
                *self.devices.borrow_mut() = d;
                dirty.devices = true;
            }
            Event::Sources(s) => {
                *self.sources.borrow_mut() = s;
                dirty.sources = true;
            }
            Event::Remote(r) => {
                self.remote_clock
                    .borrow_mut()
                    .update(r.anchor, monotonic_now_ns());
                let before = self.remote.replace(r.clone());
                // A session that ends with an error says so once.
                if let Some(message) = remote::ended_error(&before, &r) {
                    self.toast(&message);
                }
                dirty.remote = true;
            }
            Event::LibraryChanged { .. } => dirty.library = true,
            Event::Scan(status) => {
                self.scanning.set(matches!(status, ScanStatus::Progress(_)));
                if !matches!(status, ScanStatus::Progress(_)) {
                    *self.last_scan.borrow_mut() = Some(status.clone());
                }
                self.emit(&Change::Scan(&status));
            }
            Event::Auth(update) => self.emit(&Change::Auth(&update)),
            Event::SearchResults(update) => self.emit(&Change::Search(&update)),
            Event::BrowsePage(update) => self.emit(&Change::Browse(&update)),
            Event::PlaylistCreated { request, id } => self.emit(&Change::PlaylistCreated(request, id)),
            Event::Buffering { buffering, .. } => {
                self.buffering.set(buffering);
                self.emit(&Change::Buffering);
            }
            Event::CommandFailed { id, error } => {
                let quiet = {
                    let mut q = self.quiet.borrow_mut();
                    let found = q.iter().position(|x| *x == id);
                    found.map(|i| q.remove(i)).is_some()
                };
                self.emit(&Change::Failed(id, &error));
                if !quiet {
                    self.toast(&error);
                }
            }
            Event::Error { message } => {
                self.emit(&Change::Error);
                self.toast(&message);
            }
            Event::AiLyrics(a) => {
                *self.ai_lyrics.borrow_mut() = a;
                dirty.ai_lyrics = true;
            }
            Event::AiSorting(s) => {
                *self.ai_sorting.borrow_mut() = s;
                dirty.ai_sorting = true;
            }
            Event::Look(l) => {
                *self.look.borrow_mut() = l;
                dirty.look = true;
            }
            Event::Pro(p) => {
                *self.pro.borrow_mut() = p;
                dirty.pro = true;
            }
            Event::Update(u) => {
                *self.update.borrow_mut() = u;
                dirty.update = true;
            }
            Event::Downloads(d) => {
                *self.downloads.borrow_mut() = d;
                dirty.downloads = true;
            }
            Event::SourceLibrary(l) => {
                *self.source_library.borrow_mut() = l;
                dirty.source_library = true;
            }
            Event::Details(page) => self.emit(&Change::Details(&page)),
            Event::Comments(page) => self.emit(&Change::Comments(&page)),
            Event::Discover(page) => self.emit(&Change::Discover(&page)),
            // A source's picture is in the cache: the views waiting load it.
            Event::Artwork(ready) => self.thumbs.artwork_ready(&ready),
            // v0.0.8 (ADR-0024, ADR-0025): shown by the pages that follow.
            Event::SearchPage(page) => self.emit(&Change::SearchPage(&page)),
            // A list's next page: its first 100 entries show meanwhile.
            Event::SourceLibraryPage(_) => {}
            Event::Radio(r) => {
                *self.radio.borrow_mut() = r;
                dirty.radio = true;
            }
            Event::ForYou(f) => {
                *self.for_you.borrow_mut() = Some(f);
                dirty.for_you = true;
            }
            Event::PlaylistImport(update) => self.emit(&Change::PlaylistImport(&update)),
            Event::Refreshed { request, error } => self.emit(&Change::Refreshed(request, error.as_deref())),
            Event::CollectionLoading(loading) => self.emit(&Change::CollectionLoading(&loading)),
            Event::Trial(t) => {
                *self.trial.borrow_mut() = t;
                dirty.trial = true;
            }
        }
        // Muted is part of the snapshot; it only changes with SetMuted, which
        // republishes the playback slice.
        if dirty.playback {
            let muted = self.bridge.borrow().as_ref().map(|b| b.core().is_muted());
            if let Some(m) = muted
                && m != self.muted.get()
            {
                self.muted.set(m);
                dirty.muted = true;
            }
        }
    }

    /// The lyrics of the song playing. The slice keeps the last song's until
    /// the core has looked for this one's, which takes up to a minute while a
    /// service is busy: until then there are none to show, and nothing says so.
    pub fn song_lyrics(&self) -> Option<Arc<LyricsSnapshot>> {
        let uid = self.now.borrow().as_ref()?.uid;
        self.lyrics.borrow().clone().filter(|l| l.uid == uid)
    }

    /// Shows a toast the caller made (and keeps, to change or dismiss it).
    pub fn show_toast(&self, toast: &adw::Toast) {
        if let Some(overlay) = self.toasts.borrow().upgrade() {
            crate::ui::popups::notice(&overlay, toast.clone());
        }
    }

    /// Shows a short message at the bottom of the window.
    pub fn toast(&self, message: &str) {
        if let Some(overlay) = self.toasts.borrow().upgrade() {
            let toast = adw::Toast::new(message);
            // Words, in which "<" is no more than that.
            toast.set_use_markup(false);
            toast.set_timeout(4);
            crate::ui::popups::notice(&overlay, toast);
        } else {
            tracing::warn!("{message}");
        }
    }

    /// The transport state shown: the remote session's while one runs,
    /// otherwise the engine's.
    pub fn status(&self) -> Status {
        let remote = self.remote.borrow();
        if remote.source.is_some() {
            remote.status
        } else {
            self.playback.borrow().status
        }
    }

    pub fn is_playing(&self) -> bool {
        self.status() == Status::Playing
    }

    /// Says which song the players show: another one says something else.
    pub fn song_shown(&self) -> String {
        match (self.remote_view(), self.now.borrow().as_ref()) {
            (Some(view), _) => format!("remote {}", view.title.unwrap_or_default()),
            (None, Some(np)) => np.uid.to_string(),
            (None, None) => String::new(),
        }
    }

    /// Whether a remote session runs (the `Remote` slice has a source).
    pub fn is_remote(&self) -> bool {
        self.remote.borrow().source.is_some()
    }

    /// The remote session as the player shows it, while one runs.
    pub fn remote_view(&self) -> Option<RemoteView> {
        remote::view(&self.remote.borrow())
    }

    /// The clock the player draws from: the remote session's while one
    /// runs, otherwise the engine's.
    pub fn display_clock(&self) -> RefMut<'_, DisplayClock> {
        if self.is_remote() {
            self.remote_clock.borrow_mut()
        } else {
            self.clock.borrow_mut()
        }
    }

    /// The track shown as playing: the remote session's while one runs,
    /// otherwise the engine's (rows mark it).
    pub fn shown_track(&self) -> Option<jf_core::TrackRef> {
        let remote = self.remote.borrow();
        if remote.source.is_some() {
            remote.item.as_ref().and_then(|i| i.track.clone())
        } else {
            self.now.borrow().as_ref().map(|n| n.track.clone())
        }
    }

    /// The shuffle state shown (the remote session's while one runs).
    pub fn shown_shuffle(&self) -> bool {
        let remote = self.remote.borrow();
        if remote.source.is_some() {
            remote.shuffle
        } else {
            self.queue.borrow().shuffle
        }
    }

    /// The repeat mode shown (the remote session's while one runs).
    pub fn shown_repeat(&self) -> RepeatMode {
        let remote = self.remote.borrow();
        if remote.source.is_some() {
            remote.repeat
        } else {
            self.queue.borrow().repeat
        }
    }

    /// The name of a source (its plugin's name), for "Open in {Service}".
    pub fn source_name(&self, id: &str) -> String {
        self.sources
            .borrow()
            .plugins
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| id.to_owned(), |p| p.name.clone())
    }

    /// Whether a source plays on the person's own devices (ADR-0018).
    /// Whether a source offers downloads (ADR-0025): Download in its menus.
    pub fn source_offers_downloads(&self, id: &str) -> bool {
        self.sources
            .borrow()
            .plugins
            .iter()
            .any(|p| p.id == id && p.download)
    }

    pub fn is_remote_source(&self, id: &str) -> bool {
        self.sources
            .borrow()
            .plugins
            .iter()
            .any(|p| p.id == id && p.remote_playback)
    }

    /// Duration of the shown track in µs, from the anchor or the metadata.
    pub fn duration_us(&self) -> Option<i64> {
        let from_anchor = self.display_clock().anchor().and_then(|a| a.duration_us);
        let from_metadata = || {
            let ms = match self.remote_view() {
                Some(view) => view.duration_ms,
                None => self.now.borrow().as_ref()?.duration_ms,
            };
            ms.map(|d| i64::try_from(d).unwrap_or(0) * 1_000)
        };
        from_anchor.filter(|d| *d > 0).or_else(from_metadata)
    }

    /// The drawn playback position now, in µs.
    pub fn position_us(&self) -> i64 {
        self.display_clock().position_us(monotonic_now_ns())
    }

    /// Changes one setting: sends back a modified copy of the slice.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut settings = (**self.settings.borrow()).clone();
        f(&mut settings);
        if settings != **self.settings.borrow() {
            self.send(Command::SetSettings { settings });
        }
    }

    /// Tries a change of the looks on the whole app (ADR-0046): like
    /// [`App::update_settings`], but nothing is saved until Keep.
    pub fn try_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut settings = (**self.settings.borrow()).clone();
        f(&mut settings);
        if settings != **self.settings.borrow() {
            self.send(Command::TrySettings { settings });
        }
    }
}

/// Runs `work` once what runs now has returned, and before the next frame. An idle
/// callback of the usual priority waits for as long as frames follow one another,
/// and on a slow computer a movement leaves no time between them.
pub fn soon(work: impl FnOnce() + 'static) {
    let work = Cell::new(Some(work));
    glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
        if let Some(work) = work.take() {
            work();
        }
        glib::ControlFlow::Break
    });
}

/// Spawns a future on the main loop.
pub fn spawn<F: std::future::Future<Output = ()> + 'static>(f: F) {
    glib::spawn_future_local(f);
}
