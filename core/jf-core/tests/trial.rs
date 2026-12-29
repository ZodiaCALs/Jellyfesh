//! Trying looks (ADR-0046): `TrySettings` and `TryPluginSettings` change what the whole app shows
//! without saving anything, `UndoTrial` brings the saved looks back, `KeepTrial` saves them (with
//! a code for a Pro look), and nothing tried survives a restart. The appearance plugin is the
//! test one, whose look is the JSON in its `look` setting; the codes and lists are made up here.

mod common;

use common::*;
use jf_core::{
    AppearancePref, Command, Event, GlassStyle, HueSource, NowPlayingBackground, PressedKey, Settings,
    ShortcutCommand, TrialChange, TrialSnapshot,
};
use jf_licence::codes::Code;
use serde_json::json;

const LOOK: &str = "org.jellyfesh.test.look";

const LOOK_SCHEMA: &str = r#"{
    "type": "object",
    "properties": {
        "look": { "type": "string", "maxLength": 4096, "default": "{}" },
        "nan_glass": { "type": "boolean", "default": false }
    }
}"#;

fn look_manifest() -> String {
    format!(
        "id = {LOOK:?}\nname = \"Test Look\"\nversion = \"1.0.0\"\napi_version = \"1.2\"\n\
         author = \"Jellyfesh tests\"\ncapabilities = [\"appearance\"]\nplayback_mode = \"stream\"\n\
         \n[settings]\nschema = \"settings.schema.json\"\n"
    )
}

/// 2026-12-08T00:00:00Z.
const T0: i64 = 1_796_688_000_000;
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

fn code() -> Code {
    Code::parse(CODE).unwrap()
}

/// A core that keeps its settings, with a code list it can read (Pro starts off).
fn env_with_codes() -> (CodeList, Env) {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    (list, env)
}

fn settings(env: &Env) -> Settings {
    (*env.core.snapshot().settings).clone()
}

fn trial(env: &Env) -> TrialSnapshot {
    (*env.core.snapshot().trial).clone()
}

/// Tries `change` on the settings shown and waits for the `Trial` slice to pass `done`.
fn try_looks(env: &Env, change: impl FnOnce(&mut Settings), done: impl Fn(&TrialSnapshot) -> bool) {
    let mut next = settings(env);
    change(&mut next);
    env.run(
        Command::TrySettings { settings: next },
        |e| matches!(e, Event::Trial(t) if done(t)),
    );
}

fn undo(env: &Env) {
    env.run(Command::UndoTrial, |e| matches!(e, Event::Trial(t) if !t.active));
}

/// The look settings saved with a plugin as its summary shows them.
fn stored_look(env: &Env) -> serde_json::Value {
    let summary = env.summary(LOOK);
    let settings: serde_json::Value = serde_json::from_str(&summary.settings_json).unwrap();
    settings["look"].clone()
}

#[test]
fn a_tried_look_shows_everywhere_and_undo_brings_the_saved_one_back() {
    let env = Env::new();
    assert!(!trial(&env).active);
    try_looks(
        &env,
        |s| {
            s.appearance = AppearancePref::Dark;
            s.transparency = 0.8;
            s.hue_source = HueSource::Fixed { hue: 120.0 };
        },
        |t| t.active,
    );
    let shown = trial(&env);
    assert_eq!(
        shown.changes,
        vec![TrialChange::Theme, TrialChange::Accent, TrialChange::Transparency]
    );
    assert!(!shown.needs_pro && !shown.keeping && shown.plugin.is_none());
    let tried = settings(&env);
    assert_eq!(
        (tried.appearance, tried.transparency),
        (AppearancePref::Dark, 0.8),
        "the Settings slice shows the tried looks"
    );
    let theme = env.core.snapshot().theme.expect("a fixed hue colours the app");
    assert_eq!((theme.hue, theme.from_artwork), (120.0, false));

    // Several changes make one trial.
    try_looks(
        &env,
        |s| s.lyrics_size = jf_core::LyricsSize::Large,
        |t| t.changes.len() == 4,
    );
    undo(&env);
    let saved = settings(&env);
    assert_eq!(saved, Settings::default(), "the saved settings again");
    assert!(
        env.core
            .snapshot()
            .theme
            .is_none_or(|t| t.hue == jf_tokens::DEFAULT_HUE),
        "the artwork's hue again (none plays: the default)"
    );
    assert_eq!(
        trial(&env),
        TrialSnapshot {
            version: trial(&env).version,
            ..TrialSnapshot::default()
        }
    );
}

