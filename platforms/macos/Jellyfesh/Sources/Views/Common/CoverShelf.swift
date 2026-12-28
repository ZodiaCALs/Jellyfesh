// A row of cards that scrolls sideways (Home's Recently Added, Discover, For You). It runs on through
// the page's margins, so that a card leaves at the panel's or the window's edge, and the covers'
// shadows fall past it: cut off at the row's bounds they would draw a grey box around it.

import SwiftUI

struct CoverShelf<Content: View>: View {
    @ViewBuilder var content: Content

    @Environment(\.look) private var look

    var body: some View {
        // The margins every page has (`pagePadding`).
        let margin = look.spacing(Tokens.Space.s7)
        ScrollView(.horizontal) {
            LazyHStack(alignment: .top, spacing: look.spacing(Tokens.Space.s5)) {
                content
            }
            .padding(.horizontal, margin)
            .padding(.bottom, Tokens.Space.s2)
        }
        // Never, not only hidden: that would still show a bar under the covers to people with a
        // mouse.
        .scrollIndicators(.never)
        .scrollClipDisabled()
        .clipShape(ShadowRoom())
        .padding(.horizontal, -margin)
    }
}

/// The row's width, with room above and below it for a lifted cover and its shadow.
private struct ShadowRoom: Shape {
    func path(in rect: CGRect) -> Path {
        Path(rect.insetBy(dx: 0, dy: -Tokens.Space.s8))
    }
}
