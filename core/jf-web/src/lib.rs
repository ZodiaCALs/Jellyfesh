//! Jellyfesh Web's core, compiled to WebAssembly.
//!
//! The browser shell (`platforms/web`) holds views, browser APIs and wiring;
//! everything that decides something is here (ADR-0001: shells hold no
//! business logic), on the same crates as the apps:
//!
//! * [`session`]: the play queue (`jf-session`) and the playback rules
//!   ([`rules`], mirrored from `jf-core` and `jf-engine`, which do not build
//!   for the browser): what plays next, Previous, play counting, gapless or
//!   crossfade, the equaliser bands, ReplayGain and the limiter;
//! * [`sources`]: settings, the checks on plugin answers, unified search
//!   sections and sign-in flows (`jf-plugin-model`);
//! * [`search`]: search by source, the library first (ADR-0024 §4);
//! * [`collections`]: hearts, playlists and plays, kept in the browser with
//!   `jf-library`'s rules;
//! * [`source_library`]: the sources' likes and playlists (API 1.3);
//! * [`quality`]: the streaming level and the quality menu;
//! * [`download`]: the name of a song the browser saves;
//! * [`m3u`]: Import Playlist… and Export Playlist… (M3U8);
//! * [`playlist_csv`]: Import Playlist… and Export Playlist… (CSV, ADR-0031 §1);
//! * [`for_you`]: For You (ADR-0031 §2);
//! * [`ai_sorting`]: AI Sorting (ADR-0030 §10): what each facet needs, the songs of a playlist,
//!   the remembered verdicts, the groups (`jf-sorting`), Sort Playlist and Make a Playlist for
//!   Each Group;
//! * [`lyrics`]: lyric documents and timelines (`jf-lyrics`) from plugins,
//!   tags and lyrics files;
//! * [`patience`]: how long to wait for a busy source before asking again (ADR-0053);
//! * [`relay`]: which services refuse browsers, and the relay's address;
//! * [`shortcuts`]: which key a `keydown` event is, for the shortcut keys every app shares
//!   (`jf-plugin-model`, ADR-0052);
//! * [`settings`], [`qr`], and the themes of a fixed hue (`jf-palette`).
//!
//! Two modules sit beside it: `jf-web-media` (artwork themes and backdrops,
//! the tags of dragged-in files), loaded on demand in a worker, and
//! `jf-web-sandbox` (in every plugin worker: package reading and signature
//! checks, the crypto import and the network rules).
//!
//! The JavaScript API below passes structured values as JSON text (shapes
//! documented in `platforms/web/src/lib/core/types.ts`) and bytes as
//! `Uint8Array`. Nothing here runs per frame: drawing time is the shell's
//! port of `DisplayClock` and the lyric cursor.

pub mod accounts;
pub mod ai_lyrics;
pub mod ai_sorting;
pub mod collections;
pub mod community;
pub mod details;
pub mod discover;
pub mod download;
pub mod for_you;
pub mod library;
pub mod look;
pub mod lyrics;
pub mod m3u;
pub mod patience;
pub mod playlist_csv;
pub mod pro;
pub mod qr;
pub mod quality;
pub mod radio;
pub mod relay;
pub mod rules;
pub mod search;
pub mod session;
pub mod settings;
pub mod shortcuts;
pub mod source_library;
pub mod sources;
pub mod trial;

use std::cell::RefCell;
use std::rc::Rc;

use jf_plugin_model::links::Links;
use jf_plugin_model::manifest::AllowRule;
use jf_plugin_model::shortcuts::{PressedKey, Shortcut, ShortcutChoice, ShortcutCommand, command_for};
use jf_plugin_model::{
    AuthKind, ContentPolicy, FieldValue, FlowStep, ImageRef, Item, ItemKind, ItemPage, LyricPayload,
    PlaybackMode, Quality, StreamInfo,
};
use jf_session::{Advance, QueueState, RepeatMode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wasm_bindgen::prelude::*;

use crate::rules::ReplayGainInfo;
use crate::session::{FileMeta, NewEntry, Session};
use crate::settings::WebSettings;

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

fn parse<T: DeserializeOwned>(text: &str, what: &str) -> Result<T, JsError> {
    serde_json::from_str(text).map_err(|e| JsError::new(&format!("{what}: {e}")))
}

fn error(message: impl std::fmt::Display) -> JsError {
    JsError::new(&message.to_string())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// Reports Rust panics on the console instead of an opaque trap.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| console_error(&format!("jf-web: {info}"))));
}

/// The version of the core (the workspace version).
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// The website, with a trailing slash, as the apps' About finds it: `JF_WEBSITE` when the build
/// set it, else the GitHub Pages site of the repository the build ran for; `None` when the build
/// knows neither, or the address is not `https`.
pub fn website_from(explicit: Option<&str>, repository: Option<&str>) -> Option<String> {
    let site = match explicit.map(str::trim).filter(|s| !s.is_empty()) {
        Some(site) => site.to_owned(),
        None => {
            let (owner, name) = repository?.trim().split_once('/')?;
            if owner.is_empty() || name.is_empty() || name.contains('/') {
                return None;
            }
            format!("https://{}.github.io/{name}/", owner.to_lowercase())
        }
    };
    if !site.starts_with("https://") || site.len() <= "https://".len() {
        return None;
    }
    Some(if site.ends_with('/') {
        site
    } else {
        format!("{site}/")
    })
}

/// This build's website (About, the Pro sheet's legal links), or `undefined`.
#[wasm_bindgen]
pub fn website() -> Option<String> {
    website_from(option_env!("JF_WEBSITE"), option_env!("GITHUB_REPOSITORY"))
}

// ---- the session -----------------------------------------------------------------------------

/// The queue, its rules and the settings.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Core {
    session: Session,
    library: Rc<RefCell<library::Library>>,
    settings: WebSettings,
}

impl Default for Core {
    fn default() -> Self {
        Core::new(0, 0)
    }
}

#[wasm_bindgen]
impl Core {
    /// An empty core; shuffles derive from the 64-bit seed `hi:lo`.
    #[wasm_bindgen(constructor)]
    pub fn new(seed_hi: u32, seed_lo: u32) -> Core {
        Core {
            session: Session::new((u64::from(seed_hi) << 32) | u64::from(seed_lo)),
            library: Rc::default(),
            settings: WebSettings::default(),
        }
    }

    /// The person's library, whose songs the queue plays: it asks it for their tags.
    pub fn use_library(&mut self, library: &Library) {
        self.library = library.0.clone();
        self.session.use_library(self.library.clone());
    }

    /// Before songs leave the library: those in the queue keep their tags.
    pub fn keep_library_files(&mut self) {
        self.session.keep_library_files();
    }

    /// Restores a queue saved with [`Core::save`]; false when it cannot be
    /// read (the queue stays as it is).
    pub fn restore(&mut self, state: &str) -> bool {
        match serde_json::from_str::<QueueState>(state).map(Session::restore) {
            Ok(Ok(session)) => {
                self.session = session;
                self.session.use_library(self.library.clone());
                true
            }
            _ => false,
        }
    }

    /// Increases on every change of the queue: [`Core::save`] gives the same until then.
    pub fn revision(&self) -> f64 {
        self.session.revision() as f64
    }

    /// The queue to save (without dragged-in files).
    pub fn save(&self) -> String {
        json(&self.session.state())
    }

    /// The settings.
    pub fn settings(&self) -> String {
        json(&self.settings)
    }

    /// Replaces the settings (as the page kept them, from any version); returns them normalised.
    pub fn set_settings(&mut self, settings: &str) -> Result<String, JsError> {
        let settings = WebSettings::from_json(settings).map_err(|e| error(format!("settings: {e}")))?;
        self.settings = settings.normalized();
        Ok(json(&self.settings))
    }

    /// Adds a dragged-in file (`FileMeta`) so it can be queued.
    pub fn add_file(&mut self, meta: &str) -> Result<(), JsError> {
        self.session.add_file(parse::<FileMeta>(meta, "file")?);
        Ok(())
    }

    /// Remembers items a source listed (an `Item` list).
    pub fn remember(&mut self, plugin: &str, items: &str) -> Result<(), JsError> {
        self.session
            .remember(plugin, &parse::<Vec<Item>>(items, "items")?);
        Ok(())
    }

    /// Replaces the queue (`NewEntry` list) and makes `start` current.
    pub fn play(&mut self, entries: &str, start: usize, shuffle: bool) -> Result<String, JsError> {
        let entries: Vec<NewEntry> = parse(entries, "entries")?;
        self.session.play(entries, start, shuffle).map_err(error)?;
        Ok(self.snapshot())
    }

    /// Replaces the queue (`NewEntry` list), shuffled, starting on a random entry (Shuffle).
    pub fn play_shuffled(&mut self, entries: &str) -> Result<String, JsError> {
        let entries: Vec<NewEntry> = parse(entries, "entries")?;
        self.session.play_shuffled(entries).map_err(error)?;
        Ok(self.snapshot())
    }

    /// Replaces the queue with every song of the library, ordered as `Library.tracks` orders them:
    /// from the song `from` (its key) on, or with `shuffle` as `play_shuffled`.
    pub fn play_library(
        &mut self,
        sort: &str,
        descending: bool,
        from: Option<String>,
        shuffle: bool,
    ) -> Result<(), JsError> {
        let sort: library::TrackSort = parse(&json(&sort), "sort")?;
        self.session
            .play_library(sort, descending, from.as_deref(), shuffle)
            .map_err(error)
    }

    /// Play Next (`next`) or Play Last; returns the snapshot.
    pub fn enqueue(&mut self, entries: &str, next: bool) -> Result<String, JsError> {
        let entries: Vec<NewEntry> = parse(entries, "entries")?;
        self.session.enqueue(entries, next);
        Ok(self.snapshot())
    }

    /// Adds `entries` (`NewEntry` list) at the end of the queue, as Radio does; returns the new
    /// entries' uids (`[uid]`).
    pub fn append(&mut self, entries: &str) -> Result<String, JsError> {
        let entries: Vec<NewEntry> = parse(entries, "entries")?;
        Ok(json(&self.session.enqueue(entries, false)))
    }

    /// Adds `entries` (`NewEntry` list), the rest of a list whose first songs play already: at the
    /// end, or shuffled in with shuffle on; returns the new entries' uids (`[uid]`).
    pub fn extend_arriving(&mut self, entries: &str) -> Result<String, JsError> {
        let entries: Vec<NewEntry> = parse(entries, "entries")?;
        Ok(json(&self.session.extend_arriving(entries)))
    }

    /// Entry `uid` as one of Radio's songs (`jf_radio::Song`), or `null`.
    pub fn radio_song(&self, uid: f64) -> String {
        json(&self.session.radio_song(uid as u64))
    }

    /// Removes an entry; true when it was the current one.
    pub fn remove(&mut self, uid: f64) -> Result<bool, JsError> {
        self.session.remove(uid as u64).map_err(error)
    }

    pub fn move_item(&mut self, uid: f64, to: usize) -> Result<(), JsError> {
        self.session.move_item(uid as u64, to).map_err(error)
    }

    /// Makes an entry current; returns its row.
    pub fn jump_to(&mut self, uid: f64) -> Result<String, JsError> {
        Ok(json(&self.session.jump_to(uid as u64).map_err(error)?))
    }

    pub fn clear(&mut self) {
        self.session.clear();
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.session.set_shuffle(on);
    }

    /// `off`, `all` or `one`.
    pub fn set_repeat(&mut self, mode: &str) -> Result<(), JsError> {
        let mode: RepeatMode = parse(&format!("\"{mode}\""), "repeat mode")?;
        self.session.set_repeat(mode);
        Ok(())
    }

    /// Next (`manual`) or the end of a track: the row to play, or `null` at
    /// the end of the queue (stop; the queue rewinds to its first entry).
    pub fn next(&mut self, manual: bool) -> String {
        json(
            &self
                .session
                .next(if manual { Advance::Manual } else { Advance::Auto }),
        )
    }

    /// Previous at `position_ms`: `{"action":"restart"}`, `{"action":"play","row":…}` or `null`.
    pub fn previous(&mut self, position_ms: f64, active: bool) -> String {
        json(&self.session.previous(position_ms.max(0.0) as u64, active))
    }

    pub fn current(&self) -> String {
        json(&self.session.current())
    }

    /// The entry that plays next on its own, or `null`.
    pub fn upcoming(&self) -> String {
        json(&self.session.upcoming())
    }

    /// How the current entry hands over to `next_uid` on its own, with the
    /// crossfade settings: `{"kind":"gapless"}` or `{"kind":"crossfade","overlap_ms":…}`.
    pub fn transition(&self, next_uid: f64, current_ms: Option<f64>, next_ms: Option<f64>) -> String {
        let ms = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0).map(|v| v as u64);
        json(&self.session.transition(
            self.settings.crossfade,
            next_uid as u64,
            ms(current_ms),
            ms(next_ms),
        ))
    }

    /// The plugin and item behind an entry: `{"plugin":…,"item":…}` or `null`.
    pub fn source_item(&self, uid: f64) -> String {
        #[derive(Serialize)]
        struct SourceItem {
            plugin: String,
            item: Item,
        }
        json(
            &self
                .session
                .source_item(uid as u64)
                .map(|(plugin, item)| SourceItem { plugin, item }),
        )
    }

    /// The file behind an entry (`FileMeta`), or `null`.
    pub fn file_of(&self, uid: f64) -> String {
        json(&self.session.file_of(uid as u64))
    }

    /// An entry started playing (history, play timing).
    pub fn started(&mut self, uid: f64, now_ms: f64, duration_ms: Option<f64>) {
        self.session.started(
            uid as u64,
            now_ms as i64,
            duration_ms
                .filter(|d| d.is_finite() && *d > 0.0)
                .map(|d| d as u64),
        );
    }

    /// The play in progress ended: `{"uid", "counted", "started_ms", "saved"}` or `null`.
    /// `saved` is what the entry is for hearts and plays (`Saved`), `null` for a dropped file.
    pub fn finish(&mut self, played_ms: f64, natural: bool) -> String {
        #[derive(Serialize)]
        struct Ended {
            #[serde(flatten)]
            finished: session::Finished,
            saved: Option<collections::Saved>,
        }
        json(
            &self
                .session
                .finish(played_ms.max(0.0) as u64, natural)
                .map(|finished| Ended {
                    saved: self.session.saved(finished.uid),
                    finished,
                }),
        )
    }

    /// What an entry is for hearts, playlists and plays (`Saved`), or `null` (a dropped file).
    pub fn saved(&self, uid: f64) -> String {
        json(&self.session.saved(uid as u64))
    }

    /// The queue for the views (`QueueSnapshot`).
    pub fn snapshot(&self) -> String {
        json(&self.session.snapshot())
    }

    pub fn window(&self, offset: usize, limit: usize) -> String {
        json(&self.session.window(offset, limit))
    }

    pub fn history(&self, limit: usize) -> String {
        json(&self.session.history(limit))
    }

    /// The ReplayGain scale for a track's tags (`ReplayGainInfo` or `null`)
    /// with the current settings.
    pub fn replaygain_scale(&self, info: &str) -> f32 {
        let info: Option<ReplayGainInfo> = serde_json::from_str(info).unwrap_or(None);
        rules::replaygain_scale(
            info.as_ref(),
            self.settings.replaygain_mode,
            self.settings.preamp_db,
        )
    }

    /// Whether the limiter is engaged for these ReplayGain scales.
    pub fn limiter_needed(&self, scales: Vec<f32>, crossfading: bool) -> bool {
        rules::limiter_needed(&scales, &self.settings.eq, crossfading)
    }
}

