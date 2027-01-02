package org.jellyfesh.logic.library

/**
 * A long list read from the core in pages (`albums(offset, limit)` and friends): the pages a view needs for its visible
 * rows, and how long the list is, which a page not read yet is part of. The core answers each page synchronously; the app
 * asks off the main thread.
 *
 * When the library changes, the rows that show are read again and put in place of the old ones together ([renew]); every
 * other page stays, and is read again when it comes into view. So nothing a person scrolled past is ever gone, and a row
 * of an old page is known by its place ([isFresh]): the song it has may be on a new page as well.
 */
class PagedList<T>(val pageSize: Int = 100) {
    private class Page<T>(val rows: List<T>, val revision: Long)

    private val pages = HashMap<Int, Page<T>>()

    /** The library revision the newest pages were read at. */
    var revision: Long = -1
        private set

    /** How many rows the list has, when the core said it. */
    var total: Int? = null
        private set

    /** The page the list ends in: one that came back shorter than [pageSize]. */
    var endPage: Int? = null
        private set

    /** The number of rows: all of them once the core said how many there are or the end was read, else as far as was read. */
    val knownCount: Int
        get() {
            endPage?.let { return it * pageSize + (pages[it]?.rows?.size ?: 0) }
            val said = total
            // What was read of an older library is no word against what the core says of this one.
            val read = if (said == null) pages.keys.maxOrNull() ?: -1 else lastRead()
            return maxOf(said ?: 0, (read + 1) * pageSize)
        }

    /** The furthest page that is as the library is now; -1 with none. */
    private fun lastRead(): Int = pages.entries.maxOfOrNull { if (it.value.revision == revision) it.key else -1 } ?: -1

    operator fun get(index: Int): T? = if (index < 0) null else pages[index / pageSize]?.rows?.getOrNull(index % pageSize)

    /** Whether row [index] is as the library is now. */
    fun isFresh(index: Int): Boolean = pages[index / pageSize]?.revision == revision

    /**
     * Pages to load so that rows [first] to [last] are present as the library is now, with one page before them and one
     * ahead. Those on screen come first.
     */
    fun pagesFor(first: Int, last: Int): List<Int> {
        if (last < first) return emptyList()
        val from = (first / pageSize).coerceAtLeast(0)
        val to = last / pageSize
        // Past what the core said too, where a page that should be the last came back full.
        val most = endPage ?: total?.let { maxOf(lastPage(it), lastRead() + 1) } ?: Int.MAX_VALUE
        return ((from..to) + (to + 1) + (from - 1)).filter { it in 0..most && pages[it]?.revision != revision }
    }

    /** Stores a page that was read at [atRevision]. The pages of an older one stay until they are read again. */
    fun put(page: Int, rows: List<T>, atRevision: Long) {
        if (atRevision < revision) return
        if (atRevision > revision) revision = atRevision
        pages[page] = Page(rows, atRevision)
        val end = endPage
        when {
            rows.size < pageSize -> endPage = if (end == null || pages[end]?.revision != revision) page else minOf(end, page)
            // It goes on past where it ended before.
            end != null && page >= end -> endPage = null
        }
    }

    /** Puts [read], the pages on screen, in place of the old ones, with how many rows there are now ([total]) where the core says it. */
    fun renew(read: Map<Int, List<T>>, atRevision: Long, total: Int?) {
        if (atRevision < revision) return
        revision = atRevision
        this.total = total
        // Where it ends is read anew.
        endPage = null
        read.forEach { (page, rows) -> put(page, rows, atRevision) }
        val last = endPage ?: total?.let(::lastPage) ?: return
        pages.keys.removeAll { it > last }
    }

    /** The page a list of [rows] ends in; none of an empty one. */
    private fun lastPage(rows: Int): Int = (rows + pageSize - 1) / pageSize - 1

    /** Every row loaded so far, in order (for small lists). */
    fun loaded(): List<T> = pages.keys.sorted().flatMap { pages[it]?.rows.orEmpty() }
}
