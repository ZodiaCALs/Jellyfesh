//! Settings › Sources (docs/ui.md, "Settings"): Add a Source (the core's
//! presets, also on the Sources page), the installed sources with their
//! badges, enabling, sign-in flows (QR code, browser, fields), settings forms
//! from each plugin's JSON Schema (`ui::fields`), installing from a `.jfpkg`
//! file and uninstalling, and Unofficial Plugins with Allow Unofficial
//! Plugins and its one warning (ADR-0033). Extensions are in Settings ›
//! Extensions.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use jf_core::{
    AuthField, AuthMethod, AuthStep, Command, CommandId, PluginBadge, PluginKind, PluginSummary, SourcePreset,
};

use crate::logic::signin;
use crate::logic::unofficial::{self, Step};
use crate::ui::i18n::{tr, trf};
use crate::ui::pages::sources::{account_text, badge_text};
use crate::ui::state::{Change, app, spawn};
use crate::ui::widgets::buttons::{self, Circle, small_pill};
use crate::ui::widgets::glyph::{self, Glyph};
use crate::ui::widgets::qr::Qr;

pub fn page() -> gtk::Box {
    let p = crate::ui::prefs::section("sources");
    // The services Jellyfesh offers, each while its official plugin is installed.
    let add = adw::PreferencesGroup::builder()
        .title(tr("Add a Source"))
        .visible(false)
        .build();
    p.append(&add);
    let preset_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));

    let installed = crate::ui::prefs::group_with_buttons(&tr("Installed"), &plugin_buttons());
    p.append(&installed);
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));

    let community = adw::PreferencesGroup::builder()
        .title(tr("Unofficial Plugins"))
        .description(tr(
            "Official sources are signed by Jellyfesh. Unofficial plugins use services without their permission and are off unless you allow them.",
        ))
        .build();
    community.add(&unofficial_switch());
    p.append(&community);
    p.append(&crate::ui::proxy::proxy_group());

    let rebuild = {
        let installed = installed.downgrade();
        let add = add.downgrade();
        move || {
            let (Some(installed), Some(add)) = (installed.upgrade(), add.upgrade()) else {
                return;
            };
            for w in rows.borrow_mut().drain(..) {
                installed.remove(&w);
            }
            let sources = app().sources.borrow().clone();
            for w in preset_rows.borrow_mut().drain(..) {
                add.remove(&w);
            }
            add.set_visible(!sources.presets.is_empty());
            for preset in &sources.presets {
                let row = preset_row(preset, &sources.plugins);
                add.add(&row);
                preset_rows.borrow_mut().push(row.upcast());
            }
            let installed_sources: Vec<&PluginSummary> = sources
                .plugins
                .iter()
                .filter(|p| p.kind == PluginKind::Source)
                .collect();
            if installed_sources.is_empty() {
                let row = no_sources_row();
                installed.add(&row);
                rows.borrow_mut().push(row.upcast());
            }
            for plugin in installed_sources {
                let row = plugin_row(plugin, sources.allow_community);
                installed.add(&row);
                rows.borrow_mut().push(row.upcast());
            }
        }
    };
    rebuild();
    app().listen_for(&p, move |c| {
        if matches!(c, Change::Sources | Change::Settings) {
            rebuild();
        }
    });
    p
}

/// What the headings of the installed plugins have, here and in Settings ›
/// Extensions: Plugin Guide…, and Install from File… where the build may
/// install plugins. They go under each other where the line is too narrow.
pub fn plugin_buttons() -> gtk::Widget {
    let buttons = crate::ui::widgets::flow::Flow::new(8);
    buttons.set_valign(gtk::Align::Center);
    buttons.append(&crate::ui::pluginguide::button());
    if app().sources.borrow().can_install_plugins {
        let install = small_pill(&tr("Install from File…"));
        install.connect_clicked(|_| install_from_file());
        buttons.append(&install);
    }
    buttons.upcast()
}

/// Allow Unofficial Plugins, here and in the plugin guide: on shows its one
/// warning first while the core says that it is due.
pub fn unofficial_switch() -> adw::SwitchRow {
    let allow = adw::SwitchRow::builder()
        .title(tr("Allow Unofficial Plugins"))
        .active(app().settings.borrow().allow_community_plugins)
        .build();
    let guard = Rc::new(Cell::new(false));
    let g = guard.clone();
    allow.connect_active_notify(move |row| {
        if g.get() {
            return;
        }
        let due = app().sources.borrow().community_warning;
        match unofficial::step(row.is_active(), due) {
            Step::TurnOff => app().update_settings(|s| s.allow_community_plugins = false),
            Step::Allow => {
                app().send(Command::AllowCommunityPlugins);
            }
            Step::Warn => {
                // On once the warning is accepted; the core's settings turn it on.
                g.set(true);
                row.set_active(false);
                g.set(false);
                spawn(async {
                    if warning().await {
                        app().send(Command::AllowCommunityPlugins);
                    }
                });
            }
        }
    });
    let shown = allow.downgrade();
    app().listen_for(&allow, move |change| {
        if let (Change::Settings, Some(allow)) = (change, shown.upgrade()) {
            guard.set(true);
            allow.set_active(app().settings.borrow().allow_community_plugins);
            guard.set(false);
        }
    });
    allow
}

