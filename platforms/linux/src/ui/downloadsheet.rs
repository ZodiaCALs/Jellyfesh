//! The Download sheet (docs/ui.md, "Download"; ADR-0041): "Download
//! “{name}”" with the Folder (and Change…), the Quality, What to Include
//! (Add Missing Tags, the tags written, Save .lrc Files and Save Cover
//! Image), the File Names preview, Use These Settings Next Time and Don't
//! Ask Again, then Cancel and Download. It starts from Settings ›
//! Downloads; its choices go with that download only unless the person
//! keeps them. Whether it opens, and what it sends, are
//! `logic::downloads`'s; the core does the rest.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use jf_core::{DownloadQuality, DownloadTarget};

use crate::logic::downloads::{self, Sheet, Start};
use crate::logic::names;
use crate::ui::downloads_prefs::{QUALITIES, quality_name, quality_note, word};
use crate::ui::i18n::{tr, trf};
use crate::ui::prefs::{WrapRow, block_row, combo, group};
use crate::ui::state::app;

/// Download on a source's song, album or playlist named `name`: the sheet
/// while Ask Each Time is on, else the download at once.
pub fn open(target: DownloadTarget, name: String) {
    let settings = app().settings.borrow().downloads.clone();
    match downloads::start(target, name, &settings) {
        Start::Now(command) => {
            app().send(command);
        }
        Start::Ask(sheet) => present(sheet),
    }
}

/// The sheet itself, whatever Ask Each Time says (screenshot runs).
#[cfg(debug_assertions)]
pub fn open_always(target: DownloadTarget, name: String) {
    let settings = app().settings.borrow().downloads.clone();
    present(Sheet::new(target, name, &settings));
}

/// The sheet's controls that follow its state.
struct Controls {
    folder: WrapRow,
    tags: gtk::FlowBox,
    next_time: gtk::CheckButton,
    note: gtk::Label,
}

