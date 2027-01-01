//! Signing in (`qr`): the person's own developer credentials first, then a
//! QR code for the NetEase Cloud Music app.
//!
//! 1. Without stored credentials, a form asks for the App ID and the RSA
//!    private key of the person's individual-developer registration. Both go
//!    to the keystore; the key is checked by signing a test string (the host
//!    signs, from the keystore) and never read back.
//! 2. A QR key (`qrcodekey/get/v2`, five minutes) shown as a QR code.
//! 3. Polls every 3 s: 801 waiting for a scan, 802 scanned (confirm in the
//!    app), 803 authorised with tokens, 800 expired (the statuses the official
//!    client reads, the same as the web player's). After 803 the profile is
//!    read; code 301 there means the account is not the App ID's creator.
//!
//! The sign-in never waits without end: any other status, or a code instead
//! of an answer, ends it with NetEase's code and message; a poll that gets no
//! answer, or the answer that NetEase is busy, keeps the step on screen, and
//! three in a row end it with the error;
//! a secret the keystore will not keep ends it saying so. Each poll's status
//! goes to the log at debug level (never a key or a token).

use jf_plugin_sdk::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::{self, APP_ID, Answer, PRIVATE_KEY, Session};

/// How long a QR code works, as the client asks for it.
const QR_SECONDS: u64 = 300;
/// The client's poll interval.
const POLL_MS: u32 = 3000;
/// Polls in a row without an answer before the sign-in ends.
pub const MAX_MISSES: u32 = 3;

/// Why NetEase answers 301 after a login, in the client's words and ours.
pub const NOT_THE_CREATOR: &str = "NetEase Cloud Music did not accept this account for this App ID: the account \
     that signs in must be the one that registered the App ID as a developer (请检查当前授权用户是否与开放平台appId创建者一致). \
     Sign in with that account, or use the App ID and key of your own registration.";

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// The QR key being shown, and what to show again while it waits.
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    expires_at_ms: u64,
    /// NetEase reported the scan (802): the wait for the confirmation shows.
    #[serde(default)]
    scanned: bool,
    /// Polls in a row that got no answer.
    #[serde(default)]
    misses: u32,
}

fn state(flow: &Flow) -> State {
    serde_json::from_str(&flow.state).unwrap_or_default()
}

fn ask(problem: Option<&str>) -> FlowStep {
    let mut key_help = "The RSA private key from the same console, with or without its BEGIN and END lines. It \
                        goes to your system's keystore; Jellyfesh signs requests with it there and never shows it \
                        again."
        .to_owned();
    if let Some(problem) = problem {
        key_help = format!("{problem} {key_help}");
    }
    FlowStep::new(Step::AskFields(vec![
        FieldSpec {
            help: Some(
                "From your own individual developer registration on NetEase Cloud Music's open platform \
                 (developer.music.163.com). Each person registers their own; Jellyfesh has none to share."
                    .into(),
            ),
            ..FieldSpec::text("app-id", "App ID")
        },
        FieldSpec {
            help: Some(key_help),
            ..FieldSpec::secret("private-key", "Private Key")
        },
    ]))
    .state("{}")
}

fn encoded(state: &State) -> Result<String> {
    serde_json::to_string(state).map_err(|e| PluginError::internal(e.to_string()))
}

fn show(state: &State) -> Result<FlowStep> {
    Ok(FlowStep::new(Step::ShowQr(QrCode {
        data: state.url.clone(),
        hint: Some("Scan with the NetEase Cloud Music app, signed in to your developer account.".into()),
        expires_at_ms: Some(state.expires_at_ms),
    }))
    .state(encoded(state)?)
    .poll_after_ms(POLL_MS))
}

/// Scanned: waiting for the confirmation in the app.
fn confirm(state: &State) -> Result<FlowStep> {
    Ok(FlowStep::new(Step::Waiting(
        "Scanned. Confirm the sign-in in the NetEase Cloud Music app.".into(),
    ))
    .state(encoded(state)?)
    .poll_after_ms(POLL_MS))
}

/// The step on screen again after a poll without an answer.
fn again(state: &State) -> Result<FlowStep> {
    if state.scanned {
        confirm(state)
    } else {
        show(state)
    }
}

