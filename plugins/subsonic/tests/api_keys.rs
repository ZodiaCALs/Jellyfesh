//! Signing in with an OpenSubsonic API key (`apiKeyAuthentication`, in
//! Navidrome since 0.65.0): the real component in the real plugin host,
//! against a small server written here (its answers are invented; no live
//! Navidrome 0.65 was available). The extension detected or not, the shape
//! of a key's requests (`apiKey`, never `u`), and errors 42, 43 and 44 in
//! words, with the server's `helpUrl` when it gives one.

use std::path::Path;
use std::sync::{Arc, Mutex};

use jf_plugin_host::{AuthKind, AuthStep, CallError, PluginError};
use jf_plugin_testkit::*;
use serde_json::{Value, json};

const ID: &str = "org.jellyfesh.subsonic";
const KEY: &str = "jf-test-key-0001";
const HELP: &str = "https://music.example/settings/players";

/// How the server answers a request signed with an API key.
#[derive(Clone)]
enum Refusal {
    /// It does not: it answers.
    None,
    /// `{"code": …, "message": …, "helpUrl": …}`.
    Error(i64, &'static str, Option<&'static str>),
}

/// A server like Navidrome 0.65: OpenSubsonic, API keys when `keys`.
struct Server {
    server: TestServer,
    refusal: Arc<Mutex<Refusal>>,
}

fn envelope(status: &str, extra: Value) -> Value {
    let mut body = json!({
        "status": status, "version": "1.16.1", "type": "navidrome",
        "serverVersion": "0.65.0 (test)", "openSubsonic": true
    });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().cloned().unwrap_or_default());
    json!({ "subsonic-response": body })
}

fn start(keys: bool) -> Server {
    let refusal = Arc::new(Mutex::new(Refusal::None));
    let shared = refusal.clone();
    let server = TestServer::start(move |request| {
        let method = request
            .path()
            .trim_start_matches("/rest/")
            .trim_end_matches(".view")
            .to_string();
        let ok = |extra: Value| Response::json(&envelope("ok", extra));
        if method == "getOpenSubsonicExtensions" {
            let mut list = vec![json!({ "name": "transcodeOffset", "versions": [1] })];
            if keys {
                list.push(json!({ "name": "apiKeyAuthentication", "versions": [1] }));
            }
            return ok(json!({ "openSubsonicExtensions": list }));
        }
        if let Refusal::Error(code, message, help) = shared.lock().unwrap().clone() {
            let mut error = json!({ "code": code, "message": message });
            if let Some(help) = help {
                error["helpUrl"] = help.into();
            }
            return Response::json(&envelope("failed", json!({ "error": error })));
        }
        match (request.param("apiKey"), request.param("u")) {
            (Some(_), Some(_)) => Response::json(&envelope(
                "failed",
                json!({ "error": { "code": 43, "message": "Multiple conflicting authentication mechanisms provided" } }),
            )),
            (Some(key), None) if key == KEY => match method.as_str() {
                "ping" => ok(json!({})),
                "tokenInfo" => ok(json!({ "tokenInfo": { "username": "alice" } })),
                "search3" => ok(json!({ "searchResult3": {} })),
                _ => ok(json!({})),
            },
            _ => Response::json(&envelope(
                "failed",
                json!({ "error": { "code": 44, "message": "Invalid API key" } }),
            )),
        }
    });
    Server { server, refusal }
}

fn env_for(server: &Server) -> Env {
    let env = Env::new();
    env.install_crate(Path::new(env!("CARGO_MANIFEST_DIR")), "jf-subsonic");
    env.settings(ID, json!({ "server_url": server.server.url() }));
    env
}

/// The message of the login after entering `key`.
fn sign_in_with(env: &Env, key: &str) -> AuthStep {
    let flow = login(&env.host, ID, AuthKind::ApiKey);
    let AuthStep::AskFields { fields: form } = next_step(&flow) else {
        panic!("expected the API key form");
    };
    assert_eq!(form.len(), 1);
    assert!(form[0].secret && form[0].name == "api-key");
    flow.submit(fields(&[("api-key", key)]));
    final_step(&flow)
}

