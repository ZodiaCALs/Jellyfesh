// The mark under the one that is chosen: the place in the sidebar, the rail, the bar or the tabs, a panel's tab, one of
// a few choices. There is one mark for all of them, and it glides from the old one to the new (docs/ui.md, "Movement").

import SwiftUI

/// Where a control's choices are, for its mark.
private struct MarkPlaces<ID: Hashable> {
    var choices: [ID: SwiftUI.Anchor<CGRect>] = [:]
    /// Of a list that scrolls: what it shows, and which of the choices are in it.
    var list: SwiftUI.Anchor<CGRect>?
    var listed: [ID] = []
}

private struct MarkPlacesKey<ID: Hashable>: PreferenceKey {
    static var defaultValue: MarkPlaces<ID> { MarkPlaces() }

    static func reduce(value: inout MarkPlaces<ID>, nextValue: () -> MarkPlaces<ID>) {
        let next = nextValue()
        value.choices.merge(next.choices) { _, new in new }
        if let list = next.list {
            value.list = list
            value.listed = next.listed
        }
    }
}

extension View {
    /// The mark can stand under this one, `id`.
    func markPlace<ID: Hashable>(_ id: ID) -> some View {
        anchorPreference(key: MarkPlacesKey<ID>.self, value: .bounds) { MarkPlaces(choices: [id: $0]) }
    }

    /// The choices `ids` are in this list, which scrolls: the mark, which lies outside it, shows no more of itself than
    /// the list shows of them.
    func markList<ID: Hashable>(_ ids: [ID]) -> some View {
        transformAnchorPreference(key: MarkPlacesKey<ID>.self, value: .bounds) { places, bounds in
            places.list = bounds
            places.listed = ids
        }
    }

    /// Draws `mark` behind this view, under the one that is `chosen` (none of them: no mark), and glides it there on
    /// `glide` when another is.
    func glidingMark<ID: Hashable, Mark: View>(at chosen: ID, on glide: Animation?,
                                               @ViewBuilder _ mark: @escaping () -> Mark) -> some View {
        backgroundPreferenceValue(MarkPlacesKey<ID>.self) { places in
            GlidingMark(places: places, chosen: chosen, glide: glide, mark: mark())
        }
        // They are this control's alone.
        .transformPreference(MarkPlacesKey<ID>.self) { $0 = MarkPlaces() }
    }
}

private struct GlidingMark<ID: Hashable, Mark: View>: View {
    var places: MarkPlaces<ID>
    var chosen: ID
    var glide: Animation?
    var mark: Mark

    var body: some View {
        GeometryReader { proxy in
            if let place = places.choices[chosen] {
                let frame = proxy[place]
                let list = places.listed.contains(chosen) ? places.list.map { proxy[$0] } : nil
                let gliding = mark
                    .frame(width: frame.width, height: frame.height)
                    .offset(x: frame.minX, y: frame.minY)
                    .animation(glide, value: chosen)
                if let list, !list.insetBy(dx: -1, dy: -1).contains(frame) {
                    gliding
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                        .mask(alignment: .topLeading) {
                            Rectangle()
                                .frame(width: list.width, height: list.height)
                                .offset(x: list.minX, y: list.minY)
                        }
                } else {
                    gliding
                }
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
