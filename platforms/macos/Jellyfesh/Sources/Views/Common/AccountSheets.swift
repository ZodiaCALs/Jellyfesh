// Jellyfesh Pro accounts (ADR-0057; docs/accounts.md; docs/ui.md, "Accounts"). Sign In to Jellyfesh Pro, with Make an
// Account as its second form and the account's devices where it is signed in on as many as it allows; and Your Account,
// with its devices, another password and Delete Account…. Every rule is the core's: a sheet sends what was typed and says
// what the slice answers. A password is in its field and in the command, and nowhere else.

import SwiftUI

/// Sign In to Jellyfesh Pro, in its two forms. What was typed stays while it is open, after an error too.
struct SignInAccountSheet: View {
    enum Form: Hashable, CaseIterable {
        case signIn, make
    }

    private enum Field {
        case name, code
    }

    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @State private var form: Form
    @State private var name: String
    @State private var password = ""
    @State private var code = ""
    @FocusState private var typingIn: Field?

    init(form: Form = .signIn, name: String = "") {
        _form = State(initialValue: form)
        _name = State(initialValue: name)
    }

    private var busy: Bool { pro.state.accountActivity == .signingIn || pro.state.accountActivity == .making }
    /// The account has as many devices as it allows, and one is to go for this one. Made with Make an Account, it is there
    /// already: what goes on is signing in.
    private var full: Bool { pro.state.accountRefusal == .limit }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            SheetTitle(form == .signIn ? "Sign In to Jellyfesh Pro" : "Make an Account", symbol: "person.crop.circle")
            Sections(shown: form, order: Form.allCases, alignment: .topLeading) { form in
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    if form == .signIn {
                        Text("Sign in with the account you were given, or make one of your own.")
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    fields(making: form == .make)
                }
            }
            if let refusal = pro.state.accountRefusal, !busy {
                Text(ProText.refusal(refusal, count: pro.state.accountDevices?.count ?? 0, waitMs: pro.state.accountWaitMs))
                    .foregroundStyle(palette[Tokens.Semantic.danger])
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            if full, let devices = pro.state.accountDevices {
                AccountDeviceList(devices: devices) { device in
                    Button("Sign Out and Sign In Here") {
                        pro.signIn(name: name, password: password, insteadOf: device.id)
                    }
                    .disabled(busy)
                }
            }
            Text("Signing in tells the Jellyfesh Pro server this device’s system and model and the Jellyfesh version. The server sees the IP address and the place it suggests, and keeps them with the times of the first sign-in and the last check. Your password stays on this device: only a key made from it is sent. Nothing about your music is sent.")
                .font(.footnote)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
            buttons
        }
        .padding(Tokens.Space.s6)
        .frame(width: 480)
        .onAppear {
            // Signed out from elsewhere: the same account again.
            if let account = pro.state.account { name = account.name } else { typingIn = .name }
        }
        .onChange(of: [name, password, code]) { pro.forgetAccountRefusal() }
        .onDisappear { pro.forgetAccountRefusal() }
    }

    @ViewBuilder private func fields(making: Bool) -> some View {
        LabelledField("Account Name", note: making ? "3 to 64 letters, numbers and . _ - @ +, without spaces." : nil) {
            TextField("Account Name", text: $name)
                .textFieldStyle(.roundedBorder)
                .textContentType(.username)
                .autocorrectionDisabled()
                .focused($typingIn, equals: .name)
                .onSubmit(go)
        }
        LabelledField("Password", note: making ? "At least 8 characters." : nil) {
            PasswordField("Password", text: $password, begins: pro.state.account != nil)
                .onSubmit(go)
        }
        if making {
            if pro.state.code != nil {
                Text("Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.")
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                let needed = pro.state.signUp == .withCode
                LabelledField(needed ? "Code" : "Code (Optional)",
                              note: needed ? "Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before."
                                  : "Without a code, Pro turns on when the seller gives it to your account.") {
                    TextField("Code", text: $code, prompt: Text(verbatim: "XXXXX-XXXXX-XXXXX-XXXXX"))
                        .textFieldStyle(.roundedBorder)
                        .font(.system(.body, design: .monospaced))
                        .autocorrectionDisabled()
                        .focused($typingIn, equals: .code)
                        .onSubmit(go)
                }
            }
        }
    }

    private var buttons: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack(spacing: Tokens.Space.s2) {
                if form == .make {
                    Button {
                        change(to: .signIn)
                    } label: {
                        Label("Back", systemImage: "chevron.left")
                    }
                    .buttonStyle(.pillSmall)
                    .disabled(busy)
                }
                Spacer(minLength: 0)
                if busy {
                    ProgressView()
                        .controlSize(.small)
                }
                Button("Cancel", role: .cancel) { pro.accountSheet = nil }
                    .buttonStyle(.pill)
                    .keyboardShortcut(.cancelAction)
                Button(action: go) {
                    switch form {
                    case .signIn: busy ? Text("Signing In…") : Text("Sign In")
                    case .make: busy ? Text("Making the Account…") : Text("Make an Account")
                    }
                }
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(busy || name.isBlank || password.isEmpty || needsCode)
            }
            if form == .signIn, pro.state.signUp != .closed || pro.state.codes {
                // The other ways to Pro.
                PillRow {
                    if pro.state.signUp != .closed {
                        Button("Make an Account…") { change(to: .make) }
                    }
                    if pro.state.codes {
                        Button("Enter Code Instead…") { pro.enterCodeInstead() }
                    }
                }
                .buttonStyle(.pillSmall)
                .disabled(busy)
            }
        }
    }

    /// Make an Account waits for the code where the server asks for one.
    private var needsCode: Bool {
        form == .make && pro.state.signUp == .withCode && pro.state.code == nil && code.isBlank
    }

    private func go() {
        guard !busy, !name.isBlank, !password.isEmpty, !needsCode else { return }
        switch form {
        case .signIn: pro.signIn(name: name, password: password)
        case .make: pro.makeAccount(name: name, password: password, code: code)
        }
    }

    private func change(to form: Form) {
        pro.forgetAccountRefusal()
        self.form = form
        if name.isEmpty { typingIn = .name }
    }
}

