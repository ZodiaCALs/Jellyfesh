//! Name resolution and address classification.
//!
//! The plugin host resolves a name once per request (and per redirect hop),
//! checks every address of the answer, and hands only those addresses to the
//! connector, so a DNS answer cannot change between the check and the
//! connection (DNS rebinding). [`crate::Proxies`] looks up the names of the
//! person's own servers, to keep the ones at home away from a proxy. A
//! [`Resolve`] implementation can be injected; tests use one to simulate
//! hostile DNS.

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// Resolves host names. Implementations must be cheap to call concurrently.
pub trait Resolve: Send + Sync + fmt::Debug {
    /// The addresses of `host` (never an IP literal; the host handles those).
    fn lookup(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>>;
}

/// The operating system's resolver (`getaddrinfo`).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemResolver;

impl Resolve for SystemResolver {
    fn lookup(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>> {
        Ok((host, port).to_socket_addrs()?.map(|addr| addr.ip()).collect())
    }
}

/// Looks `host` up on a thread of its own and waits at most `wait`: the
/// system's resolver has no time limit of its own. The text says what failed.
pub fn lookup(
    resolve: Arc<dyn Resolve>,
    host: &str,
    port: u16,
    wait: Duration,
) -> Result<Vec<IpAddr>, String> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    let name = host.to_owned();
    std::thread::Builder::new()
        .name("jf-dns".into())
        .spawn(move || {
            let _ = tx.send(resolve.lookup(&name, port));
        })
        .map_err(|e| e.to_string())?;
    match rx.recv_timeout(wait) {
        Ok(Ok(ips)) => Ok(ips),
        Ok(Err(e)) => Err(format!("cannot resolve {host}: {e}")),
        Err(_) => Err(format!("resolving {host} timed out")),
    }
}

/// What an address may be used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressClass {
    /// A globally routable address: any allowlisted origin may use it.
    /// (Documentation ranges count as public: they are not routable, so
    /// allowing them grants nothing.)
    Public,
    /// An address a VPN or proxy program on this device or in the router
    /// made up for a name ("fake IP": Clash and mihomo, sing-box, Xray,
    /// Surge). No machine has it: the program takes the connection and makes
    /// it by the name, elsewhere. With such a program every name leads here,
    /// so refusing these addresses would shut its users out of every
    /// service.
    MadeUp,
    /// Private, loopback, link-local, unique-local, shared (CGNAT) and
    /// similar: only the person's own configured server may use them.
    Local,
    /// Unspecified, multicast, broadcast or reserved: never used.
    Forbidden,
}

/// Why `host` is not asked at `ip`, as a sentence without its full stop;
/// `None` when it is. A service a plugin names is somewhere on the internet;
/// only the person's `own` server may be on the local network.
///
/// Both are the network's doing, so the words are about the network: a name
/// server at home or at work that answers a name it blocks with an address of
/// its own, or with one that is nowhere.
pub fn refused(host: &str, ip: IpAddr, own: bool) -> Option<String> {
    match (classify(ip), own) {
        // A fake address of the person's VPN program: the program makes the
        // connection by the name. A plugin's services are https only, so
        // whoever answers has to prove the name.
        (AddressClass::Public | AddressClass::MadeUp, _) | (AddressClass::Local, true) => None,
        (AddressClass::Local, false) => Some(format!(
            "this network sends {host} to {ip}, an address inside it, where only your own server may be; it may \
             be blocking {host}, or want you to sign in to the network first"
        )),
        (AddressClass::Forbidden, _) => Some(format!(
            "this network sends {host} to {ip}, which is nowhere; it, or an ad blocker in it, blocks {host}"
        )),
    }
}

/// Classifies an address. IPv4 addresses embedded in IPv6 (mapped,
/// compatible, NAT64, 6to4) are classified by the embedded address.
pub fn classify(ip: IpAddr) -> AddressClass {
    match ip {
        IpAddr::V4(v4) => classify_v4(v4),
        IpAddr::V6(v6) => classify_v6(v6),
    }
}

fn classify_v4(ip: Ipv4Addr) -> AddressClass {
    let [a, b, c, _] = ip.octets();
    if ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() || a >= 240 {
        return AddressClass::Forbidden;
    }
    // Set aside for benchmarking (RFC 2544), so no network uses it: the range
    // the fake-IP programs take their addresses from.
    if a == 198 && (18..20).contains(&b) {
        return AddressClass::MadeUp;
    }
    let local = a == 0 // "this network"
        || a == 10
        || a == 127
        || (a == 100 && (64..128).contains(&b)) // shared address space (CGNAT)
        || (a == 169 && b == 254) // link-local, cloud metadata
        || (a == 172 && (16..32).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0 && c == 0); // IETF protocol assignments
    if local {
        AddressClass::Local
    } else {
        AddressClass::Public
    }
}

