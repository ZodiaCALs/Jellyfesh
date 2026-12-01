package org.jellyfesh.logic.theme

import kotlin.test.Test
import kotlin.test.assertEquals

/** Settings › Appearance › Transparency › Panel Material (docs/ui.md, v0.0.10). */
class PanelMaterialTest {
    @Test
    fun solidIsTheDefaultAndOnlyFrostedReadsAsFrosted() {
        assertEquals(PanelMaterial.Solid, PanelMaterial.of(null))
        assertEquals(PanelMaterial.Solid, PanelMaterial.of("solid"))
        assertEquals(PanelMaterial.Solid, PanelMaterial.of("glassy"))
        assertEquals(PanelMaterial.Frosted, PanelMaterial.of("frosted"))
        assertEquals(PanelMaterial.Frosted, PanelMaterial.of(PanelMaterial.Frosted.stored))
    }

    @Test
    fun menusStaySolidWhileGlassIsSolidAnyway() {
        // Reduce Motion and Transparency, the system's settings, or no live blur on the device.
        assertEquals(PanelMaterial.Solid, PanelMaterial.inUse(PanelMaterial.Frosted, solidOnly = true))
        assertEquals(PanelMaterial.Frosted, PanelMaterial.inUse(PanelMaterial.Frosted, solidOnly = false))
        assertEquals(PanelMaterial.Solid, PanelMaterial.inUse(PanelMaterial.Solid, solidOnly = false))
    }

    @Test
    fun theChoiceKeptOnTheDeviceMovesToTheCoreOnce() {
        // Frosted kept on the device while the core still says Solid: moved.
        assertEquals(PanelMaterial.Frosted, PanelMaterial.moved("frosted", core = PanelMaterial.Solid))
        // Nothing kept, Solid kept (the default), or the core already holding a choice: nothing to move.
        assertEquals(null, PanelMaterial.moved(null, core = PanelMaterial.Solid))
        assertEquals(null, PanelMaterial.moved("solid", core = PanelMaterial.Solid))
        assertEquals(null, PanelMaterial.moved("frosted", core = PanelMaterial.Frosted))
    }
}
