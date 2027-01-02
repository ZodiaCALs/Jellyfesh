// The fonts installed on this Mac, for the interface font (ADR-0039): the families CoreText lists
// (the picker in Customize's Typeface), and a family's face nearest a weight, which the look draws
// with. A family the Mac lacks gives nil, and the look falls back to the system's font. CoreText is
// safe to use from any thread; faces are kept once made, as views ask for them on every update.

import CoreText
import Foundation
import SwiftUI

enum InstalledFonts {
    /// The families installed on this Mac, sorted, each once, without the system's hidden ones.
    static func families() -> [String] {
        let names = CTFontManagerCopyAvailableFontFamilyNames() as? [String] ?? []
        return FontChoices.families(installed: names)
    }

    /// The same for a view that is about to list them: read beside what it does, as there may be hundreds.
    static func all() async -> [String] {
        await Task.detached(priority: .userInitiated) { families() }.value
    }

    /// The face of `family` nearest `weight` at `size` points, or nil when no font of that family is
    /// installed (CoreText would otherwise give another font in its place).
    static func font(family: String, size: CGFloat, weight: Font.Weight) -> Font? {
        let key = FaceKey(family: family, size: size, weight: coreTextWeight(weight))
        if let kept = cache.face(for: key) { return kept.font }
        let made = makeFont(key).map(Font.init)
        cache.keep(Face(font: made), for: key)
        return made
    }

    /// SwiftUI's weights on CoreText's scale (`kCTFontWeightTrait`, as NSFont.Weight has them).
    static func coreTextWeight(_ weight: Font.Weight) -> Double {
        switch weight {
        case .ultraLight: return -0.8
        case .thin: return -0.6
        case .light: return -0.4
        case .medium: return 0.23
        case .semibold: return 0.3
        case .bold: return 0.4
        case .heavy: return 0.56
        case .black: return 0.62
        default: return 0
        }
    }

    private static func makeFont(_ key: FaceKey) -> CTFont? {
        if let font = face(family: key.family, size: key.size, weight: key.weight) { return font }
        // The name as the Mac spells it, when only case or accents differ.
        let wanted = FontChoices.fold(key.family)
        let names = CTFontManagerCopyAvailableFontFamilyNames() as? [String] ?? []
        guard let family = names.first(where: { FontChoices.fold($0) == wanted }), family != key.family else { return nil }
        return face(family: family, size: key.size, weight: key.weight)
    }

    private static func face(family: String, size: CGFloat, weight: Double) -> CTFont? {
        let traits: [CFString: Any] = [kCTFontWeightTrait: weight]
        let attributes: [CFString: Any] = [kCTFontFamilyNameAttribute: family, kCTFontTraitsAttribute: traits]
        let descriptor = CTFontDescriptorCreateWithAttributes(attributes as CFDictionary)
        // The family must match exactly: only its faces, the nearest weight among them.
        let mandatory = NSSet(object: kCTFontFamilyNameAttribute as String) as CFSet
        guard let matched = CTFontDescriptorCreateMatchingFontDescriptor(descriptor, mandatory) else { return nil }
        return CTFontCreateWithFontDescriptor(matched, size, nil)
    }

    private static let cache = FaceCache()
}

private struct FaceKey: Hashable {
    var family: String
    var size: CGFloat
    var weight: Double
}

/// A face as made: nil when the family is missing, so it is not looked up again.
private struct Face {
    var font: Font?
}

/// The faces made so far, for any thread.
private final class FaceCache: @unchecked Sendable {
    private let lock = NSLock()
    private var faces: [FaceKey: Face] = [:]

    func face(for key: FaceKey) -> Face? {
        lock.lock()
        defer { lock.unlock() }
        return faces[key]
    }

    func keep(_ face: Face, for key: FaceKey) {
        lock.lock()
        defer { lock.unlock() }
        // A few sizes and weights of one family at a time: start again past that.
        if faces.count > 512 { faces.removeAll() }
        faces[key] = face
    }
}
