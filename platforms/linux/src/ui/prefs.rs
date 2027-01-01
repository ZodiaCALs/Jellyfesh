//! Settings › Appearance, Playback and Library, with their groups and rows
//! in the order docs/ui.md ("Settings") gives every app; Sources,
//! Extensions and About are in their own modules, and `pages::settings`
//! shows them as one page of the main window.
//!
//! Every control edits a copy of the core's `Settings` slice and sends it
//! back (`SetSettings`), or sends the matching command; controls update from
//! the slice when it changes, never from their own state. Everything applies
//! at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use jf_core::{Command, EqSettings, MiniPlayerSize, ReplayGainMode, ScanStatus, Settings};

use crate::logic::appearance::{self as look, ACCENT_HUES};
use crate::logic::{eq, format, layout, playback, quality, radio};
use crate::ui::actions;
use crate::ui::i18n::{tr, trc, trf, trn};
use crate::ui::state::{Change, app, spawn};
use crate::ui::widgets::buttons::{self, Circle};
use crate::ui::widgets::evencolumns::EvenColumns;
use crate::ui::widgets::glyph;
use crate::ui::widgets::markbox::{MarkBox, follow_segments};
use crate::ui::widgets::preview::{ColorDot, HueSlider, Picture, Preview};
use crate::ui::widgets::wrap::Wrap;
use crate::ui::window;

/// A section of Settings: its groups in a column (the page shows one
/// section at a time, `pages::settings`).
pub fn section(name: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.add_css_class("settings-section");
    b.set_widget_name(name);
    b
}

pub(crate) fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    if let Some(d) = description {
        g.set_description(Some(d));
    }
    g
}

/// A group whose heading has buttons: at the end of its line, or under it
/// where the line is too narrow for both (`widgets::wrap`). The group's own
/// heading would cut the title there.
pub(crate) fn group_with_buttons(title: &str, buttons: &impl IsA<gtk::Widget>) -> adw::PreferencesGroup {
    group_with_head(title, &Wrap::head(&heading_label(title), buttons))
}

/// A group whose heading has a glyph before its words.
fn group_with_glyph(name: &str, title: &str) -> adw::PreferencesGroup {
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    head.append(&glyph::Glyph::new(name, 22));
    head.append(&heading_label(title));
    group_with_head(title, &head)
}

/// A group's title, as libadwaita makes its own.
fn heading_label(title: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .wrap(true)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    label.add_css_class("heading");
    label
}

/// A group with `head` for its heading.
fn group_with_head(title: &str, head: &(impl IsA<gtk::Widget> + Clone)) -> adw::PreferencesGroup {
    head.set_hexpand(true);
    let group = adw::PreferencesGroup::builder().header_suffix(head).build();
    group.update_property(&[gtk::accessible::Property::Label(title)]);
    // The place of the group's own title and description takes half the line,
    // empty as it is.
    let labels = head
        .parent()
        .and_then(|around| around.ancestor(gtk::Box::static_type()))
        .and_then(|line| line.first_child())
        .filter(|labels| !head.is_ancestor(labels));
    if let Some(labels) = labels {
        labels.set_visible(false);
    }
    group
}

/// A settings page's slider, which leaves the wheel to the page: the pointer
/// comes to rest on one while the person scrolls by, and must not move it. It
/// is dragged, or set with the arrow keys.
pub(crate) fn slider(orientation: gtk::Orientation, (min, max, step): (f64, f64, f64)) -> gtk::Scale {
    let scale = gtk::Scale::with_range(orientation, min, max, step);
    let controllers = scale.observe_controllers();
    let wheels: Vec<gtk::EventControllerScroll> = (0..controllers.n_items())
        .filter_map(|i| controllers.item(i).and_downcast())
        .collect();
    for wheel in &wheels {
        scale.remove_controller(wheel);
    }
    scale
}

/// A combo row over fixed choices, its drop-down under its title when the
/// row is narrow ([`wrap_row`]).
pub(crate) fn combo(title: &str, subtitle: Option<&str>, choices: &[String]) -> adw::ComboRow {
    let names: Vec<&str> = choices.iter().map(String::as_str).collect();
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&names))
        .build();
    if let Some(s) = subtitle {
        row.set_subtitle(s);
    }
    choice(&row);
    row
}

/// Shows a combo row's chosen value and an arrow as a capsule (docs/ui.md,
/// "Buttons (v0.1.2)"; `box.choice`), under the title when the row is
/// narrow ([`wrap_row`]). The two are libadwaita's own, at the row's end: a
/// one-line list with the value, and its triangle, which gives way to the
/// app's chevron. A version that builds the row some other way keeps its
/// own drawing.
pub(crate) fn choice(row: &adw::ComboRow) {
    fn find(widget: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
        if is(widget) {
            return Some(widget.clone());
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            if let Some(found) = find(&c, is) {
                return Some(found);
            }
            child = c.next_sibling();
        }
        None
    }
    let value = find(row.upcast_ref(), &|w| {
        w.is::<gtk::ListView>() && w.has_css_class("inline")
    });
    if let Some(capsule) = value.and_then(|v| v.parent()) {
        capsule.add_css_class("choice");
        capsule.set_valign(gtk::Align::Center);
        let triangle = find(&capsule, &|w| w.has_css_class("dropdown-arrow"));
        if let Some(triangle) = triangle
            && let Some(place) = triangle.parent().and_downcast::<gtk::Box>()
        {
            triangle.set_visible(false);
            place.append(&glyph::Glyph::new("down", 16));
        }
    }
    wrap_row(row);
}

/// Lays an action row out as a [`WrapRow`]: its suffixes (a combo row's
/// drop-down, a row's buttons) beside its title, or under it when the row
/// is too narrow for both, as Jellyfesh Web's rows wrap, instead of
/// cutting a value short ("Ori…" in a 360 px window) or squeezing the
/// title. The row keeps its own parts: its title box and suffixes move out
/// of its header box (an action row's prefixes, icon, title box and
/// suffixes) into a [`Wrap`] that takes the header's place and class. The
/// row still refers to that header box (and the prefixes and icon in it),
/// so the box is kept for as long as the row. A row without suffixes, or
/// laid out some other way, is left as it is.
pub(crate) fn wrap_row(row: &impl IsA<adw::ActionRow>) {
    let row: &adw::ActionRow = row.as_ref();
    let Some(header) = row.child().and_downcast::<gtk::Box>() else {
        return;
    };
    let part = |class: &str| {
        let mut child = header.first_child();
        while let Some(c) = child {
            if c.has_css_class(class) {
                return Some(c);
            }
            child = c.next_sibling();
        }
        None
    };
    let (Some(texts), Some(suffixes)) = (part("title"), part("suffixes").filter(|s| s.is_visible())) else {
        return;
    };
    header.remove(&texts);
    header.remove(&suffixes);
    let wrap = Wrap::new(&texts, &suffixes);
    wrap.add_css_class("header");
    row.set_child(Some(&wrap));
    row.connect_destroy(move |_| {
        let _ = &header;
    });
}

/// Runs `apply` when the settings slice changes while `widget` exists, and
/// once now; `guard` is set meanwhile so change handlers stay quiet.
pub(crate) fn follow_settings(
    widget: &impl IsA<gtk::Widget>,
    guard: Rc<Cell<bool>>,
    apply: impl Fn(&Settings) + 'static,
) {
    let run = move || {
        let s = app().settings.borrow().clone();
        guard.set(true);
        apply(&s);
        guard.set(false);
    };
    run();
    app().listen_for(widget, move |c| {
        if matches!(c, Change::Settings) {
            run();
        }
    });
}

/// Settings changes from a slider are sent at most this often while it
/// moves (the core stores each one).
const SLIDER_THROTTLE: Duration = Duration::from_millis(100);

/// Sends the latest value given to [`Throttle::push`] at most every
/// [`SLIDER_THROTTLE`] (or its own interval), and the last one when the
/// slider stops.
pub(crate) struct Throttle<T: Copy + 'static> {
    pending: Rc<Cell<Option<T>>>,
    timer: Rc<RefCell<Option<glib::SourceId>>>,
    send: Rc<dyn Fn(T)>,
    every: Duration,
}

impl<T: Copy + 'static> Throttle<T> {
    fn new(send: impl Fn(T) + 'static) -> Throttle<T> {
        Throttle::every(SLIDER_THROTTLE, send)
    }

    /// Sends at most once per `every`.
    pub(crate) fn every(every: Duration, send: impl Fn(T) + 'static) -> Throttle<T> {
        Throttle {
            pending: Rc::new(Cell::new(None)),
            timer: Rc::new(RefCell::new(None)),
            send: Rc::new(send),
            every,
        }
    }

    pub(crate) fn push(&self, value: T) {
        self.pending.set(Some(value));
        if self.timer.borrow().is_some() {
            return;
        }
        if let Some(v) = self.pending.take() {
            (self.send)(v);
        }
        let (pending, timer, send) = (self.pending.clone(), self.timer.clone(), self.send.clone());
        let id = glib::timeout_add_local(self.every, move || match pending.take() {
            Some(v) => {
                send(v);
                glib::ControlFlow::Continue
            }
            None => {
                timer.borrow_mut().take();
                glib::ControlFlow::Break
            }
        });
        *self.timer.borrow_mut() = Some(id);
    }

    /// Whether a value is waiting or was sent within the last interval.
    pub(crate) fn busy(&self) -> bool {
        self.timer.borrow().is_some()
    }
}

