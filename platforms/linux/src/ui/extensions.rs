//! Settings › Extensions (docs/ui.md "Settings"; ADR-0019, ADR-0020,
//! ADR-0021, ADR-0032): Jellyfesh Pro (where it comes from or what the code's
//! check said, Enter Code… where the build takes codes, Check Again and
//! Remove Code… for a code, and the legal pages),
//! then every extension (plugins that make lyrics or set the look and offer
//! no music): its switch, its account, its settings in the app's language
//! under their headings, and its version. AI Lyrics adds its On-Device
//! Models and the origins it may send audio to; Customize and other
//! appearance plugins add Reset to Defaults. Each ends with "Version ·
//! Author" and Uninstall…, which asks as for sources. AI Sorting adds its
//! text models and Clear Sorting Results (ADR-0030). A Pro extension says
//! so while Pro is inactive. Install from File… is in the Extensions
//! heading where the build may install plugins. An appearance plugin's
//! settings are tried on the whole app before they are kept (ADR-0046):
//! closing its row, or leaving the page, undoes what was not kept.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{
    AuthMethod, Command, PluginBadge, PluginKind, PluginSummary, SpeechModelStatus, TextModelStatus,
};

use crate::logic::account as account_words;
use crate::logic::format;
use crate::logic::plugins::extension_order;
use crate::logic::pro::{self as pro_words, Status};
use crate::logic::trial;
use crate::ui::account as account_sheets;
use crate::ui::fields;
use crate::ui::i18n::{tr, trf};
use crate::ui::pro;
use crate::ui::sources_ui;
use crate::ui::state::{Change, app, spawn};
use crate::ui::widgets::glyph;

/// What the extension rows are built from: they are built again only when
/// this changes, so a slider being dragged or a row left open stays.
fn shape(plugins: &[PluginSummary]) -> String {
    let a = app();
    let pro_active = a.pro.borrow().active;
    let ai = a.ai_lyrics.borrow().clone();
    let models: Vec<&str> = ai.models.iter().map(|m| m.id.as_str()).collect();
    let consents: Vec<(&str, &str)> = ai
        .consents
        .iter()
        .map(|c| (c.plugin.as_str(), c.origin.as_str()))
        .collect();
    let plugins: Vec<_> = plugins
        .iter()
        .map(|p| {
            (
                &p.id,
                &p.name,
                &p.version,
                p.enabled,
                p.account.is_some(),
                &p.settings_schema_json,
                &p.description,
                p.badge == PluginBadge::Official,
            )
        })
        .collect();
    let sorting = a.ai_sorting.borrow().clone();
    let text_models: Vec<&str> = sorting.models.iter().map(|m| m.id.as_str()).collect();
    format!(
        "{pro_active} {:?} {models:?} {consents:?} {plugins:?} {:?} {text_models:?}",
        ai.plugin, sorting.plugin
    )
}

