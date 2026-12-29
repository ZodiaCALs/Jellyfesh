//! The installed plugins as the app's lists show them (docs/ui.md, "Settings"
//! and "Plugin Guide"). What a plugin is and may do is the core's.

use std::collections::HashSet;

use jf_core::{PluginKind, PluginSummary};

/// Where an extension stands in its list: AI Lyrics first, then Customize,
/// then the others by name.
pub fn extension_order(p: &PluginSummary) -> (u8, String) {
    let rank = if p.capabilities.iter().any(|c| c == "make_lyrics") {
        0
    } else if p.capabilities.iter().any(|c| c == "appearance") {
        1
    } else {
        2
    };
    (rank, p.name.to_lowercase())
}

/// Every installed plugin: the sources in the core's order, then the
/// extensions in the order of their own list.
pub fn sources_first(plugins: &[PluginSummary]) -> Vec<PluginSummary> {
    let of = |kind| plugins.iter().filter(move |p| p.kind == kind).cloned();
    let mut extensions: Vec<PluginSummary> = of(PluginKind::Extension).collect();
    extensions.sort_by_key(extension_order);
    of(PluginKind::Source).chain(extensions).collect()
}

/// The plugins that were not there before, in the same order.
pub fn new_since(before: &HashSet<String>, plugins: &[PluginSummary]) -> Vec<PluginSummary> {
    let mut all = sources_first(plugins);
    all.retain(|p| !before.contains(&p.id));
    all
}

#[cfg(test)]
mod tests {
    use jf_core::PluginBadge;

    use super::*;

    fn plugin(id: &str, name: &str, kind: PluginKind, capabilities: &[&str]) -> PluginSummary {
        PluginSummary {
            id: id.into(),
            name: name.into(),
            version: "1.0.0".into(),
            author: String::new(),
            description: None,
            badge: PluginBadge::Official,
            signing_key: None,
            vendor_playback: false,
            remote_playback: false,
            capabilities: capabilities.iter().map(|c| (*c).to_owned()).collect(),
            auth_methods: Vec::new(),
            enabled: true,
            disabled_reason: None,
            account: None,
            accounts: Vec::new(),
            attribution: None,
            settings_schema_json: String::new(),
            settings_json: String::new(),
            icon: None,
            kind,
            requires_pro: false,
            permissions: Vec::new(),
            discover: false,
            details: false,
            comments: false,
            library: false,
            download: false,
            qualities: Vec::new(),
            local_network: false,
            searchable: false,
            offers: Vec::new(),
            update: None,
        }
    }

    fn installed() -> Vec<PluginSummary> {
        use PluginKind::{Extension, Source};
        vec![
            plugin("w", "Word Counter", Extension, &[]),
            plugin("n", "Navidrome", Source, &["search"]),
            plugin("c", "Customize", Extension, &["appearance"]),
            plugin("j", "Jellyfin", Source, &["search"]),
            plugin("a", "AI Lyrics", Extension, &["make_lyrics"]),
            plugin("b", "bookmarks", Extension, &[]),
        ]
    }

    fn ids(plugins: &[PluginSummary]) -> String {
        plugins.iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn sources_come_first_then_ai_lyrics_customize_and_the_others_by_name() {
        assert_eq!(ids(&sources_first(&installed())), "njacbw");
    }

    #[test]
    fn a_plugin_is_new_until_it_was_there_when_the_guide_opened() {
        let before = ["n", "j", "a", "w"].map(str::to_owned).into();
        assert_eq!(ids(&new_since(&before, &installed())), "cb");
        assert!(new_since(&installed().into_iter().map(|p| p.id).collect(), &installed()).is_empty());
    }
}
