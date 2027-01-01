//! The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"), Managing Plugins:
//! five short pages, each saying one thing in a sentence or two with the thing
//! itself under it. The controls are the ones of Settings › Sources and
//! Settings › Extensions and do the same; a sign-in or a warning opened here
//! lies over the guide and comes back to it. ← and → turn the pages, Return
//! goes on, and Esc closes it. It opens by itself once (`ui::byitself`), and
//! again from Plugin Guide….

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use jf_core::{Command, PluginBadge, PluginSummary};

use crate::logic::motion;
use crate::logic::pluginguide::{self, Page};
use crate::logic::{plugins, unofficial};
use crate::ui::i18n::{tr, trf};
use crate::ui::pages::sources::badge_text;
use crate::ui::sources_ui::{
    install_from_file, no_sources_row, plugin_picture, preset_row, unofficial_switch,
};
use crate::ui::state::{Change, app};
use crate::ui::style;
use crate::ui::widgets::buttons::small_pill;
use crate::ui::widgets::glyph::Glyph;
use crate::ui::widgets::motion::MotionBin;

/// The dialog's size; a narrow window gives it the window's.
const WIDTH: i32 = 560;
const HEIGHT: i32 = 620;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Plugin Guide…, for the headings of Settings › Sources and Settings ›
/// Extensions.
pub fn button() -> gtk::Button {
    let button = small_pill(&tr("Plugin Guide…"));
    button.connect_clicked(|_| present());
    button
}

