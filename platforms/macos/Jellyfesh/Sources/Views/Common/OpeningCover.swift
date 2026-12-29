// The opening animation (ADR-0047): over the whole window in the field's colour, the chosen App Icon draws
// itself with the name under it, the jellyfish takes one stroke, and the cover lets the window through. Every
// part is an animation of a layer (OpeningTimeline says when), so the render server runs it and loading
// underneath does not make it stutter. A click ends it and reaches nothing underneath; a key ends it too and
// does what it does (KeyMonitor). It never takes the focus, and VoiceOver does not see it.

import AppKit
import QuartzCore
import SwiftUI

/// The cover over the main window while the animation plays (OpeningStore).
struct OpeningOverlay: View {
    @Environment(OpeningStore.self) private var opening
    @Environment(\.palette) private var palette

    var body: some View {
        if let run = opening.run {
            OpeningCover(run: run, look: OpeningLook(icon: run.icon, palette: palette), skipping: opening.skipping,
                         onClick: { opening.skip() }, onEnd: { opening.ended(run) })
                .ignoresSafeArea()
                .accessibilityHidden(true)
                .transition(.identity)
                .id(run.id)
        }
    }
}

/// Its colours, 0xRRGGBBAA.
struct OpeningLook: Equatable {
    var icon: OpeningPalette
    /// The window's field.
    var field: UInt32
    /// The name's, at the top and at the bottom.
    var nameTop: UInt32
    var nameBottom: UInt32
    /// The app's shadow for what floats, under the tile.
    var shadows: [TileShadow]

    struct TileShadow: Equatable {
        var layer: ShadowLayer
        var color: UInt32
    }

    init(icon: String, palette: Palette) {
        self.icon = OpeningPalette(icon: icon, dark: palette.isDark)
        field = palette.colors[Tokens.Field.sky.name] ?? (palette.isDark ? 0x0A10_16FF : 0xEEF3_F9FF)
        (nameTop, nameBottom) = WordmarkArtwork.colors(dark: palette.isDark)
        shadows = palette.layers(Tokens.Elevation.shadow2).map {
            TileShadow(layer: $0, color: palette.colors[$0.color.name] ?? 0)
        }
    }
}

struct OpeningCover: NSViewRepresentable {
    var run: OpeningStore.Run
    var look: OpeningLook
    var skipping: Bool
    /// A picture of one moment, in seconds from the start (the tests').
    var moment: Double? = nil
    var onClick: () -> Void
    var onEnd: () -> Void

    func makeNSView(context: Context) -> OpeningCoverView {
        OpeningCoverView(look: look, still: run.still, moment: moment)
    }

    func updateNSView(_ view: OpeningCoverView, context: Context) {
        view.onClick = onClick
        view.onEnd = onEnd
        view.look = look
        if skipping { view.skip() }
    }
}

final class OpeningCoverView: NSView {
    var onClick: () -> Void = {}
    var onEnd: () -> Void = {}
    /// Its colours follow the window's appearance and theme.
    var look: OpeningLook {
        didSet { if look != oldValue { paint() } }
    }

    private let still: Bool
    private let moment: Double?
    private var built = false
    private var started = false
    private var leaving = false

    private let root = CALayer()
    /// The field's colour over the window, with everything in it.
    private let cover = CALayer()
    /// The icon with the name under it, in the window's middle.
    private let group = CALayer()
    private let glow = CAGradientLayer()
    private let tile = CALayer()
    private var shadows: [CALayer] = []
    private let ground = CAGradientLayer()
    private let light = CAGradientLayer()
    /// The glyph's colours, through the glyph.
    private let ink = CAGradientLayer()
    private let bell = CALayer()
    private let core = CAShapeLayer()
    private var outerArc: [CAShapeLayer] = []
    private var innerArc: [CAShapeLayer] = []
    private var tentacles: [CAShapeLayer] = []
    private let name = CAGradientLayer()
    private let letters = CAShapeLayer()

    init(look: OpeningLook, still: Bool, moment: Double? = nil) {
        self.look = look
        self.still = still
        self.moment = moment
        super.init(frame: .zero)
        // A layer-hosting view: its layers are ours.
        layer = root
        wantsLayer = true
        root.addSublayer(cover)
        paint()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    // MARK: Clicks

    override func mouseDown(with event: NSEvent) { onClick() }
    override func rightMouseDown(with event: NSEvent) { onClick() }
    override func otherMouseDown(with event: NSEvent) { onClick() }
    override func scrollWheel(with event: NSEvent) {}
    /// The click that brings the window to the front ends it too.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override var acceptsFirstResponder: Bool { false }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .arrow) }

    override func isAccessibilityElement() -> Bool { false }
    override func isAccessibilityHidden() -> Bool { true }

    // MARK: Layout

    override func layout() {
        super.layout()
        arrange()
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        arrange()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        sharpen()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        guard let window else { return }
        arrange()
        sharpen()
        NotificationCenter.default.addObserver(self, selector: #selector(windowShows(_:)),
                                               name: NSWindow.didChangeOcclusionStateNotification, object: window)
        start()
        // A window that nobody says is seen plays it too.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [weak self] in
            MainActor.assumeIsolated { self?.start(anyway: true) }
        }
    }

