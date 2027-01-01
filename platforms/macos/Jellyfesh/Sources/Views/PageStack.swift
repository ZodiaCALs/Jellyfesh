// The pages of the window: the place that is chosen, and over it the pages opened from it, each on the one before. Only
// the last is seen. A page that another covers stays as it was, with its scrolling and what it has loaded, and comes back
// at once; until then it draws nothing that moves, takes no click or key and is hidden from VoiceOver. SwiftUI's own
// stack puts pages in and out with nothing between them on a Mac, so how they come and go is here (docs/ui.md,
// "Movement"): a place from the side it is on, a page around the cover it was opened at, and the page under it on the
// way back.

import SwiftUI

struct PageStack: View {
    var layout: ShellLayout

    @Environment(Router.self) private var router
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look
    @State private var travel = Travel<SidebarItem>()
    @State private var entrances = PlaceEntrances()

    var body: some View {
        let moves = effects.moves
        let (place, path) = (router.selection, router.path)
        let travel = travel
        let _ = travel.go(to: place, in: SidebarItem.inOrder(for: look, places: layout.places))
        let library = layout.showsTabs
        let covers = router.covers
        ZStack {
            PageLayer(level: 0, depth: path.count, entrance: entrances[place]) {
                SectionPage(item: place)
                    .environment(\.showsLibrarySwitcher, library && place.isLibraryPlace)
            }
            .id(place)
            .transition(Passing {
                // In the phone layout the library's places are sections of its tab.
                library && travel.isWithin(\.isLibraryPlace) ? moves.section(travel.way) : moves.page(travel.way)
            })
            ForEach(OpenedPage.all(path)) { page in
                PageLayer(level: page.level, depth: path.count) {
                    // Back is the page's own, at its top, as on the web.
                    RoutePage(route: page.route)
                        .environment(\.showsBackButton, true)
                        .environment(\.showsLibrarySwitcher, false)
                }
                .transition(Passing {
                    covers.flies(to: page.level) ? moves.pageAroundCover : moves.page(.onward)
                })
                .zIndex(Double(page.level))
            }
        }
        .animation(moves.holding, value: Shown(place: place, path: path))
        .overlay {
            FlyingCover(flights: covers)
        }
    }

    private struct Shown: Equatable {
        var place: SidebarItem
        var path: [Route]
    }
}

/// A page of the path. The same page may lie in it twice: an artist, one of the albums, the artist again.
private struct OpenedPage: Identifiable {
    struct ID: Hashable {
        var level: Int
        var route: Route
    }

    var id: ID
    var level: Int { id.level }
    var route: Route { id.route }

    static func all(_ path: [Route]) -> [OpenedPage] {
        path.enumerated().map { OpenedPage(id: ID(level: $0.offset + 1, route: $0.element)) }
    }
}

/// Each place's lists come in the first time it is shown, and not again until the app is started again.
@MainActor
private final class PlaceEntrances {
    private var entrances: [SidebarItem: ListEntrance] = [:]

    subscript(place: SidebarItem) -> ListEntrance {
        if let known = entrances[place] { return known }
        let first = ListEntrance()
        entrances[place] = first
        return first
    }
}

/// One page, under the others or over them.
private struct PageLayer<Content: View>: View {
    /// How deep it lies: 0 for the place.
    var level: Int
    /// How many pages lie over the place.
    var depth: Int
    /// The first showing of its lists, which a place has once; nil: an opened page's own.
    var entrance: ListEntrance?
    @ViewBuilder var content: Content

    @Environment(Router.self) private var router
    @Environment(\.effects) private var effects
    /// It is covered, and the movement that covered it is over.
    @State private var asleep = false
    @State private var ownEntrance = ListEntrance()

    var body: some View {
        let covered = level < depth
        let sleeps = covered && asleep
        let flies = router.covers.flies(to: level + 1)
        let under = effects.moves.covered(flying: flies)
        content
            .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
            .environment(\.listEntrance, entrance ?? ownEntrance)
            .environment(\.pageLevel, level)
            .environment(\.pageShows, !covered)
            .environment(\.coverLands, router.covers.flies(to: level))
            .environment(\.effects, sleeps ? effects.unseen : effects)
            // No key reaches it either.
            .disabled(sleeps)
            .allowsHitTesting(!covered)
            .accessibilityHidden(covered)
            .at(covered ? under.goes : under.comes, away: covered)
            .task(id: covered) {
                guard covered else {
                    asleep = false
                    return
                }
                try? await Task.sleep(for: .seconds(0.6 * effects.slowness))
                if !Task.isCancelled { asleep = true }
            }
    }
}

/// A row of a list that opens a page, all of it. Its label gets the place of its cover, if it has one: the cover grows
/// into the page's own.
struct PageRow<Label: View>: View {
    var route: Route
    @ViewBuilder var label: (_ cover: CoverPort, _ pointed: Bool) -> Label

    @Environment(Router.self) private var router
    @State private var port = CoverPort()
    @State private var hovering = false

    var body: some View {
        Button {
            router.open(route, from: port)
        } label: {
            label(port, hovering)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
    }
}

private struct PageShowsKey: EnvironmentKey {
    static let defaultValue = true
}

extension EnvironmentValues {
    /// The page is the one that is seen: no other lies over it.
    var pageShows: Bool {
        get { self[PageShowsKey.self] }
        set { self[PageShowsKey.self] = newValue }
    }
}

extension View {
    /// Reads what the page shows: when it shows, and when `revision` has moved since. A page that another or Now Playing
    /// covers waits until it is seen again.
    func reads<Revision: Equatable>(at revision: Revision, _ read: @escaping () async -> Void) -> some View {
        modifier(Reads(revision: revision, read: read))
    }

    /// The window's title while this page is the one that is seen.
    func pageTitle(_ title: Text) -> some View {
        modifier(PageTitle(title: title))
    }
}

private struct Reads<Revision: Equatable>: ViewModifier {
    var revision: Revision
    var read: () async -> Void

    @Environment(Router.self) private var router
    @Environment(\.pageShows) private var shows

    func body(content: Content) -> some View {
        let seen = shows && !router.pagesCovered
        content.task(id: seen ? revision : nil) {
            if seen { await read() }
        }
    }
}

private struct PageTitle: ViewModifier {
    var title: Text
    @Environment(\.pageShows) private var shows

    func body(content: Content) -> some View {
        content.background {
            if shows {
                Color.clear.navigationTitle(title)
            }
        }
    }
}
