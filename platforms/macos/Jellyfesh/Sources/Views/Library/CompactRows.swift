// Home's sections in the Compact layout (ADR-0050; Settings › Appearance › Layout › Home): columns of
// small rows on a card instead of a shelf of covers or a list. A row is a card drawn small: a click
// does what the card's does (an album opens, a song plays from there), and while the pointer is over
// it or it has keyboard focus, Play shows over its cover and More at its end, which opens the same
// menu as a right-click.

import SwiftUI

/// A section's entries in as many columns as `width` has room for (CompactGrid).
struct CompactColumns<Row: View>: View {
    var count: Int
    /// The section's width.
    var width: CGFloat
    @ViewBuilder var row: (Int) -> Row

    /// Between the card's edge and its rows, whose corners nest in the card's.
    private static var inset: CGFloat { Tokens.Space.s2 }

    var body: some View {
        let grid = CompactGrid(width: width - 2 * Self.inset, count: count)
        HStack(alignment: .top, spacing: CompactGrid.gap) {
            ForEach(0..<grid.columns, id: \.self) { column in
                VStack(spacing: 0) {
                    ForEach(grid.entries(in: column), id: \.self) { index in
                        row(index)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .top)
            }
        }
        .padding(Self.inset)
        .surfaceCard()
    }
}

/// The cover, the title over the artist, and a song's length at the end.
struct CompactRow<Items: View>: View {
    var artwork: ArtworkSource?
    var title: String
    var subtitle: String?
    var durationMs: UInt64? = nil
    /// The song the engine has, and whether it plays.
    var isCurrent = false
    var isPlaying = false
    /// It does something here: a song that cannot play is dimmed.
    var isActive = true
    /// What VoiceOver reads for the row.
    var accessibilityText: String
    /// The card's main action where it opens no page: plays it.
    var action: () -> Void = {}
    /// The play button over the cover; nil for a row that does not play.
    var play: (() -> Void)?
    /// The page its main action opens, which its cover grows into: going back from it focuses the row again (PRI-06).
    var route: Route? = nil
    /// The menu, for More and right-click.
    @ViewBuilder var menu: Items

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look
    @Environment(Router.self) private var router
    @State private var hovering = false
    @FocusState private var focus: CardControl?
    @State private var port = CoverPort()

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rLg), style: .continuous)
        let revealed = hovering || focus != nil
        let moves = effects.moves
        Button(action: open) {
            HStack(spacing: Tokens.Space.s3) {
                cover
                    .coverPort(port, cover: artwork, radius: Tokens.Artwork.radiusList, elevation: nil,
                               known: revealed && route != nil)
                VStack(alignment: .leading, spacing: 1) {
                    Text(title)
                        .typography(Tokens.TypeRoles.listTitle)
                        .foregroundStyle(palette[isCurrent ? Tokens.Accent.accentText : Tokens.Ink.ink90])
                        .lineLimit(1)
                    if let subtitle, !subtitle.isEmpty {
                        Text(subtitle)
                            .typography(Tokens.TypeRoles.listSecondary)
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                            .lineLimit(1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                // More takes the length's place while it shows, so nothing moves.
                length
                    .opacity(revealed ? 0 : 1)
            }
            .padding(.leading, Self.coverInset)
            .padding(.trailing, Tokens.Space.s2)
            .frame(height: max(look.spacing(CompactGrid.rowHeight), CompactGrid.cover + 2 * Tokens.Space.s1))
            .background(shape.fill(rowFill))
            .contentShape(shape)
            .contentShape(.focusEffect, shape)
        }
        .buttonStyle(PressStyle())
        .focused($focus, equals: .cover)
        .opacity(isActive ? 1 : 0.45)
        .overlay(alignment: .leading) {
            if revealed, !isCurrent, !port.away, let play {
                playButton(play)
                    .padding(.leading, Self.coverInset)
                    .transition(.opacity)
            }
        }
        .overlay(alignment: .trailing) {
            if revealed {
                MoreMenuButton(title: title) { menu }
                    .focused($focus, equals: .more)
                    .padding(.trailing, Tokens.Space.s2)
                    .transition(.opacity)
            }
        }
        .onHover { hovering = $0 }
        .animation(moves.hover, value: revealed)
        .contextMenu { menu }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(accessibilityText))
        .accessibilityAddTraits(isCurrent ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { open() }
        .modifier(CardPlayAction(title: title, play: play))
        .onAppear { takeReturnFocus() }
        .onChange(of: router.returnTarget) { _, _ in takeReturnFocus() }
    }

    private func open() {
        if let route {
            router.open(route, from: port)
        } else {
            action()
        }
    }

    /// The cover sits as far from the row's start as from its top and bottom.
    private static var coverInset: CGFloat { (CompactGrid.rowHeight - CompactGrid.cover) / 2 }

    private var cover: some View {
        ArtworkView(source: artwork, size: CompactGrid.cover, cornerRadius: Tokens.Artwork.radiusList)
            .overlay {
                if isCurrent {
                    coverShade
                    LevelGlyph(playing: isPlaying, color: .white)
                }
            }
    }

    private var coverShade: some View {
        RoundedRectangle(cornerRadius: look.radius(Tokens.Artwork.radiusList), style: .continuous)
            .fill(.black.opacity(0.35))
    }

    private func playButton(_ play: @escaping () -> Void) -> some View {
        Button(action: play) {
            ZStack {
                coverShade
                Image(systemName: "play.fill")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.white)
            }
            .frame(width: CompactGrid.cover, height: CompactGrid.cover)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focused($focus, equals: .play)
        .accessibilityLabel(Text("Play \(title)"))
        .help(Text("Play \(title)"))
    }

    /// The song's length, or More's place on a row without one.
    @ViewBuilder private var length: some View {
        if let durationMs {
            Text(TimeText.from(milliseconds: durationMs))
                .typography(Tokens.TypeRoles.listSecondary)
                .monospacedDigit()
                .foregroundStyle(palette[Tokens.Ink.ink50])
                .lineLimit(1)
                .frame(minWidth: RowControl.moreSide, alignment: .trailing)
        } else {
            Color.clear
                .frame(width: RowControl.moreSide, height: 1)
        }
    }

    /// The playing row `accent-soft`; under the pointer `fill`, as the lists' rows.
    private var rowFill: Color {
        if isCurrent { return palette[Tokens.Accent.accentSoft] }
        return hovering ? palette[Tokens.Line.fill] : .clear
    }

    private func takeReturnFocus() {
        guard let route, router.takeReturnTarget(route) else { return }
        Task { @MainActor in
            focus = .cover
        }
    }
}

/// An album's row: the shelf's card, small.
struct CompactAlbumRow: View {
    var album: AlbumSummary

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        CompactRow(artwork: album.artworkHash.map(ArtworkSource.hash),
                   title: album.title.isEmpty ? String(localized: "Unknown Album") : album.title,
                   subtitle: album.albumArtist ?? String(localized: "Unknown Artist"),
                   accessibilityText: [album.title, album.albumArtist].compactMap { $0 }.joined(separator: ", "),
                   play: { playback.play(.album(id: album.id)) }, route: .album(album)) {
            AlbumCardMenu(album: album)
        }
    }
}

