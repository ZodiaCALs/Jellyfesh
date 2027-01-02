//! The Proxy setting end to end (docs/proxy.md): with a proxy, everything the
//! core fetches goes through it by name, its password stays out of the
//! settings, and the system's proxies come from the app address by address.
//! The proxy (`jf_net::testing`), the "service" and its audio are this test's.
//!
//! The proxies are the process's, so these tests take turns.

mod common;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use common::*;
use jf_core::{
    Command, Distribution, DownloadState, DownloadTarget, Event, ProxyMode, ProxySettings, SearchScope,
    SecretStore, Settings, Status, SystemProxies, TrackRef, proxy_address_ok,
};
use jf_net::testing::{Kind, TestProxy, without_the_machines_proxies};
use serde_json::json;

/// Names no name server knows: only the proxy leads to them.
const MUSIC: &str = "http://music.example.com:4533";
const UPDATES: &str = "http://updates.example.com";
const LIBRARY: &str = "org.jellyfesh.test.library";

fn library_manifest() -> String {
    manifest(LIBRARY, &["browse", "library", "download"], &[]).replacen(
        "api_version = \"1.0\"",
        "api_version = \"1.3\"",
        1,
    )
}

fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn address(server: &TestServer) -> SocketAddr {
    server.url().trim_start_matches("http://").parse().unwrap()
}

/// A service with one song: its search hit, stream, picture and download, and
/// the list of releases.
fn service() -> TestServer {
    let audio = sine_flac(440.0, 0.4);
    TestServer::start(move |request| match request.path() {
        "/search" => Response::json(json!({ "items": [{
            "id": "tr-1", "kind": "track", "title": "Invented Song", "artist": "Invented Artist",
            "duration_ms": 400, "artwork": format!("{MUSIC}/art/tr-1.png")
        }] })),
        "/resolve" => Response::json(json!({ "url": format!("{MUSIC}/stream/tr-1.flac"), "headers": [] })),
        "/stream/tr-1.flac" => Response::ranged(request, &audio, "audio/flac"),
        "/files/tr-1.flac" => Response::ranged(request, &audio, "audio/flac"),
        "/artwork" => Response::json(json!({ "url": format!("{MUSIC}/art/tr-1.png"), "headers": [] })),
        "/art/tr-1.png" => Response::new(200, png([200, 30, 40], 32)).header("content-type", "image/png"),
        "/releases" => Response::json(json!([{
            "tag_name": "v99.0.0", "html_url": "https://example.com/v99.0.0"
        }])),
        _ => Response::new(404, "nothing here"),
    })
}

fn set_proxy(env: &Env, proxy: ProxySettings) -> ProxySettings {
    let settings = Settings {
        proxy,
        ..(*env.core.snapshot().settings).clone()
    };
    env.run(Command::SetSettings { settings }, |e| {
        matches!(e, Event::Settings(_))
    });
    env.core.snapshot().settings.proxy.clone()
}

fn custom(address: &str) -> ProxySettings {
    ProxySettings {
        mode: ProxyMode::Custom,
        address: address.into(),
        ..ProxySettings::default()
    }
}

/// The titles a search of the test source gives, or its error.
fn search(env: &Env) -> Result<Vec<String>, String> {
    let events = env.run(
        Command::Search {
            query: "invented".into(),
            scope: SearchScope::Plugin { id: CATALOG.into() },
        },
        |e| matches!(e, Event::SearchResults(s) if s.done),
    );
    let Some(Event::SearchResults(found)) = events
        .iter()
        .rfind(|e| matches!(e, Event::SearchResults(s) if s.source == CATALOG))
    else {
        panic!("no answer from the source");
    };
    match &found.error {
        Some(error) => Err(error.clone()),
        None => Ok(found.items.iter().map(|i| i.title.clone()).collect()),
    }
}

