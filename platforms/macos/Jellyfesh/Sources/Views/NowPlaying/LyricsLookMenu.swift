// The lyrics' menu (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"): "Aa" in Now Playing's top bar opens
// it beside the lyrics, which show every change at once. It is a panel of the window and no popover: a popover would
// stand at its button, over the lyrics, and take the keyboard's Esc and Space from the window. Esc, a click outside it or
// the button again closes it, and so does all that takes the lyrics away. The arrows and Tab go from row to row, Left and
// Right change one, Return turns a switch over or opens the list of fonts, which takes the rows' place.

import AppKit
import SwiftUI

/// "Aa" beside Show Translations, while the lyrics show.
struct LyricsLookButton: View {
    @Environment(Router.self) private var router
    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics

    var body: some View {
        let offered = Self.isOffered(router, playback, lyrics)
        let open = router.lyricsLook != nil
        Group {
            if offered {
                Button {
                    router.lyricsLook = open ? nil : .rows
                } label: {
                    Image(systemName: "textformat")
                }
                .buttonStyle(ToggleButtonStyle(isOn: open, size: .bar, backing: .veil))
                .accessibilityLabel(Text("Lyrics Look"))
                .accessibilityAddTraits(open ? .isSelected : [])
                .help(Text("Lyrics Look"))
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { router.lyricsLookButton = $0 }
            }
        }
        // Another pane, a song without lyrics, or the same song on another device.
        .onChange(of: offered) { _, offered in
            if !offered { router.lyricsLook = nil }
        }
    }

    /// There are lyrics to look at: in their pane, or under the cover in the Artwork layout.
    static func isOffered(_ router: Router, _ playback: PlaybackStore, _ lyrics: LyricsStore) -> Bool {
        router.panel == .lyrics && !playback.isRemote && lyrics.hasLines
    }
}

/// Where the menu comes and goes, over the whole of Now Playing.
struct LyricsLookLayer: View {
    var place: LuminousGeometry.LookMenuPlace

    @Environment(Router.self) private var router
    @Environment(\.effects) private var effects

    var body: some View {
        let moves = effects.moves
        ZStack {
            if let page = router.lyricsLook {
                LyricsLookMenu(page: page, most: place.most)
                    .transition(Passing(grows: true, most: 1) { moves.popup(from: place.low ? .bottom : .topTrailing) })
            }
        }
        .animation(moves.holding, value: router.lyricsLook == nil)
        .frame(width: place.width, height: place.most, alignment: place.low ? .bottom : .top)
        .offset(x: place.x, y: place.low ? place.y - place.most : place.y)
    }
}

private struct LyricsLookMenu: View {
    /// Its own copy: it shows the same while it goes.
    var page: LyricsLookPage
    /// How high it may be; what has no room scrolls.
    var most: CGFloat

    @Environment(Router.self) private var router
    @Environment(SettingsStore.self) private var settings
    @Environment(LookStore.self) private var look
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @Environment(\.look) private var style
    /// The row the keyboard is at; none until a key is pressed.
    @State private var at: LyricsLookRow?
    /// As high as its rows, for the list of fonts in their place.
    @State private var height: CGFloat = 0
    @State private var installed: [String] = []
    @FocusState private var hasKeys: Bool

