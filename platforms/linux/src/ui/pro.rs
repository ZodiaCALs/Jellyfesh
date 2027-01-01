//! Jellyfesh Pro (ADR-0021, ADR-0032; docs/ui.md "AI Lyrics, Customize and
//! Pro"): the Pro sheet, which any Pro action opens while Pro is inactive,
//! Enter Code…, Check Again and Remove Code…. Linux sells nothing through a
//! store: Pro comes from a code, or a Pro Preview build. The core checks
//! codes against the owner's list and says whether Pro is active (the `Pro`
//! slice); `logic::pro` picks the words.

use adw::prelude::*;
use jf_core::{CodeProblem, Command};

use crate::logic::pro::{self, Checked, CodeProblemWords, Entry, Sent, Status};
use crate::ui::i18n::{tr, trf};
use crate::ui::state::{Change, app, spawn};

/// A refused code's message.
pub fn code_problem_text(problem: CodeProblemWords) -> String {
    match problem {
        CodeProblemWords::Malformed => tr("That doesn’t look like a Jellyfesh code."),
        CodeProblemWords::NotListed => {
            tr("This code isn’t valid. If you just got it, try again in a few minutes.")
        }
        CodeProblemWords::Offline => tr("Couldn’t check the code: connect to the internet and try again."),
        CodeProblemWords::Unavailable => {
            tr("Couldn’t check the code: Jellyfesh couldn’t get the code list. Try again later.")
        }
        CodeProblemWords::Invalid => tr(
            "Couldn’t check the code: the code list couldn’t be verified. Update Jellyfesh, then try again.",
        ),
        CodeProblemWords::Limit { devices } => trf(
            "This code has reached its device limit ({count}). Remove it from one of its devices, or ask the seller to sign one out.",
            &[(
                "count",
                &devices.map_or_else(|| "?".to_owned(), |n| n.to_string()),
            )],
        ),
        CodeProblemWords::Expired => tr("This code has expired."),
        CodeProblemWords::Taken => tr("This code belongs to another account. Sign in to that one."),
    }
}

/// The line under the status while a code with an expiry works.
pub fn expiry_text(last_ms: i64) -> String {
    trf("This code works until {date}.", &[("date", &date(last_ms))])
}

/// The line under the status while this device should be signed in.
pub fn sign_in_text(until_ms: i64) -> String {
    trf(
        "Sign in this device by {date} to keep Pro on.",
        &[("date", &date(until_ms))],
    )
}

/// What entering a code sends (ADR-0043 §7).
pub fn sent_text(sent: Sent) -> String {
    match sent {
        Sent::Server => tr(
            "Entering a code signs this device in with the Jellyfesh Pro server: Jellyfesh sends it a fingerprint of the code (never the code), a random ID for this installation, the device’s system and model, and the Jellyfesh version, and the server sees your IP address and approximate location. Checks at launch ask it again. Remove Code signs this device out.",
        ),
        Sent::List => tr(
            "Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first.",
        ),
    }
}

/// A date in the app's language.
pub fn date(ms: i64) -> String {
    gtk::glib::DateTime::from_unix_local(ms.div_euclid(1_000))
        .map(|day| crate::ui::i18n::date(&day))
        .unwrap_or_default()
}

/// The device's offset from UTC, in seconds.
pub fn utc_offset_s() -> i64 {
    gtk::glib::DateTime::now_local()
        .map(|d| d.utc_offset().as_seconds())
        .unwrap_or(0)
}

/// The Jellyfesh Pro group's status line.
pub fn status_text(status: &Status) -> String {
    match status {
        Status::Preview => tr("Pro features are free in this preview build."),
        Status::Purchased => tr("Jellyfesh Pro · Purchased"),
        Status::On {
            suffix,
            checked: Checked::Today,
            signed_in: false,
        } => trf(
            "Pro is on · code …-{suffix} · checked today",
            &[("suffix", suffix)],
        ),
        Status::On {
            suffix,
            checked: Checked::On(at),
            signed_in: false,
        } => trf(
            "Pro is on · code …-{suffix} · checked {date}",
            &[("suffix", suffix), ("date", &date(*at))],
        ),
        Status::On {
            suffix,
            checked: Checked::Today,
            signed_in: true,
        } => trf(
            "Pro is on · code …-{suffix} · signed in on this device · checked today",
            &[("suffix", suffix)],
        ),
        Status::On {
            suffix,
            checked: Checked::On(at),
            signed_in: true,
        } => trf(
            "Pro is on · code …-{suffix} · signed in on this device · checked {date}",
            &[("suffix", suffix), ("date", &date(*at))],
        ),
        Status::Checking => tr("Checking your code…"),
        Status::Unchecked { until_ms } => trf(
            "Couldn’t check your code; Pro stays on until {date}.",
            &[("date", &date(*until_ms))],
        ),
        Status::Paused(CodeProblem::Offline) => {
            tr("Pro is paused: connect to the internet so Jellyfesh can check your code.")
        }
        Status::Paused(CodeProblem::Unavailable) => {
            tr("Pro is paused: Jellyfesh couldn’t get the code list. Try again later.")
        }
        Status::Paused(CodeProblem::Invalid) => {
            tr("Pro is paused: the code list couldn’t be verified. Update Jellyfesh, then try again.")
        }
        Status::SignIn => tr("Pro is paused: sign in this device to use your code."),
        Status::Removed => tr("This code was removed, so Pro is off."),
        Status::Expired { last_ms } => trf(
            "This code expired on {date}, so Pro is off.",
            &[("date", &date(*last_ms))],
        ),
        Status::SignedOut => tr(
            "This device was signed out of this code, so Pro is off. Enter the code again to sign it back in.",
        ),
        Status::Inactive => tr("AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro."),
    }
}

