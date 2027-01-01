//! Jellyfesh Web tries looks as the core does (ADR-0046): the same tries, one after another,
//! through `jf_web::trial` and through `jf-core` (`TrySettings` on a running core without Pro),
//! and the two say the same changes, the same "keeping needs Pro" and the same looks shown. Runs
//! on the host only.

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use jf_core::{Command, Config, Core, Event, OutputKind, ProClock, ProConfig};
use jf_web::settings::WebSettings;
use jf_web::trial::{Trial, TrialChange};
use serde_json::{Value, json};

/// A core with Pro off (no Preview, no code), its settings kept nowhere.
fn start_core(dir: &std::path::Path) -> Core {
    let mut c = Config::new(dir.join("data"), dir.join("cache"));
    c.output = OutputKind::Null { realtime: false };
    c.persist_session = false;
    c.restore_session = false;
    c.watch_folders = false;
    c.sources.enabled = false;
    c.update_url = "http://127.0.0.1:9/releases".into();
    c.pro = ProConfig {
        preview: false,
        keys: Vec::new(),
        codes_url: "http://127.0.0.1:9/pro-codes/pro-codes.json".into(),
        server_url: None,
        server_keys: Vec::new(),
        clock: ProClock::system(),
    };
    Core::start(c).unwrap()
}

/// The core's settings JSON with `change` (the web's names) applied: the web's `style` is the
/// core's `now_playing_background`.
fn core_settings(core: &Core, change: &Value) -> jf_core::Settings {
    let mut value = serde_json::to_value(&*core.snapshot().settings).unwrap();
    for (key, v) in change.as_object().unwrap() {
        let key = if key == "style" {
            "now_playing_background"
        } else {
            key.as_str()
        };
        value[key] = v.clone();
    }
    serde_json::from_value(value).unwrap()
}

fn web_settings(shown: &WebSettings, change: &Value) -> WebSettings {
    let mut value = serde_json::to_value(shown).unwrap();
    for (key, v) in change.as_object().unwrap() {
        value[key] = v.clone();
    }
    serde_json::from_value(value).unwrap()
}

fn name(change: jf_core::TrialChange) -> String {
    serde_json::to_value(change).unwrap().as_str().unwrap().to_owned()
}