// ---- playback rules --------------------------------------------------------------------------

/// The services offered in Sources → Add a Source (`jf_plugin_model::presets`, the list the apps
/// share), in order: `[{"id", "name", "plugin", "address_setting", "address_example"}, …]`. The
/// page offers each while its official plugin is bundled.
#[wasm_bindgen]
pub fn source_presets() -> String {
    let list: Vec<Value> = jf_plugin_model::presets::PRESETS
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "plugin": p.plugin,
                "address_setting": p.address_setting,
                "address_example": p.address_example,
            })
        })
        .collect();
    json(&list)
}

// ---- the music library -------------------------------------------------------------------------

/// The catalogue of the person's music folders (`library`): the page loads the tracks it keeps,
/// tells it what a scan found, and asks it for lists.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Library(Rc<RefCell<library::Library>>);

#[wasm_bindgen]
impl Library {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Library {
        Library::default()
    }

    /// Adds tracks (`[LibTrack]`) that come after the others by key, as the page's store lists them
    /// one part after the other.
    pub fn append(&mut self, tracks: &str) -> Result<(), JsError> {
        self.0.borrow_mut().append(parse(tracks, "tracks")?);
        Ok(())
    }

    /// Replaces every track (`[LibTrack]`).
    pub fn load(&mut self, tracks: &str) -> Result<(), JsError> {
        self.0.borrow_mut().load(parse(tracks, "tracks")?);
        Ok(())
    }

    /// Adds tracks, replacing those with the same key.
    pub fn upsert(&mut self, tracks: &str) -> Result<(), JsError> {
        self.0.borrow_mut().upsert(parse(tracks, "tracks")?);
        Ok(())
    }

    /// Removes tracks by key (`[key]`).
    pub fn remove(&mut self, keys: &str) -> Result<(), JsError> {
        let keys: Vec<String> = parse(keys, "keys")?;
        self.0.borrow_mut().remove(&keys);
        Ok(())
    }

