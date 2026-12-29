// The mini player's own menu (ADR-0049 §3; docs/ui.md "The player bar and the mini player"): Layout,
// Shape and Size with their choices, the one in use checked; Keep on Top, Show Lyrics Line and Hide at the
// Screen's Edge; Open Jellyfesh and Close Mini Player. The same settings as Settings › Appearance › Mini
// Player, and they apply at once. It is made each time it opens, from the settings as they are.

import AppKit

@MainActor
enum MiniPlayerMenu {
    static func make(for model: AppModel) -> NSMenu {
        let options = model.settings.current.miniPlayer
        func change(_ set: @escaping (inout MiniPlayerOptions) -> Void) {
            model.settings.update { set(&$0.miniPlayer) }
        }

        let menu = NSMenu()
        menu.addItem(choices(String(localized: "Layout"), MiniPlayerLayoutOption.allCases, chosen: options.layout,
                             title: \.title) { layout in change { $0.layout = layout } })
        menu.addItem(choices(String(localized: "Shape"), MiniPlayerShapeOption.allCases, chosen: options.shape,
                             title: \.title) { shape in change { $0.shape = shape } })
        menu.addItem(choices(String(localized: "Size"), MiniPlayerSizeOption.offered(with: options.size),
                             chosen: options.size, title: \.title) { size in change { $0.size = size } })
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Keep on Top"), checked: options.keepOnTop) {
            change { $0.keepOnTop.toggle() }
        })
        menu.addItem(item(String(localized: "Show Lyrics Line"), checked: options.showLyricsLine) {
            change { $0.showLyricsLine.toggle() }
        })
        let pro = model.pro
        let hides = item(String(localized: "Hide at the Screen’s Edge"), checked: pro.isActive && options.hideAtEdge) {
            guard pro.isActive else {
                // The Pro sheet is the main window's.
                model.showMainWindow()
                pro.require()
                return
            }
            change { $0.hideAtEdge.toggle() }
        }
        if !pro.isActive { hides.badge = NSMenuItemBadge(string: "Pro") }
        menu.addItem(hides)
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Open Jellyfesh")) { model.showMainWindow() })
        menu.addItem(item(String(localized: "Close Mini Player")) { model.miniPlayer.close() })
        return menu
    }

    /// A submenu of choices, the one in use checked.
    private static func choices<Option: Equatable>(_ title: String, _ options: [Option], chosen: Option,
                                                   title name: (Option) -> String,
                                                   choose: @escaping (Option) -> Void) -> NSMenuItem {
        let submenu = NSMenu(title: title)
        for option in options {
            submenu.addItem(item(name(option), checked: option == chosen) { choose(option) })
        }
        let parent = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        parent.submenu = submenu
        return parent
    }

    private static func item(_ title: String, checked: Bool = false, run: @escaping () -> Void) -> NSMenuItem {
        let action = MenuAction(run)
        let item = NSMenuItem(title: title, action: #selector(MenuAction.chosen(_:)), keyEquivalent: "")
        item.target = action
        // An item does not keep its target.
        item.representedObject = action
        item.state = checked ? .on : .off
        return item
    }
}

/// What a menu item does when it is chosen.
private final class MenuAction: NSObject {
    private let run: () -> Void

    init(_ run: @escaping () -> Void) {
        self.run = run
    }

    @objc func chosen(_ sender: Any?) {
        run()
    }
}

extension MiniPlayerLayoutOption {
    var title: String {
        switch self {
        case .card: return String(localized: "Card")
        case .cover: return String(localized: "Cover")
        case .bar: return String(localized: "Bar")
        }
    }
}

extension MiniPlayerShapeOption {
    var title: String {
        switch self {
        case .rounded: return String(localized: "Rounded")
        case .square: return String(localized: "Square")
        case .capsule: return String(localized: "Capsule")
        }
    }
}

extension MiniPlayerSizeOption {
    var title: String {
        switch self {
        case .small: return String(localized: "Small")
        case .medium: return String(localized: "Medium")
        case .large: return String(localized: "Large")
        case .custom: return String(localized: "Custom")
        }
    }

    /// The sizes to choose from: Custom only once the window was dragged to a size of its own.
    static func offered(with chosen: MiniPlayerSizeOption) -> [MiniPlayerSizeOption] {
        allCases.filter { $0 != .custom || chosen == .custom }
    }
}