/// A segmented control: linked toggle buttons, one active.
pub(crate) fn segmented(labels: &[String], label: &str) -> (MarkBox, Vec<gtk::ToggleButton>) {
    let row = MarkBox::new(gtk::Orientation::Horizontal, 0);
    row.add_css_class("segmented");
    row.add_css_class("pref-segmented");
    row.set_valign(gtk::Align::Center);
    row.update_property(&[gtk::accessible::Property::Label(label)]);
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    for l in labels {
        let b = gtk::ToggleButton::with_label(l);
        b.add_css_class("segment");
        if let Some(first) = buttons.first() {
            b.set_group(Some(first));
        }
        row.append(&b);
        buttons.push(b);
    }
    follow_segments(&row, &buttons);
    (row, buttons)
}

/// A row of picture choices (theme, Now Playing background): toggle
/// buttons each with a preview over its label, as the Mac draws them: each
/// at its own width, 12 px apart from the start of the row, wrapping when
/// the row is too narrow for them all.
fn picture_choices(
    choices: &[(Picture, String)],
    label: &str,
) -> (gtk::FlowBox, Vec<gtk::ToggleButton>, Vec<Preview>) {
    let row = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(false)
        .halign(gtk::Align::Start)
        // GTK's flow box asks for the widest choice alone with one a line,
        // which would put each on a line of its own: two at least.
        .min_children_per_line(choices.len().clamp(1, 2) as u32)
        .max_children_per_line(choices.len().max(1) as u32)
        .column_spacing(12)
        .row_spacing(12)
        .build();
    row.add_css_class("picture-choices");
    row.update_property(&[gtk::accessible::Property::Label(label)]);
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    let mut previews = Vec::new();
    for (picture, text) in choices {
        let preview = Preview::new(*picture);
        let caption = gtk::Label::new(Some(text));
        caption.add_css_class("picture-caption");
        caption.set_justify(gtk::Justification::Center);
        caption.set_wrap(true);
        caption.set_max_width_chars(14);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
        content.append(&preview);
        content.append(&caption);
        let b = gtk::ToggleButton::builder().child(&content).build();
        b.add_css_class("picture-choice");
        b.add_css_class("flat");
        b.update_property(&[gtk::accessible::Property::Label(text)]);
        if let Some(first) = buttons.first() {
            b.set_group(Some(first));
        }
        row.append(&choice_cell(&b));
        buttons.push(b);
        previews.push(preview);
    }
    (row, buttons, previews)
}

/// A flow box cell for a choice's button that takes no focus itself, so
/// the keyboard goes straight to the button: one Tab stop per choice, as
/// in a box. (With `can-focus` off instead, the button could not take the
/// focus either, and the flow box still took the Tab, so the focus stayed
/// where it was.)
fn choice_cell(button: &impl IsA<gtk::Widget>) -> gtk::FlowBoxChild {
    gtk::FlowBoxChild::builder()
        .child(button)
        .focusable(false)
        .build()
}

/// A preferences row that holds `child`, under its title when `heading`
/// (a row alone in its group goes without: the group's title names it).
/// The row takes no Tab stop of its own: Tab goes straight to what it
/// holds, which its title names.
pub(crate) fn block_row(title: &str, heading: bool, child: &impl IsA<gtk::Widget>) -> adw::PreferencesRow {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.add_css_class("block-row");
    if heading {
        let label = gtk::Label::builder().label(title).xalign(0.0).build();
        label.add_css_class("block-title");
        content.append(&label);
        child
            .as_ref()
            .update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    } else {
        child
            .as_ref()
            .update_property(&[gtk::accessible::Property::Label(title)]);
    }
    content.append(child);
    adw::PreferencesRow::builder()
        .title(title)
        .activatable(false)
        .focusable(false)
        .child(&content)
        .build()
}

/// A [`block_row`] with help under its title.
fn block_row_with_help(title: &str, help: &str, child: &impl IsA<gtk::Widget>) -> adw::PreferencesRow {
    let row = block_row(title, true, child);
    let label = gtk::Label::builder().label(help).xalign(0.0).wrap(true).build();
    label.add_css_class("block-help");
    if let Some(content) = row.child().and_downcast::<gtk::Box>() {
        let heading = content.first_child();
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.prepend(&texts);
        if let Some(heading) = heading {
            content.remove(&heading);
            texts.append(&heading);
        }
        texts.append(&label);
    }
    child
        .as_ref()
        .update_relation(&[gtk::accessible::Relation::DescribedBy(&[label.upcast_ref()])]);
    row
}

/// A row with its title (and a subtitle, once set) and a control: beside
/// the title as an action row's suffix, or under it when the row is too
/// narrow for both, as Jellyfesh Web's rows wrap (`widgets::wrap`).
#[derive(Clone)]
pub(crate) struct WrapRow {
    pub row: adw::PreferencesRow,
    subtitle: gtk::Label,
}

impl WrapRow {
    pub(crate) fn new(title: &str, control: &impl IsA<gtk::Widget>) -> WrapRow {
        // An action row's title and subtitle, so its styles apply.
        let label = |text: &str, class: &str| {
            let l = gtk::Label::builder()
                .label(text)
                .xalign(0.0)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .build();
            l.add_css_class(class);
            l
        };
        let subtitle = label("", "subtitle");
        subtitle.set_visible(false);
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
        texts.add_css_class("title");
        let heading = label(title, "title");
        texts.append(&heading);
        texts.append(&subtitle);
        // No Tab stop of its own, as a block row: Tab goes straight to the
        // control, which the title names and the subtitle describes.
        control.as_ref().update_relation(&[
            gtk::accessible::Relation::LabelledBy(&[heading.upcast_ref()]),
            gtk::accessible::Relation::DescribedBy(&[subtitle.upcast_ref()]),
        ]);
        let header = Wrap::new(&texts, control);
        header.add_css_class("header");
        let row = adw::PreferencesRow::builder()
            .title(title)
            .activatable(false)
            .focusable(false)
            .child(&header)
            .build();
        row.update_property(&[gtk::accessible::Property::Label(title)]);
        WrapRow { row, subtitle }
    }

    pub(crate) fn set_subtitle(&self, text: &str) {
        self.subtitle.set_label(text);
        self.subtitle.set_visible(!text.is_empty());
        self.row
            .update_property(&[gtk::accessible::Property::Description(text)]);
    }
}

/// A row with a segmented control (`WrapRow`).
/// The Pro badge beside a choice that needs Jellyfesh Pro, shown while Pro
/// is inactive (as on Customize…).
fn pro_badge() -> gtk::Label {
    let badge = gtk::Label::new(Some("Pro"));
    badge.add_css_class("badge");
    badge.add_css_class("pro");
    badge.set_valign(gtk::Align::Center);
    badge.update_property(&[gtk::accessible::Property::Label("Jellyfesh Pro")]);
    badge.set_visible(!app().pro.borrow().active);
    let shown = badge.downgrade();
    app().listen_for(&badge, move |c| {
        if matches!(c, Change::Pro)
            && let Some(b) = shown.upgrade()
        {
            b.set_visible(!app().pro.borrow().active);
        }
    });
    badge
}

fn segmented_row(title: &str, labels: &[String]) -> (WrapRow, Vec<gtk::ToggleButton>) {
    let (control, buttons) = segmented(labels, title);
    for b in &buttons {
        // A word gets shorter rather than the page wider than a phone.
        b.set_can_shrink(true);
    }
    (WrapRow::new(title, &control), buttons)
}

/// The accent swatches' names, in [`ACCENT_HUES`] order.
fn swatch_names() -> [String; 10] {
    [
        tr("Blue"),
        tr("Cyan"),
        tr("Teal"),
        tr("Green"),
        tr("Olive"),
        tr("Orange"),
        tr("Red"),
        tr("Rose"),
        tr("Magenta"),
        tr("Violet"),
    ]
}