/// A secret the keystore would not keep, in words. `error` is the host's
/// (on Windows before Jellyfesh v0.1.1, a key or tokens longer than one
/// Credential Manager entry).
pub fn not_kept(what: &str, error: &PluginError) -> String {
    let detail = match error {
        PluginError::Internal(text) => text
            .strip_prefix("storage unavailable: ")
            .unwrap_or(text)
            .to_owned(),
        other => format!("{other:?}"),
    };
    format!(
        "Jellyfesh could not keep {what} in your system's keystore ({detail}), so the sign-in stopped. Start \
         again; if it happens again, send the app's log."
    )
}

/// A code instead of an answer, with NetEase's code and its words.
fn refusal(number: i64, message: &str) -> String {
    let message = message.trim().trim_end_matches(['.', '。']);
    let code = match message {
        "" => number.to_string(),
        said => format!("{number}: {said}"),
    };
    format!("NetEase Cloud Music stopped the sign-in (code {code}).")
}

/// Why the first request of a sign-in may be refused through no fault of
/// the person's: independent developers' tests against the live service
/// (not verified here) found that NetEase's open platform answered only
/// requests that identify as NetEase's own command-line client. Jellyfesh
/// identifies as itself and never as that client (ADR-0036), and says so.
const OWN_CLIENT_ONLY: &str = "Other developers report that NetEase's open platform may answer only NetEase's \
     own command-line client. Jellyfesh signs in as itself and does not pretend to be that client, so \
     signing in may not work until NetEase allows other apps.";

/// The message when NetEase gives no QR code: its own words, then why.
fn no_code(detail: &str) -> String {
    let refused = format!("NetEase Cloud Music did not give a sign-in code ({detail}).");
    format!("{refused} {OWN_CLIENT_ONLY}")
}

/// Asks NetEase for a QR key and shows it.
fn new_code() -> Result<FlowStep> {
    let answer = match api::get(
        api::QR_KEY,
        &json!({ "type": 2, "expiredKey": QR_SECONDS.to_string() }),
        None,
    ) {
        Ok(answer) => answer,
        Err(error) => return Ok(FlowStep::failed(plain(error))),
    };
    let data = match answer {
        Answer::Ok(data) => data,
        Answer::Expired => {
            return Ok(FlowStep::failed(no_code("it refused the request")));
        }
        Answer::Code(code, message) => {
            jf_plugin_sdk::debug!("QR sign-in: the QR key request answered code {code}");
            return Ok(FlowStep::failed(no_code(&if message.trim().is_empty() {
                format!("code {code}")
            } else {
                message.trim().trim_end_matches(['.', '。']).to_owned()
            })));
        }
    };
    let text = |k: &str| data.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let (url, key) = (text("qrCodeUrl"), text("uniKey"));
    if url.is_empty() || key.is_empty() {
        return Ok(FlowStep::failed("NetEase Cloud Music sent no sign-in code."));
    }
    show(&State {
        key: Some(key),
        url,
        expires_at_ms: clock::now_utc_ms() + QR_SECONDS * 1000,
        ..State::default()
    })
}

pub fn begin(flow: Flow) -> Result<FlowStep> {
    if flow.kind != AuthKind::Qr {
        return Err(PluginError::Unsupported);
    }
    if kv::secret::get(APP_ID)?.is_none() || kv::secret::get(PRIVATE_KEY)?.is_none() {
        return Ok(ask(None));
    }
    new_code()
}

/// An error as a sentence for a failed sign-in.
fn plain(error: PluginError) -> String {
    match error {
        PluginError::Service(message) => message,
        PluginError::RateLimited => "NetEase Cloud Music is busy. Try again in a minute.".into(),
        PluginError::Network(detail) => format!("Cannot reach NetEase Cloud Music: {detail}"),
        PluginError::Internal(text) if text.starts_with("storage") => {
            let detail = text.strip_prefix("storage unavailable: ").unwrap_or(&text);
            format!(
                "Jellyfesh could not use your system's keystore ({detail}), so the sign-in stopped. Start again; \
                 if it happens again, send the app's log."
            )
        }
        other => {
            let why = format!("{other:?}");
            format!("NetEase Cloud Music sign-in failed: {why}")
        }
    }
}

/// Why the sign-in ends after [`MAX_MISSES`] polls in a row without an answer.
fn gave_up(error: PluginError) -> String {
    match error {
        PluginError::RateLimited => "NetEase Cloud Music is busy. Start again in a minute.".into(),
        other => {
            let what = plain(other);
            format!("{what}. Check the connection and start again.")
        }
    }
}

