package org.jellyfesh.android

import org.jellyfesh.logic.core.AuxKind
import org.jellyfesh.logic.core.AuxLine
import org.jellyfesh.logic.core.AuxTrack
import org.jellyfesh.logic.core.LyricDoc
import org.jellyfesh.logic.core.LyricFormat
import org.jellyfesh.logic.core.LyricLine
import org.jellyfesh.logic.core.LyricWord
import org.jellyfesh.logic.core.TextDir
import org.jellyfesh.logic.core.Timing
import org.jellyfesh.logic.lyrics.LyricsBars
import org.jellyfesh.logic.lyrics.TimelineArrays
import org.jellyfesh.logic.time.LyricCursor
import org.jellyfesh.logic.time.LyricLineKind
import org.jellyfesh.logic.time.LyricPlace
import org.jellyfesh.logic.time.LyricTimelineLookup

/** Lyrics with the timeline the core would send for them. */
internal class SampleSong(val doc: LyricDoc, val timeline: LyricTimelineLookup)

/** The invented lyrics of the pictures: a song timed by line, and one timed word by word with lines of every kind. */
internal object SampleLyrics {
    /** The first lines of the other apps' screenshots, each until the next one. */
    val byLine: SampleSong = listOf(
        "Morning folds the harbour into light",
        "Every rope and mast remembers night",
        "Slow tide, carry me",
        "Lanterns drift where the water ends",
        "Gulls write circles over the pier",
        "Hold the evening a little longer",
        "Slow tide, carry me home",
        "The ferry hums its one low note",
    ).let { texts ->
        val starts = texts.indices.map { it * 3_200L + 400 }
        val lines = texts.mapIndexed { i, text -> LyricLine(i, starts[i], starts.getOrNull(i + 1), null, text, emptyList(), emptyList(), TextDir.Ltr) }
        SampleSong(LyricDoc("en", Timing.Line, 0, emptyList(), lines, emptyList(), LyricFormat.Lrc, null), SampleTimeline(lines))
    }

    /**
     * Word by word, as Jellyfesh Web's lyrics tests sing it: long lines that wrap, a translation and
     * a romanization, Han and Kana, Arabic, background vocals; then a short gap between two
     * lines, an instrumental the lyrics mark and, before the last line, a long gap they do not.
     */
    val byWord: SampleSong = song(
        // The line before the long gap dims in it, and the last one until the song ends.
        mapOf(34_000L to 8, 49_000L to 9),
        Sung(1_000, 5_000, "Every lantern on the harbour wall remembers how the evening tide came softly over the stones", "港口墙上的每一盏灯笼都记得傍晚的潮水如何轻轻漫过石头"),
        Sung(5_000, 9_000, "夕暮れの|港に|灯りが|ともり、|波の音|だけが|静かに|響いて|いる", "黄昏的港口亮起灯火，只有海浪的声音静静回响", "yūgure no minato ni akari ga tomori, nami no oto dake ga shizuka ni hibiite iru"),
        Sung(9_000, 13_000, "清晨把|港湾|折进|光里，|每根|绳索|都还|记得夜", roman = "qīngchén bǎ gǎngwān zhé jìn guāng lǐ, měi gēn shéngsuǒ dōu hái jìde yè"),
        Sung(13_000, 17_000, "ضوء الصباح يعبر المرفأ القديم ببطء نحو البحر البعيد", "晨光缓缓越过旧港，向远方的大海而去", dir = TextDir.Rtl),
        Sung(17_000, 20_000, "And every rope and every mast is singing of the long night", background = "singing of the long night"),
        // Two seconds without a line: "Slow tide" stays the current one.
        Sung(20_000, 22_000, "Slow tide, carry me", "慢潮啊，带我走"),
        Sung(24_000, 26_000, "Won|der|ful night", "多么美好的夜"),
        // Six seconds the lyrics mark as an instrumental, with a line without words.
        Sung(26_000, 32_000, ""),
        Sung(32_000, 34_000, "Good morning, ferry", "早安，渡船"),
        // Twelve seconds without a word about it.
        Sung(46_000, 49_000, "Nobody counts the hours here", "这里没有人数着时间"),
    )

    /** One sung line: "one two" are two words, "won|der|ful" is one word in parts. */
    private class Sung(
        val from: Long,
        val to: Long,
        val text: String,
        val translation: String? = null,
        val roman: String? = null,
        val background: String? = null,
        val dir: TextDir = TextDir.Ltr,
    )

