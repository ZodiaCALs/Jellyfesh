// The Mac's colour panel for one colour of the app (the lyrics', Custom Colour…): it says every colour it is moved to,
// and its owner hears it once it has rested a moment.

import AppKit

@MainActor
final class ColourPanel: NSObject {
    static let shared = ColourPanel()

    private var onChoose: ((UInt32) -> Void)?
    private var resting: Task<Void, Never>?

    /// Opens the panel with `rgb` (0xRRGGBB); `onChoose` gets the colours chosen from then on.
    func open(at rgb: UInt32, onChoose: @escaping (UInt32) -> Void) {
        let panel = NSColorPanel.shared
        // The colour it opens with is no choice.
        panel.setTarget(nil)
        panel.showsAlpha = false
        panel.isContinuous = true
        panel.color = NSColor(srgbRed: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
                              blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
        self.onChoose = onChoose
        panel.setTarget(self)
        panel.setAction(#selector(changed(_:)))
        panel.orderFront(nil)
    }

    /// What asked for it has gone.
    func close() {
        resting?.cancel()
        guard onChoose != nil else { return }
        onChoose = nil
        NSColorPanel.shared.setTarget(nil)
        NSColorPanel.shared.orderOut(nil)
    }

    @objc private func changed(_ panel: NSColorPanel) {
        guard let colour = panel.color.usingColorSpace(.sRGB) else { return }
        let rgb = SchemaForm.rgb(red: Double(colour.redComponent), green: Double(colour.greenComponent),
                                 blue: Double(colour.blueComponent))
        resting?.cancel()
        resting = Task { [weak self] in
            guard (try? await Task.sleep(for: .milliseconds(60))) != nil else { return }
            self?.onChoose?(rgb)
        }
    }
}
