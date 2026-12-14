//! Jellyfesh Pro (codes checked against a list signed with a key pair made in the test, store
//! entitlements, Preview, store builds), the look from an appearance plugin, the update check
//! against a local server, and resuming playback on launch. The plugins, releases, lists and codes
//! are made up here.

mod common;

use std::time::Duration;

use common::*;
use jf_core::{
    CodeError, CodeProblem, CodeState, Command, Config, Distribution, Event, FluidMotion, GlassStyle,
    NowPlayingBackground, ProClock, ProCodeStatus, ProConfig, ProSource, SecretStore, Settings, Status,
    Store, StoreEntitlement, Typeface,
};
use jf_licence::check::{DAY_MS, GRACE_MS};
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

/// 2026-12-08T00:00:00Z: when the tests' days start.
const T0: i64 = 1_796_688_000_000;

/// The code the tests enter, as it is printed.
const CODE: &str = "7K3QF-9XH2M-R4TWZ-0CBND";

fn code() -> Code {
    Code::parse(CODE).unwrap()
}

/// Enters `typed` and waits for Pro to come from it.
fn enter(env: &Env, typed: &str) {
    env.run(
        Command::EnterCode { code: typed.into() },
        |e| matches!(e, Event::Pro(p) if p.active && !p.entering),
    );
}

/// Waits until the code's status passes `check` (a launch check runs in the background), and
/// returns it.
fn code_until(env: &Env, check: impl Fn(&ProCodeStatus) -> bool) -> ProCodeStatus {
    assert!(
        until(Duration::from_secs(30), || {
            let pro = env.core.snapshot().pro;
            !pro.entering && pro.code.as_ref().is_some_and(&check)
        }),
        "the code never got there: {:?}",
        env.core.snapshot().pro
    );
    env.core.snapshot().pro.code.clone().unwrap()
}

/// Waits for the code to be in `state`, and says whether Pro is on.
fn settled(env: &Env, state: CodeState) -> bool {
    code_until(env, |c| c.state == state);
    env.core.snapshot().pro.active
}

/// Waits for a check at `at` to have answered.
fn checked(env: &Env, at: i64) -> ProCodeStatus {
    code_until(env, |c| c.checked_at_ms == at && c.state != CodeState::Checking)
}