fn present(sheet: Sheet) {
    let template = app().settings.borrow().downloads.name_template.clone();
    let state = Rc::new(RefCell::new(sheet));
    let dialog = adw::Dialog::builder()
        .title(trf("Download “{name}”", &[("name", &state.borrow().name)]))
        .content_width(560)
        .content_height(720)
        .build();
    let page = adw::PreferencesPage::new();
    page.add_css_class("download-sheet");

    // Folder, with Change….
    let folder_group = group(&tr("Folder"), None);
    let change = gtk::Button::builder()
        .label(tr("Change…"))
        .valign(gtk::Align::Center)
        .build();
    let folder = WrapRow::new(&tr("Downloads Folder"), &change);
    folder.row.add_css_class("property");
    folder_group.add(&folder.row);
    page.add(&folder_group);

    // Quality.
    let quality_group = group(&tr("Quality"), None);
    let names: Vec<String> = QUALITIES.iter().map(|q| quality_name(*q)).collect();
    let quality = combo(&tr("Quality"), None, &names);
    let chosen = state.borrow().choices.quality;
    quality.set_selected(QUALITIES.iter().position(|q| *q == chosen).unwrap_or(0) as u32);
    quality.set_subtitle(&quality_note(chosen));
    quality_group.add(&quality);
    page.add(&quality_group);

    // What to Include: the tags written, then the files beside each song.
    let include = group(
        &tr("What to Include"),
        Some(&tr(
            "Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on.",
        )),
    );
    let add_missing = adw::SwitchRow::builder()
        .title(tr("Add Missing Tags"))
        .subtitle(tr("Original files are kept as they are unless this is on."))
        .active(state.borrow().choices.add_missing_tags)
        .build();
    include.add(&add_missing);
    let tags = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(5)
        .min_children_per_line(2)
        .column_spacing(12)
        .row_spacing(4)
        .homogeneous(true)
        .build();
    tags.add_css_class("tag-checks");
    let values = names::tag_values(&state.borrow().choices.tags);
    for (index, (name, on)) in names::TAGS.iter().zip(values).enumerate() {
        let check = gtk::CheckButton::with_label(&word(name));
        check.set_active(on);
        let s = state.clone();
        check.connect_toggled(move |c| {
            let mut sheet = s.borrow_mut();
            sheet.choices.tags = names::with_tag(sheet.choices.tags, index, c.is_active());
        });
        tags.append(
            &gtk::FlowBoxChild::builder()
                .child(&check)
                .focusable(false)
                .build(),
        );
    }
    include.add(&block_row(&tr("Tags"), true, &tags));
    let lrc = adw::SwitchRow::builder()
        .title(tr("Save .lrc Files"))
        .subtitle(tr("Synced lyrics in an .lrc file beside each song."))
        .active(state.borrow().choices.save_lrc_files)
        .build();
    let cover = adw::SwitchRow::builder()
        .title(tr("Save Cover Image"))
        .subtitle(tr(
            "A cover image in each album’s folder, or one named after the song when albums share a folder.",
        ))
        .active(state.borrow().choices.save_cover_image)
        .build();
    include.add(&lrc);
    include.add(&cover);
    page.add(&include);

    // File Names: the template's preview (changed in Settings).
    let preview = jf_core::download_template(&template).preview;
    if !preview.is_empty() {
        let names_group = group(&tr("File Names"), None);
        let label = gtk::Label::builder()
            .label(trf("Preview: {path}", &[("path", &preview)]))
            .xalign(0.0)
            .wrap(true)
            .selectable(true)
            .build();
        label.add_css_class("name-preview");
        names_group.add(&block_row(&tr("File Names"), false, &label));
        page.add(&names_group);
    }

    // Use These Settings Next Time and Don't Ask Again.
    let keep = adw::PreferencesGroup::new();
    let next_time = gtk::CheckButton::with_label(&tr("Use These Settings Next Time"));
    let dont_ask = gtk::CheckButton::with_label(&tr("Don’t Ask Again"));
    let note = gtk::Label::builder()
        .label(tr(
            "Later downloads start at once with these settings. You can turn Ask Each Time back on in Settings › Downloads.",
        ))
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .build();
    note.add_css_class("dim-label");
    let checks = gtk::Box::new(gtk::Orientation::Vertical, 6);
    checks.append(&next_time);
    checks.append(&dont_ask);
    checks.append(&note);
    keep.add(&block_row(&tr("Use These Settings Next Time"), false, &checks));
    page.add(&keep);

    // Cancel and Download.
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_top(6);
    buttons.set_margin_bottom(18);
    buttons.set_margin_start(18);
    buttons.set_margin_end(18);
    let cancel = gtk::Button::with_label(&tr("Cancel"));
    cancel.add_css_class("pill");
    let download = gtk::Button::with_label(&tr("Download"));
    download.add_css_class("pill");
    download.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&download);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    view.add_bottom_bar(&buttons);
    dialog.set_child(Some(&view));
    dialog.set_default_widget(Some(&download));

    let controls = Rc::new(Controls {
        folder,
        tags,
        next_time,
        note,
    });
    // A copy of the state: showing it toggles boxes whose handlers change it.
    let refresh = {
        let (s, c) = (state.clone(), controls.clone());
        move || {
            let sheet = s.borrow().clone();
            show(&sheet, &c);
        }
    };
    refresh();

    // Wiring: each control changes the sheet, which the others follow.
    let (s, r) = (state.clone(), refresh.clone());
    quality.connect_selected_notify(move |row| {
        let q = QUALITIES
            .get(row.selected() as usize)
            .copied()
            .unwrap_or(DownloadQuality::Original);
        row.set_subtitle(&quality_note(q));
        s.borrow_mut().choices.quality = q;
        r();
    });
    let (s, r) = (state.clone(), refresh.clone());
    add_missing.connect_active_notify(move |row| {
        s.borrow_mut().choices.add_missing_tags = row.is_active();
        r();
    });
    let s = state.clone();
    lrc.connect_active_notify(move |row| s.borrow_mut().choices.save_lrc_files = row.is_active());
    let s = state.clone();
    cover.connect_active_notify(move |row| s.borrow_mut().choices.save_cover_image = row.is_active());
    let (s, r) = (state.clone(), refresh.clone());
    controls.next_time.connect_toggled(move |b| {
        // While Don't Ask Again holds it, the box shows that, not a choice.
        if b.is_sensitive() {
            s.borrow_mut().choices.use_next_time = b.is_active();
        }
        r();
    });
    let (s, r) = (state.clone(), refresh.clone());
    dont_ask.connect_toggled(move |b| {
        s.borrow_mut().choices.dont_ask_again = b.is_active();
        r();
    });
    let (s, r) = (state.clone(), refresh.clone());
    change.connect_clicked(move |_| {
        let file = gtk::FileDialog::builder()
            .title(tr("Choose a Downloads Folder"))
            .accept_label(tr("Choose"))
            .modal(true)
            .build();
        let shown = PathBuf::from(s.borrow().folder(&app().downloads.borrow().folder));
        file.set_initial_folder(Some(&gtk::gio::File::for_path(shown)));
        let parent = app().window.borrow().upgrade();
        let (s, r) = (s.clone(), r.clone());
        file.select_folder(parent.as_ref(), gtk::gio::Cancellable::NONE, move |result| {
            if let Ok(chosen) = result
                && let Some(path) = chosen.path()
            {
                s.borrow_mut().choices.folder = Some(path);
                r();
            }
        });
    });
    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });
    let (s, weak) = (state.clone(), dialog.downgrade());
    download.connect_clicked(move |_| {
        app().send(s.borrow().command());
        if let Some(d) = weak.upgrade() {
            d.close();
        }
    });

    let parent = app().window.borrow().upgrade();
    dialog.present(parent.as_ref());
}

/// Shows the sheet's state: the folder, the greyed tags, Use These Settings
/// Next Time as Don't Ask Again holds it, and the note.
fn show(sheet: &Sheet, c: &Controls) {
    let in_use = app().downloads.borrow().folder.clone();
    c.folder
        .set_subtitle(&sheet.folder(&in_use).display().to_string());
    c.tags.set_sensitive(sheet.tags_apply());
    let (ticked, free) = sheet.use_next_time();
    // Set before the box can say it changed: the handler reads `free`.
    c.next_time.set_sensitive(free);
    if c.next_time.is_active() != ticked {
        c.next_time.set_active(ticked);
    }
    c.note.set_visible(sheet.shows_dont_ask_note());
}