    pub fn remove_folder(&mut self, folder: u32) {
        self.0.borrow_mut().remove_folder(folder);
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// `{tracks, albums, artists, duration_ms}`.
    pub fn stats(&mut self) -> String {
        json(&self.0.borrow_mut().stats())
    }

    /// A page of albums: `sort` is `title`, `artist`, `year` or `added`.
    pub fn albums(
        &mut self,
        sort: &str,
        descending: bool,
        offset: usize,
        limit: usize,
    ) -> Result<String, JsError> {
        let sort: library::AlbumSort = parse(&json(&sort), "sort")?;
        Ok(json(&self.0.borrow_mut().albums(sort, descending, offset, limit)))
    }

    /// `{album, tracks}`, or `null` when there is no such album.
    pub fn album(&mut self, id: &str) -> String {
        json(
            &self
                .0
                .borrow_mut()
                .album(id)
                .map(|(album, tracks)| serde_json::json!({ "album": album, "tracks": tracks })),
        )
    }

    /// A page of artists, by name.
    pub fn artists(&mut self, offset: usize, limit: usize) -> String {
        json(&self.0.borrow_mut().artists(offset, limit))
    }

    /// `{artist, albums, tracks}`, or `null`.
    pub fn artist(&mut self, id: &str) -> String {
        json(&self.0.borrow_mut().artist(id).map(|(artist, albums, tracks)| {
            serde_json::json!({ "artist": artist, "albums": albums, "tracks": tracks })
        }))
    }

    /// A page of tracks: `sort` is `title`, `artist`, `album`, `year`, `duration`, `path` or `added`.
    pub fn tracks(
        &mut self,
        sort: &str,
        descending: bool,
        offset: usize,
        limit: usize,
    ) -> Result<String, JsError> {
        let sort: library::TrackSort = parse(&json(&sort), "sort")?;
        Ok(json(&self.0.borrow_mut().tracks(sort, descending, offset, limit)))
    }

    /// Every track's key in that order (to play the whole list).
    pub fn track_keys(&mut self, sort: &str, descending: bool) -> Result<String, JsError> {
        let sort: library::TrackSort = parse(&json(&sort), "sort")?;
        Ok(json(&self.0.borrow_mut().track_keys(sort, descending)))
    }

    /// `{tracks, albums, artists}` matching `text`, at most `limit` of each.
    pub fn search(&mut self, text: &str, limit: usize) -> String {
        json(&self.0.borrow_mut().search(text, limit))
    }

    /// The tracks with these keys (a key list), in that order: `TrackView` or `null` each.
    pub fn tracks_by_key(&mut self, keys: &str) -> Result<String, JsError> {
        let keys: Vec<String> = parse(keys, "keys")?;
        Ok(json(&self.0.borrow_mut().tracks_by_key(&keys)))
    }

    /// Now Playing's artist line for a track (ADR-0038 §3): `[{text, artist}]`, `artist` the
    /// library artist's id a name opens, `null` for plain text; `[]` for an unknown track.
    pub fn artist_pieces(&self, key: &str) -> String {
        json(&self.0.borrow().artist_pieces(key))
    }
}

/// Now Playing's artist line for a source's song (ADR-0038 §3): `[{text, artist}]`, the primary
/// artist with the source's `artist_id` (when it gave one), the rest plain.
#[wasm_bindgen]
pub fn source_artist_pieces(artist: Option<String>, artist_id: Option<String>) -> String {
    json(&library::source_artist_pieces(
        artist.as_deref(),
        artist_id.as_deref(),
    ))
}

/// The artists a track is credited to (`library::artists_of`), for the page to show.
#[wasm_bindgen]
pub fn track_artists(artist_values: &str, explicit_artists: &str) -> Result<String, JsError> {
    let values: Vec<String> = parse(artist_values, "artist values")?;
    let explicit: Vec<String> = parse(explicit_artists, "artists")?;
    Ok(json(&library::artists_of(&values, &explicit)))
}

// ---- installing plugins ------------------------------------------------------------------------

/// The largest package Sources → Install from File… reads, in bytes (as the native host).
#[wasm_bindgen]
pub fn max_package_bytes() -> f64 {
    jf_plugin_model::install::MAX_PACKAGE_FILE as f64
}

/// What Jellyfesh Web says when a package plays on the person's own devices (`playback_mode =
/// "remote"`, ADR-0018): the page has no remote sessions in this version.
pub fn remote_refusal(name: &str) -> String {
    format!(
        "{name} plays on your own devices, which Jellyfesh Web cannot do yet. Use the Jellyfesh app on your computer or phone."
    )
}

/// Why a package cannot be installed now, in the native host's words, or `None`.
///
/// `package` is `{"id", "name", "signature", "playback_mode"}` from the package
/// (`jf_web_sandbox::PackageInfo`; `playback_mode` may be left out); `installed` is the
/// `signature` of the version installed now, left out when nothing with this id is installed.
/// Remote sources are refused first, whoever signed them: Jellyfesh Web has no remote sessions
/// (ADR-0018). Community packages are refused while community plugins are off, and an update
/// must be signed by the same key as the installed version.
#[wasm_bindgen]
pub fn install_refusal(
    package: &str,
    installed: Option<String>,
    allow_community: bool,
) -> Result<Option<String>, JsError> {
    #[derive(serde::Deserialize)]
    struct Package {
        id: String,
        name: String,
        signature: jf_plugin_model::SignatureStatus,
        #[serde(default)]
        playback_mode: Option<PlaybackMode>,
    }
    let package: Package = parse(package, "package")?;
    if package.playback_mode == Some(PlaybackMode::Remote) {
        return Ok(Some(remote_refusal(&package.name)));
    }
    let installed: Option<jf_plugin_model::SignatureStatus> =
        installed.map(|text| parse(&text, "installed")).transpose()?;
    let remembered = installed.as_ref().map(jf_plugin_model::install::signer);
    Ok(
        match jf_plugin_model::install::check(
            &package.id,
            &package.signature,
            remembered.as_ref().map(Option::as_deref),
            allow_community,
        ) {
            Ok(()) => None,
            Err(jf_plugin_model::HostError::CommunityDisabled) => Some(
                jf_plugin_model::install::community_refusal(Some((&package.name, &package.id))),
            ),
            Err(other) => Some(other.to_string()),
        },
    )
}

/// Allow Unofficial Plugins (ADR-0033) with the core's rule (`jf_plugin_model::community::Switch`):
/// `state` is the kept `{"on", "warning_accepted"}` (empty for none yet) and `action` one of
/// `"restore"` (the switch as kept, at load: on only once its warning was accepted), `"accept"` (the
/// person accepted the warning: remembered for good, and on), `"on"` or `"off"`. Jellyfesh Web is
/// never a store build. Answers `{"switch", "turned_on", "turned_off", "warning_due", "refusal"}`:
/// the switch now (as it was when refused), whether every community plugin turns on now or stops
/// now (they keep their accounts and settings), whether turning it on shows the warning first,
/// and `"WarningFirst"` when it stayed off for want of the warning, else null.
#[wasm_bindgen]
pub fn community_switch(state: &str, action: &str) -> Result<String, JsError> {
    use jf_plugin_model::community::{Changed, Refusal, Switch};
    const STORE_BUILD: bool = false;
    let switch: Switch = if state.trim().is_empty() {
        Switch::default()
    } else {
        parse(state, "switch")?
    };
    let changed = match action {
        "restore" => {
            let restored = switch.restored(STORE_BUILD);
            Ok(Changed {
                switch: restored,
                turned_on: false,
                turned_off: switch.on && !restored.on,
            })
        }
        "accept" => switch.accept(STORE_BUILD),
        "on" => switch.set(true, STORE_BUILD),
        "off" => switch.set(false, STORE_BUILD),
        other => return Err(JsError::new(&format!("unknown switch action {other:?}"))),
    };
    let (changed, refusal): (Changed, Option<Refusal>) = match changed {
        Ok(changed) => (changed, None),
        Err(refusal) => (
            Changed {
                switch,
                turned_on: false,
                turned_off: false,
            },
            Some(refusal),
        ),
    };
    Ok(json(&serde_json::json!({
        "switch": changed.switch,
        "turned_on": changed.turned_on,
        "turned_off": changed.turned_off,
        "warning_due": changed.switch.warning_due(STORE_BUILD),
        "refusal": refusal,
    })))
}

/// The service a plugin reaches that does not let browsers connect to it directly
/// ([`relay::refusing_service`]: by the plugin's id or the hosts of its allow rules, an
/// `AllowRule` list), or `undefined`. Jellyfesh Web says so before signing in, unless a relay is
/// set up (ADR-0022 §7).
#[wasm_bindgen]
pub fn refusing_service(plugin: &str, rules: &str) -> Result<Option<String>, JsError> {
    let rules: Vec<AllowRule> = parse(rules, "allow rules")?;
    Ok(relay::refusing_service(plugin, &rules).map(str::to_owned))
}

/// The relay address from Settings › Sources › Relay, normalised (no trailing slash); throws
/// why it cannot be used from this page as a code for the page's words: `invalid`,
/// `credentials`, `query` or `mixed-content` (on an https page only an https relay or one on
/// this computer).
#[wasm_bindgen]
pub fn relay_address(address: &str, page_is_https: bool) -> Result<String, JsError> {
    relay::relay_address(address, page_is_https).map_err(|problem| JsError::new(problem.code()))
}

/// Whether a bundled package of version `bundled` replaces the installed version `installed`
/// (only a newer one does).
#[wasm_bindgen]
pub fn bundled_updates(installed: &str, bundled: &str) -> bool {
    semver::Version::parse(bundled)
        .is_ok_and(|bundled| jf_plugin_model::install::bundled_updates(installed, &bundled))
}

/// The equaliser presets: `[[name, EqSettings], …]`.
#[wasm_bindgen]
pub fn eq_presets() -> String {
    json(&rules::EqSettings::presets())
}

/// The limiter: `{"ceiling_db":…,"attack_s":…,"release_s":…}`.
#[wasm_bindgen]
pub fn limiter_params() -> String {
    json(&serde_json::json!({
        "ceiling_db": rules::LIMITER_CEILING_DB,
        "attack_s": rules::LIMITER_ATTACK_S,
        "release_s": rules::LIMITER_RELEASE_S,
    }))
}

/// Equal-power crossfade curves: `points` outgoing gains, then `points`
/// incoming gains.
#[wasm_bindgen]
pub fn fade_curves(points: usize) -> Vec<f32> {
    let [out, inc] = rules::fade_curves(points);
    out.into_iter().chain(inc).collect()
}

/// The quality to try after the browser could not play `failed` (`"Lossless"`, …), or `null`.
#[wasm_bindgen]
pub fn next_quality(failed: &str) -> String {
    let failed: Quality = match serde_json::from_str(&format!("\"{failed}\"")) {
        Ok(q) => q,
        Err(_) => return "null".into(),
    };
    json(&rules::next_quality(failed))
}

/// The quality menu for what plays (`quality::Menu`: `{"qualities", "note"}`): for a source's stream
/// (`source`, its name, and its content policy once its package has been read, else the manifest's
/// defaults), or for a file (`source` false).
#[wasm_bindgen]
pub fn quality_menu(source: bool, name: Option<String>, policy: Option<String>) -> Result<String, JsError> {
    if !source {
        return Ok(json(&quality::menu(None)));
    }
    let policy: ContentPolicy = match policy {
        Some(text) => parse(&text, "content policy")?,
        None => ContentPolicy::default(),
    };
    Ok(json(&quality::menu(Some((
        name.as_deref().unwrap_or_default(),
        &policy,
    )))))
}

/// What a source is asked for with the Streaming Quality setting (`"auto"`, `"master"`,
/// `"hi_res"`, `"lossless"`, …) on a connection that is `metered` or not: `"Master"`, `"HiRes"`,
/// `"Lossless"`, `"High"`, `"Normal"` or `"Low"`.
#[wasm_bindgen]
pub fn streaming_level(setting: &str, metered: bool) -> Result<String, JsError> {
    let setting: quality::StreamingQuality = parse(&format!("\"{setting}\""), "streaming quality")?;
    Ok(json(&quality::level(setting, metered)))
}

/// How to ask a source for its stream at `level` (a `Quality` as JSON), from its manifest's
/// `api_version` and `content_policy.qualities` (JSON): `{"streaming": bool, "quality": …}`,
/// `streaming` meaning the `streaming` export of API 1.4 (ADR-0029 §2).
#[wasm_bindgen]
pub fn stream_request(api_version: &str, qualities: &str, level: &str) -> Result<String, JsError> {
    let offered: Vec<Quality> = parse(qualities, "qualities")?;
    let level: Quality = parse(level, "quality")?;
    Ok(json(&quality::request(
        level,
        quality::api_version(api_version),
        &offered,
    )))
}

// ---- what a source offers, community downloads and updates (ADR-0029 §3–§5) -----------------

/// The lines of "What {Service} Gives Jellyfesh": `capabilities` and `qualities` from the
/// manifest (JSON), whether it plays remotely, and the lists the source answered `unsupported` for
/// (JSON parts). Answers `{"offers": […], "best": Quality | null}`, `best` for "Streaming up to".
#[wasm_bindgen]
pub fn source_offers(
    capabilities: &str,
    qualities: &str,
    remote: bool,
    unsupported: &str,
) -> Result<String, JsError> {
    let capabilities: Vec<jf_plugin_model::Capability> = parse(capabilities, "capabilities")?;
    let qualities: Vec<Quality> = parse(qualities, "qualities")?;
    let unsupported: Vec<source_library::Part> = parse(unsupported, "parts")?;
    Ok(json(&serde_json::json!({
        "offers": community::offers(&capabilities, &qualities, remote, &unsupported),
        "best": quality::best(&qualities),
    })))
}

/// Whether a downloaded file starts like plain audio Jellyfesh plays (its first 12 bytes or so); a
/// community download that does not is protected and is not saved.
#[wasm_bindgen]
pub fn plain_audio(head: &[u8]) -> bool {
    community::plain_audio(head)
}

/// Whether a downloaded song that plays `found_ms` is a preview of one listed at `listed_ms`.
#[wasm_bindgen]
pub fn is_preview(listed_ms: Option<f64>, found_ms: Option<f64>) -> bool {
    community::is_preview(listed_ms.map(|ms| ms as u64), found_ms.map(|ms| ms as u64))
}

/// The version in this release's Community Plugins when it is newer than the installed `version`
/// of community plugin `id` (the update notice), else nothing.
#[wasm_bindgen]
pub fn community_update(id: &str, version: &str) -> Option<String> {
    community::newer(id, version).map(str::to_owned)
}

// ---- accounts --------------------------------------------------------------------------------

/// Applies an action to a source's accounts (ADR-0029 §1): `state` is the kept `Accounts` (empty
/// for none yet) and `action` an `accounts::Action` as JSON. Answers `{"state", "forget", "id",
/// "ok"}`: the new state, the accounts whose secrets, kv values and lists to delete, and the
/// account a login adds.
#[wasm_bindgen]
pub fn accounts_apply(state: &str, action: &str) -> Result<String, JsError> {
    let state: accounts::Accounts = if state.trim().is_empty() {
        accounts::Accounts::default()
    } else {
        parse(state, "accounts")?
    };
    let action: accounts::Action = parse(action, "account action")?;
    Ok(json(&accounts::apply(&state, action)))
}

/// A source's listed accounts, `[{"id", "name", "active"}]`, in the order they were added, and
/// the active one's name: `{"listed", "active_name"}`.
#[wasm_bindgen]
pub fn accounts_listed(state: &str) -> Result<String, JsError> {
    let state: accounts::Accounts = if state.trim().is_empty() {
        accounts::Accounts::default()
    } else {
        parse(state, "accounts")?
    };
    Ok(json(&serde_json::json!({
        "listed": state.listed(),
        "active_name": state.active_name(),
    })))
}

/// A MIME type for `canPlayType` from a codec hint.
#[wasm_bindgen]
pub fn codec_mime(codec: &str) -> Option<String> {
    rules::codec_mime(codec).map(str::to_owned)
}

// ---- sources ---------------------------------------------------------------------------------

/// Stored settings made to fit a settings schema, or its defaults. `api_version` is the
/// package's ("1.2" reads the schema with profile 1.2's keywords; left out, 1.1's).
#[wasm_bindgen]
pub fn effective_settings(
    schema: &str,
    stored: Option<String>,
    api_version: Option<String>,
) -> Result<String, JsError> {
    let schema: Value = parse(schema, "schema")?;
    let stored: Option<Value> = match stored {
        Some(text) => serde_json::from_str(&text).ok(),
        None => None,
    };
    let profile = sources::profile(api_version.as_deref());
    Ok(json(
        &sources::effective_settings(&schema, stored.as_ref(), profile).map_err(error)?,
    ))
}

/// New settings checked against the schema, defaults filled in (`api_version` as above).
#[wasm_bindgen]
pub fn validate_settings(schema: &str, values: &str, api_version: Option<String>) -> Result<String, JsError> {
    let schema: Value = parse(schema, "schema")?;
    let values: Value = parse(values, "settings")?;
    let profile = sources::profile(api_version.as_deref());
    Ok(json(
        &sources::validate_settings(&schema, &values, profile).map_err(error)?,
    ))
}

/// The best of a package's translations (`["zh-Hans", "ja"]` as JSON) for a language tag
/// (`zh-TW`, `ja-JP`), or `undefined` for English (API 1.2, `jf_plugin_model::l10n`).
#[wasm_bindgen]
pub fn best_language(available: &str, wanted: &str) -> Result<Option<String>, JsError> {
    let available: Vec<String> = parse(available, "languages")?;
    Ok(jf_plugin_model::l10n::best_language(&available, wanted).map(str::to_owned))
}

/// An appearance plugin's look (`jf_plugin_model::Look`), checked: numbers within their ranges,
/// lists without duplicates (API 1.2).
#[wasm_bindgen]
pub fn check_look(look: &str) -> Result<String, JsError> {
    let look: jf_plugin_model::Look = parse(look, "look")?;
    Ok(json(&jf_plugin_model::sanitize::look(look)))
}

/// Discover's limits: `{"call_ms":…,"shelf_items":…,"root_items":…}` (as the core's).
#[wasm_bindgen]
pub fn discover_limits() -> String {
    json(&serde_json::json!({
        "call_ms": discover::CALL_MS,
        "shelf_items": discover::SHELF_ITEMS,
        "root_items": discover::ROOT_ITEMS,
    }))
}

/// A plugin's own Discover shelves (checked by `Source::check_shelves`) as a page: `{shelves,
/// error}`, without empty shelves.
#[wasm_bindgen]
pub fn discover_own_page(shelves: &str) -> Result<String, JsError> {
    let shelves: Vec<jf_plugin_model::Shelf> = parse(shelves, "shelves")?;
    Ok(json(&discover::own_page(shelves)))
}

/// The folders of a browse root (`Item` list) that become Discover shelves.
#[wasm_bindgen]
pub fn discover_root_folders(root: &str) -> Result<String, JsError> {
    let root: Vec<Item> = parse(root, "root")?;
    Ok(json(&discover::root_folders(&root)))
}

/// A Discover page made from a source's answers (`discover::Answers`: `for_you`, `root` and
/// `folders`, each answer `{"ok": [Item…]}` or `{"err": "…"}`): `{shelves, error}`.
#[wasm_bindgen]
pub fn discover_made_page(name: &str, answers: &str) -> Result<String, JsError> {
    let answers: discover::Answers = parse(answers, "answers")?;
    Ok(json(&discover::made_page(name, answers)))
}

/// A codec as people write it (`flac` → `FLAC`, `opus` → `Opus`), for the quality menu's format line.
#[wasm_bindgen]
pub fn codec_name(name: &str) -> String {
    details::codec_name(name)
}

/// An audio format with the core's quality label (`details::AudioFormat`), from what is known.
#[wasm_bindgen]
pub fn audio_format(
    codec: Option<String>,
    sample_rate_hz: Option<u32>,
    bit_depth: Option<u32>,
    channels: Option<u32>,
    bitrate_kbps: Option<u32>,
) -> String {
    json(&details::format(
        codec.as_deref(),
        sample_rate_hz,
        bit_depth,
        channels,
        bitrate_kbps,
    ))
}

/// Get Info's rows for a song (`{about, audio}`, each a list of `{key, value}`): the plugin's
/// details (`ItemDetails`, or `undefined`), what the page knows (`details::Known`) and the format
/// of what plays (`AudioFormat`, or `undefined`).
#[wasm_bindgen]
pub fn song_rows(details: Option<String>, known: &str, format: Option<String>) -> Result<String, JsError> {
    let details: Option<jf_plugin_model::ItemDetails> = match details {
        Some(text) => Some(parse(&text, "details")?),
        None => None,
    };
    let known: details::Known = parse(known, "known")?;
    let format: Option<details::AudioFormat> = match format {
        Some(text) => Some(parse(&text, "format")?),
        None => None,
    };
    Ok(json(&details::song_rows(
        details.as_ref(),
        &known,
        format.as_ref(),
    )))
}

/// Get Info's rows for an album or an artist (`{key, value}` list).
#[wasm_bindgen]
pub fn item_rows(details: &str) -> Result<String, JsError> {
    let details: jf_plugin_model::ItemDetails = parse(details, "details")?;
    Ok(json(&details::item_rows(&details)))
}

// ---- AI Lyrics -------------------------------------------------------------------------------

/// What making lyrics needs first (`ai_lyrics::AiLyricsNeed`): the AI Lyrics plugin (or
/// `undefined`), whether Pro is active, its plan (`"asking"`, `{"failed": "…"}` or `{"ready":
/// MakerPlan}`) and the consents (`[{plugin, origin}]`).
#[wasm_bindgen]
pub fn ai_lyrics_need(
    plugin: Option<String>,
    pro: bool,
    plan: &str,
    consents: &str,
) -> Result<String, JsError> {
    let plan: ai_lyrics::PlanState = parse(plan, "plan")?;
    let consents: Vec<ai_lyrics::AudioConsent> = parse(consents, "consents")?;
    Ok(json(&ai_lyrics::need(plugin.as_deref(), pro, &plan, &consents)))
}

// ---- AI Sorting (ADR-0030 §10) ---------------------------------------------------------------

/// The AI Sorting plugin the page found (`{plugin, version, api_version, settings, plan}`: its
/// settings with defaults filled in, the plan `"asking"`, `{"failed": "…"}` or
/// `{"ready": SorterPlan}`), or none.
fn sorter_of(sorter: Option<String>) -> Result<Option<ai_sorting::Sorter>, JsError> {
    sorter.as_deref().map(|text| parse(text, "sorter")).transpose()
}

/// Group By's facets, each with what it needs (`ai_sorting::AiSortingFacet` list).
#[wasm_bindgen]
pub fn ai_sorting_facets(sorter: Option<String>, pro: bool) -> Result<String, JsError> {
    Ok(json(&ai_sorting::facets(sorter_of(sorter)?.as_ref(), pro)))
}

/// A sorter's plan (`SorterPlan`), checked.
#[wasm_bindgen]
pub fn check_sorter_plan(plan: &str) -> Result<String, JsError> {
    let plan: jf_plugin_model::SorterPlan = parse(plan, "plan")?;
    Ok(json(&jf_plugin_model::sanitize::sorter_plan(plan)))
}

/// AI Sorting's state: the remembered verdicts, which the page keeps (`take_cache`), and the
/// current grouping, which the page runs one step at a time (`step`, `ai_sorting::Step`). Groupings
/// refuse with the core's words; Sort Playlist and Make a Playlist for Each Group too.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct AiSorting {
    inner: ai_sorting::AiSorting,
}

#[wasm_bindgen]
impl AiSorting {
    /// With the verdicts the page kept (`take_cache`), or none.
    #[wasm_bindgen(constructor)]
    pub fn new(cache: Option<String>) -> AiSorting {
        AiSorting {
            inner: cache
                .map(|text| ai_sorting::AiSorting::with_cache(text.as_bytes()))
                .unwrap_or_default(),
        }
    }