/// An installed source: its name, badge and sign-in; open, Enabled, the
/// sign-in buttons (or Sign Out), its settings, its version and author, and
/// Uninstall….
fn plugin_row(plugin: &PluginSummary, allow_community: bool) -> adw::ExpanderRow {
    let subtitle = crate::logic::format::dot_join([
        Some(badge_text(plugin).as_str()),
        Some(account_text(plugin).as_str()),
    ]);
    let row = adw::ExpanderRow::builder()
        .title(glib::markup_escape_text(&plugin.name).as_str())
        .subtitle(glib::markup_escape_text(&subtitle).as_str())
        .build();
    let badge = gtk::Label::new(Some(&match plugin.badge {
        PluginBadge::Official => tr("Official"),
        PluginBadge::Community => tr("Community"),
    }));
    badge.add_css_class("badge");
    badge.add_css_class(match plugin.badge {
        PluginBadge::Official => "official",
        PluginBadge::Community => "community",
    });
    badge.set_valign(gtk::Align::Center);
    row.add_suffix(&badge);

    // A newer version in Jellyfesh's Community Plugins (ADR-0029 §5).
    if let Some(notice) = crate::ui::pages::sources::update_notice(plugin) {
        let row_box = gtk::ListBoxRow::builder()
            .child(&notice)
            .activatable(false)
            .selectable(false)
            .build();
        row.add_row(&row_box);
    }
    // An unofficial plugin's switch works while Allow Unofficial Plugins is
    // on, and asks nothing (ADR-0033).
    let enabled = adw::SwitchRow::builder()
        .title(tr("Enabled"))
        .active(plugin.enabled)
        .sensitive(unofficial::can_switch(
            plugin.badge == PluginBadge::Official,
            allow_community,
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

    // Accounts (ADR-0029 §1): each one, the active one checked (choosing
    // another switches to it), with Sign Out; and Add Account….
    if !plugin.accounts.is_empty() {
        for account in &plugin.accounts {
            row.add_row(&account_row(plugin, account));
        }
        row.add_row(&add_account_row(plugin));
    }
    // Account.
    let account = adw::ActionRow::builder()
        .title(tr("Account"))
        .subtitle(if account_text(plugin).is_empty() {
            tr("No sign-in needed")
        } else {
            account_text(plugin)
        })
        .visible(plugin.accounts.is_empty())
        .build();
    if plugin.account.is_some() {
        let out = gtk::Button::with_label(&tr("Sign Out"));
        out.set_valign(gtk::Align::Center);
        let id = plugin.id.clone();
        out.connect_clicked(move |_| {
            app().send(Command::Logout { plugin: id.clone() });
        });
        account.add_suffix(&out);
    } else {
        // One under the other where a phone's line is too narrow for them.
        let methods = crate::ui::widgets::flow::Flow::new(6);
        methods.set_valign(gtk::Align::Center);
        for method in &plugin.auth_methods {
            let b = gtk::Button::with_label(&method_label(*method));
            let (id, name, method) = (plugin.id.clone(), plugin.name.clone(), *method);
            b.connect_clicked(move |b| {
                let start = Command::BeginLogin {
                    plugin: id.clone(),
                    method,
                };
                sign_in(b, &id, &name, start);
            });
            methods.append(&b);
        }
        methods.set_visible(!plugin.auth_methods.is_empty());
        account.add_suffix(&methods);
    }
    // Its buttons go under "Not signed in" when the row is narrow.
    crate::ui::prefs::wrap_row(&account);
    row.add_row(&account);

    // Settings from the schema, under their headings, in the app's language
    // when the plugin has words for it (then they come from the core and go
    // in before Version and Uninstall…).
    let tail: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let fill = {
        let (row, tail, plugin) = (row.downgrade(), tail.clone(), plugin.clone());
        move |schema: &str| {
            let Some(row) = row.upgrade() else { return };
            for w in tail.borrow().iter() {
                row.remove(w);
            }
            for (group, rows) in crate::ui::fields::grouped_rows(&plugin, schema) {
                if let Some(g) = group {
                    row.add_row(&crate::ui::fields::heading_row(&g));
                }
                for r in rows {
                    row.add_row(&r);
                }
            }
            for w in tail.borrow().iter() {
                row.add_row(w);
            }
        }
    };

    // "Version 1.2.0 · Author", then Uninstall…, which asks first.
    let version = trf("Version {version}", &[("version", &plugin.version)]);
    let about = crate::logic::format::dot_join([Some(version.as_str()), Some(plugin.author.as_str())]);
    let about_row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&about).as_str())
        .build();
    about_row.add_css_class("dim-label");
    row.add_row(&about_row);
    let remove = adw::ActionRow::builder().title(tr("Uninstall…")).build();
    let b = gtk::Button::with_label(&tr("Uninstall…"));
    b.add_css_class("destructive-action");
    b.set_valign(gtk::Align::Center);
    let (id, name) = (plugin.id.clone(), plugin.name.clone());
    b.connect_clicked(move |b| {
        let (b, id, name) = (b.clone(), id.clone(), name.clone());
        spawn(async move {
            if confirm_uninstall(&b, &name).await {
                app().send(Command::UninstallPlugin { id });
            }
        });
    });
    remove.add_suffix(&b);
    remove.set_activatable_widget(Some(&b));
    row.add_row(&remove);
    tail.borrow_mut()
        .extend([about_row.upcast::<gtk::Widget>(), remove.upcast()]);
    if crate::ui::fields::schema_language().is_none() {
        fill(&plugin.settings_schema_json);
    } else {
        let shown = plugin.clone();
        spawn(async move {
            let schema = crate::ui::fields::schema_text(&shown).await;
            fill(&schema);
        });
    }
    row
}

