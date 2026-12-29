//! Jellyfesh Pro (codes checked against a list signed with a key pair made in the test, store
//! entitlements, Preview, store builds), the look from an appearance plugin, the update check
//! against a local server, and resuming playback on launch. The plugins, releases, lists and codes
//! are made up here.

mod common;

use std::time::Duration;

use common::*;
use jf_core::{
    CodeError, CodeProblem, CodeState, Command, Config, Distribution, Event, FluidMotion, GlassStyle,
    NowPlayingBackground, PressedKey, ProClock, ProCodeStatus, ProConfig, ProSignIn, ProSource, SecretStore,
    Settings, ShortcutAnswer, ShortcutChoice, ShortcutCommand, Status, Store, StoreEntitlement, Typeface,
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

/// Waits for a check to have failed with `problem`, and to be over: a server that didn't answer is
/// looked up in the list first.
fn failed(env: &Env, problem: CodeProblem) -> ProCodeStatus {
    code_until(env, |c| {
        c.problem == Some(problem) && c.state != CodeState::Checking
    })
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
    let status = failed(&env, CodeProblem::Unavailable);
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

// ---- the Pro server (ADR-0043) --------------------------------------------------------------------

/// This install's device id, from the server's first request.
fn device_of(server: &ProServer) -> String {
    let requests = server.server.with_path("/v1/");
    let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
    body["device"].as_str().unwrap().to_owned()
}

/// A config like `server.direct(list, at)`, but with the server unreachable (a closed port).
fn server_unreachable(server: &ProServer, list: &CodeList, at: i64) -> impl FnOnce(&mut Config) + use<> {
    let direct = server.direct(list, at);
    move |c: &mut Config| {
        direct(c);
        c.pro.server_url = Some("http://127.0.0.1:9".into());
    }
}

#[test]
fn a_server_signs_this_device_in_and_each_launch_asks_whether_it_still_is() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), Some(2), None)], true);
    let env = Env::with(server.direct(&list, T0));
    let pro = env.core.snapshot().pro;
    assert!(
        pro.signs_in,
        "this build signs devices in: Settings says what is sent"
    );
    assert!(!pro.active);
    enter(&env, CODE);
    // One request: the code's hash and proof, this install's id, a nonce and the device. Never
    // the code, no cookie, no account.
    let requests = server.server.with_path("/v1/activate");
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["hash"], code().hash().to_hex());
    assert_eq!(body["proof"], code().proof().to_hex());
    assert_eq!(
        (&body["platform"], &body["os"], &body["model"], &body["app"]),
        (
            &json!("macos"),
            &json!("macOS 15.2"),
            &json!("Mac14,2"),
            &json!(env!("CARGO_PKG_VERSION"))
        )
    );
    assert_eq!(body.as_object().unwrap().len(), 8, "nothing else: {body}");
    let text = String::from_utf8_lossy(&request.body);
    assert!(
        !text.to_uppercase().contains("7K3QF") && !text.contains("0CBND"),
        "{text}"
    );
    for (name, value) in &request.headers {
        assert!(name != "cookie" && name != "authorization", "{name}");
        assert!(!value.to_uppercase().contains("7K3QF"), "{name}: {value}");
    }
    assert!(request.header("user-agent").unwrap().starts_with("jellyfesh/"));
    let device = device_of(&server);
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert_eq!(status.state, CodeState::On);
    assert!(status.signed_in);
    assert_eq!(list.reads(), 0, "the server reads the list, not this device");
    let file = std::fs::read_to_string(env.dir.path().join("data/pro-code.json")).unwrap();
    assert!(!file.contains("7K3QF") && file.contains(&device), "{file}");

    // The next launch asks the server, with the same id.
    let env = env.restart_with(server.direct(&list, T0 + DAY_MS));
    let status = checked(&env, T0 + DAY_MS);
    assert!(status.state == CodeState::On && status.signed_in);
    let checks = server.server.with_path("/v1/check");
    assert_eq!(checks.len(), 1);
    let body: serde_json::Value = serde_json::from_slice(&checks[0].body).unwrap();
    assert_eq!(body["device"], device.as_str());
    assert_ne!(
        body["nonce"],
        serde_json::from_slice::<serde_json::Value>(&request.body).unwrap()["nonce"],
        "a fresh nonce for each request"
    );
    assert_eq!(list.reads(), 0);

    // The owner signs this device out: the next launch turns Pro off, and the one after asks
    // nothing more.
    server.sign_out(&code(), &device);
    let env = env.restart_with(server.direct(&list, T0 + 2 * DAY_MS));
    assert!(!settled(&env, CodeState::SignedOut));
    assert_eq!(env.core.snapshot().pro.source, ProSource::None);
    let asked = server.server.requests().len();
    let env = env.restart_with(server.direct(&list, T0 + 3 * DAY_MS));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        server.server.requests().len(),
        asked,
        "a signed-out device stops asking"
    );
    assert!(!settled(&env, CodeState::SignedOut));
    assert!(env.fails(Command::CheckCode).contains("no code to check"));
    // Entering the code again signs it back in, under the same id.
    enter(&env, CODE);
    let last = server.server.with_path("/v1/activate").pop().unwrap();
    let body: serde_json::Value = serde_json::from_slice(&last.body).unwrap();
    assert_eq!(body["device"], device.as_str());
    assert!(env.core.snapshot().pro.code.clone().unwrap().signed_in);
}

