// The capsule player for windows under 900 pt (docs/ui.md, "The player bar and the mini player";
// the look calls it the mini-player, which is not the mini player window, MiniPlayerView):
// a floating Veil capsule with round ends and a round artwork, as on the web, Windows, Linux and
// Android, two lines of type, play and next (never accent-filled, COL-04). Its progress is a
// straight 2 pt line along the bottom edge, inset by the round ends, redrawn only when it grows by
// a pixel. Clicking it opens Now Playing. While a remote session runs it shows the session's track
// with "Playing on {Device}" (ADR-0018). The look's Floating style makes it a smaller capsule
// (ADR-0020).

import SwiftUI

struct CapsulePlayer: View {
    /// A smaller capsule, for the look's Floating style.
    var floating = false

    @Environment(PlaybackStore.self) private var playback
    @Environment(Router.self) private var router
    /// The song stays on the capsule while it goes, when the queue has ended.
    @State private var last: PlayingItem?

    var body: some View {
        let playing = playback.playing
        if let item = playing ?? last {
            FloatingGlass(cornerRadius: radius) {
                HStack(spacing: Tokens.Space.s3) {
                    Button {
                        router.showNowPlaying(true)
                    } label: {
                        HStack(spacing: Tokens.Space.s3) {
                            PlayerArtwork(item: item, size: 44, radius: 44 / 2)
                            SongPassing(item: item) { item in
                                if let item { NowPlayingLines(item: item) }
                            }
                            Spacer(minLength: 0)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(Text(CapsulePlayer.label(for: item)))
                    .accessibilityHint(Text("Opens Now Playing"))
                    .help(Text("Show Now Playing"))

                    // The song's heart, between the title and play (docs/ui.md v0.0.10).
                    NowPlayingHeart()

                    HStack(spacing: 0) {
                        PlayPauseButton(.glyph(.large))
                        Button {
                            playback.next()
                        } label: {
                            Image(systemName: "forward.fill")
                        }
                        .buttonStyle(IconButtonStyle(.large, prominent: true))
                        .accessibilityLabel(Text("Next"))
                        .help(Text("Next"))
                    }
                }
                .padding(10)
                .padding(.horizontal, floating ? Tokens.Space.s2 : 0)
                .frame(height: Tokens.Player.miniHeight)
                .frame(maxWidth: floating ? 400 : 560)
                .overlay(alignment: .bottom) {
                    MiniProgressLine()
                        .padding(.horizontal, radius)
                        .padding(.bottom, 1)
                }
            }
            .elevation(Tokens.Elevation.shadow2)
            .padding(.horizontal, LuminousGeometry.playerMargin)
            .padding(.bottom, LuminousGeometry.playerMargin)
            .onChange(of: playing, initial: true) { _, now in last = now ?? last }
        }
    }

    /// The capsule's round ends (`r-full`), floating or not.
    private var radius: CGFloat {
        SeekGeometry.capsuleRadius
    }

    static func label(for item: PlayingItem) -> String {
        if let second = NowPlayingLines.secondLine(item) {
            return String(localized: "Now Playing: \(item.title), \(second)")
        }
        return String(localized: "Now Playing: \(item.title)")
    }
}

/// The title and the line under it (the mini player and the player bar): the artist, or for a
/// remote session "Playing on {Device}", with its last error in a quieter line below.
struct NowPlayingLines: View {
    var item: PlayingItem
    /// The player bar's: the second line is the artist and the album, each opening its page
    /// (NowPlayingNames, docs/ui.md v0.0.10).
    var links = false
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(item.title)
                .lookFont(size: 14, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .lineLimit(1)
            if links, !item.isRemote, item.artist?.nilIfEmpty != nil || item.album?.nilIfEmpty != nil {
                NowPlayingNames(item: item)
                    .lookFont(size: 12)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            } else if let second = Self.secondLine(item) {
                Text(second)
                    .lookFont(size: 12)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .lineLimit(1)
            }
            if let error = item.remote?.error {
                Text(error)
                    .lookFont(size: 11)
                    .foregroundStyle(palette[Tokens.Ink.ink50])
                    .lineLimit(1)
                    .help(error)
            }
        }
    }

    /// The artist; "Playing on {Device}" (or the service) for a remote session.
    static func secondLine(_ item: PlayingItem) -> String? {
        if let remote = item.remote {
            return RemoteText.playingOn(remote)
        }
        return item.artist?.nilIfEmpty
    }
}

/// The words of a remote session (docs/ui.md, "Links and remote playback").
enum RemoteText {
    /// "Playing on {Device}"; the service's name while the device is not known yet.
    static func playingOn(_ remote: PlayingItem.Remote) -> String {
        if let device = remote.device {
            return String(localized: "Playing on \(device)")
        }
        return remote.service
    }

    static func lyricsHidden(service: String) -> String {
        String(localized: "Lyrics aren't shown while \(service) plays.")
    }

    static func upNextElsewhere(service: String) -> String {
        String(localized: "Up Next is in \(service).")
    }
}

/// Play or pause, morphing into each other (an SF Symbol replace). On the mini player
/// a plain glyph button (never accent-filled); on Now Playing and the player bar the accent circle.
struct PlayPauseButton: View {
    enum Look {
        /// The accent circle, this wide: Now Playing's dock 54 pt, the player bar 44 pt, each larger
        /// than the buttons beside it; the mini player's, with its glyph's size, is the core's.
        case accent(CGFloat, glyph: CGFloat? = nil)
        /// A glyph like the buttons beside it.
        case glyph(CircleSize)
    }

    private let look: Look
    @Environment(PlaybackStore.self) private var playback
    @Environment(\.effects) private var effects

    init(_ look: Look) {
        self.look = look
    }

    var body: some View {
        let playing = playback.isPlaying
        let button = Button {
            playback.togglePlayPause()
        } label: {
            Image(systemName: playing ? "pause.fill" : "play.fill")
                .contentTransition(effects.moves.shapeChange)
        }
        Group {
            switch look {
            case .accent(let size, let glyph):
                button.buttonStyle(PlayButtonStyle(size: size, glyph: glyph))
            case .glyph(let size):
                button.buttonStyle(IconButtonStyle(size, prominent: true))
            }
        }
        .animation(effects.moves.shapes, value: playing)
        .accessibilityLabel(playing ? Text("Pause") : Text("Play"))
        .help(playing ? Text("Pause") : Text("Play"))
    }
}

/// The capsule's and the mini player's progress: a straight line (`player.mini-progress` thick), the
/// rest faint and the played part in ink-90, one step per device pixel.
struct MiniProgressLine: View {
    var thickness: CGFloat = SeekGeometry.miniProgress

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.displayScale) private var displayScale
    @State private var width: CGFloat = 0

    var body: some View {
        let step = barStepUs(durationUs: playback.durationUs, lengthPoints: width, scale: displayScale)
        TimelineView(ProgressSchedule(start: playback.scheduleStart(), stepUs: step, seconds: false,
                                      active: effects.windowVisible)) { _ in
            let fraction = playback.progressFraction()
            ZStack(alignment: .leading) {
                Capsule().fill(palette[Tokens.Ink.ink10])
                Capsule()
                    .fill(palette[Tokens.Ink.ink90])
                    .frame(width: width * CGFloat(min(max(fraction, 0), 1)))
            }
        }
        .frame(height: thickness)
        .background {
            GeometryReader { geometry in
                Color.clear
                    .onAppear { width = geometry.size.width }
                    .onChange(of: geometry.size.width) { _, value in width = value }
            }
        }
        .accessibilityHidden(true)
    }
}
