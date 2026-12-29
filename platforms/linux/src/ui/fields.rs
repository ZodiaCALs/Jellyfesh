//! Plugin settings forms (ADR-0004; schema profile 1.2,
//! docs/plugins/authoring.md): a row per setting from `logic::schema`,
//! under its `x-jf-group` heading, in the app's language when the plugin
//! has words for it (`localized_settings_schema`). Each field applies as it
//! is committed (docs/ui.md, "Allowed differences"). An appearance plugin's
//! settings (Customize) are tried on the whole app instead, and kept or
//! undone from Settings' bar (ADR-0046): its form shows the tried settings,
//! and its sliders try each value while they move.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, PluginSummary};
use serde_json::Value;

use crate::logic::schema::{self, Field, FieldKind};
use crate::logic::trial;
use crate::ui::i18n::tr;
use crate::ui::state::{Change, app};
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::glyph::{self, Glyph};

/// How long a slider waits after it stops before its value is sent.
const SLIDER_SETTLE: Duration = Duration::from_millis(150);

/// The language tag for `localized_settings_schema` from the locale the
/// app shows (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`); `None` in
/// English and the languages the app has no words for.
pub fn schema_language() -> Option<&'static str> {
    ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.trim().is_empty())
        .and_then(|v| schema::schema_language(&v))
}

/// The plugin's settings schema in the app's language (English where the
/// plugin has no words), else as written.
pub async fn schema_text(plugin: &PluginSummary) -> String {
    let fallback = plugin.settings_schema_json.clone();
    let Some(language) = schema_language() else {
        return fallback;
    };
    let id = plugin.id.clone();
    app()
        .query(move |core| core.localized_settings_schema(&id, language))
        .await
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback)
}

/// How long after a tried setting was sent its form counts as being edited
/// (a slider sends every [`TRIED_SLIDER_STEP`] while it moves).
const EDITING: Duration = Duration::from_millis(400);
/// How often a slider of tried settings sends its value while it moves.
const TRIED_SLIDER_STEP: Duration = Duration::from_millis(80);

thread_local! {
    /// When a tried setting was last sent (monotonic µs).
    static LAST_TRIED: Cell<i64> = const { Cell::new(i64::MIN / 2) };
}

/// Whether a form of tried settings is being edited (a slider moving).
pub fn editing() -> bool {
    LAST_TRIED.with(|t| glib::monotonic_time() - t.get() < EDITING.as_micros() as i64)
}

/// Whether the plugin's settings are tried before they are kept (an
/// appearance plugin's, ADR-0046).
fn tried(plugin: &str) -> bool {
    app()
        .sources
        .borrow()
        .plugins
        .iter()
        .find(|p| p.id == plugin)
        .is_some_and(|p| trial::tries_settings(&p.capabilities))
}

/// Sends `key` = `value` for the plugin, on top of its settings as the form
/// shows them: saved at once, or tried for an appearance plugin.
fn send(plugin: &str, key: &str, value: Value) {
    send_settings(plugin, schema::with_value(&settings_now(plugin), key, value));
}

/// Sends several settings at once, as [`send`] does one (a shortcut key taken
/// from another command changes both).
pub fn send_all(plugin: &str, changes: &[jf_core::ShortcutChange]) {
    if changes.is_empty() {
        return;
    }
    let settings = changes.iter().fold(settings_now(plugin), |json, change| {
        schema::with_value(&json, &change.setting, Value::String(change.value.clone()))
    });
    send_settings(plugin, settings);
}

fn send_settings(plugin: &str, settings_json: String) {
    let id = plugin.to_owned();
    let command = if tried(plugin) {
        LAST_TRIED.with(|t| t.set(glib::monotonic_time()));
        Command::TryPluginSettings { id, settings_json }
    } else {
        Command::SetPluginSettings { id, settings_json }
    };
    app().send(command);
}

/// The plugin's settings JSON as its form shows it: the tried settings
/// while a trial holds them (ADR-0046), else the core's.
pub fn settings_now(plugin: &str) -> String {
    let a = app();
    let stored = a
        .sources
        .borrow()
        .plugins
        .iter()
        .find(|p| p.id == plugin)
        .map(|p| p.settings_json.clone())
        .unwrap_or_default();
    trial::shown_settings(&a.trial.borrow(), plugin, &stored).to_owned()
}

