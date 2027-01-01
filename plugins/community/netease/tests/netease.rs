//! The NetEase Cloud Music plugin: the real component in the real Jellyfesh
//! plugin host, installed unsigned as a community plugin, against a mock of
//! the weapi service (`mock/mod.rs`, invented data in `fixtures/`).
//!
//! The live service was never reachable from where these tests were written:
//! they show the plugin speaks the protocol as its author understands it,
//! not that NetEase answers that way today (see the README).

mod busy;
mod mock;
mod requests;

use std::path::Path;

use jf_community_testsupport::{
    Env, component, fetch, final_step, install_community, item, kinds, login, next_page, next_step, page,
    production_files, recv, with_mock,
};
use jf_plugin_host::manifest::CookieUrl;
use jf_plugin_host::{
    AuthKind, AuthStep, CallError, Capability, DownloadQuality, FieldValue, HostError, Item, ItemKind,
    LibraryStorage, LyricFormat, PluginError, Quality, SecretStore, SignatureStatus, UnplayableReason,
};
use mock::{AUDIO, Mock, PICTURE};
use serde_json::json;

const ID: &str = "community.unofficial.netease";
const PACKAGE: &str = "jf-community-netease";

/// The session the plugin keeps in the keystore, under whichever key the
/// host gives it: `jellyfesh/<id>/session`, or per account
/// `jellyfesh/<id>/<account>/session`.
fn stored_session(env: &Env) -> Option<String> {
    let prefix = format!("jellyfesh/{ID}/");
    env.secrets
        .keys()
        .into_iter()
        .filter(|key| key.starts_with(&prefix) && key.ends_with("/session"))
        .find_map(|key| env.secrets.get(&key).unwrap())
}

fn dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A host with the plugin pointed at the mock.
fn env_for(mock: &Mock) -> Env {
    with_mock(dir(), PACKAGE, &mock.server, json!({})).0
}

/// A mock whose QR sign-in succeeds on the first poll.
fn quick_mock() -> Mock {
    Mock::with(|state| state.qr_script = vec![803])
}

/// Signs in through the QR flow (the mock confirms on its first poll).
fn sign_in(env: &Env) {
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    assert_eq!(
        final_step(&flow),
        AuthStep::Done {
            account: "Mock Listener".into()
        }
    );
}

fn ids(page: &jf_plugin_host::ItemPage) -> Vec<String> {
    page.items.iter().map(|i| i.id.clone()).collect()
}

fn track(id: u64) -> Item {
    item(ItemKind::Track, &format!("ncm:tr:{id}"), "a track")
}

fn plugin_error(result: Result<impl std::fmt::Debug, CallError>) -> PluginError {
    match result {
        Err(CallError::Plugin(error)) => error,
        other => panic!("expected a plugin error, got {other:?}"),
    }
}

fn service_text(result: Result<impl std::fmt::Debug, CallError>) -> String {
    match plugin_error(result) {
        PluginError::Service(text) => text,
        other => panic!("expected a service error, got {other:?}"),
    }
}

/// Everything the plugin tells people is there in every language (plugin API 1.8).
#[test]
fn what_it_says_is_in_every_language() {
    jf_community_testsupport::check_words(dir(), &[]);
}

#[test]
fn installs_only_as_a_community_plugin() {
    let env = Env::new();
    let wasm = component(dir(), PACKAGE, &[]);
    let files = production_files(dir());
    // Community plugins are off by default: the unsigned package is refused.
    assert!(matches!(
        install_community(&env, &files, wasm.clone()),
        Err(HostError::CommunityDisabled)
    ));
    env.host.set_allow_community(true);
    let bytes = files.package(wasm, false);
    let path = env.dir.path().join("netease.jfpkg");
    std::fs::write(&path, bytes).unwrap();
    let info = env.host.install(&path).unwrap();
    assert_eq!(info.id, ID);
    assert_eq!(info.name, "NetEase Cloud Music (Unofficial)");
    assert!(!info.official);
    assert_eq!(info.signature, SignatureStatus::Unsigned);
    assert!(!info.enabled, "community plugins start turned off");
    assert_eq!(info.auth_kinds, vec![AuthKind::Qr, AuthKind::CookieImport]);
    assert_eq!(info.capabilities.len(), 12);
    for capability in [
        Capability::Discover,
        Capability::Details,
        Capability::Comments,
        Capability::Library,
        Capability::Download,
        Capability::Recommendations,
    ] {
        assert!(info.capabilities.contains(&capability), "{capability:?}");
    }
    // Downloads keep audio, which the manifest must say (ADR-0025).
    assert_eq!(info.content_policy.library_storage, LibraryStorage::Full);
    // No quality setting: the app's level decides (ADR-0026).
    assert!(info.settings.get("quality").is_none());
    // API 1.4 (ADR-0029): NetEase's hires and jymaster too.
    assert_eq!(
        info.content_policy.qualities,
        vec![
            Quality::Master,
            Quality::HiRes,
            Quality::Lossless,
            Quality::High,
            Quality::Normal,
            Quality::Low
        ]
    );
    assert_eq!(info.settings["translations"], true);
    assert!(matches!(
        recv(env.host.search(ID, "mock", kinds(&[]), page(5))),
        Err(CallError::Disabled(_))
    ));
    env.host.set_enabled(ID, true).unwrap();
    let capabilities = recv(env.host.capabilities(ID)).unwrap();
    assert!(capabilities.contains(&Capability::ResolveStream));
    assert_eq!(
        capabilities.len(),
        12,
        "seven it reports, and discover, details, comments, library and download"
    );
    // The published package has no way to point it anywhere else.
    assert!(matches!(
        env.host
            .set_settings(ID, &json!({ "mock_origin": "http://127.0.0.1:9" }).to_string()),
        Err(HostError::Settings(_))
    ));
    env.host.set_allow_community(false);
    assert!(matches!(
        recv(env.host.search(ID, "mock", kinds(&[]), page(5))),
        Err(CallError::CommunityDisabled)
    ));
}

#[test]
fn the_published_allowlist_is_netease_alone() {
    let manifest = jf_plugin_host::manifest::parse(&production_files(dir()).manifest).unwrap();
    assert_eq!(manifest.allow.len(), 3);
    assert!(manifest.allow[0].matches_fixed("music.163.com", 443));
    // The page of NetEase's own check, which only the browser opens.
    assert!(manifest.allow[1].matches_fixed("st.music.163.com", 443));
    assert!(manifest.allow[2].matches_fixed("m701.music.126.net", 443));
    assert!(manifest.allow[2].matches_fixed("p1.music.126.net", 443));
    // Of everything pasted, one cookie is read, for one site.
    let import = manifest.cookie_import.as_ref().unwrap();
    assert_eq!(import.names, ["MUSIC_U"]);
    assert!(matches!(&import.url, CookieUrl::Fixed(url) if url.as_str() == "https://music.163.com/"));
    assert!(
        !manifest
            .allow
            .iter()
            .any(|r| r.matches_fixed("music.126.net", 443))
    );
    assert!(
        !manifest
            .allow
            .iter()
            .any(|r| r.matches_fixed("interface.music.163.com", 443))
    );
    assert!(manifest.referenced_settings().is_empty());
    assert_eq!(manifest.max_rps, 3);
    assert!(!manifest.official_claim);
    assert!(!manifest.id.starts_with("org.jellyfesh."));
}

/// The chainId of a QR code: `v1_<device>_web_login_<ms>`; returns the device.
fn chain_device(qr: &str) -> String {
    let chain = qr
        .split_once("&chainId=")
        .map(|(_, chain)| chain)
        .unwrap_or_else(|| panic!("no chainId in {qr}"));
    let rest = chain.strip_prefix("v1_").unwrap_or_else(|| panic!("{chain}"));
    let (device, time) = rest
        .split_once("_web_login_")
        .unwrap_or_else(|| panic!("{chain}"));
    assert!(
        time.len() == 13 && time.bytes().all(|b| b.is_ascii_digit()),
        "{chain}"
    );
    assert_eq!(device.len(), 52, "{chain}");
    assert!(
        device
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)),
        "{chain}"
    );
    device.to_string()
}

