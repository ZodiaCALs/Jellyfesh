// Now Playing as a stage (Luminous, docs/ui.md): the backdrop of the chosen style behind
// everything (the core's Artwork bake by default), the artwork at 380 pt on shadow-3 with the title
// (`type-roles.now-playing-title`) and the artist under it, the chosen pane (Lyrics, Queue, Info) on
// the right, and every control in one floating Veil dock: shuffle, previous, play, next, repeat,
// the scrubber with its times, the volume, and on the right the device button and More. Library,
// the Lyrics/Queue/Info control and the mini player button float at the top. The artwork shrinks
// to 88 % while paused and springs back on play. While a remote session runs it shows the
// session's track (ADR-0018). A customized look may lay it out as a large cover with the line
// being sung below it (Artwork) or as the pane across the window with a small cover in the corner
// (Lyrics; ADR-0020). From v0.1.1 the backdrop may be Fluid (ADR-0039, Jellyfesh Pro): the look
// says whether the core draws it. ADR-0038: the artists and the album under the title are links to
// their pages (NowPlayingExtras.swift); Show Translations and Vinyl sit beside the mini player
// button; the vinyl record takes the artwork's place while the look says so.

import SwiftUI

struct NowPlayingView: View {
    @Environment(SettingsStore.self) private var settings
    @Environment(Router.self) private var router
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    var body: some View {
        let style = look.backdrop(setting: settings.current.nowPlayingBackground)
        ZStack {
            NowPlayingBackdrop(style: style)
            GeometryReader { geometry in
                let width = geometry.size.width
                let height = geometry.size.height
                let narrow = width <= ShellLayout.narrowMax
                let arrangement = LuminousGeometry.nowPlayingArrangement(look.nowPlaying, panel: router.panel, narrow: narrow)
                let spaces = LuminousGeometry.stageSpaces(arrangement, width: width)
                VStack(spacing: 0) {
                    NowPlayingBar(narrow: narrow)
                    switch arrangement {
                    case .stage:
                        let side = LuminousGeometry.stageArtworkSide(width: width, height: height)
                        HStack(alignment: .center, spacing: spaces.between) {
                            StageArtwork(style: style, side: side)
                                .frame(width: side)
                            panel
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                .rises(3, always: true)
                        }
                        .padding(.horizontal, spaces.margin)
                        .padding(.top, Tokens.Space.s2)
                        .padding(.bottom, Tokens.Space.s5)
                    case .cover:
                        let side = LuminousGeometry.coverArtworkSide(width: width, height: height)
                        VStack(spacing: Tokens.Space.s5) {
                            Spacer(minLength: 0)
                            StageArtwork(style: style, side: side)
                                .frame(width: side)
                            NowPlayingSungLine(fontSize: 26)
                                .frame(maxWidth: 900)
                                .rises(3, always: true)
                            Spacer(minLength: 0)
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .padding(.horizontal, spaces.margin)
                        .padding(.bottom, Tokens.Space.s5)
                    case .widePane:
                        HStack(alignment: .top, spacing: spaces.between) {
                            CornerCover()
                            panel
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                .rises(3, always: true)
                        }
                        .padding(.horizontal, spaces.margin)
                        .padding(.top, Tokens.Space.s2)
                        .padding(.bottom, Tokens.Space.s5)
                    }
                    NowPlayingDock(compact: width < NowPlayingDock.compactBelow)
                        .nowPlayingFrame("dock")
                        .padding(.horizontal, width >= 1100 ? 96 : 32)
                        .padding(.bottom, LuminousGeometry.dockMargin)
                        .rises(2, always: true)
                }
                .frame(width: width, height: geometry.size.height)
                .overlay(alignment: .topLeading) {
                    LyricsLookLayer(place: LuminousGeometry.lookMenu(arrangement, width: width, height: height))
                }
                .nowPlayingFrame("now playing")
            }
        }
        .environment(\.buttonGround, .stage)
        .onExitCommand {
            if !router.leaveLyricsLook() { router.showNowPlaying(false) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Now Playing"))
    }

    private var panel: some View {
        Sections(shown: router.panel, order: NowPlayingPanel.allCases) { panel in
            switch panel {
            case .lyrics:
                LyricsPanel()
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { router.lyricsPane = $0 }
                    .onDisappear { router.lyricsPane = .zero }
            case .queue: QueuePanel()
            case .info: InfoPanel()
            case .comments: CommentsPanel()
            }
        }
    }
}

/// The blurred artwork, baked by the core and tone-mapped for contrast (Artwork, deviation D1), or
/// the Blurred Cover (ADR-0029): the cover itself, blurred and toned once by the core, filling the
/// window and scaled up smoothly. Either crossfades on track change. The Luminous field at the
/// artwork hue otherwise (Misty), and while the track has no cover. Fluid (ADR-0039): the cover's
/// colours in glows that move slowly over the field (FluidBackdrop).
struct NowPlayingBackdrop: View {
    var style: BackdropOption

    @Environment(ThemeStore.self) private var theme
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look
    @Environment(\.artworkLoader) private var loader
    @State private var image: NSImage?
    @State private var shownPath: String?

    var body: some View {
        let path = Self.path(for: style, theme: theme, dark: colorScheme == .dark)
        // Until the first picture has shown, the one already in memory shows at once: Now Playing
        // opens with its backdrop in its first frame instead of fading it in afterwards (ADR-0045).
        let first = shownPath == nil ? Self.cached(path, loader: loader) : nil
        ZStack {
            MistyField()
            if style == .fluid, let spec = look.state.fluid {
                FluidBackdrop(spec: spec, colors: theme.fluid(dark: colorScheme == .dark),
                              moving: effects.animates && effects.windowVisible,
                              crossfades: effects.animates)
            }
            if let picture = first ?? image, let id = first == nil ? shownPath : path {
                // The window's size, filled by the picture: the picture alone would take the size
                // that fills the window (a square one as tall as the window is wide), and Now
                // Playing would be laid out at that height, its bar above the window's top and its
                // dock below its bottom.
                Color.clear
                    .overlay {
                        Image(nsImage: picture)
                            .resizable()
                            // The Blurred Cover is small: it scales up smoothly, with no blur added here.
                            .interpolation(.high)
                            .scaledToFill()
                    }
                    .clipped()
                    .id(id)
                    .transition(.opacity)
            }
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
        .task(id: path) {
            // Shown from memory already (above): it stays, with nothing to fade.
            let wasShown = shownPath == nil && Self.cached(path, loader: loader) != nil
            var loaded: NSImage?
            if let path, let loader {
                loaded = await loader.image(.file(path), pixels: 512)
            }
            guard !Task.isCancelled else { return }
            let show = {
                image = loaded
                shownPath = loaded == nil ? nil : path
            }
            if wasShown {
                show()
            } else {
                withAnimation(effects.moves.colours, show)
            }
        }
    }

    /// The decoded picture for `path` if the loader has it in memory.
    private static func cached(_ path: String?, loader: ArtworkLoader?) -> NSImage? {
        guard let path, let loader else { return nil }
        return loader.cached(.file(path), pixels: 512)
    }

    /// The baked picture the chosen background draws, for an appearance; nil for Misty.
    static func path(for style: BackdropOption, theme: ThemeStore, dark: Bool) -> String? {
        switch style {
        case .artwork: return theme.backdrop(dark: dark)
        case .blurredCover: return theme.blurredCover(dark: dark)
        case .misty, .fluid: return nil
        }
    }
}

/// Library, the Lyrics/Queue/Info control and the mini player button (as on Windows), floating at
/// the top of the stage.
struct NowPlayingBar: View {
    /// Of a narrow window: it has room for fewer buttons.
    var narrow = false

    @Environment(Router.self) private var router
    @Environment(PlaybackStore.self) private var playback
    @Environment(SourcesStore.self) private var sources
    @Environment(\.effects) private var effects

    var body: some View {
        @Bindable var router = router
        let comments = CommentsModel.item(for: playback.nowPlaying?.track, remote: playback.isRemote,
                                          showsComments: { sources.plugin($0)?.hasComments == true }) != nil
        StageBarColumns(spacing: Tokens.Space.s2) {
            Button {
                router.showNowPlaying(false)
            } label: {
                Label("Library", systemImage: "chevron.left")
            }
            .buttonStyle(PillButtonStyle(size: .bar))
            .accessibilityLabel(Text("Back to Library"))
            .help(Text("Back to Library"))
            .nowPlayingFrame("Library")

            SegmentedControl(
                selection: $router.panel,
                options: Self.panes(comments: comments),
                label: "Now Playing views",
                size: .bar
            )
            .onChange(of: comments) { _, shown in
                // A song whose source shows no comments goes back to its lyrics.
                if !shown && router.panel == .comments { router.panel = .lyrics }
            }
            .nowPlayingFrame("views")

            HStack(spacing: Tokens.Space.s2) {
                NowPlayingToolButtons(narrow: narrow)
                    .nowPlayingFrame("tools")
                NowPlayingMiniPlayerButton()
                    .nowPlayingFrame("mini player")
            }
        }
        .padding(.horizontal, LuminousGeometry.stageBarMargin)
        .frame(height: LuminousGeometry.stageBarHeight)
    }

    /// Lyrics, Queue and Info, and Comments where the song's source shows them.
    private static func panes(comments: Bool) -> [SegmentedControl<NowPlayingPanel>.Option] {
        var panes: [SegmentedControl<NowPlayingPanel>.Option] = [
            .init(value: .lyrics, title: "Lyrics"),
            .init(value: .queue, title: "Queue"),
            .init(value: .info, title: "Info"),
        ]
        if comments {
            panes.append(.init(value: .comments, title: "Comments"))
        }
        return panes
    }
}

/// The bar's three parts: one at each end, and one in the window's middle, which moves aside in a
/// narrow window instead of lying over the buttons at an end (LuminousGeometry.barMiddle).
private struct StageBarColumns: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let own = sizes.reduce(0) { $0 + $1.width } + CGFloat(max(sizes.count - 1, 0)) * spacing
        return CGSize(width: proposal.replacingUnspecifiedDimensions(by: CGSize(width: own, height: 0)).width,
                      height: sizes.map(\.height).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 3 else { return }
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let middle = LuminousGeometry.barMiddle(width: bounds.width, leading: sizes[0].width, middle: sizes[1].width,
                                                trailing: sizes[2].width, spacing: spacing)
        let starts = [0, middle, bounds.width - sizes[2].width]
        for (subview, start) in zip(subviews, starts) {
            subview.place(at: CGPoint(x: bounds.minX + start, y: bounds.midY), anchor: .leading, proposal: .unspecified)
        }
    }
}

/// Open Mini Player, or Close Mini Player while it is open: a round Veil button at the top right of
/// the stage, like the way back, as Windows has it. View › Open Mini Player (⌥⌘M) and the player
/// bar's button do the same outside Now Playing.
private struct NowPlayingMiniPlayerButton: View {
    @Environment(MiniPlayerStore.self) private var miniPlayer

    var body: some View {
        let label = miniPlayer.shown ? Text("Close Mini Player") : Text("Open Mini Player")
        Button {
            miniPlayer.toggle()
        } label: {
            Image(systemName: "pip")
        }
        .buttonStyle(IconButtonStyle(.bar, backing: .veil))
        .accessibilityLabel(label)
        .help(label)
    }
}

/// Where Now Playing's way back, views control, mini player button and dock land in the window, and
/// Now Playing itself and the pages under it, in points from its top left, for the screenshot
/// test's diagnostics (docs/testing.md, "Screenshots"). Nothing in the app reads it.
struct NowPlayingFrames: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]

    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { _, next in next }
    }
}

