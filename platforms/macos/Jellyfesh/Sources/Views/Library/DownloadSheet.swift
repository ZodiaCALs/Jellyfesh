// The Download sheet (docs/ui.md "Download", ADR-0041): "Download “{name}”" with the Folder and
// Change…, the Quality, What to Include (Add Missing Tags, the tags written, greyed while they change
// nothing, Save .lrc Files and Save Cover Image), the File Names preview, Use These Settings Next Time
// and Don't Ask Again, then Cancel and Download (Return). It starts from Settings › Downloads; the
// choices go with that download only unless the person keeps them. What it decides is
// `DownloadChoiceSet`'s and `DownloadsStore`'s.

import SwiftUI

struct DownloadSheet: View {
    var request: DownloadSheetRequest

    @Environment(DownloadsStore.self) private var downloads
    @Environment(SettingsStore.self) private var settings
    @Environment(\.palette) private var palette
    @State private var choices: DownloadChoiceSet
    /// A folder chosen with Change…, kept reachable in the sandboxed build once Download is chosen.
    @State private var chosenFolder: URL?

    init(request: DownloadSheetRequest) {
        self.request = request
        _choices = State(initialValue: request.choices)
    }

    var body: some View {
        let folder = choices.folder ?? (downloads.state.folder.isEmpty
            ? (settings.current.downloads.folder ?? "") : downloads.state.folder)
        let preview = downloads.template(settings.current.downloads.nameTemplate).preview
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            Text("Download “\(request.name)”")
                .lookFont(size: 17, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink90])
                .lineLimit(2)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    section("Folder") {
                        HStack(spacing: Tokens.Space.s3) {
                            Text(verbatim: DownloadsStore.displayPath(folder, home: DownloadsStore.realHome))
                                .foregroundStyle(palette[Tokens.Ink.ink90])
                                .lineLimit(2)
                                .truncationMode(.middle)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .help(folder)
                            Button("Change…") {
                                FilePanels.chooseDownloadFolder(from: folder) { url in
                                    chosenFolder = url
                                    choices.folder = url.path
                                }
                            }
                            .buttonStyle(.pill)
                        }
                    }
                    section("Quality") {
                        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                            ChoiceMenu(label: Text("Quality"), selection: $choices.quality,
                                       chosen: Text(verbatim: choices.quality.title)) {
                                ForEach(DownloadQualityOption.allCases, id: \.self) { option in
                                    Text(verbatim: option.title).tag(option)
                                }
                            }
                            if choices.quality == .original {
                                note("The file exactly as your server keeps it.")
                            }
                        }
                    }
                    section("What to Include") {
                        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                            note("Converted files get the checked tags. Original files get the ones they lack when Add Missing Tags is on.")
                            Toggle(isOn: $choices.addMissingTags) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Add Missing Tags")
                                    note("Original files are kept as they are unless this is on.")
                                }
                            }
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), alignment: .leading)],
                                      alignment: .leading, spacing: Tokens.Space.s2) {
                                ForEach(NameWords.tags) { tag in
                                    Toggle(isOn: tagBinding(tag.path)) {
                                        Text(verbatim: tag.name)
                                    }
                                    .toggleStyle(.checkbox)
                                }
                            }
                            // Greyed while they change nothing: Original quality with Add Missing Tags off.
                            .disabled(!choices.tagsApply)
                            .accessibilityElement(children: .contain)
                            .accessibilityLabel(Text("Tags"))
                            Toggle(isOn: $choices.saveLrcFiles) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Save .lrc Files")
                                    note("Synced lyrics in an .lrc file beside each song.")
                                }
                            }
                            Toggle(isOn: $choices.saveCoverImage) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Save Cover Image")
                                    note("A cover image in each album’s folder, or one named after the song when albums share a folder.")
                                }
                            }
                        }
                    }
                    if !preview.isEmpty {
                        section("File Names") {
                            Text("Preview: \(preview)")
                                .foregroundStyle(palette[Tokens.Ink.ink90])
                                .textSelection(.enabled)
                        }
                    }
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Toggle("Use These Settings Next Time", isOn: Binding(
                            get: { choices.keepsForNextTime },
                            set: { choices.useNextTime = $0 }
                        ))
                        .toggleStyle(.checkbox)
                        .disabled(!choices.nextTimeIsFree)
                        Toggle("Don’t Ask Again", isOn: $choices.dontAskAgain)
                            .toggleStyle(.checkbox)
                        if choices.dontAskAgain {
                            note("Later downloads start at once with these settings. You can turn Ask Each Time back on in Settings › Downloads.")
                        }
                    }
                }
                .padding(.vertical, Tokens.Space.s1)
            }
            HStack(spacing: Tokens.Space.s2) {
                Spacer()
                Button("Cancel", role: .cancel) {
                    downloads.closeSheet()
                }
                .buttonStyle(.pill)
                .keyboardShortcut(.cancelAction)
                Button("Download") {
                    downloads.confirm(choices, folder: chosenFolder)
                }
                .buttonStyle(.pillProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(Tokens.Space.s5)
        .frame(width: 520)
        .frame(minHeight: 420, idealHeight: 640)
    }

    private func section<Content: View>(_ title: LocalizedStringKey, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(title)
                .lookFont(size: 13, weight: .semibold)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .accessibilityAddTraits(.isHeader)
            content()
        }
    }

    private func note(_ text: LocalizedStringKey) -> some View {
        Text(text)
            .font(.callout)
            .foregroundStyle(palette[Tokens.Ink.ink70])
            .fixedSize(horizontal: false, vertical: true)
    }

    /// A tag's checkbox: `TagOption`'s path names the tag in `DownloadOptions.tags`.
    private func tagBinding(_ path: WritableKeyPath<DownloadOptions, Bool>) -> Binding<Bool> {
        Binding(
            get: {
                var options = DownloadOptions.defaults
                options.tags = choices.tags
                return options[keyPath: path]
            },
            set: { value in
                var options = DownloadOptions.defaults
                options.tags = choices.tags
                options[keyPath: path] = value
                choices.tags = options.tags
            }
        )
    }
}