/// What the core keeps about the code, as saved.
fn saved_state(env: &Env) -> jf_licence::check::Kept {
    std::fs::read(env.dir.path().join("data/pro-code.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Waits until the code thread has read the list `n` times.
fn reads(list: &CodeList, n: usize) {
    assert!(
        until(Duration::from_secs(30), || list.reads() >= n),
        "the list was read {} times, not {n}",
        list.reads()
    );
}

#[test]
fn a_listed_code_turns_pro_on_and_every_launch_checks_it() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    let pro = env.core.snapshot().pro;
    assert!(!pro.active);
    assert!(pro.codes, "direct downloads take codes");
    assert!(pro.stores.is_empty());
    assert_eq!(pro.code, None);

    let error = env.fails(Command::EnterCode {
        code: "JFP1-NOT-A-CODE".into(),
    });
    assert!(error.contains("does not look like"), "{error}");
    assert_eq!(env.core.snapshot().pro.code_error, Some(CodeError::Malformed));
    assert_eq!(
        list.reads(),
        0,
        "a text that is not a code is refused without the list"
    );
    // A code the list doesn't list.
    let error = env.fails(Command::EnterCode {
        code: "A1B2C-D3E4F-G5H6J-K7M8N".into(),
    });
    assert!(error.contains("not valid"), "{error}");
    let pro = env.core.snapshot().pro;
    assert_eq!(pro.code_error, Some(CodeError::NotListed));
    assert!(!pro.active && pro.code.is_none());

    // The listed one, typed in lower case with spaces and an O for the zero.
    enter(&env, "7k3qf 9xh2m r4twz ocbnd");
    let pro = env.core.snapshot().pro;
    assert_eq!(pro.code_error, None);
    assert_eq!(
        pro.source,
        ProSource::Code {
            suffix: "0CBND".into()
        }
    );
    let status = pro.code.clone().unwrap();
    assert_eq!(status.state, CodeState::On);
    assert_eq!(status.checked_at_ms, T0);
    assert!(status.check_at_launch);
    // The code goes where the core keeps secrets; the list was asked for with a plain GET.
    assert!(until(Duration::from_secs(10), || {
        env.secrets.get("jellyfesh/~pro-code").unwrap().as_deref() == Some("7K3QF9XH2MR4TWZ0CBND")
    }));
    for request in list.server.with_path("/pro-codes/") {
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, "/pro-codes/pro-codes.json", "no query");
        assert!(request.body.is_empty());
        for (name, value) in &request.headers {
            assert!(!value.to_uppercase().contains("7K3QF"), "{name}: {value}");
            assert!(!value.contains(&code().hash().to_hex()), "{name}: {value}");
            assert!(name != "cookie" && name != "authorization", "{name}");
        }
    }
    let file = std::fs::read_to_string(env.dir.path().join("data/pro-code.json")).unwrap();
    assert!(
        !file.contains("7K3QF"),
        "only the hash is kept in the file: {file}"
    );

    // The next launch checks again, in the background.
    let before = list.reads();
    let env = env.restart_with(list.direct(T0 + DAY_MS));
    reads(&list, before + 1);
    assert_eq!(checked(&env, T0 + DAY_MS).state, CodeState::On);
    assert!(env.core.snapshot().pro.active);
    // The owner removes it: the next launch turns Pro off.
    list.publish(&[], true);
    let env = env.restart_with(list.direct(T0 + 2 * DAY_MS));
    assert!(!settled(&env, CodeState::Removed));
    assert_eq!(env.core.snapshot().pro.source, ProSource::None);
    // Listed again: back on.
    list.publish(&[&code()], true);
    let env = env.restart_with(list.direct(T0 + 3 * DAY_MS));
    assert_eq!(checked(&env, T0 + 3 * DAY_MS).state, CodeState::On);
    assert!(env.core.snapshot().pro.active);

    // Remove Code forgets it, in the keystore too, and the next launch reads nothing.
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Pro(p) if !p.active && p.code.is_none()),
    );
    assert!(until(Duration::from_secs(10), || {
        env.secrets.get("jellyfesh/~pro-code").unwrap().is_none()
    }));
    let before = list.reads();
    let env = env.restart_with(list.direct(T0 + 4 * DAY_MS));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        list.reads(),
        before,
        "people without a code never contact the list"
    );
    assert!(env.core.snapshot().pro.code.is_none());
}

