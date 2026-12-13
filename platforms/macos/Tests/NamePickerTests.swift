// v0.1.0: Settings › Downloads (ADR-0034, docs/ui.md "Settings"): the name picker's draft and words,
// the tags' checkboxes, the picker's calls into the core, and their conversions.

import XCTest
import JellyfeshFFI
@testable import Jellyfesh

final class NamePickerDraftTests: XCTestCase {
    func testOnlyAValidChangedTemplateIsSaved() {
        var draft = NamePickerDraft(saved: "{artist}/{title}")
        XCTAssertNil(draft.change(to: "{artist}/{title}", valid: true), "already saved")
        XCTAssertNil(draft.change(to: "{artist}//{title}", valid: false), "a template with an error stays on the page")
        XCTAssertEqual(draft.text, "{artist}//{title}")
        XCTAssertEqual(draft.change(to: "{album}/{title}", valid: true), "{album}/{title}")
        XCTAssertNil(draft.change(to: "{album}/{title}", valid: true), "saved once")
        XCTAssertEqual(draft.text, "{album}/{title}")
    }

    func testTheDraftFollowsTheSavedTemplate() {
        var draft = NamePickerDraft(saved: "{title}")
        XCTAssertFalse(draft.follow(saved: "{title}"))
        draft.type("{title} {year}")
        XCTAssertEqual(draft.text, "{title} {year}", "typed text is shown, not saved")
        XCTAssertTrue(draft.follow(saved: "{album}/{title}"), "a template saved elsewhere replaces the draft")
        XCTAssertEqual(draft.text, "{album}/{title}")
        XCTAssertFalse(draft.follow(saved: "{album}/{title}"))
    }

    func testUseDefaultShowsUntilTheDefaultIsBack() {
        let template = DownloadOptions.defaults.nameTemplate
        var draft = NamePickerDraft(saved: template)
        XCTAssertTrue(draft.isDefault)
        XCTAssertEqual(draft.change(to: "{title}", valid: true), "{title}")
        XCTAssertFalse(draft.isDefault)
        XCTAssertEqual(draft.change(to: template, valid: true), template)
        XCTAssertTrue(draft.isDefault)
    }
}

final class NameWordsTests: XCTestCase {
    func testChipsShowFieldsByNameAndMarksBySymbol() {
        XCTAssertEqual(NameField.allCases.map(NameWords.field),
                       ["Artist", "Album Artist", "Album", "Title", "Track Number", "Disc Number", "Year", "Source"])
        XCTAssertEqual(NameWords.chip(.field(.track)).shown, "Track Number")
        XCTAssertEqual(NameWords.chip(.field(.albumArtist)).name, "Album Artist")
        XCTAssertEqual(NameWords.chip(.folder).shown, "/")
        XCTAssertEqual(NameWords.chip(.folder).name, "Folder")
        XCTAssertEqual(NameWords.chip(.separator(.space)).shown, "␣")
        XCTAssertEqual(NameWords.chip(.separator(.dash)).name, "Dash")
        XCTAssertEqual(NameWords.chip(.text(" feat. ")).shown, "“ feat. ”", "typed text shows in quotes")
        XCTAssertEqual(NameWords.marks.map(\.part), [.folder, .separator(.space), .separator(.dash), .separator(.dot)])
    }

    func testIssuesSayWhatIsWrong() {
        XCTAssertEqual(NameWords.issue(.empty), "Add at least one part.")
        XCTAssertEqual(NameWords.issue(.unknownField("genre")), "Jellyfesh doesn’t know {genre}.")
        XCTAssertEqual(NameWords.issue(.unclosed), "A { has no closing }.")
        XCTAssertEqual(NameWords.issue(.emptyFolder), "A folder has no name: remove the extra /.")
        XCTAssertEqual(NameWords.issue(.endsWithFolder), "The name ends with a folder: add a part after the last /.")
        XCTAssertEqual(NameWords.issue(.noTitle), "Without the title, songs may get the same name.")
        XCTAssertTrue(NameWords.isError(.endsWithFolder))
        XCTAssertFalse(NameWords.isError(.noTitle), "a warning: the template is still saved")
    }

