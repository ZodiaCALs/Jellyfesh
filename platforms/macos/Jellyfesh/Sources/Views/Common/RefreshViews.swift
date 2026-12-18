// A page's Refresh (v0.1.1, ADR-0044): `pageRefresh` gives a page its Refresh, which its header
// shows as a button (a spinner while the core reloads the page) and View › Refresh (⌘R) runs
// while the page is shown; and the notice of a Shuffle gathering a source's whole list.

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
                Group {
                    if running {
                        ProgressView()
                            .controlSize(.small)
                    } else {
                        Image(systemName: "arrow.clockwise")
                    }
                }
                .frame(width: 16, height: 16)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(running)
            .help(Text("Refresh"))
            .accessibilityLabel(Text("Refresh"))
        }
    }
}

/// A Shuffle gathering a source's whole list: "Loading Songs… {loaded}" with Cancel, over the page
/// under the window's top, until the list is in.
struct GatheringNotice: View {
    @Environment(GatheringStore.self) private var gathering
    @Environment(\.palette) private var palette

    var body: some View {
        if let progress = gathering.progress {
            HStack(spacing: Tokens.Space.s3) {
                ProgressView()
                    .controlSize(.small)
                Text(GatheringText.loading(progress))
                    .lookFont(size: 13, weight: .medium)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .monospacedDigit()
                Button("Cancel") {
                    gathering.cancel()
                }
                .buttonStyle(.plain)
                .lookFont(size: 13, weight: .semibold)
                .foregroundStyle(palette[Tokens.Accent.accentText])
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s2)
            .glass(.veil, in: Capsule())
            .elevation(Tokens.Elevation.shadow2)
            .frame(maxWidth: 520)
            .accessibilityElement(children: .contain)
        }
    }
}