/// Appearance (docs/ui.md, "Settings"): Theme, Accent Colour,
/// Transparency, Layout, Now Playing Backdrop, Lyrics, the mini player, the
/// note on the app icon, Animations and Language.
/// The looks are tried on the whole app before they are kept (ADR-0046):
/// Settings' bar offers Undo and Keep. Reduce Motion and Transparency,
/// Desktop Lyrics, the mini player, Animations and Language apply at once.
pub fn appearance_page() -> gtk::Box {
    let p = section("appearance");
    let guard = Rc::new(Cell::new(false));

    // Theme: System · Light · Dark, with previews.
    let theme_group = group(&tr("Theme"), Some(&tr("Light, dark, or the same as the system.")));
    let (theme_row, themes, theme_previews) = picture_choices(
        &[
            (Picture::SystemTheme, tr("System")),
            (Picture::Theme(false), tr("Light")),
            (Picture::Theme(true), tr("Dark")),
        ],
        &tr("Theme"),
    );
    theme_group.add(&block_row(&tr("Theme"), false, &theme_row));
    p.append(&theme_group);

    // Accent colour: follow the artwork, or a swatch or custom hue.
    let accent_group = group(&tr("Accent Colour"), None);
    let follow = adw::SwitchRow::builder()
        .title(tr("Follow the Artwork"))
        .subtitle(tr("The colour of buttons, selections and the Misty field."))
        .build();
    // As the Mac draws them: 26 px dots in 44 px targets, side by side from
    // the start of the row, the chosen one ringed.
    let swatch_box = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .halign(gtk::Align::Start)
        .min_children_per_line(5)
        .max_children_per_line(10)
        .column_spacing(0)
        .row_spacing(0)
        .build();
    swatch_box.add_css_class("swatches");
    swatch_box.update_property(&[gtk::accessible::Property::Label(&tr("Accent Colour"))]);
    let mut swatches: Vec<gtk::ToggleButton> = Vec::new();
    for (hue, name) in ACCENT_HUES.iter().zip(swatch_names()) {
        // The dot keeps its own size (26 px and its ring's 3 px) in the
        // 44 px target.
        let dot = ColorDot::new(*hue, 26);
        dot.set_halign(gtk::Align::Center);
        dot.set_valign(gtk::Align::Center);
        let b = gtk::ToggleButton::builder()
            .child(&dot)
            .tooltip_text(&name)
            .build();
        b.add_css_class("swatch");
        b.update_property(&[gtk::accessible::Property::Label(&name)]);
        swatch_box.append(&choice_cell(&b));
        swatches.push(b);
    }
    let swatch_row = block_row(&tr("Colour"), true, &swatch_box);
    let hue_slider = HueSlider::new();
    hue_slider.update_property(&[gtk::accessible::Property::Label(&tr("Custom Hue"))]);
    let hue_dot = ColorDot::new(250.0, 24);
    let custom = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    custom.append(&hue_slider);
    custom.append(&hue_dot);
    let custom_row = block_row(&tr("Custom"), true, &custom);
    accent_group.add(&follow);
    accent_group.add(&swatch_row);
    accent_group.add(&custom_row);
    p.append(&accent_group);

    // Transparency: Solid … Clear, and reduced motion and transparency.
    let glass_group = group(
        &tr("Transparency"),
        Some(&tr("How much of the background shows through the glass.")),
    );
    let transparency = slider(gtk::Orientation::Horizontal, (0.0, 100.0, 1.0));
    transparency.set_hexpand(true);
    transparency.set_draw_value(false);
    transparency.set_round_digits(0);
    transparency.add_css_class("line-scale");
    transparency.add_mark(50.0, gtk::PositionType::Bottom, None);
    transparency.update_property(&[gtk::accessible::Property::Label(&tr("Transparency"))]);
    let solid = gtk::Label::new(Some(&trc("transparency", "Solid")));
    solid.add_css_class("scale-end");
    let clear = gtk::Label::new(Some(&trc("transparency", "Clear")));
    clear.add_css_class("scale-end");
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.append(&solid);
    line.append(&transparency);
    line.append(&clear);
    let glass_preview = Preview::new(Picture::Glass);
    let glass_box = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    glass_box.append(&glass_preview);
    line.set_valign(gtk::Align::Center);
    line.set_hexpand(true);
    glass_box.append(&line);
    let transparency_row = block_row(&tr("Transparency"), false, &glass_box);
    // Panel Material (v0.0.10): menus and popovers solid or frosted.
    let (panel_row, panels) = segmented_row(
        &tr("Panel Material"),
        &[trc("panel material", "Solid"), tr("Frosted")],
    );
    let show_panels = {
        let (row, panels) = (panel_row.clone(), panels.clone());
        move || {
            let solid = crate::ui::style::panels_solid();
            row.row.set_sensitive(!solid);
            row.set_subtitle(&if solid {
                tr("Menus and popovers stay solid while transparency is reduced.")
            } else {
                tr("Menus and popovers open on a solid surface. Frosted lets the page show faintly through them.")
            });
            let chosen = crate::ui::style::panel_material();
            if let Some(b) = panels.get(look::panel_index(chosen) as usize) {
                b.set_active(true);
            }
        }
    };
    show_panels();
    for (i, b) in panels.iter().enumerate() {
        b.connect_toggled(move |b| {
            let chosen = look::panel_at(i as u32);
            if b.is_active() && crate::ui::style::panel_material() != chosen {
                app().try_settings(|s| s.panel_material = chosen);
            }
        });
    }
    let reduce = adw::SwitchRow::builder()
        .title(tr("Reduce Motion and Transparency"))
        .subtitle(tr(
            "Solid surfaces instead of glass, and short fades instead of movement.",
        ))
        .build();
    // Glass Style (ADR-0039, Jellyfesh Pro): a recipe over the grades.
    let glass_styles = combo(
        &tr("Glass Style"),
        Some(&tr(
            "How glass looks everywhere: Standard is Misty’s; the others change its blur, tint and colour.",
        )),
        &[
            tr("Standard"),
            trc("glass", "Clear"),
            tr("Frosted"),
            tr("Smoked"),
            tr("Milky"),
            tr("Deep"),
        ],
    );
    let glass_badge = pro_badge();
    glass_styles.add_suffix(&glass_badge);
    glass_group.add(&transparency_row);
    glass_group.add(&glass_styles);
    glass_group.add(&panel_row.row);
    glass_group.add(&reduce);
    p.append(&glass_group);

    // Layout (ADR-0050): where the places are, with previews, and Home.
    let layout_group = group(&tr("Layout"), None);
    let (navigation_row, navigations, navigation_previews) = picture_choices(
        &[
            (Picture::Sidebar, tr("Sidebar")),
            (Picture::TopBar, tr("Top Bar")),
            (Picture::Rail, tr("Icon Rail")),
        ],
        &tr("Navigation"),
    );
    layout_group.add(&block_row_with_help(
        &tr("Navigation"),
        &tr("Where the places are in a wide window."),
        &navigation_row,
    ));
    let (home_row, homes) = segmented_row(
        &trc("sidebar", "Home"),
        &[trc("home layout", "Shelves"), trc("home layout", "Compact")],
    );
    home_row.set_subtitle(&tr("Compact shows more of your music at once."));
    layout_group.add(&home_row.row);
    p.append(&layout_group);

    // Now Playing Backdrop: Artwork or Misty, with previews.
    let backdrop_group = group(
        &tr("Now Playing Backdrop"),
        Some(&tr(
            "Artwork tones the cover’s colours behind Now Playing; Blurred Cover shows the cover itself, blurred; Misty uses the Misty field in its colour.",
        )),
    );
    let (style_box, styles, style_previews) = picture_choices(
        &[
            (Picture::Artwork, tr("Artwork")),
            (Picture::BlurredCover, tr("Blurred Cover")),
            (Picture::Misty, tr("Misty")),
            (Picture::Fluid, tr("Fluid")),
        ],
        &tr("Now Playing Backdrop"),
    );
    // Fluid (ADR-0039, Jellyfesh Pro): the Pro badge on its choice, a note,
    // and its motion while it is chosen.
    let fluid_badge = pro_badge();
    fluid_badge.set_halign(gtk::Align::End);
    fluid_badge.set_valign(gtk::Align::Start);
    if let Some(fluid) = styles.last()
        && let Some(content) = fluid.child()
    {
        let overlay = gtk::Overlay::new();
        fluid.set_child(None::<&gtk::Widget>);
        overlay.set_child(Some(&content));
        overlay.add_overlay(&fluid_badge);
        fluid.set_child(Some(&overlay));
    }
    let fluid_note = gtk::Label::new(Some(&tr(
        "Fluid moves the cover’s colours slowly behind Now Playing. It stays still while motion is reduced.",
    )));
    fluid_note.add_css_class("dim-label");
    fluid_note.set_wrap(true);
    fluid_note.set_xalign(0.0);
    let backdrop_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
    backdrop_box.append(&style_box);
    backdrop_box.append(&fluid_note);
    backdrop_group.add(&block_row(&tr("Now Playing Backdrop"), false, &backdrop_box));
    let (motion_row, motions) =
        segmented_row(&tr("Fluid Motion"), &[tr("Calm"), tr("Flowing"), tr("Lively")]);
    backdrop_group.add(&motion_row.row);
    p.append(&backdrop_group);

    // Lyrics: size and alignment, extra lines (lyrics settings live only here).
    let lyrics_group = group(
        &tr("Lyrics"),
        Some(&tr(
            "Lyrics come from a .ttml, .lrc or .vtt file with the same name as the song, or from its tags. Word-timed lyrics light up word by word.",
        )),
    );
    // Tried on the whole app before they are kept (ADR-0046).
    let tried: crate::ui::lyricslook::Change = Rc::new(|change| app().try_settings(change));
    let size_row = crate::ui::lyricslook::size_row(&tried);
    let (align_row, aligns) = segmented_row(
        &tr("Lyrics Alignment"),
        &[trc("alignment", "Start"), trc("alignment", "Centre")],
    );
    let translation = adw::SwitchRow::builder()
        .title(tr("Show Translations"))
        .subtitle(tr(
            "A line in another language under each lyric line, when the lyrics have one.",
        ))
        .build();
    let romanization = adw::SwitchRow::builder()
        .title(tr("Show Romanization"))
        .subtitle(tr(
            "How each line reads in Latin letters, when the lyrics have it.",
        ))
        .build();
    let gradual = adw::SwitchRow::builder()
        .title(tr("Gradual Change"))
        .subtitle(tr(
            "Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.",
        ))
        .build();
    let lyrics_bar = adw::SwitchRow::builder()
        .title(tr("Show Lyrics Bar"))
        .subtitle(tr("The line being sung, under the title in the player bar."))
        .build();
    let desktop_lyrics = adw::SwitchRow::builder()
        .title(tr("Desktop Lyrics"))
        .subtitle(tr("The current and next line in a small window of their own."))
        .build();
    lyrics_group.add(&size_row);
    lyrics_group.add(&align_row.row);
    lyrics_group.add(&translation);
    lyrics_group.add(&romanization);
    lyrics_group.add(&gradual);
    lyrics_group.add(&lyrics_bar);
    lyrics_group.add(&desktop_lyrics);
    p.append(&lyrics_group);

    p.append(&mini_player_group(&guard));

    let icon = group(
        &tr("App Icon"),
        Some(&tr(
            "Linux shows the Ice icon everywhere: GNOME takes one icon from the app’s metadata.",
        )),
    );
    p.append(&icon);

    p.append(&animations_group(&guard));

    p.append(&language_group());

    // Customize…: Settings › Extensions with Customize open; the Pro badge
    // while Pro is inactive.
    let customize_group = adw::PreferencesGroup::new();
    let customize = adw::ActionRow::builder()
        .title(tr("Customize…"))
        .subtitle(tr("Corners, glass, type, layout and shortcut keys."))
        .activatable(true)
        .build();
    let badge = gtk::Label::new(Some("Pro"));
    badge.add_css_class("badge");
    badge.add_css_class("pro");
    badge.set_valign(gtk::Align::Center);
    badge.update_property(&[gtk::accessible::Property::Label("Jellyfesh Pro")]);
    badge.set_visible(!app().pro.borrow().active);
    customize.add_suffix(&badge);
    customize.add_suffix(&glyph::forward());
    customize.connect_activated(|_| {
        crate::ui::extensions::reveal("appearance");
        crate::ui::pages::settings::show(Some("extensions"));
    });
    let shown_badge = badge.downgrade();
    app().listen_for(&customize, move |c| {
        if matches!(c, Change::Pro)
            && let Some(b) = shown_badge.upgrade()
        {
            b.set_visible(!app().pro.borrow().active);
        }
    });
    customize_group.add(&customize);
    p.append(&customize_group);

    // Wiring: every control sends the settings slice back to the core.
    for (i, b) in themes.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let pref = look::appearance_at(i as u32);
            app().try_settings(|s| s.appearance = pref);
        });
    }
    let g = guard.clone();
    let hs = hue_slider.downgrade();
    follow.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        let theme_hue = app().theme.borrow().as_ref().map(|t| t.hue);
        let shown = hs.upgrade().map_or_else(
            || look::shown_hue(&app().settings.borrow().hue_source, theme_hue),
            |s| s.hue(),
        );
        app().try_settings(|s| s.hue_source = look::hue_source_for(on, shown));
    });
    for (i, b) in swatches.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let hue = ACCENT_HUES[i];
            app().try_settings(|s| s.hue_source = jf_core::HueSource::Fixed { hue });
        });
    }
    let hue_send = Rc::new(Throttle::new(|hue: f32| {
        app().try_settings(|s| s.hue_source = jf_core::HueSource::Fixed { hue });
    }));
    let (hd, send) = (hue_dot.downgrade(), hue_send.clone());
    hue_slider.connect_changed(move |hue| {
        if let Some(d) = hd.upgrade() {
            d.set_hue(hue);
        }
        send.push(hue);
    });
    let transparency_send = Rc::new(Throttle::new(|t: f32| {
        app().try_settings(|s| s.transparency = t);
    }));
    let (g, gp, send) = (
        guard.clone(),
        glass_preview.downgrade(),
        transparency_send.clone(),
    );
    transparency.connect_value_changed(move |s| {
        let t = look::transparency_from_percent(s.value());
        let text = trf(
            "{percent} %",
            &[("percent", &look::transparency_percent(t).to_string())],
        );
        s.update_property(&[gtk::accessible::Property::ValueText(&text)]);
        if let Some(p) = gp.upgrade() {
            p.set_transparency(t);
        }
        if !g.get() {
            send.push(t);
        }
    });
    let g = guard.clone();
    reduce.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.reduce_effects = on);
    });
    // Fluid and the glass styles are Jellyfesh Pro (ADR-0039): without Pro
    // they are tried all the same, and keeping them opens the Pro sheet
    // (ADR-0046).
    for (i, b) in styles.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let background = look::background_at(i as u32);
            app().try_settings(|s| s.now_playing_background = background);
        });
    }
    let g = guard.clone();
    glass_styles.connect_selected_notify(move |row| {
        if g.get() {
            return;
        }
        let style = look::glass_style_at(row.selected());
        app().try_settings(|s| s.glass_style = style);
    });
    for (navigation, b) in look::NAVIGATIONS.into_iter().zip(&navigations) {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if !g.get() && b.is_active() {
                app().try_settings(|s| s.navigation = navigation);
            }
        });
    }
    for (layout, b) in look::HOME_LAYOUTS.into_iter().zip(&homes) {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if !g.get() && b.is_active() {
                app().try_settings(|s| s.home_layout = layout);
            }
        });
    }
    for (i, b) in motions.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let motion = look::fluid_motion_at(i as u32);
            app().try_settings(|s| s.fluid_motion = motion);
        });
    }
    for (i, b) in aligns.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let align = look::lyrics_align_at(i as u32);
            app().try_settings(|s| s.lyrics_align = align);
        });
    }
    let g = guard.clone();
    translation.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().try_settings(|s| s.show_translation = on);
    });
    let g = guard.clone();
    romanization.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().try_settings(|s| s.show_romanization = on);
    });
    let g = guard.clone();
    gradual.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().try_settings(|s| s.lyrics_gradual = on);
    });
    let g = guard.clone();
    lyrics_bar.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().try_settings(|s| s.show_lyrics_bar = on);
    });
    let g = guard.clone();
    desktop_lyrics.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.desktop_lyrics = on);
    });

    // The controls show the settings; the previews follow theme changes.
    let previews: Vec<Preview> = theme_previews
        .into_iter()
        .chain(navigation_previews)
        .chain(style_previews)
        .chain(std::iter::once(glass_preview.clone()))
        .collect();
    let dots: Vec<gtk::Widget> = swatches.iter().filter_map(|b| b.child()).collect();
    let redraw = {
        let previews: Vec<_> = previews.iter().map(|p| p.downgrade()).collect();
        let dots: Vec<_> = dots.iter().map(|d| d.downgrade()).collect();
        let (slider, dot) = (hue_slider.downgrade(), hue_dot.downgrade());
        move || {
            for p in previews.iter().filter_map(|p| p.upgrade()) {
                p.queue_draw();
            }
            for d in dots.iter().filter_map(|d| d.upgrade()) {
                d.queue_draw();
            }
            if let (Some(s), Some(d)) = (slider.upgrade(), dot.upgrade()) {
                s.queue_draw();
                d.queue_draw();
            }
        }
    };
    let r = redraw.clone();
    app().listen_for(&p, move |c| {
        if matches!(c, Change::Theme) {
            r();
        }
    });
    let manager = adw::StyleManager::default();
    let r = redraw.clone();
    let id = RefCell::new(Some(manager.connect_dark_notify(move |_| r())));
    p.connect_destroy(move |_| {
        if let Some(id) = id.borrow_mut().take() {
            adw::StyleManager::default().disconnect(id);
        }
    });
    let weak = (
        follow.downgrade(),
        swatch_row.downgrade(),
        custom_row.downgrade(),
        hue_slider.downgrade(),
        hue_dot.downgrade(),
        transparency.downgrade(),
        glass_preview.downgrade(),
        reduce.downgrade(),
        translation.downgrade(),
        romanization.downgrade(),
        lyrics_bar.downgrade(),
        desktop_lyrics.downgrade(),
    );
    // Fluid Motion shows while Fluid is drawn: with Pro, or while it is
    // tried (the look's backdrop, ADR-0046).
    let shown_motion = motion_row.row.downgrade();
    app().listen_for(&motion_row.row, move |c| {
        if matches!(c, Change::Look)
            && let Some(row) = shown_motion.upgrade()
        {
            row.set_visible(app().look.borrow().backdrop == jf_core::NowPlayingBackground::Fluid);
        }
    });
    let gradual = gradual.downgrade();
    follow_settings(&p, guard, move |s| {
        let (
            Some(follow),
            Some(swatch_row),
            Some(custom_row),
            Some(slider),
            Some(dot),
            Some(transparency),
            Some(glass_preview),
            Some(reduce),
            Some(translation),
            Some(romanization),
            Some(lyrics_bar),
            Some(desktop_lyrics),
        ) = (
            weak.0.upgrade(),
            weak.1.upgrade(),
            weak.2.upgrade(),
            weak.3.upgrade(),
            weak.4.upgrade(),
            weak.5.upgrade(),
            weak.6.upgrade(),
            weak.7.upgrade(),
            weak.8.upgrade(),
            weak.9.upgrade(),
            weak.10.upgrade(),
            weak.11.upgrade(),
        )
        else {
            return;
        };
        if let Some(b) = themes.get(look::appearance_index(s.appearance) as usize) {
            b.set_active(true);
        }
        let following = look::follows_artwork(&s.hue_source);
        follow.set_active(following);
        swatch_row.set_visible(!following);
        custom_row.set_visible(!following);
        let theme_hue = app().theme.borrow().as_ref().map(|t| t.hue);
        let hue = look::shown_hue(&s.hue_source, theme_hue);
        if !hue_send.busy() {
            slider.set_hue(hue);
            dot.set_hue(hue);
        }
        let chosen = (!following).then(|| look::swatch_index(hue)).flatten();
        for (i, b) in swatches.iter().enumerate() {
            b.set_active(chosen == Some(i));
        }
        if !transparency_send.busy() {
            let percent = f64::from(look::transparency_percent(s.transparency));
            if (transparency.value() - percent).abs() > 0.5 {
                transparency.set_value(percent);
            }
            glass_preview.set_transparency(s.transparency);
        }
        reduce.set_active(s.reduce_effects);
        show_panels();
        if let Some(b) = styles.get(look::background_index(s.now_playing_background) as usize) {
            b.set_active(true);
        }
        for (navigation, b) in look::NAVIGATIONS.into_iter().zip(&navigations) {
            b.set_active(navigation == s.navigation);
        }
        for (layout, b) in look::HOME_LAYOUTS.into_iter().zip(&homes) {
            b.set_active(layout == s.home_layout);
        }
        glass_styles.set_selected(look::glass_style_index(s.glass_style));
        glass_styles.set_sensitive(!s.reduce_effects);
        if let Some(b) = motions.get(look::fluid_motion_index(s.fluid_motion) as usize) {
            b.set_active(true);
        }
        motion_row
            .row
            .set_visible(app().look.borrow().backdrop == jf_core::NowPlayingBackground::Fluid);
        if let Some(b) = aligns.get(look::lyrics_align_index(s.lyrics_align) as usize) {
            b.set_active(true);
        }
        translation.set_active(s.show_translation);
        romanization.set_active(s.show_romanization);
        if let Some(row) = gradual.upgrade() {
            row.set_active(s.lyrics_gradual);
        }
        lyrics_bar.set_active(s.show_lyrics_bar);
        desktop_lyrics.set_active(s.desktop_lyrics);
    });
    // Looks tried here and not kept go when the page is left (ADR-0046).
    crate::ui::trialbar::undo_when_left(&p);
    p
}

