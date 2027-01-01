// The rows of the lyrics' own look (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by one"), one set of them for
// two places: the menu over Now Playing, and Settings › Appearance › Lyrics. What they do is LyricsLookEditor's. The
// menu's rows are closer together, without lines between those of a group, and the keyboard goes from row to row.

import SwiftUI

struct LyricsLookRows: View {
    enum Place {
        case menu, settings
    }

    var place: Place
    /// The row the keyboard is at, in the menu.
    var at: LyricsLookRow?

    @Environment(SettingsStore.self) private var settings
    @Environment(LookStore.self) private var look
    @Environment(ProStore.self) private var pro
    @Environment(LyricsStore.self) private var lyrics
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @State private var installed: [String] = []

    private var inMenu: Bool { place == .menu }
    private var editor: LyricsLookEditor {
        LyricsLookEditor(settings: settings, look: look, pro: pro, tries: !inMenu)
    }

    var body: some View {
        let current = settings.current
        VStack(alignment: .leading, spacing: 0) {
            size(Double(current.lyricsScale))
            line
            font(current.lyricsFont ?? LyricsFontChoice.same)
            line
            weight
            line
            colour
            SettingsDivider()
                .padding(.vertical, inMenu ? Tokens.Space.s2 : 0)
            words(current)
            SettingsDivider()
                .padding(.vertical, inMenu ? Tokens.Space.s2 : 0)
            alignment(current.lyricsAlign)
            line
            toggle(.translations, "Show Translations",
                   help: "A line in another language under each lyric line, when the lyrics have one.")
            line
            toggle(.romanization, "Show Romanization", help: "How each line reads in Latin letters, when the lyrics have it.")
            line
            toggle(.gradual, "Gradual Change",
                   help: "Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.")
            if inMenu, current.hasOwnLyricsLook {
                reset
                    .transition(Passing { effects.moves.row })
            }
        }
        .animation(effects.moves.rows, value: LyricsLookRow.shown(current))
        // The panel for a colour of one's own goes with what opened it.
        .onDisappear { ColourPanel.shared.close() }
    }

    /// Between the rows of a group, where a card has them.
    @ViewBuilder private var line: some View {
        if !inMenu { SettingsDivider() }
    }

    // MARK: Size and type

