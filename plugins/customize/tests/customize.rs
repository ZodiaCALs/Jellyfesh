//! The Customize plugin in the real host: Pro gating, its settings form in
//! every app language, and the look the host passes on after checking it.

use std::path::Path;

use jf_plugin_host::schema::{Profile, SettingsSchema};
use jf_plugin_host::shortcuts::{Platform, ShortcutCommand, resolve};
use jf_plugin_host::{
    CallError, Capability, Density, HomeSection, MiniPlayerStyle, NowPlayingLayout, Place, Typeface,
};
use jf_plugin_testkit::*;
use serde_json::{Value, json};

const ID: &str = "org.jellyfesh.customize";

fn env() -> Env {
    let env = Env::new();
    env.install_crate(Path::new(env!("CARGO_MANIFEST_DIR")), "jf-customize");
    env
}

#[test]
fn installs_with_its_settings_in_every_app_language() {
    let env = env();
    let info = env.host.plugin(ID).unwrap();
    assert_eq!(info.name, "Customize");
    assert!(info.permissions.is_empty());
    assert_eq!(info.languages, ["ja", "zh-Hans", "zh-Hant"]);
    assert_eq!(
        recv(env.host.capabilities(ID)).unwrap(),
        vec![Capability::Appearance]
    );
    assert_eq!(info.settings["corners"], 1.0);
    assert_eq!(info.settings["sidebar"].as_array().map(Vec::len), Some(8));
    let localized = |language: &str| -> Value {
        serde_json::from_str(&env.host.localized_settings_schema(ID, language).unwrap()).unwrap()
    };
    let hans = localized("zh-CN");
    assert_eq!(hans["properties"]["corners"]["x-jf-group"], "外观");
    assert_eq!(
        hans["properties"]["sidebar"]["items"]["oneOf"][4]["title"],
        "歌单"
    );
    let hant = localized("zh-Hant-TW");
    assert_eq!(
        hant["properties"]["home"]["items"]["oneOf"][2]["title"],
        "最近播放"
    );
    let ja = localized("ja");
    assert_eq!(ja["properties"]["mini_player"]["title"], "プレーヤーバー");
    assert_eq!(
        ja["properties"]["now_playing"]["oneOf"][1]["title"],
        "アートワーク"
    );
    let queue = |schema: &Value| {
        let queue = &schema["properties"]["shortcut_queue"];
        (queue["x-jf-group"].clone(), queue["title"].clone())
    };
    assert_eq!(queue(&hans), (json!("快捷键"), json!("播放队列")));
    assert_eq!(queue(&hant), (json!("快捷鍵"), json!("播放佇列")));
    assert_eq!(queue(&ja), (json!("ショートカットキー"), json!("キュー")));
}

#[test]
fn the_look_needs_pro() {
    let env = env();
    assert_eq!(recv(env.host.appearance_look(ID)), Err(CallError::ProRequired));
    env.host.set_pro(true);
    assert_eq!(
        recv(env.host.appearance_look(ID)).unwrap(),
        jf_plugin_host::Look::default()
    );
}

#[test]
fn settings_become_the_look() {
    let env = env();
    env.host.set_pro(true);
    env.settings(
        ID,
        json!({
            "corners": 0.5, "glass": 0.4, "aurora": 0.75, "typeface": "rounded", "text_size": 1.2,
            "density": "compact",
            "sidebar": ["search", "sources"], "home": ["most-played", "favourites"],
            "now_playing": "artwork", "mini_player": "compact"
        }),
    );
    let look = recv(env.host.appearance_look(ID)).unwrap();
    assert_eq!(look.corner_scale, Some(0.5));
    assert_eq!(look.glass, Some(0.4));
    assert_eq!(look.aurora, None, "0.75 is the default");
    assert_eq!(look.typeface, Some(Typeface::Rounded));
    assert_eq!(look.text_scale, Some(1.2));
    assert_eq!(look.density, Some(Density::Compact));
    assert_eq!(
        (look.lyrics_weight, look.lyrics_highlight),
        (None, None),
        "the app's own settings (ADR-0059)"
    );
    // The host keeps a place of the library in the sidebar.
    assert_eq!(
        look.sidebar,
        Some(vec![Place::Search, Place::Sources, Place::Albums])
    );
    assert_eq!(
        look.home,
        Some(vec![HomeSection::MostPlayed, HomeSection::Favourites])
    );
    assert_eq!(look.now_playing, Some(NowPlayingLayout::Artwork));
    assert_eq!(look.mini_player, Some(MiniPlayerStyle::Compact));

    // Values the schema does not allow never reach the plugin, the lyrics' included (ADR-0038, ADR-0059).
    assert!(
        env.host
            .set_settings(ID, &json!({ "lyrics_glow": 0.6 }).to_string())
            .is_err()
    );
    assert!(
        env.host
            .set_settings(ID, &json!({ "corners": 2.5 }).to_string())
            .is_err()
    );
    assert!(
        env.host
            .set_settings(ID, &json!({ "text_size": 1.23 }).to_string())
            .is_err()
    );
    assert!(
        env.host
            .set_settings(ID, &json!({ "lyrics_weight": "heavy" }).to_string())
            .is_err()
    );
    assert!(
        env.host
            .set_settings(ID, &json!({ "sidebar": ["home", "home"] }).to_string())
            .is_err()
    );

    // Back to the defaults (Reset to Defaults).
    env.settings(ID, json!({}));
    assert_eq!(
        recv(env.host.appearance_look(ID)).unwrap(),
        jf_plugin_host::Look::default()
    );
}