#[test]
fn qr_sign_in() {
    let mock = Mock::start();
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr { data, hint, .. } = next_step(&flow) else {
        panic!("expected a QR code");
    };
    // The web player's QR code, with the chainId it adds today.
    assert!(
        data.starts_with("https://music.163.com/login?codekey=mock-unikey-1&chainId=v1_"),
        "{data}"
    );
    let device = chain_device(&data);
    assert!(hint.unwrap().contains("NetEase Cloud Music app"));
    // The web player's page first, as a browser opens it: NetEase's cookie
    // from there and the browser's device cookies go with the key request.
    let requests = mock.server.requests();
    assert_eq!(
        (requests[0].method.as_str(), requests[0].path()),
        ("GET", "/music.163.com/")
    );
    assert_eq!(mock.state.lock().unwrap().pages, 1);
    let unikey = mock
        .decoded()
        .into_iter()
        .find(|d| d.endpoint == "/login/qrcode/unikey")
        .unwrap();
    assert_eq!(unikey.params["type"], 1);
    assert_eq!(unikey.params["noCheckToken"], true);
    for cookie in [
        format!("NMTID={}", mock::NMTID),
        format!("sDeviceId={device}"),
        "WEVNSM=1.0.0".to_string(),
    ] {
        assert!(unikey.cookies.contains(&cookie), "{cookie} in {}", unikey.cookies);
    }
    for cookie in ["_ntes_nuid=", "_ntes_nnid=", "WNMCID="] {
        assert!(unikey.cookies.contains(cookie), "{cookie} in {}", unikey.cookies);
    }
    // Never a NetEase app's identity.
    for app in ["os=", "appver=", "osver=", "channel="] {
        assert!(
            !unikey.cookies.split("; ").any(|c| c.starts_with(app)),
            "{}",
            unikey.cookies
        );
    }
    // 801: still waiting for a scan.
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    // 802: scanned, waiting for the confirmation.
    let AuthStep::Waiting { message } = next_step(&flow) else {
        panic!("expected a waiting step");
    };
    assert!(message.contains("Mock Listener") && message.contains("Confirm"));
    // 803: signed in.
    assert_eq!(
        final_step(&flow),
        AuthStep::Done {
            account: "Mock Listener".into()
        }
    );
    assert_eq!(
        env.host.plugin(ID).unwrap().account.as_deref(),
        Some("Mock Listener")
    );
    // Every poll asked about the same key, as the web player does, with the
    // same device; none after 803.
    let polls: Vec<_> = mock
        .decoded()
        .into_iter()
        .filter(|d| d.endpoint == "/login/qrcode/client/login")
        .collect();
    assert_eq!(polls.len(), 3);
    for poll in &polls {
        assert_eq!(poll.params["key"], "mock-unikey-1");
        assert_eq!(
            (poll.params["type"].clone(), poll.params["noCheckToken"].clone()),
            (json!(1), json!(true))
        );
        assert!(
            poll.cookies.contains(&format!("sDeviceId={device}")),
            "{}",
            poll.cookies
        );
    }
    let stored = stored_session(&env).expect("the session is in the keystore");
    assert!(stored.contains("90001") && stored.contains("mockcsrf0001"));
    // The session cookie stays in the host's jar, which is encrypted on disk.
    assert!(env.files_containing("mock-music-u-1").is_empty());
    assert!(env.files_containing("mockcsrf0001").is_empty());

    mock.clear();
    recv(env.host.browse(
        ID,
        Some(item(ItemKind::Folder, "ncm:f:liked", "Liked Songs")),
        page(10),
    ))
    .unwrap();
    for request in mock.decoded() {
        assert_eq!(
            request.params["csrf_token"], "mockcsrf0001",
            "{}",
            request.endpoint
        );
        assert!(
            request.cookies.contains("MUSIC_U=mock-music-u-1"),
            "{}",
            request.endpoint
        );
    }
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn an_account_keeps_its_device_and_another_gets_its_own() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr { data, .. } = next_step(&flow) else {
        panic!("expected a QR code");
    };
    let device = chain_device(&data);
    assert!(matches!(final_step(&flow), AuthStep::Done { .. }));
    // The account's other requests carry the same device cookies.
    mock.clear();
    recv(env.host.browse(
        ID,
        Some(item(ItemKind::Folder, "ncm:f:liked", "Liked Songs")),
        page(10),
    ))
    .unwrap();
    let decoded = mock.decoded();
    assert!(!decoded.is_empty());
    for request in decoded {
        assert!(
            request.cookies.contains(&format!("sDeviceId={device}")),
            "{}: {}",
            request.endpoint,
            request.cookies
        );
    }
    // Signing in to it again: the same device (the cookies live in its storage).
    let again = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr { data: second, .. } = next_step(&again) else {
        panic!("expected a QR code");
    };
    assert_eq!(chain_device(&second), device);
    drop(again);
    // Another account is another browser.
    let added = env.host.begin_auth_adding(ID, AuthKind::Qr).unwrap();
    let AuthStep::ShowQr { data: third, .. } = next_step(&added) else {
        panic!("expected a QR code");
    };
    assert_ne!(chain_device(&third), device);
}

