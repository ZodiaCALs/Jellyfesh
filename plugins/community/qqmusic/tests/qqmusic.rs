//! The QQ Music plugin: the real component in the real Jellyfesh plugin
//! host, installed unsigned as a community plugin, against a mock of the
//! web player's API and of WeChat's and QQ's web QR sign-ins (`mock/mod.rs`,
//! invented data in `fixtures/`).
//!
//! The live services were never reachable from where these tests were
//! written: they show the plugin speaks the protocol as its author
//! understands it, not that QQ Music, WeChat or QQ answer that way today (see
//! the README).

mod mock;

use std::path::Path;

use jf_community_testsupport::{
    Env, component, fetch, final_step, install_community, item, kinds, login, next_page, next_step, page,
    production_files, recv, with_mock,
};
use jf_plugin_host::{
    AuthKind, AuthStep, CallError, Capability, DownloadQuality, HostError, Item, ItemKind, LibraryStorage,
    LyricFormat, PluginError, Quality, SecretStore, SignatureStatus, UnplayableReason,
};
use mock::{AUDIO, Mock, PICTURE};
use serde_json::json;

const ID: &str = "community.unofficial.qqmusic";
const PACKAGE: &str = "jf-community-qqmusic";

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

fn env_for(mock: &Mock) -> Env {
    with_mock(dir(), PACKAGE, &mock.server, json!({})).0
}

/// A mock whose WeChat sign-in is confirmed on the first poll.
fn quick_mock() -> Mock {
    Mock::with(|state| state.wechat_script = vec![405])
}

fn sign_in(env: &Env) {
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    assert_eq!(
        final_step(&flow),
        AuthStep::Done {
            account: "Mock QQ Listener".into()
        }
    );
}

fn ids(page: &jf_plugin_host::ItemPage) -> Vec<String> {
    page.items.iter().map(|i| i.id.clone()).collect()
}