/// "Uninstall Name?"; true when the person chose Uninstall.
/// One of a source's accounts: its name (the core's id is never shown),
/// checked while it is the active one; choosing another switches to it.
/// Sign Out signs out of that account.
fn account_row(plugin: &PluginSummary, account: &jf_core::SourceAccount) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&account.name).as_str())
        .activatable(!account.active)
        .build();
    let check = Glyph::new("check", 16);
    check.set_opacity(if account.active { 1.0 } else { 0.0 });
    check.add_css_class("account-check");
    row.add_prefix(&check);
    if account.active {
        row.update_state(&[gtk::accessible::State::Checked(gtk::AccessibleTristate::True)]);
    }
    let (id, which) = (plugin.id.clone(), account.id.clone());
    row.connect_activated(move |_| {
        app().send(Command::SwitchAccount {
            plugin: id.clone(),
            account: which.clone(),
        });
    });
    let out = gtk::Button::with_label(&tr("Sign Out"));
    out.set_valign(gtk::Align::Center);
    out.update_property(&[gtk::accessible::Property::Label(&trf(
        "Sign Out of {account}",
        &[("account", &account.name)],
    ))]);
    let (id, which) = (plugin.id.clone(), account.id.clone());
    out.connect_clicked(move |_| {
        app().send(Command::SignOutAccount {
            plugin: id.clone(),
            account: which.clone(),
        });
    });
    row.add_suffix(&out);
    row
}

/// A source page's Accounts button (docs/ui.md, v0.0.10), the web's round
/// one with a person in it: every account, the active one checked (choosing
/// another switches to it); Add Account…, the source's sign-in steps; and
/// Sign Out for the active account, after which the next one is active.
/// `None` for a source without a sign-in.
pub fn accounts_button(plugin: &PluginSummary) -> Option<gtk::MenuButton> {
    if plugin.auth_methods.is_empty() && plugin.accounts.is_empty() {
        return None;
    }
    let button = buttons::icon_menu(Circle::Page, "artist", &tr("Accounts"));
    button.add_css_class("raised");
    let popover = gtk::Popover::new();
    popover.add_css_class("accounts-popover");
    crate::ui::popups::grows(&popover);
    button.set_popover(Some(&popover));
    fill_accounts(&popover, plugin);
    Some(button)
}

/// Fills the Accounts button's popover for the source as it stands now.
pub fn fill_accounts(popover: &gtk::Popover, plugin: &PluginSummary) {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    list.add_css_class("accounts-list");
    let item = |child: &gtk::Widget| buttons::menu_row(child);
    for account in &plugin.accounts {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check = Glyph::new("check", 16);
        check.set_opacity(if account.active { 1.0 } else { 0.0 });
        line.append(&check);
        let name = gtk::Label::builder()
            .label(&account.name)
            .xalign(0.0)
            .hexpand(true)
            .build();
        line.append(&name);
        let b = item(line.upcast_ref());
        if account.active {
            b.update_state(&[gtk::accessible::State::Checked(gtk::AccessibleTristate::True)]);
        }
        let (id, which, active) = (plugin.id.clone(), account.id.clone(), account.active);
        b.connect_clicked(glib::clone!(
            #[weak]
            popover,
            move |_| {
                popover.popdown();
                if !active {
                    app().send(Command::SwitchAccount {
                        plugin: id.clone(),
                        account: which.clone(),
                    });
                }
            }
        ));
        list.append(&b);
    }
    if !plugin.accounts.is_empty() {
        list.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    }
    let several = plugin.auth_methods.len() > 1;
    for method in &plugin.auth_methods {
        let text = if several {
            method_label(*method)
        } else {
            tr("Add Account…")
        };
        let b = item(
            gtk::Label::builder()
                .label(&text)
                .xalign(0.0)
                .build()
                .upcast_ref(),
        );
        let (id, name, method) = (plugin.id.clone(), plugin.name.clone(), *method);
        b.connect_clicked(glib::clone!(
            #[weak]
            popover,
            move |_| {
                popover.popdown();
                let start = Command::AddAccount {
                    plugin: id.clone(),
                    method,
                };
                if let Some(parent) = popover.parent() {
                    sign_in(&parent, &id, &name, start);
                }
            }
        ));
        list.append(&b);
    }
    if let Some(active) = plugin.accounts.iter().find(|a| a.active) {
        let b = item(
            gtk::Label::builder()
                .label(tr("Sign Out"))
                .xalign(0.0)
                .build()
                .upcast_ref(),
        );
        let (id, which) = (plugin.id.clone(), active.id.clone());
        b.connect_clicked(glib::clone!(
            #[weak]
            popover,
            move |_| {
                popover.popdown();
                app().send(Command::SignOutAccount {
                    plugin: id.clone(),
                    account: which.clone(),
                });
            }
        ));
        list.append(&b);
    }
    popover.set_child(Some(&list));
}

