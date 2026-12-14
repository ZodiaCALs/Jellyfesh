//! Radio (ADR-0035, ADR-0040) in the actor: seeds from the library's
//! favourites and the sources' liked songs, refills when the queue runs low,
//! the library's answers at once and the sources' (`similar`, and an album's
//! page for an artist's songs) on a `jf-radio` thread, and the end of Radio
//! when something else plays. The station's rules are `jf_radio`'s;
//! `crate::radio` keeps its state.

use std::sync::Arc;
use std::time::Duration;

use jf_library::PlaylistItem;
use jf_plugin_host::{CallError, Capability, Item, ItemKind, PageRequest, PluginError};
use jf_radio::{Answer, Context, Failure, Song, Want};
use jf_session::{RepeatMode, TrackRef};

use super::{Actor, Msg, unix_ms};
use crate::CoreError;
use crate::radio::{KEPT_KEY, On, RadioMsg};
use crate::sources::{self, Ctx};
use crate::types::{Event, Status};

/// Songs like a library song the library is asked for (each part).
const LIBRARY_LIKE: usize = 50;
/// Longest a refill waits for a source's call (its own limit is 10 s, and a
/// call may wait behind the plugin's other calls).
const SIMILAR_WAIT: Duration = Duration::from_secs(25);

/// What Radio says when it has nothing to start from.
pub(crate) const NO_SEEDS: &str = "Like a few songs, then start Radio.";
/// What Radio says offline when no liked song plays without the network.
pub(crate) const NOTHING_OFFLINE: &str = "You're offline, and none of your liked songs is on this device.";

/// A source Radio may play: ready, mixing (`jf_radio::source_mixes`),
/// whether it suggests songs (`similar`) and whether it lists an album's
/// songs for Radio (`jf_radio::source_browses`).
struct Mixing {
    plugin: String,
    suggests: bool,
    browses: bool,
}

impl Actor {
    /// The sources whose songs Radio may play, in the `Sources` order.
    fn radio_sources(&self) -> Vec<Mixing> {
        let Some(ctx) = self.sources.ctx() else {
            return Vec::new();
        };
        let community = ctx.host.allow_community();
        ctx.host
            .plugins()
            .into_iter()
            .filter(|p| {
                sources::ready(p, community)
                    && jf_radio::source_mixes(&p.content_policy, p.playback_mode, &p.capabilities)
            })
            .map(|p| Mixing {
                suggests: jf_radio::source_suggests(&p.capabilities),
                browses: jf_radio::source_browses(&p.capabilities),
                plugin: p.id,
            })
            .collect()
    }

    /// The station's seeds now: the library's favourites (songs whose file
    /// is gone and songs of sources Radio may not play left out), then each
    /// mixing source's liked songs as kept for its active account.
    pub(super) fn radio_seeds(&mut self) -> Vec<Song> {
        let mixing = self.radio_sources();
        let mixes = |plugin: &str| mixing.iter().any(|m| m.plugin == plugin);
        let favourites = match self.library.favorites(0, jf_radio::MAX_SEEDS) {
            Ok(rows) => rows,
            Err(e) => {
                tracing::warn!(error = %e, "Radio could not read the favourites");
                Vec::new()
            }
        };
        let mut liked = Vec::new();
        for row in favourites {
            let song = match (&row.item, &row.track) {
                (PlaylistItem::Source { .. }, _) => {
                    let TrackRef::Source(track) = crate::items::track_for(&row.item, None) else {
                        continue;
                    };
                    if !mixes(&track.plugin) {
                        continue;
                    }
                    Song {
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        local: self.shared.finished.has(&track.plugin, &track.id),
                        track: TrackRef::Source(track),
                    }
                }
                (_, Some(track)) => library_song(track),
                (PlaylistItem::File(path), None) if path.is_file() => Song {
                    track: TrackRef::File(path.clone()),
                    title: crate::items::file_title(path),
                    artist: None,
                    local: true,
                },
                _ => continue,
            };
            liked.push(song);
        }
        let mut sources = Vec::new();
        for source in &mixing {
            let items = self.source_lists.liked_songs(&source.plugin).unwrap_or_default();
            sources.push(
                items
                    .iter()
                    .filter(|i| i.kind == jf_plugin_host::ItemKind::Track && i.playable)
                    .map(|i| source_song(&source.plugin, i, &self.shared.finished))
                    .collect(),
            );
        }
        jf_radio::seeds(liked, sources)
    }