    private func size(_ scale: Double) -> some View {
        let says: (Double) -> String = { $0.formatted(.percent.precision(.fractionLength(0))) }
        return wide(.size, "Lyrics Size", value: Text(verbatim: says(scale))) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: "A")
                    .font(.system(size: 11, weight: .semibold))
                    .accessibilityHidden(true)
                StepSlider(label: String(localized: "Lyrics Size"), value: scale,
                           range: Double(LyricsScale.range.lowerBound)...Double(LyricsScale.range.upperBound),
                           step: Double(LyricsScale.step), home: Double(LyricsScale.own), says: says) { scale in
                    editor.change { $0.lyricsScale = LyricsScale.kept(Float(scale)) }
                }
                .frame(width: inMenu ? nil : 200)
                Text(verbatim: "A")
                    .font(.system(size: 17, weight: .semibold))
                    .accessibilityHidden(true)
                if !inMenu {
                    Text(verbatim: says(scale))
                        .lookFont(size: 13, weight: .semibold)
                        .monospacedDigit()
                        .frame(minWidth: 44, alignment: .trailing)
                        .accessibilityHidden(true)
                }
            }
            .foregroundStyle(palette[Tokens.Ink.ink70])
        }
    }

    @ViewBuilder private func font(_ value: String) -> some View {
        let presets = LyricsFontChoice.presets
        let choose: (String) -> Void = { chosen in
            editor.change { $0.lyricsFont = LyricsFontChoice.setting(chosen) }
        }
        if inMenu {
            VStack(alignment: .leading, spacing: 0) {
                SettingsRow("Font") {
                    FontButton(shown: FontChoices.title(of: value, presets: presets), value: value,
                               symbol: "chevron.right") {
                        router.lyricsLook = .fonts
                    }
                    .accessibilityLabel(Text("Font"))
                    // A font's name may take what its label leaves.
                    .layoutPriority(1)
                }
                FontMissing(value: value, presets: presets, installed: installed)
            }
            .modifier(MenuRow(row: .font, at: at))
            .task { installed = await InstalledFonts.all() }
        } else {
            FontPickerRow(title: Text("Font"), help: nil, presets: presets, value: value, choose: choose)
        }
    }

    private var weight: some View {
        let shown = look.state.lyricsWeight
        return SettingsRow("Weight") {
            HStack(spacing: Tokens.Space.s2) {
                badge
                ChoiceMenu(label: Text("Weight"),
                           selection: Binding(get: { shown }, set: { editor.choose(weight: $0) }),
                           chosen: Text(verbatim: shown.title), size: inMenu ? .small : .regular) {
                    ForEach(LookLyricsWeight.allCases, id: \.self) { weight in
                        Text(verbatim: weight.title).tag(weight)
                    }
                }
            }
        }
        .modifier(MenuRow(row: .weight, at: at))
    }

    private var colour: some View {
        let shown = look.state.lyricsHighlight
        return wide(.colour, "Colour", badged: true, value: Text(verbatim: LyricsColours.name(of: shown))) {
            LyricsSwatches(shown: shown, side: inMenu ? 20 : 24, cell: inMenu ? nil : 34) { colour in
                editor.choose(colour: colour)
            } chooseOwn: {
                guard editor.mayChooseWithPro() else { return }
                ColourPanel.shared.open(at: (shown.rgba(in: palette) ?? 0) >> 8) { rgb in
                    editor.choose(colour: .custom(rgb: rgb))
                }
            }
        }
    }

    /// Jellyfesh Pro's, while it is not active.
    @ViewBuilder private var badge: some View {
        if !pro.isActive { ProBadge() }
    }

    // MARK: Words one by one

    @ViewBuilder private func words(_ current: AppSettings) -> some View {
        toggle(.wordByWord, "Word by Word",
               help: "Words light as they are sung, when the lyrics have their times.", explains: true)
        if current.wordByWord {
            VStack(alignment: .leading, spacing: 0) {
                line
                toggle(.wordsRise, "Words Rise")
                line
                toggle(.longNotesGrow, "Long Notes Grow")
                line
                if !current.wordEstimate, lyrics.linesOnly {
                    SettingsNote(text: Text("This song’s lyrics have times for lines only."))
                }
                toggle(.estimate, "Estimate the Words",
                       help: "For lyrics with times for lines only. The words may not match the singing.", explains: true)
            }
            .padding(.leading, Tokens.Space.s4)
            .transition(Passing(grows: true, most: 1) { effects.moves.row })
        }
    }

    /// A switch. In the menu only what needs it is explained under its name (`explains`), the others where they are
    /// pointed at.
    @ViewBuilder private func toggle(_ row: LyricsLookRow, _ title: LocalizedStringKey, help: LocalizedStringKey? = nil,
                                     explains: Bool = false) -> some View {
        if let flag = row.flag {
            let isOn = Binding(get: { settings.current[keyPath: flag] },
                               set: { on in editor.change { $0[keyPath: flag] = on } })
            if inMenu, !explains, let help {
                SettingsToggleRow(title, isOn: isOn)
                    .help(Text(help))
                    .modifier(MenuRow(row: row, at: at))
            } else {
                SettingsToggleRow(title, help: help, isOn: isOn)
                    .modifier(MenuRow(row: row, at: at))
            }
        }
    }

    // MARK: The rest

    private func alignment(_ chosen: LyricsAlignOption) -> some View {
        SettingsRow("Lyrics Alignment") {
            SegmentedControl<LyricsAlignOption>(
                selection: Binding(get: { chosen }, set: { value in editor.change { $0.lyricsAlign = value } }),
                options: [
                    .init(value: .start, title: "Start"),
                    .init(value: .center, title: "Centre"),
                ],
                label: "Lyrics Alignment",
                size: inMenu ? .small : .regular
            )
        }
        .modifier(MenuRow(row: .alignment, at: at))
    }

    private var reset: some View {
        Button("Reset to Defaults") {
            _ = editor.press(.reset)
        }
        .buttonStyle(.pillSmall)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.top, Tokens.Space.s2)
        .modifier(MenuRow(row: .reset, at: at))
    }

    /// A row whose control needs the menu's whole width, with what is chosen beside its name there.
    @ViewBuilder private func wide(_ row: LyricsLookRow, _ title: LocalizedStringKey, badged: Bool = false, value: Text,
                                   @ViewBuilder control: () -> some View) -> some View {
        if inMenu {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                HStack(spacing: Tokens.Space.s2) {
                    Text(title)
                        .lookFont(size: 13, weight: .semibold)
                        .foregroundStyle(palette[Tokens.Ink.ink90])
                    Spacer(minLength: Tokens.Space.s2)
                    if badged { badge }
                    value
                        .lookFont(size: 12)
                        .monospacedDigit()
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                        .lineLimit(1)
                }
                control()
            }
            .padding(.vertical, Tokens.Space.s2)
            .modifier(MenuRow(row: row, at: at))
        } else {
            SettingsRow(title) {
                HStack(spacing: Tokens.Space.s2) {
                    if badged { badge }
                    control()
                }
            }
        }
    }
}

