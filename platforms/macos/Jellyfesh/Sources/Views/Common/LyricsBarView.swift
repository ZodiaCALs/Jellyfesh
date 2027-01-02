// The lyrics bar (ADR-0022 §6, docs/ui.md "Lyrics, word by word"): with Show Lyrics Bar on and
// timed lyrics, the player bar shows the line being sung under the title, filling word by word in
// the highlight colour (and its translation when Show Translations is on); Desktop Lyrics shows
// the same line and the next one. What shows when, in the pauses too, comes from the core
// (`LyricsTimeline.place` and `bar`, ports replayed against tests/contract/lyrics-cursor.json and
// lyrics-bar.json). The view wakes when a line or word changes and draws every frame only while a
// word is being sung.

import SwiftUI

/// The lines under the title in the player bar: the lyric line being sung (and its translation)
/// while the lyrics bar shows, else the artist.
struct PlayerBarLines: View {
    var item: PlayingItem
    /// The artist and the album open their pages, except while the sung line replaces them.
    var links = false

    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics
    @Environment(SettingsStore.self) private var settings
    @Environment(\.effects) private var effects
    @Environment(\.palette) private var palette

    var body: some View {
        let uid = playback.nowPlaying?.uid
        if settings.current.showLyricsBar, !item.isRemote, let document = lyrics.document(for: uid),
           let timeline = lyrics.timeline(for: uid) {
            TimelineView(LyricsSchedule(timeline, of: playback, settings: settings.current, effects: effects)) { _ in
                let ms = lyricMilliseconds(playback.positionUs())
                if let index = timeline.place(atMs: ms).line, index < document.lines.count {
                    let line = document.lines[index]
                    VStack(alignment: .leading, spacing: 1) {
                        Text(item.title)
                            .lookFont(size: 14, weight: .semibold)
                            .foregroundStyle(palette[Tokens.Ink.ink90])
                            .lineLimit(1)
                        LyricsBarLine(line: line, index: index, timeline: timeline, tMs: ms, fontSize: 13,
                                      weight: .semibold)
                        if settings.current.showTranslation,
                           let translation = LyricsBarText.translation(in: document, line: line) {
                            Text(translation)
                                .lookFont(size: 11)
                                .foregroundStyle(palette[Tokens.Ink.ink70])
                                .lineLimit(1)
                        }
                    }
                } else {
                    // Before the first line.
                    NowPlayingLines(item: item, links: links)
                }
            }
        } else {
            NowPlayingLines(item: item, links: links)
        }
    }
}

/// The line being sung under the cover in the look's Artwork layout, filling word by word; nothing
/// without timed lyrics or while another device plays.
struct NowPlayingSungLine: View {
    var fontSize: CGFloat

    @Environment(PlaybackStore.self) private var playback
    @Environment(LyricsStore.self) private var lyrics
    @Environment(SettingsStore.self) private var settings
    @Environment(\.effects) private var effects
    @Environment(\.look) private var look

    var body: some View {
        let uid = playback.nowPlaying?.uid
        if !playback.isRemote, let document = lyrics.document(for: uid), let timeline = lyrics.timeline(for: uid) {
            TimelineView(LyricsSchedule(timeline, of: playback, settings: settings.current, effects: effects)) { _ in
                let ms = lyricMilliseconds(playback.positionUs())
                if let index = timeline.place(atMs: ms).line, index < document.lines.count {
                    LyricsBarLine(line: document.lines[index], index: index, timeline: timeline, tMs: ms,
                                  fontSize: fontSize, weight: look.lyricsWeight,
                                  centred: true)
                }
            }
        }
    }
}

/// One lyric line in one row, its words filling from the start edge as they are sung (the
/// highlight colour over the unsung ink). A line without word timing, a right-to-left line, and
/// any line while less movement is asked for show whole in the sung colour. Until the next line begins the line
/// stays, dimmed in a long pause; an instrumental the lyrics mark shows as dots. The line takes the
/// row's width, never more: one too long for it fades out at the row's edge and is cut there
/// (docs/ui.md, "The player bar and the mini player": nothing in the bar overlaps); a centred one
/// that fits stays centred.
struct LyricsBarLine: View {
    var line: LyricsLine
    /// Its place in the document.
    var index: Int
    var timeline: LyricsTimeline
    /// When it is drawn; while a word is sung each frame reads its own time.
    var tMs: UInt32
    var fontSize: CGFloat
    var weight: Font.Weight
    var centred = false