/// Overwrites a string's bytes before it is dropped (best effort: the
/// private key should not linger in the plugin's memory).
fn wipe(text: String) {
    let mut bytes = text.into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

pub fn submit(_flow: Flow, fields: Vec<FieldValue>) -> Result<FlowStep> {
    let mut app_id = String::new();
    let mut key = String::new();
    for field in fields {
        match field.name.as_str() {
            "app-id" => app_id = field.value.trim().to_owned(),
            "private-key" => key = field.value,
            _ => wipe(field.value),
        }
    }
    if app_id.is_empty() || app_id.len() > 128 || !app_id.bytes().all(|b| b.is_ascii_graphic()) {
        wipe(key);
        return Ok(ask(Some(
            "Enter the App ID from your developer console, without spaces.",
        )));
    }
    if key.trim().is_empty() || key.len() > 16 * 1024 {
        wipe(key);
        return Ok(ask(Some("Paste the whole private key.")));
    }
    let stored = kv::secret::set(PRIVATE_KEY, key.trim());
    wipe(key);
    if let Err(error) = stored {
        jf_plugin_sdk::warn!("the keystore did not keep the private key");
        return Ok(FlowStep::failed(not_kept("your private key", &error)));
    }
    if let Err(error) = kv::secret::set(APP_ID, &app_id) {
        jf_plugin_sdk::warn!("the keystore did not keep the App ID");
        let _ = kv::secret::delete(PRIVATE_KEY);
        return Ok(FlowStep::failed(not_kept("your App ID", &error)));
    }
    // The host must be able to sign with it.
    if let Err(error) = crypto::rsa_sign_pkcs1_sha256(PRIVATE_KEY, b"jellyfesh key check") {
        kv::secret::delete(PRIVATE_KEY)?;
        kv::secret::delete(APP_ID)?;
        let why = match error {
            crypto::CryptoError::InvalidKey(why) | crypto::CryptoError::InvalidInput(why) => why,
            other => format!("{other:?}"),
        };
        return Ok(ask(Some(&format!(
            "Jellyfesh cannot use that private key: {why}."
        ))));
    }
    new_code()
}

pub fn poll(flow: Flow) -> Result<FlowStep> {
    let mut state = state(&flow);
    let Some(key) = state.key.clone() else {
        return Ok(FlowStep::failed("The sign-in lost its code. Start again."));
    };
    let app_id = match kv::secret::get(APP_ID) {
        Ok(Some(app_id)) => app_id,
        Ok(None) => return Ok(FlowStep::failed("The sign-in lost your App ID. Start again.")),
        Err(error) => return Ok(FlowStep::failed(plain(error))),
    };
    let answer = match api::get(api::QR_POLL, &json!({ "key": key, "clientId": app_id }), None) {
        // "Too fast" says nothing about the sign-in: as a poll without an answer.
        Ok(Answer::Code(code, _)) if api::TOO_FAST.contains(&code) => Err(PluginError::RateLimited),
        answer => answer,
    };
    let data = match answer {
        Ok(Answer::Ok(data)) => data,
        Ok(Answer::Expired) => {
            jf_plugin_sdk::debug!("QR sign-in poll: NetEase answered code 1406");
            return Ok(FlowStep::failed(
                "NetEase Cloud Music refused the request (code 1406). Start again.",
            ));
        }
        Ok(Answer::Code(code, message)) => {
            jf_plugin_sdk::debug!("QR sign-in poll: NetEase answered code {code}");
            return Ok(FlowStep::failed(refusal(code, &message)));
        }
        Err(error @ (PluginError::Network(_) | PluginError::RateLimited)) => {
            state.misses += 1;
            jf_plugin_sdk::debug!(
                "QR sign-in poll: no answer ({} of {MAX_MISSES} in a row): {}",
                state.misses,
                plain(error.clone())
            );
            if state.misses >= MAX_MISSES {
                return Ok(FlowStep::failed(gave_up(error)));
            }
            return again(&state);
        }
        Err(error) => return Ok(FlowStep::failed(plain(error))),
    };
    state.misses = 0;
    let status = data.get("status").and_then(Value::as_i64);
    jf_plugin_sdk::debug!(
        "QR sign-in poll: status {}",
        status.map_or("none".to_owned(), |s| s.to_string())
    );
    match status {
        Some(801) => {
            state.scanned = false;
            show(&state)
        }
        Some(802) => {
            state.scanned = true;
            confirm(&state)
        }
        Some(803) => {
            let Some(session) = Session::from_data(&data, None) else {
                return Ok(FlowStep::failed(
                    "NetEase Cloud Music signed in without a token. Start again.",
                ));
            };
            crate::kept::forget();
            if let Err(error) = session.store() {
                jf_plugin_sdk::warn!("the keystore did not keep the sign-in's tokens");
                return Ok(FlowStep::failed(not_kept("the sign-in", &error)));
            }
            // Only the App ID's creator may sign in with it (code 301).
            let profile = match api::get(api::PROFILE, &json!({}), Some(&session.access_token)) {
                Ok(profile) => profile,
                Err(error) => {
                    kv::secret::delete(api::SESSION)?;
                    return Ok(FlowStep::failed(plain(error)));
                }
            };
            match profile {
                Answer::Ok(profile) => {
                    let name = ["nickname", "nickName", "userName"]
                        .iter()
                        .find_map(|k| profile.get(*k).and_then(Value::as_str))
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or("NetEase Cloud Music account");
                    Ok(FlowStep::done(name))
                }
                Answer::Code(301, _) => {
                    kv::secret::delete(api::SESSION)?;
                    Ok(FlowStep::failed(NOT_THE_CREATOR))
                }
                Answer::Code(code, message) => {
                    jf_plugin_sdk::debug!("QR sign-in: the profile request answered code {code}");
                    kv::secret::delete(api::SESSION)?;
                    Ok(FlowStep::failed(refusal(code, &message)))
                }
                Answer::Expired => {
                    kv::secret::delete(api::SESSION)?;
                    Ok(FlowStep::failed(
                        "NetEase Cloud Music refused the new sign-in. Start again.",
                    ))
                }
            }
        }
        Some(800) => Ok(FlowStep::failed("The QR code expired. Start again.")),
        other => {
            let said = ["message", "msg"]
                .iter()
                .find_map(|k| data.get(*k).and_then(Value::as_str))
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(|m| format!(": {m}"))
                .unwrap_or_default();
            let status = other.map_or("none".to_owned(), |s| s.to_string()) + &said;
            Ok(FlowStep::failed(format!(
                "NetEase Cloud Music answered an unknown sign-in status ({status})."
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_carry_netease_code_and_words() {
        assert_eq!(
            refusal(-1, "签名错误。"),
            "NetEase Cloud Music stopped the sign-in (code -1: 签名错误)."
        );
        assert_eq!(
            refusal(500, " "),
            "NetEase Cloud Music stopped the sign-in (code 500)."
        );
    }

    #[test]
    fn a_secret_the_keystore_would_not_keep_is_said_in_words() {
        let error = PluginError::Internal(
            "storage unavailable: Value of 'password encoded as UTF-16' is longer than the platform limit of 2560 chars"
                .into(),
        );
        let text = not_kept("your private key", &error);
        assert!(
            text.starts_with("Jellyfesh could not keep your private key in your system's keystore (Value of"),
            "{text}"
        );
        assert!(text.contains("Start again") && text.contains("log"), "{text}");
        let read = plain(PluginError::Internal(
            "storage unavailable: the keystore is locked".into(),
        ));
        assert!(
            read.starts_with("Jellyfesh could not use your system's keystore (the keystore is locked)"),
            "{read}"
        );
    }

    #[test]
    fn giving_up_says_why_once() {
        assert_eq!(
            gave_up(PluginError::Network("timed out".into())),
            "Cannot reach NetEase Cloud Music: timed out. Check the connection and start again."
        );
        assert_eq!(
            gave_up(PluginError::RateLimited),
            "NetEase Cloud Music is busy. Start again in a minute."
        );
    }

    #[test]
    fn an_old_flow_state_still_reads() {
        let flow = Flow {
            id: "f".into(),
            kind: AuthKind::Qr,
            state: r#"{"key":"k","url":"u","expires_at_ms":1}"#.into(),
            oauth: None,
        };
        let state = state(&flow);
        assert_eq!(state.key.as_deref(), Some("k"));
        assert!(!state.scanned && state.misses == 0);
    }

    #[test]
    fn a_refused_code_says_why_without_pretending() {
        let text = no_code("签名错误");
        assert!(
            text.starts_with("NetEase Cloud Music did not give a sign-in code (签名错误). "),
            "{text}"
        );
        assert!(text.contains("command-line client"), "{text}");
        assert!(text.contains("does not pretend"), "{text}");
    }
}
