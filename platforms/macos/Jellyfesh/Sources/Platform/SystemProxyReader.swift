// The proxies the Mac has for an address (docs/proxy.md), for the Proxy setting's System: the core asks for
// each address it needs, as a proxy script (PAC) may send each another way. It asks on its own threads and
// may wait there, never for the main thread.

import CFNetwork
import Foundation

enum SystemProxyReader {
    /// How long a proxy script may take, in seconds: the system may have to load it first.
    static let scriptLimit: CFTimeInterval = 10

    /// The proxies for `address` (`https://music.163.com/`) in the order to try: `http://host:port`,
    /// `socks5://host:port`, or `direct://` for none. None at all means none too.
    static func proxies(for address: String) -> [String] {
        guard let url = URL(string: address),
              let settings = CFNetworkCopySystemProxySettings()?.takeRetainedValue()
        else { return [] }
        return proxies(for: url, settings: settings)
    }

    static func proxies(for url: URL, settings: CFDictionary) -> [String] {
        let entries = CFNetworkCopyProxiesForURL(url as CFURL, settings).takeRetainedValue() as? [[String: Any]] ?? []
        let proxies = entries.flatMap { entry -> [String] in
            guard let script = script(in: entry) else { return proxy(entry).map { [$0] } ?? [] }
            // What a script gives are proxies, never another script.
            return answers(of: script, for: url).compactMap(proxy)
        }
        // The system's list ends with none, as a script's own often does: each way is tried once.
        var tried = Set<String>()
        return proxies.filter { tried.insert($0).inserted }
    }

    /// A proxy as the core reads it; nil for an entry that is none.
    static func proxy(_ entry: [String: Any]) -> String? {
        guard let type = entry[kCFProxyTypeKey as String] as? String else { return nil }
        if type == kCFProxyTypeNone as String { return "direct://" }
        let scheme: String
        if type == kCFProxyTypeHTTP as String || type == kCFProxyTypeHTTPS as String {
            // HTTPS is the proxy for https addresses; it is spoken to in plain HTTP.
            scheme = "http"
        } else if type == kCFProxyTypeSOCKS as String {
            scheme = "socks5"
        } else {
            return nil
        }
        guard let host = (entry[kCFProxyHostNameKey as String] as? String)?.nilIfEmpty,
              let port = (entry[kCFProxyPortNumberKey as String] as? NSNumber)?.intValue, (1...65_535).contains(port)
        else { return nil }
        return "\(scheme)://\(host.contains(":") && !host.hasPrefix("[") ? "[\(host)]" : host):\(port)"
    }

    // MARK: Proxy scripts

    enum Script: Equatable {
        case at(URL)
        case text(String)
    }

    static func script(in entry: [String: Any]) -> Script? {
        let type = entry[kCFProxyTypeKey as String] as? String
        if type == kCFProxyTypeAutoConfigurationURL as String {
            return (entry[kCFProxyAutoConfigurationURLKey as String] as? URL).map(Script.at)
        }
        if type == kCFProxyTypeAutoConfigurationJavaScript as String {
            return (entry[kCFProxyAutoConfigurationJavaScriptKey as String] as? String).map(Script.text)
        }
        return nil
    }

    /// The entries a script gives for `url`, or none when it cannot be loaded, fails or takes too long.
    static func answers(of script: Script, for url: URL) -> [[String: Any]] {
        let answer = ScriptAnswer()
        var context = CFStreamClientContext(version: 0, info: Unmanaged.passUnretained(answer).toOpaque(), retain: nil,
                                            release: nil, copyDescription: nil)
        let heard: CFProxyAutoConfigurationResultCallback = { info, entries, error in
            let answer = Unmanaged<ScriptAnswer>.fromOpaque(info).takeUnretainedValue()
            // After an error there is no list to read.
            if error == nil { answer.entries = entries as? [[String: Any]] ?? [] }
            answer.came = true
            CFRunLoopStop(CFRunLoopGetCurrent())
        }
        let source: CFRunLoopSource
        switch script {
        case .at(let address):
            source = managed(CFNetworkExecuteProxyAutoConfigurationURL(address as CFURL, url as CFURL, heard, &context))
        case .text(let text):
            source = managed(CFNetworkExecuteProxyAutoConfigurationScript(text as CFString, url as CFURL, heard, &context))
        }
        // A mode of its own: nothing else of this thread's runs meanwhile.
        let mode = CFRunLoopMode("org.jellyfesh.proxy-script" as CFString)
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, mode)
        defer {
            CFRunLoopRemoveSource(CFRunLoopGetCurrent(), source, mode)
            CFRunLoopSourceInvalidate(source)
        }
        let end = CFAbsoluteTimeGetCurrent() + scriptLimit
        while !answer.came {
            let left = end - CFAbsoluteTimeGetCurrent()
            guard left > 0, CFRunLoopRunInMode(mode, left, false) != .finished else { break }
        }
        return answer.entries
    }

    private final class ScriptAnswer {
        var entries: [[String: Any]] = []
        var came = false
    }

    /// Older SDKs hand these sources over unmanaged, newer ones as they are.
    private static func managed(_ source: Unmanaged<CFRunLoopSource>) -> CFRunLoopSource { source.takeRetainedValue() }
    private static func managed(_ source: CFRunLoopSource) -> CFRunLoopSource { source }
}
