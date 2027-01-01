//! How a connection is made.

use ureq::Error;
use ureq::unversioned::transport::{
    ConnectProxyConnector, ConnectionDetails, Connector, RustlsConnector, SocksConnector, TcpConnector,
    Transport,
};

/// ureq's own chain (a SOCKS proxy, an HTTP proxy, or the address itself, then TLS), with one TLS
/// set-up for the client's life.
///
/// ureq makes the TLS set-up anew for a request with a configuration of its own, such as its time
/// limit: on Linux that reads and parses every certificate the system has, for each connection,
/// and forgets the session a server would resume. Here the configuration of a request never
/// changes the TLS part, so the first set-up serves them all.
pub fn connector() -> impl Connector<Out = impl Transport> {
    ().chain(SocksConnector::default())
        .chain(ConnectProxyConnector::default())
        .chain(TcpConnector::default())
        .chain(OneTls::default())
}

#[derive(Debug, Default)]
struct OneTls(RustlsConnector);

impl<In: Transport> Connector<In> for OneTls {
    type Out = <RustlsConnector as Connector<In>>::Out;

    fn connect(&self, details: &ConnectionDetails, chained: Option<In>) -> Result<Option<Self::Out>, Error> {
        let details = ConnectionDetails {
            request_level: false,
            uri: details.uri,
            addrs: details.addrs.clone(),
            config: details.config,
            resolver: details.resolver,
            now: details.now,
            timeout: details.timeout,
            current_time: details.current_time.clone(),
            run_connector: details.run_connector.clone(),
            register_shutdown: details.register_shutdown.clone(),
        };
        self.0.connect(&details, chained)
    }
}
