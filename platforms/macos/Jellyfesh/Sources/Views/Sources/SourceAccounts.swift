// A source's accounts (ADR-0029 §1; docs/ui.md "Sources, accounts and For You"): the Accounts
// button on the source's page and under it in Settings › Sources. It lists every account by its
// name, the active one checked (choosing another switches to it); Add Account…, the source's
// sign-in steps, after which the new account is the active one; and Sign Out for the active
// account, after which the next one becomes active. The core's account ids are never shown.

import SwiftUI

struct SourceAccountsMenu: View {
    var plugin: SourcePlugin
    /// The window whose sheet shows Add Account…'s steps.
    var window: SignInWindow

    @Environment(SourcesStore.self) private var sources
    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        Menu {
            if !plugin.accounts.isEmpty {
                Picker("Accounts", selection: Binding(
                    get: { plugin.activeAccount?.id ?? "" },
                    set: { id in
                        guard id != plugin.activeAccount?.id else { return }
                        sources.switchAccount(plugin.id, to: id)
                    }
                )) {
                    ForEach(plugin.accounts) { account in
                        Text(account.name).tag(account.id)
                    }
                }
                .pickerStyle(.inline)
                .labelsHidden()
                Divider()
            }
            addAccount
            if plugin.account != nil {
                Button("Sign Out") {
                    sources.signOut(plugin)
                }
            }
        } label: {
            Label("Accounts", systemImage: "person.crop.circle")
                .lookFont(size: 13, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .padding(.horizontal, 14)
                .frame(minHeight: 32)
                .surface(in: Capsule())
                .overlay(Capsule().fill(palette[Tokens.Ink.ink06]).opacity(hovering ? 1 : 0))
                .contentShape(Capsule())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .onHover { hovering = $0 }
        .disabled(!plugin.enabled)
        .help(Text("Accounts"))
    }

    /// Add Account…, or a choice of the source's sign-in methods when it has several.
    @ViewBuilder private var addAccount: some View {
        let methods = plugin.signInMethods
        if methods.count == 1, let method = methods.first {
            Button("Add Account…") {
                sources.addAccount(plugin, method: method, in: window)
            }
        } else if methods.count > 1 {
            Menu("Add Account…") {
                ForEach(methods, id: \.self) { method in
                    Button(method.buttonTitle) {
                        sources.addAccount(plugin, method: method, in: window)
                    }
                }
            }
        }
    }
}

extension SignInMethod {
    /// A sign-in method's button: Settings › Sources, the Connect sheet and Add Account….
    var buttonTitle: LocalizedStringKey {
        switch self {
        case .qr: return "Sign In with QR Code"
        case .oauth: return "Sign In in Browser"
        case .cookieImport: return "Paste Cookies"
        case .passwordExchange: return "Sign In"
        case .apiKey: return "Enter API Key"
        }
    }
}
