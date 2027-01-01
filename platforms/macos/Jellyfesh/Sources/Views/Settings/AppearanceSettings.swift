// Settings › Appearance (docs/design-controls.md, "v0.0.4"), as the web's cards (SettingsCards): the
// theme with small previews; the accent colour (follow the artwork, ten swatches or a custom hue
// on a hue track); transparency from Solid to Clear with a live preview, and from v0.1.1 the glass
// style (ADR-0039, Jellyfesh Pro); Reduce motion and transparency; where the places are and how Home
// shows its music (ADR-0050); the Now Playing background with previews, Fluid (Pro) and its motion
// among them; the lyrics' size, alignment, translation, romanization and gradual change (ADR-0051), the
// lyrics bar and Desktop Lyrics (ADR-0022 §6); the mini player (ADR-0026 §4, ADR-0049); the app icon (ADR-0017); how
// much the app moves (ADR-0056) with the opening animation (ADR-0047); the language (ADR-0055); and Customize…, which
// opens Settings › Extensions › Customize (ADR-0020). Every look is tried on the whole app first (TrySettings, ADR-0046), sliders while they
// move, and Settings' trial bar keeps or undoes it; leaving the section undoes what was not kept.
// Reduce Motion and Transparency, Desktop Lyrics, the mini player, the app icon, the animations and the
// language apply at once (SetSettings; the language is the system's to keep).

import SwiftUI

struct AppearanceSettings: View {
    @Environment(AppModel.self) private var model
    @Environment(ProStore.self) private var pro
    @Environment(SettingsStore.self) private var settings
    @Environment(ThemeStore.self) private var theme
    @Environment(LookStore.self) private var look
    @Environment(TrialStore.self) private var trial
    @Environment(OpeningStore.self) private var opening
    @Environment(LanguageStore.self) private var language
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects
    @State private var hueDraft: Double?
    @State private var transparencyDraft: Double?
    /// When a slider last tried its value while it moved: at most every 80 ms (ADR-0046).
    @State private var lastLiveTry = Date.distantPast

    var body: some View {
        SettingsCardsColumn(opensAt: language.reveals ? LanguageCard.id : nil) {
            themeCard
            accentCard
            transparencyCard
            layoutCard
            backdropCard
            lyricsCard
            miniPlayerCard
            appIconCard
            animationsCard
            LanguageCard()
                .id(LanguageCard.id)
            customizeCard
        }
        // Another section, another page or the window closing: looks tried here and not kept go.
        .onDisappear {
            trial.leave()
            language.reveals = false
        }
    }

    private var themeCard: some View {
        let current = settings.current
        return SettingsCard(title: "Theme", note: Text("Light, dark, or the same as macOS.")) {
            ThemeChoices(selection: current.appearance) { value in settings.tryLooks { $0.appearance = value } }
                .padding(.vertical, Tokens.Space.s3)
        }
    }

    private var accentCard: some View {
        let current = settings.current
        return SettingsCard(title: "Accent Colour") {
            SettingsToggleRow("Follow the Artwork", help: "The colour of buttons, selections and the Misty field.",
                              isOn: Binding(
                                  get: { current.hueSource == .artwork },
                                  set: { follow in
                                      // Turning it off keeps the colour shown now.
                                      let source: HueSourceOption = follow ? .artwork
                                          : .fixed(hue: AccentChoices.normalize(theme.hue))
                                      settings.tryLooks { $0.hueSource = source }
                                  }
                              ))
            if case .fixed(let hue) = current.hueSource {
                SettingsDivider()
                AccentSwatches(selected: AccentChoices.swatchIndex(current.hueSource)) { swatch in
                    hueDraft = nil
                    settings.tryLooks { $0.hueSource = .fixed(hue: swatch) }
                }
                .padding(.vertical, Tokens.Space.s2)
                SettingsDivider()
                SettingsRow("Custom") {
                    HStack(spacing: Tokens.Space.s3) {
                        // The hue is tried while the thumb moves (ADR-0046).
                        HueSlider(hue: Binding(get: { hueDraft ?? Double(hue) }, set: { value in
                            hueDraft = value
                            let fixed = AccentChoices.normalize(Float(value))
                            tryWhileMoving { $0.hueSource = .fixed(hue: fixed) }
                        })) { value in
                            let fixed = AccentChoices.normalize(Float(value))
                            settings.tryLooks { $0.hueSource = .fixed(hue: fixed) }
                            hueDraft = nil
                            lastLiveTry = .distantPast
                        }
                        AccentPreview(hue: Float(hueDraft ?? Double(hue)))
                    }
                }
            }
        }
    }

