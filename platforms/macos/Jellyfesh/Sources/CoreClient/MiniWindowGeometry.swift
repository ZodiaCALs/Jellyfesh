// The mini player's window as the core works it out (ADR-0049; docs/core-api.md, "The mini player's
// window"): pure functions of the FFI, so they answer at once while its edge is dragged.
//
// The core counts y downwards; AppKit counts it upwards from the bottom of the first screen. Every
// rectangle is turned over here, on the way in and on the way out, and nowhere else.

import CoreGraphics
import JellyfeshFFI

/// A display in AppKit's coordinates (`NSScreen.frame` and `visibleFrame`).
struct DisplayArea: Equatable, Sendable {
    var frame: CGRect
    /// The part windows may use: without the menu bar and the Dock.
    var visibleFrame: CGRect
}

enum MiniWindowGeometry {
    /// `window` at `size`, or at the nearest size its layout can have, with every part of it.
    static func sized(_ window: MiniWindowSpec, to size: CGSize) -> MiniWindowSpec {
        MiniWindowSpec(miniWindowSized(window: window.ffi, width: Float(size.width), height: Float(size.height)))
    }

    /// Where a window dropped at `frame` shows, hides and leaves its tab, or nil when it is clear of
    /// every edge it can hide at. The first display is the one with the menu bar, as AppKit lists them.
    static func dock(_ frame: CGRect, displays: [DisplayArea]) -> MiniWindowDock? {
        let top = Self.top(of: displays)
        guard let dock = miniWindowDock(window: WindowRect(frame, top: top), screens: screens(displays, top: top))
        else { return nil }
        let edge: MiniWindowDock.Edge
        switch dock.edge {
        case .left: edge = .left
        case .right: edge = .right
        case .top: edge = .top
        }
        return MiniWindowDock(edge: edge, shown: dock.shown.rect(top: top), hidden: dock.hidden.rect(top: top),
                              tab: dock.tab.rect(top: top))
    }

    /// Where a window of `size` opens the first time: the top corner at the end of `display`.
    static func firstPlace(_ size: CGSize, on display: DisplayArea) -> CGRect {
        let top = Self.top(of: [display])
        return miniWindowFirstPlace(width: Float(size.width), height: Float(size.height),
                                    screen: screens([display], top: top)[0]).rect(top: top)
    }

    /// The window at `frame` with a new size: the sides nearest to the screen's stay where they are.
    static func resized(_ frame: CGRect, to size: CGSize, displays: [DisplayArea]) -> CGRect {
        let top = Self.top(of: displays)
        return miniWindowResized(window: WindowRect(frame, top: top), width: Float(size.width),
                                 height: Float(size.height), screens: screens(displays, top: top)).rect(top: top)
    }

    /// The line y is turned over from: any would do, as long as it is the same both ways.
    private static func top(of displays: [DisplayArea]) -> CGFloat { displays.first?.frame.maxY ?? 0 }

    private static func screens(_ displays: [DisplayArea], top: CGFloat) -> [WindowScreen] {
        displays.map {
            WindowScreen(bounds: WindowRect($0.frame, top: top), work: WindowRect($0.visibleFrame, top: top))
        }
    }
}

private extension WindowRect {
    init(_ rect: CGRect, top: CGFloat) {
        self.init(x: Float(rect.minX), y: Float(top - rect.maxY), width: Float(rect.width), height: Float(rect.height))
    }

    func rect(top: CGFloat) -> CGRect {
        CGRect(x: CGFloat(x), y: top - CGFloat(y) - CGFloat(height), width: CGFloat(width), height: CGFloat(height))
    }
}

extension MiniWindowSpec {
    init(_ w: MiniWindow) {
        let lines: Lines
        switch w.lines {
        case .one: lines = .one
        case .two: lines = .two
        case .three: lines = .three
        }
        let closeAt: ClosePlace
        switch w.closeAt {
        case .corner: closeAt = .corner
        case .end: closeAt = .end
        case .top: closeAt = .top
        }
        self.init(
            layout: MiniPlayerLayoutOption(w.layout), shape: MiniPlayerShapeOption(w.shape), width: CGFloat(w.width),
            height: CGFloat(w.height),
            limits: Limits(minWidth: CGFloat(w.limits.minWidth), minHeight: CGFloat(w.limits.minHeight),
                           maxWidth: CGFloat(w.limits.maxWidth), maxHeight: CGFloat(w.limits.maxHeight),
                           square: w.limits.square),
            corner: CGFloat(w.corner), padding: CGFloat(w.padding), endPadding: CGFloat(w.endPadding),
            inset: CGFloat(w.inset), cover: CGFloat(w.cover), coverCorner: CGFloat(w.coverCorner), gap: CGFloat(w.gap),
            lines: lines, lyrics: w.lyrics, lyricsLine: w.lyricsLine, title: CGFloat(w.title),
            second: CGFloat(w.second), lyric: CGFloat(w.lyric), play: CGFloat(w.play), skip: CGFloat(w.skip),
            glyph: CGFloat(w.glyph), close: CGFloat(w.close), closeAt: closeAt,
            progress: w.progress == .ring ? .ring : .line, progressWidth: CGFloat(w.progressWidth),
            progressInset: CGFloat(w.progressInset), hideAtEdge: w.hideAtEdge, cornerScale: CGFloat(w.cornerScale),
            textScale: CGFloat(w.textScale)
        )
    }

    fileprivate var ffi: MiniWindow {
        let ffiLines: MiniWindowLines
        switch lines {
        case .one: ffiLines = .one
        case .two: ffiLines = .two
        case .three: ffiLines = .three
        }
        let ffiClose: MiniWindowClose
        switch closeAt {
        case .corner: ffiClose = .corner
        case .end: ffiClose = .end
        case .top: ffiClose = .top
        }
        return MiniWindow(
            layout: layout.ffi, shape: shape.ffi, width: Float(width), height: Float(height),
            limits: MiniWindowLimits(minWidth: Float(limits.minWidth), minHeight: Float(limits.minHeight),
                                     maxWidth: Float(limits.maxWidth), maxHeight: Float(limits.maxHeight),
                                     square: limits.square),
            corner: Float(corner), padding: Float(padding), endPadding: Float(endPadding), inset: Float(inset),
            cover: Float(cover), coverCorner: Float(coverCorner), gap: Float(gap), lines: ffiLines, lyrics: lyrics,
            lyricsLine: lyricsLine, title: Float(title), second: Float(second), lyric: Float(lyric), play: Float(play),
            skip: Float(skip), glyph: Float(glyph), close: Float(close), closeAt: ffiClose,
            progress: progress == .ring ? .ring : .line, progressWidth: Float(progressWidth),
            progressInset: Float(progressInset), hideAtEdge: hideAtEdge, cornerScale: Float(cornerScale),
            textScale: Float(textScale)
        )
    }
}
