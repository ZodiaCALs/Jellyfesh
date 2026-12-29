// Pictures of the mini player (ADR-0049): its layouts, shapes and sizes side by side on one sheet, at rest
// and pointed at, and its tab. Each is the app's own view with a store of its own, at the lengths the core
// gives for it. ScreenshotTests takes the pictures, and those of the real window.

import AppKit
import SwiftUI
@testable import Jellyfesh

/// One picture with several mini players.
@MainActor
struct MiniPlayerSheet {
    struct Player {
        var window: MiniWindowSpec
        var pointed = false
    }

    var name: String
    var size: CGSize
    var dark = false
    /// The look's largest type.
    var largeType = false
    var nothingPlays = false
    var rows: [[Player]]
    /// The tabs at the screen's edge too.
    var tabs = false

    private static func player(_ layout: MiniPlayerLayoutOption, _ shape: MiniPlayerShapeOption, _ width: CGFloat,
                               _ height: CGFloat, pointed: Bool = false, type: CGFloat = 1) -> Player {
        var window = MiniWindowSpec.standard
        window.layout = layout
        window.shape = shape
        window.textScale = type
        return Player(window: MiniWindowGeometry.sized(window, to: CGSize(width: width, height: height)), pointed: pointed)
    }

    /// Small, Medium and Large (ADR-0049 §1).
    private static func sizes(_ layout: MiniPlayerLayoutOption, _ shape: MiniPlayerShapeOption,
                              pointed: Bool = false) -> [Player] {
        let sizes: [(CGFloat, CGFloat)]
        switch layout {
        case .card: sizes = [(288, 100), (340, 122), (424, 152)]
        case .cover: sizes = [(168, 168), (224, 224), (320, 320)]
        case .bar: sizes = [(320, 44), (400, 52), (520, 64)]
        }
        return sizes.map { player(layout, shape, $0.0, $0.1, pointed: pointed) }
    }

    static let all: [MiniPlayerSheet] = [
        MiniPlayerSheet(name: "mini-card-light", size: CGSize(width: 1180, height: 600),
                        rows: [sizes(.card, .rounded), sizes(.card, .square, pointed: true),
                               sizes(.card, .capsule, pointed: true)]),
        MiniPlayerSheet(name: "mini-cover-light", size: CGSize(width: 820, height: 560),
                        rows: [MiniPlayerShapeOption.allCases.map { player(.cover, $0, 224, 224) },
                               MiniPlayerShapeOption.allCases.map { player(.cover, $0, 224, 224, pointed: true) }]),
        MiniPlayerSheet(name: "mini-cover-sizes-light", size: CGSize(width: 1180, height: 400),
                        rows: [[player(.cover, .rounded, 168, 168, pointed: true),
                                player(.cover, .capsule, 168, 168, pointed: true),
                                player(.cover, .rounded, 320, 320, pointed: true),
                                player(.cover, .capsule, 320, 320, pointed: true)]]),
        MiniPlayerSheet(name: "mini-bar-light", size: CGSize(width: 1380, height: 340),
                        rows: [sizes(.bar, .rounded), sizes(.bar, .square, pointed: true),
                               sizes(.bar, .capsule, pointed: true)]),
        MiniPlayerSheet(name: "mini-dark", size: CGSize(width: 1100, height: 560), dark: true,
                        rows: [[player(.card, .rounded, 340, 122, pointed: true), player(.card, .capsule, 424, 152)],
                               [player(.cover, .rounded, 224, 224, pointed: true), player(.cover, .capsule, 224, 224),
                                player(.bar, .capsule, 400, 52, pointed: true)]], tabs: true),
        MiniPlayerSheet(name: "mini-large-type-light", size: CGSize(width: 1000, height: 480), largeType: true,
                        rows: [[player(.card, .rounded, 340, 122, type: 1.3), player(.card, .rounded, 424, 152, type: 1.3)],
                               [player(.bar, .rounded, 320, 44, type: 1.3), player(.bar, .rounded, 520, 64, type: 1.3)],
                               [player(.cover, .rounded, 168, 168, pointed: true, type: 1.3)]]),
        MiniPlayerSheet(name: "mini-nothing-light", size: CGSize(width: 1100, height: 440), nothingPlays: true,
                        rows: [[player(.card, .rounded, 340, 122), player(.bar, .rounded, 400, 52)],
                               [player(.cover, .rounded, 120, 120, pointed: true)]], tabs: true),
    ]
}

struct MiniPlayerSheetView: View {
    private let rows: [[MiniPlayerStore]]
    private let tabs: [MiniPlayerStore]
    private let dark: Bool

    @MainActor init(_ sheet: MiniPlayerSheet) {
        dark = sheet.dark
        rows = sheet.rows.map { row in
            row.map { player in
                let store = MiniPlayerStore()
                store.follow(player.window)
                store.point(player.pointed)
                return store
            }
        }
        tabs = !sheet.tabs ? [] : [false, true].map { pointed in
            let store = MiniPlayerStore()
            store.pointTab(pointed)
            return store
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            ForEach(rows.indices, id: \.self) { row in
                HStack(alignment: .top, spacing: 28) {
                    ForEach(rows[row].indices, id: \.self) { index in
                        MiniPlayerView()
                            .environment(rows[row][index])
                    }
                }
            }
            if !tabs.isEmpty {
                HStack(alignment: .center, spacing: 28) {
                    ForEach(tabs.indices, id: \.self) { index in
                        MiniPlayerTab()
                            .environment(tabs[index])
                            .frame(width: 12, height: 72)
                        MiniPlayerTab()
                            .environment(tabs[index])
                            .frame(width: 72, height: 12)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background {
            LinearGradient(colors: dark ? [Color(red: 0.10, green: 0.14, blue: 0.24), Color(red: 0.20, green: 0.12, blue: 0.24)]
                : [Color(red: 0.62, green: 0.76, blue: 0.90), Color(red: 0.88, green: 0.78, blue: 0.86)],
                           startPoint: .topLeading, endPoint: .bottomTrailing)
        }
    }
}