#[test]
fn a_dropped_poll_keeps_the_step_on_screen() {
    // 0 drops the connection: the code stays; after 802, the wait stays.
    let mock = Mock::with(|state| state.qr_script = vec![0, 801, 0, 0, 802, 0, 803]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr { data: shown, .. } = next_step(&flow) else {
        panic!("expected a QR code");
    };
    for _ in 0..4 {
        match next_step(&flow) {
            AuthStep::ShowQr { data, .. } => assert_eq!(data, shown, "the same code"),
            other => panic!("expected the QR code again, got {other:?}"),
        }
    }
    for _ in 0..2 {
        assert!(matches!(next_step(&flow), AuthStep::Waiting { message } if message.contains("Confirm")));
    }
    assert_eq!(
        next_step(&flow),
        AuthStep::Done {
            account: "Mock Listener".into()
        }
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn three_dropped_polls_in_a_row_end_the_sign_in() {
    let mock = Mock::with(|state| state.qr_script = vec![801, 0, 0, 0]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    for _ in 0..4 {
        assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    }
    let AuthStep::Failed { message } = next_step(&flow) else {
        panic!("expected the sign-in to end");
    };
    assert!(
        message.starts_with("Cannot reach NetEase Cloud Music: "),
        "{message}"
    );
    assert!(message.contains("start again"), "{message}");
    assert_eq!(mock.calls("/login/qrcode/client/login"), 4);
    assert!(stored_session(&env).is_none());
}

/// Some networks, and ad blockers in them, answer a service's name with an
/// address that is none. The sign-in says so, in the person's language.
#[test]
fn a_network_that_blocks_netease_is_named() {
    let env = Env::with_names(&[("music.163.com", "0.0.0.0")]);
    env.host.set_allow_community(true);
    install_community(&env, &production_files(dir()), component(dir(), PACKAGE, &[])).unwrap();
    for (language, says) in [
        (
            "en-GB",
            "Cannot reach NetEase Cloud Music: this network sends music.163.com to 0.0.0.0, which is nowhere; \
             it, or an ad blocker in it, blocks music.163.com. Check the connection and start again.",
        ),
        (
            "zh-Hans-CN",
            "无法连接到网易云音乐：此网络把 music.163.com 指向了不存在的地址 0.0.0.0：网络或其中的广告拦截器屏蔽了 \
             music.163.com。请检查网络连接，然后重新开始。",
        ),
    ] {
        env.host.set_language(language);
        let flow = login(&env.host, ID, AuthKind::Qr);
        assert_eq!(final_step(&flow), AuthStep::Failed { message: says.into() });
    }
}

#[test]
fn netease_turning_the_code_away_names_the_other_way_to_sign_in() {
    let mock = Mock::with(|state| state.qr_script = vec![802, 8821]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    assert!(matches!(next_step(&flow), AuthStep::Waiting { .. }));
    let AuthStep::Failed { message } = next_step(&flow) else {
        panic!("expected the sign-in to end");
    };
    assert!(
        message.contains("code 8821: 请切换其他登录方式或升级新版本再试"),
        "{message}"
    );
    assert!(message.contains("choose Paste Cookies"), "{message}");
    assert!(
        !message.contains("qa-yyy"),
        "no page the app cannot open: {message}"
    );
    assert!(stored_session(&env).is_none());
    assert_eq!(mock.calls("/nuser/account/get"), 0);
}

/// The next step's page to open in the browser.
fn page_to_open(flow: &jf_plugin_host::AuthFlow) -> String {
    match next_step(flow) {
        AuthStep::OpenUrl { url } => url,
        other => panic!("expected a page to open, got {other:?}"),
    }
}

fn message_of(step: AuthStep) -> String {
    match step {
        AuthStep::Waiting { message } | AuthStep::Failed { message } => message,
        other => panic!("expected a message, got {other:?}"),
    }
}

#[test]
fn neteases_own_check_opens_in_the_browser_once_and_the_sign_in_goes_on() {
    // -462 twice (the second while the person is still at it), a dropped poll, then as usual.
    let mock = Mock::with(|state| state.qr_script = vec![801, -462, -462, 0, 801, 802, 803]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr { data: shown, .. } = next_step(&flow) else {
        panic!("expected a QR code");
    };
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    let page = page_to_open(&flow);
    assert!(
        page.ends_with("/st.music.163.com/encrypt-pages?params=mock-0123456789"),
        "{page}"
    );
    for _ in 0..2 {
        let message = message_of(next_step(&flow));
        assert!(message.contains("the page in your browser"), "{message}");
    }
    // Done: the same code is on screen again.
    match next_step(&flow) {
        AuthStep::ShowQr { data, .. } => assert_eq!(data, shown),
        other => panic!("expected the QR code again, got {other:?}"),
    }
    assert!(message_of(next_step(&flow)).contains("Confirm"));
    assert!(matches!(next_step(&flow), AuthStep::Done { .. }));
    // The page is the person's: the plugin never asks for it.
    assert!(
        mock.server
            .requests()
            .iter()
            .all(|r| !r.path().contains("encrypt-pages"))
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn neteases_own_check_may_come_before_the_code() {
    let mock = Mock::with(|state| {
        state.checks_first = 2;
        state.qr_script = vec![803];
    });
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    page_to_open(&flow);
    assert!(message_of(next_step(&flow)).contains("the page in your browser"));
    let AuthStep::ShowQr { data, .. } = next_step(&flow) else {
        panic!("expected a QR code");
    };
    assert!(data.contains("codekey=mock-unikey-1&"), "{data}");
    assert!(matches!(next_step(&flow), AuthStep::Done { .. }));
}

#[test]
fn what_netease_does_not_trust_is_said_with_what_helps() {
    for (code, helps) in [
        (-460, "Turn the VPN off"),
        (10_004, "Open its app or music.163.com"),
    ] {
        let mock = Mock::with(|state| state.qr_script = vec![code]);
        let env = env_for(&mock);
        let flow = login(&env.host, ID, AuthKind::Qr);
        assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
        let message = message_of(next_step(&flow));
        assert!(
            message.contains(helps) && message.contains(&format!("(code {code})")),
            "{message}"
        );
    }
}

/// Signs in with what the person pasted; returns the last step.
fn paste(env: &Env, pasted: &str) -> AuthStep {
    let flow = login(&env.host, ID, AuthKind::CookieImport);
    let AuthStep::AskFields { fields } = next_step(&flow) else {
        panic!("expected a form");
    };
    assert_eq!(fields.len(), 1);
    assert!(fields[0].secret && fields[0].label.contains("MUSIC_U"));
    assert!(fields[0].help.as_deref().unwrap().contains("music.163.com"));
    flow.submit(vec![FieldValue {
        name: fields[0].name.clone(),
        value: pasted.into(),
    }]);
    final_step(&flow)
}

#[test]
fn a_cookie_from_the_browser_signs_in() {
    let mock = Mock::start();
    let env = env_for(&mock);
    let music_u = mock.browser_session();
    // A row of the browser's table of cookies, and another cookie's beside it.
    let step = paste(
        &env,
        &format!("NMTID\t1\t.music.163.com\nMUSIC_U\t{music_u}\t.music.163.com\t/"),
    );
    assert_eq!(
        step,
        AuthStep::Done {
            account: "Mock Listener".into()
        }
    );
    // No QR code was asked for, and the library is the account's.
    assert_eq!(mock.calls("/login/qrcode/unikey"), 0);
    let root = recv(env.host.browse(ID, None, page(10))).unwrap();
    let liked = recv(env.host.browse(ID, Some(root.items[0].clone()), page(10))).unwrap();
    assert!(!liked.items.is_empty());
    for request in mock.decoded() {
        assert!(
            request.cookies.contains(&format!("MUSIC_U={music_u}")) && !request.cookies.contains("NMTID=1"),
            "{}: {}",
            request.endpoint,
            request.cookies
        );
        assert_eq!(request.params["csrf_token"], "");
    }
    // The cookie lives in the host's encrypted jar alone, never in what the plugin keeps.
    assert!(!stored_session(&env).unwrap().contains(&music_u));
    assert!(env.files_containing(&music_u).is_empty());
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());

    recv(env.host.logout(ID)).unwrap();
    assert!(stored_session(&env).is_none());
}

#[test]
fn a_cookie_that_signs_nobody_in_says_so() {
    let mock = Mock::start();
    let env = env_for(&mock);
    let ended = message_of(paste(&env, "MUSIC_U=00ABCDEF00ABCDEF00ABCDEF"));
    assert!(ended.contains("does not know this cookie"), "{ended}");
    let other = message_of(paste(&env, "sessionid=00ABCDEF00ABCDEF"));
    assert!(other.contains("no MUSIC_U cookie"), "{other}");
    assert!(stored_session(&env).is_none());
}

#[test]
fn an_unknown_answer_ends_the_sign_in_with_netease_code_and_words() {
    let mock = Mock::with(|state| state.qr_script = vec![8899]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    let AuthStep::Failed { message } = next_step(&flow) else {
        panic!("expected the sign-in to end");
    };
    assert_eq!(
        message,
        "NetEase Cloud Music stopped the sign-in (code 8899: mock: QR code expired)."
    );
}

#[test]
fn qr_code_expires() {
    let mock = Mock::with(|state| state.qr_script = vec![801, 800]);
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    let AuthStep::Failed { message } = final_step(&flow) else {
        panic!("expected a failure");
    };
    assert!(message.contains("expired"), "{message}");
    assert!(stored_session(&env).is_none());
}

#[test]
fn every_request_is_weapi_encoded() {
    let mock = quick_mock();
    let env = env_for(&mock);
    recv(env.host.search(ID, "mock", kinds(&[]), page(10))).unwrap();
    sign_in(&env);
    recv(env.host.browse(ID, None, page(10))).unwrap();
    recv(env.host.resolve_stream(ID, track(1001), Quality::High)).unwrap();
    let decoded = mock.decoded();
    assert!(decoded.len() >= 7, "{}", decoded.len());
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
    // A fresh random key for every request.
    let mut keys: Vec<&str> = decoded.iter().map(|d| d.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), decoded.len());
    // Signed out, the token is empty; signed in, it is the session's.
    assert_eq!(decoded[0].params["csrf_token"], "");
    assert_eq!(decoded.last().unwrap().query_csrf, "mockcsrf0001");
}

#[test]
fn search_lists_every_kind_and_what_cannot_play() {
    let mock = quick_mock();
    let env = env_for(&mock);
    // Search works without signing in.
    let found = recv(env.host.search(ID, "mock", kinds(&[]), page(20))).unwrap();
    let kinds_found: Vec<ItemKind> = found.items.iter().map(|i| i.kind).collect();
    for kind in [
        ItemKind::Artist,
        ItemKind::Album,
        ItemKind::Playlist,
        ItemKind::Track,
    ] {
        assert!(kinds_found.contains(&kind), "{kind:?}");
    }
    // A tenth of the page each for artists, albums and playlists: the third
    // playlist comes on the next page, after everything else ran out.
    assert_eq!(found.next.as_deref(), Some("-,-,2,-"));
    let rest = recv(
        env.host
            .search(ID, "mock", kinds(&[]), next_page(found.next.clone(), 20)),
    )
    .unwrap();
    assert_eq!(ids(&rest), ["ncm:pl:3003"]);
    assert_eq!(rest.next, None);
    let get = |id: &str| {
        found
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let one = get("ncm:tr:1001");
    assert!(one.playable);
    assert_eq!(one.artist.as_deref(), Some("Mock Artist"));
    assert_eq!(one.album_id.as_deref(), Some("ncm:al:701"));
    assert_eq!(one.duration_ms, Some(200_000));
    assert_eq!(one.year, Some(2020));
    let art = one.artwork.as_ref().expect("cover art");
    assert_eq!(
        art.url,
        format!(
            "{}/p1.music.126.net/mock/album-701.jpg?param=300y300",
            mock.server.url()
        )
    );
    assert_eq!(
        get("ncm:tr:1002").artist.as_deref(),
        Some("Mock Artist, Guest Mock")
    );
    let vip = get("ncm:tr:1003");
    assert!(!vip.playable);
    let reason = vip.unplayable.as_ref().unwrap();
    assert_eq!(reason.reason, UnplayableReason::Paywall);
    assert!(reason.message.as_deref().unwrap().contains("VIP"));
    assert_eq!(
        get("ncm:tr:1004").unplayable.as_ref().unwrap().reason,
        UnplayableReason::Paywall
    );
    assert_eq!(
        get("ncm:tr:1005").unplayable.as_ref().unwrap().reason,
        UnplayableReason::Unavailable
    );
    assert_eq!(get("ncm:ar:501").title, "Mock Artist");
    assert_eq!(get("ncm:al:701").child_count, Some(3));
    assert_eq!(get("ncm:pl:3002").child_count, Some(7));

    // Only tracks, three at a time.
    let first = recv(env.host.search(ID, "mock", kinds(&[ItemKind::Track]), page(3))).unwrap();
    assert_eq!(ids(&first), ["ncm:tr:1001", "ncm:tr:1002", "ncm:tr:1003"]);
    let second = recv(env.host.search(
        ID,
        "mock",
        kinds(&[ItemKind::Track]),
        next_page(first.next.clone(), 3),
    ))
    .unwrap();
    assert_eq!(ids(&second), ["ncm:tr:1004", "ncm:tr:1005", "ncm:tr:1006"]);
    let third = recv(env.host.search(
        ID,
        "mock",
        kinds(&[ItemKind::Track]),
        next_page(second.next.clone(), 3),
    ))
    .unwrap();
    assert_eq!(ids(&third), ["ncm:tr:1007", "ncm:tr:1008"]);
    assert_eq!(third.next, None);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn search_outside_mainland_china_asks_the_older_one() {
    let mock = Mock::with(|state| state.scrambled_search = true);
    let env = env_for(&mock);
    let found = recv(env.host.search(ID, "mock", kinds(&[ItemKind::Track]), page(20))).unwrap();
    assert_eq!(found.items.len(), 8);
    let get = |id: &str| found.items.iter().find(|i| i.id == id).unwrap();
    // As from the web player's own search: covers, names, and what the account may not play.
    assert_eq!(
        get("ncm:tr:1002").artist.as_deref(),
        Some("Mock Artist, Guest Mock")
    );
    assert_eq!(get("ncm:tr:1001").album_id.as_deref(), Some("ncm:al:701"));
    assert!(get("ncm:tr:1001").artwork.is_some());
    assert_eq!(
        get("ncm:tr:1003").unplayable.as_ref().unwrap().reason,
        UnplayableReason::Paywall
    );
    // The scrambled one is asked once; from then on only the older one.
    let all = recv(env.host.search(ID, "mock", kinds(&[]), page(20))).unwrap();
    for kind in [
        ItemKind::Artist,
        ItemKind::Album,
        ItemKind::Playlist,
        ItemKind::Track,
    ] {
        assert!(all.items.iter().any(|i| i.kind == kind), "{kind:?}");
    }
    assert_eq!(mock.calls("/cloudsearch/get/web"), 1);
    assert_eq!(mock.calls("/api/search/get"), 5);
    // A song from another source is found with it too, picture included.
    let mut foreign = item(ItemKind::Track, "elsewhere:1", &get("ncm:tr:1001").title);
    foreign.artist = Some("Mock Artist".into());
    let cover = recv(env.host.artwork(ID, foreign, 300)).unwrap();
    assert!(cover.unwrap().url.contains("album-701.jpg"));
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn search_results_scrambled_everywhere_are_an_error_in_words() {
    let mock = Mock::with(|state| {
        state.scrambled_search = true;
        state.scrambled_older_search = true;
    });
    let env = env_for(&mock);
    let text = service_text(recv(env.host.search(ID, "mock", kinds(&[]), page(10))));
    assert!(text.contains("outside mainland China"), "{text}");
}

#[test]
fn the_library_needs_a_sign_in() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.browse(ID, None, page(10)))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let root = recv(env.host.browse(ID, None, page(10))).unwrap();
    assert_eq!(
        ids(&root),
        [
            "ncm:f:liked",
            "ncm:f:playlists",
            "ncm:f:saved",
            "ncm:f:albums",
            "ncm:f:artists"
        ]
    );

    let liked = recv(env.host.browse(ID, Some(root.items[0].clone()), page(10))).unwrap();
    assert_eq!(ids(&liked), ["ncm:tr:1002", "ncm:tr:1001", "ncm:tr:1007"]);
    assert_eq!(liked.total, Some(3));
    let own = recv(env.host.browse(ID, Some(root.items[1].clone()), page(10))).unwrap();
    assert_eq!(
        ids(&own),
        ["ncm:pl:3002"],
        "the liked songs have their own section"
    );
    let saved = recv(env.host.browse(ID, Some(root.items[2].clone()), page(10))).unwrap();
    assert_eq!(ids(&saved), ["ncm:pl:3003"]);
    assert_eq!(saved.items[0].artist.as_deref(), Some("Someone Else (mock)"));

    // A playlist, three tracks a page: its ids once, then each page's songs.
    mock.clear();
    let list = own.items[0].clone();
    let mut cursor = None;
    let mut seen = Vec::new();
    loop {
        let page = recv(env.host.browse(ID, Some(list.clone()), next_page(cursor, 3))).unwrap();
        assert_eq!(page.total, Some(7));
        seen.extend(ids(&page));
        cursor = page.next.clone();
        if cursor.is_none() {
            break;
        }
    }
    let expected: Vec<String> = (1001..=1007).map(|id| format!("ncm:tr:{id}")).collect();
    assert_eq!(seen, expected, "in the playlist's order");
    assert_eq!(mock.calls("/v6/playlist/detail"), 1);
    assert_eq!(
        mock.calls("/v3/song/detail"),
        1,
        "the first page asked for the songs of the others too"
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// An account whose playlists do not have the liked songs among them: their ids, which NetEase
/// gives in no order.
#[test]
fn liked_songs_without_their_playlist() {
    let mock = quick_mock();
    mock.change(|library| library["playlists"][0]["specialType"] = json!(0));
    let env = env_for(&mock);
    sign_in(&env);
    let liked = recv(env.host.library_likes(ID, ItemKind::Track, page(2))).unwrap();
    assert_eq!(ids(&liked), ["ncm:tr:1001", "ncm:tr:1002"]);
    let rest = recv(
        env.host
            .library_likes(ID, ItemKind::Track, next_page(liked.next, 2)),
    )
    .unwrap();
    assert_eq!(ids(&rest), ["ncm:tr:1007"]);
    assert_eq!(mock.calls("/song/like/get"), 1);
    assert_eq!(mock.calls("/v3/song/detail"), 1);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn albums_and_artists() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![803];
        state.bare_songs = true;
    });
    let env = env_for(&mock);
    sign_in(&env);
    let album = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Album, "ncm:al:701", "Mock Album")),
        page(50),
    ))
    .unwrap();
    assert_eq!(ids(&album), ["ncm:tr:1001", "ncm:tr:1002", "ncm:tr:1007"]);
    assert_eq!(
        album.items.iter().map(|i| i.track_number).collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3)]
    );
    // The album's songs came without privileges, so the plugin asked for them.
    assert_eq!(mock.calls("/v3/song/detail"), 1);
    let members = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Album, "ncm:al:702", "Mock Members Album")),
        page(50),
    ))
    .unwrap();
    assert!(members.items.iter().all(|i| !i.playable));
    assert!(
        members
            .items
            .iter()
            .all(|i| i.unplayable.as_ref().unwrap().reason == UnplayableReason::Paywall)
    );
    let artist = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Artist, "ncm:ar:501", "Mock Artist")),
        page(1),
    ))
    .unwrap();
    assert_eq!(ids(&artist), ["ncm:al:701"]);
    let rest = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Artist, "ncm:ar:501", "Mock Artist")),
        next_page(artist.next.clone(), 1),
    ))
    .unwrap();
    assert_eq!(ids(&rest), ["ncm:al:702"]);
    assert_eq!(rest.next, None);
    assert_eq!(
        plugin_error(recv(env.host.browse(
            ID,
            Some(item(ItemKind::Album, "ncm:al:9", "x")),
            page(5)
        ))),
        PluginError::NotFound
    );
}

