//! A mock of the QQ Music web API (u.y.qq.com) and of WeChat's and QQ's web
//! QR sign-ins, for the integration tests.
//!
//! It answers the calls the plugin makes the way this plugin's author
//! understands the services to answer them (they could not be reached from
//! where the plugin was written; see the README for what to check first). It
//! is strict where the protocol is: every API request must carry a `sign`
//! that matches its body (checked with the mock's own implementation of the
//! scheme), the web player's referer and a `comm` block whose `g_tk` matches
//! its key; signed-in calls want a live session key; anything else is
//! recorded as a violation. The library it serves (`fixtures/library.json`)
//! is invented.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jf_community_testsupport::{Request, Response, TestServer, split_host};
use md5::{Digest, Md5};
use serde_json::{Value, json};

/// QQ Music's app id on WeChat's web sign-in.
pub const WECHAT_APP_ID: &str = "wx48db31d50e334801";
/// What the mock streams: not music.
pub const AUDIO: &[u8] = b"mock audio bytes, not music";
/// What the mock serves for pictures.
pub const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\nmock picture";

/// One API call as the mock received it.
#[derive(Debug, Clone)]
pub struct Call {
    pub module: String,
    pub method: String,
    pub param: Value,
    pub comm: Value,
    pub cookies: String,
}

/// What the mock remembers and how it behaves.
#[derive(Debug, Default)]
pub struct State {
    /// Every API call.
    pub calls: Vec<Call>,
    /// Everything the plugin did that the protocol does not allow.
    pub violations: Vec<String>,
    /// Media paths fetched (`host/path`).
    pub served: Vec<String>,
    /// What WeChat's long poll answers, in order (the last one repeats).
    pub wechat_script: Vec<u32>,
    /// What QQ's sign-in answers, in order (the last one repeats). 1 drops
    /// the connection.
    pub qq_script: Vec<u32>,
    /// Where QQ's "done" leads instead of its own page.
    pub qq_leads_to: Option<String>,
    /// The code QQ Music answers a sign-in with, when not 0.
    pub login_code: i64,
    /// `keyExpiresIn` given with new session keys.
    pub key_lifetime_s: u64,
    /// Whether renewing a key works.
    pub refresh_works: bool,
    /// Sign-in answers without the account's encrypted number, as for a
    /// session an earlier version kept.
    pub omit_encrypt_uin: bool,
    polls: HashMap<String, usize>,
    pages: u32,
    codes: Vec<String>,
    /// Live session keys.
    keys: Vec<String>,
    issued: u32,
}

/// The running mock.
pub struct Mock {
    pub server: TestServer,
    pub state: Arc<Mutex<State>>,
}

impl Mock {
    /// A mock whose WeChat sign-in goes waiting → scanned → confirmed.
    pub fn start() -> Mock {
        Mock::with(|state| state.wechat_script = vec![408, 404, 405])
    }

    /// A mock set up by `setup`.
    pub fn with(setup: impl FnOnce(&mut State)) -> Mock {
        let mut state = State {
            key_lifetime_s: 259_200,
            refresh_works: true,
            ..State::default()
        };
        setup(&mut state);
        let state = Arc::new(Mutex::new(state));
        let library: Value = serde_json::from_str(include_str!("../fixtures/library.json")).unwrap();
        let shared = state.clone();
        let server = TestServer::start(move |request| handle(&library, &shared, request));
        Mock { server, state }
    }

    /// Every API call so far.
    pub fn calls(&self) -> Vec<Call> {
        self.state.lock().unwrap().calls.clone()
    }

    /// How many calls went to `module.method`.
    pub fn count(&self, module: &str, method: &str) -> usize {
        self.calls()
            .iter()
            .filter(|c| c.module == module && c.method == method)
            .count()
    }

    /// Protocol violations so far.
    pub fn violations(&self) -> Vec<String> {
        self.state.lock().unwrap().violations.clone()
    }

    /// Forgets the calls so far.
    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap();
        state.calls.clear();
        state.served.clear();
    }

    /// Ends every session key, as when keys expire.
    pub fn expire_keys(&self) {
        self.state.lock().unwrap().keys.clear();
    }
}

/// The signature, computed the way the description of the web player's
/// scheme reads, independently of the plugin's code: three bytes at a time
/// into four symbols, the last byte into two.
pub fn expected_sign(body: &[u8]) -> String {
    const MIX: [u8; 16] = [
        212, 45, 80, 68, 195, 163, 163, 203, 157, 220, 254, 91, 204, 79, 104, 6,
    ];
    const SYMBOLS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let hex: Vec<char> = Md5::digest(body)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<String>()
        .chars()
        .collect();
    let pick = |positions: &[usize]| positions.iter().map(|&i| hex[i]).collect::<String>();
    let mixed: Vec<u8> = (0..16)
        .map(|i| {
            let byte = u8::from_str_radix(&hex[2 * i..2 * i + 2].iter().collect::<String>(), 16).unwrap();
            byte ^ MIX[i]
        })
        .collect();
    let mut middle = String::new();
    for group in 0..5 {
        let (a, b, c) = (mixed[group * 3], mixed[group * 3 + 1], mixed[group * 3 + 2]);
        for index in [
            a >> 2,
            ((a & 3) << 4) | (b >> 4),
            ((b & 15) << 2) | (c >> 6),
            c & 63,
        ] {
            middle.push(SYMBOLS[usize::from(index)] as char);
        }
    }
    let last = mixed[15];
    middle.push(SYMBOLS[usize::from(last >> 2)] as char);
    middle.push(SYMBOLS[usize::from((last & 3) << 4)] as char);
    let middle: String = middle.chars().filter(|c| !matches!(c, '/' | '+')).collect();
    format!(
        "zzb{}",
        (pick(&[21, 4, 9, 26, 16, 20, 27, 30]) + &middle + &pick(&[18, 11, 3, 2, 1, 7, 6, 25]))
            .to_lowercase()
    )
}