/// A heading row between groups of settings inside an expander row.
pub fn heading_row(text: &str) -> gtk::Widget {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    label.add_css_class("heading");
    label.add_css_class("settings-group-heading");
    let row = gtk::ListBoxRow::builder()
        .child(&label)
        .activatable(false)
        .selectable(false)
        .build();
    row.upcast()
}

/// The row for one setting; `titles` has every setting's, by its name.
fn field_row(
    plugin: &str,
    settings_json: &str,
    field: &Field,
    titles: &Rc<HashMap<String, String>>,
) -> gtk::Widget {
    let current = schema::current(settings_json, field);
    let (id, key) = (plugin.to_owned(), field.key.clone());
    let title = field.title.clone();
    let widget: gtk::Widget = match &field.kind {
        FieldKind::Text { secret: true, .. } => {
            let row = adw::PasswordEntryRow::builder()
                .title(&title)
                .show_apply_button(true)
                .build();
            row.connect_apply(move |r| send(&id, &key, Value::String(r.text().to_string())));
            row.upcast()
        }
        FieldKind::Text { .. } => {
            let row = adw::EntryRow::builder()
                .title(&title)
                .show_apply_button(true)
                .build();
            if let Some(Value::String(s)) = &current {
                row.set_text(s);
            }
            row.connect_apply(move |r| send(&id, &key, Value::String(r.text().to_string())));
            row.upcast()
        }
        FieldKind::Color => color_row(&id, &key, &title, current.as_ref()),
        FieldKind::Toggle => {
            let row = adw::SwitchRow::builder()
                .title(&title)
                .active(current.as_ref().and_then(Value::as_bool).unwrap_or(false))
                .build();
            row.connect_active_notify(move |r| send(&id, &key, Value::Bool(r.is_active())));
            row.upcast()
        }
        FieldKind::Integer { min, max, step } | FieldKind::Number { min, max, step } => {
            let integer = matches!(field.kind, FieldKind::Integer { .. });
            let row = adw::SpinRow::with_range(*min, *max, *step);
            row.set_title(&title);
            if !integer {
                row.set_digits(2);
            }
            if let Some(v) = current.as_ref().and_then(Value::as_f64) {
                row.set_value(v);
            }
            row.connect_value_notify(move |r| send(&id, &key, number(r.value(), integer)));
            row.upcast()
        }
        FieldKind::Slider { min, max, step } => {
            slider_row(&id, &key, &title, (*min, *max, *step), current.as_ref())
        }
        FieldKind::Choice { options } => {
            let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
            let row = adw::ComboRow::builder()
                .title(&title)
                .model(&gtk::StringList::new(&labels))
                .build();
            crate::ui::prefs::choice(&row);
            if let Some(v) = &current
                && let Some(i) = options.iter().position(|(o, _)| o == v)
            {
                row.set_selected(i as u32);
            }
            let values: Vec<Value> = options.iter().map(|(v, _)| v.clone()).collect();
            row.connect_selected_notify(move |r| {
                if let Some(v) = values.get(r.selected() as usize) {
                    send(&id, &key, v.clone());
                }
            });
            row.upcast()
        }
        FieldKind::Checklist { options } => checklist_row(&id, field, options, current.as_ref()),
        FieldKind::Font { presets } => font_row(&id, &key, &title, presets, current.as_ref()),
        // It shows its description itself.
        FieldKind::Shortcut => return crate::ui::shortcuts::row(&id, field, titles),
    };
    if let Some(d) = &field.description {
        widget.set_tooltip_text(Some(d));
    }
    widget
}