    private var editor: LyricsLookEditor {
        LyricsLookEditor(settings: settings, look: look, pro: pro, tries: false)
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: style.radius(Tokens.Radius.rXl), style: .continuous)
        Sections(shown: page, order: LyricsLookPage.allCases) { page in
            switch page {
            case .rows: rows
            case .fonts: fonts
            }
        }
        .clipShape(shape)
        .glass(.veil, in: shape)
        .elevation(Tokens.Elevation.shadow3)
        .background(OutsideClicks { router.clickedBesideLyricsLook(at: $0) })
        .background {
            // One view has the keyboard for all the rows. It stands beside them and not around them: the list of fonts has
            // a field of its own for the keyboard, which a view around it would take back.
            Color.clear
                .focusable(page == .rows)
                .focusEffectDisabled()
                .focused($hasKeys)
                .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .return, .space, .tab, Self.backTab], action: press)
                .accessibilityHidden(true)
        }
        .environment(\.buttonGround, .surface)
        .environment(\.compactRows, true)
        .onExitCommand { router.leaveLyricsLook() }
        .task(id: page) {
            if page == .rows { hasKeys = true }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Lyrics Look"))
        // VoiceOver stays in it until it is closed.
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { router.leaveLyricsLook() }
    }

    private var rows: some View {
        AsHighAsItIs(most: most) {
            title("Lyrics Look")
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.top, Tokens.Space.s3)
            ScrollViewReader { reader in
                ScrollView {
                    LyricsLookRows(place: .menu, at: at)
                        .padding(.horizontal, Tokens.Space.s4)
                        .padding(.top, Tokens.Space.s1)
                        .padding(.bottom, Tokens.Space.s3)
                }
                .clearScrollTrack()
                .scrollBounceBehavior(.basedOnSize)
                .onChange(of: at) { _, row in
                    if let row { reader.scrollTo(row) }
                }
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
    }

    /// What the menu, or its list of fonts, is called: as high as the button that stands beside the list's name.
    private func title(_ name: LocalizedStringKey) -> some View {
        Text(name)
            .lookFont(size: 15, weight: .semibold)
            .foregroundStyle(palette[Tokens.Ink.ink90])
            .lineLimit(1)
            .frame(maxWidth: .infinity, minHeight: CircleSize.small.side, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }

    private var fonts: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s1) {
                Button {
                    router.lyricsLook = .rows
                } label: {
                    Image(systemName: "chevron.left")
                }
                .buttonStyle(IconButtonStyle(.small))
                .accessibilityLabel(Text("Back"))
                .help(Text("Back"))
                title("Font")
            }
            // The button's circle reaches past its glyph, which stands over the names.
            .padding(.leading, -Tokens.Space.s1)
            // It stays open: the lyrics beside it show each font that is tried.
            FontList(presets: LyricsFontChoice.presets, installed: installed,
                     value: settings.current.lyricsFont ?? LyricsFontChoice.same) { chosen in
                editor.change { $0.lyricsFont = LyricsFontChoice.setting(chosen) }
            }
        }
        .padding(Tokens.Space.s3)
        .frame(height: max(height, min(most, 240)))
        .task { installed = await InstalledFonts.all() }
    }

    // MARK: The keyboard

    /// What ⇧Tab types.
    private static let backTab = KeyEquivalent("\u{19}")

    private func press(_ press: KeyPress) -> KeyPress.Result {
        guard page == .rows else { return .ignored }
        switch press.key {
        case .downArrow: return go(by: 1)
        case .upArrow: return go(by: -1)
        case .tab: return go(by: press.modifiers.contains(.shift) ? -1 : 1)
        case Self.backTab: return go(by: -1)
        case .leftArrow, .rightArrow:
            guard let at else { return .ignored }
            editor.step(at, by: press.key == .leftArrow ? -1 : 1)
            return .handled
        default:
            guard let at else { return .ignored }
            if at == .font { router.lyricsLook = .fonts } else if !editor.press(at) { return .ignored }
            return .handled
        }
    }

    /// To the next row, and from the last to the first, as in a menu.
    private func go(by step: Int) -> KeyPress.Result {
        let rows = LyricsLookRow.shown(settings.current)
        let index = at.flatMap(rows.firstIndex(of:)).map { $0 + step } ?? (step > 0 ? 0 : -1)
        at = rows[(index + rows.count) % rows.count]
        return .handled
    }
}

/// A title over a scroll view, together as high as what is in them, up to `most`: what has no room scrolls.
private struct AsHighAsItIs: Layout {
    var most: CGFloat

    /// How large each would be in this width. Without a height a scroll view asks for its content's, and for its bar's
    /// width beside what it is given.
    private func sizes(_ subviews: Subviews, width: CGFloat?) -> [CGSize] {
        subviews.map { $0.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = sizes(subviews, width: proposal.width)
        return CGSize(width: proposal.width ?? sizes.map(\.width).max() ?? 0, height: min(sizes.reduce(0) { $0 + $1.height }, most))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for (subview, size) in zip(subviews, sizes(subviews, width: bounds.width)) {
            let height = min(size.height, bounds.maxY - y)
            subview.place(at: CGPoint(x: bounds.minX, y: y), proposal: ProposedViewSize(width: bounds.width, height: height))
            y += height
        }
    }
}

/// Hears the clicks in its window that are not on it, before what was clicked does.
private struct OutsideClicks: NSViewRepresentable {
    /// A click at this place of the window, from its top left. True: it ends here.
    var onClick: (CGPoint) -> Bool

    func makeNSView(context: Context) -> Ear { Ear() }
    func updateNSView(_ ear: Ear, context: Context) { ear.onClick = onClick }
    static func dismantleNSView(_ ear: Ear, coordinator: ()) { ear.stop() }

    final class Ear: NSView {
        var onClick: ((CGPoint) -> Bool)?
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil { stop() } else { listen() }
        }

        /// It only listens: what is over it gets its clicks.
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        private func listen() {
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown]) { [weak self] event in
                // Monitors are called on the main thread.
                MainActor.assumeIsolated { self?.takes(event) == true } ? nil : event
            }
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }

        /// Not those in another window: the colour panel's, a menu's, a sheet's.
        private func takes(_ event: NSEvent) -> Bool {
            guard let window, event.window === window, let content = window.contentView,
                  !bounds.contains(convert(event.locationInWindow, from: nil)) else { return false }
            let place = content.convert(event.locationInWindow, from: nil)
            return onClick?(content.isFlipped ? place : CGPoint(x: place.x, y: content.bounds.height - place.y)) == true
        }
    }
}
