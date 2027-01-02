// Type roles and motion from the generated tokens (design/tokens.json). Platform faces only (Misty
// TYP-01): SF Pro, with PingFang and Hiragino as the system's CJK fallbacks.

import SwiftUI

extension Font.Weight {
    /// A CSS weight (100 to 900) as the nearest SwiftUI weight.
    init(cssWeight: Int) {
        switch cssWeight {
        case ..<150: self = .ultraLight
        case ..<250: self = .thin
        case ..<350: self = .light
        case ..<450: self = .regular
        case ..<550: self = .medium
        case ..<650: self = .semibold
        case ..<750: self = .bold
        case ..<850: self = .heavy
        default: self = .black
        }
    }
}

extension View {
    /// A type role with its line height: SwiftUI spaces lines at about 1.2 × the size, so the rest
    /// of the token's line height goes between lines. In the look's face and at its text scale.
    func typography(_ role: Typography, size: CGFloat? = nil, lineHeight: Double? = nil) -> some View {
        modifier(TypeRole(role: role, size: size, lineHeight: lineHeight))
    }
}

/// A type role in the look (Design/Look.swift).
private struct TypeRole: ViewModifier {
    var role: Typography
    var size: CGFloat?
    var lineHeight: Double?
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        let points = look.size(size ?? role.size)
        let extra = points * CGFloat((lineHeight ?? role.lineHeight) - 1.2)
        return content
            .font(look.face(size: points, weight: Font.Weight(cssWeight: role.weight)))
            .lineSpacing(max(0, extra))
    }
}

/// Misty's curves as SwiftUI animations. What moves, how far and for how long is Movement's to say (Movement.swift).
enum Motion {
    static func curve(_ c: CubicBezier, milliseconds: Int) -> Animation {
        .timingCurve(c.x1, c.y1, c.x2, c.y2, duration: Double(milliseconds) / 1000)
    }

    /// Entering and moving.
    static func fluid(_ milliseconds: Int) -> Animation { curve(Tokens.Motion.easeFluid, milliseconds: milliseconds) }
    /// Leaving.
    static func exit(_ milliseconds: Int) -> Animation { curve(Tokens.Motion.easeExit, milliseconds: milliseconds) }
}

/// m:ss (or h:mm:ss) for positions and durations.
enum TimeText {
    static func from(microseconds: Int64) -> String {
        from(seconds: Int(max(0, microseconds) / 1_000_000))
    }

    static func from(milliseconds: UInt64) -> String {
        from(seconds: Int(milliseconds / 1_000))
    }

    static func from(seconds total: Int) -> String {
        let hours = total / 3600
        let minutes = (total % 3600) / 60
        let seconds = total % 60
        if hours > 0 {
            return String(format: "%ld:%02ld:%02ld", hours, minutes, seconds)
        }
        return String(format: "%ld:%02ld", minutes, seconds)
    }

    /// The time left with a true minus sign ("−2:28"), in whole seconds, so that it and the
    /// elapsed time always add up to the duration.
    static func remaining(positionUs: Int64, durationUs: Int64) -> String {
        let left = max(0, Int(max(0, durationUs) / 1_000_000) - Int(max(0, positionUs) / 1_000_000))
        return "\u{2212}" + from(seconds: left)
    }

    /// A spoken duration for VoiceOver ("3 minutes, 52 seconds").
    static func spoken(microseconds: Int64) -> String {
        let formatter = microseconds >= 3_600_000_000 ? spokenWithHours : spoken
        return formatter.string(from: TimeInterval(max(0, microseconds)) / 1_000_000) ?? from(microseconds: microseconds)
    }

    /// Made once: every row of a list says its length, and a formatter takes longer to make than the row.
    private static let spoken = spokenFormatter([.minute, .second])
    private static let spokenWithHours = spokenFormatter([.hour, .minute, .second])

    private static func spokenFormatter(_ units: NSCalendar.Unit) -> DateComponentsFormatter {
        let formatter = DateComponentsFormatter()
        formatter.unitsStyle = .full
        formatter.allowedUnits = units
        return formatter
    }
}