#[test]
fn the_page_tries_looks_as_the_core_does() {
    let dir = tempfile::tempdir().unwrap();
    let core = start_core(dir.path());
    let events = core.subscribe();
    let saved = WebSettings::default();
    let mut web = Trial::default();
    // One look after another, Pro looks among them, then back to the saved ones one by one.
    let tries = [
        json!({ "appearance": "dark" }),
        json!({ "hue_source": { "kind": "fixed", "hue": 140.0 } }),
        json!({ "transparency": 0.85 }),
        json!({ "glass_style": "smoked" }),
        json!({ "panel_material": "frosted" }),
        json!({ "style": "fluid" }),
        json!({ "fluid_motion": "lively" }),
        json!({ "lyrics_scale": 1.4, "lyrics_align": "center" }),
        json!({ "show_translation": false, "show_romanization": false, "show_lyrics_bar": false }),
        json!({ "lyrics_gradual": false }),
        json!({ "lyrics_font": "serif", "word_grow": false, "word_estimate": true }),
        json!({ "lyrics_weight": "heavy" }),
        json!({ "lyrics_colour": { "kind": "custom", "rgb": 0x00_AA_FF } }),
        json!({ "navigation": "top_bar" }),
        json!({ "home_layout": "compact" }),
        json!({ "glass_style": "standard" }),
        json!({ "style": "misty" }),
        json!({ "appearance": "system", "hue_source": { "kind": "artwork" }, "transparency": 0.5 }),
        json!({ "panel_material": "solid", "lyrics_scale": 1.0, "lyrics_align": "start" }),
        json!({ "lyrics_weight": null, "lyrics_colour": null }),
        json!({ "lyrics_font": null, "word_grow": true, "word_estimate": false }),
        json!({ "show_translation": true, "show_romanization": true, "show_lyrics_bar": true }),
        json!({ "lyrics_gradual": true, "navigation": "rail", "home_layout": "shelves" }),
        json!({ "navigation": "sidebar" }),
        json!({ "style": "artwork", "fluid_motion": "flowing" }),
    ];
    for change in tries {
        let id = core.send(Command::TrySettings {
            settings: core_settings(&core, &change),
        });
        let mut core_trial = None;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while core_trial.is_none() {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match events.recv_timeout(left).expect("the core answers a try") {
                Event::Trial(t) => core_trial = Some(t),
                Event::CommandFailed { id: failed, error } if failed == id => panic!("{error}"),
                _ => {}
            }
        }
        let core_trial = core_trial.unwrap();
        web.try_settings(&saved, &web_settings(&web.shown(&saved), &change));
        let page = web.snapshot(&saved, false);
        let core_changes: Vec<String> = core_trial.changes.iter().map(|c| name(*c)).collect();
        let web_changes: Vec<String> = page
            .changes
            .iter()
            .map(|c| serde_json::to_value(c).unwrap().as_str().unwrap().to_owned())
            .collect();
        assert_eq!(web_changes, core_changes, "after {change}");
        assert_eq!(
            (page.active, page.needs_pro),
            (core_trial.active, core_trial.needs_pro),
            "after {change}"
        );
        // The looks shown are the same.
        let shown = web.shown(&saved);
        let core_shown = core.snapshot().settings;
        assert_eq!(
            serde_json::to_value(shown.appearance).unwrap(),
            serde_json::to_value(core_shown.appearance).unwrap()
        );
        assert_eq!(shown.transparency, core_shown.transparency);
        assert_eq!(shown.lyrics_scale, core_shown.lyrics_scale);
        assert_eq!(shown.lyrics_font, core_shown.lyrics_font);
        assert_eq!(
            serde_json::to_value(shown.style).unwrap(),
            serde_json::to_value(core_shown.now_playing_background).unwrap()
        );
        // And what Pro unlocks in the look.
        let look = core.snapshot().look;
        let unlocks = web.unlocks(&saved);
        let inputs = jf_web::look::LookInputs {
            glass_style: shown.glass_style,
            backdrop: shown.style,
            fluid_motion: shown.fluid_motion,
            lyrics_font: shown.lyrics_font.clone(),
            lyrics_weight: shown.lyrics_weight,
            lyrics_colour: shown.lyrics_colour,
            unlocks,
            ..jf_web::look::LookInputs::default()
        };
        let resolved = jf_web::look::resolve(None, None, &inputs);
        assert_eq!(
            serde_json::to_value(resolved.glass_style).unwrap(),
            serde_json::to_value(look.glass_style).unwrap(),
            "after {change}"
        );
        assert_eq!(
            serde_json::to_value(resolved.backdrop).unwrap(),
            serde_json::to_value(look.backdrop).unwrap(),
            "after {change}"
        );
        assert_eq!(
            format!("{:?} {:?}", resolved.lyrics_weight, resolved.lyrics_typeface),
            format!("{:?} {:?}", look.lyrics_weight, look.lyrics_typeface),
            "after {change}"
        );
        assert_eq!(
            resolved.lyrics_highlight == jf_plugin_model::Highlight::Artwork,
            look.lyrics_highlight == jf_core::LyricsHighlight::Artwork,
            "after {change}"
        );
    }
    assert!(!web.is_active(), "back at the saved looks, the trial ended");
    assert!(!core.snapshot().trial.active);
}

#[test]
fn every_change_the_core_names_the_page_names() {
    let names: Vec<String> = jf_web::trial::LOOKS
        .iter()
        .chain([TrialChange::Plugin].iter())
        .map(|c| serde_json::to_value(c).unwrap().as_str().unwrap().to_owned())
        .collect();
    let core: Vec<String> = [
        jf_core::TrialChange::Theme,
        jf_core::TrialChange::Accent,
        jf_core::TrialChange::Transparency,
        jf_core::TrialChange::GlassStyle,
        jf_core::TrialChange::PanelMaterial,
        jf_core::TrialChange::Backdrop,
        jf_core::TrialChange::FluidMotion,
        jf_core::TrialChange::LyricsSize,
        jf_core::TrialChange::LyricsAlign,
        jf_core::TrialChange::Translation,
        jf_core::TrialChange::Romanization,
        jf_core::TrialChange::LyricsBar,
        jf_core::TrialChange::LyricsGradual,
        jf_core::TrialChange::LyricsFont,
        jf_core::TrialChange::LyricsWeight,
        jf_core::TrialChange::LyricsColour,
        jf_core::TrialChange::WordByWord,
        jf_core::TrialChange::Navigation,
        jf_core::TrialChange::HomeLayout,
        jf_core::TrialChange::Plugin,
    ]
    .into_iter()
    .map(name)
    .collect();
    assert_eq!(names, core);
}
