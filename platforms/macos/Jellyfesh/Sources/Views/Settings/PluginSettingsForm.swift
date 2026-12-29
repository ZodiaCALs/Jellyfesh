// A plugin's settings as rows of its card (SettingsCards), rendered natively from its JSON Schema
// (SchemaForm) in the app's language (the core's localised schema, API 1.2), each with what the plugin
// says about it under its name: text fields, switches, steppers, choices, and from
// profile 1.2 sliders, colour wells and ordered checklists, under their `x-jf-group` headings; from
// profile 1.6 fonts (ADR-0039), in a searchable list of the presets and this Mac's families; from
// profile 1.7 shortcut keys (ADR-0052), recorded in their row (ShortcutKeyRow.swift).
// Text is sent on Return, when its field loses focus and before a sign-in starts; sliders when they
// are let go; colours once the colour panel rests; everything else at once. Secrets never show the
// stored value. An appearance plugin's settings (Customize) are tried on the whole app before they
// are kept (ADR-0046): the form shows the tried ones, and its sliders try while they are dragged.

import SwiftUI

struct PluginSettingsForm: View {
    var plugin: SourcePlugin

    @Environment(SourcesStore.self) private var sources

    var body: some View {
        Group {
            switch Result(catching: { try SchemaForm.fields(schemaJSON: sources.settingsSchema(of: plugin)) }) {
            case .success(let all):
                // Asked again with every change of the form: a key taken from one command changes
                // another's row.
                let keys = all.contains { $0.kind == .shortcut } ? sources.keySettings(of: plugin.id) : []
                let fields = SchemaForm.shown(all, keys: keys)
                ForEach(SchemaForm.groups(fields)) { group in
                    if let title = group.title {
                        SettingsHeading(title: Text(verbatim: title))
                    }
                    ForEach(group.fields) { field in
                        if group.title == nil || field.id != group.fields.first?.id {
                            SettingsDivider()
                        }
                        if field.kind == .shortcut {
                            if let row = keys.first(where: { $0.setting == field.key }) {
                                ShortcutKeyRow(plugin: plugin.id, field: field, keys: row.keys,
                                               titles: Self.titles(of: keys, in: fields))
                            }
                        } else {
                            SchemaFieldRow(plugin: plugin, field: field)
                        }
                    }
                }
            case .failure(let error):
                SettingsDivider()
                SettingsNote(text: Text("This plugin's settings could not be read: \(String(describing: error))"))
            }
        }
        .task(id: plugin.version) {
            await sources.loadSettingsSchema(of: plugin,
                                             language: SourcesStore.schemaLanguage(preferred: Bundle.main.preferredLocalizations))
        }
    }

    /// What the plugin calls each command: the title of the command's own setting.
    private static func titles(of keys: [KeySetting], in fields: [SchemaField]) -> [KeyCommand: String] {
        var titles: [KeyCommand: String] = [:]
        for key in keys {
            titles[key.keys.command] = fields.first { $0.key == key.setting }?.title
        }
        return titles
    }
}

/// One setting.
private struct SchemaFieldRow: View {
    var plugin: SourcePlugin
    var field: SchemaField

    @Environment(SourcesStore.self) private var sources
    @State private var text = ""
    @State private var number: Double = 0
    @State private var loaded = false
    @FocusState private var focused: Bool