#[test]
fn failed_checks_keep_pro_for_fourteen_days_then_pause_it() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    enter(&env, CODE);
    // Unreachable three days later: Pro stays on until 14 days after the last check.
    let env = env.restart_with(|c| {
        list.direct(T0 + 3 * DAY_MS)(c);
        c.pro = unreachable_pro(list.public, T0 + 3 * DAY_MS);
    });
    assert!(settled(&env, CodeState::Unchecked));
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert_eq!(status.until_ms, Some(T0 + GRACE_MS));
    assert_eq!(status.problem, Some(CodeProblem::Offline));
    assert_eq!(status.checked_at_ms, T0);
    // Past 14 days: paused until a check succeeds.
    let env = env.restart_with(|c| {
        list.direct(T0 + 15 * DAY_MS)(c);
        c.pro = unreachable_pro(list.public, T0 + 15 * DAY_MS);
    });
    assert!(!settled(&env, CodeState::Paused));
    let pro = env.core.snapshot().pro;
    assert_eq!(pro.code.clone().unwrap().problem, Some(CodeProblem::Offline));
    assert_eq!(pro.source, ProSource::None);
    // Reachable again: on, checked today.
    let env = env.restart_with(list.direct(T0 + 16 * DAY_MS));
    assert_eq!(checked(&env, T0 + 16 * DAY_MS).state, CodeState::On);
    assert!(env.core.snapshot().pro.active);
    // A list signed by another key does not verify; a missing list is unavailable.
    list.answer(ListMode::BadSignature);
    let env = env.restart_with(list.direct(T0 + 17 * DAY_MS));
    assert!(settled(&env, CodeState::Unchecked));
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert_eq!(status.problem, Some(CodeProblem::Invalid));
    assert_eq!(status.until_ms, Some(T0 + 16 * DAY_MS + GRACE_MS));
    list.answer(ListMode::Status(404));
    let env = env.restart_with(list.direct(T0 + 31 * DAY_MS));
    let status = code_until(&env, |c| c.problem == Some(CodeProblem::Unavailable));
    assert_eq!(status.state, CodeState::Paused);
    assert!(!env.core.snapshot().pro.active);
    // Check Again, once the list is back.
    list.answer(ListMode::Serve);
    env.run(Command::CheckCode, |e| matches!(e, Event::Pro(p) if p.active));
    assert_eq!(checked(&env, T0 + 31 * DAY_MS).state, CodeState::On);
}

#[test]
fn a_failed_check_is_tried_again_when_the_network_comes_back() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    enter(&env, CODE);
    list.answer(ListMode::Status(503));
    let env = env.restart_with(list.direct(T0 + DAY_MS));
    assert!(settled(&env, CodeState::Unchecked));
    list.answer(ListMode::Serve);
    let before = list.reads();
    env.core.send(Command::SetNetworkState {
        online: false,
        metered: false,
    });
    env.core.send(Command::SetNetworkState {
        online: true,
        metered: false,
    });
    reads(&list, before + 1);
    assert_eq!(checked(&env, T0 + DAY_MS).state, CodeState::On);
}

#[test]
fn with_the_switch_off_nothing_is_revoked_and_the_switch_is_read_once_a_day() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    enter(&env, CODE);
    // The owner turns the check off and the code is no longer listed: nothing is revoked.
    list.publish(&[], false);
    let env = env.restart_with(list.direct(T0 + 3_600_000));
    let status = code_until(&env, |c| !c.check_at_launch);
    assert_eq!(
        (status.state, status.checked_at_ms),
        (CodeState::On, T0),
        "no check"
    );
    assert!(env.core.snapshot().pro.active);
    // Launches read the list once a day, only to see the switch.
    let read = list.reads();
    let env = env.restart_with(list.direct(T0 + 2 * 3_600_000));
    reads(&list, read + 1);
    assert!(until(Duration::from_secs(30), || saved_state(&env)
        .switch_read_ms
        == Some(T0 + 2 * 3_600_000)));
    let env = env.restart_with(list.direct(T0 + 3 * 3_600_000));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(list.reads(), read + 1, "not twice in a day");
    assert!(settled(&env, CodeState::On));
    let env = env.restart_with(list.direct(T0 + DAY_MS + 2 * 3_600_000));
    reads(&list, read + 2);
    assert!(until(Duration::from_secs(30), || {
        saved_state(&env).switch_read_ms == Some(T0 + DAY_MS + 2 * 3_600_000)
    }));
    assert!(settled(&env, CodeState::On));
    // Even unreachable for months, nothing pauses while the switch is off.
    let env = env.restart_with(|c| {
        list.direct(T0 + 90 * DAY_MS)(c);
        c.pro = unreachable_pro(list.public, T0 + 90 * DAY_MS);
    });
    assert!(until(Duration::from_secs(30), || saved_state(&env)
        .switch_read_ms
        == Some(T0 + 90 * DAY_MS)));
    assert!(settled(&env, CodeState::On));
    // The switch on again: the read that sees it checks the code at once.
    list.publish(&[], true);
    let env = env.restart_with(list.direct(T0 + 92 * DAY_MS));
    assert!(!settled(&env, CodeState::Removed));
    // Entering a code still needs the list.
    let env = env.restart_with(|c| {
        list.direct(T0 + 93 * DAY_MS)(c);
        c.pro = unreachable_pro(list.public, T0 + 93 * DAY_MS);
    });
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("could not be reached"), "{error}");
    assert_eq!(env.core.snapshot().pro.code_error, Some(CodeError::Offline));
}

