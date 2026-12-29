// v0.1.2's settings and looks in the app's mirror of the core (CoreClient/FFIConversions.swift).

import XCTest
@testable import Jellyfesh

final class V012SettingsTests: XCTestCase {
    func testTheNewSettingsCrossToTheCoreAndBack() {
        var settings = AppSettings.defaults
        settings.pluginGuideSeen = true
        settings.openingAnimation = false
        settings.lyricsGradual = false
        settings.miniPlayer.hideAtEdge = false
        settings.miniPlayer.width = 512
        settings.miniPlayer.height = 130
        for navigation in NavigationOption.allCases {
            for layout in HomeLayoutOption.allCases {
                settings.navigation = navigation
                settings.homeLayout = layout
                XCTAssertEqual(AppSettings(settings.ffi), settings)
            }
        }
        for layout in MiniPlayerLayoutOption.allCases {
            for shape in MiniPlayerShapeOption.allCases {
                for size in MiniPlayerSizeOption.allCases {
                    settings.miniPlayer.layout = layout
                    settings.miniPlayer.shape = shape
                    settings.miniPlayer.size = size
                    XCTAssertEqual(AppSettings(settings.ffi), settings)
                }
            }
        }
    }

    func testTheDefaultsAreTheOnesOfTheGuide() {
        let settings = AppSettings.defaults
        XCTAssertEqual(settings.navigation, .sidebar)
        XCTAssertEqual(settings.homeLayout, .shelves)
        XCTAssertTrue(settings.openingAnimation)
        XCTAssertTrue(settings.lyricsGradual)
        XCTAssertTrue(settings.miniPlayer.hideAtEdge)
        XCTAssertFalse(settings.pluginGuideSeen)
    }
}
