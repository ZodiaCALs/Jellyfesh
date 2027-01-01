//! Why a connection failed, in words a person can act on.

use std::io;

use rustls::{CertificateError, InvalidMessage};
use ureq::Error;
use url::Url;

use crate::proxy::{Route, plain_address};

/// Why asking `url` over `route` failed, as a sentence without its full stop. A sign-in sheet puts
/// it after "Cannot reach …: ".
///
/// A proxy that fails is named, because everything looks broken when only it is. A certificate
/// nobody trusts has three usual reasons, and none of them is the service's: a clock that is
/// wrong, a network that reads what goes through it, or a server with a certificate of its own.
pub fn explain(error: &Error, url: &Url, route: &Route) -> String {
    let host = url.host_str().unwrap_or("the address");
    if let Route::Through(proxy) = route {
        let proxy = plain_address(proxy);
        match error {
            Error::ConnectProxyFailed(reason) => return proxy_answer(&proxy, host, reason),
            Error::HostNotFound => return format!("the proxy {proxy} cannot be found"),
            Error::Io(e) => match e.kind() {
                // Told by the proxy itself, so it is the proxy that is not there.
                io::ErrorKind::ConnectionRefused
                | io::ErrorKind::HostUnreachable
                | io::ErrorKind::NetworkUnreachable
                | io::ErrorKind::AddrNotAvailable => {
                    return format!("the proxy {proxy} does not answer; check that it runs");
                }
                // A SOCKS proxy's answers.
                io::ErrorKind::PermissionDenied => return wants_name(&proxy),
                _ if e.to_string() == "no acceptable auth methods" => return wants_name(&proxy),
                io::ErrorKind::Other => return format!("the proxy {proxy} could not reach {host}: {e}"),
                _ => {}
            },
            Error::Timeout(_) => return format!("{host} did not answer in time through the proxy {proxy}"),
            _ => {}
        }
    }
    match error {
        Error::Timeout(_) => format!("{host} did not answer in time"),
        Error::HostNotFound => not_found(host),
        Error::Io(e) => io_reason(host, e),
        Error::Rustls(e) => tls_reason(host, e),
        other => other.to_string(),
    }
}

/// Whether `text` is one of [`explain`]'s that names something the person can change (a proxy, a
/// network, a certificate, the clock), as it came back through a plugin: worth showing where
/// "Check your connection" would send them the wrong way. A connection that is cut off counts:
/// that is how many networks and countries block a service.
pub fn helps(text: &str) -> bool {
    [
        "the proxy ",
        "The proxy address ",
        "this network ",
        "the connection to ",
        "the certificate ",
        "this device does not trust ",
    ]
    .iter()
    .any(|start| text.starts_with(start))
}

/// What an HTTP proxy answered instead of a connection; ureq says `proxy server responded
/// 407/407`.
fn proxy_answer(proxy: &str, host: &str, reason: &str) -> String {
    let status: Option<u16> = reason
        .rsplit_once(' ')
        .and_then(|(_, last)| last.split('/').next())
        .and_then(|status| status.parse().ok());
    match status {
        Some(407) => wants_name(proxy),
        Some(status @ (401 | 403)) => format!("the proxy {proxy} does not allow {host} (HTTP {status})"),
        Some(status) => format!("the proxy {proxy} could not reach {host} (HTTP {status})"),
        None => format!("the proxy {proxy} did not answer as a proxy does"),
    }
}

fn wants_name(proxy: &str) -> String {
    format!("the proxy {proxy} asks for a name and a password, or did not accept them")
}

fn not_found(host: &str) -> String {
    format!("the name {host} cannot be found")
}

fn io_reason(host: &str, error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::ConnectionRefused => format!("{host} refused the connection"),
        io::ErrorKind::HostUnreachable | io::ErrorKind::NetworkUnreachable => {
            format!("this network has no way to {host}")
        }
        io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted
        | io::ErrorKind::BrokenPipe
        | io::ErrorKind::UnexpectedEof => {
            format!("the connection to {host} was cut off; the network may be blocking it")
        }
        io::ErrorKind::TimedOut => format!("{host} did not answer in time"),
        // rustls' refusals travel through `complete_io` as one of its own.
        io::ErrorKind::InvalidData => match error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        {
            Some(why) => tls_reason(host, why),
            None => error.to_string(),
        },
        _ => error.to_string(),
    }
}

fn tls_reason(host: &str, error: &rustls::Error) -> String {
    match error {
        rustls::Error::InvalidCertificate(why) => certificate(host, why),
        // What came back is no TLS at all: a small server's port for http, most often.
        rustls::Error::InvalidMessage(InvalidMessage::InvalidContentType) => {
            format!("{host} answers without encryption, so https does not work there")
        }
        other => format!("no secure connection to {host}: {other}"),
    }
}

