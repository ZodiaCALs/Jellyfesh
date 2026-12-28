// The app's labelled buttons: a capsule in one of three sizes (ButtonSizes.swift) on a surface of
// its own, or filled with the accent for the one main action of a view (COL-04). A button that
// opens a menu (PillMenu) and a choice among a few (ChoiceMenu) are the same capsule with a
// chevron, so the system's bordered buttons and pop-up buttons stand nowhere between the app's own
// (docs/macos.md, "Buttons"); the menus that open are the system's.

import SwiftUI

/// The capsule around a button's words or a menu's, in each state.
private struct PillFace: ViewModifier {
    var size: PillSize
    var prominent = false
    /// It removes or deletes something: its words take the danger colour.
    var destructive = false
    /// A button that switches something is on: accent words on the accent's soft fill.
    var isOn = false
    var hovering = false
    var pressed = false
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        let shape = Capsule()
        let words = content
            .labelStyle(PillLabelStyle(gap: size.gap))
            .lookFont(size: size.text, weight: .semibold)
            .lineLimit(1)
            .foregroundStyle(ink)
            .padding(.horizontal, size.padding)
            .frame(minWidth: size.minWidth, minHeight: size.height)
            .background(shape.fill(fill))
        return Group {
            if prominent {
                words
            } else {
                switch size {
                case .regular:
                    words.surface(in: shape)
                case .small:
                    // It stands on a card, a row or a notice, which is a surface already.
                    words.overlay(shape.strokeBorder(palette[Tokens.Line.lineSoft], lineWidth: 1))
                case .bar:
                    words
                        .glass(.veil, in: shape)
                        .elevation(Tokens.Elevation.shadow1)
                }
            }
        }
        .contentShape(shape)
        .contentShape(.focusEffect, shape)
    }

    private var ink: Color {
        if prominent { return palette[Tokens.Accent.onAccent] }
        if isOn { return palette[Tokens.Accent.accentText] }
        return palette[destructive ? Tokens.Semantic.danger : Tokens.Ink.ink90]
    }

    private var fill: Color {
        if prominent {
            return palette[pressed ? Tokens.Accent.accentPress : (hovering ? Tokens.Accent.accentHover : Tokens.Accent.accent)]
        }
        if isOn { return palette[Tokens.Accent.accentSoft] }
        if size == .small { return palette[hovering || pressed ? Tokens.Ink.ink10 : Tokens.Ink.ink06] }
        return hovering || pressed ? palette[Tokens.Ink.ink06] : .clear
    }
}

/// An icon and its words, the same distance apart in every pill.
private struct PillLabelStyle: LabelStyle {
    var gap: CGFloat

    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: gap) {
            configuration.icon
            configuration.title
        }
    }
}

/// The app's labelled button: hover, a press to 96 %, and 40 % while it is disabled.
struct PillButtonStyle: ButtonStyle {
    var size = PillSize.regular
    var prominent = false
    /// For a button that switches something (PillToggleStyle).
    var isOn = false

    func makeBody(configuration: Configuration) -> some View {
        PillButtonBody(configuration: configuration, size: size, prominent: prominent, isOn: isOn)
    }
}

private struct PillButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let size: PillSize
    let prominent: Bool
    let isOn: Bool
    @State private var hovering = false
    @Environment(\.effects) private var effects
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        configuration.label
            .modifier(PillFace(size: size, prominent: prominent, destructive: configuration.role == .destructive,
                               isOn: isOn, hovering: hovering && isEnabled, pressed: configuration.isPressed))
            .scaleEffect(configuration.isPressed ? 0.96 : 1)
            .opacity(isEnabled ? 1 : 0.4)
            .animation(Motion.unless(!effects.animates, Motion.press), value: configuration.isPressed)
            .animation(Motion.unless(!effects.animates, Motion.hover), value: hovering)
            .onHover { hovering = $0 }
    }
}

extension ButtonStyle where Self == PillButtonStyle {
    /// An action of a page, a sheet, an empty page or a settings card's row.
    static var pill: PillButtonStyle { PillButtonStyle() }
    /// The view's one main action, filled with the accent.
    static var pillProminent: PillButtonStyle { PillButtonStyle(prominent: true) }
    /// An action in a list row, a notice or a heading, or in one of the system's grouped forms.
    static var pillSmall: PillButtonStyle { PillButtonStyle(size: .small) }
    /// The main action of a notice or a grouped form.
    static var pillSmallProminent: PillButtonStyle { PillButtonStyle(size: .small, prominent: true) }
}

