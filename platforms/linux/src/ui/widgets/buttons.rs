//! The app's buttons, by their kinds (docs/ui.md, "Buttons (v0.1.2)";
//! docs/linux.md, "Buttons"): a button with words is a capsule and one with
//! only an icon a circle, each kind in one size. A view chooses a kind and
//! never a number; `style.css` ("Buttons") draws them. A plain
//! `gtk::Button::with_label` is the pill of a card, a sheet or a settings
//! row already, whoever makes it.

use gtk::prelude::*;

use crate::ui::widgets::glyph::Glyph;

/// An icon button's kind, by what it stands beside: circles of 44, 40, 36,
/// 32 and 28 px.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Circle {
    /// Previous, next and the heart on Now Playing's stage, and the
    /// capsule's play and next.
    Stage,
    /// The player bar's, the dock's others and Now Playing's top bar's, and
    /// play on a cover.
    Bar,
    /// Beside a page's pills and in its header bar.
    Page,
    /// The heart in rows and in the player bar.
    Heart,
    /// In rows, on covers and in notices, and what closes a small window.
    Small,
}

impl Circle {
    /// The size of the glyph's box. A glyph fills 18 of its 24 units, so the
    /// box is a third larger than the icon it shows: 18, 16, 15 and 13 px.
    pub const fn glyph(self) -> i32 {
        match self {
            Circle::Stage => 24,
            Circle::Bar => 22,
            Circle::Page => 20,
            Circle::Heart | Circle::Small => 18,
        }
    }

    /// The class that gives a button the kind's size.
    pub const fn class(self) -> &'static str {
        match self {
            Circle::Stage => "circle-stage",
            Circle::Bar => "circle-bar",
            Circle::Page => "circle-page",
            Circle::Heart => "circle-heart",
            Circle::Small => "circle-small",
        }
    }
}

/// Makes `button` an icon button of `kind`, with `label` as its tooltip and
/// accessible name.
fn shape(button: &impl IsA<gtk::Widget>, kind: Circle, label: &str) {
    let button = button.upcast_ref::<gtk::Widget>();
    circle(button, kind);
    button.set_tooltip_text(Some(label));
    button.update_property(&[gtk::accessible::Property::Label(label)]);
}

/// Gives `button` the shape of `kind`. It keeps its size wherever it stands: a
/// row or a bar higher than it must not stretch the circle.
fn circle(button: &gtk::Widget, kind: Circle) {
    button.add_css_class("icon-button");
    button.add_css_class(kind.class());
    button.set_halign(gtk::Align::Center);
    button.set_valign(gtk::Align::Center);
}

/// Gives `widget` a tooltip whose words are asked for when the pointer rests
/// on it. For what a list has many of: `set_tooltip_text` asks the display
/// where the pointer is each time it is called, which on X11 is a question to
/// the server and its answer, and a row has four buttons.
pub fn tip(widget: &impl IsA<gtk::Widget>, words: impl Fn() -> String + 'static) {
    let widget = widget.upcast_ref::<gtk::Widget>();
    widget.set_has_tooltip(true);
    widget.connect_query_tooltip(move |_, _, _, _, tooltip| {
        tooltip.set_text(Some(&words()));
        true
    });
}

/// An icon button of a row or a cover, with a [`tip`]; its accessible name is
/// the row's to give, since it names the song or the album.
pub fn row_icon(kind: Circle, glyph: &str, words: impl Fn() -> String + 'static) -> gtk::Button {
    let b = gtk::Button::builder()
        .child(&Glyph::new(glyph, kind.glyph()))
        .focus_on_click(false)
        .build();
    circle(b.upcast_ref(), kind);
    tip(&b, words);
    b
}

/// An icon button showing `child`, which changes with the app's state.
pub fn icon_with(kind: Circle, child: &impl IsA<gtk::Widget>, label: &str) -> gtk::Button {
    let b = gtk::Button::builder().child(child).build();
    shape(&b, kind, label);
    b
}

/// An icon button: the glyph alone.
pub fn icon(kind: Circle, glyph: &str, label: &str) -> gtk::Button {
    icon_with(kind, &Glyph::new(glyph, kind.glyph()), label)
}

/// An icon button that opens a menu or a popover, showing `child`.
pub fn icon_menu_with(kind: Circle, child: &impl IsA<gtk::Widget>, label: &str) -> gtk::MenuButton {
    let b = gtk::MenuButton::builder().child(child).build();
    shape(&b, kind, label);
    b
}

/// An icon button that opens a menu or a popover: the glyph alone.
pub fn icon_menu(kind: Circle, glyph: &str, label: &str) -> gtk::MenuButton {
    icon_menu_with(kind, &Glyph::new(glyph, kind.glyph()), label)
}

