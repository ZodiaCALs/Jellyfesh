//! How the lyrics look (ADR-0059): the rows of Settings › Appearance › Lyrics, and Lyrics
//! Look, the menu that "Aa" opens beside the lyrics in Now Playing. In Settings a choice
//! is a look that is tried (ADR-0046); in the menu it is kept as it is made, and the
//! lyrics in sight follow it at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib};
use jf_core::{LyricsAlign, LyricsHighlight, Settings};

use crate::logic::appearance::{lyrics_percent, lyrics_percents, lyrics_scale_at};
use crate::logic::lyricslook::{
    self as choices, APP_FONT, COLOURS, MENU_GAP, Swatch, WEIGHTS, font_of, swatch_of, weight_css,
};
use crate::logic::motion::{self, Side};
use crate::ui::fields::{FontList, font_name};
use crate::ui::i18n::{tr, trc, trf};
use crate::ui::prefs::{Throttle, WrapRow, block_row, follow_settings, pro_badge, segmented, slider};
use crate::ui::state::{Change as Changed, app, soon, try_app};
use crate::ui::widgets::buttons::{self, Circle, small_pill};
use crate::ui::widgets::glyph;
use crate::ui::widgets::maxwidth::MaxWidth;
use crate::ui::widgets::motion::{MotionBin, in_window};
use crate::ui::widgets::preview::ColorDot;
use crate::ui::{popups, style};

/// How often the slider sends its value while it moves.
const SLIDER_STEP: Duration = Duration::from_millis(80);
/// The menu's width, in px.
const MENU_WIDTH: i32 = 320;

/// Where the rows stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Settings,
    Menu,
}

impl Place {
    /// Changes the lyrics' settings as this place does.
    fn change(self, change: impl Fn(&mut Settings)) {
        match self {
            Place::Settings => app().try_settings(change),
            Place::Menu => app().update_settings(change),
        }
    }

    /// What a row explains under its title; the menu has no room for what only says
    /// again what its title does.
    fn help(self, text: String) -> Option<String> {
        (self == Place::Settings).then_some(text)
    }

    /// Whether a weight or a colour, which are Jellyfesh Pro's, may be chosen from
    /// `row`. What is tried may, and Settings' bar asks for Pro; the menu keeps what is
    /// chosen, so it asks first.
    fn may_choose_pro(self, row: &impl IsA<gtk::Widget>) -> bool {
        if self == Place::Settings || app().pro.borrow().active {
            return true;
        }
        popups::close_around(row);
        crate::ui::pro::present_sheet();
        false
    }
}

/// The rows, in their order. In the menu `fonts` opens the list of fonts.
pub fn rows(place: Place, fonts: Option<Rc<dyn Fn()>>) -> Vec<gtk::Widget> {
    let by_word = switch(
        place,
        &tr("Word by Word"),
        Some(tr(
            "Words light as they are sung, when the lyrics have their times.",
        )),
        |s| s.word_by_word,
        |s, on| s.word_by_word = on,
    );
    let rise = switch(
        place,
        &tr("Words Rise"),
        None,
        |s| s.word_rise,
        |s, on| s.word_rise = on,
    );
    let grow = switch(
        place,
        &tr("Long Notes Grow"),
        None,
        |s| s.word_grow,
        |s, on| s.word_grow = on,
    );
    let note = lines_only_note();
    let estimate = switch(
        place,
        &tr("Estimate the Words"),
        Some(tr(
            "For lyrics with times for lines only. The words may not match the singing.",
        )),
        |s| s.word_estimate,
        |s, on| s.word_estimate = on,
    );
    let translations = switch(
        place,
        &tr("Show Translations"),
        place.help(tr(
            "A line in another language under each lyric line, when the lyrics have one.",
        )),
        |s| s.show_translation,
        |s, on| s.show_translation = on,
    );
    let romanization = switch(
        place,
        &tr("Show Romanization"),
        place.help(tr(
            "How each line reads in Latin letters, when the lyrics have it.",
        )),
        |s| s.show_romanization,
        |s, on| s.show_romanization = on,
    );
    let gradual = switch(
        place,
        &tr("Gradual Change"),
        place.help(tr(
            "Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.",
        )),
        |s| s.lyrics_gradual,
        |s, on| s.lyrics_gradual = on,
    );
    for row in [
        rise.upcast_ref::<gtk::Widget>(),
        grow.upcast_ref(),
        note.upcast_ref(),
        estimate.upcast_ref(),
    ] {
        row.add_css_class("inner-row");
    }
    let mut all: Vec<gtk::Widget> = vec![
        size_row(place).upcast(),
        font_row(place, fonts).upcast(),
        weight_row(place).upcast(),
        colour_row(place).upcast(),
        by_word.clone().upcast(),
        rise.clone().upcast(),
        grow.clone().upcast(),
    ];
    if place == Place::Menu {
        all.push(note.clone().upcast());
    }
    all.extend([
        estimate.clone().upcast(),
        align_row(place).upcast(),
        translations.upcast(),
        romanization.upcast(),
        gradual.upcast(),
    ]);
    // What the words do is asked only while they light by themselves.
    let inner = [rise.downgrade(), grow.downgrade(), estimate.downgrade()];
    let note = note.downgrade();
    follow(&by_word, move |s| {
        for row in inner.iter().filter_map(|row| row.upgrade()) {
            row.set_visible(s.word_by_word);
        }
        if let Some(note) = note.upgrade() {
            let lyrics = app().song_lyrics();
            let lines = choices::lines_only(lyrics.as_deref());
            note.set_visible(s.word_by_word && !s.word_estimate && lines);
        }
    });
    all
}