    /// The verdicts to keep, when they changed since the last call.
    pub fn take_cache(&mut self) -> Option<String> {
        self.inner
            .take_cache()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// How many verdicts are remembered.
    pub fn remembered(&self) -> usize {
        self.inner.remembered()
    }

    /// Clear Sorting Results.
    pub fn clear_results(&mut self) {
        self.inner.clear_results();
    }

    /// Starts grouping the Jellyfesh playlist `id` by `by` (`"Language"`, `"Singer"`, `"Style"`
    /// or `"Mood"`); returns the grouping's id. `policies`: the content policies of the enabled
    /// sources and their names (`{plugin: {...ContentPolicy, name}}`).
    #[allow(clippy::too_many_arguments, reason = "one grouping's parts")]
    pub fn group_playlist(
        &mut self,
        collections: &Collections,
        library: &Library,
        id: f64,
        by: &str,
        sorter: Option<String>,
        pro: bool,
        policies: &str,
        now_ms: f64,
    ) -> Result<f64, JsError> {
        let by: ai_sorting::GroupBy = parse(&json(&by), "by")?;
        let sorter = sorter_of(sorter)?;
        let policies: std::collections::HashMap<String, ai_sorting::SourcePolicy> =
            parse(policies, "policies")?;
        ai_sorting::require_pro(pro).map_err(error)?;
        let songs =
            ai_sorting::playlist_songs(&collections.inner, &library.0.borrow(), id as i64).map_err(error)?;
        let job = self
            .inner
            .start(
                ai_sorting::Collection::Playlist { id: id as i64 },
                by,
                songs,
                sorter.as_ref(),
                pro,
                policies,
                (now_ms / 1000.0) as u64,
            )
            .map_err(error)?;
        Ok(job as f64)
    }

    /// Starts grouping a source's collection (`item_kind` of `id`), whose songs the page fetched
    /// (`items`: `Item` list); returns the grouping's id.
    #[allow(clippy::too_many_arguments, reason = "one grouping's parts")]
    pub fn group_source(
        &mut self,
        plugin: &str,
        id: &str,
        item_kind: &str,
        items: &str,
        by: &str,
        sorter: Option<String>,
        pro: bool,
        policies: &str,
        now_ms: f64,
    ) -> Result<f64, JsError> {
        let by: ai_sorting::GroupBy = parse(&json(&by), "by")?;
        let item_kind: ItemKind = parse(&json(&item_kind), "item kind")?;
        let items: Vec<Item> = parse(items, "items")?;
        let policies: std::collections::HashMap<String, ai_sorting::SourcePolicy> =
            parse(policies, "policies")?;
        let job = self
            .inner
            .start(
                ai_sorting::Collection::Source {
                    plugin: plugin.to_owned(),
                    id: id.to_owned(),
                    item_kind,
                },
                by,
                ai_sorting::source_songs(plugin, items),
                sorter_of(sorter)?.as_ref(),
                pro,
                policies,
                (now_ms / 1000.0) as u64,
            )
            .map_err(error)?;
        Ok(job as f64)
    }

    /// What the page does next for the running grouping (`ai_sorting::Step`).
    pub fn step(&mut self) -> String {
        json(&self.inner.step())
    }

    /// The lyrics read for a song a `Lyrics` step asked for: its own and those AI Lyrics made
    /// (`{doc: {lines: [{text}]}}` each, or none).
    pub fn lyrics(
        &mut self,
        job: f64,
        index: usize,
        own: Option<String>,
        made: Option<String>,
    ) -> Result<(), JsError> {
        let read = |text: Option<String>, what| -> Result<Option<ai_sorting::LyricsText>, JsError> {
            text.as_deref().map(|text| parse(text, what)).transpose()
        };
        let own = read(own, "lyrics")?;
        let made = read(made, "made lyrics")?;
        self.inner.lyrics(job as u64, index, own, made);
        Ok(())
    }

    /// The plugin's answer to a `Classify` step (`SortVerdict` list), checked against the songs
    /// sent.
    pub fn classified(&mut self, job: f64, verdicts: &str) -> Result<(), JsError> {
        match serde_json::from_str::<Vec<jf_plugin_model::SortVerdict>>(verdicts) {
            Ok(verdicts) => self.inner.classified(job as u64, verdicts),
            Err(e) => self.inner.failed(
                job as u64,
                &jf_plugin_model::CallError::InvalidResponse(e.to_string()).to_string(),
            ),
        }
        Ok(())
    }

    /// A `Classify` step's call failed (`message`).
    pub fn failed(&mut self, job: f64, message: &str) {
        self.inner.failed(job as u64, message);
    }

    /// Stops the running grouping; the verdicts it got stay remembered.
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }

    pub fn running(&self) -> bool {
        self.inner.running()
    }

    /// The current grouping (`ai_sorting::Grouping`) or `null`.
    pub fn grouping(&self) -> String {
        json(&self.inner.grouping())
    }

    /// The facet of the grouping kept for `collection` (`ai_sorting::Collection`), or none.
    pub fn kept_by(&self, collection: &str) -> Result<Option<String>, JsError> {
        let collection: ai_sorting::Collection = parse(collection, "collection")?;
        Ok(self.inner.kept_by(&collection).map(|by| json(&by)))
    }

    /// Where the sheet of `collection` is with `by` chosen (`ai_sorting::SheetStep`).
    pub fn sheet(
        &self,
        collection: &str,
        by: Option<String>,
        sorter: Option<String>,
        pro: bool,
    ) -> Result<String, JsError> {
        let collection: ai_sorting::Collection = parse(collection, "collection")?;
        let by: Option<ai_sorting::GroupBy> = match by {
            Some(by) => Some(parse(&json(&by), "by")?),
            None => None,
        };
        Ok(json(&self.inner.sheet(
            &collection,
            by,
            sorter_of(sorter)?.as_ref(),
            pro,
        )))
    }

    /// Sort Playlist.
    pub fn sort_playlist(
        &self,
        collections: &mut Collections,
        id: f64,
        pro: bool,
        now_ms: f64,
    ) -> Result<(), JsError> {
        self.inner
            .sort_playlist(&mut collections.inner, id as i64, pro, now_ms as i64)
            .map_err(error)
    }

    /// Make a Playlist for Each Group, named as the page worded them (`GroupName` list); returns
    /// the new playlists' ids.
    pub fn make_playlists(
        &self,
        collections: &mut Collections,
        names: &str,
        pro: bool,
        now_ms: f64,
    ) -> Result<String, JsError> {
        let names: Vec<ai_sorting::GroupName> = parse(names, "names")?;
        Ok(json(
            &self
                .inner
                .make_playlists(&mut collections.inner, &names, pro, now_ms as i64)
                .map_err(error)?,
        ))
    }
}

// ---- the look --------------------------------------------------------------------------------

/// The look to apply (`look::LookSnapshot` plus `density_scale`): an appearance plugin's answer
/// (`jf_plugin_model::Look`) checked and with the Luminous defaults filled in, or the defaults
/// when there is none (no plugin, or Pro off); with `inputs` (`look::LookInputs`: the plugin's
/// font family and shortcut keys, whether the page is on a Mac, the settings' glass style,
/// backdrop, Fluid motion, Vinyl and mini player, and Pro).
#[wasm_bindgen]
pub fn resolve_look(
    look: Option<String>,
    plugin: Option<String>,
    inputs: Option<String>,
) -> Result<String, JsError> {
    let look: Option<jf_plugin_model::Look> = match look {
        Some(text) => Some(parse(&text, "look")?),
        None => None,
    };
    let inputs: look::LookInputs = match inputs {
        Some(text) => parse(&text, "inputs")?,
        None => look::LookInputs::default(),
    };
    let resolved = look::resolve(look, plugin.as_deref(), &inputs);
    let mut value = serde_json::to_value(&resolved).map_err(error)?;
    value["density_scale"] = serde_json::json!(look::density_scale(resolved.density));
    Ok(json(&value))
}

/// The mini player's window (`look::LookSnapshot`'s `mini_window`) in a picture-in-picture window
/// the person sized to `width` × `height` (ADR-0049): the nearest size its layout can have, with
/// every part of it.
#[wasm_bindgen]
pub fn mini_window_sized(window: &str, width: f32, height: f32) -> Result<String, JsError> {
    let window: jf_window::MiniWindow = parse(window, "window")?;
    Ok(json(&window.sized(width, height)))
}

/// The family an appearance plugin's font setting names (`format: font`, ADR-0039), from its
/// schema as the package wrote it and its settings JSON; `undefined` when it names a preset or
/// it has none.
#[wasm_bindgen]
pub fn look_font_family(schema: &str, settings: &str) -> Option<String> {
    let settings: serde_json::Value = serde_json::from_str(settings).ok()?;
    look::font_family(schema, &settings)
}

// ---- shortcut keys (ADR-0052) ------------------------------------------------------------------

/// The keys an appearance plugin's shortcut settings choose (`format: shortcut`), from its schema
/// as the package wrote it and its settings JSON: for `resolve_look`'s inputs, as `shortcuts`
/// (`{}` when it chooses none).
#[wasm_bindgen]
pub fn look_shortcuts(schema: &str, settings: &str) -> String {
    let settings = serde_json::from_str(settings).unwrap_or_default();
    json(&shortcuts::chosen(schema, &settings))
}

/// The key a `keydown` event is (`shortcuts::KeyEvent`: `key`, `code`, `ctrl`, `meta`, `alt`,
/// `shift`, `alt_graph` and `layout`), as `shortcut_for` and `choose_shortcut` take it.
#[wasm_bindgen]
pub fn pressed_key(event: &str, mac: bool) -> Result<String, JsError> {
    let event: shortcuts::KeyEvent = parse(event, "event")?;
    Ok(json(&shortcuts::pressed(&event, mac)))
}

/// The command (`play_pause`) a key press is for with the keys in force (`resolve_look`'s
/// `shortcuts`), or `undefined` when it is for none and stays the browser's (the core's
/// `shortcut_for`). `typing`: a text field has the focus.
#[wasm_bindgen]
pub fn shortcut_for(shortcuts: &str, press: &str, typing: bool) -> Result<Option<String>, JsError> {
    let shortcuts: Vec<Shortcut> = parse(shortcuts, "shortcuts")?;
    let press: PressedKey = parse(press, "press")?;
    Ok(command_for(&shortcuts, &press, typing).map(|command| command.id().to_owned()))
}

/// The rows of a plugin's shortcut settings in its form, with the settings as the form has them
/// (the core's `plugin_shortcuts`): `ShortcutRow` list. A setting without one shows none.
#[wasm_bindgen]
pub fn plugin_shortcuts(schema: &str, settings: &str, mac: bool) -> String {
    let settings = serde_json::from_str(settings).unwrap_or_default();
    json(&shortcuts::rows(schema, &settings, mac))
}

/// What comes of `choice` (`ShortcutChoice`: `{"type": "press", "key": pressed_key's}`,
/// `{"type": "no_key"}` or `{"type": "reset"}`) for `command` in that form (the core's
/// `choose_shortcut`): a `ShortcutAnswer`, whose changes the form makes in its settings and tries.
#[wasm_bindgen]
pub fn choose_shortcut(
    schema: &str,
    settings: &str,
    mac: bool,
    command: &str,
    choice: &str,
) -> Result<String, JsError> {
    let settings = serde_json::from_str(settings).unwrap_or_default();
    let command = ShortcutCommand::from_id(command).ok_or_else(|| error("no such command"))?;
    let choice: ShortcutChoice = parse(choice, "choice")?;
    Ok(json(&shortcuts::choose(schema, &settings, mac, command, &choice)))
}

// ---- trying looks (ADR-0046) -------------------------------------------------------------------

/// A trial of looks (ADR-0046): Settings › Appearance and Customize's page try a change on the
/// whole page before it is kept, as the core's `TrySettings`, `TryPluginSettings`, `KeepTrial` and
/// `UndoTrial` do (`trial::Trial`). The page keeps the saved settings; every method takes them
/// (`saved`, the `WebSettings` JSON) and the page shows `shown(saved)`. Nothing here is stored.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct LookTrial {
    inner: trial::Trial,
}

#[wasm_bindgen]
impl LookTrial {
    #[wasm_bindgen(constructor)]
    pub fn new() -> LookTrial {
        LookTrial::default()
    }

    /// `TrySettings`: tries the looks of `settings` (a modified copy of the shown settings); its
    /// other fields are ignored. Returns the settings to show.
    pub fn try_settings(&mut self, saved: &str, settings: &str) -> Result<String, JsError> {
        let saved = web_settings(saved)?;
        self.inner.try_settings(&saved, &web_settings(settings)?);
        Ok(json(&self.inner.shown(&saved)))
    }

    /// A change of the settings while a trial may be on (the core's `SetSettings`): its looks join
    /// the trial and the rest is returned to be saved (normalised), the saved looks in it.
    pub fn beside(&mut self, saved: &str, settings: &str) -> Result<String, JsError> {
        let saved = web_settings(saved)?;
        let to_save = self.inner.beside(&saved, web_settings(settings)?);
        Ok(json(&to_save.normalized()))
    }

    /// `TryPluginSettings`: an appearance plugin's settings, checked against its schema
    /// (`validate_settings`), beside the stored ones (`effective_settings`).
    pub fn try_plugin(&mut self, id: &str, settings: &str, stored: &str) -> Result<(), JsError> {
        let settings: Value = parse(settings, "settings")?;
        let stored: Value = parse(stored, "stored settings")?;
        self.inner.try_plugin(id, settings, &stored);
        Ok(())
    }

    /// The plugin's settings were saved some other way, or it went: the saved ones win.
    pub fn plugin_saved(&mut self, id: &str) {
        self.inner.plugin_saved(id);
    }

    /// The settings to show: the saved ones with the tried looks.
    pub fn shown(&self, saved: &str) -> Result<String, JsError> {
        Ok(json(&self.inner.shown(&web_settings(saved)?)))
    }

    /// The `Trial` slice (`trial::TrialSnapshot`) for Pro as it is.
    pub fn snapshot(&self, saved: &str, pro: bool) -> Result<String, JsError> {
        Ok(json(&self.inner.snapshot(&web_settings(saved)?, pro)))
    }

    /// What it shows without Pro (`trial::Unlocks`), for `resolve_look`'s inputs.
    pub fn unlocks(&self, saved: &str) -> Result<String, JsError> {
        Ok(json(&self.inner.unlocks(&web_settings(saved)?)))
    }

    /// The tried plugin settings as `{"id", "settings"}`, or `undefined`.
    pub fn tried_plugin(&self) -> Option<String> {
        self.inner.plugin().map(json)
    }

    /// A trial is on.
    pub fn active(&self) -> bool {
        self.inner.is_active()
    }

    /// Keep waits for Pro.
    pub fn keeping(&self) -> bool {
        self.inner.keeping()
    }

    /// `KeepTrial`: `{"kind": "nothing"}`, `{"kind": "needs_pro"}` (nothing is saved: open the Pro
    /// sheet, and keep again once Pro is active), or `{"kind": "save", "settings": …, "plugin":
    /// {"id", "settings"} or null}` (save them; the trial is over).
    pub fn keep(&mut self, saved: &str, pro: bool) -> Result<String, JsError> {
        let answer = match self.inner.keep(&web_settings(saved)?, pro) {
            trial::Keep::Nothing => serde_json::json!({ "kind": "nothing" }),
            trial::Keep::NeedsPro => serde_json::json!({ "kind": "needs_pro" }),
            trial::Keep::Save { settings, plugin } => serde_json::json!({
                "kind": "save",
                "settings": settings.normalized(),
                "plugin": plugin,
            }),
        };
        Ok(json(&answer))
    }

    /// `UndoTrial`.
    pub fn undo(&mut self) {
        self.inner.undo();
    }
}

fn web_settings(text: &str) -> Result<WebSettings, JsError> {
    WebSettings::from_json(text).map_err(|e| error(format!("settings: {e}")))
}

// ---- Jellyfesh Pro ---------------------------------------------------------------------------

/// What to read the code list for, in the page's words.
fn plan_name(plan: jf_licence::check::Plan) -> String {
    match plan {
        jf_licence::check::Plan::Nothing => "none",
        jf_licence::check::Plan::Check => "check",
        jf_licence::check::Plan::ReadSwitch => "switch",
        jf_licence::check::Plan::FindServer => "server",
    }
    .to_owned()
}