#[test]
fn a_code_at_its_device_limit_is_refused_and_remove_code_frees_its_place() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), Some(1), None)], true);
    let elsewhere = "ffffffffffffffffffffffffffffffff";
    server.sign_in_elsewhere(&code(), elsewhere);
    let env = Env::with(server.direct(&list, T0));
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("as many devices"), "{error}");
    let pro = env.core.snapshot().pro;
    assert_eq!(pro.code_error, Some(CodeError::Limit));
    assert_eq!(pro.devices_in_use, Some(1));
    assert!(pro.code.is_none() && !pro.active);
    // The other device signs out (Remove Code there, or the owner): there is room.
    server.sign_out(&code(), elsewhere);
    enter(&env, CODE);
    let pro = env.core.snapshot().pro;
    assert_eq!((pro.code_error, pro.devices_in_use), (None, None));
    // Remove Code here tells the server, which frees this device's place.
    let device = device_of(&server);
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Pro(p) if !p.active && p.code.is_none()),
    );
    assert!(until(Duration::from_secs(10), || server.count("/v1/leave") == 1));
    let leave: serde_json::Value =
        serde_json::from_slice(&server.server.with_path("/v1/leave")[0].body).unwrap();
    assert_eq!(
        (leave["device"].as_str(), leave["hash"].as_str()),
        (Some(device.as_str()), Some(code().hash().to_hex().as_str()))
    );
    assert!(
        server
            .devices(&code())
            .iter()
            .any(|(id, info)| *id == device && !info.active)
    );
    // The install keeps its id for the next code.
    let file = std::fs::read_to_string(env.dir.path().join("data/pro-code.json")).unwrap();
    assert!(file.contains(&device));
}

#[test]
fn an_expired_code_stops_and_the_offline_grace_never_runs_past_its_expiry() {
    let list = CodeList::start(&[&code()], true);
    let expires = T0 + 5 * DAY_MS;
    let server = ProServer::start(&[(&code(), None, Some(expires))], true);
    let env = Env::with(server.direct(&list, T0));
    enter(&env, CODE);
    assert_eq!(
        env.core.snapshot().pro.code.clone().unwrap().expires_ms,
        Some(expires)
    );
    // Unreachable three days later: Pro stays on until the expiry, not for 14 days.
    let env = env.restart_with(server_unreachable(&server, &list, T0 + 3 * DAY_MS));
    assert!(settled(&env, CodeState::Unchecked));
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert_eq!(
        (status.until_ms, status.problem),
        (Some(expires), Some(CodeProblem::Offline))
    );
    // Past it: off, still unreachable or not.
    let env = env.restart_with(server_unreachable(&server, &list, T0 + 6 * DAY_MS));
    assert!(!settled(&env, CodeState::Expired));
    // The owner extends it: the next launch brings Pro back.
    server.set_expiry(&code(), Some(T0 + 60 * DAY_MS));
    let env = env.restart_with(server.direct(&list, T0 + 7 * DAY_MS));
    assert_eq!(checked(&env, T0 + 7 * DAY_MS).state, CodeState::On);
    assert!(env.core.snapshot().pro.active);
    // Shortened to the past: the next launch turns it off, and an expired code can't be entered.
    server.set_expiry(&code(), Some(T0 + DAY_MS));
    let env = env.restart_with(server.direct(&list, T0 + 8 * DAY_MS));
    assert!(!settled(&env, CodeState::Expired));
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Pro(p) if p.code.is_none()),
    );
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("expired"), "{error}");
    assert_eq!(env.core.snapshot().pro.code_error, Some(CodeError::Expired));
}