    private var transparencyCard: some View {
        let current = settings.current
        return SettingsCard(title: "Transparency", note: Text("How much of the background shows through the glass.")) {
            let transparency = transparencyDraft ?? Double(current.transparency)
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s3) {
                    Text("Solid")
                        .lookFont(size: 13)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                    // Transparency is tried while the slider moves (ADR-0046).
                    Slider(value: Binding(get: { transparency }, set: { value in
                               transparencyDraft = value
                               tryWhileMoving { $0.transparency = Float(value) }
                           }),
                           in: 0...1, step: 0.05,
                           onEditingChanged: { editing in
                               if !editing, let value = transparencyDraft {
                                   settings.tryLooks { $0.transparency = Float(value) }
                                   transparencyDraft = nil
                                   lastLiveTry = .distantPast
                               }
                           })
                    .accessibilityLabel(Text("Transparency"))
                    Text(String(localized: "Appearance.Transparency.Clear", defaultValue: "Clear",
                                comment: "The clear end of the Transparency slider (glass, not erase)"))
                        .lookFont(size: 13)
                        .foregroundStyle(palette[Tokens.Ink.ink70])
                    Text(transparency, format: .percent.precision(.fractionLength(0)))
                        .lookFont(size: 13, weight: .semibold)
                        .monospacedDigit()
                        .frame(minWidth: 44, alignment: .trailing)
                }
                TransparencyPreview(transparency: transparency, reduceEffects: current.reduceEffects)
            }
            .padding(.vertical, Tokens.Space.s3)
            SettingsDivider()
            glassStyleRow
            SettingsDivider()
            panelMaterialRow
            SettingsDivider()
            SettingsToggleRow("Reduce Motion and Transparency",
                              help: "Solid surfaces instead of glass, and short fades instead of movement.",
                              isOn: Binding(get: { current.reduceEffects }, set: { settings.setReduceEffects($0) }))
        }
    }

    /// Glass Style (ADR-0039, Jellyfesh Pro): a recipe over every glass grade, which the preview
    /// above draws as the look carries it. Without Pro a style is tried all the same (ADR-0046):
    /// keeping one other than Standard opens the Pro sheet. Solid glass has no style to change.
    private var glassStyleRow: some View {
        SettingsRow("Glass Style",
                    help: "How glass looks everywhere: Standard is Misty’s; the others change its blur, tint and colour.") {
            HStack(spacing: Tokens.Space.s2) {
                if !pro.isActive {
                    ProBadge()
                }
                ChoiceMenu(label: Text("Glass Style"),
                           selection: Binding(get: { settings.current.glassStyle }, set: { style in
                               settings.tryLooks { $0.glassStyle = style }
                           }),
                           chosen: Text(settings.current.glassStyle.title)) {
                    ForEach(GlassStyleOption.allCases, id: \.self) { style in
                        Text(style.title).tag(style)
                    }
                }
                .disabled(effects.solidGlass)
            }
        }
    }

    /// What menus and popovers open on: Solid or Frosted; solid, and not to be changed, while
    /// glass is (Reduce Transparency, Increase Contrast, Low Power Mode, Reduce Motion and
    /// Transparency, or a Transparency of 0 %).
    private var panelMaterialRow: some View {
        let help: LocalizedStringKey = effects.solidGlass
            ? "Menus and popovers stay solid while transparency is reduced."
            : "Menus and popovers open on a solid surface. Frosted lets the page show faintly through them."
        return SettingsRow("Panel Material", help: help) {
            SegmentedControl<PanelMaterial>(
                selection: Binding(get: { settings.current.panelMaterial },
                                   set: { value in settings.tryLooks { $0.panelMaterial = value } }),
                options: PanelMaterial.allCases.map { .init(value: $0, verbatim: $0.title) },
                label: "Panel Material"
            )
            .disabled(effects.solidGlass)
        }
    }

    /// Where the places are in a wide window, and how Home shows its music (ADR-0050).
    private var layoutCard: some View {
        let current = settings.current
        return SettingsCard(title: "Layout") {
            SettingsRow("Navigation", help: "Where the places are in a wide window.") {
                NavigationChoices(selection: current.navigation) { value in
                    settings.tryLooks { $0.navigation = value }
                }
            }
            SettingsDivider()
            SettingsRow("Home", help: "Compact shows more of your music at once.") {
                SegmentedControl<HomeLayoutOption>(
                    selection: Binding(get: { current.homeLayout },
                                       set: { value in settings.tryLooks { $0.homeLayout = value } }),
                    options: HomeLayoutOption.allCases.map { .init(value: $0, title: $0.title) },
                    label: "Home"
                )
            }
        }
    }

    private var backdropCard: some View {
        let current = settings.current
        return SettingsCard(title: "Now Playing Backdrop", note: Text("Artwork tones the cover’s colours behind Now Playing; Blurred Cover shows the cover itself, blurred; Misty uses the Misty field in its colour.")) {
            BackdropChoices(selection: current.nowPlayingBackground, proActive: pro.isActive) { backdrop in
                // Fluid is Jellyfesh Pro (ADR-0039): tried without it too; keeping it opens the Pro
                // sheet (ADR-0046).
                settings.tryLooks { $0.nowPlayingBackground = backdrop }
            }
            .padding(.vertical, Tokens.Space.s3)
            Text("Fluid moves the cover’s colours slowly behind Now Playing. It stays still while motion is reduced.")
                .lookFont(size: 13)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
                .padding(.bottom, Tokens.Space.s3)
            // Its motion, while Fluid is drawn: with Pro, or while it is tried.
            if look.state.backdrop == .fluid {
                SettingsDivider()
                SettingsRow("Fluid Motion") {
                    SegmentedControl<FluidMotionOption>(
                        selection: Binding(get: { settings.current.fluidMotion },
                                           set: { value in settings.tryLooks { $0.fluidMotion = value } }),
                        options: FluidMotionOption.allCases.map { .init(value: $0, title: $0.title) },
                        label: "Fluid Motion"
                    )
                }
            }
        }
    }

    private var lyricsCard: some View {
        let current = settings.current
        return SettingsCard(title: "Lyrics", note: Text("Lyrics come from the song's tags or from an .lrc, .ttml or .vtt file with the same name beside it. Jellyfesh never transliterates: romanization shows only when the lyrics carry it.")) {
            SettingsRow("Lyrics Size") {
                Slider(value: Binding(get: { current.lyricsScale },
                                      set: { value in settings.tryLooks { $0.lyricsScale = LyricsScale.kept(value) } }),
                       in: LyricsScale.range, step: LyricsScale.step)
                    .frame(width: 220)
                    .accessibilityLabel(Text("Lyrics Size"))
            }
            SettingsDivider()
            SettingsRow("Lyrics Alignment") {
                SegmentedControl<LyricsAlignOption>(
                    selection: Binding(get: { current.lyricsAlign },
                                       set: { value in settings.tryLooks { $0.lyricsAlign = value } }),
                    options: [
                        .init(value: .start, title: "Start"),
                        .init(value: .center, title: "Centre"),
                    ],
                    label: "Lyrics Alignment"
                )
            }
            SettingsDivider()
            SettingsToggleRow("Show Translations",
                              help: "A line in another language under each lyric line, when the lyrics have one.",
                              isOn: Binding(get: { current.showTranslation },
                                            set: { value in settings.tryLooks { $0.showTranslation = value } }))
            SettingsDivider()
            SettingsToggleRow("Show Romanization", help: "How each line reads in Latin letters, when the lyrics have it.",
                              isOn: Binding(get: { current.showRomanization },
                                            set: { value in settings.tryLooks { $0.showRomanization = value } }))
            SettingsDivider()
            SettingsToggleRow("Gradual Change",
                              help: "Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.",
                              isOn: Binding(get: { current.lyricsGradual },
                                            set: { value in settings.tryLooks { $0.lyricsGradual = value } }))
            SettingsDivider()
            SettingsToggleRow("Show Lyrics Bar", help: "The line being sung, under the song's title in the player bar.",
                              isOn: Binding(get: { current.showLyricsBar },
                                            set: { value in settings.tryLooks { $0.showLyricsBar = value } }))
            SettingsDivider()
            SettingsToggleRow("Desktop Lyrics",
                              help: "The line being sung and the next one, in a window that stays above other apps.",
                              isOn: Binding(get: { current.desktopLyrics }, set: { settings.setDesktopLyrics($0) }))
        }
    }

    private var miniPlayerCard: some View {
        let current = settings.current
        let mini = current.miniPlayer
        return SettingsCard(title: "Mini Player") {
            // Not tried first (ADR-0046): the mini player is a window of its own, which shows them at once.
            SettingsRow("Layout") {
                PictureChoices(label: "Layout", options: MiniPlayerLayoutOption.allCases, selection: mini.layout,
                               title: { Text(verbatim: $0.title) },
                               choose: { layout in settings.update { $0.miniPlayer.layout = layout } }) { layout in
                    MiniPlayerSketch(layout: layout, shape: mini.shape)
                }
            }
            SettingsDivider()
            SettingsRow("Shape") {
                SegmentedControl<MiniPlayerShapeOption>(
                    selection: Binding(get: { mini.shape },
                                       set: { shape in settings.update { $0.miniPlayer.shape = shape } }),
                    options: MiniPlayerShapeOption.allCases.map { .init(value: $0, verbatim: $0.title) },
                    label: "Shape"
                )
            }
            SettingsDivider()
            SettingsRow("Size", help: "Drag the mini player’s edge for any other size.") {
                SegmentedControl<MiniPlayerSizeOption>(
                    selection: Binding(get: { mini.size },
                                       set: { size in settings.update { $0.miniPlayer.size = size } }),
                    options: MiniPlayerSizeOption.offered(with: mini.size).map { .init(value: $0, verbatim: $0.title) },
                    label: "Size"
                )
            }
            SettingsDivider()
            SettingsToggleRow("Keep on Top", isOn: Binding(
                get: { current.miniPlayer.keepOnTop },
                set: { value in settings.update { $0.miniPlayer.keepOnTop = value } }
            ))
            SettingsDivider()
            SettingsToggleRow("Open When the Window Is Closed",
                              help: "Keep the mini player when you close the window while music plays.",
                              isOn: Binding(
                                  get: { current.miniPlayer.openWhenWindowClosed },
                                  set: { value in settings.update { $0.miniPlayer.openWhenWindowClosed = value } }
                              ))
            SettingsDivider()
            SettingsToggleRow("Show Lyrics Line", isOn: Binding(
                get: { current.miniPlayer.showLyricsLine },
                set: { value in settings.update { $0.miniPlayer.showLyricsLine = value } }
            ))
            SettingsDivider()
            // Jellyfesh Pro: off without it, whatever the setting says, and turning it on opens the Pro
            // sheet.
            SettingsToggleRow("Hide at the Screen’s Edge",
                              help: "Dragged to an edge, the mini player slides out of sight until you point at its tab.",
                              badged: !pro.isActive,
                              isOn: Binding(get: { pro.isActive && mini.hideAtEdge }, set: { value in
                                  guard pro.require() else { return }
                                  settings.update { $0.miniPlayer.hideAtEdge = value }
                              }))
        }
    }

    private var appIconCard: some View {
        SettingsCard(title: "App Icon", note: Text("Automatic uses Ice in light appearance and Steel in dark appearance. Other choices change the Dock icon while Jellyfesh is open; Finder keeps Ice.")) {
            AppIconPicker()
        }
    }

    /// How much the app moves (ADR-0056), and the opening animation, which Off turns off too. At once, not tried
    /// looks; turning the opening on plays it over the window as it is (ADR-0047).
    private var animationsCard: some View {
        let chosen = settings.current.animations
        return SettingsCard(title: "Animations") {
            SettingsRow(title: nil, help: Text(movementLine)) {
                SegmentedControl<AnimationsOption>(
                    selection: Binding(get: { chosen }, set: { value in settings.update { $0.animations = value } }),
                    options: [
                        .init(value: .lively, title: "Lively"),
                        .init(value: .calm, title: "Calm"),
                        .init(value: .off, title: "Off"),
                    ],
                    label: "Animations"
                )
            }
            SettingsDivider()
            SettingsToggleRow("Opening Animation", help: "The Jellyfesh icon draws itself when the app opens.",
                              isOn: Binding(get: { settings.current.openingAnimation }, set: { on in
                                  settings.update { $0.openingAnimation = on }
                                  if on { opening.play(icon: settings.current.appIcon, still: !effects.animates) }
                              }))
                .disabled(chosen == .off)
                .opacity(chosen == .off ? 0.4 : 1)
        }
    }

    /// What the three do, or why there are only fades whichever is chosen.
    private var movementLine: LocalizedStringKey {
        guard effects.movement == .fades else {
            return "Lively is springy, Calm is soft and short, and Off changes everything at once."
        }
        return settings.current.reduceEffects ? "Reduce Motion and Transparency is on, so Jellyfesh only fades."
            : "Your system asks for less movement, so Jellyfesh only fades."
    }

    /// A slider's value tried on the whole app while it moves, at most every 80 ms; the value it is
    /// let go at is always tried.
    private func tryWhileMoving(_ change: (inout AppSettings) -> Void) {
        let now = Date()
        guard now.timeIntervalSince(lastLiveTry) >= 0.08 else { return }
        lastLiveTry = now
        settings.tryLooks(change)
    }

    private var customizeCard: some View {
        SettingsCard {
            Button {
                model.extensionsFocus = LookStore.customizeID
                model.settingsTab = .extensions
            } label: {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Customize…")
                            .lookFont(size: 15, weight: .semibold)
                            .foregroundStyle(palette[Tokens.Ink.ink90])
                        Text("Corners, glass, type, layout and shortcut keys.")
                            .lookFont(size: 13)
                            .foregroundStyle(palette[Tokens.Ink.ink70])
                    }
                    Spacer()
                    if !pro.isActive {
                        ProBadge()
                    }
                    Image(systemName: "chevron.right")
                        .foregroundStyle(palette[Tokens.Ink.ink50])
                }
                .frame(minHeight: 60)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }
}

