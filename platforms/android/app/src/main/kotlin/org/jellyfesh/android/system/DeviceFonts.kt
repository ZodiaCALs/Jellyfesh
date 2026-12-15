package org.jellyfesh.android.system

import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import java.io.File
import java.io.RandomAccessFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.jellyfesh.logic.settings.FontNames

/**
 * The fonts installed on the device, for Customize's Typeface (ADR-0039): Android 10 and later list the system's
 * font files (`SystemFonts.getAvailableFonts`); earlier versions are read from /system/fonts. Neither names the
 * families, so each file's `name` table is read ([FontNames]), once, off the main thread, the first time the picker
 * or the look asks. A family becomes a Compose [FontFamily] of its files (every weight and slant the device has);
 * collections (.ttc) are left out, as Compose loads only a file's first face. Jellyfesh adds no fonts (ADR-0020).
 */
object DeviceFonts {
    private class Face(val file: File, val weight: Int, val italic: Boolean)

    /** Every family's faces, once read (null until then). Compose state: readers recompose when it arrives. */
    private var faces by mutableStateOf<Map<String, List<Face>>?>(null)

    /** The families, sorted; empty until [load] has run. */
    val families: List<String> get() = faces?.keys?.sortedBy { it.lowercase() }.orEmpty()

    /** Whether the list has been read. */
    val loaded: Boolean get() = faces != null

    /** Reads the families once (off the main thread). */
    suspend fun load() {
        if (faces != null) return
        val read = withContext(Dispatchers.IO) { runCatching { readFaces() }.getOrDefault(emptyMap()) }
        faces = read
    }

    /** The Compose family for [name] (compared without case), or null while it is missing or not read yet. */
    fun family(name: String): FontFamily? {
        val all = faces ?: return null
        val list = all.entries.firstOrNull { it.key.equals(name.trim(), ignoreCase = true) }?.value ?: return null
        val fonts = list.mapNotNull { face ->
            runCatching { Font(face.file, FontWeight(face.weight.coerceIn(1, 1000)), if (face.italic) FontStyle.Italic else FontStyle.Normal) }.getOrNull()
        }
        return if (fonts.isEmpty()) null else FontFamily(fonts)
    }

    /** Whether [name] is installed; false until the list is read. */
    fun installed(name: String): Boolean = faces?.keys?.any { it.equals(name.trim(), ignoreCase = true) } == true

    private fun readFaces(): Map<String, List<Face>> {
        val files: List<Triple<File, Int, Boolean>> = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            android.graphics.fonts.SystemFonts.getAvailableFonts().mapNotNull { font ->
                val file = font.file ?: return@mapNotNull null
                Triple(file, font.style.weight, font.style.slant == android.graphics.fonts.FontStyle.FONT_SLANT_ITALIC)
            }
        } else {
            File("/system/fonts").listFiles().orEmpty().map { file ->
                val name = file.name.lowercase()
                Triple(file, if ("bold" in name) 700 else 400, "italic" in name)
            }
        }
        val out = LinkedHashMap<String, MutableList<Face>>()
        for ((file, weight, italic) in files) {
            val extension = file.extension.lowercase()
            if (extension != "ttf" && extension != "otf") continue
            val family = runCatching {
                RandomAccessFile(file, "r").use { raf ->
                    FontNames.family { offset, length ->
                        val size = (raf.length() - offset).coerceIn(0, length.toLong()).toInt()
                        val bytes = ByteArray(size)
                        raf.seek(offset)
                        raf.readFully(bytes)
                        bytes
                    }
                }
            }.getOrNull() ?: continue
            out.getOrPut(family) { ArrayList() } += Face(file, weight, italic)
        }
        return out
    }
}