pub fn page() -> gtk::Box {
    let p = crate::ui::prefs::section("extensions");

    let pro_group = adw::PreferencesGroup::builder().title("Jellyfesh Pro").build();
    p.append(&pro_group);
    let pro_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let fill_pro = {
        let group = pro_group.downgrade();
        move || {
            let Some(group) = group.upgrade() else { return };
            for w in pro_rows.borrow_mut().drain(..) {
                group.remove(&w);
            }
            for w in pro_rows_now() {
                group.add(&w);
                pro_rows.borrow_mut().push(w);
            }
        }
    };
    fill_pro();

    let group = crate::ui::prefs::group_with_buttons(&tr("Extensions"), &sources_ui::plugin_buttons());
    p.append(&group);
    let rows: Rc<RefCell<Vec<adw::ExpanderRow>>> = Rc::new(RefCell::new(Vec::new()));
    let shown = Rc::downgrade(&rows);
    // The row that says there are none.
    let nothing: RefCell<Option<adw::ActionRow>> = RefCell::new(None);
    let open: Rc<RefCell<HashSet<String>>> = Rc::new(RefCell::new(HashSet::new()));
    let models: Rc<RefCell<Vec<ModelRow>>> = Rc::new(RefCell::new(Vec::new()));
    let built = Rc::new(RefCell::new(String::new()));
    // Set by Reset to Defaults: the next settings from the core rebuild the
    // rows, whose fields all change.
    let force = Rc::new(Cell::new(true));
    let rebuild = {
        let group = group.downgrade();
        let models = models.clone();
        let force = force.clone();
        Rc::new(move || {
            let Some(group) = group.upgrade() else { return };
            let mut plugins: Vec<PluginSummary> = app()
                .sources
                .borrow()
                .plugins
                .iter()
                .filter(|p| p.kind == PluginKind::Extension)
                .cloned()
                .collect();
            plugins.sort_by_key(extension_order);
            let now = shape(&plugins);
            if !force.replace(false) && *built.borrow() == now {
                update_models(&models.borrow());
                return;
            }
            *built.borrow_mut() = now;
            for r in rows.borrow_mut().drain(..) {
                if r.is_expanded() {
                    open.borrow_mut().insert(r.widget_name().to_string());
                } else {
                    open.borrow_mut().remove(r.widget_name().as_str());
                }
                group.remove(&r);
            }
            if let Some(row) = nothing.take() {
                group.remove(&row);
            }
            models.borrow_mut().clear();
            if plugins.is_empty() {
                let row = adw::ActionRow::builder()
                    .title(tr("No Extensions Installed"))
                    .subtitle(tr("Install an extension from a .jfpkg file."))
                    .build();
                group.add(&row);
                nothing.replace(Some(row));
                return;
            }
            if let Some(id) = REVEAL.with(|r| r.borrow_mut().take()) {
                open.borrow_mut().insert(id);
            }
            for plugin in &plugins {
                let (row, model_rows) = extension_row(plugin, force.clone());
                row.set_widget_name(&plugin.id);
                row.set_expanded(open.borrow().contains(&plugin.id));
                group.add(&row);
                rows.borrow_mut().push(row);
                models.borrow_mut().extend(model_rows);
            }
        })
    };
    rebuild();
    // Customize… (Appearance) opens the extension that sets the look.
    OPENER.with(|o| {
        *o.borrow_mut() = Some(Box::new(move |id: &str| {
            let Some(rows) = shown.upgrade() else { return false };
            let found = rows.borrow().iter().find(|r| r.widget_name() == id).cloned();
            if let Some(r) = &found {
                r.set_expanded(true);
                r.grab_focus();
            }
            found.is_some()
        }))
    });
    // A trial of an appearance plugin's settings that ends without being
    // kept (Undo) leaves fields showing what was tried: they are built again
    // with the stored settings, unless a slider is still moving (a try back
    // at the stored settings ended it). Reset to Defaults rebuilds them too.
    let tried_last: Rc<RefCell<Option<(String, String)>>> = Rc::new(RefCell::new(None));
    let after_trial = {
        let rebuild = rebuild.clone();
        let force = force.clone();
        move || {
            let a = app();
            let shown = a.trial.borrow().clone();
            let was = tried_last.replace(
                shown
                    .plugin
                    .clone()
                    .zip(shown.plugin_settings_json.clone())
                    .filter(|_| shown.active),
            );
            let undone = was.is_some_and(|(id, tried)| {
                shown.plugin.as_deref() != Some(id.as_str()) && fields::settings_now(&id) != tried
            });
            if (undone && !fields::editing()) || force.get() {
                force.set(true);
                rebuild();
            }
        }
    };
    app().listen_for(&p, move |c| match c {
        Change::Sources | Change::AiLyrics | Change::AiSorting => rebuild(),
        Change::Pro => {
            fill_pro();
            rebuild();
        }
        Change::Trial => after_trial(),
        _ => {}
    });
    // Settings tried here and not kept go when the page is left.
    crate::ui::trialbar::undo_when_left(&p);
    p
}

