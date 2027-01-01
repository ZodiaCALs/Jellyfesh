//! Signing in with a QQ account: QQ's web sign-in, as the y.qq.com web player opens it.
//!
//! 1. `GET https://ssl.ptlogin2.qq.com/ptqrshow` gives a QR code as a picture, whose text
//!    [`crate::qr`] reads for Jellyfesh to draw, and the cookie `qrsig`, which names this sign-in;
//! 2. `GET https://ssl.ptlogin2.qq.com/ptqrlogin`, with that cookie and a hash of it, says how it
//!    is going: `ptuiCB('66',…)` waiting for a scan, 67 scanned, 68 refused on the phone, 65
//!    expired, 0 done, with the address the browser goes to next;
//! 3. that address (`https://ssl.ptlogin2.graph.qq.com/check_sig`) signs the browser in to QQ
//!    Connect, with the cookie `p_skey` among others;
//! 4. `POST https://graph.qq.com/oauth2.0/authorize` lets QQ Music know the account, as the button
//!    on QQ's page does: the address it sends the browser to has a one-time code;
//! 5. QQ Music turns the code into a session ([`login::finish`]).
//!
//! The cookies stay in the host's jar, which sends them back by itself; the flow state has the code's
//! text and the hash, no cookie. Written from what public clients report of the protocol (see the
//! README); the ids are the ones QQ's own page has, and the hash is the web player's ([`sign::hash`]).

use jf_community_common::{cookie_set, url_host};
use jf_plugin_sdk::http::HttpError;
use jf_plugin_sdk::prelude::*;
use serde::{Deserialize, Serialize};

use crate::login::{self, Way};
use crate::{api, qr, sign};

/// QQ's id for signing in to other sites, and that sign-in's own number.
const APP_ID: &str = "716027609";
const SERVICE_ID: &str = "383";
/// QQ Music's id among those sites.
const MUSIC_ID: &str = "100497308";
/// Where QQ's page goes once the person is signed in.
const JUMP: &str = "https://graph.qq.com/oauth2.0/login_jump";
/// The host of step 3's address.
const CHECK_HOST: &str = "ssl.ptlogin2.graph.qq.com";
/// The web player's page the one-time code is sent to.
const REDIRECT_URI: &str = "https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/";
/// The page the requests of steps 1 to 3 come from.
const QQ_PAGE: &str = "https://xui.ptlogin2.qq.com/";
/// How long a QR code is shown before the plugin gives up on it; QQ ends it sooner.
const QR_LIFETIME_MS: u64 = 5 * 60 * 1000;
/// Pause between polls. QQ's own page asks about as often.
const POLL_MS: u32 = 3000;
/// Wait at most this long for one answer.
const TIMEOUT_MS: u32 = 10_000;

/// What a flow keeps in `flow.state`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    /// The QR code's text.
    qq_code: String,
    /// The hash of `qrsig` every poll repeats.
    token: u32,
    /// When the code was shown, ms since the epoch.
    started: u64,
    /// The code was scanned.
    scanned: bool,
}

/// Step 1: a new QR code.
pub fn begin() -> FlowStep {
    let now = clock::now_utc_ms();
    let url = format!(
        "https://ssl.ptlogin2.qq.com/ptqrshow?appid={APP_ID}&e=2&l=M&s=3&d=72&v=4&t=0.{now}\
         &daid={SERVICE_ID}&pt_3rd_aid={MUSIC_ID}"
    );
    let answer = match get(&url).send() {
        Ok(answer) if answer.is_success() => answer,
        Ok(answer) => {
            let status = answer.status;
            return FlowStep::failed(format!("QQ's sign-in did not open (HTTP {status})."));
        }
        Err(error) => return FlowStep::failed(login::unreachable("QQ", &error.into())),
    };
    let (Some(name), Some(qq_code)) = (cookie_set(&answer.headers, "qrsig"), qr::text_of(&answer.body))
    else {
        jf_plugin_sdk::warn!(
            "QQ's sign-in gave no QR code this can read ({} bytes)",
            answer.body.len()
        );
        return FlowStep::failed("QQ's sign-in has changed; this plugin cannot read its QR code.");
    };
    show(&Pending {
        qq_code,
        token: sign::hash(0, &name),
        started: now,
        scanned: false,
    })
}