    @objc private func windowShows(_ notification: Notification) {
        start()
    }

    /// The cover as large as the view, the icon in its middle.
    private func arrange() {
        guard bounds.width > 0, bounds.height > 0 else { return }
        Self.quietly {
            // As the icon's canvas has it.
            root.turnDown()
            cover.frame = bounds
            group.position = CGPoint(x: bounds.midX, y: bounds.midY)
        }
        guard !built else { return }
        built = true
        let compact = bounds.width <= ShellLayout.narrowMax
        Self.quietly { build(side: compact ? Tokens.Opening.iconCompact : Tokens.Opening.icon) }
        paint()
        sharpen()
        start()
    }

    /// Lays the parts out as they are at the end.
    private func build(side: CGFloat) {
        let glyph = OpeningGlyph(side: side)
        let square = CGRect(x: 0, y: 0, width: side, height: side)
        let nameHeight = Tokens.Opening.nameHeight
        let nameWidth = nameHeight * WordmarkArtwork.size.width / WordmarkArtwork.size.height
        let width = max(side, nameWidth)
        group.bounds = CGRect(x: 0, y: 0, width: width, height: side + Tokens.Opening.gap + nameHeight)
        group.isHidden = true
        cover.addSublayer(group)

        let middle = CGPoint(x: width / 2, y: side / 2)
        let glowSide = side * CGFloat(Tokens.Opening.glow)
        glow.bounds = CGRect(x: 0, y: 0, width: glowSide, height: glowSide)
        glow.position = middle
        glow.type = .radial
        glow.startPoint = CGPoint(x: 0.5, y: 0.5)
        glow.endPoint = CGPoint(x: 1, y: 1)
        group.addSublayer(glow)

        tile.bounds = square
        tile.position = middle
        group.addSublayer(tile)
        let radius = side * CGFloat(Tokens.Opening.corner)
        for shadow in look.shadows {
            let spread = shadow.layer.spread
            let shape = square.insetBy(dx: -spread, dy: -spread)
            let layer = CALayer()
            layer.frame = square
            layer.shadowPath = CGPath(roundedRect: shape, cornerWidth: max(radius + spread, 0),
                                      cornerHeight: max(radius + spread, 0), transform: nil)
            layer.shadowOffset = CGSize(width: shadow.layer.x, height: shadow.layer.y)
            // A layer's blur is told by its radius, the design's by its reach.
            layer.shadowRadius = shadow.layer.blur / 2
            layer.shadowOpacity = 1
            tile.addSublayer(layer)
            shadows.append(layer)
        }

        let face = CALayer()
        face.frame = square
        face.cornerRadius = radius
        face.masksToBounds = true
        tile.addSublayer(face)
        ground.frame = square
        ground.startPoint = CGPoint(x: 0.5, y: 0)
        ground.endPoint = CGPoint(x: 0.5, y: 1)
        face.addSublayer(ground)
        light.frame = square
        light.type = .radial
        let canvas = Tokens.Opening.canvas
        let (lightX, lightY) = (Tokens.Opening.shineCenter[0] / canvas, Tokens.Opening.shineCenter[1] / canvas)
        light.startPoint = CGPoint(x: lightX, y: lightY)
        light.endPoint = CGPoint(x: lightX + Tokens.Opening.shineRadius / canvas,
                                 y: lightY + Tokens.Opening.shineRadius / canvas)
        light.locations = [0, 0.55, 1]
        face.addSublayer(light)

        ink.frame = square
        ink.startPoint = CGPoint(x: 0.5, y: Tokens.Opening.lineGradient[0] / canvas)
        ink.endPoint = CGPoint(x: 0.5, y: Tokens.Opening.lineGradient[1] / canvas)
        ink.opacity = Float(Tokens.Opening.lineAlpha)
        face.addSublayer(ink)
        let mask = CALayer()
        mask.frame = square
        ink.mask = mask
        // The bell is drawn in about its middle, and the half disc grows from there.
        let center = CGPoint(x: glyph.center.x / side, y: glyph.center.y / side)
        bell.bounds = square
        bell.anchorPoint = center
        bell.position = glyph.center
        mask.addSublayer(bell)
        outerArc = glyph.arc(radius: Tokens.Opening.arcOuter).map { stroke($0, glyph, in: bell) }
        innerArc = glyph.arc(radius: Tokens.Opening.arcInner).map { stroke($0, glyph, in: bell) }
        core.bounds = square
        core.anchorPoint = center
        core.position = glyph.center
        core.path = glyph.core
        bell.addSublayer(core)
        tentacles = Tokens.Opening.tentacleX.indices.map { stroke(glyph.tentacle($0), glyph, in: mask) }

        name.bounds = CGRect(x: 0, y: 0, width: nameWidth, height: nameHeight)
        name.position = CGPoint(x: width / 2, y: side + Tokens.Opening.gap + nameHeight / 2)
        name.startPoint = CGPoint(x: 0.5, y: WordmarkArtwork.gradient.top / WordmarkArtwork.size.height)
        name.endPoint = CGPoint(x: 0.5, y: WordmarkArtwork.gradient.bottom / WordmarkArtwork.size.height)
        letters.frame = name.bounds
        letters.path = WordmarkArtwork.path(height: nameHeight)
        name.mask = letters
        group.addSublayer(name)
    }

