//! Settings › Downloads (docs/ui.md, "Settings"; ADR-0025 §2, ADR-0034,
//! ADR-0041): Ask Each Time and the Folder, Quality, File Names (the name
//! picker: the template's parts as
//! chips, buttons that add parts, the live preview and what is wrong, Edit
//! as Text and Use Default), Tags (Add Missing Tags and the tags written),
//! Lyrics and Cover Files, Network (Pause on Metered Connections, which the
//! network GIO reports drives, and Downloads at Once), and the space used
//! with Remove All Downloads….

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, DownloadQuality, TemplateEdit, TemplatePart};

use crate::logic::format;
use crate::logic::names::{self, Chip, Draft};
use crate::ui::actions;
use crate::ui::i18n::{tr, trf};
use crate::ui::prefs::{WrapRow, block_row, combo, follow_settings, group, section};
use crate::ui::state::{Change, app, spawn};

/// The qualities in the menu's order.
pub(crate) const QUALITIES: [DownloadQuality; 4] = [
    DownloadQuality::Original,
    DownloadQuality::High,
    DownloadQuality::Normal,
    DownloadQuality::Low,
];

pub(crate) fn quality_name(q: DownloadQuality) -> String {
    match q {
        DownloadQuality::Original => tr("Original"),
        DownloadQuality::High => tr("High"),
        DownloadQuality::Normal => tr("Normal"),
        DownloadQuality::Low => tr("Low"),
    }
}

pub(crate) fn quality_note(q: DownloadQuality) -> String {
    match q {
        DownloadQuality::Original => tr("The file exactly as your server keeps it."),
        DownloadQuality::High => tr("About 320 kbit/s"),
        DownloadQuality::Normal => tr("About 192 kbit/s"),
        DownloadQuality::Low => tr("About 128 kbit/s"),
    }
}

