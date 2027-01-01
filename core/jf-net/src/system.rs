//! Which route an address gets.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use ureq::Proxy;
use url::{Host, Url};

use crate::address::{AddressClass, Resolve, SystemResolver, classify, lookup};
use crate::proxy::{Answer, ProxyChoice, ProxyError, Route, answers, plain_address};

/// How long an answer of the system, or about a name, is good for: a person who turns their
/// proxy on or off does not wait longer for Jellyfesh to notice.
const KEPT: Duration = Duration::from_secs(30);
/// How long the system may take to answer: it may have to load a proxy script first.
const ASK_TIMEOUT: Duration = Duration::from_secs(8);
/// How long the lookup of one's own server may take before it counts as elsewhere.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(3);
/// How long a proxy has to answer when the system names another way after it.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);
/// Most answers kept.
const MAX_KEPT: usize = 512;

/// The system's proxies, as the app reads them for the core.
///
/// Each system has a call that takes an address and gives its proxies: `CFNetworkCopyProxiesForURL`
/// on the Mac, `HttpClient.DefaultProxy.GetProxy` on Windows, `ProxySelector.select` on Android,
/// `GProxyResolver` on Linux. The answer depends on the address: a proxy script (PAC), usual in
/// companies and schools, may send each host another way.
pub trait SystemProxies: Send + Sync {
    /// The proxies for `url` (only a scheme, a host and a port: never a path or a query), in the
    /// order to try them: `http://host:port`, `https://host:port`, `socks5://host:port`, or
    /// `direct://` for none. An empty list means none too. Called on background threads, possibly
    /// several at once; it may take a few seconds.
    fn proxies_for(&self, url: &str) -> Vec<String>;
}

/// The proxies in use: the Proxy setting, and what the system says.
pub struct Proxies {
    choice: RwLock<ProxyChoice>,
    system: RwLock<Option<Arc<dyn SystemProxies>>>,
    /// The hosts of the person's own servers, by who named them (a plugin). Their names are
    /// looked up, because one may lead to the local network.
    own_servers: RwLock<HashMap<String, Vec<String>>>,
    resolve: Arc<dyn Resolve>,
    /// The system's answers, by origin.
    routes: Mutex<HashMap<String, (Instant, Route)>>,
    /// Whether an own server's name leads to the local network.
    near: Mutex<HashMap<String, (Instant, bool)>>,
    /// Whether a proxy answered.
    alive: Mutex<HashMap<String, (Instant, bool)>>,
    environment: fn(&str) -> Option<String>,
}

impl fmt::Debug for Proxies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proxies")
            .field("choice", &*self.choice.read())
            .field("system", &self.system.read().is_some())
            .finish_non_exhaustive()
    }
}

impl Default for Proxies {
    fn default() -> Self {
        Proxies::new()
    }
}

/// The proxies of this process.
pub fn shared() -> &'static Arc<Proxies> {
    static SHARED: OnceLock<Arc<Proxies>> = OnceLock::new();
    SHARED.get_or_init(|| Arc::new(Proxies::new()))
}

impl Proxies {
    /// The system's proxies, once [`Proxies::set_system`] says how to ask for them; until then
    /// those of the environment (`https_proxy`, `http_proxy`, `all_proxy`, `no_proxy`).
    pub fn new() -> Proxies {
        Proxies::with_resolver(Arc::new(SystemResolver))
    }

    /// Like [`Proxies::new`], looking names up with `resolve`.
    pub fn with_resolver(resolve: Arc<dyn Resolve>) -> Proxies {
        Proxies {
            choice: RwLock::default(),
            system: RwLock::default(),
            own_servers: RwLock::default(),
            resolve,
            routes: Mutex::default(),
            near: Mutex::default(),
            alive: Mutex::default(),
            environment: |name| std::env::var(name).ok(),
        }
    }

    /// Takes the Proxy setting.
    pub fn set_choice(&self, choice: ProxyChoice) {
        let mut current = self.choice.write();
        if *current != choice {
            tracing::info!(proxy = ?choice, "the proxy setting");
            *current = choice;
            drop(current);
            self.forget();
        }
    }

    /// Takes the app's way to ask the system.
    pub fn set_system(&self, system: Option<Arc<dyn SystemProxies>>) {
        *self.system.write() = system;
        self.forget();
    }

    /// Takes `system` back, unless another came after it: whoever registered it is ending, and an
    /// app that starts anew registers the new one's before the old one has ended.
    pub fn end_system(&self, system: &Arc<dyn SystemProxies>) {
        let mut current = self.system.write();
        if current.as_ref().is_some_and(|now| Arc::ptr_eq(now, system)) {
            *current = None;
            drop(current);
            self.forget();
        }
    }