/// The language Jellyfesh is shown in (ADR-0055): the one System Settings keeps for the app, so each shows the
/// other's choice. It holds from the next start, which Restart Now is. A globe, and the word in English after its
/// own, for who cannot read the language the app is in.
private struct LanguageCard: View {
    static let id = "language"

    @Environment(AppModel.self) private var model
    @Environment(LanguageStore.self) private var language

    var body: some View {
        SettingsCard(heading: heading, symbol: "globe", note: nil) {
            EmptyView()
        } content: {
            SettingsRow(title: nil, help: Text("The language Jellyfesh is shown in.")) {
                ChoiceMenu(label: Text("Language"),
                           selection: Binding(get: { language.choice }, set: { language.choose($0) }),
                           chosen: Text(verbatim: language.choice.title)) {
                    ForEach(LanguageChoice.allCases, id: \.self) { choice in
                        Text(verbatim: choice.title).tag(choice)
                    }
                }
            }
            if language.waitsForRestart {
                SettingsDivider()
                SettingsRow(title: nil, help: Text("Jellyfesh changes its language when it starts again.")) {
                    Button("Restart Now") {
                        model.restart()
                    }
                    .buttonStyle(.pillSmallProminent)
                }
            }
        }
        .onAppear { language.refresh() }
    }