#[test]
fn store_builds_take_pro_from_their_store_only() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(|c| {
        list.direct(T0)(c);
        c.distribution = Distribution::AppStore;
    });
    let snapshot = env.core.snapshot();
    assert!(!snapshot.pro.codes);
    assert_eq!(snapshot.pro.stores, vec![Store::AppStore]);
    assert!(!snapshot.sources.can_install_plugins);
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("store"), "{error}");
    assert!(env.fails(Command::CheckCode).contains("store"));
    assert_eq!(list.reads(), 0);
    assert!(env.fails(Command::CheckForUpdates).contains("store"));

    // Another store's entitlement and another product are ignored; this
    // store's turns Pro on.
    let entitlement = |store, product: &str, active| StoreEntitlement {
        store,
        product: product.into(),
        active,
        transaction: None,
    };
    env.core
        .set_store_entitlement(entitlement(Store::GooglePlay, "pro", true));
    env.core
        .set_store_entitlement(entitlement(Store::AppStore, "org.example.other", true));
    env.core
        .set_store_entitlement(entitlement(Store::AppStore, "org.jellyfesh.pro", true));
    let events = wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Pro(p) if p.active),
    );
    assert_eq!(
        events.iter().filter(|e| matches!(e, Event::Pro(_))).count(),
        1,
        "the ignored ones changed nothing"
    );
    assert_eq!(
        env.core.snapshot().pro.source,
        ProSource::Store {
            store: Store::AppStore
        }
    );
    // A refund.
    env.core
        .set_store_entitlement(entitlement(Store::AppStore, "org.jellyfesh.pro", false));
    wait_for(
        &env.events,
        Duration::from_secs(10),
        |e| matches!(e, Event::Pro(p) if !p.active),
    );

    // Community plugins stay off in store builds.
    let settings = Settings {
        allow_community_plugins: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    assert!(!env.core.snapshot().settings.allow_community_plugins);
    assert!(
        env.fails(Command::AllowCommunityPlugins)
            .contains("not available")
    );
}

#[test]
fn preview_builds_have_pro_for_everyone() {
    let env = Env::with(|c| {
        c.pro = ProConfig {
            preview: true,
            ..no_pro()
        };
    });
    let pro = env.core.snapshot().pro;
    assert!(pro.active && pro.preview);
    assert_eq!(pro.source, ProSource::Preview);
    // Builds from source know no release keys unless they were given some, and read the list
    // from GitHub.
    let build = ProConfig::for_this_build();
    if option_env!("JF_LICENCE_PUBLIC_KEYS").is_none_or(str::is_empty) {
        assert!(build.keys.is_empty());
    }
    if option_env!("JF_PRO_CODES_URL").is_none_or(str::is_empty) {
        assert!(
            build.codes_url.starts_with("https://raw.githubusercontent.com/")
                && build.codes_url.ends_with("/pro-codes/pro-codes.json"),
            "{}",
            build.codes_url
        );
    }
    assert_eq!(build.clock, ProClock::system());
}

