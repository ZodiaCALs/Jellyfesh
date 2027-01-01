// v0.2.0: On-Device Models in the settings of AI Lyrics and AI Sorting (docs/models.md): what a row says in each state, which
// choices ask first, and what is sent. Which models there are and which is used is the core's. With the pictures' sample.

import XCTest
@testable import Jellyfesh

enum ModelSample {
    private static func model(_ id: String, _ name: String, megabytes: UInt64, _ progress: SpeechModelProgress = .notDownloaded,
                              _ strength: ModelStrength, memory: UInt64, language: String? = nil,
                              _ change: (inout ModelFacts) -> Void = { _ in }) -> SpeechModelInfo {
        var facts = ModelFacts(strength: strength, memoryBytes: memory * 1_000_000, languages: language == nil ? 99 : 1,
                               language: language)
        change(&facts)
        return SpeechModelInfo(id: id, name: name, bytes: megabytes * 1_000_000, progress: progress, facts: facts)
    }

    /// Small Compact is used while Large Turbo Compact comes down; a download of Base English was stopped.
    static let speech: [SpeechModelInfo] = [
        model("tiny", "Tiny", megabytes: 78, .quickest, memory: 300),
        model("base-en", "Base English", megabytes: 148, .quickEnglish, memory: 400, language: "en") { $0.keptBytes = 59_200_000 },
        model("small-q5", "Small Compact", megabytes: 190, .ready, .light, memory: 650) { $0.inUse = true },
        model("medium-q5", "Medium Compact", megabytes: 539, .failed(message: "The download stopped: connect to the internet and try again."),
              .exact, memory: 1_600),
        model("large-turbo-q5", "Large Turbo Compact", megabytes: 574, .downloading(fraction: 0.35), .exactQuick, memory: 1_900) {
            $0.next = true
            $0.recommended = true
        },
        model("large", "Large", megabytes: 3_100, .mostExact, memory: 4_700),
    ]

    static let lyrics = AiLyricsState(version: 1, available: true, plugin: "org.jellyfesh.ai-lyrics", plan: nil,
                                      need: .unavailable(reason: ""), jobs: [], models: speech, consents: [])

    private static func model(_ id: String, _ name: String, megabytes: UInt64, _ strength: ModelStrength, memory: UInt64,
                              language: String? = nil, _ change: (inout ModelFacts) -> Void = { _ in }) -> SpeechModelInfo {
        model(id, name, megabytes: megabytes, .notDownloaded, strength, memory: memory, language: language, change)
    }
}

final class DeviceModelTests: XCTestCase {
    private let models = ModelSample.speech.map { DeviceModel($0) }
    private func model(_ id: String) throws -> DeviceModel { try XCTUnwrap(models.first { $0.id == id }) }

    func testARowSaysWhatItsModelIs() throws {
        let used = try model("small-q5")
        XCTAssertEqual(used.line, "Small Compact · \(DeviceModel.size(190_000_000))")
        XCTAssertEqual(used.strength, "More exact than Base, and light enough for a phone.")
        XCTAssertEqual(used.needs(), "99 languages · needs \(DeviceModel.size(650_000_000)) of memory")
        XCTAssertEqual(try model("base-en").needs(locale: Locale(identifier: "en")),
                       "English only · needs \(DeviceModel.size(400_000_000)) of memory")
        var bare = used
        bare.facts = ModelFacts()
        XCTAssertNil(bare.strength, "a core that says nothing of it")
        XCTAssertNil(bare.needs())
        let words = ModelStrength.allCases.map { strength -> String? in
            bare.facts.strength = strength
            return bare.strength
        }
        XCTAssertEqual(Set(words.compactMap { $0 }).count, ModelStrength.allCases.count, "each has a line of its own")
    }

    func testARowSaysHowItsDownloadStands() throws {
        XCTAssertNil(try model("tiny").state)
        XCTAssertEqual(try model("base-en").state, "Stopped at 40%", "it goes on from there")
        XCTAssertEqual(try model("small-q5").state, "Ready")
        XCTAssertEqual(try model("large-turbo-q5").state, "Downloading… 35%")
        XCTAssertEqual(try model("medium-q5").state, "The download stopped: connect to the internet and try again.")
        XCTAssertEqual(models.filter(\.canDelete).map(\.id), ["base-en", "small-q5"], "all of it, or what was left")
    }

    func testOnlyALargeDownloadAsksFirst() throws {
        XCTAssertEqual(models.filter(\.asksToDownload).map(\.id), ["tiny", "base-en", "medium-q5", "large"])
        XCTAssertEqual(DeviceModel.question(try model("large"), among: models),
                       "\(DeviceModel.size(3_100_000_000)). Small Compact is used until it is ready.")
        let none = models.map { model -> DeviceModel in
            var model = model
            if model.progress == .ready { model.progress = .notDownloaded }
            return model
        }
        XCTAssertEqual(DeviceModel.question(try model("large"), among: none), "\(DeviceModel.size(3_100_000_000)), downloaded once.",
                       "nothing is here meanwhile")
    }

    @MainActor
    func testAChoiceGoesToTheCoreOfItsPlugin() {
        let client = FakeCoreClient()
        let lyrics = AiLyricsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        lyrics.choose(model: "large")
        XCTAssertEqual(client.sent.last, .chooseSpeechModel(id: "large"))
        let sorting = AiSortingStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        sorting.choose(model: "granite")
        XCTAssertEqual(client.sent.last, .chooseTextModel(id: "granite"))
    }

    func testATextModelHasTheSameRow() {
        let text = TextModelInfo(id: "granite", name: "Granite Multilingual", bytes: 110_000_000, progress: .failed("No room."),
                                 facts: ModelFacts(strength: .texts, memoryBytes: 300_000_000, languages: 12, inUse: true))
        let model = DeviceModel(text)
        XCTAssertEqual(model.progress, .failed("No room."))
        XCTAssertEqual(model.strength, "Small and quick, for moods and guessed styles.")
        XCTAssertTrue(model.facts.inUse)
    }
}