/// Animations (ADR-0056): how much moves, or why less does, and Opening Animation
/// (ADR-0047), which plays over the window as it is when it is turned on. Both hold
/// at once.
fn animations_group(guard: &Rc<Cell<bool>>) -> adw::PreferencesGroup {
    use crate::logic::appearance::{ANIMATIONS, MovementNote, movement_note};
    use crate::ui::style;
    let g = group(&tr("Animations"), None);
    let (row, buttons) = segmented_row(&tr("Animations"), &[tr("Lively"), tr("Calm"), tr("Off")]);
    g.add(&row.row);
    for (animations, b) in ANIMATIONS.into_iter().zip(&buttons) {
        let quiet = guard.clone();
        b.connect_toggled(move |b| {
            if !quiet.get() && b.is_active() {
                app().update_settings(|s| s.animations = animations);
            }
        });
    }
    let opening = adw::SwitchRow::builder()
        .title(tr("Opening Animation"))
        .subtitle(tr("The Jellyfesh icon draws itself when the app opens."))
        .build();
    g.add(&opening);
    let quiet = guard.clone();
    opening.connect_active_notify(move |r| {
        if quiet.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.opening_animation = on);
        if on {
            crate::ui::opening::play();
        }
    });
    let shown = opening.downgrade();
    follow_settings(&g, guard.clone(), move |s| {
        for (animations, b) in ANIMATIONS.into_iter().zip(&buttons) {
            if animations == s.animations {
                b.set_active(true);
            }
        }
        row.set_subtitle(
            &match movement_note(s.animations, style::system_asks_for_less(), s.reduce_effects) {
                MovementNote::Levels => {
                    tr("Lively is springy, Calm is soft and short, and Off changes everything at once.")
                }
                MovementNote::System => tr("Your system asks for less movement, so Jellyfesh only fades."),
                MovementNote::Reduced => tr("Reduce Motion and Transparency is on, so Jellyfesh only fades."),
            },
        );
        if let Some(opening) = shown.upgrade() {
            opening.set_active(s.opening_animation);
            // It does not play then.
            opening.set_sensitive(style::movement() != crate::logic::motion::Movement::None);
        }
    });
    g
}