/// The Jellyfesh Pro group's rows for the `Pro` slice: the account's first, then the
/// code's.
fn pro_rows_now() -> Vec<gtk::Widget> {
    let state = app().pro.borrow().clone();
    let mut out: Vec<gtk::Widget> = Vec::new();
    let now = glib::real_time() / 1_000;
    let offers = account_words::offers(&state);
    if let Some(account) = state.account.as_ref().filter(|_| state.accounts) {
        out.extend(account_rows(account, &offers, now));
    }
    // Without a code an account's line says it all, but for Pro that comes from
    // elsewhere.
    let status = pro_words::status(&state, now, pro::utc_offset_s());
    if out.is_empty() || state.code.is_some() || status != Status::Inactive {
        out.extend(code_rows(
            &state,
            &status,
            offers.sign_in && state.account.is_none(),
        ));
    }
    if let Some(sent) = pro_words::sent(&state) {
        out.push(note_row(&pro::sent_text(sent)));
    }
    if pro_words::actions(&state).enter_code {
        let enter = open_row(&tr("Enter Code…"));
        enter.connect_activated(|_| pro::enter_code());
        out.push(enter.upcast());
    }
    if let Some(links) = pro::legal_links(true) {
        let row = gtk::ListBoxRow::builder()
            .child(&links)
            .activatable(false)
            .selectable(false)
            .build();
        out.push(row.upcast());
    }
    out
}

/// A line in the group, what there is to add `under` it, and its buttons beside it or
/// below.
fn status_row(text: &str, under: &[Option<String>], buttons: &[gtk::Button]) -> gtk::Widget {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(text).as_str())
        .title_lines(0)
        .subtitle_lines(0)
        .build();
    let under: Vec<&str> = under.iter().flatten().map(String::as_str).collect();
    if !under.is_empty() {
        row.set_subtitle(&glib::markup_escape_text(&under.join("\n")));
    }
    for button in buttons {
        button.set_valign(gtk::Align::Center);
        row.add_suffix(button);
    }
    if !buttons.is_empty() {
        crate::ui::prefs::wrap_row(&row);
    }
    row.upcast()
}

/// What the group says about all of it, quieter.
fn note_row(text: &str) -> gtk::Widget {
    let label = gtk::Label::builder()
        .label(text)
        .wrap(true)
        .xalign(0.0)
        .margin_top(8)
        .margin_bottom(8)
        .margin_start(12)
        .margin_end(12)
        .css_classes(["dim-label"])
        .build();
    gtk::ListBoxRow::builder()
        .child(&label)
        .activatable(false)
        .selectable(false)
        .build()
        .upcast()
}

/// A row that opens a sheet.
fn open_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).activatable(true).build();
    row.add_suffix(&glyph::forward());
    row
}

fn check_button(checking: bool) -> gtk::Button {
    let label = if checking {
        tr("Checking…")
    } else {
        tr("Check Again")
    };
    let check = gtk::Button::with_label(&label);
    check.set_sensitive(!checking);
    check.connect_clicked(|_| pro::check_again());
    check
}

/// The account (ADR-0057): who is signed in and how the account stands, Your Account…,
/// and what there is to do about it.
fn account_rows(account: &jf_core::ProAccount, offers: &account_words::Offers, now: i64) -> Vec<gtk::Widget> {
    let line = account_words::line(account, now, pro::utc_offset_s());
    let mut buttons = Vec::new();
    if offers.sign_in {
        let sign_in = gtk::Button::with_label(&tr("Sign In…"));
        sign_in.add_css_class("suggested-action");
        sign_in.connect_clicked(|_| pro::sign_in_again());
        buttons.push(sign_in);
    }
    if offers.check_again {
        buttons.push(check_button(offers.checking));
    }
    if offers.sign_out {
        let out = gtk::Button::with_label(&tr("Sign Out…"));
        out.connect_clicked(|_| account_sheets::sign_out());
        buttons.push(out);
    }
    let problem = account_words::check_failed(account);
    let under = [
        account_words::works_until(account).map(account_sheets::works_until_text),
        problem.map(|problem| account_sheets::error_text(problem, &app().pro.borrow())),
    ];
    let text = account_sheets::line_text(&line);
    let mut rows = vec![status_row(&text, &under, &buttons)];
    if offers.choose_password {
        let change = gtk::Button::with_label(&tr("Change Password…"));
        change.connect_clicked(|_| account_sheets::your_account(true));
        let words = tr("Your password was made for you. Choose your own.");
        rows.push(status_row(&words, &[], &[change]));
    }
    if offers.your_account {
        let yours = open_row(&tr("Your Account…"));
        yours.connect_activated(|_| account_sheets::your_account(false));
        rows.push(yours.upcast());
    }
    rows
}

