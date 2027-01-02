// Where the window is: the place shown (a sidebar or tab place, ADR-0023), the pages pushed on it,
// and Now Playing.

import Observation
import SwiftUI

/// A place of the sidebar panel (docs/ui.md, "Navigation"), in its order.
enum SidebarItem: Hashable, CaseIterable {
    /// For You (v0.0.10) follows Home in the sidebar; in the phone layout it is a section of Home.
    case home, forYou, albums, artists, songs, playlists, favorites, downloads, search, sources
    /// Settings, a page in the main window (ADR-0023), at the panel's foot.
    case settings

    /// The places the phone layout's Library tab switches between.
    static let libraryPlaces: [SidebarItem] = [.albums, .artists, .songs, .playlists, .favorites, .downloads]

    /// A place of the Library tab.
    var isLibraryPlace: Bool { Self.libraryPlaces.contains(self) }

    var title: LocalizedStringKey {
        switch self {
        case .home: return "Home"
        case .forYou: return "For You"
        case .albums: return "Albums"
        case .artists: return "Artists"
        case .songs: return "Songs"
        case .playlists: return "Playlists"
        case .favorites: return "Favourites"
        case .downloads: return "Downloads"
        case .search: return "Search"
        case .sources: return "Sources"
        case .settings: return "Settings"
        }
    }

    var symbol: String {
        switch self {
        case .home: return "house"
        case .forYou: return "sparkles"
        case .albums: return "square.stack"
        case .artists: return "music.mic"
        case .songs: return "music.note"
        case .playlists: return "music.note.list"
        case .favorites: return "heart"
        case .downloads: return "arrow.down.circle"
        case .search: return "magnifyingglass"
        case .sources: return "antenna.radiowaves.left.and.right"
        case .settings: return "slider.horizontal.3"
        }
    }

    /// The place for one of the look's places.
    init(_ place: LookPlace) {
        switch place {
        case .home: self = .home
        case .albums: self = .albums
        case .artists: self = .artists
        case .songs: self = .songs
        case .playlists: self = .playlists
        case .favourites: self = .favorites
        case .search: self = .search
        case .sources: self = .sources
        }
    }

    /// The sidebar panel's rows for the look (docs/ui.md, "Navigation"): Home, For You and the
    /// library's places, a line, then Search and Sources. A customized look (ADR-0020) lists the
    /// places it shows in its order, without the line, as Jellyfesh Web does. Downloads, which the
    /// look does not place, follows the last of the library's places; For You follows Home (or
    /// leads, without it). Open Files… and Settings stay at the panel's foot.
    static func panelEntries(for look: LookStyle) -> [PanelEntry] {
        var items = look.sidebar.map(SidebarItem.init)
        let lastLibrary = items.lastIndex { $0 != .search && $0 != .sources }
        items.insert(.downloads, at: lastLibrary.map { $0 + 1 } ?? items.endIndex)
        items.insert(.forYou, at: items.firstIndex(of: .home).map { $0 + 1 } ?? 0)
        var entries = items.map(PanelEntry.place)
        if !look.customized, let first = items.firstIndex(where: { $0 == .search || $0 == .sources }), first > 0 {
            entries.insert(.separator, at: first)
        }
        return entries
    }

    /// The top bar's places (ADR-0050): the panel's in their order, without the line, and without
    /// Search, which its search field stands for.
    static func barPlaces(for look: LookStyle) -> [SidebarItem] {
        panelEntries(for: look).places.filter { $0 != .search }
    }

    /// The places as they stand where the window has them, from the first to the last: which way a place comes from
    /// (docs/ui.md, "Movement").
    static func inOrder(for look: LookStyle, places: ShellLayout.Places) -> [SidebarItem] {
        switch places {
        case .topBar: return barPlaces(for: look) + [.search, .settings]
        case .sidebar, .rail, .tabs:
            return panelEntries(for: look).places + [.settings]
        }
    }
}

/// A row of the sidebar panel: a place, or the line between the library and Search and Sources.
enum PanelEntry: Hashable {
    case place(SidebarItem)
    case separator
}

extension [PanelEntry] {
    /// The places among the rows.
    var places: [SidebarItem] {
        compactMap { entry in
            guard case .place(let item) = entry else { return nil }
            return item
        }
    }
}

/// A tab of the phone layout (ADR-0023: windows up to 760 pt wide).
enum PhoneTab: Hashable, CaseIterable {
    case home, library, search, sources, settings

    var title: LocalizedStringKey {
        switch self {
        case .home: return "Home"
        case .library: return "Library"
        case .search: return "Search"
        case .sources: return "Sources"
        case .settings: return "Settings"
        }
    }