/// Add Account…: the source's sign-in steps, after which the new account
/// is the active one. With several ways to sign in, one button each.
fn add_account_row(plugin: &PluginSummary) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(tr("Add Account…")).build();
    let methods = plugin.auth_methods.clone();
    if let [method] = methods.as_slice() {
        row.set_activatable(true);
        let (id, name, method) = (plugin.id.clone(), plugin.name.clone(), *method);
        row.connect_activated(move |r| {
            sign_in(
                r,
                &id,
                &name,
                Command::AddAccount {
                    plugin: id.clone(),
                    method,
                },
            );
        });
        return row;
    }
    for method in methods {
        let b = gtk::Button::with_label(&method_label(method));
        b.set_valign(gtk::Align::Center);
        let (id, name) = (plugin.id.clone(), plugin.name.clone());
        b.connect_clicked(move |b| {
            sign_in(
                b,
                &id,
                &name,
                Command::AddAccount {
                    plugin: id.clone(),
                    method,
                },
            );
        });
        row.add_suffix(&b);
    }
    // The buttons go under the title when the row is narrow.
    crate::ui::prefs::wrap_row(&row);
    row
}

pub(crate) async fn confirm_uninstall(from: &gtk::Button, name: &str) -> bool {
    let dialog = adw::AlertDialog::new(
        Some(&trf("Uninstall {name}?", &[("name", name)])),
        Some(&tr("Its settings and sign-in are removed.")),
    );
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("uninstall", &tr("Uninstall"));
    dialog.set_response_appearance("uninstall", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    crate::ui::popups::ask(&dialog, Some(from)).await == "uninstall"
}

/// The label of the button that signs in with `method`.
pub(crate) fn method_label(method: AuthMethod) -> String {
    match method {
        AuthMethod::Qr => tr("Sign In with QR Code"),
        AuthMethod::Oauth => tr("Sign In in Browser"),
        AuthMethod::CookieImport => tr("Paste Cookies"),
        AuthMethod::PasswordExchange => tr("Sign In"),
        AuthMethod::ApiKey => tr("Enter API Key"),
    }
}

/// What a service in Add a Source is, for the line under its name.
fn preset_description(preset: &SourcePreset) -> String {
    if let Some(account) = &preset.account {
        return trf("Signed in as {account}", &[("account", account)]);
    }
    match preset.id.as_str() {
        "jellyfin" => tr("Your Jellyfin server"),
        "navidrome" => tr("Your Navidrome server"),
        "subsonic" => tr("Airsonic, Gonic and other Subsonic servers"),
        "qqmusic" => tr("Your QQ Music account"),
        "spotify" => tr("Your Spotify devices"),
        "netease" => tr("Your NetEase Cloud Music account"),
        _ => String::new(),
    }
}

/// A plugin's icon beside its name; without one a glyph, as wide.
pub fn plugin_picture(icon: Option<&std::path::Path>, kind: PluginKind) -> gtk::Widget {
    match icon {
        Some(path) => {
            let image = gtk::Image::from_file(path);
            image.set_pixel_size(32);
            image.upcast()
        }
        None => {
            let glyph = Glyph::new(
                match kind {
                    PluginKind::Source => "sources",
                    PluginKind::Extension => "plugin",
                },
                24,
            );
            glyph.set_margin_start(4);
            glyph.set_margin_end(4);
            glyph.upcast()
        }
    }
}

/// "No Sources Installed", where the installed sources are listed.
pub fn no_sources_row() -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(tr("No Sources Installed"))
        .subtitle(tr("Install a source plugin from a .jfpkg file."))
        .build()
}

/// A service in Add a Source (Settings › Sources, the Sources page and the
/// plugin guide); activating it asks for the server's address and how to sign in. Its
/// picture is the icon of the plugin that connects to it, from `plugins`.
pub fn preset_row(preset: &SourcePreset, plugins: &[PluginSummary]) -> adw::ActionRow {
    let icon = plugins
        .iter()
        .find(|p| p.id == preset.plugin)
        .and_then(|p| p.icon.as_deref());
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&preset.name).as_str())
        .subtitle(glib::markup_escape_text(&preset_description(preset)).as_str())
        .activatable(true)
        .build();
    row.add_prefix(&plugin_picture(icon, PluginKind::Source));
    row.add_suffix(&glyph::forward());
    let preset = preset.clone();
    row.connect_activated(move |row| connect_dialog(row, &preset));
    row
}

