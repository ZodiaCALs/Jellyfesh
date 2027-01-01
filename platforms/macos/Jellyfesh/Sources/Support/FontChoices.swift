// The interface font (ADR-0039): Customize's Typeface is a font setting (`"format": "font"`, plugin
// API 1.6) whose value is one of its presets (System, Rounded, Serif, Monospaced) or the family name
// of a font installed on this Mac. The picker lists the presets, then the installed families,
// searchable; the core reads the family from the plugin's settings into the look (`fontFamily`),
// and the app draws it where it is installed, the system's font otherwise. Jellyfesh adds no fonts
// (ADR-0020). Pure, so Tests/LookTests.swift checks it; Design/InstalledFonts.swift asks CoreText.

import Foundation

enum FontChoices {
    /// The longest family name a font setting keeps (`jf_plugin_model::MAX_FONT_NAME`).
    static let maxNameLength = 128

    /// The families to offer: each once (the first spelling kept), without the system's hidden
    /// ones (names starting with "."), too long or empty ones, or the presets' values, sorted as
    /// Finder sorts names, and filtered by `query` (any part, case and accents aside).
    static func families(installed: [String], presets: [String] = [], query: String = "") -> [String] {
        var seen = Set(presets.map { fold($0) })
        var families: [String] = []
        for name in installed {
            let family = name.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !family.isEmpty, !family.hasPrefix("."), family.count <= maxNameLength else { continue }
            guard seen.insert(fold(family)).inserted else { continue }
            families.append(family)
        }
        families.sort { $0.localizedStandardCompare($1) == .orderedAscending }
        let wanted = fold(query)
        return wanted.isEmpty ? families : families.filter { fold($0).contains(wanted) }
    }

    /// The presets whose title or value contains `query` (all of them without one).
    static func presets(_ presets: [SchemaField.Choice], query: String) -> [SchemaField.Choice] {
        let wanted = fold(query)
        guard !wanted.isEmpty else { return presets }
        return presets.filter { fold($0.label).contains(wanted) || fold($0.value.stringValue ?? "").contains(wanted) }
    }

    /// What the list has for `query`, from its first row to its last.
    struct List: Equatable {
        var presets: [SchemaField.Choice]
        var families: [String]
        var values: [String] { presets.map { $0.value.stringValue ?? "" } + families }
    }

    static func list(presets: [SchemaField.Choice], installed: [String], query: String) -> List {
        List(presets: Self.presets(presets, query: query),
             families: families(installed: installed, presets: presets.compactMap(\.value.stringValue), query: query))
    }

    /// What the picker shows for a value: a preset's title, else the family name.
    static func title(of value: String, presets: [SchemaField.Choice]) -> String {
        presets.first { $0.value.stringValue == value }?.label ?? value
    }

    /// Whether a value is a family the Mac lacks (a preset never is): the picker says the system's
    /// font stands in for it.
    static func isMissing(_ value: String, presets: [SchemaField.Choice], installed: [String]) -> Bool {
        let family = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !family.isEmpty, !presets.contains(where: { $0.value.stringValue == value }) else { return false }
        let wanted = fold(family)
        return !installed.contains { fold($0) == wanted }
    }

    /// Text compared without case or accents.
    static func fold(_ text: String) -> String {
        text.trimmingCharacters(in: .whitespacesAndNewlines)
            .folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: nil)
    }
}