/// A switch drawn as a small pill: the accent's soft fill while it is on.
struct PillToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button {
            configuration.isOn.toggle()
        } label: {
            configuration.label
        }
        .buttonStyle(PillButtonStyle(size: .small, isOn: configuration.isOn))
        .accessibilityAddTraits(configuration.isOn ? .isSelected : [])
        .accessibilityValue(configuration.isOn ? Text("On") : Text("Off"))
    }
}

/// A menu behind a pill: its words and a chevron.
struct PillMenu<Items: View, Words: View>: View {
    var size = PillSize.regular
    /// The pill shows what is chosen (two chevrons, as a pop-up button's) instead of naming a list.
    var choice = false
    @ViewBuilder var items: Items
    @ViewBuilder var words: Words

    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Menu {
            items
        } label: {
            HStack(spacing: size.gap) {
                words
                Image(systemName: choice ? "chevron.up.chevron.down" : "chevron.down")
                    .font(.system(size: size.chevron, weight: .semibold))
                    .accessibilityHidden(true)
            }
            .modifier(PillFace(size: size, hovering: hovering && isEnabled))
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .opacity(isEnabled ? 1 : 0.4)
        .onHover { hovering = $0 }
    }
}

/// One of a few, chosen from a menu: a pill with the chosen one's words, and the menu's checkmark at
/// it. It stands where the system's pop-up button would.
struct ChoiceMenu<Value: Hashable, Options: View>: View {
    /// What is chosen, for VoiceOver.
    var label: Text
    @Binding var selection: Value
    /// The chosen one's words.
    var chosen: Text
    var size = PillSize.regular
    /// The choices, each tagged with its value.
    @ViewBuilder var options: Options

    /// Longer words (a device's name) end in an ellipsis.
    private static var widest: CGFloat { 260 }

    var body: some View {
        PillMenu(size: size, choice: true) {
            Picker(selection: $selection) {
                options
            } label: {
                label
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } words: {
            AtMost(width: Self.widest) {
                chosen
            }
        }
        .accessibilityLabel(label)
        .accessibilityValue(chosen)
    }
}

/// Its content at its own width, but never wider than `width`: a frame with a largest width would
/// let a label that asks for its ideal size run past it.
struct AtMost: Layout {
    var width: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let limit = min(proposal.width ?? width, width)
        return subviews.first?.sizeThatFits(ProposedViewSize(width: limit, height: proposal.height)) ?? .zero
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

/// A web page to open, as a pill: the system's own link keeps the look of a word in a text.
struct PillLink: View {
    var title: LocalizedStringKey
    var destination: URL
    var size = PillSize.small
    @Environment(\.openURL) private var openURL

    init(_ title: LocalizedStringKey, destination: URL, size: PillSize = .small) {
        self.title = title
        self.destination = destination
        self.size = size
    }

    var body: some View {
        Button(title) {
            openURL(destination)
        }
        .buttonStyle(PillButtonStyle(size: size))
        .accessibilityRemoveTraits(.isButton)
        .accessibilityAddTraits(.isLink)
        .help(Text(verbatim: destination.absoluteString))
    }
}

/// Pills left to right, going on in a new row where the offered width ends.
struct PillRow: Layout {
    var spacing: CGFloat = Tokens.Space.s2

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(subviews: subviews, width: proposal.width ?? .infinity)
        let width = rows.map(\.width).max() ?? 0
        let height = rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(rows.count - 1, 0))
        return CGSize(width: proposal.width ?? width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(subviews: subviews, width: bounds.width) {
            for item in row.items {
                subviews[item.index].place(at: CGPoint(x: bounds.minX + item.x, y: y), anchor: .topLeading,
                                           proposal: .unspecified)
            }
            y += row.height + spacing
        }
    }

    private struct Row {
        var items: [(index: Int, x: CGFloat)] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func arrange(subviews: Subviews, width: CGFloat) -> [Row] {
        var rows: [Row] = []
        var row = Row()
        var x: CGFloat = 0
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(.unspecified)
            if x > 0, x + size.width > width {
                rows.append(row)
                row = Row()
                x = 0
            }
            row.items.append((index, x))
            row.width = x + size.width
            row.height = max(row.height, size.height)
            x += size.width + spacing
        }
        if !row.items.isEmpty { rows.append(row) }
        return rows
    }
}