#[test]
fn the_look_comes_from_the_appearance_plugin_while_pro_is_active() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    env.install_with_schema("appearance", &look_manifest(), LOOK, LOOK_SCHEMA);
    let look = json!({ "corner_scale": 1.5, "typeface": "Serif", "sidebar": ["Songs", "Home"] });
    env.settings(LOOK, json!({ "look": look.to_string() }));
    assert!(
        !env.core.snapshot().look.customized,
        "without Pro the defaults stay"
    );

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Look(l) if l.customized),
    );
    let look = env.core.snapshot().look;
    assert_eq!(look.corner_scale, 1.5);
    assert_eq!(look.typeface, Typeface::Serif);
    assert_eq!(look.plugin.as_deref(), Some(LOOK));
    assert_eq!(
        look.home,
        jf_core::LookSnapshot::defaults(0).home,
        "what the plugin leaves out keeps its default"
    );

    // New settings, a new look.
    let smaller = json!({ "corner_scale": 0.5 });
    let id = env.core.send(Command::SetPluginSettings {
        id: LOOK.into(),
        settings_json: json!({ "look": smaller.to_string() }).to_string(),
    });
    wait_for(&env.events, Duration::from_secs(20), |e| {
        assert!(!matches!(e, Event::CommandFailed { id: failed, .. } if *failed == id));
        matches!(e, Event::Look(l) if l.corner_scale == 0.5)
    });
    // Off, and on again.
    env.run(
        Command::SetPluginEnabled {
            id: LOOK.into(),
            enabled: false,
        },
        |e| matches!(e, Event::Look(l) if !l.customized),
    );
    env.run(
        Command::SetPluginEnabled {
            id: LOOK.into(),
            enabled: true,
        },
        |e| matches!(e, Event::Look(l) if l.customized),
    );
    // Without Pro, back to the defaults.
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Look(l) if !l.customized),
    );
    assert_eq!(env.core.snapshot().look.plugin, None);
}

/// A look plugin of API 1.6 whose schema has a font setting (ADR-0039).
const FONT_SCHEMA: &str = r#"{
    "type": "object",
    "properties": {
        "look": { "type": "string", "maxLength": 4096, "default": "{}" },
        "nan_glass": { "type": "boolean", "default": false },
        "typeface": {
            "type": "string",
            "format": "font",
            "oneOf": [{ "const": "system", "title": "System" }, { "const": "serif", "title": "Serif" }],
            "default": "system"
        }
    }
}"#;

#[test]
fn the_glass_style_the_fluid_backdrop_and_the_font_follow_pro() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    let manifest = look_manifest().replace("api_version = \"1.2\"", "api_version = \"1.6\"");
    env.install_with_schema("appearance", &manifest, LOOK, FONT_SCHEMA);
    env.settings(LOOK, json!({ "typeface": "Avenir Next" }));
    let settings = Settings {
        glass_style: GlassStyle::Smoked,
        now_playing_background: NowPlayingBackground::Fluid,
        fluid_motion: FluidMotion::Calm,
        ..env.core.snapshot().settings.as_ref().clone()
    };
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Settings(s) if s.glass_style == GlassStyle::Smoked),
    );
    // Without Pro: Standard glass and the Artwork backdrop; the choices are kept.
    let look = env.core.snapshot().look;
    assert_eq!(
        (
            look.glass_style,
            look.backdrop,
            look.fluid.is_none(),
            look.font_family.is_none()
        ),
        (GlassStyle::Standard, NowPlayingBackground::Artwork, true, true)
    );
    assert_eq!(env.core.snapshot().settings.glass_style, GlassStyle::Smoked);

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Look(l) if l.customized && l.glass_style == GlassStyle::Smoked),
    );
    let look = env.core.snapshot().look;
    assert_eq!(look.backdrop, NowPlayingBackground::Fluid);
    assert_eq!(look.fluid, Some(jf_core::fluid_spec(FluidMotion::Calm)));
    assert_eq!(look.glass_recipe, jf_core::glass_recipe(GlassStyle::Smoked));
    assert_eq!(
        look.font_family.as_deref(),
        Some("Avenir Next"),
        "read from the plugin's settings"
    );
    assert_eq!(look.typeface, Typeface::System);
    // The theme carries the Fluid backdrop's colours even before anything plays.
    let theme = env.core.snapshot().theme;
    assert!(theme.is_none_or(|t| t.fluid.light.iter().all(|c| c[3] == 255)));

    // A preset is the plugin's again.
    let id = env.core.send(Command::SetPluginSettings {
        id: LOOK.into(),
        settings_json: json!({ "typeface": "serif" }).to_string(),
    });
    wait_for(&env.events, Duration::from_secs(20), |e| {
        assert!(!matches!(e, Event::CommandFailed { id: failed, .. } if *failed == id));
        matches!(e, Event::Look(l) if l.customized && l.font_family.is_none())
    });

    // Without Pro again, back to Standard and Artwork.
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Look(l) if l.glass_style == GlassStyle::Standard),
    );
    let look = env.core.snapshot().look;
    assert_eq!(
        (look.backdrop, look.fluid.clone()),
        (NowPlayingBackground::Artwork, None)
    );
}