#[test]
fn streams_whole_tracks_only() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.resolve_stream(ID, track(1001), Quality::High))),
        PluginError::AuthRequired
    );
    sign_in(&env);

    let stream = recv(env.host.resolve_stream(ID, track(1001), Quality::High)).unwrap();
    assert_eq!(
        stream.url,
        format!(
            "{}/m701.music.126.net/mock/1001-320000.mp3?vuutv=mock",
            mock.server.url()
        )
    );
    assert_eq!(stream.codec.as_deref(), Some("mp3"));
    assert_eq!(stream.bitrate_kbps, Some(320));
    assert!(!stream.cacheable);
    assert!(stream.expires_at_ms.is_some());
    let fetched = fetch(&stream.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, AUDIO));

    let lossless = recv(env.host.resolve_stream(ID, track(1007), Quality::Lossless)).unwrap();
    assert_eq!(
        (lossless.codec.as_deref(), lossless.bitrate_kbps),
        (Some("flac"), Some(999))
    );
    let low = recv(env.host.resolve_stream(ID, track(1007), Quality::Low)).unwrap();
    assert_eq!((low.codec.as_deref(), low.bitrate_kbps), (Some("mp3"), Some(128)));
    // API 1.4: hires and jymaster, where the account may play them.
    for (quality, kbps) in [(Quality::HiRes, 1999), (Quality::Master, 2999)] {
        let stream = recv(env.host.resolve_stream(ID, track(1007), quality)).unwrap();
        assert_eq!(
            (stream.codec.as_deref(), stream.bitrate_kbps),
            (Some("flac"), Some(kbps)),
            "{quality:?}"
        );
    }
    // A song without them: the best level the account gets instead.
    let best = recv(env.host.resolve_stream(ID, track(1001), Quality::Master)).unwrap();
    assert_eq!(best.bitrate_kbps, Some(320));

    // A VIP song: the service offers only a marked preview, which is refused.
    let text = service_text(recv(env.host.resolve_stream(ID, track(1003), Quality::High)));
    assert!(
        text.contains("preview") && text.contains("whole tracks only"),
        "{text}"
    );
    // A clip without the mark, but far shorter than the song: refused too,
    // whether the item says how long the song is or not.
    let mut clipped = track(1006);
    clipped.duration_ms = Some(210_000);
    assert!(service_text(recv(env.host.resolve_stream(ID, clipped, Quality::High))).contains("preview"));
    assert!(service_text(recv(env.host.resolve_stream(ID, track(1006), Quality::High))).contains("preview"));
    // No stream at all.
    assert!(service_text(recv(env.host.resolve_stream(ID, track(1004), Quality::High))).contains("bought"));
    assert!(
        service_text(recv(env.host.resolve_stream(ID, track(1005), Quality::High))).contains("no stream")
    );
    // A stream on a host outside music.126.net is not handed out.
    assert!(
        service_text(recv(env.host.resolve_stream(ID, track(1008), Quality::High)))
            .contains("does not trust")
    );
    // Other sources' tracks are not this plugin's to play.
    assert!(matches!(
        plugin_error(recv(env.host.resolve_stream(
            ID,
            item(ItemKind::Track, "tr:1001", "x"),
            Quality::High
        ))),
        PluginError::InvalidInput(_)
    ));
    let served = mock.state.lock().unwrap().served.clone();
    assert!(
        served
            .iter()
            .all(|path| !path.contains("preview") && !path.contains("clip")),
        "{served:?}"
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Downloads (ADR-0025, allowed for this plugin in v0.0.10): the whole,
/// plain file a stream would play, with its container and size, only for a
/// song the account may play; previews, clips, songs to buy and files on
/// other hosts are refused in words.
#[test]
fn downloads_whole_plain_files_only() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let download = |id: u64, quality| recv(env.host.download(ID, track(id), quality));
    assert_eq!(
        plugin_error(download(1001, DownloadQuality::Original)),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let base = mock.server.url();

    // Original asks for the master; the account gets 320 kbit/s here.
    let best = download(1001, DownloadQuality::Original).unwrap();
    assert_eq!(
        best.url,
        format!("{base}/m701.music.126.net/mock/1001-320000.mp3?vuutv=mock")
    );
    assert_eq!(
        (best.container.as_str(), best.size, best.original),
        ("mp3", Some(320_000 * 200 / 8), false)
    );
    assert!(best.headers.is_empty());
    let fetched = fetch(&best.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, AUDIO));
    let flac = download(1007, DownloadQuality::Original).unwrap();
    assert!(
        flac.url.ends_with("/mock/1007-2999000.flac?vuutv=mock"),
        "{}",
        flac.url
    );
    assert_eq!(
        (flac.container.as_str(), flac.size),
        ("flac", Some(2_999_000 * 230 / 8))
    );
    for (quality, level) in [
        (DownloadQuality::High, 320_000),
        (DownloadQuality::Normal, 192_000),
        (DownloadQuality::Low, 128_000),
    ] {
        let info = download(1007, quality).unwrap();
        assert!(
            info.url.contains(&format!("/1007-{level}.mp3")),
            "{quality:?}: {}",
            info.url
        );
        assert_eq!(info.container, "mp3");
    }

    // Only a marked preview, or a clip far shorter than the song: refused.
    for id in [1003, 1006] {
        let text = service_text(download(id, DownloadQuality::Original));
        assert!(
            text.contains("preview") && text.contains("downloads whole tracks only"),
            "{id}: {text}"
        );
    }
    assert!(service_text(download(1004, DownloadQuality::Original)).contains("bought"));
    assert!(service_text(download(1005, DownloadQuality::Original)).contains("no stream"));
    assert!(service_text(download(1008, DownloadQuality::Original)).contains("does not trust"));
    assert!(matches!(
        plugin_error(recv(env.host.download(
            ID,
            item(ItemKind::Track, "tr:1001", "x"),
            DownloadQuality::Original
        ))),
        PluginError::InvalidInput(_)
    ));
    let served = mock.state.lock().unwrap().served.clone();
    assert!(
        served
            .iter()
            .all(|path| !path.contains("preview") && !path.contains("clip")),
        "{served:?}"
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// For You (`recommendations.for-user`): the account's daily picks, in
/// NetEase's order, with what the account may play; a sign-in first.
#[test]
fn for_you_is_the_daily_picks() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.recommendations_for_user(ID, page(20)))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let picks = recv(env.host.recommendations_for_user(ID, page(20))).unwrap();
    assert_eq!(ids(&picks), ["ncm:tr:1007", "ncm:tr:1003", "ncm:tr:1002"]);
    assert!(picks.items[0].playable);
    assert!(!picks.items[1].playable, "a VIP song stays unplayable");
    let first = recv(env.host.recommendations_for_user(ID, page(2))).unwrap();
    assert_eq!(first.items.len(), 2);
    let rest = recv(env.host.recommendations_for_user(ID, next_page(first.next, 2))).unwrap();
    assert_eq!(ids(&rest), ["ncm:tr:1002"]);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Each level the app may ask for becomes NetEase's own (ADR-0026); there
/// is no quality setting any more, and an old one is refused.
#[test]
fn levels_map_to_netease_levels() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    for (quality, level) in [
        (Quality::Low, "standard"),
        (Quality::Normal, "higher"),
        (Quality::High, "exhigh"),
        (Quality::Lossless, "lossless"),
        (Quality::HiRes, "hires"),
        (Quality::Master, "jymaster"),
    ] {
        mock.clear();
        let _ = recv(env.host.resolve_stream(ID, track(1007), quality));
        let asked = mock
            .decoded()
            .into_iter()
            .find(|d| d.endpoint == "/song/enhance/player/url/v1")
            .unwrap_or_else(|| panic!("{quality:?}: no stream request"));
        assert_eq!(asked.params["level"], level, "{quality:?}");
    }
    assert!(
        env.host
            .set_settings(ID, &json!({ "quality": "low" }).to_string())
            .is_err()
    );
}