pub fn page() -> gtk::Box {
    let p = section("downloads");
    let guard = Rc::new(Cell::new(false));

    // Ask Each Time (ADR-0041), then the folder: where downloads go, with
    // Change… and Show in Files.
    let folder_group = group(&tr("Folder"), None);
    let ask = adw::SwitchRow::builder()
        .title(tr("Ask Each Time"))
        .subtitle(tr(
            "Choose the folder, quality and what to include each time you download.",
        ))
        .build();
    folder_group.add(&ask);
    let show = gtk::Button::builder()
        .label(tr("Show in Files"))
        .valign(gtk::Align::Center)
        .build();
    show.add_css_class("flat");
    show.connect_clicked(|_| {
        let path = app().downloads.borrow().folder.clone();
        actions::show_in_files(&path);
    });
    let change = gtk::Button::builder()
        .label(tr("Change…"))
        .valign(gtk::Align::Center)
        .build();
    change.connect_clicked(|_| {
        let dialog = gtk::FileDialog::builder()
            .title(tr("Choose a Downloads Folder"))
            .accept_label(tr("Choose"))
            .modal(true)
            .build();
        let parent = app().window.borrow().upgrade();
        dialog.select_folder(parent.as_ref(), gtk::gio::Cancellable::NONE, |result| {
            if let Ok(chosen) = result
                && let Some(path) = chosen.path()
            {
                app().update_settings(|s| s.downloads.folder = Some(path));
            }
        });
    });
    // The buttons go under the folder when the row is narrow (a phone).
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.append(&show);
    buttons.append(&change);
    let folder = WrapRow::new(&tr("Downloads Folder"), &buttons);
    folder.row.add_css_class("property");
    folder_group.add(&folder.row);
    p.append(&folder_group);

    // Quality.
    let quality_group = group(&tr("Quality"), None);
    let names: Vec<String> = QUALITIES.iter().map(|q| quality_name(*q)).collect();
    let quality = combo(&tr("Quality"), None, &names);
    quality_group.add(&quality);
    p.append(&quality_group);

    // File Names: the name picker.
    let names_group = group(
        &tr("File Names"),
        Some(&tr(
            "The parts of each file’s name, in order. A / starts a folder.",
        )),
    );
    let picker = Picker::new(&names_group);
    p.append(&names_group);

    // Tags: Add Missing Tags, then the tags written.
    let tags = group(
        &tr("Tags"),
        Some(&tr(
            "Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on.",
        )),
    );
    let add_missing = adw::SwitchRow::builder()
        .title(tr("Add Missing Tags"))
        .subtitle(tr("Original files are kept as they are unless this is on."))
        .build();
    tags.add(&add_missing);
    let checks = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(5)
        .min_children_per_line(2)
        .column_spacing(12)
        .row_spacing(4)
        .homogeneous(true)
        .build();
    checks.add_css_class("tag-checks");
    // Greyed while they change nothing: Original quality with Add Missing
    // Tags off (names::tags_apply).
    let tag_box = checks.downgrade();
    let tag_checks: Vec<gtk::CheckButton> = names::TAGS
        .iter()
        .map(|name| {
            let check = gtk::CheckButton::with_label(&word(name));
            checks.append(
                &gtk::FlowBoxChild::builder()
                    .child(&check)
                    .focusable(false)
                    .build(),
            );
            check
        })
        .collect();
    tags.add(&block_row(&tr("Tags"), false, &checks));
    p.append(&tags);

    // Lyrics and Cover Files: saved beside each song.
    let files = group(&tr("Lyrics and Cover Files"), None);
    let lrc = adw::SwitchRow::builder()
        .title(tr("Save .lrc Files"))
        .subtitle(tr("Synced lyrics in an .lrc file beside each song."))
        .build();
    let cover = adw::SwitchRow::builder()
        .title(tr("Save Cover Image"))
        .subtitle(tr(
            "A cover image in each album’s folder, or one named after the song when albums share a folder.",
        ))
        .build();
    files.add(&lrc);
    files.add(&cover);
    p.append(&files);

    // Network.
    let network = group(&tr("Network"), None);
    let metered = adw::SwitchRow::builder()
        .title(tr("Pause on Metered Connections"))
        .subtitle(tr(
            "Downloads wait while you're on mobile data, a hotspot or another metered connection.",
        ))
        .build();
    let at_once = adw::SpinRow::with_range(1.0, 4.0, 1.0);
    at_once.set_title(&tr("Downloads at Once"));
    network.add(&metered);
    network.add(&at_once);
    p.append(&network);

    // Space Used and Remove All Downloads….
    let space_group = adw::PreferencesGroup::new();
    let space = adw::ActionRow::builder().title(tr("Space Used")).build();
    space.add_css_class("property");
    let remove_all = gtk::Button::builder()
        .label(tr("Remove All Downloads…"))
        .valign(gtk::Align::Center)
        .build();
    remove_all.add_css_class("destructive-action");
    remove_all.connect_clicked(|_| {
        spawn(async move {
            let a = app();
            let dialog = adw::AlertDialog::new(
                Some(&tr("Remove All Downloads?")),
                Some(&tr("Every downloaded file is deleted from this device.")),
            );
            dialog.add_response("cancel", &tr("Cancel"));
            dialog.add_response("remove", &tr("Remove All"));
            dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            dialog.set_close_response("cancel");
            let parent = a.window.borrow().upgrade();
            if dialog.choose_future(parent.as_ref()).await == "remove" {
                a.send(Command::RemoveAllDownloads);
            }
        });
    });
    space.add_suffix(&remove_all);
    space_group.add(&space);
    p.append(&space_group);

    // Wiring: every control sends the settings back to the core.
    let g = guard.clone();
    quality.connect_selected_notify(move |row| {
        let q = QUALITIES
            .get(row.selected() as usize)
            .copied()
            .unwrap_or(DownloadQuality::Original);
        row.set_subtitle(&quality_note(q));
        if !g.get() {
            app().update_settings(|s| s.downloads.quality = q);
        }
    });
    let switch = |row: &adw::SwitchRow, set: fn(&mut jf_core::DownloadSettings, bool)| {
        let g = guard.clone();
        row.connect_active_notify(move |r| {
            if !g.get() {
                let on = r.is_active();
                app().update_settings(|s| set(&mut s.downloads, on));
            }
        });
    };
    switch(&ask, |d, on| d.ask_each_time = on);
    switch(&add_missing, |d, on| d.add_missing_tags = on);
    switch(&lrc, |d, on| d.save_lrc_files = on);
    switch(&cover, |d, on| d.save_cover_image = on);
    switch(&metered, |d, on| d.wifi_only = on);
    for (index, check) in tag_checks.iter().enumerate() {
        let g = guard.clone();
        check.connect_toggled(move |c| {
            if !g.get() {
                let on = c.is_active();
                app().update_settings(|s| s.downloads.tags = names::with_tag(s.downloads.tags, index, on));
            }
        });
    }
    let g = guard.clone();
    at_once.connect_value_notify(move |row| {
        if !g.get() {
            let n = row.value().round().clamp(1.0, 4.0) as u32;
            app().update_settings(|s| s.downloads.at_once = n);
        }
    });

    let rows = (
        quality.downgrade(),
        add_missing.downgrade(),
        lrc.downgrade(),
        cover.downgrade(),
        metered.downgrade(),
        at_once.downgrade(),
        ask.downgrade(),
    );
    let checks: Vec<_> = tag_checks.iter().map(|c| c.downgrade()).collect();
    follow_settings(&p, guard, move |s| {
        let d = &s.downloads;
        if let Some(q) = rows.0.upgrade() {
            let i = QUALITIES.iter().position(|x| *x == d.quality).unwrap_or(0);
            q.set_selected(i as u32);
            q.set_subtitle(&quality_note(d.quality));
        }
        picker.follow(&d.name_template);
        for (check, on) in checks.iter().zip(names::tag_values(&d.tags)) {
            if let Some(check) = check.upgrade() {
                check.set_active(on);
            }
        }
        if let Some(tag_box) = tag_box.upgrade() {
            tag_box.set_sensitive(names::tags_apply(d));
        }
        let switches = [
            (rows.1.upgrade(), d.add_missing_tags),
            (rows.2.upgrade(), d.save_lrc_files),
            (rows.3.upgrade(), d.save_cover_image),
            (rows.4.upgrade(), d.wifi_only),
            (rows.6.upgrade(), d.ask_each_time),
        ];
        for (row, on) in switches {
            if let Some(row) = row {
                row.set_active(on);
            }
        }
        if let Some(n) = rows.5.upgrade() {
            n.set_value(f64::from(d.at_once));
        }
    });

    // The folder in use and the space used come with the Downloads slice.
    let shown = (folder, space.downgrade());
    let follow_downloads = move || {
        let d = app().downloads.borrow().clone();
        shown.0.set_subtitle(&d.folder.display().to_string());
        if let Some(s) = shown.1.upgrade() {
            s.set_subtitle(&trf("{size} used", &[("size", &format::size(d.bytes_used))]));
        }
    };
    follow_downloads();
    app().listen_for(&p, move |change| {
        if matches!(change, Change::Downloads) {
            follow_downloads();
        }
    });
    p
}