/// "Connect to …": the server's address (for self-hosted servers, with the
/// core's example as its placeholder) and one button per way to sign in. A
/// button closes it and starts the sign-in, whose steps the sign-in dialog
/// shows.
fn connect_dialog(from: &adw::ActionRow, preset: &SourcePreset) {
    let dialog = adw::Dialog::builder()
        .title(trf("Connect to {name}", &[("name", &preset.name)]))
        .content_width(420)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    body.add_css_class("sign-in");
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&body));
    dialog.set_child(Some(&view));

    let address = gtk::Entry::builder()
        .input_purpose(gtk::InputPurpose::Url)
        .input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::LOWERCASE)
        .text(preset.address.as_deref().unwrap_or_default())
        .build();
    if let Some(example) = &preset.address_example {
        address.set_placeholder_text(Some(example));
    }
    if preset.needs_address {
        body.append(&field_block(
            &tr("Server Address"),
            true,
            None,
            &address,
            &address,
        ));
    }
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let mut all = Vec::new();
    for method in &preset.auth_methods {
        let b = gtk::Button::with_label(&method_label(*method));
        if *method == AuthMethod::PasswordExchange {
            b.add_css_class("suggested-action");
        }
        let (dialog_weak, entry, preset, method, from) = (
            dialog.downgrade(),
            address.downgrade(),
            preset.clone(),
            *method,
            from.downgrade(),
        );
        b.connect_clicked(move |_| {
            let typed = entry
                .upgrade()
                .map(|e| e.text().trim().to_owned())
                .unwrap_or_default();
            if let Some(dialog) = dialog_weak.upgrade() {
                dialog.close();
            }
            // A change of the sources makes the list anew, and this row is gone:
            // the sign-in opens over the window all the same.
            let from = from.upgrade().filter(|row| row.root().is_some());
            let from = from.map(|row| row.upcast::<gtk::Widget>());
            let window = || app().window.borrow().upgrade().map(|w| w.upcast());
            let Some(from) = from.or_else(window) else { return };
            let start = Command::ConnectSource {
                preset: preset.id.clone(),
                address: preset.needs_address.then_some(typed),
                method,
            };
            sign_in(&from, &preset.plugin, &preset.name, start);
        });
        buttons.append(&b);
        all.push(b);
    }
    body.append(&buttons);
    if preset.needs_address {
        // Enter in the address field chooses the first way to sign in.
        if let Some(first) = all.first() {
            dialog.set_default_widget(Some(first));
            address.set_activates_default(true);
        }
        let ready = move |entry: &gtk::Entry| {
            let filled = !entry.text().trim().is_empty();
            for b in &all {
                b.set_sensitive(filled);
            }
        };
        ready(&address);
        address.connect_changed(ready);
        dialog.set_focus(Some(&address));
    }
    crate::ui::popups::present(&dialog, Some(from));
}

/// A sign-in field as the source describes it: its label (with "Optional"
/// when it may stay empty), the input (`shown`, whose focusable part is
/// `input`), and its help under the input.
fn field_block(
    label: &str,
    required: bool,
    help: Option<&str>,
    shown: &impl IsA<gtk::Widget>,
    input: &impl IsA<gtk::Widget>,
) -> gtk::Box {
    let block = gtk::Box::new(gtk::Orientation::Vertical, 6);
    block.add_css_class("sign-in-field");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::builder()
        .label(label)
        .xalign(0.0)
        .wrap(true)
        .hexpand(true)
        .build();
    title.add_css_class("heading");
    head.append(&title);
    if !required {
        let optional = gtk::Label::new(Some(&tr("Optional")));
        optional.add_css_class("caption");
        optional.add_css_class("dim-label");
        optional.set_valign(gtk::Align::Baseline);
        head.append(&optional);
    }
    block.append(&head);
    block.append(shown);
    let input = input.as_ref();
    input.update_relation(&[gtk::accessible::Relation::LabelledBy(&[title.upcast_ref()])]);
    if let Some(help) = help.filter(|h| !h.trim().is_empty()) {
        let note = gtk::Label::builder().label(help).xalign(0.0).wrap(true).build();
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        block.append(&note);
        input.update_relation(&[gtk::accessible::Relation::DescribedBy(&[note.upcast_ref()])]);
    }
    if required {
        input.update_property(&[gtk::accessible::Property::Required(true)]);
    }
    block
}

/// Where a sign-in field's answer is typed.
#[derive(Clone)]
enum Answer {
    Line(gtk::Editable),
    Lines(gtk::TextBuffer),
}

impl Answer {
    fn text(&self) -> String {
        match self {
            Answer::Line(e) => e.text().to_string(),
            Answer::Lines(b) => b.text(&b.start_iter(), &b.end_iter(), false).to_string(),
        }
    }