/// Language (ADR-0055). Its heading has a globe and, unless the app is in
/// English, the English word after its own, so that somebody who cannot read
/// the language it is in finds it. The choices are in their own languages. A
/// new one shows once the app has started again (`ui::i18n` says why), which
/// Restart Now does.
fn language_group() -> adw::PreferencesGroup {
    use crate::logic::language::{Choice, Language};
    use crate::ui::i18n;
    let title = match i18n::language() {
        Language::English => tr("Language"),
        _ => format!("{} · Language", tr("Language")),
    };
    let g = group_with_glyph("globe", &title);
    let names: Vec<String> = Choice::ALL
        .iter()
        .map(|choice| match choice {
            Choice::System => tr("System"),
            Choice::Of(language) => language.own_name().to_owned(),
        })
        .collect();
    let row = combo(
        &tr("Language"),
        Some(&tr("The language Jellyfesh is shown in.")),
        &names,
    );
    row.set_selected(Choice::ALL.iter().position(|c| *c == i18n::choice()).unwrap_or(0) as u32);
    let restart = adw::ActionRow::builder()
        .title(tr("Jellyfesh changes its language when it starts again."))
        .visible(i18n::restart_due())
        .build();
    let now = gtk::Button::with_label(&tr("Restart Now"));
    now.add_css_class("suggested-action");
    now.set_valign(gtk::Align::Center);
    now.connect_clicked(|_| i18n::restart(window::place("settings:appearance")));
    restart.add_suffix(&now);
    wrap_row(&restart);
    let due = restart.downgrade();
    row.connect_selected_notify(move |row| {
        let choice = Choice::ALL
            .get(row.selected() as usize)
            .copied()
            .unwrap_or_default();
        if let Err(e) = i18n::choose(choice) {
            app().toast(&e.to_string());
        }
        if let Some(due) = due.upgrade() {
            due.set_visible(i18n::restart_due());
        }
    });
    g.add(&row);
    g.add(&restart);
    g
}