#[test]
fn with_the_switch_off_the_server_hears_nothing_until_it_is_on_again() {
    let list = CodeList::start(&[&code()], false);
    let server = ProServer::start(&[(&code(), Some(3), None)], false);
    let env = Env::with(server.direct(&list, T0));
    // Entering a code always asks the server.
    enter(&env, CODE);
    assert_eq!(server.count("/v1/activate"), 1);
    // Launches read the list once a day for the switch (a plain GET) and ask the server nothing.
    let env = env.restart_with(server.direct(&list, T0 + DAY_MS));
    reads(&list, 1);
    assert!(until(Duration::from_secs(30), || saved_state(&env)
        .switch_read_ms
        == Some(T0 + DAY_MS)));
    assert_eq!(server.count("/v1/check"), 0);
    assert!(settled(&env, CodeState::On));
    // The owner turns it on: the read that sees it asks the server at once.
    list.publish(&[&code()], true);
    server.set_check_at_launch(true);
    let env = env.restart_with(server.direct(&list, T0 + 2 * DAY_MS + 1));
    assert!(until(Duration::from_secs(30), || server.count("/v1/check") == 1));
    assert_eq!(checked(&env, T0 + 2 * DAY_MS + 1).state, CodeState::On);
}

#[test]
fn an_answer_that_does_not_verify_or_does_not_come_keeps_the_grace_period() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    let env = Env::with(server.direct(&list, T0));
    enter(&env, CODE);
    // Signed by another key: not verified.
    server.answer(ListMode::BadSignature);
    let env = env.restart_with(server.direct(&list, T0 + DAY_MS));
    assert!(settled(&env, CodeState::Unchecked));
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert_eq!(
        (status.problem, status.until_ms),
        (Some(CodeProblem::Invalid), Some(T0 + GRACE_MS))
    );
    // The server down: unavailable, and past 14 days paused.
    server.answer(ListMode::Status(503));
    let env = env.restart_with(server.direct(&list, T0 + 15 * DAY_MS));
    let status = failed(&env, CodeProblem::Unavailable);
    assert_eq!(status.state, CodeState::Paused);
    // Back: Check Again turns Pro on.
    server.answer(ListMode::Serve);
    env.run(Command::CheckCode, |e| matches!(e, Event::Pro(p) if p.active));
    // Entering a code while the server is down says so.
    server.answer(ListMode::Status(503));
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Pro(p) if p.code.is_none()),
    );
    let error = env.fails(Command::EnterCode { code: CODE.into() });
    assert!(error.contains("not available"), "{error}");
}

#[test]
fn store_builds_and_builds_without_a_server_send_it_nothing() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    let env = Env::with(|c| {
        server.direct(&list, T0)(c);
        c.distribution = Distribution::GooglePlay;
    });
    let pro = env.core.snapshot().pro;
    assert!(!pro.codes && !pro.signs_in);
    assert!(
        env.fails(Command::EnterCode { code: CODE.into() })
            .contains("store")
    );
    // Without the server's keys the build reads the list alone, and sends nothing.
    let env = env.restart_with(|c| {
        server.direct(&list, T0)(c);
        c.pro.server_keys.clear();
    });
    assert!(!env.core.snapshot().pro.signs_in);
    enter(&env, CODE);
    assert_eq!(list.reads(), 1);
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert!(status.state == CodeState::On && !status.signed_in);
    std::thread::sleep(Duration::from_millis(200));
    assert!(server.server.requests().is_empty(), "the server heard nothing");
    // Once the build has one, the code goes on working and the app offers to sign this device in
    // (ADR-0054); until the person does, the server still hears nothing.
    let env = env.restart_with(server.direct(&list, T0 + DAY_MS));
    let status = checked(&env, T0 + DAY_MS);
    assert!(status.state == CodeState::On && !status.signed_in);
    assert!(offer(&env).is_some_and(|offer| offer.prompt));
    std::thread::sleep(Duration::from_millis(200));
    assert!(server.server.requests().is_empty());
}

