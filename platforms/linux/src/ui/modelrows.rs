//! On-Device Models (docs/models.md): the rows of AI Lyrics' speech models and AI
//! Sorting's text models in Settings › Extensions. Each says what the model is good at and
//! what it needs, its mark chooses it, and its buttons bring it and take it away. The rows
//! are made once and follow the core, so a list stays as it is while a model downloads.

use std::cell::Cell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use jf_core::ModelNote;

use crate::logic::format;
use crate::logic::models::{Choosing, Kind, Model, Said, choosing, marked};
use crate::ui::i18n::{tr, trf};
use crate::ui::state::{app, soon, spawn};
use crate::ui::widgets::wrap::Wrap;
use crate::ui::{fields, languages, popups};

/// The models of a kind as the core has them now.
fn now(kind: Kind) -> Vec<Model> {
    let a = app();
    match kind {
        Kind::Speech => a.ai_lyrics.borrow().models.iter().map(Model::from).collect(),
        Kind::Text => a.ai_sorting.borrow().models.iter().map(Model::from).collect(),
    }
}

/// The line under a model's name: what it is good at.
fn note_text(note: ModelNote) -> String {
    match note {
        ModelNote::Quickest => tr("The quickest. It misses many words."),
        ModelNote::Quick => tr("Quick, for a phone or an older computer."),
        ModelNote::QuickEnglish => tr("As quick as Base, and better at songs in English."),
        ModelNote::Light => tr("More exact than Base, and light enough for a phone."),
        ModelNote::Balanced => tr("A good balance of speed and exactness."),
        ModelNote::Exact => tr("More exact than Small, and slower."),
        ModelNote::ExactQuick => tr("Nearly as exact as Large, and quicker."),
        ModelNote::ExactFull => tr("Large Turbo Compact at full precision, in twice the memory."),
        ModelNote::MostExactLight => tr("Nearly as exact as Large, in half the memory. Slow."),
        ModelNote::MostExact => tr("The most exact, and the slowest."),
        ModelNote::Texts => tr("Small and quick, for moods and guessed styles."),
    }
}

/// "99 languages · needs 650 MB of memory", or the one language it understands.
fn needs_text(model: &Model) -> Option<String> {
    if model.memory_bytes == 0 {
        return None;
    }
    let memory = format::size(model.memory_bytes);
    Some(match &model.language {
        Some(tag) => {
            let language = languages::name(tag).unwrap_or_else(|| tag.clone());
            trf(
                "{language} only · needs {memory} of memory",
                &[("language", &language), ("memory", &memory)],
            )
        }
        None => trf(
            "{count} languages · needs {memory} of memory",
            &[("count", &model.languages.to_string()), ("memory", &memory)],
        ),
    })
}

/// The rows of a kind of model, kept to follow the core.
pub struct Models {
    kind: Kind,
    rows: Vec<Row>,
    /// The marks are being set to what the core says.
    quiet: Cell<bool>,
}

struct Row {
    id: String,
    row: adw::PreferencesRow,
    /// The round mark with the model's name and lines, which all choose it.
    mark: gtk::CheckButton,
    said: gtk::Label,
    download: gtk::Button,
    cancel: gtk::Button,
    delete: gtk::Button,
}

impl Models {
    /// The rows, and the heading over them; nothing where there are no models.
    pub fn new(kind: Kind) -> (Rc<Models>, Vec<gtk::Widget>) {
        let models = now(kind);
        let list = Rc::new_cyclic(|list: &Weak<Models>| {
            let mut rows: Vec<Row> = Vec::new();
            for model in &models {
                let group = rows.first().map(|row| row.mark.clone());
                rows.push(Row::new(kind, model, group.as_ref(), list.clone()));
            }
            Models {
                kind,
                rows,
                quiet: Cell::new(false),
            }
        });
        list.follow();
        let heading = (!models.is_empty()).then(|| heading(kind));
        let rows = list.rows.iter().map(|row| row.row.clone().upcast());
        let widgets = heading.into_iter().chain(rows).collect();
        (list, widgets)
    }

