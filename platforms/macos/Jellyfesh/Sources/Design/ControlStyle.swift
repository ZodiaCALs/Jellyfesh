// Control style D, "Blend" (docs/design-controls.md, design/canvas/Controls-D.dc.html): every icon
// button of the app is a circle and every segmented control a capsule in a capsule, in the sizes of
// ButtonSizes.swift; the labelled buttons are in PillStyle.swift and the scrubber in SeekBar.swift.
//
// Misty rules kept: one accent fill per view (the play button, COL-04); accent-soft only behind
// accent glyphs (COL-06); Spring only for presses (MOT-05).

import SwiftUI

/// What an icon button stands on.
enum ButtonBacking {
    /// Nothing until the pointer is over it: in a bar or a row, which is the surface.
    case none
    /// What the pills beside it have (ButtonGround.swift).
    case pill
    /// A Mist surface of its own: on a cover.
    case surface
    /// Veil: on Now Playing's stage, over the backdrop.
    case veil
    /// White on a little white: on the dark plate of Desktop Lyrics, in either appearance.
    case plate
}

/// An icon button: a glyph in a circle, in one of the sizes the app has (CircleSize). Rest, hover
/// (a soft fill), pressed (92 %), disabled (40 %).
struct IconButtonStyle: ButtonStyle {
    /// The circle's diameter and its glyph's size.
    var side: CGFloat
    var glyph: CGFloat
    /// Full ink at rest, for what a bar is there for (previous and next); else the pointer brings it.
    var prominent: Bool
    var backing: ButtonBacking
    /// Its label is a spinner: disabled, but not dimmed.
    var busy: Bool

    init(_ size: CircleSize = .large, prominent: Bool = false, backing: ButtonBacking = .none, busy: Bool = false) {
        self.init(side: size.side, glyph: size.glyph, prominent: prominent, backing: backing, busy: busy)
    }

    /// The mini player's, whose sizes are the core's (ADR-0049).
    init(side: CGFloat, glyph: CGFloat, prominent: Bool = false, backing: ButtonBacking = .none, busy: Bool = false) {
        self.side = side
        self.glyph = glyph
        self.prominent = prominent
        self.backing = backing
        self.busy = busy
    }

    func makeBody(configuration: Configuration) -> some View {
        IconButtonBody(configuration: configuration, side: side, glyph: glyph, prominent: prominent, backing: backing,
                       isOn: nil, busy: busy)
    }
}

/// A toggle (shuffle, repeat, lyrics): accent glyph on an accent-soft circle while on.
struct ToggleButtonStyle: ButtonStyle {
    var isOn: Bool
    var size = CircleSize.large
    var backing = ButtonBacking.none

    func makeBody(configuration: Configuration) -> some View {
        IconButtonBody(configuration: configuration, side: size.side, glyph: size.glyph, prominent: false,
                       backing: backing, isOn: isOn, busy: false)
    }
}

private struct IconButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let side: CGFloat
    let glyph: CGFloat
    let prominent: Bool
    let backing: ButtonBacking
    let isOn: Bool?
    let busy: Bool
    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.effects) private var effects

    var body: some View {
        configuration.label
            .labelStyle(.iconOnly)
            .modifier(IconFace(side: side, glyph: glyph, prominent: prominent, backing: backing, isOn: isOn,
                               hovering: hovering && isEnabled, pressed: configuration.isPressed))
            .scaleEffect(configuration.isPressed ? 0.92 : 1)
            .animation(Motion.unless(effects.reduceMotion, Motion.press), value: configuration.isPressed)
            .animation(Motion.unless(effects.reduceMotion, Motion.hover), value: hovering)
            .onHover { hovering = $0 }
            .opacity(isEnabled || busy ? 1 : 0.4)
    }
}

