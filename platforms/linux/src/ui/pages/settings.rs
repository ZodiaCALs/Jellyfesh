//! Settings, a page in the main window (ADR-0023; docs/ui.md, "Settings"):
//! the large title, the sections as Jellyfesh Web's pill tabs (Appearance ·
//! Playback · Library · Sources · Extensions · About), then the chosen
//! section's groups, each a Mist card with its heading inside. The column is
//! at most `layout.reading` (704 px) wide, lined up with the page's start,
//! and the player bar floats over it as over every page.

use std::cell::RefCell;

use adw::prelude::*;
use gtk::glib;

use crate::logic::motion;
use crate::logic::nav::{SETTINGS_SECTIONS as SECTIONS, settings_section as section_for};
use crate::ui::i18n::tr;
use crate::ui::pages::{follow_title, frame_with_bar, large_title, pill_tabs, scroller, small_title};
use crate::ui::widgets::maxwidth::MaxWidth;
use crate::ui::widgets::motion::MotionBin;
use crate::ui::{about, extensions, prefs, sources_ui, style};

fn section_title(name: &str) -> String {
    match name {
        "appearance" => tr("Appearance"),
        "playback" => tr("Playback"),
        "library" => tr("Library"),
        "downloads" => tr("Downloads"),
        "sources" => tr("Sources"),
        "extensions" => tr("Extensions"),
        _ => tr("About"),
    }
}

/// A section's groups, built when Settings first shows.
fn build_section(name: &str) -> gtk::Widget {
    match name {
        "appearance" => prefs::appearance_page().upcast(),
        "playback" => prefs::playback_page().upcast(),
        "library" => prefs::library_page().upcast(),
        "downloads" => crate::ui::downloads_prefs::page().upcast(),
        "sources" => sources_ui::page().upcast(),
        "extensions" => extensions::page().upcast(),
        _ => about::section().upcast(),
    }
}

struct Shown {
    stack: glib::WeakRef<gtk::Stack>,
    tabs: Vec<(&'static str, glib::WeakRef<gtk::ToggleButton>)>,
    scroll: glib::WeakRef<gtk::ScrolledWindow>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

pub fn page() -> adw::NavigationPage {
    let title = large_title(&tr("Settings"));
    let stack = gtk::Stack::builder()
        .vhomogeneous(false)
        .hhomogeneous(false)
        .build();
    let bin = MotionBin::new(&stack);
    stack.add_css_class("settings-sections");
    for name in SECTIONS {
        stack.add_titled(&build_section(name), Some(name), &section_title(name));
    }
    let labels: Vec<(&'static str, String)> = SECTIONS.iter().map(|n| (*n, section_title(n))).collect();
    let (tabs_row, tabs) = pill_tabs(&labels, &tr("Settings"), true);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.add_css_class("settings-page");
    column.append(&title);
    column.append(&tabs_row);
    column.append(&bin);
    let holder = MaxWidth::new(&column, jf_tokens::layout::READING as i32);
    holder.add_css_class("page-column");
    let scroll = scroller(&holder);
    // While new looks are tried (ADR-0046): Undo and Keep under the header bar.
    let under = MotionBin::new(&scroll);
    let bar = crate::ui::trialbar::bar(&under);
    let (page, header) = frame_with_bar(&tr("Settings"), "settings", &under, Some(bar.upcast_ref()));
    let small = small_title(&header, &tr("Settings"));
    follow_title(&scroll, &title, &small);

    for (name, button) in &tabs {
        let (name, stack, scroll) = (*name, stack.downgrade(), scroll.downgrade());
        button.connect_toggled(move |b| {
            if !b.is_active() {
                return;
            }
            let Some(stack) = stack.upgrade() else { return };
            let before = stack.visible_child_name().unwrap_or_default();
            if before == name {
                return;
            }
            let change = || {
                stack.set_visible_child_name(name);
                if let Some(scroll) = scroll.upgrade() {
                    scroll.vadjustment().set_value(0.0);
                }
            };
            // From the side its tab is on.
            let at = |section: &str| SECTIONS.iter().position(|s| *s == section).unwrap_or(0);
            let side = motion::Side::of(at(&before), at(name));
            match MotionBin::around(&stack) {
                Some(bin) => bin.switch(&before, name, motion::section(style::movement(), side), change),
                None => change(),
            }
        });
    }
    if let Some((_, first)) = tabs.first() {
        first.set_active(true);
    }
    SHOWN.with(|s| {
        *s.borrow_mut() = Some(Shown {
            stack: stack.downgrade(),
            tabs: tabs.iter().map(|(n, b)| (*n, b.downgrade())).collect(),
            scroll: scroll.downgrade(),
        })
    });
    page
}

/// Shows a section of Settings (`logic::nav::settings_section`); `None`
/// keeps the one shown last.
pub fn show(section: Option<&str>) {
    let Some(name) = section.and_then(section_for) else {
        return;
    };
    SHOWN.with(|s| {
        let s = s.borrow();
        let Some(shown) = s.as_ref() else { return };
        if let Some((_, b)) = shown.tabs.iter().find(|(n, _)| *n == name)
            && let Some(b) = b.upgrade()
        {
            b.set_active(true);
        }
        if let Some(stack) = shown.stack.upgrade() {
            stack.set_visible_child_name(name);
        }
        if let Some(scroll) = shown.scroll.upgrade() {
            scroll.vadjustment().set_value(0.0);
        }
    });
}

/// How far the page is scrolled, in px.
pub fn scrolled() -> f64 {
    SHOWN.with(|s| {
        let scroll = s.borrow().as_ref().and_then(|shown| shown.scroll.upgrade());
        scroll.map_or(0.0, |scroll| scroll.vadjustment().value())
    })
}

/// Scrolls the page to `px`, as soon as it is laid out that far.
pub fn scroll_to(px: f64) {
    let Some(scroll) = SHOWN.with(|s| s.borrow().as_ref().and_then(|shown| shown.scroll.upgrade())) else {
        return;
    };
    // A section's rows come over the first frames; what it never reaches is let go.
    let frames = std::cell::Cell::new(0);
    scroll.add_tick_callback(move |scroll, _| {
        let adjustment = scroll.vadjustment();
        adjustment.set_value(px);
        frames.set(frames.get() + 1);
        if (adjustment.value() - px).abs() < 1.0 || frames.get() > 60 {
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}
