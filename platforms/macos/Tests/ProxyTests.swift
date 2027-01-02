// The Proxy setting (docs/proxy.md): what the Mac's settings and a proxy script say of an address, and what the card's
// fields send.

import XCTest
@testable import Jellyfesh

final class ProxyTests: XCTestCase {
    private let music = URL(string: "https://music.163.com/")!

    private func proxies(_ settings: [String: Any], for url: URL? = nil) -> [String] {
        SystemProxyReader.proxies(for: url ?? music, settings: settings as CFDictionary)
    }

    func testWithoutProxiesAnAddressIsReachedDirectly() {
        XCTAssertEqual(proxies([:]), ["direct://"])
    }

    func testTheProxiesOfTheSystemsSettings() {
        // System Settings › Network › Proxies: the one for https addresses is spoken to in plain HTTP.
        let web: [String: Any] = ["HTTPSEnable": 1, "HTTPSProxy": "127.0.0.1", "HTTPSPort": 7890,
                                  "HTTPEnable": 1, "HTTPProxy": "10.0.0.2", "HTTPPort": 8080,
                                  "ExceptionsList": ["*.example.org"]]
        XCTAssertEqual(proxies(web).first, "http://127.0.0.1:7890")
        XCTAssertEqual(proxies(web, for: URL(string: "http://music.163.com/")).first, "http://10.0.0.2:8080")
        XCTAssertEqual(proxies(web, for: URL(string: "https://covers.example.org/")), ["direct://"])
        let socks: [String: Any] = ["SOCKSEnable": 1, "SOCKSProxy": "127.0.0.1", "SOCKSPort": 1080]
        XCTAssertEqual(proxies(socks).first, "socks5://127.0.0.1:1080")
    }

    func testAnEntryAsTheCoreReadsIt() {
        func entry(_ type: CFString, _ host: String = "proxy.example.com", _ port: Int = 3128) -> [String: Any] {
            [kCFProxyTypeKey as String: type as String, kCFProxyHostNameKey as String: host,
             kCFProxyPortNumberKey as String: port]
        }
        XCTAssertEqual(SystemProxyReader.proxy(entry(kCFProxyTypeHTTP)), "http://proxy.example.com:3128")
        XCTAssertEqual(SystemProxyReader.proxy(entry(kCFProxyTypeHTTPS)), "http://proxy.example.com:3128")
        XCTAssertEqual(SystemProxyReader.proxy(entry(kCFProxyTypeSOCKS, "::1", 1080)), "socks5://[::1]:1080")
        XCTAssertEqual(SystemProxyReader.proxy([kCFProxyTypeKey as String: kCFProxyTypeNone as String]), "direct://")
        XCTAssertNil(SystemProxyReader.proxy(entry(kCFProxyTypeFTP)))
        XCTAssertNil(SystemProxyReader.proxy(entry(kCFProxyTypeHTTP, "", 80)))
        XCTAssertNil(SystemProxyReader.proxy(entry(kCFProxyTypeHTTP, "a", 0)))
        XCTAssertNil(SystemProxyReader.proxy([:]))
    }

    /// A proxy script sends each address another way, and is asked off the main thread as the core does.
    func testAProxyScriptIsAskedForEachAddress() async {
        let script = """
        function FindProxyForURL(url, host) {
            if (host == "music.163.com") { return "PROXY 127.0.0.1:7890; SOCKS 127.0.0.1:7891; DIRECT"; }
            return "DIRECT";
        }
        """
        let settings: [String: Any] = ["ProxyAutoConfigEnable": 1, "ProxyAutoConfigJavaScript": script]
        let music = music
        let (there, elsewhere) = await Task.detached {
            (SystemProxyReader.proxies(for: music, settings: settings as CFDictionary),
             SystemProxyReader.proxies(for: URL(string: "https://covers.example.org/")!, settings: settings as CFDictionary))
        }.value
        XCTAssertEqual(there, ["http://127.0.0.1:7890", "socks5://127.0.0.1:7891", "direct://"])
        XCTAssertEqual(elsewhere, ["direct://"])
    }

