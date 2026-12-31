//! How everything in Jellyfesh that fetches reaches the network: plugins, streams, covers,
//! downloads, models, the update check and Jellyfesh Pro.
//!
//! * [`Proxies`] says how an address is reached ([`Route`]): directly, or through a proxy. It
//!   follows the Proxy setting ([`ProxyChoice`]): the system's proxies, none, or one the person
//!   entered. An address on the local network never goes through one. The app answers for the
//!   system ([`SystemProxies`]), address by address, because a proxy script (PAC) may give each a
//!   proxy of its own.
//! * [`Agents`] keeps one HTTP client for each proxy in use, so connections are reused; [`get`]
//!   follows redirects, each hop over the route its own address has.
//! * [`tls`] is the one TLS set-up: rustls, and the certificates the operating system trusts;
//!   [`connector`] makes connections with it.
//! * [`explain`] says in words why a connection failed: a proxy that does not answer or wants a
//!   name, a name that cannot be found, a certificate this device does not trust.
//! * [`address`] sorts addresses into public, local and others, for the plugin host's checks.
//!
//! There is one network per process, so the core and everything it starts share one set of
//! proxies ([`shared`]); the plugin host can be given its own, which its tests do.

pub mod address;
mod agents;
mod certificates;
mod connector;
mod explain;
mod proxy;
mod system;
#[cfg(feature = "test-support")]
pub mod testing;

pub use agents::{Agents, GetError, MAX_REDIRECTS, get};
pub use certificates::tls;
pub use connector::connector;
pub use explain::{explain, helps};
pub use proxy::{ProxyAddressError, ProxyChoice, ProxyError, Route, parse_proxy, plain_address};
pub use system::{Proxies, SystemProxies, shared};
