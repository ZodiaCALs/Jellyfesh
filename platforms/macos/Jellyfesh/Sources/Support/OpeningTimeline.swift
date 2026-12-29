// The opening animation's plan (ADR-0047), all of it from the tokens (`opening`): when each part starts and how
// long it takes, the jellyfish on the icon's canvas, and each App Icon's colours. OpeningCover.swift draws it.

import CoreGraphics
import Foundation

/// When a part starts and how long it takes, in seconds.
struct OpeningPart: Equatable {
    var delay: Double
    var length: Double

    init(_ delayMs: Int, _ lengthMs: Int) {
        delay = Double(delayMs) / 1000
        length = Double(lengthMs) / 1000
    }

    var end: Double { delay + length }
}

enum OpeningTimeline {
    static let total = Double(Tokens.Opening.totalMs) / 1000
    static let tile = OpeningPart(0, Tokens.Opening.tileMs)
    /// The glow behind the tile, over twice as long.
    static let glow = OpeningPart(0, 2 * Tokens.Opening.tileMs)
    static let core = OpeningPart(Tokens.Opening.coreDelayMs, Tokens.Opening.coreMs)
    static let innerArc = OpeningPart(Tokens.Opening.innerDelayMs, Tokens.Opening.innerMs)
    static let outerArc = OpeningPart(Tokens.Opening.outerDelayMs, Tokens.Opening.outerMs)
    static let name = OpeningPart(Tokens.Opening.nameDelayMs, Tokens.Opening.nameMs)
    /// The one stroke the jellyfish takes: its bell's.
    static let swim = OpeningPart(Tokens.Opening.swimDelayMs, Tokens.Opening.swimMs)
    static let leave = OpeningPart(Tokens.Opening.leaveDelayMs, Tokens.Opening.leaveMs)
    /// A click or a key ends it.
    static let skip = OpeningPart(0, Tokens.Opening.skipMs)

    /// Under Reduce Motion the finished icon fades in, and from `still` out with the cover.
    static let stillIn = OpeningPart(0, Tokens.Motion.dur1Ms)
    static let stillOut = OpeningPart(Tokens.Opening.stillMs, Tokens.Motion.dur1Ms)

    /// How far a tentacle is from the middle one: 0, 1 or 2 places.
    static func place(_ tentacle: Int) -> Int {
        abs(tentacle - Tokens.Opening.tentacleX.count / 2)
    }

    static func drawing(tentacle: Int) -> OpeningPart {
        OpeningPart(Tokens.Opening.tentacleDelayMs + place(tentacle) * Tokens.Opening.tentacleStepMs,
                    Tokens.Opening.tentacleMs)
    }

    /// The bell's stroke, as it reaches a tentacle.
    static func trailing(tentacle: Int) -> OpeningPart {
        OpeningPart(Tokens.Opening.swimDelayMs + Tokens.Opening.swimTrailMs
                        + place(tentacle) * Tokens.Opening.swimTrailStepMs, Tokens.Opening.swimMs)
    }
}

/// The jellyfish in a tile `side` points wide, from its top left corner, y down.
struct OpeningGlyph {
    var side: CGFloat

    /// A length on the icon's canvas, in points.
    func points(_ length: Double) -> CGFloat {
        side * CGFloat(length / Tokens.Opening.canvas)
    }

    /// The middle of the arcs and of the half disc's base.
    var center: CGPoint {
        CGPoint(x: points(Tokens.Opening.arcCenter[0]), y: points(Tokens.Opening.arcCenter[1]))
    }

    var stroke: CGFloat { points(Tokens.Opening.stroke) }

    /// The two halves of an arc, each from its top down.
    func arc(radius: Double) -> [CGPath] {
        let top = -CGFloat.pi / 2
        return [(end: -CGFloat.pi, clockwise: true), (end: 0, clockwise: false)].map { half in
            let path = CGMutablePath()
            path.addArc(center: center, radius: points(radius), startAngle: top, endAngle: half.end,
                        clockwise: half.clockwise)
            return path
        }
    }

    /// The half disc in the bell's middle.
    var core: CGPath {
        let path = CGMutablePath()
        path.addArc(center: center, radius: points(Tokens.Opening.coreRadius), startAngle: -.pi, endAngle: 0,
                    clockwise: false)
        path.closeSubpath()
        return path
    }

    /// A tentacle, from its top down.
    func tentacle(_ index: Int) -> CGPath {
        let x = points(Tokens.Opening.tentacleX[index])
        let path = CGMutablePath()
        path.move(to: CGPoint(x: x, y: points(Tokens.Opening.tentacleTop)))
        path.addLine(to: CGPoint(x: x, y: points(Tokens.Opening.tentacleEnd[index])))
        return path
    }
}

/// An App Icon's colours, 0xRRGGBBAA.
struct OpeningPalette: Equatable {
    var tileTop: UInt32
    var tileBottom: UInt32
    var glyphTop: UInt32
    var glyphBottom: UInt32
    /// The light on the tile, with its opacity.
    var light: UInt32

    /// The palette of the App Icon setting (`automatic`: Steel in the dark appearance, Ice in the light one).
    init(icon: String, dark: Bool) {
        self.init(Self.token(for: AppIconChoice(rawValue: icon) ?? .automatic, dark: dark))
    }

    /// "#e7f9fd #a4dcea #0058a3 #032e84 #ffffff99".
    init(_ token: String) {
        let colors = token.split(separator: " ").map { Self.rgba(String($0)) }
        func color(_ index: Int) -> UInt32 { index < colors.count ? colors[index] : 0x0000_00FF }
        tileTop = color(0)
        tileBottom = color(1)
        glyphTop = color(2)
        glyphBottom = color(3)
        light = color(4)
    }

    static func rgba(_ hex: String) -> UInt32 {
        let digits = hex.drop { $0 == "#" }
        let value = UInt32(digits, radix: 16) ?? 0
        return digits.count == 8 ? value : value << 8 | 0xFF
    }

    private static func token(for icon: AppIconChoice, dark: Bool) -> String {
        switch icon {
        case .automatic: return dark ? Tokens.Opening.iconSteel : Tokens.Opening.iconIce
        case .ice: return Tokens.Opening.iconIce
        case .steel: return Tokens.Opening.iconSteel
        case .original: return Tokens.Opening.iconOriginal
        case .navyTide: return Tokens.Opening.iconNavyTide
        case .royal: return Tokens.Opening.iconRoyal
        case .tealDeep: return Tokens.Opening.iconTealDeep
        case .seaGlass: return Tokens.Opening.iconSeaGlass
        case .electric: return Tokens.Opening.iconElectric
        case .abyss: return Tokens.Opening.iconAbyss
        case .lagoon: return Tokens.Opening.iconLagoon
        }
    }
}
