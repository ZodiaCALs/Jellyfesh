// The mini player's edge, which is dragged to change the window's size (ADR-0049 §1): which part of the
// outline the pointer is on, and the size and place that a drag asks for. The sizes the window can have
// are the core's (MiniWindowGeometry.sized). In AppKit's coordinates, y upwards.

import CoreGraphics

/// A side or a corner of the window: the sides that move with the pointer.
struct MiniWindowEdge: Hashable {
    /// -1 the left side, 1 the right one, 0 neither.
    var horizontal: Int
    /// -1 the bottom, 1 the top, 0 neither.
    var vertical: Int

    /// How far inside the outline the edge reaches.
    static let depth: CGFloat = 6
    /// How far from a side a corner begins, where the outline has no rounding.
    private static let corner: CGFloat = 14

    /// The edge at `point` of a window of this size and corner radius, or nil inside it and out of it.
    static func at(_ point: CGPoint, in size: CGSize, radius: CGFloat) -> MiniWindowEdge? {
        let inside = depth(of: point, in: size, radius: radius)
        guard inside >= 0, inside <= depth else { return nil }
        // On a round end the sides are where the outline runs more or less straight up and down.
        let zone = max(corner, radius / 2)
        let horizontal = point.x < zone ? -1 : point.x > size.width - zone ? 1 : 0
        let vertical = point.y < zone ? -1 : point.y > size.height - zone ? 1 : 0
        guard horizontal != 0 || vertical != 0 else { return nil }
        return MiniWindowEdge(horizontal: horizontal, vertical: vertical)
    }

    /// How far inside the outline `point` is; negative out of it.
    static func depth(of point: CGPoint, in size: CGSize, radius: CGFloat) -> CGFloat {
        let radius = min(radius, min(size.width, size.height) / 2)
        let x = abs(point.x - size.width / 2) - (size.width / 2 - radius)
        let y = abs(point.y - size.height / 2) - (size.height / 2 - radius)
        let beyond = hypot(max(x, 0), max(y, 0))
        return radius - beyond - min(max(x, y), 0)
    }

    /// The size a drag asks for: `start` with the pointer moved by `moved` (y upwards). A square window
    /// dragged by one side follows that side.
    func size(from start: CGSize, moved: CGSize, square: Bool) -> CGSize {
        var size = CGSize(width: start.width + CGFloat(horizontal) * moved.width,
                          height: start.height + CGFloat(vertical) * moved.height)
        if square {
            if vertical == 0 { size.height = size.width }
            if horizontal == 0 { size.width = size.height }
        }
        return size
    }

    /// Where a window dragged from `start` is at `size`: the opposite side stays, and in a direction that
    /// is not dragged its middle does.
    func frame(from start: CGRect, size: CGSize) -> CGRect {
        let x: CGFloat
        switch horizontal {
        case -1: x = start.maxX - size.width
        case 1: x = start.minX
        default: x = (start.midX - size.width / 2).rounded()
        }
        let y: CGFloat
        switch vertical {
        case -1: y = start.maxY - size.height
        case 1: y = start.minY
        default: y = (start.midY - size.height / 2).rounded()
        }
        return CGRect(origin: CGPoint(x: x, y: y), size: size)
    }
}
