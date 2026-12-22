//! Trying looks (ADR-0046): what Settings › Appearance and Customize's
//! settings show while the core tries a change, and what they send. The
//! trial itself is the core's (`TrySettings`, `TryPluginSettings`,
//! `KeepTrial`, `UndoTrial` and the `Trial` slice); these rules decide which
//! command a plugin's form sends, which settings it shows, what the bar says
//! and what Keep does.

use jf_core::TrialSnapshot;

/// Whether a plugin's settings are tried before they are kept: an
/// appearance plugin's (Customize). Other plugins' settings apply at once.
pub fn tries_settings(capabilities: &[String]) -> bool {
    capabilities.iter().any(|c| c == "appearance")
}

/// The settings a plugin's form shows: the tried ones while the trial holds
/// them, else the stored ones.
pub fn shown_settings<'a>(trial: &'a TrialSnapshot, plugin: &str, stored: &'a str) -> &'a str {
    match (&trial.plugin, &trial.plugin_settings_json) {
        (Some(id), Some(tried)) if trial.active && id == plugin => tried,
        _ => stored,
    }
}

/// What the bar says under its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// "Keep it, or Undo to go back."
    KeepOrUndo,
    /// "Keeping it needs Jellyfesh Pro.": Keep opens the Pro sheet.
    NeedsPro,
}

/// The bar for the `Trial` slice: `None` hides it.
pub fn bar(trial: &TrialSnapshot) -> Option<Note> {
    trial.active.then_some(if trial.needs_pro {
        Note::NeedsPro
    } else {
        Note::KeepOrUndo
    })
}

/// What Keep does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Sends `KeepTrial`: the core saves the trial.
    Save,
    /// Opens the Pro sheet and sends `KeepTrial`: the core keeps the trial
    /// once a code turns Pro on.
    ProSheet,
}

pub fn keep(trial: &TrialSnapshot) -> Keep {
    if trial.needs_pro {
        Keep::ProSheet
    } else {
        Keep::Save
    }
}

/// Leaving the page (another Settings section, another page, the window
/// hidden, Customize's row closed) undoes a trial that was not kept.
pub fn undo_on_leaving(trial: &TrialSnapshot) -> bool {
    trial.active
}

#[cfg(test)]
mod tests {
    use super::*;
    use jf_core::TrialChange;

    fn trying(needs_pro: bool) -> TrialSnapshot {
        TrialSnapshot {
            version: 2,
            active: true,
            changes: vec![TrialChange::Theme],
            needs_pro,
            ..TrialSnapshot::default()
        }
    }

    #[test]
    fn appearance_plugins_settings_are_tried() {
        assert!(tries_settings(&["appearance".into()]));
        assert!(!tries_settings(&["search".into(), "make_lyrics".into()]));
        assert!(!tries_settings(&[]));
    }

    #[test]
    fn the_form_shows_the_tried_settings_of_its_plugin() {
        let stored = r#"{"corners":1}"#;
        let idle = TrialSnapshot::default();
        assert_eq!(shown_settings(&idle, "org.x", stored), stored);
        let trial = TrialSnapshot {
            plugin: Some("org.x".into()),
            plugin_settings_json: Some(r#"{"corners":1.5}"#.into()),
            changes: vec![TrialChange::Plugin],
            ..trying(true)
        };
        assert_eq!(shown_settings(&trial, "org.x", stored), r#"{"corners":1.5}"#);
        assert_eq!(
            shown_settings(&trial, "org.y", stored),
            stored,
            "another plugin's"
        );
        let ended = TrialSnapshot {
            active: false,
            ..trial
        };
        assert_eq!(shown_settings(&ended, "org.x", stored), stored);
    }

    #[test]
    fn the_bar_and_keep_follow_the_trial() {
        assert_eq!(bar(&TrialSnapshot::default()), None);
        assert_eq!(bar(&trying(false)), Some(Note::KeepOrUndo));
        assert_eq!(bar(&trying(true)), Some(Note::NeedsPro));
        assert_eq!(keep(&trying(false)), Keep::Save);
        assert_eq!(keep(&trying(true)), Keep::ProSheet);
        assert!(undo_on_leaving(&trying(false)));
        assert!(!undo_on_leaving(&TrialSnapshot::default()));
    }
}
