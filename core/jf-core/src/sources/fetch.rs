//! Downloading a source track's artwork, for theme colours and backdrops.
//!
//! The URL comes from the plugin through the host, which only passes URLs
//! on the plugin's network allowlist; the request carries the plugin's
//! headers for it (`image-ref.headers`) and no cookies. Redirects are
//! followed only within the same origin, so those headers never travel to
//! another host. Bodies are capped.

use std::time::Duration;

use jf_net::{Agents, explain};
use jf_plugin_host::ImageRef;

/// Largest picture downloaded.
const MAX_IMAGE: u64 = 16 * 1024 * 1024;
/// Redirect hops followed (same origin only).
const MAX_REDIRECTS: usize = 3;

/// Downloads a picture, or says why not.
pub(crate) fn image(image: &ImageRef) -> Result<Vec<u8>, String> {
    let mut url = url::Url::parse(&image.url).map_err(|e| format!("bad artwork URL: {e}"))?;
    for _ in 0..=MAX_REDIRECTS {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!(
                "artwork URLs must be http or https, not {}",
                url.scheme()
            ));
        }
        let headers: Vec<(&str, &str)> = image
            .headers
            .iter()
            .map(|h| (h.name.as_str(), h.value.as_str()))
            .collect();
        let mut response = get(&url, &headers).map_err(|e| format!("fetching artwork: {e}"))?;
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let next = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .and_then(|location| url.join(location).ok())
                .ok_or("the artwork server sent a bad redirect")?;
            // Only http(s) URLs are asked for their origin: for a `blob:` URL, `Url::origin`
            // parses the URL inside it, and url 2.5.8 and older did so without a limit
            // (RUSTSEC-2026-0592).
            if !matches!(next.scheme(), "http" | "https") {
                return Err(format!(
                    "the artwork server redirected to a {}: URL",
                    next.scheme()
                ));
            }
            if next.origin() != url.origin() {
                return Err("the artwork server redirected to another host".into());
            }
            url = next;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!("the artwork server answered {status}"));
        }
        return response
            .body_mut()
            .with_config()
            .limit(MAX_IMAGE)
            .read_to_vec()
            .map_err(|e| format!("reading artwork: {e}"));
    }
    Err("the artwork server redirected too often".into())
}

/// The core's HTTP client: the certificates the operating system trusts, the
/// proxy the address gets (`jf_net`), no redirects followed, statuses as
/// answers rather than errors, timeouts.
static AGENTS: Agents = Agents::new(|proxy| client(proxy, Some(Duration::from_secs(30))));
/// The same for downloads: a whole song over a slow connection takes as long
/// as it takes; only one that stands still is given up.
static LONG_AGENTS: Agents = Agents::new(|proxy| client(proxy, None));

fn client(proxy: Option<ureq::Proxy>, whole: Option<Duration>) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .proxy(proxy)
        .tls_config(jf_net::tls())
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent(concat!("jellyfesh/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(15)))
        .timeout_global(whole)
        .build();
    config.new_agent()
}

/// What a request got: the answer whatever its status, or in words why there
/// is none.
pub(crate) type Answer = Result<ureq::http::Response<ureq::Body>, String>;

/// `GET url` with `headers`, over the route the address has.
pub(crate) fn get(url: &url::Url, headers: &[(&str, &str)]) -> Answer {
    get_with(&AGENTS, url, headers)
}

/// [`get`] for a body that may take minutes to arrive.
pub(crate) fn get_long(url: &url::Url, headers: &[(&str, &str)]) -> Answer {
    get_with(&LONG_AGENTS, url, headers)
}

fn get_with(agents: &Agents, url: &url::Url, headers: &[(&str, &str)]) -> Answer {
    let (agent, route) = agents.for_url(url, jf_net::shared()).map_err(|e| e.to_string())?;
    let mut request = agent.get(url.as_str());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.call().map_err(|e| explain(&e, url, &route))
}

/// `POST url` with a JSON body, over the route the address has.
pub(crate) fn post_json(url: &url::Url, body: &[u8]) -> Answer {
    let (agent, route) = AGENTS.for_url(url, jf_net::shared()).map_err(|e| e.to_string())?;
    agent
        .post(url.as_str())
        .header("content-type", "application/json")
        .send(body)
        .map_err(|e| explain(&e, url, &route))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    /// Answers one request with `response`; gives the server's address.
    fn serve_once(response: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            reader.get_mut().write_all(response.as_bytes()).unwrap();
        });
        address
    }

    #[test]
    fn redirects_to_other_schemes_are_refused_before_asking_for_their_origin() {
        // A deeply nested `blob:` URL overflowed the stack in `Url::origin` with url 2.5.8
        // and older (RUSTSEC-2026-0592).
        let location = format!("{}https://art.example/", "blob:".repeat(10_000));
        let server = serve_once(format!(
            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ));
        let cover = ImageRef {
            url: format!("{server}/cover.jpg"),
            headers: Vec::new(),
            width: None,
            height: None,
        };
        assert_eq!(
            image(&cover).unwrap_err(),
            "the artwork server redirected to a blob: URL"
        );
    }
}
