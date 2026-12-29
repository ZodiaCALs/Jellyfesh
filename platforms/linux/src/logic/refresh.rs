//! Refresh and whole lists (ADR-0044): what each place's Refresh asks the
//! core to reload, and what the notice of a Shuffle that gathers a source's
//! whole list says. The core does the reloading and the gathering; this only
//! decides what to ask for and what to show.

use jf_core::{CollectionLoadingUpdate, RefreshPage};

use crate::logic::nav::Section;

/// What a sidebar place's Refresh asks the core for: its page kind (Home
/// shows For You on phones), or nothing for places that show no library or
/// source content (Downloads, Sources' list, Settings). Search's depends on
/// its words ([`search`]).
pub fn section(section: Section, phone: bool) -> Option<RefreshPage> {
    Some(match section {
        Section::Home => RefreshPage::Home { for_you: phone },
        Section::ForYou => RefreshPage::ForYou,
        Section::Albums => RefreshPage::Albums,
        Section::Artists => RefreshPage::Artists,
        Section::Songs => RefreshPage::Songs,
        Section::Playlists => RefreshPage::Playlists,
        Section::Favourites => RefreshPage::Favourites,
        Section::Downloads | Section::Search | Section::Sources | Section::Settings => return None,
    })
}

/// Search's Refresh: the same words searched again, every source afresh;
/// nothing while the field is empty.
pub fn search(query: &str, scope: jf_core::SearchScope) -> Option<RefreshPage> {
    let query = query.trim();
    (!query.is_empty()).then(|| RefreshPage::Search {
        query: query.to_owned(),
        scope,
    })
}

/// What the gathering notice says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gathering {
    /// "Loading Songs… {loaded}", with Cancel.
    Loading(usize),
    /// "Loading Songs… {loaded} of {total}", with Cancel.
    LoadingOf(usize, usize),
    /// Gathering ended: the notice goes; with `capped`, "Shuffling the first
    /// {n} songs." says how many play.
    Done { capped: Option<usize> },
}

/// The notice for what the core said about a gathering.
pub fn gathering(loading: &CollectionLoadingUpdate) -> Gathering {
    if loading.done {
        return Gathering::Done {
            capped: loading.capped.then_some(loading.limit),
        };
    }
    match loading.total {
        // A total under what came is the source's mistake: the count alone.
        Some(total) if total >= loading.loaded => {
            Gathering::LoadingOf(loading.loaded, total.min(loading.limit))
        }
        _ => Gathering::Loading(loading.loaded),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{CommandId, SearchScope};

    fn loading(loaded: usize, total: Option<usize>, done: bool, capped: bool) -> CollectionLoadingUpdate {
        CollectionLoadingUpdate {
            request: CommandId(4),
            loaded,
            total,
            limit: 5_000,
            done,
            capped,
            notice: None,
        }
    }

    #[test]
    fn places_ask_for_their_page() {
        assert_eq!(
            section(Section::Home, true),
            Some(RefreshPage::Home { for_you: true })
        );
        assert_eq!(
            section(Section::Home, false),
            Some(RefreshPage::Home { for_you: false })
        );
        assert_eq!(section(Section::Favourites, false), Some(RefreshPage::Favourites));
        assert_eq!(section(Section::Songs, false), Some(RefreshPage::Songs));
        for none in [
            Section::Downloads,
            Section::Sources,
            Section::Settings,
            Section::Search,
        ] {
            assert_eq!(section(none, false), None);
        }
    }

    #[test]
    fn search_refreshes_its_words() {
        assert_eq!(search("  ", SearchScope::All), None);
        assert_eq!(
            search(" rain ", SearchScope::All),
            Some(RefreshPage::Search {
                query: "rain".into(),
                scope: SearchScope::All
            })
        );
    }

    #[test]
    fn the_notice_counts_up_then_goes() {
        assert_eq!(
            gathering(&loading(200, None, false, false)),
            Gathering::Loading(200)
        );
        assert_eq!(
            gathering(&loading(200, Some(450), false, false)),
            Gathering::LoadingOf(200, 450)
        );
        // A list longer than the limit counts to the limit.
        assert_eq!(
            gathering(&loading(1_000, Some(9_000), false, false)),
            Gathering::LoadingOf(1_000, 5_000)
        );
        assert_eq!(
            gathering(&loading(600, Some(500), false, false)),
            Gathering::Loading(600)
        );
        assert_eq!(
            gathering(&loading(450, Some(450), true, false)),
            Gathering::Done { capped: None }
        );
        assert_eq!(
            gathering(&loading(5_000, Some(9_000), true, true)),
            Gathering::Done { capped: Some(5_000) }
        );
    }
}
