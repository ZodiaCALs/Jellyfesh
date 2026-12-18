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

/// Misty's motion tokens as SwiftUI animations. Pass `nil` under Reduce Motion: motion completes
/// instantly (MOT-12).
enum Motion {
    static func curve(_ c: CubicBezier, milliseconds: Int) -> Animation {
        .timingCurve(c.x1, c.y1, c.x2, c.y2, duration: Double(milliseconds) / 1000)
    }

    /// Entering and moving.
    static func fluid(_ milliseconds: Int) -> Animation { curve(Tokens.Motion.easeFluid, milliseconds: milliseconds) }
    /// Small objects only: presses, the play button.
    static func spring(_ milliseconds: Int) -> Animation { curve(Tokens.Motion.easeSpring, milliseconds: milliseconds) }
    /// Leaving.
    static func exit(_ milliseconds: Int) -> Animation { curve(Tokens.Motion.easeExit, milliseconds: milliseconds) }

    static var press: Animation { spring(Tokens.Motion.dur1Ms) }
    static var hover: Animation { fluid(Tokens.Motion.dur1Ms) }
    static var move: Animation { fluid(Tokens.Motion.dur2Ms) }
    /// The active lyric line scrolls into place (`lyrics.scroll`: dur-3, Fluid).
    static var lyricScroll: Animation { fluid(Tokens.Motion.dur3Ms) }
    /// Theme hue changes and the backdrop crossfade (`backdrop.crossfade`: dur-4, Fluid).
    static var themeChange: Animation { fluid(Tokens.Motion.dur4Ms) }
    /// `player.open-now-playing`: Misty's Deeper, `switching.now-playing-open` on Fluid (ADR-0045).
    static var openNowPlaying: Animation { fluid(SwitchMotion.nowPlayingMs(opening: true, reduceMotion: false)) }
    /// `player.close-now-playing`: Misty's Back, `switching.now-playing-close` on Exit.
    static var closeNowPlaying: Animation { exit(SwitchMotion.nowPlayingMs(opening: false, reduceMotion: false)) }
    /// What motion becomes under reduced motion (the system's or Reduce motion and transparency):
    /// a short fade (`dur-1`), with nothing moving or scaling.
    static var shortFade: Animation { fluid(Tokens.Motion.dur1Ms) }
    /// A page fades in and rises (`switching.page-in`, Fluid), or fades in as you come back to it
    /// (`switching.page-back`); under reduced motion a fade of at most `dur-1`.
    static func page(back: Bool, reduceMotion: Bool) -> Animation {
        fluid(SwitchMotion.pageMs(back: back, reduceMotion: reduceMotion))
    }
    /// The artwork springs back to full size when playing resumes (`dur-3` Spring).
    static var artworkScale: Animation { spring(Tokens.Motion.dur3Ms) }

    /// `animation`, or none under Reduce Motion.
    static func unless(_ reduceMotion: Bool, _ animation: Animation) -> Animation? {
        reduceMotion ? nil : animation
    }
}

extension AnyTransition {
    /// Now Playing rises out of the mini player or the player bar at the bottom of the window and
    /// sinks back into it: a slide and fade, since the split view's columns are separate hosting
    /// views and the artwork cannot grow out of the mini player's. Opacity and an offset only
    /// (ADR-0045): scaling the window-sized stage redrew its materials and shadows every frame.
    static var deeper: AnyTransition {
        .asymmetric(
            insertion: .opacity.combined(with: .offset(y: SwitchMotion.nowPlayingRise)),
            removal: .opacity.combined(with: .offset(y: SwitchMotion.nowPlayingSink))
        )
    }
}

/// Pages fade in and rise 8 pt when opened (`switching.page-in`, Fluid); a page you come back to
/// fades in (`switching.page-back`). Under reduced motion both are a fade of at most `dur-1`.
struct PageEntrance: ViewModifier {
    static let rise: CGFloat = SwitchMotion.pageRise

    @Environment(\.effects) private var effects
    @State private var visible = false
    @State private var risen = false

    func body(content: Content) -> some View {
        content
            .opacity(visible ? 1 : 0)
            .offset(y: risen || !effects.animates ? 0 : Self.rise)
            .onAppear {
                withAnimation(Motion.page(back: risen, reduceMotion: !effects.animates)) {
                    visible = true
                    risen = true
                }
            }
            .onDisappear { visible = false }
    }
}

extension View {
    func pageEntrance() -> some View {
        modifier(PageEntrance())
    }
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
        let formatter = DateComponentsFormatter()
        formatter.unitsStyle = .full
        formatter.allowedUnits = microseconds >= 3_600_000_000 ? [.hour, .minute, .second] : [.minute, .second]
        return formatter.string(from: TimeInterval(max(0, microseconds)) / 1_000_000) ?? from(microseconds: microseconds)
    }
}