/// The guide, over the main window.
pub fn present() {
    if OPEN.replace(true) {
        return;
    }
    let a = app();
    let (installs, before) = {
        let sources = a.sources.borrow();
        let ids: HashSet<String> = sources.plugins.iter().map(|p| p.id.clone()).collect();
        (sources.can_install_plugins, ids)
    };
    let pages = pluginguide::pages(installs);
    let titles: Vec<String> = pages.iter().map(|p| title(*p, installs)).collect();
    let dialog = adw::Dialog::builder()
        .title(tr("Managing Plugins"))
        .content_width(WIDTH)
        .content_height(HEIGHT)
        .width_request(300)
        .height_request(300)
        .build();
    let stack = gtk::Stack::builder().vexpand(true).build();
    let bin = MotionBin::new(&stack);
    let before = Rc::new(before);
    let views: Vec<gtk::Widget> = pages
        .iter()
        .zip(&titles)
        .map(|(page, title)| page_view(*page, title, installs, &before))
        .collect();
    for view in &views {
        stack.add_child(view);
    }
    let foot = Foot::new(pages.len());
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&bin));
    view.add_bottom_bar(&foot.root);
    dialog.set_child(Some(&view));
    foot.follow_width(&dialog);

    // Turning to another page.
    let shown = Rc::new(Cell::new(0));
    let turn = {
        let (stack, foot, shown) = (stack.downgrade(), foot.clone(), shown.clone());
        let views: Vec<_> = views.iter().map(|v| v.downgrade()).collect();
        Rc::new(move |by: isize| {
            let page = pluginguide::turned(shown.get(), by, views.len());
            let before = shown.replace(page);
            if before == page {
                return;
            }
            foot.show(page);
            if let (Some(stack), Some(view)) = (stack.upgrade(), views[page].upgrade()) {
                let side = motion::Side::of(before, page);
                let section = motion::section(style::movement(), side);
                let turn = || stack.set_visible_child(&view);
                match MotionBin::around(&stack) {
                    Some(bin) => bin.switch(&before.to_string(), &page.to_string(), section, turn),
                    None => turn(),
                }
                stack.announce(&titles[page], gtk::AccessibleAnnouncementPriority::Medium);
            }
        })
    };
    let weak = dialog.downgrade();
    let close = move || {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    };
    foot.skip.connect_clicked(glib::clone!(
        #[strong]
        close,
        move |_| close()
    ));
    let back = turn.clone();
    foot.back.connect_clicked(move |_| back(-1));
    let (on, last) = (turn.clone(), pages.len() - 1);
    foot.next.connect_clicked(move |_| {
        if shown.get() == last {
            close();
        } else {
            on(1);
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, held| {
        let by = match key {
            gdk::Key::Left | gdk::Key::KP_Left => -1,
            gdk::Key::Right | gdk::Key::KP_Right => 1,
            _ => return glib::Propagation::Proceed,
        };
        if !(held & gtk::accelerator_get_default_mod_mask()).is_empty() {
            return glib::Propagation::Proceed;
        }
        turn(by);
        glib::Propagation::Stop
    });
    view.add_controller(keys);

    dialog.set_default_widget(Some(&foot.next));
    dialog.set_focus(Some(&foot.next));
    // Closed by Skip, Done, the close button or Escape: it has been seen (the
    // core keeps it so).
    dialog.connect_closed(|_| {
        OPEN.set(false);
        app().update_settings(|s| s.plugin_guide_seen = true);
    });
    let parent = a.window.borrow().upgrade();
    crate::ui::popups::present(&dialog, parent.as_ref());
}

/// Skip, a dot for each page, and Back and Continue, which is Done on the last
/// page.
struct Foot {
    root: gtk::Box,
    buttons: gtk::CenterBox,
    dots: gtk::Box,
    skip: gtk::Button,
    back: gtk::Button,
    next: gtk::Button,
    pages: usize,
}

impl Foot {
    fn new(pages: usize) -> Rc<Foot> {
        let dots = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(8)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .accessible_role(gtk::AccessibleRole::Img)
            .build();
        for _ in 0..pages {
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("guide-dot");
            dots.append(&dot);
        }
        let skip = gtk::Button::with_label(&tr("Skip"));
        let back = gtk::Button::with_label(&tr("Back"));
        let next = gtk::Button::with_label(&tr("Continue"));
        next.add_css_class("suggested-action");
        let ways = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        ways.append(&back);
        ways.append(&next);
        let buttons = gtk::CenterBox::new();
        buttons.set_start_widget(Some(&skip));
        buttons.set_center_widget(Some(&dots));
        buttons.set_end_widget(Some(&ways));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
        root.add_css_class("guide-foot");
        root.append(&buttons);
        let foot = Rc::new(Foot {
            root,
            buttons,
            dots,
            skip,
            back,
            next,
            pages,
        });
        foot.show(0);
        foot
    }

    /// The dots over the buttons where they do not fit between them.
    fn follow_width(self: &Rc<Self>, dialog: &adw::Dialog) {
        let narrow = adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            420.0,
            adw::LengthUnit::Sp,
        );
        let breakpoint = adw::Breakpoint::new(narrow);
        let foot = self.clone();
        breakpoint.connect_apply(move |_| {
            foot.buttons.set_center_widget(None::<&gtk::Widget>);
            foot.root.prepend(&foot.dots);
            foot.root.add_css_class("narrow");
        });
        let foot = self.clone();
        breakpoint.connect_unapply(move |_| {
            foot.root.remove(&foot.dots);
            foot.buttons.set_center_widget(Some(&foot.dots));
            foot.root.remove_css_class("narrow");
        });
        dialog.add_breakpoint(breakpoint);
    }

    fn show(&self, page: usize) {
        let last = page + 1 == self.pages;
        let mut dot = self.dots.first_child();
        for n in 0..self.pages {
            let Some(d) = dot else { break };
            if n == page {
                d.add_css_class("on");
            } else {
                d.remove_css_class("on");
            }
            dot = d.next_sibling();
        }
        self.dots.update_property(&[gtk::accessible::Property::Label(&trf(
            "Page {n} of {total}",
            &[("n", &(page + 1).to_string()), ("total", &self.pages.to_string())],
        ))]);
        self.skip.set_visible(!last);
        self.back.set_visible(page > 0);
        self.next
            .set_label(&if last { tr("Done") } else { tr("Continue") });
    }
}

fn glyph(page: Page, installs: bool) -> &'static str {
    match page {
        Page::WhatPluginsAre => "plugin",
        Page::AddSource => "sources",
        Page::Unofficial => "shield",
        Page::Manage => "switch",
        Page::Install if installs => "file-add",
        Page::Install => "settings",
    }
}

