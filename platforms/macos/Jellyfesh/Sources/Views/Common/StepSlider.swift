// A slider that goes by steps (Lyrics Size): the system's, but without the mark it would draw for each of them, and a
// double click takes it back to where it began.

import AppKit
import SwiftUI

struct StepSlider: NSViewRepresentable {
    /// What it sets, for VoiceOver.
    var label: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double
    /// Where a double click takes it.
    var home: Double
    /// A value in words.
    var says: (Double) -> String
    /// Gets each new step while it is dragged, and never the same one twice.
    var change: (Double) -> Void

    @Environment(\.palette) private var palette
    @Environment(\.compactRows) private var inMenu

    func makeNSView(context: Context) -> SteppedSlider { SteppedSlider() }

    func updateNSView(_ slider: SteppedSlider, context: Context) {
        slider.minValue = range.lowerBound
        slider.maxValue = range.upperBound
        slider.step = step
        slider.home = home
        slider.says = says
        slider.onChange = change
        slider.show(value)
        slider.controlSize = inMenu ? .small : .regular
        // A menu has the keyboard itself, for all of its rows.
        slider.refusesFirstResponder = inMenu
        // The app's accent, which the system's own may not be.
        slider.trackFillColor = NSColor(palette[Tokens.Accent.accent])
        slider.setAccessibilityLabel(label)
    }
}

final class SteppedSlider: NSSlider {
    var step = 1.0
    var home = 0.0
    var says: (Double) -> String = { String($0) }
    var onChange: ((Double) -> Void)?
    /// The step it stands on.
    private(set) var shown = 0.0

    override init(frame: NSRect) {
        super.init(frame: frame)
        isContinuous = true
        target = self
        action = #selector(moved)
        setContentHuggingPriority(.defaultLow, for: .horizontal)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    /// The value it has from outside; the knob under the person's finger is the person's.
    func show(_ value: Double) {
        guard value != shown || doubleValue != value else { return }
        shown = value
        doubleValue = value
        setAccessibilityValueDescription(says(value))
    }

    @objc private func moved() { go(to: doubleValue) }

    /// To the step nearest to `value`.
    private func go(to value: Double) {
        let next = min(max((value / step).rounded() * step, minValue), maxValue)
        let changed = abs(next - shown) > step / 2
        show(next)
        if changed { onChange?(next) }
    }

    override func mouseDown(with event: NSEvent) {
        if event.clickCount == 2 {
            go(to: home)
        } else {
            super.mouseDown(with: event)
        }
    }

    override func keyDown(with event: NSEvent) {
        switch event.specialKey {
        case .leftArrow?, .downArrow?: go(to: shown - step)
        case .rightArrow?, .upArrow?: go(to: shown + step)
        case .home?: go(to: minValue)
        case .end?: go(to: maxValue)
        default: super.keyDown(with: event)
        }
    }

    override func accessibilityPerformIncrement() -> Bool {
        go(to: shown + step)
        return true
    }

    override func accessibilityPerformDecrement() -> Bool {
        go(to: shown - step)
        return true
    }
}
