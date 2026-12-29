//! Radio in the app (docs/ui.md, "Radio"; ADR-0035): Start Radio and Stop
//! Radio, For You's card, and the line over the queue that says "Playing
//! from Radio". The core picks the songs and keeps the queue filled; the
//! widgets follow its `Radio` slice (`logic::radio`).

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use jf_core::{Command, CommandId};

use crate::logic::radio::{self, CardAction, CardText};
use crate::ui::i18n::tr;
use crate::ui::pages::heading;
use crate::ui::state::{Change, app};
use crate::ui::widgets::buttons::{self, Circle, pill, small_pill};
use crate::ui::widgets::glyph::Glyph;

thread_local! {
    /// The latest Start Radio commands, whose refusals are worded here.
    static STARTS: RefCell<Vec<CommandId>> = const { RefCell::new(Vec::new()) };
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Start Radio: the queue becomes Radio's. When the core cannot start it,
/// a toast says why in the app's words.
pub fn start() {
    let a = app();
    if !LISTENING.with(|l| l.replace(true)) {
        a.listen(|change| {
            if let Change::Failed(id, message) = change
                && STARTS.with(|s| {
                    let mut s = s.borrow_mut();
                    let found = s.iter().position(|x| x == id);
                    found.map(|i| s.remove(i)).is_some()
                })
            {
                app().toast(&refusal(message));
            }
        });
    }
    let id = a.send_quiet(Command::StartRadio);
    STARTS.with(|s| {
        let mut s = s.borrow_mut();
        s.push(id);
        if s.len() > 8 {
            s.remove(0);
        }
    });
}

/// Stop Radio: its songs still to come leave the queue.
pub fn stop() {
    app().send(Command::StopRadio);
}

/// The core's refusals, in the app's words.
fn refusal(message: &str) -> String {
    match message {
        "Like a few songs, then start Radio." => tr("Like a few songs, then start Radio."),
        "You're offline, and none of your liked songs is on this device." => {
            tr("You're offline, and none of your liked songs is on this device.")
        }
        other => other.to_owned(),
    }
}

/// For You's Radio card: its glyph, "Radio", a line, and Start Radio or Stop
/// Radio (none while there is nothing to start from).
pub fn card() -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    root.add_css_class("card");
    root.add_css_class("radio-card");
    root.set_margin_bottom(12);
    let glyph = Glyph::new("radio", 24);
    glyph.set_margin_start(12);
    glyph.set_valign(gtk::Align::Center);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    text.set_margin_top(12);
    text.set_margin_bottom(12);
    let title = heading(&tr("Radio"));
    title.set_margin_top(0);
    let line = gtk::Label::builder().xalign(0.0).wrap(true).build();
    line.add_css_class("dim-label");
    text.append(&title);
    text.append(&line);
    let start_button = pill(&tr("Start Radio"), "radio", true);
    start_button.connect_clicked(|_| start());
    let stop_button = pill(&tr("Stop Radio"), "stop", false);
    stop_button.connect_clicked(|_| stop());
    for b in [&start_button, &stop_button] {
        b.set_valign(gtk::Align::Center);
        b.set_margin_end(12);
    }
    root.append(&glyph);
    root.append(&text);
    root.append(&start_button);
    root.append(&stop_button);
    let show = move || {
        let (words, action) = radio::card(&app().radio.borrow());
        line.set_label(&match words {
            CardText::Playing => tr("Playing from Radio"),
            CardText::About => tr("Songs like your favourites, from your library and your sources."),
            CardText::LikeFirst => tr("Like a few songs, then start Radio."),
        });
        start_button.set_visible(action == CardAction::Start);
        stop_button.set_visible(action == CardAction::Stop);
    };
    show();
    app().listen_for(&root, move |change| {
        if matches!(change, Change::Radio) {
            show();
        }
    });
    root
}

/// The queue's "Playing from Radio" with Stop Radio, while Radio plays.
pub fn banner() -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    root.add_css_class("radio-banner");
    root.update_property(&[gtk::accessible::Property::Label(&tr("Playing from Radio"))]);
    let label = gtk::Label::builder()
        .label(tr("Playing from Radio"))
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    label.add_css_class("dim-label");
    let stop_button = small_pill(&tr("Stop Radio"));
    stop_button.connect_clicked(|_| stop());
    root.append(&Glyph::new("radio", 18));
    root.append(&label);
    root.append(&stop_button);
    let show = {
        let root = root.downgrade();
        move || {
            if let Some(root) = root.upgrade() {
                root.set_visible(radio::playing(&app().radio.borrow()));
            }
        }
    };
    show();
    app().listen_for(&root, move |change| {
        if matches!(change, Change::Radio) {
            show();
        }
    });
    root
}

/// The player bar's Radio glyph while Radio plays: "Playing from Radio",
/// opening the queue.
pub fn bar_button() -> gtk::Button {
    let b = buttons::icon(Circle::Bar, "radio", &tr("Playing from Radio"));
    b.set_action_name(Some("app.queue"));
    let show = {
        let b = b.downgrade();
        move || {
            if let Some(b) = b.upgrade() {
                b.set_visible(radio::playing(&app().radio.borrow()));
            }
        }
    };
    show();
    app().listen_for(&b, move |change| {
        if matches!(change, Change::Radio) {
            show();
        }
    });
    b
}