/// Jellyfesh Pro for this release (ADR-0021, ADR-0032, ADR-0043, ADR-0054): Pro Preview builds, or a
/// code the owner's signed list lists (or the Pro server that list names signed this browser in
/// with), checked again at every visit while the list's switch is on. The page keeps what `kept()`
/// returns (no code: its hash, proof and last group, the server and this browser's random id; of an
/// account its id and name) in local storage and the code itself with its encrypted secrets. When a
/// method answers `"check"`, `"switch"` or `"server"`, or `enter` or `sign_in` accepts a code, the page
/// fetches what `request()` says (a simple GET of the list, or a POST to the server with a text body,
/// so no preflight) and hands the answer back with the time.
///
/// Accounts (ADR-0057) go beside that, in the methods with `account` and `act` in their names. What the
/// person does with one returns a number; the page fetches `act_request(number)` and hands the answer to
/// `act_answered` until that returns `false`, and the slice says how it ended. After every answer and
/// after `leave_account()` the page does `errands()`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Pro {
    inner: pro::Pro,
}

#[wasm_bindgen]
impl Pro {
    /// Pro with what an earlier visit kept (`kept()`'s JSON), or nothing.
    #[wasm_bindgen(constructor)]
    pub fn new(kept: Option<String>) -> Pro {
        Pro {
            inner: pro::Pro::for_release(kept.as_deref()),
        }
    }

    /// Where this build reads the code list.
    pub fn list_url() -> String {
        pro::Pro::list_url()
    }

    /// The Pro server the list names, else the one built in, or `undefined` when none is known
    /// (then nothing is sent).
    pub fn server_url(&self) -> Option<String> {
        self.inner.server_url()
    }

    /// This browser as the page describes it (User-Agent Client Hints where the browser has them):
    /// the system ("Windows 11") and the browser, with the device's model on Android ("Pixel 9 ·
    /// Chrome 131").
    pub fn set_device(&mut self, os: &str, model: &str) {
        self.inner.set_device(os, model);
    }

    /// The Pro slice at `now_ms`: `{active, source, preview, codes, code, entering, code_error,
    /// devices_in_use, signs_in, sign_in, accounts, account, account_task, account_error,
    /// account_wait_ms, account_devices, sign_up}`; `code` is `{suffix, state, active, checked_ms,
    /// until_ms, problem, check_at_launch, expires_ms, signed_in}`; `sign_in`, the offer to sign this
    /// browser in with the Pro server or `null`, `{until_ms, needed, prompt, signing_in, error,
    /// devices_in_use, code_needed}`; and `account` `{name, state, active, checked_ms, until_ms, problem,
    /// expires_ms, devices, limit, from_code, temporary_password}` or `null`.
    pub fn snapshot(&self, now_ms: f64) -> String {
        json(&self.inner.snapshot(now_ms as i64))
    }

    /// What to keep in this browser (JSON).
    pub fn kept(&self) -> String {
        self.inner.kept()
    }

    /// At the visit's start: `"check"`, `"switch"` (read the list only to see the switch) or
    /// `"none"`.
    pub fn at_launch(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.at_launch(now_ms as i64))
    }

    /// Check Again: `"check"`, `"switch"` or `"none"`.
    pub fn on_request(&mut self) -> String {
        plan_name(self.inner.on_request())
    }

    /// The browser is online again: `"check"` when a failed check is worth trying again.
    pub fn network_back(&mut self) -> String {
        plan_name(self.inner.network_back())
    }

    /// When to call `at_wake`, in ms since the epoch, or `undefined`.
    pub fn next_wake(&self, now_ms: f64) -> Option<f64> {
        self.inner.next_wake(now_ms as i64).map(|ms| ms as f64)
    }

    /// A wake: `"check"` when a retry is due.
    pub fn at_wake(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.at_wake(now_ms as i64))
    }

    /// What to fetch for the step that waits (Enter Code or a check): `{"method": "GET" | "POST",
    /// "url", "body", "content_type"}`, or `undefined`.
    pub fn request(&mut self) -> Option<String> {
        self.inner.request().map(|request| json(&request))
    }

    /// The answer for a check: the HTTP status (0 when it could not be reached) and the text.
    /// Returns what to ask next: `"check"` or `"server"` (fetch `request()` again) or `"none"`.
    pub fn apply(&mut self, status: u16, body: Option<String>, now_ms: f64) -> String {
        let result = self.inner.read_fetched(status, body.as_deref());
        plan_name(self.inner.apply(result.as_ref().map_err(|p| *p), now_ms as i64))
    }

    /// Enter Code: `undefined` when the code waits for its answer (fetch `request()`, then
    /// `entered`), else why it was refused (`"Malformed"`).
    pub fn enter(&mut self, code: &str) -> Option<String> {
        self.inner
            .enter(code)
            .err()
            .map(|e| json(&e).trim_matches('"').to_owned())
    }

    /// Sign In This Device, with the code the page keeps with its secrets (`undefined` when it is
    /// gone). Returns whether to fetch `request()` and hand the answer to `entered`; if not, the
    /// slice's `sign_in.code_needed` says the person enters the code again.
    pub fn sign_in(&mut self, code: Option<String>) -> bool {
        self.inner.sign_in(code.as_deref())
    }

    /// Not Now: the offer to sign this browser in was seen.
    pub fn put_off_sign_in(&mut self) {
        self.inner.put_off_sign_in();
    }

    /// The answer for Enter Code or Sign In This Device: `{"ok": "<the code to keep with the
    /// secrets>"}` (`null`: it is the account's now, and none is kept here), `{"again": true}` (fetch
    /// `request()` and hand it here once more), or `{"err": "NotListed" | "Offline" | "Unavailable" |
    /// "Invalid" | "Malformed" | "Limit" | "Expired" | "Taken", "devices": <with Limit, how many devices
    /// the code is signed in on>}`.
    pub fn entered(&mut self, status: u16, body: Option<String>, now_ms: f64) -> String {
        match self.inner.entry_answered(status, body.as_deref(), now_ms as i64) {
            pro::Entered::Kept(code) => json(&serde_json::json!({ "ok": code })),
            pro::Entered::Joined => json(&serde_json::json!({ "ok": null })),
            pro::Entered::Again => json(&serde_json::json!({ "again": true })),
            pro::Entered::Refused(error, devices) => {
                json(&serde_json::json!({ "err": error, "devices": devices }))
            }
        }
    }

    /// Remove Code's message to the server, to POST before `remove()` (its answer can be left
    /// unread), or `undefined` when there is none to send.
    pub fn leave_request(&mut self) -> Option<String> {
        self.inner.leave_request().map(|request| json(&request))
    }

    /// Remove Code.
    pub fn remove(&mut self) {
        self.inner.remove();
    }

    // ---- accounts (ADR-0057) --------------------------------------------------------------------

    /// The salt of a name's keys (64 hex digits), or `undefined` when this can't be a name.
    pub fn account_salt(name: &str) -> Option<String> {
        pro::accounts::salt(name)
    }

    /// The form of a password its key is made from, or `undefined` when it can't be an account's (it
    /// has fewer than 8 characters, or more than 128).
    pub fn account_password(password: &str) -> Option<String> {
        pro::accounts::password(password)
    }

    /// The rounds of PBKDF2 with HMAC-SHA-256 that make the key (32 bytes) from the password's form
    /// and the salt: WebCrypto's `deriveBits` does it, off the page's thread.
    pub fn account_rounds() -> u32 {
        jf_licence::account::ROUNDS
    }

    /// The same key (64 hex digits) without WebCrypto, which a page over plain http has not: the page
    /// waits a second or so.
    pub fn account_key(password: &str, salt: &str) -> Option<String> {
        pro::accounts::key(password, salt)
    }

    /// At the visit's start, before `account_at_launch`: this browser's secret for the account as the
    /// page's secrets have it, if they do, and whether they outlive the visit.
    pub fn set_account_secret(&mut self, secret: Option<String>, lasts: bool) {
        self.inner.set_account_secret(secret.as_deref(), lasts);
    }

    /// The visit's check of the account, answered as `at_launch`: fetch `account_request()` and hand
    /// the answer to `account_apply`.
    pub fn account_at_launch(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.account_at_launch(now_ms as i64))
    }

    /// Check Again, for the account.
    pub fn account_on_request(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.account_on_request(now_ms as i64))
    }

    /// The browser is online again, for the account.
    pub fn account_network_back(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.account_network_back(now_ms as i64))
    }

    /// When to call `account_at_wake`, in ms since the epoch, or `undefined`.
    pub fn account_next_wake(&self, now_ms: f64) -> Option<f64> {
        self.inner.account_next_wake(now_ms as i64).map(|ms| ms as f64)
    }

    /// A wake, for the account.
    pub fn account_at_wake(&mut self, now_ms: f64) -> String {
        plan_name(self.inner.account_at_wake(now_ms as i64))
    }

    /// What to fetch for the account's check, as `request()`.
    pub fn account_request(&mut self) -> Option<String> {
        self.inner.account_request().map(|request| json(&request))
    }

    /// The answer for the account's check, as `apply`.
    pub fn account_apply(&mut self, status: u16, body: Option<String>, now_ms: f64) -> String {
        plan_name(self.inner.account_apply(status, body.as_deref(), now_ms as i64))
    }

    /// Sign In… was opened: finds the server and asks it who makes accounts (`sign_up`). Like all that
    /// follow, returns the act's number, or `undefined` when nothing has to be fetched: it was refused
    /// at once (`account_error` says why), or the same is being done already.
    pub fn look_for_accounts(&mut self) -> Option<f64> {
        act(self.inner.look_for_accounts())
    }

    /// Sign In, with the key of the password (`undefined` when the password can't be one), a device of
    /// `account_devices` to sign out first after `Limit`, and the code the page keeps with its secrets,
    /// if any.
    pub fn sign_in_account(
        &mut self,
        name: &str,
        key: Option<String>,
        instead_of: Option<String>,
        code: Option<String>,
        now_ms: f64,
    ) -> Option<f64> {
        let (key, code) = (key.as_deref(), code.as_deref());
        act(self
            .inner
            .sign_in_account(name, key, instead_of, code, now_ms as i64))
    }

    /// Make an Account, with the code that was typed, or the one the page keeps.
    pub fn make_account(
        &mut self,
        name: &str,
        key: Option<String>,
        typed: Option<String>,
        code: Option<String>,
        now_ms: f64,
    ) -> Option<f64> {
        let (key, typed, code) = (key.as_deref(), typed.as_deref(), code.as_deref());
        act(self.inner.make_account(name, key, typed, code, now_ms as i64))
    }

    /// Change Password…, with the keys of both for the account's own name (`account.name`).
    pub fn change_account_password(&mut self, current: Option<String>, new: Option<String>) -> Option<f64> {
        act(self
            .inner
            .change_account_password(current.as_deref(), new.as_deref()))
    }

    /// Loads `account_devices`.
    pub fn load_account_devices(&mut self) -> Option<f64> {
        act(self.inner.load_account_devices())
    }

    /// Signs another device out of the account (its `id`), or all others.
    pub fn sign_out_account_devices(&mut self, device: Option<String>) -> Option<f64> {
        act(self.inner.sign_out_account_devices(device))
    }

    /// Delete Account…, with the key of its password.
    pub fn delete_account(&mut self, key: Option<String>) -> Option<f64> {
        act(self.inner.delete_account(key.as_deref()))
    }

    /// Sign Out: this browser leaves the account at once (the errands tell the server).
    pub fn leave_account(&mut self) {
        self.inner.leave_account();
    }

    /// `account_error` was read, or its sheet closed.
    pub fn forget_account_error(&mut self) {
        self.inner.forget_account_error();
    }

    /// What to fetch for the act with this number, as `request()`; `undefined` when it has nothing to
    /// ask with (hand `act_answered` the status 0).
    pub fn act_request(&mut self, number: f64) -> Option<String> {
        self.inner
            .act_request(number as u64)
            .map(|request| json(&request))
    }

    /// The answer for the act with this number. Returns whether there is more to fetch for it.
    pub fn act_answered(&mut self, number: f64, status: u16, body: Option<String>, now_ms: f64) -> bool {
        self.inner
            .act_answered(number as u64, status, body.as_deref(), now_ms as i64)
    }

    /// What the page does besides, since it last asked: `{"send": [<requests whose answers can be left
    /// unread>], "secrets": [["account" | "code", "<to keep with the secrets>" | null (forget it)]]}`.
    pub fn errands(&mut self) -> String {
        json(&self.inner.errands())
    }
}

/// An act's number as JavaScript has it.
fn act(number: Option<u64>) -> Option<f64> {
    number.map(|number| number as f64)
}

// ---- hearts, playlists and plays ----------------------------------------------------------

/// Hearts, playlists and plays (`collections`), kept by the page in IndexedDB. Items are
/// `Saved` (`{"plugin", "item"}`); times are milliseconds since the epoch. Refusals are errors
/// whose message is a code: `empty-name`, `no-playlist`, `no-entry` or `not-a-song`.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Collections {
    inner: collections::Collections,
}

#[wasm_bindgen]
impl Collections {
    /// The collections saved with `state`, or empty ones.
    #[wasm_bindgen(constructor)]
    pub fn new(state: Option<String>) -> Collections {
        Collections {
            inner: state
                .as_deref()
                .map(collections::Collections::from_state)
                .unwrap_or_default(),
        }
    }

    /// Everything, for the page to keep.
    pub fn state(&self) -> String {
        self.inner.state()
    }

    /// A new playlist; returns its id.
    pub fn create_playlist(&mut self, name: &str, now_ms: f64) -> Result<f64, JsError> {
        Ok(self.inner.create_playlist(name, now_ms as i64).map_err(error)? as f64)
    }

    pub fn rename_playlist(&mut self, id: f64, name: &str, now_ms: f64) -> Result<(), JsError> {
        self.inner
            .rename_playlist(id as i64, name, now_ms as i64)
            .map_err(error)
    }

    pub fn delete_playlist(&mut self, id: f64) -> Result<(), JsError> {
        self.inner.delete_playlist(id as i64).map_err(error)
    }

    /// Every playlist by name (`PlaylistSummary` list).
    pub fn playlists(&self) -> String {
        json(&self.inner.playlists())
    }

    /// One playlist (`PlaylistSummary`) or `null`.
    pub fn playlist(&self, id: f64) -> String {
        json(&self.inner.playlist(id as i64))
    }