fn classify_v6(ip: Ipv6Addr) -> AddressClass {
    if ip.is_unspecified() || ip.is_multicast() {
        return AddressClass::Forbidden;
    }
    if ip.is_loopback() {
        return AddressClass::Local;
    }
    let segments = ip.segments();
    // IPv4-mapped (::ffff:a.b.c.d) and the deprecated IPv4-compatible (::a.b.c.d).
    if segments[..5] == [0; 5] && (segments[5] == 0xffff || segments[5] == 0) {
        let [.., a, b, c, d] = ip.octets();
        return classify_v4(Ipv4Addr::new(a, b, c, d));
    }
    // NAT64 embeds an IPv4 address: the well-known prefix 64:ff9b::/96, and a
    // network's own under 64:ff9b:1::/48 (RFC 8215), used with 96 bits too.
    // IPv6-only networks reach every IPv4 service this way.
    if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] || segments[..3] == [0x64, 0xff9b, 1] {
        let [.., a, b, c, d] = ip.octets();
        return classify_v4(Ipv4Addr::new(a, b, c, d));
    }
    // 6to4 (2002::/16) embeds an IPv4 address in bits 16–48.
    if segments[0] == 0x2002 {
        let o = ip.octets();
        return classify_v4(Ipv4Addr::new(o[2], o[3], o[4], o[5]));
    }
    // The fake-IP programs' IPv6 addresses: fc00::/18 (sing-box, Xray), in the
    // half of the unique local range that no network may use yet (RFC 4193),
    // and the prefix mihomo's and sing-box's own configurations give.
    if (segments[0] & 0xff00) == 0xfc00 || segments[..3] == [0xfdfe, 0xdcba, 0x9876] {
        return AddressClass::MadeUp;
    }
    let local = (segments[0] & 0xff00) == 0xfd00 // unique local fd00::/8
        || (segments[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
        || (segments[0] & 0xffc0) == 0xfec0 // site-local (deprecated)
        || segments[..2] == [0x2001, 0] // Teredo tunnels
        || segments[..4] == [0x100, 0, 0, 0]; // discard-only 100::/64
    if local {
        AddressClass::Local
    } else {
        AddressClass::Public
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(text: &str) -> AddressClass {
        classify(text.parse().unwrap())
    }

    #[test]
    fn a_service_is_on_the_internet_and_ones_own_server_anywhere() {
        let why = |ip: &str, own| refused("music.163.com", ip.parse().unwrap(), own);
        for (ip, service, own) in [
            ("203.0.113.7", true, true),
            // A VPN program's made-up addresses: the service is behind them.
            ("198.18.0.7", true, true),
            ("fc00::7", true, true),
            ("127.0.0.1", false, true),
            ("192.168.1.20", false, true),
            ("fd00::20", false, true),
            ("0.0.0.0", false, false),
            ("::", false, false),
        ] {
            assert_eq!(why(ip, false).is_none(), service, "{ip}");
            assert_eq!(why(ip, true).is_none(), own, "{ip}");
        }
        assert_eq!(
            why("192.168.1.1", false).unwrap(),
            "this network sends music.163.com to 192.168.1.1, an address inside it, where only your own server \
             may be; it may be blocking music.163.com, or want you to sign in to the network first"
        );
        assert!(
            why("0.0.0.0", false)
                .unwrap()
                .contains("0.0.0.0, which is nowhere")
        );
    }

    #[test]
    fn classifies_ipv4() {
        for public in [
            "8.8.8.8",
            "1.1.1.1",
            "203.0.113.7",
            "93.184.216.34",
            "100.128.0.1",
            "172.32.0.1",
        ] {
            assert_eq!(class(public), AddressClass::Public, "{public}");
        }
        for local in [
            "10.0.0.1",
            "127.0.0.1",
            "127.1.2.3",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "0.1.2.3",
            "192.0.0.8",
        ] {
            assert_eq!(class(local), AddressClass::Local, "{local}");
        }
        for made_up in ["198.18.0.1", "198.18.0.37", "198.19.255.254"] {
            assert_eq!(class(made_up), AddressClass::MadeUp, "{made_up}");
        }
        for beside in ["198.17.255.255", "198.20.0.1"] {
            assert_eq!(class(beside), AddressClass::Public, "{beside}");
        }
        for forbidden in ["0.0.0.0", "255.255.255.255", "224.0.0.1", "240.0.0.1"] {
            assert_eq!(class(forbidden), AddressClass::Forbidden, "{forbidden}");
        }
    }

    #[test]
    fn classifies_ipv6_and_embedded_ipv4() {
        for public in [
            "2606:4700::1111",
            "2001:4860:4860::8888",
            "64:ff9b::808:808",
            "64:ff9b:1::808:808",
            "64:ff9b:1:fffe::808:808",
            "2002:808:808::1",
        ] {
            assert_eq!(class(public), AddressClass::Public, "{public}");
        }
        for local in [
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.1.2.3",
            "::127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::1",
            "2001:0:4136:e378::1",
            "64:ff9b:1::1",
            "64:ff9b:1::a00:1",
            "fdfe:dcba:9877::1",
        ] {
            assert_eq!(class(local), AddressClass::Local, "{local}");
        }
        for made_up in [
            "fc00::1",
            "fc00:3fff::9",
            "fdfe:dcba:9876::12",
            "::ffff:198.18.0.9",
        ] {
            assert_eq!(class(made_up), AddressClass::MadeUp, "{made_up}");
        }
        for forbidden in ["::", "ff02::1", "::ffff:0.0.0.0"] {
            assert_eq!(class(forbidden), AddressClass::Forbidden, "{forbidden}");
        }
    }
}
