//! Plugins behind a proxy (the Proxy setting, `jf-net`) and behind a VPN
//! program that makes addresses up: the sandbox's rules hold there too.

mod common;

use std::net::SocketAddr;

use common::*;
use jf_net::testing::{Kind, TestProxy};
use jf_net::{ProxyChoice, parse_proxy};

const NET: &str = "org.jellyfesh.test.net";

fn net_manifest() -> String {
    manifest(
        NET,
        &["search", "browse"],
        &[],
        &["${settings.server_url}", "fixed.test", "fake.test"],
        20,
    )
}

fn attack(env: &Env, url: &str) -> String {
    titles(&env.host, NET, url).remove(0)
}

fn address(server: &TestServer) -> SocketAddr {
    server.url().trim_start_matches("http://").parse().unwrap()
}

fn go_through(env: &Env, proxy: &TestProxy, name: &str, password: &str) {
    env.proxies.set_choice(ProxyChoice::Custom(
        parse_proxy(&proxy.url(), name, password).unwrap(),
    ));
}

/// A server elsewhere is reached through the proxy, which gets its name: the
/// name server here may not know it, or say something wrong.
#[test]
fn a_server_elsewhere_is_reached_through_the_proxy() {
    for kind in [Kind::Http, Kind::Socks5] {
        let env = Env::new();
        let music = TestServer::start(|_| Response::new(200, "music"));
        let proxy = TestProxy::start(kind, &[("music.example.com:4533", address(&music))], None);
        go_through(&env, &proxy, "", "");
        env.install(
            "net-attacker",
            &net_manifest(),
            NET,
            Some("http://music.example.com:4533"),
        );
        assert_eq!(attack(&env, "{server}/rest/ping"), "ok 200 5", "{kind:?}");
        assert_eq!(proxy.seen(), ["music.example.com:4533"], "{kind:?}");
        assert_eq!(music.requests().len(), 1);
    }
}

/// The person's server at home never goes through the proxy, by its address
/// and by a name that leads home.
#[test]
fn a_server_at_home_never_goes_through_the_proxy() {
    let env = Env::new();
    let music = TestServer::start(|_| Response::new(200, "music"));
    let proxy = TestProxy::start(Kind::Http, &[], None);
    go_through(&env, &proxy, "", "");
    env.install("net-attacker", &net_manifest(), NET, Some(&music.url()));
    assert_eq!(attack(&env, "{server}/"), "ok 200 5");

    env.resolver.answer("music.example.com", &[&["127.0.0.1"]]);
    let url = format!("http://music.example.com:{}", address(&music).port());
    env.host
        .set_settings(NET, &serde_json::json!({ "server_url": url }).to_string())
        .unwrap();
    assert_eq!(attack(&env, "{server}/"), "ok 200 5");
    assert!(proxy.seen().is_empty(), "{:?}", proxy.seen());
}

/// A proxy opens no way around the allowlist: what the plugin may not ask
/// for never reaches it, as a request or as a redirect, and neither does the
/// proxy's own address.
#[test]
fn the_allowlist_holds_behind_a_proxy() {
    let env = Env::new();
    let elsewhere = TestServer::start(|_| Response::new(200, "someone else"));
    let music = TestServer::start(|request| match request.path() {
        "/away" => Response::redirect("http://evil.example.com/"),
        "/home" => Response::redirect("http://192.168.1.1/admin"),
        _ => Response::new(200, "music"),
    });
    let proxy = TestProxy::start(
        Kind::Http,
        &[
            ("music.example.com:80", address(&music)),
            ("evil.example.com:80", address(&elsewhere)),
            ("192.168.1.1:80", address(&elsewhere)),
        ],
        None,
    );
    go_through(&env, &proxy, "", "");
    env.install(
        "net-attacker",
        &net_manifest(),
        NET,
        Some("http://music.example.com"),
    );
    let own_address = format!("{}/", proxy.url());
    for url in [
        "http://evil.example.com/",
        "http://192.168.1.1/",
        "{server}/away",
        "{server}/home",
        own_address.as_str(),
    ] {
        let outcome = attack(&env, url);
        assert!(outcome.starts_with("err NotAllowed"), "{url}: {outcome}");
    }
    assert_eq!(attack(&env, "{server}/"), "ok 200 5");
    assert!(
        proxy.seen().iter().all(|name| name == "music.example.com:80"),
        "{:?}",
        proxy.seen()
    );
    assert!(elsewhere.requests().is_empty());
}

