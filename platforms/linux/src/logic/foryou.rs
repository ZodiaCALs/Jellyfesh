//! For You (docs/ui.md, "For You"; ADR-0031 §2): which shelves the page
//! shows from the core's `ForYou` slice. A shelf for each source with
//! something to show (its recommendations, placeholders while it loads with
//! none, or why it failed), then the Because You Played shelves, with two
//! placeholder shelves while they are made and there are none yet. With no
//! shelf at all the page says "Nothing for You Yet". The core decides what
//! is in each shelf; this only says how the slice is shown.

use jf_core::{BecauseYouPlayed, ForYouSnapshot, ForYouSource};

use crate::logic::sourcelib::{self, Age};

/// What a source's shelf holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body<'a> {
    /// Its recommendations (the kept ones while it loads again).
    Items,
    /// It loads with nothing kept: placeholder covers.
    Placeholder,
    /// Why its last load failed, with Try Again.
    Error(&'a str),
}

/// A shelf of the page, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shelf<'a> {
    /// A source's recommendations, titled with its name.
    Source(&'a ForYouSource, Body<'a>),
    /// "Because You Played {artist}".
    Because(&'a BecauseYouPlayed),
    /// A Because You Played shelf being made.
    Placeholder,
}

/// The shelves to show, in order; none means "Nothing for You Yet".
pub fn shelves(s: &ForYouSnapshot) -> Vec<Shelf<'_>> {
    let mut out = Vec::new();
    for source in &s.sources {
        let body = if !source.items.is_empty() {
            Body::Items
        } else if source.loading {
            Body::Placeholder
        } else if let Some(error) = &source.error {
            Body::Error(error)
        } else {
            // Nothing recommended: the page is not padded with a title alone.
            continue;
        };
        out.push(Shelf::Source(source, body));
    }
    let because: Vec<&BecauseYouPlayed> = s.because.iter().filter(|b| !b.items.is_empty()).collect();
    if because.is_empty() && s.because_loading {
        out.extend([Shelf::Placeholder, Shelf::Placeholder]);
    }
    out.extend(because.into_iter().map(Shelf::Because));
    out
}

/// "Updated {time} ago" under a source's kept recommendations; `None`
/// while they load, and before the first load.
pub fn updated(source: &ForYouSource, now_ms: i64) -> Option<Age> {
    if source.loading || source.items.is_empty() {
        return None;
    }
    Some(sourcelib::age_since(source.refreshed_at_ms?, now_ms))
}

