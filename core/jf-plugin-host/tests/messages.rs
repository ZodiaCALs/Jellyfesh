//! What a plugin and the host tell people, in their language (plugin API 1.8).

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use common::*;
use jf_net::address::refused;
use jf_net::{Route, explain, parse_proxy};
use jf_plugin_host::{AuthFlow, AuthKind, AuthStep, FieldValue};
use rustls::CertificateError;

/// The echo plugin as API 1.8 ships it: its messages in Chinese beside it.
fn env() -> Env {
    let env = Env::new();
    let manifest = echo_manifest().replace("api_version = \"1.0\"", "api_version = \"1.8\"");
    let hans = r#"{
        "properties.server_url.title": "服务器",
        "messages.Scan with the test app": "请用测试应用扫描",
        "messages.Confirm on your phone": "请在手机上确认",
        "messages.User name": "用户名",
        "messages.Password": "密码",
        "messages.Needs {plan} here": "此处需要 {plan}",
        "messages.The login was cancelled. You can close this window.": "<b>请输入密码</b>"
    }"#;
    env.install_with("echo", &manifest, ECHO, SCHEMA, &[("l10n/zh-Hans.json", hans)]);
    let server = serde_json::json!({ "server_url": "http://127.0.0.1:9" });
    env.host.set_settings(ECHO, &server.to_string()).unwrap();
    env
}

fn next(flow: &AuthFlow) -> AuthStep {
    flow.steps()
        .recv_timeout(Duration::from_secs(10))
        .expect("a step")
}

fn hint(step: AuthStep) -> String {
    match step {
        AuthStep::ShowQr { hint, .. } => hint.unwrap(),
        AuthStep::Waiting { message } | AuthStep::Failed { message } => message,
        other => panic!("no words in {other:?}"),
    }
}

fn labels(step: &AuthStep) -> Vec<String> {
    match step {
        AuthStep::AskFields { fields } => fields.iter().map(|f| f.label.clone()).collect(),
        other => panic!("expected a form, got {other:?}"),
    }
}

fn answer(name: &str, value: &str) -> Vec<FieldValue> {
    vec![FieldValue {
        name: name.into(),
        value: value.into(),
    }]
}

#[test]
fn a_sign_in_speaks_the_persons_language() {
    let env = env();
    // English until the app says which language it is.
    let flow = env.host.begin_auth(ECHO, AuthKind::Qr).unwrap();
    assert_eq!(hint(next(&flow)), "Scan with the test app");
    drop(flow);

    env.host.set_language("zh-CN");
    let flow = env.host.begin_auth(ECHO, AuthKind::Qr).unwrap();
    assert_eq!(hint(next(&flow)), "请用测试应用扫描");
    assert_eq!(hint(next(&flow)), "请在手机上确认");
    // The account's name is not a message.
    assert_eq!(
        next(&flow),
        AuthStep::Done {
            account: "QR User".into()
        }
    );

    // A form, and what the host says of it with the plugin's own label.
    let flow = env.host.begin_auth(ECHO, AuthKind::PasswordExchange).unwrap();
    assert_eq!(labels(&next(&flow)), ["用户名", "密码"]);
    flow.submit(answer("username", "ada"));
    assert_eq!(hint(next(&flow)), "请填写密码。");

    // The host's words alone; what the plugin has not translated stays English.
    let flow = env.host.begin_auth(ECHO, AuthKind::CookieImport).unwrap();
    assert_eq!(labels(&next(&flow)), ["Cookie header from your browser"]);
    flow.submit(answer("cookie", "other=1"));
    assert!(hint(next(&flow)).starts_with("粘贴的内容中没有名为 session 的 Cookie"));

    // A language the plugin does not have: the host's words are there still, and a label many
    // sign-ins have is one of them.
    env.host.set_language("ja");
    let flow = env.host.begin_auth(ECHO, AuthKind::PasswordExchange).unwrap();
    assert_eq!(labels(&next(&flow)), ["User name", "パスワード"]);
    flow.submit(answer("username", "ada"));
    assert_eq!(hint(next(&flow)), "パスワードを入力してください。");
}