    /// What the station needs to know now.
    fn radio_ctx(&self) -> Context {
        let sources = self.radio_sources();
        let listed = |want: fn(&Mixing) -> bool| -> Vec<String> {
            sources
                .iter()
                .filter(|m| want(m))
                .map(|m| m.plugin.clone())
                .collect()
        };
        Context {
            now_ms: unix_ms(),
            online: self.network.online,
            suggest: listed(|m| m.suggests),
            browse: listed(|m| m.browses),
            explore: jf_radio::Explore::default(),
        }
    }

    /// `StartRadio`: the queue becomes a liked song, playing, and a refill
    /// starts at once.
    pub(super) fn start_radio(&mut self) -> Result<(), CoreError> {
        let seeds = self.radio_seeds();
        if seeds.is_empty() {
            return Err(CoreError::Other(NO_SEEDS.into()));
        }
        let mut station = self.radio.station();
        let ctx = self.radio_ctx();
        let Some(first) = station.start(&seeds, &ctx) else {
            return Err(CoreError::Other(NOTHING_OFFLINE.into()));
        };
        let added = {
            let mut q = self.shared.write_queue();
            q.set_shuffle(false);
            q.set_repeat(RepeatMode::Off);
            q.set_items(vec![first.track], Some(0))?
        };
        self.radio.on = Some(On {
            station,
            added,
            refilling: None,
            quiet: false,
        });
        self.resume_at = None;
        self.failures = 0;
        self.queue_changed();
        self.save_radio();
        self.radio_check();
        self.publish_radio();
        self.refresh_unloaded_likes();
        self.start_current()
    }

    /// `StopRadio`: the songs Radio queued after the one playing go.
    pub(super) fn stop_radio(&mut self) {
        let Some(on) = self.radio.on.take() else {
            return;
        };
        let upcoming = self.upcoming(&on.added, |_| true);
        self.remove_entries(&upcoming);
        self.save_radio();
        self.publish_radio();
    }

    /// Something else plays (or the queue was cleared, or a remote session
    /// started): Radio ends, and its songs stay where they are.
    pub(super) fn radio_off(&mut self) {
        if self.radio.on.take().is_some() {
            self.save_radio();
            self.publish_radio();
        }
    }

    /// The entries among `uids` still to play after the current one in
    /// playback order, that `keep` picks.
    fn upcoming(&self, uids: &[u64], keep: impl Fn(&TrackRef) -> bool) -> Vec<u64> {
        let q = self.shared.read_queue();
        let after = q.position().map_or(0, |p| p + 1);
        uids.iter()
            .copied()
            .filter(|uid| q.index_of(*uid).is_some_and(|i| i >= after))
            .filter(|uid| q.get(*uid).is_some_and(&keep))
            .collect()
    }

    fn remove_entries(&mut self, uids: &[u64]) {
        if uids.is_empty() {
            return;
        }
        {
            let mut q = self.shared.write_queue();
            for uid in uids {
                let _ = q.remove(*uid);
            }
        }
        self.queue_changed();
        self.rearm();
    }

