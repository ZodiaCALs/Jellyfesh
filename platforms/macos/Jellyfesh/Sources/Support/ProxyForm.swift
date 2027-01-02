// What is in Settings › Sources › Proxy's fields until it is sent: when the person leaves a field or presses
// Return, never with each key (docs/proxy.md).

import Foundation

struct ProxyForm: Equatable {
    enum Field: Hashable {
        case address, name, password
    }

    var address: String
    var name: String
    /// What the password's field holds. A password the core keeps never comes back: it stands there as
    /// characters nobody types, and the first change of the field takes them all away.
    private(set) var password: String
    /// The password was typed here and not sent yet.
    private(set) var passwordTyped = false

    private static let unkeyed: Character = "\u{E000}"
    private static let kept = String(repeating: unkeyed, count: 8)

    init(_ proxy: ProxyOptions) {
        address = proxy.address
        name = proxy.name
        password = proxy.hasPassword ? Self.kept : ""
    }

    mutating func type(password text: String) {
        guard text != password else { return }
        password = text.filter { $0 != Self.unkeyed }
        passwordTyped = true
    }

    /// The core's answer: it reads an address as it is meant, and takes a name and password out of one. The
    /// field being typed in, and a password still to be sent, stay as they are.
    mutating func take(_ proxy: ProxyOptions, typingIn field: Field?) {
        if field != .address { address = proxy.address }
        if field != .name { name = proxy.name }
        if field != .password, !passwordTyped { password = proxy.hasPassword ? Self.kept : "" }
    }

    /// The password to send after the address and the name, once: it is kept for these two, so one typed first
    /// waits for its name. A blank one is forgotten.
    mutating func passwordToSend() -> String? {
        guard passwordTyped, password.isEmpty || !name.isBlank else { return nil }
        defer {
            passwordTyped = false
            password = password.isEmpty ? "" : Self.kept
        }
        return password
    }
}

extension String {
    /// Nothing but spaces, or nothing at all.
    var isBlank: Bool { allSatisfy(\.isWhitespace) }
}
