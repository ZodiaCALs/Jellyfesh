//! Whole lists before a Shuffle (ADR-0044).
//!
//! Sources hand their lists over a page at a time, so shuffling only what a
//! page shows leaves most of a long playlist out. Shuffle (a Shuffle button,
//! a card's Shuffle) therefore gathers every page of a source's list first,
//! then shuffles the whole list. The core and Jellyfesh Web gather by the
//! rules here:
//!
//! * at most [`SONGS`] songs: a longer list shuffles its first ones, and the
//!   apps say so ([`Gather::capped`]);
//! * [`PAGE`] items asked at a time, one page after another (a plugin answers
//!   one call at a time, and the host paces its requests by the manifest's
//!   `max_rps`, so gathering never asks faster than browsing does);
//! * at most [`PAGES`] pages, and a list stops when its plugin hands back the
//!   cursor it was just asked with (it would never end otherwise).
//!
//! Only songs count; the other items of a page (an artist's albums, a
//! folder) are kept as they came, for whoever gathers them to look into.

use crate::types::{Item, ItemKind, ItemPage};

/// The songs a Shuffle gathers at most.
pub const SONGS: usize = 5_000;
/// The items asked for per page: the most a plugin may answer
/// ([`crate::sanitize::MAX_PAGE`]).
pub const PAGE: u32 = crate::sanitize::MAX_PAGE;
/// The pages asked for at most, across every list gathered (an artist's
/// albums count one list each): enough for [`SONGS`] songs from a source
/// whose pages hold 20.
pub const PAGES: usize = 250;

/// A list being gathered page by page.
#[derive(Debug, Clone)]
pub struct Gather {
    items: Vec<Item>,
    /// The songs it takes at most.
    most: usize,
    songs: usize,
    pages: usize,
    total: Option<u32>,
    capped: bool,
    /// The cursor the current list's last page was asked with.
    asked: Option<String>,
}

impl Default for Gather {
    fn default() -> Gather {
        Gather::new()
    }
}

impl Gather {
    /// For a Shuffle: at most [`SONGS`] songs.
    pub fn new() -> Gather {
        Gather::up_to(SONGS)
    }

    /// For at most `most` songs.
    pub fn up_to(most: usize) -> Gather {
        Gather {
            items: Vec::new(),
            most,
            songs: 0,
            pages: 0,
            total: None,
            capped: false,
            asked: None,
        }
    }

    /// The cursor to ask the current list's next page with; call before
    /// asking, so a plugin that answers with the same cursor again ends the
    /// list ([`Gather::add`]).
    pub fn asking(&mut self, cursor: Option<&str>) {
        self.asked = cursor.map(str::to_owned);
    }

    /// Adds the page that came, and says the cursor of the next one to ask
    /// for: `None` once the list is in (its last page, a cursor asked
    /// before) or the gathering is full ([`Gather::full`]).
    pub fn add(&mut self, page: ItemPage) -> Option<String> {
        self.pages += 1;
        if self.pages == 1 {
            self.total = page.total;
        }
        for item in page.items {
            if item.kind == ItemKind::Track {
                if self.songs == self.most {
                    self.capped = true;
                    break;
                }
                self.songs += 1;
            }
            self.items.push(item);
        }
        let next = page
            .next
            .filter(|next| self.asked.as_deref() != Some(next.as_str()));
        if next.is_some() && self.full() {
            // More of the list is left, and none of it is asked for.
            self.capped = true;
            return None;
        }
        next
    }

    /// The gathering has all the songs it takes, or asked [`PAGES`] pages:
    /// ask for nothing more.
    pub fn full(&self) -> bool {
        self.songs >= self.most || self.pages >= PAGES
    }

    /// A list of the gathering was left out (an artist's albums past the
    /// ones looked into): the songs shuffled are not all of them.
    pub fn more_left(&mut self) {
        self.capped = true;
    }

    /// Another list follows (an artist's next album): its pages start again.
    pub fn next_list(&mut self) {
        self.asked = None;
    }

    /// The songs it takes at most.
    pub fn most(&self) -> usize {
        self.most
    }

    /// The songs gathered so far.
    pub fn songs(&self) -> usize {
        self.songs
    }

    /// How many items the first list has, when its first page said.
    pub fn total(&self) -> Option<u32> {
        self.total
    }

    /// The list has more songs than were gathered: only its first
    /// [`SONGS`] (or what [`PAGES`] pages held) are shuffled.
    pub fn capped(&self) -> bool {
        self.capped
    }

    /// The items gathered and not taken yet, in the list's order.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Takes the items gathered since the last time; the count of songs goes
    /// on. For a list whose first songs play while the rest comes.
    pub fn take_items(&mut self) -> Vec<Item> {
        std::mem::take(&mut self.items)
    }

