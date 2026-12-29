//! Search by source (ADR-0024 §4): the library at once, then every source
//! in parallel, each with its own deadline. Each source is asked for its
//! songs, albums, artists and playlists separately (`search-filters.kinds`,
//! 20 of each), so every kind has its own cursor for Show More
//! (`Command::SearchMore`). The sources whose terms allow it are merged with
//! the library as the answers come in; the others (Spotify, QQ Music)
//! answer in sections of their own (`merged` false), never de-duplicated
//! against the rest. Every section also carries the source's own results
//! kind by kind (`groups`), for its tab.
//!
//! One thread (`jf-search`) runs one search at a time. The actor sends the
//! library's answer with the job (it has already published it); the thread
//! waits [`SETTLE`] for a newer search (typing), asks every source, and
//! publishes a source's section as each of its kinds answers (ADR-0037: a
//! plugin answers one call at a time, so its songs come first and no longer
//! wait for its playlists), when it fails, or when it runs out of time.
//! Every answer is merged with the others ([`convert::sections`]): a
//! source's section holds only what the sources whose rows came before it
//! do not have, and every other section whose rows changed (a library track
//! that this source also has gains it in `also_in`) is published again just
//! before. A newer search ends the current one: its calls that have not
//! started are dropped ([`Cancel`]), its late answers are dropped, and
//! [`Ctx::emit_search`] drops anything older that is still on its way.
//!
//! The sources' answers of the latest searches are kept in memory for a
//! minute ([`Recent`], never longer than a source's `metadata_ttl`): a
//! search of the same words again (a typo taken back) shows them at once,
//! and its fresh answers replace them as they come. A Refresh of the results
//! (ADR-0044, [`SearchJob::refresh`]) shows none of them, and says when it
//! ended (`Event::Refreshed`), whether it finished or a newer search took
//! its place.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvError, RecvTimeoutError, Select, Sender, TryRecvError};
use jf_plugin_host::patience::Hold;
use jf_plugin_host::{Cancel, ItemPage, PageRequest, Reply, SearchFilters};

use super::Ctx;
use super::convert::{self, Answer};
use crate::types::{CommandId, ItemKind, SearchGroup, SearchUpdate, SourceItem};

/// How long a search waits for a newer one before asking the sources: about
/// as long as from one key to the next. Services count requests, and each
/// search is one per kind (ADR-0053); the library's answer does not wait.
const SETTLE: Duration = Duration::from_millis(300);
/// The kinds each source is asked for, each on its own, in its tab's order.
const KINDS: [ItemKind; 4] = [
    ItemKind::Track,
    ItemKind::Album,
    ItemKind::Artist,
    ItemKind::Playlist,
];
/// Results asked of each source per kind on the first page.
const PER_KIND: u32 = 20;
/// How long a source's answers are kept for a search of the same words.
const RECENT_FOR: Duration = Duration::from_secs(60);
/// Answers kept (a source's answer of one kind is one).
const RECENT_ANSWERS: usize = 64;

/// One search for the sources.
#[derive(Debug)]
pub(crate) struct SearchJob {
    pub request: CommandId,
    pub query: String,
    /// The library's answer when the search covers the library too.
    pub library: Option<Answer>,
    /// The plugins to ask, in order, each with whether its terms let its
    /// results merge with others' (`content_policy.unified_search`).
    pub plugins: Vec<(String, bool)>,
    /// A Refresh of the results (ADR-0044): no kept answers are shown, and
    /// `Event::Refreshed` follows the search's end.
    pub refresh: bool,
}

/// A Refresh's search ended (it finished, or a newer search took its place).
fn refreshed(ctx: &Ctx, job: &SearchJob) {
    if job.refresh {
        ctx.emit(crate::types::Event::Refreshed {
            request: job.request,
            error: None,
        });
    }
}

pub(crate) fn spawn(ctx: Arc<Ctx>) -> std::io::Result<Sender<SearchJob>> {
    let (tx, rx) = crossbeam_channel::unbounded::<SearchJob>();
    std::thread::Builder::new()
        .name("jf-search".into())
        .spawn(move || run(&ctx, &rx))?;
    Ok(tx)
}