/// `g_tk` of a key.
fn g_tk(key: &str) -> u64 {
    let mut hash: u64 = 5381;
    for unit in key.encode_utf16() {
        hash = (hash + ((hash << 5) & 0xffff_ffff) + u64::from(unit)) & 0xffff_ffff;
    }
    hash & 0x7fff_ffff
}

fn handle(library: &Value, state: &Mutex<State>, request: &Request) -> Response {
    let Some((host, path)) = split_host(request.path()) else {
        return Response::text(404, "not found");
    };
    match host {
        "u.y.qq.com" => api(library, state, request, path),
        "open.weixin.qq.com" => wechat_page(state, request, path),
        "lp.open.weixin.qq.com" => wechat_poll(state, request, path),
        "ssl.ptlogin2.qq.com" => qq_sign_in(state, request, path),
        "ssl.ptlogin2.graph.qq.com" => qq_check(state, request, path),
        "graph.qq.com" => qq_authorize(state, request, path),
        "c.y.qq.com" => profile(library, state, request, path),
        "y.gtimg.cn" | "qpic.y.qq.com" => media(state, request, host, path, PICTURE, "image/jpeg"),
        _ if host.ends_with(".stream.qqmusic.qq.com") => {
            media(state, request, host, path, AUDIO, "audio/mpeg")
        }
        _ => {
            state.lock().unwrap().violations.push(format!(
                "a request to {host}, which the plugin should never contact"
            ));
            Response::text(404, "not found")
        }
    }
}

fn media(
    state: &Mutex<State>,
    request: &Request,
    host: &str,
    path: &str,
    body: &[u8],
    kind: &str,
) -> Response {
    let mut state = state.lock().unwrap();
    if request.method != "GET" {
        state.violations.push(format!("{} {host}{path}", request.method));
    }
    state.served.push(format!("{host}{path}"));
    Response::new(200, body.to_vec()).header("content-type", kind)
}

/// The web profile's older interface on c.y.qq.com: the saved albums
/// (`reqtype` 2) and playlists (3), a GET with the session's cookies.
fn profile(library: &Value, state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    if request.method != "GET" || path != "/fav/fcgi-bin/fcg_get_profile_order_asset.fcg" {
        state.violations.push(format!(
            "{} c.y.qq.com{path}: not the saved-assets list",
            request.method
        ));
        return Response::text(404, "not found");
    }
    let musicid = library["account"]["musicid"].to_string();
    let cookies = request.header("cookie").unwrap_or_default().to_string();
    let key = cookies
        .split(';')
        .find_map(|c| c.trim().strip_prefix("qm_keyst="))
        .unwrap_or_default()
        .to_string();
    let query = |name: &str| request.query(name).unwrap_or_default().to_string();
    if request.header("referer") != Some("https://y.qq.com/") {
        state
            .violations
            .push(format!("profile: referer {:?}", request.header("referer")));
    }
    if query("g_tk") != g_tk(&key).to_string() || query("userid") != musicid || query("format") != "json" {
        state.violations.push(format!(
            "profile asked with g_tk {}, userid {}, format {}",
            query("g_tk"),
            query("userid"),
            query("format")
        ));
    }
    let reqtype = query("reqtype");
    state.calls.push(Call {
        module: "c.y.qq.com".into(),
        method: "fcg_get_profile_order_asset".into(),
        param: json!({ "reqtype": reqtype, "sin": query("sin"), "ein": query("ein") }),
        comm: Value::Null,
        cookies: cookies.clone(),
    });
    let signed_in = state.keys.contains(&key) && cookies.contains(&format!("uin={musicid}"));
    if !signed_in {
        return Response::json(&json!({ "code": 1000, "subcode": 1000, "msg": "mock: not signed in" }));
    }
    let sin: usize = query("sin").parse().unwrap_or(0);
    let ein: usize = query("ein").parse().unwrap_or(sin);
    let count = ein.saturating_sub(sin) + 1;
    let (list, total, entries): (&str, &str, Vec<Value>) = match reqtype.as_str() {
        "2" => (
            "albumlist",
            "totalalbum",
            mids(&library["saved_albums"])
                .iter()
                .filter_map(|mid| {
                    let album = library["albums"]
                        .as_array()?
                        .iter()
                        .find(|a| a["albumMID"] == mid.as_str())?;
                    Some(json!({
                        "albumid": album["albumID"], "albummid": album["albumMID"],
                        "albumname": album["albumName"], "singername": album["singer_list"][0]["name"],
                        "pubtime": album["pubtime"], "songnum": album["songs"].as_array().map_or(0, Vec::len)
                    }))
                })
                .collect(),
        ),
        "3" => (
            "cdlist",
            "totaldiss",
            library["saved_playlists"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|tid| {
                    let list = library["playlists"]
                        .as_array()?
                        .iter()
                        .find(|l| &l["tid"] == tid)?;
                    Some(json!({
                        "dissid": list["tid"], "dissname": list["dirName"], "logo": list["picUrl"],
                        "nickname": list["owner"], "listennum": list["listennum"],
                        "songnum": list["songs"].as_array().map_or(0, Vec::len)
                    }))
                })
                .collect(),
        ),
        other => {
            state.violations.push(format!("profile reqtype {other:?}"));
            return Response::json(&json!({ "code": -1 }));
        }
    };
    let mut body = json!({ "code": 0, "subcode": 0, "data": {} });
    body["data"][total] = json!(entries.len());
    body["data"][list] = Value::Array(window(&entries, sin, count));
    Response::json(&body)
}

