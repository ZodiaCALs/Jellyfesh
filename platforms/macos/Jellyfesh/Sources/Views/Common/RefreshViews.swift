// A page's Refresh (v0.1.1, ADR-0044): `pageRefresh` gives a page its Refresh, which its header
// shows as a button (a spinner while the core reloads the page) and View › Refresh (⌘R) runs
// while the page is shown; and the notice of a source's long list on its way (ADR-0053).

import SwiftUI

private struct PageRefreshKey: EnvironmentKey {
    static let defaultValue: PageRefreshAction? = nil
}

extension EnvironmentValues {
    /// The page's Refresh, for the Refresh button in its header; nil on a page without one.
    var pageRefresh: PageRefreshAction? {
        get { self[PageRefreshKey.self] }
        set { self[PageRefreshKey.self] = newValue }
    }
}

extension View {
    /// The page's Refresh: `target` is what the core reloads (nil: nothing yet, as on Search with
    /// no words); `onSent` gets the command's id (a source's page, Discover and Search take their
    /// fresh answers by it); `reload` reads the page's library lists again.
    func pageRefresh(_ target: RefreshTarget?, onSent: @escaping (CommandID) -> Void = { _ in },
                     reload: @escaping () -> Void = {}) -> some View {
        modifier(PageRefreshModifier(target: target, onSent: onSent, reload: reload))
    }
}

private struct PageRefreshModifier: ViewModifier {
    var target: RefreshTarget?
    var onSent: (CommandID) -> Void
    var reload: () -> Void

    @Environment(RefreshStore.self) private var refresh
    @State private var token = UUID()

    func body(content: Content) -> some View {
        content
            .environment(\.pageRefresh, action)
            .onAppear { refresh.appeared(token, action) }
            .onDisappear { refresh.disappeared(token) }
            .onChange(of: target) { _, _ in refresh.update(token, action) }
    }

    @MainActor private var action: PageRefreshAction? {
        guard let target else { return nil }
        let store = refresh
        let onSent = onSent
        let reload = reload
        return PageRefreshAction(target: target) {
            let id = store.refresh(target)
            guard id != 0 else { return }
            onSent(id)
            reload()
        }
    }
}

/// The page's Refresh in its header: the arrow, or a spinner while the core reloads the page.
/// Nothing on a page without one.
struct RefreshButton: View {
    @Environment(\.pageRefresh) private var action
    @Environment(RefreshStore.self) private var refresh

    var body: some View {
        if let action {
            let running = refresh.isRefreshing(action.target)
            Button {
                action.perform()
            } label: {
                if running {
                    ProgressView()
                        .controlSize(.small)
                } else {
                    Image(systemName: "arrow.clockwise")
                }
            }
            .buttonStyle(IconButtonStyle(.page, backing: .pill, busy: running))
            .disabled(running)
            .help(Text("Refresh"))
            .accessibilityLabel(Text("Refresh"))
        }
    }
}

/// A source's long list on its way, over the page under the window's top: "Loading Songs… {loaded}" with Cancel,
/// and under it what the list waits for while its service is busy. Of a list that ended early it says how much is
/// in the queue, with Load the Rest, and goes by itself (GatheringStore; docs/busy-sources.md). It takes no focus.
struct GatheringNotice: View {
    @Environment(GatheringStore.self) private var gathering
    @State private var pointed = false
    @FocusState private var focused: Part?
    /// Where VoiceOver is.
    @AccessibilityFocusState private var heard: Part?

    private enum Part: Hashable {
        case words, rest, close
    }

    var body: some View {
        if let progress = gathering.progress {
            let count = GatheringText.count(progress)
            let reason = GatheringText.reason(progress)
            HStack(spacing: Tokens.Space.s3) {
                if !progress.done {
                    ProgressView()
                        .controlSize(.small)
                }
                GatheringWords(count: count, reason: reason)
                    .accessibilityFocused($heard, equals: .words)
                if progress.done {
                    endedEarly
                } else {
                    Button("Cancel") {
                        gathering.cancel()
                    }
                    .buttonStyle(.pillSmall)
                }
            }
            // The words stand clear of the round end; the spinner may come closer to it.
            .padding(.leading, progress.done ? Tokens.Space.s5 : Tokens.Space.s4)
            // The button's round end sits as far from the notice's end as from its top and bottom.
            .padding(.trailing, count == nil || reason == nil ? Tokens.Space.s2 : 10)
            .padding(.vertical, Tokens.Space.s2)
            .glass(.veil, in: Capsule())
            .elevation(Tokens.Elevation.shadow2)
            .onHover { pointed = $0 }
            .frame(maxWidth: 520)
            .accessibilityElement(children: .contain)
            .onChange(of: pointed || focused != nil || heard != nil) { _, holds in
                gathering.hold(holds)
            }
            .onDisappear { gathering.hold(false) }
        }
    }

    private var endedEarly: some View {
        HStack(spacing: Tokens.Space.s2) {
            Button("Load the Rest") {
                gathering.loadRest()
            }
            .buttonStyle(.pillSmall)
            .disabled(gathering.asked)
            .focused($focused, equals: .rest)
            .accessibilityFocused($heard, equals: .rest)
            Button {
                gathering.close()
            } label: {
                Image(systemName: "xmark")
            }
            .buttonStyle(IconButtonStyle(.small))
            .accessibilityLabel(Text("Dismiss"))
            .focused($focused, equals: .close)
            .accessibilityFocused($heard, equals: .close)
        }
    }
}

/// The count with its reason under it, or the reason alone.
private struct GatheringWords: View {
    var count: String?
    var reason: String?

    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(count ?? reason ?? "")
                .lookFont(size: 13, weight: .medium)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .monospacedDigit()
                .lineLimit(3)
            if let reason, count != nil {
                Text(reason)
                    .lookFont(size: 12)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .lineLimit(3)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .combine)
    }
}