fn run(ctx: &Ctx, jobs: &Receiver<SearchJob>) {
    let mut next = None;
    let mut recent = Recent::default();
    loop {
        let mut job = match next.take() {
            Some(job) => job,
            None => match jobs.recv() {
                Ok(job) => job,
                Err(_) => return,
            },
        };
        // Typing sends a search per key: only the last one goes out.
        loop {
            match jobs.recv_timeout(SETTLE) {
                Ok(newer) => {
                    refreshed(ctx, &job);
                    job = newer;
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        next = search(ctx, &job, jobs, &mut recent);
        refreshed(ctx, &job);
    }
}

/// What a source answered so far, kind by kind.
struct Asked {
    plugin: String,
    /// Drops what the source has not begun to answer.
    cancel: Cancel,
    /// Its terms let its results merge with others'.
    merged: bool,
    /// Kinds that have not answered yet.
    left: usize,
    /// The kinds that answered, with their pages (until a kind answers, the
    /// page a search of the same words had a moment ago, if any).
    pages: Vec<(ItemKind, ItemPage)>,
    /// The kinds that answered this search.
    fresh: Vec<ItemKind>,
    /// The first failure among its kinds.
    error: Option<String>,
    /// Every kind answered (or the search ran out of time).
    finished: bool,
    /// Its section and groups as they last went out.
    shown: Option<(Vec<SourceItem>, Vec<SearchGroup>)>,
}

/// The sections published so far for the merged answers (the library's
/// first, which the actor published), with their groups. A source's answer
/// takes its place when its first rows come and grows as its other kinds
/// do.
struct Merged {
    answers: Vec<Answer>,
    sent: Vec<Vec<SourceItem>>,
    sent_groups: Vec<Vec<SearchGroup>>,
}

impl Drop for Asked {
    /// Whatever a search asked that has not started is of no use once it is
    /// over: a newer search's calls would wait behind it (a plugin runs one
    /// call at a time).
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Runs one search; returns a newer job if one arrived meanwhile.
fn search(ctx: &Ctx, job: &SearchJob, jobs: &Receiver<SearchJob>, recent: &mut Recent) -> Option<SearchJob> {
    let answers: Vec<Answer> = job.library.iter().cloned().collect();
    let mut merged = Merged {
        sent: answers.iter().map(|a| a.rows.clone()).collect(),
        sent_groups: answers.iter().map(|a| groups(&a.rows)).collect(),
        answers,
    };
    let mut asked: Vec<Asked> = job
        .plugins
        .iter()
        .map(|(plugin, merged)| Asked {
            plugin: plugin.clone(),
            cancel: Cancel::new(),
            merged: *merged,
            left: KINDS.len(),
            pages: Vec::new(),
            fresh: Vec::new(),
            error: None,
            finished: false,
            shown: None,
        })
        .collect();
    let mut pending: Vec<(usize, ItemKind, Reply<ItemPage>)> = Vec::new();
    for (source, (plugin, _)) in job.plugins.iter().enumerate() {
        for kind in KINDS {
            let reply = ctx.host.search_unless(
                plugin,
                &job.query,
                SearchFilters {
                    kinds: vec![crate::remote::host_kind(kind)],
                },
                PageRequest {
                    cursor: None,
                    limit: PER_KIND,
                },
                Some(asked[source].cancel.clone()),
            );
            pending.push((source, kind, reply));
        }
    }
    // A search of the same words a moment ago: its answers show at once,
    // while every source is asked again all the same; each fresh answer
    // replaces its kind's, so the search ends as it would have without them.
    // A Refresh shows none of them.
    for entry in asked.iter_mut().filter(|_| !job.refresh) {
        let Some(key) = Recent::key(ctx, &entry.plugin, &job.query) else {
            continue;
        };
        for kind in KINDS {
            if let Some(page) = recent.get(&key, kind) {
                ctx.remember(&entry.plugin, &page.items);
                entry.pages.push((kind, page));
            }
        }
        if !entry.pages.is_empty() {
            publish(ctx, job, entry, &mut merged, false);
        }
    }
    let mut finished = 0;
    let deadline = Instant::now() + ctx.search_timeout;
    while !pending.is_empty() {
        let left = deadline.saturating_duration_since(Instant::now());
        let ready = {
            let mut select = Select::new();
            select.recv(jobs);
            for (_, _, reply) in &pending {
                select.recv(reply);
            }
            select.ready_timeout(left)
        };
        // Out of time: the sources that have not finished are published below.
        if ready.is_err() {
            break;
        }
        // A newer search (or none: the core is shutting down) ends this one.
        match jobs.try_recv() {
            Ok(newer) => return Some(newer),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        // Of the answers that came, the first asked (a source's kinds in the
        // tab's order), so the updates come in the same order every time.
        let Some((index, result)) = pending
            .iter()
            .enumerate()
            .find_map(|(index, (_, _, reply))| match reply.try_recv() {
                Ok(answer) => Some((index, Ok(answer))),
                Err(TryRecvError::Disconnected) => Some((index, Err(RecvError))),
                Err(TryRecvError::Empty) => None,
            })
        else {
            continue;
        };
        let (source, kind, _) = pending.remove(index);
        let entry = &mut asked[source];
        entry.left -= 1;
        entry.fresh.push(kind);
        let kept = entry.pages.iter().any(|(k, _)| *k == kind);
        entry.pages.retain(|(k, _)| *k != kind);
        let changed = match result {
            Ok(Ok(page)) => {
                if let Some(key) = Recent::key(ctx, &entry.plugin, &job.query) {
                    recent.put(ctx, key, kind, &page);
                }
                ctx.remember(&entry.plugin, &page.items);
                entry.pages.push((kind, page));
                true
            }
            Ok(Err(error)) => {
                ctx.note(&error);
                entry
                    .error
                    .get_or_insert_with(|| ctx.failure(&entry.plugin, &error));
                if Hold::of(&error).is_some() {
                    // It would say the same for the other kinds.
                    entry.cancel.cancel();
                }
                kept
            }
            Err(_) => {
                entry
                    .error
                    .get_or_insert_with(|| "the plugin host has shut down".to_owned());
                kept
            }
        };
        if entry.left == 0 {
            entry.finished = true;
            finished += 1;
        }
        // Each kind shows as it comes (the songs first: a plugin answers one
        // call at a time, in the order asked), rather than once all four
        // have.
        if changed || entry.finished {
            let done = finished == asked.len();
            publish(ctx, job, &mut asked[source], &mut merged, done);
        }
    }
    // Out of time: what came is published; a source with nothing is late.
    let late: Vec<usize> = (0..asked.len()).filter(|i| !asked[*i].finished).collect();
    for (n, source) in late.iter().enumerate() {
        let entry = &mut asked[*source];
        entry.finished = true;
        let fresh = entry.fresh.clone();
        entry.pages.retain(|(kind, _)| fresh.contains(kind));
        if entry.pages.is_empty() {
            entry.error = Some(format!("{} did not answer in time", ctx.name(&entry.plugin)));
        }
        publish(ctx, job, &mut asked[*source], &mut merged, n + 1 == late.len());
    }
    None
}

/// Publishes a source's section from the kinds it answered so far: its
/// own, or merged with the other answers (every other section whose rows
/// this changed goes out again just before). A finished source with no
/// kind answered fails with its first error. Nothing goes out for a source
/// still being answered that has nothing new to show, except the search's
/// last update (`done`).
fn publish(ctx: &Ctx, job: &SearchJob, asked: &mut Asked, merged: &mut Merged, done: bool) {
    let plugin = asked.plugin.clone();
    if asked.pages.is_empty() {
        if asked.finished {
            let error = asked
                .error
                .clone()
                .unwrap_or_else(|| format!("{} found nothing", ctx.name(&plugin)));
            ctx.emit_search(failed(job, &plugin, asked.merged, error, done));
        }
        return;
    }
    // The tab's order; a plugin that ignores the kind asked for gives each
    // group only its kind.
    let mut pages: Vec<&(ItemKind, ItemPage)> = asked.pages.iter().collect();
    pages.sort_by_key(|(kind, _)| KINDS.iter().position(|k| k == kind));
    let mut items = Vec::new();
    let mut cursors = Vec::new();
    for (kind, page) in pages {
        items.extend(
            page.items
                .iter()
                .filter(|i| convert::kind(i.kind) == *kind)
                .cloned(),
        );
        cursors.push((*kind, page.next.clone(), page.total));
    }
    let answer = Answer::plugin(&plugin, items, &ctx.links(&plugin), ctx.finished());
    if answer.rows.is_empty() && !asked.finished && !done {
        // Nothing to show yet (its albums came before any song, say).
        return;
    }
    let groups: Vec<SearchGroup> = cursors
        .into_iter()
        .filter_map(|(kind, next, total)| {
            let items: Vec<SourceItem> = answer.rows.iter().filter(|r| r.kind == kind).cloned().collect();
            (!items.is_empty()).then_some(SearchGroup {
                kind,
                items,
                next,
                total,
            })
        })
        .collect();
    let emit = |asked: &mut Asked, rows: Vec<SourceItem>, groups: Vec<SearchGroup>| {
        let shown = Some((rows, groups));
        if shown == asked.shown && !done {
            return;
        }
        let (rows, groups) = shown.clone().unwrap_or_default();
        asked.shown = shown;
        ctx.emit_search(update(job, &plugin, rows, asked.merged, groups, done));
    };
    if !asked.merged {
        // A section of its own: everything it found, nothing merged.
        emit(asked, answer.rows, groups);
        return;
    }
    let at = match merged.answers.iter().position(|a| a.source == plugin) {
        Some(at) => {
            merged.answers[at] = answer;
            merged.sent_groups[at] = groups.clone();
            at
        }
        None => {
            merged.answers.push(answer);
            merged.sent.push(Vec::new());
            merged.sent_groups.push(groups.clone());
            merged.answers.len() - 1
        }
    };
    let sections = convert::sections(&merged.answers);
    for (index, section) in sections.iter().enumerate() {
        if index != at && *section != merged.sent[index] {
            ctx.emit_search(update(
                job,
                &merged.answers[index].source,
                section.clone(),
                true,
                merged.sent_groups[index].clone(),
                false,
            ));
            merged.sent[index] = section.clone();
        }
    }
    let own = sections.into_iter().nth(at).unwrap_or_default();
    merged.sent[at] = own.clone();
    emit(asked, own, groups);
}

/// Answers of the latest searches, for a moment, so a search of the same
/// words again (a typo typed and taken back) shows the sources' results at
/// once while they are asked again. Kept in memory only, never on disk, for
/// [`RECENT_FOR`] at most and never longer than a source's `metadata_ttl`;
/// none are shown for a source whose version, settings or active account
/// changed since.
#[derive(Debug, Default)]
pub(crate) struct Recent {
    answers: VecDeque<(String, ItemKind, Instant, Duration, ItemPage)>,
}

impl Recent {
    /// The key for a source's answers to `query`: the plugin, its version,
    /// its active account and its settings, and the words. `None` when the
    /// source keeps nothing for a moment (`metadata_ttl` of zero).
    fn key(ctx: &Ctx, plugin: &str, query: &str) -> Option<String> {
        let info = ctx.host.plugin(plugin)?;
        if info.content_policy.metadata_ttl_secs == Some(0) {
            return None;
        }
        let account = info.accounts.iter().find(|a| a.active).map(|a| a.id.as_str());
        Some(format!(
            "{plugin}\u{0}{}\u{0}{}\u{0}{}\u{0}{query}",
            info.version,
            account.unwrap_or(""),
            info.settings
        ))
    }

    fn get(&mut self, key: &str, kind: ItemKind) -> Option<ItemPage> {
        let now = Instant::now();
        self.answers
            .retain(|(_, _, at, ttl, _)| now.duration_since(*at) < *ttl);
        self.answers
            .iter()
            .find(|(k, kind_kept, _, _, _)| k == key && *kind_kept == kind)
            .map(|(_, _, _, _, page)| page.clone())
    }

    fn put(&mut self, ctx: &Ctx, key: String, kind: ItemKind, page: &ItemPage) {
        let plugin = key.split('\u{0}').next().unwrap_or_default();
        let ttl = ctx
            .host
            .plugin(plugin)
            .and_then(|info| info.content_policy.metadata_ttl_secs)
            .map_or(RECENT_FOR, |secs| RECENT_FOR.min(Duration::from_secs(secs)));
        self.answers
            .retain(|(k, kind_kept, _, _, _)| !(*k == key && *kind_kept == kind));
        self.answers
            .push_back((key, kind, Instant::now(), ttl, page.clone()));
        while self.answers.len() > RECENT_ANSWERS {
            self.answers.pop_front();
        }
    }
}

/// Rows kind by kind, in the order Songs, Albums, Artists, Playlists,
/// Folders (kinds not found are left out), without cursors: the library's
/// answer, which comes whole.
pub(crate) fn groups(rows: &[SourceItem]) -> Vec<SearchGroup> {
    [
        ItemKind::Track,
        ItemKind::Album,
        ItemKind::Artist,
        ItemKind::Playlist,
        ItemKind::Folder,
    ]
    .into_iter()
    .filter_map(|kind| {
        let items: Vec<SourceItem> = rows.iter().filter(|r| r.kind == kind).cloned().collect();
        (!items.is_empty()).then_some(SearchGroup {
            kind,
            items,
            next: None,
            total: None,
        })
    })
    .collect()
}

fn update(
    job: &SearchJob,
    source: &str,
    items: Vec<SourceItem>,
    merged: bool,
    groups: Vec<SearchGroup>,
    done: bool,
) -> SearchUpdate {
    SearchUpdate {
        request: job.request,
        query: job.query.clone(),
        source: source.to_owned(),
        items,
        merged,
        groups,
        error: None,
        done,
    }
}

fn failed(job: &SearchJob, source: &str, merged: bool, error: String, done: bool) -> SearchUpdate {
    SearchUpdate {
        error: Some(error),
        ..update(job, source, Vec::new(), merged, Vec::new(), done)
    }
}
