// The mini player's three layouts (ADR-0049 §1), drawn at the lengths the core gives (`MiniWindowSpec`):
// the Card, the cover with the lines and the buttons beside it; the Cover, whose lines and buttons show
// over a dark veil while it is pointed at; the Bar, one thin row. How many lines there are, and whether
// the line being sung has a place, is the core's too. A click on the cover opens Jellyfesh; in the Cover
// layout a double click does (MiniWindowGround), as a single press moves the window.

import SwiftUI

/// Card: the cover, and beside it the lines over the buttons.
struct MiniCard: View {
    var window: MiniWindowSpec

    var body: some View {
        HStack(alignment: .top, spacing: window.gap) {
            MiniArtworkButton(window: window)
            VStack(alignment: .leading, spacing: 0) {
                MiniLines(window: window)
                    .allowsHitTesting(false)
                Spacer(minLength: 0)
                MiniTransport(window: window)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .frame(height: window.cover)
            // The lines end before Close, where it is in the corner; elsewhere it has its own room.
            .padding(.trailing, window.closeAt == .corner ? window.close + 2 : 0)
        }
        .padding(.leading, window.padding)
        .padding(.trailing, window.endPadding)
        .padding(.top, window.padding)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .overlay(alignment: .bottom) { MiniProgress(window: window) }
    }
}

/// Bar: the cover, the lines and the buttons in one row.
struct MiniBar: View {
    var window: MiniWindowSpec

    var body: some View {
        HStack(spacing: window.gap) {
            MiniArtworkButton(window: window)
            MiniLines(window: window)
                .frame(maxWidth: .infinity, alignment: .leading)
                .allowsHitTesting(false)
            MiniTransport(window: window)
        }
        .padding(.leading, window.padding)
        .padding(.trailing, window.endPadding)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .bottom) { MiniProgress(window: window) }
    }
}

/// Cover: the picture alone, all of the window.
struct MiniPicture: View {
    var window: MiniWindowSpec
    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        ArtworkView(source: playback.playing?.artwork, size: window.cover, cornerRadius: 0)
            .allowsHitTesting(false)
    }
}

/// What lies over the picture while the window is pointed at: the lines and the buttons on a dark veil at
/// its bottom, white on any cover. Hidden it is there for nobody: the pointer and VoiceOver bring it back.
struct MiniCoverControls: View {
    var window: MiniWindowSpec
    var shown: Bool

    @Environment(ThemeStore.self) private var theme

    /// How far above the lines the veil begins.
    private static let fade: CGFloat = 40

    var body: some View {
        let dark = Color.black.opacity(Tokens.MiniWindow.scrim)
        VStack(spacing: Tokens.Space.s2) {
            MiniLines(window: window, onCover: true)
                .allowsHitTesting(false)
            MiniTransport(window: window)
        }
        .padding(.horizontal, window.inset)
        .padding(.bottom, window.inset)
        .frame(maxWidth: .infinity)
        .background {
            // At its full strength under the lines, which are read on it; the fade is above them.
            VStack(spacing: 0) {
                LinearGradient(colors: [.clear, dark], startPoint: .top, endPoint: .bottom)
                    .frame(height: Self.fade)
                dark
            }
            .padding(.top, -Self.fade)
            .allowsHitTesting(false)
        }
        .overlay(alignment: .bottom) { MiniProgress(window: window) }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .environment(\.palette, theme.palette(for: .dark))
        .opacity(shown ? 1 : 0)
        .allowsHitTesting(shown)
    }
}

/// The cover beside the lines: a click opens Jellyfesh.
private struct MiniArtworkButton: View {
    var window: MiniWindowSpec
    @Environment(PlaybackStore.self) private var playback
    @Environment(MiniPlayerStore.self) private var miniPlayer

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: window.coverCorner,
                                     style: window.shape == .capsule ? .circular : .continuous)
        Button {
            miniPlayer.openApp?()
        } label: {
            // Its corners are the core's, already at the look's scale.
            ArtworkView(source: playback.playing?.artwork, size: window.cover, cornerRadius: 0)
                .clipShape(shape)
                .contentShape(shape)
                .contentShape(.focusEffect, shape)
        }
        .buttonStyle(PressScaleStyle(scale: 0.97))
        .accessibilityLabel(Text("Open Jellyfesh"))
        .help(Text("Open Jellyfesh"))
    }
}