/// Your Account: who is signed in and how its Pro stands, its devices, another password, and the account's end.
struct YourAccountSheet: View {
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @State private var changing = false
    @State private var current = ""
    @State private var new = ""
    /// A new password was sent from here: what came of it shows.
    @State private var sent = false
    @State private var deleting: Bool
    @State private var lastPassword = ""

    /// `deleting`: it opens with the question before Delete Account.
    init(deleting: Bool = false) {
        _deleting = State(initialValue: deleting)
    }

    var body: some View {
        // What the core said last: nothing changes while the sheet slides away.
        if let account = pro.state.account {
            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                SheetTitle("Your Account", symbol: "person.crop.circle")
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    Text(ProText.accountLine(account))
                    if let end = ProText.accountEnd(account) {
                        Text(end)
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                devices(account)
                passwords(account)
                HStack(spacing: Tokens.Space.s2) {
                    if ProText.canEnterCode(pro.state) {
                        Button("Add a Code…") { pro.enterCodeInstead() }
                    }
                    Button("Delete Account…", role: .destructive) { deleting = true }
                    Spacer(minLength: 0)
                    // Return is Change Password's while that is open.
                    Button("Done") { pro.accountSheet = nil }
                        .buttonStyle(PillButtonStyle(prominent: !changing))
                        .keyboardShortcut(changing ? nil : .defaultAction)
                }
                .buttonStyle(.pillSmall)
            }
            .padding(Tokens.Space.s6)
            .frame(width: 480)
            .onAppear { changing = pro.opensNewPassword }
            .onExitCommand { pro.accountSheet = nil }
            .onDisappear { pro.forgetAccountRefusal() }
            .alert(Text("Delete the Account “\(account.name)”?"), isPresented: $deleting) {
                SecureField("Password", text: $lastPassword)
                Button("Delete Account", role: .destructive) {
                    pro.deleteAccount(password: lastPassword)
                    lastPassword = ""
                }
                Button("Cancel", role: .cancel) { lastPassword = "" }
            } message: {
                Text("Its name, devices and history are deleted from the Jellyfesh Pro server, and its Pro ends. This can’t be undone.")
            }
        }
    }

