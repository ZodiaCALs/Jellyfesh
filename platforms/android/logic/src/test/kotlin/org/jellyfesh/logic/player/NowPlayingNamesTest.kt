package org.jellyfesh.logic.player

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jellyfesh.logic.core.ArtistLink
import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.AuxLine
import org.jellyfesh.logic.core.AuxTrack
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.core.ItemRef
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.library.GoTo

/** Now Playing's names and Show Translations (ADR-0038). */
class NowPlayingNamesTest {
    @Test
    fun eachNameWithAPageLeadsToIt() {
        val names = NowPlayingNames.names(
            listOf(
                ArtistLink("Invented Singer", ItemRef.Artist(7)),
                ArtistLink(" feat. ", null),
                ArtistLink("Guest", ItemRef.Source("org.example.music", ItemKind.Artist, "ar9")),
            ),
            album = "Night Swim",
            albumPage = ItemRef.Album(3),
        )
        assertEquals(GoTo.LibraryArtistPage(7, "Invented Singer"), names.artists[0].goTo)
        assertNull(names.artists[1].goTo)
        assertEquals(GoTo.SourcePage("org.example.music", "ar9", ItemKind.Artist, "Guest"), names.artists[2].goTo)
        assertEquals(NamePart("Night Swim", GoTo.LibraryAlbum(3, "Night Swim")), names.album)
    }

    @Test
    fun namesWithoutPagesArePlainText() {
        val names = NowPlayingNames.names(listOf(ArtistLink("Somebody", null)), album = "Something", albumPage = null)
        assertEquals(listOf(NamePart("Somebody", null)), names.artists)
        assertEquals(NamePart("Something", null), names.album)
        assertNull(NowPlayingNames.names(emptyList(), album = " ", albumPage = null).album)
        assertNull(NowPlayingNames.place(ItemRef.Track(1), "Song"), "only artists and albums have name pages")
        assertNull(NowPlayingNames.place(ItemRef.Source("p", ItemKind.Playlist, "x"), "List"))
    }

    private fun doc(tracks: List<AuxTrack>) = LyricDoc(
        language = "ja",
        timing = Timing.Line,
        offsetMs = 0,
        agents = emptyList(),
        lines = emptyList(),
        tracks = tracks,
        format = LyricFormat.Lrc,
        origin = null,
    )

    @Test
    fun translationsShowWithATranslatedLine() {
        val line = mapOf(0 to AuxLine("A line", emptyList()))
        assertTrue(NowPlayingNames.hasTranslation(doc(listOf(AuxTrack(AuxKind.Translation, "en", line)))))
        assertFalse(NowPlayingNames.hasTranslation(doc(listOf(AuxTrack(AuxKind.Translation, "en", emptyMap())))))
        assertFalse(NowPlayingNames.hasTranslation(doc(listOf(AuxTrack(AuxKind.Romanization, "ja-Latn", line)))))
        assertFalse(NowPlayingNames.hasTranslation(doc(emptyList())))
        assertFalse(NowPlayingNames.hasTranslation(null))
    }
}
