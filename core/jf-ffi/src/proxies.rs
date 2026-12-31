//! The system's proxies as a foreign trait (docs/proxy.md): the shells implement
//! [`SystemProxies`] over the platform's own call and register it with
//! `JellyfeshCore::set_system_proxies`; C# passes a callback to `jf_core_set_system_proxies`
//! (`c_api`), which ends up here too.

use std::sync::Arc;

use jf_core as jf;

/// Which proxies the system has, for the Proxy setting's System. Register it right after the
/// core starts.
///
/// Every system has a call that takes an address and gives its proxies:
/// `CFNetworkCopyProxiesForURL` on the Mac, `HttpClient.DefaultProxy.GetProxy` on Windows,
/// `ProxySelector.select` on Android. The answer depends on the address, because a proxy script
/// (PAC) may send each another way, so the core asks for each it needs and keeps the answer for a
/// short while.
#[uniffi::export(foreign)]
pub trait SystemProxies: Send + Sync {
    /// The proxies for `url` (a scheme, a host and a port, nothing after them), in the order to
    /// try them: `http://host:port`, `https://host:port`, `socks5://host:port`, or `direct://`
    /// for none. An empty list means none too. Called from the core's background threads,
    /// possibly from several at once; it may take a few seconds (the system may have to load the
    /// script first).
    fn proxies_for(&self, url: String) -> Vec<String>;
}

/// An app's answers as the core's [`jf::SystemProxies`].
pub(crate) struct Foreign(pub(crate) Arc<dyn SystemProxies>);

impl jf::SystemProxies for Foreign {
    fn proxies_for(&self, url: &str) -> Vec<String> {
        self.0.proxies_for(url.to_owned())
    }
}
