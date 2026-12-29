//! The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): where
//! Jellyfesh is installed, what is free, what Jellyfesh Pro adds and how
//! this build unlocks it, privacy in short, and the Licence Agreement,
//! Privacy Policy and Terms of Sale as links to the website. It opens once
//! at launch while the core's `welcome_seen` is off, and closing it turns
//! that on; Settings › About › Welcome Guide… opens it again
//! (`logic::welcome` decides what it says).

use adw::prelude::*;

use crate::logic::welcome::{self, CodeCheck, Location, ProLine};
use crate::ui::i18n::tr;
use crate::ui::state::app;

/// Opens the guide when the core's settings say it has not been seen.
pub fn present_if_due() {
    let due = welcome::due(&app().settings.borrow());
    if due {
        present();
    }
}

/// Where the running app is installed: the executable, or in a Flatpak the
/// app's folder on the host.
fn location() -> Option<Location> {
    let exe = std::env::current_exe().ok();
    let flatpak_info = std::fs::read_to_string("/.flatpak-info").ok();
    welcome::location(exe.as_deref(), flatpak_info.as_deref())
}

/// A section's heading.
fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    label.add_css_class("heading");
    label.add_css_class("welcome-heading");
    label
}

/// A paragraph of the guide.
fn text(text: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
    label.add_css_class("welcome-text");
    label
}

/// The line that says how Pro is unlocked.
fn pro_line(line: ProLine) -> String {
    match line {
        ProLine::Preview => tr("Pro features are free in this preview build."),
        ProLine::Code => tr("Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…"),
        ProLine::Store => tr("Buy it in Settings › Extensions › Jellyfesh Pro."),
        ProLine::StoreCopies => {
            tr("App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code.")
        }
    }
}

/// The guide, over the main window.
pub fn present() {
    let a = app();
    let dialog = adw::Dialog::builder()
        .title(tr("Welcome to Jellyfesh"))
        .content_width(480)
        .content_height(640)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.add_css_class("welcome-sheet");

    let title = gtk::Label::builder()
        .label(tr("Welcome to Jellyfesh"))
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    title.add_css_class("title-1");
    body.append(&title);
    let intro = gtk::Label::builder()
        .label(tr("An elegant, lightweight music player."))
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    intro.add_css_class("pro-pitch");
    body.append(&intro);

    if let Some(place) = location() {
        body.append(&heading(&tr("Where Jellyfesh Is Installed")));
        body.append(&text(&tr("Jellyfesh is installed here:")));
        let (path, flatpak) = match place {
            Location::Executable(path) => (Some(path), false),
            Location::Flatpak(path) => (path, true),
        };
        if let Some(path) = path {
            let shown = gtk::Label::builder()
                .label(path.display().to_string())
                .xalign(0.0)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::Char)
                .selectable(true)
                .build();
            shown.add_css_class("monospace");
            shown.add_css_class("welcome-path");
            body.append(&shown);
        }
        if flatpak {
            body.append(&text(&tr("Installed with Flatpak.")));
        }
        body.append(&text(&tr(
            "Your library and settings are kept apart from the app, so they stay when you remove or move it.",
        )));
    }

    body.append(&heading(&tr("What’s Free")));
    body.append(&text(&tr(
        "Everything but Jellyfesh Pro: your library and sources, lyrics, Radio, downloads, the equalizer and every setting.",
    )));

    body.append(&heading(&tr("Jellyfesh Pro")));
    body.append(&text(&tr(
        "AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.",
    )));
    for line in welcome::pro_lines(&a.pro.borrow()) {
        body.append(&text(&pro_line(line)));
    }

    body.append(&heading(&tr("Privacy")));
    body.append(&text(&tr(
        "No account, no analytics, no tracking: your library, settings and sign-ins stay on this device.",
    )));
    body.append(&text(&match welcome::code_check(&a.pro.borrow()) {
        CodeCheck::List => tr(
            "A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; without a code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you first.",
        ),
        CodeCheck::Server => tr(
            "If you enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro server, which keeps its details and your IP address to enforce the code’s device limit. Without a code, nothing is downloaded.",
        ),
    }));
    if let Some(links) = crate::ui::pro::legal_links(true) {
        body.append(&links);
    }

    let done = gtk::Button::with_label(&tr("Continue"));
    done.add_css_class("suggested-action");
    done.set_halign(gtk::Align::Center);
    let weak = dialog.downgrade();
    done.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });
    body.append(&done);
    dialog.set_default_widget(Some(&done));

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .focusable(true)
        .child(&body)
        .build();
    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    view.add_top_bar(&header);
    view.set_content(Some(&scroller));
    dialog.set_child(Some(&view));
    // Opened, the guide has the keys itself: they scroll it, and Return is Continue. The first
    // control would take them otherwise, which is the path, all of it selected.
    dialog.set_focus(Some(&scroller));
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|keys, key, _, _| {
        let goes_on = matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter);
        if goes_on && let Some(guide) = keys.widget() {
            guide.activate_default();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    scroller.add_controller(keys);
    // Closed by Continue, the close button or Escape: the guide has been seen
    // (the core keeps it so; About opens it again).
    dialog.connect_closed(|_| {
        app().update_settings(|s| s.welcome_seen = true);
    });
    let parent = a.window.borrow().upgrade();
    dialog.present(parent.as_ref());
}
