// The top bar (ADR-0050; Settings › Appearance › Layout › Navigation), in windows wider than 760 pt:
// the places in a floating bar along the window's top, with the sidebar panel's glass and corners,
// 12 pt from the window's edges and 56 pt high. From its start: the window's three buttons, the app's
// mark, the places as capsules with icon and name, the search field, then Open Files… and Settings.
// The rest of it moves the window. As the window narrows the field gives up width first, then the
// names of the places fold away, all at once, and at last the mark.

import SwiftUI

struct TopBar: View {
    @Environment(AppModel.self) private var model
    @Environment(Router.self) private var router
    @Environment(\.look) private var look
    @Environment(\.effects) private var effects
    @Environment(\.palette) private var palette
    /// In full screen the window's buttons are elsewhere, and the bar starts with the mark.
    @State private var fullScreen = false

    /// From the bar's end to its last button, as far as that is from its top.
    private static let inset = (ShellLayout.topBarHeight - CircleSize.page.side) / 2

    var body: some View {
        HStack(spacing: 0) {
            WindowButtonsRoom(holds: !router.nowPlayingShown, holdsNow: { [router] in !router.nowPlayingShown },
                              depth: ShellLayout.margin + ShellLayout.topBarHeight, fullScreen: $fullScreen)
                .frame(width: fullScreen ? 0 : nil)
                .padding(.leading, fullScreen ? Self.inset : Tokens.Space.s5)
                .padding(.trailing, fullScreen ? 0 : Tokens.Space.s3)
                .accessibilityHidden(true)
            ViewThatFits(in: .horizontal) {
                BarPlaces(form: .names)
                BarPlaces(form: .icons)
                BarPlaces(form: .small)
                BarPlaces(form: .smallAlone)
            }
            .layoutPriority(1)
            Spacer(minLength: 0)
            ScanSpinner()
                .padding(.leading, Tokens.Space.s2)
            if look.sidebar.contains(.search) {
                SearchField(place: .bar)
                    .frame(minWidth: ShellLayout.searchFieldMin, maxWidth: ShellLayout.searchFieldMax)
                    .padding(.leading, Tokens.Space.s2)
                    .layoutPriority(0.5)
            }
            HStack(spacing: 2) {
                OpenFilesButton(size: .page)
                PlaceButton(item: .settings, size: .page)
            }
            .padding(.leading, Tokens.Space.s2)
        }
        .padding(.trailing, Self.inset)
        .frame(height: ShellLayout.topBarHeight)
        .frame(maxWidth: .infinity)
        // A capsule around a name, a circle around an icon. Search has its field and no mark.
        .glidingMark(at: router.selection, on: effects.moves.mark) {
            Capsule().fill(palette[Tokens.Accent.accentSoft])
        }
        .background {
            WindowDragArea()
        }
        .modifier(PanelGlass())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Library sections"))
    }
}

/// The app's mark and the places, in one of the forms the bar has as it narrows.
private struct BarPlaces: View {
    enum Form {
        /// Capsules with icon and name.
        case names
        /// Circles with the icon, the name in the tooltip.
        case icons
        /// Smaller circles, for the narrowest windows with all the places.
        case small
        /// The same without the mark.
        case smallAlone
    }

    var form: Form

    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 2) {
            if form != .smallAlone {
                AppMark(side: 28)
                    .padding(.trailing, Tokens.Space.s2)
                    // The bar under it still moves the window.
                    .allowsHitTesting(false)
            }
            ForEach(SidebarItem.barPlaces(for: look), id: \.self) { item in
                switch form {
                case .names: NamedPlaceButton(item: item)
                case .icons: PlaceButton(item: item, size: .page)
                case .small, .smallAlone: PlaceButton(item: item, size: .medium)
                }
            }
        }
        .fixedSize()
    }
}

/// A place as a capsule with its icon and name: a soft fill under the pointer, accent text over the bar's
/// mark while it is shown, as the sidebar's rows.
private struct NamedPlaceButton: View {
    var item: SidebarItem

    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        let selected = router.selection == item
        Button {
            router.show(item)
        } label: {
            HStack(spacing: PillSize.regular.gap) {
                Image(systemName: item.symbol)
                    .font(.system(size: CircleSize.medium.glyph, weight: .medium))
                name(selected: selected)
            }
            .foregroundStyle(palette[selected ? Tokens.Accent.accentText
                : (hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink70)])
            .padding(.horizontal, PillSize.small.padding)
            .frame(height: PillSize.regular.height)
            .background(Capsule().fill(hovering && !selected ? palette[Tokens.Line.fillHover] : .clear))
            .contentShape(Capsule())
            .contentShape(.focusEffect, Capsule())
        }
        .buttonStyle(PressStyle())
        .markPlace(item)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    /// The name keeps the room of its heavier form, so choosing a place moves nothing beside it.
    private func name(selected: Bool) -> some View {
        Text(item.title)
            .lookFont(size: PillSize.regular.text, weight: .semibold)
            .lineLimit(1)
            .hidden()
            .overlay {
                Text(item.title)
                    .lookFont(size: PillSize.regular.text, weight: selected ? .semibold : .medium)
                    .lineLimit(1)
                    .fixedSize()
            }
    }
}
