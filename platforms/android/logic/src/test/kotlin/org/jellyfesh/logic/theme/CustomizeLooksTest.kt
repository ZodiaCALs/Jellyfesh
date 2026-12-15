package org.jellyfesh.logic.theme

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.Appearance
import org.jellyfesh.logic.core.FluidGlow
import org.jellyfesh.logic.core.FluidKeyframe
import org.jellyfesh.logic.core.FluidMotion
import org.jellyfesh.logic.core.FluidSpec
import org.jellyfesh.logic.core.GlassRecipe
import org.jellyfesh.logic.core.GlassStyle
import org.jellyfesh.logic.core.LookSnapshot
import org.jellyfesh.logic.core.NowPlayingBackground
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.core.Theme
import org.jellyfesh.logic.core.ThemeSnapshot
import org.jellyfesh.logic.player.NowPlayingBackdrop
import org.jellyfesh.logic.player.NowPlayingBackdrops
import org.jellyfesh.logic.settings.FontNames
import org.jellyfesh.logic.settings.Fonts

/** The looks of v0.1.1 (ADR-0039) on Android: fonts, glass styles and the Fluid backdrop. */
class CustomizeLooksTest {
    private val smoked = GlassRecipe(alpha = 1.1f, blur = 1.15f, saturation = 0.8f, tint = "glass-styles.smoke", thickness = 0)

    @Test
    fun glassStylesTintAndScaleTheGrades() {
        val veil = 0x9EFBFEFF.toInt()
        val smoke = 0xFF8F9397.toInt()
        val tinted = GlassStyles.tint(veil, smoked) { if (it == "glass-styles.smoke") smoke else null }
        assertEquals(0x8F9397, tinted and 0xFFFFFF, "the style's own colour")
        assertEquals(Math.round(0x9E / 255f * 1.1f * 255f), tinted ushr 24, "the grade's alpha, scaled")
        assertEquals(veil, GlassStyles.tint(veil, GlassRecipe.Standard) { null }, "Standard changes nothing")
        assertEquals(1f, GlassStyles.alpha(0.9f, smoked.copy(alpha = 1.45f)))
        assertEquals(36.8f, GlassStyles.blur(32f, smoked), 1e-4f)
        assertTrue(GlassStyles.ALL.filter(GlassStyles::needsPro).size == 5)
        assertEquals(GlassStyle.Standard, GlassStyles.ALL.first())
    }

    private val glow = FluidGlow(
        color = 1, x = 0.2f, y = 0.22f, radius = 0.62f, periodMs = 28_000, travelX = 0.11f, travelY = 0.0825f,
        pulse = 0.06f, phaseX = 0f, phaseY = 0.6f, path = emptyList(),
    )

    @Test
    fun fluidGlowsFollowTheCoresFormula() {
        val start = Fluid.at(glow, 0f)
        assertEquals(0.11f, start.dx, 1e-6f)
        assertEquals((0.0825 * kotlin.math.sin(0.6)).toFloat(), start.dy, 1e-6f)
        val round = Fluid.at(glow, 1f)
        assertTrue(abs(round.dx - start.dx) < 1e-5f && abs(round.dy - start.dy) < 1e-5f, "a round brings it back")
        val quarter = Fluid.at(glow, 0.25f)
        assertTrue(abs(quarter.dx - start.dx) > 0.05f)
        assertEquals(FluidKeyframe(0f, 0f, 1f), Fluid.Rest)
        assertEquals(listOf(1, 2, 3, 4), Fluid.palette(listOf(1, 2, 3, 4, 5), listOf(9)))
        assertEquals(listOf(9), Fluid.palette(listOf(1), listOf(9)))
        assertEquals(0f to 1f, Fluid.STOPS.first())
    }

    private fun theme(fluid: Boolean) = ThemeSnapshot(
        uid = 1, hue = 250f, fromArtwork = true,
        light = Theme(250f, Appearance.Light, emptyMap()), dark = Theme(250f, Appearance.Dark, emptyMap()),
        backdropLight = "/b-light.png", backdropDark = "/b-dark.png",
        fluidLight = if (fluid) listOf(1, 2, 3, 4) else emptyList(), fluidDark = if (fluid) listOf(5, 6, 7, 8) else emptyList(),
    )

    @Test
    fun theLookSaysWhenFluidIsDrawn() {
        val spec = FluidSpec(FluidMotion.Calm, listOf(glow))
        val settings = Settings(nowPlayingBackground = NowPlayingBackground.Fluid)
        val on = LookSnapshot.Default.copy(backdrop = NowPlayingBackground.Fluid, fluid = spec)
        assertEquals(NowPlayingBackdrop.Fluid(spec, listOf(5, 6, 7, 8)), NowPlayingBackdrops.of(settings, theme(true), dark = true, remote = false, look = on))
        // Pro off: the core's look says Artwork.
        val off = LookSnapshot.Default.copy(backdrop = NowPlayingBackground.Artwork)
        assertEquals(NowPlayingBackdrop.Image("/b-light.png", blurredCover = false), NowPlayingBackdrops.of(settings, theme(true), dark = false, remote = false, look = off))
        // Without colours yet, the artwork backdrop stands in.
        assertEquals(NowPlayingBackdrop.Image("/b-dark.png", blurredCover = false), NowPlayingBackdrops.of(settings, theme(false), dark = true, remote = false, look = on))
        assertEquals(NowPlayingBackdrop.Misty, NowPlayingBackdrops.of(settings, theme(true), dark = true, remote = true, look = on))
    }