/// An icon button that stays pressed while what it shows is open.
pub fn icon_toggle(kind: Circle, glyph: &str, label: &str) -> gtk::ToggleButton {
    let b = gtk::ToggleButton::builder()
        .child(&Glyph::new(glyph, kind.glyph()))
        .build();
    shape(&b, kind, label);
    b
}

/// The size of a pill's glyph, whose icon is 13.5 px of it.
const PILL_GLYPH: i32 = 18;

/// A pill with a glyph before its words (Play, Shuffle); `suggested` is the
/// one main action of its view.
pub fn pill(label: &str, glyph: &str, suggested: bool) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_halign(gtk::Align::Center);
    content.append(&Glyph::new(glyph, PILL_GLYPH));
    content.append(&gtk::Label::new(Some(label)));
    let b = gtk::Button::builder().child(&content).build();
    b.add_css_class("action-pill");
    b.add_css_class(if suggested { "suggested-action" } else { "on-page" });
    b.update_property(&[gtk::accessible::Property::Label(label)]);
    b
}

/// A pill of words alone that stands on a page itself (Try Again, Show
/// More), on the page's glass rather than a card's quiet fill.
pub fn page_pill(label: &str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class("on-page");
    b
}

/// The small pill: an action in a list's row, a heading or a notice.
pub fn small_pill(label: &str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class("small-pill");
    b.set_valign(gtk::Align::Center);
    b
}

/// A choice in a popover of the app's own (an account, a device, a quality
/// level): a row across it, as a menu's.
pub fn menu_row(child: &impl IsA<gtk::Widget>) -> gtk::Button {
    let b = gtk::Button::builder().child(child).build();
    b.add_css_class("menu-row");
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/ui.md, "Buttons (v0.1.2)": each kind's side and its icon, in px.
    const DESIGN: [(Circle, i32, f64); 5] = [
        (Circle::Stage, 44, 18.0),
        (Circle::Bar, 40, 16.0),
        (Circle::Page, 36, 15.0),
        (Circle::Heart, 32, 13.0),
        (Circle::Small, 28, 13.0),
    ];

    /// The declarations of the first rule whose selector list has
    /// `selector`.
    fn rule<'a>(sheet: &'a str, selector: &str) -> &'a str {
        sheet
            .split('}')
            .filter_map(|block| block.split_once('{'))
            .find(|(selectors, _)| {
                selectors
                    .lines()
                    .any(|l| l.trim().trim_end_matches(',') == selector)
            })
            .map_or_else(|| panic!("no rule for {selector}"), |(_, body)| body)
    }

    #[test]
    fn the_sheet_gives_each_circle_its_side() {
        let sheet = include_str!("../../../data/css/style.css");
        for (kind, side, _) in DESIGN {
            for button in ["button.{}", "menubutton.{} > button"] {
                let body = rule(sheet, &button.replace("{}", kind.class()));
                for part in ["min-width", "min-height"] {
                    assert!(
                        body.contains(&format!("{part}: {side}px;")),
                        "{kind:?}: {part} in {body}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_circles_icon_has_the_designs_size() {
        // Within half a pixel: a glyph's box is whole pixels.
        for (kind, _, icon) in DESIGN {
            let shown = f64::from(kind.glyph()) * 18.0 / 24.0;
            assert!((shown - icon).abs() <= 0.5, "{kind:?}: {shown}");
        }
    }

    #[test]
    fn the_pills_have_the_designs_sizes() {
        let sheet = include_str!("../../../data/css/style.css");
        // 36 px high, 18 px at the sides, 96 px wide with them.
        let pill = rule(sheet, "button.text-button");
        for part in ["min-height: 36px;", "padding: 0 18px;", "min-width: 60px;"] {
            assert!(pill.contains(part), "{part} in {pill}");
        }
        let small = rule(sheet, "button.small-pill");
        for part in ["min-height: 28px;", "padding: 0 12px;", "font-size: 12px;"] {
            assert!(small.contains(part), "{part} in {small}");
        }
    }

    #[test]
    fn choices_side_by_side_are_as_high_as_the_buttons_beside_them() {
        // The segments and the track's 3 px above and below them: 36 px
        // beside the pills, 40 on Now Playing's stage.
        let sheet = include_str!("../../../data/css/controls-d.css");
        assert!(rule(sheet, ".segmented").contains("padding: 3px;"));
        assert!(rule(sheet, ".segmented > button.segment").contains("min-height: 30px;"));
        assert!(rule(sheet, "window .tabs-track.np-capsule button.segment").contains("min-height: 34px;"));
    }
}