    /// Starts a refill when Radio is on and the queue runs low: the
    /// library's answers at once, the sources' on a `jf-radio` thread.
    pub(super) fn radio_check(&mut self) {
        let Some(on) = self.radio.on.as_ref() else {
            return;
        };
        let ahead = {
            let q = self.shared.read_queue();
            match q.position() {
                Some(p) => q.len().saturating_sub(p + 1),
                None => q.len(),
            }
        };
        let need = jf_radio::refill(ahead, on.refilling.is_some(), on.quiet);
        if need == 0 {
            return;
        }
        let seeds = self.radio_seeds();
        let ctx = self.radio_ctx();
        let refill = self.radio.next_refill();
        let Some(on) = self.radio.on.as_mut() else {
            return;
        };
        let plan = on.station.plan(&seeds, need, &ctx);
        let mut answers = Vec::new();
        let mut asks: Vec<SourceAsk> = Vec::new();
        for ask in &plan.asks {
            let result = match (&ask.seed.track, ask.want) {
                (TrackRef::Library(id), Want::Like) => self.library.tracks_like(*id, LIBRARY_LIKE),
                (TrackRef::Library(id), Want::Artist) => self.library.tracks_of_artists(*id, LIBRARY_LIKE),
                (TrackRef::File(_), _) => match ask.seed.artist.as_deref() {
                    Some(artist) => self.library.tracks_by_artist(artist, LIBRARY_LIKE),
                    None => Ok(Vec::new()),
                },
                (TrackRef::Source(track), want) => {
                    let ctx = self.sources.ctx();
                    let item = match (want, ask.album()) {
                        // An artist's songs: the other songs of the song's album.
                        (Want::Artist, Some(album)) => match ctx {
                            Some(ctx) => ctx.item(&track.plugin, album, ItemKind::Album),
                            None => sources::bare_item(album, ItemKind::Album),
                        },
                        _ => match ctx {
                            Some(ctx) => ctx.track_item(track),
                            None => sources::track_item(track),
                        },
                    };
                    asks.push(SourceAsk {
                        plugin: track.plugin.clone(),
                        item,
                        seed: ask.seed.id(),
                        want,
                    });
                    continue;
                }
            };
            let songs = result
                .map(|tracks| tracks.iter().map(library_song).collect())
                .map_err(|e| Failure::Failed(e.to_string()));
            answers.push(Answer {
                seed: ask.seed.id(),
                want: ask.want,
                result: songs,
            });
        }
        let msg = RadioMsg {
            refill,
            plan,
            answers,
            seeds,
        };
        let ctx = self.sources.ctx();
        if asks.is_empty() || ctx.is_none() {
            on.refilling = Some(refill);
            self.on_radio(msg);
            return;
        }
        on.refilling = Some(refill);
        let tx = self.tx.clone();
        let finished = self.shared.finished.clone();
        let spawned = std::thread::Builder::new()
            .name("jf-radio".into())
            .spawn(move || {
                let mut msg = msg;
                if let Some(ctx) = ctx {
                    for ask in asks {
                        let result = match ask.want {
                            Want::Like => similar(&ctx, &ask.plugin, ask.item, &finished),
                            Want::Artist => album_songs(&ctx, &ask.plugin, ask.item, &finished),
                        };
                        msg.answers.push(Answer {
                            seed: ask.seed,
                            want: ask.want,
                            result,
                        });
                    }
                }
                let _ = tx.send(Msg::Radio(msg));
            });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "Radio could not ask the sources");
            if let Some(on) = self.radio.on.as_mut() {
                on.refilling = None;
                on.quiet = true;
            }
        }
        self.publish_radio();
    }

    /// A refill's answers: the station picks, the picks join the queue.
    pub(super) fn on_radio(&mut self, msg: RadioMsg) {
        let ctx = self.radio_ctx();
        let Some(on) = self.radio.on.as_mut() else {
            return;
        };
        if on.refilling != Some(msg.refill) {
            return; // a station since stopped or started
        }
        on.refilling = None;
        let picks: Vec<Song> = on
            .station
            .pick(msg.plan, msg.answers, &msg.seeds, &ctx)
            .into_iter()
            .map(|p| p.song)
            .collect();
        on.quiet = picks.is_empty();
        if !picks.is_empty() {
            let uids = self
                .shared
                .write_queue()
                .append(picks.into_iter().map(|s| s.track).collect());
            if let Some(on) = self.radio.on.as_mut() {
                on.added.extend(&uids);
            }
            self.queue_changed();
            if self.status == Status::Ended
                && let Some(first) = uids.first()
            {
                // The queue ran out while Radio was finding more: go on.
                if self.shared.write_queue().jump_to(*first).is_ok() {
                    self.queue_changed();
                    if let Err(e) = self.start_current() {
                        self.shared.emit(Event::Error {
                            message: e.to_string(),
                        });
                    }
                }
            } else {
                self.rearm();
            }
        }
        self.save_radio();
        self.publish_radio();
        if !picks_empty(self) {
            self.radio_check();
        }
    }

    /// A song started while Radio is on: it joins the station's window, its
    /// source's rest ends, and Radio refills when the queue runs low.
    pub(super) fn radio_played(&mut self, track: &TrackRef, title: &str, artist: Option<&str>) {
        let finished = self.shared.finished.clone();
        let live: Vec<u64> = {
            let q = self.shared.read_queue();
            match self.radio.on.as_ref() {
                Some(on) => on
                    .added
                    .iter()
                    .copied()
                    .filter(|uid| q.get(*uid).is_some())
                    .collect(),
                None => return,
            }
        };
        let Some(on) = self.radio.on.as_mut() else {
            return;
        };
        let song = Song {
            track: track.clone(),
            title: title.to_owned(),
            artist: artist.map(str::to_owned),
            local: match track {
                TrackRef::Source(t) => finished.has(&t.plugin, &t.id),
                TrackRef::Library(_) | TrackRef::File(_) => true,
            },
        };
        on.station.played(&song);
        if let Some(source) = song.source() {
            on.station.succeeded(source);
        }
        on.quiet = false;
        on.added = live;
        self.save_radio();
        self.radio_check();
    }

    /// A source song Radio queued would not start (its stream could not be
    /// had): its source rests, and Radio's other songs from it still to play
    /// go, so one broken server costs one error, not one per song.
    pub(super) fn radio_entry_failed(&mut self, uid: u64) {
        let plugin = {
            let Some(on) = self.radio.on.as_ref() else {
                return;
            };
            if !on.added.contains(&uid) {
                return;
            }
            match self.shared.read_queue().get(uid) {
                Some(TrackRef::Source(t)) => t.plugin.clone(),
                _ => return,
            }
        };
        let added = match self.radio.on.as_mut() {
            Some(on) => {
                on.station.failed(&plugin, unix_ms());
                on.quiet = false;
                on.added.clone()
            }
            None => return,
        };
        let current = self.shared.read_queue().current_uid();
        let finished = self.shared.finished.clone();
        let gone: Vec<u64> = self
            .upcoming(&added, |track| {
                matches!(track, TrackRef::Source(t) if t.plugin == plugin && !finished.has(&t.plugin, &t.id))
            })
            .into_iter()
            .filter(|u| Some(*u) != current)
            .collect();
        self.remove_entries(&gone);
        self.save_radio();
    }

    /// The network changed: offline, Radio's songs still to play that need
    /// the network go (local ones take their place); back online, Radio
    /// may ask its sources again.
    pub(super) fn radio_network(&mut self, online: bool) {
        let Some(on) = self.radio.on.as_mut() else {
            return;
        };
        on.quiet = false;
        if !online {
            let added = on.added.clone();
            let finished = self.shared.finished.clone();
            let current = self.shared.read_queue().current_uid();
            let gone: Vec<u64> = self
                .upcoming(
                    &added,
                    |track| matches!(track, TrackRef::Source(t) if !finished.has(&t.plugin, &t.id)),
                )
                .into_iter()
                .filter(|u| Some(*u) != current)
                .collect();
            self.remove_entries(&gone);
        }
        self.radio_check();
        self.publish_radio();
    }

    /// The queue played out: Radio ends, unless it is still finding songs
    /// (they start once they are in).
    pub(super) fn radio_queue_ended(&mut self) {
        if self.radio.on.as_ref().is_some_and(|on| on.refilling.is_none()) {
            self.radio_off();
        }
    }

    /// Loads the liked songs of mixing sources that were never loaded, so
    /// Radio (and its count of liked songs) has them.
    pub(super) fn refresh_unloaded_likes(&mut self) {
        for source in self.radio_sources() {
            let library = self
                .sources
                .ctx()
                .and_then(|ctx| ctx.host.plugin(&source.plugin))
                .is_some_and(|p| p.capabilities.contains(&Capability::Library));
            if library && self.source_lists.liked_songs(&source.plugin).is_none() {
                let _ = self.refresh_source_library(Some(&source.plugin));
            }
        }
    }

    pub(super) fn publish_radio(&mut self) {
        let seeds = self.radio_seeds().len();
        let snapshot = Arc::new(self.radio.snapshot(seeds));
        self.shared.update(|s| s.radio = snapshot.clone());
        self.shared.emit(Event::Radio(snapshot));
    }

    /// Keeps Radio with the session while it is on.
    pub(super) fn save_radio(&mut self) {
        if !self.config.persist_session {
            return;
        }
        let Some(store) = &self.store else {
            return;
        };
        let result = match self.radio.kept() {
            Some(kept) => store.set_setting(KEPT_KEY, &kept),
            None => store.remove_setting(KEPT_KEY),
        };
        if let Err(e) = result {
            tracing::warn!("could not keep Radio: {e}");
        }
    }
}

