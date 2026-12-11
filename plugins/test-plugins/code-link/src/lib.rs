//! A test plugin for the API 1.5 export `code-link`: a `qr` login that shows
//! a code to type elsewhere, as Jellyfin's Quick Connect does, and the page
//! where that code goes. The test server named by `server_url` decides
//! everything: `GET /code` gives the code and how `code-link` behaves
//! (`mode`), `GET /approved` whether the person approved it (or a new code).
//! Each `code-link` call first reports itself with `GET /linked?code=…`.
//!
//! Modes: `ok` (a page on the server), `none`, `error`, `outside` (a page on
//! another host), `credentials` (a user name and password in the page),
//! `huge` (an overlong page), `script` (a `javascript:` page), `loop` (spins
//! until the CPU budget stops it), `trap` (panics) and `wait` (waits for the
//! server past the deadline).

use std::cell::RefCell;

use jf_plugin_sdk::prelude::*;
use serde::Deserialize;

struct CodeLink;

thread_local! {
    static SERVER: RefCell<String> = const { RefCell::new(String::new()) };
}

fn server() -> String {
    SERVER.with(|s| s.borrow().trim_end_matches('/').to_string())
}

/// What `GET /code` and `GET /approved` answer.
#[derive(Deserialize)]
struct Shown {
    code: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    approved: bool,
}

fn show(shown: Shown) -> FlowStep {
    FlowStep::new(Step::ShowCode(CodeDisplay {
        code: shown.code,
        hint: "Enter it in the test app".into(),
        expires_at_ms: Some(clock::now_utc_ms() + 60_000),
    }))
    .state(shown.mode)
    .poll_after_ms(200)
}

impl Plugin for CodeLink {
    fn capabilities() -> Vec<Capability> {
        vec![Capability::Auth, Capability::Search]
    }

    fn settings_changed(settings: &serde_json::Value) -> Result<()> {
        let url = settings
            .get("server_url")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        SERVER.with(|s| *s.borrow_mut() = url);
        Ok(())
    }

    fn auth_begin(flow: Flow) -> Result<FlowStep> {
        if flow.kind != AuthKind::Qr {
            return Ok(FlowStep::failed("only codes here"));
        }
        let shown: Shown = http::Request::get(format!("{}/code", server())).send_json()?;
        Ok(show(shown))
    }

    fn auth_poll(flow: Flow) -> Result<FlowStep> {
        let mut shown: Shown = http::Request::get(format!("{}/approved", server())).send_json()?;
        if shown.approved {
            return Ok(FlowStep::done("Code User"));
        }
        shown.mode = flow.state;
        Ok(show(shown))
    }

    fn code_link(code: String, state: String) -> Result<Option<String>> {
        let digits: String = code.chars().filter(char::is_ascii_digit).collect();
        http::Request::get(format!("{}/linked?code={digits}", server())).send()?;
        let page = format!("{}/approve?code={digits}", server());
        Ok(match state.as_str() {
            "ok" => Some(page),
            "none" => None,
            "error" => return Err(PluginError::service("no page for this code")),
            "outside" => Some(format!("https://elsewhere.example.com/approve?code={digits}")),
            "credentials" => Some(page.replacen("://", "://ada:secret@", 1)),
            "huge" => Some(format!("{page}&pad={}", "a".repeat(5000))),
            "script" => Some(format!("javascript:alert({digits})")),
            "loop" => {
                let mut n: u64 = 0;
                loop {
                    n = std::hint::black_box(n.wrapping_add(1));
                }
            }
            "trap" => panic!("code-link trapped on purpose"),
            "wait" => {
                http::Request::get(format!("{}/slow", server())).send()?;
                Some(page)
            }
            other => return Err(PluginError::invalid_input(format!("unknown mode {other:?}"))),
        })
    }
}

jf_plugin_sdk::export_plugin!(CodeLink);