/// A font setting (`"format": "font"`, ADR-0039): the font in use, drawn in
/// itself, and a picker of the presets and this computer's font families.
/// A family that is not installed says so; the system font stands in.
fn font_row(
    plugin: &str,
    key: &str,
    title: &str,
    presets: &[(String, String)],
    current: Option<&Value>,
) -> gtk::Widget {
    use crate::logic::fonts;
    let value = current.and_then(Value::as_str).unwrap_or_default().to_owned();
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(glib::markup_escape_text(&fonts::title(&value, presets)).as_str())
        .activatable(true)
        .build();
    crate::ui::prefs::wrap_row(&row);
    let installed = crate::ui::style::installed_families();
    let is_family = !value.is_empty() && !presets.iter().any(|(v, _)| *v == value);
    if is_family && !fonts::installed(&value, &installed) {
        row.set_subtitle(
            glib::markup_escape_text(&crate::ui::i18n::trf(
                "{font} isn’t on this device, so Jellyfesh uses the system font.",
                &[("font", value.as_str())],
            ))
            .as_str(),
        );
    }
    row.add_suffix(&glyph::forward());
    let (id, key, presets, title) = (
        plugin.to_owned(),
        key.to_owned(),
        presets.to_vec(),
        title.to_owned(),
    );
    row.connect_activated(move |row| {
        let (id, key) = (id.clone(), key.clone());
        font_dialog(row, &title, &presets, &value, move |chosen| {
            send(&id, &key, Value::String(chosen))
        });
    });
    row.upcast()
}

/// The font picker: a search field over the presets and the families, each
/// drawn in its own face; choosing one closes it.
fn font_dialog(
    parent: &impl IsA<gtk::Widget>,
    title: &str,
    presets: &[(String, String)],
    current: &str,
    choose: impl Fn(String) + 'static,
) {
    use crate::logic::fonts;
    let families = crate::ui::style::installed_families();
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(420)
        .content_height(560)
        .build();
    let search = gtk::SearchEntry::builder()
        .placeholder_text(tr("Search Fonts"))
        .hexpand(true)
        .build();
    search.update_property(&[gtk::accessible::Property::Label(&tr("Search Fonts"))]);
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.append(&search);
    content.append(&scroller);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&content));
    dialog.set_child(Some(&view));
    let choose = Rc::new(choose);
    let fill = {
        let (list, presets, current, dialog) = (
            list.clone(),
            presets.to_vec(),
            current.to_owned(),
            dialog.downgrade(),
        );
        let choose = choose.clone();
        move |query: &str| {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let choices = fonts::choices(&presets, &families, query);
            let mut heading_done = false;
            for choice in &choices {
                if choice.family && !heading_done {
                    heading_done = true;
                    let heading = gtk::Label::new(Some(&tr("Fonts on This Device")));
                    heading.add_css_class("heading");
                    heading.set_xalign(0.0);
                    heading.set_margin_top(8);
                    heading.set_margin_start(12);
                    let row = gtk::ListBoxRow::builder()
                        .child(&heading)
                        .activatable(false)
                        .selectable(false)
                        .build();
                    list.append(&row);
                }
                let label = gtk::Label::new(Some(&choice.title));
                label.set_xalign(0.0);
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                if choice.family {
                    let attrs = gtk::pango::AttrList::new();
                    attrs.insert(gtk::pango::AttrString::new_family(&choice.value));
                    label.set_attributes(Some(&attrs));
                }
                let row = adw::ActionRow::builder().activatable(true).build();
                row.add_prefix(&label);
                if choice.value == current {
                    row.add_suffix(&Glyph::new("check", 16));
                }
                let (value, choose, dialog) = (choice.value.clone(), choose.clone(), dialog.clone());
                row.connect_activated(move |_| {
                    choose(value.clone());
                    if let Some(d) = dialog.upgrade() {
                        d.close();
                    }
                });
                list.append(&row);
            }
            if choices.is_empty() {
                let empty = adw::ActionRow::builder().title(tr("No Fonts Found")).build();
                list.append(&empty);
            }
        }
    };
    fill("");
    search.connect_search_changed(move |s| fill(&s.text()));
    dialog.present(Some(parent));
}

fn number(v: f64, integer: bool) -> Value {
    if integer {
        Value::from(v.round() as i64)
    } else {
        serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number)
    }
}

