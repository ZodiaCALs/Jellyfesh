//! What opens over the window by itself, one at a time (docs/ui.md): the
//! welcome guide (ADR-0042), then the plugin guide (ADR-0048), then the offer
//! to sign this device in (ADR-0054). Whether each was seen is the core's;
//! `ui::byitself` waits for the opening animation and for a dialog that is
//! open.

use jf_core::Settings;

use crate::logic::{pluginguide, welcome};

/// A sheet that opens by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    WelcomeGuide,
    PluginGuide,
    SignIn,
}

/// The one that is due now; `sign_in`: the offer to sign this device in has
/// not been seen (`logic::pro::offers_itself`).
pub fn due(settings: &Settings, sign_in: bool) -> Option<Sheet> {
    if welcome::due(settings) {
        Some(Sheet::WelcomeGuide)
    } else if pluginguide::due(settings) {
        Some(Sheet::PluginGuide)
    } else {
        sign_in.then_some(Sheet::SignIn)
    }
}

/// The one to open: what is due, unless it was the last to open. The core
/// says a moment after a sheet has closed that it was seen, and until then the
/// same one is still due.
pub fn next(due: Option<Sheet>, last: Option<Sheet>) -> Option<Sheet> {
    due.filter(|sheet| Some(*sheet) != last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guides_come_first_and_the_sign_in_after_them() {
        let mut settings = Settings::default();
        assert_eq!(due(&settings, true), Some(Sheet::WelcomeGuide));
        settings.welcome_seen = true;
        assert_eq!(due(&settings, true), Some(Sheet::PluginGuide));
        settings.plugin_guide_seen = true;
        assert_eq!(due(&settings, true), Some(Sheet::SignIn));
        assert_eq!(due(&settings, false), None);
    }

    #[test]
    fn a_sheet_just_closed_does_not_open_again_before_the_core_has_noted_it() {
        let guide = Some(Sheet::PluginGuide);
        assert_eq!(next(guide, None), guide);
        assert_eq!(next(guide, guide), None);
        assert_eq!(next(guide, Some(Sheet::WelcomeGuide)), guide);
        assert_eq!(next(None, guide), None);
    }
}