    /// Shows the models as the core has them now.
    pub fn follow(&self) {
        let models = now(self.kind);
        let marks = marked(&models);
        self.quiet.set(true);
        for row in &self.rows {
            if let Some(model) = models.iter().find(|m| m.id == row.id) {
                row.show(model, marks);
            }
        }
        self.quiet.set(false);
    }

    /// Chooses a model, after asking about its download where it has to have one.
    fn choose(&self, id: &str) {
        let kind = self.kind;
        let models = now(kind);
        let Some(index) = models.iter().position(|m| m.id == id) else {
            return;
        };
        let model = models[index].clone();
        match choosing(&models, index) {
            Choosing::Nothing => {}
            Choosing::AtOnce => {
                app().send(kind.choose(model.id));
            }
            Choosing::Ask { meanwhile } => spawn(async move {
                if ask_to_download(&model, meanwhile.as_deref()).await {
                    app().send(kind.choose(model.id));
                }
            }),
        }
    }
}

/// "Download the {model} Model?"; `meanwhile` is the one that is used until it is here.
async fn ask_to_download(model: &Model, meanwhile: Option<&str>) -> bool {
    let size = format::size(model.bytes);
    let body = match meanwhile {
        Some(current) => trf(
            "{size}. {current} is used until it is ready.",
            &[("size", &size), ("current", current)],
        ),
        None => trf("{size}, downloaded once.", &[("size", &size)]),
    };
    let question = adw::AlertDialog::new(
        Some(&trf("Download the {model} Model?", &[("model", &model.name)])),
        Some(&body),
    );
    question.add_response("cancel", &tr("Cancel"));
    question.add_response("download", &tr("Download"));
    question.set_response_appearance("download", adw::ResponseAppearance::Suggested);
    question.set_default_response(Some("download"));
    question.set_close_response("cancel");
    let parent = app().window.borrow().upgrade();
    popups::ask(&question, parent.as_ref()).await == "download"
}

/// "On-Device Models", and what there is to know before choosing one.
fn heading(kind: Kind) -> gtk::Widget {
    let words = match kind {
        Kind::Speech => tr("Larger models recognise singing better and take longer."),
        Kind::Text => tr("The text model reads titles and lyrics, for Mood and for guessed styles."),
    };
    let row = fields::heading_row(&tr("On-Device Models"));
    if let Some(row) = row.downcast_ref::<gtk::ListBoxRow>()
        && let Some(title) = row.child()
    {
        row.set_child(None::<&gtk::Widget>);
        let note = gtk::Label::builder().label(&words).xalign(0.0).wrap(true).build();
        note.add_css_class("group-note");
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
        texts.append(&title);
        texts.append(&note);
        row.set_child(Some(&texts));
    }
    row
}