/// A source call a refill makes on the `jf-radio` thread.
struct SourceAsk {
    plugin: String,
    /// The seed song for `similar`, its album for an artist's songs.
    item: Item,
    /// The seed's id, to hand back with the answer.
    seed: String,
    want: Want,
}

/// Whether the last refill found nothing (Radio is quiet), or Radio is off.
fn picks_empty(actor: &Actor) -> bool {
    actor.radio.on.as_ref().is_none_or(|on| on.quiet)
}

/// A library track as one of Radio's songs.
fn library_song(track: &jf_library::Track) -> Song {
    Song {
        track: TrackRef::Library(track.id),
        title: track.title.clone(),
        artist: track.artist.clone(),
        local: true,
    }
}

/// A source's track as one of Radio's songs.
fn source_song(plugin: &str, item: &Item, finished: &crate::downloads::Finished) -> Song {
    Song {
        track: TrackRef::Source(sources::source_track(plugin, item)),
        title: item.title.clone(),
        artist: item.artist.clone(),
        local: finished.has(plugin, &item.id),
    }
}

/// A source's songs like `item`, through its `similar` export. Blocks on
/// the plugin.
fn similar(
    ctx: &Ctx,
    plugin: &str,
    item: Item,
    finished: &crate::downloads::Finished,
) -> Result<Vec<Song>, Failure> {
    let answer = ctx
        .host
        .similar(plugin, item, jf_radio::ASK)
        .recv_timeout(SIMILAR_WAIT)
        .unwrap_or(Err(CallError::Timeout));
    match answer {
        Ok(items) => {
            ctx.remember(plugin, &items);
            Ok(items.iter().map(|i| source_song(plugin, i, finished)).collect())
        }
        Err(CallError::Plugin(PluginError::Unsupported) | CallError::NotDeclared(_)) => {
            Err(Failure::Unsupported)
        }
        Err(e) => Err(Failure::Failed(e.to_string())),
    }
}