fn track(mid: &str) -> Item {
    item(ItemKind::Track, &format!("qqm:tr:{mid}"), "a track")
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
    assert!(matches!(
        install_community(&env, &files, wasm.clone()),
        Err(HostError::CommunityDisabled)
    ));
    env.host.set_allow_community(true);
    let path = env.dir.path().join("qqmusic.jfpkg");
    std::fs::write(&path, files.package(wasm, false)).unwrap();
    let info = env.host.install(&path).unwrap();
    assert_eq!(info.id, ID);
    assert_eq!(info.name, "QQ Music (Unofficial)");
    assert!(!info.official);
    assert_eq!(info.signature, SignatureStatus::Unsigned);
    assert!(!info.enabled, "community plugins start turned off");
    assert_eq!(info.auth_kinds, vec![AuthKind::Qr]);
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
    // API 1.4 (ADR-0029): the master and Hi-Res files too.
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
    assert!(matches!(
        recv(env.host.search(ID, "mock", kinds(&[]), page(5))),
        Err(CallError::Disabled(_))
    ));
    env.host.set_enabled(ID, true).unwrap();
    let capabilities = recv(env.host.capabilities(ID)).unwrap();
    assert!(capabilities.contains(&Capability::Lyrics));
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
fn the_published_allowlist_is_ten_hosts() {
    let manifest = jf_plugin_host::manifest::parse(&production_files(dir()).manifest).unwrap();
    assert_eq!(manifest.allow.len(), 10);
    for (host, allowed) in [
        ("u.y.qq.com", true),
        ("open.weixin.qq.com", true),
        ("lp.open.weixin.qq.com", true),
        ("ws.stream.qqmusic.qq.com", true),
        ("isure.stream.qqmusic.qq.com", true),
        ("y.gtimg.cn", true),
        ("qpic.y.qq.com", true),
        ("c.y.qq.com", true),
        ("y.qq.com", false),
        ("c6.y.qq.com", false),
        ("stream.qqmusic.qq.com", false),
        ("aqqmusic.tc.qq.com", false),
        // QQ's web sign-in, no more of qq.com.
        ("ssl.ptlogin2.qq.com", true),
        ("ssl.ptlogin2.graph.qq.com", true),
        ("graph.qq.com", true),
        ("xui.ptlogin2.qq.com", false),
        ("qq.com", false),
    ] {
        assert_eq!(
            manifest.allow.iter().any(|r| r.matches_fixed(host, 443)),
            allowed,
            "{host}"
        );
    }
    assert!(manifest.referenced_settings().is_empty());
    assert_eq!(manifest.max_rps, 5);
    assert!(!manifest.official_claim);
}

#[test]
fn wechat_sign_in() {
    let mock = Mock::start();
    let env = env_for(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    let AuthStep::ShowQr {
        data,
        hint,
        expires_at_ms,
    } = next_step(&flow)
    else {
        panic!("expected a QR code");
    };
    assert_eq!(
        data,
        "https://open.weixin.qq.com/connect/confirm?uuid=091MockUuid0001"
    );
    assert!(hint.unwrap().contains("WeChat"));
    assert!(expires_at_ms.is_some());
    // 408: still waiting.
    assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
    // 404: scanned.
    let AuthStep::Waiting { message } = next_step(&flow) else {
        panic!("expected a waiting step");
    };
    assert!(message.contains("Confirm"));
    // 405: confirmed; the code becomes a QQ Music session.
    assert_eq!(
        final_step(&flow),
        AuthStep::Done {
            account: "Mock QQ Listener".into()
        }
    );
    let stored = stored_session(&env).expect("the session is in the keystore");
    assert!(stored.contains("W_X_mock_key_0001") && stored.contains("7000001"));
    assert!(
        env.files_containing("W_X_mock_key_0001").is_empty(),
        "no key on disk"
    );
    let exchange = mock
        .calls()
        .into_iter()
        .find(|c| c.module == "music.login.LoginServer")
        .unwrap();
    assert_eq!(exchange.param["code"], "081MockWxCode0001");
    assert_eq!(exchange.param["strAppid"], mock::WECHAT_APP_ID);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn wechat_sign_in_cancelled_or_expired() {
    for (status, words) in [(403, "cancelled"), (402, "expired")] {
        let mock = Mock::with(|state| state.wechat_script = vec![408, status]);
        let env = env_for(&mock);
        let flow = login(&env.host, ID, AuthKind::Qr);
        assert!(matches!(next_step(&flow), AuthStep::ShowQr { .. }));
        let AuthStep::Failed { message } = final_step(&flow) else {
            panic!("expected a failure");
        };
        assert!(message.contains(words), "{message}");
        assert!(stored_session(&env).is_none());
    }
}

/// A host whose plugin signs in with QQ.
fn env_with_qq(mock: &Mock) -> Env {
    with_mock(dir(), PACKAGE, &mock.server, json!({ "sign_in_with": "qq" })).0
}

fn failure(step: AuthStep) -> String {
    match step {
        AuthStep::Failed { message } => message,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn qq_sign_in() {
    // Waiting, a dropped connection, scanned, confirmed.
    let mock = Mock::with(|state| state.qq_script = vec![66, 1, 67, 0]);
    let env = env_with_qq(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    // The text of the picture QQ sent, for the app to draw.
    for _ in 0..3 {
        let AuthStep::ShowQr {
            data,
            hint,
            expires_at_ms,
        } = next_step(&flow)
        else {
            panic!("expected a QR code");
        };
        assert_eq!(data, mock::QQ_CODE);
        assert!(hint.unwrap().contains("QQ on your phone"));
        assert!(expires_at_ms.is_some());
    }
    assert!(matches!(next_step(&flow), AuthStep::Waiting { message } if message.contains("Confirm")));
    assert_eq!(
        next_step(&flow),
        AuthStep::Done {
            account: "Mock QQ Listener".into()
        }
    );
    let stored = stored_session(&env).expect("the session is in the keystore");
    assert!(
        stored.contains("W_X_mock_key_0001") && stored.contains("\"login_type\":2"),
        "{stored}"
    );
    // QQ's cookies stay in the host's jar: neither the plugin nor the disk has them.
    for cookie in ["mock-qrsig", "mock*p_skey"] {
        assert!(
            !stored.contains(cookie) && env.files_containing(cookie).is_empty(),
            "{cookie}"
        );
    }
    let exchange = mock.calls().into_iter().find(|c| c.method == "QQLogin").unwrap();
    assert_eq!(exchange.param, json!({ "code": "MOCKQQCODE0001" }));
    assert_eq!(exchange.comm["tmeLoginType"], 2);
    assert_eq!(
        mock.count("music.login.LoginServer", "Login"),
        0,
        "nothing of WeChat's"
    );

    // The account's requests say that it is a QQ account.
    mock.clear();
    recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "qqm:f:liked", "Liked")), page(10)),
    )
    .unwrap();
    for call in mock.calls() {
        assert_eq!(call.comm["tmeLoginType"], 2);
        assert!(call.cookies.contains("tmeLoginType=2"), "{}", call.cookies);
    }
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn a_qq_session_is_renewed_as_one() {
    let mock = Mock::with(|state| {
        state.qq_script = vec![0];
        // The first key is near its end at once.
        state.key_lifetime_s = 1;
    });
    let env = env_with_qq(&mock);
    let flow = login(&env.host, ID, AuthKind::Qr);
    assert!(matches!(final_step(&flow), AuthStep::Done { .. }));
    std::thread::sleep(std::time::Duration::from_millis(900));
    recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "qqm:f:liked", "Liked")), page(10)),
    )
    .unwrap();
    let renewal = mock
        .calls()
        .into_iter()
        .find(|c| c.module == "music.login.LoginServer")
        .expect("the key was renewed");
    assert_eq!(renewal.comm["tmeLoginType"], 2);
    assert_eq!(
        (&renewal.param["openid"], &renewal.param["access_token"]),
        (&json!("mock-openid"), &json!("mock-access-token"))
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn qq_sign_in_ends_in_words() {
    for (script, words) in [
        (vec![66, 68], "cancelled in QQ"),
        (vec![67, 65], "expired"),
        (vec![7], "QQ stopped the sign-in (code 7: 模拟：7)"),
    ] {
        let mock = Mock::with(|state| state.qq_script = script);
        let env = env_with_qq(&mock);
        let message = failure(final_step(&login(&env.host, ID, AuthKind::Qr)));
        assert!(message.contains(words), "{message}");
        assert!(stored_session(&env).is_none());
    }
    // The account itself is refused by QQ Music.
    for (code, words) in [
        (20_279, "too many devices"),
        (20_450, "blocked"),
        (1000, "Sign in with it"),
    ] {
        let mock = Mock::with(|state| {
            state.qq_script = vec![0];
            state.login_code = code;
        });
        let env = env_with_qq(&mock);
        let message = failure(final_step(&login(&env.host, ID, AuthKind::Qr)));
        assert!(message.contains(words), "{message}");
        assert!(mock.violations().is_empty(), "{:?}", mock.violations());
    }
}

#[test]
fn qqs_sign_in_is_followed_only_where_it_belongs() {
    // An address of another host, and one without the right words: neither gets the plugin's cookies.
    for address in [
        "https://evil.example/check_sig?ptsigx=mocksigx0001",
        "http://ssl.ptlogin2.graph.qq.com/check_sig?ptsigx=mocksigx0001",
        "javascript:alert(1)",
        "",
    ] {
        let mock = Mock::with(|state| {
            state.qq_script = vec![0];
            state.qq_leads_to = Some(address.into());
        });
        let env = env_with_qq(&mock);
        let message = failure(final_step(&login(&env.host, ID, AuthKind::Qr)));
        assert!(message.contains("did not hand the sign-in on"), "{message}");
        assert!(mock.violations().is_empty(), "{address}: {:?}", mock.violations());
        assert_eq!(mock.count("QQConnectLogin.LoginServer", "QQLogin"), 0);
    }
}

#[test]
fn every_request_is_signed() {
    let mock = quick_mock();
    let env = env_for(&mock);
    recv(env.host.search(ID, "mock", kinds(&[]), page(10))).unwrap();
    sign_in(&env);
    recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "qqm:f:liked", "Liked")), page(10)),
    )
    .unwrap();
    recv(
        env.host
            .resolve_stream(ID, track("0000MockSong01"), Quality::High),
    )
    .unwrap();
    let calls = mock.calls();
    assert!(calls.len() >= 9, "{}", calls.len());
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
    // Signed out: no key; signed in: the key in comm and in the cookies.
    assert_eq!(calls[0].comm["uin"], 0);
    assert_eq!(calls[0].comm["g_tk"], 5381);
    let last = calls.last().unwrap();
    assert_eq!(last.comm["authst"], "W_X_mock_key_0001");
    assert_eq!(last.comm["tmeLoginType"], 1);
    assert!(last.cookies.contains("qm_keyst=W_X_mock_key_0001"));
}

