// What opens by itself over the main window: the plugin guide (ADR-0048) and the offer to sign this Mac in
// (ADR-0054). Each waits until nothing is in its way.

import AppKit
import SwiftUI

extension View {
    /// Opens something once it is `due` and the window is free: not over a sheet or an alert (the window has one
    /// at a time, and its end asks again), nor under the opening animation, nor while a file panel is open or
    /// Now Playing is on its way.
    func opensByItself(when due: @escaping () -> Bool, _ open: @escaping () -> Void) -> some View {
        modifier(OpensByItself(due: due, open: open))
    }
}

private struct OpensByItself: ViewModifier {
    var due: () -> Bool
    var open: () -> Void

    @Environment(OpeningStore.self) private var opening
    @Environment(SystemState.self) private var system
    @Environment(Router.self) private var router

    func body(content: Content) -> some View {
        content
            .onChange(of: isDue, initial: true) { _, _ in openSoon() }
            .onReceive(NotificationCenter.default.publisher(for: NSWindow.didEndSheetNotification)) { _ in openSoon() }
    }

    private var isDue: Bool { due() && opening.run == nil }

    /// A moment later, once the window has shown itself or the sheet before has slid away.
    private func openSoon() {
        guard isDue else { return }
        Task {
            repeat {
                try? await Task.sleep(for: .milliseconds(400))
            } while isDue && passing
            if isDue, system.mainWindow?.attachedSheet == nil { open() }
        }
    }

    /// Something that is over soon and tells nobody when it is.
    private var passing: Bool {
        NSApplication.shared.modalWindow != nil || router.nowPlayingShown != router.pagesCovered
    }
}
