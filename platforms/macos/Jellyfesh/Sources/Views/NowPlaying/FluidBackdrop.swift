// The Fluid backdrop (ADR-0039, Jellyfesh Pro): the artwork's first colour, then four soft glows in
// its colours, each a radial gradient (the core's stops, so no blur is needed) on a Core Animation
// layer of its own. Each glow goes round the core's path (FluidGlowSpec) by three animations of its
// layers (across, up and down, and its scale) that reverse with sine easing (FluidTiming), at most
// 30 frames a second: the render server moves the layers, and the app computes nothing per frame.
// Still under Reduce Motion and Reduce Motion and Transparency; the animations are removed while
// the window cannot be seen, and start again when it can. Colours crossfade between songs as the
// theme does. Now Playing only: other screens keep their live glass still (docs/adr/0039).

import AppKit
import QuartzCore
import SwiftUI

struct FluidBackdrop: NSViewRepresentable {
    var spec: FluidBackdropSpec
    /// The four colours, 0xRRGGBBAA, the base first (ThemeStore.fluid).
    var colors: [UInt32]
    /// The glows move: the window can be seen and motion is not reduced.
    var moving: Bool
    /// Colour changes crossfade (not under reduced motion).
    var crossfades: Bool

    func makeNSView(context: Context) -> FluidLayerView {
        FluidLayerView(frame: .zero)
    }

    func updateNSView(_ view: FluidLayerView, context: Context) {
        view.update(spec: spec, colors: colors, moving: moving, crossfades: crossfades)
    }
}

/// The layers: a base fill and, per glow, a layer that moves across, one inside it that moves up
/// and down, and the gradient inside that, which grows and shrinks.
final class FluidLayerView: NSView {
    private struct GlowLayers {
        var across: CALayer
        var upDown: CALayer
        var paint: CAGradientLayer
    }

    private let root = CALayer()
    private var glows: [GlowLayers] = []
    private var spec: FluidBackdropSpec?
    private var colors: [UInt32] = []
    private var moving = false
    /// The size the layers were laid out for.
    private var laidOut: CGSize = .zero

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        // A layer-hosting view: its layers are ours.
        root.masksToBounds = true
        layer = root
        wantsLayer = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    /// Clicks go to what is drawn over the backdrop.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        turnDown()
    }

    override func layout() {
        super.layout()
        turnDown()
        if bounds.size != laidOut { build() }
    }

    /// Top-left origin, as the core's shares are.
    private func turnDown() {
        guard window != nil else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        root.turnDown()
        CATransaction.commit()
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        if bounds.size != laidOut { build() }
    }

    func update(spec: FluidBackdropSpec, colors: [UInt32], moving: Bool, crossfades: Bool) {
        let rebuilt = spec != self.spec
        let recoloured = colors != self.colors
        let restarted = moving != self.moving
        self.spec = spec
        self.colors = colors
        self.moving = moving
        if rebuilt {
            build()
            return
        }
        if recoloured { paint(crossfades: crossfades) }
        if restarted { animate() }
    }

    /// Lays the glows out for the view's size and starts them.
    private func build() {
        laidOut = bounds.size
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        glows.forEach { $0.across.removeFromSuperlayer() }
        glows = []
        if let spec, bounds.width > 0, bounds.height > 0 {
            let longer = max(bounds.width, bounds.height)
            for glow in spec.glows {
                let across = CALayer()
                across.bounds = .zero
                across.position = CGPoint(x: glow.x * bounds.width, y: glow.y * bounds.height)
                let upDown = CALayer()
                upDown.bounds = .zero
                upDown.position = .zero
                let paint = CAGradientLayer()
                let side = 2 * glow.radius * longer
                paint.bounds = CGRect(x: 0, y: 0, width: side, height: side)
                paint.position = .zero
                paint.type = .radial
                paint.startPoint = CGPoint(x: 0.5, y: 0.5)
                paint.endPoint = CGPoint(x: 1, y: 1)
                paint.locations = FluidTiming.stops.map { NSNumber(value: $0.offset) }
                upDown.addSublayer(paint)
                across.addSublayer(upDown)
                root.addSublayer(across)
                glows.append(GlowLayers(across: across, upDown: upDown, paint: paint))
            }
        }
        CATransaction.commit()
        paint(crossfades: false)
        animate()
    }

    /// The base fill and each glow's gradient in the current colours.
    private func paint(crossfades: Bool) {
        CATransaction.begin()
        if crossfades {
            CATransaction.setAnimationDuration(Double(Tokens.Motion.dur4Ms) / 1000)
            CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeInEaseOut))
        } else {
            CATransaction.setDisableActions(true)
        }
        root.backgroundColor = Self.cgColor(colors.first ?? 0x8080_80FF)
        for (index, glow) in (spec?.glows ?? []).enumerated() where index < glows.count {
            let rgba = glow.color < colors.count ? colors[glow.color] : (colors.last ?? 0x8080_80FF)
            glows[index].paint.colors = FluidTiming.stops.map { stop in
                Self.cgColor(rgba, alpha: Double(rgba & 0xFF) / 255 * stop.alpha)
            }
        }
        CATransaction.commit()
    }

    /// Starts the glows round their paths, or leaves them at rest.
    private func animate() {
        let longer = max(bounds.width, bounds.height)
        for (index, glow) in (spec?.glows ?? []).enumerated() where index < glows.count {
            let layers = glows[index]
            layers.across.removeAllAnimations()
            layers.upDown.removeAllAnimations()
            layers.paint.removeAllAnimations()
            guard moving, longer > 0 else { continue }
            let waves = FluidTiming.waves(glow)
            layers.across.add(Self.animation("transform.translation.x", waves.across, scale: longer, around: 0),
                              forKey: "fluid")
            layers.upDown.add(Self.animation("transform.translation.y", waves.upDown, scale: longer, around: 0),
                              forKey: "fluid")
            layers.paint.add(Self.animation("transform.scale", waves.scale, scale: 1, around: 1), forKey: "fluid")
        }
    }

    /// From `around + A` to `around − A` and back, for ever, starting at the wave's offset.
    private static func animation(_ keyPath: String, _ wave: FluidTiming.Wave, scale: Double,
                                  around: Double) -> CABasicAnimation {
        let animation = CABasicAnimation(keyPath: keyPath)
        animation.fromValue = around + wave.amplitude * scale
        animation.toValue = around - wave.amplitude * scale
        animation.duration = wave.duration
        animation.timeOffset = wave.offset
        animation.autoreverses = true
        animation.repeatCount = .infinity
        animation.isRemovedOnCompletion = false
        let (c1x, c1y, c2x, c2y) = FluidTiming.sineEasing
        animation.timingFunction = CAMediaTimingFunction(controlPoints: c1x, c1y, c2x, c2y)
        // Slow, soft movement: 30 frames a second are plenty, and the display may give fewer.
        animation.preferredFrameRateRange = CAFrameRateRange(minimum: 10, maximum: 30, preferred: 30)
        return animation
    }

    private static func cgColor(_ rgba: UInt32, alpha: Double? = nil) -> CGColor {
        CGColor(srgbRed: CGFloat((rgba >> 24) & 0xFF) / 255, green: CGFloat((rgba >> 16) & 0xFF) / 255,
                blue: CGFloat((rgba >> 8) & 0xFF) / 255,
                alpha: CGFloat(alpha ?? Double(rgba & 0xFF) / 255))
    }
}
