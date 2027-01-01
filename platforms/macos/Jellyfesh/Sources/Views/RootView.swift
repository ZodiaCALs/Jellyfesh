// The main window, in Jellyfesh Web's layout (ADR-0023): the field behind everything; from 761 pt
// wide the floating sidebar panel beside the pages (or the icon rail there, or the top bar above
// them, ADR-0050), up to 760 pt the pages over the phone tabs; the player floating over every page,
// Settings included; Now Playing opening over everything.
// The window frame and its title-bar controls stay the system's (a hidden title bar over the
// field). Every view below gets the theme's palette for the window's appearance and the effects
// the system and the person allow.

import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(Router.self) private var router
    @Environment(ThemeStore.self) private var theme
    @Environment(SettingsStore.self) private var settings
    @Environment(SystemState.self) private var system
    @Environment(LookStore.self) private var look
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.openWindow) private var openWindow
    /// The name typed for a New Playlist….
    @State private var playlistName = ""

    var body: some View {
        let effects = currentEffects
        let palette = theme.palette(for: colorScheme)
        let style = LookStyle(state: look.state)
        ZStack {
            if let error = model.startupError {
                StartupErrorView(message: error)
            } else {
                // Each takes the window's size and no more: the ZStack lays its children out in
                // the size of the largest, so the pages laid out wider than the window would
                // otherwise widen Now Playing too, its Library button and dock past the window's
                // edges.
                AppShell()
                    .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
                    .allowsHitTesting(!router.nowPlayingShown)
                    .accessibilityHidden(router.nowPlayingShown)
                    // Covered by Now Playing: nothing time-driven runs under it (ADR-0045).
                    .environment(\.effects, router.pagesCovered ? effects.unseen : effects)
                if router.nowPlayingShown {
                    NowPlayingView()
                        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
                        .environment(\.pageLevel, 1)
                        .environment(\.coverLands, router.stage.flies(to: 1))
                        .transition(Passing { effects.moves.nowPlaying })
                        .zIndex(1)
                }
                // The player's artwork on its way to Now Playing's, and back.
                FlyingCover(flights: router.stage)
                    .zIndex(2)
            }
        }
        .overlay(alignment: .top) {
            ToastOverlay()
        }
        .overlay {
            OpeningOverlay()
        }
        .background {
            WindowVisibilityReader(onChange: { visible in
                system.windowVisible = visible
            }, onWindow: { window in
                system.mainWindow = window
            })
        }
        .alert("New Playlist", isPresented: Binding(
            get: { model.library.newPlaylist != nil },
            set: { if !$0 { model.library.cancelNewPlaylist() } }
        )) {
            TextField("Name", text: $playlistName)
            Button("Create") {
                model.library.createNewPlaylist(named: playlistName)
            }
            Button("Cancel", role: .cancel) {
                model.library.cancelNewPlaylist()
            }
        }
        // AI Sorting's sheet, from a playlist's Sort… (ADR-0030).
        .sheet(item: Binding(get: { model.aiSorting.request },
                             set: { if $0 == nil { model.aiSorting.close() } })) { request in
            SortPlaylistSheet(request: request)
                .sheetGround()
        }
        // Download's sheet while Ask Each Time is on (ADR-0041).
        .sheet(item: Binding(get: { model.downloads.sheet },
                             set: { if $0 == nil { model.downloads.closeSheet() } })) { request in
            DownloadSheet(request: request)
                .sheetGround()
        }
        // A CSV playlist import: its progress, then what it found (ADR-0031).
        .sheet(isPresented: Binding(get: { model.library.playlistImport != nil },
                                    set: { if !$0 { model.library.dismissPlaylistImport() } })) {
            PlaylistImportSheet()
                .sheetGround()
        }
        .audioConsentQuestion(model.aiLyrics)
        .onChange(of: model.library.newPlaylist?.id) { _, _ in
            // Every New Playlist… starts with an empty name.
            playlistName = ""
        }
        .frame(minWidth: ShellLayout.minimumWidth, minHeight: ShellLayout.minimumHeight)
        .proSheet(in: .main)
        .getInfoSheet()
        .welcomeSheet()
        .pluginGuideSheet()
        .signInOffer()
        .stillForPictures(system.picture)
        .environment(\.palette, palette)
        .environment(\.effects, effects)
        .environment(\.look, style)
        // Text without a face of its own (controls, menus) in the look's typeface, or its font.
        .fontDesign(style.customized ? style.fontDesign : nil)
        .font(style.defaultFont)
        .tint(palette[Tokens.Accent.accent])
        .onChange(of: effects.moves, initial: true) { _, moves in
            router.moves = moves
            theme.moves = moves
        }
        .onChange(of: style.vinyl, initial: true) { _, vinyl in
            router.stageHasCover = !vinyl
        }
        .onChange(of: model.library.createdPlaylist) { _, created in
            // A playlist made from this window (New Playlist, Import) opens when the core names it.
            if created != nil, let id = model.library.consumeCreatedPlaylist() {
                router.showNowPlaying(false)
                router.openPlaylist(id)
            }
        }
        .onChange(of: model.playback.hasTrack) { _, hasTrack in
            if !hasTrack && router.nowPlayingShown {
                router.showNowPlaying(false)
            }
        }
        .task {
            model.openMainWindow = { [openWindow] in openWindow(id: JellyfeshApp.mainWindowID) }
            model.start()
        }
        .onDisappear {
            // The window closed (minimising keeps it).
            model.mainWindowClosed()
        }
    }

    private var currentEffects: Effects {
        let reduceEffects = settings.current.reduceEffects
        // The look's glass scales the setting's transparency: a look without glass is solid, and
        // the setting and Reduce Transparency still win (ADR-0020).
        let transparency = LookStyle(state: look.state).transparency(setting: Double(settings.current.transparency))
        // Misty MAT-08: Reduce Transparency, Increase Contrast, Low Power Mode and the app's
        // Reduce motion and transparency all turn glass into solid Cloud, as does a
        // Transparency of 0 % (or a look without glass).
        let solid = reduceTransparency || contrast == .increased || system.lowPower || reduceEffects
            || transparency <= 0.001
        return Effects(
            movement: Movement(settings.current.animations, systemLess: system.picture?.reduceMotion ?? reduceMotion,
                               reduceEffects: reduceEffects),
            slowness: system.picture?.slowness ?? 1,
            solidGlass: solid,
            windowVisible: system.windowVisible,
            transparency: transparency,
            panelMaterial: PanelMaterial.shown(chosen: settings.current.panelMaterial, solidGlass: solid),
            still: system.picture?.still ?? false
        )
    }
}