/// Calls `show` now and whenever what the rows show changes, while `row` is there.
fn follow(row: &impl IsA<gtk::Widget>, show: impl Fn(&Settings) + 'static) {
    let show = move || {
        if let Some(a) = try_app() {
            let settings = a.settings.borrow().clone();
            show(&settings);
        }
    };
    show();
    app().listen_for(row, move |change| {
        if matches!(change, Changed::Settings | Changed::Look | Changed::Lyrics) {
            show();
        }
    });
}

fn switch(
    place: Place,
    title: &str,
    help: Option<String>,
    read: fn(&Settings) -> bool,
    write: fn(&mut Settings, bool),
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).build();
    if let Some(help) = help {
        row.set_subtitle(&help);
    }
    let quiet = Rc::new(Cell::new(false));
    let guard = quiet.clone();
    row.connect_active_notify(move |row| {
        if !guard.get() {
            let on = row.is_active();
            place.change(|s| write(s, on));
        }
    });
    let shown = row.downgrade();
    follow_settings(&row, quiet, move |s| {
        if let Some(row) = shown.upgrade() {
            row.set_active(read(s));
        }
    });
    row
}

/// "This song's lyrics have times for lines only.", over Estimate the Words.
fn lines_only_note() -> adw::PreferencesRow {
    let text = tr("This song’s lyrics have times for lines only.");
    let label = gtk::Label::builder().label(&text).xalign(0.0).wrap(true).build();
    label.add_css_class("look-note");
    adw::PreferencesRow::builder()
        .title(&text)
        .activatable(false)
        .focusable(false)
        .child(&label)
        .build()
}

/// A row with its title, `beside` it at the other end, and `control` under both.
fn headed_row(title: &str, beside: &[&gtk::Widget], control: &impl IsA<gtk::Widget>) -> adw::PreferencesRow {
    let row = block_row(title, true, control);
    if let Some(content) = row.child().and_downcast::<gtk::Box>()
        && let Some(heading) = content.first_child()
    {
        content.remove(&heading);
        heading.set_hexpand(true);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        head.append(&heading);
        for widget in beside {
            head.append(*widget);
        }
        content.prepend(&head);
    }
    row
}