fn get(url: &str) -> http::Request {
    http::Request::get(api::physical(url))
        .header("referer", QQ_PAGE)
        .header("user-agent", api::USER_AGENT)
        .timeout_ms(TIMEOUT_MS)
}

/// What is on screen: the code, or the wait for the confirmation once it was scanned.
fn show(pending: &Pending) -> FlowStep {
    let step = match pending.scanned {
        true => Step::Waiting("Scanned. Confirm the sign-in in QQ on your phone.".into()),
        false => Step::ShowQr(QrCode {
            data: pending.qq_code.clone(),
            hint: Some("Scan with QQ on your phone, then confirm the sign-in to QQ Music there.".into()),
            expires_at_ms: Some(pending.started + QR_LIFETIME_MS),
        }),
    };
    FlowStep::new(step)
        .state(serde_json::to_string(pending).unwrap_or_default())
        .poll_after_ms(POLL_MS)
}

/// Step 2: how it is going.
pub fn poll(mut pending: Pending) -> FlowStep {
    let now = clock::now_utc_ms();
    if now >= pending.started + QR_LIFETIME_MS {
        return login::expired();
    }
    let url = format!(
        "https://ssl.ptlogin2.qq.com/ptqrlogin?u1={}&ptqrtoken={}&ptredirect=0&h=1&t=1&g=1&from_ui=1&ptlang=2052\
         &action=0-0-{now}&js_ver=20102616&js_type=1&pt_uistyle=40&aid={APP_ID}&daid={SERVICE_ID}\
         &pt_3rd_aid={MUSIC_ID}&has_onekey=1",
        http::encode(JUMP),
        pending.token
    );
    let body = match get(&url).send() {
        Ok(answer) => answer.text(),
        // The connection dropped: what was on screen stays.
        Err(HttpError::Timeout | HttpError::Connection(_)) => return show(&pending),
        Err(error) => return FlowStep::failed(login::unreachable("QQ", &error.into())),
    };
    let Some(answer) = callback(&body) else {
        return show(&pending);
    };
    let word = |at: usize| answer.get(at).map(|word| word.trim()).unwrap_or_default();
    jf_plugin_sdk::debug!("QQ sign-in poll: QQ answered code {}", word(0));
    match word(0) {
        "66" => {
            pending.scanned = false;
            show(&pending)
        }
        "67" => {
            pending.scanned = true;
            show(&pending)
        }
        "65" => login::expired(),
        "68" => FlowStep::failed("The sign-in was cancelled in QQ."),
        "0" => match authorize(word(2)) {
            Ok(code) => login::finish(Way::Qq, &code),
            Err(step) => step,
        },
        other => {
            let code = match word(4) {
                "" => other.to_string(),
                said => format!("{other}: {said}"),
            };
            FlowStep::failed(format!("QQ stopped the sign-in (code {code})."))
        }
    }
}

/// The quoted words in `ptuiCB('66','0','','0','…', '')`.
fn callback(body: &str) -> Option<Vec<String>> {
    let mut rest = body.trim_start().strip_prefix("ptuiCB(")?.chars();
    let mut words = Vec::new();
    while rest.by_ref().find(|c| matches!(c, '\'' | ')')) == Some('\'') {
        let mut word = String::new();
        loop {
            match rest.next()? {
                '\'' => break,
                '\\' => word.push(rest.next()?),
                other => word.push(other),
            }
        }
        words.push(word);
    }
    (!words.is_empty()).then_some(words)
}