fn wechat_page(state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    if path != "/connect/qrconnect" {
        state.violations.push(format!("open.weixin.qq.com{path}"));
        return Response::text(404, "not found");
    }
    let redirect = request.query("redirect_uri").unwrap_or_default();
    if request.query("appid").as_deref() != Some(WECHAT_APP_ID)
        || request.query("response_type").as_deref() != Some("code")
        || request.query("scope").as_deref() != Some("snsapi_login")
        || !redirect.starts_with("https://y.qq.com/")
    {
        state
            .violations
            .push(format!("WeChat sign-in page asked as {}", request.target));
    }
    state.pages += 1;
    let html = format!(
        "<!DOCTYPE html><html><head><title>mock WeChat sign-in</title></head><body>\
         <div class=\"wrp_code\"><img class=\"qrcode lightBorder\" src=\"/connect/qrcode/091MockUuid{:04}\" /></div>\
         </body></html>",
        state.pages
    );
    Response::new(200, html).header("content-type", "text/html; charset=utf-8")
}

fn wechat_poll(state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    if path != "/connect/l/qrconnect" {
        state.violations.push(format!("lp.open.weixin.qq.com{path}"));
        return Response::text(404, "not found");
    }
    let uuid = request.query("uuid").unwrap_or_default();
    if !uuid.starts_with("091MockUuid") {
        return Response::new(200, "window.wx_errcode=402;window.wx_code='';");
    }
    let last = state.wechat_script.len().saturating_sub(1);
    let polls = state.polls.entry(uuid).or_insert(0);
    let index = (*polls).min(last);
    *polls += 1;
    let status = state.wechat_script.get(index).copied().unwrap_or(402);
    let code = if status == 405 {
        let code = format!("081MockWxCode{:04}", state.codes.len() + 1);
        state.codes.push(code.clone());
        code
    } else {
        String::new()
    };
    Response::new(
        200,
        format!("window.wx_errcode={status};window.wx_code='{code}';"),
    )
    .header("content-type", "application/javascript")
}

/// The text of the QR code QQ's mock draws.
pub const QQ_CODE: &str = "https://txz.qq.com/p?k=Mock-0123456789_abcdefghijkl&f=716027609";
/// The cookies QQ's mock sets on the way (invented values).
const QRSIG: &str = "mock-qrsig-0123456789abcdef";
const P_SKEY: &str = "mock*p_skey_0001";

/// The hash of `qrsig` every poll must repeat: as `g_tk`, from 0.
fn qr_token(name: &str) -> u64 {
    name.bytes()
        .fold(0u64, |hash, byte| (hash * 33 + u64::from(byte)) & 0xffff_ffff)
        & 0x7fff_ffff
}

/// A PNG of `text` as a QR code, three pixels a module and without a frame, as QQ's server draws it.
fn qr_picture(text: &str) -> Vec<u8> {
    let code = qrcode::QrCode::new(text).unwrap();
    let (side, colours) = (code.width() * 3, code.to_colors());
    let pixels: Vec<u8> = (0..side * side)
        .map(|at| match colours[at / side / 3 * code.width() + at % side / 3] {
            qrcode::Color::Dark => 0,
            qrcode::Color::Light => 255,
        })
        .collect();
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, side as u32, side as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    png
}

fn has_cookie(request: &Request, name: &str, value: &str) -> bool {
    let wanted = format!("{name}={value}");
    let cookies = request.header("cookie").unwrap_or_default();
    cookies.split(';').any(|cookie| cookie.trim() == wanted)
}

/// QQ's web sign-in: the QR code, and how it is going.
fn qq_sign_in(state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    let is = |name: &str, value: &str| request.query(name).as_deref() == Some(value);
    let from_the_page = request.header("referer") == Some("https://xui.ptlogin2.qq.com/")
        && is("daid", "383")
        && is("pt_3rd_aid", "100497308");
    match path {
        "/ptqrshow" => {
            if !from_the_page || !is("appid", "716027609") {
                state
                    .violations
                    .push(format!("ptqrshow asked as {}", request.target));
            }
            Response::new(200, qr_picture(QQ_CODE))
                .header("content-type", "image/png")
                .header("set-cookie", &format!("qrsig={QRSIG}; Path=/"))
        }
        "/ptqrlogin" => {
            if !from_the_page
                || !is("aid", "716027609")
                || !is("u1", "https://graph.qq.com/oauth2.0/login_jump")
                || !is("ptqrtoken", &qr_token(QRSIG).to_string())
                || !has_cookie(request, "qrsig", QRSIG)
            {
                state
                    .violations
                    .push(format!("ptqrlogin asked as {}", request.target));
            }
            let last = state.qq_script.len().saturating_sub(1);
            let polls = state.polls.entry("qq".into()).or_insert(0);
            let index = (*polls).min(last);
            *polls += 1;
            let done = "https://ssl.ptlogin2.graph.qq.com/check_sig?pttype=1&uin=7000001&service=ptqrlogin\
                        &nodirect=0&ptsigx=mocksigx0001&s_url=https%3A%2F%2Fgraph.qq.com%2Foauth2.0%2Flogin_jump";
            let next = state.qq_leads_to.clone().unwrap_or_else(|| done.into());
            let text = match state.qq_script.get(index).copied().unwrap_or(65) {
                1 => return Response::hang_up(),
                0 => format!("ptuiCB('0','0','{next}','0','登录成功！', 'Mock QQ Listener');"),
                66 => "ptuiCB('66','0','','0','二维码未失效。', '')".into(),
                67 => "ptuiCB('67','0','','0','二维码认证中。', '')".into(),
                code => format!("ptuiCB('{code}','0','','0','模拟：{code}', '')"),
            };
            Response::new(200, text).header("content-type", "application/javascript")
        }
        _ => {
            state.violations.push(format!("ssl.ptlogin2.qq.com{path}"));
            Response::text(404, "not found")
        }
    }
}

