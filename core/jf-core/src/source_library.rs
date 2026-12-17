//! Sources' likes and playlists (ADR-0024 §2): the lists behind the
//! `SourceLibrary` slice. They are loaded when the apps ask
//! (`RefreshSourceLibrary`, never polled) and kept on disk, so Favourites
//! and Playlists show the last lists at once, offline too, with their age.
//!
//! Each list keeps its first page (at most [`FIRST_PAGE`] entries) as the
//! plugin gave it, per account (ADR-0029 §1), in
//! `<data_dir>/source-library/<plugin>/<account>.json` (a source without
//! accounts: `<plugin>.json`, which the first account, `a1`, adopts); more
//! pages (`SourceLibraryMore`) go to the app only. A list the source says it
//! does not keep (`unsupported`: liked artists, say) is left out from then
//! on.
//!
//! A source that keeps nothing (`library_storage = "none"`, as Spotify
//! declares) has its lists in memory only, and no list is shown past its
//! source's `metadata_ttl` ([`crate::keep`], ADR-0037); what an older
//! version wrote for such a source is deleted at the next start.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jf_plugin_host::Item;
use serde::{Deserialize, Serialize};

use crate::keep::Policies;
use crate::types::{SourceItem, SourceLibraryEntry, SourceLibraryList, SourceLibraryPart};

/// The entries of a list kept and published: its first page.
pub(crate) const FIRST_PAGE: u32 = 100;

/// The lists, in the slice's order.
pub(crate) const PARTS: [SourceLibraryPart; 4] = [
    SourceLibraryPart::LikedSongs,
    SourceLibraryPart::LikedAlbums,
    SourceLibraryPart::LikedArtists,
    SourceLibraryPart::Playlists,
];

/// An entry as the plugin gave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub item: Item,
    /// Playlists: the person's own (or one they collaborate on).
    pub owned: bool,
    /// Playlists: the source lists its songs here.
    pub songs_listed: bool,
}

/// A page of a list, as the plugin answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Page {
    pub entries: Vec<Entry>,
    pub next: Option<String>,
    pub total: Option<u32>,
}

/// Why a list could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The source does not keep this list.
    Unsupported,
    Error(String),
}

/// One list of a source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct List {
    part: SourceLibraryPart,
    entries: Vec<Entry>,
    total: Option<u32>,
    next: Option<String>,
    refreshed_at_ms: Option<i64>,
    #[serde(skip)]
    loading: bool,
    #[serde(skip)]
    error: Option<String>,
}

impl List {
    fn empty(part: SourceLibraryPart) -> List {
        List {
            part,
            entries: Vec::new(),
            total: None,
            next: None,
            refreshed_at_ms: None,
            loading: false,
            error: None,
        }
    }
}

/// One source's lists, as kept on disk.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Source {
    lists: Vec<List>,
    /// The lists it said it does not keep.
    #[serde(default)]
    unsupported: Vec<SourceLibraryPart>,
}

impl Source {
    fn list(&mut self, part: SourceLibraryPart) -> &mut List {
        let at = match self.lists.iter().position(|l| l.part == part) {
            Some(at) => at,
            None => {
                self.lists.push(List::empty(part));
                self.lists.len() - 1
            }
        };
        &mut self.lists[at]
    }
}

/// The lists of the sources with the `library` capability.
#[derive(Debug)]
pub(crate) struct Lists {
    /// `<data_dir>/source-library`.
    dir: PathBuf,
    /// The account whose lists each source shows (none: no accounts).
    accounts: HashMap<String, Option<String>>,
    /// Read from disk on first use: the shown account's lists.
    sources: HashMap<String, Source>,
    /// What each source lets the lists keep (memory or disk, how long).
    policies: Policies,
}

/// The account that adopts the lists kept before accounts (ADR-0029 §1).
const FIRST_ACCOUNT: &str = "a1";

impl Lists {
    pub(crate) fn new(dir: PathBuf) -> Lists {
        Lists {
            dir,
            accounts: HashMap::new(),
            sources: HashMap::new(),
            policies: Policies::default(),
        }
    }

    /// What the sources let the lists keep, as their plugins say now.
    pub(crate) fn set_policies(&mut self, policies: Policies) {
        self.policies = policies;
    }