#[test]
fn everything_fetched_goes_through_the_proxy() {
    let _turn = turn();
    let folder = tempfile::tempdir().unwrap();
    let server = service();
    for kind in [Kind::Http, Kind::Socks5] {
        let before = server.requests().len();
        let proxy = TestProxy::start(
            kind,
            &[
                ("music.example.com:4533", address(&server)),
                ("updates.example.com:80", address(&server)),
            ],
            None,
        );
        let downloads = folder.path().join(format!("{kind:?}"));
        let env = Env::with(|c| {
            c.downloads_dir = Some(downloads.clone());
            c.update_url = format!("{UPDATES}/releases");
            c.distribution = Distribution::Direct;
        });
        set_proxy(&env, custom(&proxy.url()));
        env.plugin("catalog", &catalog_manifest(), CATALOG, MUSIC);
        env.plugin("library", &library_manifest(), LIBRARY, MUSIC);

        // The plugin's own request.
        assert_eq!(search(&env), Ok(vec!["Invented Song".into()]), "{kind:?}");
        // The stream, and a cover.
        let song = |plugin: &str, id: &str| {
            TrackRef::Source(jf_core::SourceTrack {
                plugin: plugin.into(),
                id: id.into(),
                title: "Invented Song".into(),
                artist: Some("Invented Artist".into()),
                album: None,
                duration_ms: Some(400),
                artwork_url: Some(format!("{MUSIC}/art/tr-1.png")),
                isrc: None,
                artist_id: None,
                album_id: None,
            })
        };
        env.run(
            Command::PlayTracks {
                tracks: vec![song(CATALOG, "tr-1")],
                start: 0,
            },
            |e| matches!(e, Event::Playback(p) if p.status == Status::Ended),
        );
        let cover = format!("{MUSIC}/art/tr-1.png");
        assert!(
            until(Duration::from_secs(20), || env
                .core
                .source_artwork(&cover, 32)
                .is_some()),
            "{kind:?}: the cover never came"
        );
        // A download, and the update check.
        env.run(
            Command::Download {
                target: DownloadTarget::Track {
                    track: song(LIBRARY, "tr:1"),
                },
                choices: None,
            },
            |e| matches!(e, Event::Downloads(s) if s.items.iter().any(|i| i.state == DownloadState::Done)),
        );
        env.run(
            Command::CheckForUpdates,
            |e| matches!(e, Event::Update(u) if !u.checking && u.available.is_some()),
        );

        let asked: Vec<String> = server.requests()[before..]
            .iter()
            .map(|r| r.path().to_owned())
            .collect();
        for path in [
            "/search",
            "/stream/tr-1.flac",
            "/art/tr-1.png",
            "/files/tr-1.flac",
            "/releases",
        ] {
            assert!(asked.iter().any(|a| a == path), "{kind:?}: {path} in {asked:?}");
        }
        assert!(
            proxy
                .seen()
                .iter()
                .all(|name| ["music.example.com:4533", "updates.example.com:80"].contains(&name.as_str())),
            "{:?}",
            proxy.seen()
        );
    }
}

