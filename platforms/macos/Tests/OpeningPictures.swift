// Pictures of the opening animation (ADR-0047): its moments side by side, each a cover whose clock stands still
// there; the whole window at rest; and every App Icon's colours.

import SwiftUI
@testable import Jellyfesh

@MainActor
struct OpeningShot {
    var name: String
    var size: CGSize
    var dark = false
    /// The covers, row by row: when, in ms, and the App Icon.
    var cells: [Cell]
    var columns = 1

    struct Cell {
        var ms: Int
        var icon = "automatic"
        /// Under Reduce Motion.
        var still = false
    }

    private static let moments = [60, 200, 330, 460, 560, 660, 760, 880, 990, 1_080, 1_240, 1_420].map { Cell(ms: $0) }
    private static let icons = AppIconChoice.allCases.filter { $0 != .automatic }.map { Cell(ms: 1_240, icon: $0.rawValue) }

    static let all: [OpeningShot] = [
        OpeningShot(name: "opening-moments-light", size: CGSize(width: 1120, height: 780), cells: moments, columns: 4),
        OpeningShot(name: "opening-moments-dark", size: CGSize(width: 1120, height: 780), dark: true, cells: moments,
                    columns: 4),
        OpeningShot(name: "opening-light", size: CGSize(width: 1180, height: 760), cells: [Cell(ms: 1_239)]),
        OpeningShot(name: "opening-dark", size: CGSize(width: 1180, height: 760), dark: true, cells: [Cell(ms: 1_239)]),
        OpeningShot(name: "opening-icons-light", size: CGSize(width: 1150, height: 520), cells: icons, columns: 5),
        OpeningShot(name: "opening-icons-dark", size: CGSize(width: 1150, height: 520), dark: true, cells: icons,
                    columns: 5),
        OpeningShot(name: "opening-reduce-motion-light", size: CGSize(width: 840, height: 260),
                    cells: [Cell(ms: 40, still: true), Cell(ms: 500, still: true), Cell(ms: 880, still: true)], columns: 3),
    ]
}

struct OpeningShotView: View {
    var shot: OpeningShot

    var body: some View {
        let palette = shot.dark ? Palette.fallbackDark : .fallbackLight
        let rows = (shot.cells.count + shot.columns - 1) / shot.columns
        VStack(spacing: 0) {
            ForEach(0..<rows, id: \.self) { row in
                HStack(spacing: 0) {
                    ForEach(0..<shot.columns, id: \.self) { column in
                        cell(shot.cells[row * shot.columns + column], palette: palette)
                    }
                }
            }
        }
        // What the cover lets through at its end.
        .background { MistyField() }
        .environment(\.palette, palette)
        .environment(\.effects, Effects(still: true))
    }

    private func cell(_ cell: OpeningShot.Cell, palette: Palette) -> some View {
        OpeningCover(run: OpeningStore.Run(id: 1, icon: cell.icon, still: cell.still),
                     look: OpeningLook(icon: cell.icon, palette: palette), skipping: false,
                     moment: Double(cell.ms) / 1000, onClick: {}, onEnd: {})
            .clipped()
    }
}