    func testEachTagsCheckboxSetsItsOwnTag() {
        XCTAssertEqual(NameWords.tags.map(\.id), ["title", "artist", "album", "album_artist", "track", "disc", "year",
                                                 "genre", "cover", "lyrics"])
        var options = DownloadOptions.defaults
        XCTAssertEqual(options.tags, DownloadTagOptions(), "every tag is checked by default")
        for (index, tag) in NameWords.tags.enumerated() {
            options[keyPath: tag.path] = false
            XCTAssertEqual(Self.checked(options.tags), NameWords.tags.count - index - 1, tag.id)
        }
        XCTAssertEqual(options.tags, DownloadTagOptions(title: false, artist: false, album: false, albumArtist: false,
                                                        track: false, disc: false, year: false, genre: false,
                                                        cover: false, lyrics: false))
    }

    func testTheTagsApplyUnlessOriginalFilesAreKeptAsTheyAre() {
        var options = DownloadOptions.defaults
        XCTAssertEqual(options.quality, .original)
        XCTAssertFalse(options.addMissingTags)
        XCTAssertFalse(options.tagsApply, "originals stay byte for byte: the checkboxes are greyed")
        options.addMissingTags = true
        XCTAssertTrue(options.tagsApply, "originals gain the checked tags they lack")
        for quality in [DownloadQualityOption.high, .normal, .low] {
            options.quality = quality
            options.addMissingTags = false
            XCTAssertTrue(options.tagsApply, "converted files take the checked tags: \(quality)")
            options.addMissingTags = true
            XCTAssertTrue(options.tagsApply, "\(quality)")
        }
    }

    private static func checked(_ tags: DownloadTagOptions) -> Int {
        [tags.title, tags.artist, tags.album, tags.albumArtist, tags.track, tags.disc, tags.year, tags.genre,
         tags.cover, tags.lyrics].filter { $0 }.count
    }
}

@MainActor
final class NamePickerStoreTests: XCTestCase {
    func testThePickerAsksTheCore() {
        let client = FakeCoreClient()
        let shown = NameTemplate(parts: [.field(.album), .folder, .field(.title)], issues: [], valid: true,
                                 preview: "Album/Title.flac")
        client.downloadTemplates["{album}/{title}"] = shown
        let store = DownloadsStore(client: client, tracker: CommandTracker(), toasts: ToastCenter())
        XCTAssertEqual(store.template("{album}/{title}"), shown)
        XCTAssertEqual(store.edit("{album}/{title}", .move(from: 2, to: 1)), "{album}/{title}+")
        XCTAssertEqual(client.templateEdits, [.move(from: 2, to: 1)])
        let offline = OfflineCoreClient(reason: "A full disk")
        XCTAssertEqual(offline.downloadTemplate("{title}"), .empty, "without the core nothing is valid")
    }
}

final class NamePickerConversionTests: XCTestCase {
    func testTheCoresTemplateAndEditsConvert() {
        let ffi = JellyfeshFFI.DownloadTemplate(
            parts: [.field(field: .albumArtist), .folder, .separator(separator: .dash), .text(text: "x")],
            issues: [.unknownField(name: "genre"), .noTitle], valid: false, preview: "")
        XCTAssertEqual(NameTemplate(ffi),
                       NameTemplate(parts: [.field(.albumArtist), .folder, .separator(.dash), .text("x")],
                                    issues: [.unknownField("genre"), .noTitle], valid: false, preview: ""))
        for part in [NamePart.field(.disc), .folder, .separator(.dot), .text("feat.")] {
            XCTAssertEqual(NamePart(part.ffi), part)
        }
        XCTAssertEqual(NameField.allCases.map { NameField($0.ffi) }, NameField.allCases)
        XCTAssertEqual(NameEdit.add(.separator(.space)).ffi, .add(part: .separator(separator: .space)))
        XCTAssertEqual(NameEdit.remove(index: 2).ffi, .remove(index: 2))
        XCTAssertEqual(NameEdit.move(from: 3, to: 2).ffi, .move(from: 3, to: 2))
    }

    func testDownloadSettingsKeepTheTagsAndTheCoverImage() {
        var options = DownloadOptions.defaults
        options.addMissingTags = true
        options.tags.genre = false
        options.saveCoverImage = true
        XCTAssertEqual(DownloadOptions(options.ffi), options)
        XCTAssertEqual(options.ffi.tags, JellyfeshFFI.DownloadTags(genre: false))
        XCTAssertTrue(options.ffi.saveCoverImage)
    }
}
