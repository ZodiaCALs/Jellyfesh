//! A source's whole list being gathered (ADR-0044): while more pages are to
//! come, a toast says how far it got ("Loading Songs… 1,200 of 3,000") with
//! Cancel; once the list plays, a longer list than the core gathers says
//! "Shuffling the first 5,000 songs.". While its service is busy the toast says
//! that too, and a list that ended early offers Load the Rest (ADR-0053;
//! docs/busy-sources.md). The core gathers and waits;
//! `logic::refresh::gathering` says what the toast shows.

use std::cell::RefCell;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, CommandId, RefreshPage};

use crate::logic::format::count as number;
use crate::logic::refresh::{self, Count, Ended, Gathering, Waits};
use crate::ui::i18n::{tr, trf, trn};
use crate::ui::state::{Change, app};
use crate::ui::window::{SizeWatch, size_changes};

/// How long a notice stays that offers Load the Rest, in seconds. It waits
/// while the pointer or the focus is on it.
const LEFT_S: u32 = 10;

/// The gathering shown.
struct Shown {
    request: CommandId,
    /// It offers Load the Rest, not Cancel.
    left: bool,
    toast: adw::Toast,
    words: gtk::Box,
    /// How far it got, and why it waits or ended under that.
    count: gtk::Label,
    line: gtk::Label,
    /// The line as a screen reader heard it: the count is not read each time.
    said: String,
    _size: Option<SizeWatch>,
}

impl Shown {
    /// The words at the width the window leaves them now. A toast is as high as
    /// its words are at the width they ask for, so in a narrow window they must
    /// ask for no more.
    fn fit(&self) {
        let window = app().window.borrow().upgrade().map_or(0, |w| w.width());
        let natural = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).1;
        // What stands beside them, once the toast is there to say it.
        let beside = toast_of(&self.words).map_or(190, |t| natural(&t) - natural(self.words.upcast_ref()));
        let room = (window - beside).clamp(120, 500);
        for label in [&self.count, &self.line] {
            // As a label counts it.
            let font = label.pango_context().metrics(None, None);
            let character = font.approximate_char_width().max(font.approximate_digit_width());
            label.set_max_width_chars(room * gtk::pango::SCALE / character.max(1));
        }
    }
}