/// The code, or that Pro comes from elsewhere or not at all, and Sign In… where nobody
/// is signed in.
fn code_rows(state: &jf_core::ProSnapshot, status: &Status, sign_in: bool) -> Vec<gtk::Widget> {
    let actions = pro_words::actions(state);
    let mut buttons = Vec::new();
    let waits = pro_words::offer(state).is_some();
    if waits {
        let device = gtk::Button::with_label(&tr("Sign In This Device…"));
        device.add_css_class("suggested-action");
        device.connect_clicked(|_| crate::ui::prosignin::present());
        buttons.push(device);
    }
    if sign_in {
        let account = gtk::Button::with_label(&tr("Sign In…"));
        if !waits {
            account.add_css_class("suggested-action");
        }
        account.connect_clicked(|_| pro::sign_in_again());
        buttons.push(account);
    }
    if actions.check_again {
        buttons.push(check_button(actions.checking));
    }
    if actions.remove_code {
        let remove = gtk::Button::with_label(&tr("Remove Code…"));
        remove.connect_clicked(|_| pro::remove_code());
        buttons.push(remove);
    }
    // Until when it works without this device signed in, and until when at all.
    let under = [
        pro_words::sign_in_by(state).map(pro::sign_in_text),
        pro_words::expiry(state).map(pro::expiry_text),
    ];
    vec![status_row(&pro::status_text(status), &under, &buttons)]
}

/// Where an on-device model is: AI Lyrics' speech models and AI Sorting's
/// text models alike.
enum Shown {
    NotDownloaded,
    Downloading { fraction: f32 },
    Ready,
    Failed { message: String },
}

impl From<&SpeechModelStatus> for Shown {
    fn from(s: &SpeechModelStatus) -> Shown {
        match s {
            SpeechModelStatus::NotDownloaded => Shown::NotDownloaded,
            SpeechModelStatus::Downloading { fraction } => Shown::Downloading { fraction: *fraction },
            SpeechModelStatus::Ready => Shown::Ready,
            SpeechModelStatus::Failed { message } => Shown::Failed {
                message: message.clone(),
            },
        }
    }
}

impl From<&TextModelStatus> for Shown {
    fn from(s: &TextModelStatus) -> Shown {
        match s {
            TextModelStatus::NotDownloaded => Shown::NotDownloaded,
            TextModelStatus::Downloading { fraction } => Shown::Downloading { fraction: *fraction },
            TextModelStatus::Ready => Shown::Ready,
            TextModelStatus::Failed { message } => Shown::Failed {
                message: message.clone(),
            },
        }
    }
}

/// A speech model (AI Lyrics) or a text model (AI Sorting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Model {
    Speech,
    Text,
}

/// An on-device model's row, kept to follow its download.
struct ModelRow {
    id: String,
    model: Model,
    status: gtk::Label,
    download: gtk::Button,
    cancel: gtk::Button,
    delete: gtk::Button,
}

impl ModelRow {
    fn show(&self, state: &Shown) {
        let (text, download, cancel, delete) = match state {
            Shown::NotDownloaded => (String::new(), true, false, false),
            Shown::Downloading { fraction } => (
                trf(
                    "Downloading… {percent}%",
                    &[("percent", &format!("{:.0}", (fraction * 100.0).clamp(0.0, 100.0)))],
                ),
                false,
                true,
                false,
            ),
            Shown::Ready => (tr("Ready"), false, false, true),
            Shown::Failed { message } => (message.clone(), true, false, false),
        };
        self.status.set_label(&text);
        self.status.set_visible(!text.is_empty());
        self.download.set_visible(download);
        self.cancel.set_visible(cancel);
        self.delete.set_visible(delete);
    }
}