/// The circle around a glyph, a button's or a menu's, in each state.
private struct IconFace: ViewModifier {
    var side: CGFloat
    var glyph: CGFloat
    var prominent: Bool
    var backing: ButtonBacking
    var isOn: Bool?
    var hovering: Bool
    var pressed: Bool
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        let shape = Circle()
        let face = content
            // A small glyph's strokes are a little heavier, so they read as the large ones do.
            .font(.system(size: glyph, weight: glyph < 16 ? .medium : .regular))
            .foregroundStyle(ink)
            .frame(width: side, height: side)
            .background(shape.fill(fill))
        return Group {
            switch backing {
            case .none:
                face
            case .pill:
                face.modifier(ButtonBase(shape: shape, filled: isOn != true))
            case .surface:
                face.modifier(ButtonBase(shape: shape, on: .page))
            case .veil:
                face.modifier(ButtonBase(shape: shape, on: .stage))
            case .plate:
                face.background(shape.fill(Color.white.opacity(0.18)))
            }
        }
        .contentShape(shape)
        .contentShape(.focusEffect, shape)
    }

    private var ink: Color {
        if backing == .plate { return .white }
        if isOn == true { return palette[Tokens.Accent.accentText] }
        if prominent || backing != .none || hovering || pressed { return palette[Tokens.Ink.ink90] }
        return palette[Tokens.Ink.ink70]
    }

    private var fill: Color {
        if backing == .plate { return Color.white.opacity(pressed ? 0.3 : (hovering ? 0.18 : 0)) }
        if isOn == true { return palette[Tokens.Accent.accentSoft] }
        if pressed { return palette[Tokens.Ink.ink10] }
        if hovering { return palette[Tokens.Ink.ink06] }
        return .clear
    }
}

/// A menu behind an icon button (More, the device button): the button is the app's, the menu that
/// opens the system's.
struct IconMenu<Items: View>: View {
    var symbol: String
    var size: CircleSize
    var prominent = false
    var backing = ButtonBacking.none
    /// What VoiceOver reads.
    var label: Text
    /// The tooltip, when it says something else than the label (the device in use).
    var tip: Text? = nil
    @ViewBuilder var items: Items

    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Menu {
            items
        } label: {
            Image(systemName: symbol)
                .modifier(IconFace(side: size.side, glyph: size.glyph, prominent: prominent, backing: backing,
                                   isOn: nil, hovering: hovering && isEnabled, pressed: false))
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .opacity(isEnabled ? 1 : 0.4)
        .onHover { hovering = $0 }
        .accessibilityLabel(label)
        .help(tip ?? label)
    }
}

/// The one accent-filled action on Now Playing: play and pause. Hover adds a soft halo; a press
/// darkens and scales to 92 %.
struct PlayButtonStyle: ButtonStyle {
    var size: CGFloat = 60
    /// Its glyph's size; nil, two fifths of the circle.
    var glyph: CGFloat? = nil

    func makeBody(configuration: Configuration) -> some View {
        PlayButtonBody(configuration: configuration, size: size, glyph: glyph ?? size * 0.4)
    }
}

private struct PlayButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let size: CGFloat
    let glyph: CGFloat
    @State private var hovering = false
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        configuration.label
            .labelStyle(.iconOnly)
            .font(.system(size: glyph, weight: .semibold))
            .foregroundStyle(palette[Tokens.Accent.onAccent])
            .frame(width: size, height: size)
            .background(
                Circle().fill(palette[configuration.isPressed
                    ? Tokens.Accent.accentPress
                    : (hovering ? Tokens.Accent.accentHover : Tokens.Accent.accent)])
            )
            .background(
                Circle()
                    .fill(palette[Tokens.Accent.accentSoft])
                    .padding(hovering && !configuration.isPressed ? -6 : 0)
            )
            .contentShape(Circle())
            .scaleEffect(configuration.isPressed ? 0.92 : 1)
            .animation(Motion.unless(effects.reduceMotion, Motion.press), value: configuration.isPressed)
            .animation(Motion.unless(effects.reduceMotion, Motion.hover), value: hovering)
            .onHover { hovering = $0 }
    }
}

/// Misty's segmented control: a quiet capsule track with the chosen segment raised on Cloud, a
/// capsule 3 pt inside it all round, as on the web: the corners nest and stay on the radius scale
/// (Misty SHP-01, SHP-03). It stands where the system's segmented picker would.
struct SegmentedControl<Value: Hashable>: View {
    struct Option: Identifiable {
        var value: Value
        var title: Text
        var id: Value { value }

