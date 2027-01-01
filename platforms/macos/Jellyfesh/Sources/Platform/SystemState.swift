// What the system says about drawing: Low Power Mode (glass turns solid, ADR-0007) and whether
// the main window can be seen (Still mode: no time-driven drawing while it cannot).

import AppKit
import Observation
import SwiftUI

@MainActor
@Observable
final class SystemState {
    private(set) var lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
    /// The main window is on screen and not hidden behind others or minimised.
    var windowVisible = true
    /// The windows are drawn for pictures of them (ScreenshotTests), whatever the machine is set to.
    var picture: PictureMode?
    /// The main window (the library and Now Playing), as opposed to Settings, sheets and panels.
    @ObservationIgnored weak var mainWindow: NSWindow?

    @ObservationIgnored private var observer: PowerObserver?

    func start() {
        guard observer == nil else { return }
        observer = PowerObserver { [weak self] in
            self?.lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
        }
    }
}

/// How a picture of the app is drawn: every change is at its end at once, and Reduce Motion is as the
/// picture shows it. The machines that take the pictures have it on, where no word of a lyric fills.
struct PictureMode: Equatable {
    var reduceMotion = false
    /// Nothing is on its way anywhere. Off for a test that films a movement or times it.
    var still = true
    /// How many times slower than it is everything moves, for a film.
    var slowness = 1.0
}

/// Calls back when Low Power Mode turns on or off.
private final class PowerObserver: NSObject {
    private let changed: @MainActor () -> Void

    init(changed: @escaping @MainActor () -> Void) {
        self.changed = changed
        super.init()
        NotificationCenter.default.addObserver(
            self, selector: #selector(powerStateChanged(_:)),
            name: Notification.Name.NSProcessInfoPowerStateDidChange, object: nil
        )
    }

    @objc private func powerStateChanged(_ notification: Notification) {
        // Posted on an arbitrary thread.
        let changed = self.changed
        Task { @MainActor in changed() }
    }
}

/// Reports whether the window holding it can be seen: on screen, not minimised, not covered; and
/// which window that is.
struct WindowVisibilityReader: NSViewRepresentable {
    var onChange: (Bool) -> Void
    var onWindow: ((NSWindow) -> Void)? = nil

    func makeNSView(context: Context) -> VisibilityView {
        let view = VisibilityView()
        view.onChange = onChange
        view.onWindow = onWindow
        return view
    }

    func updateNSView(_ view: VisibilityView, context: Context) {
        view.onChange = onChange
        view.onWindow = onWindow
    }

    final class VisibilityView: NSView {
        var onChange: ((Bool) -> Void)?
        var onWindow: ((NSWindow) -> Void)?
        private var lastReported: Bool?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            NotificationCenter.default.removeObserver(self)
            guard let window else { return }
            onWindow?(window)
            let names: [Notification.Name] = [
                NSWindow.didChangeOcclusionStateNotification,
                NSWindow.didMiniaturizeNotification,
                NSWindow.didDeminiaturizeNotification,
            ]
            for name in names {
                NotificationCenter.default.addObserver(self, selector: #selector(windowChanged(_:)), name: name,
                                                       object: window)
            }
            report()
        }

        @objc private func windowChanged(_ notification: Notification) {
            report()
        }

        private func report() {
            guard let window else { return }
            let visible = window.occlusionState.contains(.visible) && !window.isMiniaturized
            guard visible != lastReported else { return }
            lastReported = visible
            let onChange = self.onChange
            // Not during a view update.
            DispatchQueue.main.async { onChange?(visible) }
        }
    }
}
