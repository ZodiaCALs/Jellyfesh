//! The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): Managing Plugins,
//! which opens once, after the welcome guide or at the first start after the
//! update, while the core's `Settings::plugin_guide_seen` is off, and again
//! from Plugin Guide…. Whether it has been seen is the core's setting; this
//! decides which pages this build has and how they turn.

use jf_core::Settings;

/// Whether the guide opens by itself: until the person has closed it once.
pub fn due(settings: &Settings) -> bool {
    !settings.plugin_guide_seen
}

/// A page of the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    WhatPluginsAre,
    AddSource,
    Unofficial,
    /// Turn On, Update and Uninstall.
    Manage,
    /// Install from a File; in a build that installs no plugins only where
    /// all of this is.
    Install,
}

/// The pages of a build, in order: one that installs no plugins has no
/// unofficial ones either.
pub fn pages(installs: bool) -> Vec<Page> {
    use Page::{AddSource, Install, Manage, Unofficial, WhatPluginsAre};
    let mut pages = vec![WhatPluginsAre, AddSource, Unofficial, Manage, Install];
    pages.retain(|p| *p != Unofficial || installs);
    pages
}

/// The page `by` pages after `page`, of `count`; the first and the last are
/// the ends.
pub fn turned(page: usize, by: isize, count: usize) -> usize {
    page.saturating_add_signed(by).min(count.saturating_sub(1))
}

/// A text of the guide as Pango markup: what stands between `**` and `**` is
/// bold, as docs/translations.md writes it.
pub fn markup(text: &str) -> String {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut parts = escaped.split("**");
    let mut out = parts.next().unwrap_or_default().to_owned();
    while let Some(bold) = parts.next() {
        match parts.next() {
            Some(after) => out.push_str(&format!("<b>{bold}</b>{after}")),
            // Without its end it is no pair: as it was written.
            None => out.push_str(&format!("**{bold}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_until_it_has_been_seen() {
        let mut settings = Settings::default();
        assert!(due(&settings), "a new folder, and settings from before v0.1.2");
        settings.plugin_guide_seen = true;
        assert!(!due(&settings));
    }

    #[test]
    fn a_build_that_installs_nothing_has_no_page_on_unofficial_plugins() {
        assert_eq!(pages(true).len(), 5);
        assert_eq!(
            pages(false),
            [Page::WhatPluginsAre, Page::AddSource, Page::Manage, Page::Install]
        );
    }

    #[test]
    fn pages_turn_one_by_one_and_stop_at_the_ends() {
        assert_eq!(turned(0, 1, 5), 1);
        assert_eq!(turned(4, 1, 5), 4);
        assert_eq!(turned(1, -1, 5), 0);
        assert_eq!(turned(0, -1, 5), 0);
        assert_eq!(turned(3, 1, 0), 0, "no page at all");
    }

    #[test]
    fn what_stands_between_stars_is_bold() {
        assert_eq!(markup("**Sources** play music."), "<b>Sources</b> play music.");
        assert_eq!(
            markup("**ソース**は、音楽を再生します。"),
            "<b>ソース</b>は、音楽を再生します。"
        );
        assert_eq!(markup("a **b** c **d**"), "a <b>b</b> c <b>d</b>");
        assert_eq!(markup("R&B **<i>**"), "R&amp;B <b>&lt;i&gt;</b>");
        assert_eq!(markup("2 ** 3"), "2 ** 3");
        assert_eq!(markup(""), "");
    }
}