/// Steps 3 and 4: the one-time code for QQ Music, from the address QQ gave with its "done".
fn authorize(address: &str) -> Result<String, FlowStep> {
    let changed = || FlowStep::failed("QQ did not hand the sign-in on to QQ Music. Start again.");
    let failed = |error: HttpError| FlowStep::failed(login::unreachable("QQ", &error.into()));
    if !address.starts_with("https://") || url_host(address).as_deref() != Some(CHECK_HOST) {
        jf_plugin_sdk::warn!("QQ's sign-in goes on at an address this plugin does not know");
        return Err(changed());
    }
    let checked = get(address).no_redirects().send().map_err(failed)?;
    let Some(key) = cookie_set(&checked.headers, "p_skey") else {
        jf_plugin_sdk::warn!("QQ set no p_skey cookie (HTTP {})", checked.status);
        return Err(changed());
    };
    let sent = http::Request::post(api::physical("https://graph.qq.com/oauth2.0/authorize"))
        .header("referer", "https://graph.qq.com/oauth2.0/show")
        .header("origin", "https://graph.qq.com")
        .header("user-agent", api::USER_AGENT)
        .form(&[
            ("response_type", "code"),
            ("client_id", MUSIC_ID),
            ("redirect_uri", REDIRECT_URI),
            ("scope", "get_user_info,get_app_friends"),
            ("state", "state"),
            ("switch", ""),
            ("from_ptlogin", "1"),
            ("src", "1"),
            ("update_auth", "1"),
            ("openapi", "1010_1030"),
            ("g_tk", &sign::g_tk(&key).to_string()),
            ("auth_time", &clock::now_utc_ms().to_string()),
            ("ui", &random_id()),
        ])
        .timeout_ms(TIMEOUT_MS)
        .no_redirects()
        .send()
        .map_err(failed)?;
    let next = sent.header("location").unwrap_or_default();
    match code_in(next) {
        Some(code) => Ok(code),
        None => {
            jf_plugin_sdk::warn!("QQ gave no code for QQ Music (HTTP {})", sent.status);
            Err(changed())
        }
    }
}

/// The one-time code in the address QQ sends the browser to.
fn code_in(address: &str) -> Option<String> {
    let query = address.split('#').next()?.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("code="))
        .filter(|code| !code.is_empty() && code.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(str::to_string)
}

/// A random id in the usual form (8-4-4-4-12 hex digits), one for each sign-in.
fn random_id() -> String {
    let random = crypto::random_bytes(16).unwrap_or_else(|_| vec![0; 16]);
    let mut out = String::new();
    for (at, byte) in random.iter().enumerate() {
        if matches!(at, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        out.push_str(&format!("{byte:02X}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answers_words() {
        assert_eq!(
            callback("ptuiCB('66','0','','0','二维码未失效。(123456)', '')\n").unwrap(),
            ["66", "0", "", "0", "二维码未失效。(123456)", ""]
        );
        assert_eq!(
            callback(r"ptuiCB('0','0','https://a.example/x?y=1','0','ok)', 'O\'Neil \\ (mock)');").unwrap(),
            [
                "0",
                "0",
                "https://a.example/x?y=1",
                "0",
                "ok)",
                r"O'Neil \ (mock)"
            ]
        );
        for bad in ["", "<html>", "ptuiCB()", "ptuiCB('66", "other('66')"] {
            assert_eq!(callback(bad), None, "{bad}");
        }
    }

    #[test]
    fn finds_the_code() {
        let address = "https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/&code=MOCK01&state=state";
        assert_eq!(code_in(address).as_deref(), Some("MOCK01"));
        for none in [
            "",
            "https://y.qq.com/portal/wx_redirect.html",
            "https://y.qq.com/?code=",
            "https://y.qq.com/?xcode=1",
            "https://y.qq.com/?code=a<b",
        ] {
            assert_eq!(code_in(none), None, "{none}");
        }
    }
}
