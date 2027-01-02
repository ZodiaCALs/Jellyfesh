// How the small windows come where they stand, the mini player and Desktop Lyrics (docs/ui.md, "Movement"): what is in
// them grows from a little smaller on Movement's spring while the window fades in. The window itself has its whole size
// from the start, so nothing in it is laid out on the way.

import AppKit
import QuartzCore

@MainActor
enum WindowEntrance {
    /// Brings `window` up. Call it where it would be ordered front.
    static func open(_ window: NSWindow, _ moves: Moves) {
        let entrance = moves.window
        guard entrance.fade > 0, !window.isVisible else {
            window.alphaValue = 1
            window.orderFrontRegardless()
            return
        }
        window.alphaValue = 0
        window.orderFrontRegardless()
        if entrance.scale != 1, let content = window.contentView {
            content.wantsLayer = true
            content.layer?.add(growth(entrance, size: content.bounds.size), forKey: "entrance")
        }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = entrance.fade
            window.animator().alphaValue = 1
        }
    }

    /// Around the middle, wherever the layer has its anchor.
    private static func growth(_ entrance: Moves.Entrance, size: CGSize) -> CAAnimation {
        let scale = entrance.scale
        let middle = CATransform3DMakeTranslation(size.width * (1 - scale) / 2, size.height * (1 - scale) / 2, 0)
        let growth = CASpringAnimation(perceptualDuration: entrance.spring, bounce: entrance.bounce)
        growth.keyPath = "transform"
        growth.fromValue = NSValue(caTransform3D: CATransform3DScale(middle, scale, scale, 1))
        growth.toValue = NSValue(caTransform3D: CATransform3DIdentity)
        growth.duration = growth.settlingDuration
        return growth
    }
}
