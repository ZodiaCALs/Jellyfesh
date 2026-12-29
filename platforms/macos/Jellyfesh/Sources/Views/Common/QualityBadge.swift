// The quality badge (ADR-0026 §3): a quiet capsule with the playing quality's label that opens the
// quality menu on the Panel Material (docs/ui.md v0.0.10), so the list behind it never shows
// through: the format line, then Streaming Quality's levels with the chosen one checked, or why
// there are none. What it says is QualityMenuContent's; choosing a level is the caller's.

import SwiftUI

struct QualityBadge: View {
    var content: QualityMenuContent
    var choose: (StreamingQualityOption) -> Void

    @State private var open = false

    /// The badge at its widest; longer words end in an ellipsis.
    static let widest: CGFloat = 132

    var body: some View {
        Button {
            open.toggle()
        } label: {
            AtMost(width: Self.widest - 2 * PillSize.small.padding) {
                Text(content.badge)
            }
        }
        .buttonStyle(.pillSmall)
        .fixedSize()
        .accessibilityLabel(Text("Quality: \(content.badge)"))
        .help(Text("Streaming Quality"))
        .popover(isPresented: $open, arrowEdge: .top) {
            QualityMenuPanel(content: content) { level in
                open = false
                choose(level)
            }
        }
    }
}

/// The quality menu: the format line, then "Streaming Quality" and its levels (the chosen one
/// checked), or the note saying why there are none.
private struct QualityMenuPanel: View {
    var content: QualityMenuContent
    var choose: (StreamingQualityOption) -> Void

    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let line = content.formatLine {
                Text(line)
                    .lookFont(size: 13, weight: .semibold)
                    .padding(.horizontal, Tokens.Space.s2)
                    .padding(.vertical, Tokens.Space.s1)
            }
            if content.levels.isEmpty {
                if let note = content.note {
                    Text(note)
                        .lookFont(size: 13)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, Tokens.Space.s2)
                        .padding(.vertical, Tokens.Space.s1)
                }
            } else {
                Text("Streaming Quality")
                    .lookFont(size: 11, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .padding(.horizontal, Tokens.Space.s2)
                    .padding(.top, Tokens.Space.s1)
                    .accessibilityAddTraits(.isHeader)
                ForEach(content.levels, id: \.self) { level in
                    PanelMenuRow(title: level.title, checked: level == content.chosen) {
                        choose(level)
                    }
                }
            }
        }
        .padding(Tokens.Space.s1 + 2)
        .frame(minWidth: 200, alignment: .leading)
        .panelSurface()
    }
}
