// A searchable list of fonts, each name in its own (ADR-0039): the presets a setting has, then the families installed on
// this Mac. For Customize's Typeface and for the lyrics' font (ADR-0059).

import SwiftUI

struct FontList: View {
    var presets: [SchemaField.Choice]
    var installed: [String]
    /// The value chosen: a preset's, or a family's name.
    var value: String
    var choose: (String) -> Void

    @Environment(\.palette) private var palette
    @State private var query = ""

    var body: some View {
        let presetValues = presets.compactMap(\.value.stringValue)
        let shownPresets = FontChoices.presets(presets, query: query)
        let families = FontChoices.families(installed: installed, presets: presetValues, query: query)
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            TextField("Search Fonts", text: $query)
                .textFieldStyle(.roundedBorder)
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(shownPresets, id: \.self) { preset in
                            row(value: preset.value.stringValue ?? "", title: preset.label)
                        }
                        if !families.isEmpty {
                            Text("Fonts on This Device")
                                .lookFont(size: 12, weight: .semibold)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                                .padding(.horizontal, Tokens.Space.s2)
                                .padding(.top, Tokens.Space.s3)
                                .padding(.bottom, Tokens.Space.s1)
                                .accessibilityAddTraits(.isHeader)
                            ForEach(families, id: \.self) { family in
                                row(value: family, title: family)
                                    .id(family)
                            }
                        }
                        if shownPresets.isEmpty && families.isEmpty {
                            Text("No Fonts Found")
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                                .padding(Tokens.Space.s2)
                        }
                    }
                }
                // At the one in use, which may be far down.
                .onAppear { reader.scrollTo(value, anchor: .center) }
            }
        }
    }

    private func row(value: String, title: String) -> some View {
        Button {
            choose(value)
        } label: {
            HStack(spacing: Tokens.Space.s2) {
                Text(title)
                    .font(Self.sample(value))
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .lineLimit(1)
                Spacer(minLength: Tokens.Space.s2)
                if value == self.value {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(palette[Tokens.Accent.accentText])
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