    private var heading: Text {
        let own = Text("Language")
        return language.inUse == "en" ? own : own + Text(verbatim: " · Language")
    }
}

/// System, Light and Dark as small pictures of the window.
private struct ThemeChoices: View {
    var selection: AppearanceOption
    var choose: (AppearanceOption) -> Void

    @Environment(ThemeStore.self) private var theme

    var body: some View {
        PictureChoices(label: "Theme", options: AppearanceOption.allCases, selection: selection,
                       title: { Text(Self.title($0)) }, choose: choose) { option in
            ZStack {
                switch option {
                case .light:
                    WindowSketch(palette: theme.palette(dark: false))
                case .dark:
                    WindowSketch(palette: theme.palette(dark: true))
                case .system:
                    WindowSketch(palette: theme.palette(dark: false))
                    WindowSketch(palette: theme.palette(dark: true))
                        .mask { DiagonalHalf() }
                }
            }
        }
    }

    static func title(_ option: AppearanceOption) -> LocalizedStringKey {
        switch option {
        case .system: return "System"
        case .light: return "Light"
        case .dark: return "Dark"
        }
    }
}

/// Sidebar, Top Bar and Icon Rail as small pictures of the window (ADR-0050).
private struct NavigationChoices: View {
    var selection: NavigationOption
    var choose: (NavigationOption) -> Void