extension View {
    /// Every change shows at once while pictures are taken; without them, as it is.
    func stillForPictures(_ picture: PictureMode?) -> some View {
        transaction { transaction in
            guard picture?.still == true else { return }
            transaction.animation = nil
            transaction.disablesAnimations = true
        }
    }
}

/// Jellyfesh Web's layout for the window's width (ShellLayout): from 761 pt the places in a floating
/// panel beside the pages (the sidebar or the icon rail) or above them (the top bar), as the person
/// chose; the pages alone (over the phone tabs) up to 760 pt; the field behind all of it.
struct AppShell: View {
    @Environment(SettingsStore.self) private var settings
    @Environment(Router.self) private var router
    @Environment(\.look) private var look
    /// The window's width, once measured (the default window's until then).
    @State private var width: CGFloat?

    var body: some View {
        let layout = ShellLayout(width: width ?? 1180, navigation: settings.current.navigation)
        HStack(spacing: 0) {
            switch layout.places {
            case .sidebar:
                SidebarPanel()
                    .padding([.leading, .top, .bottom], ShellLayout.margin)
            case .rail:
                IconRail()
                    .padding([.leading, .top, .bottom], ShellLayout.margin)
            case .topBar, .tabs:
                EmptyView()
            }
            VStack(spacing: 0) {
                if layout.places == .topBar {
                    TopBar()
                        .padding([.leading, .top, .trailing], ShellLayout.margin)
                }
                ContentColumn(layout: layout)
            }
            // The top bar takes the title bar's place, with the window's buttons in it.
            .ignoresSafeArea(.container, edges: layout.places == .topBar ? .top : [])
        }
        .onChange(of: layout.places, initial: true) { _, places in
            router.places = places
        }
        .onChange(of: layout.searchInBar(for: look), initial: true) { _, inBar in
            router.searchInBar = inBar
        }
        // The window's size, whatever the page asks for: measured with a page that is wider than a
        // narrow window, the layout would change back and forth between the tabs and the panel.
        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
        .nowPlayingFrame("shell")
        .background {
            MistyField()
        }
        .background {
            GeometryReader { geometry in
                Color.clear
                    .onAppear { width = geometry.size.width }
                    .onChange(of: geometry.size.width) { _, value in width = value }
            }
        }
    }
}

/// The place shown and the pages pushed on it, with the player floating over them as a Veil
/// capsule: the player bar in windows 900 pt and wider, the capsule in narrower ones (a customized
/// look may ask for the capsule at every width, or a smaller one at the trailing corner, ADR-0020).
/// In the phone layout the tabs float under the player. The pages fade out just above them
/// (Luminous). The player floats over every page, Settings included, and is not drawn while Now
/// Playing is open: Now Playing has its own dock (ADR-0023 §2).
struct ContentColumn: View {
    var layout: ShellLayout

