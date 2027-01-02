//! Proxy addresses as people and systems write them, and the Proxy setting.

use std::fmt;

use ureq::{Proxy, ProxyProtocol};
use url::Url;

/// How an address is reached.
#[derive(Clone, PartialEq, Eq)]
pub enum Route {
    /// Without a proxy.
    Direct,
    /// Through this proxy, which gets the name and looks it up itself: what a
    /// name leads to here may be wrong, or nothing at all.
    Through(Proxy),
}

impl Route {
    /// The proxy, for a client's configuration.
    pub fn proxy(&self) -> Option<&Proxy> {
        match self {
            Route::Direct => None,
            Route::Through(proxy) => Some(proxy),
        }
    }
}

impl fmt::Debug for Route {
    /// Never the proxy's name and password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Route::Direct => f.write_str("Direct"),
            Route::Through(proxy) => write!(f, "Through({})", plain_address(proxy)),
        }
    }
}

/// `host:port` of a proxy, as messages name it: without its name and
/// password.
pub fn plain_address(proxy: &Proxy) -> String {
    format!("{}:{}", proxy.host(), proxy.port())
}

/// The Proxy setting.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum ProxyChoice {
    /// What the system says for each address ([`crate::SystemProxies`]).
    #[default]
    System,
    /// None at all.
    None,
    /// This one, for every address that is not on the local network.
    Custom(Proxy),
    /// The person entered an address that is none. Everything that would go
    /// through it fails with [`ProxyError::Address`] rather than going out
    /// directly behind their back.
    Unusable,
}

impl fmt::Debug for ProxyChoice {
    /// Never the proxy's name and password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProxyChoice::System => f.write_str("System"),
            ProxyChoice::None => f.write_str("None"),
            ProxyChoice::Custom(proxy) => write!(f, "Custom({})", plain_address(proxy)),
            ProxyChoice::Unusable => f.write_str("Unusable"),
        }
    }
}

/// Why an address has no route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProxyError {
    /// The address in the Proxy setting is none.
    #[error(
        "The proxy address in Jellyfesh's settings is not one. Enter an address such as http://127.0.0.1:7890, or choose System."
    )]
    Address,
}

/// Why a text is no proxy address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProxyAddressError {
    #[error("the address is empty")]
    Empty,
    #[error("a proxy address starts with http://, https:// or socks5://")]
    Scheme,
    #[error("the address has no server name")]
    Host,
}

/// Reads a proxy's address as people write it: `http://127.0.0.1:7890`,
/// `https://proxy.example.com:443`, `socks5://127.0.0.1:1080`, or without a
/// scheme (`127.0.0.1:7890`, an HTTP proxy). `name` and `password` sign in to
/// it; without them, those written in the address do
/// (`http://name:password@…`).
///
/// Characters of a Chinese or Japanese keyboard's full width count as the
/// ASCII ones they stand for.
pub fn parse_proxy(text: &str, name: &str, password: &str) -> Result<Proxy, ProxyAddressError> {
    let text = narrow(text);
    let text = text.trim();
    if text.is_empty() {
        return Err(ProxyAddressError::Empty);
    }
    let with_scheme = if text.contains("://") {
        text.to_owned()
    } else if authority(text).ends_with(':') {
        // `http:/127.0.0.1:7890` lacks a slash; it does not name a server called "http".
        return Err(ProxyAddressError::Scheme);
    } else {
        format!("http://{text}")
    };
    let (scheme, rest) = with_scheme.split_once("://").unwrap_or_default();
    let protocol = protocol(scheme).ok_or(ProxyAddressError::Scheme)?;
    // Read as an http address whatever the scheme, so that the host is checked
    // the same way (`url` takes anything as the host of schemes it does not know).
    let url = Url::parse(&format!("http://{rest}")).map_err(|_| ProxyAddressError::Host)?;
    let host = url
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or(ProxyAddressError::Host)?;
    let mut proxy = Proxy::builder(protocol)
        .host(host)
        // The name goes to the proxy, except for SOCKS4, which takes addresses only.
        .resolve_target(protocol == ProxyProtocol::Socks4);
    if let Some(port) = written_port(rest) {
        proxy = proxy.port(port);
    }
    let (name, password) = if name.is_empty() {
        (
            decoded(url.username()),
            decoded(url.password().unwrap_or_default()),
        )
    } else {
        (name.to_owned(), password.to_owned())
    };
    if !name.is_empty() {
        proxy = proxy.username(&name).password(&password);
    }
    proxy.build().map_err(|_| ProxyAddressError::Host)
}