    @Environment(\.palette) private var palette

    var body: some View {
        PictureChoices(label: "Navigation", options: NavigationOption.allCases, selection: selection,
                       title: { Text($0.title) }, choose: choose) { option in
            WindowSketch(palette: palette, navigation: option)
        }
    }
}

/// The ten accent swatches (`AccentChoices.swatchHues`), each a 44 pt target named Blue … Violet.
/// The ring slides to the chosen one.
private struct AccentSwatches: View {
    var selected: Int?
    var choose: (Float) -> Void

    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        let names = AccentChoices.swatchNames
        HStack(spacing: 0) {
            ForEach(Array(AccentChoices.swatchHues.enumerated()), id: \.offset) { index, hue in
                let chosen = selected == index
                let name = index < names.count ? names[index] : ""
                Button {
                    choose(hue)
                } label: {
                    Circle()
                        .fill(Color(rgba: AccentChoices.accent(hue: hue, dark: palette.isDark)))
                        .frame(width: 26, height: 26)
                        .padding(3)
                        .markPlace(index)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
                .accessibilityLabel(Text(name))
                .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
                .help(Text(name))
            }
        }
        .glidingMark(at: selected ?? -1, on: effects.moves.choice) {
            Circle()
                .strokeBorder(palette[Tokens.Ink.ink90], lineWidth: 2)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Accent Colour"))
    }
}

/// A hue from 0 to 360 on a track of the accent at every hue; Left and Right step 1°, Page Up and
/// Page Down 30°. The value goes to `commit` when the drag ends or a key steps it. Keyboard focus
/// rings the thumb in the accent, never with the system's focus ring around the whole track.
private struct HueSlider: View {
    @Binding var hue: Double
    var commit: (Double) -> Void

