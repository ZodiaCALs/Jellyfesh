//! Reading a source's long list for the queue, page after page (ADR-0044, ADR-0053).
//!
//! Play starts with the page that holds the chosen song, Shuffle with the whole list. When the
//! source is busy or out of reach, the same page is asked for again after a while
//! ([`jf_plugin_host::patience`]), and what came is not lost: a Shuffle plays the songs it has
//! instead of keeping the person waiting, and the rest joins the queue behind the music. Such a
//! list says so in the notice that shows how far it is (`CollectionLoadingUpdate::notice`). When
//! the patience ends, the actor keeps the [`Reading`] and goes on with it later.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jf_plugin_host::gather::{Gather, PAGE, SONGS};
use jf_plugin_host::patience::{EASE, Hold, Patience, SHUFFLE_WAITS};
use jf_plugin_host::{CallError, Cancel, Item, ItemKind as HostKind, ItemPage, PageRequest, PluginHost};

use super::{CALL_WAIT, Ctx, SourcesMsg, Then, wait};
use crate::CoreError;
use crate::types::{CollectionLoadingUpdate, CommandId, Event, ListNotice};

/// The songs a list gives the queue at most when it plays from its first page, and the albums of
/// an artist that are looked into.
const PLAYED: usize = 10_000;
pub(super) const ALBUMS: usize = 50;
/// Longest a page of the rest may take: it waits behind the calls someone waits for.
const LATER_WAIT: Duration = Duration::from_secs(90);

/// What a collection's pages come from: a container's `browse`, or the source's liked songs
/// (`library.likes` of songs).
#[derive(Debug, Clone)]
pub(super) enum Pages {
    Browse(Box<Item>),
    LikedSongs,
}

impl Pages {
    /// One page, its items remembered; of liked songs, the songs only.
    pub(super) fn page(
        &self,
        ctx: &Ctx,
        host: &PluginHost,
        plugin: &str,
        request: PageRequest,
        longest: Duration,
    ) -> Result<ItemPage, CallError> {
        let reply = match self {
            Pages::Browse(node) => host.browse(plugin, Some((**node).clone()), request),
            Pages::LikedSongs => host.library_likes(plugin, HostKind::Track, request),
        };
        let mut page = wait(&reply, longest).inspect_err(|e| ctx.note(e))?;
        if matches!(self, Pages::LikedSongs) {
            page.items.retain(|i| i.kind == HostKind::Track);
        }
        ctx.remember(plugin, &page.items);
        Ok(page)
    }
}

/// What stops a list being read, and whether the apps show that it loads. The actor and the
/// thread that reads share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Loading {
    pub(crate) cancel: Cancel,
    shown: Arc<AtomicBool>,
}

impl Loading {
    /// Whether the apps show that this list loads: they want to hear that it is over.
    pub(crate) fn is_shown(&self) -> bool {
        self.shown.load(Ordering::SeqCst)
    }
}

/// A list being read: where it is, so that it goes on from there after a wait, or later.
#[derive(Debug, Clone)]
pub(crate) struct Reading {
    plugin: String,
    /// What is left to read: the list, or an artist's albums. The first one is being read.
    lists: VecDeque<Pages>,
    /// The cursor of its next page.
    cursor: Option<String>,
    gather: Gather,
    /// The list held albums and no songs: these are the albums.
    albums: bool,
}

impl Reading {
    /// The source it comes from.
    pub(super) fn plugin(&self) -> &str {
        &self.plugin
    }

    fn new(plugin: String, pages: Pages, most: usize) -> Reading {
        Reading {
            plugin,
            lists: VecDeque::from([pages]),
            cursor: None,
            gather: Gather::up_to(most),
            albums: false,
        }
    }

    /// Asks for the next page. `true` when more of the list is left; after an error, asking again
    /// asks for the same page.
    fn read(&mut self, ctx: &Ctx, host: &PluginHost, longest: Duration) -> Result<bool, CallError> {
        let Some(pages) = self.lists.front() else {
            return Ok(false);
        };
        self.gather.asking(self.cursor.as_deref());
        let request = PageRequest {
            cursor: self.cursor.clone(),
            limit: PAGE,
        };
        let page = pages.page(ctx, host, &self.plugin, request, longest)?;
        self.cursor = self.gather.add(page);
        if self.cursor.is_some() {
            return Ok(true);
        }
        let browsed = matches!(self.lists.pop_front(), Some(Pages::Browse(_)));
        self.gather.next_list();
        if browsed && !self.albums && self.gather.songs() == 0 {
            self.look_into_albums();
        }
        if self.gather.full() && !self.lists.is_empty() {
            self.gather.more_left();
            self.lists.clear();
        }
        Ok(!self.lists.is_empty())
    }

