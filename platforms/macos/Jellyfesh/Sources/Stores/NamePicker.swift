// Settings › Downloads › File Names (ADR-0034 §1, docs/ui.md "Settings"): the name picker's draft and
// words. The parts, issues, edits and preview are the core's (`download_template`,
// `edit_download_template`); a draft is saved only when the core says it is valid, and one that is
// not stays on the page with its issue.

import Foundation

/// File Names' draft: what the picker shows, and the template last saved.
struct NamePickerDraft: Equatable {
    private(set) var text: String
    private var saved: String

    init(saved: String) {
        text = saved
        self.saved = saved
    }

    /// The saved template from the settings: it replaces the draft when it changed. True when the
    /// draft changed.
    mutating func follow(saved new: String) -> Bool {
        guard new != saved else { return false }
        saved = new
        let changed = text != new
        text = new
        return changed
    }

    /// Text as it is typed: shown, not saved (Return or leaving the field saves it).
    mutating func type(_ typed: String) {
        text = typed
    }

    /// Shows `next`; returns it to save when the core says it is `valid` and it is not saved already.
    mutating func change(to next: String, valid: Bool) -> String? {
        text = next
        guard valid, next != saved else { return nil }
        saved = next
        return next
    }

    /// Use Default shows while the draft is not the default.
    var isDefault: Bool { text == DownloadOptions.defaults.nameTemplate }
}

/// A tag's checkbox (Settings › Downloads › Tags).
struct TagOption: Identifiable {
    let id: String
    let path: WritableKeyPath<DownloadOptions, Bool>
    let name: String
}

/// A folder break's or separator's button: its part, its symbol and its name.
struct NameMark: Identifiable {
    let part: NamePart
    let symbol: String
    let name: String
    var id: String { symbol }
}

/// The name picker's words, the same in every app (docs/translations.md, "Downloads (v0.1.0)").
enum NameWords {
    static func field(_ field: NameField) -> String {
        switch field {
        case .artist: return String(localized: "Artist")
        case .albumArtist: return String(localized: "Album Artist")
        case .album: return String(localized: "Album")
        case .title: return String(localized: "Title")
        case .track: return String(localized: "Track Number")
        case .disc: return String(localized: "Disc Number")
        case .year: return String(localized: "Year")
        case .source: return String(localized: "Source")
        }
    }

    /// The folder break and the separators, in the order the picker offers them.
    static var marks: [NameMark] {
        [
            NameMark(part: .folder, symbol: "/", name: String(localized: "Folder")),
            NameMark(part: .separator(.space), symbol: "␣", name: String(localized: "Space")),
            NameMark(part: .separator(.dash), symbol: "-", name: String(localized: "Dash")),
            NameMark(part: .separator(.dot), symbol: ".", name: String(localized: "Dot")),
        ]
    }

    /// What a part's chip shows, and its name for VoiceOver.
    static func chip(_ part: NamePart) -> (shown: String, name: String) {
        switch part {
        case .field(let field):
            let name = self.field(field)
            return (name, name)
        case .text(let text):
            return ("“\(text)”", text)
        case .folder, .separator:
            let mark = marks.first { $0.part == part }
            return (mark?.symbol ?? "?", mark?.name ?? "")
        }
    }

    /// What is wrong with a template, in words.
    static func issue(_ issue: NameIssue) -> String {
        switch issue {
        case .empty: return String(localized: "Add at least one part.")
        case .unknownField(let name):
            let field = "{\(name)}"
            return String(localized: "Jellyfesh doesn’t know \(field).")
        case .unclosed: return String(localized: "A { has no closing }.")
        case .emptyFolder: return String(localized: "A folder has no name: remove the extra /.")
        case .endsWithFolder: return String(localized: "The name ends with a folder: add a part after the last /.")
        case .noTitle: return String(localized: "Without the title, songs may get the same name.")
        }
    }

    /// Whether an issue keeps the template from being saved (all but the missing title).
    static func isError(_ issue: NameIssue) -> Bool {
        issue != .noTitle
    }

    /// The tags, in the order Settings lists them.
    static var tags: [TagOption] {
        [
            TagOption(id: "title", path: \.tags.title, name: String(localized: "Title")),
            TagOption(id: "artist", path: \.tags.artist, name: String(localized: "Artist")),
            TagOption(id: "album", path: \.tags.album, name: String(localized: "Album")),
            TagOption(id: "album_artist", path: \.tags.albumArtist, name: String(localized: "Album Artist")),
            TagOption(id: "track", path: \.tags.track, name: String(localized: "Track Number")),
            TagOption(id: "disc", path: \.tags.disc, name: String(localized: "Disc Number")),
            TagOption(id: "year", path: \.tags.year, name: String(localized: "Year")),
            TagOption(id: "genre", path: \.tags.genre, name: String(localized: "Genre")),
            TagOption(id: "cover", path: \.tags.cover, name: String(localized: "Cover")),
            TagOption(id: "lyrics", path: \.tags.lyrics, name: String(localized: "Lyrics")),
        ]
    }
}