    /// Entries from position `offset` (`PlaylistEntry` list).
    pub fn entries(&self, id: f64, offset: usize, limit: usize) -> String {
        json(&self.inner.entries(id as i64, offset, limit))
    }

    /// Adds songs (`Saved` list) at `at` (appended without it); returns their entry ids.
    pub fn add_to_playlist(
        &mut self,
        id: f64,
        items: &str,
        at: Option<usize>,
        now_ms: f64,
    ) -> Result<String, JsError> {
        let items: Vec<collections::Saved> = parse(items, "items")?;
        Ok(json(
            &self
                .inner
                .add_to_playlist(id as i64, items, at, now_ms as i64)
                .map_err(error)?,
        ))
    }

    /// Removes entries (an id list).
    pub fn remove_from_playlist(&mut self, id: f64, entry_ids: &str, now_ms: f64) -> Result<(), JsError> {
        let entry_ids: Vec<i64> = parse(entry_ids, "entries")?;
        self.inner
            .remove_from_playlist(id as i64, &entry_ids, now_ms as i64)
            .map_err(error)
    }

    pub fn move_playlist_entry(
        &mut self,
        id: f64,
        entry_id: f64,
        to: usize,
        now_ms: f64,
    ) -> Result<(), JsError> {
        self.inner
            .move_playlist_entry(id as i64, entry_id as i64, to, now_ms as i64)
            .map_err(error)
    }

    /// The heart on a song (`Saved`), or not; true when it changed.
    pub fn set_favorite(&mut self, saved: &str, favorite: bool, now_ms: f64) -> Result<bool, JsError> {
        let saved: collections::Saved = parse(saved, "item")?;
        self.inner
            .set_favorite(saved, favorite, now_ms as i64)
            .map_err(error)
    }

    pub fn is_favorite(&self, plugin: &str, id: &str) -> bool {
        self.inner.is_favorite(plugin, id)
    }

    /// The favourites, the latest first (`ItemStats` list).
    pub fn favorites(&self, offset: usize, limit: usize) -> String {
        json(&self.inner.favorites(offset, limit))
    }

    pub fn favorite_count(&self) -> usize {
        self.inner.favorite_count()
    }

    /// A play of a song (`Saved`) that started at `at_ms`, counted or a skip.
    pub fn record_play(&mut self, saved: &str, at_ms: f64, counted: bool) -> Result<(), JsError> {
        let saved: collections::Saved = parse(saved, "item")?;
        self.inner
            .record_play(saved, at_ms as i64, counted)
            .map_err(error)
    }

    /// Recently Played (`ItemStats` list).
    pub fn recently_played(&self, limit: usize) -> String {
        json(&self.inner.recently_played(limit))
    }

    /// Most Played (`ItemStats` list).
    pub fn most_played(&self, limit: usize) -> String {
        json(&self.inner.most_played(limit))
    }
}

// ---- the sources' likes and playlists, downloads --------------------------------------------

/// A Shuffle gathering a source's whole list before it shuffles (ADR-0044), by the rules the
/// core gathers with (`jf_plugin_model::gather`): at most `limit()` songs, `page_size()` items
/// asked per page, one page after another. The page asks for each page: `asking(cursor)`, then
/// `add(page)` with what came, until `add` gives no next cursor.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Gather {
    inner: jf_plugin_model::gather::Gather,
}

#[wasm_bindgen]
impl Gather {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Gather {
        Gather::default()
    }

    /// The items asked for per page.
    pub fn page_size() -> u32 {
        jf_plugin_model::gather::PAGE
    }

    /// The most songs a Shuffle gathers.
    pub fn limit() -> u32 {
        jf_plugin_model::gather::SONGS as u32
    }

    /// The cursor the current list's next page is asked with (none for its first).
    pub fn asking(&mut self, cursor: Option<String>) {
        self.inner.asking(cursor.as_deref());
    }

    /// The page that came (`ItemPage`); the cursor of the next one to ask for, or none once the
    /// list is in or the gathering is full.
    pub fn add(&mut self, page: &str) -> Result<Option<String>, JsError> {
        Ok(self.inner.add(parse(page, "page")?))
    }

    /// No more is asked for: the limit of songs or pages is reached.
    pub fn full(&self) -> bool {
        self.inner.full()
    }

    /// Another list follows (an artist's next album).
    pub fn next_list(&mut self) {
        self.inner.next_list();
    }

    /// A list was left out (an artist's albums past the ones looked into).
    pub fn more_left(&mut self) {
        self.inner.more_left();
    }

    /// The songs gathered so far.
    pub fn songs(&self) -> u32 {
        u32::try_from(self.inner.songs()).unwrap_or(u32::MAX)
    }

    /// How many items the first list has, when its first page said.
    pub fn total(&self) -> Option<u32> {
        self.inner.total()
    }

    /// The list had more songs than were gathered: "Shuffling the first {n} songs.".
    pub fn capped(&self) -> bool {
        self.inner.capped()
    }

    /// The items gathered (`Item` list), in the list's order.
    pub fn items(&self) -> String {
        json(&self.inner.items())
    }
}

/// How many entries each of a source's lists asks for first.
#[wasm_bindgen]
pub fn source_library_first_page() -> u32 {
    source_library::FIRST_PAGE
}

/// The sources' likes and playlists (`source_library`), kept by the page in IndexedDB. Parts are
/// `"liked_songs"`, `"liked_albums"`, `"liked_artists"` and `"playlists"`; times are ms since the
/// epoch.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct SourceLibraries {
    inner: source_library::SourceLibraries,
}

fn part(text: &str) -> Result<source_library::Part, JsError> {
    parse(&format!("\"{text}\""), "part")
}

#[wasm_bindgen]
impl SourceLibraries {
    /// The lists the page kept (`cache`), or none.
    #[wasm_bindgen(constructor)]
    pub fn new(cache: Option<String>) -> SourceLibraries {
        SourceLibraries {
            inner: cache
                .as_deref()
                .map(source_library::SourceLibraries::from_cache)
                .unwrap_or_default(),
        }
    }

    /// What the page keeps.
    pub fn cache(&self) -> String {
        self.inner.cache()
    }

    /// The sources covered now (`[{"plugin", "name", "attribution"}]`), in order.
    pub fn cover(&mut self, covered: &str) -> Result<(), JsError> {
        self.inner.cover(parse(covered, "sources")?);
        Ok(())
    }

    /// The parts of `plugin` to refresh now (`opened`: the page opened, rather than showed again).
    pub fn stale(&self, plugin: &str, now_ms: f64, opened: bool) -> String {
        json(&self.inner.stale(plugin, now_ms as i64, opened))
    }

    /// `plugin` switches accounts, from `from` (none when it had none, or it was signed out) to
    /// `to`: the lists shown now are kept for `from` and `to`'s kept lists show (ADR-0029 §1).
    pub fn switch_account(&mut self, plugin: &str, from: Option<String>, to: &str) {
        self.inner.switch_account(plugin, from.as_deref(), to);
    }

    /// Forgets the lists `plugin` kept for `account`, which was signed out.
    pub fn forget_account(&mut self, plugin: &str, account: &str) {
        self.inner.forget_account(plugin, account);
    }

    pub fn begin(&mut self, plugin: &str, part_name: &str) -> Result<(), JsError> {
        self.inner.begin(plugin, part(part_name)?);
        Ok(())
    }

    /// The first page of a list of likes (`ItemPage`, checked).
    pub fn likes(&mut self, plugin: &str, part_name: &str, page: &str, now_ms: f64) -> Result<(), JsError> {
        let page: ItemPage = parse(page, "page")?;
        self.inner.likes(plugin, part(part_name)?, page, now_ms as i64);
        Ok(())
    }

    /// The first page of playlists (`PlaylistPage`, checked).
    pub fn playlists(&mut self, plugin: &str, page: &str, now_ms: f64) -> Result<(), JsError> {
        let page: jf_plugin_model::PlaylistPage = parse(page, "playlists")?;
        self.inner.playlists(plugin, page, now_ms as i64);
        Ok(())
    }

    /// The source does not keep this list.
    pub fn unsupported(&mut self, plugin: &str, part_name: &str) -> Result<(), JsError> {
        self.inner.unsupported(plugin, part(part_name)?);
        Ok(())
    }

    /// A refresh failed, with why (the cached entries stay).
    pub fn fail(&mut self, plugin: &str, part_name: &str, reason: &str) -> Result<(), JsError> {
        self.inner.fail(plugin, part(part_name)?, reason);
        Ok(())
    }

    /// The cursor for more of a list, or `undefined`.
    pub fn next(&self, plugin: &str, part_name: &str) -> Option<String> {
        self.inner.next(plugin, part(part_name).ok()?)
    }

    /// More of a list of likes.
    pub fn more_likes(&mut self, plugin: &str, part_name: &str, page: &str) -> Result<(), JsError> {
        let page: ItemPage = parse(page, "page")?;
        self.inner.more_likes(plugin, part(part_name)?, page);
        Ok(())
    }

    /// More playlists.
    pub fn more_playlists(&mut self, plugin: &str, page: &str) -> Result<(), JsError> {
        let page: jf_plugin_model::PlaylistPage = parse(page, "playlists")?;
        self.inner.more_playlists(plugin, page);
        Ok(())
    }

    /// Every covered source with its lists (`source_library::SourceLibrary` list).
    pub fn sources(&self) -> String {
        json(&self.inner.sources())
    }
}

/// The name the browser saves a downloaded song (`Item`) of the source named `source` as, with the
/// file's extension (`container`), by the default File Names template.
#[wasm_bindgen]
pub fn download_name(item: &str, source: &str, container: &str) -> Result<String, JsError> {
    let item: Item = parse(item, "item")?;
    Ok(download::browser_name(
        &item,
        source,
        container,
        jf_plugin_model::filenames::DEFAULT_TEMPLATE,
    ))
}

/// The File Names template when the person has not chosen one (Use Default).
#[wasm_bindgen]
pub fn download_default_template() -> String {
    jf_plugin_model::filenames::DEFAULT_TEMPLATE.to_owned()
}

/// File Names as the name picker shows it (ADR-0034 §1): `{parts, issues, valid, preview}`.
#[wasm_bindgen]
pub fn download_template(template: &str) -> String {
    json(&jf_plugin_model::filenames::template::show(template))
}

/// `template` with one part added at the end, removed or moved (a `TemplateEdit` as JSON: `{"kind":
/// "add", "part": …}`, `{"kind": "remove", "index"}`, `{"kind": "move", "from", "to"}`).
#[wasm_bindgen]
pub fn edit_download_template(template: &str, edit: &str) -> Result<String, JsError> {
    let edit: jf_plugin_model::filenames::template::Edit = parse(edit, "edit")?;
    Ok(jf_plugin_model::filenames::template::edit(template, &edit))
}

/// How a song (`Item`) of the source named `source`, a file of `container`, is saved with the
/// settings' `downloads` (`WebDownloadSettings` as JSON): into a chosen folder (`folder`) or
/// through the browser (`download::DownloadPlan`).
#[wasm_bindgen]
pub fn download_plan(
    item: &str,
    source: &str,
    container: &str,
    settings: &str,
    folder: bool,
) -> Result<String, JsError> {
    let item: Item = parse(item, "item")?;
    let settings: settings::WebDownloadSettings = parse(settings, "download settings")?;
    Ok(json(&download::plan(&item, source, container, &settings, folder)))
}

/// The first of "Title.flac", "Title (2).flac", … not among `taken` (a JSON list of the folder's
/// names, compared without case).
#[wasm_bindgen]
pub fn unique_download_name(stem: &str, extension: &str, taken: &str) -> Result<String, JsError> {
    let taken: Vec<String> = parse(taken, "names")?;
    Ok(download::unique_name(stem, extension, &taken))
}

/// The cover file's name for the song saved as `song_file`: `place` is `album_folder` or
/// `beside_song`, `head` the picture's first bytes. Nothing when they are no picture the library
/// reads (JPEG, PNG, WebP or GIF).
#[wasm_bindgen]
pub fn cover_file_name(place: &str, song_file: &str, head: &[u8]) -> Result<Option<String>, JsError> {
    let place: download::Place = serde_json::from_value(serde_json::Value::String(place.to_owned()))
        .map_err(|e| error(e.to_string()))?;
    Ok(download::cover_name(place, song_file, head))
}

/// A file named after the song file `song_file` with another extension ("03 Lanterns.lrc").
#[wasm_bindgen]
pub fn beside_song(song_file: &str, extension: &str) -> String {
    jf_plugin_model::filenames::beside_song(song_file, extension)
}

/// Whether a file's name is a folder's cover the library reads (`cover.jpg`, `Folder.png`, …).
#[wasm_bindgen]
pub fn is_folder_art(name: &str) -> bool {
    jf_plugin_model::filenames::is_folder_art(name)
}

/// The text of lyrics a source gave (`Lyrics` as the page has them) for tags and `.lrc` files:
/// `{text, synced}`; only synced lyrics make an `.lrc`.
#[wasm_bindgen]
pub fn download_lyrics(lyrics: &str) -> Result<String, JsError> {
    let lyrics: download::GivenLyrics = parse(lyrics, "lyrics")?;
    Ok(json(&download::lyrics_text(&lyrics)))
}

/// Import Playlist…: reads an M3U or M3U8 file against the library songs' paths (a JSON list of
/// `<folder name>/<path in it>`): `{"found": [path…], "lines": n}` (`m3u::Imported`).
#[wasm_bindgen]
pub fn m3u_import(bytes: &[u8], songs: &str) -> Result<String, JsError> {
    let songs: Vec<String> = parse(songs, "songs")?;
    Ok(json(&m3u::import(bytes, &songs).map_err(error)?))
}

/// Export Playlist…: the M3U8 text for library songs (`m3u::ExportSong` list).
#[wasm_bindgen]
pub fn m3u_export(songs: &str) -> Result<String, JsError> {
    let songs: Vec<m3u::ExportSong> = parse(songs, "songs")?;
    Ok(m3u::write(&songs))
}

/// The file name an exported playlist named `name` is saved as ("Road Songs.m3u8"), safe on
/// every platform.
#[wasm_bindgen]
pub fn m3u_file_name(name: &str) -> String {
    jf_plugin_model::filenames::file_name(name, "m3u8")
}

// ---- CSV playlists (ADR-0031 §1) ----------------------------------------------------------------

/// The CSV import's bounds: `{"rows_at_once", "row_ms", "search_ms", "results"}`.
#[wasm_bindgen]
pub fn csv_limits() -> String {
    json(&serde_json::json!({
        "rows_at_once": playlist_csv::ROWS_AT_ONCE,
        "row_ms": playlist_csv::ROW_MS,
        "search_ms": playlist_csv::SEARCH_MS,
        "results": playlist_csv::RESULTS,
    }))
}

