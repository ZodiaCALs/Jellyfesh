// What gives way under the pointer, and the symbols that answer a click (docs/ui.md, "Movement"): a button or a cover that
// is held down, a heart that is given.

import SwiftUI

extension View {
    /// A button or a cover gives way a little while it is held down, and springs back.
    func pressed(_ down: Bool) -> some View {
        modifier(Pressed(down: down))
    }
}

extension Moves {
    /// A symbol that was clicked, a heart or a tick, answers: it grows past its size and springs back as it is
    /// `given`, and shrinks first as it is taken away. `scale` is the symbol's. Only for the person's own clicks: a mark
    /// that changes otherwise only changes.
    @MainActor
    func answer(_ given: Bool, _ scale: Binding<CGFloat>) {
        guard let pop else { return }
        withAnimation(pop.out) {
            scale.wrappedValue = given ? pop.given : pop.taken
        } completion: {
            withAnimation(pop.back) { scale.wrappedValue = 1 }
        }
    }

    /// How the symbol becomes its other shape meanwhile.
    var answerShape: ContentTransition { pop == nil && movement != .none ? .opacity : .identity }
}

private struct Pressed: ViewModifier {
    var down: Bool
    @Environment(\.effects) private var effects

    func body(content: Content) -> some View {
        let press = effects.moves.press
        content.animation(press.move) { $0.scaleEffect(down ? press.scale : 1) }
    }
}

/// A button or a cover that only gives way: it draws nothing of its own.
struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.pressed(configuration.isPressed)
    }
}

/// A symbol that becomes another one where it stands: Play and Pause, Repeat and Repeat One, a speaker that is muted.
struct ChangingSymbol: View {
    var name: String
    @Environment(\.effects) private var effects

    var body: some View {
        Image(systemName: name)
            .contentTransition(effects.moves.shapeChange)
            .animation(effects.moves.shapes, value: name)
    }
}

/// The heart of the song on Now Playing: a round button, filled while the song is a favourite.
struct HeartButton: View {
    var given: Bool
    var give: (Bool) -> Void

    @Environment(\.effects) private var effects
    @State private var scale: CGFloat = 1

    var body: some View {
        let moves = effects.moves
        let words = given ? Text("Remove from Favourites") : Text("Add to Favourites")
        Button {
            moves.answer(!given, $scale)
            withAnimation(moves.shapes) { give(!given) }
        } label: {
            Image(systemName: given ? "heart.fill" : "heart")
                .contentTransition(moves.answerShape)
                .scaleEffect(scale)
        }
        .buttonStyle(ToggleButtonStyle(isOn: given))
        .accessibilityLabel(words)
        .help(words)
    }
}