    @Environment(Router.self) private var router
    @Environment(PlaybackStore.self) private var playback
    @Environment(SystemState.self) private var system
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    var body: some View {
        let player = LuminousGeometry.bottomPlayer(style: look.miniPlayer, wide: layout.showsPlayerBar)
        let showsPlayer = ShellLayout.showsPlayer(hasTrack: playback.hasTrack, nowPlayingShown: router.nowPlayingShown)
        // The player's room stays while Now Playing is open, so opening and closing it neither
        // lays the page out again nor redraws the fade above the player frame by frame (ADR-0045).
        let reservesPlayer = ShellLayout.reservesPlayer(hasTrack: playback.hasTrack)
        let playerHeight: CGFloat? = reservesPlayer ? (player == .bar ? SeekGeometry.barHeight : Tokens.Player.miniHeight) : nil
        let zone = ShellLayout.bottomZone(playerHeight: playerHeight, tabs: layout.showsTabs)
        PageStack(layout: layout)
        // Song rows in the phone layout leave out the length, and their names are text.
        .environment(\.phoneRows, layout.showsTabs)
        // Going back focuses the card that opened the page (PRI-06).
        .onChange(of: router.path) { old, new in
            router.pathChanged(from: old, to: new)
            letGoOfKeys()
        }
        .onChange(of: router.selection) { _, _ in letGoOfKeys() }
        .mask {
            PlayerFadeMask(playerZone: zone, top: layout.places == .topBar ? ShellLayout.topBarFade : 0)
        }
        // The pages have the player's room at once; only the player itself is on its way (ADR-0056).
        .safeAreaInset(edge: .bottom, spacing: 0) {
            Color.clear
                .frame(height: zone)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
        .overlay(alignment: .bottom) {
            VStack(spacing: 0) {
                if reservesPlayer {
                    ZStack(alignment: player == .floating ? .bottomTrailing : .bottom) {
                        switch player {
                        case .bar: PlayerBar()
                        case .mini: CapsulePlayer()
                        case .floating: CapsulePlayer(floating: true)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: player == .floating ? .trailing : .center)
                    // Under Now Playing it is not drawn (opacity 0, ADR-0023 §2): it fades as Now
                    // Playing rises over it, and is there at once when Now Playing closes.
                    .opacity(showsPlayer ? 1 : 0)
                    .allowsHitTesting(showsPlayer)
                    .accessibilityHidden(!showsPlayer)
                    .transition(Passing { effects.moves.player(depth: zone) })
                }
                if layout.showsTabs {
                    PhoneTabBar()
                        .zIndex(1)
                }
            }
            .animation(effects.moves.holding, value: reservesPlayer)
        }
        .softScrollEdges()
    }

    /// The keyboard goes with the page that shows: what had it on the one before, a field or a row, lets it go. The
    /// top bar's search field keeps it, as the page under it changes while one types.
    private func letGoOfKeys() {
        guard let window = system.mainWindow, let holder = window.firstResponder, holder !== window else { return }
        if router.searchInBar, holder is NSText { return }
        // Search's own field takes it by itself as its page comes.
        if router.selection == .search, router.path.isEmpty { return }
        window.makeFirstResponder(nil)
    }
}

/// The page for a sidebar section.
struct SectionPage: View {
    var item: SidebarItem

    var body: some View {
        switch item {
        case .home: HomeView()
        case .forYou: ForYouView()
        case .albums: AlbumsView()
        case .artists: ArtistsView()
        case .songs: SongsView()
        case .playlists: PlaylistsView()
        case .favorites: FavoritesView()
        case .downloads: DownloadsView()
        case .search: SearchView()
        case .sources: SourcesView()
        case .settings: SettingsPage()
        }
    }
}

/// A page pushed on a section.
struct RoutePage: View {
    var route: Route

    var body: some View {
        switch route {
        case .album(let album): AlbumDetailView(album: album)
        case .artist(let artist): ArtistDetailView(artist: artist)
        case .playlist(let id): PlaylistDetailView(playlistID: id)
        case .browse(let plugin, let node, let title, let link, let item, let songsListed):
            BrowseView(plugin: plugin, node: node, title: title, link: link, item: item, songsListed: songsListed)
        case .discover(let plugin, let title):
            DiscoverView(plugin: plugin, title: title)
        case .appleMusic: AppleMusicView()
        }
    }
}