/// `#RRGGBB` in a colour well.
fn color_row(plugin: &str, key: &str, title: &str, current: Option<&Value>) -> gtk::Widget {
    let row = adw::ActionRow::builder().title(title).build();
    let dialog = gtk::ColorDialog::builder().with_alpha(false).modal(true).build();
    let button = gtk::ColorDialogButton::new(Some(dialog));
    button.set_valign(gtk::Align::Center);
    button.update_property(&[gtk::accessible::Property::Label(title)]);
    if let Some([r, g, b]) = current.and_then(Value::as_str).and_then(schema::rgb) {
        button.set_rgba(&gtk::gdk::RGBA::new(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            1.0,
        ));
    }
    let (id, key) = (plugin.to_owned(), key.to_owned());
    button.connect_rgba_notify(move |b| {
        let c = b.rgba();
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let hex = format!(
            "#{:02X}{:02X}{:02X}",
            byte(c.red()),
            byte(c.green()),
            byte(c.blue())
        );
        send(&id, &key, Value::String(hex));
    });
    row.add_suffix(&button);
    row.set_activatable_widget(Some(&button));
    row.upcast()
}

/// A number between a minimum and a maximum, on a slider that sends its
/// value once it settles.
fn slider_row(
    plugin: &str,
    key: &str,
    title: &str,
    (min, max, step): (f64, f64, f64),
    current: Option<&Value>,
) -> gtk::Widget {
    let row = adw::ActionRow::builder().title(title).build();
    let scale = crate::ui::prefs::slider(gtk::Orientation::Horizontal, (min, max, step));
    scale.set_width_request(200);
    scale.set_valign(gtk::Align::Center);
    scale.set_draw_value(true);
    scale.set_value_pos(gtk::PositionType::Left);
    scale.set_digits(digits(step));
    scale.update_property(&[gtk::accessible::Property::Label(title)]);
    if let Some(v) = current.and_then(Value::as_f64) {
        scale.set_value(v);
    }
    let (id, key) = (plugin.to_owned(), key.to_owned());
    // Tried settings follow the slider while it moves (ADR-0046).
    let live = tried(&id).then(|| {
        let (id, key) = (id.clone(), key.clone());
        crate::ui::prefs::Throttle::every(TRIED_SLIDER_STEP, move |v: f64| send(&id, &key, number(v, false)))
    });
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    scale.connect_value_changed(move |s| {
        // Snap to the step, then send once the slider rests.
        let v = (((s.value() - min) / step).round() * step + min).clamp(min, max);
        if let Some(live) = &live {
            live.push(v);
            return;
        }
        if let Some(old) = pending.borrow_mut().take() {
            old.remove();
        }
        let (id, key, pending_done) = (id.clone(), key.clone(), pending.clone());
        let source = glib::timeout_add_local_once(SLIDER_SETTLE, move || {
            pending_done.borrow_mut().take();
            send(&id, &key, number(v, false));
        });
        *pending.borrow_mut() = Some(source);
    });
    row.add_suffix(&scale);
    row.upcast()
}

/// Enough decimals for `step`: 1 → 0, 0.1 → 1, 0.05 → 2.
fn digits(step: f64) -> i32 {
    let mut d = 0;
    let mut s = step.abs();
    while d < 3 && (s - s.round()).abs() > 1e-9 {
        s *= 10.0;
        d += 1;
    }
    d
}

/// An ordered checklist: each item with a check (shown or not) and Move Up
/// and Move Down; the setting lists the shown items in order.
fn checklist_row(
    plugin: &str,
    field: &Field,
    options: &[(String, String)],
    current: Option<&Value>,
) -> gtk::Widget {
    let row = adw::ExpanderRow::builder().title(&field.title).build();
    let items = Rc::new(RefCell::new(schema::checklist_rows(options, current)));
    let children: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let state = Rc::new(Checklist {
        plugin: plugin.to_owned(),
        key: field.key.clone(),
        row: row.downgrade(),
        items,
        children,
    });
    state.render();
    // The core may keep an item (Settings keeps one library place): show
    // what it has whenever it differs.
    let weak = Rc::downgrade(&state);
    let (field, options) = (field.clone(), options.to_vec());
    app().listen_for(&row, move |change| {
        let Some(state) = weak.upgrade() else { return };
        if matches!(change, Change::Sources | Change::Trial) {
            let now = schema::current(&settings_now(&state.plugin), &field);
            let rows = schema::checklist_rows(&options, now.as_ref());
            if schema::checklist_value(&rows) != schema::checklist_value(&state.items.borrow()) {
                *state.items.borrow_mut() = rows;
                state.render();
            }
        }
    });
    row.upcast()
}