/// Mini Player (docs/ui.md, "Settings"; ADR-0026 §4, ADR-0049): its layout,
/// shape and size, as in the window's own menu, and what it does. They apply
/// at once: the window is not on the page that shows the bar of tried looks.
fn mini_player_group(guard: &Rc<Cell<bool>>) -> adw::PreferencesGroup {
    use crate::ui::miniwindow::{choose_layout, layouts, shapes, sizes};
    let g = group(&tr("Mini Player"), None);
    let (layout_box, layout_buttons, previews) = picture_choices(
        &[Picture::MiniCard, Picture::MiniCover, Picture::MiniBar]
            .into_iter()
            .zip(layouts())
            .map(|(picture, (_, _, name))| (picture, name))
            .collect::<Vec<_>>(),
        &tr("Layout"),
    );
    g.add(&block_row(&tr("Layout"), true, &layout_box));
    for ((layout, ..), b) in layouts().into_iter().zip(&layout_buttons) {
        let quiet = guard.clone();
        b.connect_toggled(move |b| {
            if !quiet.get() && b.is_active() {
                app().update_settings(|s| choose_layout(&mut s.mini_player, layout));
            }
        });
    }
    let (shape_row, shape_buttons) = segmented_row(&tr("Shape"), &shapes().map(|(_, _, name)| name));
    g.add(&shape_row.row);
    for ((shape, ..), b) in shapes().into_iter().zip(&shape_buttons) {
        let quiet = guard.clone();
        b.connect_toggled(move |b| {
            if !quiet.get() && b.is_active() {
                app().update_settings(|s| s.mini_player.shape = shape);
            }
        });
    }
    let (size_row, size_buttons) =
        segmented_row(&trc("mini player", "Size"), &sizes().map(|(_, _, name)| name));
    size_row.set_subtitle(&tr("Drag the mini player’s edge for any other size."));
    g.add(&size_row.row);
    for ((size, ..), b) in sizes().into_iter().zip(&size_buttons) {
        let quiet = guard.clone();
        b.connect_toggled(move |b| {
            if !quiet.get() && b.is_active() {
                app().update_settings(|s| s.mini_player.size = size);
            }
        });
    }

    // The app's to keep only on X11; on Wayland the mini player itself has Keep
    // on Top…, which asks the desktop and cannot from another window.
    let keep_on_top = adw::SwitchRow::builder()
        .title(tr("Keep on Top"))
        .visible(crate::ui::x11::places_windows(&g))
        .build();
    let open_when_closed = adw::SwitchRow::builder()
        .title(tr("Open When the Window Is Closed"))
        .subtitle(tr(
            "Keep the mini player when you close the window while music plays.",
        ))
        .build();
    let lyrics_line = adw::SwitchRow::builder().title(tr("Show Lyrics Line")).build();
    // Jellyfesh Pro, and only where an app can place its windows (X11).
    let hide = adw::SwitchRow::builder()
        .title(tr("Hide at the Screen’s Edge"))
        .subtitle(tr(
            "Dragged to an edge, the mini player slides out of sight until you point at its tab.",
        ))
        .visible(crate::ui::x11::places_windows(&g))
        .build();
    hide.add_suffix(&pro_badge());
    for row in [&keep_on_top, &open_when_closed, &lyrics_line, &hide] {
        g.add(row);
    }
    let switch = |row: &adw::SwitchRow, change: fn(&mut jf_core::MiniPlayerSettings, bool)| {
        let quiet = guard.clone();
        row.connect_active_notify(move |r| {
            if !quiet.get() {
                let on = r.is_active();
                app().update_settings(|s| change(&mut s.mini_player, on));
            }
        });
    };
    switch(&keep_on_top, |mini, on| mini.keep_on_top = on);
    switch(&open_when_closed, |mini, on| mini.open_when_window_closed = on);
    switch(&lyrics_line, |mini, on| mini.show_lyrics_line = on);
    let quiet = guard.clone();
    hide.connect_active_notify(move |r| {
        if quiet.get() {
            return;
        }
        if app().pro.borrow().active {
            let on = r.is_active();
            app().update_settings(|s| s.mini_player.hide_at_edge = on);
        } else if r.is_active() {
            // Without Pro it does nothing: the row says what turns it on.
            r.set_active(false);
            crate::ui::pro::present_sheet();
        }
    });
    let show = {
        let rows = (
            keep_on_top.downgrade(),
            open_when_closed.downgrade(),
            lyrics_line.downgrade(),
            hide.downgrade(),
        );
        move |s: &Settings| {
            let mini = &s.mini_player;
            for ((layout, ..), b) in layouts().iter().zip(&layout_buttons) {
                b.set_active(*layout == mini.layout);
            }
            for ((shape, ..), b) in shapes().iter().zip(&shape_buttons) {
                b.set_active(*shape == mini.shape);
            }
            for ((size, ..), b) in sizes().iter().zip(&size_buttons) {
                // Custom is there while the window has a size of its own.
                b.set_visible(*size != MiniPlayerSize::Custom || *size == mini.size);
                b.set_active(*size == mini.size);
            }
            if let (Some(top), Some(closed), Some(line), Some(hide)) = (
                rows.0.upgrade(),
                rows.1.upgrade(),
                rows.2.upgrade(),
                rows.3.upgrade(),
            ) {
                top.set_active(mini.keep_on_top);
                closed.set_active(mini.open_when_window_closed);
                line.set_active(mini.show_lyrics_line);
                hide.set_active(mini.hide_at_edge && app().pro.borrow().active);
            }
        }
    };
    let show = Rc::new(show);
    let again = show.clone();
    follow_settings(&g, guard.clone(), move |s| show(s));
    let quiet = guard.clone();
    app().listen_for(&g, move |c| match c {
        Change::Pro => {
            quiet.set(true);
            again(&app().settings.borrow().clone());
            quiet.set(false);
        }
        Change::Theme => previews.iter().for_each(|p| p.queue_draw()),
        _ => {}
    });
    g
}

/// The name of one of the core's equalizer presets (`jf_core::eq_presets()`).
fn preset_name(id: &str) -> String {
    match id {
        "flat" => tr("Flat"),
        "bass_boost" => tr("Bass Boost"),
        "vocal" => tr("Vocal"),
        "treble" => tr("Treble"),
        other => other.to_owned(),
    }
}

/// Shows a spin row's whole seconds with their unit ("5 s"). `with_range`
/// makes the row numeric, which would refuse the unit, so the row takes any
/// text; GTK's own input reads the number a value starts with.
fn show_seconds(row: &adw::SpinRow) {
    row.set_numeric(false);
    row.set_width_chars(5);
    row.connect_output(|row| {
        let seconds = row.value().round() as i64;
        row.set_text(&trf("{n} s", &[("n", &seconds.to_string())]));
        true
    });
}