    @Environment(PlaybackStore.self) private var playback
    @Environment(SettingsStore.self) private var settings
    @Environment(\.effects) private var effects
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    var body: some View {
        let dots = timeline.kind(of: index) == .dots
        let current = timeline.place(atMs: tMs).current
        fitted(LyricLineText(pieces: dots ? LyricPiece.dots : LyricPiece.pieces(of: line),
                             inks: LyricInks(ink: current ? look.sungInk(palette) : palette[Tokens.Ink.ink30],
                                             unsung: palette.ink(Tokens.Lyrics.inkUnsung)),
                             words: words, current: current, size: look.size(fontSize),
                             // Gradual Change here is the word's edge alone.
                             edge: settings.current.lyricsGradual ? fontSize * CGFloat(Tokens.Lyrics.sweepEdge) : 0)
            .accessibilityLabel(dots ? Text("Instrumental") : Text(verbatim: line.text)))
            .font(look.lyricsFont(size: fontSize, weight: weight))
    }

    private var words: LyricWords? {
        LyricWords(line: line, index: index, timeline: timeline,
                   style: WordStyle(settings.current, movement: effects.movement), atMs: tMs,
                   goesOn: playback.isPlaying && !playback.buffering && effects.windowVisible)
    }

    /// Centred while the line fits, else from its start edge with the end fading.
    @ViewBuilder private func fitted<Content: View>(_ content: Content) -> some View {
        if centred {
            ViewThatFits(in: .horizontal) {
                content.frame(maxWidth: .infinity)
                faded(content)
            }
        } else {
            faded(content)
        }
    }

    /// The line at the row's width with its end fading at the row's edge. Both bounds matter: a
    /// frame with only a maximum never gets narrower than the line it holds, so a long line would
    /// keep its whole width and run over whatever is beside the row; with a minimum of 0 the frame
    /// takes the width it is given, and the mask, which is that wide, cuts the rest.
    private func faded<Content: View>(_ content: Content) -> some View {
        let rtl = line.direction == .rightToLeft
        return content
            .frame(minWidth: 0, maxWidth: .infinity, alignment: rtl ? .trailing : .leading)
            .mask { LyricsBarFade(fromTrailing: rtl) }
    }
}

/// The end of a line that does not fit fades instead of being cut: the trailing edge, or the
/// leading one for a right-to-left line.
private struct LyricsBarFade: View {
    var fromTrailing: Bool

    var body: some View {
        LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: 0.9),
                               .init(color: .clear, location: 1)],
                       startPoint: fromTrailing ? .trailing : .leading,
                       endPoint: fromTrailing ? .leading : .trailing)
    }
}

extension LyricsSchedule {
    /// For a view that draws the lyrics as they are sung, in the words' style the person chose.
    @MainActor
    init(_ timeline: LyricsTimeline, of playback: PlaybackStore, settings: AppSettings, effects: Effects) {
        self.init(timeline: timeline, start: playback.scheduleStart(), active: effects.windowVisible,
                  rises: WordStyle(settings, movement: effects.movement).rises)
    }
}

/// What the lyrics bar draws, as rules apart from the views.
enum LyricsBarText {
    /// A word as drawn: its text and the space after it, unless it joins the next.
    static func wordText(_ word: LyricsWord) -> String {
        let text = word.text.trimmingCharacters(in: .whitespaces)
        return word.joinsNext ? text : text + " "
    }

    /// The line's translation, when the lyrics carry one (the one Now Playing shows).
    static func translation(in document: LyricsDocument, line: LyricsLine) -> String? {
        LyricsLayout.auxLines(in: document, for: line, translation: true, romanization: false).first?.text
    }
}
