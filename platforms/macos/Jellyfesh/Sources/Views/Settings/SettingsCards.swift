// Settings drawn as Jellyfesh Web draws them (ADR-0023, docs/ui.md "Settings"; Luminous): each
// group a card of the Mist tint with `r-2xl` corners and `shadow-1` (`surfaceCard`), its heading
// inside; rows of a label with a line of help and the control at the end, at least 60 pt high,
// hairlines between them. A section's cards scroll under the page's title and tabs. A plugin is a row
// that opens (SettingsDisclosureStyle), with its settings as rows under it. The plugin guide's sheet
// has the same cards.

import SwiftUI

/// A section's groups, one under another, in Settings' column. The list is as wide as the page, so it scrolls
/// under the pointer anywhere and its bar stands at the window's edge.
struct SettingsCardsColumn<Content: View>: View {
    /// The card (by its `id`) that the section opens at, in place of its top.
    var opensAt: String?
    @ViewBuilder var content: Content
    @Environment(\.look) private var look

    var body: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s5) {
                    content
                }
                .frame(maxWidth: SettingsPage.readingWidth, alignment: .leading)
                // In line with the title over them.
                .padding(.horizontal, look.spacing(Tokens.Space.s7))
                .padding(.top, Tokens.Space.s5)
                .padding(.bottom, Tokens.Space.s7)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .clearScrollTrack()
            .task(id: opensAt) {
                // Once the cards have their places.
                guard let opensAt, (try? await Task.sleep(for: .milliseconds(50))) != nil else { return }
                reader.scrollTo(opensAt, anchor: .center)
            }
        }
    }
}

/// A group: its heading (with an optional control at its end, such as Install from File…) and an
/// optional note, then its rows, in a Mist card.
struct SettingsCard<Content: View, Accessory: View>: View {
    var title: Text?
    /// A picture before the heading.
    var symbol: String?
    var note: Text?
    @ViewBuilder var accessory: Accessory
    @ViewBuilder var content: Content

    @Environment(\.palette) private var palette

    init(title: LocalizedStringKey?, note: Text?, @ViewBuilder accessory: () -> Accessory,
         @ViewBuilder content: () -> Content) {
        self.init(heading: title.map { Text($0) }, note: note, accessory: accessory, content: content)
    }

    init(heading: Text?, symbol: String? = nil, note: Text?, @ViewBuilder accessory: () -> Accessory,
         @ViewBuilder content: () -> Content) {
        title = heading
        self.symbol = symbol
        self.note = note
        self.accessory = accessory()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            if let title {
                HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s3) {
                    HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s2) {
                        if let symbol {
                            Image(systemName: symbol)
                                .imageScale(.medium)
                                .accessibilityHidden(true)
                        }
                        title
                            .accessibilityAddTraits(.isHeader)
                    }
                    .typography(Tokens.TypeRoles.section)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    Spacer(minLength: 0)
                    accessory
                }
            }
            if let note {
                note
                    .lookFont(size: 13)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
            VStack(alignment: .leading, spacing: 0) {
                content
            }
        }
        // Rows alone stand in the card's middle.
        .padding(.top, title == nil && note == nil ? Tokens.Space.s2 : Tokens.Space.s5)
        .padding(.horizontal, Tokens.Space.s6)
        .padding(.bottom, Tokens.Space.s2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .surfaceCard()
    }
}

extension SettingsCard where Accessory == EmptyView {
    init(title: LocalizedStringKey? = nil, note: Text? = nil, @ViewBuilder content: () -> Content) {
        self.init(title: title, note: note, accessory: { EmptyView() }, content: content)
    }
}

private struct CompactRowsKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Rows in a menu of the app's own (the lyrics'): closer together than a card's, and in smaller type.
    var compactRows: Bool {
        get { self[CompactRowsKey.self] }
        set { self[CompactRowsKey.self] = newValue }
    }
}

/// A row: its label and a line of help, and its control at the end; or under them, `stacked`, and
/// where the card is too narrow for a wide control beside its label (a small window, long words). A row
/// without a label is the card's one setting, which the heading names.
struct SettingsRow<Control: View>: View {
    var title: Text?
    var help: Text?
    /// The control goes under the label, the width of the card (sliders, pictures, lists).
    var stacked = false
    @ViewBuilder var control: Control

    @Environment(\.palette) private var palette
    @Environment(\.compactRows) private var compact

