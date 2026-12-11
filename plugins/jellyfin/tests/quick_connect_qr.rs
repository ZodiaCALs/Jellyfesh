//! Quick Connect's QR code (plugin API 1.5, `code-link`; ADR-0036): the real
//! component in the real plugin host, against the mock Jellyfin server (see
//! `mock/mod.rs`; its data is invented). Beside the code, the step carries
//! the server's web client at its Quick Connect page with the code filled
//! in, built from the address the person entered; an address only this
//! device can open gets no QR code, and the code works either way. No live
//! Jellyfin server or phone was available for these tests.

mod mock;

use std::path::Path;

use jf_plugin_host::{AuthKind, AuthStep};
use jf_plugin_testkit::*;
use mock::Mock;
use serde_json::json;

const ID: &str = "org.jellyfesh.jellyfin";

/// The plugin, installed and pointed at `server_url`.
fn install(env: &Env, server_url: &str) {
    env.install_crate(Path::new(env!("CARGO_MANIFEST_DIR")), "jf-jellyfin");
    env.settings(ID, json!({ "server_url": server_url }));
}

/// The test server's port.
fn port(server: &TestServer) -> String {
    server.url().rsplit(':').next().unwrap().to_string()
}

/// The code and QR code of the next step, which must show a code.
fn shown(flow: &jf_plugin_host::AuthFlow) -> (String, Option<String>) {
    match next_step(flow) {
        AuthStep::ShowCode { code, qr, .. } => (code, qr),
        other => panic!("expected a code, got {other:?}"),
    }
}

fn digits(code: &str) -> String {
    code.chars().filter(char::is_ascii_digit).collect()
}

#[test]
fn the_code_comes_with_a_qr_code_of_the_quick_connect_page() {
    let server = Mock::default().start();
    // The server as the person's devices know it: by name, on the network.
    let env = Env::with_names(&[("jellyfin.test", "127.0.0.1")]);
    let base = format!("http://jellyfin.test:{}", port(&server));
    // People often paste the address of a page of the web app.
    install(&env, &format!("{base}/web/#/home"));
    let flow = login(&env.host, ID, AuthKind::Qr);
    let (code, qr) = shown(&flow);
    let page = format!("{base}/web/#/quickconnect?code={}", digits(&code));
    assert_eq!(qr.as_deref(), Some(page.as_str()));
    assert_eq!(digits(&code).len(), 6, "{code:?}");
    // Still waiting: the same code and page.
    assert_eq!(shown(&flow), (code.clone(), Some(page)));
    server.approve(&code, "alice");
    assert_eq!(
        final_step(&flow),
        AuthStep::Done {
            account: "alice".into()
        }
    );
    // Asking for the page took no request to the server.
    assert_eq!(server.count("/QuickConnect/Initiate"), 1);
    assert!(
        server
            .requests()
            .iter()
            .all(|r| !r.path().to_ascii_lowercase().starts_with("/web")),
        "the plugin never opens the page itself"
    );
}

#[test]
fn an_address_of_this_device_gets_no_qr_code() {
    let server = Mock::default().start();
    for address in [server.url(), format!("http://localhost:{}", port(&server))] {
        let env = Env::new();
        install(&env, &address);
        let flow = login(&env.host, ID, AuthKind::Qr);
        let (code, qr) = shown(&flow);
        assert_eq!(qr, None, "{address}");
        server.approve(&code, "alice");
        assert_eq!(
            final_step(&flow),
            AuthStep::Done {
                account: "alice".into()
            },
            "{address}"
        );
    }
}