// ---- the server the list names (ADR-0054) ---------------------------------------------------------

/// `list.direct` with this device described, as the apps describe it.
fn described(list: &CodeList, at: i64) -> impl FnOnce(&mut Config) + use<> {
    let direct = list.direct(at);
    move |c: &mut Config| {
        direct(c);
        c.device = jf_core::DeviceDetails {
            platform: "linux".into(),
            os: "Example Linux 24.04".into(),
            model: "Example Laptop".into(),
        };
    }
}

/// The offer to sign this device in, as the snapshot has it.
fn offer(env: &Env) -> Option<ProSignIn> {
    env.core.snapshot().pro.sign_in.clone()
}

/// Signs this device in with Sign In This Device. (The snapshot says when: an event from before the
/// launch check may still say this device is signed in with another server.)
fn sign_in(env: &Env) {
    assert!(offer(env).is_some(), "there is an offer to take up");
    env.core.send(Command::SignInDevice);
    code_until(env, |c| c.signed_in);
    assert_eq!(offer(env), None);
}

#[test]
fn a_code_entered_before_the_list_named_a_server_works_on_and_is_offered_a_sign_in() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), Some(1), None)], true);
    let env = Env::with(described(&list, T0));
    let pro = env.core.snapshot().pro;
    assert!(
        !pro.signs_in && pro.sign_in.is_none(),
        "nobody knows a server yet"
    );
    enter(&env, CODE);
    assert_eq!(offer(&env), None);
    assert!(env.fails(Command::SignInDevice).contains("no Pro server"));

    // The owner sets one up: the next launch reads the list, and offers. Nothing is sent to it.
    list.name_server(Some(&server));
    let env = env.restart_with(described(&list, T0 + DAY_MS));
    assert_eq!(checked(&env, T0 + DAY_MS).state, CodeState::On);
    let pro = env.core.snapshot().pro;
    assert!(pro.active && pro.signs_in);
    assert_eq!(
        pro.sign_in,
        Some(ProSignIn {
            until_ms: T0 + DAY_MS + GRACE_MS,
            needed: false,
            prompt: true,
            signing_in: false,
            error: None,
            devices_in_use: None,
            code_needed: false,
        })
    );
    // Not Now: not shown by itself again, at the next launch either.
    env.run(
        Command::PutOffSignIn,
        |e| matches!(e, Event::Pro(p) if p.sign_in.as_ref().is_some_and(|offer| !offer.prompt)),
    );
    let env = env.restart_with(described(&list, T0 + 2 * DAY_MS));
    checked(&env, T0 + 2 * DAY_MS);
    let later = offer(&env).unwrap();
    assert_eq!((later.until_ms, later.prompt), (T0 + DAY_MS + GRACE_MS, false));
    assert!(server.server.requests().is_empty(), "nothing was sent unasked");

    // The person signs in, but another device has the code's one place: refused, saying how many,
    // and the code works on.
    server.sign_in_elsewhere(&code(), "ffffffffffffffffffffffffffffffff");
    let error = env.fails(Command::SignInDevice);
    assert!(error.contains("as many devices"), "{error}");
    let refused = offer(&env).unwrap();
    assert_eq!(
        (refused.error, refused.devices_in_use, refused.signing_in),
        (Some(CodeError::Limit), Some(1), false)
    );
    let pro = env.core.snapshot().pro;
    assert!(pro.active && pro.code_error.is_none() && !pro.entering);
    // Its place is free: this device is signed in, as the app described it, without the code.
    server.sign_out(&code(), "ffffffffffffffffffffffffffffffff");
    sign_in(&env);
    let status = env.core.snapshot().pro.code.clone().unwrap();
    assert!(status.signed_in && status.state == CodeState::On);
    let request = server.server.with_path("/v1/activate").pop().unwrap();
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["proof"], code().proof().to_hex());
    assert_eq!(
        (&body["platform"], &body["os"], &body["model"]),
        (
            &json!("linux"),
            &json!("Example Linux 24.04"),
            &json!("Example Laptop")
        )
    );
    assert!(!String::from_utf8_lossy(&request.body).contains("0CBND"));
    // From now on each launch asks the server, long past the 14 days.
    let reads_before = list.reads();
    let env = env.restart_with(described(&list, T0 + 40 * DAY_MS));
    let status = checked(&env, T0 + 40 * DAY_MS);
    assert!(status.signed_in && status.state == CodeState::On);
    assert_eq!(server.count("/v1/check"), 1);
    assert_eq!(list.reads(), reads_before);
}

