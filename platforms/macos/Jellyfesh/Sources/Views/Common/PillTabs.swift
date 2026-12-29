// Jellyfesh Web's pill tabs (ADR-0023): Settings' sections and, in narrow windows, the Library
// tab's places. A quiet capsule track (`line.fill`) with the chosen tab raised on Cloud with
// `shadow-1`; the tabs share the row while they fit, and the row scrolls sideways when they do not.

import SwiftUI

struct PillTabs<Value: Hashable>: View {
    struct Option: Identifiable {
        var value: Value
        var title: Text
        var id: Value { value }

        init(value: Value, title: LocalizedStringKey) {
            self.value = value
            self.title = Text(title)
        }

        /// A name shown as it is (a source's).
        init(value: Value, verbatim: String) {
            self.value = value
            self.title = Text(verbatim: verbatim)
        }
    }

    @Binding var selection: Value
    var options: [Option]
    /// What the tabs choose, for VoiceOver.
    var label: LocalizedStringKey

    var body: some View {
        ViewThatFits(in: .horizontal) {
            PillTabsRow(selection: $selection, options: options, stretch: true)
            ScrollingPillTabs(selection: $selection, options: options)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(label))
    }
}

/// Past the scrolling row's bounds, for the shadow of the chosen tab.
private let shadowRoom: CGFloat = Tokens.Space.s6
/// How far the row fades out at an end with more tabs.
private let tabsFade: CGFloat = Tokens.Space.s7

/// The tabs at their own widths in a row that scrolls sideways: the chosen one is brought into sight, and an end
/// with more of them past it fades out, as the app's lists do (FadingList).
private struct ScrollingPillTabs<Value: Hashable>: View {
    @Binding var selection: Value
    var options: [PillTabs<Value>.Option]

    @Environment(\.effects) private var effects
    @State private var more = ListOverflow()

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView(.horizontal) {
                PillTabsRow(selection: $selection, options: options, stretch: false)
                    .background {
                        GeometryReader { tabs in
                            let row = tabs.frame(in: .scrollView(axis: .horizontal))
                            let shown = tabs.bounds(of: .scrollView(axis: .horizontal)) ?? row
                            let overflow = ListOverflow(from: row.minX, to: row.maxX, length: shown.width)
                            Color.clear
                                .onChange(of: overflow, initial: true) { _, value in more = value }
                        }
                    }
            }
            .scrollIndicators(.never)
            // Cut off at the row's bounds, the chosen tab's shadow would square the track's round end.
            .scrollClipDisabled()
            .mask {
                HStack(spacing: 0) {
                    edge(faded: more.above, from: .trailing, to: .leading)
                    Color.black
                    edge(faded: more.below, from: .leading, to: .trailing)
                }
                .padding(-shadowRoom)
                .animation(Motion.unless(!effects.animates, Motion.hover), value: more)
            }
            .onChange(of: selection, initial: true) { _, chosen in
                withAnimation(Motion.unless(!effects.animates, Motion.move)) {
                    scroll.scrollTo(chosen, anchor: .center)
                }
            }
        }
    }

    /// Nothing shows past the row's bounds at an end that fades.
    private func edge(faded: Bool, from start: UnitPoint, to end: UnitPoint) -> some View {
        let past = Color.black.opacity(faded ? 0 : 1)
        return LinearGradient(stops: [Gradient.Stop(color: .black, location: 0),
                                      Gradient.Stop(color: past, location: tabsFade / (tabsFade + shadowRoom)),
                                      Gradient.Stop(color: past, location: 1)],
                              startPoint: start, endPoint: end)
            .frame(width: tabsFade + shadowRoom)
    }
}

/// One row of pill tabs: stretched to share the width, or at their own widths to scroll.
private struct PillTabsRow<Value: Hashable>: View {
    @Binding var selection: Value
    var options: [PillTabs<Value>.Option]
    var stretch: Bool

    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: Tokens.Space.s1) {
            ForEach(options) { option in
                PillTab(title: option.title, selected: option.value == selection, stretch: stretch) {
                    selection = option.value
                }
            }
        }
        .padding(Tokens.Space.s1)
        .background(Capsule().fill(palette[Tokens.Line.fill]))
    }
}

private struct PillTab: View {
    var title: Text
    var selected: Bool
    var stretch: Bool
    var action: () -> Void

    @Environment(\.palette) private var palette
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            title
                .lookFont(size: 14, weight: .semibold)
                .lineLimit(1)
                .fixedSize()
                .foregroundStyle(palette[selected || hovering ? Tokens.Ink.ink90 : Tokens.Ink.ink70])
                .padding(.horizontal, stretch ? Tokens.Space.s3 : Tokens.Space.s4)
                .frame(maxWidth: stretch ? .infinity : nil, minHeight: 36)
                .background {
                    if selected {
                        SegmentThumb()
                    }
                }
                .contentShape(Capsule())
                .contentShape(.focusEffect, Capsule())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}
