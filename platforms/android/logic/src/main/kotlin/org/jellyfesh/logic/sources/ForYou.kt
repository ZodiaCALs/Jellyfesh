package org.jellyfesh.logic.sources

import org.jellyfesh.logic.core.BecauseYouPlayed
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ForYouSnapshot
import org.jellyfesh.logic.core.ForYouSource

/** One shelf of For You. */
sealed interface ForYouShelf {
    val key: String

    /** A source's recommendations: its items, else a placeholder while it loads, else why it failed. */
    data class Source(val source: ForYouSource) : ForYouShelf {
        override val key: String get() = "fy:${source.plugin}"
        val placeholder: Boolean get() = source.items.isEmpty() && source.loading
        val failed: String? get() = source.error?.takeIf { source.items.isEmpty() && !source.loading }
    }

    /** "Because You Played {artist}". */
    data class Because(val because: BecauseYouPlayed) : ForYouShelf {
        override val key: String get() = "because:${because.artist}"
    }

    /** A Because You Played shelf still loading: its shape. */
    data class BecausePlaceholder(val index: Int) : ForYouShelf {
        override val key: String get() = "because-loading:$index"
    }
}

/**
 * For You (docs/ui.md, "For You", v0.0.10): one shelf for each signed-in source that recommends,
 * titled with its name, in Sources' order; then Because You Played shelves. A source still loading
 * shows a placeholder, one that failed its reason with Try Again; while Because You Played loads
 * with none yet, two placeholders. No shelf is padded with anything else. With no shelf and nothing
 * loading: "Nothing for You Yet". The page asks for the shelves as it shows; the core keeps them
 * and decides when they are stale.
 */
object ForYouModel {
    const val BECAUSE_PLACEHOLDERS = 2

    fun shelves(snapshot: ForYouSnapshot): List<ForYouShelf> = buildList {
        snapshot.sources.forEach { source ->
            if (source.items.isNotEmpty() || source.loading || source.error != null) add(ForYouShelf.Source(source))
        }
        snapshot.because.filter { it.items.isNotEmpty() }.forEach { add(ForYouShelf.Because(it)) }
        if (snapshot.becauseLoading && snapshot.because.none { it.items.isNotEmpty() }) {
            repeat(BECAUSE_PLACEHOLDERS) { add(ForYouShelf.BecausePlaceholder(it)) }
        }
    }

    /** "Nothing for You Yet": no shelf, and nothing loading. */
    fun empty(snapshot: ForYouSnapshot): Boolean = shelves(snapshot).isEmpty()

    /** As the page or Home's section shows: every part, kept data first, then fresh where stale. */
    fun refresh(): Command = Command.RefreshForYou(null)

    /** Try Again on a source's shelf. */
    fun retry(source: ForYouSource): Command = Command.RefreshForYou(source.plugin)
}
