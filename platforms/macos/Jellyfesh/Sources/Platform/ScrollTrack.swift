// Scroll bars that always show (System Settings › Appearance, or a mouse without a touch surface) get an
// opaque white track down the page from macOS 14 and 15, across the field and Now Playing's backdrop. The
// app's lists keep the bar and leave its track out. macOS 26 draws a quiet one itself.

import AppKit
import SwiftUI

extension View {
    /// For a list or a scroll view: its scroll bar without a track behind the knob.
    @ViewBuilder func clearScrollTrack() -> some View {
        if #available(macOS 26.0, *) {
            self
        } else {
            background { ScrollTrackFinder().accessibilityHidden(true) }
        }
    }
}

/// A scroll bar's knob without the track.
final class TracklessScroller: NSScroller {
    override class var isCompatibleWithOverlayScrollers: Bool { true }

    override func drawKnobSlot(in slotRect: NSRect, highlight flag: Bool) {}
}

/// Stands behind the list, as large as it is, and gives the scroll view in front of it the other scroller:
/// SwiftUI has no way to ask for that.
private struct ScrollTrackFinder: NSViewRepresentable {
    func makeNSView(context: Context) -> FinderView { FinderView() }
    func updateNSView(_ view: FinderView, context: Context) { view.lookSoon() }

    final class FinderView: NSView {
        private var looks = false

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            lookSoon()
        }

        override func layout() {
            super.layout()
            lookSoon()
        }

        /// Once the list has been made and laid out.
        func lookSoon() {
            guard !looks, window != nil else { return }
            looks = true
            DispatchQueue.main.async { [weak self] in
                MainActor.assumeIsolated {
                    self?.looks = false
                    self?.look()
                }
            }
        }

        private func look() {
            guard let content = window?.contentView, bounds.width > 0 else { return }
            let place = convert(bounds, to: nil)
            for list in Self.scrollViews(in: content) where list.hasVerticalScroller {
                // It reaches under the player and the title bar, so only its sides are the same.
                let frame = list.convert(list.bounds, to: nil)
                guard abs(frame.minX - place.minX) < 2, abs(frame.maxX - place.maxX) < 2, frame.intersects(place),
                      !(list.verticalScroller is TracklessScroller) else { continue }
                let scroller = TracklessScroller(frame: list.verticalScroller?.frame
                    ?? CGRect(x: 0, y: 0, width: 15, height: 100))
                scroller.scrollerStyle = list.scrollerStyle
                scroller.knobStyle = list.scrollerKnobStyle
                list.verticalScroller = scroller
                // Its knob is as long and stands where the list is; it would come with the next scroll only.
                list.reflectScrolledClipView(list.contentView)
            }
        }

        private static func scrollViews(in view: NSView) -> [NSScrollView] {
            view.subviews.flatMap { child -> [NSScrollView] in
                (child as? NSScrollView).map { [$0] + scrollViews(in: $0) } ?? scrollViews(in: child)
            }
        }
    }
}
