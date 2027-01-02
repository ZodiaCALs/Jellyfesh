// What the rows of the lyrics' look do (ADR-0059): the lyrics' menu saves each change at once, Settings tries it on the
// whole app first (ADR-0046). Weight and Colour are Jellyfesh Pro's: in Settings they are tried without it, and Keep
// asks for it; in the menu its sheet opens, as at Vinyl's button.

import Foundation

@MainActor
struct LyricsLookEditor {
    var settings: SettingsStore
    var look: LookStore
    var pro: ProStore
    /// In Settings.
    var tries: Bool

    func change(_ change: (inout AppSettings) -> Void) {
        if tries {
            settings.tryLooks(change)
        } else {
            settings.update(change)
        }
    }

    func choose(weight: LookLyricsWeight) {
        changeWithPro { $0.lyricsWeight = weight }
    }

    func choose(colour: LookHighlight) {
        changeWithPro { $0.lyricsColour = colour }
    }

    /// Whether a weight or a colour can be chosen; else the Pro sheet has opened.
    func mayChooseWithPro() -> Bool { tries || pro.require() }

    private func changeWithPro(_ change: (inout AppSettings) -> Void) {
        guard mayChooseWithPro() else { return }
        self.change(change)
    }

    // MARK: The keyboard, in the menu

    /// Left (−1) and Right (1) on a row: a step of the size, the weight or the colour beside the one there is, a switch
    /// off and on.
    func step(_ row: LyricsLookRow, by step: Int) {
        if let flag = row.flag {
            change { $0[keyPath: flag] = step > 0 }
            return
        }
        switch row {
        case .size:
            change { $0.lyricsScale = LyricsScale.kept($0.lyricsScale + Float(step) * LyricsScale.step) }
        case .weight:
            if let weight = Self.beside(look.state.lyricsWeight, in: LookLyricsWeight.allCases, by: step) {
                choose(weight: weight)
            }
        case .colour:
            if let colour = Self.beside(look.state.lyricsHighlight, in: LyricsColours.offered, by: step) {
                choose(colour: colour)
            }
        case .alignment:
            change { $0.lyricsAlign = step > 0 ? .center : .start }
        default:
            break
        }
    }

    /// Return on a row: a switch is turned over, the look reset. False where Return has nothing to do here.
    func press(_ row: LyricsLookRow) -> Bool {
        if let flag = row.flag {
            change { $0[keyPath: flag].toggle() }
            return true
        }
        guard row == .reset else { return false }
        change { $0.resetLyricsLook() }
        return true
    }

    /// The one before or after `value`, or nil at the ends. One that is not in the list (a colour of the person's own)
    /// stands after the last.
    nonisolated static func beside<Value: Equatable>(_ value: Value, in list: [Value], by step: Int) -> Value? {
        let index = (list.firstIndex(of: value) ?? list.count) + step
        return list.indices.contains(index) ? list[index] : nil
    }
}