fn update_models(rows: &[ModelRow]) {
    let ai = app().ai_lyrics.borrow().clone();
    let sorting = app().ai_sorting.borrow().clone();
    for row in rows {
        let state: Option<Shown> = match row.model {
            Model::Speech => ai
                .models
                .iter()
                .find(|m| m.id == row.id)
                .map(|m| (&m.state).into()),
            Model::Text => sorting
                .models
                .iter()
                .find(|m| m.id == row.id)
                .map(|m| (&m.state).into()),
        };
        if let Some(state) = state {
            row.show(&state);
        }
    }
}

/// "Base · 142 MB".
fn model_line(name: &str, bytes: u64) -> String {
    let size = format::size(bytes);
    format::dot_join([Some(name), Some(size.as_str())])
}

fn model_row(model: Model, id: &str, name: &str, bytes: u64, state: &Shown) -> (adw::ActionRow, ModelRow) {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&model_line(name, bytes)).as_str())
        .build();
    let status = gtk::Label::new(None);
    status.add_css_class("dim-label");
    status.set_valign(gtk::Align::Center);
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
    let id_ = id.to_owned();
    download.connect_clicked(move |_| {
        let id = id_.clone();
        app().send(match model {
            Model::Speech => Command::DownloadSpeechModel { id },
            Model::Text => Command::DownloadTextModel { id },
        });
    });
    let id_ = id.to_owned();
    cancel.connect_clicked(move |_| {
        let id = id_.clone();
        app().send(match model {
            Model::Speech => Command::CancelSpeechModelDownload { id },
            Model::Text => Command::CancelTextModelDownload { id },
        });
    });
    let (id_, name) = (id.to_owned(), name.to_owned());
    delete.connect_clicked(move |_| {
        let id = id_.clone();
        let name = name.clone();
        spawn(async move {
            let a = app();
            let dialog = adw::AlertDialog::new(
                Some(&trf("Delete the {model} Model?", &[("model", &name)])),
                Some(&tr("You can download it again.")),
            );
            dialog.add_response("cancel", &tr("Cancel"));
            dialog.add_response("delete", &tr("Delete"));
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            dialog.set_close_response("cancel");
            let parent = a.window.borrow().upgrade();
            if crate::ui::popups::ask(&dialog, parent.as_ref()).await == "delete" {
                a.send(match model {
                    Model::Speech => Command::DeleteSpeechModel { id },
                    Model::Text => Command::DeleteTextModel { id },
                });
            }
        });
    });
    row.add_suffix(&status);
    row.add_suffix(&download);
    row.add_suffix(&cancel);
    row.add_suffix(&delete);
    let kept = ModelRow {
        id: id.to_owned(),
        model,
        status,
        download,
        cancel,
        delete,
    };
    kept.show(state);
    (row, kept)
}

/// A heading inside an extension's row.
fn heading(text: &str) -> gtk::Widget {
    fields::heading_row(text)
}