/// The value of a row, beside its title.
fn value_label() -> gtk::Label {
    let value = gtk::Label::builder()
        .xalign(1.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    value.add_css_class("scale-value");
    value
}

/// Lyrics Size: a slider between a small and a large A, with its value beside
/// the title; a double click on it is the size it starts with.
fn size_row(place: Place) -> adw::PreferencesRow {
    let (from, to, step) = lyrics_percents();
    let title = tr("Lyrics Size");
    let scale = slider(gtk::Orientation::Horizontal, (from, to, step));
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale.add_css_class("line-scale");
    scale.update_property(&[gtk::accessible::Property::Label(&title)]);
    let end = |class: &str| {
        let letter = gtk::Label::builder()
            .label("A")
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        letter.add_css_class("scale-end");
        letter.add_css_class(class);
        letter
    };
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.append(&end("small-letter"));
    line.append(&scale);
    line.append(&end("large-letter"));
    let value = value_label();
    value.add_css_class("numeric");
    let row = headed_row(&title, &[value.upcast_ref()], &line);

    let send = Rc::new(Throttle::every(SLIDER_STEP, move |scale: f32| {
        place.change(|s| s.lyrics_scale = scale);
    }));
    let quiet = Rc::new(Cell::new(false));
    let (shown, sent, guard) = (value.downgrade(), send.clone(), quiet.clone());
    scale.connect_value_changed(move |s| {
        let size = lyrics_scale_at(s.value());
        let text = trf("{percent} %", &[("percent", &lyrics_percent(size).to_string())]);
        s.update_property(&[gtk::accessible::Property::ValueText(&text)]);
        if let Some(value) = shown.upgrade() {
            value.set_label(&text);
        }
        if !guard.get() {
            sent.push(size);
        }
    });
    let twice = gtk::GestureClick::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let whole = scale.downgrade();
    twice.connect_pressed(move |click, presses, _, _| {
        if presses == 2
            && let Some(scale) = whole.upgrade()
        {
            click.set_state(gtk::EventSequenceState::Claimed);
            scale.set_value(100.0);
        }
    });
    scale.add_controller(twice);
    let shown = scale.downgrade();
    follow_settings(&scale, quiet, move |s| {
        if let Some(scale) = shown.upgrade()
            && !send.busy()
        {
            scale.set_value(f64::from(lyrics_percent(s.lyrics_scale)));
            // The first time the value may be the one it has: say it all the same.
            scale.emit_by_name::<()>("value-changed", &[]);
        }
    });
    row
}

/// What the lyrics' font can be besides the fonts on this device, in the order of the
/// list: the app's, then the typefaces.
fn font_presets() -> Vec<(String, String)> {
    [
        (APP_FONT, tr("Same as the App")),
        ("system", tr("System")),
        ("rounded", trc("font", "Rounded")),
        ("serif", tr("Serif")),
        ("mono", tr("Monospaced")),
    ]
    .into_iter()
    .map(|(value, title)| (value.to_owned(), title))
    .collect()
}

fn choose_font(place: Place, font: &str) {
    let font = Some(font.to_owned()).filter(|f| f != APP_FONT);
    place.change(|s| s.lyrics_font.clone_from(&font));
}

/// Font: the one in use, and the list of fonts behind it, in a sheet in Settings and
/// in the menu itself there.
fn font_row(place: Place, list: Option<Rc<dyn Fn()>>) -> adw::ActionRow {
    let title = tr("Font");
    let row = adw::ActionRow::builder().title(&title).activatable(true).build();
    let value = value_label();
    if place == Place::Menu {
        row.add_suffix(&value);
    }
    row.add_suffix(&glyph::forward());
    let (shown, value) = (row.downgrade(), value.downgrade());
    follow(&row, move |s| {
        let Some(row) = shown.upgrade() else { return };
        let (name, note) = font_name(font_of(s), &font_presets());
        match value.upgrade().filter(|_| place == Place::Menu) {
            Some(value) => value.set_label(&name),
            None => row.set_subtitle(&glib::markup_escape_text(&note.unwrap_or(name))),
        }
    });
    row.connect_activated(move |row| {
        if let Some(list) = &list {
            list();
            return;
        }
        let now = font_of(&app().settings.borrow()).to_owned();
        crate::ui::fields::font_dialog(row, &title, &font_presets(), &now, move |font| {
            choose_font(place, &font);
        });
    });
    row
}

/// Weight, Jellyfesh Pro's: five times "Aa", each as heavy as it makes the lyrics, and
/// the name of the one in use.
fn weight_row(place: Place) -> adw::PreferencesRow {
    let names = [
        tr("Regular"),
        trc("weight", "Medium"),
        tr("Semibold"),
        tr("Bold"),
        tr("Heavy"),
    ];
    let samples = vec!["Aa".to_owned(); names.len()];
    let (control, segments) = segmented(&samples, &tr("Weight"));
    let value = value_label();
    let row = headed_row(
        &tr("Weight"),
        &[pro_badge().upcast_ref(), value.upcast_ref()],
        &control,
    );
    // Across the menu, and as wide as five short words in Settings.
    let (align, width) = match place {
        Place::Menu => (gtk::Align::Fill, -1),
        Place::Settings => (gtk::Align::Start, 60),
    };
    control.set_halign(align);
    let drawn = || app().look.borrow().lyrics_weight;
    let show: Rc<dyn Fn()> = {
        let (segments, value) = (
            segments.iter().map(|b| b.downgrade()).collect::<Vec<_>>(),
            value.downgrade(),
        );
        let names = names.clone();
        Rc::new(move || {
            let at = WEIGHTS.iter().position(|w| *w == drawn()).unwrap_or(0);
            if let Some(segment) = segments.get(at).and_then(|b| b.upgrade()) {
                segment.set_active(true);
            }
            if let Some(value) = value.upgrade() {
                value.set_label(&names[at]);
            }
        })
    };
    for ((segment, weight), name) in segments.iter().zip(WEIGHTS).zip(&names) {
        segment.set_hexpand(true);
        segment.set_width_request(width);
        segment.add_css_class(&format!("weight-{}", weight_css(weight)));
        segment.set_tooltip_text(Some(name));
        segment.update_property(&[gtk::accessible::Property::Label(name)]);
        let show = show.clone();
        segment.connect_clicked(move |segment| {
            if place.may_choose_pro(segment) {
                place.change(|s| s.lyrics_weight = Some(weight));
            } else {
                show();
            }
        });
    }
    follow(&row, move |_| show());
    row
}

/// Colour, of the words already sung, Jellyfesh Pro's: the cover's own, the accent, eight
/// more and any other.
fn colour_row(place: Place) -> adw::PreferencesRow {
    let names = [
        tr("White"),
        tr("Red"),
        tr("Orange"),
        tr("Yellow"),
        tr("Green"),
        tr("Cyan"),
        tr("Blue"),
        tr("Violet"),
    ];
    let dots = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .halign(gtk::Align::Start)
        .min_children_per_line(6)
        .max_children_per_line(11)
        .column_spacing(0)
        .row_spacing(0)
        .build();
    dots.add_css_class("swatches");
    let mut buttons: Vec<(Swatch, gtk::ToggleButton)> = Vec::new();
    let mut add = |swatch: Swatch, name: &str, dot: &gtk::Widget| {
        dot.set_halign(gtk::Align::Center);
        dot.set_valign(gtk::Align::Center);
        let button = gtk::ToggleButton::builder().child(dot).tooltip_text(name).build();
        button.add_css_class("swatch");
        button.update_property(&[gtk::accessible::Property::Label(name)]);
        if let Some((_, first)) = buttons.first() {
            button.set_group(Some(first));
        }
        dots.append(&crate::ui::prefs::choice_cell(&button));
        buttons.push((swatch, button));
    };
    let plain = |class: &str| {
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("colour-dot");
        dot.add_css_class(class);
        dot.upcast::<gtk::Widget>()
    };
    add(Swatch::Artwork, &tr("Artwork"), &plain("of-the-artwork"));
    add(Swatch::Accent, &tr("Accent Colour"), &plain("of-the-accent"));
    for (i, (rgb, name)) in COLOURS.into_iter().zip(&names).enumerate() {
        add(Swatch::Colour(i), name, ColorDot::of(Some(rgb), 26).upcast_ref());
    }
    let any = ColorDot::of(None, 26);
    add(Swatch::Other(0), &tr("Custom Colour…"), any.upcast_ref());
    let value = value_label();
    let row = headed_row(
        &trc("lyrics", "Colour"),
        &[pro_badge().upcast_ref(), value.upcast_ref()],
        &dots,
    );

    let show: Rc<dyn Fn()> = {
        let shown: Vec<_> = buttons.iter().map(|(s, b)| (*s, b.downgrade())).collect();
        let (value, any) = (value.downgrade(), any.downgrade());
        Rc::new(move || {
            let drawn = swatch_of(app().look.borrow().lyrics_highlight);
            let own = match drawn {
                Swatch::Other(rgb) => Some(rgb),
                _ => None,
            };
            let chosen = own.map_or(drawn, |_| Swatch::Other(0));
            for (swatch, button) in &shown {
                let Some(button) = button.upgrade().filter(|_| *swatch == chosen) else {
                    continue;
                };
                button.set_active(true);
                if let Some(value) = value.upgrade() {
                    value.set_label(&button.tooltip_text().unwrap_or_default());
                }
            }
            if let Some(any) = any.upgrade() {
                any.set_rgb(own);
            }
        })
    };
    for (swatch, button) in &buttons {
        let (swatch, show) = (*swatch, show.clone());
        button.connect_clicked(move |button| {
            let colour = match swatch {
                _ if !place.may_choose_pro(button) => None,
                Swatch::Artwork => Some(LyricsHighlight::Artwork),
                Swatch::Accent => Some(LyricsHighlight::Accent),
                Swatch::Colour(i) => Some(LyricsHighlight::Custom { rgb: COLOURS[i] }),
                Swatch::Other(_) => {
                    ask_for_colour(place, button);
                    None
                }
            };
            match colour {
                Some(colour) => place.change(|s| s.lyrics_colour = Some(colour)),
                // Nothing is chosen yet: what is drawn shows again.
                None => show(),
            }
        });
    }
    follow(&row, move |_| show());
    row
}

/// Asks for any colour, from `button`, and has what is sung drawn in it.
fn ask_for_colour(place: Place, button: &gtk::ToggleButton) {
    let window = button.root().and_downcast::<gtk::Window>();
    if place == Place::Menu {
        popups::close_around(button);
    }
    let dialog = gtk::ColorDialog::builder()
        .title(trc("lyrics", "Colour"))
        .with_alpha(false)
        .modal(true)
        .build();
    crate::ui::state::spawn(async move {
        let now = style::lyrics_sung().with_alpha(1.0);
        let Ok(colour) = dialog.choose_rgba_future(window.as_ref(), Some(&now)).await else {
            return;
        };
        let rgb = rgb_of(&colour);
        place.change(|s| s.lyrics_colour = Some(LyricsHighlight::Custom { rgb }));
    });
}

/// A colour as `0xRRGGBB`.
fn rgb_of(colour: &gdk::RGBA) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(colour.red()) << 16 | byte(colour.green()) << 8 | byte(colour.blue())
}

