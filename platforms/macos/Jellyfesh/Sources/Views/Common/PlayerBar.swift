// The player bar in windows 900 pt and wider (docs/ui.md, "The player bar and the mini player";
// Luminous): a floating Veil capsule 80 pt high with r-2xl corners, at most 1280 pt wide, the pages
// fading out just above it. In the web's order:
// * the artwork and two lines, the second being the line sung now while the lyrics bar shows
//   (LyricsBarView); they open Now Playing, but the artist and the album in the second line open
//   their pages; then the song's heart, 32 pt outside the lines' widths (docs/ui.md v0.0.10);
// * shuffle, previous, play, next and repeat (play is the only accent fill) above the seek bar with
//   its times;
// * the quality badge and its menu (QualityBadge, ADR-0026 §3);
// * Lyrics, Queue, the device button while a remote source plays, and the volume;
// * the mini player button (MiniPlayerStore) and More: the song's menu, Desktop Lyrics
//   (NowPlayingMoreMenu).
// The columns are laid out as the web's grid lays them out (PlayerBarColumns): each keeps to its
// own width, so nothing in the bar overlaps at any width (v0.0.9); the title, the artist and the
// translation end with "…", the sung line fades at the column's edge. The title keeps its v0.0.9
// room beside the heart (docs/ui.md v0.0.10, "Room for the title"): in a bar narrower than
// 1,100 pt the volume's line folds into its button, which opens it in a popover; narrower, the mini
// player button moves into More; narrower still, Lyrics and Queue go, as in v0.0.9
// (PlayerBarLayout). While a remote session runs the bar shows its track with
// "Playing on {Device}" (ADR-0018). Liquid Glass on macOS 26, like the capsule (FloatingGlass).

import SwiftUI

/// What the player bar has room for, by its own width (beside the sidebar it is the window's width
/// less 280 pt), and how its columns share that width. The web's container queries and grid.
enum PlayerBarLayout {
    /// The volume line shows from here; narrower, it folds into its button (VolumeButton), which
    /// opens it in a popover (docs/ui.md v0.0.10, "Room for the title"; the first to fold).
    static let volumeLineMinWidth: CGFloat = 1100
    /// The mini player button shows from here; narrower, it is Open Mini Player in More (the
    /// second to fold), so the owner's bar of about 760 pt keeps its title's v0.0.9 room.
    static let miniPlayerButtonMinWidth: CGFloat = 800
    /// Lyrics and Queue show from here, as in v0.0.9 (the last to fold); narrower, Now Playing
    /// still has them (⌥⌘L, ⌥⌘U).
    static let paneButtonsMinWidth: CGFloat = 760

    /// The space before the artwork and after the last tool, and between the columns.
    static let leadingInset: CGFloat = Tokens.Space.s2
    static let trailingInset: CGFloat = Tokens.Space.s4
    static let columnSpacing: CGFloat = Tokens.Space.s4
    /// The artwork and lines' least width (the web's `minmax(112px, 1fr)`).
    static let linesMinWidth: CGFloat = 112
    /// The width the artwork and lines grow to before the transport grows past its narrowest, so a
    /// window around 1000 pt still shows a title of about 14 characters (docs/ui.md, v0.0.9).
    static let linesComfortableWidth: CGFloat = 280
    /// The song's heart after the lines, and the 4 pt before it: outside the lines' own widths, at
    /// every width (docs/ui.md v0.0.10).
    static let heartColumn: CGFloat = RowColumns.heart + Tokens.Space.s1
    /// The transport's narrowest (its five buttons) and widest, with the scrubber under it (the
    /// web's `minmax(232px, 340px)`; the buttons here are 220 pt).
    static let transportWidths: ClosedRange<CGFloat> = 220...340

    static func showsVolumeLine(barWidth: CGFloat) -> Bool { barWidth >= volumeLineMinWidth }
    static func showsPaneButtons(barWidth: CGFloat) -> Bool { barWidth >= paneButtonsMinWidth }
    /// The volume's button, wherever its line has no room.
    static func showsVolumeButton(barWidth: CGFloat) -> Bool { !showsVolumeLine(barWidth: barWidth) }
    static func showsMiniPlayerButton(barWidth: CGFloat) -> Bool { barWidth >= miniPlayerButtonMinWidth }

    /// The widths of the first column (the artwork, the lines and the heart) and the transport
    /// column in a row `width` wide whose tools take `tools`: the lines grow to their comfortable
    /// width first, then the transport to its widest, then the lines take the rest (docs/ui.md,
    /// v0.0.9); the heart's column comes on top of the lines' (v0.0.10). The three columns and the
    /// two gaps never add up to more than `width` while it holds the tools and the narrowest
    /// transport.
    static func columns(width: CGFloat, tools: CGFloat) -> (lines: CGFloat, transport: CGFloat) {
        let free = max(0, width - tools - 2 * columnSpacing)
        let transport = min(max(free - linesComfortableWidth - heartColumn, transportWidths.lowerBound),
                            transportWidths.upperBound, free)
        return (lines: free - transport, transport: transport)
    }
}

