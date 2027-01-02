// Pictures of the lyrics' own look (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"): the menu over Now
// Playing in every place it has, its list of fonts, the lyrics in what was chosen there, and the same rows in Settings.
// And its films, on FilmTests' slowed clock: a word that rises, a long note, the step to the next line, in Latin, Chinese,
// Japanese and Korean, and at both ends of Lyrics Size.

import SwiftUI
@testable import Jellyfesh

extension ScreenshotScene {
    /// What a person with Jellyfesh Pro chose: the settings, and the look the core makes of them.
    private struct Chosen {
        var scale: Float = 1
        var font: String?
        var typeface = LookTypeface.system
        var family: String?
        var weight = LookLyricsWeight.bold
        var colour = LookHighlight.artwork
    }

    private static func sings(_ name: String, _ lyrics: TimedLyrics = SampleLibrary.sungLyrics, atMs: Int64 = 6_930,
                               menu: LyricsLookPage? = nil, size: CGSize = CGSize(width: 1180, height: 760), dark: Bool = false,
                               scrolled: CGFloat = 0, own: Bool = false, looksAt: CGPoint? = nil, locale: String = "en",
                               chosen: Chosen? = nil,
                               settings: @escaping (inout AppSettings) -> Void = { _ in },
                               look: @escaping (inout LookState) -> Void = { _ in }) -> ScreenshotScene {
        ScreenshotScene(name: name, size: size, dark: dark, scrolled: scrolled, inOwnWindow: own, looksAt: looksAt) { model, sample, props in
            props.locale = Locale(identifier: locale)
            if chosen != nil {
                var pro = ProState.inactive
                pro.active = true
                pro.origin = .preview
                model.handle([.pro(pro)])
            }
            model.handle([sample.settings {
                $0.showTranslation = true
                if let chosen {
                    $0.lyricsScale = chosen.scale
                    $0.lyricsFont = chosen.font
                    $0.lyricsWeight = chosen.weight
                    $0.lyricsColour = chosen.colour
                }
                settings(&$0)
            }, sample.look {
                if let chosen {
                    $0.lyricsTypeface = chosen.typeface
                    $0.lyricsFontFamily = chosen.family
                    $0.lyricsWeight = chosen.weight
                    $0.lyricsHighlight = chosen.colour
                }
                look(&$0)
            }])
            model.handle(sample.playing(lyrics, atMs: atMs))
            model.router.showNowPlaying(true, panel: .lyrics)
            model.router.lyricsLook = menu
        }
    }

    private static let round = Chosen(scale: 1.25, font: "rounded", typeface: .rounded, weight: .heavy,
                                      colour: .custom(rgb: 0xFF9F0A))
    private static let charter = Chosen(font: "Charter", family: "Charter", weight: .semibold, colour: .custom(rgb: 0xFF66CC))

    static let lyricsLook: [ScreenshotScene] = [
        sings("lyrics-menu-light", menu: .rows, own: true),
        // At Library's word, which pictures from macOS 15 lack now and then.
        sings("lyrics-menu-dark", menu: .rows, dark: true, own: true, looksAt: CGPoint(x: 84, y: 67), chosen: round),
        // Its lower rows, with Reset to Defaults.
        sings("lyrics-menu-2-light", menu: .rows, scrolled: 400, chosen: charter),
        sings("lyrics-menu-2-dark", menu: .rows, dark: true, scrolled: 400),
        // Lyrics with times for lines only.
        sings("lyrics-menu-lines-only-light", SampleLibrary.timedByLine, atMs: 9_400, menu: .rows, scrolled: 180),
        sings("lyrics-menu-fonts-light", menu: .fonts, own: true, chosen: charter),
        sings("lyrics-menu-fonts-dark", menu: .fonts, dark: true),
        // In the smallest window it stands on the dock, and over the Lyrics layout at its button.
        sings("lyrics-menu-narrow-light", menu: .rows, size: CGSize(width: 600, height: 760)),
        sings("lyrics-menu-narrow-dark", menu: .rows, size: CGSize(width: 600, height: 600), dark: true),
        sings("lyrics-menu-wide-light", menu: .rows, size: CGSize(width: 1440, height: 760),
              look: { $0.customized = true; $0.nowPlaying = .lyrics }),
        sings("lyrics-menu-artwork-dark", menu: .rows, dark: true, look: { $0.customized = true; $0.nowPlaying = .artwork }),
        sings("lyrics-menu-large-type-light", menu: .rows, look: {
            $0.customized = true
            $0.textScale = 1.3
        }),
        sings("lyrics-menu-japanese-light", SampleLibrary.sungInJapanese, atMs: 7_100, menu: .rows, locale: "ja"),
        sings("lyrics-menu-chinese-dark", SampleLibrary.sungInChinese, atMs: 5_900, menu: .rows, dark: true,
              locale: "zh-Hans"),
        // The lyrics in what was chosen.
        sings("lyrics-60-light", chosen: Chosen(scale: 0.6)),
        sings("lyrics-200-dark", dark: true, chosen: Chosen(scale: 2)),
        sings("lyrics-own-font-light", chosen: charter),
        sings("lyrics-korean-dark", SampleLibrary.sungInKorean, atMs: 5_900, dark: true, chosen: round),
        sings("lyrics-whole-lines-light", settings: { $0.wordByWord = false }),
    ]
}