/// The library (ADR-0024): the liked songs for Favourites, the one liked last
/// first, and the account's own playlists, then the saved ones as followed.
/// All of it is asked for once (ADR-0053).
#[test]
fn likes_and_playlists_for_the_library() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.library_likes(ID, ItemKind::Track, page(10)))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    mock.clear();
    let first = recv(env.host.library_likes(ID, ItemKind::Track, page(2))).unwrap();
    assert_eq!(ids(&first), ["ncm:tr:1002", "ncm:tr:1001"]);
    assert_eq!((first.next.as_deref(), first.total), (Some("2"), Some(3)));
    let rest = recv(
        env.host
            .library_likes(ID, ItemKind::Track, next_page(first.next, 2)),
    )
    .unwrap();
    assert_eq!(ids(&rest), ["ncm:tr:1007"]);
    assert_eq!(rest.next, None);
    recv(env.host.library_likes(ID, ItemKind::Track, page(2))).unwrap();
    assert_eq!(
        mock.calls("/user/playlist"),
        1,
        "the account's playlists say which are the liked songs"
    );
    assert_eq!(mock.calls("/v6/playlist/detail"), 1);
    assert_eq!(mock.calls("/v3/song/detail"), 1);
    assert_eq!(mock.calls("/song/like/get"), 0, "it gives them in no order");
    // Saved albums and followed artists, paged by the service.
    let albums = recv(env.host.library_likes(ID, ItemKind::Album, page(1))).unwrap();
    assert_eq!(ids(&albums), ["ncm:al:702"]);
    assert_eq!((albums.next.as_deref(), albums.total), (Some("1"), Some(2)));
    assert_eq!(albums.items[0].artist.as_deref(), Some("Mock Artist"));
    let more = recv(
        env.host
            .library_likes(ID, ItemKind::Album, next_page(albums.next, 1)),
    )
    .unwrap();
    assert_eq!((ids(&more), more.next), (vec!["ncm:al:701".to_string()], None));
    let artists = recv(env.host.library_likes(ID, ItemKind::Artist, page(10))).unwrap();
    assert_eq!(ids(&artists), ["ncm:ar:502", "ncm:ar:501"]);
    assert_eq!((artists.next, artists.total), (None, Some(2)));
    assert_eq!(
        plugin_error(recv(env.host.library_likes(ID, ItemKind::Playlist, page(10)))),
        PluginError::Unsupported
    );
    for (folder, wanted) in [("ncm:f:albums", "ncm:al:702"), ("ncm:f:artists", "ncm:ar:502")] {
        let listed = recv(
            env.host
                .browse(ID, Some(item(ItemKind::Folder, folder, "x")), page(10)),
        )
        .unwrap();
        assert_eq!(listed.items[0].id, wanted, "{folder}");
    }

    let lists = recv(env.host.library_playlists(ID, page(10))).unwrap();
    let flags: Vec<(&str, bool, bool)> = lists
        .entries
        .iter()
        .map(|e| (e.item.id.as_str(), e.owned, e.songs_listed))
        .collect();
    assert_eq!(
        flags,
        [("ncm:pl:3002", true, true), ("ncm:pl:3003", false, true)],
        "the liked songs are not among the playlists"
    );
    assert_eq!(lists.total, Some(2));
    let one = recv(env.host.library_playlists(ID, page(1))).unwrap();
    assert_eq!((one.entries.len(), one.next.as_deref()), (1, Some("1")));
    for once in ["/user/playlist", "/album/sublist", "/artist/sublist"] {
        assert_eq!(mock.calls(once), 1, "{once}");
    }
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn falls_back_to_the_older_stream_endpoint() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![803];
        state.v1_fails = true;
    });
    let env = env_for(&mock);
    sign_in(&env);
    let stream = recv(env.host.resolve_stream(ID, track(1001), Quality::Normal)).unwrap();
    assert_eq!(stream.bitrate_kbps, Some(192));
    assert_eq!(mock.calls("/song/enhance/player/url/v1"), 1);
    assert_eq!(mock.calls("/song/enhance/player/url"), 1);
    let legacy = mock
        .decoded()
        .into_iter()
        .find(|d| d.endpoint == "/song/enhance/player/url")
        .unwrap();
    assert_eq!(legacy.params["br"], 192_000);
    assert_eq!(legacy.params["ids"], "[1001]");
}