/// Lyrics Alignment: at the lines' start, or in the middle.
fn align_row(place: Place) -> adw::PreferencesRow {
    const ALIGNS: [LyricsAlign; 2] = [LyricsAlign::Start, LyricsAlign::Center];
    let title = tr("Lyrics Alignment");
    let names = [trc("alignment", "Start"), trc("alignment", "Centre")];
    let (control, segments) = segmented(&names, &title);
    for (segment, align) in segments.iter().zip(ALIGNS) {
        // A word gets shorter rather than the page wider than a phone.
        segment.set_can_shrink(true);
        segment.connect_clicked(move |_| place.change(|s| s.lyrics_align = align));
    }
    let row = WrapRow::new(&title, &control).row;
    follow(&row, move |s| {
        let at = ALIGNS.iter().position(|a| *a == s.lyrics_align).unwrap_or(0);
        segments[at].set_active(true);
    });
    row
}

// ---- The menu ------------------------------------------------------------------------------

/// The pane with the lyrics, which the menu is not to cover if it can, and the artwork
/// beside it, which it may.
type Around = dyn Fn() -> (Option<gtk::Widget>, Option<gtk::Widget>);

/// Lyrics Look's button, "Aa": the menu opens under it or over the artwork, and in a
/// window as narrow as a phone's it is a sheet from the lower edge.
pub struct LookButton {
    pub root: gtk::Box,
    menu: gtk::MenuButton,
    sheet: gtk::Button,
    around: Rc<RefCell<Option<Box<Around>>>>,
}