    /// Albums and no songs (an artist): each album's songs, album by album.
    fn look_into_albums(&mut self) {
        let albums: Vec<Item> = self
            .gather
            .items()
            .iter()
            .filter(|i| i.kind == HostKind::Album)
            .cloned()
            .collect();
        if albums.is_empty() {
            return;
        }
        self.albums = true;
        self.gather = Gather::up_to(self.gather.most());
        if albums.len() > ALBUMS {
            self.gather.more_left();
        }
        self.lists = albums
            .into_iter()
            .take(ALBUMS)
            .map(|album| Pages::Browse(Box::new(album)))
            .collect();
    }

    /// The items that came since they were last taken; of albums, the songs only.
    fn take(&mut self) -> Vec<Item> {
        let mut items = self.gather.take_items();
        if self.albums {
            items.retain(|i| i.kind == HostKind::Track);
        }
        items
    }

    /// Whether the listing's entry `start`, or one after it, came and can play.
    fn holds(&self, start: usize) -> bool {
        let songs = self.gather.items().iter();
        songs
            .filter(|i| !self.albums || i.kind == HostKind::Track)
            .skip(start)
            .any(|i| i.kind == HostKind::Track && i.playable)
    }
}

/// Reads one list, on a thread of its own.
struct Reader {
    ctx: Arc<Ctx>,
    id: CommandId,
    reading: Reading,
    /// What to do with the first songs, until they went to the actor.
    then: Option<Then>,
    loading: Loading,
    /// The list was given up before: it says nothing until its source answers.
    quiet: bool,
}

/// Reads a list to play it: what `then` (a [`Then::Play`]) says. A Shuffle with no song chosen
/// has the whole list first (ADR-0044).
pub(super) fn play(
    ctx: Arc<Ctx>,
    id: CommandId,
    plugin: String,
    pages: Pages,
    then: Then,
    loading: Loading,
) -> Result<(), CoreError> {
    let most = if whole(&then) { SONGS } else { PLAYED };
    start(Reader {
        ctx,
        id,
        reading: Reading::new(plugin, pages, most),
        then: Some(then),
        loading,
        quiet: false,
    })
}

/// Goes on with a list whose first songs play already. By itself it asks once and quietly: if that
/// does not help either, the actor keeps it a while longer. When the person asked for the rest
/// (`asked`), it says how it goes, and waits for a busy source.
pub(super) fn go_on(
    ctx: Arc<Ctx>,
    id: CommandId,
    reading: Reading,
    loading: Loading,
    asked: bool,
) -> Result<(), CoreError> {
    start(Reader {
        ctx,
        id,
        reading,
        then: None,
        loading,
        quiet: !asked,
    })
}

fn start(reader: Reader) -> Result<(), CoreError> {
    std::thread::Builder::new()
        .name("jf-collection".into())
        .spawn(move || reader.run())?;
    Ok(())
}

/// Reads a whole list for something else than playing it (Play Last, a download, a playlist, AI
/// Sorting): nothing is done with a part of it. It waits for a busy source as long as someone
/// waits for an answer, then fails. `answer` makes the message for the actor.
pub(super) fn collect(
    ctx: Arc<Ctx>,
    id: CommandId,
    plugin: String,
    pages: Pages,
    loading: Loading,
    answer: impl FnOnce(Result<Vec<Item>, String>) -> SourcesMsg + Send + 'static,
) -> Result<(), CoreError> {
    let reader = Reader {
        ctx,
        id,
        reading: Reading::new(plugin, pages, PLAYED),
        then: None,
        loading,
        quiet: false,
    };
    std::thread::Builder::new()
        .name("jf-collection".into())
        .spawn(move || {
            let ctx = reader.ctx.clone();
            if let Some(result) = reader.collect() {
                ctx.send(answer(result));
            }
        })?;
    Ok(())
}

