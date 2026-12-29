//! What NetEase answered, kept for a while in the plugin's memory, so that
//! playing a list, opening it again and the page beside it ask for nothing
//! twice (ADR-0053). NetEase answers "too fast" after too many requests.
//!
//! Nothing here is written anywhere. Signing in or out forgets it all, and so
//! does Refresh in the app, which starts the plugin anew.

use std::cell::RefCell;

use jf_plugin_sdk::prelude::*;

/// How long a page of songs stays as it was read.
pub const LIST_MS: u64 = 10 * 60 * 1000;
/// How long the account's own lists do: what tells about changes.
pub const ACCOUNT_MS: u64 = 2 * 60 * 1000;
/// How long the daily songs do; NetEase makes them once a day.
pub const DAILY_MS: u64 = 30 * 60 * 1000;
/// How long a song's lyrics do.
pub const LYRICS_MS: u64 = 60 * 60 * 1000;

/// Values by name with the time each was read. When it is full, the oldest goes.
#[derive(Debug)]
pub struct Kept<T> {
    most: usize,
    entries: Vec<(String, u64, T)>,
}

impl<T: Clone> Kept<T> {
    pub const fn new(most: usize) -> Kept<T> {
        Kept {
            most,
            entries: Vec::new(),
        }
    }

    /// The value named `name`, if it was read less than `age` ago.
    fn get(&self, name: &str, now: u64, age: u64) -> Option<T> {
        self.entries
            .iter()
            .find(|(n, at, _)| n == name && now.saturating_sub(*at) < age)
            .map(|(_, _, value)| value.clone())
    }

    /// The value read last of those whose names start with `start`, if that was less than `age` ago.
    fn starting(&self, start: &str, now: u64, age: u64) -> Option<T> {
        self.entries
            .iter()
            .rev()
            .find(|(n, at, _)| n.starts_with(start) && now.saturating_sub(*at) < age)
            .map(|(_, _, value)| value.clone())
    }

    fn put(&mut self, name: &str, now: u64, value: T) {
        self.entries.retain(|(n, ..)| n != name);
        if self.entries.len() >= self.most {
            self.entries.remove(0);
        }
        self.entries.push((name.to_owned(), now, value));
    }
}

/// Everything kept.
struct Store {
    /// Pages of songs and playlists: enough for the 5,000 songs Jellyfesh gathers of one list, a
    /// hundred a page, and some more.
    pages: Kept<ItemPage>,
    /// The liked songs' playlist, and how many songs NetEase says it holds.
    liked: Kept<(String, Option<u64>)>,
    lyrics: Kept<Option<LyricPayload>>,
}

impl Store {
    const fn new() -> Store {
        Store {
            pages: Kept::new(70),
            liked: Kept::new(1),
            lyrics: Kept::new(24),
        }
    }
}

thread_local! {
    static STORE: RefCell<Store> = const { RefCell::new(Store::new()) };
}

/// Forgets everything.
pub fn forget() {
    STORE.with(|store| *store.borrow_mut() = Store::new());
}

/// The value named `name` from what is kept, else read and kept.
fn kept<T: Clone>(
    of: fn(&mut Store) -> &mut Kept<T>,
    name: &str,
    age: u64,
    read: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let now = clock::monotonic_ms();
    if let Some(value) = STORE.with(|store| of(&mut store.borrow_mut()).get(name, now, age)) {
        return Ok(value);
    }
    let value = read()?;
    STORE.with(|store| of(&mut store.borrow_mut()).put(name, now, value.clone()));
    Ok(value)
}

/// A page of a list.
pub fn page(name: &str, age: u64, read: impl FnOnce() -> Result<ItemPage>) -> Result<ItemPage> {
    kept(|store| &mut store.pages, name, age, read)
}

/// The page read last of those whose names start with `start`.
pub fn page_starting(start: &str, age: u64) -> Option<ItemPage> {
    let now = clock::monotonic_ms();
    STORE.with(|store| store.borrow().pages.starting(start, now, age))
}

/// The liked songs' playlist.
pub fn liked(read: impl FnOnce() -> Result<(String, Option<u64>)>) -> Result<(String, Option<u64>)> {
    kept(|store| &mut store.liked, "", ACCOUNT_MS, read)
}

/// A song's lyrics.
pub fn lyrics(
    song: &str,
    read: impl FnOnce() -> Result<Option<LyricPayload>>,
) -> Result<Option<LyricPayload>> {
    kept(|store| &mut store.lyrics, song, LYRICS_MS, read)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_age_and_the_oldest_goes_first() {
        let mut kept: Kept<u32> = Kept::new(2);
        kept.put("one", 0, 1);
        kept.put("two", 5, 2);
        assert_eq!((kept.get("one", 9, 10), kept.get("one", 10, 10)), (Some(1), None));
        kept.put("three", 6, 3);
        assert_eq!((kept.get("one", 6, 10), kept.get("two", 6, 10)), (None, Some(2)));
        // Read again, a value is the newest.
        kept.put("two", 7, 22);
        kept.put("four", 8, 4);
        assert_eq!(
            (kept.get("three", 8, 10), kept.get("two", 8, 10)),
            (None, Some(22))
        );
        assert_eq!(
            (kept.starting("t", 8, 10), kept.starting("t", 20, 10)),
            (Some(22), None)
        );
    }
}