    fn file(&self, plugin: &str, account: Option<&str>) -> PathBuf {
        match account {
            Some(account) => self.dir.join(plugin).join(format!("{account}.json")),
            None => self.dir.join(format!("{plugin}.json")),
        }
    }

    fn path(&self, plugin: &str) -> PathBuf {
        self.file(plugin, self.account(plugin))
    }

    /// The account whose lists `plugin` shows.
    pub(crate) fn account(&self, plugin: &str) -> Option<&str> {
        self.accounts.get(plugin).and_then(Option::as_deref)
    }

    /// Shows `account`'s lists for `plugin` (its active account); `true`
    /// when that is another account than before (its kept lists are read
    /// on first use).
    pub(crate) fn set_account(&mut self, plugin: &str, account: Option<&str>) -> bool {
        if self.accounts.contains_key(plugin) && self.account(plugin) == account {
            return false;
        }
        let known = self.accounts.contains_key(plugin);
        self.accounts
            .insert(plugin.to_owned(), account.map(str::to_owned));
        self.sources.remove(plugin);
        known
    }

    /// A source's lists, read from disk the first time. The first account
    /// adopts the lists kept before accounts.
    fn source(&mut self, plugin: &str) -> &mut Source {
        let path = self.path(plugin);
        if !self.policies.get(plugin).disk {
            // Kept in memory only; a file an older version wrote is not read.
            return self.sources.entry(plugin.to_owned()).or_default();
        }
        if self.account(plugin) == Some(FIRST_ACCOUNT) && !path.exists() {
            let before = self.file(plugin, None);
            if before.is_file()
                && let Some(dir) = path.parent()
                && std::fs::create_dir_all(dir).is_ok()
                && let Err(e) = std::fs::rename(&before, &path)
            {
                tracing::warn!(%plugin, "could not move the kept likes and playlists to the first account: {e}");
            }
        }
        self.sources
            .entry(plugin.to_owned())
            .or_insert_with(|| read(&path).unwrap_or_default())
    }

    /// A refresh of `plugin` began: its lists show as loading.
    pub(crate) fn loading(&mut self, plugin: &str) {
        let source = self.source(plugin);
        for part in PARTS {
            if !source.unsupported.contains(&part) {
                source.list(part).loading = true;
            }
        }
    }

    /// Whether one of a source's lists is still loading (its refresh has
    /// not ended).
    pub(crate) fn loading_any(&self, plugin: &str) -> bool {
        self.sources
            .get(plugin)
            .is_some_and(|s| s.lists.iter().any(|l| l.loading))
    }

    /// Why one of a source's lists failed to load, the first in order.
    pub(crate) fn first_error(&self, plugin: &str) -> Option<String> {
        self.sources
            .get(plugin)?
            .lists
            .iter()
            .find_map(|l| l.error.clone())
    }

    /// A list's first page arrived, or why it did not. What came is kept on
    /// disk; on a failure the last lists stay, with the error.
    pub(crate) fn loaded(
        &mut self,
        plugin: &str,
        part: SourceLibraryPart,
        result: Result<Page, Failure>,
        now_ms: i64,
    ) {
        let path = self.path(plugin);
        let disk = self.policies.get(plugin).disk;
        let source = self.source(plugin);
        match result {
            Ok(page) => {
                source.unsupported.retain(|p| *p != part);
                let list = source.list(part);
                list.entries = page.entries;
                list.entries.truncate(FIRST_PAGE as usize);
                list.total = page.total;
                list.next = page.next;
                list.refreshed_at_ms = Some(now_ms);
                list.loading = false;
                list.error = None;
            }
            Err(Failure::Unsupported) => {
                source.lists.retain(|l| l.part != part);
                if !source.unsupported.contains(&part) {
                    source.unsupported.push(part);
                }
            }
            Err(Failure::Error(message)) => {
                let list = source.list(part);
                list.loading = false;
                list.error = Some(message);
                return;
            }
        }
        if !disk {
            return;
        }
        if let Err(e) = write(&path, source) {
            tracing::warn!(%plugin, "could not keep the source's likes and playlists: {e}");
        }
    }