/// Shuffle with no song chosen: the whole list before it plays.
fn whole(then: &Then) -> bool {
    matches!(
        then,
        Then::Play {
            start: 0,
            shuffle: true
        }
    )
}

impl Reader {
    /// Reads the list for the queue.
    fn run(mut self) {
        let later = self.ctx.host.in_background();
        let mut patience = if self.quiet {
            Patience::none()
        } else {
            Patience::brief()
        };
        let mut was_busy = false;
        if self.then.is_none() && !self.quiet {
            // The person asked for the rest: they see at once that it loads.
            self.say(false, None);
            if self.ctx.host.retry_after(&self.reading.plugin).is_some() {
                // The service still wants to be left alone.
                let busy = CallError::Plugin(jf_plugin_host::PluginError::RateLimited);
                let Some((hold, wait)) = self.held(&busy, &mut patience) else {
                    self.give_up(&busy);
                    return;
                };
                self.say(false, Some(self.notice(hold)));
                if !self.pause(wait) {
                    return;
                }
            }
        }
        loop {
            let read = match self.then {
                Some(_) => self.reading.read(&self.ctx, &self.ctx.host, CALL_WAIT),
                // Songs play already: this waits behind the calls that someone waits for.
                None => self.reading.read(&self.ctx, &later, LATER_WAIT),
            };
            if self.stopped() {
                return;
            }
            let error = match read {
                Ok(more) => {
                    self.quiet = false;
                    patience.answered();
                    if !more {
                        self.finish();
                        return;
                    }
                    if self.enough() {
                        self.hand_on(true);
                        patience.lengthen();
                    }
                    if self.loading.is_shown() || self.is_whole() {
                        self.say(false, None);
                    }
                    if was_busy && !self.pause(EASE) {
                        return;
                    }
                    continue;
                }
                Err(error) => error,
            };
            let Some((hold, wait)) = self.held(&error, &mut patience) else {
                self.give_up(&error);
                return;
            };
            was_busy |= hold == Hold::Busy;
            if wait > SHUFFLE_WAITS && self.is_whole() && self.reading.holds(0) {
                self.hand_on(true);
                patience.lengthen();
            }
            self.say(false, Some(self.notice(hold)));
            if !self.pause(wait) {
                return;
            }
        }
    }

    /// Reads the whole list; `None` when it was stopped.
    fn collect(mut self) -> Option<Result<Vec<Item>, String>> {
        let mut patience = Patience::brief();
        let mut was_busy = false;
        loop {
            let read = self.reading.read(&self.ctx, &self.ctx.host, CALL_WAIT);
            if self.stopped() {
                return None;
            }
            match read {
                Ok(more) => {
                    patience.answered();
                    if self.loading.is_shown() {
                        self.say(!more, None);
                    }
                    if !more {
                        return Some(Ok(self.reading.take()));
                    }
                    if was_busy && !self.pause(EASE) {
                        return None;
                    }
                }
                Err(error) => {
                    let Some((hold, wait)) = self.held(&error, &mut patience) else {
                        if self.loading.is_shown() {
                            self.say(true, None);
                        }
                        return Some(Err(self.ctx.failure(&self.reading.plugin, &error)));
                    };
                    was_busy |= hold == Hold::Busy;
                    self.say(false, Some(self.notice(hold)));
                    if !self.pause(wait) {
                        return None;
                    }
                }
            }
        }
    }

    /// How long to wait before asking again, and why; `None` when it is time to give up.
    fn held(&self, error: &CallError, patience: &mut Patience) -> Option<(Hold, Duration)> {
        let hold = Hold::of(error)?;
        let asked = self.ctx.host.retry_after(&self.reading.plugin);
        let wait = patience.next(asked, self.ctx.waits.chance())?;
        tracing::info!(plugin = %self.reading.plugin, ?hold, ?wait, "a list waits for its source");
        Some((hold, wait))
    }

    /// Shuffle with no song chosen, before its songs play.
    fn is_whole(&self) -> bool {
        self.then.as_ref().is_some_and(whole)
    }

    /// Whether what came goes to the actor now: a page of the rest always, the first songs once
    /// the one chosen is there (a Shuffle's when all are).
    fn enough(&self) -> bool {
        match &self.then {
            Some(Then::Play { start, .. }) => !self.is_whole() && self.reading.holds(*start),
            Some(_) => false,
            None => true,
        }
    }

