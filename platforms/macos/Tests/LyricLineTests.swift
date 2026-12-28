// The lyrics views drawn (docs/macos.md, "Lyrics"): a line keeps its breaks, its width and its height
// while it is sung, and only the part sung is lit (Views/Common/LyricLineText.swift).

import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class LyricLineDrawingTests: XCTestCase {
    private let store = PlaybackStore(client: FakeCoreClient(), tracker: CommandTracker())

    /// A line and how it is set: its words are sung one after another, half a second each from 1 s.
    private struct Setting {
        var words: [String]
        var joined = false
        var size: CGFloat = 40
        var weight: Font.Weight = .bold
        var width: CGFloat = 420
        var rows: HorizontalAlignment? = .leading

        var text: String { words.joined(separator: joined ? "" : " ") }
        var name: String { "\(text), \(size) pt in \(width)" }
    }

    /// The line at a time, drawn in these inks; nil: before it begins, all of it in one ink.
    private func line(_ setting: Setting, at ms: UInt32?, sung: Color, unsung: Color) -> some View {
        let words = Fixture.words(setting.words, from: 1_000, each: 500, joined: setting.joined)
        let song = TimedLyrics([Fixture.line(setting.text, 1_000, 60_000, words: words)])
        let line = song.document.lines[0]
        let places = LyricPlaces(lines: song.document.lines, timeline: song.timeline, endMs: nil)
        let sweep = ms.flatMap { LyricSweep(line: line, index: 0, places: places, atMs: $0, moving: false) }
        return LyricLineText(pieces: LyricPiece.pieces(of: line), ink: sung, unsung: unsung, sweep: sweep,
                             rows: setting.rows)
            .font(.system(size: setting.size, weight: setting.weight))
            .frame(width: setting.rows == nil ? nil : setting.width)
            .environment(store)
    }

    private struct Picture {
        var width: Int
        var height: Int
        /// Red, green, blue and alpha of each pixel, row after row from the top.
        var bytes: [UInt8]

        func value(_ x: Int, _ y: Int, _ channel: Int) -> Int { Int(bytes[(y * width + x) * 4 + channel]) }
    }

    private func picture(of view: some View) throws -> Picture {
        let image = try XCTUnwrap(ImageRenderer(content: view).cgImage)
        let (width, height) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                          bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        XCTAssertTrue(drawn)
        return Picture(width: width, height: height, bytes: bytes)
    }

    private static let settings: [Setting] = [
        Setting(words: ["Every", "rope", "and", "mast", "remembers", "night"]),
        Setting(words: ["Every", "rope", "and", "mast", "remembers", "night"], rows: .center),
        // Pairs that are set closer together, and letters that become one glyph.
        Setting(words: ["AV,", "To", "Wa", "“Ty”", "office", "waffle"], size: 28, weight: .heavy, width: 260),
        Setting(words: ["Donaudampfschifffahrtsgesellschaft", "fährt"], size: 34, weight: .semibold, width: 300),
        Setting(words: ["清", "晨", "把", "港", "湾", "折", "进", "光", "里"], joined: true, width: 250),
        Setting(words: ["海の", "灯が", "ゆれる", "静かな", "夜に"], joined: true, size: 36, width: 330),
        // One row at its own width: the player bar, the mini player and Desktop Lyrics.
        Setting(words: ["Every", "rope", "and", "mast"], size: 13, weight: .semibold, rows: nil),
    ]

    /// The line is drawn in one ink before it begins, in the middle of its words and once it is sung: its
    /// letters are in the same places each time. Only along the edge of the part sung, where the two
    /// copies meet, may a column of pixels a row differ.
    func testALineKeepsItsBreaksAndItsSizeWhileItIsSung() throws {
        for setting in Self.settings {
            let still = try picture(of: line(setting, at: nil, sung: .black, unsung: .black))
            XCTAssertGreaterThan(still.bytes.filter { $0 > 128 }.count, 50, "\(setting.name): nothing drawn")
            let end = 1_000 + UInt32(setting.words.count) * 500
            for ms in [1_000, 1_250, 1_500, 1_730, 2_000, end - 100, end + 500] {
                let sung = try picture(of: line(setting, at: ms, sung: .black, unsung: .black))
                XCTAssertEqual(sung.width, still.width, "\(setting.name) at \(ms)")
                XCTAssertEqual(sung.height, still.height, "\(setting.name) at \(ms)")
                guard sung.width == still.width, sung.height == still.height else { continue }
                var columns = Set<Int>()
                for y in 0..<still.height {
                    for x in 0..<still.width where abs(sung.value(x, y, 3) - still.value(x, y, 3)) > 24 {
                        columns.insert(x)
                    }
                }
                XCTAssertLessThanOrEqual(columns.count, 2, "\(setting.name) at \(ms): \(columns.sorted().prefix(12))")
            }
        }
    }

    /// The part sung in red, the rest in blue: at the second word's start the first is red and the
    /// second blue, side by side in one row, and one under the other when the line is wrapped.
    func testOnlyThePartSungIsLit() throws {
        let wide = Setting(words: ["mmmm", "mmmm"], width: 600)
        let row = try picture(of: line(wide, at: 1_500, sung: .red, unsung: .blue))
        let columns = inks(row, along: .horizontal)
        XCTAssertLessThan(try XCTUnwrap(columns.sung.max()), try XCTUnwrap(columns.unsung.min()))

        let narrow = Setting(words: ["mmmm", "mmmm"], width: 220)
        let wrapped = try picture(of: line(narrow, at: 1_500, sung: .red, unsung: .blue))
        XCTAssertGreaterThan(wrapped.height, row.height)
        let rows = inks(wrapped, along: .vertical)
        XCTAssertLessThan(try XCTUnwrap(rows.sung.max()), try XCTUnwrap(rows.unsung.min()))

        // Half way through the first word, the red ends about half way through it.
        let half = inks(try picture(of: line(wide, at: 1_250, sung: .red, unsung: .blue)), along: .horizontal)
        let word = CGFloat(try XCTUnwrap(columns.sung.max()) - XCTUnwrap(columns.sung.min()))
        let edge = CGFloat(try XCTUnwrap(half.sung.max()) - XCTUnwrap(half.sung.min()))
        XCTAssertEqual(edge / word, 0.5, accuracy: 0.1)
    }

    /// Where the picture is red (sung) and blue: the pixels' columns or rows.
    private func inks(_ picture: Picture, along axis: Axis) -> (sung: [Int], unsung: [Int]) {
        var sung = Set<Int>()
        var unsung = Set<Int>()
        for y in 0..<picture.height {
            for x in 0..<picture.width where picture.value(x, y, 3) > 128 {
                let place = axis == .horizontal ? x : y
                if picture.value(x, y, 0) > picture.value(x, y, 2) { sung.insert(place) } else { unsung.insert(place) }
            }
        }
        return (Array(sung), Array(unsung))
    }
}