extension View {
    /// Reports where this view is in the window, as `name` (NowPlayingFrames).
    func nowPlayingFrame(_ name: String) -> some View {
        background {
            GeometryReader { proxy in
                Color.clear
                    .preference(key: NowPlayingFrames.self, value: [name: proxy.frame(in: .global)])
            }
        }
    }
}

/// The Lyrics layout's small cover in the corner (or the record), with the title and the names
/// under it.
private struct CornerCover: View {
    @Environment(PlaybackStore.self) private var playback
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    var body: some View {
        let item = playback.playing
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            SongPassing(item: item, artwork: true, alignment: .center) { item in
                if look.vinyl {
                    VinylRecordView(source: item?.artwork, size: 120, playing: playback.isPlaying)
                } else {
                    ArtworkView(source: item?.artwork, size: 120, cornerRadius: Tokens.Artwork.radiusGrid,
                                elevation: Tokens.Elevation.shadow2)
                        .pageCover(item?.artwork, radius: Tokens.Artwork.radiusGrid, elevation: Tokens.Elevation.shadow2,
                                   of: router.stage)
                }
            }
            SongPassing(item: item, alignment: .topLeading) { item in
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    Text(item?.title ?? "")
                        .typography(Tokens.TypeRoles.listTitle)
                        .foregroundStyle(palette[Tokens.Ink.ink90])
                        .lineLimit(2)
                        .accessibilityAddTraits(.isHeader)
                    if let item {
                        NowPlayingNamesText(item: item, lineLimit: 2)
                            .typography(Tokens.TypeRoles.listSecondary)
                    }
                }
            }
            .rises(1, always: true)
        }
        .frame(width: LuminousGeometry.cornerCover, alignment: .leading)
        .padding(.top, Tokens.Space.s4)
    }
}

