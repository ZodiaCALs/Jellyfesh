//! Signing in with a QR code, as the music.163.com web player does it.
//!
//! What the web player's sign-in asks for today, from public clients'
//! sources and issue trackers read in December 2026 (see the README; the
//! live service could not be reached from where this was written):
//!
//! 1. the web player's page (`GET https://music.163.com/`), as a browser
//!    opens it before signing in, so NetEase sets its own cookies (`NMTID`
//!    among them) in the host's jar;
//! 2. `weapi/login/qrcode/unikey` (`type: 1`, `noCheckToken: true`) gives a
//!    one-time key;
//! 3. the QR code is `https://music.163.com/login?codekey=<key>&chainId=<chain>`,
//!    which the NetEase Cloud Music app scans. `chain` is
//!    `v1_<device>_web_login_<ms>`: the browser's device id (`sDeviceId`)
//!    and the time the code was made. Without it NetEase's risk check turns
//!    the confirmation away with code 8821;
//! 4. `weapi/login/qrcode/client/login` (`key`, `type: 1`, `noCheckToken`)
//!    says how it is going: 801 waiting for a scan, 802 scanned and waiting
//!    for the person to confirm, 803 signed in (the answer sets the session
//!    cookies), 800 expired. 8821 is NetEase's security check, which
//!    Jellyfesh cannot show: the sign-in ends saying so. The code is never
//!    asked about again after 803;
//! 5. on 803 the plugin reads the `__csrf` cookie from the answer, asks
//!    `weapi/nuser/account/get` who signed in, and keeps the account id, its
//!    name and the csrf value in the keystore. The session cookie itself stays
//!    in the host's encrypted cookie jar.
//!
//! Every request carries the device cookies the web player's own scripts
//! set in a browser ([`crate::api::Device`]), never a NetEase app's identity.
//! A poll that gets no answer, or the answer that NetEase is busy, keeps the
//! code on screen; three in a row end the sign-in with the error. So does the
//! question who signed in: the sign-in itself is done by then, so only that
//! question is asked again. Each poll's code goes to the log at debug level
//! (never the key or a cookie).
//!
//! The key and, once signed in, the csrf value travel in the flow state, which
//! the host keeps in memory while the sign-in is on screen. The key is shown
//! to everyone in the QR code anyway, so it is not a secret.

use jf_plugin_sdk::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{self, Answer, Session, TOO_OFTEN};
use crate::model::{Account, Profile};

/// How often the host asks how the sign-in is going. NetEase counts these requests too, and a
/// person takes longer than this to find the scan button.
const POLL_MS: u32 = 3000;

/// Polls in a row without an answer before the sign-in ends.
pub const MAX_MISSES: u32 = 3;

/// The page the QR code opens in the NetEase Cloud Music app.
const LOGIN_PAGE: &str = "https://music.163.com/login";

/// What a QR flow keeps in `flow.state`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Pending {
    /// The one-time key in the QR code.
    key: String,
    /// The QR code's text, chainId included, shown again while waiting.
    #[serde(default)]
    url: String,
    /// What the waiting step said once NetEase reported the scan (802) or the
    /// sign-in (803).
    #[serde(default)]
    scanned: Option<String>,
    /// Polls in a row that got no answer.
    #[serde(default)]
    misses: u32,
    /// The csrf value once NetEase signed the person in (803), while it has not
    /// said yet who that is. The code is not asked about again.
    #[serde(default)]
    signed_in: Option<String>,
}

/// `v1_<device>_web_login_<ms>`: what the web player adds to its QR code.
pub fn chain_id(device: &str, now_ms: u64) -> String {
    format!("v1_{device}_web_login_{now_ms}")
}