/// Whether two slices show the same shelves (only their version differs):
/// the page then keeps its widgets, and with them where each shelf was
/// scrolled to.
pub fn same_shelves(a: &ForYouSnapshot, b: &ForYouSnapshot) -> bool {
    a.sources == b.sources && a.because == b.because && a.because_loading == b.because_loading
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{ItemKind, SourceItem};

    fn item(title: &str) -> SourceItem {
        SourceItem {
            source: "org.example.source".into(),
            kind: ItemKind::Album,
            id: title.into(),
            title: title.into(),
            subtitle: None,
            album: None,
            duration_ms: None,
            artwork: None,
            artwork_hash: None,
            playable: true,
            unplayable_reason: None,
            track: None,
            also_in: Vec::new(),
            link: None,
            artist_id: None,
            album_id: None,
            downloaded: false,
        }
    }

    fn source(plugin: &str, items: usize, loading: bool, error: Option<&str>) -> ForYouSource {
        ForYouSource {
            plugin: plugin.into(),
            name: plugin.into(),
            attribution: None,
            items: (0..items).map(|i| item(&format!("{plugin} {i}"))).collect(),
            refreshed_at_ms: (items > 0).then_some(1_000),
            loading,
            error: error.map(str::to_owned),
        }
    }

    fn snapshot(sources: Vec<ForYouSource>, because: Vec<BecauseYouPlayed>, loading: bool) -> ForYouSnapshot {
        ForYouSnapshot {
            version: 1,
            sources,
            because,
            because_loading: loading,
            because_refreshed_at_ms: None,
        }
    }

    fn because(artist: &str) -> BecauseYouPlayed {
        BecauseYouPlayed {
            artist: artist.into(),
            items: vec![item("a"), item("b"), item("c")],
        }
    }

    #[test]
    fn each_source_shows_its_items_a_placeholder_or_its_error() {
        let s = snapshot(
            vec![
                source("kept", 3, true, None),
                source("loading", 0, true, None),
                source("failed", 0, false, Some("No answer")),
                source("nothing", 0, false, None),
            ],
            Vec::new(),
            false,
        );
        let shown = shelves(&s);
        let bodies: Vec<(&str, Body)> = shown
            .iter()
            .map(|shelf| match shelf {
                Shelf::Source(source, body) => (source.plugin.as_str(), *body),
                other => panic!("{other:?}"),
            })
            .collect();
        // A source with nothing to show has no shelf.
        assert_eq!(
            bodies,
            vec![
                ("kept", Body::Items),
                ("loading", Body::Placeholder),
                ("failed", Body::Error("No answer")),
            ]
        );
    }

    #[test]
    fn because_you_played_follows_with_two_placeholders_while_it_is_made() {
        let s = snapshot(vec![source("a", 2, false, None)], Vec::new(), true);
        let shown = shelves(&s);
        assert_eq!(shown.len(), 3);
        assert!(matches!(shown[0], Shelf::Source(..)));
        assert_eq!(&shown[1..], &[Shelf::Placeholder, Shelf::Placeholder]);
        // Kept shelves show while new ones are made, without placeholders.
        let s = snapshot(Vec::new(), vec![because("Nina"), because("Ola")], true);
        let artists: Vec<&str> = shelves(&s)
            .iter()
            .map(|shelf| match shelf {
                Shelf::Because(b) => b.artist.as_str(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(artists, vec!["Nina", "Ola"]);
    }

    #[test]
    fn nothing_for_you_yet_only_when_nothing_shows_or_loads() {
        assert!(shelves(&snapshot(Vec::new(), Vec::new(), false)).is_empty());
        assert!(shelves(&snapshot(vec![source("idle", 0, false, None)], Vec::new(), false)).is_empty());
        assert!(!shelves(&snapshot(vec![source("busy", 0, true, None)], Vec::new(), false)).is_empty());
        assert!(!shelves(&snapshot(Vec::new(), Vec::new(), true)).is_empty());
    }

    #[test]
    fn updated_shows_for_kept_items_that_are_not_loading() {
        let now = 1_000 + 5 * 60_000;
        assert_eq!(updated(&source("a", 2, false, None), now), Some(Age::Minutes(5)));
        assert_eq!(updated(&source("a", 2, true, None), now), None);
        assert_eq!(updated(&source("a", 0, false, Some("x")), now), None);
        let mut never = source("a", 2, false, None);
        never.refreshed_at_ms = None;
        assert_eq!(updated(&never, now), None);
        // At least a minute; hours and days beyond.
        assert_eq!(
            updated(&source("a", 1, false, None), 1_000),
            Some(Age::Minutes(1))
        );
        assert_eq!(
            updated(&source("a", 1, false, None), 1_000 + 3 * 3_600_000),
            Some(Age::Hours(3))
        );
    }

    #[test]
    fn a_new_version_of_the_same_shelves_is_the_same() {
        let a = snapshot(vec![source("a", 2, false, None)], vec![because("Nina")], false);
        let mut b = a.clone();
        b.version = 2;
        assert!(same_shelves(&a, &b));
        b.because_loading = true;
        assert!(!same_shelves(&a, &b));
        let mut c = a.clone();
        c.sources[0].loading = true;
        assert!(!same_shelves(&a, &c));
    }
}