    func testAScriptThatFailsGivesNone() {
        XCTAssertEqual(SystemProxyReader.answers(of: .text("this is no script"), for: music).count, 0)
    }

    func testTheSystemsOwnSettingsAreRead() {
        // Whatever this machine has: an address for each, in the forms the core reads.
        for proxy in SystemProxyReader.proxies(for: "https://music.163.com/") {
            XCTAssertTrue(["http://", "socks5://", "direct://"].contains { proxy.hasPrefix($0) }, proxy)
        }
        XCTAssertEqual(SystemProxyReader.proxies(for: ""), [])
    }

    // MARK: The card

    func testAPasswordIsSentOnceAndNeverShown() {
        var form = ProxyForm(ProxyOptions(mode: .custom, address: "http://127.0.0.1:7890", name: "", hasPassword: false))
        XCTAssertEqual(form.password, "")
        XCTAssertNil(form.passwordToSend())
        // Typed before the name, it waits for it: it is kept for the address and the name.
        form.type(password: "secret")
        XCTAssertNil(form.passwordToSend())
        XCTAssertEqual(form.password, "secret")
        form.name = "ada"
        XCTAssertEqual(form.passwordToSend(), "secret")
        XCTAssertNil(form.passwordToSend(), "once")
        XCTAssertFalse(form.password.contains("secret"))
        XCTAssertFalse(form.password.isEmpty, "the field shows that there is one")
    }

    func testAKeptPasswordGoesWithTheFirstChange() {
        var form = ProxyForm(ProxyOptions(mode: .custom, address: "http://127.0.0.1:7890", name: "ada", hasPassword: true))
        let kept = form.password
        XCTAssertFalse(kept.isEmpty)
        // A letter more, or one less.
        form.type(password: kept + "n")
        XCTAssertEqual(form.password, "n")
        form = ProxyForm(ProxyOptions(mode: .custom, address: "http://127.0.0.1:7890", name: "ada", hasPassword: true))
        form.type(password: String(kept.dropLast()))
        XCTAssertEqual(form.password, "")
        XCTAssertEqual(form.passwordToSend(), "", "an empty one is forgotten")
        XCTAssertEqual(form.password, "")
    }

    func testTheFieldsShowWhatTheCoreMadeOfThem() {
        var form = ProxyForm(ProxyOptions(mode: .custom))
        form.address = "http://ada:word@host:1"
        form.take(ProxyOptions(mode: .custom, address: "http://host:1", name: "ada", hasPassword: true), typingIn: .name)
        XCTAssertEqual(form.address, "http://host:1")
        XCTAssertEqual(form.name, "", "the field being typed in stays")
        XCTAssertFalse(form.password.isEmpty)
        // Another address has no password.
        form.take(ProxyOptions(mode: .custom, address: "http://host:2", name: "ada", hasPassword: false), typingIn: nil)
        XCTAssertEqual(form.name, "ada")
        XCTAssertEqual(form.password, "")
        // One typed meanwhile is still to be sent.
        form.type(password: "word")
        form.take(ProxyOptions(mode: .custom, address: "http://host:2", name: "ada", hasPassword: false), typingIn: nil)
        XCTAssertEqual(form.passwordToSend(), "word")
    }

    @MainActor
    func testTheAddressAndTheNameGoBeforeThePassword() {
        let client = FakeCoreClient()
        let settings = SettingsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        settings.setProxy(address: "socks5://127.0.0.1:1080", name: "ada", password: "word")
        var next = AppSettings.defaults
        next.proxy.address = "socks5://127.0.0.1:1080"
        next.proxy.name = "ada"
        XCTAssertEqual(client.sent, [.setSettings(next), .setProxyPassword("word")])
        // Left as it is, a field sends nothing.
        settings.setProxy(address: "socks5://127.0.0.1:1080", name: "ada", password: nil)
        XCTAssertEqual(client.sent.count, 2)
        XCTAssertFalse(settings.refusesProxy("  "))
        XCTAssertTrue(settings.refusesProxy("nonsense"))
    }
}