/// The address QQ's "done" leads to: it signs the browser in to QQ Connect.
fn qq_check(state: &Mutex<State>, request: &Request, path: &str) -> Response {
    if path != "/check_sig" || request.query("ptsigx").as_deref() != Some("mocksigx0001") {
        let mut state = state.lock().unwrap();
        state
            .violations
            .push(format!("QQ's check asked as {}", request.target));
        return Response::text(403, "mock: no such sign-in");
    }
    Response::new(302, "")
        .header("location", "https://graph.qq.com/oauth2.0/login_jump")
        .header(
            "set-cookie",
            "p_skey=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/",
        )
        .header("set-cookie", &format!("p_skey={P_SKEY}; Path=/"))
        .header("set-cookie", "p_uin=o07000001; Path=/")
}

/// The button on QQ's page that lets QQ Music know the account.
fn qq_authorize(state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    let form = request.form_pairs();
    let is = |name: &str, value: &str| form.iter().any(|(n, v)| n == name && v == value);
    if request.method != "POST"
        || path != "/oauth2.0/authorize"
        || !is("response_type", "code")
        || !is("client_id", "100497308")
        || !is("g_tk", &g_tk(P_SKEY).to_string())
        || !form
            .iter()
            .any(|(n, v)| n == "redirect_uri" && v.starts_with("https://y.qq.com/portal/"))
        || !has_cookie(request, "p_skey", P_SKEY)
    {
        state
            .violations
            .push(format!("QQ's authorize asked with {form:?}"));
        return Response::new(200, "<html>mock: sign in first</html>");
    }
    let code = format!("MOCKQQCODE{:04}", state.codes.len() + 1);
    state.codes.push(code.clone());
    Response::new(302, "").header(
        "location",
        &format!("https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/&code={code}&state=state"),
    )
}

fn api(library: &Value, state: &Mutex<State>, request: &Request, path: &str) -> Response {
    let mut state = state.lock().unwrap();
    let mut violations = Vec::new();
    if path != "/cgi-bin/musics.fcg" || request.method != "POST" {
        violations.push(format!("{} {path}: not a POST to musics.fcg", request.method));
    }
    let sign = request.query("sign").unwrap_or_default();
    if sign != expected_sign(&request.body) {
        violations.push(format!("{path}: sign {sign:?} does not match the body"));
    }
    if !request
        .query("_")
        .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
    {
        violations.push(format!("{path}: no _ time stamp"));
    }
    if request.header("referer") != Some("https://y.qq.com/") {
        violations.push(format!("{path}: referer {:?}", request.header("referer")));
    }
    if !request
        .header("user-agent")
        .is_some_and(|ua| ua.starts_with("Mozilla/5.0"))
    {
        violations.push(format!("{path}: not a browser user agent"));
    }
    let Ok(body) = serde_json::from_slice::<Value>(&request.body) else {
        violations.push(format!("{path}: the body is not JSON"));
        state.violations.extend(violations);
        return Response::json(&json!({ "code": 500001 }));
    };
    let comm = body["comm"].clone();
    let key = comm["authst"].as_str().unwrap_or_default().to_string();
    if comm["g_tk"].as_u64() != Some(g_tk(&key)) || comm["g_tk_new_20200303"] != comm["g_tk"] {
        violations.push(format!("{path}: g_tk {} for key {key:?}", comm["g_tk"]));
    }
    if comm["ct"] != 24 || comm["format"] != "json" {
        violations.push(format!("{path}: comm {comm}"));
    }
    let cookies = request.header("cookie").unwrap_or_default().to_string();
    let signed_in = !key.is_empty()
        && state.keys.contains(&key)
        && comm["uin"] == library["account"]["musicid"]
        && cookies.contains(&format!("qm_keyst={key}"));
    let mut answer = json!({ "code": 0, "ts": 1_700_000_000_000_u64 });
    let parts: Vec<(String, Value)> = body
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| k.starts_with("req_"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    if parts.is_empty() {
        violations.push(format!("{path}: no req_ part"));
    }
    state.violations.extend(violations);
    for (name, part) in parts {
        let module = part["module"].as_str().unwrap_or_default().to_string();
        let method = part["method"].as_str().unwrap_or_default().to_string();
        let param = part["param"].clone();
        state.calls.push(Call {
            module: module.clone(),
            method: method.clone(),
            param: param.clone(),
            comm: comm.clone(),
            cookies: cookies.clone(),
        });
        answer[name] = call(library, &mut state, &module, &method, &param, &comm, signed_in);
    }
    Response::json(&answer)
}

fn data(data: Value) -> Value {
    json!({ "code": 0, "data": data })
}

fn needs_session() -> Value {
    json!({ "code": 1000, "msg": "mock: not signed in" })
}

/// A song as QQ Music sends it.
fn song(library: &Value, mid: &str) -> Option<Value> {
    let mut song = library["songs"]
        .as_array()?
        .iter()
        .find(|s| s["mid"] == mid)?
        .clone();
    let object = song.as_object_mut()?;
    object.remove("stream");
    object.remove("result");
    Some(song)
}

fn raw_song<'a>(library: &'a Value, mid: &str) -> Option<&'a Value> {
    library["songs"].as_array()?.iter().find(|s| s["mid"] == mid)
}