    /// Hands what came to the actor: the first songs, which play, then more of them.
    fn hand_on(&mut self, more: bool) {
        let items = self.reading.take();
        let plugin = self.reading.plugin.clone();
        self.ctx.send(match self.then.take() {
            Some(then) => SourcesMsg::Collection {
                id: self.id,
                plugin,
                then,
                result: Ok(items),
                more,
            },
            None => SourcesMsg::CollectionMore {
                id: self.id,
                plugin,
                items,
                rest: more.then_some(Rest::Coming),
            },
        });
    }

    /// The list is in.
    fn finish(&mut self) {
        if self.loading.is_shown() || self.is_whole() {
            self.say(true, None);
        }
        self.hand_on(false);
    }

    /// The source does not answer: what came plays, and the actor keeps what is left.
    fn give_up(&mut self, error: &CallError) {
        let songs = self
            .reading
            .gather
            .items()
            .iter()
            .any(|i| i.kind == HostKind::Track);
        if self.then.is_some() && !songs {
            // Nothing came: the command fails, with the reason.
            if self.loading.is_shown() {
                self.say(true, None);
            }
            let error = self.ctx.failure(&self.reading.plugin, error);
            if let Some(then) = self.then.take() {
                self.ctx.send(SourcesMsg::Collection {
                    id: self.id,
                    plugin: self.reading.plugin.clone(),
                    then,
                    result: Err(error),
                    more: false,
                });
            }
            return;
        }
        tracing::info!(plugin = %self.reading.plugin, %error, "a list ends early");
        if self.then.is_some() {
            self.hand_on(true);
        }
        if !self.quiet {
            let notice = match Hold::of(error) {
                Some(hold) => self.notice(hold),
                None => ListNotice::Failed {
                    service: self.ctx.name(&self.reading.plugin),
                    error: self.ctx.words(&self.reading.plugin, error),
                },
            };
            self.say(true, Some(notice));
        }
        self.ctx.send(SourcesMsg::CollectionMore {
            id: self.id,
            plugin: self.reading.plugin.clone(),
            items: self.reading.take(),
            rest: Some(Rest::Left(Left {
                reading: Box::new(self.reading.clone()),
                // A call that broke the plugin's limits is not made again by itself: three in a
                // row turn the plugin off.
                by_itself: !error.is_violation(),
            })),
        });
    }

    fn notice(&self, hold: Hold) -> ListNotice {
        let service = self.ctx.name(&self.reading.plugin);
        match hold {
            Hold::Busy => ListNotice::Busy { service },
            Hold::Unreachable => ListNotice::Unreachable { service },
        }
    }

    /// Says how far the list is, unless it was stopped (the actor has said that it is over).
    fn say(&self, done: bool, notice: Option<ListNotice>) {
        let gather = &self.reading.gather;
        self.loading.shown.store(!done, Ordering::SeqCst);
        self.ctx.shared.emit_if(
            || !self.loading.cancel.is_cancelled(),
            Event::CollectionLoading(Arc::new(CollectionLoadingUpdate {
                request: self.id,
                loaded: gather.songs(),
                // An artist's albums say how many songs each has, not all of them.
                total: gather
                    .total()
                    .filter(|_| !self.reading.albums)
                    .map(|t| t as usize),
                limit: gather.most(),
                done,
                capped: gather.most() == SONGS && gather.capped(),
                notice,
            })),
        );
    }

    fn stopped(&self) -> bool {
        self.loading.cancel.is_cancelled() || self.ctx.closing.is_cancelled()
    }

    /// Waits; `false` when the list was stopped meanwhile.
    fn pause(&self, wait: Duration) -> bool {
        self.ctx.waits.wait(wait, || self.stopped())
    }
}

/// What is left of a list after a batch of it.
#[derive(Debug)]
pub(crate) enum Rest {
    /// It is on its way.
    Coming,
    /// Its source did not answer any more: to go on with later.
    Left(Left),
}

/// What is left of a list whose source did not answer any more.
#[derive(Debug)]
pub(crate) struct Left {
    pub(crate) reading: Box<Reading>,
    /// The next song asks for it, not only the person.
    pub(crate) by_itself: bool,
}