    var symbol: String {
        switch self {
        case .home: return SidebarItem.home.symbol
        case .library: return "books.vertical"
        case .search: return SidebarItem.search.symbol
        case .sources: return SidebarItem.sources.symbol
        case .settings: return SidebarItem.settings.symbol
        }
    }

    /// The tabs in the look's order: Home, Library (Albums … Favourites, and Downloads), Search and
    /// Sources as the look places them, then Settings (Jellyfesh Web's phone tabs).
    static func tabs(for look: LookStyle) -> [PhoneTab] {
        var tabs: [PhoneTab] = []
        for place in look.sidebar {
            let tab: PhoneTab
            switch place {
            case .home: tab = .home
            case .albums, .artists, .songs, .playlists, .favourites: tab = .library
            case .search: tab = .search
            case .sources: tab = .sources
            }
            if !tabs.contains(tab) { tabs.append(tab) }
        }
        return tabs + [.settings]
    }
}

/// A page pushed on a section.
enum Route: Hashable {
    case album(AlbumSummary)
    case artist(ArtistSummary)
    case playlist(Int64)
    /// A source's container (`node` nil is its root); `link` opens it in its service. `item` is the
    /// container as the list it was chosen from showed it (its kind, artist and artwork), when known.
    /// `songsListed` false: a source playlist whose songs its service lists only in its own app.
    case browse(plugin: String, node: String?, title: String, link: String? = nil, item: SourceResult? = nil,
                songsListed: Bool = true)
    /// A source's Discover page (ADR-0022): its shelves, with Browse for its own folders.
    case discover(plugin: String, title: String)
    /// Apple Music's catalogue (a player the app provides, ADR-0018 item 5).
    case appleMusic
}

enum NowPlayingPanel: Hashable, CaseIterable {
    /// Comments shows for sources whose plugin shows comments (ADR-0022).
    case lyrics, queue, info, comments
}

@MainActor
@Observable
final class Router {
    private(set) var selection: SidebarItem = .home
    /// The place the Library tab shows: the last of Albums … Downloads shown.
    private(set) var libraryPlace: SidebarItem = .albums
    var path: [Route] = []
    private(set) var nowPlayingShown = false
    /// Now Playing has finished opening over the pages and still covers them: the pages draw
    /// nothing time-driven meanwhile (a playing row's level glyph, progress), as when the window
    /// is hidden. False again once it has finished closing (ADR-0045).
    private(set) var pagesCovered = false
    var panel: NowPlayingPanel = .lyrics
    /// What the lyrics' menu shows over Now Playing (ADR-0059); nil while it is closed.
    var lyricsLook: LyricsLookPage?
    /// Where its button and the lyrics are in the window, for a click outside it (LyricsLookMenu).
    @ObservationIgnored var lyricsLookButton = CGRect.zero
    @ObservationIgnored var lyricsPane = CGRect.zero
    /// What moves (RootView says so).
    @ObservationIgnored var moves = Moves() {
        didSet {
            covers.moves = moves
            stage.moves = moves
        }
    }
    /// The cover that flies between a card and the page it opens, and the one between the player and Now Playing.
    let covers = CoverFlights()
    let stage = CoverFlights()
    /// The player's artwork.
    let player = CoverPort()
    /// Now Playing shows the artwork as it is, and not as a record: the player's can grow into it.
    @ObservationIgnored var stageHasCover = true
    /// Bumped to move keyboard focus into the search field.
    private(set) var searchFocusRequest = 0
    /// The last request has not reached a field yet.
    @ObservationIgnored private var searchFocusWaits = false
    /// Where the window's layout has the places (AppShell says so).
    var places = ShellLayout.Places.sidebar
    /// The search field is the top bar's (ADR-0050; AppShell says so too): Search's page has none of
    /// its own then.
    var searchInBar = false
    /// Where typing in the top bar's field opened Search from; Esc in the empty field goes back.
    @ObservationIgnored private var beforeSearch: (place: SidebarItem, path: [Route])?
    /// Get Info's sheet, while it is open.
    var infoRequest: InfoRequest?
    /// The page going back closed last: the card that opened it takes the keyboard focus again
    /// (PRI-06, docs/ui.md v0.0.10); nil once it has, or after anything else moved.
    private(set) var returnTarget: Route?
    /// The path was emptied by moving to another place, not by going back.
    @ObservationIgnored private var placeChanged = false

    func select(_ item: SidebarItem) {
        if item.isLibraryPlace { libraryPlace = item }
        if item != .search { beforeSearch = nil }
        guard item != selection || !path.isEmpty else { return }
        if item != selection { placeChanged = true }
        covers.forget(from: 1)
        selection = item
        path = []
    }

    /// A place chosen in the sidebar panel, the icon rail or the top bar: it shows, and Now Playing
    /// closes over it.
    func show(_ item: SidebarItem) {
        showNowPlaying(false)
        select(item)
    }

