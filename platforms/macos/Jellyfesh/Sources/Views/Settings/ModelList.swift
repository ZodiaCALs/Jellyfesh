// On-Device Models in the settings of AI Lyrics and AI Sorting (docs/models.md): every model this Mac can run, one under
// another, and which of them is used. The list is the choice: a click on a row chooses it, and where it is not here yet asks
// first, as it is a large download. The core uses what is chosen once it is ready, and the one before until then.

import SwiftUI

struct ModelList: View {
    /// What the models are for.
    var note: LocalizedStringKey
    var models: [DeviceModel]
    var choose: (String) -> Void
    var download: (String) -> Void
    var cancel: (String) -> Void
    var delete: (String) -> Void

    @Environment(\.palette) private var palette
    @Environment(\.look) private var look
    /// The model a question is about.
    @State private var toDownload: DeviceModel?
    @State private var toDelete: DeviceModel?
    /// The rows are one group of radio buttons: the keyboard's focus is the group's, and the arrows go through it.
    @FocusState private var focused: Bool
    @State private var at: String?

    /// No model is marked where the plugin chooses its model itself.
    private var marks: Bool { models.contains(where: \.facts.inUse) }

    var body: some View {
        SettingsHeading(title: Text("On-Device Models"))
        SettingsNote(text: Text(note))
        VStack(alignment: .leading, spacing: 0) {
            ForEach(models) { model in
                if model.id != models.first?.id { SettingsDivider() }
                ModelRow(model: model, marks: marks, choose: { chosen(model) }, download: { download(model.id) },
                         cancel: { cancel(model.id) }, delete: { toDelete = model })
                    .overlay {
                        if focused, model.id == at {
                            RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rMd), style: .continuous)
                                .strokeBorder(palette[Tokens.Accent.accentText], lineWidth: 2)
                                .padding(.horizontal, -Tokens.Space.s2)
                                .allowsHitTesting(false)
                        }
                    }
            }
        }
        .focusable(marks)
        .focusEffectDisabled()
        .focused($focused)
        .onKeyPress(.downArrow) { go(by: 1) }
        .onKeyPress(.upArrow) { go(by: -1) }
        .onKeyPress(keys: [.return, .space]) { _ in
            guard let model = models.first(where: { $0.id == at }) else { return .ignored }
            chosen(model)
            return .handled
        }
        .onChange(of: focused) { _, here in
            if here, at == nil { at = (models.first(where: \.facts.inUse) ?? models.first)?.id }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("On-Device Models"))
        .confirmationDialog(Text("Download the \(toDownload?.name ?? "") Model?"), isPresented: shown($toDownload),
                            titleVisibility: .visible, presenting: toDownload) { model in
            Button("Download") { choose(model.id) }
        } message: { model in
            Text(verbatim: DeviceModel.question(model, among: models))
        }
        .confirmationDialog(Text("Delete the \(toDelete?.name ?? "") Model?"), isPresented: shown($toDelete),
                            titleVisibility: .visible, presenting: toDelete) { model in
            Button("Delete", role: .destructive) { delete(model.id) }
        } message: { _ in
            Text("You can download it again.")
        }
    }

    private func shown(_ model: Binding<DeviceModel?>) -> Binding<Bool> {
        Binding(get: { model.wrappedValue != nil }, set: { if !$0 { model.wrappedValue = nil } })
    }

    private func chosen(_ model: DeviceModel) {
        guard marks, !model.facts.inUse, !model.facts.next else { return }
        if model.asksToDownload { toDownload = model } else { choose(model.id) }
    }

    private func go(by step: Int) -> KeyPress.Result {
        guard let index = models.firstIndex(where: { $0.id == at }) else { return .ignored }
        at = models[min(max(index + step, 0), models.count - 1)].id
        return .handled
    }
}

private struct ModelRow: View {
    var model: DeviceModel
    /// A model can be chosen here.
    var marks: Bool
    var choose: () -> Void
    var download: () -> Void
    var cancel: () -> Void
    var delete: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.locale) private var locale

    /// The least room its words keep beside what can be done with it; where there is less, that stands under them.
    private static let wordsWidth: CGFloat = 240

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: Tokens.Space.s3) {
                choice
                    .frame(idealWidth: Self.wordsWidth, maxWidth: .infinity, alignment: .leading)
                controls(.trailing)
            }
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                choice
                controls(.leading)
                    .padding(.leading, marks ? RadioMark.side + Tokens.Space.s3 : 0)
            }
        }
        .buttonStyle(.pillSmall)
        .padding(.vertical, Tokens.Space.s3)
    }

    /// Its words, which choose it where a model is chosen.
    @ViewBuilder private var choice: some View {
        if marks {
            Button(action: choose) {
                HStack(alignment: .top, spacing: Tokens.Space.s3) {
                    RadioMark(on: model.facts.inUse)
                        // In the middle of the name's line.
                        .padding(.top, 1)
                    words
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(model.facts.inUse ? [.isButton, .isSelected] : .isButton)
            .accessibilityValue(Text(verbatim: model.state ?? ""))
        } else {
            words
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityElement(children: .combine)
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            if model.facts.recommended {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: Tokens.Space.s2) {
                        name
                        recommended
                    }
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        name
                        recommended
                    }
                }
            } else {
                name
            }
            if let strength = model.strength {
                Text(verbatim: strength)
                    .lookFont(size: 13)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            }
            if let needs = model.needs(locale: locale) {
                Text(verbatim: needs)
                    .lookFont(size: 12)
                    .foregroundStyle(palette[Tokens.Ink.ink50])
            }
            if case .failed(let message) = model.progress {
                Text(verbatim: message)
                    .lookFont(size: 12)
                    .foregroundStyle(palette[Tokens.Semantic.danger])
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    private var name: some View {
        Text(verbatim: model.line)
            .lookFont(size: 15, weight: .semibold)
            .foregroundStyle(palette[Tokens.Ink.ink90])
    }

    private var recommended: some View {
        Text("Recommended for this device")
            .lookFont(size: 11, weight: .semibold)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .padding(.horizontal, Tokens.Space.s2)
            .padding(.vertical, 2)
            .background(Capsule().fill(palette[Tokens.Ink.ink06]))
    }

    private func controls(_ side: HorizontalAlignment) -> some View {
        VStack(alignment: side, spacing: Tokens.Space.s1) {
            HStack(spacing: Tokens.Space.s2) {
                if let state = model.state, !isFailed {
                    PluginStateText(text: Text(verbatim: state))
                }
                if case .downloading = model.progress {
                    Button("Cancel", action: cancel)
                } else if model.asksToDownload {
                    Button("Download", action: download)
                }
                if model.canDelete {
                    Button("Delete…", action: delete)
                }
            }
            if model.facts.next {
                PluginStateText(text: Text("Used when it is ready"))
            }
        }
        .fixedSize()
    }

    /// Why a download failed has a line of its own: the core's words may be long.
    private var isFailed: Bool {
        if case .failed = model.progress { return true }
        return false
    }
}

/// The round mark of one of several that can be chosen.
private struct RadioMark: View {
    static let side: CGFloat = 16

    var on: Bool
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        Circle()
            .strokeBorder(palette[on ? Tokens.Accent.accent : Tokens.Ink.ink30], lineWidth: on ? 5 : 1.5)
            .frame(width: Self.side, height: Self.side)
            .animation(effects.moves.shapes, value: on)
            .accessibilityHidden(true)
    }
}
