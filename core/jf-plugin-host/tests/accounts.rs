//! Several accounts per plugin (ADR-0029 §1): each account's secrets, kv
//! values and memory stay its own, a login adding an account leaves the
//! active one usable, signing out one keeps the others, and the single
//! account of an earlier version becomes the first.

mod common;

use std::time::Duration;

use common::*;
use jf_plugin_host::{AuthKind, AuthStep, FieldValue, PluginHost, SecretStore};
use serde_json::json;

/// Any user signs in with password "pw" and gets the token `tok-<name>`.
fn server() -> TestServer {
    TestServer::start(|request| match request.path() {
        "/login" if request.form("password").as_deref() == Some("pw") => {
            let user = request.form("username").unwrap_or_default();
            Response::json(json!({ "token": format!("tok-{user}") }))
        }
        "/login" => Response::new(401, "no"),
        "/logout" => Response::new(200, "bye"),
        _ => Response::new(404, "not found"),
    })
}

fn env() -> (Env, TestServer) {
    let env = Env::new();
    let server = server();
    env.install("echo", &echo_manifest(), ECHO, Some(&server.url()));
    (env, server)
}

fn next(flow: &jf_plugin_host::AuthFlow) -> AuthStep {
    flow.steps()
        .recv_timeout(Duration::from_secs(10))
        .expect("no login step within 10 s")
}

fn sign_in(host: &PluginHost, user: &str, adding: bool) {
    let flow = if adding {
        host.begin_auth_adding(ECHO, AuthKind::PasswordExchange)
    } else {
        host.begin_auth(ECHO, AuthKind::PasswordExchange)
    }
    .unwrap();
    let _form = next(&flow);
    flow.submit(vec![
        FieldValue {
            name: "username".into(),
            value: user.into(),
        },
        FieldValue {
            name: "password".into(),
            value: "pw".into(),
        },
    ]);
    assert_eq!(next(&flow), AuthStep::Done { account: user.into() });
}

fn ask(host: &PluginHost, command: &str) -> String {
    titles(host, ECHO, &format!("do:{command}")).join(",")
}

/// (id, name, active) of each listed account.
fn accounts(host: &PluginHost) -> Vec<(String, String, bool)> {
    host.plugin(ECHO)
        .unwrap()
        .accounts
        .into_iter()
        .map(|a| (a.id, a.name, a.active))
        .collect()
}

fn key(account: &str, name: &str) -> String {
    format!("jellyfesh/{ECHO}/{account}/{name}")
}

#[test]
fn accounts_keep_their_secrets_and_storage_apart() {
    let (env, _server) = env();
    sign_in(&env.host, "alice", false);
    assert_eq!(ask(&env.host, "secret-get"), "tok-alice");
    assert_eq!(ask(&env.host, "kv-put:from-alice"), "stored");

    sign_in(&env.host, "bob", true);
    assert_eq!(
        accounts(&env.host),
        vec![
            ("a1".into(), "alice".into(), false),
            ("a2".into(), "bob".into(), true)
        ]
    );
    assert_eq!(env.host.plugin(ECHO).unwrap().account.as_deref(), Some("bob"));
    // Bob sees neither Alice's token nor her kv value.
    assert_eq!(ask(&env.host, "secret-get"), "tok-bob");
    assert_eq!(ask(&env.host, "kv-read"), "none");
    assert_eq!(ask(&env.host, "kv-put:from-bob"), "stored");

    env.host.switch_account(ECHO, "a1").unwrap();
    assert_eq!(ask(&env.host, "secret-get"), "tok-alice");
    assert_eq!(ask(&env.host, "kv-read"), "from-alice");
    assert_eq!(env.host.plugin(ECHO).unwrap().account.as_deref(), Some("alice"));

    // Each account's secret under its own key; nothing plugin-wide.
    let keys = env.secrets.keys();
    assert!(
        keys.contains(&key("a1", "token")) && keys.contains(&key("a2", "token")),
        "{keys:?}"
    );
    assert!(!keys.contains(&format!("jellyfesh/{ECHO}/token")), "{keys:?}");
    assert!(env.host.switch_account(ECHO, "a9").is_err());
}

#[test]
fn switching_starts_a_fresh_instance() {
    let (env, _server) = env();
    sign_in(&env.host, "alice", false);
    sign_in(&env.host, "bob", true);
    assert_eq!(ask(&env.host, "memo:bob-was-here"), "kept");
    assert_eq!(ask(&env.host, "memo"), "bob-was-here");
    env.host.switch_account(ECHO, "a1").unwrap();
    // Alice's instance never saw what Bob's kept in memory.
    assert_eq!(ask(&env.host, "memo"), "");
}

