//! Signing in: with a QR code, as the music.163.com web player does it, or with the session cookie of
//! a browser that is signed in there.
//!
//! **The QR code.** What the web player's sign-in asks for today, from public clients' sources and
//! issue trackers read in December 2026 (see the README; the live service could not be reached from
//! where this was written):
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
//!    cookies), 800 expired. The code is never asked about again after 803;
//! 5. on 803 the plugin reads the `__csrf` cookie from the answer, asks
//!    `weapi/nuser/account/get` who signed in, and keeps the account id, its
//!    name and the csrf value in the keystore. The session cookie itself stays
//!    in the host's encrypted cookie jar.
//!
//! **NetEase's own check.** Networks and accounts it does not know well (from abroad, behind a VPN) may
//! get code -462 with the address of a page of its own (`st.music.163.com`). It opens in the person's
//! browser, once; they do what NetEase asks there, and the sign-in goes on when NetEase lets it. The
//! plugin takes no part in the check. 8821 and 8810 turn this way of signing in away altogether: the
//! message names the other one.
//!
//! **The cookie** (Paste Cookies). The person signs in at music.163.com however they like (a phone number
//! of any country, e-mail, another account) and pastes `MUSIC_U`, the cookie that keeps a browser signed
//! in. The host puts it into the plugin's jar and tells the plugin only its name; step 5 above says whose
//! it is. There is no csrf value then, and NetEase takes requests with an empty one.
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

use jf_community_common::url_host;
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

/// The code of NetEase's own check, and the host of its page.
const CHECK: i64 = -462;
const CHECK_HOST: &str = "st.music.163.com";

/// What the waiting step says while the page of NetEase's check is open.
const CHECKING: &str = "NetEase Cloud Music wants to check something first. Do what the page in your browser asks, \
     then come back here.";

/// What it says once the sign-in is done and only the account's name is missing.
const WHO: &str = "Signed in. Waiting for NetEase Cloud Music to say who you are.";

/// Where to find the cookie.
const COOKIE_HELP: &str = "On a computer, sign in at music.163.com in the browser. Open its developer tools (F12, or \
     ⌥⌘I on a Mac) and copy the value of MUSIC_U from the site's cookies: under Application in Chrome and Edge, \
     under Storage in Firefox and Safari. Whoever has this value can use your account, so paste it only here.";

/// What a flow keeps in `flow.state`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Pending {
    /// The one-time key in the QR code; empty while there is none yet.
    #[serde(default)]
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
    /// The page of NetEase's own check has been opened.
    #[serde(default)]
    checking: bool,
    /// Signed in with a pasted cookie, not with a code.
    #[serde(default)]
    pasted: bool,
}

/// `v1_<device>_web_login_<ms>`: what the web player adds to its QR code.
pub fn chain_id(device: &str, now_ms: u64) -> String {
    format!("v1_{device}_web_login_{now_ms}")
}

/// `auth.begin`.
pub fn begin(flow: Flow) -> Result<FlowStep> {
    match flow.kind {
        AuthKind::Qr => {
            api::open_web_player();
            Ok(new_code(Pending::default()))
        }
        AuthKind::CookieImport => Ok(FlowStep::new(Step::AskFields(vec![FieldSpec {
            kind: FieldKind::CookieHeader,
            help: Some(COOKIE_HELP.into()),
            ..FieldSpec::secret("cookie", "MUSIC_U Cookie")
        }]))),
        _ => Ok(FlowStep::failed("This way of signing in is not supported.")),
    }
}

/// `auth.submit`: the pasted cookie is in the plugin's jar by now.
pub fn submit(flow: Flow) -> Result<FlowStep> {
    if flow.kind != AuthKind::CookieImport {
        return Ok(FlowStep::failed("Nothing to submit. Start again."));
    }
    let pending = Pending {
        pasted: true,
        signed_in: Some(String::new()),
        scanned: Some(WHO.into()),
        ..Pending::default()
    };
    Ok(finish(pending, String::new()))
}

/// Asks for a one-time key and shows its QR code.
fn new_code(mut pending: Pending) -> FlowStep {
    let answer = match api::send_with(
        "/login/qrcode/unikey",
        json!({ "type": 1, "noCheckToken": true }),
        "",
    ) {
        Ok(answer) if TOO_OFTEN.contains(&answer.code()) => {
            return FlowStep::failed(gave_up(&PluginError::RateLimited));
        }
        Ok(answer) => answer,
        Err(error) => return FlowStep::failed(gave_up(&error)),
    };
    if let Some(step) = own_check(&mut pending, &answer) {
        return step;
    }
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
        return FlowStep::failed(refused(&answer));
    }
    let url = format!(
        "{LOGIN_PAGE}?codekey={key}&chainId={}",
        chain_id(&api::device().s_device_id, clock::now_utc_ms())
    );
    show_qr(&Pending {
        key,
        url,
        ..Pending::default()
    })
}

