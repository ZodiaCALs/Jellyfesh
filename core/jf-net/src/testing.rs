//! A proxy for tests: HTTP `CONNECT` or SOCKS5 on this device, with name and password if asked.
//!
//! It leads the names a test invents (`music.example.com:4533`) to servers on this device, and
//! remembers what it was asked for: exactly what the client told it, so a test sees that a name
//! went to the proxy and not to the name server here.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;

use parking_lot::Mutex;

/// Whether the test named `test` may go on in this process: not where the machine running it names
/// proxies of its own in the environment, which count before the system's. There the test runs once
/// more without them, in a process of its own, and this says false.
///
/// # Panics
///
/// When it fails there.
pub fn without_the_machines_proxies(test: &str) -> bool {
    const NAMES: [&str; 5] = [
        "https_proxy",
        "HTTPS_PROXY",
        "http_proxy",
        "all_proxy",
        "ALL_PROXY",
    ];
    if NAMES.iter().all(|name| std::env::var_os(name).is_none()) {
        return true;
    }
    let mut again = std::process::Command::new(std::env::current_exe().expect("the test's own path"));
    again.args(["--exact", test, "--nocapture"]);
    for name in NAMES {
        again.env_remove(name);
    }
    let status = again.status().expect("the test once more");
    assert!(status.success(), "{test} failed without the machine's proxies");
    false
}

/// What a [`TestProxy`] speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An HTTP proxy.
    Http,
    /// A SOCKS5 proxy.
    Socks5,
}

/// A proxy on this device, until dropped with the test's process.
#[derive(Debug)]
pub struct TestProxy {
    kind: Kind,
    address: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
}

#[derive(Debug, Clone)]
struct Rules {
    kind: Kind,
    /// Where each `host:port` leads.
    leads: HashMap<String, SocketAddr>,
    /// The name and password it wants.
    login: Option<(String, String)>,
}

impl TestProxy {
    /// A proxy that leads each `host:port` of `leads` to a server here, and anything else nowhere.
    pub fn start(kind: Kind, leads: &[(&str, SocketAddr)], login: Option<(&str, &str)>) -> TestProxy {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("its address");
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let rules = Rules {
            kind,
            leads: leads.iter().map(|(name, to)| ((*name).to_owned(), *to)).collect(),
            login: login.map(|(name, password)| (name.to_owned(), password.to_owned())),
        };
        let asked = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (rules, asked) = (rules.clone(), asked.clone());
                std::thread::spawn(move || {
                    let _ = match rules.kind {
                        Kind::Http => serve_http(stream, &rules, &asked),
                        Kind::Socks5 => serve_socks(stream, &rules, &asked),
                    };
                });
            }
        });
        TestProxy { kind, address, seen }
    }

    /// Its address, as the Proxy setting takes it.
    pub fn url(&self) -> String {
        let scheme = match self.kind {
            Kind::Http => "http",
            Kind::Socks5 => "socks5",
        };
        format!("{scheme}://{}", self.address)
    }

    /// Every `host:port` it was asked for, in order.
    pub fn seen(&self) -> Vec<String> {
        self.seen.lock().clone()
    }
}

/// Copies both ways until one side ends.
fn tunnel(client: TcpStream, server: TcpStream) -> io::Result<()> {
    let (mut from_client, mut to_server) = (client.try_clone()?, server.try_clone()?);
    let up = std::thread::spawn(move || {
        let _ = io::copy(&mut from_client, &mut to_server);
        let _ = to_server.shutdown(std::net::Shutdown::Write);
    });
    let (mut from_server, mut to_client) = (server, client);
    let _ = io::copy(&mut from_server, &mut to_client);
    let _ = to_client.shutdown(std::net::Shutdown::Write);
    let _ = up.join();
    Ok(())
}

fn serve_http(mut client: TcpStream, rules: &Rules, seen: &Mutex<Vec<String>>) -> io::Result<()> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        client.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let target = head
        .strip_prefix("CONNECT ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned();
    let mut refuse = |status: &str| client.write_all(format!("HTTP/1.1 {status}\r\n\r\n").as_bytes());
    if target.is_empty() {
        return refuse("405 Method Not Allowed");
    }
    seen.lock().push(target.clone());
    if let Some((name, password)) = &rules.login {
        let wanted = format!(
            "proxy-authorization: basic {}",
            base64(&format!("{name}:{password}"))
        );
        if !head.lines().any(|line| line.eq_ignore_ascii_case(&wanted)) {
            return refuse("407 Proxy Authentication Required");
        }
    }
    let Some(server) = rules
        .leads
        .get(&target)
        .and_then(|to| TcpStream::connect(to).ok())
    else {
        return refuse("502 Bad Gateway");
    };
    client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    tunnel(client, server)
}

fn serve_socks(mut client: TcpStream, rules: &Rules, seen: &Mutex<Vec<String>>) -> io::Result<()> {
    let mut greeting = [0u8; 2];
    client.read_exact(&mut greeting)?;
    let mut methods = vec![0u8; greeting[1].into()];
    client.read_exact(&mut methods)?;
    match &rules.login {
        None => client.write_all(&[5, 0])?,
        Some(_) if !methods.contains(&2) => return client.write_all(&[5, 0xff]),
        Some((name, password)) => {
            client.write_all(&[5, 2])?;
            let mut version = [0u8; 1];
            client.read_exact(&mut version)?;
            let given = (read_text(&mut client)?, read_text(&mut client)?);
            let right = given == (name.clone(), password.clone());
            client.write_all(&[1, u8::from(!right)])?;
            if !right {
                return Ok(());
            }
        }
    }
    let mut request = [0u8; 4];
    client.read_exact(&mut request)?;
    let host = match request[3] {
        1 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip)?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => read_text(&mut client)?,
        _ => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip)?;
            format!("[{}]", std::net::Ipv6Addr::from(ip))
        }
    };
    let mut port = [0u8; 2];
    client.read_exact(&mut port)?;
    let target = format!("{host}:{}", u16::from_be_bytes(port));
    seen.lock().push(target.clone());
    let Some(server) = rules
        .leads
        .get(&target)
        .and_then(|to| TcpStream::connect(to).ok())
    else {
        // Host unreachable.
        return client.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]);
    };
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
    tunnel(client, server)
}

/// A text with its length in one byte before it.
fn read_text(client: &mut TcpStream) -> io::Result<String> {
    let mut length = [0u8; 1];
    client.read_exact(&mut length)?;
    let mut text = vec![0u8; length[0].into()];
    client.read_exact(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Base64, for the one header that needs it here.
fn base64(text: &str) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let bits = chunk
            .iter()
            .enumerate()
            .fold(0u32, |bits, (i, b)| bits | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(LETTERS[(bits >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}