/// One extension: its name and summary, and when open its switch, account,
/// settings, its own rows and its version.
fn extension_row(plugin: &PluginSummary, rebuild: Rc<Cell<bool>>) -> (adw::ExpanderRow, Vec<ModelRow>) {
    let a = app();
    let needs_pro = plugin.requires_pro && !a.pro.borrow().active;
    let row = adw::ExpanderRow::builder()
        .title(glib::markup_escape_text(&plugin.name).as_str())
        .build();
    if let Some(d) = plugin.description.as_deref().filter(|d| !d.trim().is_empty()) {
        row.set_subtitle(glib::markup_escape_text(d).as_str());
    }
    if let Some(icon) = &plugin.icon {
        let image = gtk::Image::from_file(icon);
        image.set_pixel_size(28);
        image.add_css_class("plugin-icon");
        row.add_prefix(&image);
    }
    if needs_pro {
        let badge = gtk::Label::new(Some("Pro"));
        badge.add_css_class("badge");
        badge.add_css_class("pro");
        badge.set_valign(gtk::Align::Center);
        badge.update_property(&[gtk::accessible::Property::Label("Jellyfesh Pro")]);
        row.add_suffix(&badge);
    }

    // An unofficial extension follows Allow Unofficial Plugins, as sources do,
    // and asks nothing of its own (ADR-0033).
    let enabled = adw::SwitchRow::builder()
        .title(tr("Enabled"))
        .active(plugin.enabled)
        .sensitive(crate::logic::unofficial::can_switch(
            plugin.badge == jf_core::PluginBadge::Official,
            app().sources.borrow().allow_community,
        ))
        .build();
    let id = plugin.id.clone();
    enabled.connect_active_notify(move |r| {
        app().send(Command::SetPluginEnabled {
            id: id.clone(),
            enabled: r.is_active(),
        });
    });
    row.add_row(&enabled);
    if needs_pro {
        let part = adw::ActionRow::builder()
            .title(tr("Part of Jellyfesh Pro."))
            .build();
        let more = gtk::Button::with_label(&tr("Learn More…"));
        more.set_valign(gtk::Align::Center);
        more.connect_clicked(|_| pro::present_sheet());
        part.add_suffix(&more);
        row.add_row(&part);
    }
    if !plugin.auth_methods.is_empty() {
        row.add_row(&account_row(plugin));
    }

    // The settings, in the app's language once the core has them.
    let anchor = row.downgrade();
    let shown = plugin.clone();
    let settings: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let tail: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let tail_rows = tail.clone();
    spawn(async move {
        let schema = fields::schema_text(&shown).await;
        let Some(row) = anchor.upgrade() else { return };
        // The rows after the settings move below them.
        for w in tail_rows.borrow().iter() {
            row.remove(w);
        }
        for (group, widgets) in fields::grouped_rows(&shown, &schema) {
            if let Some(g) = group {
                let h = heading(&g);
                row.add_row(&h);
                settings.borrow_mut().push(h);
            }
            for w in widgets {
                row.add_row(&w);
                settings.borrow_mut().push(w);
            }
        }
        for w in tail_rows.borrow().iter() {
            row.add_row(w);
        }
    });

    let mut model_rows = Vec::new();
    let add_tail = |w: gtk::Widget| {
        row.add_row(&w);
        tail.borrow_mut().push(w);
    };
    let ai = a.ai_lyrics.borrow().clone();
    let makes_lyrics = ai.plugin.as_deref() == Some(plugin.id.as_str())
        || plugin.capabilities.iter().any(|c| c == "make_lyrics");
    if makes_lyrics && !ai.models.is_empty() {
        add_tail(heading(&tr("On-Device Models")));
        for m in &ai.models {
            let (r, kept) = model_row(Model::Speech, &m.id, &m.name, m.bytes, &(&m.state).into());
            add_tail(r.upcast());
            model_rows.push(kept);
        }
    }
    // AI Sorting: its text models, and Clear Sorting Results (the results
    // stay on this device).
    let sorting = a.ai_sorting.borrow().clone();
    if sorting.plugin.as_deref() == Some(plugin.id.as_str()) {
        if !sorting.models.is_empty() {
            add_tail(heading(&tr("On-Device Models")));
            for m in &sorting.models {
                let (r, kept) = model_row(Model::Text, &m.id, &m.name, m.bytes, &(&m.state).into());
                add_tail(r.upcast());
                model_rows.push(kept);
            }
        }
        let clear = adw::ActionRow::builder()
            .title(tr("Clear Sorting Results"))
            .activatable(true)
            .build();
        clear.connect_activated(|_| {
            let a = app();
            a.send(Command::ClearSortingResults);
            a.toast(&tr("Sorting Results Cleared"));
        });
        add_tail(clear.upcast());
    }
    if makes_lyrics {
        let consents: Vec<_> = ai
            .consents
            .iter()
            .filter(|c| c.plugin == plugin.id)
            .cloned()
            .collect();
        if !consents.is_empty() {
            add_tail(heading(&tr("Sending Audio")));
            for c in consents {
                let r = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&c.origin).as_str())
                    .build();
                let stop = gtk::Button::with_label(&tr("Stop Allowing"));
                stop.set_valign(gtk::Align::Center);
                stop.connect_clicked(move |_| {
                    app().send(Command::RevokeAudioUpload {
                        plugin: c.plugin.clone(),
                        origin: c.origin.clone(),
                    });
                });
                r.add_suffix(&stop);
                add_tail(r.upcast());
            }
        }
    }
    let version = trf("Version {version}", &[("version", &plugin.version)]);
    let about = format::dot_join([Some(version.as_str()), Some(plugin.author.as_str())]);
    let about_row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&about).as_str())
        .build();
    about_row.add_css_class("dim-label");
    if trial::tries_settings(&plugin.capabilities) {
        let b = gtk::Button::with_label(&tr("Reset to Defaults"));
        b.set_valign(gtk::Align::Center);
        let id = plugin.id.clone();
        b.connect_clicked(move |_| {
            // The fields show the defaults once the core has them. They are
            // tried like any change here (ADR-0046): `{}` is every default.
            rebuild.set(true);
            app().send(Command::TryPluginSettings {
                id: id.clone(),
                settings_json: "{}".into(),
            });
        });
        about_row.add_suffix(&b);
        // Closing the row is leaving its settings: what was tried goes.
        row.connect_expanded_notify(|r| {
            if !r.is_expanded() {
                crate::ui::trialbar::left();
            }
        });
    }
    add_tail(about_row.upcast());
    let remove = adw::ActionRow::builder().title(tr("Uninstall…")).build();
    let b = gtk::Button::with_label(&tr("Uninstall…"));
    b.add_css_class("destructive-action");
    b.set_valign(gtk::Align::Center);
    let (id, name) = (plugin.id.clone(), plugin.name.clone());
    b.connect_clicked(move |b| {
        let (b, id, name) = (b.clone(), id.clone(), name.clone());
        spawn(async move {
            if sources_ui::confirm_uninstall(&b, &name).await {
                app().send(Command::UninstallPlugin { id });
            }
        });
    });
    remove.add_suffix(&b);
    remove.set_activatable_widget(Some(&b));
    add_tail(remove.upcast());
    (row, model_rows)
}