fn failed(step: AuthStep) -> String {
    match step {
        AuthStep::Failed { message } => message,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn the_extension_is_detected_or_not() {
    // Listed: the API key form, with Navidrome's place for keys.
    let with = start(true);
    let env = env_for(&with);
    let flow = login(&env.host, ID, AuthKind::ApiKey);
    let AuthStep::AskFields { fields: form } = next_step(&flow) else {
        panic!("expected the API key form");
    };
    let help = form[0].help.clone().unwrap_or_default();
    assert!(help.contains("Players & API keys"), "{help}");
    flow.cancel();

    // Not listed: no form, and the password sign-in is named instead.
    let without = start(false);
    let env = env_for(&without);
    let flow = login(&env.host, ID, AuthKind::ApiKey);
    let message = failed(final_step(&flow));
    assert!(message.contains("does not offer API keys"), "{message}");
    assert!(message.contains("user name and password"), "{message}");
    assert_eq!(without.server.count("/rest/ping.view"), 0, "no key was tried");
}

#[test]
fn a_key_is_sent_as_api_key_and_never_with_a_user_name() {
    let server = start(true);
    let env = env_for(&server);
    assert_eq!(
        sign_in_with(&env, KEY),
        AuthStep::Done {
            account: "alice".into()
        }
    );
    recv(env.host.search(ID, "polar", kinds(&[]), page(5))).unwrap();
    let signed: Vec<_> = server
        .server
        .requests()
        .into_iter()
        .filter(|r| r.path() != "/rest/getOpenSubsonicExtensions.view")
        .collect();
    assert!(signed.len() >= 3, "ping, tokenInfo and search3");
    for request in signed {
        assert_eq!(
            request.param("apiKey").as_deref(),
            Some(KEY),
            "{}",
            request.target
        );
        for absent in ["u", "t", "s", "p"] {
            assert!(
                request.param(absent).is_none(),
                "{} carries {absent}",
                request.target
            );
        }
        assert_eq!(request.param("c").as_deref(), Some("Jellyfesh"));
        assert_eq!(request.param("f").as_deref(), Some("json"));
    }
    assert!(env.secrets.any_value_contains(KEY), "the key is in the keystore");
    assert!(env.files_containing(KEY).is_empty(), "and not on disk");
}

#[test]
fn error_44_says_the_key_is_not_valid() {
    let server = start(true);
    let env = env_for(&server);
    let message = failed(sign_in_with(&env, "jf-test-key-typo"));
    assert!(message.contains("did not accept this API key"), "{message}");
    assert!(message.contains("revoked"), "{message}");
    assert!(!message.contains("More:"), "no helpUrl, no link: {message}");
    assert!(env.secrets.keys().is_empty());

    *server.refusal.lock().unwrap() = Refusal::Error(44, "Invalid API key", Some(HELP));
    let message = failed(sign_in_with(&env, KEY));
    assert!(message.contains("did not accept this API key"), "{message}");
    assert!(message.ends_with(&format!(" More: {HELP}")), "{message}");
}

#[test]
fn error_42_says_keys_are_not_accepted_with_the_help_link() {
    let server = start(true);
    let env = env_for(&server);
    *server.refusal.lock().unwrap() =
        Refusal::Error(42, "Provided authentication mechanism not supported", Some(HELP));
    let message = failed(sign_in_with(&env, KEY));
    assert!(message.contains("does not accept API keys"), "{message}");
    assert!(message.contains("user name and password"), "{message}");
    assert!(message.ends_with(&format!(" More: {HELP}")), "{message}");
    assert!(env.secrets.keys().is_empty());
}

#[test]
fn error_43_says_two_kinds_of_sign_in_arrived() {
    let server = start(true);
    let env = env_for(&server);
    *server.refusal.lock().unwrap() = Refusal::Error(
        43,
        "Multiple conflicting authentication mechanisms provided",
        Some(HELP),
    );
    let message = failed(sign_in_with(&env, KEY));
    assert!(message.contains("two kinds of sign-in"), "{message}");
    assert!(message.contains("proxy"), "{message}");
    assert!(message.ends_with(&format!(" More: {HELP}")), "{message}");

    // Signed in, then something on the way adds a user name: said in words.
    *server.refusal.lock().unwrap() = Refusal::None;
    assert!(matches!(sign_in_with(&env, KEY), AuthStep::Done { .. }));
    *server.refusal.lock().unwrap() = Refusal::Error(
        43,
        "Multiple conflicting authentication mechanisms provided",
        None,
    );
    match recv(env.host.search(ID, "polar", kinds(&[]), page(5))) {
        Err(CallError::Plugin(PluginError::Service(text))) => {
            assert!(text.contains("two kinds of sign-in"), "{text}");
        }
        other => panic!("expected the server's refusal in words, got {other:?}"),
    }
}

#[test]
fn a_help_url_that_is_not_a_web_address_is_left_out() {
    let server = start(true);
    let env = env_for(&server);
    *server.refusal.lock().unwrap() = Refusal::Error(44, "Invalid API key", Some("javascript:alert(1)"));
    let message = failed(sign_in_with(&env, KEY));
    assert!(!message.contains("javascript"), "{message}");
    assert!(!message.contains("More:"), "{message}");
}
