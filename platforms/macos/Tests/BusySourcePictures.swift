// Pictures of the notice of a source's long list (ADR-0053; docs/busy-sources.md), one under another: on its way,
// waiting for a busy service, before its first songs, and ended early, for a reason that passes and for one that
// does not.

import SwiftUI
@testable import Jellyfesh

@MainActor
struct BusySourceSheet {
    var name: String
    var dark = false
    /// A look's largest type.
    var largeType = false

    static let all: [BusySourceSheet] = [
        BusySourceSheet(name: "busy-notices-light"),
        BusySourceSheet(name: "busy-notices-dark", dark: true),
        BusySourceSheet(name: "busy-notices-large-type-light", largeType: true),
    ]

    static let size = CGSize(width: 600, height: 480)

    static func update(_ loaded: UInt32, of total: UInt32? = 1_200, done: Bool = false,
                       because notice: LoadingNotice? = nil) -> CollectionLoadingProgress {
        CollectionLoadingProgress(request: 36, loaded: loaded, total: total, limit: 10_000, done: done, capped: false,
                                  notice: notice)
    }

    static let waiting = update(340, because: .busy(service: "NetEase Cloud Music"))
    static let endedEarly = update(340, done: true, because: .busy(service: "NetEase Cloud Music"))

    private static let updates: [CollectionLoadingProgress] = [
        update(340),
        waiting,
        update(0, of: nil, because: .unreachable(service: "Jellyfin")),
        endedEarly,
        update(340, done: true, because: .failed(service: "NetEase Cloud Music (Unofficial)", error: "you need to log in")),
    ]

    /// A store for each notice, with its update.
    func stores() -> [GatheringStore] {
        Self.updates.map { update in
            let store = GatheringStore(client: FakeCoreClient(), toasts: ToastCenter(), stay: 60) { _ in }
            store.apply(update)
            return store
        }
    }
}

struct BusySourceSheetView: View {
    var sheet: BusySourceSheet
    var stores: [GatheringStore]

    var body: some View {
        let palette = sheet.dark ? Palette.fallbackDark : .fallbackLight
        var look = LookState.luminous
        look.customized = sheet.largeType
        look.textScale = sheet.largeType ? 1.3 : 1
        return VStack(spacing: Tokens.Space.s5) {
            ForEach(stores.indices, id: \.self) { index in
                if let progress = stores[index].progress {
                    GatheringNotice(progress: progress)
                        .environment(stores[index])
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { MistyField() }
        .environment(\.palette, palette)
        .environment(\.effects, Effects(still: true))
        .environment(\.look, LookStyle(state: look))
        .tint(palette[Tokens.Accent.accent])
    }
}