    /// A source's lists for the slice, in [`PARTS`] order, with each item made
    /// a row by `row`. Lists not loaded yet are empty, without an age.
    pub(crate) fn lists(
        &mut self,
        plugin: &str,
        row: impl Fn(&Item) -> SourceItem,
        now_ms: i64,
    ) -> Vec<SourceLibraryList> {
        let keep = self.policies.get(plugin);
        let source = self.source(plugin);
        PARTS
            .iter()
            .filter(|part| !source.unsupported.contains(part))
            .map(|part| {
                let mut list = source
                    .lists
                    .iter()
                    .find(|l| l.part == *part)
                    .cloned()
                    .unwrap_or_else(|| List::empty(*part));
                // Past its source's `metadata_ttl`: not shown, as if never loaded.
                if list.refreshed_at_ms.is_some_and(|at| !keep.fresh(at, now_ms)) {
                    list = List {
                        loading: list.loading,
                        error: list.error,
                        ..List::empty(*part)
                    };
                }
                SourceLibraryList {
                    part: *part,
                    entries: list
                        .entries
                        .iter()
                        .map(|e| SourceLibraryEntry {
                            item: row(&e.item),
                            owned: e.owned,
                            songs_listed: e.songs_listed,
                        })
                        .collect(),
                    total: list.total,
                    next: list.next,
                    refreshed_at_ms: list.refreshed_at_ms,
                    loading: list.loading,
                    error: list.error,
                }
            })
            .collect()
    }

    /// The liked songs kept for the source's shown account (the first page
    /// of its list): Radio's seeds (ADR-0035). `None` when the list was never
    /// loaded.
    pub(crate) fn liked_songs(&mut self, plugin: &str) -> Option<Vec<Item>> {
        let list = self
            .source(plugin)
            .lists
            .iter()
            .find(|l| l.part == SourceLibraryPart::LikedSongs)?;
        list.refreshed_at_ms
            .map(|_| list.entries.iter().map(|e| e.item.clone()).collect())
    }

    /// The lists `account`'s copy of a source said it does not keep (for
    /// `PluginSummary::offers`, ADR-0029 §4), without changing the account
    /// shown.
    pub(crate) fn unsupported(&mut self, plugin: &str, account: Option<&str>) -> Vec<SourceLibraryPart> {
        if self.accounts.contains_key(plugin) && self.account(plugin) == account {
            return self.source(plugin).unsupported.clone();
        }
        let mut path = self.file(plugin, account);
        if account == Some(FIRST_ACCOUNT) && !path.exists() {
            path = self.file(plugin, None);
        }
        read(&path).map(|s| s.unsupported).unwrap_or_default()
    }

    /// Forgets an account's lists (`None`: those kept without accounts), on
    /// disk too (it signed out, or the source went).
    pub(crate) fn forget(&mut self, plugin: &str, account: Option<&str>) {
        if self.account(plugin) == account {
            self.sources.remove(plugin);
        }
        let path = self.file(plugin, account);
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%plugin, "could not delete the source's kept likes and playlists: {e}");
        }
        if account.is_some() {
            // Gone once its last account's lists are.
            let _ = std::fs::remove_dir(self.dir.join(plugin));
        }
    }

    /// Deletes the files of the sources that keep nothing (an older version
    /// wrote them), leaving what is in memory.
    pub(crate) fn delete_kept_nothing(&self) {
        for (plugin, account) in self.kept() {
            if !self.policies.get(&plugin).disk {
                let _ = std::fs::remove_file(self.file(&plugin, account.as_deref()));
                if account.is_some() {
                    let _ = std::fs::remove_dir(self.dir.join(&plugin));
                }
            }
        }
    }

    /// The lists kept on disk: (source, account).
    pub(crate) fn kept(&self) -> Vec<(String, Option<String>)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut kept = Vec::new();
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if let Some(plugin) = name.strip_suffix(".json") {
                kept.push((plugin.to_owned(), None));
            } else if entry.path().is_dir()
                && let Ok(accounts) = std::fs::read_dir(entry.path())
            {
                for account in accounts.flatten() {
                    if let Some(account) = account.file_name().to_str().and_then(|n| n.strip_suffix(".json"))
                    {
                        kept.push((name.clone(), Some(account.to_owned())));
                    }
                }
            }
        }
        kept
    }
}