/// The toast's own widget, which is libadwaita's, around its words.
fn toast_of(words: &gtk::Box) -> Option<gtk::Widget> {
    let mut around = words.parent();
    while let Some(widget) = around {
        if widget.css_name() == "toast" {
            return Some(widget);
        }
        around = widget.parent();
    }
    None
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

/// Follows the core's gatherings for the whole run.
pub fn follow() {
    app().listen(|change| {
        if let Change::CollectionLoading(loading) = change {
            show(loading.request, &refresh::gathering(loading));
        }
    });
}

/// "Loading Songs… 1,200 of 3,000".
fn loading_text(count: Count) -> String {
    let loaded = number(count.loaded as u64);
    match count.of {
        Some(total) => trf(
            "Loading Songs… {loaded} of {total}",
            &[("loaded", &loaded), ("total", &number(total as u64))],
        ),
        None => trf("Loading Songs… {loaded}", &[("loaded", &loaded)]),
    }
}

/// "1,200 of 3,000 songs are in the queue."
fn queue_text(count: Count) -> String {
    match count.of {
        Some(total) => trf(
            "{loaded} of {total} songs are in the queue.",
            &[
                ("loaded", &number(count.loaded as u64)),
                ("total", &number(total as u64)),
            ],
        ),
        None => trn(
            "{n} song is in the queue.",
            "{n} songs are in the queue.",
            count.loaded as u64,
        ),
    }
}

fn waits_text(waits: &Waits) -> String {
    match waits {
        Waits::Busy(service) => trf(
            "{service} is busy. The rest will load by itself.",
            &[("service", service)],
        ),
        Waits::Unreachable(service) => trf(
            "{service} can’t be reached. The rest will load by itself.",
            &[("service", service)],
        ),
    }
}

fn ended_text(why: &Ended) -> String {
    match why {
        Ended::Waiting => tr("The rest will load when the next song starts."),
        // Nothing to translate: the source's name and its words.
        Ended::Failed { service, error } => format!("{service}: {error}"),
    }
}

fn show(request: CommandId, gathering: &Gathering) {
    let (count, line, left) = match gathering {
        Gathering::Loading { count, waits } => {
            (count.map(loading_text), waits.as_ref().map(waits_text), false)
        }
        Gathering::Left { count, why } => (Some(queue_text(*count)), Some(ended_text(why)), true),
        Gathering::Done { capped } => {
            let shown = SHOWN.with(|s| s.borrow_mut().take_if(|s| s.request == request));
            if let Some(shown) = shown {
                shown.toast.dismiss();
            }
            if let Some(n) = capped {
                app().toast(&trn(
                    "Shuffling the first {n} song.",
                    "Shuffling the first {n} songs.",
                    *n as u64,
                ));
            }
            return;
        }
    };
    let (count, line) = (count.unwrap_or_default(), line.unwrap_or_default());
    let known = SHOWN.with(|s| {
        s.borrow()
            .as_ref()
            .is_some_and(|s| s.request == request && s.left == left)
    });
    if !known {
        // Another list, or an end with another button, replaces the one shown.
        if let Some(old) = SHOWN.with(|s| s.borrow_mut().take()) {
            old.toast.dismiss();
        }
        let shown = notice(request, left);
        app().show_toast(&shown.toast);
        SHOWN.with(|s| *s.borrow_mut() = Some(shown));
    }
    let news = SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let shown = s.as_mut()?;
        for (label, text) in [(&shown.count, &count), (&shown.line, &line)] {
            label.set_label(text);
            label.set_visible(!text.is_empty());
        }
        let words = if line.is_empty() || left {
            [count.as_str(), &line].join(" ").trim().to_owned()
        } else {
            line.clone()
        };
        // A count that only goes on is no news.
        let news = !known || (shown.said != words && !line.is_empty());
        news.then(|| {
            shown.said.clone_from(&words);
            words
        })
    });
    if let (Some(news), Some(toasts)) = (news, app().toasts.borrow().upgrade()) {
        toasts.announce(&news, gtk::AccessibleAnnouncementPriority::Low);
    }
}

fn fit_shown() {
    SHOWN.with(|s| s.borrow().iter().for_each(Shown::fit));
}

/// A toast for the gathering, without its words.
fn notice(request: CommandId, left: bool) -> Shown {
    let label = |class: &str| {
        let label = gtk::Label::builder().xalign(0.0).wrap(true).build();
        label.add_css_class(class);
        label
    };
    let (count, line) = (label("notice-title"), label("notice-line"));
    let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
    words.add_css_class("notice-words");
    // A toast is a capsule, whose ends would cut into more than two lines.
    words.connect_map(|words| {
        if let Some(toast) = toast_of(words) {
            toast.add_css_class("notice");
            // The words get higher, not the button's shorter.
            let mut child = toast.first_child();
            while let Some(part) = child {
                if let Some(button) = part.downcast_ref::<gtk::Button>() {
                    button.set_can_shrink(false);
                }
                child = part.next_sibling();
            }
        }
        glib::idle_add_local_once(fit_shown);
    });
    words.append(&count);
    words.append(&line);
    let toast = adw::Toast::builder()
        .custom_title(&words)
        .timeout(if left { LEFT_S } else { 0 })
        .button_label(if left { tr("Load the Rest") } else { tr("Cancel") })
        .build();
    toast.connect_button_clicked(move |_| {
        if left {
            // Any Refresh goes on with a list that was left; this one asks for
            // nothing else.
            app().send_quiet(Command::Refresh {
                page: RefreshPage::Songs,
            });
        } else {
            app().send(Command::CancelCollectionLoading { request });
        }
    });
    toast.connect_dismissed(|toast| {
        SHOWN.with(|s| {
            // Another one may be there by now, for the same list too.
            s.borrow_mut().take_if(|s| s.toast == *toast);
        });
    });
    let shown = Shown {
        request,
        left,
        toast,
        words,
        count,
        line,
        said: String::new(),
        _size: size_changes(fit_shown),
    };
    shown.fit();
    shown
}
