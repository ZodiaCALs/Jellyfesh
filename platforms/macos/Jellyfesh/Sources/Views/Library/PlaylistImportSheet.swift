// A CSV playlist import (docs/ui.md "CSV playlists", ADR-0031): while the core searches, "Finding
// Songs… {done} of {total}" with Cancel, which keeps the songs found so far; then "{found} of
// {total} songs found", the songs not found by title and artist, and Done.

import SwiftUI

struct PlaylistImportSheet: View {
    @Environment(LibraryStore.self) private var library
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            if let progress = library.playlistImport {
                Text(verbatim: progress.name)
                    .lookFont(size: 17, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .lineLimit(2)
                    .accessibilityAddTraits(.isHeader)
                if progress.finished {
                    result(progress)
                } else {
                    searching(progress)
                }
            }
        }
        .padding(Tokens.Space.s6)
        .frame(width: 420, alignment: .leading)
        .interactiveDismissDisabled()
    }

    @ViewBuilder private func searching(_ progress: PlaylistImportProgress) -> some View {
        ProgressView(value: Double(progress.done), total: Double(max(progress.total, 1)))
            .progressViewStyle(.running)
        Text("Finding Songs… \(Int(progress.done)) of \(Int(progress.total))")
            .typography(Tokens.TypeRoles.listSecondary)
            .monospacedDigit()
            .foregroundStyle(palette[Tokens.Ink.ink70])
        HStack {
            Spacer()
            Button("Cancel") {
                library.cancelPlaylistImport()
            }
            .buttonStyle(.pill)
            .keyboardShortcut(.cancelAction)
        }
    }

    @ViewBuilder private func result(_ progress: PlaylistImportProgress) -> some View {
        Text("\(Int(progress.found)) of \(Int(progress.total)) songs found")
            .typography(Tokens.TypeRoles.listTitle)
            .foregroundStyle(palette[Tokens.Ink.ink90])
        if !progress.missing.isEmpty {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    ForEach(Array(progress.missing.enumerated()), id: \.offset) { _, song in
                        VStack(alignment: .leading, spacing: 1) {
                            Text(verbatim: song.title)
                                .typography(Tokens.TypeRoles.listTitle)
                                .foregroundStyle(palette[Tokens.Ink.ink90])
                                .lineLimit(1)
                            if let artist = song.artist, !artist.isEmpty {
                                Text(verbatim: artist)
                                    .typography(Tokens.TypeRoles.listSecondary)
                                    .foregroundStyle(palette[Tokens.Ink.ink70])
                                    .lineLimit(1)
                            }
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Tokens.Space.s3)
            }
            .frame(maxHeight: 260)
            .surfaceCard()
        }
        HStack {
            Spacer()
            Button("Done") {
                library.dismissPlaylistImport()
            }
            .buttonStyle(.pillProminent)
            .keyboardShortcut(.defaultAction)
        }
    }
}