#[test]
fn lyrics() {
    let mock = quick_mock();
    let env = env_for(&mock);
    // With a translation, TTML: the translation is a track of its own.
    let synced = recv(env.host.lyrics(ID, track(1001))).unwrap().expect("lyrics");
    assert_eq!(synced.format, LyricFormat::Ttml);
    assert_eq!(synced.text, include_str!("golden/1001-translated.ttml"));
    assert_eq!(
        synced.attribution.as_deref(),
        Some("Lyrics from NetEase Cloud Music")
    );
    let plain = recv(env.host.lyrics(ID, track(1007))).unwrap().expect("lyrics");
    assert_eq!(plain.format, LyricFormat::Plain);
    assert_eq!(plain.text, include_str!("golden/1007.txt"));
    assert_eq!(recv(env.host.lyrics(ID, track(1002))).unwrap(), None, "no lyrics");
    assert_eq!(
        recv(env.host.lyrics(ID, track(1006))).unwrap(),
        None,
        "an instrumental"
    );
    assert_eq!(
        recv(env.host.lyrics(ID, track(1008))).unwrap(),
        None,
        "nobody added lyrics"
    );

    // A track from another source, found by title, artist and length.
    let mut foreign = item(ItemKind::Track, "tr:local-77", "Mock Song One");
    foreign.artist = Some("Mock Artist".into());
    foreign.duration_ms = Some(200_900);
    let found = recv(env.host.lyrics(ID, foreign.clone()))
        .unwrap()
        .expect("lyrics");
    assert_eq!(found.text, include_str!("golden/1001-translated.ttml"));
    foreign.duration_ms = Some(260_000);
    assert_eq!(
        recv(env.host.lyrics(ID, foreign)).unwrap(),
        None,
        "another recording"
    );
    let mut stranger = item(ItemKind::Track, "x:1", "No Such Song Anywhere");
    stranger.artist = Some("Nobody".into());
    assert_eq!(recv(env.host.lyrics(ID, stranger)).unwrap(), None);
}

/// NetEase sends a credit without a time as `"t":-1` (Jellyfesh v0.1.1 showed it raw as the
/// only lyric line): credits start the song, in order; nothing but credits is no lyrics.
#[test]
fn credits_without_a_time_start_the_song() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let lyrics = recv(env.host.lyrics(ID, track(1009))).unwrap().expect("lyrics");
    assert_eq!(lyrics.format, LyricFormat::Lrc);
    assert_eq!(
        lyrics.text,
        "[00:00.00]作曲: Mock Composer\n[00:00.001]作词: Mock Writer\n[00:03.50]First invented line\n\
         [00:07.00]Second invented line\n"
    );
    assert_eq!(
        recv(env.host.lyrics(ID, track(1010))).unwrap(),
        None,
        "only a credit"
    );
}

/// Word by word, with the translation and the romanisation in tracks of their own.
#[test]
fn word_timed_lyrics() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let words = recv(env.host.lyrics(ID, track(1003))).unwrap().expect("lyrics");
    assert_eq!(words.format, LyricFormat::Ttml);
    assert_eq!(words.text, include_str!("golden/1003-words.ttml"));
    let asked = mock
        .decoded()
        .into_iter()
        .rfind(|d| d.endpoint == "/song/lyric/v1")
        .unwrap();
    for flag in ["yv", "ytv", "yrv"] {
        assert_eq!(asked.params[flag], -1, "{flag}");
    }
    let japanese = recv(env.host.lyrics(ID, track(1011))).unwrap().expect("lyrics");
    assert_eq!(japanese.format, LyricFormat::Ttml);
    assert_eq!(japanese.text, include_str!("golden/1011-words.ttml"));
    // Without translations: the words alone, as enhanced LRC.
    let (env, info) = with_mock(dir(), PACKAGE, &mock.server, json!({ "translations": false }));
    let alone = recv(env.host.lyrics(&info.id, track(1003))).unwrap().unwrap();
    assert_eq!(alone.format, LyricFormat::Elrc);
    assert_eq!(alone.text, include_str!("golden/1003.elrc"));
    // The romanisation stays.
    let japanese = recv(env.host.lyrics(&info.id, track(1011))).unwrap().unwrap();
    assert_eq!(japanese.format, LyricFormat::Ttml);
    assert!(japanese.text.contains("yozora") && !japanese.text.contains("夜空中的星"));
}