/// The artwork and what plays: title, artist and album, and for a remote session where it plays.
struct StageArtwork: View {
    var style: BackdropOption
    var side: CGFloat

    @Environment(PlaybackStore.self) private var playback
    @Environment(LibraryStore.self) private var library
    @Environment(SourcesStore.self) private var sources
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look
    @State private var favorite: Bool?
    @State private var port = CoverPort()

    var body: some View {
        let item = playback.playing
        let rest = effects.moves.paused
        // While the music is paused the artwork rests a little smaller.
        let scale = playback.isPlaying ? 1 : rest.scale
        let framed = style == .misty
        VStack(alignment: .leading, spacing: Tokens.Space.s5) {
            SongPassing(item: item, artwork: true, alignment: .center) { item in
                artwork(item)
                    .frame(width: side, height: side)
            }
            .animation(rest.move) { $0.scaleEffect(scale) }
            .pageCoverPlace(port, cover: item?.artwork, radius: Tokens.Artwork.radiusHero,
                            elevation: framed ? nil : Tokens.Elevation.shadow3, inset: framed ? Tokens.Space.s3 : 0,
                            scale: scale, known: !look.vinyl, of: router.stage)
            HStack(alignment: .top, spacing: Tokens.Space.s3) {
                SongPassing(item: item, alignment: .topLeading) { item in
                    names(item)
                }
                Spacer(minLength: 0)
                // The heart of every song that can be a favourite, as the player bar's
                // (NowPlayingHeart): a file's and a source's too, not a remote one's (ADR-0018).
                if let track = item?.track, !playback.isRemote, !sources.isRemote(track) {
                    HeartButton(given: favorite == true) { given in
                        favorite = given
                        library.setFavorite(track, given)
                    }
                }
            }
            .rises(1, always: true)
        }
        .task(id: FavoriteKey(track: item?.track, revision: library.favoritesRevision)) {
            guard let track = item?.track else {
                favorite = nil
                return
            }
            favorite = try? await library.client.isFavorite(track)
        }
    }