fn read(path: &Path) -> Option<Source> {
    let bytes = std::fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(source) => Some(source),
        Err(e) => {
            tracing::warn!(path = %path.display(), "ignoring unreadable kept likes and playlists: {e}");
            None
        }
    }
}

fn write(path: &Path, source: &Source) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(source).map_err(std::io::Error::other)?;
    crate::sources::write_atomic(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_plugin_host::ItemKind;

    fn entry(id: &str, kind: ItemKind) -> Entry {
        Entry {
            item: crate::sources::bare_item(id, kind),
            owned: true,
            songs_listed: true,
        }
    }

    fn row(item: &Item) -> SourceItem {
        crate::sources::source_item(
            "org.example.likes",
            item,
            &Default::default(),
            &Default::default(),
        )
    }

    fn page(entries: Vec<Entry>, next: Option<&str>) -> Page {
        Page {
            total: Some(entries.len() as u32 + u32::from(next.is_some())),
            entries,
            next: next.map(str::to_owned),
        }
    }

    #[test]
    fn lists_load_keep_their_age_and_stay_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut lists = Lists::new(dir.path().to_path_buf());
        let plugin = "org.example.likes";
        let shown = lists.lists(plugin, row, 0);
        assert_eq!(shown.len(), 4, "every list until the source says otherwise");
        assert!(
            shown
                .iter()
                .all(|l| l.entries.is_empty() && l.refreshed_at_ms.is_none() && !l.loading)
        );

        lists.loading(plugin);
        assert!(lists.lists(plugin, row, 0).iter().all(|l| l.loading));
        lists.loaded(
            plugin,
            SourceLibraryPart::LikedSongs,
            Ok(page(
                vec![entry("t1", ItemKind::Track), entry("t2", ItemKind::Track)],
                Some("2"),
            )),
            1_000,
        );
        lists.loaded(
            plugin,
            SourceLibraryPart::LikedArtists,
            Err(Failure::Unsupported),
            1_000,
        );
        lists.loaded(
            plugin,
            SourceLibraryPart::Playlists,
            Err(Failure::Error("the server is down".into())),
            1_000,
        );
        let shown = lists.lists(plugin, row, 0);
        let parts: Vec<_> = shown.iter().map(|l| l.part).collect();
        assert_eq!(
            parts,
            [
                SourceLibraryPart::LikedSongs,
                SourceLibraryPart::LikedAlbums,
                SourceLibraryPart::Playlists
            ],
            "liked artists left out"
        );
        let songs = &shown[0];
        assert_eq!(songs.entries.len(), 2);
        assert_eq!((songs.next.as_deref(), songs.total), (Some("2"), Some(3)));
        assert_eq!((songs.refreshed_at_ms, songs.loading), (Some(1_000), false));
        assert!(shown[1].loading, "still loading");
        assert_eq!(shown[2].error.as_deref(), Some("the server is down"));

        // Another run reads them back, with their age and without the error.
        let mut again = Lists::new(dir.path().to_path_buf());
        let shown = again.lists(plugin, row, 0);
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[0].entries.len(), 2);
        assert_eq!(shown[0].refreshed_at_ms, Some(1_000));
        assert!(shown.iter().all(|l| !l.loading && l.error.is_none()));
        assert_eq!(again.kept(), [(plugin.to_owned(), None)]);

        again.forget(plugin, None);
        assert!(again.kept().is_empty());
        assert!(again.lists(plugin, row, 0).iter().all(|l| l.entries.is_empty()));
    }

    #[test]
    fn each_account_keeps_its_own_lists() {
        let dir = tempfile::tempdir().unwrap();
        let plugin = "org.example.likes";
        // Lists kept before accounts: the first account adopts them.
        let mut before = Lists::new(dir.path().to_path_buf());
        before.loaded(
            plugin,
            SourceLibraryPart::LikedSongs,
            Ok(page(vec![entry("old", ItemKind::Track)], None)),
            1,
        );

        let mut lists = Lists::new(dir.path().to_path_buf());
        assert!(
            !lists.set_account(plugin, Some("a1")),
            "the first choice is no switch"
        );
        assert_eq!(lists.lists(plugin, row, 0)[0].entries[0].item.id, "old");
        assert_eq!(lists.kept(), [(plugin.to_owned(), Some("a1".to_owned()))]);
        lists.loaded(
            plugin,
            SourceLibraryPart::LikedArtists,
            Err(Failure::Unsupported),
            2,
        );
        assert_eq!(lists.lists(plugin, row, 0).len(), 3, "liked artists left out");
        assert_eq!(
            lists.unsupported(plugin, Some("a1")),
            [SourceLibraryPart::LikedArtists]
        );
        assert!(
            lists.unsupported(plugin, Some("a2")).is_empty(),
            "another account's"
        );

        // Another account starts empty, with every list, and keeps its own.
        assert!(lists.set_account(plugin, Some("a2")));
        assert!(!lists.set_account(plugin, Some("a2")));
        let shown = lists.lists(plugin, row, 0);
        assert_eq!(shown.len(), 4);
        assert!(shown.iter().all(|l| l.entries.is_empty()));
        lists.loaded(
            plugin,
            SourceLibraryPart::LikedSongs,
            Ok(page(vec![entry("new", ItemKind::Track)], None)),
            3,
        );
        assert!(lists.set_account(plugin, Some("a1")));
        assert_eq!(lists.lists(plugin, row, 0)[0].entries[0].item.id, "old");

        // Signing out of one account deletes its lists only.
        lists.forget(plugin, Some("a1"));
        assert_eq!(lists.kept(), [(plugin.to_owned(), Some("a2".to_owned()))]);
        lists.forget(plugin, Some("a2"));
        assert!(lists.kept().is_empty());
        assert!(!dir.path().join(plugin).exists());
    }

    /// A source that keeps nothing (`library_storage = "none"`) has its lists
    /// in memory only, a file an older version wrote for it is deleted and
    /// never read, and no list is shown past its source's `metadata_ttl`
    /// (ADR-0037).
    #[test]
    fn sources_that_keep_nothing_stay_in_memory_and_metadata_ttl_holds() {
        use crate::keep::Keep;
        let dir = tempfile::tempdir().unwrap();
        let spotify = "org.example.keepsnothing";
        let hourly = "org.example.hourly";
        // What an older version wrote for the source that keeps nothing.
        let mut old = Lists::new(dir.path().to_path_buf());
        old.loaded(
            spotify,
            SourceLibraryPart::LikedSongs,
            Ok(page(vec![entry("old", ItemKind::Track)], None)),
            1_000,
        );
        assert_eq!(old.kept(), [(spotify.to_owned(), None)]);

        let mut lists = Lists::new(dir.path().to_path_buf());
        let hour = 60 * 60 * 1000;
        lists.set_policies(Policies::from_rules(&[
            (
                spotify,
                Keep {
                    disk: false,
                    ttl_ms: Some(hour),
                },
            ),
            (
                hourly,
                Keep {
                    disk: true,
                    ttl_ms: Some(hour),
                },
            ),
        ]));
        assert!(
            lists.lists(spotify, row, 2_000)[0].entries.is_empty(),
            "the old file is not read"
        );
        lists.delete_kept_nothing();
        assert!(lists.kept().is_empty(), "and goes at the next start");
        for plugin in [spotify, hourly] {
            lists.loaded(
                plugin,
                SourceLibraryPart::LikedSongs,
                Ok(page(vec![entry("t1", ItemKind::Track)], None)),
                2_000,
            );
            assert_eq!(
                lists.lists(plugin, row, 3_000)[0].entries.len(),
                1,
                "{plugin}: shown"
            );
        }
        assert_eq!(
            lists.kept(),
            [(hourly.to_owned(), None)],
            "only the source that may keep its lists on disk"
        );
        lists.delete_kept_nothing();
        assert_eq!(
            lists.lists(spotify, row, 3_000)[0].entries.len(),
            1,
            "what is in memory stays"
        );
        // Past their metadata_ttl: shown as never loaded.
        for plugin in [spotify, hourly] {
            let list = &lists.lists(plugin, row, 2_000 + hour)[0];
            assert!(
                list.entries.is_empty() && list.refreshed_at_ms.is_none(),
                "{plugin}"
            );
        }
    }
}