    var body: some View {
        let current = SchemaForm.current(settingsJSON: sources.shownSettingsJSON(of: plugin), field: field)
        Group {
            switch field.kind {
            case .text(let secret, _):
                row {
                    textField(secret: secret)
                        .frame(width: 260)
                }
            case .toggle:
                SettingsToggleRow(title: Text(verbatim: field.title), help: field.help,
                                  isOn: Binding(get: { current?.boolValue ?? false }, set: { save(.bool($0)) }))
            case .integer(let low, let high, let step):
                let value = current?.doubleValue ?? low
                row {
                    HStack(spacing: Tokens.Space.s2) {
                        SchemaValue(text: Text(verbatim: "\(Int(value))"))
                        Stepper(value: Binding(get: { value }, set: { save(.number($0.rounded())) }),
                                in: low...Swift.max(low, high), step: step) {
                            Text(field.title)
                        }
                        .labelsHidden()
                    }
                }
            case .number(let low, let high, _):
                row {
                    TextField(field.title, value: $number, format: .number)
                        .textFieldStyle(.roundedBorder)
                        .labelsHidden()
                        .multilineTextAlignment(.trailing)
                        .frame(width: 120)
                        .onSubmit {
                            save(.number(Swift.min(Swift.max(number, low), Swift.max(low, high))))
                        }
                }
            case .slider(let low, let high, let step, let integer):
                row {
                    SchemaSlider(title: field.title, value: current?.doubleValue ?? low, range: low...high, step: step,
                                 integer: integer, live: sources.triesSettings(plugin.id)) { value in
                        save(.number(value))
                    }
                }
            case .choice(let options):
                let index = options.firstIndex { $0.value == current }
                row {
                    ChoiceMenu(label: Text(field.title),
                               selection: Binding<Int>(
                                   get: { index ?? -1 },
                                   set: { chosen in
                                       if options.indices.contains(chosen) { save(options[chosen].value) }
                                   }
                               ),
                               chosen: index.map { Text(options[$0].label) } ?? Text("Choose…"),
                               size: .small) {
                        if index == nil {
                            Text("Choose…").tag(-1)
                        }
                        ForEach(Array(options.enumerated()), id: \.offset) { index, option in
                            Text(option.label).tag(index)
                        }
                    }
                }
            case .color:
                row {
                    SchemaColorWell(title: field.title,
                                    rgb: current?.stringValue.flatMap(SchemaForm.rgb(hex:))) { rgb in
                        save(.string(SchemaForm.hex(rgb: rgb)))
                    }
                }
            case .checklist(let options):
                row(stacked: true) {
                    SchemaChecklist(options: options, value: current) { value in
                        save(value)
                    }
                }
            case .font(let presets):
                SchemaFontPicker(field: field, presets: presets, value: current?.stringValue ?? "") { value in
                    save(.string(value))
                }
            case .shortcut:
                // A row of its own (ShortcutKeyRow).
                EmptyView()
            }
        }
        .onAppear {
            guard !loaded else { return }
            loaded = true
            if case .text(let secret, _) = field.kind, !secret {
                text = current?.stringValue ?? ""
            }
            number = current?.doubleValue ?? 0
        }
        .onChange(of: focused) { _, isFocused in
            if !isFocused { sources.commitSettings(plugin.id) }
        }
        .onChange(of: current) { _, now in
            // Tried settings that go (Undo) show the kept ones again in the fields that hold a copy.
            guard sources.triesSettings(plugin.id), !focused else { return }
            if case .text(let secret, _) = field.kind, !secret {
                text = now?.stringValue ?? ""
            }
            number = now?.doubleValue ?? 0
        }
        .onDisappear { sources.commitSettings(plugin.id) }
    }

    /// The setting's name, with what the plugin says about it (where it gives an example address, for one),
    /// and its control at the end, or under them.
    private func row<Control: View>(stacked: Bool = false, @ViewBuilder _ control: () -> Control) -> some View {
        SettingsRow(title: Text(verbatim: field.title), help: field.help, stacked: stacked, control: control)
    }

    /// A text setting in a bordered field, so an empty one still shows where to type.
    @ViewBuilder private func textField(secret: Bool) -> some View {
        let binding = Binding(get: { text }, set: { value in
            text = value
            sources.editSetting(plugin.id, key: field.key, value: .string(value))
        })
        Group {
            if secret {
                SecureField(text: binding, prompt: nil) { Text(field.title) }
            } else {
                TextField(text: binding, prompt: nil) { Text(field.title) }
            }
        }
        .textFieldStyle(.roundedBorder)
        .labelsHidden()
        .focused($focused)
        .onSubmit { sources.commitSettings(plugin.id) }
    }

    private func save(_ value: JSONValue) {
        sources.setSetting(plugin.id, key: field.key, value: value)
    }
}

private extension SchemaField {
    /// What the plugin says about it.
    var help: Text? {
        guard let description, !description.isEmpty else { return nil }
        return Text(verbatim: description)
    }
}

/// A number beside its slider or stepper.
private struct SchemaValue: View {
    var text: Text
    @Environment(\.palette) private var palette

    var body: some View {
        text
            .lookFont(size: 13)
            .monospacedDigit()
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .frame(minWidth: 36, alignment: .trailing)
    }
}