    @Environment(\.palette) private var palette
    @FocusState private var focused: Bool

    private static let inset: CGFloat = 10

    var body: some View {
        GeometryReader { geometry in
            let length = max(1, geometry.size.width - 2 * Self.inset)
            let x = Self.inset + CGFloat(min(max(hue, 0), 360) / 360) * length
            ZStack(alignment: .topLeading) {
                Capsule()
                    .fill(LinearGradient(colors: AccentChoices.hueTrack(dark: palette.isDark).map { Color(rgba: $0) },
                                         startPoint: .leading, endPoint: .trailing))
                    .frame(width: length, height: 8)
                    .position(x: geometry.size.width / 2, y: geometry.size.height / 2)
                Circle()
                    .fill(Color(rgba: AccentChoices.accent(hue: Float(hue), dark: palette.isDark)))
                    .overlay(Circle().strokeBorder(Color.white, lineWidth: 2))
                    .overlay {
                        if focused {
                            Circle()
                                .strokeBorder(palette[Tokens.Accent.accentText], lineWidth: 2)
                                .padding(-4)
                        }
                    }
                    .elevation(Tokens.Elevation.shadow1)
                    .frame(width: 20, height: 20)
                    .position(x: x, y: geometry.size.height / 2)
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { value in
                        hue = Double(min(max((value.location.x - Self.inset) / length, 0), 1)) * 360
                    }
                    .onEnded { _ in commit(hue) }
            )
        }
        .frame(height: 28)
        .frame(maxWidth: 280)
        .focusable()
        .focusEffectDisabled()
        .focused($focused)
        .onKeyPress(.leftArrow) { step(-1) }
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.pageDown) { step(-30) }
        .onKeyPress(.pageUp) { step(30) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Hue"))
        .accessibilityValue(Text(verbatim: "\(Int(hue.rounded()))°"))
        .accessibilityAdjustableAction { direction in
            switch direction {
            case .increment: _ = step(1)
            case .decrement: _ = step(-1)
            @unknown default: break
            }
        }
    }

