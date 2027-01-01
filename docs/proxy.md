# The Proxy setting

Many people reach a music service only through a proxy: a company's or a
school's, or one of their own. A browser asks the system for it. From v0.2.0
Jellyfesh does too, so whoever can sign in in the browser can sign in here.

**Settings › Sources › Proxy** has three values:

| Value | What goes through a proxy |
| --- | --- |
| **System** (the default) | What the system says, address by address |
| **None** | Nothing |
| **Custom** | Everything, through one address: `http://…`, `https://…` or `socks5://…`, with an optional name and password |

It holds for everything Jellyfesh fetches: sources and their sign-ins,
streams, covers, downloads, models, the update check and Jellyfesh Pro.

## What always holds

* **The local network is never sent through a proxy**, whatever the setting:
  private addresses, this device, names such as `nas` or `nas.local`, and the
  server a person entered for Jellyfin or Subsonic when its name leads to such
  an address.
* **A source still reaches only what its manifest allows.** The check comes
  before the proxy; a proxy never sees another name.
* **A proxy that fails is named**, with what helps ("the proxy
  127.0.0.1:7890 does not answer; check that it runs"). With System, the next
  one of the system's list is tried first, and its list may end with none; with
  Custom nothing goes around the proxy.
* **The environment counts before the system** (`https_proxy`, `http_proxy`,
  `all_proxy`, `no_proxy`), as for other programs, with System only.
* The system's answers are kept for half a minute, and forgotten when the
  network changes (`SetNetworkState`) and when a sign-in begins.
* **Custom with a blank address** counts as System, so choosing Custom changes
  nothing until there is an address. **An address that is none** lets nothing
  out that would need it, and says so.

`core/jf-net` has all of this; `core/jf-core/src/proxy.rs` has the setting.

## What an app does

### 1. Tell the core which proxies the system has

Register it **right after the core starts, before anything else is sent**: the
update check goes out soon after. The core then asks for each address it needs
(`https://music.163.com/`: a scheme, a host and a port, nothing more), because
a proxy script (PAC) may send each another way.

| | |
| --- | --- |
| Swift, Kotlin | `core.setSystemProxies(proxies:)` with an implementation of `SystemProxies` |
| C# | `core.SetSystemProxies(proxies)`, `interface SystemProxies` |
| Rust | `Core::set_system_proxies(Some(Arc::new(…)))`, `trait jf_core::SystemProxies` |

The answer is a list in the order to try: `http://host:port`,
`https://host:port`, `socks5://host:port`, or `direct://` for none; an empty
list means none too. A PAC script's own words (`PROXY host:port; DIRECT`) are
understood as well.

It is asked **from the core's threads, several at once, and may take a few
seconds** (the system may have to load the script first). It must not wait for
the main thread: the app may be waiting for the core there.

**macOS** (CFNetwork). `CFNetworkCopySystemProxySettings()`, then
`CFNetworkCopyProxiesForURL(url, settings)`, whose entries say
`kCFProxyTypeKey`:

* `kCFProxyTypeHTTP`, `kCFProxyTypeHTTPS`: `http://` with `kCFProxyHostNameKey`
  and `kCFProxyPortNumberKey`. (`HTTPS` is the proxy *for* https addresses; it
  is spoken to in plain HTTP.)
* `kCFProxyTypeSOCKS`: `socks5://`, the same two keys.
* `kCFProxyTypeNone`: `direct://`.
* `kCFProxyTypeAutoConfigurationURL`: run the script of
  `kCFProxyAutoConfigurationURLKey` with
  `CFNetworkExecuteProxyAutoConfigurationURL` on a run loop of the asking
  thread (add the source in a mode of its own, run it for ten seconds at most),
  and read its entries the same way. `kCFProxyTypeAutoConfigurationJavaScript`
  likewise with `CFNetworkExecuteProxyAutoConfigurationScript`.

**Windows** (.NET). `HttpClient.DefaultProxy.GetProxy(new Uri(url))`: it reads
the system's settings, follows a script and a detected one, and notices
changes. `null`, or the address itself, means none. The URI it gives is the
answer as it is.

**Android.** `ProxySelector.getDefault().select(URI(url))`. `Proxy.Type.HTTP`
is `http://`, `SOCKS` is `socks5://`, `DIRECT` is `direct://`; the address is
an `InetSocketAddress`, whose `hostString` avoids a look-up. It holds the proxy
of the Wi-Fi network, with a script too.

**Linux** (GIO, in the GTK app already).
`gio::ProxyResolver::default().lookup(url, gio::Cancellable::NONE)`: the
desktop's settings; its answers are URIs as the core reads them, `direct://`
among them. In a Flatpak it goes through the portal.

**Jellyfesh Web** has no setting: the browser goes through the system's proxy
by itself. The relay ([web-relay.md](web-relay.md)) goes through the one the
environment names, or `--proxy`.

### 2. Show the setting

In **Settings › Sources**, a group **Proxy** after Unofficial Plugins:

1. a choice **Proxy**: System, None, Custom;
2. with Custom, **Address**, with the placeholder `http://127.0.0.1:7890`;
   while `proxy_address_ok(address)` says no and it is not blank, the message
   below under it;
3. with Custom, **User Name** and **Password**, both optional;
4. one line under the group.

`Settings.proxy` has `mode`, `address`, `name` and `has_password`. Send it as any
setting (`SetSettings`), when the person leaves the field rather than with each
key. The core reads full-width characters and an address without `http://` as
they are meant, and moves a name and password written in it
(`http://ada:word@host:1`) to where they belong, so show what comes back.

The password goes on its own, `SetProxyPassword { password }`, to the keystore,
for the address and the name the setting has then; send it after them. A blank
one forgets it. `has_password` says whether there is one for them: show the
field as filled then, never the password. It counts for that address and that
name alone, so no other proxy ever gets it, and without a name there is none.

An app that does not know the setting may leave `proxy` out of `SetSettings`;
the core then keeps it.

### 3. The words

| English | ja | zh-Hans | zh-Hant |
| --- | --- | --- | --- |
| Proxy | プロキシ | 代理 | 代理伺服器 |
| System | システム | 系统 | 系統 |
| None | なし | 无 | 無 |
| Custom | カスタム | 自定义 | 自訂 |
| Address | アドレス | 地址 | 位址 |
| User Name | ユーザー名 | 用户名 | 使用者名稱 |
| Password | パスワード | 密码 | 密碼 |
| Optional | 任意 | 可选 | 選填 |
| How Jellyfesh reaches the internet. Servers on your local network are always reached directly. | Jellyfesh がインターネットに接続する方法です。ローカルネットワーク上のサーバーには、常に直接接続します。 | Jellyfesh 连接互联网的方式。本地网络中的服务器始终直接连接。 | Jellyfesh 連上網際網路的方式。區域網路中的伺服器一律直接連線。 |
| Not a proxy address. Enter one like http://127.0.0.1:7890 or socks5://127.0.0.1:1080. | プロキシのアドレスではありません。http://127.0.0.1:7890 や socks5://127.0.0.1:1080 のように入力してください。 | 这不是代理地址。请输入类似 http://127.0.0.1:7890 或 socks5://127.0.0.1:1080 的地址。 | 這不是代理伺服器位址。請輸入類似 http://127.0.0.1:7890 或 socks5://127.0.0.1:1080 的位址。 |

System is the word Settings › Appearance has.

## What it does not do

* **A proxy that wants a Windows or Kerberos sign-in** (NTLM, Negotiate) is not
  supported: a name and a password go as Basic. The message says that the proxy
  asks for them.
* **A name and password the system keeps for its proxy** are not read; with
  Custom they can be entered.
* Servers on `http://` addresses go through a proxy with `CONNECT` too. A
  company's proxy may allow that for port 443 only.
* A SOCKS proxy gets the name, not an address, so names it alone knows work
  (`socks5h` in curl's words). SOCKS 4 is not supported.
* It changes no service's rule: what a service does not offer in a country, it
  does not offer there. Jellyfesh never pretends to be in another one.

## Beside a VPN program

Clash, sing-box, Surge and others answer names with addresses of their own
(`198.18.0.0/15` and a few more) and send what goes there on its way. Sources
used to refuse such addresses as private ones; from v0.2.0 they are taken as
what they are (`core/jf-net/src/address.rs`).
