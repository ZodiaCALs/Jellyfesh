// The window's layout for its width (ADR-0023): Jellyfesh Web's breakpoints and measures. From
// 761 pt wide the places sit beside the pages in a floating panel (the sidebar, or the icon rail)
// or above them in the top bar, as Settings › Appearance › Layout says (ADR-0050); up to 760 pt the
// phone tabs float at the bottom instead, whatever it says. The full player bar shows from 900 pt,
// the capsule below that (both measured on the window, as the web measures its viewport). The rules
// are pure, for tests.

import CoreGraphics

struct ShellLayout: Equatable {
    /// The window's width in points.
    var width: CGFloat
    /// Where a wide window has its places.
    var navigation: NavigationOption = .sidebar

    /// Where the places are.
    enum Places: Hashable {
        /// The floating panel beside the pages.
        case sidebar
        /// The panel narrowed to icons.
        case rail
        /// The floating bar above the pages, with the search field.
        case topBar
        /// The phone tabs under the pages.
        case tabs
    }

    /// The widest window that takes the phone layout.
    static let narrowMax: CGFloat = 760
    /// The narrowest the window gets: the pages, the capsule and Now Playing still fit.
    static let minimumWidth: CGFloat = 600
    static let minimumHeight: CGFloat = 600

    /// The sidebar panel: 236 pt of glass, 12 pt from the window's edges (the web's 248 px column).
    static let sidebarWidth: CGFloat = 236
    static let margin: CGFloat = 12

    /// The icon rail: the same panel, as wide as a 44 pt target and its margins.
    static let railWidth: CGFloat = 68

    /// The sidebar's rows: the web's 42 pt, lower in a window with no room for all of them. At 35 pt
    /// the twelve of them fit in the lowest window; with more (a scan's progress) the list scrolls.
    static let rowHeights: ClosedRange<CGFloat> = 35...42
    /// The rail's circles in the same way, the largest that all fit.
    static let railCircles: [CircleSize] = [.large, .bar, .page]

    /// The height of the sidebar's rows in a panel `height` high, `other` of which its margins, the
    /// wordmark and the gaps take.
    static func rowHeight(rows: Int, other: CGFloat, height: CGFloat) -> CGFloat {
        guard rows > 0 else { return rowHeights.upperBound }
        let room = ((height - other) / CGFloat(rows)).rounded(.down)
        return min(max(room, rowHeights.lowerBound), rowHeights.upperBound)
    }

    /// The size of the rail's circles in a panel `height` high, `other` of which is taken.
    static func railCircle(rows: Int, other: CGFloat, height: CGFloat) -> CircleSize {
        railCircles.first { other + CGFloat(rows) * $0.side <= height } ?? .page
    }

    /// The top bar, as far from the window's edges as the panel. The pages scroll out under it, in a
    /// short fade.
    static let topBarHeight: CGFloat = 56
    static let topBarFade: CGFloat = 16

    /// Where what floats at the window's top has its room: how far it stands from the window's start, and how far
    /// down it starts, measured from under the title bar's 28 pt.
    struct MessagePlace: Equatable {
        var leading: CGFloat = 0
        var top: CGFloat = 0
    }

    /// A message, or the notice of a long list, which may stay for minutes while a source is busy: over the middle
    /// of the pages, clear of the panel and of the top bar; over Now Playing, under its buttons.
    static func messages(over places: Places, nowPlaying: Bool) -> MessagePlace {
        if nowPlaying { return MessagePlace(top: LuminousGeometry.stageBarClearance) }
        switch places {
        case .sidebar: return MessagePlace(leading: margin + sidebarWidth)
        case .rail: return MessagePlace(leading: margin + railWidth)
        case .topBar: return MessagePlace(top: margin + topBarHeight - 28)
        case .tabs: return MessagePlace()
        }
    }

    /// The bar's search field, which gives up width before the places give up their names.
    static let searchFieldMin: CGFloat = 200
    static let searchFieldMax: CGFloat = 320

    /// The phone tabs: a capsule 68 pt high, 14 pt from the window's sides and 24 pt above its
    /// bottom; the capsule player floats above it.
    static let tabsHeight: CGFloat = 68
    static let tabsSideMargin: CGFloat = 14
    static let tabsBottomMargin: CGFloat = 24

    var places: Places {
        guard width > Self.narrowMax else { return .tabs }
        switch navigation {
        case .sidebar: return .sidebar
        case .topBar: return .topBar
        case .rail: return .rail
        }
    }

    /// The floating sidebar panel beside the pages.
    var showsSidebar: Bool { places == .sidebar }
    /// The phone tabs under the pages.
    var showsTabs: Bool { places == .tabs }
    /// The full player bar rather than the capsule.
    var showsPlayerBar: Bool { SeekGeometry.usesPlayerBar(width: width) }

    /// The top bar's field stands for Search while the look keeps Search among the places: there
    /// is one search field, so Search's page has none of its own then.
    func searchInBar(for look: LookStyle) -> Bool {
        places == .topBar && look.sidebar.contains(.search)
    }

    /// The player floats over every page while something plays, and is not drawn while Now Playing
    /// is open: Now Playing has its own dock (ADR-0023 §2).
    static func showsPlayer(hasTrack: Bool, nowPlayingShown: Bool) -> Bool {
        hasTrack && !nowPlayingShown
    }

    /// The pages keep the player's room while something plays, Now Playing open or not: opening
    /// and closing it then lays nothing out again, and the player only fades (ADR-0045).
    static func reservesPlayer(hasTrack: Bool) -> Bool {
        hasTrack
    }

    /// What floats at the bottom of the pages, margins included: the player (`playerHeight`, nil
    /// while it is hidden) and, in the phone layout, the tabs. The pages fade out just above it.
    static func bottomZone(playerHeight: CGFloat?, tabs: Bool) -> CGFloat {
        let player = playerHeight.map { $0 + LuminousGeometry.playerMargin } ?? 0
        return tabs ? player + tabsHeight + tabsBottomMargin : player
    }
}