#[test]
fn lyrics_fall_back_to_the_older_endpoint() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![803];
        state.lyric_v1_fails = true;
    });
    let env = env_for(&mock);
    let lyrics = recv(env.host.lyrics(ID, track(1003))).unwrap().expect("lyrics");
    // No word timing from the older endpoint: lines, with the translation.
    assert_eq!(lyrics.format, LyricFormat::Ttml);
    assert!(
        lyrics.text.contains(
            "<p begin=\"00:00:05.000\" end=\"00:00:07.500\">Lanterns on strings<span \
             ttm:role=\"x-translation\">绳上的灯笼</span></p>"
        ),
        "{}",
        lyrics.text
    );
    assert!(
        lyrics
            .text
            .contains(">Swaying in the wind<span ttm:role=\"x-translation\">在风中摇摆</span>")
    );
    assert_eq!(mock.calls("/song/lyric/v1"), 1);
    assert_eq!(mock.calls("/song/lyric"), 1);
}

#[test]
fn lyrics_without_translations() {
    let mock = quick_mock();
    let (env, info) = with_mock(dir(), PACKAGE, &mock.server, json!({ "translations": false }));
    let lyrics = recv(env.host.lyrics(&info.id, track(1001))).unwrap().unwrap();
    assert_eq!(lyrics.format, LyricFormat::Lrc);
    assert_eq!(lyrics.text, include_str!("golden/1001.lrc"));
    // A romanisation still comes, as TTML, without the translation.
    let roman = recv(env.host.lyrics(&info.id, track(1004))).unwrap().unwrap();
    assert_eq!(roman.format, LyricFormat::Ttml);
    assert!(
        roman
            .text
            .contains("<span ttm:role=\"x-roman\">ame no oto</span>")
    );
    assert!(!roman.text.contains("x-translation"));
}

/// NetEase's romanisation (`romalrc`, asked for with `rv`) comes with the
/// translation as TTML, each a track the apps show or hide.
#[test]
fn romanised_lyrics_come_as_ttml() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let lyrics = recv(env.host.lyrics(ID, track(1004))).unwrap().expect("lyrics");
    assert_eq!(lyrics.format, LyricFormat::Ttml);
    assert_eq!(lyrics.text, include_str!("golden/1004-romanised.ttml"));
    let asked = mock
        .decoded()
        .into_iter()
        .find(|d| d.endpoint == "/song/lyric/v1")
        .unwrap();
    assert_eq!(asked.params["rv"], -1);
}

#[test]
fn artwork() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let base = mock.server.url();
    let album = recv(
        env.host
            .artwork(ID, item(ItemKind::Album, "ncm:al:701", "x"), 600),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        album.url,
        format!("{base}/p1.music.126.net/mock/album-701.jpg?param=600y600")
    );
    assert_eq!((album.width, album.height), (Some(600), Some(600)));
    let fetched = fetch(&album.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, PICTURE));
    let song = recv(env.host.artwork(ID, track(1003), 100)).unwrap().unwrap();
    assert_eq!(
        song.url,
        format!("{base}/p3.music.126.net/mock/album-702.jpg?param=100y100")
    );
    let artist = recv(
        env.host
            .artwork(ID, item(ItemKind::Artist, "ncm:ar:502", "x"), 64),
    )
    .unwrap()
    .unwrap();
    assert!(
        artist
            .url
            .contains("/p2.music.126.net/mock/artist-502.jpg?param=64y64")
    );
    let list = recv(
        env.host
            .artwork(ID, item(ItemKind::Playlist, "ncm:pl:3002", "x"), 3000),
    )
    .unwrap()
    .unwrap();
    assert!(
        list.url
            .ends_with("/p4.music.126.net/mock/playlist-3002.jpg?param=1200y1200")
    );
    // Items from other sources, found by search.
    let mut foreign = item(ItemKind::Track, "local:9", "Mock Song Two");
    foreign.artist = Some("Mock Artist".into());
    let found = recv(env.host.artwork(ID, foreign, 300)).unwrap().unwrap();
    assert!(found.url.contains("/album-701.jpg"));
    let mut foreign_album = item(ItemKind::Album, "local:al", "Mock Members Album");
    foreign_album.artist = Some("Mock Artist".into());
    let found = recv(env.host.artwork(ID, foreign_album, 300)).unwrap().unwrap();
    assert!(found.url.contains("/album-702.jpg"));
    assert_eq!(
        recv(
            env.host
                .artwork(ID, item(ItemKind::Artist, "local:ar", "Mock Artist"), 300)
        )
        .unwrap(),
        None,
        "artists from elsewhere are not looked up"
    );
    // Listed items need no further request.
    recv(
        env.host
            .search(ID, "mock song one", kinds(&[ItemKind::Track]), page(5)),
    )
    .unwrap();
    mock.clear();
    recv(env.host.artwork(ID, track(1001), 200)).unwrap().unwrap();
    assert!(mock.decoded().is_empty());
}

#[test]
fn an_expired_session_asks_to_sign_in_again() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "ncm:f:liked", "Liked")), page(10)),
    )
    .unwrap();
    mock.expire_sessions();
    // The first thing NetEase is asked for (the playlists were, with the liked songs).
    assert_eq!(
        plugin_error(recv(env.host.browse(
            ID,
            Some(item(ItemKind::Folder, "ncm:f:albums", "x")),
            page(10)
        ))),
        PluginError::AuthRequired
    );
    assert_eq!(
        plugin_error(recv(env.host.resolve_stream(ID, track(1001), Quality::High))),
        PluginError::AuthRequired
    );
}