    private struct FavoriteKey: Equatable {
        var track: TrackReference?
        var revision: UInt64
    }

    private func names(_ item: PlayingItem?) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(item?.title ?? "")
                .typography(Tokens.TypeRoles.nowPlayingTitle)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .lineLimit(2)
                .accessibilityAddTraits(.isHeader)
            if let item {
                NowPlayingNamesText(item: item, lineLimit: 2)
                    .typography(Tokens.TypeRoles.nowPlayingArtist)
            }
            if let remote = item?.remote {
                Text(RemoteText.playingOn(remote))
                    .lookFont(size: 13, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .lineLimit(1)
                if let error = remote.error {
                    Text(error)
                        .lookFont(size: 12)
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                        .lineLimit(2)
                }
            }
        }
    }

    @ViewBuilder private func artwork(_ item: PlayingItem?) -> some View {
        let source = item?.artwork
        if look.vinyl {
            // The vinyl record (ADR-0038 §4), turning while music plays.
            VinylRecordView(source: source, size: side, playing: playback.isPlaying)
        } else if style == .misty {
            // Misty style: the artwork is hero media on a Clear frame.
            ArtworkView(source: source, size: side - 2 * Tokens.Space.s3, cornerRadius: Tokens.Artwork.radiusHero)
                .lands(at: port)
                .padding(Tokens.Space.s3)
                .glass(.clear, in: RoundedRectangle(cornerRadius: look.radius(Tokens.Artwork.radiusHero + Tokens.Space.s3),
                                                    style: .continuous))
                .elevation(Tokens.Elevation.shadow1)
        } else {
            ArtworkView(source: source, size: side, cornerRadius: Tokens.Artwork.radiusHero,
                        elevation: Tokens.Elevation.shadow3)
                .lands(at: port)
        }
    }
}

/// Every control in one floating Veil capsule (Luminous): shuffle, previous, play, next and repeat,
/// the scrubber with its times, the volume (hidden for a remote device without one; only its mute
/// button in a narrow window), and the device button and More.
struct NowPlayingDock: View {
    /// A narrow window: the volume keeps its mute button and drops its line.
    var compact = false

    /// Windows narrower than this get the compact dock.
    static let compactBelow: CGFloat = 820