/// Playback (docs/ui.md, "Settings"): Output, Crossfade, Volume Levelling,
/// Equalizer, Streaming, Radio and Startup.
pub fn playback_page() -> gtk::Box {
    let p = section("playback");
    let guard = Rc::new(Cell::new(false));

    // Output: the device, System Default first.
    let out_group = group(&tr("Output"), None);
    let device = adw::ComboRow::builder()
        .title(tr("Output Device"))
        .subtitle(tr("Where the sound goes."))
        .build();
    choice(&device);
    out_group.add(&device);
    p.append(&out_group);

    // Crossfade.
    let xf_group = group(&tr("Crossfade"), None);
    let xf = adw::ExpanderRow::builder()
        .title(tr("Crossfade"))
        .subtitle(tr("Blend the end of a song into the next."))
        .show_enable_switch(true)
        .build();
    let xf_secs = adw::SpinRow::with_range(1.0, 12.0, 1.0);
    xf_secs.set_title(&tr("Length"));
    show_seconds(&xf_secs);
    let xf_album = adw::SwitchRow::builder()
        .title(tr("Album Continuity"))
        .subtitle(tr("Songs of the same album join without a fade."))
        .build();
    xf.add_row(&xf_secs);
    xf.add_row(&xf_album);
    xf_group.add(&xf);
    p.append(&xf_group);

    // Volume Levelling: ReplayGain and its preamp.
    let rg_group = group(
        &tr("Volume Levelling"),
        Some(&tr("Evens out loudness using the ReplayGain tags in your files.")),
    );
    let rg_mode = combo(&tr("ReplayGain"), None, &[tr("Off"), tr("Track"), tr("Album")]);
    let rg_preamp = adw::SpinRow::with_range(-15.0, 15.0, 0.5);
    rg_preamp.set_title(&tr("Preamp"));
    rg_preamp.set_subtitle(&tr("Decibels added to every song"));
    rg_preamp.set_digits(1);
    rg_group.add(&rg_mode);
    rg_group.add(&rg_preamp);
    p.append(&rg_group);

    // Equalizer: on or off, the core's presets (Custom once a band moves),
    // the preamp, the bands and Reset to Flat.
    let eq_group = group(&tr("Equalizer"), None);
    let eq_on = adw::SwitchRow::builder().title(tr("Equalizer")).build();
    let presets = Rc::new(eq::presets());
    let preset_names: Vec<String> = presets.iter().map(|p| preset_name(&p.id)).collect();
    let preset_row = combo(&tr("Preset"), None, &preset_names);
    let range = f64::from(eq::GAIN_RANGE_DB);
    let eq_preamp = adw::SpinRow::with_range(-range, range, 0.5);
    eq_preamp.set_title(&tr("Preamp"));
    eq_preamp.set_subtitle(&tr("Decibels added before the bands"));
    eq_preamp.set_digits(1);
    // The bands share the row and narrow past their sliders on a phone,
    // as the web's do.
    let bands_box = EvenColumns::new(4, layout::EQ_BAND_LEAST);
    bands_box.add_css_class("eq-bands");
    let mut sliders = Vec::new();
    for band in &EqSettings::flat().bands {
        let freq = band.freq_hz;
        let scale = slider(gtk::Orientation::Vertical, (-range, range, 0.5));
        scale.set_inverted(true);
        scale.set_height_request(140);
        // It catches at 0 dB. A mark on each side: with one alone the band
        // sits beside its label.
        scale.add_mark(0.0, gtk::PositionType::Left, None);
        scale.add_mark(0.0, gtk::PositionType::Right, None);
        scale.update_property(&[gtk::accessible::Property::Label(&trf(
            "{freq} Hz",
            &[("freq", &eq::band_label(freq))],
        ))]);
        let label = gtk::Label::new(Some(&eq::band_label(freq)));
        label.add_css_class("eq-label");
        label.add_css_class("numeric");
        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.append(&scale);
        column.append(&label);
        bands_box.append(&column);
        sliders.push(scale);
    }
    let reset = gtk::Button::with_label(&tr("Reset to Flat"));
    reset.set_halign(gtk::Align::End);
    reset.add_css_class("eq-reset");
    reset.connect_clicked(|_| {
        app().update_settings(|s| s.eq = eq::reset_to_flat(&s.eq));
    });
    let bands_column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    bands_column.append(&bands_box);
    bands_column.append(&reset);
    // No Tab stop of its own: Tab goes straight to the bands.
    let bands_row = adw::PreferencesRow::builder()
        .activatable(false)
        .focusable(false)
        .child(&bands_column)
        .build();
    bands_row.add_css_class("eq-row");
    eq_group.add(&eq_on);
    eq_group.add(&preset_row);
    eq_group.add(&eq_preamp);
    eq_group.add(&bands_row);
    p.append(&eq_group);

    // Streaming (ADR-0026 §1): the level asked of sources, the same setting
    // as the player bar's quality menu.
    let streaming = group(&tr("Streaming"), None);
    // Master and Hi-Res where an enabled source offers them, or while one
    // is chosen (ADR-0029 §2).
    let offered = || -> Vec<jf_core::StreamingQuality> {
        app()
            .sources
            .borrow()
            .plugins
            .iter()
            .filter(|p| p.enabled)
            .flat_map(|p| p.qualities.iter().copied())
            .collect()
    };
    let levels = Rc::new(RefCell::new(quality::settings_levels(
        &offered(),
        app().settings.borrow().streaming_quality,
    )));
    let level_names: Vec<String> = levels
        .borrow()
        .iter()
        .map(|l| crate::ui::quality::level_name(*l))
        .collect();
    let streaming_quality = combo(
        &tr("Streaming Quality"),
        Some(&tr("Auto plays lossless, or High on a metered connection.")),
        &level_names,
    );
    streaming.add(&streaming_quality);
    p.append(&streaming);
    let g = guard.clone();
    let listed = levels.clone();
    streaming_quality.connect_selected_notify(move |row| {
        if g.get() {
            return;
        }
        let level = quality::level_at(&listed.borrow(), row.selected());
        app().update_settings(|s| s.streaming_quality = level);
    });
    let show_levels = {
        let (row, levels, g) = (streaming_quality.downgrade(), levels.clone(), guard.clone());
        move || {
            let Some(row) = row.upgrade() else { return };
            let chosen = app().settings.borrow().streaming_quality;
            let wanted = quality::settings_levels(&offered(), chosen);
            let quiet = g.replace(true);
            if *levels.borrow() != wanted {
                let names: Vec<String> = wanted
                    .iter()
                    .map(|l| crate::ui::quality::level_name(*l))
                    .collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                row.set_model(Some(&gtk::StringList::new(&names)));
                *levels.borrow_mut() = wanted;
            }
            row.set_selected(quality::level_index(&levels.borrow(), chosen));
            g.set(quiet);
        }
    };
    let on_sources = show_levels.clone();
    app().listen_for(&streaming_quality, move |c| {
        if matches!(c, Change::Sources) {
            on_sources();
        }
    });
    follow_settings(&streaming_quality, guard.clone(), move |_| show_levels());

    // Radio (ADR-0040): how far it reaches from the liked songs. The core
    // applies a change from Radio's next refill.
    let radio_group = group(&tr("Radio"), None);
    let (explore_row, explores) = segmented_row(
        &tr("Explore"),
        &[tr("Familiar"), tr("Balanced"), tr("Adventurous")],
    );
    explore_row.set_subtitle(&tr("How far Radio reaches beyond your liked songs."));
    radio_group.add(&explore_row.row);
    p.append(&radio_group);
    for (i, b) in explores.iter().enumerate() {
        let g = guard.clone();
        b.connect_toggled(move |b| {
            if g.get() || !b.is_active() {
                return;
            }
            let step = radio::explore_at(i as u32);
            app().update_settings(|s| s.radio_explore = step);
        });
    }
    follow_settings(&explore_row.row, guard.clone(), move |s| {
        if let Some(b) = explores.get(radio::explore_index(s.radio_explore) as usize) {
            b.set_active(true);
        }
    });

    // Startup.
    let startup = group(&tr("Startup"), None);
    let resume = adw::SwitchRow::builder()
        .title(tr("Resume Playback"))
        .subtitle(tr("Start playing where you left off when Jellyfesh opens."))
        .build();
    startup.add(&resume);
    p.append(&startup);

    // Wiring.
    let sliders = Rc::new(sliders);
    let g = guard.clone();
    eq_on.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.eq.enabled = on);
    });
    let (g, chosen) = (guard.clone(), presets.clone());
    preset_row.connect_selected_notify(move |r| {
        if g.get() {
            return;
        }
        // Custom (after the presets) stands for the bands as they are.
        let Some(preset) = chosen.get(r.selected() as usize) else {
            return;
        };
        let bands = preset.settings.clone();
        app().update_settings(|s| s.eq = eq::apply_preset(&s.eq, &bands));
    });
    let g = guard.clone();
    eq_preamp.connect_value_notify(move |r| {
        if g.get() {
            return;
        }
        let db = r.value() as f32;
        app().update_settings(|s| s.eq = eq::set_preamp(&s.eq, db));
    });
    for (i, scale) in sliders.iter().enumerate() {
        let g = guard.clone();
        scale.connect_value_changed(move |sc| {
            let gain = sc.value() as f32;
            // Screen readers and the tooltip say the gain in dB.
            let text = eq::gain_label(gain);
            sc.set_tooltip_text(Some(&text));
            sc.update_property(&[gtk::accessible::Property::ValueText(&text)]);
            if g.get() {
                return;
            }
            app().update_settings(|s| s.eq = eq::set_gain(&s.eq, i, gain));
        });
    }
    let g = guard.clone();
    rg_mode.connect_selected_notify(move |r| {
        if g.get() {
            return;
        }
        let mode = match r.selected() {
            1 => ReplayGainMode::Track,
            2 => ReplayGainMode::Album,
            _ => ReplayGainMode::Off,
        };
        app().update_settings(|s| s.replaygain_mode = mode);
    });
    let g = guard.clone();
    rg_preamp.connect_value_notify(move |r| {
        if g.get() {
            return;
        }
        let db = r.value() as f32;
        app().update_settings(|s| s.preamp_db = db);
    });
    let g = guard.clone();
    xf.connect_enable_expansion_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.enables_expansion();
        app().update_settings(|s| s.crossfade.enabled = on);
    });
    let g = guard.clone();
    xf_secs.connect_value_notify(move |r| {
        if g.get() {
            return;
        }
        let ms = (r.value() * 1_000.0).round() as u32;
        app().update_settings(|s| s.crossfade.duration_ms = ms);
    });
    let g = guard.clone();
    xf_album.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.crossfade.album_continuity = on);
    });
    let g = guard.clone();
    resume.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.resume_on_launch = on);
    });
    let weak = (
        eq_on.downgrade(),
        preset_row.downgrade(),
        eq_preamp.downgrade(),
        reset.downgrade(),
        rg_mode.downgrade(),
        rg_preamp.downgrade(),
        xf.downgrade(),
        xf_secs.downgrade(),
        xf_album.downgrade(),
        resume.downgrade(),
    );
    let sl = sliders.clone();
    follow_settings(&p, guard.clone(), move |s| {
        let (
            Some(eq_on),
            Some(preset_row),
            Some(eq_preamp),
            Some(reset),
            Some(rg_mode),
            Some(rg_preamp),
            Some(xf),
            Some(xf_secs),
            Some(xf_album),
            Some(resume),
        ) = (
            weak.0.upgrade(),
            weak.1.upgrade(),
            weak.2.upgrade(),
            weak.3.upgrade(),
            weak.4.upgrade(),
            weak.5.upgrade(),
            weak.6.upgrade(),
            weak.7.upgrade(),
            weak.8.upgrade(),
            weak.9.upgrade(),
        )
        else {
            return;
        };
        eq_on.set_active(s.eq.enabled);
        // Custom is listed only while the bands match no preset.
        let named = u32::try_from(presets.len()).unwrap_or(u32::MAX);
        let model = preset_row.model().and_downcast::<gtk::StringList>();
        match eq::detect(&presets, &s.eq) {
            Some(i) => {
                if let Some(m) = &model
                    && m.n_items() > named
                {
                    m.remove(named);
                }
                preset_row.set_selected(u32::try_from(i).unwrap_or(0));
            }
            None => {
                if let Some(m) = &model
                    && m.n_items() == named
                {
                    m.append(&tr("Custom"));
                }
                preset_row.set_selected(named);
            }
        }
        preset_row.set_sensitive(s.eq.enabled);
        eq_preamp.set_value(f64::from(s.eq.preamp_db));
        eq_preamp.set_sensitive(s.eq.enabled);
        for (scale, band) in sl.iter().zip(&s.eq.bands) {
            if (scale.value() - f64::from(band.gain_db)).abs() > 0.01 {
                scale.set_value(f64::from(band.gain_db));
            }
            scale.set_sensitive(s.eq.enabled);
        }
        reset.set_sensitive(s.eq.enabled && !eq::is_flat(&s.eq));
        rg_mode.set_selected(match s.replaygain_mode {
            ReplayGainMode::Off => 0,
            ReplayGainMode::Track => 1,
            ReplayGainMode::Album => 2,
        });
        rg_preamp.set_value(f64::from(s.preamp_db));
        rg_preamp.set_sensitive(s.replaygain_mode != ReplayGainMode::Off);
        xf.set_enable_expansion(s.crossfade.enabled);
        xf_secs.set_value(f64::from(s.crossfade.duration_ms) / 1_000.0);
        xf_album.set_active(s.crossfade.album_continuity);
        resume.set_active(s.resume_on_launch);
    });

    // The Output Device choices follow the core's device list.
    let choices: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let fill = {
        let device = device.downgrade();
        let choices = choices.clone();
        let guard = guard.clone();
        move || {
            let Some(device) = device.upgrade() else { return };
            let devices = app().devices.borrow().clone();
            let names: Vec<String> = devices.devices.iter().map(|d| d.name.clone()).collect();
            let (list, at) = playback::output_choices(&names, devices.selected.as_deref());
            guard.set(true);
            if *choices.borrow() != list {
                let labels: Vec<String> = list
                    .iter()
                    .map(|c| c.clone().unwrap_or_else(|| tr("System Default")))
                    .collect();
                let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
                device.set_model(Some(&gtk::StringList::new(&labels)));
                *choices.borrow_mut() = list;
            }
            device.set_selected(at);
            guard.set(false);
        }
    };
    fill();
    let g = guard.clone();
    device.connect_selected_notify(move |row| {
        if g.get() {
            return;
        }
        let Some(name) = choices.borrow().get(row.selected() as usize).cloned() else {
            return;
        };
        if app().devices.borrow().selected != name {
            app().send(Command::SetOutputDevice { name });
        }
    });
    app().listen_for(&p, move |c| {
        if matches!(c, Change::Devices) {
            fill();
        }
    });
    p.connect_map(|_| {
        app().send(Command::RefreshDevices);
    });
    p
}