#[test]
fn signing_out_ends_the_session() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    recv(env.host.logout(ID)).unwrap();
    assert_eq!(mock.calls("/logout"), 1);
    assert!(stored_session(&env).is_none());
    assert_eq!(env.host.plugin(ID).unwrap().account, None);
    assert_eq!(
        plugin_error(recv(env.host.browse(ID, None, page(10)))),
        PluginError::AuthRequired
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Every item has a cover from NetEase's picture servers (through the mock).
fn assert_covers(items: &[Item], what: &str) {
    assert!(!items.is_empty(), "{what}");
    for entry in items {
        let url = &entry
            .artwork
            .as_ref()
            .unwrap_or_else(|| panic!("{what}: {} has no cover", entry.title))
            .url;
        assert!(url.contains(".music.126.net/mock/"), "{what}: {url}");
    }
}

#[test]
fn discover_signed_out_then_in() {
    let mock = Mock::with(|state| {
        state.qr_script = vec![803];
        state.bare_songs = true;
    });
    let env = env_for(&mock);
    let titles = |shelves: &[jf_plugin_host::Shelf]| -> Vec<String> {
        shelves.iter().map(|s| s.title.clone()).collect()
    };
    // Signed out: everyone's recommended playlists, new songs, the charts.
    let shelves = recv(env.host.discover(ID)).unwrap();
    assert_eq!(titles(&shelves), ["Recommended Playlists", "New Songs", "Charts"]);
    assert_eq!(shelves[0].items[0].id, "ncm:pl:5101");
    assert_eq!(
        mock.calls("/v3/discovery/recommend/songs"),
        0,
        "no daily picks without an account"
    );

    sign_in(&env);
    let shelves = recv(env.host.discover(ID)).unwrap();
    assert_eq!(
        titles(&shelves),
        ["Daily Picks", "Recommended Playlists", "New Songs", "Charts"]
    );
    let daily = &shelves[0];
    let ids: Vec<&str> = daily.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["ncm:tr:1007", "ncm:tr:1003", "ncm:tr:1002"]);
    assert!(daily.items[0].playable);
    assert!(!daily.items[1].playable, "a VIP song stays unplayable");
    assert_eq!(
        mock.calls("/v3/song/detail"),
        3,
        "privileges for the daily songs that came without, and the new songs (signed out, then in)"
    );
    // The daily picks had one of the two new songs already: only the other was asked for.
    let asked = mock
        .decoded()
        .into_iter()
        .rfind(|d| d.endpoint == "/v3/song/detail");
    assert_eq!(asked.unwrap().params["c"], "[{\"id\":1004}]");
    assert_eq!(daily.more.as_deref(), Some("ncm:f:daily"));
    let recommended = &shelves[1];
    assert_eq!(recommended.items[0].id, "ncm:pl:5001");
    assert_eq!(recommended.items[0].artist.as_deref(), Some("Mock Curator"));
    assert_eq!(recommended.style, jf_plugin_host::ShelfStyle::Grid);
    // New songs: their ids, then the songs with what this account may play.
    let new_songs = &shelves[2];
    let ids: Vec<&str> = new_songs.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["ncm:tr:1002", "ncm:tr:1004"]);
    assert!(new_songs.items[0].playable);
    assert!(!new_songs.items[1].playable, "a song to buy stays unplayable");
    assert_eq!(new_songs.more.as_deref(), Some("ncm:f:new_songs"));
    let charts = &shelves[3];
    let ids: Vec<&str> = charts.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["ncm:pl:4001", "ncm:pl:4002"]);
    assert_eq!(charts.items[0].child_count, Some(3));
    for shelf in &shelves {
        assert_covers(&shelf.items, &shelf.title);
    }
    // See All, and a chart's songs.
    let all = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Folder, "ncm:f:charts", "Charts")),
        page(50),
    ))
    .unwrap();
    assert_eq!(all.items.len(), 2);
    let songs = recv(env.host.browse(ID, Some(all.items[0].clone()), page(50))).unwrap();
    assert_eq!(songs.items.len(), 3);
    assert_covers(&songs.items, "a chart's songs");
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn signed_in_lists_carry_covers() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    for (id, title) in [
        ("ncm:f:liked", "Liked Songs"),
        ("ncm:f:playlists", "My Playlists"),
        ("ncm:f:saved", "Saved Playlists"),
        ("ncm:f:albums", "Saved Albums"),
        ("ncm:f:artists", "Followed Artists"),
    ] {
        let listed = recv(
            env.host
                .browse(ID, Some(item(ItemKind::Folder, id, title)), page(50)),
        )
        .unwrap();
        assert_covers(&listed.items, title);
    }
}

#[test]
fn details_of_songs_albums_artists_and_playlists() {
    use jf_plugin_host::FactKey;
    let mock = quick_mock();
    let env = env_for(&mock);
    let facts = |details: &jf_plugin_host::ItemDetails| -> Vec<(FactKey, String)> {
        details
            .facts
            .iter()
            .map(|f| (f.key.clone(), f.value.clone()))
            .collect()
    };
    let song = recv(env.host.details(ID, track(1001))).unwrap();
    assert_eq!(
        facts(&song),
        [(FactKey::Released, "2020-01-01".to_string())],
        "in China time"
    );
    assert!(
        song.image
            .unwrap()
            .url
            .ends_with("/p1.music.126.net/mock/album-701.jpg?param=1200y1200")
    );

    let album = recv(
        env.host
            .details(ID, item(ItemKind::Album, "ncm:al:701", "Mock Album")),
    )
    .unwrap();
    assert_eq!(album.description.as_deref(), Some("Invented album notes."));
    assert_eq!(
        facts(&album),
        [
            (FactKey::Released, "2020-01-01".to_string()),
            (FactKey::Label, "Mock Records".into()),
            (FactKey::Other("Type".into()), "录音室版".into())
        ]
    );
    assert_eq!(album.comment_count, Some(42));

    let artist = recv(
        env.host
            .details(ID, item(ItemKind::Artist, "ncm:ar:501", "Mock Artist")),
    )
    .unwrap();
    assert_eq!(
        artist.description.as_deref(),
        Some("An invented singer who exists only in these tests.")
    );
    assert_eq!(
        facts(&artist),
        [(
            FactKey::Other("Also known as".into()),
            "Mock A., 模拟歌手".to_string()
        )]
    );
    assert!(artist.image.is_some());

    let playlist = recv(
        env.host
            .details(ID, item(ItemKind::Playlist, "ncm:pl:3002", "Mock Road Trip")),
    )
    .unwrap();
    assert_eq!(
        playlist.description.as_deref(),
        Some("Invented songs for a long drive.")
    );
    assert_eq!(
        facts(&playlist),
        [
            (FactKey::Popularity, "1,234,567 plays".to_string()),
            (FactKey::Other("Tags".into()), "华语, Mock".into()),
            (FactKey::Other("Created".into()), "2020-09-13".into())
        ]
    );
    assert_eq!(playlist.comment_count, Some(5));
    let chart = recv(
        env.host
            .details(ID, item(ItemKind::Playlist, "ncm:pl:4001", "Mock Soaring Chart")),
    )
    .unwrap();
    assert_eq!(
        facts(&chart),
        [
            (FactKey::Popularity, "98,765 plays".to_string()),
            (FactKey::Other("Updated".into()), "Updated daily (mock)".into())
        ]
    );
    assert_eq!(
        recv(env.host.details(ID, item(ItemKind::Folder, "ncm:f:liked", "x"))),
        Err(CallError::Plugin(PluginError::Unsupported))
    );
    assert_eq!(
        recv(env.host.details(ID, item(ItemKind::Track, "elsewhere:1", "x"))),
        Err(CallError::Plugin(PluginError::NotFound))
    );
}

#[test]
fn comments_hot_first_then_the_latest_page_by_page() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let first = recv(env.host.comments(ID, track(1001), page(30))).unwrap();
    let hot: Vec<&str> = first.hot.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(hot, ["An invented hot comment", "Another invented hot comment"]);
    assert_eq!(first.hot[0].likes, Some(1200));
    assert!(first.hot[1].avatar.is_none());
    assert_eq!(first.comments.len(), 30);
    assert_eq!(first.total, Some(75));
    let c = &first.comments[0];
    assert_eq!(
        (c.id.as_str(), c.author.as_str(), c.text.as_str()),
        ("880001", "Mock Fan 1", "Invented comment 1")
    );
    assert_eq!(
        (c.likes, c.replies, c.time_ms),
        (Some(1), Some(1), Some(1_699_999_940_000))
    );
    assert!(
        c.avatar
            .as_ref()
            .unwrap()
            .url
            .contains("/p1.music.126.net/mock/avatar-1.jpg")
    );
    let asked = mock
        .decoded()
        .into_iter()
        .rfind(|d| d.endpoint.starts_with("/v1/resource/comments/"))
        .unwrap();
    assert_eq!(asked.endpoint, "/v1/resource/comments/R_SO_4_1001");
    assert_eq!(asked.params["rid"], "R_SO_4_1001");
    let second = recv(env.host.comments(ID, track(1001), next_page(first.next, 30))).unwrap();
    assert!(
        second.hot.is_empty(),
        "hot comments come with the first page only"
    );
    assert_eq!(second.comments[0].text, "Invented comment 31");
    let last = recv(env.host.comments(ID, track(1001), next_page(second.next, 30))).unwrap();
    assert_eq!((last.comments.len(), last.next), (15, None));
    // Albums and playlists have threads of their own; artists none.
    recv(
        env.host
            .comments(ID, item(ItemKind::Album, "ncm:al:701", "x"), page(10)),
    )
    .unwrap();
    recv(
        env.host
            .comments(ID, item(ItemKind::Playlist, "ncm:pl:3002", "x"), page(10)),
    )
    .unwrap();
    let threads: Vec<String> = mock
        .decoded()
        .into_iter()
        .filter_map(|d| {
            d.endpoint
                .strip_prefix("/v1/resource/comments/")
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(
        threads[threads.len() - 2..],
        ["R_AL_3_701".to_string(), "A_PL_0_3002".into()]
    );
    assert_eq!(
        recv(
            env.host
                .comments(ID, item(ItemKind::Artist, "ncm:ar:501", "x"), page(10))
        ),
        Err(CallError::Plugin(PluginError::Unsupported))
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}