/// The songs of a source's album, for a liked song's artists' other songs
/// (ADR-0040): one page of the album through `browse` (as many songs as
/// `similar` is asked for), its playable songs. An album the source cannot
/// find has no songs; it does not make the source rest. Blocks on the
/// plugin.
fn album_songs(
    ctx: &Ctx,
    plugin: &str,
    album: Item,
    finished: &crate::downloads::Finished,
) -> Result<Vec<Song>, Failure> {
    let page = PageRequest {
        cursor: None,
        limit: jf_radio::ASK,
    };
    let answer = ctx
        .host
        .browse(plugin, Some(album), page)
        .recv_timeout(SIMILAR_WAIT)
        .unwrap_or(Err(CallError::Timeout));
    match answer {
        Ok(found) => {
            ctx.remember(plugin, &found.items);
            Ok(found
                .items
                .iter()
                .filter(|i| i.kind == ItemKind::Track && i.playable)
                .map(|i| source_song(plugin, i, finished))
                .collect())
        }
        Err(CallError::Plugin(PluginError::NotFound)) => Ok(Vec::new()),
        Err(CallError::Plugin(PluginError::Unsupported) | CallError::NotDeclared(_)) => {
            Err(Failure::Unsupported)
        }
        Err(e) => Err(Failure::Failed(e.to_string())),
    }
}
