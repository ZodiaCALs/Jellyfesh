// Settings › Downloads (ADR-0025, ADR-0034, ADR-0041, docs/ui.md "Settings"), as the web's cards
// (SettingsCards): Ask Each Time (Download opens the Download sheet first); where downloads go, with
// Show in Finder and Change… (a folder chosen in the
// sandboxed build is kept with a security-scoped bookmark); their quality; how the files are named
// (the name picker: the template's parts as chips, buttons that add parts, the live preview and
// what is wrong, Edit as Text and Use Default); the tags written; the lyrics and cover files saved
// beside each song; the network (Pause on Metered Connections, as NetworkMonitor reports a hotspot
// or Low Data Mode, and how many download at once); and the space they take, with Remove All
// Downloads… (asked first).

import AppKit
import SwiftUI

struct DownloadsSettings: View {
    @Environment(DownloadsStore.self) private var downloads
    @Environment(SettingsStore.self) private var settings
    @State private var removingAll = false

    var body: some View {
        SettingsCardsColumn {
            SettingsCard {
                SettingsToggleRow("Ask Each Time",
                                  help: "Choose the folder, quality and what to include each time you download.",
                                  isOn: binding(\.askEachTime))
                SettingsDivider()
                folderRow
                SettingsDivider()
                qualityRow
            }

            SettingsCard(title: "File Names", note: Text("The parts of each file’s name, in order. A / starts a folder.")) {
                NamePickerView()
            }

            SettingsCard(title: "Tags",
                         note: Text("Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on.")) {
                SettingsToggleRow("Add Missing Tags",
                                  help: "Original files are kept as they are unless this is on.",
                                  isOn: binding(\.addMissingTags))
                SettingsDivider()
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), alignment: .leading)], alignment: .leading,
                          spacing: Tokens.Space.s2) {
                    ForEach(NameWords.tags) { tag in
                        Toggle(isOn: binding(tag.path)) {
                            Text(verbatim: tag.name)
                        }
                        .toggleStyle(.checkbox)
                    }
                }
                // Greyed while they change nothing: Original quality with Add Missing Tags off.
                .disabled(!settings.current.downloads.tagsApply)
                .padding(.vertical, Tokens.Space.s3)
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Text("Tags"))
            }

            SettingsCard(title: "Lyrics and Cover Files") {
                SettingsToggleRow("Save .lrc Files", help: "Synced lyrics in an .lrc file beside each song.",
                                  isOn: binding(\.saveLrcFiles))
                SettingsDivider()
                SettingsToggleRow("Save Cover Image",
                                  help: "A cover image in each album’s folder, or one named after the song when albums share a folder.",
                                  isOn: binding(\.saveCoverImage))
            }

            SettingsCard(title: "Network") {
                SettingsToggleRow("Pause on Metered Connections",
                                  help: "Downloads wait while you're on mobile data, a hotspot or another metered connection.",
                                  isOn: binding(\.wifiOnly))
                SettingsDivider()
                atOnceRow
            }

            SettingsCard {
                SettingsRow(title: Text("Space Used"), help: Text(verbatim: downloads.spaceUsed)) {
                    Button("Remove All Downloads…") {
                        removingAll = true
                    }
                    .disabled(downloads.state.items.isEmpty)
                }
            }
        }
        .confirmationDialog(Text("Remove All Downloads?"), isPresented: $removingAll, titleVisibility: .visible) {
            Button("Remove All", role: .destructive) {
                downloads.removeAll()
            }
        } message: {
            Text("Every downloaded file is deleted from this device.")
        }
    }

    /// Folder: where downloads go now (the core's answer, else the person's choice), Show in Finder
    /// and Change….
    @ViewBuilder private var folderRow: some View {
        let chosen = settings.current.downloads.folder
        let folder = downloads.state.folder.isEmpty ? (chosen ?? "") : downloads.state.folder
        let shown = DownloadsStore.displayPath(folder, home: DownloadsStore.realHome)
        SettingsRow(title: Text("Folder"), help: folder.isEmpty ? nil : Text(verbatim: shown)) {
            HStack(spacing: Tokens.Space.s2) {
                Button {
                    Self.reveal(folder)
                } label: {
                    Image(systemName: "magnifyingglass")
                }
                .buttonStyle(.borderless)
                .disabled(folder.isEmpty)
                .help(Text("Show in Finder"))
                .accessibilityLabel(Text("Show in Finder"))
                Button("Change…") {
                    FilePanels.chooseDownloadFolder(from: folder) { url in
                        downloads.keepAccess(to: url)
                        settings.update { $0.downloads.folder = url.path }
                    }
                }
            }
        }
        .help(folder)
    }

    /// Quality: Original (the server's file) or one of its conversions.
    private var qualityRow: some View {
        let quality = settings.current.downloads.quality
        return SettingsRow(title: Text("Quality"),
                           help: quality == .original ? Text("The file exactly as your server keeps it.") : nil) {
            Picker("Quality", selection: Binding(
                get: { settings.current.downloads.quality },
                set: { value in settings.update { $0.downloads.quality = value } }
            )) {
                ForEach(DownloadQualityOption.allCases, id: \.self) { option in
                    Text(verbatim: option.title).tag(option)
                }
            }
            .labelsHidden()
            .fixedSize()
        }
    }

    /// Downloads at Once: 1 to 4.
    private var atOnceRow: some View {
        let atOnce = Int(settings.current.downloads.atOnce)
        return SettingsRow("Downloads at Once") {
            Stepper(value: Binding(
                get: { Int(settings.current.downloads.atOnce) },
                set: { value in settings.update { $0.downloads.atOnce = UInt32(clamping: min(max(value, 1), 4)) } }
            ), in: 1...4) {
                Text(verbatim: "\(atOnce)")
                    .monospacedDigit()
            }
            .accessibilityLabel(Text("Downloads at Once"))
            .accessibilityValue(Text(verbatim: "\(atOnce)"))
        }
    }

    private func binding(_ option: WritableKeyPath<DownloadOptions, Bool>) -> Binding<Bool> {
        Binding(
            get: { settings.current.downloads[keyPath: option] },
            set: { value in settings.update { $0.downloads[keyPath: option] = value } }
        )
    }

    /// Show in Finder: the folder, or the nearest folder above it while nothing has downloaded yet
    /// (the core makes it with the first download).
    private static func reveal(_ path: String) {
        var url = URL(fileURLWithPath: path, isDirectory: true)
        while !FileManager.default.fileExists(atPath: url.path), url.pathComponents.count > 1 {
            url.deleteLastPathComponent()
        }
        NSWorkspace.shared.activateFileViewerSelecting([url])
    }
}