    var body: some View {
        FloatingGlass(cornerRadius: LuminousGeometry.dockRadius) {
            DockControls(compact: compact)
        }
        .elevation(Tokens.Elevation.shadow2)
        .frame(maxWidth: 1180)
    }
}

private struct DockControls: View {
    var compact: Bool

    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: Tokens.Space.s5) {
            HStack(spacing: Tokens.Space.s2) {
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
                .buttonStyle(IconButtonStyle(.large, prominent: true))
                .accessibilityLabel(Text("Previous"))
                .help(Text("Previous"))

                PlayPauseButton(.accent(54))

                Button {
                    playback.next()
                } label: {
                    Image(systemName: "forward.end")
                }
                .buttonStyle(IconButtonStyle(.large, prominent: true))
                .accessibilityLabel(Text("Next"))
                .help(Text("Next"))

                Button {
                    playback.cycleRepeat()
                } label: {
                    ChangingSymbol(name: playback.repeatMode == .one ? "repeat.1" : "repeat")
                }
                .buttonStyle(ToggleButtonStyle(isOn: playback.repeatMode != .off, size: .bar))
                .accessibilityLabel(Text("Repeat"))
                .accessibilityValue(Text(repeatText))
                .help(Text("Repeat: \(repeatText)"))
            }

            // The scrubber thumb is the one Liquid Glass accent, in the Artwork style (deviation D2).
            SeekBar(liquidThumb: look.backdrop(setting: settings.current.nowPlayingBackground) == .artwork)
                .frame(maxWidth: .infinity)

            if playback.showsVolume {
                if !compact {
                    VolumeSlider()
                        .frame(width: 168)
                } else if playback.canMute {
                    VolumeMuteButton()
                }
            }

            HStack(spacing: Tokens.Space.s1) {
                if !compact, let menu = playback.qualityMenu(chosen: settings.current.streamingQuality) {
                    QualityBadge(content: menu) { level in
                        settings.update { $0.streamingQuality = level }
                    }
                    .padding(.trailing, Tokens.Space.s1)
                }
                if playback.isRemote {
                    RemoteDevicesButton()
                } else {
                    OutputDeviceMenu()
                }
                NowPlayingMoreMenu()
            }
        }
        .padding(.leading, Tokens.Space.s5)
        .padding(.trailing, Tokens.Space.s4)
        .frame(height: LuminousGeometry.dockHeight)
    }

    private var repeatText: String {
        switch playback.repeatMode {
        case .off: return String(localized: "Off")
        case .all: return String(localized: "All")
        case .one: return String(localized: "One")
        }
    }
}

/// More, at the end of the dock: the song's menu without the queue's actions (it is playing), or
/// for a remote session Open in {Service} and Stop Controlling; Make Again and Delete Made Lyrics
/// for lyrics AI Lyrics made; then Desktop Lyrics, and Open Mini Player while the player bar has
/// folded its button (docs/ui.md v0.0.10, "Room for the title").
struct NowPlayingMoreMenu: View {
    /// Open Mini Player (or Close Mini Player) is here.
    var miniPlayerItem = false

    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(DesktopLyricsStore.self) private var desktopLyrics
    @Environment(AiLyricsStore.self) private var aiLyrics
    @Environment(RadioStore.self) private var radio
    @State private var confirmDelete = false

    var body: some View {
        IconMenu(symbol: "ellipsis", size: .bar, label: Text("More Actions")) {
            if playback.isRemote {
                RemoteMoreItems()
            } else if let now = playback.nowPlaying {
                TrackActionsMenu(items: [TrackItem(nowPlaying: now)], queueActions: false)
            }
            // While Radio plays (ADR-0035).
            if radio.isPlaying {
                Divider()
                Button("Stop Radio") {
                    radio.stop()
                }
            }
            MadeLyricsMenuItems(confirmDelete: $confirmDelete)
            Divider()
            DesktopLyricsMenuItems(settings: settings, desktop: desktopLyrics)
            if miniPlayerItem {
                MiniPlayerMenuItem()
            }
        }
        .confirmDeletingMadeLyrics($confirmDelete, aiLyrics: aiLyrics)
    }
}

/// Open Mini Player, or Close Mini Player while it is open: More's entry for the mini player button
/// the player bar has folded.
private struct MiniPlayerMenuItem: View {
    @Environment(MiniPlayerStore.self) private var miniPlayer

    var body: some View {
        Button {
            miniPlayer.toggle()
        } label: {
            miniPlayer.shown ? Text("Close Mini Player") : Text("Open Mini Player")
        }
    }
}
