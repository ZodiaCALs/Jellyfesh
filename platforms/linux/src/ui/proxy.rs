//! The network's way out (docs/proxy.md): the proxies the desktop has, for the
//! core, and the Proxy group of Settings › Sources.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::{gio, glib};
use jf_core::{Command, ProxyMode, SystemProxies};

use crate::ui::i18n::{tr, trc};
use crate::ui::prefs::{combo, follow_settings, group};
use crate::ui::state::app;

/// The proxies of the desktop's settings, address by address: GIO asks GNOME's
/// or KDE's, runs a script (PAC), and in the Flatpak goes through the portal.
struct Desktop;

impl SystemProxies for Desktop {
    fn proxies_for(&self, url: &str) -> Vec<String> {
        // On the core's own threads, several at once: the resolver is made for it.
        match gio::ProxyResolver::default().lookup(url, gio::Cancellable::NONE) {
            Ok(proxies) => proxies.iter().map(ToString::to_string).collect(),
            Err(e) => {
                tracing::info!("the desktop's proxies cannot be read: {e}");
                Vec::new()
            }
        }
    }
}

/// The desktop's proxies, for `Core::set_system_proxies`.
pub fn desktop() -> Arc<dyn SystemProxies> {
    Arc::new(Desktop)
}

const MODES: [ProxyMode; 3] = [ProxyMode::System, ProxyMode::None, ProxyMode::Custom];

/// Stands in the field for the password the keystore has: how long it is stays
/// unsaid.
const KEPT: &str = "••••••••";

/// Has an entry row hand over its words when the person is done with them: with
/// Return, or as the focus leaves it.
fn when_done(row: &adw::EntryRow, done: impl Fn(String) + 'static) {
    let words = row.downgrade();
    let done = Rc::new(move || {
        if let Some(row) = words.upgrade() {
            done(row.text().to_string());
        }
    });
    let entered = done.clone();
    row.connect_entry_activated(move |_| entered());
    let focus = gtk::EventControllerFocus::new();
    focus.connect_leave(move |_| {
        // The focus is still on its way out.
        let done = done.clone();
        glib::idle_add_local_once(move || done());
    });
    row.add_controller(focus);
}

/// What an empty field shows while it has the focus.
fn placeholder(row: &adw::EntryRow, words: &str) {
    if let Some(text) = row.delegate().and_downcast::<gtk::Text>() {
        text.set_placeholder_text(Some(words));
    }
}

/// Proxy: System, None, or one address, with a name and a password where the
/// proxy wants them.
pub fn proxy_group() -> adw::PreferencesGroup {
    let g = group(
        &tr("Proxy"),
        Some(&tr(
            "How Jellyfesh reaches the internet. Servers on your local network are always reached directly.",
        )),
    );
    let mode = combo(
        &tr("Proxy"),
        None,
        &[tr("System"), trc("proxy", "None"), tr("Custom")],
    );
    let address = adw::EntryRow::builder().title(tr("Address")).build();
    address.set_input_purpose(gtk::InputPurpose::Url);
    placeholder(&address, "http://127.0.0.1:7890");
    let wrong = gtk::Label::builder()
        .label(tr(
            "Not a proxy address. Enter one like http://127.0.0.1:7890 or socks5://127.0.0.1:1080.",
        ))
        .xalign(0.0)
        .wrap(true)
        .build();
    wrong.add_css_class("error-text");
    wrong.add_css_class("row-note");
    let wrong_row = adw::PreferencesRow::builder()
        .activatable(false)
        .focusable(false)
        .child(&wrong)
        .build();
    let name = adw::EntryRow::builder().title(tr("User Name")).build();
    placeholder(&name, &tr("Optional"));
    let password = adw::PasswordEntryRow::builder().title(tr("Password")).build();
    placeholder(password.upcast_ref(), &tr("Optional"));
    g.add(&mode);
    for row in [
        address.upcast_ref::<gtk::Widget>(),
        wrong_row.upcast_ref(),
        name.upcast_ref(),
        password.upcast_ref(),
    ] {
        g.add(row);
    }

    let quiet = Rc::new(Cell::new(false));
    let guard = quiet.clone();
    mode.connect_selected_notify(move |row| {
        let chosen = MODES.get(row.selected() as usize).copied().unwrap_or_default();
        if !guard.get() {
            app().update_settings(|s| s.proxy.mode = chosen);
        }
    });
    // The address is checked while it is typed, and sent when it is done.
    let note = wrong_row.downgrade();
    address.connect_changed(move |row| {
        if let Some(note) = note.upgrade() {
            let text = row.text();
            note.set_visible(!text.trim().is_empty() && !jf_core::proxy_address_ok(&text));
        }
    });
    // A password counts for the address and the name it was entered for: typed
    // before them, it is sent again after them.
    let typed: Rc<RefCell<Option<String>>> = Rc::default();
    let send_password = |password: String| {
        app().send(Command::SetProxyPassword {
            password: password.into(),
        });
    };
    let again = typed.clone();
    when_done(&address, move |text| {
        if text != app().settings.borrow().proxy.address {
            app().update_settings(|s| s.proxy.address = text.clone());
            if let Some(password) = again.borrow().clone() {
                send_password(password);
            }
        }
    });
    let again = typed.clone();
    when_done(&name, move |text| {
        if text != app().settings.borrow().proxy.name {
            app().update_settings(|s| s.proxy.name = text.clone());
            if let Some(password) = again.borrow().clone() {
                send_password(password);
            }
        }
    });
    when_done(password.upcast_ref(), move |text| {
        let kept = app().settings.borrow().proxy.has_password;
        if text == KEPT || (text.is_empty() && !kept) || typed.borrow().as_ref() == Some(&text) {
            return;
        }
        typed.replace((!text.is_empty()).then(|| text.clone()));
        send_password(text);
    });

    let rows = (
        mode.downgrade(),
        address.downgrade(),
        wrong_row.downgrade(),
        name.downgrade(),
        password.downgrade(),
    );
    // What each field was last given.
    let shown: [RefCell<String>; 3] = Default::default();
    follow_settings(&g, quiet, move |s| {
        let (Some(mode), Some(address), Some(wrong), Some(name), Some(password)) = (
            rows.0.upgrade(),
            rows.1.upgrade(),
            rows.2.upgrade(),
            rows.3.upgrade(),
            rows.4.upgrade(),
        ) else {
            return;
        };
        let proxy = &s.proxy;
        mode.set_selected(MODES.iter().position(|m| *m == proxy.mode).unwrap_or(0) as u32);
        let custom = proxy.mode == ProxyMode::Custom;
        for row in [
            address.upcast_ref::<gtk::Widget>(),
            name.upcast_ref(),
            password.upcast_ref(),
        ] {
            row.set_visible(custom);
        }
        // What the core made of them, but never over what is being typed.
        let show = |row: &adw::EntryRow, shown: &RefCell<String>, text: &str| {
            let before = shown.replace(text.to_owned());
            let typing = row.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN) && row.text() != before;
            if row.text() != text && !typing {
                row.set_text(text);
            }
        };
        show(&address, &shown[0], &proxy.address);
        show(&name, &shown[1], &proxy.name);
        let kept = if proxy.has_password { KEPT } else { "" };
        show(password.upcast_ref(), &shown[2], kept);
        let text = address.text();
        wrong.set_visible(custom && !text.trim().is_empty() && !jf_core::proxy_address_ok(&text));
    });
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modes_are_in_the_order_of_their_words() {
        assert_eq!(MODES[0], ProxyMode::default());
        assert_eq!(MODES, [ProxyMode::System, ProxyMode::None, ProxyMode::Custom]);
    }
}
