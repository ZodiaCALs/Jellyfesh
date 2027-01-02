//! The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): it opens once,
//! at the first launch while the core's `Settings::welcome_seen` is off, and
//! again from Settings › About › Welcome Guide…. Whether it has been seen is
//! the core's setting; this decides what the guide says for this build:
//! where the app is installed, how Jellyfesh Pro is unlocked here, and what
//! entering a code sends.

use std::path::{Path, PathBuf};

use jf_core::{ProSnapshot, Settings};

/// Whether the guide opens at launch: until the person has closed it once.
pub fn due(settings: &Settings) -> bool {
    !settings.welcome_seen
}

/// A line of the guide's Jellyfesh Pro section about how Pro is unlocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProLine {
    /// "Pro features are free in this preview build."
    Preview,
    /// "Unlock it with an account or a code: Settings › Extensions › Jellyfesh Pro."
    Account,
    /// "Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…"
    Code,
    /// "Buy it in Settings › Extensions › Jellyfesh Pro."
    Store,
    /// "App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code."
    StoreCopies,
}

/// How Pro is unlocked in this build, from the `Pro` slice: free in a Pro
/// Preview build; else an account or a code where the build takes them, and the store
/// where it sells Pro (a direct download says the app stores' copies sell it
/// there instead).
pub fn pro_lines(pro: &ProSnapshot) -> Vec<ProLine> {
    if pro.preview {
        return vec![ProLine::Preview];
    }
    let mut lines = Vec::new();
    if pro.accounts {
        lines.push(ProLine::Account);
    } else if pro.codes {
        lines.push(ProLine::Code);
    }
    lines.push(if pro.stores.is_empty() {
        ProLine::StoreCopies
    } else {
        ProLine::Store
    });
    lines
}

/// The guide's privacy sentence about Jellyfesh Pro's accounts and codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// "A Pro code is checked against a public list on GitHub. The check
    /// sends no code and nothing that identifies you; …"
    List,
    /// "If you sign in to Jellyfesh Pro or enter a code, the Jellyfesh Pro server
    /// keeps …": builds made with a Pro server (ADR-0043 §8, ADR-0057).
    Server,
}

/// What the guide says a code sends, from the `Pro` slice: builds made with
/// a Pro server sign the device in with it (`signs_in`); the others check
/// the public list and send nothing about the person.
pub fn code_check(pro: &ProSnapshot) -> CodeCheck {
    if pro.signs_in {
        CodeCheck::Server
    } else {
        CodeCheck::List
    }
}

/// Where Jellyfesh is installed, as the guide shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// The app's own executable (`<prefix>/bin/jellyfesh` of the tarball).
    Executable(PathBuf),
    /// A Flatpak: its files on the host (`/.flatpak-info`'s `app-path`), or
    /// `None` when the sandbox does not say.
    Flatpak(Option<PathBuf>),
}

/// The location for the running app: in a Flatpak (`flatpak_info` is the
/// text of `/.flatpak-info`), the app's folder on the host; otherwise the
/// executable `exe`.
pub fn location(exe: Option<&Path>, flatpak_info: Option<&str>) -> Option<Location> {
    if let Some(info) = flatpak_info {
        let app_path = ini_value(info, "Instance", "app-path").map(PathBuf::from);
        return Some(Location::Flatpak(app_path));
    }
    exe.map(|path| Location::Executable(path.to_path_buf()))
}

/// The value of `key` in `[section]` of a keyfile (`/.flatpak-info`).
fn ini_value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name == section;
        } else if inside
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            let v = v.trim();
            return (!v.is_empty()).then_some(v);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::{ProSource, Store};

    fn pro(preview: bool, codes: bool, stores: Vec<Store>) -> ProSnapshot {
        ProSnapshot {
            version: 1,
            active: preview,
            source: if preview {
                ProSource::Preview
            } else {
                ProSource::None
            },
            preview,
            stores,
            codes,
            code: None,
            entering: false,
            code_error: None,
            devices_in_use: None,
            signs_in: false,
            sign_in: None,
            accounts: false,
            account: None,
            account_task: None,
            account_error: None,
            account_wait_ms: None,
            account_devices: None,
            sign_up: None,
        }
    }

    #[test]
    fn the_guide_opens_until_it_has_been_seen() {
        assert!(due(&Settings::default()));
        assert!(!due(&Settings {
            welcome_seen: true,
            ..Settings::default()
        }));
    }

    #[test]
    fn the_privacy_sentence_says_what_a_code_sends_in_this_build() {
        // Without a Pro server: the public list, and nothing about the person.
        assert_eq!(code_check(&pro(false, true, vec![])), CodeCheck::List);
        // Made with a Pro server: entering a code signs this device in with it.
        let server = ProSnapshot {
            signs_in: true,
            ..pro(false, true, vec![])
        };
        assert_eq!(code_check(&server), CodeCheck::Server);
    }

    #[test]
    fn pro_is_unlocked_as_the_build_allows() {
        // A direct download (and Linux has no other): a code, and the stores' copies.
        assert_eq!(
            pro_lines(&pro(false, true, vec![])),
            [ProLine::Code, ProLine::StoreCopies]
        );
        // With accounts, either of the two.
        let accounts = ProSnapshot {
            accounts: true,
            ..pro(false, true, vec![])
        };
        assert_eq!(pro_lines(&accounts), [ProLine::Account, ProLine::StoreCopies]);
        // App Store and Google Play builds sell Pro only in their store.
        assert_eq!(
            pro_lines(&pro(false, false, vec![Store::AppStore])),
            [ProLine::Store]
        );
        // The Microsoft Store build takes codes and sells Pro.
        assert_eq!(
            pro_lines(&pro(false, true, vec![Store::MicrosoftStore])),
            [ProLine::Code, ProLine::Store]
        );
        // Pro Preview: free, nothing to unlock.
        assert_eq!(pro_lines(&pro(true, true, vec![])), [ProLine::Preview]);
    }

    #[test]
    fn the_location_is_the_executable_or_the_flatpak() {
        let exe = Path::new("/home/listener/.local/bin/jellyfesh");
        assert_eq!(
            location(Some(exe), None),
            Some(Location::Executable(exe.to_path_buf()))
        );
        let info = "[Application]\nname=org.jellyfesh.Jellyfesh\n\n[Instance]\ninstance-id=1\n\
                    app-path=/var/lib/flatpak/app/org.jellyfesh.Jellyfesh/x86_64/master/abc/files\n";
        assert_eq!(
            location(Some(Path::new("/app/bin/jellyfesh")), Some(info)),
            Some(Location::Flatpak(Some(PathBuf::from(
                "/var/lib/flatpak/app/org.jellyfesh.Jellyfesh/x86_64/master/abc/files"
            ))))
        );
        // A sandbox that does not say where.
        assert_eq!(
            location(None, Some("[Application]\napp-path=/elsewhere\n")),
            Some(Location::Flatpak(None))
        );
        assert_eq!(location(None, None), None);
    }
}