    pub fn into_items(self) -> Vec<Item> {
        self.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: ItemKind, id: &str, title: &str) -> Item {
        Item {
            id: id.into(),
            kind,
            title: title.into(),
            artist: None,
            album: None,
            album_id: None,
            artist_id: None,
            duration_ms: None,
            track_number: None,
            disc_number: None,
            year: None,
            child_count: None,
            isrc: None,
            artwork: None,
            explicit: false,
            playable: true,
            unplayable: None,
        }
    }

    fn song(n: usize) -> Item {
        item(ItemKind::Track, &format!("s{n}"), &format!("Song {n}"))
    }

    /// Pages of `size` songs from a list of `len`, as a source answers them.
    fn page(start: usize, size: usize, len: usize, total: bool) -> ItemPage {
        let end = (start + size).min(len);
        ItemPage {
            items: (start..end).map(song).collect(),
            next: (end < len).then(|| end.to_string()),
            total: total.then_some(len as u32),
        }
    }

    /// Gathers a list of `len` songs in pages of `size`; returns the
    /// gathering and the pages asked.
    fn gather(len: usize, size: usize) -> (Gather, usize) {
        let mut gather = Gather::new();
        let mut cursor: Option<String> = None;
        let mut asked = 0;
        loop {
            gather.asking(cursor.as_deref());
            let start = cursor.as_deref().map_or(0, |c| c.parse().unwrap());
            asked += 1;
            cursor = gather.add(page(start, size, len, true));
            if cursor.is_none() {
                return (gather, asked);
            }
        }
    }

    #[test]
    fn a_short_list_comes_whole() {
        let (gather, asked) = gather(450, PAGE as usize);
        assert_eq!((gather.songs(), asked), (450, 3));
        assert!(!gather.capped());
        assert_eq!(gather.total(), Some(450));
        let ids: Vec<&str> = gather.items().iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.first(), Some(&"s0"));
        assert_eq!(ids.last(), Some(&"s449"), "in the list's order");
    }

    #[test]
    fn exactly_the_limit_is_not_capped() {
        let (gather, asked) = gather(SONGS, PAGE as usize);
        assert_eq!((gather.songs(), asked), (SONGS, SONGS / PAGE as usize));
        assert!(!gather.capped());
    }

    #[test]
    fn a_long_list_stops_at_the_limit_and_says_so() {
        let (gather, asked) = gather(12_345, PAGE as usize);
        assert_eq!(gather.songs(), SONGS);
        assert_eq!(
            asked,
            SONGS / PAGE as usize,
            "nothing past the limit is asked for"
        );
        assert!(gather.capped());
        assert_eq!(gather.into_items().len(), SONGS);
    }

    #[test]
    fn a_page_past_the_limit_is_cut() {
        // Pages of 300 (a plugin that answers more than asked is cut by the host; here
        // the gathering cuts what is past the limit).
        let (gather, _) = gather(SONGS + 100, 300);
        assert_eq!(gather.songs(), SONGS);
        assert!(gather.capped());
    }

    #[test]
    fn small_pages_still_reach_the_limit() {
        let (gather, asked) = gather(SONGS + 1, 20);
        assert_eq!((gather.songs(), asked), (SONGS, PAGES));
        assert!(gather.capped());
    }

    #[test]
    fn items_can_be_taken_while_it_goes_on() {
        let mut gather = Gather::up_to(5);
        assert_eq!(gather.add(page(0, 3, 9, true)), Some("3".into()));
        assert_eq!(gather.take_items().len(), 3);
        assert_eq!(gather.add(page(3, 3, 9, true)), None, "it takes five");
        let ids: Vec<String> = gather.take_items().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, ["s3", "s4"]);
        assert_eq!((gather.songs(), gather.capped()), (5, true));
    }

    #[test]
    fn a_cursor_asked_again_ends_the_list() {
        let mut gather = Gather::new();
        gather.asking(Some("7"));
        let mut answer = page(0, 3, 10, false);
        answer.next = Some("7".into());
        assert_eq!(gather.add(answer), None);
        assert_eq!(gather.songs(), 3);
        assert!(!gather.capped(), "a broken cursor is not a longer list");
    }

    #[test]
    fn lists_after_the_first_keep_counting_and_others_than_songs_do_not_count() {
        let mut gather = Gather::new();
        let mut albums = page(0, 2, 2, false);
        albums.items = vec![
            item(ItemKind::Album, "al1", "Album 1"),
            item(ItemKind::Album, "al2", "Album 2"),
        ];
        assert_eq!(gather.add(albums), None);
        assert_eq!(gather.songs(), 0);
        gather.next_list();
        assert_eq!(gather.add(page(0, 4, 4, true)), None);
        gather.next_list();
        assert_eq!(gather.add(page(0, 4, 6, true)), Some("4".into()));
        assert_eq!(gather.songs(), 8);
        assert_eq!(gather.total(), None, "the first list's total only");
        gather.more_left();
        assert!(gather.capped());
    }
}