    @ViewBuilder private func devices(_ account: ProAccountInfo) -> some View {
        let busy = pro.state.accountActivity == .signingOut
        let reading = pro.state.accountActivity == .loadingDevices
        let devices = pro.state.accountDevices?.ownFirst
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: ProText.devices(account, shown: devices?.count))
                    .font(.headline)
                    .accessibilityAddTraits(.isHeader)
                if reading || busy {
                    ProgressView()
                        .controlSize(.small)
                }
                Spacer(minLength: 0)
                if let devices, devices.count > 1 {
                    Button("Sign Out All Others") { pro.signOutDevice(nil) }
                        .buttonStyle(.pillSmall)
                        .disabled(busy)
                }
            }
            if let devices {
                AccountDeviceList(devices: devices) { device in
                    if !device.thisDevice {
                        Button("Sign Out") { pro.signOutDevice(device.id) }
                            .disabled(busy)
                    }
                }
            }
        }
        // Why the devices could not be read, one not signed out, or the account not deleted.
        if !changing, let refusal = pro.state.accountRefusal {
            problem(refusal)
        }
    }

    @ViewBuilder private func passwords(_ account: ProAccountInfo) -> some View {
        if changing {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                LabelledField("Current Password") {
                    PasswordField("Current Password", text: $current, begins: true)
                }
                LabelledField("New Password", note: "At least 8 characters.") {
                    PasswordField("New Password", text: $new)
                        .onSubmit(change)
                }
                if sent, let refusal = pro.state.accountRefusal { problem(refusal) }
                HStack(spacing: Tokens.Space.s2) {
                    Button("Change Password", action: change)
                        .buttonStyle(.pillSmallProminent)
                        .keyboardShortcut(.defaultAction)
                        .disabled(current.isEmpty || new.isEmpty || pro.state.accountActivity == .changingPassword)
                    Button("Cancel") { close() }
                    if pro.state.accountActivity == .changingPassword {
                        ProgressView()
                            .controlSize(.small)
                    }
                }
                .buttonStyle(.pillSmall)
            }
            .onChange(of: [current, new]) { pro.forgetAccountRefusal() }
            .onChange(of: pro.state.accountActivity) { before, now in
                // Done without a word against it.
                if sent, before == .changingPassword, now == nil, pro.state.accountRefusal == nil {
                    close()
                    sent = true
                }
            }
        } else {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                if account.temporaryPassword {
                    Text("Your password was made for you. Choose your own.")
                        .fixedSize(horizontal: false, vertical: true)
                }
                HStack(spacing: Tokens.Space.s3) {
                    Button("Change Password…") {
                        sent = false
                        changing = true
                    }
                    .buttonStyle(.pillSmall)
                    if sent {
                        Text("Your password is changed.")
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                    }
                }
            }
        }
    }

    private func problem(_ refusal: AccountRefusal) -> some View {
        Text(ProText.refusal(refusal, count: pro.state.accountDevices?.count ?? 0, waitMs: pro.state.accountWaitMs))
            .foregroundStyle(palette[Tokens.Semantic.danger])
            .fixedSize(horizontal: false, vertical: true)
    }

    private func change() {
        guard !current.isEmpty, !new.isEmpty, pro.state.accountActivity != .changingPassword else { return }
        sent = true
        pro.changePassword(current: current, new: new)
    }

    private func close() {
        pro.forgetAccountRefusal()
        (current, new, sent, changing) = ("", "", false, false)
    }
}

private extension [AccountDeviceInfo] {
    /// This Mac before the others.
    var ownFirst: [AccountDeviceInfo] { filter(\.thisDevice) + filter { !$0.thisDevice } }
}

/// An account's devices: what each is, its Jellyfesh and when it was used last, and what can be done with it.
private struct AccountDeviceList<Action: View>: View {
    var devices: [AccountDeviceInfo]
    @ViewBuilder var action: (AccountDeviceInfo) -> Action

    @Environment(\.palette) private var palette

    /// As many as a sheet shows at once: more scroll.
    private static var shown: Int { 4 }