#[test]
fn keep_saves_the_tried_looks_and_nothing_tried_survives_a_restart() {
    let env = Env::with(|c| {
        c.persist_session = true;
        c.restore_session = true;
    });
    try_looks(&env, |s| s.appearance = AppearancePref::Light, |t| t.active);
    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if !t.active));
    assert_eq!(settings(&env).appearance, AppearancePref::Light);

    // Tried, not kept, and the app quits.
    try_looks(
        &env,
        |s| {
            s.appearance = AppearancePref::Dark;
            s.panel_material = jf_core::PanelMaterial::Frosted;
        },
        |t| t.active,
    );
    let env = env.restart_with(|c| {
        c.persist_session = true;
        c.restore_session = true;
    });
    assert!(!trial(&env).active);
    let saved = settings(&env);
    assert_eq!(saved.appearance, AppearancePref::Light, "what Keep saved");
    assert_eq!(saved.panel_material, jf_core::PanelMaterial::Solid);
}

/// Reduce Motion and Transparency and everything not about looks apply at once during a trial,
/// and a try cannot change them.
#[test]
fn settings_that_are_not_looks_apply_at_once_during_a_trial() {
    let env = Env::new();
    try_looks(
        &env,
        |s| {
            s.appearance = AppearancePref::Dark;
            // Not a look: ignored by a try.
            s.resume_on_launch = true;
        },
        |t| t.active,
    );
    assert!(!settings(&env).resume_on_launch);

    // The page's own SetSettings for Reduce Motion and Transparency: a copy of the slice, which
    // shows the tried looks.
    let mut copy = settings(&env);
    copy.reduce_effects = true;
    env.run(
        Command::SetSettings { settings: copy },
        |e| matches!(e, Event::Settings(s) if s.reduce_effects),
    );
    assert!(trial(&env).active, "the trial goes on");
    assert_eq!(settings(&env).appearance, AppearancePref::Dark);
    undo(&env);
    let saved = settings(&env);
    assert!(saved.reduce_effects, "saved at once");
    assert_eq!(
        saved.appearance,
        AppearancePref::System,
        "the tried look was never saved"
    );

    // A look changed through SetSettings during a trial joins it.
    try_looks(&env, |s| s.transparency = 0.25, |t| t.active);
    let mut copy = settings(&env);
    copy.lyrics_align = jf_core::LyricsAlign::Center;
    env.run(
        Command::SetSettings { settings: copy },
        |e| matches!(e, Event::Trial(t) if t.changes.contains(&TrialChange::LyricsAlign)),
    );
    undo(&env);
    assert_eq!(settings(&env).lyrics_align, jf_core::LyricsAlign::Start);
}

#[test]
fn a_try_back_at_the_saved_looks_ends_the_trial_and_keep_or_undo_alone_do_nothing() {
    let env = Env::new();
    // Without a trial, Keep and Undo change nothing and say nothing.
    env.core.send(Command::KeepTrial);
    env.core.send(Command::UndoTrial);
    let mut next = settings(&env);
    next.transparency = 0.9;
    let events = env.run(
        Command::TrySettings { settings: next },
        |e| matches!(e, Event::Trial(t) if t.active),
    );
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, Event::CommandFailed { .. }) && !matches!(e, Event::Trial(t) if !t.active)),
        "{events:?}"
    );
    try_looks(&env, |s| s.transparency = 0.5, |t| !t.active);
    assert_eq!(settings(&env), Settings::default());
}