#[test]
fn search_lists_every_kind() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let found = recv(env.host.search(ID, "mock", kinds(&[]), page(20))).unwrap();
    let get = |id: &str| {
        found
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    assert_eq!(get("qqm:ar:0000MockSinger").title, "Mock Singer");
    let album = get("qqm:al:0000MockAlbum1");
    assert_eq!((album.year, album.child_count), (Some(2020), Some(3)));
    assert_eq!(
        get("qqm:pl:8000003").artist.as_deref(),
        Some("Someone Else (mock)")
    );
    let one = get("qqm:tr:0000MockSong01");
    assert!(one.playable);
    assert_eq!(one.isrc.as_deref(), Some("CNZZ02000001"));
    assert_eq!(one.duration_ms, Some(200_000));
    assert_eq!(
        one.artwork.as_ref().unwrap().url,
        format!(
            "{}/y.gtimg.cn/music/photo_new/T002R300x300M0000000MockAlbum1.jpg?max_age=2592000",
            mock.server.url()
        )
    );
    assert_eq!(
        get("qqm:tr:0000MockSong02").artist.as_deref(),
        Some("Mock Singer, Guest Singer")
    );
    let silent = get("qqm:tr:0000MockSong05");
    assert!(!silent.playable);
    assert_eq!(
        silent.unplayable.as_ref().unwrap().reason,
        UnplayableReason::Unavailable
    );

    // Only tracks, three at a time: the service pages by number.
    let mut cursor = None;
    let mut seen = Vec::new();
    loop {
        let found = recv(
            env.host
                .search(ID, "mock song", kinds(&[ItemKind::Track]), next_page(cursor, 3)),
        )
        .unwrap();
        assert!(found.items.len() <= 3);
        seen.extend(ids(&found));
        cursor = found.next;
        if cursor.is_none() {
            break;
        }
    }
    let expected: Vec<String> = (1..=7).map(|n| format!("qqm:tr:0000MockSong0{n}")).collect();
    assert_eq!(seen, expected);
    let pages: Vec<u64> = mock
        .calls()
        .iter()
        .filter(|c| c.param["query"] == "mock song")
        .map(|c| c.param["page_num"].as_u64().unwrap())
        .collect();
    assert_eq!(pages, [1, 2, 3]);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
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
            "qqm:f:liked",
            "qqm:f:playlists",
            "qqm:f:saved",
            "qqm:f:albums",
            "qqm:f:singers"
        ]
    );
    let liked = recv(env.host.browse(ID, Some(root.items[0].clone()), page(10))).unwrap();
    assert_eq!(
        ids(&liked),
        [
            "qqm:tr:0000MockSong02",
            "qqm:tr:0000MockSong01",
            "qqm:tr:0000MockSong06"
        ]
    );
    assert_eq!(liked.total, Some(3));
    let own = recv(env.host.browse(ID, Some(root.items[1].clone()), page(10))).unwrap();
    assert_eq!(
        ids(&own),
        ["qqm:pl:8000002"],
        "the liked songs have their own section"
    );
    assert_eq!(
        mock.count("music.musicasset.PlaylistBaseRead", "GetPlaylistByUin"),
        1,
        "the account's playlists are asked for once"
    );
    assert_eq!(own.items[0].title, "Mock Commute");
    assert_eq!(own.items[0].child_count, Some(7));

    // The service pages a playlist: three songs a page.
    mock.clear();
    let mut cursor = None;
    let mut seen = Vec::new();
    loop {
        let found = recv(
            env.host
                .browse(ID, Some(own.items[0].clone()), next_page(cursor, 3)),
        )
        .unwrap();
        assert_eq!(found.total, Some(7));
        seen.extend(ids(&found));
        cursor = found.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen.len(), 7);
    let begins: Vec<u64> = mock
        .calls()
        .iter()
        .map(|c| c.param["song_begin"].as_u64().unwrap())
        .collect();
    assert_eq!(begins, [0, 3, 6]);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn albums_and_singers() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let album = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Album, "qqm:al:0000MockAlbum1", "x")),
        page(2),
    ))
    .unwrap();
    assert_eq!(ids(&album), ["qqm:tr:0000MockSong01", "qqm:tr:0000MockSong02"]);
    assert_eq!((album.total, album.next.as_deref()), (Some(3), Some("2")));
    let rest = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Album, "qqm:al:0000MockAlbum1", "x")),
        next_page(album.next.clone(), 2),
    ))
    .unwrap();
    assert_eq!(ids(&rest), ["qqm:tr:0000MockSong06"]);
    assert_eq!(rest.next, None);
    let albums = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Artist, "qqm:ar:0000MockSinger", "x")),
        page(10),
    ))
    .unwrap();
    assert_eq!(ids(&albums), ["qqm:al:0000MockAlbum1", "qqm:al:0000MockAlbum2"]);
    assert_eq!(albums.items[1].year, Some(2021));
    assert!(matches!(
        plugin_error(recv(env.host.browse(
            ID,
            Some(item(ItemKind::Album, "qqm:al:0000NoSuchAlb", "x")),
            page(5)
        ))),
        PluginError::Service(_)
    ));
}

