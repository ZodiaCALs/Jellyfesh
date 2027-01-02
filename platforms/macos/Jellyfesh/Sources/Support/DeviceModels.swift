// The models AI Lyrics and AI Sorting run on this Mac, as On-Device Models lists them (docs/models.md): one shape for a
// speech model and a text model, and the words of a row. Which there are, which suits this Mac, which one is used and what
// happens while another downloads is all the core's.

import Foundation

struct DeviceModel: Identifiable, Equatable {
    enum Progress: Equatable {
        case notDownloaded
        /// 0–1.
        case downloading(Float)
        case ready
        case failed(String)
    }

    var id: String
    var name: String
    var bytes: UInt64
    var progress: Progress
    var facts: ModelFacts

    init(id: String, name: String, bytes: UInt64, progress: Progress, facts: ModelFacts) {
        self.id = id
        self.name = name
        self.bytes = bytes
        self.progress = progress
        self.facts = facts
    }

    init(_ model: SpeechModelInfo) {
        let progress: Progress
        switch model.progress {
        case .notDownloaded: progress = .notDownloaded
        case .downloading(let fraction): progress = .downloading(fraction)
        case .ready: progress = .ready
        case .failed(let message): progress = .failed(message)
        }
        self.init(id: model.id, name: model.name, bytes: model.bytes, progress: progress, facts: model.facts)
    }

    init(_ model: TextModelInfo) {
        let progress: Progress
        switch model.progress {
        case .notDownloaded: progress = .notDownloaded
        case .downloading(let fraction): progress = .downloading(fraction)
        case .ready: progress = .ready
        case .failed(let message): progress = .failed(message)
        }
        self.init(id: model.id, name: model.name, bytes: model.bytes, progress: progress, facts: model.facts)
    }

    /// Choosing it asks first: it is not here, and not on its way.
    var asksToDownload: Bool {
        switch progress {
        case .notDownloaded, .failed: return true
        case .downloading, .ready: return false
        }
    }

    /// Something of it is here to delete: all of it, or what an interrupted download left.
    var canDelete: Bool {
        if progress == .ready { return true }
        return asksToDownload && facts.keptBytes > 0
    }

    // MARK: Its words

    /// "Small Compact · 190 MB".
    var line: String { "\(name) · \(Self.size(bytes))" }

    /// What it is good at.
    var strength: String? {
        switch facts.strength {
        case .quickest?: return String(localized: "The quickest. It misses many words.")
        case .quick?: return String(localized: "Quick, for a phone or an older computer.")
        case .quickEnglish?: return String(localized: "As quick as Base, and better at songs in English.")
        case .light?: return String(localized: "More exact than Base, and light enough for a phone.")
        case .balanced?: return String(localized: "A good balance of speed and exactness.")
        case .exact?: return String(localized: "More exact than Small, and slower.")
        case .exactQuick?: return String(localized: "Nearly as exact as Large, and quicker.")
        case .exactFull?: return String(localized: "Large Turbo Compact at full precision, in twice the memory.")
        case .mostExactLight?: return String(localized: "Nearly as exact as Large, in half the memory. Slow.")
        case .mostExact?: return String(localized: "The most exact, and the slowest.")
        case .texts?: return String(localized: "Small and quick, for moods and guessed styles.")
        case nil: return nil
        }
    }

    /// "99 languages · needs 650 MB of memory", or the one language it understands.
    func needs(locale: Locale = .current) -> String? {
        guard facts.memoryBytes > 0 else { return nil }
        let memory = Self.size(facts.memoryBytes)
        if let language = facts.language {
            let name = locale.localizedString(forIdentifier: language) ?? language
            return String(localized: "\(name) only · needs \(memory) of memory")
        }
        guard facts.languages > 0 else { return nil }
        return String(localized: "\(Int(facts.languages)) languages · needs \(memory) of memory")
    }

    /// How its download stands, beside its buttons.
    var state: String? {
        switch progress {
        case .notDownloaded: return stopped
        case .downloading(let fraction): return String(localized: "Downloading… \(AiLyricsText.percent(fraction))")
        case .ready: return String(localized: "Ready")
        case .failed(let message): return message
        }
    }

    /// "Stopped at 40%": an interrupted download goes on from there.
    private var stopped: String? {
        guard facts.keptBytes > 0, bytes > 0 else { return nil }
        return String(localized: "Stopped at \(AiLyricsText.percent(Float(Double(facts.keptBytes) / Double(bytes))))")
    }

    /// Under "Download the … Model?": the size, and what goes on meanwhile.
    static func question(_ model: DeviceModel, among models: [DeviceModel]) -> String {
        let size = size(model.bytes)
        if let current = models.first(where: \.facts.inUse), current.progress == .ready {
            return String(localized: "\(size). \(current.name) is used until it is ready.")
        }
        return String(localized: "\(size), downloaded once.")
    }

    static func size(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .file)
    }
}