        init(value: Value, title: LocalizedStringKey) {
            self.value = value
            self.title = Text(title)
        }

        /// Words that are in the person's language already.
        init(value: Value, verbatim: String) {
            self.value = value
            self.title = Text(verbatim: verbatim)
        }
    }

    @Binding var selection: Value
    var options: [Option]
    var label: LocalizedStringKey
    var size = SegmentSize.regular
    @Namespace private var namespace
    @Environment(\.effects) private var effects
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        HStack(spacing: 0) {
            ForEach(options) { option in
                Segment(title: option.title, selected: option.value == selection, size: size, namespace: namespace) {
                    withAnimation(Motion.unless(effects.reduceMotion, Motion.move)) {
                        selection = option.value
                    }
                }
            }
        }
        .padding(SegmentSize.inset)
        .modifier(SegmentTrack(size: size))
        .fixedSize()
        .opacity(isEnabled ? 1 : 0.4)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(label))
    }
}

/// One of a segmented control's words, on the raised thumb while it is the choice.
private struct Segment: View {
    var title: Text
    var selected: Bool
    var size: SegmentSize
    var namespace: Namespace.ID
    var choose: () -> Void

    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        Button(action: choose) {
            title
                .lookFont(size: SegmentSize.text, weight: .semibold)
                .lineLimit(1)
                .foregroundStyle(palette[selected || hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink70])
                .padding(.horizontal, SegmentSize.padding)
                .frame(height: size.thumb)
                .background {
                    if selected {
                        SegmentThumb()
                            .matchedGeometryEffect(id: "selection", in: namespace)
                    }
                }
                .contentShape(Rectangle())
                .contentShape(.focusEffect, Capsule())
        }
        .buttonStyle(SegmentStyle())
        .onHover { hovering = $0 }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The raised capsule under the chosen one of a segmented control's words, or of the pill tabs. Its fill and its
/// shadow are drawn as one, as a page's buttons are (ButtonBase): apart, the fill was drawn in part or not at
/// all in a page that scrolls, on macOS 15, over a whole shadow.
struct SegmentThumb: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Capsule()
            .fill(palette[Tokens.Glass.cloud])
            .elevation(Tokens.Elevation.shadow1)
            .compositingGroup()
    }
}

/// A segment draws its own states; the control dims as a whole while it is disabled.
private struct SegmentStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// The segments' track: quiet ink on a page, the same on Veil over Now Playing's backdrop.
private struct SegmentTrack: ViewModifier {
    var size: SegmentSize
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        let shape = Capsule()
        let track = content.background(shape.fill(palette[Tokens.Ink.ink06]))
        return Group {
            switch size {
            case .regular:
                track.overlay(shape.strokeBorder(palette[Tokens.Line.lineSoft], lineWidth: 1))
            case .bar:
                track
                    .glass(.veil, in: shape)
                    .elevation(Tokens.Elevation.shadow1)
            }
        }
    }
}

/// The pointing hand over what a click acts on without looking like a button (a lyric line).
private struct PointingHand: ViewModifier {
    @State private var shown = false

    func body(content: Content) -> some View {
        if #available(macOS 15.0, *) {
            content.pointerStyle(.link)
        } else {
            content
                .onHover { show($0) }
                .onDisappear { show(false) }
        }
    }

    private func show(_ hand: Bool) {
        guard hand != shown else { return }
        shown = hand
        if hand { NSCursor.pointingHand.push() } else { NSCursor.pop() }
    }
}

extension View {
    func pointingHand() -> some View {
        modifier(PointingHand())
    }
}

/// A section heading on library pages (`type-roles.section`).
struct SectionTitle: View {
    private let text: Text
    @Environment(\.palette) private var palette

    init(_ title: LocalizedStringKey) {
        text = Text(title)
    }

    /// A title in a source's own words (a Discover shelf), shown as it is.
    init(verbatim title: String) {
        text = Text(verbatim: title)
    }

    var body: some View {
        text
            .typography(Tokens.TypeRoles.section)
            .foregroundStyle(palette[Tokens.Ink.ink90])
            .accessibilityAddTraits(.isHeader)
    }
}