impl LookButton {
    pub fn new() -> LookButton {
        let name = tr("Lyrics Look");
        let letters = || {
            let letters = gtk::Label::builder()
                .label("Aa")
                .accessible_role(gtk::AccessibleRole::Presentation)
                .build();
            letters.add_css_class("aa");
            letters
        };
        let popover = gtk::Popover::builder()
            .has_arrow(false)
            .halign(gtk::Align::Start)
            .build();
        popover.add_css_class("lyrics-look");
        popover.update_property(&[gtk::accessible::Property::Label(&name)]);
        popups::grows(&popover);
        // Its rows are there only while it is open.
        popover.connect_closed(|popover| {
            let popover = popover.clone();
            soon(move || {
                if !popover.is_mapped() {
                    popover.set_child(None::<&gtk::Widget>);
                }
            });
        });
        let menu = buttons::icon_menu_with(Circle::Bar, &letters(), &name);
        menu.set_popover(Some(&popover));
        let around: Rc<RefCell<Option<Box<Around>>>> = Rc::default();
        let beside = around.clone();
        menu.set_create_popup_func(move |menu| {
            let (lyrics, artwork) = beside.borrow().as_ref().map_or((None, None), |around| around());
            if let Some(popover) = menu.popover() {
                open_beside(&popover, menu, lyrics, artwork);
            }
        });
        let sheet = buttons::icon_with(Circle::Bar, &letters(), &name);
        sheet.connect_clicked(from_below);
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        for button in [menu.upcast_ref::<gtk::Widget>(), sheet.upcast_ref()] {
            button.add_css_class("np-capsule");
            button.add_css_class("prominent");
            root.append(button);
        }
        LookButton {
            root,
            menu,
            sheet,
            around,
        }
    }

