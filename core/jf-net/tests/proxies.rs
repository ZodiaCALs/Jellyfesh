//! Requests through real proxies on this device: which one an address gets, what the proxy is
//! told, and what a person reads when it fails.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};

use jf_net::testing::{Kind, TestProxy};
use jf_net::{Agents, Proxies, ProxyChoice, SystemProxies, get, parse_proxy};

fn agents() -> Agents {
    Agents::new(|proxy| {
        ureq::Agent::with_parts(
            ureq::Agent::config_builder()
                .proxy(proxy)
                .tls_config(jf_net::tls())
                .http_status_as_error(false)
                .max_redirects(0)
                .timeout_global(Some(std::time::Duration::from_secs(10)))
                .build(),
            jf_net::connector(),
            ureq::unversioned::resolver::DefaultResolver::default(),
        )
    })
}

/// A web server that gives each request's first line and headers to `answer`, and what came in.
fn server(answer: fn(&str) -> String) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let requests = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if stream.read_exact(&mut byte).is_err() {
                    break;
                }
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let response = answer(&head);
            requests.lock().unwrap().push(head);
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (address, seen)
}

fn ok(_: &str) -> String {
    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nmusic".into()
}

fn custom(proxy: &TestProxy, name: &str, password: &str) -> Proxies {
    let proxies = Proxies::new();
    proxies.set_choice(ProxyChoice::Custom(
        parse_proxy(&proxy.url(), name, password).unwrap(),
    ));
    proxies
}

fn body(proxies: &Proxies, url: &str) -> Result<String, String> {
    get(&agents(), proxies, url, &[])
        .map_err(|e| e.to_string())
        .map(|mut r| r.body_mut().read_to_string().unwrap())
}

/// A server of one's own that has no https, asked with it: it answers, in the open.
#[test]
fn a_server_without_https_is_told() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut hello = [0u8; 512];
            let _ = stream.read(&mut hello);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        }
    });
    assert_eq!(
        body(&Proxies::new(), &format!("https://{address}/")),
        Err("127.0.0.1 answers without encryption, so https does not work there".into())
    );
}

#[test]
fn a_name_goes_to_the_proxy_as_it_is() {
    let (music, _) = server(ok);
    for kind in [Kind::Http, Kind::Socks5] {
        // A name no server here knows: only the proxy can lead to it.
        let proxy = TestProxy::start(kind, &[("music.example.com:4533", music)], None);
        let proxies = custom(&proxy, "", "");
        assert_eq!(
            body(&proxies, "http://music.example.com:4533/rest/ping"),
            Ok("music".into()),
            "{kind:?}"
        );
        assert_eq!(proxy.seen(), ["music.example.com:4533"], "{kind:?}");
    }
}

#[test]
fn a_server_at_home_is_reached_without_the_proxy() {
    let (music, _) = server(ok);
    let proxy = TestProxy::start(Kind::Http, &[], None);
    let proxies = custom(&proxy, "", "");
    assert_eq!(body(&proxies, &format!("http://{music}/")), Ok("music".into()));
    assert!(proxy.seen().is_empty());
}

#[test]
fn a_name_and_password_sign_in_to_the_proxy() {
    let (music, requests) = server(ok);
    for kind in [Kind::Http, Kind::Socks5] {
        let proxy = TestProxy::start(
            kind,
            &[("music.example.com:80", music)],
            Some(("ada", "pass word+ü")),
        );
        assert_eq!(
            body(&custom(&proxy, "ada", "pass word+ü"), "http://music.example.com/"),
            Ok("music".into()),
            "{kind:?}"
        );
        for (name, password) in [("", ""), ("ada", "wrong")] {
            let error = body(&custom(&proxy, name, password), "http://music.example.com/").unwrap_err();
            assert!(
                error.ends_with("asks for a name and a password, or did not accept them")
                    && error.contains(&proxy.url()[proxy.url().find("127").unwrap()..]),
                "{kind:?}: {error}"
            );
        }
    }
    let heard = requests.lock().unwrap().join("\n").to_ascii_lowercase();
    assert!(
        !heard.contains("proxy-authorization"),
        "only the proxy hears it: {heard}"
    );
}