/// The title and the artist, or both on one line, and the line being sung where it has a place: its own, or
/// the artist's while there is one.
private struct MiniLines: View {
    var window: MiniWindowSpec
    /// Over a cover: white, and centred.
    var onCover = false

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: onCover ? .center : .leading, spacing: 1) {
            if let item = playback.playing {
                let second = NowPlayingLines.secondLine(item)
                switch window.lines {
                case .one:
                    row([item.title, second].compactMap { $0 }.joined(separator: " · "), size: window.title,
                        weight: .semibold)
                case .two:
                    row(item.title, size: window.title, weight: .semibold)
                    if window.lyrics {
                        MiniSungLine(size: window.lyric) { quiet(second) }
                            .frame(height: sungHeight)
                    } else {
                        quiet(second)
                    }
                case .three:
                    row(item.title, size: window.title, weight: .semibold)
                    quiet(second)
                    if window.lyrics {
                        MiniSungLine(size: window.lyric) { Color.clear }
                            .frame(height: sungHeight)
                    }
                }
            } else {
                row(String(localized: "Nothing Playing"), size: window.title, weight: .semibold, quiet: true)
            }
        }
        .multilineTextAlignment(onCover ? .center : .leading)
    }

    /// The sung line's row, as high whether it is there or not.
    private var sungHeight: CGFloat { (window.lyric * 1.35 * look.textScale).rounded(.up) }

    @ViewBuilder private func quiet(_ text: String?) -> some View {
        if let text {
            row(text, size: window.second, weight: .regular, quiet: true)
        }
    }

    private func row(_ text: String, size: CGFloat, weight: Font.Weight, quiet: Bool = false) -> some View {
        Text(verbatim: text)
            .lookFont(size: size, weight: weight)
            // White over a cover: at the veil's strength it is read on a white one.
            .foregroundStyle(onCover ? Color.white : palette[quiet ? Tokens.Ink.ink70 : Tokens.Ink.ink90])
            .lineLimit(1)
    }
}

/// The line being sung, filling word by word (the lyrics bar's line); `otherwise` without timed lyrics,
/// before the first line, and while another device plays.
private struct MiniSungLine<Otherwise: View>: View {
    var size: CGFloat
    @ViewBuilder var otherwise: Otherwise

    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics
    @Environment(\.effects) private var effects

    var body: some View {
        let uid = playback.nowPlaying?.uid
        Group {
            if let item = playback.playing, !item.isRemote, let document = lyrics.document(for: uid),
               let timeline = lyrics.timeline(for: uid) {
                TimelineView(LyricsSchedule(timeline: timeline, start: playback.scheduleStart(),
                                            active: effects.windowVisible)) { _ in
                    let ms = lyricMilliseconds(playback.positionUs())
                    if let index = timeline.place(atMs: ms).line, index < document.lines.count {
                        LyricsBarLine(line: document.lines[index], index: index, timeline: timeline, tMs: ms,
                                      fontSize: size, weight: .semibold)
                    } else {
                        otherwise
                    }
                }
            } else {
                otherwise
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Previous, Play or Pause, and Next.
private struct MiniTransport: View {
    var window: MiniWindowSpec
    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        HStack(spacing: Tokens.Space.s1) {
            Button {
                playback.previous()
            } label: {
                Image(systemName: "backward.fill")
            }
            .buttonStyle(IconButtonStyle(side: window.skip, glyph: window.glyph, prominent: true))
            .accessibilityLabel(Text("Previous"))
            .help(Text("Previous"))

            PlayPauseButton(.accent(window.play, glyph: window.glyph))

            Button {
                playback.next()
            } label: {
                Image(systemName: "forward.fill")
            }
            .buttonStyle(IconButtonStyle(side: window.skip, glyph: window.glyph, prominent: true))
            .accessibilityLabel(Text("Next"))
            .help(Text("Next"))
        }
        .fixedSize()
        .disabled(!playback.hasTrack)
    }
}

/// The song's progress along the window's bottom edge; nothing on a circle, which has its ring.
private struct MiniProgress: View {
    var window: MiniWindowSpec

    var body: some View {
        if window.progress == .line {
            MiniProgressLine(thickness: window.progressWidth)
                .padding(.horizontal, window.progressInset)
                .padding(.bottom, 1)
                .allowsHitTesting(false)
        }
    }
}

/// The song's progress as a ring along the circle's edge, from the top and clockwise: white on a dark
/// line, so that it is seen on any cover.
struct MiniProgressRing: View {
    var width: CGFloat

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.effects) private var effects
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        GeometryReader { circle in
            let length = CGFloat.pi * max(circle.size.width - width, 0)
            let step = barStepUs(durationUs: playback.durationUs, lengthPoints: length, scale: displayScale)
            let ring = Circle().inset(by: width / 2)
            ring
                .stroke(Color.black.opacity(0.4), lineWidth: width)
                .overlay {
                    TimelineView(ProgressSchedule(start: playback.scheduleStart(), stepUs: step, seconds: false,
                                                  active: effects.windowVisible)) { _ in
                        ring
                            .trim(from: 0, to: CGFloat(min(max(playback.progressFraction(), 0), 1)))
                            .stroke(Color.white.opacity(0.92), style: StrokeStyle(lineWidth: width, lineCap: .round))
                            .rotationEffect(.degrees(-90))
                    }
                }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
