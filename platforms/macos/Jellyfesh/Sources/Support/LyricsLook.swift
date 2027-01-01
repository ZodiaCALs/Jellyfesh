// The lyrics' own look among the settings (ADR-0059): what the lyrics' menu and Settings › Appearance › Lyrics offer, and
// what Reset to Defaults puts back. Font and size are for everyone, weight and colour Jellyfesh Pro's.

import Foundation

extension AppSettings {
    /// Every setting of the lyrics' menu is as it was made.
    var hasOwnLyricsLook: Bool {
        var reset = self
        reset.resetLyricsLook()
        return reset != self
    }

    /// Reset to Defaults, in the lyrics' menu.
    mutating func resetLyricsLook() {
        let made = AppSettings.defaults
        lyricsScale = made.lyricsScale
        lyricsFont = made.lyricsFont
        lyricsWeight = made.lyricsWeight
        lyricsColour = made.lyricsColour
        wordByWord = made.wordByWord
        wordRise = made.wordRise
        wordGrow = made.wordGrow
        wordEstimate = made.wordEstimate
        lyricsAlign = made.lyricsAlign
        showTranslation = made.showTranslation
        showRomanization = made.showRomanization
        lyricsGradual = made.lyricsGradual
    }
}

enum LyricsFontChoice {
    /// The app's own font, by the value the list has for it: the setting has none then.
    static let same = ""

    /// Same as the App, then the typefaces as Customize's Typeface has them.
    static var presets: [SchemaField.Choice] {
        [SchemaField.Choice(value: .string(same), label: String(localized: "Same as the App")),
         SchemaField.Choice(value: .string("system"), label: String(localized: "System")),
         SchemaField.Choice(value: .string("rounded"),
                            label: String(localized: "Font.Rounded", defaultValue: "Rounded", comment: "A typeface with round ends")),
         SchemaField.Choice(value: .string("serif"),
                            label: String(localized: "Font.Serif", defaultValue: "Serif", comment: "A typeface")),
         SchemaField.Choice(value: .string("mono"),
                            label: String(localized: "Font.Monospaced", defaultValue: "Monospaced", comment: "A typeface"))]
    }

    /// What the list chose, as the setting keeps it.
    static func setting(_ value: String) -> String? { value.nilIfEmpty }
}

extension LookLyricsWeight: CaseIterable {
    static let allCases: [LookLyricsWeight] = [.regular, .medium, .semibold, .bold, .heavy]

    var title: String {
        switch self {
        case .regular: return String(localized: "Weight.Regular", defaultValue: "Regular", comment: "How heavy type is")
        case .medium: return String(localized: "Weight.Medium", defaultValue: "Medium", comment: "How heavy type is")
        case .semibold: return String(localized: "Weight.Semibold", defaultValue: "Semibold", comment: "How heavy type is")
        case .bold: return String(localized: "Weight.Bold", defaultValue: "Bold", comment: "How heavy type is")
        case .heavy: return String(localized: "Weight.Heavy", defaultValue: "Heavy", comment: "How heavy type is")
        }
    }
}

/// The colours of the words already sung that the swatches offer, before one of the person's own.
enum LyricsColours {
    static let offered: [LookHighlight] = [.artwork, .accent] + [0xFF_FFFF, 0xFF_5A5F, 0xFF_9F0A, 0xFF_D60A, 0x30_D158, 0x64_D2FF,
                                                                 0x5E_9EFF, 0xBF_5AF2].map { .custom(rgb: $0) }

    /// What a swatch is called, for VoiceOver and its tooltip.
    static func name(of colour: LookHighlight) -> String {
        switch colour {
        case .artwork: return String(localized: "Artwork")
        case .accent: return String(localized: "Accent Colour")
        case .custom(let rgb):
            switch rgb {
            case 0xFF_FFFF: return String(localized: "White")
            case 0xFF_5A5F: return String(localized: "Red")
            case 0xFF_9F0A: return String(localized: "Orange")
            case 0xFF_D60A: return String(localized: "Yellow")
            case 0x30_D158: return String(localized: "Green")
            case 0x64_D2FF: return String(localized: "Cyan")
            case 0x5E_9EFF: return String(localized: "Blue")
            case 0xBF_5AF2: return String(localized: "Violet")
            default: return String(localized: "Custom Colour…")
            }
        }
    }

    /// A colour of the person's own: none of the others.
    static func isOwn(_ colour: LookHighlight) -> Bool { !offered.contains(colour) }
}
