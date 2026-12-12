//! AI Sorting's sheet, "Sort “{name}”" (docs/ui.md, "AI Sorting";
//! ADR-0030), for a Jellyfesh playlist or a source's playlist: Group By
//! Language, Singer, Style or Mood; the first time a grouping needs the
//! text model, "Download the {Model} text model ({size}) to sort on this
//! device." with Download, then its progress with Cancel, after which the
//! grouping starts; while the plugin works, "Sorting… 42%" with Cancel;
//! then the groups, each with its name and number of songs, Sort Playlist
//! (a Jellyfesh playlist) and Make a Playlist for Each Group. Closing the
//! sheet cancels a grouping still running. The sheet follows the core's
//! `AiSorting` slice and only sends commands.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use jf_core::{Collection, Command, GroupBy, GroupName, Grouping, SongGroup};

use crate::logic::aisorting::{self, GroupWord, Mood, Step, Style};
use crate::logic::format;
use crate::ui::i18n::{tr, trf, trn};
use crate::ui::state::{Change, app};

/// Sort…: the sheet, or the Pro sheet while Pro is inactive.
pub fn open(collection: Collection, name: String) {
    if !app().pro.borrow().active {
        crate::ui::pro::present_sheet();
        return;
    }
    show(collection, name);
}

/// The sheet itself (screenshot runs show it without Pro, whose facets then
/// open the Pro sheet); a Jellyfesh playlist by the name the core has now.
pub fn show(collection: Collection, name: String) {
    let Collection::Playlist { id } = collection else {
        SortSheet::present(collection, name);
        return;
    };
    crate::ui::state::spawn(async move {
        let current = app()
            .query(move |core| core.playlist(id).ok().flatten().map(|p| p.name))
            .await
            .flatten();
        SortSheet::present(Collection::Playlist { id }, current.unwrap_or(name));
    });
}

/// Group By's words.
fn facet_word(by: GroupBy) -> String {
    match by {
        GroupBy::Language => tr("Language"),
        GroupBy::Singer => tr("Singer"),
        GroupBy::Style => tr("Style"),
        GroupBy::Mood => tr("Mood"),
    }
}

/// A group's name: the app's word for its key, the system's name for a
/// language, or the name as written.
pub fn group_name(by: GroupBy, group: &SongGroup) -> String {
    match aisorting::group_word(by, group) {
        GroupWord::Cantonese => tr("Cantonese"),
        GroupWord::Instrumental => tr("Instrumental"),
        GroupWord::UnknownLanguage => tr("Unknown Language"),
        GroupWord::Language(tag) => crate::ui::languages::name(tag).unwrap_or_else(|| {
            group
                .name
                .clone()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| tag.to_owned())
        }),
        GroupWord::UnknownSinger => tr("Unknown Singer"),
        GroupWord::UnknownStyle => tr("Unknown Style"),
        GroupWord::Style(style) => style_word(style),
        GroupWord::Mood(mood) => mood_word(mood),
        GroupWord::Name(name) => name.to_owned(),
        GroupWord::NotSorted(_) => tr("Not Sorted"),
    }
}

fn style_word(style: Style) -> String {
    match style {
        Style::Pop => tr("Pop"),
        Style::Rock => tr("Rock"),
        Style::Metal => tr("Metal"),
        Style::HipHop => tr("Hip-Hop"),
        Style::RnB => tr("R&B & Soul"),
        Style::Electronic => tr("Electronic"),
        Style::Jazz => tr("Jazz"),
        Style::Blues => tr("Blues"),
        Style::Classical => tr("Classical"),
        Style::Folk => tr("Folk"),
        Style::Country => tr("Country"),
        Style::Latin => tr("Latin"),
        Style::Reggae => tr("Reggae"),
        Style::Soundtrack => tr("Soundtrack"),
        Style::World => tr("World"),
        Style::EasyListening => tr("Easy Listening"),
    }
}

fn mood_word(mood: Mood) -> String {
    match mood {
        Mood::Calm => tr("Calm"),
        Mood::Upbeat => tr("Upbeat"),
        Mood::Sad => tr("Sad"),
        Mood::Romantic => tr("Romantic"),
        Mood::Unclear => tr("Unclear"),
        Mood::NoLyrics => tr("No Lyrics"),
    }
}