/// `text` with its `%XX` read as bytes: `url` gives a name and password as an address has them.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |i: usize| bytes.get(i).and_then(|b| char::from(*b).to_digit(16));
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, ..) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What stands before the path: `name:password@host:port`.
fn authority(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// The port in `host:port/…`: `url` drops one that is http's own.
fn written_port(rest: &str) -> Option<u16> {
    let authority = authority(rest);
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let after = match host.rsplit_once(']') {
        Some((_, after)) => after,
        None => host,
    };
    after.rsplit_once(':')?.1.parse().ok()
}

fn protocol(scheme: &str) -> Option<ProxyProtocol> {
    match scheme.to_ascii_lowercase().as_str() {
        "http" => Some(ProxyProtocol::Http),
        "https" => Some(ProxyProtocol::Https),
        // The name always goes to the proxy, so socks5 is what others call socks5h.
        "socks" | "socks5" | "socks5h" => Some(ProxyProtocol::Socks5h),
        "socks4" => Some(ProxyProtocol::Socks4),
        "socks4a" => Some(ProxyProtocol::Socks4A),
        _ => None,
    }
}

/// `text` with the full-width forms of ASCII characters (`：`, `／`, `１`) and
/// the ideographic full stop and space as the ASCII ones: what a Chinese or
/// Japanese keyboard writes when nobody switched it.
pub(crate) fn narrow(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xff01 + 0x21).unwrap_or(c),
            '\u{3002}' | '\u{ff61}' => '.',
            '\u{3000}' => ' ',
            c => c,
        })
        .collect()
}

/// One answer of the system for an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    Direct,
    Through(Proxy),
}

/// Reads what a system answers, in order: addresses (`http://proxy:8080`,
/// `socks5://127.0.0.1:1080`, `direct://`) or a proxy script's words
/// (`PROXY proxy:8080; SOCKS5 127.0.0.1:1080; DIRECT`). What names no proxy
/// Jellyfesh can use is left out.
pub(crate) fn answers(texts: &[String]) -> Vec<Answer> {
    texts
        .iter()
        .flat_map(|text| text.split(';'))
        .filter_map(|text| answer(text.trim()))
        .collect()
}