struct Checklist {
    plugin: String,
    key: String,
    row: glib::WeakRef<adw::ExpanderRow>,
    items: Rc<RefCell<Vec<(String, String, bool)>>>,
    children: Rc<RefCell<Vec<gtk::Widget>>>,
}

impl Checklist {
    fn render(self: &Rc<Self>) {
        let Some(row) = self.row.upgrade() else { return };
        for c in self.children.borrow_mut().drain(..) {
            row.remove(&c);
        }
        let items = self.items.borrow().clone();
        let shown: Vec<&str> = items
            .iter()
            .filter(|(_, _, s)| *s)
            .map(|(_, l, _)| l.as_str())
            .collect();
        row.set_subtitle(&gtk::glib::markup_escape_text(&shown.join(" · ")));
        let last = items.len().saturating_sub(1);
        for (i, (_, label, on)) in items.iter().enumerate() {
            let item = adw::ActionRow::builder().title(label.as_str()).build();
            let check = gtk::CheckButton::builder()
                .active(*on)
                .valign(gtk::Align::Center)
                .build();
            check.update_property(&[gtk::accessible::Property::Label(label)]);
            let weak = Rc::downgrade(self);
            check.connect_toggled(move |c| {
                if let Some(s) = weak.upgrade() {
                    if let Some(entry) = s.items.borrow_mut().get_mut(i) {
                        entry.2 = c.is_active();
                    }
                    s.changed();
                }
            });
            item.add_prefix(&check);
            item.set_activatable_widget(Some(&check));
            for (glyph, name, to) in [
                ("up", tr("Move Up"), i.checked_sub(1)),
                ("down", tr("Move Down"), (i < last).then_some(i + 1)),
            ] {
                let b = buttons::icon(Circle::Small, glyph, &name);
                b.set_sensitive(to.is_some());
                let weak = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let (Some(s), Some(to)) = (weak.upgrade(), to) {
                        s.items.borrow_mut().swap(i, to);
                        s.changed();
                    }
                });
                item.add_suffix(&b);
            }
            row.add_row(&item);
            self.children.borrow_mut().push(item.upcast());
        }
    }

    /// Sends the shown items in order, and redraws the rows once the click
    /// that changed them has finished.
    fn changed(self: &Rc<Self>) {
        let value = schema::checklist_value(&self.items.borrow());
        send(&self.plugin, &self.key, value);
        let s = self.clone();
        glib::idle_add_local_once(move || s.render());
    }
}

/// The settings of a plugin under their headings: `(heading, rows)`, from
/// `schema_json` (the localised schema when the app shows another
/// language). A schema that cannot be read says so.
pub fn grouped_rows(plugin: &PluginSummary, schema_json: &str) -> Vec<(Option<String>, Vec<gtk::Widget>)> {
    match schema::fields(schema_json) {
        Ok(mut fields) => {
            // A command this platform does not have has no row.
            fields.retain(|f| {
                f.kind != FieldKind::Shortcut || crate::ui::shortcuts::has_row(&plugin.id, &f.key)
            });
            let titles: Rc<HashMap<String, String>> =
                Rc::new(fields.iter().map(|f| (f.key.clone(), f.title.clone())).collect());
            schema::grouped(fields)
                .into_iter()
                .map(|(group, fields)| {
                    let shown = settings_now(&plugin.id);
                    let rows = fields
                        .iter()
                        .map(|f| field_row(&plugin.id, &shown, f, &titles))
                        .collect();
                    (group, rows)
                })
                .collect()
        }
        Err(e) => {
            let row = adw::ActionRow::builder()
                .title(tr("Settings"))
                .subtitle(crate::ui::i18n::trf(
                    "This plugin's settings could not be read: {error}",
                    &[("error", &e)],
                ))
                .build();
            vec![(None, vec![row.upcast()])]
        }
    }
}