    /// The hosts of the person's own servers `owner` (a plugin) reaches, in place of those it
    /// named before.
    pub fn set_own_servers(&self, owner: &str, hosts: Vec<String>) {
        let hosts: Vec<String> = hosts.iter().map(|h| plain_name(h)).collect();
        let mut servers = self.own_servers.write();
        if hosts.is_empty() {
            servers.remove(owner);
        } else {
            servers.insert(owner.to_owned(), hosts);
        }
    }

    /// Asks again from now on: the network changed, or someone is signing in and should not meet
    /// an answer from before they turned their proxy on.
    pub fn forget(&self) {
        self.routes.lock().clear();
        self.near.lock().clear();
        self.alive.lock().clear();
    }

    /// How `url` is reached. May take a few seconds the first time (the system runs a proxy
    /// script, an own server's name is looked up): never call it where the interface waits.
    pub fn route(&self, url: &Url) -> Result<Route, ProxyError> {
        let choice = self.choice.read().clone();
        if choice == ProxyChoice::None || self.is_near(url) {
            return Ok(Route::Direct);
        }
        match choice {
            ProxyChoice::None => Ok(Route::Direct),
            ProxyChoice::Custom(proxy) => Ok(Route::Through(proxy)),
            ProxyChoice::Unusable => Err(ProxyError::Address),
            ProxyChoice::System => Ok(self.system_route(url)),
        }
    }

    /// Whether `url` is on this device or the local network, where no proxy goes: by its address,
    /// by a name that only a local network has, or, for one of the person's own servers, by where
    /// its name leads.
    fn is_near(&self, url: &Url) -> bool {
        let name = match url.host() {
            Some(Host::Ipv4(ip)) => return classify(IpAddr::V4(ip)) != AddressClass::Public,
            Some(Host::Ipv6(ip)) => return classify(IpAddr::V6(ip)) != AddressClass::Public,
            Some(Host::Domain(name)) => plain_name(name),
            None => return false,
        };
        if local_name(&name) {
            return true;
        }
        let own: HashSet<String> = self.own_servers.read().values().flatten().cloned().collect();
        if !own.contains(&name) {
            return false;
        }
        if let Some(near) = kept(&self.near, &name) {
            return near;
        }
        let port = url.port_or_known_default().unwrap_or(443);
        // A name that leads to an address no service has (a VPN program's made-up one) is that
        // program's to reach, so no proxy goes there either.
        let near = lookup(self.resolve.clone(), &name, port, LOOKUP_TIMEOUT)
            .is_ok_and(|ips| ips.iter().any(|ip| classify(*ip) != AddressClass::Public));
        keep(&self.near, name, near);
        near
    }

    /// The route the environment or the system gives `url`.
    fn system_route(&self, url: &Url) -> Route {
        let origin = url.origin().ascii_serialization();
        if let Some(route) = kept(&self.routes, &origin) {
            return route;
        }
        let texts = match self.environment_proxy(url) {
            Some(texts) => texts,
            None => self.ask_system(&format!("{origin}/")),
        };
        let route = self.first_that_answers(answers(&texts));
        tracing::debug!(%origin, ?route, "the system's proxy");
        keep(&self.routes, origin, route.clone());
        route
    }