/// The bar's three columns as the web lays them out: the tools at their own width at the end, then
/// the artwork and lines and the transport as `PlayerBarLayout.columns` shares the rest (the lines
/// up to 280 pt first, then the transport up to 340 pt, then the lines again). Each column is offered its width and no
/// more, so none runs into the next.
struct PlayerBarColumns: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let ideal = sizes.reduce(PlayerBarLayout.columnSpacing * CGFloat(max(sizes.count - 1, 0))) { $0 + $1.width }
        return CGSize(width: proposal.width ?? ideal, height: proposal.height ?? (sizes.map(\.height).max() ?? 0))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 3 else {
            // Not the bar's three columns: side by side at their own widths.
            var x = bounds.minX
            for subview in subviews {
                let size = subview.sizeThatFits(.unspecified)
                subview.place(at: CGPoint(x: x, y: bounds.midY), anchor: .leading, proposal: ProposedViewSize(size))
                x += size.width + PlayerBarLayout.columnSpacing
            }
            return
        }
        let tools = subviews[2].sizeThatFits(.unspecified)
        let columns = PlayerBarLayout.columns(width: bounds.width, tools: tools.width)
        subviews[0].place(at: CGPoint(x: bounds.minX, y: bounds.midY), anchor: .leading,
                          proposal: ProposedViewSize(width: columns.lines, height: bounds.height))
        subviews[1].place(at: CGPoint(x: bounds.minX + columns.lines + PlayerBarLayout.columnSpacing, y: bounds.midY),
                          anchor: .leading, proposal: ProposedViewSize(width: columns.transport, height: bounds.height))
        subviews[2].place(at: CGPoint(x: bounds.maxX, y: bounds.midY), anchor: .trailing,
                          proposal: ProposedViewSize(tools))
    }
}

struct PlayerBar: View {
    @Environment(PlaybackStore.self) private var playback
    @State private var width: CGFloat = 1000
    /// The song stays on the bar while it goes, when the queue has ended.
    @State private var last: PlayingItem?

    var body: some View {
        let playing = playback.playing
        if let item = playing ?? last {
            FloatingGlass(cornerRadius: LuminousGeometry.barRadius) {
                content(item)
            }
            .elevation(Tokens.Elevation.shadow2)
            .frame(maxWidth: 1280)
            .background {
                GeometryReader { geometry in
                    Color.clear
                        .onAppear { width = geometry.size.width }
                        .onChange(of: geometry.size.width) { _, value in width = value }
                }
            }
            .padding(.horizontal, LuminousGeometry.playerMargin)
            .padding(.bottom, LuminousGeometry.playerMargin)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text("Player"))
            .onChange(of: playing, initial: true) { _, now in last = now ?? last }
        }
    }

    private func content(_ item: PlayingItem) -> some View {
        PlayerBarColumns() {
            PlayerBarNowPlaying(item: item)
                .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)

            VStack(spacing: 0) {
                PlayerBarTransport()
                SeekBar()
            }
            .frame(minWidth: 0, maxWidth: .infinity)

            PlayerBarTools(item: item, volumeLine: PlayerBarLayout.showsVolumeLine(barWidth: width),
                           paneButtons: PlayerBarLayout.showsPaneButtons(barWidth: width),
                           volumeButton: PlayerBarLayout.showsVolumeButton(barWidth: width),
                           miniPlayerButton: PlayerBarLayout.showsMiniPlayerButton(barWidth: width))
        }
        .padding(.leading, PlayerBarLayout.leadingInset)
        .padding(.trailing, PlayerBarLayout.trailingInset)
        .frame(height: Tokens.Player.barHeight)
    }
}

/// The artwork and the two lines, which open Now Playing (a soft fill on hover), then the song's
/// heart. The names in the second line are links of their own (docs/ui.md v0.0.10), so the
/// artwork and lines are not one button: a click, Return or Space opens Now Playing, and VoiceOver
/// hears them as a button. The lines take what the column leaves beside the artwork and the heart.
private struct PlayerBarNowPlaying: View {
    var item: PlayingItem

    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    @State private var hovering = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rXl), style: .continuous)
        HStack(spacing: Tokens.Space.s1) {
            HStack(spacing: Tokens.Space.s3) {
                PlayerArtwork(item: item, size: 56, radius: Tokens.Radius.rLg, elevation: Tokens.Elevation.shadow1)
                SongPassing(item: item) { item in
                    if let item {
                        PlayerBarLines(item: item, links: true)
                            .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(.leading, 6)
            .padding(.trailing, Tokens.Space.s2)
            .frame(height: 68)
            .background(shape.fill(hovering ? palette[Tokens.Line.fillHover] : .clear))
            .contentShape(shape)
            .onTapGesture { openNowPlaying() }
            .onHover { hovering = $0 }
            .focusable(interactions: .activate)
            .onKeyPress(.return) {
                openNowPlaying()
                return .handled
            }
            .onKeyPress(.space) {
                openNowPlaying()
                return .handled
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(CapsulePlayer.label(for: item)))
            .accessibilityHint(Text("Opens Now Playing"))
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { openNowPlaying() }
            .help(Text("Show Now Playing"))
            NowPlayingHeart()
        }
    }

    private func openNowPlaying() {
        router.showNowPlaying(true)
    }
}

/// The song's artwork in the player, which grows into Now Playing's (CoverFlight): that one is made ready in its own
/// size while the song plays, so that it is there when it is asked for.
struct PlayerArtwork: View {
    var item: PlayingItem
    var size: CGFloat
    var radius: CGFloat
    var elevation: Shadow?

    @Environment(Router.self) private var router
    @Environment(\.artworkLoader) private var loader
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        SongPassing(item: item, alignment: .center) { item in
            ArtworkView(source: item?.artwork, size: size, cornerRadius: radius, elevation: elevation)
                .coverPort(router.player, cover: item?.artwork, radius: radius, elevation: elevation)
        }
        .task(id: item.artwork) {
            guard let loader, let artwork = item.artwork else { return }
            _ = await loader.image(artwork, pixels: Int(LuminousGeometry.stageArtwork * displayScale))
        }
    }
}