    /// A line of the glyph, with round ends.
    private func stroke(_ path: CGPath, _ glyph: OpeningGlyph, in parent: CALayer) -> CAShapeLayer {
        let line = CAShapeLayer()
        line.frame = CGRect(x: 0, y: 0, width: glyph.side, height: glyph.side)
        line.path = path
        line.fillColor = nil
        line.strokeColor = .black
        line.lineWidth = glyph.stroke
        line.lineCap = .round
        parent.addSublayer(line)
        return line
    }

    private func sharpen() {
        let scale = window?.backingScaleFactor ?? 2
        Self.quietly {
            for shape in [core, letters] + outerArc + innerArc + tentacles { shape.contentsScale = scale }
        }
    }

    private func paint() {
        Self.quietly {
            let icon = look.icon
            cover.backgroundColor = Self.color(look.field)
            glow.colors = [Self.color(icon.tileTop, times: 0.4), Self.color(icon.tileTop, times: 0)]
            for (layer, shadow) in zip(shadows, look.shadows) { layer.shadowColor = Self.color(shadow.color) }
            ground.colors = [Self.color(icon.tileTop), Self.color(icon.tileBottom)]
            light.colors = [Self.color(icon.light), Self.color(icon.light, times: 0.42), Self.color(icon.light, times: 0)]
            ink.colors = [Self.color(icon.glyphTop), Self.color(icon.glyphBottom)]
            name.colors = [Self.color(look.nameTop), Self.color(look.nameBottom)]
        }
    }

    // MARK: The animation

    /// Starts it once, when the window can be seen: only the field's colour shows before.
    private func start(anyway: Bool = false) {
        guard built, !started, !leaving, let window else { return }
        guard anyway || moment != nil || (window.isVisible && window.occlusionState.contains(.visible)) else { return }
        started = true
        play()
    }

    /// Starts every part at once; each waits for its own time. The layers are at their end, the cover gone.
    private func play() {
        let part = still ? OpeningTimeline.stillOut : OpeningTimeline.leave
        let whole = still ? part.end : max(OpeningTimeline.total, part.end)
        if let moment {
            // One moment for a picture: the clock of these layers stands still there.
            root.speed = 0
            root.timeOffset = moment
        }
        run(then: { [weak self] in self?.onEnd() }) {
            group.isHidden = false
            cover.opacity = 0
            add(.change("opacity", 1, 0, part, Tokens.Motion.easeExit), to: cover, whole)
            if still {
                add(.change("opacity", 0, 1, OpeningTimeline.stillIn, Tokens.Motion.easeFluid), to: group, whole)
            } else {
                move(whole)
            }
        }
    }

    private func move(_ whole: Double) {
        let fluid = Tokens.Motion.easeFluid
        add(.change("opacity", 0, 1, OpeningTimeline.tile, fluid), to: tile, whole)
        add(.change("transform.scale", Tokens.Opening.tileScale, 1, OpeningTimeline.tile, fluid), to: tile, whole)
        add(.change("opacity", 0, 1, OpeningTimeline.glow, fluid), to: glow, whole)
        add(.change("transform.scale", Tokens.Opening.tileScale, 1, OpeningTimeline.glow, fluid), to: glow, whole)
        add(.change("transform.scale", 0, 1, OpeningTimeline.core, Tokens.Motion.easeSpring), to: core, whole)
        for line in innerArc { draw(line, OpeningTimeline.innerArc, whole) }
        for line in outerArc { draw(line, OpeningTimeline.outerArc, whole) }

        // One stroke: the bell is drawn in and rises, and the tentacles follow it.
        let rise = -Double(tile.bounds.height) * Tokens.Opening.swimRise
        add(.there("transform.translation.y", 0, rise, at: 0.55, OpeningTimeline.swim), to: bell, whole)
        add(.there("transform.scale.x", 1, Tokens.Opening.swimWidth, at: 0.35, OpeningTimeline.swim, back: 0.55),
            to: bell, whole)
        for (index, line) in tentacles.enumerated() {
            draw(line, OpeningTimeline.drawing(tentacle: index), whole)
            add(.there("transform.translation.y", 0, rise, at: 0.55, OpeningTimeline.trailing(tentacle: index)),
                to: line, whole)
        }

        add(.change("opacity", 0, 1, OpeningTimeline.name, fluid), to: name, whole)
        add(.change("transform.translation.y", Double(Tokens.Opening.nameRise), 0, OpeningTimeline.name, fluid),
            to: name, whole)
        add(.change("transform.scale", 1, Tokens.Opening.leaveScale, OpeningTimeline.leave, Tokens.Motion.easeExit),
            to: group, whole)
    }