    var body: some View {
        let under = compact ? Tokens.Space.s2 : Tokens.Space.s3
        Group {
            if stacked {
                VStack(alignment: .leading, spacing: under) {
                    label
                    control
                }
            } else {
                LabelAndControl(labelWidth: compact ? 96 : 160, beside: Tokens.Space.s3, under: under) {
                    label
                    HStack(spacing: Tokens.Space.s3) { control }
                }
            }
        }
        .padding(.vertical, compact ? Tokens.Space.s1 : Tokens.Space.s3)
        .frame(minHeight: compact ? 36 : 60)
    }

    private var label: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let title {
                title
                    .lookFont(size: compact ? 13 : 15, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
            }
            if let help {
                help
                    .lookFont(size: compact ? 12 : 13)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// A label with its control at the end of the row, or under it where the label would keep less than `labelWidth`. One
/// layout of the two, and not two to choose between: a section of Settings has dozens of rows, all made as it opens.
private struct LabelAndControl: Layout {
    /// The least room the label keeps beside the control.
    var labelWidth: CGFloat
    var beside: CGFloat
    var under: CGFloat

    /// The two in a row of a width: how large each is, and what it was offered.
    struct Sizes {
        var width: CGFloat?
        var besides = true
        var label = CGSize.zero
        var control = CGSize.zero
        var offers = (label: ProposedViewSize.unspecified, control: ProposedViewSize.unspecified)
    }

    func makeCache(subviews: Subviews) -> Sizes? { nil }

    private func measure(_ width: CGFloat?, _ subviews: Subviews, _ cache: inout Sizes?) -> Sizes {
        if let known = cache, known.width == width { return known }
        var sizes = Sizes(width: width)
        let own = subviews[1].sizeThatFits(.unspecified)
        // Without an end it is as wide as the two are.
        let finite = width.flatMap { $0.isFinite ? $0 : nil } ?? labelWidth + beside + own.width
        let room = max(finite - beside, 0)
        sizes.besides = labelWidth + own.width <= room + 0.01
        // Beside the label a control has its own width, and one that stretches half of the row.
        sizes.offers.control.width = sizes.besides ? max(own.width, room / 2) : room + beside
        sizes.control = subviews[1].sizeThatFits(sizes.offers.control)
        sizes.offers.label.width = sizes.besides ? room - sizes.control.width : room + beside
        sizes.label = subviews[0].sizeThatFits(sizes.offers.label)
        cache = sizes
        return sizes
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Sizes?) -> CGSize {
        let sizes = measure(proposal.width, subviews, &cache)
        let width = proposal.width ?? labelWidth + beside + sizes.control.width
        return CGSize(width: width, height: sizes.besides ? max(sizes.label.height, sizes.control.height)
            : sizes.label.height + under + sizes.control.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Sizes?) {
        let sizes = measure(bounds.width, subviews, &cache)
        if sizes.besides {
            subviews[0].place(at: CGPoint(x: bounds.minX, y: bounds.midY - sizes.label.height / 2), proposal: sizes.offers.label)
            subviews[1].place(at: CGPoint(x: bounds.maxX - sizes.control.width, y: bounds.midY - sizes.control.height / 2),
                              proposal: sizes.offers.control)
        } else {
            subviews[0].place(at: bounds.origin, proposal: sizes.offers.label)
            subviews[1].place(at: CGPoint(x: bounds.minX, y: bounds.minY + sizes.label.height + under),
                              proposal: sizes.offers.control)
        }
    }
}

extension SettingsRow {
    init(_ title: LocalizedStringKey, help: LocalizedStringKey? = nil, stacked: Bool = false,
         @ViewBuilder control: () -> Control) {
        self.init(title: Text(title), help: help.map { Text($0) }, stacked: stacked, control: control)
    }
}

/// A switch row: the label and its help, and the switch at the end, after the Pro badge of a switch that
/// needs Jellyfesh Pro while Pro is inactive.
struct SettingsToggleRow: View {
    var title: Text
    var help: Text?
    var badged: Bool
    @Binding var isOn: Bool
    @Environment(\.compactRows) private var compact

    init(_ title: LocalizedStringKey, help: LocalizedStringKey? = nil, badged: Bool = false, isOn: Binding<Bool>) {
        self.init(title: Text(title), help: help.map { Text($0) }, badged: badged, isOn: isOn)
    }

    init(title: Text, help: Text?, badged: Bool = false, isOn: Binding<Bool>) {
        self.title = title
        self.help = help
        self.badged = badged
        _isOn = isOn
    }

    var body: some View {
        SettingsRow(title: title, help: help) {
            HStack(spacing: Tokens.Space.s2) {
                if badged {
                    ProBadge()
                }
                Toggle(isOn: $isOn) {
                    title
                }
                .toggleStyle(.switch)
                .controlSize(compact ? .small : .regular)
                .labelsHidden()
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// The hairline between two rows of a card.
struct SettingsDivider: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Rectangle()
            .fill(palette[Tokens.Line.lineSoft])
            .frame(height: 1)
            .accessibilityHidden(true)
    }
}

/// Rows of the same kind, one under another with hairlines between them.
struct SettingsRows<Item: Identifiable, Row: View>: View {
    var items: [Item]
    @ViewBuilder var row: (Item) -> Row
    @Environment(\.effects) private var effects

    init(_ items: [Item], @ViewBuilder row: @escaping (Item) -> Row) {
        self.items = items
        self.row = row
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(items) { item in
                VStack(alignment: .leading, spacing: 0) {
                    if item.id != items.first?.id {
                        SettingsDivider()
                    }
                    row(item)
                }
                .transition(Passing(grows: true, most: 1) { effects.moves.row })
            }
        }
        .rowsGlide(items.map(\.id))
    }
}

/// Words among the rows of a card, as wide as it is.
struct SettingsNote: View {
    var text: Text
    @Environment(\.palette) private var palette
    @Environment(\.compactRows) private var compact

    var body: some View {
        text
            .lookFont(size: compact ? 12 : 13)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, Tokens.Space.s2)
    }
}

/// A heading among the rows of a card (the groups of a plugin's settings).
struct SettingsHeading: View {
    var title: Text
    @Environment(\.palette) private var palette

    var body: some View {
        title
            .lookFont(size: 13, weight: .semibold)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .padding(.top, Tokens.Space.s5)
            .padding(.bottom, Tokens.Space.s1)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A plugin or a service at the start of a row: its picture, its name and a line about it.
struct SettingsItemLabel: View {
    var plugin: SourcePlugin?
    var name: String
    var detail: String?
    @Environment(\.palette) private var palette

    static let iconSide: CGFloat = 28

    var body: some View {
        HStack(spacing: Tokens.Space.s3) {
            PluginIcon(plugin: plugin, size: Self.iconSide)
            VStack(alignment: .leading, spacing: 1) {
                Text(name)
                    .lookFont(size: 15, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                if let detail, !detail.isEmpty {
                    Text(detail)
                        .lookFont(size: 13)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .multilineTextAlignment(.leading)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

/// A row that opens: a click anywhere on it, and what it has comes under it, in line with its words.
struct SettingsDisclosureStyle: DisclosureGroupStyle {
    /// Where the row's words start: after a plugin's picture.
    var indent = SettingsItemLabel.iconSide + Tokens.Space.s3

    func makeBody(configuration: Configuration) -> some View {
        SettingsDisclosureBody(configuration: configuration, indent: indent)
    }
}

extension DisclosureGroupStyle where Self == SettingsDisclosureStyle {
    static var settings: SettingsDisclosureStyle { SettingsDisclosureStyle() }
}

private struct SettingsDisclosureBody: View {
    let configuration: DisclosureGroupStyleConfiguration
    let indent: CGFloat
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button {
                withAnimation(effects.moves.rows) {
                    configuration.isExpanded.toggle()
                }
            } label: {
                HStack(spacing: Tokens.Space.s3) {
                    configuration.label
                    Spacer(minLength: 0)
                    SettingsChevron()
                        .rotationEffect(.degrees(configuration.isExpanded ? 90 : 0))
                }
                .padding(.vertical, Tokens.Space.s2)
                .frame(minHeight: 60)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            // The system's own, for VoiceOver: a disclosure that is open or closed.
            .accessibilityRepresentation {
                DisclosureGroup(isExpanded: configuration.$isExpanded) {
                    EmptyView()
                } label: {
                    configuration.label
                }
                .disclosureGroupStyle(.automatic)
            }
            if configuration.isExpanded {
                VStack(alignment: .leading, spacing: 0) {
                    configuration.content
                }
                .padding(.leading, indent)
                .padding(.bottom, Tokens.Space.s2)
                .transition(Passing { effects.moves.row })
            }
        }
    }
}

/// The chevron at the end of a row that opens something.
struct SettingsChevron: View {
    @Environment(\.palette) private var palette

    var body: some View {
        Image(systemName: "chevron.right")
            .font(.system(size: 11, weight: .semibold))
            .foregroundStyle(palette[Tokens.Ink.ink50])
            .accessibilityHidden(true)
    }
}
