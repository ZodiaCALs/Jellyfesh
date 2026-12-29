// A shortcut key drawn as the keys of a keyboard (Settings › About, Customize's Shortcut Keys): a cap for
// each modifier and for the key.

import SwiftUI

struct KeyCaps: View {
    var chord: KeyChord

    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 3) {
            ForEach(Array(chord.caps.enumerated()), id: \.offset) { _, cap in
                let shape = RoundedRectangle(cornerRadius: Tokens.Radius.rSm, style: .continuous)
                Text(verbatim: KeyChord.word(cap))
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .padding(.horizontal, 6)
                    .frame(minWidth: 24, minHeight: 24)
                    .background(shape.fill(palette[Tokens.Line.fill]))
                    .overlay(shape.strokeBorder(palette[Tokens.Line.lineSoft], lineWidth: 1))
            }
        }
        .fixedSize()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: chord.sentence))
    }
}