    /// Notes what going back closed, as the stack of pages changes (Back, Esc, or the stack's own).
    func pathChanged(from old: [Route], to new: [Route]) {
        let changedPlace = placeChanged
        placeChanged = false
        if !changedPlace, new.count < old.count, old.starts(with: new) {
            returnTarget = old[new.count]
        } else {
            returnTarget = nil
        }
    }

    /// Whether the card or row that opens `route` takes the focus back now; it is taken once.
    func takeReturnTarget(_ route: Route) -> Bool {
        guard returnTarget == route else { return false }
        returnTarget = nil
        return true
    }

    /// The tab whose place shows (the phone layout).
    var tab: PhoneTab {
        switch selection {
        case .home, .forYou: return .home
        case .search: return .search
        case .sources: return .sources
        case .settings: return .settings
        case .albums, .artists, .songs, .playlists, .favorites, .downloads: return .library
        }
    }

    /// Shows a tab's place: the Library tab shows the library's place shown last.
    func selectTab(_ tab: PhoneTab) {
        let place: SidebarItem
        switch tab {
        case .home: place = .home
        case .library: place = libraryPlace
        case .search: place = .search
        case .sources: place = .sources
        case .settings: place = .settings
        }
        select(place)
    }

    /// Opens a page over the one shown. `cover`: the card it was chosen at, whose cover grows into the page's own.
    func open(_ route: Route, from cover: CoverPort? = nil) {
        covers.depart(from: cover, to: path.count + 1)
        path.append(route)
    }

    /// A playlist's page, on Playlists (a playlist made here opens once the core names it).
    func openPlaylist(_ id: Int64) {
        select(.playlists)
        open(.playlist(id))
    }

    /// Back a page (Esc): false at a section's own page, where there is nothing to go back to.
    @discardableResult
    func back() -> Bool {
        guard !path.isEmpty else { return false }
        covers.goBack(from: path.count)
        path.removeLast()
        return true
    }

    /// Esc in the lyrics' menu: its list of fonts goes back to its rows, and they close. False while it is closed.
    @discardableResult
    func leaveLyricsLook() -> Bool {
        guard let page = lyricsLook else { return false }
        lyricsLook = page == .fonts ? .rows : nil
        return true
    }

    /// A click in the window outside the lyrics' menu, which closes it. It does what it does elsewhere; but one on the
    /// lyrics, which would play from that line, ends there (true).
    func clickedBesideLyricsLook(at point: CGPoint) -> Bool {
        // The button's own click closes it.
        guard lyricsLook != nil, !lyricsLookButton.contains(point) else { return false }
        lyricsLook = nil
        return lyricsPane.contains(point)
    }

    /// Opens or closes Now Playing, around the player's artwork that grows into its own and goes back. Once it
    /// has opened, the pages under it stop their clocks; once it has closed, they start them again
    /// (`pagesCovered`), so neither change costs a frame of the movement.
    func showNowPlaying(_ shown: Bool, panel: NowPlayingPanel? = nil) {
        if let panel { self.panel = panel }
        guard shown != nowPlayingShown else { return }
        lyricsLook = nil
        if shown {
            stage.depart(from: stageHasCover ? player : nil, to: 1)
        } else {
            stage.goBack(from: 1)
        }
        guard let holding = moves.holding else {
            nowPlayingShown = shown
            pagesCovered = shown
            return
        }
        withAnimation(holding) {
            nowPlayingShown = shown
        } completion: { [weak self] in
            guard let self, self.nowPlayingShown == shown else { return }
            self.pagesCovered = shown
        }
    }

    /// The key for Search: the focus in the search field, on Search's page or in the top bar. There
    /// the page stays until something is typed.
    func focusSearch() {
        showNowPlaying(false)
        if !searchInBar { select(.search) }
        searchFocusWaits = true
        searchFocusRequest += 1
    }

    /// Whether a field takes the focus the key asked for now; it is taken once, so a field that
    /// appears later (the window opened again, another layout) leaves the focus where it is.
    func takeSearchFocus() -> Bool {
        defer { searchFocusWaits = false }
        return searchFocusWaits
    }

    /// Typing in the top bar's field shows Search with the results, over any page opened from them.
    func openSearch() {
        guard selection != .search else {
            guard !path.isEmpty else { return }
            covers.forget(from: 1)
            path = []
            return
        }
        let from = (place: selection, path: path)
        select(.search)
        beforeSearch = from
    }

    /// Esc in the top bar's empty field: back to where Search was opened from. False when Search is
    /// not shown, and there is nothing to go back from.
    @discardableResult
    func leaveSearch() -> Bool {
        guard selection == .search else { return false }
        let before = beforeSearch
        select(before?.place ?? .home)
        path = before?.path ?? []
        return true
    }
}
