// AI Sorting's sheet, "Sort “{name}”" (docs/ui.md "AI Sorting", ADR-0030): Group By Language,
// Singer, Style or Mood; the first time a grouping needs the text model, "Download the {Model} text
// model ({size}) to sort on this device." with Download, then its progress with Cancel; while the
// plugin works, "Sorting… 42%" with Cancel; then the groups, each with its name and number of
// songs, and Sort Playlist (a Jellyfesh playlist) and Make a Playlist for Each Group.

import SwiftUI

/// Sort…, in the More menu of a Jellyfesh or source playlist while AI Sorting is on. While Pro is
/// inactive it opens the Pro sheet.
struct SortMenuItem: View {
    var collection: CollectionReference
    var name: String

    @Environment(AiSortingStore.self) private var sorting
    @Environment(ProStore.self) private var pro

    var body: some View {
        if sorting.offers(collection) {
            Button("Sort…") {
                guard pro.require() else { return }
                sorting.open(collection, name: name)
            }
        }
    }
}

struct SortPlaylistSheet: View {
    var request: SortRequest

    @Environment(AiSortingStore.self) private var sorting
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    /// The facet chosen here; the kept grouping's until the person chooses.
    @State private var chosen: SortingGroupBy?

    var body: some View {
        let by = chosen ?? sorting.grouping?.by
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            Text(AiSortingText.title(request.name))
                .lookFont(size: 17, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .lineLimit(2)
                .accessibilityAddTraits(.isHeader)
            HStack(spacing: Tokens.Space.s3) {
                Text("Group By")
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                SegmentedControl<SortingGroupBy?>(
                    selection: Binding(get: { by }, set: { if let value = $0 { choose(value) } }),
                    options: SortingGroupBy.allCases.map { facet in
                        .init(value: facet, verbatim: AiSortingText.facet(facet))
                    },
                    label: "Group By"
                )
            }
            if let by {
                step(for: by)
            }
            HStack(spacing: Tokens.Space.s2) {
                Spacer()
                if let grouping = sorting.grouping, grouping.by == by, grouping.phase == .done {
                    if grouping.canMakePlaylists {
                        Button("Make a Playlist for Each Group") {
                            sorting.makePlaylists()
                            sorting.close()
                        }
                        .buttonStyle(.pill)
                    }
                    if grouping.canSortPlaylist {
                        Button("Sort Playlist") {
                            sorting.sortPlaylist()
                            sorting.close()
                        }
                        .buttonStyle(.pillProminent)
                        .keyboardShortcut(.defaultAction)
                    }
                }
                Button("Done") {
                    sorting.close()
                }
                .buttonStyle(.pill)
                .keyboardShortcut(.cancelAction)
            }
        }
        .padding(Tokens.Space.s6)
        .frame(width: 560, alignment: .leading)
        .onChange(of: by.map { sorting.need($0) }) { old, new in
            // The text model is ready: the grouping it waited for starts.
            if case .model? = old, new == .nothing, let by {
                sorting.group(by: by)
            }
        }
    }

    /// Group By: starts the grouping, or shows what it needs first.
    private func choose(_ by: SortingGroupBy) {
        chosen = by
        switch sorting.need(by) {
        case .nothing: sorting.group(by: by)
        case .pro: pro.require()
        case .model, .unavailable: break
        }
    }

    @ViewBuilder private func step(for by: SortingGroupBy) -> some View {
        switch sorting.need(by) {
        case .unavailable(let reason):
            Text(reason)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
        case .pro:
            Text("Part of Jellyfesh Pro.")
                .foregroundStyle(palette[Tokens.Ink.ink70])
        case .model(let id, let name, let bytes):
            if let model = sorting.state.models.first(where: { $0.id == id }),
               case .downloading(let fraction) = model.progress {
                HStack(spacing: Tokens.Space.s3) {
                    ProgressView(value: Double(min(max(fraction, 0), 1)))
                        .progressViewStyle(.running)
                    Text(AiLyricsText.downloading(name: name, fraction: fraction))
                        .monospacedDigit()
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                    Button("Cancel") {
                        sorting.cancelDownload(model: id)
                    }
                    .buttonStyle(.pillSmall)
                }
            } else {
                HStack(spacing: Tokens.Space.s3) {
                    Text(AiSortingText.downloadModel(name: name, bytes: bytes))
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Button("Download") {
                        sorting.download(model: id)
                    }
                    .buttonStyle(.pillSmall)
                }
            }
        case .nothing:
            if let grouping = sorting.grouping, grouping.by == by {
                grouped(grouping)
            }
        }
    }

    @ViewBuilder private func grouped(_ grouping: SongGrouping) -> some View {
        switch grouping.phase {
        case .running(let progress):
            HStack(spacing: Tokens.Space.s3) {
                ProgressView(value: Double(min(max(progress, 0), 1)))
                    .progressViewStyle(.running)
                Text(AiSortingText.sorting(progress))
                    .monospacedDigit()
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                Button("Cancel") {
                    sorting.cancelGrouping()
                }
                .buttonStyle(.pillSmall)
            }
            groups(grouping)
        case .failed(let message):
            HStack(spacing: Tokens.Space.s3) {
                Text(AiSortingText.failed(message))
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                Button("Try Again") {
                    sorting.group(by: grouping.by)
                }
                .buttonStyle(.pillSmall)
            }
        case .cancelled:
            EmptyView()
        case .done:
            groups(grouping)
        }
    }

    /// The groups, each with its name and number of songs.
    @ViewBuilder private func groups(_ grouping: SongGrouping) -> some View {
        if !grouping.groups.isEmpty {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(grouping.groups) { group in
                        VStack(alignment: .leading, spacing: 2) {
                            HStack {
                                Text(AiSortingText.name(of: group, by: grouping.by))
                                    .typography(Tokens.TypeRoles.listTitle)
                                    .foregroundStyle(palette[Tokens.Ink.ink90])
                                    .lineLimit(1)
                                Spacer(minLength: Tokens.Space.s3)
                                Text(CountText.songs(group.songs.count))
                                    .typography(Tokens.TypeRoles.listSecondary)
                                    .foregroundStyle(palette[Tokens.Ink.ink70])
                            }
                            // Why they were not sorted (ADR-0035).
                            if let reason = AiSortingText.reason(of: group) {
                                Text(reason)
                                    .typography(Tokens.TypeRoles.listSecondary)
                                    .foregroundStyle(palette[Tokens.Ink.ink70])
                            }
                        }
                        .padding(.horizontal, Tokens.Space.s3)
                        .frame(minHeight: 36)
                        .accessibilityElement(children: .combine)
                    }
                }
                .padding(.vertical, Tokens.Space.s2)
            }
            .frame(maxHeight: 280)
            .surfaceCard()
        }
    }
}
