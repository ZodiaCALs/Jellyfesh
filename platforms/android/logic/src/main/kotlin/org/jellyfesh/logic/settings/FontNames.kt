package org.jellyfesh.logic.settings

/**
 * The family name of an OpenType or TrueType font file, read from its `name` table (ADR-0039): Android lists the
 * system's font files (`SystemFonts.getAvailableFonts`) but not their families, so the font picker reads each one.
 * The typographic family (name 16) wins over the family (name 1); English (Windows, en-US) over other languages; a
 * Mac Roman name is read as Latin-1. Collections (`ttcf`) are skipped: Compose loads a file's first face only.
 */
object FontNames {
    /** Reads [length] bytes at [offset] of the file, or fewer at its end. */
    fun interface Reader {
        fun read(offset: Long, length: Int): ByteArray
    }

    fun family(reader: Reader): String? = runCatching { parse(reader) }.getOrNull()

    private fun parse(reader: Reader): String? {
        val header = reader.read(0, 12)
        if (header.size < 12) return null
        val version = u32(header, 0)
        if (version != 0x00010000L && version != 0x4F54544FL && version != 0x74727565L) return null // ttcf and others
        val tables = u16(header, 4)
        val records = reader.read(12, tables * 16)
        var nameOffset = -1L
        var nameLength = 0
        for (i in 0 until tables) {
            val at = i * 16
            if (at + 16 > records.size) break
            if (u32(records, at) == 0x6E616D65L) { // "name"
                nameOffset = u32(records, at + 8)
                nameLength = u32(records, at + 12).toInt()
            }
        }
        if (nameOffset < 0 || nameLength <= 6 || nameLength > 1 shl 20) return null
        val name = reader.read(nameOffset, nameLength)
        val count = u16(name, 2)
        val strings = u16(name, 4)
        data class Found(val rank: Int, val text: String)
        var best: Found? = null
        for (i in 0 until count) {
            val at = 6 + i * 12
            if (at + 12 > name.size) break
            val platform = u16(name, at)
            val encoding = u16(name, at + 2)
            val language = u16(name, at + 4)
            val id = u16(name, at + 6)
            if (id != 1 && id != 16) continue
            val length = u16(name, at + 8)
            val start = strings + u16(name, at + 10)
            if (start + length > name.size) continue
            val bytes = name.copyOfRange(start, start + length)
            val text = when {
                platform == 3 && (encoding == 1 || encoding == 10) -> String(bytes, Charsets.UTF_16BE)
                platform == 0 -> String(bytes, Charsets.UTF_16BE)
                platform == 1 && encoding == 0 -> String(bytes, Charsets.ISO_8859_1)
                else -> continue
            }.trim()
            if (text.isEmpty()) continue
            val english = (platform == 3 && language == 0x0409) || (platform == 1 && language == 0)
            val rank = (if (id == 16) 2 else 0) + (if (english) 1 else 0)
            if (best == null || rank > best.rank) best = Found(rank, text)
        }
        return best?.text
    }

    private fun u16(b: ByteArray, at: Int): Int = ((b[at].toInt() and 0xFF) shl 8) or (b[at + 1].toInt() and 0xFF)

    private fun u32(b: ByteArray, at: Int): Long =
        ((b[at].toLong() and 0xFF) shl 24) or ((b[at + 1].toLong() and 0xFF) shl 16) or
            ((b[at + 2].toLong() and 0xFF) shl 8) or (b[at + 3].toLong() and 0xFF)
}