    var body: some View {
        Group {
            if devices.count > Self.shown {
                ScrollView { rows }
                    .frame(height: 240)
            } else {
                rows
            }
        }
        .surfaceCard()
    }

    private var rows: some View {
        VStack(spacing: 0) {
            ForEach(devices) { device in
                if device.id != devices.first?.id { SettingsDivider() }
                row(device)
            }
        }
        .padding(.horizontal, Tokens.Space.s3)
    }

    /// What can be done with the device stands beside it, or under it where its words have no room beside them.
    private func row(_ device: AccountDeviceInfo) -> some View {
        HStack(spacing: Tokens.Space.s3) {
            Image(systemName: ProText.deviceSymbol(device))
                .frame(width: 24)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .accessibilityHidden(true)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Tokens.Space.s3) {
                    words(device)
                    Spacer(minLength: 0)
                    action(device)
                        .fixedSize()
                }
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    words(device)
                    action(device)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .buttonStyle(.pillSmall)
        }
        .padding(.vertical, Tokens.Space.s2)
        .accessibilityElement(children: .contain)
    }

    private func words(_ device: AccountDeviceInfo) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(verbatim: ProText.deviceName(device))
                .lineLimit(1)
            if device.thisDevice {
                Text("This Device")
                    .font(.footnote)
                    .foregroundStyle(palette[Tokens.Accent.accentText])
            } else {
                Text(verbatim: ProText.deviceUse(device))
                    .font(.footnote)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            }
        }
    }
}

/// A sheet's title with its picture, as Sign In This Device has it.
struct SheetTitle: View {
    var title: LocalizedStringKey
    var symbol: String
    @Environment(\.palette) private var palette

    init(_ title: LocalizedStringKey, symbol: String) {
        self.title = title
        self.symbol = symbol
    }

    var body: some View {
        HStack(spacing: Tokens.Space.s3) {
            Image(systemName: symbol)
                .font(.system(size: 20))
                .foregroundStyle(palette[Tokens.Accent.accentText])
                .frame(width: 48, height: 48)
                .background(Circle().fill(palette[Tokens.Accent.accentSoft]))
                .accessibilityHidden(true)
            Text(title)
                .font(.title2.weight(.bold))
                .accessibilityAddTraits(.isHeader)
        }
    }
}

/// A field under its name, with a line on what goes in it.
private struct LabelledField<Field: View>: View {
    var title: LocalizedStringKey
    var note: LocalizedStringKey?
    @ViewBuilder var field: Field
    @Environment(\.palette) private var palette

    init(_ title: LocalizedStringKey, note: LocalizedStringKey? = nil, @ViewBuilder field: () -> Field) {
        self.title = title
        self.note = note
        self.field = field()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .accessibilityHidden(true)
            field
            if let note {
                Text(note)
                    .font(.footnote)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// A password's field, with an eye that shows what was typed.
private struct PasswordField: View {
    var title: LocalizedStringKey
    @Binding var text: String
    /// The keyboard starts here.
    var begins: Bool
    @State private var shown = false
    @FocusState private var typing: Bool

    init(_ title: LocalizedStringKey, text: Binding<String>, begins: Bool = false) {
        self.title = title
        _text = text
        self.begins = begins
    }

    var body: some View {
        HStack(spacing: Tokens.Space.s1) {
            Group {
                if shown {
                    TextField(title, text: $text)
                        .autocorrectionDisabled()
                } else {
                    SecureField(title, text: $text)
                }
            }
            .textFieldStyle(.roundedBorder)
            // The Mac's passwords may fill it.
            .textContentType(.password)
            .focused($typing)
            .task { if begins { typing = true } }
            Button {
                let goesOn = typing
                shown.toggle()
                // The other field takes the keyboard where this one had it.
                if goesOn { Task { typing = true } }
            } label: {
                ChangingSymbol(name: shown ? "eye.slash" : "eye")
            }
            .buttonStyle(IconButtonStyle(.small))
            .accessibilityLabel(shown ? Text("Hide Password") : Text("Show Password"))
            .help(shown ? Text("Hide Password") : Text("Show Password"))
        }
    }
}