    fn connect_changed(&self, f: impl Fn() + 'static) {
        match self {
            Answer::Line(e) => {
                e.connect_changed(move |_| f());
            }
            Answer::Lines(b) => {
                b.connect_changed(move |_| f());
            }
        }
    }
}

/// The input for a field (docs/core-api.md, "Signing in"): masked for
/// secrets, several lines for a pasted cookie header, otherwise one line
/// with the keyboard its kind asks for, and the plugin's placeholder. Gives
/// what to show, the part that takes the focus, and where the answer is.
fn field_input(field: &AuthField) -> (gtk::Widget, gtk::Widget, Answer) {
    let placeholder = field.placeholder.as_deref().unwrap_or_default();
    match signin::input_for(field) {
        signin::Input::Secret => {
            let e = gtk::PasswordEntry::builder()
                .show_peek_icon(true)
                .activates_default(true)
                .placeholder_text(placeholder)
                .build();
            (e.clone().upcast(), e.clone().upcast(), Answer::Line(e.upcast()))
        }
        signin::Input::Line(purpose) => {
            let e = gtk::Entry::builder()
                .activates_default(true)
                .placeholder_text(placeholder)
                .input_purpose(match purpose {
                    signin::Purpose::Text => gtk::InputPurpose::FreeForm,
                    signin::Purpose::Email => gtk::InputPurpose::Email,
                    signin::Purpose::Url => gtk::InputPurpose::Url,
                    signin::Purpose::Digits => gtk::InputPurpose::Digits,
                })
                .input_hints(gtk::InputHints::NO_SPELLCHECK)
                .build();
            (e.clone().upcast(), e.clone().upcast(), Answer::Line(e.upcast()))
        }
        signin::Input::Lines => {
            let text = gtk::TextView::builder()
                .wrap_mode(gtk::WrapMode::Char)
                .monospace(true)
                .accepts_tab(false)
                .input_hints(gtk::InputHints::NO_SPELLCHECK)
                .top_margin(8)
                .bottom_margin(8)
                .left_margin(10)
                .right_margin(10)
                .build();
            let buffer = text.buffer();
            // A text view has no placeholder: a quiet line over it while it
            // is empty.
            let hint = gtk::Label::builder()
                .label(placeholder)
                .xalign(0.0)
                .yalign(0.0)
                .wrap(true)
                .can_target(false)
                .margin_top(8)
                .margin_start(10)
                .margin_end(10)
                .build();
            hint.add_css_class("dim-label");
            hint.set_visible(!placeholder.is_empty());
            let h = hint.downgrade();
            let empty_placeholder = placeholder.is_empty();
            buffer.connect_changed(move |b| {
                if let Some(h) = h.upgrade() {
                    h.set_visible(!empty_placeholder && b.char_count() == 0);
                }
            });
            let scroll = gtk::ScrolledWindow::builder()
                .child(&text)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .min_content_height(96)
                .max_content_height(200)
                .propagate_natural_height(true)
                .build();
            let overlay = gtk::Overlay::new();
            overlay.set_child(Some(&scroll));
            overlay.add_overlay(&hint);
            let frame = gtk::Frame::builder().child(&overlay).build();
            frame.add_css_class("view");
            if !placeholder.is_empty() {
                text.update_property(&[gtk::accessible::Property::Placeholder(placeholder)]);
            }
            (frame.upcast(), text.upcast(), Answer::Lines(buffer))
        }
    }
}

pub(crate) fn install_from_file() {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&tr("Jellyfesh Plugins")));
    filter.add_suffix("jfpkg");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title(tr("Install Plugin"))
        .filters(&filters)
        .modal(true)
        .build();
    let parent = app().window.borrow().upgrade();
    dialog.open(parent.as_ref(), gtk::gio::Cancellable::NONE, |result| {
        if let Ok(file) = result
            && let Some(path) = file.path()
        {
            app().send(Command::InstallPlugin { path });
        }
    });
}