/// The vinyl record (ADR-0038 §4) is part of Customize: the look shows it while Pro is active and
/// the person chose it, with no appearance plugin, and keeps the choice while Pro is off.
#[test]
fn the_vinyl_record_needs_pro_and_follows_its_setting() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    let chosen = Settings {
        vinyl: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(
        Command::SetSettings {
            settings: chosen.clone(),
        },
        |e| matches!(e, Event::Settings(s) if s.vinyl),
    );
    assert!(!env.core.snapshot().look.vinyl, "without Pro the cover stays");

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Look(l) if l.vinyl),
    );
    assert!(
        !env.core.snapshot().look.customized,
        "no appearance plugin is needed"
    );
    env.run(
        Command::SetSettings {
            settings: Settings {
                vinyl: false,
                ..chosen.clone()
            },
        },
        |e| matches!(e, Event::Look(l) if !l.vinyl),
    );
    env.run(
        Command::SetSettings { settings: chosen },
        |e| matches!(e, Event::Look(l) if l.vinyl),
    );
    env.run(Command::RemoveCode, |e| matches!(e, Event::Look(l) if !l.vinyl));
    assert!(
        env.core.snapshot().settings.vinyl,
        "the choice is kept for when Pro comes back"
    );
}

/// A releases list as GitHub's API gives it, with invented releases. Every build is offered
/// v99.0.0, a beta (which is offered pre-releases too) as well as a full release (which is not):
/// the pre-release is older. `update.rs`'s tests hold the rules for each.
fn releases() -> serde_json::Value {
    let release = |tag: &str, draft: bool| {
        json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/ZodiaCALs/Jellyfesh/releases/tag/{tag}"),
            "draft": draft,
            "prerelease": tag.contains('-'),
        })
    };
    json!([
        release("v99.1.0", true),
        release("v99.0.0", false),
        release("v99.0.0-beta.1", false),
        release("v0.0.1", false)
    ])
}