/// File Names' name picker (ADR-0034 §1): the template's parts as chips,
/// each with a menu (Move Left, Move Right, Remove); buttons that add a
/// field, a folder break or a separator at the end; the live preview and
/// the first issue; Edit as Text for what the picker cannot add; and Use
/// Default. The draft and what is saved are `logic::names`'s.
struct Picker {
    draft: RefCell<Draft>,
    chips: gtk::FlowBox,
    preview: gtk::Label,
    issue: gtk::Label,
    text: adw::EntryRow,
    use_default: gtk::Button,
}

impl Picker {
    fn new(group: &adw::PreferencesGroup) -> Rc<Picker> {
        let saved = app().settings.borrow().downloads.name_template.clone();
        let flow = || {
            gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(30)
                .column_spacing(6)
                .row_spacing(6)
                .build()
        };
        let chips = flow();
        chips.add_css_class("name-chips");
        let add = flow();
        add.add_css_class("name-parts");
        let preview = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .selectable(true)
            .build();
        preview.add_css_class("name-preview");
        let issue = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .visible(false)
            .build();
        let details = gtk::Box::new(gtk::Orientation::Vertical, 6);
        details.append(&preview);
        details.append(&issue);
        let as_text = gtk::ToggleButton::with_label(&tr("Edit as Text"));
        let use_default = gtk::Button::with_label(&tr("Use Default"));
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&as_text);
        buttons.append(&use_default);
        details.append(&buttons);
        let text = adw::EntryRow::builder()
            .title(tr("Template"))
            .show_apply_button(true)
            .visible(false)
            .build();
        group.add(&block_row(&tr("Name Parts"), false, &chips));
        group.add(&block_row(&tr("Add"), true, &add));
        group.add(&block_row(&tr("Preview"), false, &details));
        group.add(&text);
        let picker = Rc::new(Picker {
            draft: RefCell::new(Draft::new(&saved)),
            chips,
            preview,
            issue,
            text,
            use_default,
        });
        let parts =
            names::FIELDS
                .iter()
                .map(|(field, name)| (TemplatePart::field(*field), word(name), None))
                .chain(names::marks().into_iter().map(|(part, symbol, name)| {
                    (part, format!("{symbol}  {}", word(name)), Some(word(name)))
                }));
        for (part, label, name) in parts {
            let button = gtk::Button::with_label(&label);
            if let Some(name) = name {
                button.update_property(&[gtk::accessible::Property::Label(&name)]);
            }
            let p = Rc::downgrade(&picker);
            button.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.edit(TemplateEdit::Add { part: part.clone() });
                }
            });
            add.append(
                &gtk::FlowBoxChild::builder()
                    .child(&button)
                    .focusable(false)
                    .build(),
            );
        }
        let row = picker.text.clone();
        as_text.connect_toggled(move |b| row.set_visible(b.is_active()));
        let p = Rc::downgrade(&picker);
        picker.use_default.connect_clicked(move |_| {
            if let Some(p) = p.upgrade() {
                let save = p.draft.borrow_mut().change(names::default_template());
                p.apply(save, true);
            }
        });
        // Typing shows its preview and issue; Apply (or Enter) saves a valid template.
        let p = Rc::downgrade(&picker);
        picker.text.connect_changed(move |row| {
            if let Some(p) = p.upgrade()
                && row.text() != p.draft.borrow().text()
            {
                p.draft.borrow_mut().type_text(row.text().to_string());
                p.refresh(false);
            }
        });
        let p = Rc::downgrade(&picker);
        picker.text.connect_apply(move |row| {
            if let Some(p) = p.upgrade() {
                let save = p.draft.borrow_mut().change(row.text().to_string());
                p.apply(save, false);
            }
        });
        picker.refresh(true);
        picker
    }

    /// The saved template from the settings.
    fn follow(self: &Rc<Self>, saved: &str) {
        if self.draft.borrow_mut().follow(saved) {
            self.refresh(true);
        }
    }

    fn edit(self: &Rc<Self>, edit: TemplateEdit) {
        let save = self.draft.borrow_mut().edit(&edit);
        self.apply(save, true);
    }

    /// Saves `save` when there is one, and shows the draft.
    fn apply(self: &Rc<Self>, save: Option<String>, text: bool) {
        if let Some(template) = save {
            app().update_settings(|s| s.downloads.name_template = template);
        }
        self.refresh(text);
    }

    /// Shows the draft: its chips, preview and issue, Use Default, and (with
    /// `text`) the text field.
    fn refresh(self: &Rc<Self>, text: bool) {
        let draft = self.draft.borrow().clone();
        let shown = draft.shown();
        self.chips.remove_all();
        let count = shown.parts.len();
        for (index, part) in shown.parts.iter().enumerate() {
            let chip = self.chip(index, count, part);
            self.chips
                .append(&gtk::FlowBoxChild::builder().child(&chip).focusable(false).build());
        }
        self.preview.set_label(&if shown.preview.is_empty() {
            String::new()
        } else {
            trf("Preview: {path}", &[("path", &shown.preview)])
        });
        match shown.issues.first() {
            Some(issue) => {
                let (_, _, error) = names::issue_words(issue);
                self.issue.set_label(&issue_text(issue));
                self.issue
                    .set_css_classes(if error { &["error"] } else { &["dim-label"] });
                self.issue.set_visible(true);
            }
            None => self.issue.set_visible(false),
        }
        self.use_default.set_visible(!draft.is_default());
        if text && self.text.text() != draft.text() {
            self.text.set_text(draft.text());
        }
    }

    /// A part's chip: a menu button with Move Left, Move Right and Remove.
    fn chip(self: &Rc<Self>, index: usize, count: usize, part: &TemplatePart) -> gtk::MenuButton {
        let (label, name, class) = match names::chip(part) {
            Chip::Field(name) => (word(name), word(name), "field"),
            Chip::Mark(symbol, name) => (symbol.to_owned(), word(name), "mark"),
            Chip::Text(text) => (text.clone(), text, "text"),
        };
        // A label of its own (a custom child), so the chip shows no arrow.
        let button = gtk::MenuButton::builder()
            .child(&gtk::Label::new(Some(&label)))
            .always_show_arrow(false)
            .tooltip_text(&name)
            .build();
        button.add_css_class("name-chip");
        button.add_css_class(class);
        button.update_property(&[gtk::accessible::Property::Label(&name)]);
        let popover = gtk::Popover::new();
        let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (left, right) = names::moves(index, count);
        let actions = [
            (
                tr("Move Left"),
                left,
                index
                    .checked_sub(1)
                    .map(|to| TemplateEdit::Move { from: index, to }),
            ),
            (
                tr("Move Right"),
                right,
                Some(TemplateEdit::Move {
                    from: index,
                    to: index + 1,
                }),
            ),
            (tr("Remove"), true, Some(TemplateEdit::Remove { index })),
        ];
        for (title, enabled, edit) in actions {
            let item = gtk::Button::with_label(&title);
            item.add_css_class("flat");
            item.set_sensitive(enabled);
            let (p, pop) = (Rc::downgrade(self), popover.downgrade());
            item.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                if let (Some(p), Some(edit)) = (p.upgrade(), edit.clone()) {
                    // After the popover has closed: the chip it belongs to is rebuilt.
                    glib::idle_add_local_once(move || p.edit(edit));
                }
            });
            menu.append(&item);
        }
        popover.set_child(Some(&menu));
        button.set_popover(Some(&popover));
        button
    }
}

