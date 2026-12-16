// Now Playing's names, buttons and record (ADR-0038). The names under the title: the artist line in
// pieces and the album, each name with a page a link (the page the core names: the library's, or
// the song's source's), underlined while the pointer is over the line; choosing one closes Now
// Playing and opens the page. Show Translations (while the lyrics have a translation; View › Show
// Translations, ⌥⌘T) and Vinyl (the Pro sheet without Pro) sit in the top bar as round Veil
// buttons. The vinyl record takes the artwork's place: a #141416 disc with hairline grooves, the
// cover as its round label with a spindle hole, turning once every 10 s while music plays; paused
// it stays where it is, and under Reduce Motion it does not turn. It is drawn once, flattened, and
// only rotated per frame (no layout).

import SwiftUI

/// The names under the title, each with a page a link. The type role comes from the caller.
struct NowPlayingNamesText: View {
    var item: PlayingItem
    var lineLimit: Int

    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @State private var hovering = false

    private static let scheme = "jellyfesh-names"

    var body: some View {
        Text(attributed)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .tint(palette[Tokens.Ink.ink70])
            .lineLimit(lineLimit)
            .onHover { hovering = $0 }
            .environment(\.openURL, OpenURLAction { url in
                open(url)
                return .handled
            })
    }

    /// The pieces and the album, " · " between, links on the names with a page.
    private var attributed: AttributedString {
        var out = AttributedString()
        let artists = item.artists.isEmpty
            ? [ArtistLink(text: item.artist?.nilIfEmpty ?? String(localized: "Unknown Artist"), page: nil)]
            : item.artists
        for (index, piece) in artists.enumerated() {
            out += run(piece.text, link: piece.page == nil ? nil : "artist/\(index)")
        }
        if let album = item.album?.nilIfEmpty {
            out += AttributedString(" · ")
            out += run(album, link: item.albumPage == nil ? nil : "album")
        }
        return out
    }

    private func run(_ text: String, link: String?) -> AttributedString {
        var run = AttributedString(text)
        if let link, let url = URL(string: "\(Self.scheme):\(link)") {
            run.link = url
            // SwiftUI's line style, not AppKit's NSUnderlineStyle (both scopes name it).
            run.underlineStyle = hovering ? Text.LineStyle.single : nil
        }
        return run
    }

    private func open(_ url: URL) {
        guard url.scheme == Self.scheme else { return }
        let key = url.absoluteString.dropFirst(Self.scheme.count + 1)
        let target: (ItemReference, String)?
        if key == "album" {
            target = item.albumPage.map { ($0, item.album ?? "") }
        } else if key.hasPrefix("artist/"), let index = Int(key.dropFirst("artist/".count)),
                  item.artists.indices.contains(index), let page = item.artists[index].page {
            target = (page, item.artists[index].text)
        } else {
            target = nil
        }
        guard let (page, title) = target, let route = NowPlayingLinks.route(for: page, title: title) else { return }
        router.showNowPlaying(false, reduceMotion: true)
        router.open(route)
    }
}

/// Show Translations and Vinyl, round Veil buttons at the top right of the stage.
struct NowPlayingToolButtons: View {
    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics
    @Environment(SettingsStore.self) private var settings
    @Environment(ProStore.self) private var pro
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            if !playback.isRemote, NowPlayingLinks.hasTranslation(lyrics.document(for: playback.nowPlaying?.uid)) {
                ToolButton(symbol: "character.bubble", label: "Show Translations",
                           on: settings.current.showTranslation) {
                    settings.setShowTranslation(!settings.current.showTranslation)
                }
            }
            ToolButton(symbol: "record.circle", label: "Vinyl", on: look.vinyl) {
                guard pro.require() else { return }
                let on = look.vinyl
                settings.update { $0.vinyl = !on }
            }
        }
    }

    private struct ToolButton: View {
        var symbol: String
        var label: LocalizedStringKey
        var on: Bool
        var action: () -> Void

        @Environment(\.palette) private var palette

        var body: some View {
            Button(action: action) {
                Image(systemName: symbol)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(on ? palette[Tokens.Accent.accentText] : palette[Tokens.Ink.ink90])
                    .frame(width: 40, height: 40)
                    .background(Circle().fill(on ? palette[Tokens.Accent.accentSoft] : .clear))
                    .glass(.veil, in: Circle())
                    .elevation(Tokens.Elevation.shadow1)
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(label))
            .accessibilityAddTraits(on ? .isSelected : [])
            .accessibilityValue(on ? Text("On") : Text("Off"))
            .help(Text(label))
        }
    }
}

/// The vinyl record in place of the artwork, turning while music plays.
struct VinylRecordView: View {
    var source: ArtworkSource?
    var size: CGFloat
    var playing: Bool

    @Environment(\.effects) private var effects
    @State private var spin = VinylSpin()

    var body: some View {
        let turning = VinylMotion.turns(vinyl: true, playing: playing, reduceMotion: !effects.animates)
        TimelineView(.animation(minimumInterval: nil, paused: !turning || !effects.windowVisible)) { context in
            VinylDisc(source: source, size: size)
                .equatable()
                .rotationEffect(.degrees(spin.angle(at: context.date)))
        }
        .frame(width: size, height: size)
        .elevation(Tokens.Elevation.shadow3)
        .onChange(of: turning, initial: true) { _, now in
            spin.setTurning(now, at: Date())
        }
    }
}

/// The record itself, drawn once and flattened: the disc, its grooves, the cover as its label and
/// the spindle hole.
private struct VinylDisc: View, Equatable {
    var source: ArtworkSource?
    var size: CGFloat

    var body: some View {
        let disc = Color(rgba: VinylMotion.disc)
        let label = size * VinylMotion.label
        ZStack {
            Canvas { context, canvas in
                let side = min(canvas.width, canvas.height)
                let rect = CGRect(x: (canvas.width - side) / 2, y: (canvas.height - side) / 2, width: side, height: side)
                context.fill(Path(ellipseIn: rect), with: .color(disc))
                let center = CGPoint(x: rect.midX, y: rect.midY)
                var grooves = Path()
                for r in VinylMotion.grooveRadii(diameter: side) {
                    grooves.addEllipse(in: CGRect(x: center.x - r, y: center.y - r, width: 2 * r, height: 2 * r))
                }
                context.stroke(grooves, with: .color(.white.opacity(VinylMotion.grooveAlpha)), lineWidth: 1)
            }
            ArtworkView(source: source, size: label, cornerRadius: label / 2)
                .clipShape(Circle())
            Circle()
                .fill(disc)
                .frame(width: size * VinylMotion.hole, height: size * VinylMotion.hole)
        }
        .frame(width: size, height: size)
        .drawingGroup()
        .accessibilityHidden(true)
    }
}
