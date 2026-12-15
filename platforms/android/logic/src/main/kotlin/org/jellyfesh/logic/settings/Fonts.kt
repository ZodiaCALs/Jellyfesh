package org.jellyfesh.logic.settings

/**
 * The interface font on Android (ADR-0039): Customize's Typeface is a font setting (`"format": "font"`, plugin API
 * 1.6) whose value is one of its presets or a font's family name. The picker offers the presets, then the families of
 * the fonts on the device (read from the system's font files), searchable. A family the device lacks falls back to
 * the system's font.
 */
object Fonts {
    /** The longest family name a font setting holds (plugin API 1.6). */
    const val MAX_NAME = 128

    data class Choice(val value: String, val title: String, val family: Boolean)

    /** The presets in the schema's order, then the families (sorted without case, each once), filtered by [query]. */
    fun choices(presets: List<Pair<String, String>>, families: List<String>, query: String): List<Choice> {
        val out = presets.map { (value, title) -> Choice(value, title, family = false) }.toMutableList()
        families.map { it.trim() }
            .filter { it.isNotEmpty() && it.length <= MAX_NAME }
            .distinctBy { it.lowercase() }
            .sortedBy { it.lowercase() }
            .forEach { out += Choice(it, it, family = true) }
        val wanted = query.trim().lowercase()
        return if (wanted.isEmpty()) out else out.filter { it.title.lowercase().contains(wanted) }
    }

    /** The title of a value: its preset's, else the family name. */
    fun title(value: String, presets: List<Pair<String, String>>): String = presets.firstOrNull { it.first == value }?.second ?: value

    /** Whether [value] names a family (not a preset). */
    fun isFamily(value: String, presets: List<Pair<String, String>>): Boolean = value.isNotBlank() && presets.none { it.first == value }

    /** Whether [family] is one of [installed], compared without case. */
    fun installed(family: String, installed: Collection<String>): Boolean = installed.any { it.equals(family.trim(), ignoreCase = true) }
}