fn mids(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|l| l.iter().filter_map(|m| m.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn window<T: Clone>(list: &[T], begin: usize, count: usize) -> Vec<T> {
    list.iter().skip(begin).take(count).cloned().collect()
}

fn base64(text: &str) -> String {
    jf_community_common::base64::encode(text.as_bytes())
}

fn new_key(state: &mut State) -> (String, String) {
    state.issued += 1;
    let key = format!("W_X_mock_key_{:04}", state.issued);
    state.keys.push(key.clone());
    (key, format!("mock_refresh_{:04}", state.issued))
}

fn call(
    library: &Value,
    state: &mut State,
    module: &str,
    method: &str,
    param: &Value,
    comm: &Value,
    signed_in: bool,
) -> Value {
    let account = &library["account"];
    match (module, method) {
        ("music.login.LoginServer" | "QQConnectLogin.LoginServer", "Login" | "QQLogin") => {
            if state.login_code != 0 {
                return json!({ "code": state.login_code, "msg": "模拟：拒绝登录" });
            }
            // WeChat's codes and QQ's go to calls of their own; both kinds of keys are renewed in one.
            let by_qq = comm["tmeLoginType"] == 2;
            let own_call = match by_qq {
                true => (module, method) == ("QQConnectLogin.LoginServer", "QQLogin"),
                false => (module, method) == ("music.login.LoginServer", "Login"),
            };
            let renewing =
                (module, method) == ("music.login.LoginServer", "Login") && param["code"].is_null();
            if !(own_call || renewing) || !matches!(comm["tmeLoginType"].as_u64(), Some(1 | 2)) {
                state.violations.push(format!(
                    "{module}.{method} with tmeLoginType {}",
                    comm["tmeLoginType"]
                ));
            }
            if by_qq && renewing && param["openid"] != "mock-openid" {
                state
                    .violations
                    .push(format!("renewal of a QQ session without its openid: {param}"));
            }
            if let Some(code) = param["code"].as_str() {
                if !by_qq && param["strAppid"] != WECHAT_APP_ID {
                    state
                        .violations
                        .push(format!("Login with strAppid {}", param["strAppid"]));
                }
                if !state.codes.iter().any(|c| c == code) {
                    return json!({ "code": 1000, "msg": "mock: unknown code" });
                }
                state.codes.retain(|c| c != code);
            } else if let Some(refresh) = param["refresh_key"].as_str() {
                if !state.refresh_works || !refresh.starts_with("mock_refresh_") {
                    return json!({ "code": 1000, "msg": "mock: cannot renew" });
                }
                state.violations.extend(
                    (param["musicid"] != account["musicid"])
                        .then(|| format!("renewal for musicid {}", param["musicid"])),
                );
            } else {
                state
                    .violations
                    .push(format!("Login without code or refresh key: {param}"));
                return json!({ "code": 1000 });
            }
            let (key, refresh) = new_key(state);
            let mut answer = json!({
                "musicid": account["musicid"], "str_musicid": account["musicid"].to_string(),
                "musickey": key, "refresh_key": refresh, "refresh_token": "mock_refresh_token",
                "keyExpiresIn": state.key_lifetime_s, "encryptUin": account["encrypt_uin"],
                "loginType": comm["tmeLoginType"], "openid": "mock-openid", "access_token": "mock-access-token"
            });
            if state.omit_encrypt_uin {
                answer.as_object_mut().unwrap().remove("encryptUin");
            }
            data(answer)
        }
        ("music.UserInfo.userInfoServer", "GetLoginUserInfo") if signed_in => {
            data(json!({ "info": { "nick": account["nick"], "uin": account["musicid"] } }))
        }
        ("music.UserInfo.userInfoServer", "GetLoginUserInfo") => needs_session(),
        ("music.search.SearchCgiService", "DoSearchForQQMusicDesktop") => search(library, param),
        ("music.pf_song_detail_svr", "get_song_detail_yqq") => {
            let mid = param["song_mid"].as_str().unwrap_or_default();
            match song(library, mid) {
                Some(track) => {
                    let info = library["song_info"].get(mid).cloned().unwrap_or(json!([]));
                    data(json!({ "track_info": track, "info": info, "extras": {} }))
                }
                None => json!({ "code": 24001, "msg": "mock: no such song" }),
            }
        }
        ("vkey.GetVkeyServer", "CgiGetVkey") if !signed_in => needs_session(),
        ("vkey.GetVkeyServer", "CgiGetVkey") => vkey(library, state, param),
        ("music.musichallSong.PlayLyricInfo", "GetPlayLyricInfo") => {
            if param["qrc"] != 0 {
                state.violations.push("asked for QRC lyrics".into());
            }
            let mid = param["songMID"].as_str().unwrap_or_default();
            match library["lyrics"].get(mid) {
                Some(found) => data(json!({
                    "songID": 0, "crypt": found["crypt"].as_i64().unwrap_or(0),
                    "lyric": base64(found["lyric"].as_str().unwrap_or_default()),
                    "trans": base64(found["trans"].as_str().unwrap_or_default()),
                    "roma": ""
                })),
                None => data(json!({ "songID": 0, "crypt": 0, "lyric": "", "trans": "", "roma": "" })),
            }
        }
        ("music.musichallAlbum.AlbumSongList", "GetAlbumSongList") => {
            let album = library["albums"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["albumMID"] == param["albumMid"]);
            match album {
                Some(album) => {
                    let all: Vec<Value> = mids(&album["songs"])
                        .iter()
                        .filter_map(|mid| song(library, mid))
                        .map(|s| json!({ "songInfo": s, "listenCount": 0 }))
                        .collect();
                    let begin = param["begin"].as_u64().unwrap_or(0) as usize;
                    let num = param["num"].as_u64().unwrap_or(30) as usize;
                    data(
                        json!({ "albumMid": album["albumMID"], "totalNum": all.len(), "songList": window(&all, begin, num) }),
                    )
                }
                None => json!({ "code": 24001, "msg": "mock: no such album" }),
            }
        }
        ("music.musichallAlbum.AlbumListServer", "GetAlbumList") => {
            let all: Vec<Value> = library["albums"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|a| a["singer_list"][0]["mid"] == param["singerMid"])
                .map(|a| {
                    json!({
                        "albumMid": a["albumMID"], "albumName": a["albumName"], "publishDate": a["publicTime"],
                        "singerName": a["singer_list"][0]["name"], "totalNum": mids(&a["songs"]).len()
                    })
                })
                .collect();
            let begin = param["begin"].as_u64().unwrap_or(0) as usize;
            let num = param["num"].as_u64().unwrap_or(30) as usize;
            data(
                json!({ "singerMid": param["singerMid"], "total": all.len(), "albumList": window(&all, begin, num) }),
            )
        }
        ("music.recommend.RecommendFeed", "get_recommend_feed") if !signed_in => needs_session(),
        // The recommend feed: shelves of niches of cards; the daily 30 is the
        // playlist card with subtype 510.
        ("music.recommend.RecommendFeed", "get_recommend_feed") => data(json!({
            "retcode": 0,
            "v_shelf": [
                { "title_content": "mock songs", "v_niche": [ { "v_card": [
                    { "type": 200, "subtype": 0, "id": 9301, "title": "Mock Song One" }
                ] } ] },
                { "title_content": "mock picks", "v_niche": [ { "v_card": [
                    { "type": 500, "subtype": 0, "jumptype": 10014, "id": 8100001, "title": "Mock Rainy Day Picks" },
                    { "type": 500, "subtype": 510, "jumptype": 10014, "id": library["daily_playlist"].clone(), "title": "每日30首" }
                ] } ] }
            ]
        })),
        ("music.concern.RelationList", "GetFollowSingerList") if !signed_in => needs_session(),
        ("music.concern.RelationList", "GetFollowSingerList") => {
            if param["HostUin"] != account["encrypt_uin"] {
                state
                    .violations
                    .push(format!("followed singers of HostUin {}", param["HostUin"]));
            }
            let all: Vec<Value> = mids(&library["followed_singers"])
                .iter()
                .filter_map(|mid| {
                    let singer = library["singers"]
                        .as_array()?
                        .iter()
                        .find(|s| s["singerMID"] == mid.as_str())?;
                    Some(json!({
                        "MID": singer["singerMID"], "Name": singer["singerName"], "FanNum": 1234,
                        "AvatarUrl": format!("https://y.gtimg.cn/music/photo_new/T001R150x150M000{mid}.jpg")
                    }))
                })
                .collect();
            let from = param["From"].as_u64().unwrap_or(0) as usize;
            let size = param["Size"].as_u64().unwrap_or(10) as usize;
            data(json!({
                "Total": all.len(), "List": window(&all, from, size), "HasMore": from + size < all.len()
            }))
        }
        ("music.musicasset.PlaylistBaseRead", "GetPlaylistByUin") if !signed_in => needs_session(),
        ("music.musicasset.PlaylistBaseRead", "GetPlaylistByUin") => {
            if param["uin"].as_str() != Some(account["musicid"].to_string().as_str()) {
                state
                    .violations
                    .push(format!("playlists of uin {}", param["uin"]));
            }
            let lists: Vec<Value> = library["playlists"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["own"] == true)
                .map(|p| {
                    json!({
                        "tid": p["tid"], "dirId": p["dirId"], "dirName": p["dirName"],
                        "songNum": mids(&p["songs"]).len(), "picUrl": p["picUrl"]
                    })
                })
                .collect();
            data(json!({ "v_playlist": lists, "totoal": lists.len() }))
        }
        ("music.srfDissInfo.aiDissInfo", "uniform_get_Dissinfo") => {
            let list = library["playlists"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["tid"] == param["disstid"]);
            match list {
                Some(list) if (list["own"] == true || list["daily"] == true) && !signed_in => needs_session(),
                Some(list) => {
                    let all: Vec<Value> = mids(&list["songs"])
                        .iter()
                        .filter_map(|mid| song(library, mid))
                        .collect();
                    let begin = param["song_begin"].as_u64().unwrap_or(0) as usize;
                    let num = param["song_num"].as_u64().unwrap_or(30) as usize;
                    data(json!({
                        "code": 0,
                        "dirinfo": {
                            "id": list["tid"], "title": list["dirName"], "picurl": list["picUrl"],
                            "songnum": all.len(), "host_nick": list["owner"], "desc": list["desc"],
                            "listennum": list["listennum"],
                            "tag": list["tags"].as_array().map(|t| t.iter().map(|name| json!({ "id": 1, "name": name })).collect::<Vec<_>>())
                        },
                        "songlist": window(&all, begin, num),
                        "total_song_num": all.len()
                    }))
                }
                None => json!({ "code": 4000, "msg": "mock: no such playlist" }),
            }
        }
        ("playlist.HotRecommendServer", "get_hot_recommend") => {
            if param["cmd"] != 2 {
                state
                    .violations
                    .push(format!("get_hot_recommend with cmd {}", param["cmd"]));
            }
            data(json!({ "v_hot": library["recommended"] }))
        }
        ("musicToplist.ToplistInfoServer", "GetAll") => {
            let toplist: Vec<Value> = library["charts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    let mut c = c.clone();
                    c.as_object_mut().unwrap().remove("songs");
                    c
                })
                .collect();
            data(json!({ "group": [{ "groupId": 0, "groupName": "Mock charts", "toplist": toplist }] }))
        }
        ("musicToplist.ToplistInfoServer", "GetDetail") => {
            let chart = library["charts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["topId"] == param["topId"]);
            match chart {
                Some(chart) if chart["period"] != param["period"] => {
                    json!({ "code": 2000, "msg": "mock: not this chart's period" })
                }
                Some(chart) => {
                    let all: Vec<Value> = mids(&chart["songs"])
                        .iter()
                        .filter_map(|mid| song(library, mid))
                        .collect();
                    let begin = param["offset"].as_u64().unwrap_or(0) as usize;
                    let num = param["num"].as_u64().unwrap_or(30) as usize;
                    data(json!({
                        "data": { "topId": chart["topId"], "title": chart["title"], "totalNum": all.len() },
                        "songInfoList": window(&all, begin, num)
                    }))
                }
                None => json!({ "code": 2000, "msg": "mock: no such chart" }),
            }
        }
        ("newsong.NewSongServer", "get_new_song_info") => {
            if param["type"] != 5 {
                state
                    .violations
                    .push(format!("new songs of type {}", param["type"]));
            }
            let songs: Vec<Value> = mids(&library["new_songs"])
                .iter()
                .filter_map(|mid| song(library, mid))
                .collect();
            data(json!({ "songlist": songs, "lanlist": [{ "type": 5, "lan": "最新" }] }))
        }
        ("newalbum.NewAlbumServer", "get_new_album_info") => {
            let albums: Vec<Value> = mids(&library["new_albums"])
                .iter()
                .filter_map(|mid| {
                    let album = library["albums"]
                        .as_array()?
                        .iter()
                        .find(|a| a["albumMID"] == mid.as_str())?;
                    Some(json!({
                        "id": album["albumID"], "mid": album["albumMID"], "name": album["albumName"],
                        "singers": album["singer_list"],
                        "release_time": album["publicTime"].as_str().unwrap_or_default().replace('-', "")
                    }))
                })
                .collect();
            let num = param["num"].as_u64().unwrap_or(10) as usize;
            data(json!({ "total": albums.len(), "albums": window(&albums, 0, num) }))
        }
        ("music.musichallSinger.SingerInfoInter", "GetSingerDetail") => {
            let mid = param["singer_mids"][0].as_str().unwrap_or_default();
            let singer = library["singers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["singerMID"] == mid);
            match singer {
                Some(singer) => data(json!({ "singer_list": [{
                    "basic_info": { "name": singer["singerName"], "singer_mid": mid, "singer_id": singer["singerID"] },
                    "ex_info": singer["detail"].clone(),
                    "wiki": singer["wiki"].clone()
                }] })),
                None => data(json!({ "singer_list": [] })),
            }
        }
        ("music.globalComment.CommentRead", method @ ("GetNewCommentList" | "GetHotCommentList")) => {
            let key = format!(
                "{}:{}",
                param["BizType"],
                param["BizId"].as_str().unwrap_or_default()
            );
            if !param["BizId"].is_string() {
                state
                    .violations
                    .push(format!("comments asked with BizId {}", param["BizId"]));
            }
            let thread = &library["comments"][key.as_str()];
            let all = thread[if method == "GetHotCommentList" {
                "hot"
            } else {
                "latest"
            }]
            .as_array()
            .cloned()
            .unwrap_or_default();
            let size = param["PageSize"].as_u64().unwrap_or(25) as usize;
            // Pages continue after the last sequence number given.
            let start = match param["LastCommentSeqNo"].as_str().unwrap_or_default() {
                "" => 0,
                seq => all
                    .iter()
                    .position(|c| c["SeqNo"] == seq)
                    .map_or(all.len(), |i| i + 1),
            };
            let page = window(&all, start, size);
            data(json!({
                "TotalCmNum": thread["latest"].as_array().map_or(0, Vec::len),
                "CommentList": { "Comments": page, "HasMore": u8::from(start + size < all.len()) }
            }))
        }
        ("music.musichallAlbum.AlbumInfoServer", "GetAlbumDetail") => {
            let album = library["albums"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["albumMID"] == param["albumMid"]);
            match album {
                Some(album) => {
                    let detail = &album["detail"];
                    data(json!({
                        "basicInfo": {
                            "albumID": album["albumID"], "albumMid": album["albumMID"], "albumName": album["albumName"],
                            "publishDate": album["publicTime"],
                            "desc": detail["desc"], "genre": detail["genre"], "language": detail["language"],
                            "albumType": detail["albumType"]
                        },
                        "company": { "name": detail["company"] },
                        "singer": { "singerList": album["singer_list"] }
                    }))
                }
                None => json!({ "code": 24001, "msg": "mock: no such album" }),
            }
        }
        _ => {
            state
                .violations
                .push(format!("{module}.{method}: a call the mock does not know"));
            json!({ "code": 500001 })
        }
    }
}

fn search(library: &Value, param: &Value) -> Value {
    let query = param["query"].as_str().unwrap_or_default().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let matches = |text: String| {
        let text = text.to_lowercase();
        !words.is_empty() && words.iter().all(|w| text.contains(w))
    };
    let names = |list: &Value| {
        list.as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|s| s["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    };
    let (key, found): (&str, Vec<Value>) = match param["search_type"].as_u64() {
        Some(0) => (
            "song",
            library["songs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| {
                    matches(format!(
                        "{} {}",
                        s["name"].as_str().unwrap_or_default(),
                        names(&s["singer"])
                    ))
                })
                .filter_map(|s| song(library, s["mid"].as_str()?))
                .collect(),
        ),
        Some(1) => (
            "singer",
            library["singers"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| matches(s["singerName"].as_str().unwrap_or_default().to_string()))
                .cloned()
                .collect(),
        ),
        Some(2) => (
            "album",
            library["albums"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|a| {
                    matches(format!(
                        "{} {}",
                        a["albumName"].as_str().unwrap_or_default(),
                        names(&a["singer_list"])
                    ))
                })
                .map(|a| {
                    let mut a = a.clone();
                    a["song_count"] = json!(mids(&a["songs"]).len());
                    a.as_object_mut().unwrap().remove("songs");
                    a
                })
                .collect(),
        ),
        Some(3) => (
            "songlist",
            library["playlists"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| {
                    p["own"] != true && matches(p["dirName"].as_str().unwrap_or_default().to_string())
                })
                .map(|p| {
                    json!({
                        "dissid": p["tid"].to_string(), "dissname": p["dirName"], "imgurl": p["picUrl"],
                        "song_count": mids(&p["songs"]).len(), "creator": { "name": p["owner"] }
                    })
                })
                .collect(),
        ),
        _ => ("song", Vec::new()),
    };
    let page = param["page_num"].as_u64().unwrap_or(1).max(1) as usize;
    let size = param["num_per_page"].as_u64().unwrap_or(10) as usize;
    let list = window(&found, (page - 1) * size, size);
    let mut body = json!({ "song": { "list": [] }, "singer": { "list": [] }, "album": { "list": [] }, "songlist": { "list": [] } });
    body[key]["list"] = Value::Array(list);
    data(json!({ "body": body, "meta": { "sum": found.len(), "curpage": page, "perpage": size } }))
}

fn vkey(library: &Value, state: &mut State, param: &Value) -> Value {
    let uin = library["account"]["musicid"].to_string();
    if param["uin"].as_str() != Some(uin.as_str()) || param["loginflag"] != 1 {
        state.violations.push(format!("vkey asked as {param}"));
    }
    let guid = param["guid"].as_str().unwrap_or_default().to_string();
    if guid.len() != 10 || !guid.bytes().all(|b| b.is_ascii_digit()) {
        state.violations.push(format!("vkey guid {guid:?}"));
    }
    let files = mids(&param["filename"]);
    let mids = mids(&param["songmid"]);
    if mids.len() != files.len() || param["songtype"].as_array().map(Vec::len) != Some(files.len()) {
        state
            .violations
            .push("songmid, songtype and filename differ in length".into());
    }
    let mut preview = String::new();
    let infos: Vec<Value> = mids
        .iter()
        .zip(&files)
        .map(|(mid, file)| {
            let Some(song) = raw_song(library, mid) else {
                return json!({ "songmid": mid, "filename": file, "purl": "", "result": 104400 });
            };
            let media = song["file"]["media_mid"].as_str().unwrap_or_default();
            let size = match &file[..4] {
                "AI00" => song["file"]["size_new"][0].as_u64(),
                "RS01" => song["file"]["size_hires"].as_u64(),
                "F000" => song["file"]["size_flac"].as_u64(),
                "M800" => song["file"]["size_320mp3"].as_u64(),
                "M500" => song["file"]["size_128mp3"].as_u64(),
                _ => song["file"]["size_96aac"].as_u64(),
            };
            // Files this account may not have (the master without its tier).
            let denied = song["denied"]
                .as_array()
                .is_some_and(|d| d.iter().any(|p| p.as_str() == Some(&file[..4])));
            let exists = size.unwrap_or(0) > 0 && !denied && file.contains(media) && !media.is_empty();
            let signed = |name: &str| {
                format!(
                    "{name}?guid={guid}&vkey=MOCKVKEY{}&uin=7000001&fromtag=120032",
                    &file[..4]
                )
            };
            let purl = match song["stream"].as_str().unwrap_or("none") {
                "full" if exists => signed(file),
                "preview" => {
                    preview = signed(&format!("RS02{media}.mp3"));
                    preview.clone()
                }
                _ => String::new(),
            };
            json!({
                "songmid": mid, "filename": file, "purl": purl,
                "result": if purl.is_empty() { song["result"].as_i64().unwrap_or(0) } else { 0 }
            })
        })
        .collect();
    data(json!({
        "midurlinfo": infos,
        "sip": ["http://aqqmusic.tc.qq.com/", "http://ws.stream.qqmusic.qq.com/"],
        "testfile2g": if preview.is_empty() { "RS020000MockMedia3.mp3?vkey=MOCKPREVIEW".to_string() } else { preview.clone() },
        "testfilewifi": "RS020000MockMedia3.mp3?vkey=MOCKPREVIEW"
    }))
}

#[test]
fn signs_like_the_reference() {
    // Not a plugin test: the mock's own signature against the values of the
    // independent Python computation.
    assert_eq!(expected_sign(b""), "zzb98ffe087addcnuyjec90xpfdilcqea80d149dc");
    assert_eq!(expected_sign(b"{}"), "zzb54b0bca3tbwb1hw2zskxzu8buwbpq83199399");
    assert_eq!(g_tk("W_X_mock"), 724_166_652);
}
