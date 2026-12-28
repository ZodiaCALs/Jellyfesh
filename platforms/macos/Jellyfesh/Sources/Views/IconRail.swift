// The icon rail (ADR-0050; Settings › Appearance › Layout › Navigation), in windows wider than 760 pt:
// the sidebar panel narrowed to 68 pt. The app's mark, the places as icons in 44 pt targets with
// their names as tooltips and for VoiceOver, the line, Search and Sources; Open Files… and Settings at
// its foot, and while the core scans, a spinner above them.

import SwiftUI

struct IconRail: View {
    @Environment(\.look) private var look

    var body: some View {
        VStack(spacing: 0) {
            AppMark(side: 32)
                .padding(.bottom, Tokens.Space.s5)
            FadingList {
                VStack(spacing: 2) {
                    ForEach(SidebarItem.panelEntries(for: look), id: \.self) { entry in
                        switch entry {
                        case .place(let item):
                            PlaceButton(item: item, size: .large)
                        case .separator:
                            PanelSeparator()
                        }
                    }
                }
                .frame(maxWidth: .infinity)
            }
            ScanSpinner()
                .padding(.vertical, Tokens.Space.s2)
            VStack(spacing: 2) {
                OpenFilesButton(size: .large)
                PlaceButton(item: .settings, size: .large)
            }
            .padding(.top, Tokens.Space.s2)
        }
        .padding(.vertical, Tokens.Space.s5)
        .frame(width: ShellLayout.railWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        .modifier(PanelGlass())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Library sections"))
    }
}
