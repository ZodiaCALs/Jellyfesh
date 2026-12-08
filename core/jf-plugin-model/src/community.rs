//! Community (unofficial) plugins: the one switch that allows them, and the
//! ones this build ships.
//!
//! * [`Switch`]: **Allow Unofficial Plugins** (ADR-0033), the rule every app
//!   follows, the native core and Jellyfesh Web alike. Off by default; it
//!   turns on only once its one warning was accepted, which is remembered for
//!   good; while it is on every community plugin may run, bundled or
//!   installed from a file, with no further question per plugin; off again,
//!   they all stop. Store builds keep it off (ADR-0021 §4).
//! * [`BUILT`] and [`newer`]: the ids and versions of the community plugins
//!   this build ships (ADR-0029 §5), read from
//!   `plugins/community/*/manifest.toml` when it was built, so the core can
//!   say a newer version is in Jellyfesh's Community Plugins when an
//!   installed copy is older.

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/community.rs"));

/// This build's version of community plugin `id`, when it is newer than
/// `installed` (semver); `None` when it is not newer, the build has no such
/// plugin, or a version cannot be read.
pub fn newer(id: &str, installed: &str) -> Option<&'static str> {
    let (_, built) = BUILT.iter().find(|(known, _)| *known == id)?;
    let ours = semver::Version::parse(built).ok()?;
    let theirs = semver::Version::parse(installed).ok()?;
    (ours > theirs).then_some(*built)
}

/// Allow Unofficial Plugins (ADR-0033): whether community plugins may run,
/// and whether the person accepted the one warning the switch shows before
/// it first turns on.
///
/// Apps keep the two parts and hand every change to [`Switch::set`] or
/// [`Switch::accept`]; what they answer is the rule. In the native core,
/// `on` is `Settings::allow_community_plugins` and `warning_accepted` lives
/// in `<data>/plugins/consent.json`; Jellyfesh Web keeps both with its other
/// settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Switch {
    /// Every community plugin may run.
    #[serde(default)]
    pub on: bool,
    /// The person accepted the warning: turning the switch on asks nothing
    /// more, now or later.
    #[serde(default)]
    pub warning_accepted: bool,
}

/// Why the switch stays off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Refusal {
    /// A store build (App Store, Microsoft Store, Google Play) runs only
    /// official plugins (ADR-0021 §4): the switch is not offered.
    StoreBuild,
    /// The warning has not been accepted yet: show it, then [`Switch::accept`].
    WarningFirst,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refusal::StoreBuild => "unofficial plugins are not available in this edition of Jellyfesh",
            Refusal::WarningFirst => {
                "turning on Allow Unofficial Plugins shows its warning first: accept it, then send AllowCommunityPlugins"
            }
        })
    }
}

impl std::error::Error for Refusal {}

/// A change of the switch: what it is now, and what the app does about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Changed {
    pub switch: Switch,
    /// It has just turned on: turn every community plugin on, whichever was
    /// off (a bundled one never turned on, one turned off by hand or by the
    /// host for breaking its limits).
    pub turned_on: bool,
    /// It has just turned off: every community plugin stops. Nothing is
    /// deleted: their accounts, sign-ins and settings stay for next time.
    pub turned_off: bool,
}

impl Switch {
    /// The switch as kept from an earlier run: on only when its warning was
    /// accepted (a switch left on by an earlier version, whose per-plugin
    /// questions this one replaced, waits for the warning) and never in a
    /// store build.
    pub fn restored(self, store_build: bool) -> Switch {
        Switch {
            on: self.on && self.warning_accepted && !store_build,
            warning_accepted: self.warning_accepted,
        }
    }

    /// Whether turning the switch on shows the warning first: until it was
    /// accepted once. Never in a store build, which has no switch.
    pub fn warning_due(self, store_build: bool) -> bool {
        !store_build && !self.warning_accepted
    }

    /// The person accepted the warning (just now, or once before): it is
    /// remembered for good, and the switch turns on.
    pub fn accept(self, store_build: bool) -> Result<Changed, Refusal> {
        if store_build {
            return Err(Refusal::StoreBuild);
        }
        Ok(self.to(Switch {
            on: true,
            warning_accepted: true,
        }))
    }

    /// The switch turned on or off. Off always works; on needs the warning
    /// accepted first and is refused in store builds. A refused change
    /// leaves the switch as it was.
    pub fn set(self, on: bool, store_build: bool) -> Result<Changed, Refusal> {
        if on && !self.on {
            if store_build {
                return Err(Refusal::StoreBuild);
            }
            if !self.warning_accepted {
                return Err(Refusal::WarningFirst);
            }
        }
        Ok(self.to(Switch { on, ..self }))
    }

    /// Whether a plugin may run now: an official one always, a community
    /// one while the switch is on.
    pub fn allows(self, official: bool) -> bool {
        official || self.on
    }