    /// Asks the app on a thread of its own, so that a system that hangs costs one wait, not the
    /// request.
    fn ask_system(&self, url: &str) -> Vec<String> {
        let Some(system) = self.system.read().clone() else {
            return Vec::new();
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        let asked = url.to_owned();
        let started = std::thread::Builder::new()
            .name("jf-system-proxy".into())
            .spawn(move || {
                let _ = tx.send(system.proxies_for(&asked));
            });
        if let Err(error) = started {
            tracing::warn!(%error, "could not ask the system for its proxy");
            return Vec::new();
        }
        rx.recv_timeout(ASK_TIMEOUT).unwrap_or_else(|_| {
            tracing::warn!("the system did not say which proxy {url} has; going without one");
            Vec::new()
        })
    }

    /// The proxy `https_proxy` and its like name for `url`, as every command-line tool reads
    /// them; `None` when they name none, and the system is asked.
    fn environment_proxy(&self, url: &Url) -> Option<Vec<String>> {
        let read = |names: &[&str]| {
            names
                .iter()
                .filter_map(|name| (self.environment)(name))
                .find(|value| !value.trim().is_empty())
        };
        let own: &[&str] = match url.scheme() {
            "https" => &["https_proxy", "HTTPS_PROXY"],
            // Not HTTP_PROXY: a web server hands its programs a visitor's `Proxy` header under
            // that name.
            _ => &["http_proxy"],
        };
        let proxy = read(own).or_else(|| read(&["all_proxy", "ALL_PROXY"]))?;
        let host = plain_name(url.host_str().unwrap_or_default());
        let excepted = read(&["no_proxy", "NO_PROXY"]).is_some_and(|list| excepts(&list, &host));
        Some(vec![if excepted { "direct://".to_owned() } else { proxy }])
    }

    /// The first of the system's answers that works: `direct`, a proxy that takes connections, or
    /// the last one whatever it does, so that its failure is told rather than hidden.
    fn first_that_answers(&self, answers: Vec<Answer>) -> Route {
        let last = answers.len().saturating_sub(1);
        for (i, answer) in answers.into_iter().enumerate() {
            match answer {
                Answer::Direct => return Route::Direct,
                Answer::Through(proxy) if i == last || self.is_alive(&proxy) => return Route::Through(proxy),
                Answer::Through(proxy) => {
                    tracing::info!(
                        "the proxy {} does not answer; trying the next",
                        plain_address(&proxy)
                    );
                }
            }
        }
        Route::Direct
    }

    fn is_alive(&self, proxy: &Proxy) -> bool {
        let address = plain_address(proxy);
        if let Some(alive) = kept(&self.alive, &address) {
            return alive;
        }
        let host = proxy.host().trim_start_matches('[').trim_end_matches(']');
        let alive = (host, proxy.port()).to_socket_addrs().is_ok_and(|mut found| {
            found.any(|address| TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).is_ok())
        });
        keep(&self.alive, address, alive);
        alive
    }
}

