// Now Playing's names and buttons (ADR-0038): where each name under the title leads (the page the
// core names: the library's, or the song's source's when its plugin gave the ids), when Show
// Translations shows, and where the vinyl record is as it turns. Pure, for tests; the views draw.

import Foundation

enum NowPlayingNames {
    /// The page `page` (from `artists` or `albumPage`) opens, titled `title` until it has its own.
    static func route(for page: ItemReference, title: String) -> Route? {
        switch page {
        case .artist(let id):
            return .artist(ArtistSummary(id: id, name: title, trackCount: 0))
        case .album(let id):
            return .album(AlbumSummary(id: id, title: title, albumArtist: nil, year: nil, trackCount: 0,
                                       artworkHash: nil))
        case .source(let plugin, let kind, let id) where kind == .artist:
            let artist = SourcePage.artist(plugin: plugin, id: id, name: title)
            return .browse(plugin: plugin, node: id, title: artist.title, item: artist)
        case .source(let plugin, let kind, let id) where kind == .album:
            let album = SourcePage.album(plugin: plugin, id: id, title: title, artist: nil)
            return .browse(plugin: plugin, node: id, title: album.title, item: album)
        case .track, .file, .source:
            return nil
        }
    }

    /// Show Translations shows while the lyrics have a translation track with a line (ADR-0038 §2).
    static func hasTranslation(_ document: LyricsDocument?) -> Bool {
        document?.tracks.contains { $0.kind == .translation && !$0.lines.isEmpty } ?? false
    }
}

/// The vinyl record's motion (ADR-0038 §4): one turn every `vinyl.turn` (10 s) while music plays;
/// paused or stopped it stays where it is and goes on from there; under Reduce Motion it does not
/// turn. The view turns it with Core Animation, paused through its layer's speed, so the app does
/// no work per frame; these are its numbers and its rule.
enum VinylMotion {
    /// `vinyl.turn`, `vinyl.label`, `vinyl.hole`, `vinyl.groove-step`, `vinyl.groove-alpha`.
    static let turnMs = 10_000
    static let label: CGFloat = 0.42
    static let hole: CGFloat = 0.03
    static let grooveStep: CGFloat = 0.012
    static let grooveAlpha: CGFloat = 0.07
    /// The disc, #141416 in both appearances (0xRRGGBBAA).
    static let disc: UInt32 = 0x1414_16FF

    /// The record turns: the look shows it, music plays, and motion is allowed.
    static func turns(vinyl: Bool, playing: Bool, reduceMotion: Bool) -> Bool {
        vinyl && playing && !reduceMotion
    }

    /// The grooves' radii as shares of the diameter: from just outside the label to just inside the rim.
    static func grooveRadii() -> [CGFloat] {
        var radii: [CGFloat] = []
        var r = label / 2 + 0.02
        while r <= 0.48 + 1e-6 {
            radii.append(r)
            r += grooveStep
        }
        return radii
    }
}

/// Where the vinyl record is: the angle it stopped at, and since when it turns.
struct VinylSpin: Equatable {
    /// The angle when it last stopped (or started), in degrees, 0–360.
    var baseDegrees: Double = 0
    /// When it started turning; nil while still.
    var since: Date?

    /// The angle at `date`, in degrees from 0 up to 360; a clock that goes back never turns it back.
    func angle(at date: Date) -> Double {
        let turned = since.map { max(0, date.timeIntervalSince($0)) * 360_000 / Double(VinylMotion.turnMs) } ?? 0
        let degrees = (baseDegrees + turned).truncatingRemainder(dividingBy: 360)
        return degrees < 0 ? degrees + 360 : degrees
    }

    /// Starts or stops it at `date`: stopping keeps the angle it reached, starting goes on from it.
    mutating func setTurning(_ turning: Bool, at date: Date) {
        if turning, since == nil {
            since = date
        } else if !turning, since != nil {
            baseDegrees = angle(at: date)
            since = nil
        }
    }
}
