//! A Shuffle that gathers a source's whole list first (ADR-0044): while
//! more pages are to come, a toast says how far it got ("Loading Songs…
//! 1,200 of 3,000") with Cancel; once the list plays, a longer list than the
//! core gathers says "Shuffling the first 5,000 songs.". The core gathers;
//! `logic::refresh::gathering` says what the toast shows.

use std::cell::RefCell;

use adw::prelude::*;
use jf_core::{Command, CommandId};

use crate::logic::format::count;
use crate::logic::refresh::{self, Gathering};
use crate::ui::i18n::{tr, trf, trn};
use crate::ui::state::{Change, app};

thread_local! {
    /// The gathering shown, and its toast.
    static SHOWN: RefCell<Option<(CommandId, adw::Toast)>> = const { RefCell::new(None) };
}

/// Follows the core's gatherings for the whole run.
pub fn follow() {
    app().listen(|change| {
        if let Change::CollectionLoading(loading) = change {
            show(loading.request, refresh::gathering(loading));
        }
    });
}

fn show(request: CommandId, gathering: Gathering) {
    let text = match gathering {
        Gathering::Loading(loaded) => trf("Loading Songs… {loaded}", &[("loaded", &count(loaded as u64))]),
        Gathering::LoadingOf(loaded, total) => trf(
            "Loading Songs… {loaded} of {total}",
            &[("loaded", &count(loaded as u64)), ("total", &count(total as u64))],
        ),
        Gathering::Done { capped } => {
            let shown = SHOWN.with(|s| {
                let mut s = s.borrow_mut();
                match s.as_ref() {
                    Some((id, _)) if *id == request => s.take(),
                    _ => None,
                }
            });
            if let Some((_, toast)) = shown {
                toast.dismiss();
            }
            if let Some(n) = capped {
                app().toast(&trn(
                    "Shuffling the first {n} song.",
                    "Shuffling the first {n} songs.",
                    n as u64,
                ));
            }
            return;
        }
    };
    let existing = SHOWN.with(|s| {
        s.borrow()
            .as_ref()
            .filter(|(id, _)| *id == request)
            .map(|(_, toast)| toast.clone())
    });
    if let Some(toast) = existing {
        toast.set_title(&text);
        return;
    }
    // A newer gathering replaces the one shown.
    if let Some((_, old)) = SHOWN.with(|s| s.borrow_mut().take()) {
        old.dismiss();
    }
    let toast = adw::Toast::builder()
        .title(text)
        .timeout(0)
        .button_label(tr("Cancel"))
        .build();
    toast.connect_button_clicked(move |_| {
        app().send(Command::CancelCollectionLoading { request });
    });
    toast.connect_dismissed(move |_| {
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            if s.as_ref().is_some_and(|(id, _)| *id == request) {
                s.take();
            }
        });
    });
    app().show_toast(&toast);
    SHOWN.with(|s| *s.borrow_mut() = Some((request, toast)));
}