/// Sign In (or Enter API Key), or what is signed in and Sign Out; a
/// key-only sign-in (AI Lyrics' online mode) says "API Key Added".
fn account_row(plugin: &PluginSummary) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(tr("Account")).build();
    if let Some(name) = &plugin.account {
        let line = if plugin.auth_methods == [AuthMethod::ApiKey] {
            tr("API Key Added")
        } else {
            trf("Signed in as {account}", &[("account", name)])
        };
        row.set_subtitle(glib::markup_escape_text(&line).as_str());
        let out = gtk::Button::with_label(&tr("Sign Out"));
        out.set_valign(gtk::Align::Center);
        let id = plugin.id.clone();
        out.connect_clicked(move |_| {
            app().send(Command::Logout { plugin: id.clone() });
        });
        row.add_suffix(&out);
    } else {
        for method in &plugin.auth_methods {
            let b = gtk::Button::with_label(&sources_ui::method_label(*method));
            b.set_valign(gtk::Align::Center);
            b.set_sensitive(plugin.enabled);
            let (id, name, method) = (plugin.id.clone(), plugin.name.clone(), *method);
            b.connect_clicked(move |b| {
                let start = Command::BeginLogin {
                    plugin: id.clone(),
                    method,
                };
                sources_ui::sign_in(b, &id, &name, start);
            });
            row.add_suffix(&b);
        }
    }
    row
}

/// Opens the extension with `capability` on this page: `appearance` for
/// Appearance › Customize…, `make_lyrics` for Open AI Lyrics Settings. Shown
/// at once when the page is up, else when it is built.
pub fn reveal(capability: &str) {
    let Some(id) = app()
        .sources
        .borrow()
        .plugins
        .iter()
        .find(|p| p.kind == PluginKind::Extension && p.capabilities.iter().any(|c| c == capability))
        .map(|p| p.id.clone())
    else {
        return;
    };
    let opened = OPENER.with(|o| o.borrow().as_ref().is_some_and(|f| f(&id)));
    if !opened {
        REVEAL.with(|r| *r.borrow_mut() = Some(id));
    }
}

type Opener = Box<dyn Fn(&str) -> bool>;

thread_local! {
    /// The extension to open when the page is built next.
    static REVEAL: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Opens an extension's row on the page that is up.
    static OPENER: RefCell<Option<Opener>> = const { RefCell::new(None) };
}
