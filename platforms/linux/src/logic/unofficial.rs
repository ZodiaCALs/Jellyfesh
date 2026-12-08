//! Allow Unofficial Plugins (ADR-0033, docs/ui.md "Settings › Sources"): what
//! flipping the switch does. The core decides whether its one warning is due
//! (`SourcesSnapshot::community_warning`) and keeps every rule; this only says
//! which step the Settings page takes, so the page shows the warning when, and
//! only when, the core asks for it.

/// What flipping Allow Unofficial Plugins does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Show the warning; I Understand, Allow sends `AllowCommunityPlugins`,
    /// Cancel leaves the switch off.
    Warn,
    /// Send `AllowCommunityPlugins` at once: the warning was accepted before.
    Allow,
    /// Turn the setting off: every unofficial plugin stops and keeps its
    /// accounts and settings.
    TurnOff,
}

/// The step for the switch turned `on` (or off) while the core says the
/// warning is `warning_due`.
pub fn step(on: bool, warning_due: bool) -> Step {
    match (on, warning_due) {
        (false, _) => Step::TurnOff,
        (true, true) => Step::Warn,
        (true, false) => Step::Allow,
    }
}

/// Whether a plugin's own Enabled switch can be used: an official plugin's
/// always, an unofficial one's while Allow Unofficial Plugins is on. It asks
/// nothing either way.
pub fn can_switch(official: bool, allowed: bool) -> bool {
    official || allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_shows_only_when_the_core_says_it_is_due() {
        assert_eq!(step(true, true), Step::Warn, "the first time");
        assert_eq!(step(true, false), Step::Allow, "accepted once before");
        assert_eq!(step(false, true), Step::TurnOff);
        assert_eq!(step(false, false), Step::TurnOff);
    }

    #[test]
    fn unofficial_plugins_switch_only_while_they_are_allowed() {
        assert!(can_switch(true, false));
        assert!(can_switch(true, true));
        assert!(!can_switch(false, false));
        assert!(can_switch(false, true));
    }
}