    /// Says what the menu opens beside.
    pub fn stand_by(&self, around: impl Fn() -> (Option<gtk::Widget>, Option<gtk::Widget>) + 'static) {
        *self.around.borrow_mut() = Some(Box::new(around));
    }

    /// Shows the button while the lyrics show, the one that fits a window `width` px
    /// wide.
    pub fn show(&self, lyrics: bool, width: i32) {
        let phone = popups::as_on_a_phone(width);
        self.menu.set_visible(lyrics && !phone);
        self.sheet.set_visible(lyrics && phone);
        self.root.set_visible(lyrics);
    }
}

/// Fills the menu and puts it where the lyrics stay in sight.
fn open_beside(
    popover: &gtk::Popover,
    button: &gtk::MenuButton,
    lyrics: Option<gtk::Widget>,
    artwork: Option<gtk::Widget>,
) {
    const EDGE: i32 = MENU_GAP as i32;
    let (Some(root), Some((x, y))) = (button.root(), in_window(button.upcast_ref())) else {
        return;
    };
    let (wide, high) = (f64::from(button.width()), f64::from(button.height()));
    let content = content();
    let column = MaxWidth::new(&content.root, MENU_WIDTH);
    column.set_width_request(MENU_WIDTH);
    popover.set_child(Some(&column));
    // Down to the window's lower edge at most, its title over the rows.
    let (_, title, _, _) = content.title.measure(gtk::Orientation::Vertical, -1);
    let room = f64::from(root.height()) - y - high - 2.0 * MENU_GAP;
    content
        .scroll
        .set_max_content_height((room as i32 - title).max(200));
    let across = |widget: Option<gtk::Widget>| {
        let widget = widget.filter(|w| w.is_mapped())?;
        let (left, _) = in_window(&widget)?;
        Some((left, left + f64::from(widget.width())))
    };
    let (wanted, window) = (f64::from(MENU_WIDTH), f64::from(root.width()));
    let left = choices::menu_left(x + wide, wanted, window, across(lyrics), across(artwork));
    let corner = gdk::Rectangle::new((left - x) as i32, 0, 1, button.height());
    popover.set_pointing_to(Some(&corner));
    popover.set_offset(0, EDGE);
}

/// The same from the window's lower edge, as high as leaves the line being sung in sight.
fn from_below(button: &gtk::Button) {
    let content = content();
    let height = button.root().map_or(0, |root| root.height());
    let sheet = adw::Dialog::builder()
        .title(tr("Lyrics Look"))
        .content_width(MENU_WIDTH)
        .content_height((f64::from(height) * 0.52) as i32)
        .presentation_mode(adw::DialogPresentationMode::BottomSheet)
        .build();
    sheet.add_css_class("lyrics-look");
    content.scroll.set_vexpand(true);
    let close = buttons::icon(Circle::Small, "close", &tr("Close"));
    let closes = sheet.downgrade();
    close.connect_clicked(move |_| {
        if let Some(sheet) = closes.upgrade() {
            sheet.close();
        }
    });
    content.title.set_hexpand(true);
    content.head.append(&close);
    sheet.set_child(Some(&content.root));
    popups::present(&sheet, Some(button));
}