/// Import Playlist… (CSV): the file's rows, each found by its link or in `library`, and the
/// rows left to search (`playlist_csv::Import`). `sources`: the ready sources that play here, in
/// order (`playlist_csv::ImportSource` list: plugin, name, links, searches).
#[wasm_bindgen]
pub fn csv_import(bytes: &[u8], library: &Library, sources: &str) -> Result<String, JsError> {
    let sources: Vec<playlist_csv::ImportSource> = parse(sources, "sources")?;
    Ok(json(
        &playlist_csv::import(bytes, &library.0.borrow(), &sources).map_err(error)?,
    ))
}

/// The song a searched row takes (`playlist_csv::Found`, or `null`): `song` is the row
/// (`CsvSong`), `answers` each source's songs (`[[plugin, [Item…]]…]`).
#[wasm_bindgen]
pub fn csv_pick(song: &str, sources: &str, answers: &str) -> Result<String, JsError> {
    let song: jf_session::playlist_csv::CsvSong = parse(song, "song")?;
    let sources: Vec<playlist_csv::ImportSource> = parse(sources, "sources")?;
    let answers: Vec<(String, Vec<jf_plugin_model::Item>)> = parse(answers, "answers")?;
    Ok(json(&playlist_csv::pick(&song, &sources, &answers)))
}

/// Export Playlist… (CSV): the file for `songs` (`CsvSong` list).
#[wasm_bindgen]
pub fn csv_export(songs: &str) -> Result<Vec<u8>, JsError> {
    let songs: Vec<jf_session::playlist_csv::CsvSong> = parse(songs, "songs")?;
    Ok(playlist_csv::export(&songs))
}

/// The file name an exported playlist named `name` is saved as ("Road Songs.csv").
#[wasm_bindgen]
pub fn csv_file_name(name: &str) -> String {
    playlist_csv::file_name(name)
}

// ---- For You (ADR-0031 §2) -----------------------------------------------------------------------

// ---- Radio (ADR-0035) -------------------------------------------------------------------------

/// Radio's station in the page (`radio::WebRadio`), by the core's rules.
#[wasm_bindgen]
#[derive(Debug)]
pub struct RadioStation {
    inner: radio::WebRadio,
}

#[wasm_bindgen]
impl RadioStation {
    /// A new station, its picks following from the seed `high << 32 | low` (the page draws it).
    #[wasm_bindgen(constructor)]
    pub fn new(high: u32, low: u32) -> RadioStation {
        RadioStation {
            inner: radio::WebRadio::new((u64::from(high) << 32) | u64::from(low)),
        }
    }

    /// A station the page kept ([`RadioStation::state`]).
    pub fn restore(state: &str) -> Result<RadioStation, JsError> {
        Ok(RadioStation {
            inner: parse(state, "Radio's station")?,
        })
    }

    /// What the page keeps while Radio is on.
    pub fn state(&self) -> String {
        json(&self.inner)
    }

    /// The first song (`jf_radio::Song`), from the seeds ([`radio_seeds`]) and the moment
    /// (`jf_radio::Context`); fails with what Radio says when there is none.
    pub fn start(&mut self, seeds: &str, ctx: &str) -> Result<String, JsError> {
        let seeds: Vec<jf_radio::Song> = parse(seeds, "seeds")?;
        let ctx: jf_radio::Context = parse(ctx, "context")?;
        self.inner.start(&seeds, &ctx).map(|s| json(&s)).map_err(error)
    }

    /// Plans a refill of `need` songs ([`radio_refill`]): answers the library's asks at once and
    /// lists the sources' (`radio::Ask` list: `seed`, `plugin`, `item`, `count`), which the page
    /// asks its plugins' `similar` for, then calls [`RadioStation::pick`].
    pub fn plan(&mut self, seeds: &str, need: u32, ctx: &str, library: &Library) -> Result<String, JsError> {
        let seeds: Vec<jf_radio::Song> = parse(seeds, "seeds")?;
        let ctx: jf_radio::Context = parse(ctx, "context")?;
        Ok(json(&self.inner.asks(
            seeds,
            need as usize,
            &ctx,
            &library.0.borrow(),
        )))
    }

    /// The refill's songs (`jf_radio::Song` list) from the sources' answers (`radio::Asked`
    /// list), to queue at the end.
    pub fn pick(&mut self, asked: &str, ctx: &str) -> Result<String, JsError> {
        let asked: Vec<radio::Asked> = parse(asked, "answers")?;
        let ctx: jf_radio::Context = parse(ctx, "context")?;
        Ok(json(&self.inner.pick(asked, &ctx)))
    }

    /// A song (`jf_radio::Song`) started playing while Radio is on.
    pub fn played(&mut self, song: &str) -> Result<(), JsError> {
        let song: jf_radio::Song = parse(song, "song")?;
        self.inner.played(&song);
        Ok(())
    }

    /// One of Radio's songs from `source` would not start: the source rests.
    pub fn failed(&mut self, source: &str, now_ms: f64) {
        self.inner.failed(source, now_ms as i64);
    }

    /// Whether `source` rests now.
    pub fn resting(&self, source: &str, now_ms: f64) -> bool {
        self.inner.station().resting(source, now_ms as i64)
    }
}

/// Radio's seeds (`jf_radio::Song` list): the favourites, then the liked songs of the sources
/// (`radio::SourceRules` list, in the page's order) whose songs may join Radio.
#[wasm_bindgen]
pub fn radio_seeds(
    collections: &Collections,
    library: &Library,
    lists: &SourceLibraries,
    sources: &str,
) -> Result<String, JsError> {
    let sources: Vec<radio::SourceRules> = parse(sources, "sources")?;
    Ok(json(&radio::seeds(
        &collections.inner,
        &library.0.borrow(),
        &lists.inner,
        &sources,
    )))
}

/// What the page queues for Radio's songs (`jf_radio::Song` list): a `NewEntry` list, in order.
#[wasm_bindgen]
pub fn radio_entries(songs: &str) -> Result<String, JsError> {
    let songs: Vec<jf_radio::Song> = parse(songs, "songs")?;
    Ok(json(&songs.iter().filter_map(radio::entry).collect::<Vec<_>>()))
}

/// How many songs a refill adds with `ahead` songs queued after the one playing; none while a
/// refill runs or after one that found nothing (`quiet`, until the next song starts).
#[wasm_bindgen]
pub fn radio_refill(ahead: u32, running: bool, quiet: bool) -> u32 {
    jf_radio::refill(ahead as usize, running, quiet) as u32
}

/// For You's bounds: `{"source_items", "stale_ms", "call_ms", "plays", "shelf_items"}`.
#[wasm_bindgen]
pub fn for_you_limits() -> String {
    json(&serde_json::json!({
        "source_items": for_you::SOURCE_ITEMS,
        "stale_ms": for_you::STALE_MS,
        "call_ms": for_you::CALL_MS,
        "plays": for_you::PLAYS,
        "shelf_items": for_you::SHELF_ITEMS,
    }))
}

/// The artists Because You Played tries, from the latest plays (`for_you::Seed` list); the page
/// asks `catalog.browse` on each seed's `page` artist, then calls [`for_you_because`].
#[wasm_bindgen]
pub fn for_you_seeds(collections: &Collections) -> String {
    json(&for_you::seeds(
        &collections.inner.recently_played(for_you::PLAYS),
    ))
}

/// The Because You Played shelves (`for_you::Shelf` list) for `seeds`, with the artist pages the
/// page asked for (`pages`: `[[seed index, [Item…]]…]`).
#[wasm_bindgen]
pub fn for_you_because(seeds: &str, library: &mut Library, pages: &str) -> Result<String, JsError> {
    let seeds: Vec<for_you::Seed> = parse(seeds, "seeds")?;
    let pages: Vec<(usize, Vec<jf_plugin_model::Item>)> = parse(pages, "pages")?;
    let pages = pages.into_iter().collect();
    Ok(json(&for_you::because(
        &seeds,
        &mut library.0.borrow_mut(),
        &pages,
    )))
}

/// For You's state, kept by the page.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct ForYou {
    inner: for_you::ForYou,
}

#[wasm_bindgen]
impl ForYou {
    /// The page kept as `cache`, or an empty one.
    #[wasm_bindgen(constructor)]
    pub fn new(cache: Option<String>) -> ForYou {
        ForYou {
            inner: cache
                .as_deref()
                .map(for_you::ForYou::from_cache)
                .unwrap_or_default(),
        }
    }

    /// What to store.
    pub fn cache(&self) -> String {
        self.inner.cache()
    }

    /// What to ask now (`for_you::Start`): `plugin` for Try Again; `covered` the ready sources
    /// that recommend (`for_you::Covered` list); `newest_play_ms` the latest play's time.
    pub fn refresh(
        &mut self,
        plugin: Option<String>,
        covered: &str,
        newest_play_ms: Option<f64>,
        now_ms: f64,
    ) -> Result<String, JsError> {
        let covered: Vec<for_you::Covered> = parse(covered, "covered")?;
        let start = self.inner.refresh(
            plugin.as_deref(),
            &covered,
            newest_play_ms.map(|ms| ms as i64),
            now_ms as i64,
        );
        Ok(json(&start))
    }

    /// What the page's Refresh asks now (ADR-0044): every source's shelf and Because You Played,
    /// however new (`for_you::Start`), except what is loading already.
    pub fn refresh_everything(&mut self, covered: &str, now_ms: f64) -> Result<String, JsError> {
        let covered: Vec<for_you::Covered> = parse(covered, "covered")?;
        Ok(json(&self.inner.refresh_everything(&covered, now_ms as i64)))
    }

    /// Something is loading: a source's shelf, or Because You Played.
    pub fn busy(&self) -> bool {
        self.inner.busy()
    }

    /// A source's recommendations (`items`: `Item` list), or why there are none (`error`), asked
    /// for `account`; `active` is its account now.
    pub fn on_source(
        &mut self,
        plugin: &str,
        account: Option<String>,
        items: Option<String>,
        error: Option<String>,
        active: Option<String>,
        now_ms: f64,
    ) -> Result<(), JsError> {
        let result = match (items, error) {
            (Some(items), _) => Ok(parse(&items, "items")?),
            (None, error) => Err(error.unwrap_or_default()),
        };
        self.inner
            .on_source(plugin, account, result, active.as_deref(), now_ms as i64);
        Ok(())
    }

    /// A source's `recommendations.for-user` answered `unsupported` for `account` (`active`: its
    /// account now): it has no shelf, and is not asked again until its plugin's version changes.
    pub fn on_unsupported(&mut self, plugin: &str, account: Option<String>, active: Option<String>) {
        self.inner.on_unsupported(plugin, account, active.as_deref());
    }

    /// Because You Played was made (`shelves`: from [`for_you_because`]), from plays up to
    /// `from_ms`.
    pub fn on_because(&mut self, shelves: &str, from_ms: Option<f64>, now_ms: f64) -> Result<(), JsError> {
        let shelves: Vec<for_you::Shelf> = parse(shelves, "shelves")?;
        self.inner
            .on_because(shelves, from_ms.map(|ms| ms as i64), now_ms as i64);
        Ok(())
    }

    /// A signed-out account's shelf goes.
    pub fn forget(&mut self, plugin: &str, account: Option<String>) {
        self.inner.forget(plugin, account.as_deref());
    }

    /// The page (`for_you::View`) for the sources covered now.
    pub fn view(&self, covered: &str) -> Result<String, JsError> {
        let covered: Vec<for_you::Covered> = parse(covered, "covered")?;
        Ok(json(&self.inner.view(&covered)))
    }
}

// ---- search ------------------------------------------------------------------------------------

/// What to ask each source: `{"kinds": [ItemKind…], "limit", "library_limit"}`.
#[wasm_bindgen]
pub fn search_plan() -> String {
    json(&search::plan())
}

/// One query's results by source (ADR-0024 §4; `search`).
#[wasm_bindgen]
#[derive(Debug)]
pub struct SearchResults {
    inner: search::Search,
}

#[wasm_bindgen]
impl SearchResults {
    /// A search with the library's answer (an `Item` list: its songs, albums and artists).
    #[wasm_bindgen(constructor)]
    pub fn new(library: &str) -> Result<SearchResults, JsError> {
        Ok(SearchResults {
            inner: search::Search::new(parse(library, "library")?),
        })
    }

    /// A source is being asked.
    pub fn asking(&mut self, source: &str, name: &str) {
        self.inner.asking(source, name);
    }

    /// A source's answer: its content policy (`ContentPolicy`) and `[[ItemKind, ItemPage], …]`.
    pub fn answer(&mut self, source: &str, policy: &str, pages: &str) -> Result<(), JsError> {
        let policy: ContentPolicy = parse(policy, "content policy")?;
        let pages: Vec<(ItemKind, ItemPage)> = parse(pages, "pages")?;
        self.inner.answer(source, &policy, pages);
        Ok(())
    }

    /// The kinds a source answered so far (as for `answer`), while it is
    /// still asked for the others: shown at once; `answer` ends it.
    pub fn partial(&mut self, source: &str, policy: &str, pages: &str) -> Result<(), JsError> {
        let policy: ContentPolicy = parse(policy, "content policy")?;
        let pages: Vec<(ItemKind, ItemPage)> = parse(pages, "pages")?;
        self.inner.partial(source, &policy, pages);
        Ok(())
    }

    /// A source failed or ran out of time.
    pub fn fail(&mut self, source: &str, error: &str) {
        self.inner.fail(source, error);
    }

    /// The cursor for Show More of a source's kind (`"Track"`, `"Album"`, …), or `undefined`.
    pub fn cursor(&self, source: &str, kind: &str) -> Option<String> {
        let kind: ItemKind = serde_json::from_value(Value::String(kind.to_owned())).ok()?;
        self.inner.cursor(source, kind)
    }

    /// Show More: the next page (`ItemPage`) of a source's kind.
    pub fn more(&mut self, source: &str, kind: &str, page: &str) -> Result<(), JsError> {
        let kind: ItemKind = parse(&format!("\"{kind}\""), "kind")?;
        let page: ItemPage = parse(page, "page")?;
        self.inner.more(source, kind, page);
        Ok(())
    }

    /// The All and Library tabs and the list of tabs (`search::View`).
    pub fn view(&self) -> String {
        json(&self.inner.view())
    }