extension Film {
    /// The line being sung on Now Playing, in the films' window.
    private static let line = CGRect(x: 350, y: 130, width: 640, height: 320)

    private static func sung(_ name: String, _ lyrics: TimedLyrics, from ms: Int64, level: AnimationsOption = .lively,
                             dark: Bool = false, every: Double, frames: Int = 12, columns: Int = 3,
                             settings: @escaping (inout AppSettings) -> Void = { _ in }) -> Film {
        Film(name: "\(name)-\(level.rawValue)", level: level, dark: dark, crop: line, every: every, frames: frames,
             columns: columns, setUp: { stage in
                 stage.settings = settings
                 stage.sings(lyrics, at: ms, goesOn: false)
                 stage.model.router.showNowPlaying(true, panel: .lyrics)
             }, action: { $0.sings(lyrics, at: ms, goesOn: true) })
    }

    /// The lyrics as they are sung, and their menu as it opens.
    static let lyrics: [Film] = bothLevels + others
        + both("lyrics-menu-opens", setUp: { $0.model.router.showNowPlaying(true, panel: .lyrics) }) {
            $0.model.router.lyricsLook = .rows
        }

    private static let bothLevels: [Film] = [AnimationsOption.lively, .calm].flatMap { level -> [Film] in
        // "remembers" begins at 6 s.
        let word = sung("lyrics-word", SampleLibrary.sungLyrics, from: 6_020, level: level, every: 50)
        // From the end of the longest line to the next, each with its translation.
        let next = sung("lyrics-next-line", SampleLibrary.sungLyrics, from: 9_960, level: level, dark: true, every: 60) {
            $0.showTranslation = true
        }
        return [word, next]
    }

    private static let others: [Film] = [
        sung("lyrics-long-note", SampleLibrary.longNote, from: 3_900, every: 220),
        sung("lyrics-long-note-japanese", SampleLibrary.longNoteInJapanese, from: 3_900, dark: true, every: 220),
        sung("lyrics-chinese", SampleLibrary.sungInChinese, from: 4_850, every: 60) { $0.showTranslation = true },
        sung("lyrics-japanese", SampleLibrary.sungInJapanese, from: 9_300, dark: true, every: 60) { $0.showRomanization = true },
        sung("lyrics-korean", SampleLibrary.sungInKorean, from: 4_850, every: 60),
        sung("lyrics-60", SampleLibrary.sungLyrics, from: 9_960, every: 60) { $0.lyricsScale = 0.6 },
        sung("lyrics-200", SampleLibrary.sungLyrics, from: 9_960, dark: true, every: 60) { $0.lyricsScale = 2 },
    ]
}

extension SampleLibrary {
    /// The sample's own lyrics, whose lines have times and whose words have none.
    static let timedByLine: TimedLyrics = {
        let starts = lyrics.indices.map { UInt32($0) * 3_200 + 400 }
        return TimedLyrics(lyrics.enumerated().map { index, text in
            Fixture.line(text, starts[index], index + 1 < starts.count ? starts[index + 1] : nil, id: UInt32(index))
        }, endMs: 180_000)
    }()