/// Fixed hosts go to the proxy by https alone and by their names: no name
/// server here is asked.
#[test]
fn fixed_hosts_are_looked_up_by_the_proxy() {
    let env = Env::new();
    let proxy = TestProxy::start(Kind::Http, &[], None);
    go_through(&env, &proxy, "", "");
    env.install("net-attacker", &net_manifest(), NET, None);
    let outcome = attack(&env, "https://fixed.test/");
    assert!(
        outcome.starts_with("err Connection") && outcome.contains("could not reach fixed.test (HTTP 502)"),
        "{outcome}"
    );
    assert_eq!(proxy.seen(), ["fixed.test:443"]);
    assert_eq!(env.resolver.calls("fixed.test"), 0);
    assert!(attack(&env, "http://fixed.test/").starts_with("err NotAllowed"));
}

/// What a person reads when the proxy is the problem, and that its password
/// never reaches the server behind it.
#[test]
fn a_failing_proxy_is_named() {
    let env = Env::new();
    let music = TestServer::start(|_| Response::new(200, "music"));
    let proxy = TestProxy::start(
        Kind::Http,
        &[("music.example.com:80", address(&music))],
        Some(("ada", "secret-word")),
    );
    env.install(
        "net-attacker",
        &net_manifest(),
        NET,
        Some("http://music.example.com"),
    );
    go_through(&env, &proxy, "ada", "wrong");
    let outcome = attack(&env, "{server}/");
    assert!(
        outcome.contains("asks for a name and a password") && !outcome.contains("wrong"),
        "{outcome}"
    );
    go_through(&env, &proxy, "ada", "secret-word");
    assert_eq!(attack(&env, "{server}/"), "ok 200 5");
    assert!(
        music
            .requests()
            .iter()
            .all(|r| r.header("proxy-authorization").is_none()),
        "the server never sees it"
    );
    env.proxies.set_choice(ProxyChoice::Unusable);
    let outcome = attack(&env, "{server}/");
    assert!(
        outcome.contains("The proxy address in Jellyfesh's settings"),
        "{outcome}"
    );
    assert_eq!(music.requests().len(), 1, "nothing went out directly");
}

/// A VPN program with "fake IP" answers every name with an address of its
/// own (198.18.0.0/15 and the IPv6 ones). Fixed hosts must work there; an
/// address on the local network stays refused.
#[test]
fn addresses_a_vpn_program_makes_up_are_no_private_ones() {
    let env = Env::new();
    env.install("net-attacker", &net_manifest(), NET, None);
    for made_up in ["198.18.0.7", "198.19.3.4", "fc00::7", "fdfe:dcba:9876::7"] {
        env.resolver.answer("fake.test", &[&[made_up]]);
        // Nothing answers there on this machine: any other outcome than a
        // refusal by the host is right.
        let outcome = match recv(env.host.search(NET, "https://fake.test/", any(), page(5))) {
            Ok(page) => page.items[0].title.clone(),
            Err(error) => format!("the call ended: {error:?}"),
        };
        assert!(!outcome.contains("BlockedAddress"), "{made_up}: {outcome}");
    }
    for (address, says) in [
        ("192.168.1.1", "an address inside it"),
        ("0.0.0.0", "which is nowhere"),
    ] {
        env.resolver.answer("fixed.test", &[&[address]]);
        let outcome = attack(&env, "https://fixed.test/");
        assert!(
            outcome.starts_with("err BlockedAddress") && outcome.contains(says),
            "{address}: {outcome}"
        );
    }
}