struct SortSheet {
    collection: Collection,
    name: String,
    dialog: adw::Dialog,
    facets: Vec<(GroupBy, gtk::ToggleButton)>,
    by: Cell<Option<GroupBy>>,
    /// Download was chosen: the grouping starts once the model is ready.
    waiting_for_model: Cell<bool>,
    /// Set while the toggles follow the slice, not the person.
    quiet: Cell<bool>,
    line: gtk::Label,
    bar: gtk::ProgressBar,
    action: gtk::Button,
    groups: gtk::ListBox,
    groups_scroll: gtk::ScrolledWindow,
    make: gtk::Button,
    sort: gtk::Button,
    /// The groups listed, worded ("{name} – {group}" uses them).
    listed: RefCell<Vec<(String, String)>>,
    /// What the step's button does now.
    act: Cell<Act>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    None,
    Download,
    CancelDownload,
    CancelGrouping,
    TryAgain,
}

impl SortSheet {
    fn present(collection: Collection, name: String) {
        let dialog = adw::Dialog::builder()
            .title(trf("Sort “{name}”", &[("name", &name)]))
            .content_width(480)
            .build();
        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.add_css_class("sort-sheet");
        // Group By: Language · Singer · Style · Mood.
        let labels: Vec<String> = aisorting::FACETS.iter().map(|by| facet_word(*by)).collect();
        let (control, buttons) = crate::ui::prefs::segmented(&labels, &tr("Group By"));
        let by_line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let by_label = gtk::Label::new(Some(&tr("Group By")));
        by_label.add_css_class("dim-label");
        by_line.append(&by_label);
        by_line.append(&control);
        body.append(&by_line);
        // The step: what it needs or how it goes, and its button.
        let step = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let line = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .hexpand(true)
            .visible(false)
            .build();
        line.add_css_class("sort-step");
        let action = gtk::Button::new();
        action.add_css_class("pill");
        action.set_valign(gtk::Align::Center);
        action.set_visible(false);
        step.append(&line);
        step.append(&action);
        body.append(&step);
        let bar = gtk::ProgressBar::new();
        bar.set_visible(false);
        body.append(&bar);
        // The groups, each with its name and number of songs.
        let groups = gtk::ListBox::new();
        groups.add_css_class("boxed-list");
        groups.set_selection_mode(gtk::SelectionMode::None);
        groups.update_property(&[gtk::accessible::Property::Label(&tr("Groups"))]);
        let groups_scroll = gtk::ScrolledWindow::builder()
            .child(&groups)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(280)
            .visible(false)
            .build();
        body.append(&groups_scroll);
        // Make a Playlist for Each Group, Sort Playlist, Done.
        let buttons_line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons_line.set_halign(gtk::Align::End);
        let make = gtk::Button::with_label(&tr("Make a Playlist for Each Group"));
        make.add_css_class("pill");
        make.set_visible(false);
        let sort = gtk::Button::with_label(&tr("Sort Playlist"));
        sort.add_css_class("pill");
        sort.add_css_class("suggested-action");
        sort.set_visible(false);
        let done = gtk::Button::with_label(&tr("Done"));
        done.add_css_class("pill");
        buttons_line.append(&make);
        buttons_line.append(&sort);
        buttons_line.append(&done);
        body.append(&buttons_line);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&body));
        dialog.set_child(Some(&view));

        let facets: Vec<(GroupBy, gtk::ToggleButton)> =
            aisorting::FACETS.iter().copied().zip(buttons).collect();
        // The kept grouping of this playlist shows again.
        let by = app()
            .ai_sorting
            .borrow()
            .grouping
            .as_deref()
            .filter(|g| g.collection == collection)
            .map(|g| g.by);
        let sheet = Rc::new(SortSheet {
            collection,
            name,
            dialog,
            facets,
            by: Cell::new(by),
            waiting_for_model: Cell::new(false),
            quiet: Cell::new(false),
            line,
            bar,
            action,
            groups,
            groups_scroll,
            make,
            sort,
            listed: RefCell::new(Vec::new()),
            act: Cell::new(Act::None),
        });
        for (by, button) in &sheet.facets {
            let (weak, by) = (Rc::downgrade(&sheet), *by);
            button.connect_toggled(move |b| {
                if let Some(s) = weak.upgrade()
                    && b.is_active()
                    && !s.quiet.get()
                {
                    s.choose(by);
                }
            });
        }
        let weak = Rc::downgrade(&sheet);
        sheet.action.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.act_now();
            }
        });
        let weak = Rc::downgrade(&sheet);
        sheet.make.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.make_playlists();
            }
        });
        let weak = Rc::downgrade(&sheet);
        sheet.sort.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.sort_playlist();
            }
        });
        let weak = sheet.dialog.downgrade();
        done.connect_clicked(move |_| {
            if let Some(d) = weak.upgrade() {
                d.close();
            }
        });
        // Closing cancels a grouping still running (what it sorted is
        // kept), and lets the sheet go.
        let held = RefCell::new(Some(sheet.clone()));
        sheet.dialog.connect_closed(move |_| {
            if let Some(s) = held.borrow_mut().take()
                && s.running()
            {
                app().send(Command::CancelGrouping);
            }
        });
        let weak = Rc::downgrade(&sheet);
        app().listen_for(&sheet.dialog, move |change| {
            if matches!(change, Change::AiSorting)
                && let Some(s) = weak.upgrade()
            {
                s.update();
            }
        });
        sheet.update();
        let parent = app().window.borrow().upgrade();
        sheet.dialog.present(parent.as_ref());
    }

    /// Whether this sheet's grouping is running.
    fn running(&self) -> bool {
        let s = app().ai_sorting.borrow().clone();
        matches!(
            aisorting::step(&s, &self.collection, self.by.get()),
            Step::Running { .. }
        )
    }

    /// Group By: groups by `by`, or shows first what it needs.
    fn choose(&self, by: GroupBy) {
        self.by.set(Some(by));
        self.waiting_for_model.set(false);
        let s = app().ai_sorting.borrow().clone();
        match aisorting::need(&s, by) {
            jf_core::AiSortingNeed::Nothing => self.group(by),
            jf_core::AiSortingNeed::Pro => crate::ui::pro::present_sheet(),
            // Once the text model is ready (here or in Settings), the
            // grouping starts.
            jf_core::AiSortingNeed::Model { .. } => self.waiting_for_model.set(true),
            jf_core::AiSortingNeed::Unavailable { .. } => {}
        }
        self.update();
    }

    fn group(&self, by: GroupBy) {
        app().send(Command::GroupSongs {
            collection: self.collection.clone(),
            by,
        });
    }

    /// The step's button: Download, Cancel or Try Again.
    fn act_now(&self) {
        let s = app().ai_sorting.borrow().clone();
        match (
            self.act.get(),
            aisorting::step(&s, &self.collection, self.by.get()),
        ) {
            (Act::Download, Step::Download { id, .. }) => {
                self.waiting_for_model.set(true);
                app().send(Command::DownloadTextModel { id: id.to_owned() });
            }
            (Act::CancelDownload, Step::Downloading { id, .. }) => {
                self.waiting_for_model.set(false);
                app().send(Command::CancelTextModelDownload { id: id.to_owned() });
            }
            (Act::CancelGrouping, Step::Running { .. }) => {
                app().send(Command::CancelGrouping);
            }
            (Act::TryAgain, _) => {
                if let Some(by) = self.by.get() {
                    self.choose(by);
                }
            }
            _ => {}
        }
    }

    fn sort_playlist(&self) {
        if let Collection::Playlist { id } = self.collection {
            app().send(Command::SortPlaylistByGroups { id });
            self.dialog.close();
        }
    }

    /// One playlist per group, "{name} – {group}"; the playlist stays as it
    /// was.
    fn make_playlists(&self) {
        let names: Vec<GroupName> = self
            .listed
            .borrow()
            .iter()
            .map(|(key, word)| GroupName {
                group: key.clone(),
                name: aisorting::group_playlist_name(&self.name, word),
            })
            .collect();
        if !names.is_empty() {
            app().send(Command::MakeGroupPlaylists { names });
            self.dialog.close();
        }
    }

    /// Follows the slice.
    fn update(&self) {
        let s = app().ai_sorting.borrow().clone();
        // The text model is ready: the grouping it waited for starts.
        if self.waiting_for_model.get()
            && let Some(by) = self.by.get()
            && matches!(aisorting::need(&s, by), jf_core::AiSortingNeed::Nothing)
        {
            self.waiting_for_model.set(false);
            self.group(by);
        }
        self.quiet.set(true);
        for (by, button) in &self.facets {
            button.set_active(Some(*by) == self.by.get());
        }
        self.quiet.set(false);
        let step = aisorting::step(&s, &self.collection, self.by.get());
        let (text, fraction, act, grouping): (Option<String>, Option<f64>, Act, Option<&Grouping>) =
            match &step {
                Step::Choose | Step::Starting | Step::Cancelled => (None, None, Act::None, None),
                Step::Pro => (Some(tr("Part of Jellyfesh Pro.")), None, Act::None, None),
                Step::Unavailable(reason) => (Some((*reason).to_owned()), None, Act::None, None),
                Step::Download {
                    name, bytes, failed, ..
                } => (
                    Some(failed.map_or_else(
                        || {
                            trf(
                                "Download the {model} text model ({size}) to sort on this device.",
                                &[("model", name), ("size", &format::size(*bytes))],
                            )
                        },
                        str::to_owned,
                    )),
                    None,
                    Act::Download,
                    None,
                ),
                Step::Downloading { name, percent, .. } => (
                    Some(trf(
                        "Downloading {model}… {percent}%",
                        &[("model", name), ("percent", &percent.to_string())],
                    )),
                    Some(f64::from(*percent) / 100.0),
                    Act::CancelDownload,
                    None,
                ),
                Step::Running { percent, grouping } => (
                    Some(trf("Sorting… {percent}%", &[("percent", &percent.to_string())])),
                    Some(f64::from(*percent) / 100.0),
                    Act::CancelGrouping,
                    Some(grouping),
                ),
                Step::Failed(message) => (
                    Some(trf("Couldn’t sort: {message}", &[("message", message)])),
                    None,
                    Act::TryAgain,
                    None,
                ),
                Step::Done(grouping) => (None, None, Act::None, Some(grouping)),
            };
        self.line.set_visible(text.is_some());
        self.line.set_label(text.as_deref().unwrap_or_default());
        self.bar.set_visible(fraction.is_some());
        self.bar.set_fraction(fraction.unwrap_or(0.0));
        self.act.set(act);
        let label = match act {
            Act::None => None,
            Act::Download => Some(tr("Download")),
            Act::CancelDownload | Act::CancelGrouping => Some(tr("Cancel")),
            Act::TryAgain => Some(tr("Try Again")),
        };
        self.action.set_visible(label.is_some());
        if let Some(label) = label {
            self.action.set_label(&label);
        }
        self.show_groups(grouping);
        let done = matches!(step, Step::Done(_));
        let grouping = grouping.filter(|_| done);
        self.make
            .set_visible(grouping.is_some_and(|g| g.can_make_playlists && !g.groups.is_empty()));
        self.sort.set_visible(
            grouping.is_some_and(|g| g.can_sort_playlist)
                && matches!(self.collection, Collection::Playlist { .. }),
        );
    }

    /// The groups, each with its name and number of songs ("Guessed" when
    /// the text model placed some of them).
    fn show_groups(&self, grouping: Option<&Grouping>) {
        while let Some(row) = self.groups.row_at_index(0) {
            self.groups.remove(&row);
        }
        let mut listed = Vec::new();
        if let Some(g) = grouping {
            for group in &g.groups {
                let name = group_name(g.by, group);
                let count = trn("{n} song", "{n} songs", group.songs.len() as u64);
                let detail = if aisorting::guessed(group) {
                    format::dot_join([Some(count.as_str()), Some(tr("Guessed").as_str())])
                } else {
                    count
                };
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(&name).as_str())
                    .build();
                // Why its songs were not sorted (ADR-0035).
                if let GroupWord::NotSorted(sources) = aisorting::group_word(g.by, group) {
                    let why = trf(
                        "{name} doesn't allow its songs to be used with AI.",
                        &[("name", sources)],
                    );
                    row.set_subtitle(gtk::glib::markup_escape_text(&why).as_str());
                }
                let count = gtk::Label::new(Some(&detail));
                count.add_css_class("dim-label");
                row.add_suffix(&count);
                self.groups.append(&row);
                listed.push((group.key.clone(), name));
            }
        }
        self.groups_scroll.set_visible(!listed.is_empty());
        *self.listed.borrow_mut() = listed;
    }
}