#[test]
fn direct_downloads_check_for_updates() {
    let server = TestServer::start(|req| match req.path() {
        "/releases" => Response::json(releases()),
        _ => Response::new(404, ""),
    });
    let url = format!("{}/releases", server.url());
    let setup = |url: String| {
        move |c: &mut Config| {
            c.distribution = Distribution::Direct;
            c.update_url = url;
        }
    };
    let env = Env::with(setup(url.clone()));
    // The setting is on and nothing was checked yet: a check at start.
    assert!(until(Duration::from_secs(30), || {
        let update = env.core.snapshot().update;
        update.available.is_some() && !update.checking
    }));
    let update = env.core.snapshot().update;
    assert!(update.supported && update.auto && !update.checking);
    let available = update.available.clone().unwrap();
    assert_eq!(available.version, "99.0.0", "drafts never count");
    assert!(available.url.ends_with("/v99.0.0"));
    assert!(update.last_checked_ms.is_some());
    assert_eq!(server.count("/releases"), 1);

    // Check for Updates asks again at once.
    env.run(Command::CheckForUpdates, |e| {
        matches!(e, Event::Update(u) if !u.checking && u.last_checked_ms.is_some() && u.version > update.version + 1)
    });
    assert_eq!(server.count("/releases"), 2);

    // The setting off: no checks by themselves.
    let settings = Settings {
        check_for_updates: false,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(
        Command::SetSettings { settings },
        |e| matches!(e, Event::Update(u) if !u.auto),
    );

    // A restart within the day does not ask again; what was found is kept.
    let env = env.restart_with(setup(url.clone()));
    assert!(until(Duration::from_secs(10), || {
        env.core.snapshot().update.available.is_some()
    }));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(server.count("/releases"), 2);

    // Other builds do not check at all.
    let env = env.restart_with(|c| c.distribution = Distribution::Source);
    assert!(env.fails(Command::CheckForUpdates).contains("package manager"));
    assert!(until(Duration::from_secs(10), || {
        let update = env.core.snapshot().update;
        update.version > 0 && !update.supported && !update.auto
    }));
    assert_eq!(server.count("/releases"), 2);
}

#[test]
fn a_failed_check_says_why_and_counts_as_a_check() {
    let server = TestServer::start(|_| Response::new(500, "invented failure"));
    let url = format!("{}/releases", server.url());
    let env = Env::with(|c| {
        c.distribution = Distribution::Direct;
        c.update_url = url;
    });
    assert!(until(Duration::from_secs(30), || {
        let update = env.core.snapshot().update;
        update.error.is_some() && !update.checking
    }));
    let update = env.core.snapshot().update;
    assert!(update.error.as_deref().unwrap().contains("500"));
    assert!(update.available.is_none());
    assert!(update.last_checked_ms.is_some());
}

/// Played in real time, with the session kept.
fn kept(c: &mut Config) {
    c.persist_session = true;
    c.restore_session = true;
    c.update_url = "http://127.0.0.1:9/releases".into();
    if let jf_core::OutputKind::WavFile { realtime, .. } = &mut c.output {
        *realtime = true;
    }
}

#[test]
fn playback_resumes_on_launch_when_asked() {
    let env = Env::with(kept);
    let music = env.dir.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let song = music.join("invented-tone.wav");
    sine_wav(&song, 440.0, 30.0);
    env.run(
        Command::PlayTracks {
            tracks: vec![jf_core::TrackRef::File(song.clone())],
            start: 0,
        },
        |e| matches!(e, Event::Playback(p) if p.status == Status::Playing),
    );
    let settings = Settings {
        resume_on_launch: true,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    env.run(
        Command::Pause,
        |e| matches!(e, Event::Playback(p) if p.status == Status::Paused),
    );
    let env = env.restart_with(kept);
    assert!(until(Duration::from_secs(20), || {
        let snapshot = env.core.snapshot();
        snapshot.playback.status == Status::Playing && snapshot.now_playing.is_some()
    }));
    let now = env
        .core
        .snapshot()
        .now_playing
        .clone()
        .expect("the restored song plays");
    assert_eq!(now.path.as_deref(), Some(song.as_path()));
    // An app started without its window (a media button) does not resume.
    env.run(
        Command::Pause,
        |e| matches!(e, Event::Playback(p) if p.status == Status::Paused),
    );
    let env = env.restart_with(|c| {
        kept(c);
        c.resume_on_start = false;
    });
    std::thread::sleep(Duration::from_millis(500));
    assert_ne!(env.core.snapshot().playback.status, Status::Playing);
    let env = env.restart_with(kept);
    assert!(until(Duration::from_secs(20), || {
        env.core.snapshot().playback.status == Status::Playing
    }));
    // Without the setting it waits.
    let settings = Settings {
        resume_on_launch: false,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    let env = env.restart_with(kept);
    std::thread::sleep(Duration::from_millis(500));
    assert_ne!(env.core.snapshot().playback.status, Status::Playing);
}