/// Allow Unofficial Plugins' one warning (ADR-0033, docs/ui.md "Steps that
/// ask first"); true when accepted.
async fn warning() -> bool {
    let body = [
        tr("This turns on every unofficial plugin, those that come with Jellyfesh and any you install from a file."),
        format!(
            "• {}",
            tr("They may break the terms of the service they connect to.")
        ),
        format!("• {}", tr("They may stop working at any time.")),
        format!("• {}", tr("Use them for personal use only.")),
        format!(
            "• {}",
            tr("Downloading from them breaks the service’s terms. Download only songs your account can already play, and keep them for yourself.")
        ),
        format!(
            "• {}",
            tr("Plugins you install from files are not made or checked by Jellyfesh.")
        ),
    ]
    .join("\n");
    let dialog = adw::AlertDialog::new(Some(&tr("Allow Unofficial Plugins?")), Some(&body));
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("allow", &tr("I Understand, Allow"));
    dialog.set_response_appearance("allow", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let parent = app().window.borrow().upgrade();
    crate::ui::popups::ask(&dialog, parent.as_ref()).await == "allow"
}

/// A sign-in flow in its dialog: the core drives the steps, the dialog
/// draws each one as the source describes it.
struct Flow {
    plugin: String,
    /// The source's name, for the sentences.
    name: String,
    /// `BeginLogin`, `AddAccount` or `ConnectSource`.
    start: Command,
    /// The flow's number: the id `start` was sent with, which the core
    /// numbers the flow with (`signin::is_step_of`).
    id: Cell<Option<u64>>,
    /// Signed in, or failed: closing the dialog cancels nothing.
    over: Cell<bool>,
    /// The commands that start or answer the flow (`start`, `SubmitLogin`):
    /// when one fails, the dialog says so instead of waiting for steps that
    /// never come.
    commands: RefCell<Vec<CommandId>>,
    dialog: glib::WeakRef<adw::Dialog>,
    body: glib::WeakRef<gtk::Box>,
}

impl Flow {
    /// Starts: a spinner until the first step arrives.
    fn begin(&self) {
        if let Some(body) = self.body.upgrade() {
            clear(&body);
            body.append(&spinner());
        }
        let id = app().send_quiet(self.start.clone());
        self.id.set(Some(id.0));
        self.commands.borrow_mut().push(id);
    }
}

fn clear(body: &gtk::Box) {
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
}

fn spinner() -> gtk::Spinner {
    gtk::Spinner::builder()
        .spinning(true)
        .halign(gtk::Align::Center)
        .width_request(32)
        .height_request(32)
        .build()
}

/// A sign-in flow: sends `start` (`BeginLogin` or `ConnectSource`) for
/// `plugin` and shows the steps that follow (docs/core-api.md, "Signing
/// in"), as in every app.
pub(crate) fn sign_in(from: &impl IsA<gtk::Widget>, plugin: &str, name: &str, start: Command) {
    let dialog = adw::Dialog::builder()
        .title(trf("Sign In to {name}", &[("name", name)]))
        .content_width(420)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 16);
    body.add_css_class("sign-in");
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&body));
    dialog.set_child(Some(&view));
    let flow = Rc::new(Flow {
        plugin: plugin.to_owned(),
        name: name.to_owned(),
        start,
        id: Cell::new(None),
        over: Cell::new(false),
        commands: RefCell::new(Vec::new()),
        dialog: dialog.downgrade(),
        body: body.downgrade(),
    });
    let weak = Rc::downgrade(&flow);
    app().listen_for(&dialog, move |c| {
        let Some(flow) = weak.upgrade() else {
            return;
        };
        match c {
            Change::Auth(update) => {
                if !signin::is_step_of(update, &flow.plugin, flow.id.get()) {
                    return;
                }
                render_step(&flow, &update.step, update.flow);
            }
            // Starting or answering the flow failed (it may already be over
            // in the core): the dialog says why.
            Change::Failed(id, error) if !flow.over.get() && flow.commands.borrow().contains(id) => {
                let failed = AuthStep::Failed {
                    message: (*error).to_owned(),
                };
                render_step(&flow, &failed, flow.id.get().unwrap_or_default());
            }
            _ => {}
        }
    });
    let f = flow.clone();
    dialog.connect_closed(move |_| {
        if let Some(cancel) = signin::cancel_on_close(&f.plugin, f.id.get(), f.over.get()) {
            app().send(cancel);
        }
    });
    flow.begin();
    crate::ui::popups::present(&dialog, Some(from));
}

/// A centred sentence.
fn sentence(t: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(t));
    l.set_wrap(true);
    l.set_justify(gtk::Justification::Center);
    l
}