#[test]
fn after_fourteen_days_pro_pauses_until_this_device_signs_in() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    let env = Env::with(described(&list, T0));
    enter(&env, CODE);
    list.name_server(Some(&server));
    let env = env.restart_with(described(&list, T0));
    code_until(&env, |_| env.core.snapshot().pro.sign_in.is_some());
    let env = env.restart_with(described(&list, T0 + GRACE_MS));
    assert!(!settled(&env, CodeState::Paused));
    let paused = offer(&env).unwrap();
    assert!(paused.needed && paused.prompt, "it was never seen");
    assert_eq!(env.core.snapshot().pro.source, ProSource::None);
    assert!(server.server.requests().is_empty());
    // The server is down: refused, saying why, and the list was looked at for another one.
    server.answer(ListMode::Status(503));
    let before = list.reads();
    let error = env.fails(Command::SignInDevice);
    assert!(error.contains("not available"), "{error}");
    assert_eq!(offer(&env).unwrap().error, Some(CodeError::Unavailable));
    assert_eq!(list.reads(), before + 1);
    server.answer(ListMode::Serve);
    sign_in(&env);
    assert!(env.core.snapshot().pro.active);
}

#[test]
fn a_code_missing_from_the_keystore_is_asked_for_again() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    let env = Env::with(described(&list, T0));
    enter(&env, CODE);
    assert!(until(Duration::from_secs(10), || {
        env.secrets.get("jellyfesh/~pro-code").unwrap().is_some()
    }));
    env.secrets.delete("jellyfesh/~pro-code").unwrap();
    list.name_server(Some(&server));
    let env = env.restart_with(described(&list, T0 + DAY_MS));
    code_until(&env, |_| env.core.snapshot().pro.sign_in.is_some());
    let error = env.fails(Command::SignInDevice);
    assert!(error.contains("enter it again"), "{error}");
    assert!(offer(&env).unwrap().code_needed);
    assert!(server.server.requests().is_empty());
    // Enter Code signs it in, as it does whenever a server is known.
    enter(&env, CODE);
    let pro = env.core.snapshot().pro;
    assert!(pro.code.clone().unwrap().signed_in && pro.sign_in.is_none());
    assert_eq!(server.count("/v1/activate"), 1);
}

#[test]
fn a_new_code_waits_for_the_sign_in_when_only_the_list_knew_the_server() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    list.name_server(Some(&server));
    let env = Env::with(described(&list, T0));
    assert!(!env.core.snapshot().pro.signs_in, "the list was never read");
    // Nobody was told what a sign-in sends: the code is kept, Pro stays off and nothing is sent.
    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Pro(p) if !p.entering && p.sign_in.is_some()),
    );
    let pro = env.core.snapshot().pro;
    assert!(!pro.active && pro.signs_in && pro.code_error.is_none());
    assert_eq!(pro.code.clone().unwrap().state, CodeState::Paused);
    let waits = pro.sign_in.clone().unwrap();
    assert!(waits.needed && waits.prompt && waits.until_ms == T0);
    assert!(server.server.requests().is_empty());
    // It waits over a restart.
    let env = env.restart_with(described(&list, T0 + DAY_MS));
    assert!(!settled(&env, CodeState::Paused));
    sign_in(&env);
    assert!(env.core.snapshot().pro.active);
    // Remove Code signs this device out, and the next code signs in at once: the server is known.
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Pro(p) if p.code.is_none()),
    );
    assert!(until(Duration::from_secs(10), || server.count("/v1/leave") == 1));
    assert!(env.core.snapshot().pro.signs_in);
    enter(&env, CODE);
    assert!(env.core.snapshot().pro.code.clone().unwrap().signed_in);
}

