// v0.0.10: Misty 1.2's Panel Material, song rows with the heart and the names as links (docs/ui.md,
// "Rows, glass and Misty 1.2").

import XCTest
@testable import Jellyfesh

final class PanelMaterialTests: XCTestCase {
    func testMenusAreSolidUnlessFrostedIsChosen() {
        XCTAssertEqual(PanelMaterial.shown(chosen: .solid, solidGlass: false), .solid)
        XCTAssertEqual(PanelMaterial.shown(chosen: .frosted, solidGlass: false), .frosted)
        XCTAssertEqual(PanelMaterial.solid.cloudOpacity, 1)
        XCTAssertEqual(PanelMaterial.frosted.cloudOpacity, 0.9, "a 90 % Cloud fill over the blur")
    }

    func testReducedTransparencyAndContrastKeepMenusSolid() {
        // Reduce Transparency, Increase Contrast, Low Power Mode and Reduce Motion and Transparency
        // all make glass solid, and the Panel Material with it.
        XCTAssertEqual(PanelMaterial.shown(chosen: .frosted, solidGlass: true), .solid)
        XCTAssertEqual(PanelMaterial.shown(chosen: .solid, solidGlass: true), .solid)
    }

    func testTheChoiceIsKeptUnderItsRawValue() {
        XCTAssertEqual(PanelMaterial(rawValue: "frosted"), .frosted)
        XCTAssertEqual(PanelMaterial(rawValue: "solid"), .solid)
        XCTAssertNil(PanelMaterial(rawValue: "clear"))
        XCTAssertEqual(Effects().panelMaterial, .solid, "solid by default")
    }
}
