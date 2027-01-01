// Home: the library's size, then recently added albums (newest first, in the core's order) and
// recently and most played songs; with nothing in the library and no source signed in, a welcome
// with Add Music Folder… and Add a Source instead. A customized look picks the sections and their
// order, Favourites among them (ADR-0020); the summary stays under the title while it comes first.
// The albums are a shelf of covers and the songs lists, or with Settings › Appearance › Layout ›
// Home on Compact, all of them columns of small rows (CompactRows.swift, ADR-0050).

import SwiftUI

struct HomeView: View {
    @Environment(AppModel.self) private var model
    @Environment(LibraryStore.self) private var library
    @Environment(SourcesStore.self) private var sources
    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    /// The phone layout: For You is a section of Home, after the library's size (docs/ui.md).
    @Environment(\.phoneRows) private var phoneLayout
    /// The sections' width, once measured, for the columns of the Compact layout.
    @State private var width: CGFloat?

    /// The widest the page gets.
    private static let widest: CGFloat = 1100

    private var home: HomeModel { model.pages.home }
    private var compact: Bool { settings.current.homeLayout == .compact }
    private var sectionWidth: CGFloat { width ?? Self.widest - 2 * look.spacing(Tokens.Space.s7) }

    var body: some View {
        let sections = look.home
        ScrollView {
            VStack(alignment: .leading, spacing: look.spacing(Tokens.Space.s7)) {
                PageHeader(title: String(localized: "Home"), subtitle: sections.first == .summary ? statsLine : nil)
                if home.loaded && library.isEmpty && !library.scanning && !sources.hasSignedInSource {
                    WelcomeCard()
                }
                if phoneLayout && !sections.contains(.summary) {
                    forYouSection
                }
                ForEach(Array(sections.enumerated()), id: \.element) { index, section in
                    switch section {
                    case .summary:
                        // First, it is the title's subtitle; elsewhere, a line of its own.
                        if index > 0, let summary = statsLine {
                            Text(summary)
                                .typography(Tokens.TypeRoles.listSecondary)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                        }
                        if phoneLayout {
                            forYouSection
                        }
                    case .recentlyAdded:
                        recentlyAdded
                    case .recentlyPlayed:
                        trackSection("Recently Played", rows: home.recentlyPlayed, prefix: "recent")
                    case .mostPlayed:
                        trackSection("Most Played", rows: home.mostPlayed, prefix: "most")
                    case .favourites:
                        trackSection("Favourites", rows: home.favorites, prefix: "favourite")
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                GeometryReader { geometry in
                    Color.clear
                        .onChange(of: geometry.size.width, initial: true) { _, value in width = value }
                }
            }
            .pagePadding()
            .frame(maxWidth: Self.widest, alignment: .leading)
        }
        .clearScrollTrack()
        .pageTitle(Text("Home"))
        // Refresh (ADR-0044): the sections read again; in the phone layout For You's shelves too.
        .pageRefresh(.home(forYou: phoneLayout), reload: {
            Task { await home.reload(at: revisions) }
        })
        .reads(at: revisions) { await home.load(at: revisions) }
    }

    private var revisions: HomeModel.Revisions {
        HomeModel.Revisions(songs: library.songsRevision, plays: library.playsRevision, favorites: library.favoritesRevision)
    }

    /// For You's shelves under its title, in the phone layout (the sidebar has a page for it).
    private var forYouSection: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            SectionTitle("For You")
            ForYouShelves()
        }
    }

    @ViewBuilder private var recentlyAdded: some View {
        let albums = home.recentAlbums
        if !albums.isEmpty {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                SectionTitle("Recently Added")
                if compact {
                    CompactColumns(count: albums.count, width: sectionWidth) { index in
                        CompactAlbumRow(album: albums[index])
                            .comesIn(index)
                    }
                } else {
                    CoverShelf {
                        ForEach(Array(albums.enumerated()), id: \.element.id) { index, album in
                            AlbumCard(album: album, size: 160)
                                .comesIn(index, covers: true)
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func trackSection(_ title: LocalizedStringKey, rows: [SongRow], prefix: String) -> some View {
        if !rows.isEmpty {
            let items = rows.enumerated().map { TrackItem(row: $0.element, id: "\(prefix)\($0.offset)") }
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                SectionTitle(title)
                if compact {
                    CompactColumns(count: items.count, width: sectionWidth) { index in
                        CompactSongRow(item: items[index]) { play(items, from: index) }
                            .comesIn(index)
                    }
                } else {
                    let listed = Array(items.prefix(HomeModel.listSize))
                    // After the covers over them.
                    TrackStack(items: listed, comesAfter: 4) { index in
                        play(listed, from: index)
                    }
                    .surfaceCard()
                }
            }
        }
    }

    /// Plays the section's songs from one of them.
    private func play(_ items: [TrackItem], from index: Int) {
        playback.play(.tracks(items.compactMap(\.track)), from: playableIndex(index, in: items))
    }

    /// The row's place among the rows that have a track (the collection leaves out the others).
    private func playableIndex(_ index: Int, in items: [TrackItem]) -> Int {
        items[..<index].filter { $0.track != nil }.count
    }

    private var statsLine: String? {
        guard let stats = home.stats, stats.tracks > 0 else { return nil }
        return CountText.joined([
            CountText.songs(Int(stats.tracks)),
            CountText.albums(Int(stats.albums)),
            CountText.artists(Int(stats.artists)),
        ])
    }
}

/// Shown on Home while the library is empty and no source is signed in.
struct WelcomeCard: View {
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text("Welcome to Jellyfesh")
                .typography(Tokens.TypeRoles.section)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .accessibilityAddTraits(.isHeader)
            Text("Add your music folders, or connect a server in Sources.")
                .lookFont(size: 14)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: Tokens.Space.s2) {
                AddMusicFolderButton(prominent: true)
                Button {
                    router.select(.sources)
                } label: {
                    Label("Add a Source", systemImage: "antenna.radiowaves.left.and.right")
                }
                .buttonStyle(.pill)
            }
        }
        .padding(Tokens.Space.s6)
        .frame(maxWidth: 560, alignment: .leading)
        .surfaceCard()
    }
}
