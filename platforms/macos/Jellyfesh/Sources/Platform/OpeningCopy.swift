// What the opening animation needs of the settings, kept in the app's defaults (ADR-0047 §4): the window with
// the animation over it is up before the core has said anything, so each start goes by the copy that the last
// one left. Without one (the first start) it plays, with Automatic's icon.

import Foundation

struct OpeningCopy: Equatable {
    /// Opening Animation is on, and Animations isn't off.
    var plays = true
    /// The App Icon setting.
    var icon = AppIconChoice.automatic.rawValue
    /// Reduce Motion and Transparency is on.
    var reduceEffects = false

    init() {}

    init(_ settings: AppSettings) {
        plays = settings.openingAnimation && settings.animations != .off
        icon = settings.appIcon
        reduceEffects = settings.reduceEffects
    }

    private static let playsKey = "openingAnimation"
    private static let iconKey = "openingIcon"
    private static let reduceEffectsKey = "openingReduceEffects"

    init(kept defaults: UserDefaults) {
        if defaults.object(forKey: Self.playsKey) != nil { plays = defaults.bool(forKey: Self.playsKey) }
        if let kept = defaults.string(forKey: Self.iconKey) { icon = kept }
        reduceEffects = defaults.bool(forKey: Self.reduceEffectsKey)
    }

    func keep(in defaults: UserDefaults = .standard) {
        guard self != OpeningCopy(kept: defaults) || defaults.object(forKey: Self.playsKey) == nil else { return }
        defaults.set(plays, forKey: Self.playsKey)
        defaults.set(icon, forKey: Self.iconKey)
        defaults.set(reduceEffects, forKey: Self.reduceEffectsKey)
    }
}