/// Library (docs/ui.md, "Settings"): Music Folders (each with Show in Files
/// and Remove Folder…, then Add Folder…), Watch Folders, and Rescan Library
/// with the scan's progress and Last Scan.
pub fn library_page() -> gtk::Box {
    let p = section("library");
    let guard = Rc::new(Cell::new(false));
    let folders = group(
        &tr("Music Folders"),
        Some(&tr("Jellyfesh reads every audio file in these folders.")),
    );
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    folders.add(&list);
    p.append(&folders);

    let watch_group = adw::PreferencesGroup::new();
    let watch = adw::SwitchRow::builder()
        .title(tr("Watch Folders"))
        .subtitle(tr("Update the library when files change."))
        .build();
    watch_group.add(&watch);
    p.append(&watch_group);

    // The sentence beside the Rescan Library button, as in every app.
    let scan = adw::PreferencesGroup::new();
    let rescan_row = adw::ActionRow::builder()
        .title(tr("Look for new, changed and removed files."))
        .build();
    let rescan = gtk::Button::with_label(&tr("Rescan Library"));
    rescan.set_valign(gtk::Align::Center);
    rescan.connect_clicked(|_| {
        app().send(Command::Rescan);
    });
    rescan_row.add_suffix(&rescan);
    rescan_row.set_activatable_widget(Some(&rescan));
    let progress = gtk::ProgressBar::new();
    progress.add_css_class("scan-progress");
    progress.set_show_text(true);
    let progress_row = adw::PreferencesRow::builder()
        .activatable(false)
        .child(&progress)
        .build();
    let last = adw::ActionRow::builder()
        .title(tr("Last Scan"))
        .subtitle_selectable(true)
        .build();
    last.add_css_class("property");
    scan.add(&rescan_row);
    scan.add(&progress_row);
    scan.add(&last);
    p.append(&scan);

    let g = guard.clone();
    watch.connect_active_notify(move |r| {
        if g.get() {
            return;
        }
        let on = r.is_active();
        app().update_settings(|s| s.watch_folders = on);
    });
    let w = watch.downgrade();
    follow_settings(&p, guard, move |s| {
        if let Some(w) = w.upgrade() {
            w.set_active(s.watch_folders);
        }
    });

    let refresh_roots = {
        let list = list.downgrade();
        move || {
            let list = list.clone();
            spawn(async move {
                let roots = app().query(|core| core.roots()).await;
                let Some(list) = list.upgrade() else { return };
                while let Some(c) = list.first_child() {
                    list.remove(&c);
                }
                let roots = match roots {
                    Some(Ok(r)) => r,
                    _ => Vec::new(),
                };
                if roots.is_empty() {
                    let row = adw::ActionRow::builder().title(tr("No Folders Yet")).build();
                    row.add_css_class("dim-label");
                    list.append(&row);
                }
                for root in roots {
                    list.append(&folder_row(root));
                }
                let add = adw::ActionRow::builder()
                    .title(tr("Add Folder…"))
                    .activatable(true)
                    .build();
                add.add_prefix(&glyph::Glyph::new("plus", 20));
                add.connect_activated(|_| window::choose_folder());
                list.append(&add);
            });
        }
    };
    refresh_roots();

    // The scan: progress while it runs, then how it ended.
    let show_scan = {
        let (pr, pb, rb, last) = (
            progress_row.downgrade(),
            progress.downgrade(),
            rescan.downgrade(),
            last.downgrade(),
        );
        move |progress: Option<&jf_core::ScanProgress>| {
            let (Some(pr), Some(pb), Some(rb), Some(last)) =
                (pr.upgrade(), pb.upgrade(), rb.upgrade(), last.upgrade())
            else {
                return;
            };
            let a = app();
            let scanning = a.scanning.get();
            pr.set_visible(scanning);
            rb.set_sensitive(!scanning);
            if scanning {
                pb.pulse();
                let checked = progress
                    .map(|p| trn("{n} file checked", "{n} files checked", p.files_seen))
                    .unwrap_or_default();
                pb.set_text(Some(&checked));
            }
            let ended = a.last_scan.borrow().clone();
            last.set_visible(ended.is_some());
            last.remove_css_class("error");
            match ended {
                Some(ScanStatus::Finished(report)) => last.set_subtitle(&trf(
                    "{added} added, {updated} updated, {removed} removed",
                    &[
                        ("added", &format::count(report.added)),
                        ("updated", &format::count(report.updated)),
                        ("removed", &format::count(report.removed)),
                    ],
                )),
                Some(ScanStatus::Failed(e)) => {
                    last.set_subtitle(&glib::markup_escape_text(&e));
                    last.add_css_class("error");
                }
                _ => {}
            }
        }
    };
    show_scan(None);
    app().listen_for(&p, move |c| match c {
        Change::Library(parts) if parts.songs => refresh_roots(),
        Change::Scan(ScanStatus::Progress(progress)) => show_scan(Some(progress)),
        Change::Scan(_) => show_scan(None),
        _ => {}
    });
    p
}

/// A music folder: Show in Files and Remove Folder…, which asks first.
fn folder_row(root: std::path::PathBuf) -> adw::ActionRow {
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.display().to_string());
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&name).as_str())
        .subtitle(glib::markup_escape_text(&root.display().to_string()).as_str())
        .build();
    row.add_prefix(&glyph::Glyph::new("folder", 20));
    let show = buttons::icon(Circle::Small, "folder-open", &tr("Show in Files"));
    let path = root.clone();
    show.connect_clicked(move |_| actions::show_in_files(&path));
    row.add_suffix(&show);
    let remove = buttons::icon(Circle::Small, "trash", &tr("Remove Folder…"));
    remove.connect_clicked(move |b| {
        let (b, root, name) = (b.clone(), root.clone(), name.clone());
        spawn(async move {
            let dialog = adw::AlertDialog::new(
                Some(&trf("Remove “{name}” from the library?", &[("name", &name)])),
                Some(&tr(
                    "Its songs leave the library and its playlists. The files stay where they are.",
                )),
            );
            dialog.add_response("cancel", &tr("Cancel"));
            dialog.add_response("remove", &tr("Remove Folder"));
            dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            if crate::ui::popups::ask(&dialog, Some(&b)).await == "remove" {
                app().send(Command::RemoveRoot { path: root });
            }
        });
    });
    row.add_suffix(&remove);
    row
}
