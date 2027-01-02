// Another appearance in a crossfade (docs/ui.md, "Movement", "Colours"): light and dark are AppKit's to change, which
// shows the new colours at once and tells SwiftUI only then, so the windows' own layers fade from what they showed.

import AppKit
import QuartzCore

@MainActor
enum WindowCrossfade {
    /// What the app's windows show from now on fades in over what they show now. Call it just before the change.
    static func begin(_ windows: [NSWindow], _ moves: Moves) {
        guard let seconds = moves.appearance else { return }
        for window in windows where window.isVisible && !window.isMiniaturized {
            guard let layer = window.contentView?.layer else { continue }
            let fade = CATransition()
            fade.type = .fade
            fade.duration = seconds
            let curve = Tokens.Motion.easeFluid
            fade.timingFunction = CAMediaTimingFunction(controlPoints: Float(curve.x1), Float(curve.y1), Float(curve.x2),
                                                        Float(curve.y2))
            layer.add(fade, forKey: "appearance")
        }
    }
}