/// A build that installs nothing says on the last page only where all of it
/// is.
fn title(page: Page, installs: bool) -> String {
    match page {
        Page::WhatPluginsAre => tr("What Plugins Are"),
        Page::AddSource => tr("Add a Source"),
        Page::Unofficial => tr("Unofficial Plugins"),
        Page::Manage => tr("Turn On, Update and Uninstall"),
        Page::Install if installs => tr("Install from a File"),
        Page::Install => tr("Managing Plugins"),
    }
}

fn text(page: Page, installs: bool) -> String {
    match page {
        Page::WhatPluginsAre => tr("Jellyfesh plays the music in your folders. Plugins add the rest."),
        Page::AddSource => tr("Choose a service, then sign in. You can add more later in Sources."),
        Page::Unofficial => tr(
            "Some services have no official way in. Unofficial plugins connect without their permission, so they are off until you allow them.",
        ),
        Page::Manage => tr(
            "Turn a plugin off and its sign-in and settings stay. The plugins that come with Jellyfesh update with it.",
        ),
        Page::Install if installs => tr(
            "A plugin is one .jfpkg file. Install only plugins whose maker you trust: Jellyfesh doesn’t check unofficial ones.",
        ),
        Page::Install => where_it_is(),
    }
}

fn where_it_is() -> String {
    tr("You find all of this in Settings › Sources and Settings › Extensions.")
}

/// A page: its icon in a tinted circle, its title and its text, then what it
/// is about. All of it scrolls where the window is too low.
fn page_view(page: Page, title: &str, installs: bool, before: &Rc<HashSet<String>>) -> gtk::Widget {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("guide-page");
    let icon = gtk::CenterBox::new();
    icon.add_css_class("guide-icon");
    icon.set_halign(gtk::Align::Center);
    icon.set_center_widget(Some(&Glyph::new(glyph(page, installs), 28)));
    body.append(&icon);
    let centred = |text: &str, role: gtk::AccessibleRole, class: &str| {
        let label = gtk::Label::builder()
            .label(text)
            .wrap(true)
            .justify(gtk::Justification::Center)
            .accessible_role(role)
            .build();
        label.add_css_class(class);
        label
    };
    body.append(&centred(title, gtk::AccessibleRole::Heading, "guide-title"));
    body.append(&centred(
        &text(page, installs),
        gtk::AccessibleRole::Paragraph,
        "guide-text",
    ));
    match page {
        Page::WhatPluginsAre => {
            let list = list();
            for (glyph, line) in [
                (
                    "sources",
                    tr("**Sources** play music from your own server or a service."),
                ),
                (
                    "plugin",
                    tr("**Extensions** add features, such as AI Lyrics and Customize."),
                ),
            ] {
                let row = adw::ActionRow::builder()
                    .title(pluginguide::markup(&line))
                    .activatable(false)
                    .build();
                let glyph = Glyph::new(glyph, 22);
                glyph.add_css_class("guide-glyph");
                row.add_prefix(&glyph);
                list.append(&row);
            }
            body.append(&list);
            body.append(&note(&tr(
                "A plugin can reach only the addresses it lists, and never your files.",
            )));
        }
        Page::AddSource => body.append(&services()),
        Page::Unofficial => {
            let list = list();
            list.append(&unofficial_switch());
            body.append(&list);
        }
        Page::Manage => {
            body.append(&installed(plugins::sources_first, true));
            body.append(&note(&tr(
                "To remove one, choose Uninstall… under it in Settings.",
            )));
        }
        Page::Install => {
            if installs {
                let list = list();
                let row = adw::ActionRow::builder()
                    .title(".jfpkg")
                    .title_lines(1)
                    .activatable(false)
                    .build();
                let glyph = Glyph::new("plugin", 22);
                glyph.add_css_class("guide-glyph");
                row.add_prefix(&glyph);
                let install = small_pill(&tr("Install from File…"));
                // Its words get shorter before the file's ending does.
                install.set_can_shrink(true);
                install.connect_clicked(|_| install_from_file());
                row.add_suffix(&install);
                list.append(&row);
                body.append(&list);
                // What came while the guide was open is there at once.
                let before = before.clone();
                body.append(&installed(move |all| plugins::new_since(&before, all), false));
                body.append(&note(&where_it_is()));
            }
        }
    }
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&body)
        .build()
        .upcast()
}

fn list() -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list
}