    private func step(_ degrees: Double) -> KeyPress.Result {
        hue = min(max(hue.rounded() + degrees, 0), 360)
        commit(hue)
        return .handled
    }
}

/// The accent at a hue, with its value.
private struct AccentPreview: View {
    var hue: Float
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            Image(systemName: "play.fill")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(palette.isDark ? Color.black.opacity(0.85) : Color.white)
                .frame(width: 28, height: 28)
                .background(Circle().fill(Color(rgba: AccentChoices.accent(hue: hue, dark: palette.isDark))))
            Text(verbatim: "\(Int(AccentChoices.normalize(hue).rounded()))°")
                .monospacedDigit()
                .frame(width: 36, alignment: .trailing)
        }
        .accessibilityHidden(true)
    }
}

/// The transparency at work: a player capsule of Veil glass over the Misty field, drawn with the
/// value being chosen.
private struct TransparencyPreview: View {
    var transparency: Double
    var reduceEffects: Bool

    @Environment(\.effects) private var effects
    @Environment(\.palette) private var palette

    var body: some View {
        var preview = effects
        preview.transparency = transparency
        preview.solidGlass = effects.solidGlass || transparency <= 0.001
        return ZStack {
            MistyField()
            HStack(spacing: Tokens.Space.s2) {
                RoundedRectangle(cornerRadius: Tokens.Radius.rSm, style: .continuous)
                    .fill(palette[Tokens.Accent.accentSoft])
                    .frame(width: 30, height: 30)
                VStack(alignment: .leading, spacing: 4) {
                    Capsule().fill(palette[Tokens.Ink.ink90]).frame(width: 80, height: 5)
                    Capsule().fill(palette[Tokens.Ink.ink50]).frame(width: 56, height: 4)
                }
                Spacer(minLength: 0)
                Image(systemName: "play.fill")
                    .font(.system(size: 12))
                    .foregroundStyle(palette[Tokens.Ink.ink90])
            }
            .padding(.horizontal, 10)
            .frame(width: 240, height: 48)
            .glass(.veil, in: Capsule(style: .continuous))
            .elevation(Tokens.Elevation.shadow1)
            .environment(\.effects, preview)
        }
        .frame(height: 96)
        .clipShape(RoundedRectangle(cornerRadius: Tokens.Radius.rMd, style: .continuous))
        .accessibilityHidden(true)
    }
}

/// Artwork, Blurred Cover, Misty and Fluid as small pictures of Now Playing. Fluid carries the Pro
/// badge while Pro is off.
private struct BackdropChoices: View {
    var selection: BackdropOption
    var proActive: Bool
    var choose: (BackdropOption) -> Void

    @Environment(\.palette) private var palette
    @Environment(ThemeStore.self) private var theme

    var body: some View {
        PictureChoices(label: "Now Playing Backdrop", options: BackdropOption.allCases, selection: selection,
                       title: { Text($0.title) }, badged: { SettingsStore.needsPro($0) && !proActive },
                       choose: choose) { option in
            preview(option)
        }
    }

    /// Artwork: the cover's colours toned into the background. Blurred Cover: the cover itself,
    /// blurred, filling it. Misty: the lit field with the cover framed.
    @ViewBuilder private func preview(_ option: BackdropOption) -> some View {
        let cover = RoundedRectangle(cornerRadius: 4, style: .continuous)
        switch option {
        case .artwork:
            ZStack {
                LinearGradient(colors: [palette[Tokens.Field.aurora1], palette[Tokens.Accent.accent],
                                        palette[Tokens.Field.aurora2]],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
                    .blur(radius: 6)
                cover.fill(palette[Tokens.Accent.accent]).frame(width: 22, height: 22)
                    .shadow(color: .black.opacity(0.25), radius: 3, y: 2)
            }
        case .blurredCover:
            ZStack {
                palette[Tokens.Accent.accentSoft]
                RadialGradient(colors: [palette[Tokens.Accent.accent], palette[Tokens.Field.aurora2]],
                               center: .center, startRadius: 2, endRadius: 40)
                    .blur(radius: 8)
            }
        case .misty:
            ZStack {
                MistyField()
                cover.fill(palette[Tokens.Accent.accent]).frame(width: 20, height: 20)
                    .padding(3)
                    .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(palette[Tokens.Glass.tintClear]))
            }
        case .fluid:
            // A still picture of Fluid: the cover's colours in soft glows over the first of them.
            let colors = Array((theme.fluid(dark: palette.isDark).map { Color(rgba: $0) }
                + Array(repeating: Color.clear, count: 4)).prefix(4))
            ZStack {
                colors[0]
                RadialGradient(colors: [colors[1], colors[1].opacity(0)], center: UnitPoint(x: 0.2, y: 0.25),
                               startRadius: 0, endRadius: 40)
                RadialGradient(colors: [colors[2], colors[2].opacity(0)], center: UnitPoint(x: 0.85, y: 0.3),
                               startRadius: 0, endRadius: 36)
                RadialGradient(colors: [colors[3], colors[3].opacity(0)], center: UnitPoint(x: 0.3, y: 0.9),
                               startRadius: 0, endRadius: 34)
            }
        }
    }
}