#[test]
fn streams_whole_tracks_only() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.resolve_stream(
            ID,
            track("0000MockSong01"),
            Quality::High
        ))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let base = mock.server.url();

    let high = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong01"), Quality::High),
    )
    .unwrap();
    assert!(
        high.url.starts_with(&format!(
            "{base}/ws.stream.qqmusic.qq.com/M8000000MockMedia1.mp3?guid="
        )),
        "{}",
        high.url
    );
    assert!(high.url.contains("vkey=MOCKVKEYM800"));
    assert_eq!(
        (high.codec.as_deref(), high.bitrate_kbps),
        (Some("mp3"), Some(320))
    );
    assert!(!high.cacheable && high.expires_at_ms.is_some());
    let fetched = fetch(&high.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, AUDIO));

    // Only a 128 kbit/s file exists: that one, not nothing.
    let lower = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong02"), Quality::High),
    )
    .unwrap();
    assert!(lower.url.contains("/M5000000MockMedia2.mp3?"));
    assert_eq!(lower.bitrate_kbps, Some(128));
    let lossless = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong06"), Quality::Lossless),
    )
    .unwrap();
    assert!(lossless.url.contains("/F0000000MockMedia6.flac?"));
    assert_eq!(
        (lossless.codec.as_deref(), lossless.bitrate_kbps),
        (Some("flac"), None)
    );
    let low = recv(env.host.resolve_stream(ID, track("0000MockSong06"), Quality::Low)).unwrap();
    assert_eq!((low.codec.as_deref(), low.bitrate_kbps), (Some("aac"), Some(96)));
    // API 1.4: the master and the Hi-Res FLAC, plain files.
    let master = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong06"), Quality::Master),
    )
    .unwrap();
    assert!(master.url.contains("/AI000000MockMedia6.flac?"), "{}", master.url);
    assert_eq!(master.codec.as_deref(), Some("flac"));
    let hires = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong06"), Quality::HiRes),
    )
    .unwrap();
    assert!(hires.url.contains("/RS010000MockMedia6.flac?"), "{}", hires.url);
    // A master this account may not have: the best file it may play instead.
    let fallback = recv(
        env.host
            .resolve_stream(ID, track("0000MockSong01"), Quality::Master),
    )
    .unwrap();
    assert!(
        fallback.url.contains("/M8000000MockMedia1.mp3?"),
        "{}",
        fallback.url
    );

    // VIP-only: nothing is granted, and the answer's preview file is ignored.
    let text = service_text(recv(env.host.resolve_stream(
        ID,
        track("0000MockSong03"),
        Quality::High,
    )));
    assert!(text.contains("VIP"), "{text}");
    // A path for another file than the one asked for is a preview: refused.
    let text = service_text(recv(env.host.resolve_stream(
        ID,
        track("0000MockSong04"),
        Quality::High,
    )));
    assert!(
        text.contains("preview") && text.contains("whole tracks only"),
        "{text}"
    );
    assert!(
        service_text(recv(env.host.resolve_stream(
            ID,
            track("0000MockSong05"),
            Quality::High
        )))
        .contains("no audio")
    );
    let text = service_text(recv(env.host.resolve_stream(
        ID,
        track("0000MockSong07"),
        Quality::High,
    )));
    assert!(text.contains("code 104003"), "{text}");
    assert!(matches!(
        plugin_error(recv(env.host.resolve_stream(
            ID,
            item(ItemKind::Track, "tr:1", "x"),
            Quality::High
        ))),
        PluginError::InvalidInput(_)
    ));

    // Later listings say what the service refused.
    let members = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Album, "qqm:al:0000MockAlbum2", "x")),
        page(10),
    ))
    .unwrap();
    for listed in &members.items {
        assert!(!listed.playable, "{}", listed.id);
        assert_eq!(
            listed.unplayable.as_ref().unwrap().reason,
            UnplayableReason::Paywall
        );
    }
    let served = mock.state.lock().unwrap().served.clone();
    assert!(served.iter().all(|p| !p.contains("RS02")), "{served:?}");
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Each level the app may ask for becomes the files asked of the service,
/// best first (ADR-0026), for a song with every kind of file; there is no
/// quality setting any more, and an old one is refused.
#[test]
fn levels_map_to_the_files_asked_for() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    let (master, hires, flac) = (
        "AI000000MockMedia6.flac",
        "RS010000MockMedia6.flac",
        "F0000000MockMedia6.flac",
    );
    let (mp3_320, mp3_128, aac_96) = (
        "M8000000MockMedia6.mp3",
        "M5000000MockMedia6.mp3",
        "C4000000MockMedia6.m4a",
    );
    for (quality, files) in [
        (
            Quality::Master,
            vec![master, hires, flac, mp3_320, mp3_128, aac_96],
        ),
        (Quality::HiRes, vec![hires, flac, mp3_320, mp3_128, aac_96]),
        (Quality::Lossless, vec![flac, mp3_320, mp3_128, aac_96]),
        (Quality::High, vec![mp3_320, mp3_128, aac_96]),
        (Quality::Normal, vec![mp3_128, aac_96]),
        (Quality::Low, vec![aac_96, mp3_128]),
    ] {
        let before = mock.calls().len();
        let _ = recv(env.host.resolve_stream(ID, track("0000MockSong06"), quality));
        let asked = mock.calls()[before..]
            .iter()
            .find(|c| c.module == "vkey.GetVkeyServer")
            .cloned()
            .unwrap_or_else(|| panic!("{quality:?}: no file request"));
        assert_eq!(asked.param["filename"], json!(files), "{quality:?}");
    }
    assert!(
        env.host
            .set_settings(ID, &json!({ "quality": "low" }).to_string())
            .is_err()
    );
}