#[test]
fn a_proxy_that_fails_is_named() {
    let gone = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = gone.local_addr().unwrap();
    drop(gone);
    let proxies = Proxies::new();
    proxies.set_choice(ProxyChoice::Custom(
        parse_proxy(&address.to_string(), "", "").unwrap(),
    ));
    assert_eq!(
        body(&proxies, "https://music.163.com/"),
        Err(format!("the proxy {address} does not answer; check that it runs"))
    );
    for (kind, says) in [
        (Kind::Http, "could not reach music.example.com (HTTP 502)"),
        (
            Kind::Socks5,
            "could not reach music.example.com: host unreachable",
        ),
    ] {
        let proxy = TestProxy::start(kind, &[], None);
        let error = body(&custom(&proxy, "", ""), "http://music.example.com/").unwrap_err();
        assert!(error.ends_with(says), "{kind:?}: {error}");
    }
}

#[test]
fn an_address_that_is_none_stops_the_request() {
    let (music, requests) = server(ok);
    let proxies = Proxies::new();
    proxies.set_choice(ProxyChoice::Unusable);
    let error = body(&proxies, "http://music.example.com/").unwrap_err();
    assert!(
        error.contains("The proxy address in Jellyfesh's settings"),
        "{error}"
    );
    assert_eq!(body(&proxies, &format!("http://{music}/")), Ok("music".into()));
    assert_eq!(requests.lock().unwrap().len(), 1, "only the one at home");
}

/// A script that sends one host through the proxy and the other directly.
struct Script(String);

impl SystemProxies for Script {
    fn proxies_for(&self, url: &str) -> Vec<String> {
        vec![if url.contains("music.example.com") {
            self.0.clone()
        } else {
            "direct://".into()
        }]
    }
}

#[test]
fn each_redirect_takes_its_own_route_and_secrets_stay_home() {
    // The music server sends on to a server at home, which a proxy never sees.
    static HOME: Mutex<Option<SocketAddr>> = Mutex::new(None);
    let (home, at_home) = server(ok);
    *HOME.lock().unwrap() = Some(home);
    let (music, at_music) = server(|head| {
        if head.starts_with("GET /first") {
            return "HTTP/1.1 302 Found\r\nLocation: /second\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .into();
        }
        let home = HOME.lock().unwrap().unwrap();
        format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{home}/song\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    });
    let proxy = TestProxy::start(Kind::Http, &[("music.example.com:80", music)], None);
    let proxies = Proxies::new();
    proxies.set_system(Some(Arc::new(Script(proxy.url()))));
    let headers = [("Authorization", "Bearer token"), ("X-Client", "Jellyfesh")];
    let mut response = get(&agents(), &proxies, "http://music.example.com/first", &headers).unwrap();
    assert_eq!(response.body_mut().read_to_string().unwrap(), "music");
    assert!(proxy.seen().iter().all(|name| name == "music.example.com:80"));
    let at_music = at_music.lock().unwrap();
    assert_eq!(at_music.len(), 2);
    assert!(
        at_music
            .iter()
            .all(|head| head.to_ascii_lowercase().contains("authorization: bearer token")),
        "the same origin keeps them"
    );
    let at_home = at_home.lock().unwrap().join("").to_ascii_lowercase();
    assert!(at_home.starts_with("get /song") && at_home.contains("x-client: jellyfesh"));
    assert!(!at_home.contains("bearer"), "{at_home}");
}

#[test]
fn redirects_end() {
    let (music, requests) = server(|_| {
        "HTTP/1.1 302 Found\r\nLocation: /again\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
    });
    let proxies = Proxies::new();
    assert_eq!(
        body(&proxies, &format!("http://{music}/")),
        Err("too many redirects".into())
    );
    assert_eq!(requests.lock().unwrap().len(), jf_net::MAX_REDIRECTS + 1);
    let (elsewhere, _) = server(|_| {
        "HTTP/1.1 302 Found\r\nLocation: file:///etc/passwd\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            .into()
    });
    assert_eq!(
        body(&proxies, &format!("http://{elsewhere}/")),
        Err("a redirect to a file: address".into())
    );
}