private extension NavigationOption {
    var title: LocalizedStringKey {
        switch self {
        case .sidebar: return "Sidebar"
        case .topBar: return "Top Bar"
        case .rail: return "Icon Rail"
        }
    }
}

private extension HomeLayoutOption {
    var title: LocalizedStringKey {
        switch self {
        case .shelves: return "Shelves"
        case .compact: return "Compact"
        }
    }
}

private extension BackdropOption {
    var title: LocalizedStringKey {
        switch self {
        case .artwork: return "Artwork"
        case .blurredCover: return "Blurred Cover"
        case .misty: return "Misty"
        case .fluid: return "Fluid"
        }
    }
}

private extension GlassStyleOption {
    var title: String {
        switch self {
        case .standard: return String(localized: "Standard")
        case .clear: return String(localized: "Appearance.GlassStyle.Clear", defaultValue: "Clear",
                                   comment: "A glass style: a thin tint over a light blur")
        case .frosted: return String(localized: "Frosted")
        case .smoked: return String(localized: "Smoked")
        case .milky: return String(localized: "Milky")
        case .deep: return String(localized: "Deep")
        }
    }
}

private extension FluidMotionOption {
    var title: LocalizedStringKey {
        switch self {
        case .calm: return "Calm"
        case .flowing: return "Flowing"
        case .lively: return "Lively"
        }
    }
}

/// Automatic and the ten icons as tiles; the chosen one has a ring and a check.
struct AppIconPicker: View {
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette

    private let columns = [GridItem(.adaptive(minimum: 84, maximum: 96), spacing: 14, alignment: .top)]

    var body: some View {
        let selected = AppIconChoice(rawValue: settings.current.appIcon) ?? .automatic
        LazyVGrid(columns: columns, alignment: .leading, spacing: 18) {
            ForEach(AppIconChoice.allCases) { choice in
                Button {
                    settings.setAppIcon(choice.rawValue)
                } label: {
                    VStack(spacing: Tokens.Space.s2) {
                        tile(choice, selected: choice == selected)
                        Text(choice.title)
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(choice == selected ? palette[Tokens.Accent.accentText] : palette[Tokens.Ink.ink70])
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                    }
                    .frame(width: 88)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(choice.title))
                .accessibilityAddTraits(choice == selected ? [.isButton, .isSelected] : .isButton)
            }
        }
        .padding(.vertical, Tokens.Space.s2)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("App Icon"))
    }

    @ViewBuilder private func tile(_ choice: AppIconChoice, selected: Bool) -> some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        ZStack {
            if choice == .automatic {
                // Ice and Steel split along the diagonal, as Automatic switches between them.
                Image("IconThumb-ice").resizable()
                Image("IconThumb-steel").resizable()
                    .mask { DiagonalHalf() }
            } else {
                Image(choice.thumbnailName).resizable()
            }
        }
        .frame(width: 64, height: 64)
        .clipShape(shape)
        .shadow(color: .black.opacity(0.18), radius: 1.5, y: 1)
        .padding(4)
        .overlay {
            if selected {
                RoundedRectangle(cornerRadius: 17, style: .continuous)
                    .strokeBorder(palette[Tokens.Accent.accent], lineWidth: 2)
            }
        }
        .overlay(alignment: .topTrailing) {
            if selected {
                Image(systemName: "checkmark")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(palette[Tokens.Accent.onAccent])
                    .frame(width: 20, height: 20)
                    .background(Circle().fill(palette[Tokens.Accent.accent]))
                    .offset(x: 4, y: -4)
                    .accessibilityHidden(true)
            }
        }
    }
}

/// The lower right half of a square, for the Automatic tile.
private struct DiagonalHalf: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.maxX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
