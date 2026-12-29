// What a view's buttons stand on (docs/ui.md, "Buttons"): on a page a pill has a surface of its own;
// on a card, a sheet or a notice, which is the surface already, a quiet fill with a soft edge; on Now
// Playing's stage, over the backdrop, Veil. A card says so for what is in it (`surfaceCard()`), a sheet
// at its root (`sheetGround()`), Now Playing at its own; no button needs to know where it is.

import SwiftUI

enum ButtonGround {
    case page
    case surface
    case stage
}

private struct ButtonGroundKey: EnvironmentKey {
    static let defaultValue = ButtonGround.page
}

extension EnvironmentValues {
    var buttonGround: ButtonGround {
        get { self[ButtonGroundKey.self] }
        set { self[ButtonGroundKey.self] = newValue }
    }
}

extension View {
    /// The content of a sheet: its buttons stand on the sheet.
    func sheetGround() -> some View {
        environment(\.buttonGround, .surface)
    }
}

/// A button's shape on its ground.
struct ButtonBase<S: InsettableShape>: ViewModifier {
    var shape: S
    /// Off for a button that is on: the accent's soft fill is its own.
    var filled = true
    /// The ground of a button that has the same one everywhere; nil takes the place's.
    var on: ButtonGround? = nil

    @Environment(\.buttonGround) private var place
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        switch on ?? place {
        case .page:
            // Its fill, edge and shadows are drawn as one: among neighbours that change (Play and
            // Shuffle, once an album's songs are in) a circle lost its fill and kept its shadow.
            content
                .surface(in: shape)
                .compositingGroup()
        case .surface:
            content
                .background(shape.fill(filled ? palette[Tokens.Ink.ink06] : Color.clear))
                .overlay(shape.strokeBorder(palette[Tokens.Line.lineSoft], lineWidth: 1))
        case .stage:
            content
                .glass(.veil, in: shape)
                .elevation(Tokens.Elevation.shadow1)
        }
    }
}