fn answer(text: &str) -> Option<Answer> {
    if text.is_empty() {
        return None;
    }
    if text.eq_ignore_ascii_case("direct") || text.to_ascii_lowercase().starts_with("direct:") {
        return Some(Answer::Direct);
    }
    let address = match text.split_once(char::is_whitespace) {
        Some((word, rest)) => {
            let scheme = match word.to_ascii_uppercase().as_str() {
                "PROXY" | "HTTP" => "http",
                "HTTPS" => "https",
                "SOCKS" | "SOCKS5" => "socks5",
                "SOCKS4" => "socks4",
                _ => return None,
            };
            format!("{scheme}://{}", rest.trim())
        }
        None => text.to_owned(),
    };
    match parse_proxy(&address, "", "") {
        Ok(proxy) => Some(Answer::Through(proxy)),
        Err(error) => {
            tracing::debug!(%error, "the system named a proxy Jellyfesh cannot use");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (String, u16, ProxyProtocol) {
        let proxy = parse_proxy(text, "", "").unwrap_or_else(|e| panic!("{text}: {e}"));
        (proxy.host().to_owned(), proxy.port(), proxy.protocol())
    }

    #[test]
    fn reads_addresses_as_people_write_them() {
        for (text, host, port, protocol) in [
            ("http://127.0.0.1:7890", "127.0.0.1", 7890, ProxyProtocol::Http),
            (" 127.0.0.1:7890 ", "127.0.0.1", 7890, ProxyProtocol::Http),
            ("proxy.example.com", "proxy.example.com", 80, ProxyProtocol::Http),
            ("http://127.0.0.1:80/", "127.0.0.1", 80, ProxyProtocol::Http),
            (
                "https://Proxy.Example.com",
                "proxy.example.com",
                443,
                ProxyProtocol::Https,
            ),
            (
                "https://proxy.example.com:80",
                "proxy.example.com",
                80,
                ProxyProtocol::Https,
            ),
            (
                "socks5://127.0.0.1:1080",
                "127.0.0.1",
                1080,
                ProxyProtocol::Socks5h,
            ),
            ("SOCKS5://127.0.0.1", "127.0.0.1", 1080, ProxyProtocol::Socks5h),
            ("socks4a://10.0.0.1:9", "10.0.0.1", 9, ProxyProtocol::Socks4A),
            ("http://[::1]:7890", "[::1]", 7890, ProxyProtocol::Http),
            // A Chinese or Japanese keyboard's full width.
            (
                "ｈｔｔｐ：／／１２７。０．０．１：７８９０",
                "127.0.0.1",
                7890,
                ProxyProtocol::Http,
            ),
        ] {
            assert_eq!(read(text), (host.to_owned(), port, protocol), "{text}");
        }
        assert_eq!(parse_proxy("  ", "", ""), Err(ProxyAddressError::Empty));
        assert_eq!(
            parse_proxy("ftp://127.0.0.1:21", "", ""),
            Err(ProxyAddressError::Scheme)
        );
        for bad in ["http://", "http://:7890", "http://a b:1", "http://proxy:99999"] {
            assert_eq!(parse_proxy(bad, "", ""), Err(ProxyAddressError::Host), "{bad}");
        }
        // A slash too few, or a port that is not there yet.
        for bad in [
            "http:/127.0.0.1:7890",
            "socks5:/127.0.0.1:1080",
            "ftp:/wrong",
            "http:",
            "127.0.0.1:",
        ] {
            assert_eq!(parse_proxy(bad, "", ""), Err(ProxyAddressError::Scheme), "{bad}");
        }
        // Without any slash the rest is no port.
        assert!(parse_proxy("socks5:127.0.0.1:1080", "", "").is_err());
    }

    #[test]
    fn names_go_to_the_proxy_to_look_up() {
        assert!(
            !parse_proxy("socks5://127.0.0.1", "", "")
                .unwrap()
                .resolve_target()
        );
        assert!(!parse_proxy("http://127.0.0.1", "", "").unwrap().resolve_target());
        // SOCKS4 takes addresses only.
        assert!(
            parse_proxy("socks4://127.0.0.1", "", "")
                .unwrap()
                .resolve_target()
        );
    }

    #[test]
    fn a_name_and_password_sign_in_and_are_never_shown() {
        let given = parse_proxy("http://proxy.example.com:8080", "ada", "p@ss w:rd+ü").unwrap();
        assert_eq!(
            (given.username(), given.password()),
            (Some("ada"), Some("p@ss w:rd+ü"))
        );
        let written = parse_proxy("http://ada:p%40ss+1&ü%@proxy.example.com:8080", "", "").unwrap();
        assert_eq!(
            (written.username(), written.password()),
            (Some("ada"), Some("p@ss+1&ü%"))
        );
        // The setting's own name wins over one in the address.
        let both = parse_proxy("http://old:secret@proxy.example.com:8080", "new", "word").unwrap();
        assert_eq!((both.username(), both.password()), (Some("new"), Some("word")));
        let none = parse_proxy("http://proxy.example.com:8080", "", "left over").unwrap();
        assert_eq!((none.username(), none.password()), (None, None));
        for shown in [
            format!("{:?}", Route::Through(given.clone())),
            format!("{:?}", ProxyChoice::Custom(given.clone())),
            plain_address(&given),
        ] {
            assert!(!shown.contains("ada") && !shown.contains("p@ss"), "{shown}");
            assert!(shown.contains("proxy.example.com:8080"), "{shown}");
        }
    }

    #[test]
    fn reads_what_systems_and_proxy_scripts_answer() {
        let read = |texts: &[&str]| -> Vec<String> {
            answers(&texts.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>())
                .into_iter()
                .map(|a| match a {
                    Answer::Direct => "direct".to_owned(),
                    Answer::Through(p) => format!("{} {}", p.protocol(), plain_address(&p)),
                })
                .collect()
        };
        assert_eq!(
            read(&["http://127.0.0.1:7890", "direct://"]),
            ["HTTP 127.0.0.1:7890", "direct"]
        );
        assert_eq!(
            read(&["PROXY proxy.corp:8080; SOCKS5 127.0.0.1:1080;SOCKS 10.0.0.1:1080 ; DIRECT"]),
            [
                "HTTP proxy.corp:8080",
                "SOCKS5h 127.0.0.1:1080",
                "SOCKS5h 10.0.0.1:1080",
                "direct"
            ]
        );
        assert_eq!(
            read(&["HTTPS secure.corp:443", "socks://127.0.0.1:1080"]),
            ["HTTPS secure.corp:443", "SOCKS5h 127.0.0.1:1080"]
        );
        assert_eq!(
            read(&["", "QUIC proxy:1", "ftp://proxy:21", "DIRECT"]),
            ["direct"]
        );
    }
}
