// The app's shortcut keys (ADR-0052; docs/shortcut-keys.md): every key press in Jellyfesh's windows, seen
// before the control that has the focus. The app reports what the key is, the core says which command it is
// for, and the app does it. Keys with ⌘ that a menu item has are left to the menu, and so are:
// * Space while Full Keyboard Access is on, which presses the focused control;
// * every key in sheets and panels (sign-in, file pickers, alerts, popovers), which have their own.
// Held down, only the skips and the volume go on. While a row of Customize's Shortcut Keys listens, every
// press goes to it and nowhere else, the menus' keys and the system's ⌘Q too.

import AppKit

@MainActor
final class KeyMonitor {
    /// Where a key was pressed.
    enum Place {
        case window
        /// Keeps its keys.
        case sheetOrPanel
    }

    /// What the app answers for a key.
    struct Answers {
        /// Any key was pressed: it ends the opening animation, and does what it does.
        var pressed: () -> Void = {}
        var command: (_ press: ReportedKey, _ typing: Bool) -> KeyCommand?
        /// Does it; false when there was nothing to do.
        var perform: (KeyCommand, NSWindow?) -> Bool
        var recorder: KeyRecorder
    }

    private var monitor: Any?
    private var focus: NSObjectProtocol?

    func start(_ answers: Answers) {
        guard monitor == nil else { return }
        // A row stops listening when its window gives the keyboard away.
        focus = NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification, object: nil,
                                                       queue: .main) { _ in
            MainActor.assumeIsolated {
                if answers.recorder.isListening { answers.recorder.stop() }
            }
        }
        let presses: NSEvent.EventTypeMask = [.keyDown, .leftMouseDown, .rightMouseDown, .otherMouseDown]
        monitor = NSEvent.addLocalMonitorForEvents(matching: presses) { event in
            let taken = MainActor.assumeIsolated { () -> Bool in
                guard event.type == .keyDown else {
                    // A click elsewhere stops a row that listens, and does what it does.
                    answers.recorder.clicked()
                    return false
                }
                answers.pressed()
                let app = NSApplication.shared
                let window = app.keyWindow
                return Self.takes(ReportedKey(event: event), repeated: event.isARepeat,
                                  typing: window?.firstResponder is NSText, in: Self.place(of: window), window: window,
                                  fullKeyboardAccess: app.isFullKeyboardAccessEnabled, answers: answers)
            }
            return taken ? nil : event
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        if let focus { NotificationCenter.default.removeObserver(focus) }
        monitor = nil
        focus = nil
    }

    /// Whether the app takes a key press; the event goes on to the menus and the window otherwise.
    static func takes(_ press: ReportedKey, repeated: Bool, typing: Bool, in place: Place, window: NSWindow? = nil,
                      fullKeyboardAccess: Bool = false, answers: Answers) -> Bool {
        if answers.recorder.isListening {
            if !repeated { answers.recorder.press(press) }
            return true
        }
        guard place == .window else { return false }
        if fullKeyboardAccess, press == ReportedKey(key: "Space") { return false }
        guard let command = answers.command(press, typing) else { return false }
        // The menu item has its key, dimmed or not.
        if press.cmd, command.hasMenuItem { return false }
        if repeated, !command.goesOn { return true }
        return answers.perform(command, window)
    }

    private static func place(of window: NSWindow?) -> Place {
        guard let window else { return .sheetOrPanel }
        return window.isSheet || window is NSPanel || window.attachedSheet != nil ? .sheetOrPanel : .window
    }
}

extension KeyCommand {
    /// Held down it goes on, as a menu item's key would.
    var goesOn: Bool {
        switch self {
        case .skipForward, .skipBack, .volumeUp, .volumeDown: return true
        default: return false
        }
    }

    /// It is in the menu bar, where its first key with ⌘ is the item's (AppCommands).
    var hasMenuItem: Bool {
        switch self {
        // Repeat is a menu of its own there; the heart and Back are in the windows only.
        case .repeat, .like, .back: return false
        default: return true
        }
    }
}

extension ReportedKey {
    /// The keys that have a name, by their key code.
    private static let names: [UInt16: String] = [
        49: "Space", 36: "Enter", 76: "Enter", 48: "Tab", 53: "Escape", 51: "Backspace", 117: "Delete",
        123: "Left", 124: "Right", 125: "Down", 126: "Up", 115: "Home", 119: "End", 116: "PageUp", 121: "PageDown",
        122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6", 98: "F7", 100: "F8", 101: "F9", 109: "F10",
        103: "F11", 111: "F12", 105: "F13", 107: "F14", 113: "F15", 106: "F16", 64: "F17", 79: "F18", 80: "F19",
        90: "F20",
    ]

    init(event: NSEvent) {
        self.init(code: event.keyCode, held: event.modifierFlags) { event.characters(byApplyingModifiers: $0) }
    }

    /// `types` is what the key types on the person's layout with those modifiers held.
    init(code: UInt16, held: NSEvent.ModifierFlags, types: (NSEvent.ModifierFlags) -> String?) {
        // Not Caps Lock, the keypad's flag or Fn, which arrows and F keys carry.
        ctrl = held.contains(.control)
        cmd = held.contains(.command)
        alt = held.contains(.option)
        shift = held.contains(.shift)
        if let name = Self.names[code] {
            key = name
            return
        }
        // Never what came with the keys held: ⇧1 is the key 1, and ⌥K the key K. With ⌘ a layout may type
        // other letters (a Russian one its Latin ones), and the menus go by those.
        let base: NSEvent.ModifierFlags = cmd ? [.command] : []
        key = Self.character(types(base))
        shifted = Self.character(types(base.union(.shift)))
        latin = Self.character(types([.command]))
    }

    /// One character that is typed; empty for a dead key and for a key without any.
    private static func character(_ typed: String?) -> String {
        guard let typed, typed.count == 1, let first = typed.unicodeScalars.first,
              // AppKit's own numbers for keys that type nothing (F21, Help…).
              !(0xF700...0xF8FF).contains(first.value), !CharacterSet.controlCharacters.contains(first)
        else { return "" }
        return typed
    }
}