/// Licence Agreement and Privacy Policy (and Terms of Sale) as links, when
/// the build knows the website that publishes them.
pub fn legal_links(terms_of_sale: bool) -> Option<gtk::Box> {
    let links = crate::ui::about::links()?;
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    row.set_halign(gtk::Align::Center);
    row.add_css_class("legal-links");
    let mut pages = vec![
        (tr("Licence Agreement"), links.licence_agreement),
        (tr("Privacy Policy"), links.privacy_policy),
    ];
    if terms_of_sale {
        pages.push((tr("Terms of Sale"), links.terms_of_sale));
    }
    for (label, url) in pages {
        let b = gtk::LinkButton::with_label(&url, &label);
        b.connect_activate_link(|b| {
            crate::ui::actions::open_link(&b.uri());
            gtk::glib::Propagation::Stop
        });
        row.append(&b);
    }
    Some(row)
}

/// The Pro sheet: what Pro adds, Sign In… and Enter Code… where the build takes
/// them, Not Now, and the legal pages. It closes itself once Pro is active.
pub fn present_sheet() {
    let a = app();
    let dialog = adw::Dialog::builder()
        .title(tr("Jellyfesh Pro"))
        .content_width(420)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.add_css_class("pro-sheet");
    let title = gtk::Label::builder()
        .label(tr("Jellyfesh Pro"))
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    title.add_css_class("title-1");
    body.append(&title);
    let pitch = gtk::Label::builder()
        .label(tr(
            "AI Lyrics makes synced lyrics for any song. AI Sorting groups a playlist by language, singer, style and mood. Customize makes Jellyfesh yours: corners, glass, type, lyrics and layout.",
        ))
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    pitch.add_css_class("pro-pitch");
    body.append(&pitch);
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 8);
    buttons.set_halign(gtk::Align::Center);
    // A code that waits for this device to be signed in comes first.
    let needed = pro::offer(&a.pro.borrow()).is_some_and(|o| o.until_ms.is_none());
    if needed {
        let paused = gtk::Label::builder()
            .label(status_text(&Status::SignIn))
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        body.append(&paused);
        let sign_in = gtk::Button::with_label(&tr("Sign In This Device…"));
        sign_in.add_css_class("suggested-action");
        let weak = dialog.downgrade();
        sign_in.connect_clicked(move |_| {
            if let Some(d) = weak.upgrade() {
                d.close();
            }
            crate::ui::prosignin::present();
        });
        buttons.append(&sign_in);
    }
    // An account comes before a code (ADR-0057).
    let account = crate::logic::account::offers(&a.pro.borrow()).sign_in;
    if account {
        let sign_in = gtk::Button::with_label(&tr("Sign In…"));
        if !needed {
            sign_in.add_css_class("suggested-action");
        }
        let weak = dialog.downgrade();
        sign_in.connect_clicked(move |_| {
            if let Some(d) = weak.upgrade() {
                d.close();
            }
            sign_in_again();
        });
        buttons.append(&sign_in);
    }
    if a.pro.borrow().codes {
        let enter = gtk::Button::with_label(&tr("Enter Code…"));
        if !needed && !account {
            enter.add_css_class("suggested-action");
        }
        let weak = dialog.downgrade();
        enter.connect_clicked(move |_| {
            if let Some(d) = weak.upgrade() {
                d.close();
            }
            enter_code();
        });
        buttons.append(&enter);
    }
    let not_now = gtk::Button::with_label(&tr("Not Now"));
    let weak = dialog.downgrade();
    not_now.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });
    buttons.append(&not_now);
    body.append(&buttons);
    if let Some(links) = legal_links(true) {
        body.append(&links);
    }
    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    view.add_top_bar(&header);
    view.set_content(Some(&body));
    dialog.set_child(Some(&view));
    let weak = dialog.downgrade();
    a.listen_for(&dialog, move |change| {
        if matches!(change, Change::Pro)
            && app().pro.borrow().active
            && let Some(d) = weak.upgrade()
        {
            d.close();
        }
    });
    let parent = a.window.borrow().upgrade();
    crate::ui::popups::present(&dialog, parent.as_ref());
}

/// Sign In…, with the name of the account this device was signed out of, if there is
/// one.
pub fn sign_in_again() {
    let name = app().pro.borrow().account.as_ref().map(|a| a.name.clone());
    crate::ui::account::sign_in(name.as_deref());
}