/// Shortcut Keys (ADR-0052): a recorded key is kept in one spelling and read by the host; a text
/// that is no key never gets there.
#[test]
fn recorded_shortcut_keys_are_the_hosts_to_read() {
    let env = env();
    env.host.set_pro(true);
    env.settings(
        ID,
        json!({ "shortcut_like": "shift+ctrl+k", "shortcut_search": "none" }),
    );
    let info = env.host.plugin(ID).unwrap();
    assert_eq!(info.settings["shortcut_like"], "Ctrl+Shift+K");
    let schema = SettingsSchema::parse_with(&info.settings_schema_text, Profile::LATEST).unwrap();
    let keys = resolve(Platform::Linux, &schema.shortcuts(&info.settings));
    let changed: Vec<_> = keys
        .iter()
        .filter(|s| s.changed)
        .map(|s| {
            (
                s.command,
                s.chords.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        changed,
        [
            (ShortcutCommand::Like, vec!["Ctrl+Shift+K"]),
            (ShortcutCommand::Search, vec![])
        ]
    );
    assert_eq!(
        recv(env.host.appearance_look(ID)).unwrap(),
        jf_plugin_host::Look::default(),
        "the look has nothing of them"
    );
    for no_key in ["Ctrl", "Ctrl+Ctrl+K", "Play"] {
        let settings = json!({ "shortcut_like": no_key }).to_string();
        assert!(env.host.set_settings(ID, &settings).is_err(), "{no_key}");
    }
}

/// Settings kept by Customize 0.0.7 have a glow for the lyrics (ADR-0038) and no shortcut keys, and up
/// to 0.0.9 their weight and colour (ADR-0059): the next start drops what is the app's or nobody's now,
/// gives the others the app's own, and keeps the rest.
#[test]
fn what_earlier_versions_kept_of_the_lyrics_is_dropped() {
    let env = env();
    env.settings(ID, json!({ "corners": 0.5 }));
    let stored = env.files_containing("\"corners\"");
    let stored = stored
        .iter()
        .find(|p| p.file_name().is_some_and(|n| n == "settings.json"))
        .expect("the stored settings");
    let mut old: Value = serde_json::from_slice(&std::fs::read(stored).unwrap()).unwrap();
    let lyrics = [
        ("lyrics_glow", json!(0.9)),
        ("lyrics_weight", json!("heavy")),
        ("highlight", json!("custom")),
        ("highlight_colour", json!("#336699")),
    ];
    for (name, value) in &lyrics {
        old[*name] = value.clone();
    }
    old.as_object_mut()
        .unwrap()
        .retain(|name, _| !name.starts_with("shortcut_"));
    std::fs::write(stored, old.to_string()).unwrap();

    let host = env.reopen();
    let settings = host.plugin(ID).unwrap().settings;
    for (name, _) in &lyrics {
        assert_eq!(settings.get(*name), None, "{name}");
    }
    assert_eq!(settings["corners"], 0.5);
    assert_eq!(settings["shortcut_play_pause"], "", "the app's own key");
    host.set_pro(true);
    let look = recv(host.appearance_look(ID)).unwrap();
    assert_eq!(look.corner_scale, Some(0.5));
    assert_eq!((look.lyrics_weight, look.lyrics_highlight), (None, None));
    // What the person saves next is the schema's: nothing of the lyrics is among it.
    host.set_settings(ID, &settings.to_string()).unwrap();
}