/// A host name as names are compared: lowercase, without the root's dot.
fn plain_name(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

/// Whether only a local network has `name`: this device, names without a dot, multicast DNS, and
/// the endings set aside for (or left to) networks at home and at work.
fn local_name(name: &str) -> bool {
    const ENDINGS: [&str; 8] = [
        ".localhost",
        ".local",
        ".home.arpa",
        ".internal",
        ".lan",
        ".home",
        ".localdomain",
        ".corp",
    ];
    !name.contains('.') || ENDINGS.iter().any(|ending| name.ends_with(ending))
}

/// Whether a `no_proxy` list excepts `host`: `*`, the name itself, or the end of it
/// (`example.com`, `.example.com` and `*.example.com` all mean its subdomains too).
fn excepts(list: &str, host: &str) -> bool {
    list.split([',', ' ']).map(str::trim).any(|entry| {
        let entry = plain_name(entry.split(':').next().unwrap_or_default());
        if entry == "*" {
            return true;
        }
        let name = entry.trim_start_matches("*.").trim_start_matches('.');
        !name.is_empty() && (host == name || host.strip_suffix(name).is_some_and(|rest| rest.ends_with('.')))
    })
}

fn kept<T: Clone>(map: &Mutex<HashMap<String, (Instant, T)>>, key: &str) -> Option<T> {
    let map = map.lock();
    let (at, value) = map.get(key)?;
    (at.elapsed() < KEPT).then(|| value.clone())
}

fn keep<T>(map: &Mutex<HashMap<String, (Instant, T)>>, key: String, value: T) {
    let mut map = map.lock();
    if map.len() >= MAX_KEPT {
        map.clear();
    }
    map.insert(key, (Instant::now(), value));
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::proxy::parse_proxy;

    /// Names with fixed addresses; any other is not found.
    #[derive(Debug, Default)]
    struct Names(HashMap<&'static str, &'static str>, AtomicUsize);

    impl Resolve for Names {
        fn lookup(&self, host: &str, _port: u16) -> io::Result<Vec<IpAddr>> {
            self.1.fetch_add(1, Ordering::Relaxed);
            match self.0.get(host) {
                Some(ip) => Ok(vec![ip.parse().unwrap()]),
                None => Err(io::Error::other("no such name")),
            }
        }
    }

    /// A system that answers by host, as a proxy script does.
    struct Script(fn(&str) -> &'static str, AtomicUsize);

    impl SystemProxies for Script {
        fn proxies_for(&self, url: &str) -> Vec<String> {
            self.1.fetch_add(1, Ordering::Relaxed);
            vec![(self.0)(url).to_owned()]
        }
    }

    fn proxies(names: &[(&'static str, &'static str)]) -> Proxies {
        let mut proxies = Proxies::with_resolver(Arc::new(Names(
            names.iter().copied().collect(),
            AtomicUsize::new(0),
        )));
        proxies.environment = |_| None;
        proxies
    }

    fn route(proxies: &Proxies, url: &str) -> String {
        format!("{:?}", proxies.route(&Url::parse(url).unwrap()).unwrap())
    }

    fn custom(address: &str) -> ProxyChoice {
        ProxyChoice::Custom(parse_proxy(address, "", "").unwrap())
    }

    #[test]
    fn the_local_network_never_goes_through_a_proxy() {
        let proxies = proxies(&[]);
        proxies.set_choice(custom("http://127.0.0.1:7890"));
        for near in [
            "http://192.168.1.20:4533/rest",
            "http://10.0.0.5",
            "http://localhost:8096",
            "http://127.0.0.1:8096",
            "http://[::1]:8096",
            "http://[fd00::20]:8096",
            "http://[fe80::1]:8096",
            "http://100.101.102.103:8096",
            "http://nas:4533",
            "http://jellyfin.local:8096",
            "http://NAS.LAN.:8096",
            "https://music.home.arpa",
            "http://nas.internal",
        ] {
            assert_eq!(route(&proxies, near), "Direct", "{near}");
        }
        for far in [
            "https://music.163.com/weapi",
            "http://music.example.com:4533",
            "https://8.8.8.8/",
            "https://[2606:4700::1111]/",
            "https://local.example.com",
        ] {
            assert_eq!(route(&proxies, far), "Through(127.0.0.1:7890)", "{far}");
        }
    }

    #[test]
    fn an_own_server_at_home_is_reached_directly_whatever_its_name() {
        let proxies = proxies(&[
            ("jellyfin.example.com", "192.168.1.20"),
            ("music.example.com", "203.0.113.9"),
            ("vpn.example.com", "198.18.0.7"),
        ]);
        proxies.set_choice(custom("socks5://127.0.0.1:1080"));
        // Nobody said it is theirs: its name goes to the proxy, not to the name server here.
        assert_eq!(
            route(&proxies, "https://jellyfin.example.com/"),
            "Through(127.0.0.1:1080)"
        );
        proxies.set_own_servers(
            "org.jellyfesh.jellyfin",
            vec!["Jellyfin.Example.com.".into(), "vpn.example.com".into()],
        );
        proxies.set_own_servers(
            "org.jellyfesh.subsonic",
            vec!["music.example.com".into(), "unknown.example.com".into()],
        );
        assert_eq!(route(&proxies, "https://jellyfin.example.com/"), "Direct");
        assert_eq!(route(&proxies, "https://vpn.example.com/"), "Direct");
        for far in ["https://music.example.com/rest", "https://unknown.example.com/"] {
            assert_eq!(route(&proxies, far), "Through(127.0.0.1:1080)", "{far}");
        }
        proxies.set_own_servers("org.jellyfesh.jellyfin", Vec::new());
        assert_eq!(
            route(&proxies, "https://jellyfin.example.com/"),
            "Through(127.0.0.1:1080)"
        );
    }

    #[test]
    fn the_setting_decides() {
        let proxies = proxies(&[]);
        let script = Arc::new(Script(|_| "http://10.0.0.1:8080", AtomicUsize::new(0)));
        proxies.set_system(Some(script.clone()));
        let url = "https://music.163.com/";
        assert_eq!(route(&proxies, url), "Through(10.0.0.1:8080)");
        proxies.set_choice(ProxyChoice::None);
        assert_eq!(route(&proxies, url), "Direct");
        proxies.set_choice(custom("http://127.0.0.1:7890"));
        assert_eq!(route(&proxies, url), "Through(127.0.0.1:7890)");
        proxies.set_choice(ProxyChoice::Unusable);
        assert_eq!(
            proxies.route(&Url::parse(url).unwrap()),
            Err(ProxyError::Address),
            "never out directly instead"
        );
        assert_eq!(
            route(&proxies, "http://192.168.1.2/"),
            "Direct",
            "home still works"
        );
        assert_eq!(script.1.load(Ordering::Relaxed), 1, "asked only while it counts");
    }

    #[test]
    fn whoever_ends_takes_only_their_own_answers_back() {
        let proxies = proxies(&[]);
        let system = |answer| -> Arc<dyn SystemProxies> { Arc::new(Script(answer, AtomicUsize::new(0))) };
        let old = system(|_| "http://10.0.0.1:8080");
        let new = system(|_| "http://10.0.0.2:8080");
        let url = "https://music.163.com/";
        proxies.set_system(Some(old.clone()));
        proxies.set_system(Some(new.clone()));
        proxies.end_system(&old);
        assert_eq!(route(&proxies, url), "Through(10.0.0.2:8080)");
        proxies.end_system(&new);
        assert_eq!(route(&proxies, url), "Direct");
    }

    #[test]
    fn a_proxy_script_answers_for_each_address() {
        let proxies = proxies(&[]);
        let script = Arc::new(Script(
            |url| match url {
                "https://accounts.spotify.com/" => "PROXY 127.0.0.1:7890",
                "http://music.example.com:4533/" => "SOCKS5 127.0.0.1:1080",
                _ => "DIRECT",
            },
            AtomicUsize::new(0),
        ));
        proxies.set_system(Some(script.clone()));
        assert_eq!(
            route(&proxies, "https://accounts.spotify.com/authorize?code=secret"),
            "Through(127.0.0.1:7890)",
            "asked without the path"
        );
        assert_eq!(route(&proxies, "https://music.163.com/weapi"), "Direct");
        assert_eq!(
            route(&proxies, "http://music.example.com:4533/rest/ping?u=ada"),
            "Through(127.0.0.1:1080)"
        );
        assert_eq!(script.1.load(Ordering::Relaxed), 3);
        for _ in 0..3 {
            route(&proxies, "https://music.163.com/other");
        }
        assert_eq!(script.1.load(Ordering::Relaxed), 3, "an answer is kept a while");
        proxies.forget();
        route(&proxies, "https://music.163.com/other");
        assert_eq!(
            script.1.load(Ordering::Relaxed),
            4,
            "and asked for again after a change"
        );
    }

    #[test]
    fn a_proxy_that_is_gone_gives_way_to_the_next() {
        // A port nobody listens on, and one somebody does.
        let gone = TcpListener::bind("127.0.0.1:0").unwrap();
        let gone_port = gone.local_addr().unwrap().port();
        drop(gone);
        let there = TcpListener::bind("127.0.0.1:0").unwrap();
        let there_port = there.local_addr().unwrap().port();
        let proxies = proxies(&[]);
        let pick = |text: String| format!("{:?}", proxies.first_that_answers(answers(&[text])));
        assert_eq!(pick(format!("PROXY 127.0.0.1:{gone_port}; DIRECT")), "Direct");
        assert_eq!(
            pick(format!(
                "PROXY 127.0.0.1:{gone_port}; PROXY 127.0.0.1:{there_port}"
            )),
            format!("Through(127.0.0.1:{there_port})")
        );
        // The only one there is stays, so that its failure is told.
        assert_eq!(
            pick(format!("PROXY 127.0.0.1:{gone_port}")),
            format!("Through(127.0.0.1:{gone_port})")
        );
        assert_eq!(pick(String::new()), "Direct");
    }

    #[test]
    fn the_environment_counts_before_the_system() {
        let mut proxies = proxies(&[]);
        proxies.set_system(Some(Arc::new(Script(
            |_| "http://10.0.0.1:8080",
            AtomicUsize::new(0),
        ))));
        proxies.environment = |name| match name {
            "https_proxy" => Some("http://127.0.0.1:3128".into()),
            "NO_PROXY" => Some("localhost, .example.com,163.com".into()),
            // What a web server would pass on.
            "HTTP_PROXY" => Some("http://203.0.113.1:1".into()),
            _ => None,
        };
        assert_eq!(
            route(&proxies, "https://accounts.spotify.com/"),
            "Through(127.0.0.1:3128)"
        );
        for excepted in [
            "https://music.example.com/",
            "https://example.com/",
            "https://music.163.com/",
        ] {
            assert_eq!(route(&proxies, excepted), "Direct", "{excepted}");
        }
        assert_eq!(route(&proxies, "https://not163.com/"), "Through(127.0.0.1:3128)");
        assert_eq!(
            route(&proxies, "http://music.example.net/"),
            "Through(10.0.0.1:8080)",
            "nothing for http: the system is asked"
        );
        proxies.environment = |name| (name == "ALL_PROXY").then(|| "socks5://127.0.0.1:1080".into());
        proxies.forget();
        for url in ["https://music.163.com/", "http://music.example.net/"] {
            assert_eq!(route(&proxies, url), "Through(127.0.0.1:1080)", "{url}");
        }
    }

    #[test]
    fn debug_output_names_no_password() {
        let proxies = proxies(&[]);
        proxies.set_choice(ProxyChoice::Custom(
            parse_proxy("http://127.0.0.1:7890", "ada", "secret-word").unwrap(),
        ));
        let text = format!("{proxies:?}");
        assert!(
            text.contains("127.0.0.1:7890") && !text.contains("secret-word") && !text.contains("ada"),
            "{text}"
        );
    }
}
