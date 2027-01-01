//! HTTP clients that take the route each address has.

use std::fmt;

use parking_lot::Mutex;
use ureq::http::{Response, StatusCode, header};
use ureq::{Agent, Body, Proxy};
use url::Url;

use crate::explain::explain;
use crate::proxy::{ProxyError, Route};
use crate::system::Proxies;

/// Redirect hops [`get`] follows.
pub const MAX_REDIRECTS: usize = 10;
/// Clients kept: the direct one and those of the proxies last used.
const MAX_AGENTS: usize = 4;

/// One HTTP client of the app, made anew for each proxy it goes through: a client keeps its
/// connections and its TLS set-up, so the requests over one route share them.
pub struct Agents<F = fn(Option<Proxy>) -> Agent> {
    make: F,
    made: Mutex<Vec<(Option<Proxy>, Agent)>>,
}

impl<F> fmt::Debug for Agents<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Agents")
            .field("made", &self.made.lock().len())
            .finish_non_exhaustive()
    }
}

impl<F: Fn(Option<Proxy>) -> Agent> Agents<F> {
    /// Clients made by `make`, which gets the proxy to configure (`ConfigBuilder::proxy`, also
    /// when it is none: ureq's own default is the environment's).
    pub const fn new(make: F) -> Agents<F> {
        Agents {
            make,
            made: Mutex::new(Vec::new()),
        }
    }

    /// The client for `route`.
    pub fn through(&self, route: &Route) -> Agent {
        let mut made = self.made.lock();
        if let Some(at) = made.iter().position(|(proxy, _)| proxy.as_ref() == route.proxy()) {
            // The one used last is at the end.
            let entry = made.remove(at);
            let agent = entry.1.clone();
            made.push(entry);
            return agent;
        }
        let agent = (self.make)(route.proxy().cloned());
        if made.len() >= MAX_AGENTS {
            made.remove(0);
        }
        made.push((route.proxy().cloned(), agent.clone()));
        agent
    }

    /// The client for the route `url` has.
    pub fn for_url(&self, url: &Url, proxies: &Proxies) -> Result<(Agent, Route), ProxyError> {
        let route = proxies.route(url)?;
        Ok((self.through(&route), route))
    }
}

/// Why [`get`] has no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GetError {
    /// The address is none a client can ask, or it redirected to one.
    #[error("{0}")]
    Address(String),
    /// The connection failed; the text says why, in words.
    #[error("{0}")]
    Connection(String),
}

/// `GET url` with `headers`, following up to [`MAX_REDIRECTS`] redirects, each over the route its
/// own address has. `Authorization` and `Cookie` stay with the origin they were given for. The
/// clients of `agents` must not follow redirects themselves (`max_redirects(0)`); any other status
/// is an answer.
pub fn get<F: Fn(Option<Proxy>) -> Agent>(
    agents: &Agents<F>,
    proxies: &Proxies,
    url: &str,
    headers: &[(&str, &str)],
) -> Result<Response<Body>, GetError> {
    let mut url = Url::parse(url).map_err(|e| GetError::Address(format!("bad URL: {e}")))?;
    let first = url.clone();
    for _ in 0..=MAX_REDIRECTS {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(GetError::Address(format!(
                "a redirect to a {}: address",
                url.scheme()
            )));
        }
        let (agent, route) = agents
            .for_url(&url, proxies)
            .map_err(|e| GetError::Connection(e.to_string()))?;
        let mut request = agent.get(url.as_str());
        for (name, value) in headers {
            let secret = [header::AUTHORIZATION, header::COOKIE]
                .iter()
                .any(|h| name.eq_ignore_ascii_case(h.as_str()));
            if !secret || url.origin() == first.origin() {
                request = request.header(*name, *value);
            }
        }
        let response = request.call().map_err(|e| match e {
            ureq::Error::BadUri(message) => GetError::Address(format!("bad URL: {message}")),
            other => GetError::Connection(explain(&other, &url, &route)),
        })?;
        let redirect = matches!(
            response.status(),
            StatusCode::MOVED_PERMANENTLY
                | StatusCode::FOUND
                | StatusCode::SEE_OTHER
                | StatusCode::TEMPORARY_REDIRECT
                | StatusCode::PERMANENT_REDIRECT
        );
        let next = response
            .headers()
            .get(header::LOCATION)
            .filter(|_| redirect)
            .and_then(|v| v.to_str().ok())
            .map(|location| url.join(location));
        match next {
            Some(Ok(next)) => url = next,
            Some(Err(e)) => return Err(GetError::Address(format!("a bad redirect: {e}"))),
            None => return Ok(response),
        }
    }
    Err(GetError::Address("too many redirects".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::parse_proxy;

    #[test]
    fn a_client_is_made_once_for_each_route() {
        let made = Mutex::new(Vec::new());
        let agents = Agents::new(|proxy: Option<Proxy>| {
            made.lock().push(proxy.as_ref().map(|p| p.port()));
            Agent::config_builder().proxy(proxy).build().new_agent()
        });
        let through = |port: u16| Route::Through(parse_proxy(&format!("127.0.0.1:{port}"), "", "").unwrap());
        agents.through(&Route::Direct);
        agents.through(&through(1));
        agents.through(&Route::Direct);
        agents.through(&through(1));
        assert_eq!(*made.lock(), [None, Some(1)]);
        // Another name for the same proxy is another client: connections are signed in.
        agents.through(&Route::Through(
            parse_proxy("127.0.0.1:1", "ada", "word").unwrap(),
        ));
        assert_eq!(made.lock().len(), 3);
        // Only a few are kept, those used last.
        for port in 2..5 {
            agents.through(&through(port));
        }
        assert_eq!(agents.made.lock().len(), MAX_AGENTS);
        agents.through(&through(4));
        assert_eq!(made.lock().len(), 6);
    }
}
