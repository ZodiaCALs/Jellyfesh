package org.jellyfesh.logic.lyrics

import kotlin.test.Test
import kotlin.test.assertEquals

/** Words in a layout where every character is 10 wide and every row 20 high. */
class WordPlacesTest {
    private val reach = 5f

    /** [text] in rows of [width] characters, read from the left or from the right. */
    private fun places(text: String, words: List<String>, width: Int = 100, rtl: Boolean = false): WordPlaces {
        var at = 0
        val ranges = words.map { word -> text.indexOf(word, at).let { start -> (start until start + word.length).also { at = it.last + 1 } } }
        val rows = (text.length + width - 1) / width
        val lines = (0 until rows).map { row ->
            val end = minOf(text.length - row * width, width) * 10f
            if (rtl) TextRow(width * 10f - end, row * 20f, width * 10f, row * 20f + 20f, row * 20f + 15f) else TextRow(0f, row * 20f, end, row * 20f + 20f, row * 20f + 15f)
        }
        return WordPlaces(text, ranges, lines, reach) { i ->
            val left = if (rtl) (width - 1 - i % width) * 10f else i % width * 10f
            Box(left, i / width * 20f, left + 10f, i / width * 20f + 20f)
        }
    }

    private fun PlacedWord.all() = before + rooms + after

    @Test
    fun aWordHasHalfOfTheSpaceAtEitherSide() {
        val places = places("aa bb cc", listOf("aa", "bb", "cc"))
        assertEquals(3, places.count)
        // Past the text's edges letters may reach a little further.
        assertEquals(PlacedWord(emptyList(), listOf(Box(0f, 0f, 20f, 20f)), listOf(Box(-5f, -5f, 25f, 25f)), emptyList()), places.place(0))
        assertEquals(PlacedWord(emptyList(), listOf(Box(30f, 0f, 50f, 20f)), listOf(Box(25f, -5f, 55f, 25f)), emptyList()), places.place(1))
        assertEquals(PlacedWord(emptyList(), listOf(Box(60f, 0f, 80f, 20f)), listOf(Box(55f, -5f, 85f, 25f)), emptyList()), places.place(2))
    }

    @Test
    fun fromRightToLeftTheHalvesChangeSides() {
        val places = places("aa bb", listOf("aa", "bb"), width = 5, rtl = true)
        assertEquals(listOf(Box(25f, -5f, 55f, 25f)), places.place(0).rooms)
        assertEquals(listOf(Box(-5f, -5f, 25f, 25f)), places.place(1).rooms)
    }

    @Test
    fun textWithoutATimeGoesWithTheWordBeforeItAndTheFirstWithWhatStandsBeforeThat() {
        val places = places("(ah) yeah, oh now", listOf("yeah", "now"))
        val first = places.place(0)
        assertEquals(listOf(Box(-5f, -5f, 50f, 25f)), first.before)
        assertEquals(listOf(Box(50f, 0f, 90f, 20f)), first.rows)
        assertEquals(listOf(Box(50f, -5f, 90f, 25f)), first.rooms)
        // ", oh " up to the middle of its last space.
        assertEquals(listOf(Box(90f, -5f, 135f, 25f)), first.after)
        assertEquals(listOf(Box(135f, -5f, 175f, 25f)), places.place(1).rooms)
    }

    @Test
    fun wordsWithoutSpacesTouch() {
        val places = places("夜に駆ける", listOf("夜", "に", "駆", "ける"))
        assertEquals(listOf(Box(-5f, -5f, 10f, 25f)), places.place(0).rooms)
        assertEquals(listOf(Box(10f, -5f, 20f, 25f)), places.place(1).rooms)
        assertEquals(listOf(Box(30f, -5f, 55f, 25f)), places.place(3).rooms)
    }

    @Test
    fun aWordOverTwoRowsHasABoxOnEach() {
        val word = places("ab cdefgh", listOf("ab", "cdefgh"), width = 5).place(1)
        assertEquals(listOf(Box(30f, 0f, 50f, 20f), Box(0f, 20f, 40f, 40f)), word.rows)
        // Only the text's outer edges give more room: between its rows there is another row.
        assertEquals(listOf(Box(25f, -5f, 55f, 20f), Box(-5f, 20f, 45f, 45f)), word.rooms)
    }

    /** What is drawn apart and what is left of the line make the whole line: no point of it is there twice, and none is missing. */
    @Test
    fun theWordsShareTheWholeLine() {
        val lines = listOf(
            places("aa bb cc", listOf("aa", "bb", "cc")), places("(ah) yeah, oh now", listOf("yeah", "now")), places("夜に駆ける", listOf("夜", "に", "駆", "ける")),
            places("ab cdefgh ij", listOf("ab", "cdefgh", "ij"), width = 5), places("aa bb, (x) cc", listOf("aa", "bb", "cc"), width = 13, rtl = true), places("no times", emptyList()),
        )
        for (places in lines) {
            val boxes = (0 until places.count).flatMap { places.place(it).all() }
            val text = (0 until places.count).flatMap { places.place(it).run { before + rows + after } }
            // Between the pixels' edges, where a point is in one box or another and never on a border.
            for (row in text.groupBy { it.top }.values) for (i in row.minOf { it.left }.toInt() until row.maxOf { it.right }.toInt()) {
                val x = i + 0.5f
                val y = row.first().top + 10f
                assertEquals(1, boxes.count { x > it.left && x < it.right && y > it.top && y < it.bottom }, "at $x, $y")
            }
        }
    }

    @Test
    fun aLineWithoutTimesForWordsIsOneWord() {
        val places = places("no times", emptyList())
        assertEquals(1, places.count)
        assertEquals(listOf(Box(0f, 0f, 80f, 20f)), places.place(0).rows)
        assertEquals(0, places("", emptyList()).count)
    }

    @Test
    fun wordsAreCountedByWhatIsSung() {
        val places = places("aa bb cc", listOf("aa", "bb", "cc"))
        assertEquals(listOf(0, 1, 2, 3), listOf(0, 3, 6, 8).map(places::sung))
    }

    @Test
    fun aLongNoteHasItsLettersWithTheWordsOwnRoomAtItsEnds() {
        val places = places("a looong b", listOf("a", "looong", "b"))
        val letters = places.letters(1, places.place(1))
        assertEquals(6, letters.size)
        assertEquals(PlacedLetter(2..2, 20f, Box(15f, -5f, 30f, 25f), 25f, 15f), letters.first())
        assertEquals(PlacedLetter(3..3, 30f, Box(30f, -5f, 40f, 25f), 35f, 15f), letters[1])
        assertEquals(PlacedLetter(7..7, 70f, Box(70f, -5f, 85f, 25f), 75f, 15f), letters.last())
    }

    @Test
    fun aLetterIsWhatAReaderCountsAsOne() {
        // A letter with its accent written after it, a flag of two characters, Hangul.
        assertEquals(listOf(0..1, 2..2), Letters.of("e\u0301a", 0..2))
        assertEquals(listOf(3..3, 4..4), Letters.of("la 사랑", 3..4))
        assertEquals(1, Letters.of("\uD83C\uDDEB\uD83C\uDDF7", 0..3).size)
        // Where letters are joined, the word is one.
        assertEquals(listOf(0..3), Letters.of("حبيب", 0..3))
        assertEquals(emptyList(), Letters.of("a", IntRange.EMPTY))
    }
}