/// Without Pro a Pro look shows while it is tried (a preview); Keep waits for a code, and the
/// look is kept once the code turns Pro on.
#[test]
fn a_pro_look_shows_without_pro_and_keep_waits_for_a_code() {
    let (list, env) = env_with_codes();
    assert!(!env.core.snapshot().pro.active);
    try_looks(
        &env,
        |s| {
            s.glass_style = GlassStyle::Smoked;
            s.now_playing_background = NowPlayingBackground::Fluid;
        },
        |t| t.active && t.needs_pro,
    );
    let look = env.core.snapshot().look;
    assert_eq!(
        (look.glass_style, look.backdrop, look.fluid.is_some()),
        (GlassStyle::Smoked, NowPlayingBackground::Fluid, true),
        "the preview shows the Pro looks without Pro"
    );

    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if t.keeping));
    assert!(trial(&env).active, "nothing saved without Pro");

    // The Pro sheet's code: Pro turns on, and the trial is kept.
    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Trial(t) if !t.active),
    );
    let kept = settings(&env);
    assert_eq!(
        (kept.glass_style, kept.now_playing_background),
        (GlassStyle::Smoked, NowPlayingBackground::Fluid)
    );
    assert_eq!(env.core.snapshot().look.glass_style, GlassStyle::Smoked);
    // The same list, read again at launch.
    let env = env.restart_with(list.direct(T0));
    assert_eq!(settings(&env).glass_style, GlassStyle::Smoked, "saved");
}

/// A free look needs no Pro; a Pro look tried and then Undone leaves the saved look, and the
/// preview goes with it.
#[test]
fn undo_takes_the_preview_away_and_free_looks_keep_without_pro() {
    let (_list, env) = env_with_codes();
    try_looks(&env, |s| s.glass_style = GlassStyle::Deep, |t| t.needs_pro);
    // Another try clears a Keep that waits.
    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if t.keeping));
    try_looks(
        &env,
        |s| s.appearance = AppearancePref::Dark,
        |t| !t.keeping && t.needs_pro,
    );
    undo(&env);
    let look = env.core.snapshot().look;
    assert_eq!(look.glass_style, GlassStyle::Standard);
    assert_eq!(settings(&env).glass_style, GlassStyle::Standard);

    try_looks(
        &env,
        |s| s.appearance = AppearancePref::Dark,
        |t| t.active && !t.needs_pro,
    );
    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if !t.active));
    assert_eq!(settings(&env).appearance, AppearancePref::Dark);
}

/// Customize's page: the appearance plugin's settings are tried without being stored, its look
/// shows without Pro, Undo or a restart leave the stored settings, and Keep (with Pro) stores
/// them.
#[test]
fn an_appearance_plugins_settings_are_tried_without_being_stored() {
    let (list, env) = env_with_codes();
    env.install_with_schema("appearance", &look_manifest(), LOOK, LOOK_SCHEMA);
    let stored = stored_look(&env);
    assert!(!env.core.snapshot().look.customized, "no look without Pro");

    let tried = json!({ "look": json!({ "corner_scale": 1.5, "density": "Roomy" }).to_string() });
    env.run(
        Command::TryPluginSettings {
            id: LOOK.into(),
            settings_json: tried.to_string(),
        },
        |e| matches!(e, Event::Look(l) if l.customized && l.corner_scale == 1.5),
    );
    let shown = trial(&env);
    assert_eq!(shown.changes, vec![TrialChange::Plugin]);
    assert_eq!(shown.plugin.as_deref(), Some(LOOK));
    assert!(shown.needs_pro);
    let form: serde_json::Value =
        serde_json::from_str(shown.plugin_settings_json.as_deref().unwrap()).unwrap();
    assert_eq!(form["look"], tried["look"], "the form shows the tried settings");
    assert_eq!(form["nan_glass"], false, "defaults filled in");
    assert_eq!(stored_look(&env), stored, "nothing stored");

    // A slider dragged: each value is tried, the last one shows.
    for corners in [1.6, 1.7, 1.8] {
        let tried = json!({ "look": json!({ "corner_scale": corners }).to_string() });
        env.core.send(Command::TryPluginSettings {
            id: LOOK.into(),
            settings_json: tried.to_string(),
        });
    }
    wait_for(
        &env.events,
        std::time::Duration::from_secs(30),
        |e| matches!(e, Event::Look(l) if l.corner_scale == 1.8),
    );

    undo(&env);
    assert!(
        until(std::time::Duration::from_secs(10), || !env
            .core
            .snapshot()
            .look
            .customized),
        "the saved look again"
    );
    assert_eq!(stored_look(&env), stored);

    // Tried when the app quits: the stored settings stay.
    env.run(
        Command::TryPluginSettings {
            id: LOOK.into(),
            settings_json: tried.to_string(),
        },
        |e| matches!(e, Event::Trial(t) if t.active),
    );
    let env = env.restart_with(list.direct(T0));
    assert_eq!(stored_look(&env), stored, "a restart leaves the stored settings");
    assert!(!trial(&env).active);

    // With Pro, Keep stores them and the look stays.
    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Pro(p) if p.active && !p.entering),
    );
    env.run(
        Command::TryPluginSettings {
            id: LOOK.into(),
            settings_json: tried.to_string(),
        },
        |e| matches!(e, Event::Look(l) if l.corner_scale == 1.5),
    );
    assert!(!trial(&env).needs_pro);
    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if !t.active));
    assert_eq!(stored_look(&env), tried["look"]);
    assert_eq!(env.core.snapshot().look.corner_scale, 1.5);
}