/// A quiet line under a page's list.
fn note(text: &str) -> gtk::Label {
    let note = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
    note.add_css_class("guide-note");
    note
}

/// The services of Add a Source: choosing one opens its sign-in, and one that
/// is signed in says so.
fn services() -> gtk::ListBox {
    let list = list();
    list.update_property(&[gtk::accessible::Property::Label(&tr("Add a Source"))]);
    let fill = {
        let list = list.downgrade();
        move || {
            let Some(list) = list.upgrade() else { return };
            // The row that opened a sign-in gets the focus back in its new self.
            let focused = focused_row(&list);
            list.remove_all();
            let sources = app().sources.borrow().clone();
            for preset in &sources.presets {
                list.append(&preset_row(preset, &sources.plugins));
            }
            if sources.presets.is_empty() {
                list.append(&no_sources_row());
            }
            if let Some(row) = focused.and_then(|n| list.row_at_index(n)) {
                row.grab_focus();
            }
        }
    };
    fill();
    app().listen_for(&list, move |change| {
        if matches!(change, Change::Sources) {
            fill();
        }
    });
    list
}

/// Which of the list's rows has the focus.
fn focused_row(list: &gtk::ListBox) -> Option<i32> {
    let focus = list.root()?.focus()?;
    let row = focus.ancestor(gtk::ListBoxRow::static_type())?;
    row.downcast::<gtk::ListBoxRow>()
        .ok()
        .filter(|row| row.is_ancestor(list))
        .map(|row| row.index())
}

/// The installed plugins that `which` chooses, each with its icon, its name,
/// its badge and Enabled. A list without any says so if `says_none`, and is
/// not shown otherwise.
fn installed(
    which: impl Fn(&[PluginSummary]) -> Vec<PluginSummary> + 'static,
    says_none: bool,
) -> gtk::ListBox {
    let list = list();
    list.update_property(&[gtk::accessible::Property::Label(&tr("Installed"))]);
    let rows: RefCell<Vec<(PluginSummary, adw::SwitchRow)>> = RefCell::default();
    // The switches show what the core has, and only a person's hand sends.
    let quiet = Rc::new(Cell::new(false));
    let show = {
        let list = list.downgrade();
        move || {
            let Some(list) = list.upgrade() else { return };
            let plugins = which(&app().sources.borrow().plugins);
            let same =
                |a: &PluginSummary, b: &PluginSummary| (&a.id, &a.name, &a.icon) == (&b.id, &b.name, &b.icon);
            let kept = rows.borrow().len() == plugins.len()
                && !plugins.is_empty()
                && rows.borrow().iter().zip(&plugins).all(|((a, _), b)| same(a, b));
            if !kept {
                list.remove_all();
                let made = plugins.iter().map(|p| (p.clone(), plugin_row(p, &quiet)));
                *rows.borrow_mut() = made.collect();
                for (_, row) in rows.borrow().iter() {
                    list.append(row);
                }
                if plugins.is_empty() && says_none {
                    list.append(&no_sources_row());
                }
                list.set_visible(says_none || !plugins.is_empty());
            }
            let allowed = app().settings.borrow().allow_community_plugins;
            quiet.set(true);
            for ((_, row), p) in rows.borrow().iter().zip(&plugins) {
                row.set_active(p.enabled);
                row.set_sensitive(unofficial::can_switch(p.badge == PluginBadge::Official, allowed));
            }
            quiet.set(false);
        }
    };
    show();
    app().listen_for(&list, move |change| {
        if matches!(change, Change::Sources | Change::Settings) {
            show();
        }
    });
    list
}

fn plugin_row(plugin: &PluginSummary, quiet: &Rc<Cell<bool>>) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(glib::markup_escape_text(&plugin.name))
        .subtitle(glib::markup_escape_text(&badge_text(plugin)))
        .build();
    row.add_prefix(&plugin_picture(plugin.icon.as_deref(), plugin.kind));
    row.update_property(&[gtk::accessible::Property::Description(&tr("Enabled"))]);
    let (id, quiet) = (plugin.id.clone(), quiet.clone());
    row.connect_active_notify(move |row| {
        if !quiet.get() {
            app().send(Command::SetPluginEnabled {
                id: id.clone(),
                enabled: row.is_active(),
            });
        }
    });
    row
}
