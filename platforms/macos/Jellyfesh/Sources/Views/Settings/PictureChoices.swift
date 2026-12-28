// Choices shown as small pictures of what they do (Theme, Navigation, Now Playing Backdrop, the mini
// player's Layout), and the small window those pictures are drawn with.

import SwiftUI

/// The choices as pictures in a row, each with its name under it; the chosen one has an accent ring.
struct PictureChoices<Value: Hashable, Picture: View>: View {
    /// What they choose, for VoiceOver.
    var label: LocalizedStringKey
    var options: [Value]
    var selection: Value
    var title: (Value) -> LocalizedStringKey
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
                        Text(title(option))
                            .lookFont(size: 11, weight: chosen ? .semibold : .regular)
                            .foregroundStyle(palette[chosen ? Tokens.Accent.accentText : Tokens.Ink.ink70])
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(title(option)))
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