/// A name-picker or tag word of `logic::names`, translated (written out here
/// so gettext finds each).
pub(crate) fn word(id: &str) -> String {
    match id {
        "Artist" => tr("Artist"),
        "Album Artist" => tr("Album Artist"),
        "Album" => tr("Album"),
        "Title" => tr("Title"),
        "Track Number" => tr("Track Number"),
        "Disc Number" => tr("Disc Number"),
        "Year" => tr("Year"),
        "Source" => tr("Source"),
        "Genre" => tr("Genre"),
        "Cover" => tr("Cover"),
        "Lyrics" => tr("Lyrics"),
        "Folder" => tr("Folder"),
        "Space" => tr("Space"),
        "Dash" => tr("Dash"),
        "Dot" => tr("Dot"),
        other => tr(other),
    }
}

/// What is wrong with a template, in words (`logic::names::issue_words`).
fn issue_text(issue: &jf_core::TemplateIssue) -> String {
    use jf_core::TemplateIssue;
    match issue {
        TemplateIssue::Empty => tr("Add at least one part."),
        TemplateIssue::UnknownField { name } => trf(
            "Jellyfesh doesn’t know {field}.",
            &[("field", &format!("{{{name}}}"))],
        ),
        TemplateIssue::Unclosed => tr("A { has no closing }."),
        TemplateIssue::EmptyFolder => tr("A folder has no name: remove the extra /."),
        TemplateIssue::EndsWithFolder => tr("The name ends with a folder: add a part after the last /."),
        TemplateIssue::NoTitle => tr("Without the title, songs may get the same name."),
    }
}
