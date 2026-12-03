//! A CSV playlist import (docs/ui.md, "CSV playlists"; ADR-0031 §1): the
//! core searches for the file's songs on a thread of its own and reports
//! how it goes (`Event::PlaylistImport`). While it searches the sheet says
//! "Finding Songs… {done} of {total}" with Cancel, which keeps the songs
//! found so far and goes on to the result; then "{found} of {total} songs
//! found", the songs not found by title and artist, and Done, which opens
//! the playlist when one was made.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use jf_core::{Command, CommandId, PlaylistImportUpdate};

use crate::ui::i18n::{tr, trf};
use crate::ui::state::app;
use crate::ui::window;

pub struct ImportSheet {
    request: CommandId,
    dialog: adw::Dialog,
    line: gtk::Label,
    bar: gtk::ProgressBar,
    cancel: gtk::Button,
    missing_title: gtk::Label,
    missing: gtk::Box,
    missing_scroll: gtk::ScrolledWindow,
    done: gtk::Button,
    /// The playlist made, once the import is over.
    playlist: Cell<Option<i64>>,
    finished: Cell<bool>,
    /// What the sheet last showed, to skip a repeat.
    shown: RefCell<Option<(u32, u32, u32, bool)>>,
}

impl ImportSheet {
    /// The sheet for the import `request` (named `name`), shown at once.
    pub fn present(request: CommandId, name: &str) -> Rc<ImportSheet> {
        let dialog = adw::Dialog::builder()
            .title(trf("Import “{name}”", &[("name", name)]))
            .content_width(420)
            .can_close(false)
            .build();
        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.add_css_class("import-sheet");
        let line = gtk::Label::builder().xalign(0.0).wrap(true).build();
        line.add_css_class("import-line");
        body.append(&line);
        let bar = gtk::ProgressBar::new();
        bar.add_css_class("import-progress");
        body.append(&bar);
        let missing_title = gtk::Label::builder()
            .label(tr("Not Found"))
            .xalign(0.0)
            .accessible_role(gtk::AccessibleRole::Heading)
            .visible(false)
            .build();
        missing_title.add_css_class("import-missing-title");
        body.append(&missing_title);
        let missing = gtk::Box::new(gtk::Orientation::Vertical, 0);
        missing.add_css_class("import-missing");
        let missing_scroll = gtk::ScrolledWindow::builder()
            .child(&missing)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .visible(false)
            .build();
        body.append(&missing_scroll);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(&tr("Cancel"));
        cancel.add_css_class("pill");
        let done = gtk::Button::with_label(&tr("Done"));
        done.add_css_class("pill");
        done.add_css_class("suggested-action");
        done.set_visible(false);
        buttons.append(&cancel);
        buttons.append(&done);
        body.append(&buttons);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&body));
        dialog.set_child(Some(&view));

        let sheet = Rc::new(ImportSheet {
            request,
            dialog,
            line,
            bar,
            cancel,
            missing_title,
            missing,
            missing_scroll,
            done,
            playlist: Cell::new(None),
            finished: Cell::new(false),
            shown: RefCell::new(None),
        });
        let weak = Rc::downgrade(&sheet);
        sheet.cancel.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.stop();
            }
        });
        let weak = Rc::downgrade(&sheet);
        sheet.done.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.dialog.close();
            }
        });
        // Escape while it searches is Cancel; once over, it is Done.
        let weak = Rc::downgrade(&sheet);
        sheet.dialog.connect_close_attempt(move |_| {
            if let Some(s) = weak.upgrade() {
                s.stop();
            }
        });
        // The sheet lives while it shows; Done opens the playlist made.
        let held = RefCell::new(Some(sheet.clone()));
        sheet.dialog.connect_closed(move |_| {
            if let Some(id) = held.borrow_mut().take().and_then(|s| s.playlist.get()) {
                window::show_playlist(id, None);
            }
        });
        let parent = app().window.borrow().upgrade();
        sheet.dialog.present(parent.as_ref());
        sheet
    }

    /// Cancel: the core keeps what it found and reports the end.
    fn stop(&self) {
        if self.finished.get() || !self.cancel.is_sensitive() {
            return;
        }
        self.cancel.set_sensitive(false);
        app().send(Command::CancelPlaylistImport {
            request: self.request,
        });
    }

    /// Shows how the import goes, then how it ended.
    pub fn update(&self, u: &PlaylistImportUpdate) {
        let key = (u.done, u.found, u.total, u.finished);
        if self.shown.replace(Some(key)) == Some(key) {
            return;
        }
        if !u.finished {
            self.line.set_label(&trf(
                "Finding Songs… {done} of {total}",
                &[("done", &u.done.to_string()), ("total", &u.total.to_string())],
            ));
            self.bar
                .set_fraction(f64::from(u.done) / f64::from(u.total.max(1)));
            return;
        }
        self.finished.set(true);
        self.playlist.set(u.playlist);
        self.line.set_label(&trf(
            "{found} of {total} songs found",
            &[("found", &u.found.to_string()), ("total", &u.total.to_string())],
        ));
        self.line.add_css_class("import-result");
        self.bar.set_visible(false);
        self.cancel.set_visible(false);
        self.done.set_visible(true);
        for song in &u.missing {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 1);
            row.add_css_class("import-missing-row");
            let title = gtk::Label::builder()
                .label(&song.title)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            title.add_css_class("row-title");
            row.append(&title);
            if let Some(artist) = song.artist.as_deref().filter(|a| !a.is_empty()) {
                let a = gtk::Label::builder()
                    .label(artist)
                    .xalign(0.0)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .build();
                a.add_css_class("row-subtitle");
                row.append(&a);
            }
            self.missing.append(&row);
        }
        let any = !u.missing.is_empty();
        // A few songs show whole; a longer list scrolls in 260 px.
        let long = u.missing.len() > 5;
        self.missing_scroll.set_vscrollbar_policy(if long {
            gtk::PolicyType::Automatic
        } else {
            gtk::PolicyType::Never
        });
        self.missing_scroll
            .set_min_content_height(if long { 260 } else { -1 });
        self.missing_title.set_visible(any);
        self.missing_scroll.set_visible(any);
        self.dialog.set_can_close(true);
        self.done.grab_focus();
    }

    /// The import failed after it began: the core's message is a toast.
    pub fn close(&self) {
        self.playlist.set(None);
        self.dialog.set_can_close(true);
        self.dialog.close();
    }
}