    fn to(self, next: Switch) -> Changed {
        Changed {
            switch: next,
            turned_on: next.on && !self.on,
            turned_off: self.on && !next.on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builds_community_plugins_are_known_by_version() {
        // The repository's community plugins, as the build read them.
        for id in ["community.unofficial.netease", "community.unofficial.qqmusic"] {
            let (_, version) = BUILT.iter().find(|(known, _)| *known == id).expect(id);
            assert!(semver::Version::parse(version).is_ok(), "{id} {version}");
            assert_eq!(newer(id, version), None, "the same version is not newer");
            assert_eq!(newer(id, "0.0.1"), Some(*version));
            assert_eq!(newer(id, "999.0.0"), None);
            assert_eq!(newer(id, "not a version"), None);
        }
        assert_eq!(newer("org.example.unknown", "0.0.1"), None);
    }

    #[test]
    fn the_switch_is_off_by_default_and_allows_only_official_plugins() {
        let switch = Switch::default();
        assert!(!switch.on && !switch.warning_accepted);
        assert!(switch.allows(true), "official plugins always run");
        assert!(!switch.allows(false), "community plugins wait for the switch");
        assert!(switch.warning_due(false));
        // Settings saved without the switch read as off.
        let read: Switch = serde_json::from_str("{}").unwrap();
        assert_eq!(read, Switch::default());
    }

    #[test]
    fn on_allows_every_community_plugin_after_the_one_warning() {
        let off = Switch::default();
        // Not before the warning.
        assert_eq!(off.set(true, false), Err(Refusal::WarningFirst));
        // Accepting it turns the switch on, and with it every community plugin.
        let accepted = off.accept(false).unwrap();
        assert_eq!(
            accepted,
            Changed {
                switch: Switch {
                    on: true,
                    warning_accepted: true
                },
                turned_on: true,
                turned_off: false,
            }
        );
        assert!(accepted.switch.allows(false));
        assert!(!accepted.switch.warning_due(false));
    }

    #[test]
    fn off_again_stops_them_and_the_warning_is_accepted_once() {
        let on = Switch::default().accept(false).unwrap().switch;
        let off = on.set(false, false).unwrap();
        assert!(off.turned_off && !off.turned_on);
        assert!(!off.switch.allows(false), "off again: they all stop");
        assert!(off.switch.warning_accepted, "the warning stays accepted");
        // On again without a second warning.
        assert!(!off.switch.warning_due(false));
        let again = off.switch.set(true, false).unwrap();
        assert!(again.turned_on && again.switch.allows(false));
        // And after a restart.
        let restored = again.switch.restored(false);
        assert_eq!(restored, again.switch);
        assert!(!restored.warning_due(false));
        // Accepting while it is on changes nothing to turn on.
        let accepted = restored.accept(false).unwrap();
        assert!(!accepted.turned_on && !accepted.turned_off);
        // Setting it to what it is changes nothing either.
        let same = restored.set(true, false).unwrap();
        assert!(!same.turned_on && !same.turned_off);
        let same = off.switch.set(false, false).unwrap();
        assert!(!same.turned_on && !same.turned_off);
    }

    #[test]
    fn store_builds_cannot_turn_it_on() {
        let off = Switch::default();
        assert_eq!(off.accept(true), Err(Refusal::StoreBuild));
        assert_eq!(off.set(true, true), Err(Refusal::StoreBuild));
        assert!(
            !off.warning_due(true),
            "a store build has no switch to warn about"
        );
        // Even with the warning accepted (an earlier direct download's data).
        let accepted = Switch {
            on: true,
            warning_accepted: true,
        };
        assert!(!accepted.restored(true).on);
        assert_eq!(accepted.restored(true).set(true, true), Err(Refusal::StoreBuild));
        // Off always works.
        assert!(!accepted.set(false, true).unwrap().switch.on);
    }

    #[test]
    fn a_switch_left_on_without_the_warning_waits_for_it() {
        // An earlier version's Allow Community Plugins, on without this warning.
        let earlier = Switch {
            on: true,
            warning_accepted: false,
        };
        let restored = earlier.restored(false);
        assert!(!restored.on);
        assert!(restored.warning_due(false));
        assert!(restored.accept(false).unwrap().turned_on);
    }

    #[test]
    fn refusals_say_what_to_do() {
        assert_eq!(
            Refusal::StoreBuild.to_string(),
            "unofficial plugins are not available in this edition of Jellyfesh"
        );
        assert!(
            Refusal::WarningFirst
                .to_string()
                .contains("AllowCommunityPlugins")
        );
        assert_eq!(
            serde_json::to_string(&Refusal::WarningFirst).unwrap(),
            "\"WarningFirst\""
        );
    }
}