/// A font (`"format": "font"`, ADR-0039): the font in use, shown in itself, opens a searchable list
/// of the presets and the families installed on this Mac (Jellyfesh adds none). A family the Mac
/// lacks says the system's font stands in for it.
private struct SchemaFontPicker: View {
    var field: SchemaField
    var presets: [SchemaField.Choice]
    var value: String
    var choose: (String) -> Void

    @State private var open = false
    @State private var query = ""
    @State private var installed: [String] = []

    var body: some View {
        let shown = FontChoices.title(of: value, presets: presets)
        VStack(alignment: .leading, spacing: 0) {
            SettingsRow(title: Text(verbatim: field.title), help: field.help) {
                Button {
                    open = true
                } label: {
                    HStack(spacing: PillSize.small.gap) {
                        Text(shown)
                            .font(sample(value))
                        Image(systemName: "chevron.up.chevron.down")
                            .font(.system(size: PillSize.small.chevron, weight: .semibold))
                            .accessibilityHidden(true)
                    }
                }
                .buttonStyle(.pillSmall)
                .accessibilityLabel(Text(field.title))
                .accessibilityValue(Text(shown))
                .popover(isPresented: $open, arrowEdge: .bottom) {
                    list
                }
            }
            if !installed.isEmpty && FontChoices.isMissing(value, presets: presets, installed: installed) {
                SettingsNote(text: Text("\(shown) isn’t on this device, so Jellyfesh uses the system font."))
            }
        }
        .task {
            installed = await Task.detached(priority: .userInitiated) { InstalledFonts.families() }.value
        }
    }