/// Shuffle, previous, play, next and repeat.
private struct PlayerBarTransport: View {
    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        HStack(spacing: Tokens.Space.s1) {
            Button {
                playback.toggleShuffle()
            } label: {
                Image(systemName: "shuffle")
            }
            .buttonStyle(ToggleButtonStyle(isOn: playback.shuffle, size: .bar))
            .accessibilityLabel(Text("Shuffle"))
            .accessibilityValue(playback.shuffle ? Text("On") : Text("Off"))
            .help(Text("Shuffle"))

            Button {
                playback.previous()
            } label: {
                Image(systemName: "backward.end")
            }
            .buttonStyle(IconButtonStyle(.bar, prominent: true))
            .accessibilityLabel(Text("Previous"))
            .help(Text("Previous"))

            PlayPauseButton(.accent(44))

            Button {
                playback.next()
            } label: {
                Image(systemName: "forward.end")
            }
            .buttonStyle(IconButtonStyle(.bar, prominent: true))
            .accessibilityLabel(Text("Next"))
            .help(Text("Next"))

            Button {
                playback.cycleRepeat()
            } label: {
                ChangingSymbol(name: playback.repeatMode == .one ? "repeat.1" : "repeat")
            }
            .buttonStyle(ToggleButtonStyle(isOn: playback.repeatMode != .off, size: .bar))
            .accessibilityLabel(Text("Repeat"))
            .help(Text("Repeat"))
        }
    }
}

/// The quality badge, Lyrics and Queue (when there is room), the device button while a remote
/// source plays, the volume (its line, or its button), the mini player button (when there is room;
/// else it is in More) and More, at their own width.
private struct PlayerBarTools: View {
    var item: PlayingItem
    var volumeLine: Bool
    var paneButtons: Bool
    var volumeButton: Bool
    var miniPlayerButton: Bool

    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(Router.self) private var router
    @Environment(MiniPlayerStore.self) private var miniPlayer
    @Environment(RadioStore.self) private var radio

    var body: some View {
        HStack(spacing: 2) {
            // While Radio plays (ADR-0035): its glyph, "Playing from Radio", opening the queue.
            if radio.isPlaying {
                Button {
                    router.showNowPlaying(true, panel: .queue)
                } label: {
                    Image(systemName: radioSymbol)
                }
                .buttonStyle(IconButtonStyle(.bar))
                .accessibilityLabel(Text("Playing from Radio"))
                .help(Text("Playing from Radio"))
            }

            if let menu = playback.qualityMenu(chosen: settings.current.streamingQuality) {
                QualityBadge(content: menu) { level in
                    settings.update { $0.streamingQuality = level }
                }
                .padding(.trailing, Tokens.Space.s1)
            }

            if paneButtons {
                Button {
                    router.showNowPlaying(true, panel: .lyrics)
                } label: {
                    Image(systemName: "quote.bubble")
                }
                .buttonStyle(IconButtonStyle(.bar))
                .accessibilityLabel(Text("Lyrics"))
                .help(Text("Lyrics"))

                Button {
                    router.showNowPlaying(true, panel: .queue)
                } label: {
                    Image(systemName: "list.bullet")
                }
                .buttonStyle(IconButtonStyle(.bar))
                .accessibilityLabel(Text("Queue"))
                .help(Text("Queue"))
            }

            if item.isRemote {
                RemoteDevicesButton()
            }

            if playback.showsVolume {
                if volumeLine {
                    VolumeSlider()
                        .frame(width: 150)
                        .padding(.horizontal, Tokens.Space.s1)
                } else if volumeButton {
                    VolumeButton()
                }
            }

            if miniPlayerButton {
                Button {
                    miniPlayer.toggle()
                } label: {
                    Image(systemName: "pip")
                }
                .buttonStyle(ToggleButtonStyle(isOn: miniPlayer.shown, size: .bar))
                .accessibilityLabel(miniPlayer.shown ? Text("Close Mini Player") : Text("Open Mini Player"))
                .help(miniPlayer.shown ? Text("Close Mini Player") : Text("Open Mini Player"))
            }

            NowPlayingMoreMenu(miniPlayerItem: !miniPlayerButton)
        }
        .fixedSize()
    }
}