    /// A source's tab (`search::Tab`), or `null`.
    pub fn tab(&self, source: &str) -> String {
        json(&self.inner.tab(source))
    }
}

/// Unified search sections for `[[source, [Item…]], …]` (`SectionRow` lists).
#[wasm_bindgen]
pub fn search_sections(answers: &str) -> Result<String, JsError> {
    let answers: Vec<(String, Vec<Item>)> = parse(answers, "answers")?;
    Ok(json(&sources::sections(&answers)))
}

/// One installed source: checks its answers and parses its lyrics.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Source {
    inner: sources::Source,
}

#[wasm_bindgen]
impl Source {
    /// The source for its allow rules (`AllowRule` list), settings, content
    /// policy and the manifest's link templates (`Links`, API 1.1; left out
    /// or `null` for none).
    #[wasm_bindgen(constructor)]
    pub fn new(
        id: &str,
        name: &str,
        rules: &str,
        settings: &str,
        policy: &str,
        links: Option<String>,
    ) -> Result<Source, JsError> {
        let rules: Vec<AllowRule> = parse(rules, "allow rules")?;
        let settings: Value = parse(settings, "settings")?;
        let policy: ContentPolicy = parse(policy, "content policy")?;
        let links: Links = match links {
            Some(text) => parse::<Option<Links>>(&text, "links")?.unwrap_or_default(),
            None => Links::default(),
        };
        Ok(Source {
            inner: sources::Source::new(id, name, &rules, &settings, policy).with_links(links),
        })
    }

    /// From now on what this source and the host say comes in `language`, a BCP 47 tag, where there are words
    /// for it (plugin API 1.8): why a song does not play, [`Source::say`], and the steps of a sign-in
    /// ([`SignIn::speak`]). `messages` is the package's (`PackageInfo.messages`).
    pub fn speak(&mut self, messages: &str, language: &str) -> Result<(), JsError> {
        self.inner.voice = sources::voice(&parse(messages, "messages")?, language);
        Ok(())
    }

    /// What the source or the host said, in the person's language, or as it is: for the text of an error,
    /// which stays English so that it can be told from others.
    pub fn say(&self, text: &str) -> String {
        self.inner.voice.say(text)
    }

    /// Whether the allowlist covers `url`.
    pub fn allows(&self, url: &str) -> bool {
        self.inner.allows(url)
    }

    /// The `https` link that opens an item of this source in its service (`kind` is `"Track"`,
    /// `"Album"`, `"Artist"`, `"Playlist"` or `"Folder"`), filled in from the manifest's
    /// templates, or `undefined` (Open in {Service}, docs/ui.md).
    pub fn link(&self, kind: &str, id: &str) -> Option<String> {
        let kind: ItemKind = serde_json::from_value(Value::String(kind.to_owned())).ok()?;
        self.inner.link(kind, id)
    }

    /// An `ItemPage` answer, checked and cut to `limit`.
    pub fn check_page(&self, page: &str, limit: u32) -> Result<String, JsError> {
        let page: ItemPage = parse(page, "page")?;
        Ok(json(&self.inner.check_page(page, limit)))
    }

    /// A `StreamInfo` answer, checked.
    pub fn check_stream(&self, info: &str) -> Result<String, JsError> {
        let info: StreamInfo = parse(info, "stream")?;
        Ok(json(&self.inner.check_stream(info).map_err(error)?))
    }

    /// An `ImageRef` answer, checked.
    pub fn check_artwork(&self, image: &str) -> Result<String, JsError> {
        let image: ImageRef = parse(image, "image")?;
        Ok(json(&self.inner.check_artwork(image).map_err(error)?))
    }

    /// A page of the person's likes of `kind` (`"Track"`, `"Album"` or `"Artist"`; API 1.3), checked.
    pub fn check_likes(&self, page: &str, kind: &str, limit: u32) -> Result<String, JsError> {
        let page: ItemPage = parse(page, "page")?;
        let kind: ItemKind = parse(&format!("\"{kind}\""), "kind")?;
        Ok(json(&self.inner.check_likes(page, kind, limit)))
    }

    /// Songs like `seed` (`Item` list, API 1.5 `similar`), checked: playable tracks other than
    /// the seed, each once, at most `count` (1–50).
    pub fn check_similar(&self, items: &str, seed: &str, count: u32) -> Result<String, JsError> {
        let items: Vec<Item> = parse(items, "songs")?;
        Ok(json(&self.inner.check_similar(items, seed, count)))
    }

    /// The count `similar` is asked for: 1–50.
    pub fn similar_count(count: u32) -> u32 {
        jf_plugin_model::sanitize::similar_count(count)
    }

    /// A page of the person's playlists (`PlaylistPage`, API 1.3), checked.
    pub fn check_playlists(&self, page: &str, limit: u32) -> Result<String, JsError> {
        let page: jf_plugin_model::PlaylistPage = parse(page, "playlists")?;
        Ok(json(&self.inner.check_playlists(page, limit)))
    }

    /// Where to fetch a download (`DownloadInfo`, API 1.3), checked.
    pub fn check_download(&self, info: &str) -> Result<String, JsError> {
        let info: jf_plugin_model::DownloadInfo = parse(info, "download")?;
        Ok(json(&self.inner.check_download(info).map_err(error)?))
    }

    /// A Discover answer (`Shelf` list), checked (API 1.2).
    pub fn check_shelves(&self, shelves: &str) -> Result<String, JsError> {
        let shelves: Vec<jf_plugin_model::Shelf> = parse(shelves, "shelves")?;
        Ok(json(&self.inner.check_shelves(shelves)))
    }

    /// A details answer (`ItemDetails`), checked (API 1.2).
    pub fn check_details(&self, details: &str) -> Result<String, JsError> {
        let details: jf_plugin_model::ItemDetails = parse(details, "details")?;
        Ok(json(&self.inner.check_details(details)))
    }

    /// A comments answer (`CommentPage`), checked (API 1.2).
    pub fn check_comments(&self, page: &str) -> Result<String, JsError> {
        let page: jf_plugin_model::CommentPage = parse(page, "comments")?;
        Ok(json(&self.inner.check_comments(page)))
    }

    /// A maker's plan (`MakerPlan`), checked: where audio goes must be on the allowlist.
    pub fn check_plan(&self, plan: &str) -> Result<String, JsError> {
        let plan: jf_plugin_model::MakerPlan = parse(plan, "plan")?;
        Ok(json(&self.inner.check_plan(plan).map_err(error)?))
    }

    /// Lyrics a maker made (`Made`), checked.
    pub fn check_made(&self, made: &str) -> Result<String, JsError> {
        let made: jf_plugin_model::Made = parse(made, "made")?;
        Ok(json(&self.inner.check_made(made).map_err(error)?))
    }

    /// A `LyricPayload` answer, parsed: `{doc, timeline, synced}`.
    pub fn lyrics(&self, payload: &str) -> Result<String, JsError> {
        let payload: LyricPayload = parse(payload, "lyrics")?;
        Ok(json(&self.inner.lyrics(payload).map_err(error)?))
    }
}

/// A sign-in flow; every method returns the next `FlowAction` as JSON.
#[wasm_bindgen]
#[derive(Debug)]
pub struct SignIn {
    inner: sources::SignIn,
}

#[wasm_bindgen]
impl SignIn {
    /// A flow of `kind` (`"Qr"`, `"PasswordExchange"`, …) for a source's
    /// allow rules and settings; `code_links` is the package's `code_link`
    /// (`[qr] code_link`, API 1.5).
    #[wasm_bindgen(constructor)]
    pub fn new(
        kind: &str,
        flow_id: &str,
        rules: &str,
        settings: &str,
        code_links: bool,
    ) -> Result<SignIn, JsError> {
        let kind: AuthKind = parse(&format!("\"{kind}\""), "sign-in kind")?;
        let rules: Vec<AllowRule> = parse(rules, "allow rules")?;
        let settings: Value = parse(settings, "settings")?;
        let allowlist = jf_plugin_model::allow::Allowlist::new(&rules, &settings);
        Ok(SignIn {
            inner: sources::SignIn::new(kind, flow_id.to_owned(), allowlist, code_links),
        })
    }

    /// Its steps come in the voice of `source` ([`Source::speak`]).
    pub fn speak(self, source: &Source) -> SignIn {
        SignIn {
            inner: self.inner.with_voice(source.inner.voice.clone()),
        }
    }

    pub fn start(&mut self) -> String {
        json(&self.inner.start())
    }

    /// The plugin's `FlowStep` (JSON), or `error` when there is none.
    pub fn reply(
        &mut self,
        step: Option<String>,
        error: Option<String>,
        now_ms: f64,
    ) -> Result<String, JsError> {
        let answer = match (step, error) {
            (Some(step), _) => Ok(parse::<FlowStep>(&step, "flow step")?),
            (None, Some(error)) => Err(error),
            (None, None) => Err("The plugin did not answer.".to_owned()),
        };
        Ok(json(&self.inner.reply(answer, now_ms as u64)))
    }

    pub fn wake(&mut self, now_ms: f64) -> String {
        json(&self.inner.wake(now_ms as u64))
    }

    /// The plugin's `code-link` answer: the page (or none), or `error` when
    /// the call failed.
    pub fn linked(&mut self, page: Option<String>, error: Option<String>, now_ms: f64) -> String {
        let answer = match error {
            Some(error) => Err(error),
            None => Ok(page),
        };
        json(&self.inner.linked(answer, now_ms as u64))
    }

    /// What the person typed (`FieldValue` list).
    pub fn submit(&mut self, fields: &str, now_ms: f64) -> Result<String, JsError> {
        let fields: Vec<FieldValue> = parse(fields, "fields")?;
        Ok(json(&self.inner.submit(fields, now_ms as u64)))
    }
}

// ---- lyrics, files, theme --------------------------------------------------------------------

/// Lyrics from a lyrics file: `{doc, timeline, synced}`.
#[wasm_bindgen]
pub fn lyrics_from_file(bytes: &[u8], name: &str) -> Result<String, JsError> {
    Ok(json(&lyrics::from_file(bytes, name).map_err(error)?))
}

/// Lyrics embedded in tags: `{doc, timeline, synced}`.
#[wasm_bindgen]
pub fn lyrics_from_tags(text: &str) -> Result<String, JsError> {
    Ok(json(&lyrics::from_tags(text).map_err(error)?))
}

/// The timeline of lyrics' `doc` in a song that ends at `end_ms` (none: not
/// known), which the pause after the last line needs.
#[wasm_bindgen]
pub fn lyric_timeline(doc: &str, end_ms: Option<u32>) -> Result<String, JsError> {
    let doc: jf_lyrics::LyricDoc = parse(doc, "doc")?;
    Ok(json(&lyrics::timeline_until(&doc, end_ms)))
}

/// Lyrics' `doc` with words estimated for its lines (Estimate the Words, ADR-0059 §4):
/// `{doc, timeline}`, or `null` when there is nothing to estimate. Show it only
/// for lyrics whose source allows synced ones.
#[wasm_bindgen]
pub fn estimated_lyrics(doc: &str, end_ms: Option<u32>) -> Result<String, JsError> {
    let doc: jf_lyrics::LyricDoc = parse(doc, "doc")?;
    Ok(json(&lyrics::estimated(&doc, end_ms)))
}

/// What Customize's stored settings had for the lyrics before v0.2.0 (ADR-0059
/// §2): `{lyrics_weight, lyrics_colour}`, `null` where nothing was chosen.
#[wasm_bindgen]
pub fn lyrics_from_customize(stored: &str) -> Result<String, JsError> {
    let stored: serde_json::Value = parse(stored, "settings")?;
    Ok(json(&settings::lyrics_from_customize(&stored)))
}

/// `audio`, `lyrics` or `other`.
#[wasm_bindgen]
pub fn classify_file(name: &str, mime: &str) -> String {
    json(&lyrics::classify(name, mime)).trim_matches('"').to_owned()
}

/// Pairs dragged-in files (`[[name, mime], …]`) with their lyrics files:
/// `[[audio index, lyrics index or null], …]`.
#[wasm_bindgen]
pub fn pair_sidecars(files: &str) -> Result<String, JsError> {
    let files: Vec<(String, String)> = parse(files, "files")?;
    Ok(json(&lyrics::pair_sidecars(&files)))
}

/// The themes of a fixed hue: `{hue, from_artwork, light, dark, fluid}` (artwork
/// themes come from `jf-web-media`; `fluid` is the Fluid backdrop's colours, ADR-0039).
#[wasm_bindgen]
pub fn theme_for_hue(hue: f32) -> String {
    #[derive(Serialize)]
    struct Themes {
        hue: f32,
        from_artwork: bool,
        light: jf_palette::Theme,
        dark: jf_palette::Theme,
        fluid: jf_palette::FluidPalette,
    }
    json(&Themes {
        hue,
        from_artwork: false,
        light: jf_palette::resolve_theme(hue, jf_palette::Appearance::Light),
        dark: jf_palette::resolve_theme(hue, jf_palette::Appearance::Dark),
        fluid: jf_palette::fluid_palette_for_hue(hue),
    })
}

/// The alpha of a glass grade whose token alpha is `alpha` at the
/// transparency setting (`jf_palette::glass_alpha`: 0 solid, 0.5 the
/// token's alpha, 1 half of it).
#[wasm_bindgen]
pub fn glass_alpha(alpha: f32, transparency: f32) -> f32 {
    jf_palette::glass_alpha(alpha, transparency)
}

/// A QR code as `{"path": <SVG path>, "size": <modules>}`, or `null`.
#[wasm_bindgen]
pub fn qr_svg(data: &str) -> String {
    #[derive(Serialize)]
    struct Qr {
        path: String,
        size: usize,
    }
    json(&qr::svg_path(data).map(|(path, size)| Qr { path, size }))
}

#[cfg(test)]
mod tests {
    use super::website_from;

    #[test]
    fn the_website_comes_from_the_build() {
        assert_eq!(
            website_from(Some("https://jellyfesh.example"), Some("o/r")).as_deref(),
            Some("https://jellyfesh.example/")
        );
        assert_eq!(
            website_from(None, Some("ZodiaCALs/jellyfesh")).as_deref(),
            Some("https://zodiacals.github.io/jellyfesh/")
        );
        assert_eq!(website_from(Some("  "), None), None);
        assert_eq!(
            website_from(Some("http://plain.example"), None),
            None,
            "https only"
        );
        assert_eq!(website_from(None, Some("no-slash")), None);
        assert_eq!(website_from(None, Some("a/b/c")), None);
    }
}
