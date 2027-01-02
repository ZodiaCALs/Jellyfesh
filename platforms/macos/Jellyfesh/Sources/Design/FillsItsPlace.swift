// A page takes the place it is given, whatever is in it. A frame that grows without end does that too, but asks its
// content for a size and for guides each time anything around it is laid out, and each stack around it asks several times:
// with all of a long page to lay out for every answer, that was most of the time a page took to show.

import SwiftUI

extension View {
    /// As large as its place, and laid out once for it: nothing around it asks for a size or a guide of its own. What is
    /// smaller than the place stands at `anchor` in it.
    func fillsItsPlace(_ anchor: UnitPoint = .center) -> some View {
        FillsItsPlace(anchor: anchor) { self }
    }
}

private struct FillsItsPlace: Layout {
    var anchor: UnitPoint

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let place = ProposedViewSize(bounds.size)
        for subview in subviews {
            let size = subview.sizeThatFits(place)
            subview.place(at: CGPoint(x: bounds.minX + (bounds.width - size.width) * anchor.x,
                                      y: bounds.minY + (bounds.height - size.height) * anchor.y), proposal: place)
        }
    }

    func explicitAlignment(of guide: HorizontalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews,
                           cache: inout ()) -> CGFloat? { nil }

    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews,
                           cache: inout ()) -> CGFloat? { nil }
}