#[test]
fn the_page_the_browser_ends_on_does_too() {
    let env = env();
    for (language, page, failed) in [
        (
            "zh-Hant",
            "登入已取消。可以關閉此視窗。",
            "服務拒絕了登入：access_denied",
        ),
        // The plugin has words of its own for it in this one, which the browser never shows.
        (
            "zh-Hans",
            "登录已取消。可以关闭此窗口。",
            "服务拒绝了登录：access_denied",
        ),
    ] {
        env.host.set_language(language);
        let flow = env.host.begin_auth(ECHO, AuthKind::Oauth).unwrap();
        let AuthStep::OpenUrl { url } = next(&flow) else {
            panic!("expected a page to open");
        };
        let shown = cancel_in_the_browser(&url);
        assert!(shown.contains(page) && !shown.contains("<b>"), "{shown}");
        // The service's own word for it stays.
        assert_eq!(hint(next(&flow)), failed);
    }
}

/// The browser comes back from the sign-in page `url` without one; the page it then shows.
fn cancel_in_the_browser(url: &str) -> String {
    let query = |name: &str| {
        let url = url::Url::parse(url).unwrap();
        let mut pairs = url.query_pairs();
        pairs.find(|(n, _)| n == name).unwrap().1.into_owned()
    };
    let back = url::Url::parse(&query("redirect_uri")).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", back.port().unwrap())).unwrap();
    write!(
        stream,
        "GET /callback?error=access_denied&state={} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        query("state")
    )
    .unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    page
}

#[test]
fn why_a_song_does_not_play_and_errors_do_as_well() {
    let env = env();
    let refused = || {
        let page = recv(env.host.search(ECHO, "do:refused", any(), page(1))).unwrap();
        let why = page.items[0].unplayable.clone().unwrap();
        why.message.unwrap()
    };
    assert_eq!(refused(), "Needs the Test plan here");
    env.host.set_language("zh-Hans");
    assert_eq!(refused(), "此处需要 the Test plan");

    // An error stays English in the host's hands, and is said when it is shown.
    let error = recv(env.host.search(ECHO, "do:cookies", any(), page(1))).unwrap_err();
    let text = error.to_string();
    assert!(text.starts_with("network error: "), "{text}");
    let said = env.host.say(ECHO, &text);
    assert!(
        said.starts_with("网络错误：") && said.contains("拒绝了连接"),
        "{said}"
    );
    // A plugin that is gone, and a text nobody knows.
    assert_eq!(env.host.say("org.example.gone", "not found"), "未找到");
    assert_eq!(env.host.say(ECHO, "It rains."), "It rains.");
}

/// Each reason the network gives (`jf_net`) is among the host's own words, in every language.
#[test]
fn what_the_network_refuses_for_is_said_in_every_language() {
    use std::io::{Error as IoError, ErrorKind};
    use ureq::Error;

    let url = url::Url::parse("https://music.example.com/search?q=secret").unwrap();
    let through = Route::Through(parse_proxy("127.0.0.1:7890", "", "").unwrap());
    let certificate = |why| Error::Rustls(rustls::Error::InvalidCertificate(why));
    let io = |kind: ErrorKind| Error::Io(kind.into());
    let mut said: Vec<String> = [
        Error::HostNotFound,
        Error::Timeout(ureq::Timeout::Connect),
        io(ErrorKind::ConnectionRefused),
        io(ErrorKind::NetworkUnreachable),
        io(ErrorKind::ConnectionReset),
        certificate(CertificateError::Expired),
        certificate(CertificateError::NotValidForName),
        certificate(CertificateError::UnknownIssuer),
        Error::Rustls(rustls::Error::InvalidMessage(
            rustls::InvalidMessage::InvalidContentType,
        )),
        Error::Rustls(rustls::Error::DecryptError),
    ]
    .iter()
    .map(|error| explain(error, &url, &Route::Direct))
    .collect();
    for error in [
        Error::HostNotFound,
        Error::Timeout(ureq::Timeout::Connect),
        io(ErrorKind::ConnectionRefused),
        io(ErrorKind::PermissionDenied),
        Error::Io(IoError::other("host unreachable")),
        Error::ConnectProxyFailed("proxy server responded 403/403".into()),
        Error::ConnectProxyFailed("proxy server responded 502/502".into()),
        Error::ConnectProxyFailed("proxy server did not respond".into()),
    ] {
        said.push(explain(&error, &url, &through));
    }
    said.push(jf_net::ProxyError::Address.to_string());
    for address in ["192.168.1.1", "0.0.0.0"] {
        said.push(refused("music.example.com", address.parse().unwrap(), false).unwrap());
    }
    let env = Env::new();
    for language in ["ja", "zh-Hans", "zh-Hant"] {
        env.host.set_language(language);
        for text in &said {
            assert_ne!(&env.host.say("org.example.none", text), text, "{language}");
        }
    }
}
