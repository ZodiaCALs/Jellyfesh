// The sizes of the app's buttons, one per kind (docs/macos.md, "Buttons"): a labelled button is a
// capsule and an icon button a circle on every page, and the buttons of a kind share their height,
// padding and icon. The styles (PillStyle.swift, ControlStyle.swift) take their sizes from here, so
// a view chooses a kind and never a number.

import CoreGraphics

/// A labelled button, a chip, or a button that opens a menu: a capsule.
enum PillSize: CaseIterable {
    /// An action of a page, a sheet, an empty page or a settings card's row.
    case regular
    /// An action in a list row, a notice or a heading, and in the system's grouped forms.
    case small
    /// On Now Playing's stage, beside its round buttons.
    case bar

    var height: CGFloat {
        switch self {
        case .regular: return 36
        case .small: return 28
        case .bar: return 40
        }
    }

    /// The space at each side of the label.
    var padding: CGFloat { self == .small ? 12 : 18 }

    /// A page's shortest words still make a whole button.
    var minWidth: CGFloat { self == .regular ? 96 : 0 }

    /// The label's size; an icon beside it is as large.
    var text: CGFloat { self == .small ? 12 : 13 }

    /// Between an icon and the label.
    var gap: CGFloat { 6 }

    /// The chevron of a pill that opens a menu.
    var chevron: CGFloat { 10 }
}

/// An icon button: a circle, and the glyph in it. The mini player's are the core's (`MiniWindowSpec`).
enum CircleSize: CaseIterable {
    /// Previous, next and the heart on Now Playing's stage, and the capsule's play and next.
    case large
    /// The player bar's, the dock's other buttons, Now Playing's top bar, and play on a cover.
    case bar
    /// Beside a page's pills, as high as they are: Refresh and More.
    case page
    /// The heart in rows and in the player bar.
    case medium
    /// In rows, on cards, in notices and headings.
    case small

    var side: CGFloat {
        switch self {
        case .large: return 44
        case .bar: return 40
        case .page: return 36
        case .medium: return 32
        case .small: return 28
        }
    }

    var glyph: CGFloat {
        switch self {
        case .large: return 18
        case .bar: return 16
        case .page: return 15
        case .medium, .small: return 13
        }
    }
}

/// A segmented control: a capsule track, and a capsule thumb the same distance inside it all round.
enum SegmentSize: CaseIterable {
    /// On a page, a sheet or a settings card, as high as the pills there.
    case regular
    /// In a menu of the app's own, as high as the small pills there.
    case small
    /// In Now Playing's top bar, as high as its round buttons.
    case bar

    /// Between the track's edge and the thumb.
    static let inset: CGFloat = 3
    /// The space at each side of a segment's words.
    var padding: CGFloat { self == .small ? 12 : 16 }
    var text: CGFloat { self == .small ? PillSize.small.text : PillSize.regular.text }

    var track: CGFloat {
        switch self {
        case .regular: return PillSize.regular.height
        case .small: return PillSize.small.height
        case .bar: return PillSize.bar.height
        }
    }

    var thumb: CGFloat { track - 2 * Self.inset }
}