/// The password is the keystore's: neither the settings the apps see nor the
/// file they are kept in has it, and a restart has it again.
#[test]
fn the_password_stays_in_the_keystore() {
    let _turn = turn();
    let server = service();
    let proxy = TestProxy::start(
        Kind::Http,
        &[("music.example.com:4533", address(&server))],
        Some(("ada", "secret-word")),
    );
    let host = proxy.url().trim_start_matches("http://").to_owned();
    let keep = |c: &mut jf_core::Config| {
        c.persist_session = true;
        c.restore_session = true;
    };
    let env = Env::with(keep);
    env.plugin("catalog", &catalog_manifest(), CATALOG, MUSIC);

    // Pasted with the login in it, as many tools show it.
    let shown = set_proxy(&env, custom(&format!("http://ada:secret-word@{host}")));
    assert_eq!(
        shown,
        ProxySettings {
            mode: ProxyMode::Custom,
            address: format!("http://{host}"),
            name: "ada".into(),
            has_password: true,
        }
    );
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    assert!(until(Duration::from_secs(10), || {
        env.secrets.get("jellyfesh/~proxy").unwrap().is_some()
    }));

    let env = env.restart_with(keep);
    assert!(env.core.snapshot().settings.proxy.has_password);
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    for entry in std::fs::read_dir(env.dir.path().join("data")).unwrap().flatten() {
        let bytes = std::fs::read(entry.path()).unwrap_or_default();
        assert!(
            !bytes.windows(11).any(|w| w == b"secret-word"),
            "{} has the password",
            entry.path().display()
        );
    }

    // A wrong one is told in words, and a new one works at once.
    env.core.send(Command::SetProxyPassword {
        password: "wrong".into(),
    });
    let error = search(&env).unwrap_err();
    assert!(
        error.contains(&format!("the proxy {host} asks for a name and a password")),
        "{error}"
    );
    // In the person's language once the app says which.
    env.core.set_language("ja-JP");
    let error = search(&env).unwrap_err();
    assert!(
        error.contains("に接続できません")
            && error.contains(&format!("プロキシ {host} がユーザー名とパスワードを求めている")),
        "{error}"
    );
    env.core.send(Command::SetProxyPassword {
        password: "secret-word".into(),
    });
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));

    // Another proxy never gets it; blank forgets it.
    let other = ProxySettings {
        name: "ada".into(),
        ..custom("http://127.0.0.1:9")
    };
    assert!(!set_proxy(&env, other).has_password);
    let back = ProxySettings {
        name: "ada".into(),
        ..custom(&host)
    };
    assert!(set_proxy(&env, back).has_password);
    env.run(
        Command::SetProxyPassword {
            password: String::new().into(),
        },
        |e| matches!(e, Event::Settings(s) if !s.proxy.has_password),
    );
    assert!(until(Duration::from_secs(10), || {
        env.secrets.get("jellyfesh/~proxy").unwrap().is_none()
    }));
}

/// An app's answers for the system: one host has a proxy, the others none.
struct ForOne(String);

impl SystemProxies for ForOne {
    fn proxies_for(&self, url: &str) -> Vec<String> {
        if url == format!("{MUSIC}/") {
            vec![self.0.clone(), "direct://".into()]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn the_system_answers_for_each_address() {
    let _turn = turn();
    if !without_the_machines_proxies("the_system_answers_for_each_address") {
        return;
    }
    let server = service();
    let proxy = TestProxy::start(Kind::Http, &[("music.example.com:4533", address(&server))], None);
    let env = Env::new();
    assert_eq!(env.core.snapshot().settings.proxy, ProxySettings::default());
    env.core.set_system_proxies(Some(Arc::new(ForOne(proxy.url()))));
    env.plugin("catalog", &catalog_manifest(), CATALOG, MUSIC);
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    let through = proxy.seen();
    assert!(
        !through.is_empty() && through.iter().all(|name| name == "music.example.com:4533"),
        "{through:?}"
    );

    // An app that starts its core anew registers the new one's answers before the old one has
    // ended: the old one takes none but its own along.
    let next = TestProxy::start(Kind::Http, &[("music.example.com:4533", address(&server))], None);
    let old = Env::new();
    old.core.set_system_proxies(Some(Arc::new(ForOne(proxy.url()))));
    env.core.set_system_proxies(Some(Arc::new(ForOne(next.url()))));
    drop(old);
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    let (proxy, through) = (&next, next.seen());
    assert!(!through.is_empty());

    // None: the same address, asked for here, leads nowhere.
    let none = ProxySettings {
        mode: ProxyMode::None,
        ..ProxySettings::default()
    };
    set_proxy(&env, none);
    let error = search(&env).unwrap_err();
    assert!(error.contains("Check your connection"), "{error}");
    assert_eq!(proxy.seen().len(), through.len(), "not through the proxy");

    // An address that is none: nothing goes out, and it says why.
    assert!(!proxy_address_ok("proxy at work"));
    set_proxy(&env, custom("proxy at work"));
    let error = search(&env).unwrap_err();
    assert!(
        error.contains("The proxy address in Jellyfesh's settings"),
        "{error}"
    );

    // Chosen but not typed yet: the system's still count.
    set_proxy(&env, custom(""));
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    // A server at home is reached whatever the setting is.
    set_proxy(&env, custom("proxy at work"));
    env.set_server(CATALOG, &server.url());
    assert_eq!(search(&env), Ok(vec!["Invented Song".into()]));
    assert_eq!(
        proxy
            .seen()
            .iter()
            .filter(|n| *n != "music.example.com:4533")
            .count(),
        0
    );
}