    @Test
    fun fontsOfferPresetsThenFamilies() {
        val presets = listOf("system" to "System", "serif" to "Serif")
        val all = Fonts.choices(presets, listOf("Roboto", "roboto", "Noto Serif", " ", "x".repeat(129)), "")
        assertEquals(listOf("system", "serif", "Noto Serif", "Roboto"), all.map { it.value })
        assertEquals(listOf("Serif", "Noto Serif"), Fonts.choices(presets, listOf("Noto Serif", "Roboto"), "SERIF").map { it.title })
        assertEquals("Serif", Fonts.title("serif", presets))
        assertEquals("Roboto", Fonts.title("Roboto", presets))
        assertTrue(Fonts.isFamily("Roboto", presets) && !Fonts.isFamily("serif", presets))
        assertTrue(Fonts.installed("roboto ", listOf("Roboto")))
    }

    @Test
    fun theFontFamilyComesWithTheLookAndAnInstalledFont() {
        val look = LookStyle(LookSnapshot.Default.copy(customized = true, fontFamily = "Roboto Flex"))
        assertEquals("Roboto Flex", look.fontFamily { it == "Roboto Flex" })
        assertNull(look.fontFamily { false }, "a missing font falls back")
        assertNull(LookStyle(LookSnapshot.Default.copy(fontFamily = "Roboto Flex")).fontFamily { true }, "only with the plugin's look")
    }
}

/** The family names Android's font picker reads from the system's font files (ADR-0039). */
class FontNamesTest {
    /** A minimal sfnt with one `name` table holding [names] (platform, encoding, language, name id, text). */
    private fun font(names: List<List<Any>>, version: Long = 0x00010000L): ByteArray {
        val strings = java.io.ByteArrayOutputStream()
        val records = java.io.ByteArrayOutputStream()
        for (n in names) {
            val (platform, encoding, language, id) = n.take(4).map { it as Int }
            val text = (n[4] as String).toByteArray(if (platform == 1) Charsets.ISO_8859_1 else Charsets.UTF_16BE)
            for (v in listOf(platform, encoding, language, id, text.size, strings.size())) records.write(byteArrayOf((v shr 8).toByte(), v.toByte()))
            strings.write(text)
        }
        val table = java.io.ByteArrayOutputStream()
        val header = listOf(0, names.size, 6 + names.size * 12)
        header.forEach { table.write(byteArrayOf((it shr 8).toByte(), it.toByte())) }
        table.write(records.toByteArray())
        table.write(strings.toByteArray())
        val name = table.toByteArray()
        val out = java.io.ByteArrayOutputStream()
        fun u32(v: Long) = out.write(byteArrayOf((v shr 24).toByte(), (v shr 16).toByte(), (v shr 8).toByte(), v.toByte()))
        fun u16(v: Int) = out.write(byteArrayOf((v shr 8).toByte(), v.toByte()))
        u32(version); u16(1); u16(16); u16(0); u16(0)
        u32(0x6E616D65L); u32(0); u32(28); u32(name.size.toLong())
        out.write(name)
        return out.toByteArray()
    }

    private fun read(bytes: ByteArray) = FontNames.Reader { offset, length ->
        bytes.copyOfRange(offset.toInt().coerceAtMost(bytes.size), (offset + length).toInt().coerceAtMost(bytes.size))
    }

    @Test
    fun theTypographicFamilyInEnglishWins() {
        val bytes = font(
            listOf(
                listOf(3, 1, 0x0411, 1, "源ノ角ゴシック"),
                listOf(3, 1, 0x0409, 1, "Noto Sans CJK JP Medium"),
                listOf(3, 1, 0x0409, 16, "Noto Sans CJK JP"),
            ),
        )
        assertEquals("Noto Sans CJK JP", FontNames.family(read(bytes)))
        assertEquals("Roboto", FontNames.family(read(font(listOf(listOf(1, 0, 0, 1, "Roboto"))))))
        assertEquals("源ノ角ゴシック", FontNames.family(read(font(listOf(listOf(3, 1, 0x0411, 1, "源ノ角ゴシック"))))))
    }

    @Test
    fun collectionsAndNonsenseHaveNoFamily() {
        assertNull(FontNames.family(read(font(listOf(listOf(3, 1, 0x0409, 1, "X")), version = 0x74746366L))))
        assertNull(FontNames.family(read(ByteArray(5))))
        assertNull(FontNames.family(read(font(emptyList()))))
    }
}
