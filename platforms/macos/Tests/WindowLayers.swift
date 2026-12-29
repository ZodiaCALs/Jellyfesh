// What the app's layers have at a place of a window, for diagnostics.txt. The window server of GitHub's macOS 15
// machines leaves parts of some shapes with a shadow out of its pictures (a capsule's round ends, a card's fill):
// a scene that asks about such a place (`ScreenshotScene.looksAt`) tells that from a shape the app does not have.

import AppKit
import QuartzCore

@MainActor
enum WindowLayers {
    /// The layers that paint something at a point from the window's top left, from the back to the front.
    static func at(_ point: CGPoint, of window: NSWindow) -> [String] {
        guard let root = window.contentView?.layer else { return ["the window has no layers"] }
        let place = CGPoint(x: point.x, y: root.contentsAreFlipped() ? point.y : root.bounds.height - point.y)
        var lines: [String] = []
        /// `toRoot` takes a rectangle of the layer to the window's.
        func visit(_ layer: CALayer, opacity: Float, toRoot: @escaping (CALayer, CGRect) -> CGRect) {
            let frame = toRoot(layer, layer.bounds)
            let shown = layer.isHidden ? 0 : opacity * (layer.presentation()?.opacity ?? layer.opacity)
            if frame.contains(place), let line = describe(layer, frame: frame, opacity: shown) { lines.append(line) }
            if let mask = layer.mask {
                lines.append("its mask there {")
                // A mask is not one of the layers around it: its place is given in what it masks.
                visit(mask, opacity: 1) { inner, rect in
                    let own = inner.convert(rect, to: mask)
                    return toRoot(layer, own.offsetBy(dx: mask.frame.minX - mask.bounds.minX,
                                                      dy: mask.frame.minY - mask.bounds.minY))
                }
                lines.append("}")
            }
            for child in layer.sublayers ?? [] { visit(child, opacity: shown, toRoot: toRoot) }
        }
        visit(root, opacity: 1) { layer, rect in layer.convert(rect, to: root) }
        return lines
    }

    /// Nil for a layer that only holds others.
    private static func describe(_ layer: CALayer, frame: CGRect, opacity: Float) -> String? {
        var parts: [String] = []
        if let fill = layer.backgroundColor, fill.alpha > 0 { parts.append("fill \(hex(fill))") }
        if let shape = layer as? CAShapeLayer {
            if let fill = shape.fillColor, fill.alpha > 0 { parts.append("shape's fill \(hex(fill))") }
            if let stroke = shape.strokeColor, stroke.alpha > 0 { parts.append("shape's stroke \(hex(stroke))") }
        }
        if layer.contents != nil {
            let middle = layer.contentsCenter
            let stretched = middle == CGRect(x: 0, y: 0, width: 1, height: 1) ? "" : " stretched about \(middle)"
            parts.append("a picture\(stretched)")
        }
        if layer.shadowOpacity > 0, let color = layer.shadowColor {
            parts.append("shadow \(hex(color)) × \(layer.shadowOpacity), radius \(layer.shadowRadius), "
                + (layer.shadowPath == nil ? "of its content" : "of a path"))
        }
        if layer.cornerRadius > 0 { parts.append("corners \(layer.cornerRadius) \(layer.cornerCurve.rawValue)") }
        if let gradient = layer as? CAGradientLayer {
            let colors = (gradient.colors ?? []).map { hex($0 as! CGColor) }
            parts.append("gradient \(colors.joined(separator: " ")) from \(gradient.startPoint) to \(gradient.endPoint)")
        }
        guard !parts.isEmpty else { return nil }
        let place = String(format: "%.0f×%.0f at (%.0f, %.0f)", frame.width, frame.height, frame.minX, frame.minY)
        return "\(type(of: layer)) \(place): \(parts.joined(separator: ", ")); opacity \(opacity)"
    }

    /// Red, green, blue and alpha.
    private static func hex(_ color: CGColor) -> String {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let parts = color.converted(to: space, intent: .defaultIntent, options: nil)?.components, parts.count == 4
        else { return "another colour" }
        return "#" + parts.map { String(format: "%02x", Int((min(max($0, 0), 1) * 255).rounded())) }.joined()
    }
}
