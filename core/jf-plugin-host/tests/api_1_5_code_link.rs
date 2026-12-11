//! Plugin API 1.5 (ADR-0036): a login that shows a code to type elsewhere
//! asks a plugin whose manifest has `[qr] code_link = true` for the page
//! where the code goes, once per code, and the step carries that page for a
//! QR code. Pages off the allowlist, with a user name and password, too long
//! or not http(s) are left out; a plugin that fails, traps, spins or waits
//! there loses only the QR code, and the login goes on.

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use jf_plugin_host::{AuthFlow, AuthKind, AuthStep, HostError};
use serde_json::json;

const ID: &str = "org.jellyfesh.test.codelink";

/// The code-link plugin as API 1.5; `code_link` adds `[qr] code_link = true`.
fn code_link_manifest(id: &str, code_link: bool) -> String {
    let text = manifest(id, &["auth", "search"], &["qr"], &["${settings.server_url}"], 20)
        .replace("api_version = \"1.0\"", "api_version = \"1.5\"");
    if code_link {
        text + "\n[qr]\ncode_link = true\n"
    } else {
        text
    }
}

/// What the test server shows and says.
struct Script {
    code: String,
    mode: String,
    approved: bool,
}

/// A server for the plugin, with `code-link` behaving as `mode`.
fn server(mode: &str) -> (TestServer, Arc<Mutex<Script>>) {
    let script = Arc::new(Mutex::new(Script {
        code: "482 913".into(),
        mode: mode.into(),
        approved: false,
    }));
    let shared = script.clone();
    let server = TestServer::start(move |request| {
        let script = shared.lock().unwrap();
        match request.path() {
            "/code" => Response::json(json!({ "code": script.code, "mode": script.mode })),
            "/approved" => Response::json(json!({ "code": script.code, "approved": script.approved })),
            "/linked" => Response::new(204, ""),
            "/slow" => {
                let mut response = Response::new(200, "late");
                response.delay = Duration::from_secs(8);
                response
            }
            _ => Response::new(404, ""),
        }
    });
    (server, script)
}

/// A host with the plugin installed and pointed at `server`.
fn env_for(server: &TestServer, code_link: bool) -> Env {
    let env = Env::new();
    env.install(
        "code-link",
        &code_link_manifest(ID, code_link),
        ID,
        Some(&server.url()),
    );
    env
}

fn next(flow: &AuthFlow) -> AuthStep {
    flow.steps()
        .recv_timeout(Duration::from_secs(20))
        .expect("a login step within 20 s")
}

/// The code and page of the next step, which must show a code.
fn shown(flow: &AuthFlow) -> (String, Option<String>) {
    match next(flow) {
        AuthStep::ShowCode { code, qr, .. } => (code, qr),
        other => panic!("expected a code, got {other:?}"),
    }
}

/// Approves the code and waits for the login to end.
fn approve(flow: &AuthFlow, script: &Mutex<Script>) -> AuthStep {
    script.lock().unwrap().approved = true;
    loop {
        let step = next(flow);
        if step.is_final() {
            return step;
        }
    }
}

fn done() -> AuthStep {
    AuthStep::Done {
        account: "Code User".into(),
    }
}

#[test]
fn a_code_gets_its_page_once_and_a_new_code_a_new_one() {
    let (server, script) = server("ok");
    let env = env_for(&server, true);
    let flow = env.host.begin_auth(ID, AuthKind::Qr).unwrap();
    let page = format!("{}/approve?code=482913", server.url());
    assert_eq!(shown(&flow), ("482 913".to_string(), Some(page.clone())));
    // Polled twice more: the same page, and the plugin is not asked again.
    assert_eq!(shown(&flow).1.as_deref(), Some(page.as_str()));
    assert_eq!(shown(&flow).1.as_deref(), Some(page.as_str()));
    assert_eq!(server.count("/linked"), 1);

    // The service moves on to a new code: it gets its own page.
    script.lock().unwrap().code = "105 377".into();
    let started = Instant::now();
    let renewed = loop {
        let (code, qr) = shown(&flow);
        if code == "105 377" {
            break qr;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the new code never came"
        );
    };
    assert_eq!(renewed, Some(format!("{}/approve?code=105377", server.url())));
    assert_eq!(server.count("/linked"), 2);
    assert_eq!(approve(&flow, &script), done());
    assert_eq!(env.host.plugin(ID).unwrap().account.as_deref(), Some("Code User"));
}

#[test]
fn pages_the_host_cannot_show_are_left_out() {
    for mode in ["none", "error", "outside", "credentials", "huge", "script"] {
        let (server, script) = server(mode);
        let env = env_for(&server, true);
        let flow = env.host.begin_auth(ID, AuthKind::Qr).unwrap();
        assert_eq!(shown(&flow), ("482 913".to_string(), None), "{mode}");
        assert_eq!(shown(&flow).1, None, "{mode}: polled");
        assert_eq!(server.count("/linked"), 1, "{mode}: asked once");
        assert_eq!(approve(&flow, &script), done(), "{mode}");
    }
}

#[test]
fn a_page_that_spins_traps_or_waits_only_loses_its_qr_code() {
    // Production CPU budget (200 ms) and the tests' 3 s deadline for calls.
    for (mode, at_most) in [
        ("loop", Duration::from_secs(3)),
        ("trap", Duration::from_secs(3)),
        ("wait", Duration::from_secs(7)),
    ] {
        let (server, script) = server(mode);
        let env = env_for(&server, true);
        let started = Instant::now();
        let flow = env.host.begin_auth(ID, AuthKind::Qr).unwrap();
        assert_eq!(shown(&flow), ("482 913".to_string(), None), "{mode}");
        let took = started.elapsed();
        assert!(took < at_most, "{mode} took {took:?}");
        if mode == "wait" {
            assert!(took >= Duration::from_secs(2), "{mode} stopped early: {took:?}");
        }
        // A fresh instance goes on polling, and the code keeps its answer.
        assert_eq!(shown(&flow).1, None, "{mode}");
        assert_eq!(server.count("/linked"), 1, "{mode}");
        assert_eq!(approve(&flow, &script), done(), "{mode}");
        assert!(env.host.plugin(ID).unwrap().enabled, "{mode}: one strike");
    }
}

#[test]
fn without_code_link_in_the_manifest_the_plugin_is_never_asked() {
    let (server, script) = server("ok");
    let env = env_for(&server, false);
    let flow = env.host.begin_auth(ID, AuthKind::Qr).unwrap();
    assert_eq!(shown(&flow), ("482 913".to_string(), None));
    assert_eq!(shown(&flow).1, None);
    assert_eq!(approve(&flow, &script), done());
    assert_eq!(server.count("/linked"), 0);
}

#[test]
fn a_component_without_the_export_cannot_declare_it() {
    // Built against a frozen copy of WIT 1.3, which has no code-link.
    let env = Env::new();
    let id = "org.jellyfesh.test.oldlink";
    let path = package(
        &env.incoming(),
        "old.jfpkg",
        &code_link_manifest(id, true),
        component("compat-1-3"),
        true,
    );
    match env.host.install(&path) {
        Err(HostError::Incompatible(message)) => {
            assert!(message.contains("[qr] code_link"), "{message}");
        }
        other => panic!("expected the install to be refused, got {other:?}"),
    }
    // Without the declaration it installs: the export is never looked up.
    let path = package(
        &env.incoming(),
        "old.jfpkg",
        &code_link_manifest(id, false),
        component("compat-1-3"),
        true,
    );
    env.host.install(&path).unwrap();
}