#[test]
fn a_server_that_is_gone_is_looked_up_in_the_list_and_another_one_is_offered_again() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    list.name_server(Some(&server));
    let env = Env::with(described(&list, T0));
    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Pro(p) if p.sign_in.is_some()),
    );
    sign_in(&env);
    // Down for a day: the grace period as before, and the list says it is still the server.
    server.answer(ListMode::Status(503));
    let before = list.reads();
    let env = env.restart_with(described(&list, T0 + DAY_MS));
    let status = failed(&env, CodeProblem::Unavailable);
    assert_eq!(status.state, CodeState::Unchecked);
    reads(&list, before + 1);
    // The owner starts another one, with its own key: nobody is locked out or signed in unasked.
    let other = ProServer::start(&[(&code(), None, None)], true);
    list.name_server(Some(&other));
    let env = env.restart_with(described(&list, T0 + 2 * DAY_MS));
    let status = checked(&env, T0 + 2 * DAY_MS);
    assert!(status.state == CodeState::On && !status.signed_in);
    let again = offer(&env).unwrap();
    assert_eq!((again.until_ms, again.prompt), (T0 + 2 * DAY_MS + GRACE_MS, true));
    assert!(other.server.requests().is_empty());
    sign_in(&env);
    assert_eq!(other.count("/v1/activate"), 1);
    // The owner stops using one: the list decides alone again.
    other.answer(ListMode::Status(404));
    list.name_server(None);
    let env = env.restart_with(described(&list, T0 + 3 * DAY_MS));
    let status = checked(&env, T0 + 3 * DAY_MS);
    assert!(status.state == CodeState::On && !status.signed_in);
    let pro = env.core.snapshot().pro;
    assert!(pro.sign_in.is_none() && !pro.signs_in);
}

#[test]
fn pro_from_elsewhere_needs_no_sign_in() {
    let list = CodeList::start(&[&code()], true);
    let server = ProServer::start(&[(&code(), None, None)], true);
    let env = Env::with(described(&list, T0));
    enter(&env, CODE);
    list.name_server(Some(&server));
    let env = env.restart_with(described(&list, T0 + DAY_MS));
    code_until(&env, |_| env.core.snapshot().pro.sign_in.is_some());
    // A Pro Preview build has Pro for everyone.
    let env = env.restart_with(|c| {
        described(&list, T0 + DAY_MS)(c);
        c.pro.preview = true;
    });
    checked(&env, T0 + DAY_MS);
    assert_eq!(offer(&env), None);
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
    if option_env!("JF_PRO_SERVER_URL").is_none_or(str::is_empty) {
        assert_eq!(build.server_url, None, "no server unless the build names one");
        assert!(!build.has_server());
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

/// The mini player's window (ADR-0049) follows its settings in the look, also when nothing else
/// changes; hiding at the screen's edge is on and waits for Pro.
#[test]
fn the_mini_players_window_follows_its_settings_and_hides_with_pro() {
    use jf_core::{MiniPlayerLayout, MiniPlayerSettings, MiniPlayerSize};
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    let settings = (*env.core.snapshot().settings).clone();
    assert!(settings.mini_player.hide_at_edge, "it is on by default");
    let first = env.core.snapshot().look.mini_window;
    assert_eq!((first.width, first.height), (340.0, 122.0));
    assert!(!first.hide_at_edge, "and does nothing without Pro");

    let with = |mini_player: MiniPlayerSettings| Command::SetSettings {
        settings: Settings {
            mini_player,
            ..settings.clone()
        },
    };
    let bar = MiniPlayerSettings {
        layout: MiniPlayerLayout::Bar,
        size: MiniPlayerSize::Large,
        ..settings.mini_player
    };
    env.run(
        with(bar),
        |e| matches!(e, Event::Look(l) if (l.mini_window.width, l.mini_window.height) == (520.0, 64.0)),
    );
    env.run(
        with(MiniPlayerSettings {
            show_lyrics_line: false,
            ..bar
        }),
        |e| matches!(e, Event::Look(l) if !l.mini_window.lyrics_line),
    );

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Look(l) if l.mini_window.hide_at_edge),
    );
    env.run(
        with(MiniPlayerSettings {
            hide_at_edge: false,
            ..bar
        }),
        |e| matches!(e, Event::Look(l) if !l.mini_window.hide_at_edge),
    );
}

/// A look plugin of API 1.7 with shortcut keys (ADR-0052), as Customize has them.
const KEYS_SCHEMA: &str = r#"{
    "type": "object",
    "properties": {
        "look": { "type": "string", "maxLength": 4096, "default": "{}" },
        "nan_glass": { "type": "boolean", "default": false },
        "like_key": { "type": "string", "format": "shortcut", "x-jf-command": "like", "default": "" },
        "play_key": { "type": "string", "format": "shortcut", "x-jf-command": "play_pause", "default": "" }
    }
}"#;