/// What the menu and the sheet hold: the rows, and the list of fonts beside them.
struct Content {
    root: MotionBin,
    /// The title over the rows, and its row.
    title: gtk::Label,
    head: gtk::Box,
    /// The rows' own scroller.
    scroll: gtk::ScrolledWindow,
}

fn content() -> Content {
    let pages = gtk::Stack::builder().vhomogeneous(true).build();
    let bin = MotionBin::new(&pages);
    bin.set_overflow(gtk::Overflow::Hidden);
    let turn = {
        let (pages, bin) = (pages.downgrade(), bin.downgrade());
        move |to: &'static str| {
            let (Some(pages), Some(bin)) = (pages.upgrade(), bin.upgrade()) else {
                return;
            };
            let from = pages.visible_child_name().unwrap_or_default();
            let side = if to == "fonts" { Side::After } else { Side::Before };
            let change = motion::section(style::movement(), side);
            bin.switch(&from, to, change, || pages.set_visible_child_name(to));
        }
    };
    let turn = Rc::new(turn);

    let fonts = Rc::new(RefCell::new(None::<FontList>));
    let open_fonts: Rc<dyn Fn()> = {
        let (turn, pages) = (turn.clone(), pages.downgrade());
        Rc::new(move || {
            let Some(pages) = pages.upgrade() else { return };
            if fonts.borrow().is_none() {
                let back = turn.clone();
                let (page, list) = fonts_page(move || back("rows"));
                pages.add_named(&page, Some("fonts"));
                *fonts.borrow_mut() = Some(list);
            }
            turn("fonts");
            if let Some(list) = fonts.borrow().as_ref() {
                list.search.grab_focus();
            }
        })
    };
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("look-rows");
    for row in rows(Place::Menu, Some(open_fonts)) {
        list.append(&row);
    }
    let reset = small_pill(&tr("Reset to Defaults"));
    reset.set_halign(gtk::Align::Start);
    reset.add_css_class("look-reset");
    reset.connect_clicked(|_| app().update_settings(choices::reset));
    let shown = reset.downgrade();
    follow(&list, move |s| {
        if let Some(reset) = shown.upgrade() {
            reset.set_visible(choices::changed(s));
        }
    });
    let title = gtk::Label::builder()
        .label(tr("Lyrics Look"))
        .xalign(0.0)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    title.add_css_class("look-title");
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.append(&list);
    column.append(&reset);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&column)
        .build();
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    head.append(&title);
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.append(&head);
    page.append(&scroll);
    pages.add_named(&page, Some("rows"));
    Content {
        root: bin,
        title,
        head,
        scroll,
    }
}

/// The list of fonts, with the way back to the rows over it.
fn fonts_page(back: impl Fn() + 'static) -> (gtk::Box, FontList) {
    let button = buttons::icon(Circle::Small, "back", &tr("Back"));
    button.connect_clicked(move |_| back());
    let title = gtk::Label::builder()
        .label(tr("Font"))
        .xalign(0.0)
        .accessible_role(gtk::AccessibleRole::Heading)
        .build();
    title.add_css_class("look-title");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    head.add_css_class("look-head");
    head.append(&button);
    head.append(&title);
    let now = font_of(&app().settings.borrow()).to_owned();
    let list = FontList::new(&font_presets(), &now, |font| choose_font(Place::Menu, font));
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.append(&head);
    page.append(&list.root);
    let chosen = list.clone();
    follow(&page, move |s| chosen.set_current(font_of(s)));
    (page, list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_colour_is_kept_as_it_was_chosen() {
        assert_eq!(rgb_of(&gdk::RGBA::new(1.0, 0.0, 0.5, 1.0)), 0xFF_00_80);
        for rgb in COLOURS {
            let part = |shift: u32| (rgb >> shift & 0xFF) as f32 / 255.0;
            assert_eq!(rgb_of(&gdk::RGBA::new(part(16), part(8), part(0), 1.0)), rgb);
        }
    }
}