    private var list: some View {
        let presetValues = presets.compactMap(\.value.stringValue)
        let shownPresets = FontChoices.presets(presets, query: query)
        let families = FontChoices.families(installed: installed, presets: presetValues, query: query)
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            TextField("Search Fonts", text: $query)
                .textFieldStyle(.roundedBorder)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(shownPresets, id: \.self) { preset in
                        row(value: preset.value.stringValue ?? "", title: preset.label)
                    }
                    if !families.isEmpty {
                        Text("Fonts on This Device")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, Tokens.Space.s2)
                            .padding(.top, Tokens.Space.s2)
                            .accessibilityAddTraits(.isHeader)
                        ForEach(families, id: \.self) { family in
                            row(value: family, title: family)
                        }
                    }
                    if shownPresets.isEmpty && families.isEmpty {
                        Text("No Fonts Found")
                            .foregroundStyle(.secondary)
                            .padding(Tokens.Space.s2)
                    }
                }
            }
            .frame(width: 300, height: 340)
        }
        .padding(Tokens.Space.s3)
    }

    private func row(value: String, title: String) -> some View {
        Button {
            choose(value)
            open = false
            query = ""
        } label: {
            HStack(spacing: Tokens.Space.s2) {
                Text(title)
                    .font(sample(value))
                    .lineLimit(1)
                Spacer(minLength: Tokens.Space.s2)
                if value == self.value {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .accessibilityHidden(true)
                }
            }
            .padding(.horizontal, Tokens.Space.s2)
            .frame(minHeight: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(value == self.value ? [.isButton, .isSelected] : .isButton)
    }

    /// What a choice shows in: the family itself, a preset's design (Customize's ids), at 13 points.
    private func sample(_ value: String) -> Font {
        switch value {
        case "system", "": return .system(size: 13)
        case "rounded": return .system(size: 13, design: .rounded)
        case "serif": return .system(size: 13, design: .serif)
        case "mono": return .system(size: 13, design: .monospaced)
        default: return InstalledFonts.font(family: value, size: 13, weight: .regular) ?? .system(size: 13)
        }
    }
}

/// A number between two bounds: the value beside the slider, sent when the slider is let go, or
/// while it is dragged when the setting is tried (`live`, ADR-0046) so the whole app follows it.
private struct SchemaSlider: View {
    var title: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double?
    var integer: Bool
    var live = false
    var onCommit: (Double) -> Void

    @State private var draft: Double?
    /// The value sent, shown until the core reports it.
    @State private var sent: Double?
    /// When a live slider last sent: a value at most every 80 ms while it is dragged.
    @State private var liveSent = Date.distantPast

    var body: some View {
        let shown = draft ?? sent ?? value
        HStack(spacing: Tokens.Space.s2) {
            slider
                .labelsHidden()
                .frame(width: 180)
            SchemaValue(text: Text(shown, format: .number.precision(
                .fractionLength(SchemaForm.fractionDigits(step: step, integer: integer)))))
        }
        .onChange(of: value) { _, _ in
            sent = nil
        }
    }

    @ViewBuilder private var slider: some View {
        let binding = Binding(get: { Swift.min(Swift.max(draft ?? sent ?? value, range.lowerBound), range.upperBound) },
                              set: { moved in
                                  draft = moved
                                  sendLive(moved)
                              })
        if let step, step > 0 {
            Slider(value: binding, in: range, step: step, onEditingChanged: finish)
                .accessibilityLabel(Text(title))
        } else {
            Slider(value: binding, in: range, onEditingChanged: finish)
                .accessibilityLabel(Text(title))
        }
    }

    private func finish(_ editing: Bool) {
        guard !editing, let chosen = draft else { return }
        let committed = integer ? chosen.rounded() : chosen
        draft = nil
        liveSent = .distantPast
        if committed != value && committed != sent {
            sent = committed
            onCommit(committed)
        }
    }

    /// A tried setting follows the slider while it moves.
    private func sendLive(_ moved: Double) {
        guard live else { return }
        let now = Date()
        guard now.timeIntervalSince(liveSent) >= 0.08 else { return }
        let value = integer ? moved.rounded() : moved
        guard value != (sent ?? self.value) else { return }
        liveSent = now
        sent = value
        onCommit(value)
    }
}

/// `#RRGGBB` in a colour well. The colour panel reports every move; the setting is sent once it
/// rests for a moment.
private struct SchemaColorWell: View {
    var title: String
    var rgb: UInt32?
    var onCommit: (UInt32) -> Void

    @State private var draft: UInt32?

    var body: some View {
        ColorPicker(selection: Binding(get: { Self.color(draft ?? rgb ?? 0x80_80_80) },
                                       set: { draft = Self.rgb(of: $0) }),
                    supportsOpacity: false) {
            Text(title)
        }
        .labelsHidden()
        .task(id: draft) {
            guard let chosen = draft, chosen != rgb else { return }
            try? await Task.sleep(nanoseconds: 300_000_000)
            guard !Task.isCancelled else { return }
            onCommit(chosen)
        }
        .onChange(of: rgb) { _, now in
            // The core has it: show what it reports again.
            if now == draft { draft = nil }
        }
    }

    private static func color(_ rgb: UInt32) -> CGColor {
        CGColor(srgbRed: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
                blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }

    private static func rgb(of color: CGColor) -> UInt32? {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let srgb = color.converted(to: space, intent: .defaultIntent, options: nil),
              let parts = srgb.components, parts.count >= 3
        else { return nil }
        return SchemaForm.rgb(red: Double(parts[0]), green: Double(parts[1]), blue: Double(parts[2]))
    }
}

/// An ordered checklist: every choice with a checkbox, the shown ones first in their order, each
/// moved up or down with its buttons.
private struct SchemaChecklist: View {
    var options: [SchemaField.Choice]
    var value: JSONValue?
    var onChange: (JSONValue) -> Void

    var body: some View {
        let rows = SchemaForm.checklistRows(options: options, value: value)
        let shown = rows.filter { $0.shown }.count
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            ForEach(Array(rows.enumerated()), id: \.element.choice) { index, row in
                HStack(spacing: Tokens.Space.s2) {
                    Toggle(row.choice.label, isOn: Binding(get: { row.shown }, set: { on in
                        onChange(SchemaForm.checklistValue(options: options, value: value, item: row.choice.value,
                                                           shown: on))
                    }))
                    .toggleStyle(.checkbox)
                    Spacer(minLength: 0)
                    if row.shown {
                        move(row.choice, by: -1, symbol: "chevron.up", label: "Move Up")
                            .disabled(index == 0)
                        move(row.choice, by: 1, symbol: "chevron.down", label: "Move Down")
                            .disabled(index == shown - 1)
                    }
                }
            }
        }
    }

    private func move(_ choice: SchemaField.Choice, by offset: Int, symbol: String,
                      label: LocalizedStringKey) -> some View {
        Button {
            onChange(SchemaForm.checklistValue(options: options, value: value, moving: choice.value, by: offset))
        } label: {
            Image(systemName: symbol)
        }
        .buttonStyle(IconButtonStyle(.small))
        .accessibilityLabel(Text(label))
        .help(Text(label))
    }
}
