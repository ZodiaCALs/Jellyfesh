// Choices shown as small pictures of what they do (Theme, Navigation, Now Playing Backdrop, the mini
// player's Layout), and the small window those pictures are drawn with.

import SwiftUI

/// The choices as pictures in a row, each with its name under it; the chosen one has an accent ring.
struct PictureChoices<Value: Hashable, Picture: View>: View {
    /// What they choose, for VoiceOver.
    var label: LocalizedStringKey
    var options: [Value]
    var selection: Value
    var title: (Value) -> Text
    /// The choices that carry the Pro badge.
    var badged: (Value) -> Bool = { _ in false }
    var choose: (Value) -> Void
    @ViewBuilder var picture: (Value) -> Picture

    @Environment(\.palette) private var palette

    var body: some View {
        HStack(alignment: .top, spacing: Tokens.Space.s3) {
            ForEach(options, id: \.self) { option in
                let chosen = option == selection
                Button {
                    choose(option)
                } label: {
                    VStack(spacing: Tokens.Space.s1) {
                        picture(option)
                            .frame(width: 72, height: 48)
                            // The picture's corners nest 4 pt inside the ring's, on the radius scale.
                            .clipShape(RoundedRectangle(cornerRadius: Tokens.Radius.rMd, style: .continuous))
                            .padding(4)
                            .overlay {
                                RoundedRectangle(cornerRadius: Tokens.Radius.rLg, style: .continuous)
                                    .strokeBorder(palette[chosen ? Tokens.Accent.accent : Tokens.Line.lineSoft],
                                                  lineWidth: chosen ? 2 : 1)
                            }
                            .overlay(alignment: .topTrailing) {
                                if badged(option) {
                                    ProBadge()
                                        .offset(x: 4, y: -4)
                                }
                            }
                        title(option)
                            .lookFont(size: 11, weight: chosen ? .semibold : .regular)
                            .foregroundStyle(palette[chosen ? Tokens.Accent.accentText : Tokens.Ink.ink70])
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(title(option))
                .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(label))
    }
}

/// The app's window in one appearance, drawn small: the field, the panel with the places, lines of
/// text and the accent.
struct WindowSketch: View {
    var palette: Palette
    /// Where the places are, drawn in; nil leaves the panel plain (the theme's pictures).
    var navigation: NavigationOption? = nil

    var body: some View {
        Group {
            switch navigation ?? .sidebar {
            case .sidebar:
                HStack(spacing: 0) {
                    panel
                        .frame(width: 18)
                        .overlay(alignment: .top) {
                            if navigation != nil {
                                VStack(alignment: .leading, spacing: 4) {
                                    ForEach(0..<4, id: \.self) { row in
                                        mark(width: row == 0 ? 11 : 9, chosen: row == 0)
                                    }
                                }
                                .padding(.top, 8)
                            }
                        }
                    page
                }
            case .rail:
                HStack(spacing: 0) {
                    panel
                        .frame(width: 9)
                        .overlay(alignment: .top) {
                            VStack(spacing: 4) {
                                ForEach(0..<4, id: \.self) { row in
                                    mark(width: 3, chosen: row == 0)
                                }
                            }
                            .padding(.top, 8)
                        }
                    page
                }
            case .topBar:
                VStack(spacing: 0) {
                    panel
                        .frame(height: 11)
                        .overlay {
                            HStack(spacing: 3) {
                                ForEach(0..<4, id: \.self) { place in
                                    mark(width: place == 0 ? 8 : 5, chosen: place == 0)
                                }
                                Spacer(minLength: 0)
                                // The search field.
                                Capsule()
                                    .strokeBorder(palette[Tokens.Ink.ink30], lineWidth: 1)
                                    .frame(width: 18, height: 5)
                            }
                            .padding(.horizontal, 6)
                        }
                    page
                }
            }
        }
        .accessibilityHidden(true)
    }

    private var panel: some View {
        Rectangle()
            .fill(palette[Tokens.Glass.cloud])
    }

    /// A place: the one shown in the accent.
    private func mark(width: CGFloat, chosen: Bool) -> some View {
        Capsule()
            .fill(palette[chosen ? Tokens.Accent.accent : Tokens.Ink.ink30])
            .frame(width: width, height: 3)
    }

    private var page: some View {
        VStack(alignment: .leading, spacing: 4) {
            Capsule().fill(palette[Tokens.Ink.ink70]).frame(width: 26, height: 4)
            Capsule().fill(palette[Tokens.Ink.ink30]).frame(width: 34, height: 3)
            Capsule().fill(palette[Tokens.Ink.ink30]).frame(width: 30, height: 3)
            Spacer(minLength: 0)
            HStack {
                Spacer(minLength: 0)
                Circle().fill(palette[Tokens.Accent.accent]).frame(width: 9, height: 9)
            }
        }
        .padding(6)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(palette[Tokens.Field.sky])
    }
}

/// The mini player in one of its layouts and shapes, drawn small over the field.
struct MiniPlayerSketch: View {
    var layout: MiniPlayerLayoutOption
    var shape: MiniPlayerShapeOption

    @Environment(\.palette) private var palette

    var body: some View {
        ZStack {
            palette[Tokens.Field.sky]
            switch layout {
            case .card:
                window(CGSize(width: 54, height: 22)) {
                    HStack(spacing: 4) {
                        cover(14)
                        VStack(alignment: .leading, spacing: 3) {
                            line(20, Tokens.Ink.ink70)
                            line(14, Tokens.Ink.ink30)
                            Circle().fill(palette[Tokens.Accent.accent]).frame(width: 5, height: 5)
                        }
                        Spacer(minLength: 0)
                    }
                    .padding(.horizontal, 4)
                }
            case .cover:
                window(CGSize(width: 32, height: 32)) { cover(32) }
            case .bar:
                window(CGSize(width: 58, height: 12)) {
                    HStack(spacing: 4) {
                        cover(8)
                        line(22, Tokens.Ink.ink70)
                        Spacer(minLength: 0)
                        Circle().fill(palette[Tokens.Accent.accent]).frame(width: 5, height: 5)
                    }
                    .padding(.leading, 2)
                    .padding(.trailing, 5)
                }
            }
        }
        .accessibilityHidden(true)
    }

    private func window<Content: View>(_ size: CGSize, @ViewBuilder content: () -> Content) -> some View {
        let outline = RoundedRectangle(cornerRadius: corner(of: size.height, rounded: 5), style: .circular)
        return content()
            .frame(width: size.width, height: size.height)
            .background(palette[Tokens.Glass.cloud])
            .clipShape(outline)
            .shadow(color: .black.opacity(0.18), radius: 2, y: 1)
    }

    /// The song's cover, in the accent.
    private func cover(_ side: CGFloat) -> some View {
        LinearGradient(colors: [palette[Tokens.Accent.accent], palette[Tokens.Field.aurora2]],
                       startPoint: .topLeading, endPoint: .bottomTrailing)
            .frame(width: side, height: side)
            .clipShape(RoundedRectangle(cornerRadius: corner(of: side, rounded: 3), style: .circular))
    }

    private func line(_ width: CGFloat, _ ink: ThemeColorKey) -> some View {
        Capsule().fill(palette[ink]).frame(width: width, height: 2.5)
    }

    private func corner(of height: CGFloat, rounded: CGFloat) -> CGFloat {
        switch shape {
        case .rounded: return rounded
        case .square: return 0
        case .capsule: return height / 2
        }
    }
}
