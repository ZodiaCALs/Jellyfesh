// The icon rail (ADR-0050; Settings › Appearance › Layout › Navigation), in windows wider than 760 pt:
// the sidebar panel narrowed to 68 pt. The app's mark, the places as icons in 44 pt targets (smaller in
// a low window, so that they all show) with their names as tooltips and for VoiceOver, the line, Search
// and Sources; Open Files… and Settings at its foot, and while the core scans, a spinner above them.

import SwiftUI

struct IconRail: View {
    @Environment(Router.self) private var router
    @Environment(\.look) private var look
    @Environment(\.effects) private var effects
    @Environment(\.palette) private var palette

    /// Between two circles.
    private static let gap: CGFloat = 2
    private static let markSide: CGFloat = 32

    var body: some View {
        let entries = SidebarItem.panelEntries(for: look)
        GeometryReader { panel in
            let circle = Self.circle(entries, height: panel.size.height)
            VStack(spacing: 0) {
                AppMark(side: Self.markSide)
                    .padding(.bottom, Tokens.Space.s5)
                FadingList {
                    VStack(spacing: Self.gap) {
                        ForEach(entries, id: \.self) { entry in
                            switch entry {
                            case .place(let item):
                                PlaceButton(item: item, size: circle)
                            case .separator:
                                PanelSeparator()
                            }
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
                .markList(entries.places)
                ScanSpinner()
                    .padding(.vertical, Tokens.Space.s2)
                VStack(spacing: Self.gap) {
                    OpenFilesButton(size: circle)
                    PlaceButton(item: .settings, size: circle)
                }
                .padding(.top, Tokens.Space.s2)
            }
            .padding(.vertical, Tokens.Space.s5)
            .frame(width: panel.size.width)
            .glidingMark(at: router.selection, on: effects.moves.mark) {
                Circle().fill(palette[Tokens.Accent.accentSoft])
            }
        }
        .frame(width: ShellLayout.railWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        .modifier(PanelGlass())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Library sections"))
    }

    /// The circles' size, Open Files… and Settings among them, in a panel this high.
    private static func circle(_ entries: [PanelEntry], height: CGFloat) -> CircleSize {
        let lines = entries.filter { $0 == .separator }.count
        let gaps = CGFloat(max(0, entries.count - 1) + 1) * gap
        let other = 2 * Tokens.Space.s5 + markSide + Tokens.Space.s5 + CGFloat(lines) * PanelSeparator.height + gaps
            + Tokens.Space.s2
        return ShellLayout.railCircle(rows: entries.count - lines + 2, other: other, height: height)
    }
}
