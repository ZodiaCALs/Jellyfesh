//! Refresh and whole lists (ADR-0044): what each place's Refresh asks the
//! core to reload, and what the notice of a source's whole list being gathered
//! says, also when its service is busy (ADR-0053). The core does the reloading,
//! the gathering and the waiting; this only decides what to ask for and what to
//! show.

use jf_core::{CollectionLoadingUpdate, ListNotice, RefreshPage};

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

/// How many songs of a list came, and of how many when the source says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub loaded: usize,
    pub of: Option<usize>,
}

/// What a list that still loads waits for: its service, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waits {
    /// "{service} is busy. The rest will load by itself."
    Busy(String),
    /// "{service} can’t be reached. The rest will load by itself."
    Unreachable(String),
}

/// Why a list ended before its last song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The service kept it waiting: "The rest will load when the next song
    /// starts."
    Waiting,
    /// "{service}: {error}", in the source's words.
    Failed { service: String, error: String },
}

/// What the gathering notice says (docs/busy-sources.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gathering {
    /// "Loading Songs… {loaded} of {total}", with Cancel, and what the list
    /// waits for under it; that alone while nothing came yet.
    Loading {
        count: Option<Count>,
        waits: Option<Waits>,
    },
    /// "{loaded} of {total} songs are in the queue.", why under it, and Load
    /// the Rest. It goes by itself.
    Left { count: Count, why: Ended },
    /// Gathering ended: the notice goes; with `capped`, "Shuffling the first
    /// {n} songs." says how many play.
    Done { capped: Option<usize> },
}

/// The notice for what the core said about a gathering.
pub fn gathering(loading: &CollectionLoadingUpdate) -> Gathering {
    let count = Count {
        loaded: loading.loaded,
        // A total under what came is the source's mistake: the count alone.
        of: loading
            .total
            .filter(|total| *total >= loading.loaded)
            .map(|total| total.min(loading.limit)),
    };
    let waits = match &loading.notice {
        Some(ListNotice::Failed { service, error }) => {
            return Gathering::Left {
                count,
                why: Ended::Failed {
                    service: service.clone(),
                    error: error.clone(),
                },
            };
        }
        Some(ListNotice::Busy { service }) => Some(Waits::Busy(service.clone())),
        Some(ListNotice::Unreachable { service }) => Some(Waits::Unreachable(service.clone())),
        None => None,
    };
    match (loading.done, waits) {
        (true, Some(_)) => Gathering::Left {
            count,
            why: Ended::Waiting,
        },
        (true, None) => Gathering::Done {
            capped: loading.capped.then_some(loading.limit),
        },
        (false, waits) => Gathering::Loading {
            count: Some(count).filter(|c| c.loaded > 0 || waits.is_none()),
            waits,
        },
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

    fn with(notice: ListNotice, loaded: usize, total: Option<usize>, done: bool) -> Gathering {
        gathering(&CollectionLoadingUpdate {
            notice: Some(notice),
            ..loading(loaded, total, done, false)
        })
    }

    fn counts(loaded: usize, of: Option<usize>) -> Gathering {
        Gathering::Loading {
            count: Some(Count { loaded, of }),
            waits: None,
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
        assert_eq!(gathering(&loading(200, None, false, false)), counts(200, None));
        assert_eq!(
            gathering(&loading(200, Some(450), false, false)),
            counts(200, Some(450))
        );
        assert_eq!(gathering(&loading(0, None, false, false)), counts(0, None));
        // A list longer than the limit counts to the limit.
        assert_eq!(
            gathering(&loading(1_000, Some(9_000), false, false)),
            counts(1_000, Some(5_000))
        );
        assert_eq!(
            gathering(&loading(600, Some(500), false, false)),
            counts(600, None)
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

    #[test]
    fn a_list_that_waits_says_for_what_and_keeps_its_count() {
        let busy = || ListNotice::Busy {
            service: "NetEase Cloud Music".into(),
        };
        assert_eq!(
            with(busy(), 340, Some(1_200), false),
            Gathering::Loading {
                count: Some(Count {
                    loaded: 340,
                    of: Some(1_200)
                }),
                waits: Some(Waits::Busy("NetEase Cloud Music".into())),
            }
        );
        // Nothing came yet: only what it waits for.
        let unreachable = ListNotice::Unreachable {
            service: "Navidrome".into(),
        };
        assert_eq!(
            with(unreachable, 0, Some(1_200), false),
            Gathering::Loading {
                count: None,
                waits: Some(Waits::Unreachable("Navidrome".into())),
            }
        );
    }

    #[test]
    fn a_list_that_ended_early_says_how_much_of_it_plays() {
        let count = Count {
            loaded: 340,
            of: Some(1_200),
        };
        let busy = ListNotice::Busy {
            service: "NetEase Cloud Music".into(),
        };
        assert_eq!(
            with(busy, 340, Some(1_200), true),
            Gathering::Left {
                count,
                why: Ended::Waiting
            }
        );
        let failed = |done| {
            let notice = ListNotice::Failed {
                service: "QQ Music".into(),
                error: "you need to log in".into(),
            };
            with(notice, 340, Some(1_200), done)
        };
        assert_eq!(
            failed(true),
            Gathering::Left {
                count,
                why: Ended::Failed {
                    service: "QQ Music".into(),
                    error: "you need to log in".into()
                }
            }
        );
        assert_eq!(failed(false), failed(true), "waiting does not mend it");
    }
}