/// For You (`recommendations.for-user`): the account's daily 30, the
/// playlist the recommend feed names, in QQ Music's order, page by page.
#[test]
fn for_you_is_the_daily_30() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.recommendations_for_user(ID, page(20)))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let picks = recv(env.host.recommendations_for_user(ID, page(2))).unwrap();
    assert_eq!(ids(&picks), ["qqm:tr:0000MockSong06", "qqm:tr:0000MockSong03"]);
    assert_eq!(picks.total, Some(3));
    assert_eq!(picks.next.as_deref(), Some("8000010:2"));
    let rest = recv(env.host.recommendations_for_user(ID, next_page(picks.next, 2))).unwrap();
    assert_eq!(ids(&rest), ["qqm:tr:0000MockSong01"]);
    assert_eq!(rest.next, None);
    assert_eq!(
        mock.count("music.recommend.RecommendFeed", "get_recommend_feed"),
        1,
        "later pages go straight to the playlist"
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Downloads (ADR-0025, allowed for this plugin in v0.0.10): the whole,
/// plain file a stream would play, with its container and size, only for a
/// song the account may play; previews, VIP-only songs without VIP and songs
/// without audio are refused in words.
#[test]
fn downloads_whole_plain_files_only() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let download = |mid: &str, quality| recv(env.host.download(ID, track(mid), quality));
    assert_eq!(
        plugin_error(download("0000MockSong01", DownloadQuality::Original)),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let base = mock.server.url();

    // Original is the best file the account gets: the master is not this
    // account's and there is no FLAC, so 320 kbit/s.
    let best = download("0000MockSong01", DownloadQuality::Original).unwrap();
    assert!(
        best.url.starts_with(&format!(
            "{base}/ws.stream.qqmusic.qq.com/M8000000MockMedia1.mp3?guid="
        )),
        "{}",
        best.url
    );
    assert_eq!(
        (best.container.as_str(), best.size, best.original),
        ("mp3", Some(8_000_000), false)
    );
    assert!(best.headers.is_empty());
    let fetched = fetch(&best.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, AUDIO));
    for (mid, quality, file, container, size) in [
        (
            "0000MockSong06",
            DownloadQuality::Original,
            "/AI000000MockMedia6.flac?",
            "flac",
            120_000_000,
        ),
        (
            "0000MockSong06",
            DownloadQuality::High,
            "/M8000000MockMedia6.mp3?",
            "mp3",
            9_000_000,
        ),
        (
            "0000MockSong06",
            DownloadQuality::Normal,
            "/M5000000MockMedia6.mp3?",
            "mp3",
            3_600_000,
        ),
        (
            "0000MockSong06",
            DownloadQuality::Low,
            "/C4000000MockMedia6.m4a?",
            "m4a",
            2_700_000,
        ),
        // Only a 128 kbit/s file exists: that one, not nothing.
        (
            "0000MockSong02",
            DownloadQuality::High,
            "/M5000000MockMedia2.mp3?",
            "mp3",
            2_900_000,
        ),
    ] {
        let info = download(mid, quality).unwrap();
        assert!(info.url.contains(file), "{quality:?}: {}", info.url);
        assert_eq!(
            (info.container.as_str(), info.size),
            (container, Some(size)),
            "{quality:?}"
        );
    }

    // VIP-only for this account: nothing granted, nothing downloaded.
    let text = service_text(download("0000MockSong03", DownloadQuality::Original));
    assert!(text.contains("VIP"), "{text}");
    // Only a preview granted: refused, never the clip.
    let text = service_text(download("0000MockSong04", DownloadQuality::High));
    assert!(
        text.contains("preview") && text.contains("downloads whole tracks only"),
        "{text}"
    );
    assert!(service_text(download("0000MockSong05", DownloadQuality::Original)).contains("no audio"));
    let text = service_text(download("0000MockSong07", DownloadQuality::Original));
    assert!(text.contains("code 104003"), "{text}");
    assert!(matches!(
        plugin_error(recv(env.host.download(
            ID,
            item(ItemKind::Track, "tr:1", "x"),
            DownloadQuality::Original
        ))),
        PluginError::InvalidInput(_)
    ));
    let served = mock.state.lock().unwrap().served.clone();
    assert!(served.iter().all(|p| !p.contains("RS02")), "{served:?}");
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// The library (ADR-0024): the liked songs (folder 201) for Favourites, and
/// the account's own playlists for Playlists.
#[test]
fn likes_and_playlists_for_the_library() {
    let mock = quick_mock();
    let env = env_for(&mock);
    assert_eq!(
        plugin_error(recv(env.host.library_likes(ID, ItemKind::Track, page(10)))),
        PluginError::AuthRequired
    );
    sign_in(&env);
    let first = recv(env.host.library_likes(ID, ItemKind::Track, page(2))).unwrap();
    assert_eq!(ids(&first), ["qqm:tr:0000MockSong02", "qqm:tr:0000MockSong01"]);
    assert_eq!(first.total, Some(3));
    let rest = recv(
        env.host
            .library_likes(ID, ItemKind::Track, next_page(first.next, 2)),
    )
    .unwrap();
    assert_eq!(ids(&rest), ["qqm:tr:0000MockSong06"]);

    // Saved albums (the web profile's list, by the account's number).
    let albums = recv(env.host.library_likes(ID, ItemKind::Album, page(1))).unwrap();
    assert_eq!(ids(&albums), ["qqm:al:0000MockAlbum2"]);
    assert_eq!((albums.next.as_deref(), albums.total), (Some("1"), Some(2)));
    assert_eq!(
        (albums.items[0].artist.as_deref(), albums.items[0].year),
        (Some("Mock Singer"), Some(2021))
    );
    let more = recv(
        env.host
            .library_likes(ID, ItemKind::Album, next_page(albums.next, 1)),
    )
    .unwrap();
    assert_eq!(ids(&more), ["qqm:al:0000MockAlbum1"]);
    assert_eq!(more.next, None);
    let asked: Vec<(String, String)> = mock
        .calls()
        .iter()
        .filter(|c| c.module == "c.y.qq.com")
        .map(|c| {
            (
                c.param["sin"].as_str().unwrap().to_string(),
                c.param["ein"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(asked, [("0".into(), "0".into()), ("1".into(), "1".into())]);
    // Followed singers, by the encrypted number the sign-in gave.
    let singers = recv(env.host.library_likes(ID, ItemKind::Artist, page(10))).unwrap();
    assert_eq!(ids(&singers), ["qqm:ar:0000MockGuest1", "qqm:ar:0000MockSinger"]);
    assert_eq!((singers.total, singers.next), (Some(2), None));
    assert_eq!(singers.items[1].title, "Mock Singer");
    assert_eq!(
        plugin_error(recv(env.host.library_likes(ID, ItemKind::Playlist, page(10)))),
        PluginError::Unsupported
    );

    // Own playlists, then saved ones; the liked songs are not among them.
    let lists = recv(env.host.library_playlists(ID, page(10))).unwrap();
    let flags: Vec<(&str, bool, bool)> = lists
        .entries
        .iter()
        .map(|e| (e.item.id.as_str(), e.owned, e.songs_listed))
        .collect();
    assert_eq!(
        flags,
        [("qqm:pl:8000002", true, true), ("qqm:pl:8000003", false, true)],
        "the liked songs are not among the playlists"
    );
    assert_eq!(
        lists.entries[1].item.artist.as_deref(),
        Some("Someone Else (mock)")
    );
    assert_eq!((lists.total, lists.next), (Some(2), None));
    let one = recv(env.host.library_playlists(ID, page(1))).unwrap();
    assert_eq!((one.entries.len(), one.next.as_deref()), (1, Some("1")));
    let two = recv(env.host.library_playlists(ID, next_page(one.next, 1))).unwrap();
    assert_eq!(two.entries[0].item.id, "qqm:pl:8000003");
    assert_eq!(two.next, None);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// A session kept by an earlier version has no encrypted account number:
/// the followed singers say how to get them; everything else works.
#[test]
fn followed_singers_need_a_newer_sign_in() {
    let mock = Mock::with(|state| {
        state.wechat_script = vec![405];
        state.omit_encrypt_uin = true;
    });
    let env = env_for(&mock);
    sign_in(&env);
    let text = service_text(recv(env.host.library_likes(ID, ItemKind::Artist, page(10))));
    assert!(text.contains("sign in again"), "{text}");
    assert_eq!(mock.count("music.concern.RelationList", "GetFollowSingerList"), 0);
    assert!(recv(env.host.library_likes(ID, ItemKind::Album, page(10))).is_ok());
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn lyrics() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let synced = recv(env.host.lyrics(ID, track("0000MockSong01")))
        .unwrap()
        .expect("lyrics");
    // With a translation, TTML: the translation is a track of its own.
    assert_eq!(synced.format, LyricFormat::Ttml);
    assert_eq!(synced.text, include_str!("golden/song01-translated.ttml"));
    assert_eq!(synced.attribution.as_deref(), Some("Lyrics from QQ Music"));
    assert_eq!(
        recv(env.host.lyrics(ID, track("0000MockSong02"))).unwrap(),
        None,
        "an instrumental"
    );
    assert_eq!(
        recv(env.host.lyrics(ID, track("0000MockSong06"))).unwrap(),
        None,
        "encrypted"
    );
    assert_eq!(
        recv(env.host.lyrics(ID, track("0000MockSong07"))).unwrap(),
        None,
        "none"
    );
    let mut foreign = item(ItemKind::Track, "local:1", "Mock Song One");
    foreign.artist = Some("Mock Singer".into());
    foreign.duration_ms = Some(201_000);
    let found = recv(env.host.lyrics(ID, foreign.clone()))
        .unwrap()
        .expect("lyrics");
    assert_eq!(found.text, include_str!("golden/song01-translated.ttml"));
    foreign.artist = Some("Somebody Else".into());
    assert_eq!(
        recv(env.host.lyrics(ID, foreign)).unwrap(),
        None,
        "another artist"
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn lyrics_without_translations() {
    let mock = quick_mock();
    let (env, info) = with_mock(dir(), PACKAGE, &mock.server, json!({ "translations": false }));
    let lyrics = recv(env.host.lyrics(&info.id, track("0000MockSong01")))
        .unwrap()
        .unwrap();
    assert_eq!(lyrics.text, include_str!("golden/song01.lrc"));
}

#[test]
fn artwork() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let base = mock.server.url();
    let album = recv(
        env.host
            .artwork(ID, item(ItemKind::Album, "qqm:al:0000MockAlbum2", "x"), 400),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        album.url,
        format!("{base}/y.gtimg.cn/music/photo_new/T002R500x500M0000000MockAlbum2.jpg?max_age=2592000")
    );
    assert_eq!(album.width, Some(500));
    let fetched = fetch(&album.url, &[]).unwrap();
    assert_eq!((fetched.status, fetched.body.as_slice()), (200, PICTURE));
    let singer = recv(
        env.host
            .artwork(ID, item(ItemKind::Artist, "qqm:ar:0000MockSinger", "x"), 90),
    )
    .unwrap()
    .unwrap();
    assert!(singer.url.contains("/T001R90x90M0000000MockSinger.jpg"));
    // A track: from the album id it carries, else from the song's details.
    let mut with_album = track("0000MockSong01");
    with_album.album_id = Some("qqm:al:0000MockAlbum1".into());
    mock.clear();
    let art = recv(env.host.artwork(ID, with_album, 300)).unwrap().unwrap();
    assert!(art.url.contains("M0000000MockAlbum1.jpg"));
    assert!(mock.calls().is_empty(), "no request needed");
    let art = recv(env.host.artwork(ID, track("0000MockSong03"), 300))
        .unwrap()
        .unwrap();
    assert!(art.url.contains("M0000000MockAlbum2.jpg"));
    let cover = recv(
        env.host
            .artwork(ID, item(ItemKind::Playlist, "qqm:pl:8000003", "x"), 300),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        cover.url,
        format!("{base}/qpic.y.qq.com/music_cover/mock-public/300")
    );
    // Items from other sources, found by search.
    let mut foreign = item(ItemKind::Track, "local:2", "Mock Song Two");
    foreign.artist = Some("Mock Singer".into());
    assert!(
        recv(env.host.artwork(ID, foreign, 300))
            .unwrap()
            .unwrap()
            .url
            .contains("0000MockAlbum1")
    );
    let mut foreign_album = item(ItemKind::Album, "local:al", "Mock Members Album");
    foreign_album.artist = Some("Mock Singer".into());
    assert!(
        recv(env.host.artwork(ID, foreign_album, 300))
            .unwrap()
            .unwrap()
            .url
            .contains("0000MockAlbum2")
    );
    assert_eq!(
        recv(
            env.host
                .artwork(ID, item(ItemKind::Track, "local:3", "No Such Song"), 300)
        )
        .unwrap(),
        None
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn a_session_key_is_renewed_before_it_runs_out() {
    let mock = Mock::with(|state| {
        state.wechat_script = vec![405];
        state.key_lifetime_s = 1;
    });
    let env = env_for(&mock);
    sign_in(&env);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    mock.expire_keys();
    let liked = recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "qqm:f:liked", "Liked")), page(10)),
    )
    .unwrap();
    assert_eq!(liked.items.len(), 3);
    let renewals: Vec<_> = mock
        .calls()
        .into_iter()
        .filter(|c| c.module == "music.login.LoginServer" && c.param.get("refresh_key").is_some())
        .collect();
    assert_eq!(renewals.len(), 1);
    assert_eq!(renewals[0].param["refresh_key"], "mock_refresh_0001");
    let stored = stored_session(&env).unwrap();
    assert!(stored.contains("W_X_mock_key_0002"), "the renewed key is kept");
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn an_expired_session_asks_to_sign_in_again() {
    let mock = Mock::with(|state| {
        state.wechat_script = vec![405];
        state.refresh_works = false;
    });
    let env = env_for(&mock);
    sign_in(&env);
    mock.expire_keys();
    assert_eq!(
        plugin_error(recv(env.host.browse(
            ID,
            Some(item(ItemKind::Folder, "qqm:f:playlists", "x")),
            page(10)
        ))),
        PluginError::AuthRequired
    );
}

#[test]
fn signing_out_forgets_the_session() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    recv(env.host.logout(ID)).unwrap();
    assert!(stored_session(&env).is_none());
    assert_eq!(env.host.plugin(ID).unwrap().account, None);
    assert_eq!(
        plugin_error(recv(env.host.browse(ID, None, page(10)))),
        PluginError::AuthRequired
    );
}

/// Every item has a cover from QQ Music's picture hosts (through the mock).
fn assert_covers(items: &[Item], what: &str) {
    assert!(!items.is_empty(), "{what}");
    for entry in items {
        let url = &entry
            .artwork
            .as_ref()
            .unwrap_or_else(|| panic!("{what}: {} has no cover", entry.title))
            .url;
        assert!(
            url.contains("/y.gtimg.cn/") || url.contains("/qpic.y.qq.com/"),
            "{what}: {url}"
        );
    }
}

#[test]
fn discover_recommended_playlists_and_charts() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let shelves = recv(env.host.discover(ID)).unwrap();
    let titles: Vec<&str> = shelves.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Recommended Playlists", "New Songs", "New Albums", "Charts"]
    );
    let recommended: Vec<&str> = shelves[0].items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(recommended, ["qqm:pl:8100001", "qqm:pl:8100002"]);
    assert_eq!(shelves[0].items[0].artist.as_deref(), Some("Mock Curator"));
    let new_songs: Vec<&str> = shelves[1].items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(new_songs, ["qqm:tr:0000MockSong06", "qqm:tr:0000MockSong02"]);
    let new_albums: Vec<&str> = shelves[2].items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(new_albums, ["qqm:al:0000MockAlbum2", "qqm:al:0000MockAlbum1"]);
    assert_eq!(
        (shelves[2].items[0].artist.as_deref(), shelves[2].items[0].year),
        (Some("Mock Singer"), Some(2021))
    );
    assert_eq!(shelves[2].more.as_deref(), Some("qqm:f:new_albums"));
    let charts: Vec<&str> = shelves[3].items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(charts, ["qqm:top:62", "qqm:top:26"]);
    assert_eq!(shelves[3].more.as_deref(), Some("qqm:f:charts"));
    for shelf in &shelves {
        assert_covers(&shelf.items, &shelf.title);
    }
    // A chart's songs, for the period the chart list names.
    let songs = recv(env.host.browse(ID, Some(shelves[3].items[0].clone()), page(2))).unwrap();
    assert_eq!(ids(&songs), ["qqm:tr:0000MockSong06", "qqm:tr:0000MockSong01"]);
    assert_eq!(songs.total, Some(3));
    let rest = recv(
        env.host
            .browse(ID, Some(shelves[3].items[0].clone()), next_page(songs.next, 2)),
    )
    .unwrap();
    assert_eq!(ids(&rest), ["qqm:tr:0000MockSong02"]);
    assert_covers(&songs.items, "a chart's songs");
    assert_eq!(
        mock.count("musicToplist.ToplistInfoServer", "GetAll"),
        1,
        "the chart list is kept a while"
    );
    let detail = mock
        .calls()
        .into_iter()
        .rfind(|c| c.method == "GetDetail")
        .unwrap();
    assert_eq!(detail.param["period"], "2026-11-19");
    // See All.
    let all = recv(env.host.browse(
        ID,
        Some(item(ItemKind::Folder, "qqm:f:recommended", "x")),
        page(50),
    ))
    .unwrap();
    assert_eq!(all.items.len(), 2);
    let all = recv(
        env.host
            .browse(ID, Some(item(ItemKind::Folder, "qqm:f:new_songs", "x")), page(50)),
    )
    .unwrap();
    assert_eq!(all.items.len(), 2);
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

#[test]
fn signed_in_lists_carry_covers() {
    let mock = quick_mock();
    let env = env_for(&mock);
    sign_in(&env);
    for (id, title) in [
        ("qqm:f:liked", "Liked Songs"),
        ("qqm:f:playlists", "My Playlists"),
        ("qqm:f:saved", "Saved Playlists"),
        ("qqm:f:albums", "Saved Albums"),
        ("qqm:f:singers", "Followed Singers"),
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
fn details_of_songs_albums_playlists_and_charts() {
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
    let song = recv(env.host.details(ID, track("0000MockSong01"))).unwrap();
    assert_eq!(
        facts(&song),
        [
            (FactKey::Language, "国语".to_string()),
            (FactKey::Genre, "Pop".into()),
            (FactKey::Released, "2020-05-01".into()),
            (FactKey::Lyricist, "Mock Writer".into()),
            (FactKey::Composer, "Mock Composer".into())
        ]
    );
    assert_eq!(
        song.description.as_deref(),
        Some("Invented notes about an invented song.")
    );
    assert!(
        song.image
            .unwrap()
            .url
            .contains("/y.gtimg.cn/music/photo_new/T002R800x800M0000000MockAlbum1.jpg")
    );

    let album = recv(
        env.host
            .details(ID, item(ItemKind::Album, "qqm:al:0000MockAlbum1", "Mock Album")),
    )
    .unwrap();
    assert_eq!(album.description.as_deref(), Some("Invented album notes."));
    assert_eq!(
        facts(&album),
        [
            (FactKey::Released, "2020-05-01".to_string()),
            (FactKey::Genre, "Pop".into()),
            (FactKey::Language, "国语".into()),
            (FactKey::Other("Type".into()), "录音室专辑".into()),
            (FactKey::Label, "Mock Records".into())
        ]
    );

    let playlist = recv(
        env.host
            .details(ID, item(ItemKind::Playlist, "qqm:pl:8000003", "Mock Public Mix")),
    )
    .unwrap();
    assert_eq!(
        playlist.description.as_deref(),
        Some("Invented songs for everyone.")
    );
    assert_eq!(
        facts(&playlist),
        [
            (FactKey::Popularity, "1,234,567 listens".to_string()),
            (FactKey::Other("Tags".into()), "华语, Mock".into())
        ]
    );
    assert!(
        playlist
            .image
            .unwrap()
            .url
            .contains("/qpic.y.qq.com/music_cover/mock-public/300")
    );

    let chart = recv(
        env.host
            .details(ID, item(ItemKind::Playlist, "qqm:top:62", "Mock Soaring Chart")),
    )
    .unwrap();
    assert_eq!(
        chart.description.as_deref(),
        Some("Invented chart of songs climbing fast.")
    );
    assert_eq!(
        facts(&chart),
        [
            (FactKey::Popularity, "98,765 listens".to_string()),
            (FactKey::Other("Updated".into()), "2026-11-19".into())
        ]
    );
    let singer = recv(
        env.host
            .details(ID, item(ItemKind::Artist, "qqm:ar:0000MockSinger", "x")),
    )
    .unwrap();
    assert_eq!(
        singer.description.as_deref(),
        Some("An invented singer & songwriter.")
    );
    assert_eq!(
        facts(&singer),
        [
            (FactKey::Genre, "Pop".to_string()),
            (FactKey::Other("Also Known As".into()), "Mock Singer (EN)".into()),
            (FactKey::Other("Born".into()), "1990-01-01".into()),
            (FactKey::Other("Region".into()), "内地".into()),
        ]
    );
    assert!(
        singer
            .image
            .unwrap()
            .url
            .contains("T001R800x800M0000000MockSinger")
    );
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}

/// Comments on songs, albums and charts (API 1.2): the hot ones with the
/// first page, then the latest page by page, by the item's numeric id.
#[test]
fn comments_hot_first_then_the_latest_page_by_page() {
    let mock = quick_mock();
    let env = env_for(&mock);
    let first = recv(env.host.comments(ID, track("0000MockSong01"), page(2))).unwrap();
    let texts =
        |list: &[jf_plugin_host::Comment]| -> Vec<String> { list.iter().map(|c| c.text.clone()).collect() };
    assert_eq!(texts(&first.hot), ["Invented praise"]);
    assert_eq!(first.hot[0].likes, Some(321));
    assert_eq!(first.hot[0].time_ms, Some(1_700_000_000_000));
    assert!(first.hot[0].avatar.is_some());
    assert_eq!(texts(&first.comments), ["First invented comment", "Second\nline"]);
    assert_eq!(first.comments[0].author, "Mock Listener A");
    assert_eq!((first.total, first.next.as_deref()), (Some(3), Some("1:n2")));
    let asked = mock
        .calls()
        .into_iter()
        .find(|c| c.method == "GetNewCommentList")
        .unwrap();
    assert_eq!(
        (&asked.param["BizType"], &asked.param["BizId"]),
        (&json!(1), &json!("9301"))
    );
    let rest = recv(
        env.host
            .comments(ID, track("0000MockSong01"), next_page(first.next, 2)),
    )
    .unwrap();
    assert!(rest.hot.is_empty());
    assert_eq!(texts(&rest.comments), ["Third invented comment"]);
    assert_eq!(rest.next, None);
    let album = recv(
        env.host
            .comments(ID, item(ItemKind::Album, "qqm:al:0000MockAlbum1", "x"), page(10)),
    )
    .unwrap();
    assert_eq!(texts(&album.comments), ["Invented album comment"]);
    let chart = recv(
        env.host
            .comments(ID, item(ItemKind::Playlist, "qqm:top:62", "x"), page(10)),
    )
    .unwrap();
    assert!(chart.comments.is_empty() && chart.next.is_none());
    for unsupported in [
        item(ItemKind::Playlist, "qqm:pl:8000003", "x"),
        item(ItemKind::Artist, "qqm:ar:0000MockSinger", "x"),
    ] {
        assert_eq!(
            plugin_error(recv(env.host.comments(ID, unsupported, page(10)))),
            PluginError::Unsupported
        );
    }
    assert!(mock.violations().is_empty(), "{:?}", mock.violations());
}