impl Row {
    fn new(kind: Kind, model: &Model, group: Option<&gtk::CheckButton>, list: Weak<Models>) -> Row {
        let size = format::size(model.bytes);
        let name = format::dot_join([Some(model.name.as_str()), Some(size.as_str())]);
        let mut title = glib::markup_escape_text(&name).to_string();
        if model.recommended {
            let words = tr("Recommended for this device");
            let words = glib::markup_escape_text(&words);
            title.push_str(&format!(
                "  <span size=\"small\" weight=\"normal\" alpha=\"70%\">{words}</span>"
            ));
        }
        let line = |class: &str| {
            let label = gtk::Label::builder().xalign(0.0).wrap(true).build();
            label.add_css_class(class);
            label
        };
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
        let name_line = line("model-name");
        name_line.set_markup(&title);
        texts.append(&name_line);
        let under = [model.note.map(note_text), needs_text(model)];
        let under: Vec<String> = under.into_iter().flatten().collect();
        for words in &under {
            let label = line("model-line");
            label.set_label(words);
            texts.append(&label);
        }
        let mark = gtk::CheckButton::builder().child(&texts).build();
        mark.add_css_class("model-mark");
        mark.set_group(group);
        // A row is read as its name, its line and its state.
        mark.update_property(&[
            gtk::accessible::Property::Label(&name),
            gtk::accessible::Property::Description(&under.join(" ")),
        ]);
        let id = model.id.clone();
        mark.connect_toggled(move |mark| {
            let Some(list) = list.upgrade().filter(|list| !list.quiet.get()) else {
                return;
            };
            if mark.is_active() {
                list.choose(&id);
                // The mark stays with the one in use until the core has another.
                soon(move || list.follow());
            }
        });

        let said = gtk::Label::builder()
            .wrap(true)
            .xalign(1.0)
            .max_width_chars(28)
            .valign(gtk::Align::Center)
            .build();
        said.add_css_class("dim-label");
        let button = |label: &str| {
            let b = gtk::Button::with_label(label);
            b.set_valign(gtk::Align::Center);
            b
        };
        let (download, cancel, delete) = (
            button(&tr("Download")),
            button(&tr("Cancel")),
            button(&tr("Delete…")),
        );
        let id = model.id.clone();
        download.connect_clicked(move |_| {
            app().send(kind.download(id.clone()));
        });
        let id = model.id.clone();
        cancel.connect_clicked(move |_| {
            app().send(kind.cancel(id.clone()));
        });
        let (id, whose) = (model.id.clone(), model.name.clone());
        delete.connect_clicked(move |_| {
            let (id, name) = (id.clone(), whose.clone());
            spawn(async move {
                let question = adw::AlertDialog::new(
                    Some(&trf("Delete the {model} Model?", &[("model", &name)])),
                    Some(&tr("You can download it again.")),
                );
                question.add_response("cancel", &tr("Cancel"));
                question.add_response("delete", &tr("Delete"));
                question.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
                question.set_close_response("cancel");
                let parent = app().window.borrow().upgrade();
                if popups::ask(&question, parent.as_ref()).await == "delete" {
                    app().send(kind.delete(id));
                }
            });
        });
        let end = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        end.append(&said);
        for button in [&download, &cancel, &delete] {
            end.append(button);
        }
        let parts = Wrap::new(&mark, &end);
        parts.add_css_class("header");
        let row = adw::PreferencesRow::builder()
            .title(&name)
            .activatable(false)
            .focusable(false)
            .child(&parts)
            .build();
        Row {
            id: model.id.clone(),
            row,
            mark,
            said,
            download,
            cancel,
            delete,
        }
    }

    fn show(&self, model: &Model, marks: bool) {
        let end = model.end();
        let said = match &end.said {
            Said::Nothing => None,
            Said::Downloading(percent) => Some(trf(
                "Downloading… {percent}%",
                &[("percent", &percent.to_string())],
            )),
            Said::Ready => Some(tr("Ready")),
            Said::Failed(message) => Some(message.clone()),
            Said::Stopped(percent) => {
                Some(trf("Stopped at {percent}%", &[("percent", &percent.to_string())]))
            }
        };
        let next = end.used_next.then(|| tr("Used when it is ready"));
        let text: Vec<String> = [said, next].into_iter().flatten().collect();
        self.said.set_label(&text.join("\n"));
        self.said.set_visible(!text.is_empty());
        self.download.set_visible(end.download);
        self.cancel.set_visible(end.cancel);
        self.delete.set_visible(end.delete);
        // Without marks there is nothing to choose here.
        self.mark.set_can_target(marks);
        self.mark.set_focusable(marks);
        if marks {
            self.mark.remove_css_class("unmarked");
        } else {
            self.mark.add_css_class("unmarked");
        }
        if marks && model.in_use {
            self.mark.set_active(true);
        }
    }
}