/// A song's row: a click plays from it, or opens a song that cannot play here in its service.
struct CompactSongRow: View {
    var item: TrackItem
    var play: () -> Void

    @Environment(PlaybackStore.self) private var playback

    var body: some View {
        let current = item.track != nil && item.track == playback.nowPlaying?.track
        CompactRow(artwork: item.artwork, title: item.title.isEmpty ? String(localized: "Unknown Title") : item.title,
                   subtitle: item.artist, durationMs: item.durationMs, isCurrent: current,
                   isPlaying: playback.isPlaying, isActive: item.canPlay || item.track == nil,
                   accessibilityText: accessibilityText(current: current),
                   action: mainAction, play: item.canPlay ? play : nil) {
            TrackActionsMenu(items: [item])
        }
        .help(note ?? "")
    }

    private func mainAction() {
        if item.canPlay {
            play()
        } else if item.opensLink {
            ServiceLink.open(item.link)
        }
    }

    /// Why the song cannot play here.
    private var note: String? {
        if item.missing { return String(localized: "The file is missing.") }
        if !item.playable { return item.unplayableReason ?? String(localized: "This track cannot be played.") }
        return nil
    }

    private func accessibilityText(current: Bool) -> String {
        var parts = [item.title]
        if let artist = item.artist, !artist.isEmpty { parts.append(artist) }
        if let duration = item.durationMs {
            parts.append(TimeText.spoken(microseconds: Int64(clamping: duration) * 1_000))
        }
        if current { parts.append(playback.isPlaying ? String(localized: "Playing") : String(localized: "Paused")) }
        if let note { parts.append(note) }
        return parts.joined(separator: ", ")
    }
}