/// NetEase's own check: its page opens in the browser once, and the sign-in waits for the person to
/// do what it asks. `None`: it asks for none, or names no page of its own.
fn own_check(pending: &mut Pending, answer: &Answer) -> Option<FlowStep> {
    if answer.code() != CHECK {
        pending.checking = false;
        return None;
    }
    if pending.checking {
        return Some(waiting(pending, CHECKING.into()));
    }
    let page = check_page(&answer.body)?;
    jf_plugin_sdk::debug!("QR sign-in: NetEase asks for a check of its own");
    pending.checking = true;
    Some(
        FlowStep::new(Step::OpenUrl(OpenUrl {
            url: api::physical(&page),
            capture: RedirectCapture::None,
        }))
        .state(state(pending))
        .poll_after_ms(POLL_MS),
    )
}

/// The page of NetEase's check in an answer: https, on the one host that has them.
fn check_page(body: &serde_json::Value) -> Option<String> {
    let page = [&body["data"]["url"], &body["url"]]
        .into_iter()
        .find_map(|url| url.as_str())?
        .trim();
    let ours = page.starts_with("https://") && url_host(page).as_deref() == Some(CHECK_HOST);
    ours.then(|| page.to_string())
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
/// the wait for the confirmation or for NetEase's check. After [`MAX_MISSES`]
/// in a row the sign-in ends.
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
        _ if pending.checking => waiting(&pending, CHECKING.into()),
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
    if pending.key.is_empty() {
        // NetEase wanted its check done before it gave a code.
        return Ok(new_code(pending));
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
    if let Some(step) = own_check(&mut pending, &answer) {
        return Ok(step);
    }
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
            pending.scanned = Some(WHO.into());
            Ok(finish(pending, csrf))
        }
        800 => Ok(FlowStep::failed(
            "The QR code expired. Start again for a new one.",
        )),
        _ => {
            jf_plugin_sdk::debug!(
                "QR sign-in: turned away, with the fields {}",
                field_names(&answer.body)
            );
            Ok(FlowStep::failed(refused(&answer)))
        }
    }
}

/// An answer's field names, for the log (never their values).
fn field_names(body: &serde_json::Value) -> String {
    body.as_object()
        .map(|o| o.keys().map(String::as_str).collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

/// Signed in: ask who, and keep the session.
fn finish(pending: Pending, mut csrf: String) -> FlowStep {
    let pasted = pending.pasted;
    let account = match api::send_with("/nuser/account/get", json!({}), &csrf) {
        Ok(account) if account.code() == 200 => account,
        // "Needs a sign-in".
        Ok(account) if pasted && account.code() == 301 => return FlowStep::failed(UNKNOWN_COOKIE),
        Ok(account) if TOO_OFTEN.contains(&account.code()) => {
            return missed(pending, &PluginError::RateLimited);
        }
        Ok(account) => {
            jf_plugin_sdk::debug!("QR sign-in: the account request answered code {}", account.code());
            return nameless(&refused(&account));
        }
        Err(error @ (PluginError::Network(_) | PluginError::RateLimited)) => return missed(pending, &error),
        Err(error) => return nameless(&unreachable(&error)),
    };
    if csrf.is_empty() {
        csrf = api::set_cookie(&account.response, "__csrf").unwrap_or_default();
    }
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
        return FlowStep::failed(match pasted {
            true => UNKNOWN_COOKIE,
            false => "NetEase Cloud Music did not confirm the sign-in. Start again.",
        });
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
        Err(error) => {
            let why = crate::error_text(&error);
            FlowStep::failed(format!(
                "Jellyfesh could not keep the sign-in in your system's keystore: {why}"
            ))
        }
    }
}

/// Signed in, and nobody knows as whom.
fn nameless(why: &str) -> FlowStep {
    FlowStep::failed(format!(
        "Signed in, but NetEase Cloud Music did not say which account: {why}"
    ))
}

/// The pasted cookie signs nobody in.
const UNKNOWN_COOKIE: &str = "NetEase Cloud Music does not know this cookie, or it has ended. Sign in at \
     music.163.com again and copy MUSIC_U once more.";

/// What NetEase said when it would not go on, and what helps.
fn refused(answer: &Answer) -> String {
    let number = answer.code();
    let code = match api::message_of(&answer.body) {
        Some(said) => format!("{number}: {said}"),
        None => number.to_string(),
    };
    if matches!(number, 8810 | 8821) {
        return format!(
            "NetEase Cloud Music does not accept this way of signing in right now (code {code}). Sign in at \
             music.163.com in your browser, then choose Paste Cookies."
        );
    }
    api::turned_away(number)
        .unwrap_or_else(|| format!("NetEase Cloud Music stopped the sign-in (code {code})."))
}

/// Why the sign-in ends without an answer, and what to do.
fn gave_up(error: &PluginError) -> String {
    match error {
        PluginError::RateLimited => "NetEase Cloud Music is busy. Start again in a minute.".into(),
        other => {
            let what = unreachable(other);
            let what = what.trim_end_matches('.');
            format!("{what}. Check the connection and start again.")
        }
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