    /// Draws a line from its start. Its round end is not there before.
    private func draw(_ line: CAShapeLayer, _ part: OpeningPart, _ whole: Double) {
        add(.change("strokeEnd", 0, 1, part, Tokens.Motion.easeFluid), to: line, whole)
        var shown = part
        shown.length = 0.001
        add(.change("opacity", 0, 1, shown, Tokens.Motion.easeFluid), to: line, whole)
    }

    /// Fades the cover from how it is now; a second time does nothing.
    func skip() {
        guard !leaving else { return }
        leaving = true
        let shown = Double(cover.presentation()?.opacity ?? 1)
        run(then: { [weak self] in self?.onEnd() }) {
            cover.removeAllAnimations()
            cover.opacity = 0
            add(.change("opacity", shown, 0, OpeningTimeline.skip, Tokens.Motion.easeExit), to: cover,
                OpeningTimeline.skip.end)
        }
    }

    /// Adds a part to the whole, which starts when the window server gets it: loading takes nothing from it.
    private func add(_ change: CAPropertyAnimation, to layer: CALayer, _ whole: Double) {
        let group = CAAnimationGroup()
        group.animations = [change]
        group.duration = whole
        // Nought would mean now, to a clock that stands still too.
        if moment != nil { group.beginTime = 1e-6 }
        layer.add(group, forKey: change.keyPath)
    }

    /// Starts animations together; `done` comes when all of them have ended.
    private func run(then done: @escaping () -> Void, _ changes: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        CATransaction.setCompletionBlock { MainActor.assumeIsolated { done() } }
        changes()
        CATransaction.commit()
    }

    private static func quietly(_ changes: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        changes()
        CATransaction.commit()
    }

    /// 0xRRGGBBAA, its alpha times a share.
    private static func color(_ rgba: UInt32, times share: CGFloat = 1) -> CGColor {
        CGColor(srgbRed: CGFloat((rgba >> 24) & 0xFF) / 255, green: CGFloat((rgba >> 16) & 0xFF) / 255,
                blue: CGFloat((rgba >> 8) & 0xFF) / 255, alpha: CGFloat(rgba & 0xFF) / 255 * share)
    }
}

extension CALayer {
    /// Has its y go down from the top left corner, in whatever views it is: a flipped one above it (SwiftUI's
    /// are) has turned it over already. For a layer that is in a window.
    func turnDown() {
        if !contentsAreFlipped() { isGeometryFlipped.toggle() }
    }
}

private extension CAPropertyAnimation {
    /// From one value to another during a part: at the first before it, and at the other after it.
    static func change(_ keyPath: String, _ from: Double, _ to: Double, _ part: OpeningPart,
                       _ curve: CubicBezier) -> CAPropertyAnimation {
        let change = CABasicAnimation(keyPath: keyPath)
        change.fromValue = from
        change.toValue = to
        change.timingFunction = CAMediaTimingFunction(controlPoints: Float(curve.x1), Float(curve.y1),
                                                      Float(curve.x2), Float(curve.y2))
        change.set(part)
        return change
    }

    /// To a value and back, eased in and out: there `at` a share of the part, and back at its end, or at `back`.
    static func there(_ keyPath: String, _ rest: Double, _ value: Double, at share: Double, _ part: OpeningPart,
                      back: Double = 1) -> CAPropertyAnimation {
        let change = CAKeyframeAnimation(keyPath: keyPath)
        change.values = [rest, value, rest, rest]
        change.keyTimes = [0, NSNumber(value: share), NSNumber(value: back), 1]
        change.timingFunctions = Array(repeating: CAMediaTimingFunction(name: .easeInEaseOut), count: 3)
        change.set(part)
        return change
    }

    func set(_ part: OpeningPart) {
        beginTime = part.delay
        duration = part.length
        fillMode = .both
    }
}
