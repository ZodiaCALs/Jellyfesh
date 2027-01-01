// The fonts to choose from (ADR-0039): the presets a setting has, then the families installed on this Mac, each name in
// its own font, with a field to search them. Customize's Typeface and the lyrics' Font (ADR-0059) have the same list, in
// a popover at their row; the lyrics' menu has it in place of its rows.

import SwiftUI

struct FontList: View {
    var presets: [SchemaField.Choice]
    var installed: [String]
    /// The value chosen: a preset's, or a family's name.
    var value: String
    var choose: (String) -> Void

    @Environment(\.palette) private var palette
    @State private var query = ""
    /// The one the arrow keys are at, by its value.
    @State private var at: String?
    @FocusState private var typing: Bool

    var body: some View {
        let list = FontChoices.list(presets: presets, installed: installed, query: query)
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            TextField("Search Fonts", text: $query)
                .textFieldStyle(.roundedBorder)
                .focused($typing)
                // The arrows, where the field keeps them from its surroundings.
                .onMoveCommand { direction in
                    if direction == .down || direction == .up { _ = go(by: direction == .down ? 1 : -1, in: list.values) }
                }
                .onSubmit {
                    // Return takes the one the arrows are at, or the first that was found.
                    if let chosen = at ?? (query.isEmpty ? nil : list.values.first) { choose(chosen) }
                }
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(list.presets, id: \.self) { preset in
                            let value = preset.value.stringValue ?? ""
                            row(value: value, title: preset.label)
                                .id(value)
                        }
                        if !list.families.isEmpty {
                            Text("Fonts on This Device")
                                .lookFont(size: 12, weight: .semibold)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                                .padding(.horizontal, Tokens.Space.s2)
                                .padding(.top, Tokens.Space.s3)
                                .padding(.bottom, Tokens.Space.s1)
                                .accessibilityAddTraits(.isHeader)
                            ForEach(list.families, id: \.self) { family in
                                row(value: family, title: family)
                                    .id(family)
                            }
                        }
                        if list.values.isEmpty {
                            Text("No Fonts Found")
                                .lookFont(size: 13)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                                .padding(Tokens.Space.s2)
                        }
                    }
                }
                .clearScrollTrack()
                // At the one in use, which may be far down, once the Mac's fonts are known.
                .onChange(of: installed.isEmpty, initial: true) { reader.scrollTo(value, anchor: .center) }
                .onChange(of: at) { _, row in
                    if let row { reader.scrollTo(row) }
                }
            }
        }
        .onKeyPress(.downArrow) { go(by: 1, in: list.values) }
        .onKeyPress(.upArrow) { go(by: -1, in: list.values) }
        .onChange(of: query) { at = nil }
        .task { typing = true }
    }

    private func go(by step: Int, in values: [String]) -> KeyPress.Result {
        guard !values.isEmpty else { return .ignored }
        let from = at ?? value
        let index = values.firstIndex(of: from).map { $0 + step } ?? (step > 0 ? 0 : values.count - 1)
        at = values[min(max(index, 0), values.count - 1)]
        return .handled
    }

    private func row(value: String, title: String) -> some View {
        FontRow(title: title, value: value, chosen: value == self.value, marked: value == at) { choose(value) }
    }

    /// What a choice shows in: the family itself, a preset's design (Customize's ids), at 13 points.
    static func sample(_ value: String) -> Font {
        switch value {
        case "system", "": return .system(size: 13)
        case "rounded": return .system(size: 13, design: .rounded)
        case "serif": return .system(size: 13, design: .serif)
        case "mono": return .system(size: 13, design: .monospaced)
        default: return InstalledFonts.font(family: value, size: 13, weight: .regular) ?? .system(size: 13)
        }
    }
}

private struct FontRow: View {
    var title: String
    var value: String
    var chosen: Bool
    /// The arrow keys are at it.
    var marked: Bool
    var choose: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @State private var hovering = false

    var body: some View {
        Button(action: choose) {
            HStack(spacing: Tokens.Space.s2) {
                Text(title)
                    .font(FontList.sample(value))
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .lineLimit(1)
                Spacer(minLength: Tokens.Space.s2)
                if chosen {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(palette[Tokens.Accent.accentText])
                        .accessibilityHidden(true)
                }
            }
            .padding(.horizontal, Tokens.Space.s2)
            .frame(minHeight: 28)
            .background {
                RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rSm), style: .continuous)
                    .fill(palette[marked ? Tokens.Ink.ink10 : Tokens.Ink.ink06])
                    .opacity(marked || hovering ? 1 : 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
    }
}

/// A row that chooses a font from that list, in a popover at its button, which shows the name in use in its own font.
struct FontPickerRow: View {
    var title: Text
    var help: Text?
    var presets: [SchemaField.Choice]
    var value: String
    var choose: (String) -> Void

    @State private var open = false
    @State private var installed: [String] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsRow(title: title, help: help) {
                FontButton(shown: FontChoices.title(of: value, presets: presets), value: value,
                           symbol: "chevron.up.chevron.down", size: .regular) {
                    open = true
                }
                .accessibilityLabel(title)
                .popover(isPresented: $open, arrowEdge: .bottom) {
                    FontList(presets: presets, installed: installed, value: value) { chosen in
                        choose(chosen)
                        open = false
                    }
                    .frame(width: 300, height: 380)
                    .padding(Tokens.Space.s3)
                }
                .layoutPriority(1)
            }
            FontMissing(value: value, presets: presets, installed: installed)
        }
        .task { installed = await InstalledFonts.all() }
    }
}

/// The name of the font in use, in its own font, on a pill that opens the list.
struct FontButton: View {
    var shown: String
    var value: String
    var symbol: String
    var size = PillSize.small
    var open: () -> Void

    var body: some View {
        Button(action: open) {
            HStack(spacing: size.gap) {
                // A long name ends in an ellipsis.
                AtMost(width: 190) {
                    Text(shown)
                        .font(FontList.sample(value))
                }
                Image(systemName: symbol)
                    .font(.system(size: size.chevron, weight: .semibold))
                    .accessibilityHidden(true)
            }
        }
        .buttonStyle(PillButtonStyle(size: size))
        .accessibilityValue(Text(shown))
    }
}

/// A font that was chosen on another device, or is gone from this one.
struct FontMissing: View {
    var value: String
    var presets: [SchemaField.Choice]
    var installed: [String]

    var body: some View {
        if !installed.isEmpty && FontChoices.isMissing(value, presets: presets, installed: installed) {
            let shown = FontChoices.title(of: value, presets: presets)
            SettingsNote(text: Text("\(shown) isn’t on this device, so Jellyfesh uses the system font."))
        }
    }
}
