// The field for Search, on its page and in the top bar (ADR-0050): the same words and keys in both,
// one of them in the window at a time (Router.searchInBar). Typing searches after a short pause,
// Return at once. Esc clears the field; in the top bar, where typing opened Search over the place
// shown, Esc in the empty field goes back there.

import SwiftUI

struct SearchField: View {
    /// Where the field is: on Search's page, or in the top bar.
    enum Place {
        case page, bar

        var height: CGFloat { self == .page ? 44 : PillSize.regular.height }
        var text: CGFloat { self == .page ? 17 : 13 }
    }

    var place: Place

    @Environment(SearchStore.self) private var search
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @FocusState private var focused: Bool

    var body: some View {
        @Bindable var search = search
        // The clear button's circle sits as far from the field's end as from its top.
        let inset = (place.height - CircleSize.small.side) / 2
        HStack(spacing: Tokens.Space.s2) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: place.text, weight: .medium))
                .foregroundStyle(palette[searchShown ? Tokens.Accent.accentText : Tokens.Ink.ink50])
            TextField("Songs, albums and artists", text: $search.text)
                .textFieldStyle(.plain)
                .lookFont(size: place.text)
                .focused($focused)
                .onSubmit(submit)
                .onExitCommand(perform: escape)
                .accessibilityLabel(Text("Search"))
            if search.isWaiting {
                ProgressView().controlSize(.small)
            }
            if !search.text.isEmpty {
                Button(action: clear) {
                    Image(systemName: "xmark")
                }
                .buttonStyle(IconButtonStyle(.small))
                .accessibilityLabel(Text("Clear Search"))
                .help(Text("Clear Search"))
            }
        }
        .padding(.leading, place == .page ? Tokens.Space.s4 : Tokens.Space.s3)
        .padding(.trailing, inset)
        .frame(height: place.height)
        .modifier(FieldGround(place: place, focused: focused))
        // A click anywhere in the capsule is a click in the field.
        .contentShape(Capsule())
        .onTapGesture { focused = true }
        .onChange(of: search.text) { _, text in
            search.textChanged()
            if place == .bar && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                router.openSearch()
            }
        }
        .onChange(of: router.searchFocusRequest, initial: true) { _, _ in
            // Search's page is there to type in; the bar's field waits to be asked.
            if router.takeSearchFocus() || place == .page {
                focused = true
            }
        }
    }

    /// The bar's field stands for Search among the places: its glyph takes the accent while Search
    /// is shown, as the shown place's does.
    private var searchShown: Bool {
        place == .bar && router.selection == .search
    }

    private func submit() {
        if place == .bar { router.openSearch() }
        search.search(search.text)
    }

    private func clear() {
        search.text = ""
        search.clear()
    }

    private func escape() {
        if !search.text.isEmpty {
            clear()
        } else if place == .bar {
            focused = false
            router.leaveSearch()
        }
    }
}

/// What the field stands on: on the page a surface of its own; in the bar, which is the surface, a
/// quiet fill, ringed while it has the focus.
private struct FieldGround: ViewModifier {
    var place: SearchField.Place
    var focused: Bool

    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        switch place {
        case .page:
            content.surface(in: Capsule())
        case .bar:
            content
                .background(Capsule().fill(palette[Tokens.Line.fill]))
                .overlay {
                    Capsule().strokeBorder(palette[focused ? Tokens.Accent.accent : Tokens.Line.lineSoft],
                                           lineWidth: focused ? 2 : 1)
                }
        }
    }
}
