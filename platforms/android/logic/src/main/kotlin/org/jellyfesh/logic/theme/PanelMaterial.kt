package org.jellyfesh.logic.theme

/**
 * The Panel Material menus, sheets and popovers open on (docs/ui.md, "Rows, glass and Misty 1.2",
 * v0.0.10; Settings › Appearance › Transparency): solid Cloud (the default), or Frosted, a 90 %
 * Cloud fill over Veil's blur. The core's settings do not hold it yet, so the app keeps it on the
 * device until the core adds `Settings.panel_material`, as Jellyfesh Web keeps it in the browser.
 */
enum class PanelMaterial {
    Solid,
    Frosted;

    /** How the app keeps it. */
    val stored: String get() = name.lowercase()

    companion object {
        /** Frosted's Cloud fill over the blur. */
        const val FROSTED_FILL = 0.9f

        /** A kept choice: anything but Frosted reads as the default, Solid. */
        fun of(stored: String?): PanelMaterial = if (stored == Frosted.stored) Frosted else Solid

        /**
         * The material in use: the chosen one, unless glass is solid anyway ([solidOnly]: Reduce
         * Motion and Transparency, the system's reduce-transparency and contrast settings, or no live
         * blur on this device), when menus stay Solid.
         */
        fun inUse(choice: PanelMaterial, solidOnly: Boolean): PanelMaterial = if (solidOnly) Solid else choice
    }
}