/// `auth.begin`.
pub fn begin(flow: Flow) -> Result<FlowStep> {
    if flow.kind != AuthKind::Qr {
        return Ok(FlowStep::failed("This way of signing in is not supported."));
    }
    let device = api::device();
    api::open_web_player();
    let answer = match api::send_with(
        "/login/qrcode/unikey",
        json!({ "type": 1, "noCheckToken": true }),
        "",
    ) {
        Ok(answer) if TOO_OFTEN.contains(&answer.code()) => {
            return Ok(FlowStep::failed(gave_up(&PluginError::RateLimited)));
        }
        Ok(answer) => answer,
        Err(error) => return Ok(FlowStep::failed(gave_up(&error))),
    };
    let key = answer
        .body
        .get("unikey")
        .and_then(|k| k.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    jf_plugin_sdk::debug!(
        "QR sign-in: the key request answered code {} ({})",
        answer.code(),
        if key.is_empty() { "no key" } else { "a key" }
    );
    if answer.code() != 200 || key.is_empty() {
        return Ok(FlowStep::failed(refused(&answer)));
    }
    let url = format!(
        "{LOGIN_PAGE}?codekey={key}&chainId={}",
        chain_id(&device.s_device_id, clock::now_utc_ms())
    );
    Ok(show_qr(&Pending {
        key,
        url,
        ..Pending::default()
    }))
}

fn state(pending: &Pending) -> String {
    serde_json::to_string(pending).unwrap_or_default()
}

fn show_qr(pending: &Pending) -> FlowStep {
    let data = if pending.url.is_empty() {
        format!("{LOGIN_PAGE}?codekey={}", pending.key)
    } else {
        pending.url.clone()
    };
    FlowStep::new(Step::ShowQr(QrCode {
        data,
        hint: Some(
            "Scan with the NetEase Cloud Music app on your phone (the scan button on its home screen), \
             then confirm the sign-in there."
                .into(),
        ),
        expires_at_ms: None,
    }))
    .state(state(pending))
    .poll_after_ms(POLL_MS)
}

fn waiting(pending: &Pending, message: String) -> FlowStep {
    FlowStep::new(Step::Waiting(message))
        .state(state(pending))
        .poll_after_ms(POLL_MS)
}

/// The step on screen again after a request without an answer: the code, or
/// the wait for the confirmation. After [`MAX_MISSES`] in a row the sign-in
/// ends.
fn missed(mut pending: Pending, error: &PluginError) -> FlowStep {
    pending.misses += 1;
    jf_plugin_sdk::debug!(
        "QR sign-in: no answer ({} of {MAX_MISSES} in a row): {}",
        pending.misses,
        crate::error_text(error)
    );
    if pending.misses >= MAX_MISSES {
        return FlowStep::failed(gave_up(error));
    }
    match &pending.scanned {
        Some(message) => waiting(&pending, message.clone()),
        None => show_qr(&pending),
    }
}

/// `auth.poll`.
pub fn poll(flow: Flow) -> Result<FlowStep> {
    let Ok(mut pending) = serde_json::from_str::<Pending>(&flow.state) else {
        return Ok(FlowStep::failed("The sign-in was interrupted. Start again."));
    };
    if let Some(csrf) = pending.signed_in.clone() {
        return Ok(finish(pending, csrf));
    }
    let answer = match api::send_with(
        "/login/qrcode/client/login",
        json!({ "key": pending.key, "type": 1, "noCheckToken": true }),
        "",
    ) {
        Ok(answer) if TOO_OFTEN.contains(&answer.code()) => {
            return Ok(missed(pending, &PluginError::RateLimited));
        }
        Ok(answer) => answer,
        Err(error @ (PluginError::Network(_) | PluginError::RateLimited)) => {
            return Ok(missed(pending, &error));
        }
        Err(error) => return Ok(FlowStep::failed(unreachable(&error))),
    };
    pending.misses = 0;
    let code = answer.code();
    jf_plugin_sdk::debug!("QR sign-in poll: NetEase answered code {code}");
    match code {
        801 => {
            pending.scanned = None;
            Ok(show_qr(&pending))
        }
        802 => {
            let who = answer
                .body
                .get("nickname")
                .and_then(|n| n.as_str())
                .map(str::trim)
                .filter(|n| !n.is_empty());
            let message = match who {
                Some(name) => format!("Scanned by {name}. Confirm the sign-in on your phone."),
                None => "Scanned. Confirm the sign-in on your phone.".to_string(),
            };
            pending.scanned = Some(message.clone());
            Ok(waiting(&pending, message))
        }
        803 => {
            let csrf = api::set_cookie(&answer.response, "__csrf").unwrap_or_default();
            if csrf.is_empty() {
                jf_plugin_sdk::warn!("the sign-in answer set no __csrf cookie; continuing without one");
            }
            pending.signed_in = Some(csrf.clone());
            pending.scanned = Some("Signed in. Waiting for NetEase Cloud Music to say who you are.".into());
            Ok(finish(pending, csrf))
        }
        800 => Ok(FlowStep::failed(
            "The QR code expired. Start again for a new one.",
        )),
        8821 => {
            jf_plugin_sdk::debug!(
                "QR sign-in: NetEase's security check, with the fields {}",
                field_names(&answer.body)
            );
            Ok(FlowStep::failed(security_check(&answer)))
        }
        _ => Ok(FlowStep::failed(refused(&answer))),
    }
}

/// An answer's field names, for the log (never their values).
fn field_names(body: &serde_json::Value) -> String {
    body.as_object()
        .map(|o| o.keys().map(String::as_str).collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

/// Signed in: ask who, and keep the session.
fn finish(pending: Pending, csrf: String) -> FlowStep {
    let account = match api::send_with("/nuser/account/get", json!({}), &csrf) {
        Ok(account) if account.code() == 200 => account,
        Ok(account) if TOO_OFTEN.contains(&account.code()) => {
            return missed(pending, &PluginError::RateLimited);
        }
        Ok(account) => {
            jf_plugin_sdk::debug!("QR sign-in: the account request answered code {}", account.code());
            return FlowStep::failed(format!(
                "Signed in, but NetEase Cloud Music did not say which account: {}",
                refused(&account)
            ));
        }
        Err(error @ (PluginError::Network(_) | PluginError::RateLimited)) => return missed(pending, &error),
        Err(error) => {
            return FlowStep::failed(format!(
                "Signed in, but NetEase Cloud Music did not say which account: {}",
                unreachable(&error)
            ));
        }
    };
    let profile: Option<Profile> = account
        .body
        .get("profile")
        .filter(|p| !p.is_null())
        .and_then(|p| serde_json::from_value(p.clone()).ok());
    let account_id = account
        .body
        .get("account")
        .filter(|a| !a.is_null())
        .and_then(|a| serde_json::from_value::<Account>(a.clone()).ok())
        .map(|a| a.id)
        .unwrap_or(0);
    let user_id = profile
        .as_ref()
        .map(|p| p.user_id)
        .filter(|id| *id > 0)
        .unwrap_or(account_id);
    jf_plugin_sdk::debug!(
        "QR sign-in: the account answer has {} and {}",
        if profile.is_some() {
            "a profile"
        } else {
            "no profile"
        },
        if account_id > 0 {
            "an account id"
        } else {
            "no account id"
        }
    );
    if user_id == 0 {
        return FlowStep::failed("NetEase Cloud Music did not confirm the sign-in. Start again.");
    }
    let nickname = profile
        .and_then(|p| p.nickname)
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("NetEase user {user_id}"));
    let session = Session {
        user_id,
        nickname: nickname.clone(),
        csrf,
    };
    match api::save_session(&session) {
        Ok(()) => FlowStep::done(nickname),
        Err(error) => FlowStep::failed(format!(
            "Jellyfesh could not keep the sign-in in your system's keystore: {}",
            crate::error_text(&error)
        )),
    }
}

/// What NetEase said when it would not go on.
fn refused(answer: &Answer) -> String {
    match api::message_of(&answer.body) {
        Some(message) => format!(
            "NetEase Cloud Music stopped the sign-in: {message} (code {}).",
            answer.code()
        ),
        None => format!(
            "NetEase Cloud Music stopped the sign-in (code {}).",
            answer.code()
        ),
    }
}

/// NetEase's security check (8821) in words: its own message, and what to do.
pub fn security_check(answer: &Answer) -> String {
    let said = api::message_of(&answer.body)
        .map(|m| format!(": {m}"))
        .unwrap_or_default();
    format!(
        "NetEase Cloud Music turned the sign-in away with a security check that Jellyfesh cannot show \
         (code 8821{said}). Wait a while, then start again with a new code. If it keeps happening, NetEase \
         is refusing sign-ins from this app for now."
    )
}

/// Why the sign-in ends without an answer, and what to do.
fn gave_up(error: &PluginError) -> String {
    match error {
        PluginError::RateLimited => "NetEase Cloud Music is busy. Start again in a minute.".into(),
        other => format!(
            "{}. Check the connection and start again.",
            unreachable(other).trim_end_matches('.')
        ),
    }
}

/// "Cannot reach NetEase" in words.
fn unreachable(error: &PluginError) -> String {
    match error {
        PluginError::Network(detail) => format!("Cannot reach NetEase Cloud Music: {detail}"),
        other => crate::error_text(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chain_id_is_the_web_players() {
        assert_eq!(
            chain_id(
                "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123",
                1_765_000_000_123
            ),
            "v1_0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123_web_login_1765000000123"
        );
    }

    #[test]
    fn giving_up_says_why_once() {
        assert_eq!(
            gave_up(&PluginError::Network("timed out".into())),
            "Cannot reach NetEase Cloud Music: timed out. Check the connection and start again."
        );
        assert_eq!(
            gave_up(&PluginError::RateLimited),
            "NetEase Cloud Music is busy. Start again in a minute."
        );
    }

    #[test]
    fn an_old_flow_state_still_reads() {
        let pending: Pending = serde_json::from_str(r#"{"key":"k1"}"#).unwrap();
        assert_eq!(pending.key, "k1");
        assert!(pending.url.is_empty() && pending.scanned.is_none() && pending.signed_in.is_none());
        assert_eq!(pending.misses, 0);
    }

    #[test]
    fn field_names_never_carry_values() {
        let body =
            json!({ "code": 8821, "message": "请切换其他登录方式或升级新版本再试", "captchaId": "abc123" });
        let names = field_names(&body);
        assert!(
            names.contains("captchaId") && names.contains("message"),
            "{names}"
        );
        assert!(!names.contains("abc123") && !names.contains('请'), "{names}");
    }
}