/// File Names' name picker (ADR-0034 §1): the template's parts as chips, each with a menu (Move
/// Left, Move Right, Remove); buttons that add a field, a folder break or a separator at the end;
/// the live preview and the template's first issue; Edit as Text (saved on Return or on leaving the
/// field) for what the picker cannot add; and Use Default. `NamePickerDraft` decides what is saved.
private struct NamePickerView: View {
    @Environment(DownloadsStore.self) private var downloads
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette
    @State private var draft = NamePickerDraft(saved: DownloadOptions.defaults.nameTemplate)
    @State private var typed = ""
    @State private var asText = false
    @FocusState private var editing: Bool

    var body: some View {
        let shown = downloads.template(draft.text)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            ChipFlow(spacing: 6) {
                ForEach(Array(shown.parts.enumerated()), id: \.offset) { index, part in
                    chip(index: index, count: shown.parts.count, part: part)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text("Name Parts"))
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text("Add")
                    .lookFont(size: 13, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
                ChipFlow(spacing: 6) {
                    ForEach(NameField.allCases, id: \.self) { field in
                        Button {
                            edit(.add(.field(field)))
                        } label: {
                            Text(verbatim: NameWords.field(field))
                        }
                    }
                    ForEach(NameWords.marks) { mark in
                        Button {
                            edit(.add(mark.part))
                        } label: {
                            Text(verbatim: "\(mark.symbol)  \(mark.name)")
                        }
                        .accessibilityLabel(Text(verbatim: mark.name))
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Text("Add"))
            }
            if !shown.preview.isEmpty {
                Text("Preview: \(shown.preview)")
                    .lookFont(size: 13, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                    .lineLimit(2)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
            }
            if let issue = shown.issues.first {
                Text(verbatim: NameWords.issue(issue))
                    .lookFont(size: 13)
                    .foregroundStyle(NameWords.isError(issue) ? palette[Tokens.Semantic.danger] : palette[Tokens.Ink.ink70])
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: Tokens.Space.s2) {
                Toggle("Edit as Text", isOn: $asText)
                    .toggleStyle(.button)
                if !draft.isDefault {
                    Button("Use Default") {
                        change(DownloadOptions.defaults.nameTemplate)
                    }
                }
            }
            if asText {
                TextField(text: $typed, prompt: Text(verbatim: DownloadOptions.defaults.nameTemplate)) {
                    Text("File Names")
                }
                .textFieldStyle(.roundedBorder)
                .labelsHidden()
                .font(.system(size: 13, design: .monospaced))
                .focused($editing)
                .onSubmit { change(typed) }
            }
        }
        .padding(.vertical, Tokens.Space.s3)
        .onAppear {
            draft = NamePickerDraft(saved: settings.current.downloads.nameTemplate)
            typed = draft.text
        }
        .onChange(of: settings.current.downloads.nameTemplate) { _, saved in
            if draft.follow(saved: saved), !editing {
                typed = draft.text
            }
        }
        .onChange(of: typed) { _, value in
            if editing { draft.type(value) }
        }
        .onChange(of: editing) { _, now in
            if !now { change(typed) }
        }
    }

    /// A part's chip: a menu with Move Left, Move Right and Remove.
    private func chip(index: Int, count: Int, part: NamePart) -> some View {
        let label = NameWords.chip(part)
        return Menu {
            Button("Move Left") { edit(.move(from: index, to: index - 1)) }
                .disabled(index == 0)
            Button("Move Right") { edit(.move(from: index, to: index + 1)) }
                .disabled(index + 1 >= count)
            Button("Remove") { edit(.remove(index: index)) }
        } label: {
            Text(verbatim: label.shown)
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .fixedSize()
        .help(Text(verbatim: label.name))
        .accessibilityLabel(Text(verbatim: label.name))
    }

    private func edit(_ edit: NameEdit) {
        change(downloads.edit(draft.text, edit))
    }

    /// Shows `next`, and saves it when the core says it is valid.
    private func change(_ next: String) {
        if let save = draft.change(to: next, valid: downloads.template(next).valid) {
            settings.update { $0.downloads.nameTemplate = save }
        }
        typed = draft.text
    }
}

/// Chips left to right, wrapping at the offered width.
private struct ChipFlow: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(subviews: subviews, width: proposal.width ?? .infinity)
        let width = rows.map(\.width).max() ?? 0
        let height = rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(rows.count - 1, 0))
        return CGSize(width: proposal.width ?? width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(subviews: subviews, width: bounds.width) {
            for item in row.items {
                subviews[item.index].place(at: CGPoint(x: bounds.minX + item.x, y: y), anchor: .topLeading,
                                           proposal: .unspecified)
            }
            y += row.height + spacing
        }
    }

    private struct Row {
        var items: [(index: Int, x: CGFloat)] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func arrange(subviews: Subviews, width: CGFloat) -> [Row] {
        var rows: [Row] = []
        var row = Row()
        var x: CGFloat = 0
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(.unspecified)
            if x > 0, x + size.width > width {
                rows.append(row)
                row = Row()
                x = 0
            }
            row.items.append((index, x))
            row.width = x + size.width
            row.height = max(row.height, size.height)
            x += size.width + spacing
        }
        if !row.items.isEmpty { rows.append(row) }
        return rows
    }
}