/// Enter Code: the code, what it sends, Cancel and Activate. Activate reads
/// "Checking…" while the core reads the list; a refused code says why and
/// stays open; an accepted one closes it with "Jellyfesh Pro is on.", or, when
/// this device has to be signed in for it, for the dialog that offers that.
pub fn enter_code() {
    let a = app();
    let dialog = adw::Dialog::builder()
        .title(tr("Enter Code"))
        .content_width(420)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.add_css_class("sign-in");
    let label = gtk::Label::builder().label(tr("Code")).xalign(0.0).build();
    label.add_css_class("heading");
    let entry = gtk::Entry::builder()
        .placeholder_text("XXXXX-XXXXX-XXXXX-XXXXX")
        .input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::UPPERCASE_CHARS)
        .activates_default(true)
        .build();
    entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let problem = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    problem.add_css_class("error");
    body.append(&label);
    body.append(&entry);
    body.append(&problem);
    // Read before the code is entered: what checking it sends. The list may
    // name a server while this is open.
    let note = gtk::Label::builder().xalign(0.0).wrap(true).build();
    note.add_css_class("dim-label");
    let show_note = {
        let note = note.downgrade();
        move || {
            let text = pro::sent(&app().pro.borrow()).map(sent_text);
            if let Some(note) = note.upgrade() {
                note.set_visible(text.is_some());
                note.set_label(&text.unwrap_or_default());
            }
        }
    };
    show_note();
    body.append(&note);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label(&tr("Cancel"));
    let activate = gtk::Button::with_label(&tr("Activate"));
    activate.add_css_class("suggested-action");
    activate.set_sensitive(false);
    buttons.append(&cancel);
    buttons.append(&activate);
    body.append(&buttons);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&body));
    dialog.set_child(Some(&view));
    dialog.set_default_widget(Some(&activate));

    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });
    {
        let activate = activate.downgrade();
        entry.connect_changed(move |e| {
            if let Some(b) = activate.upgrade() {
                b.set_sensitive(pro::can_activate(&e.text()) && !app().pro.borrow().entering);
            }
        });
    }
    // The slice's version when the code was sent, while the core reads the list.
    let sent: std::rc::Rc<std::cell::Cell<Option<u64>>> = Default::default();
    {
        let (entry_weak, problem, sent) = (entry.downgrade(), problem.downgrade(), sent.clone());
        activate.connect_clicked(move |b| {
            let Some(entry) = entry_weak.upgrade() else { return };
            let text = entry.text().trim().to_owned();
            if !pro::can_activate(&text) {
                return;
            }
            let a = app();
            sent.set(Some(a.pro.borrow().version));
            b.set_label(&tr("Checking…"));
            b.set_sensitive(false);
            if let Some(p) = problem.upgrade() {
                p.set_visible(false);
            }
            a.send_quiet(Command::EnterCode { code: text });
        });
    }
    let (weak, entry_weak, activate_weak, problem_weak) = (
        dialog.downgrade(),
        entry.downgrade(),
        activate.downgrade(),
        problem.downgrade(),
    );
    a.listen_for(&dialog, move |change| {
        if !matches!(change, Change::Pro) {
            return;
        }
        show_note();
        let Some(at) = sent.get() else { return };
        let state = app().pro.borrow().clone();
        match pro::entry(&state, at) {
            Entry::Waiting => {}
            Entry::Accepted => {
                sent.set(None);
                app().toast(&tr("Jellyfesh Pro is on."));
                if let Some(d) = weak.upgrade() {
                    d.close();
                }
            }
            Entry::SignIn => {
                sent.set(None);
                if let Some(d) = weak.upgrade() {
                    d.close();
                }
                crate::ui::prosignin::present();
            }
            Entry::Refused(error) => {
                sent.set(None);
                if let Some(p) = problem_weak.upgrade() {
                    p.set_label(&code_problem_text(pro::code_problem(error, state.devices_in_use)));
                    p.set_visible(true);
                }
                if let (Some(b), Some(e)) = (activate_weak.upgrade(), entry_weak.upgrade()) {
                    b.set_label(&tr("Activate"));
                    b.set_sensitive(pro::can_activate(&e.text()));
                    e.grab_focus();
                }
            }
        }
    });
    let parent = a.window.borrow().upgrade();
    crate::ui::popups::present(&dialog, parent.as_ref());
    entry.grab_focus();
}

/// Check Again.
pub fn check_again() {
    app().send(Command::CheckCode);
}

/// Remove Code… asks first (docs/ui.md, "Steps that ask first").
pub fn remove_code() {
    spawn(async {
        let a = app();
        let dialog = adw::AlertDialog::new(
            Some(&tr("Remove the Code?")),
            Some(&tr(
                "Pro features stop until you enter a code or buy Jellyfesh Pro.",
            )),
        );
        dialog.add_response("cancel", &tr("Cancel"));
        dialog.add_response("remove", &tr("Remove Code"));
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("cancel");
        let parent = a.window.borrow().upgrade();
        if crate::ui::popups::ask(&dialog, parent.as_ref()).await == "remove" {
            a.send(Command::RemoveCode);
        }
    });
}