#[test]
fn a_login_adding_an_account_leaves_the_active_one_usable() {
    let (env, _server) = env();
    sign_in(&env.host, "alice", false);
    let flow = env
        .host
        .begin_auth_adding(ECHO, AuthKind::PasswordExchange)
        .unwrap();
    let _form = next(&flow);
    // Meanwhile the plugin's calls use Alice's account.
    assert_eq!(ask(&env.host, "secret-get"), "tok-alice");
    assert_eq!(accounts(&env.host).len(), 1);
    flow.cancel();
    assert!(matches!(next(&flow), AuthStep::Failed { .. }));

    // The cancelled account left nothing behind.
    assert_eq!(accounts(&env.host), vec![("a1".into(), "alice".into(), true)]);
    assert!(env.secrets.keys().iter().all(|k| !k.contains("/a2/")));
    assert!(
        !env.dir
            .path()
            .join(format!("plugins/data/{ECHO}/accounts/a2"))
            .exists()
    );
    // A failed one neither.
    let flow = env
        .host
        .begin_auth_adding(ECHO, AuthKind::PasswordExchange)
        .unwrap();
    let _form = next(&flow);
    flow.submit(vec![FieldValue {
        name: "username".into(),
        value: "mallory".into(),
    }]);
    assert!(matches!(next(&flow), AuthStep::Failed { .. }));
    assert_eq!(accounts(&env.host).len(), 1);
    assert_eq!(ask(&env.host, "secret-get"), "tok-alice");
}

#[test]
fn signing_in_to_a_listed_account_again_replaces_it() {
    let (env, _server) = env();
    sign_in(&env.host, "alice", false);
    sign_in(&env.host, "alice", true);
    assert_eq!(accounts(&env.host), vec![("a2".into(), "alice".into(), true)]);
    assert!(env.secrets.keys().iter().all(|k| !k.contains("/a1/")));
    // Signing in again to the active account keeps it.
    sign_in(&env.host, "alice", false);
    assert_eq!(accounts(&env.host), vec![("a2".into(), "alice".into(), true)]);
}

#[test]
fn signing_out_of_one_account_keeps_the_others() {
    let (env, server) = env();
    sign_in(&env.host, "alice", false);
    sign_in(&env.host, "bob", true);
    assert_eq!(ask(&env.host, "kv-put:from-bob"), "stored");

    // Alice is not active: her logout runs in her account.
    recv(env.host.logout_account(ECHO, "a1")).unwrap();
    assert_eq!(server.count("/logout"), 1);
    assert_eq!(accounts(&env.host), vec![("a2".into(), "bob".into(), true)]);
    assert!(env.secrets.keys().iter().all(|k| !k.contains("/a1/")));
    assert_eq!(ask(&env.host, "secret-get"), "tok-bob");
    assert!(recv(env.host.logout_account(ECHO, "a1")).is_err());

    // `logout` signs out of the active account.
    recv(env.host.logout(ECHO)).unwrap();
    assert!(accounts(&env.host).is_empty());
    assert_eq!(env.host.plugin(ECHO).unwrap().account, None);
    assert!(env.secrets.keys().is_empty(), "{:?}", env.secrets.keys());
    assert!(
        !env.dir
            .path()
            .join(format!("plugins/data/{ECHO}/accounts/a2"))
            .exists()
    );
}

#[test]
fn the_single_account_of_an_earlier_version_becomes_the_first() {
    let (env, _server) = env();
    // What v0.0.9 left: one account, its secret and kv at the plugin's level.
    let data = env.dir.path().join(format!("plugins/data/{ECHO}"));
    let mut state: serde_json::Value =
        serde_json::from_slice(&std::fs::read(data.join("state.json")).unwrap()).unwrap();
    state["account"] = json!("alice");
    state["secret_names"] = json!(["token"]);
    std::fs::write(data.join("state.json"), state.to_string()).unwrap();
    // "from-before" in base64.
    std::fs::write(data.join("kv.json"), r#"{"mark":"ZnJvbS1iZWZvcmU="}"#).unwrap();
    let old = format!("jellyfesh/{ECHO}/token");
    env.secrets.set(&old, "tok-before").unwrap();

    let host = env.reopen();
    assert_eq!(accounts(&host), vec![("a1".into(), "alice".into(), true)]);
    assert_eq!(host.plugin(ECHO).unwrap().account.as_deref(), Some("alice"));
    // Its files moved at once.
    assert!(data.join("accounts/a1/kv.json").is_file() && !data.join("kv.json").exists());
    assert_eq!(ask(&host, "kv-read"), "from-before");
    // Its secret moves the first time it is used.
    assert!(env.secrets.keys().contains(&old));
    assert_eq!(ask(&host, "secret-get"), "tok-before");
    assert_eq!(env.secrets.keys(), vec![key("a1", "token")]);
    assert_eq!(ask(&host, "secret-get"), "tok-before");

    // Signing out deletes it wherever it is.
    recv(host.logout(ECHO)).unwrap();
    assert!(env.secrets.keys().is_empty());
}
