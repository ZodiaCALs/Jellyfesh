// A list that scrolls without a scroll bar and fades out at an end while there is more of it there,
// as the pages do above the floating player: a row the list's edge cuts then reads as the first of
// more, not as a mistake (the sidebar panel in a low window).

import SwiftUI

struct FadingList<Content: View>: View {
    /// How far the fade reaches into the list: less than a row.
    var fade: CGFloat = Tokens.Space.s7
    @ViewBuilder var content: Content

    @Environment(\.effects) private var effects
    @State private var more = ListOverflow()

    var body: some View {
        GeometryReader { list in
            ScrollView(.vertical) {
                content
                    .background {
                        GeometryReader { rows in
                            let overflow = ListOverflow(rows: rows.frame(in: .scrollView(axis: .vertical)),
                                                        height: list.size.height)
                            Color.clear
                                .onChange(of: overflow, initial: true) { _, value in more = value }
                        }
                    }
            }
            .scrollIndicators(.never)
            .mask {
                VStack(spacing: 0) {
                    edge(faded: more.above, from: .bottom, to: .top)
                    Color.black
                    edge(faded: more.below, from: .top, to: .bottom)
                }
                .animation(Motion.unless(!effects.animates, Motion.hover), value: more)
            }
        }
    }

    private func edge(faded: Bool, from start: UnitPoint, to end: UnitPoint) -> some View {
        LinearGradient(colors: [.black, .black.opacity(faded ? 0 : 1)], startPoint: start, endPoint: end)
            .frame(height: fade)
    }
}

/// The ends of a list beyond which there is more of it; of a row that scrolls sideways, before it and after it.
struct ListOverflow: Equatable {
    var above = false
    var below = false

    init() {}

    /// Where all of it lies, measured from the start of what shows, and how long that is. Half a point is no
    /// more of a list: it is how a row's height was rounded.
    init(from start: CGFloat, to end: CGFloat, length: CGFloat) {
        above = start < -0.5
        below = end > length + 0.5
    }

    /// `rows` is where all the rows lie, measured from the list's top; `height`, the list's own.
    init(rows: CGRect, height: CGFloat) {
        self.init(from: rows.minY, to: rows.maxY, length: height)
    }
}