fn render_step(flow: &Rc<Flow>, step: &AuthStep, id: u64) {
    let Some(body) = flow.body.upgrade() else { return };
    clear(&body);
    match step {
        AuthStep::ShowQr { data, hint, .. } => {
            let qr = Qr::new(data);
            qr.update_property(&[gtk::accessible::Property::Label(&tr("Sign-in QR code"))]);
            body.append(&qr);
            // The source's own words when it gives them.
            let words = hint.clone().filter(|h| !h.trim().is_empty()).unwrap_or_else(|| {
                trf(
                    "Scan the code with the {name} app on your phone.",
                    &[("name", &flow.name)],
                )
            });
            body.append(&sentence(&words));
        }
        AuthStep::ShowCode { code, hint, .. } => {
            // Large, to type on another device (Jellyfin's Quick Connect).
            let code_label = gtk::Label::new(Some(code));
            code_label.add_css_class("title-1");
            code_label.add_css_class("sign-in-code");
            code_label.set_selectable(true);
            let spelled: String = code
                .chars()
                .filter(|c| !c.is_whitespace())
                .map(String::from)
                .collect::<Vec<_>>()
                .join(" ");
            code_label.update_property(&[gtk::accessible::Property::Label(&trf(
                "Code {code}",
                &[("code", &spelled)],
            ))]);
            body.append(&code_label);
            body.append(&sentence(hint));
            // The page where the code goes, for a phone (plugin API 1.5,
            // ADR-0036), with the words every app shows with it.
            if let Some(page) = signin::code_qr(step) {
                let qr = Qr::new(page);
                qr.add_css_class("code-qr");
                qr.update_property(&[gtk::accessible::Property::Label(&tr("Sign-in QR code"))]);
                body.append(&qr);
                body.append(&sentence(&trf(
                    "Scan with your phone, sign in to {name} there, then approve.",
                    &[("name", &flow.name)],
                )));
                body.append(&sentence(&trf(
                    "Your phone must reach {name} at the same address as this device.",
                    &[("name", &flow.name)],
                )));
            }
            let waiting = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            waiting.set_halign(gtk::Align::Center);
            let small = gtk::Spinner::builder().spinning(true).build();
            waiting.append(&small);
            let note = gtk::Label::new(Some(&tr("Waiting for approval…")));
            note.add_css_class("dim-label");
            waiting.append(&note);
            body.append(&waiting);
        }
        AuthStep::OpenUrl { url } => {
            let launch = {
                let url = url.clone();
                let dialog = flow.dialog.clone();
                move || {
                    let parent = dialog
                        .upgrade()
                        .and_then(|d| d.root())
                        .and_downcast::<gtk::Window>();
                    crate::ui::actions::launch(&url, parent.as_ref(), |_| {});
                }
            };
            launch();
            body.append(&sentence(&tr(
                "Continue in your browser. Come back here when you are done.",
            )));
            let again = gtk::Button::with_label(&tr("Open Browser Again"));
            again.set_halign(gtk::Align::Center);
            again.connect_clicked(move |_| launch());
            body.append(&again);
        }
        AuthStep::AskFields { fields } => ask_fields(flow, &body, fields, id),
        AuthStep::Waiting { message } => {
            body.append(&spinner());
            body.append(&sentence(message));
        }
        AuthStep::Done { account } => {
            flow.over.set(true);
            body.append(&sentence(&trf(
                "Signed in as {account}.",
                &[("account", account)],
            )));
            let close = gtk::Button::with_label(&tr("Done"));
            close.add_css_class("suggested-action");
            close.set_halign(gtk::Align::Center);
            let dialog = flow.dialog.clone();
            close.connect_clicked(move |_| {
                if let Some(d) = dialog.upgrade() {
                    d.close();
                }
            });
            body.append(&close);
            if let Some(d) = flow.dialog.upgrade() {
                d.set_default_widget(Some(&close));
            }
        }
        AuthStep::Failed { message } => {
            // The plugin's message alone, as in every app.
            flow.over.set(true);
            let l = sentence(message);
            l.add_css_class("error-text");
            body.append(&l);
        }
    }
}

/// The fields a source asks for, each with its label, input, placeholder
/// and help, then Sign In, which waits for the required ones.
fn ask_fields(flow: &Rc<Flow>, body: &gtk::Box, fields: &[AuthField], id: u64) {
    let form = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let mut answers: Vec<(AuthField, Answer)> = Vec::new();
    let mut first: Option<gtk::Widget> = None;
    for field in fields {
        let (shown, input, answer) = field_input(field);
        form.append(&field_block(
            &field.label,
            field.required,
            field.help.as_deref(),
            &shown,
            &input,
        ));
        first.get_or_insert(input);
        answers.push((field.clone(), answer));
    }
    body.append(&form);
    let submit = gtk::Button::with_label(&tr("Sign In"));
    submit.add_css_class("suggested-action");
    submit.set_halign(gtk::Align::Center);
    body.append(&submit);
    let answers = Rc::new(answers);
    let check = {
        let (answers, submit) = (answers.clone(), submit.downgrade());
        move || {
            let texts: Vec<String> = answers.iter().map(|(_, a)| a.text()).collect();
            let ready = signin::ready(answers.iter().zip(&texts).map(|((f, _), t)| (f, t.as_str())));
            if let Some(b) = submit.upgrade() {
                b.set_sensitive(ready);
            }
        }
    };
    let check = Rc::new(check);
    for (_, answer) in answers.iter() {
        let c = check.clone();
        answer.connect_changed(move || c());
    }
    check();
    let plugin = flow.plugin.clone();
    let sent = Rc::downgrade(flow);
    submit.connect_clicked(move |b| {
        let fields = answers.iter().map(|(f, a)| (f.name.clone(), a.text())).collect();
        // Until the next step arrives.
        b.set_sensitive(false);
        b.set_label(&tr("Signing in…"));
        let command = app().send_quiet(Command::SubmitLogin {
            plugin: plugin.clone(),
            flow: id,
            fields,
        });
        if let Some(flow) = sent.upgrade() {
            flow.commands.borrow_mut().push(command);
        }
    });
    if let Some(d) = flow.dialog.upgrade() {
        d.set_default_widget(Some(&submit));
        if let Some(first) = &first {
            d.set_focus(Some(first));
        }
    }
}