/// A row of the menu, with a ring while the keyboard is at it.
private struct MenuRow: ViewModifier {
    var row: LyricsLookRow
    var at: LyricsLookRow?

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    func body(content: Content) -> some View {
        content
            .overlay {
                if row == at {
                    RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rMd), style: .continuous)
                        .strokeBorder(palette[Tokens.Accent.accentText], lineWidth: 2)
                        .padding(.horizontal, -Tokens.Space.s2)
                        .allowsHitTesting(false)
                }
            }
            .id(row)
    }
}

/// The colours the words already sung may have: the artwork's, the accent's, eight more and one of the person's own.
private struct LyricsSwatches: View {
    var shown: LookHighlight
    /// The circles' size.
    var side: CGFloat
    /// The room each has; nil: they share the width there is.
    var cell: CGFloat?
    var choose: (LookHighlight) -> Void
    var chooseOwn: () -> Void

    @Environment(PlaybackStore.self) private var playback
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    private enum Swatch: Hashable {
        case offered(LookHighlight)
        case own
    }

    var body: some View {
        let isOwn = LyricsColours.isOwn(shown)
        HStack(spacing: 0) {
            ForEach(LyricsColours.offered, id: \.self) { colour in
                swatch(.offered(colour), name: LyricsColours.name(of: colour), chosen: colour == shown, choose: { choose(colour) }) {
                    if colour == .artwork {
                        // The cover itself: what it gives the lyrics is the page's ink in its tone.
                        ArtworkView(source: playback.playing?.artwork, size: side, cornerRadius: side / 2)
                    } else {
                        Circle().fill(colour.ink(in: palette))
                    }
                }
            }
            swatch(.own, name: String(localized: "Custom Colour…"), chosen: isOwn, choose: chooseOwn) {
                Circle()
                    .fill(AngularGradient(colors: AccentChoices.hueTrack(dark: palette.isDark).map { Color(rgba: $0) },
                                          center: .center))
                    .overlay {
                        if isOwn {
                            Circle()
                                .fill(shown.ink(in: palette))
                                .padding(4)
                        }
                    }
            }
        }
        .glidingMark(at: isOwn ? Swatch.own : .offered(shown), on: effects.moves.choice) {
            Circle()
                .strokeBorder(palette[Tokens.Ink.ink90], lineWidth: 2)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Colour"))
    }

    private func swatch(_ id: Swatch, name: String, chosen: Bool, choose: @escaping () -> Void,
                        @ViewBuilder face: () -> some View) -> some View {
        Button(action: choose) {
            face()
                .frame(width: side, height: side)
                .clipShape(Circle())
                // White on a light menu, and black on a dark one, still have an edge.
                .overlay(Circle().strokeBorder(palette[Tokens.Line.line], lineWidth: 1))
                .padding(3)
                .markPlace(id)
                .frame(width: cell, height: cell ?? side + 8)
                .frame(maxWidth: cell == nil ? .infinity : nil)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .accessibilityLabel(Text(verbatim: name))
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
        .help(Text(verbatim: name))
    }
}