    private fun words(text: String, from: Long, to: Long): List<LyricWord> {
        val parts = text.split(' ').filter { it.isNotEmpty() }.flatMap { word -> word.split('|').let { all -> all.mapIndexed { i, part -> part to (i < all.lastIndex) } } }
        val step = (to - from) / parts.size.coerceAtLeast(1)
        return parts.mapIndexed { i, (part, joins) -> LyricWord(from + i * step, from + (i + 1) * step, part, joins) }
    }

    private fun song(dims: Map<Long, Int>, vararg sung: Sung): SampleSong {
        val lines = sung.mapIndexed { i, line ->
            LyricLine(
                i, line.from, line.to, null, line.text.replace("|", ""), words(line.text, line.from, line.to),
                line.background?.let { words(it, line.from, line.to) }.orEmpty(), line.dir,
            )
        }
        fun track(kind: AuxKind, language: String, text: (Sung) -> String?) =
            AuxTrack(kind, language, sung.withIndex().mapNotNull { (i, line) -> text(line)?.let { i to AuxLine(it, emptyList()) } }.toMap())
        val tracks = listOf(track(AuxKind.Translation, "zh-Hans") { it.translation }, track(AuxKind.Romanization, "und-Latn") { it.roman })
        return SampleSong(LyricDoc("en", Timing.Word, 0, emptyList(), lines, tracks, LyricFormat.Ttml, null), SampleTimeline(lines, dims))
    }
}

/**
 * The timeline the core would send for lines that follow one another, looked up by the app's own
 * port. Each line is the current one until the next begins; [dims] are the lines a long pause
 * follows, from when on. A line without text is an instrumental.
 */
internal class SampleTimeline(lines: List<LyricLine>, dims: Map<Long, Int> = emptyMap()) : LyricTimelineLookup {
    override val arrays: TimelineArrays

    init {
        val starts = lines.map { it.startMs ?: TimelineArrays.NONE }
        val ends = lines.map { it.endMs ?: TimelineArrays.NONE }
        // From each start its line, and from an end before the next start none.
        val changes = lines.indices.flatMap { i ->
            listOfNotNull(starts[i] to i.toLong(), (ends[i] to TimelineArrays.NONE).takeIf { (end) -> end < (starts.getOrNull(i + 1) ?: Long.MAX_VALUE) && end != TimelineArrays.NONE })
        }
        val words = lines.flatMap { it.words }
        val stays = (starts.mapIndexed { i, start -> Triple(start, i, true) } + dims.map { (from, line) -> Triple(from, line, false) }).sortedBy { it.first }
        arrays = TimelineArrays(
            lineStarts = starts.toLongArray(),
            lineEnds = ends.toLongArray(),
            segmentStarts = changes.map { it.first }.toLongArray(),
            segmentLines = changes.map { it.second }.toLongArray(),
            wordOffsets = lines.runningFold(0L) { sum, line -> sum + line.words.size }.toLongArray(),
            wordStarts = words.map { it.startMs }.toLongArray(),
            wordEnds = words.map { it.endMs }.toLongArray(),
            lineKinds = lines.map { if (it.text.isEmpty()) LyricLineKind.Dots else LyricLineKind.Words },
            placeStarts = stays.map { it.first }.toLongArray(),
            placeLines = stays.map { it.second.toLong() }.toLongArray(),
            placeCurrent = stays.map { it.third },
            // The core's own rule also asks how many letters it has for its length (docs/lyrics-model.md).
            wordHeld = words.map { it.endMs - it.startMs >= 900 && it.text.length <= 12 },
        )
    }

    override fun place(tMs: Long): LyricPlace = LyricsBars.place(arrays, tMs)

    override val isEmpty: Boolean get() = arrays.lineStarts.isEmpty()

    override fun cursor(tMs: Long): LyricCursor {
        val line = LyricsBars.activeLine(arrays, tMs) ?: return LyricCursor.None
        val sung = LyricsBars.bar(arrays, tMs).words
        val word = sung.indexOfLast { it > 0f }.takeIf { it >= 0 } ?: return LyricCursor(line, null, 0f)
        return LyricCursor(line, word, sung[word])
    }

    override fun nextChange(tMs: Long): Long? =
        (arrays.segmentStarts.asSequence() + arrays.wordStarts.asSequence() + arrays.wordEnds.asSequence()).filter { it > tMs }.minOrNull()
}