/// Recorded keys (ADR-0052) count while Pro is active, as the plugin's other settings do; without
/// it the app has its own. The settings form asks the core about the key pressed in it.
#[test]
fn recorded_shortcut_keys_follow_pro() {
    let list = CodeList::start(&[&code()], true);
    let env = Env::with(list.direct(T0));
    let manifest = look_manifest().replace("api_version = \"1.2\"", "api_version = \"1.7\"");
    env.install_with_schema("appearance", &manifest, LOOK, KEYS_SCHEMA);
    env.settings(LOOK, json!({ "like_key": "Ctrl+Shift+K" }));
    let own = jf_core::LookSnapshot::defaults(0).shortcuts;
    let space = PressedKey {
        key: " ".into(),
        ..PressedKey::default()
    };
    let recorded = PressedKey {
        ctrl: true,
        shift: true,
        key: "k".into(),
        ..PressedKey::default()
    };
    assert_eq!(
        env.core.snapshot().look.shortcuts,
        own,
        "the app's own without Pro"
    );
    assert_eq!(env.core.shortcut_for(&recorded, false), None);
    assert_eq!(
        env.core.shortcut_for(&space, false),
        Some(ShortcutCommand::PlayPause)
    );
    assert_eq!(
        env.core.shortcut_for(&space, true),
        None,
        "a text field has the key"
    );

    env.run(
        Command::EnterCode { code: CODE.into() },
        |e| matches!(e, Event::Look(l) if l.customized),
    );
    assert_eq!(
        env.core.shortcut_for(&recorded, false),
        Some(ShortcutCommand::Like)
    );
    let look = env.core.snapshot().look;
    let changed: Vec<_> = look.shortcuts.iter().filter(|s| s.changed).collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        (changed[0].command, changed[0].chords[0].text.as_str()),
        (ShortcutCommand::Like, "Ctrl+Shift+K")
    );

    // The form's rows, with the settings as the form has them.
    let rows = env.core.plugin_shortcuts(LOOK, r#"{ "play_key": "none" }"#);
    let settings: Vec<_> = rows.iter().map(|r| r.setting.as_str()).collect();
    assert_eq!(settings, ["play_key", "like_key"], "in the commands' order");
    assert!(rows[0].shortcut.chords.is_empty() && rows[0].shortcut.changed);
    assert!(rows[1].shortcut.chords.is_empty() && !rows[1].shortcut.changed);
    assert!(env.core.plugin_shortcuts("org.example.missing", "{}").is_empty());
    // A key pressed in it: Play or Pause has the space bar, and Replace takes it.
    let pressed = ShortcutChoice::Press { key: space.clone() };
    let answer = env
        .core
        .choose_shortcut(LOOK, "{}", ShortcutCommand::Like, &pressed);
    let ShortcutAnswer::InUse { by, changes, .. } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(by, ShortcutCommand::PlayPause);
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].setting.as_str(), changes[0].value.as_str()),
        ("like_key", "Space")
    );
    assert_eq!(
        env.core
            .choose_shortcut("org.example.missing", "{}", ShortcutCommand::Like, &pressed),
        ShortcutAnswer::Cancelled
    );

    // Saved, it is Like's everywhere, and Play or Pause goes without it.
    let id = env.core.send(Command::SetPluginSettings {
        id: LOOK.into(),
        settings_json: json!({ "like_key": "Space" }).to_string(),
    });
    wait_for(&env.events, Duration::from_secs(20), |e| {
        assert!(!matches!(e, Event::CommandFailed { id: failed, .. } if *failed == id));
        matches!(e, Event::Look(l) if !has_key(l, ShortcutCommand::PlayPause, "Space"))
    });
    assert_eq!(env.core.shortcut_for(&space, false), Some(ShortcutCommand::Like));
    // Without Pro, the app's own again.
    env.run(
        Command::RemoveCode,
        |e| matches!(e, Event::Look(l) if !l.customized),
    );
    assert_eq!(env.core.snapshot().look.shortcuts, own);
    assert_eq!(
        env.core.shortcut_for(&space, false),
        Some(ShortcutCommand::PlayPause)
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
