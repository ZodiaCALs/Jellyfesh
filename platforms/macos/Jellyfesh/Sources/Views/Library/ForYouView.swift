// For You (docs/ui.md "For You", ADR-0031): the sources' recommendations and the person's own
// listening on one page, after Home in the sidebar (and a section of Home in the phone layout).
// Shelves as on Discover: one for each signed-in source that recommends, titled with its name, its
// credit where its terms ask for one and when it was updated; then Because You Played {artist}.
// While loading, placeholders the shape of the shelves; a source that fails says why, with Try
// Again; with nothing at all, "Nothing for You Yet". Radio's card comes first (ADR-0035).

import SwiftUI

struct ForYouView: View {
    @Environment(\.look) private var look

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
                PageHeader(title: String(localized: "For You"))
                ForYouShelves()
            }
            .pagePadding()
        }
        .clearScrollTrack()
        .pageTitle(Text("For You"))
        // Refresh (ADR-0044): every shelf and Because You Played, however new.
        .pageRefresh(.forYou)
    }
}

/// For You's shelves, on its page and in Home's section; the core loads what is stale as they
/// appear.
struct ForYouShelves: View {
    @Environment(ForYouStore.self) private var forYou
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
            RadioCard()
            if !forYou.received {
                ShelfPlaceholders()
                    .transition(.opacity)
            } else if forYou.isEmpty {
                EmptyState(title: "Nothing for You Yet", symbol: SidebarItem.forYou.symbol,
                           message: "Play some music or sign in to a source to see recommendations here.")
                    .frame(maxWidth: .infinity, minHeight: 240)
            } else {
                ForEach(forYou.sourceShelves) { shelf in
                    ForYouSourceShelfView(shelf: shelf)
                        .transition(.opacity)
                }
                ForEach(forYou.state.because) { shelf in
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        SectionTitle(verbatim: ForYouText.because(shelf.artist))
                        ShelfItems(shelf: ForYouText.shelf(shelf))
                    }
                    .transition(.opacity)
                }
                if forYou.becausePlaceholders {
                    ShelfPlaceholders()
                        .transition(.opacity)
                }
            }
        }
        .fadesIn(when: [forYou.received, forYou.becausePlaceholders])
        .onAppear {
            forYou.appeared()
        }
    }
}

/// A source's shelf: its icon and name, its credit, "Updated {time} ago", then its items; a
/// placeholder while it loads with none; why it failed, with Try Again.
private struct ForYouSourceShelfView: View {
    var shelf: ForYouSourceShelf

    @Environment(ForYouStore.self) private var forYou
    @Environment(SourcesStore.self) private var sources
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            HStack(spacing: Tokens.Space.s3) {
                if let plugin = sources.plugin(shelf.plugin) {
                    PluginIcon(plugin: plugin, size: 28)
                }
                VStack(alignment: .leading, spacing: 2) {
                    SectionTitle(verbatim: shelf.name)
                    if let credit = shelf.attribution {
                        Text(credit)
                            .typography(Tokens.TypeRoles.listSecondary)
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                    }
                    if let updated = forYou.updatedLine(shelf) {
                        Text(updated)
                            .typography(Tokens.TypeRoles.listSecondary)
                            .foregroundStyle(palette[Tokens.Ink.ink50])
                    }
                }
            }
            if let error = shelf.error {
                HStack(spacing: Tokens.Space.s3) {
                    Text(error)
                        .lookFont(size: 13)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .fixedSize(horizontal: false, vertical: true)
                    Button("Try Again") {
                        forYou.retry(shelf.plugin)
                    }
                    .buttonStyle(.pillSmall)
                    .disabled(shelf.loading)
                }
            }
            if !shelf.items.isEmpty {
                ShelfItems(shelf: ForYouText.shelf(shelf))
            } else if shelf.loading {
                ShelfPlaceholders(count: 1)
            }
        }
    }
}

/// For You's words and its shelves as Discover's (pure, for tests).
enum ForYouText {
    static func because(_ artist: String) -> String {
        String(localized: "Because You Played \(artist)")
    }

    static func shelf(_ source: ForYouSourceShelf) -> DiscoverShelf {
        DiscoverShelf(id: "for-you-\(source.plugin)", title: source.name, layout: .row, items: source.items, more: nil)
    }

    static func shelf(_ played: BecauseYouPlayedShelf) -> DiscoverShelf {
        DiscoverShelf(id: "because-\(played.artist)", title: because(played.artist), layout: .row,
                      items: played.items, more: nil)
    }
}