/// A key recorded on Customize's page (ADR-0052) works at once while it is tried, without Pro too;
/// Undo gives it back, and Keep (with Pro) saves it.
#[test]
fn a_recorded_shortcut_key_is_tried_like_a_look() {
    let (_list, env) = env_with_codes();
    let manifest = look_manifest().replace("api_version = \"1.2\"", "api_version = \"1.7\"");
    let schema = LOOK_SCHEMA.replace(
        r#""nan_glass": { "type": "boolean", "default": false }"#,
        r#""nan_glass": { "type": "boolean", "default": false },
        "like_key": { "type": "string", "format": "shortcut", "x-jf-command": "like", "default": "" }"#,
    );
    env.install_with_schema("appearance", &manifest, LOOK, &schema);
    let space = || {
        let press = PressedKey {
            key: "Space".into(),
            ..PressedKey::default()
        };
        env.core.shortcut_for(&press, false)
    };
    assert_eq!(space(), Some(ShortcutCommand::PlayPause));

    let tried = Command::TryPluginSettings {
        id: LOOK.into(),
        settings_json: json!({ "like_key": "Space" }).to_string(),
    };
    env.run(tried.clone(), |e| matches!(e, Event::Look(l) if l.customized));
    assert!(trial(&env).needs_pro);
    assert_eq!(space(), Some(ShortcutCommand::Like), "it works while it is tried");
    undo(&env);
    assert_eq!(space(), Some(ShortcutCommand::PlayPause));

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Pro(p) if p.active && !p.entering),
    );
    env.run(
        tried,
        |e| matches!(e, Event::Look(l) if !has_key(l, ShortcutCommand::PlayPause, "Space")),
    );
    env.run(Command::KeepTrial, |e| matches!(e, Event::Trial(t) if !t.active));
    assert_eq!(space(), Some(ShortcutCommand::Like));
    let stored: serde_json::Value = serde_json::from_str(&env.summary(LOOK).settings_json).unwrap();
    assert_eq!(stored["like_key"], "Space");
}

#[test]
fn only_appearance_plugins_settings_are_tried_and_saving_them_ends_their_trial() {
    let (_list, env) = env_with_codes();
    env.install_with_schema("appearance", &look_manifest(), LOOK, LOOK_SCHEMA);
    let error = env.fails(Command::TryPluginSettings {
        id: "org.example.missing".into(),
        settings_json: "{}".into(),
    });
    assert!(error.contains("no plugin"), "{error}");
    let error = env.fails(Command::TryPluginSettings {
        id: LOOK.into(),
        settings_json: json!({ "unknown": 1 }).to_string(),
    });
    assert!(error.contains("unknown setting"), "{error}");

    let tried = json!({ "look": json!({ "aurora": 0.2 }).to_string() });
    env.run(
        Command::TryPluginSettings {
            id: LOOK.into(),
            settings_json: tried.to_string(),
        },
        |e| matches!(e, Event::Trial(t) if t.active),
    );
    // Saving them some other way: the saved settings win, and the trial has nothing left.
    let saved = json!({ "look": json!({ "aurora": 0.4 }).to_string() });
    env.run(
        Command::SetPluginSettings {
            id: LOOK.into(),
            settings_json: saved.to_string(),
        },
        |e| matches!(e, Event::Trial(t) if !t.active),
    );
    assert_eq!(stored_look(&env), saved["look"]);
}
