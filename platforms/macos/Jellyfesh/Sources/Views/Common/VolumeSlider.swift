// Volume in the seek bar's style (v0.0.4): the same straight line between two speaker glyphs, ink-90
// over ink-30, with the hover thumb; the quiet glyph mutes. Dragging sends at most one command per
// 50 ms and the final value at the end (PlaybackStore). While a remote session runs it sets the
// playing device's volume (it has no mute), and the player hides it for a device without one.

import AppKit
import SwiftUI

struct VolumeSlider: View {
    @Environment(PlaybackStore.self) private var playback
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @FocusState private var focused: Bool
    @State private var dragging = false
    @State private var hovering = false

    private static let step: Float = 0.05
    /// The place of a speaker's glyph at each end of the line.
    private static let glyphWidth: CGFloat = 18

    var body: some View {
        let mutes = playback.canMute
        let volume = Double(mutes && playback.muted ? 0 : playback.displayVolume)
        let state: SeekBarState = dragging ? .drag : (hovering || focused ? .hover : .rest)
        let thickness = SeekGeometry.thickness(state)
        HStack(spacing: Tokens.Space.s3) {
            if mutes {
                Button {
                    playback.toggleMute()
                } label: {
                    Image(systemName: playback.muted ? "speaker.slash.fill" : "speaker.fill")
                }
                .buttonStyle(IconButtonStyle(.small))
                // The circle reaches past the glyph's place, so the line keeps its length and the
                // two speakers stay as far from it.
                .padding(.horizontal, (Self.glyphWidth - CircleSize.small.side) / 2)
                .accessibilityLabel(playback.muted ? Text("Unmute") : Text("Mute"))
                .help(playback.muted ? Text("Unmute") : Text("Mute"))
            } else {
                Image(systemName: "speaker.fill")
                    .frame(width: Self.glyphWidth)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .accessibilityHidden(true)
            }

            GeometryReader { geometry in
                let width = geometry.size.width
                let midY = geometry.size.height / 2
                let played = SeekGeometry.playedLength(fraction: volume, width: width)
                ZStack(alignment: .topLeading) {
                    Capsule()
                        .fill(palette[Tokens.Ink.ink30])
                        .frame(width: SeekGeometry.trackLength(width: width), height: thickness)
                        .position(x: width / 2, y: midY)
                    if played > 0 {
                        Capsule()
                            .fill(palette[Tokens.Ink.ink90])
                            .frame(width: max(played, thickness), height: thickness)
                            .position(x: SeekGeometry.inset + max(played, thickness) / 2, y: midY)
                    }
                    if SeekGeometry.showsThumb(state) {
                        RingedThumb()
                            .position(x: SeekGeometry.thumbCentre(fraction: volume, width: width), y: midY)
                            .transition(.scale(scale: 0.6).combined(with: .opacity))
                    }
                }
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { value in
                            dragging = true
                            playback.setVolume(Float(SeekGeometry.fraction(atX: value.location.x, width: width)), final: false)
                        }
                        .onEnded { value in
                            dragging = false
                            playback.setVolume(Float(SeekGeometry.fraction(atX: value.location.x, width: width)), final: true)
                        }
                )
            }
            .frame(height: 24)
            .animation(Motion.unless(!effects.animates, Motion.hover), value: state)
            .onHover { hovering = $0 }
            .focusable()
            // Focus thickens the line and shows the thumb, as on the seek bar.
            .focusEffectDisabled()
            .focused($focused)
            .onKeyPress(.leftArrow) {
                playback.nudgeVolume(by: -Self.step)
                return .handled
            }
            .onKeyPress(.rightArrow) {
                playback.nudgeVolume(by: Self.step)
                return .handled
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text("Volume"))
            .accessibilityValue(Text(volume, format: .percent.precision(.fractionLength(0))))
            .accessibilityAdjustableAction { direction in
                switch direction {
                case .increment: playback.nudgeVolume(by: Self.step)
                case .decrement: playback.nudgeVolume(by: -Self.step)
                @unknown default: break
                }
            }

            Image(systemName: "speaker.wave.2.fill")
                .frame(width: Self.glyphWidth)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .accessibilityHidden(true)
        }
        .font(.system(size: CircleSize.small.glyph, weight: .medium))
    }
}

/// The volume's mute button alone, where there is no room for the line (a narrow player bar or
/// dock); ⌘↑ and ⌘↓ still change the volume.
struct VolumeMuteButton: View {
    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        Button {
            playback.toggleMute()
        } label: {
            Image(systemName: playback.muted ? "speaker.slash.fill" : "speaker.wave.2.fill")
        }
        .buttonStyle(IconButtonStyle(.bar))
        .accessibilityLabel(playback.muted ? Text("Unmute") : Text("Mute"))
        .help(playback.muted ? Text("Unmute") : Text("Mute"))
    }
}

/// The volume folded into its button, in player bars narrower than 1,100 pt (docs/ui.md v0.0.10,
/// "Room for the title"): it opens the slider in a popover on the Panel Material. Scrolling over it
/// changes the volume, as ⌘↑ and ⌘↓ do, and VoiceOver adjusts it as it does the slider.
struct VolumeButton: View {
    @Environment(PlaybackStore.self) private var playback
    @State private var open = false

    private static let step: Float = 0.05

    var body: some View {
        let muted = playback.canMute && playback.muted
        let volume = Double(muted ? 0 : playback.displayVolume)
        Button {
            open.toggle()
        } label: {
            Image(systemName: Self.symbol(volume: volume))
        }
        .buttonStyle(IconButtonStyle(.bar))
        .modifier(ScrollChangesVolume())
        .accessibilityLabel(Text("Volume"))
        .accessibilityValue(Text(volume, format: .percent.precision(.fractionLength(0))))
        .accessibilityAdjustableAction { direction in
            switch direction {
            case .increment: playback.nudgeVolume(by: Self.step)
            case .decrement: playback.nudgeVolume(by: -Self.step)
            @unknown default: break
            }
        }
        .help(Text("Volume"))
        .popover(isPresented: $open, arrowEdge: .top) {
            VolumeSlider()
                .frame(width: 220)
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s3)
                .panelSurface()
        }
    }

    /// The speaker for the volume shown: silent, then one to three waves.
    static func symbol(volume: Double) -> String {
        if volume <= 0 { return "speaker.slash.fill" }
        if volume < 0.34 { return "speaker.wave.1.fill" }
        if volume < 0.67 { return "speaker.wave.2.fill" }
        return "speaker.wave.3.fill"
    }

    /// The change a scroll makes: a wheel's line is a step, a trackpad's point a tenth of one.
    static func scrollChange(deltaY: CGFloat, precise: Bool) -> Float {
        Float(deltaY) * (precise ? step / 10 : step)
    }
}

/// Scrolling over the view changes the volume while the pointer is over it; the scroll goes no
/// further.
private struct ScrollChangesVolume: ViewModifier {
    @Environment(PlaybackStore.self) private var playback
    @State private var monitor: Any?

    func body(content: Content) -> some View {
        content
            .onHover { inside in
                if inside { install() } else { remove() }
            }
            .onDisappear { remove() }
    }

    private func install() {
        guard monitor == nil else { return }
        let playback = self.playback
        monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
            let change = VolumeButton.scrollChange(deltaY: event.scrollingDeltaY,
                                                   precise: event.hasPreciseScrollingDeltas)
            if change != 0 {
                playback.setVolume(playback.displayVolume + change, final: false)
            }
            return nil
        }
    }

    private func remove() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
    }
}