    /// Words, each with the time it begins at, until the line ends.
    private static func sung(_ words: [(String, UInt32)], to end: UInt32, joined: Bool = false, id: UInt32) -> LyricsLine {
        let timed = words.enumerated().map { index, word in
            LyricsWord(startMs: word.1, endMs: index + 1 < words.count ? words[index + 1].1 : end, text: word.0,
                       joinsNext: joined && index + 1 < words.count)
        }
        return Fixture.line(words.map(\.0).joined(separator: joined ? "" : " "), words.first?.1, end, words: timed, id: id)
    }

    /// A last word that is held for more than two seconds.
    static let longNote: TimedLyrics = {
        var song = TimedLyrics([
            sung([("Gulls", 1_000), ("write", 1_300), ("circles", 1_600)], to: 2_800, id: 0),
            sung([("Hold", 3_000), ("the", 3_300), ("evening", 3_500), ("longer", 4_000)], to: 6_400, id: 1),
            sung([("Slow", 7_000), ("tide,", 7_400), ("carry", 7_800), ("me", 8_200)], to: 9_000, id: 2),
        ], endMs: 180_000)
        song.timeline = song.timeline.withLongNotes
        return song
    }()

    static let longNoteInJapanese: TimedLyrics = {
        var song = TimedLyrics([
            sung([("港", 1_000), ("に", 1_300), ("朝", 1_600), ("が", 1_900), ("くる", 2_200)], to: 2_800, joined: true, id: 0),
            sung([("海", 3_000), ("の", 3_300), ("灯", 3_600), ("ゆらり", 4_000)], to: 6_400, joined: true, id: 1),
            sung([("塩", 7_000), ("の", 7_400), ("道", 7_800), ("を", 8_200)], to: 9_000, joined: true, id: 2),
        ], language: "ja", endMs: 180_000)
        song.timeline = song.timeline.withLongNotes
        return song
    }()

    /// Chinese lyrics sung a character at a time, with what they mean.
    static let sungInChinese: TimedLyrics = {
        let words: [(String, String, UInt32, UInt32)] = [
            ("清晨把港湾折进光里", "Morning folds the harbour into light", 1_000, 4_600),
            ("码头上的每根绳索和桅杆都记得夜晚说过的话", "Every rope and mast remembers what the night had to say", 5_000, 9_000),
            ("缓缓的潮水载我走", "Slow tide, carry me", 9_400, 12_000),
            ("灯笼漂向水的尽头", "Lanterns drift where the water ends", 12_400, 15_000),
        ]
        return inCharacters(words, language: "zh-Hans", track: .translation, in: "en")
    }()

    /// Korean lyrics sung a syllable at a time, its words apart.
    static let sungInKorean: TimedLyrics = {
        let lines: [(String, UInt32, UInt32)] = [
            ("항구에 아침이 내려와", 1_000, 4_600),
            ("고요한 파도가 먼 배의 불빛을 천천히 실어 오네", 5_000, 9_000),
            ("바다의 등불이 흔들려", 9_400, 12_000),
            ("소금의 길을 걸어가", 12_400, 15_000),
        ]
        return TimedLyrics(lines.enumerated().map { index, line in
            let text = line.0
            let syllables = text.filter { $0 != " " }.count
            let each = (line.2 - line.1) / UInt32(max(syllables, 1))
            var words: [LyricsWord] = []
            for word in text.split(separator: " ") {
                for (place, syllable) in word.enumerated() {
                    let start = line.1 + UInt32(words.count) * each
                    words.append(LyricsWord(startMs: start, endMs: start + each, text: String(syllable),
                                            joinsNext: place + 1 < word.count))
                }
            }
            return Fixture.line(text, line.1, line.2, words: words, id: UInt32(index))
        }, language: "ko", endMs: 180_000)
    }()

    private static func inCharacters(_ lines: [(String, String, UInt32, UInt32)], language: String, track: LyricsAuxKind,
                                     in other: String) -> TimedLyrics {
        let sungLines = lines.enumerated().map { index, line in
            let each = (line.3 - line.2) / UInt32(max(line.0.count, 1))
            return sung(line.0.enumerated().map { (String($0.element), line.2 + UInt32($0.offset) * each) }, to: line.3,
                        joined: true, id: UInt32(index))
        }
        let track = LyricsAuxTrack(kind: track, language: other,
                                   lines: Dictionary(uniqueKeysWithValues: lines.enumerated().map { (UInt32($0.offset), $0.element.1) }))
        return TimedLyrics(sungLines, language: language, tracks: [track], endMs: 180_000)
    }
}
