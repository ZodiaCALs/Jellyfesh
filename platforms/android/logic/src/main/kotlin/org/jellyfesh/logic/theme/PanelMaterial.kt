package org.jellyfesh.logic.theme

/**
 * The Panel Material menus, sheets and popovers open on (docs/ui.md, "Rows, glass and Misty 1.2",
 * v0.0.10; Settings › Appearance › Transparency): solid Cloud (the default), or Frosted, a Cloud
 * fill (`Tokens.Panel.frostedAlpha`) over Veil's blur. The core keeps it (`Settings.panel_material`).
 */
enum class PanelMaterial {
    Solid,
    Frosted;

    /** How the app kept it on the device before the core held it (v0.0.10's first builds). */
    val stored: String get() = name.lowercase()

    companion object {
        /** A choice the app kept: anything but Frosted reads as the default, Solid. */
        fun of(stored: String?): PanelMaterial = if (stored == Frosted.stored) Frosted else Solid

        /**
         * The choice the app kept on the device, moved to the core once: Frosted kept while the
         * core still says Solid. Null when there is nothing to move.
         */
        fun moved(kept: String?, core: PanelMaterial): PanelMaterial? =
            of(kept).takeIf { kept != null && it == Frosted && core == Solid }

        /**
         * The material in use: the chosen one, unless glass is solid anyway ([solidOnly]: Reduce
         * Motion and Transparency, the system's reduce-transparency and contrast settings, or no live
         * blur on this device), when menus stay Solid.
         */
        fun inUse(choice: PanelMaterial, solidOnly: Boolean): PanelMaterial = if (solidOnly) Solid else choice
    }
}