fn certificate(host: &str, why: &CertificateError) -> String {
    match why {
        CertificateError::Expired
        | CertificateError::ExpiredContext { .. }
        | CertificateError::NotValidYet
        | CertificateError::NotValidYetContext { .. } => {
            format!("the certificate of {host} is not valid today; check this device's date and time")
        }
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
            format!("the certificate it got is not {host}'s; the network may be sending it somewhere else")
        }
        _ => format!(
            "this device does not trust the certificate of {host}; a company, a school or a security program \
             may be reading the connection, or the server has a certificate of its own"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::parse_proxy;

    fn url() -> Url {
        Url::parse("https://music.163.com/weapi?csrf_token=secret").unwrap()
    }

    fn through() -> Route {
        Route::Through(parse_proxy("http://127.0.0.1:7890", "ada", "word").unwrap())
    }

    fn io_error(kind: io::ErrorKind) -> Error {
        Error::Io(kind.into())
    }

    #[test]
    fn a_failed_proxy_is_named() {
        for (error, says) in [
            (
                io_error(io::ErrorKind::ConnectionRefused),
                "the proxy 127.0.0.1:7890 does not answer; check that it runs",
            ),
            (
                Error::ConnectProxyFailed("proxy server responded 407/407".into()),
                "the proxy 127.0.0.1:7890 asks for a name and a password, or did not accept them",
            ),
            (
                Error::ConnectProxyFailed("proxy server responded 403/403".into()),
                "the proxy 127.0.0.1:7890 does not allow music.163.com (HTTP 403)",
            ),
            (
                Error::ConnectProxyFailed("proxy server responded 502/502".into()),
                "the proxy 127.0.0.1:7890 could not reach music.163.com (HTTP 502)",
            ),
            (
                Error::ConnectProxyFailed("proxy server did not respond".into()),
                "the proxy 127.0.0.1:7890 did not answer as a proxy does",
            ),
            (
                Error::Io(io::Error::other("host unreachable")),
                "the proxy 127.0.0.1:7890 could not reach music.163.com: host unreachable",
            ),
            (
                Error::Io(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "password authentication failed",
                )),
                "the proxy 127.0.0.1:7890 asks for a name and a password, or did not accept them",
            ),
            (
                Error::Timeout(ureq::Timeout::Connect),
                "music.163.com did not answer in time through the proxy 127.0.0.1:7890",
            ),
        ] {
            assert_eq!(explain(&error, &url(), &through()), says);
        }
    }

    #[test]
    fn a_failure_says_what_helps() {
        let direct = |error: Error| explain(&error, &url(), &Route::Direct);
        assert_eq!(
            direct(Error::HostNotFound),
            "the name music.163.com cannot be found"
        );
        assert_eq!(
            direct(io_error(io::ErrorKind::ConnectionReset)),
            "the connection to music.163.com was cut off; the network may be blocking it"
        );
        let certificate =
            |why: CertificateError| direct(Error::Rustls(rustls::Error::InvalidCertificate(why)));
        assert!(certificate(CertificateError::NotValidYet).ends_with("check this device's date and time"));
        assert!(certificate(CertificateError::UnknownIssuer).contains("a company, a school"));
        // As it comes out of the handshake.
        let wrapped = io::Error::new(
            io::ErrorKind::InvalidData,
            rustls::Error::InvalidCertificate(CertificateError::Expired),
        );
        assert!(direct(Error::Io(wrapped)).ends_with("date and time"));
        // Through a proxy too: the proxy answered, the certificate is the problem.
        assert!(
            explain(
                &Error::Rustls(rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer)),
                &url(),
                &through()
            )
            .starts_with("this device does not trust the certificate of music.163.com")
        );
    }

    #[test]
    fn what_a_person_can_change_is_told_from_the_rest() {
        let certificate = |why| Error::Rustls(rustls::Error::InvalidCertificate(why));
        for error in [
            certificate(CertificateError::Expired),
            certificate(CertificateError::NotValidForName),
            certificate(CertificateError::UnknownIssuer),
            io_error(io::ErrorKind::NetworkUnreachable),
            io_error(io::ErrorKind::ConnectionReset),
        ] {
            assert!(helps(&explain(&error, &url(), &Route::Direct)), "{error}");
        }
        for error in [
            io_error(io::ErrorKind::ConnectionRefused),
            Error::ConnectProxyFailed("proxy server responded 407/407".into()),
        ] {
            assert!(helps(&explain(&error, &url(), &through())), "{error}");
        }
        assert!(helps(&crate::ProxyError::Address.to_string()));
        for other in [Error::HostNotFound, Error::Timeout(ureq::Timeout::Global)] {
            assert!(!helps(&explain(&other, &url(), &Route::Direct)), "{other}");
        }
    }

    #[test]
    fn nothing_secret_is_said() {
        for error in [
            Error::HostNotFound,
            io_error(io::ErrorKind::ConnectionRefused),
            Error::ConnectProxyFailed("proxy server responded 407/407".into()),
        ] {
            for route in [Route::Direct, through()] {
                let text = explain(&error, &url(), &route);
                assert!(!text.contains("secret") && !text.contains("ada"), "{text}");
            }
        }
    }
}
