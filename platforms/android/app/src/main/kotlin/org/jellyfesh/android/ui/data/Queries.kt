package org.jellyfesh.android.ui.data

import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import org.jellyfesh.android.AppGraph
import org.jellyfesh.android.QueryResult
import org.jellyfesh.android.ui.nav.LocalPageKey
import org.jellyfesh.logic.core.CoreClient
import org.jellyfesh.logic.library.PagedList

val LocalGraph = staticCompositionLocalOf<AppGraph> { error("AppGraph is missing") }

/**
 * A core query run off the main thread whenever [keys] change: pass the library revision among
 * them for lists that must follow catalogue, playlist and favourite changes (the core sends
 * LibraryChanged and the lists query again, core-api.md). Loading only until the first answer:
 * a later run keeps the previous answer on screen until the new one arrives.
 */
@Composable
fun <T> rememberQuery(vararg keys: Any?, block: (CoreClient) -> T): State<QueryResult<T>> {
    val graph = LocalGraph.current
    return produceState<QueryResult<T>>(QueryResult.Loading, *keys, graph.client) {
        value = graph.query(block)
    }
}

/**
 * What the pages have read, kept while others are shown: Back has the page's rows in its first frame, where they were
 * scrolled to, and for the cover that flies back to its card; then the page reads them again as ever. Of the pages shown
 * last only, and none when the system is short of memory.
 */
class PageReads {
    private val pages = object : LinkedHashMap<String, HashMap<String, Any>>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, HashMap<String, Any>>?): Boolean = size > PAGES
    }

    fun of(page: String): HashMap<String, Any> = pages.getOrPut(page) { HashMap() }

    fun trim() = pages.clear()

    private companion object {
        const val PAGES = 16
    }
}

/** [rememberQuery] for what a page is made of ([name] tells its queries apart): the answer is there when the page comes back. */
@Composable
fun <T> rememberPageQuery(name: String, vararg keys: Any?, block: (CoreClient) -> T): State<QueryResult<T>> {
    val graph = LocalGraph.current
    val page = LocalPageKey.current ?: return rememberQuery(*keys, block = block)
    val kept = remember(page) { graph.reads.of(page) }

    @Suppress("UNCHECKED_CAST")
    return produceState(kept[name] as QueryResult<T>? ?: QueryResult.Loading, *keys, graph.client) {
        val answer = graph.query(block)
        if (answer is QueryResult.Ok) kept[name] = answer
        value = answer
    }
}

/**
 * A long list read from the core page by page as rows come into view (ADR-0001: paging, not pushing). It is as long as the
 * core says from the start, where that is asked ([total]), so a fling goes on over what is still to be read, and a row that
 * is not there yet keeps its place. A page that arrives composes its own rows and no others.
 *
 * After a change of the library ([request] at a newer revision) the rows on screen are read again and come in place of the
 * old ones together; the rest is read again when it comes into view ([PagedList]).
 */
@Stable
class PagedSource<T>(
    private val graph: AppGraph,
    private var scope: CoroutineScope,
    pageSize: Int,
    private var total: ((CoreClient) -> Int)?,
    private var fetch: (CoreClient, offset: Int, limit: Int) -> List<T>,
) {
    /** The page is shown again: it reads on with [scope], and what was on its way when it was left is asked for again. */
    internal fun shownAgain(scope: CoroutineScope, total: ((CoreClient) -> Int)?, fetch: (CoreClient, offset: Int, limit: Int) -> List<T>) {
        if (scope === this.scope) return
        this.scope = scope
        this.total = total
        this.fetch = fetch
        loading.clear()
        renewing = null
    }

    private val list = PagedList<T>(pageSize)
    private val loading = HashSet<Int>()
    private var renewing: Job? = null
    private var revision = -1L

    /** Counts what came for each page: a row follows its own page's. */
    private val arrivals = HashMap<Int, MutableIntState>()
    private fun arrival(index: Int): MutableIntState = arrivals.getOrPut(index / list.pageSize) { mutableIntStateOf(0) }

    /** How many rows there are, as far as it is known. */
    var count by mutableIntStateOf(0)
        private set

    /** The first page failed, or the feature is not available yet. */
    var failure by mutableStateOf<QueryResult<Nothing>?>(null)
        private set

    /** The library revision the rows on screen were read at (-1 before the first page). */
    var rowsRevision by mutableLongStateOf(-1L)
        private set

    /** True until the first page answers. */
    val isLoading: Boolean get() = rowsRevision < 0 && failure == null

    /** True when there are no more rows than [count]. */
    val complete: Boolean get() = count == list.knownCount && (list.endPage != null || list.total != null)

    /** Row [index], or null while its page is read. */
    operator fun get(index: Int): T? {
        arrival(index).intValue
        return list[index]
    }

    /** What tells row [index] from the others: its own [id], or its place while it is not read, or not read again. */
    fun key(index: Int, id: (T) -> Any): Any {
        val row = get(index)
        return if (row != null && list.isFresh(index)) id(row) else -1L - index
    }

    /** Loads the pages rows [first] to [last] need, as the library is at [atRevision]. */
    fun request(first: Int, last: Int, atRevision: Long) {
        if (atRevision != revision) {
            revision = atRevision
            loading.clear()
            renewing?.cancel()
            renew(first, maxOf(first, last), atRevision)
            return
        }
        if (renewing?.isActive == true) return
        for (page in list.pagesFor(first, maxOf(first, last))) {
            if (!loading.add(page)) continue
            scope.launch {
                val result = graph.query { fetch(it, page * list.pageSize, list.pageSize) }
                loading.remove(page)
                if (result is QueryResult.Ok) {
                    list.put(page, result.value, atRevision)
                    arrived(listOf(page))
                }
            }
        }
    }

    /** The rows on screen, and how many there are, in one question. */
    private fun renew(first: Int, last: Int, atRevision: Long) {
        val size = list.pageSize
        val pages = (first / size).coerceAtLeast(0)..last / size
        renewing = scope.launch {
            val answer = graph.query { core ->
                val many = total?.invoke(core)
                many to pages.associateWith { fetch(core, it * size, size) }
            }
            renewing = null
            when (answer) {
                is QueryResult.Ok -> {
                    val (many, read) = answer.value
                    list.renew(read, atRevision, many)
                    failure = null
                    // The others are of an older library now, and known by their place.
                    arrived(arrivals.keys.toList())
                    // The list may be shorter than it was: what is on screen now is another part of it.
                    request(first, last, atRevision)
                }
                is QueryResult.NotAvailable -> failure = answer
                is QueryResult.Failed -> failure = answer
                QueryResult.Loading -> Unit
            }
        }
    }

    private fun arrived(pages: List<Int>) {
        count = list.knownCount
        rowsRevision = list.revision
        pages.forEach { arrivals[it]?.let { state -> state.intValue++ } }
    }
}

/** A page's rows in a lazy list. [waiting] stands for one that is not read yet, as high as it will be. */
fun <T> LazyListScope.pagedItems(source: PagedSource<T>, id: (T) -> Any, kind: String, waiting: @Composable () -> Unit, row: @Composable LazyItemScope.(index: Int, row: T) -> Unit) =
    items(source.count, key = { source.key(it, id) }, contentType = { if (source[it] == null) null else kind }) { index ->
        val item = source[index]
        if (item == null) waiting() else row(index, item)
    }

/** [pagedItems] in a grid. */
fun <T> LazyGridScope.pagedItems(source: PagedSource<T>, id: (T) -> Any, kind: String, waiting: @Composable () -> Unit, cell: @Composable LazyGridItemScope.(index: Int, item: T) -> Unit) =
    items(source.count, key = { source.key(it, id) }, contentType = { if (source[it] == null) null else kind }) { index ->
        val item = source[index]
        if (item == null) waiting() else cell(index, item)
    }

/**
 * A [PagedSource] that follows a lazy list's visible rows and the library [revision]. The list
 * shows [rowOffset] items (headers) before the first row; [total] asks how many rows there are.
 */
@Composable
fun <T> rememberPagedSource(
    listState: LazyListState,
    revision: Long,
    vararg keys: Any?,
    pageSize: Int = 100,
    rowOffset: Int = 0,
    total: ((CoreClient) -> Int)? = null,
    fetch: (CoreClient, Int, Int) -> List<T>,
): PagedSource<T> {
    val source = rememberSource(pageSize, keys, total, fetch)
    LaunchedEffect(source, revision) {
        snapshotFlow {
            val shown = listState.layoutInfo.visibleItemsInfo
            range((shown.firstOrNull()?.index ?: 0) - rowOffset, (shown.lastOrNull()?.index ?: 0) - rowOffset)
        }.distinctUntilChanged().collect { source.request((it shr 32).toInt(), it.toInt(), revision) }
    }
    return source
}

/** Rows [first] to [last] in one number: this is worked out for every frame of a scroll. */
private fun range(first: Int, last: Int): Long = (first.coerceAtLeast(0).toLong() shl 32) or last.coerceAtLeast(0).toLong()

/** The page's long list for [keys], with what was read of it when the page was shown before. */
@Composable
private fun <T> rememberSource(pageSize: Int, keys: Array<out Any?>, total: ((CoreClient) -> Int)?, fetch: (CoreClient, Int, Int) -> List<T>): PagedSource<T> {
    val graph = LocalGraph.current
    val scope = rememberCoroutineScope()
    val page = LocalPageKey.current
    return remember(*keys, graph.client) {
        val which = ListOf(keys.toList() + graph.client)
        val kept = page?.let { graph.reads.of(it) }

        @Suppress("UNCHECKED_CAST")
        val before = (kept?.get(LIST) as Pair<ListOf, PagedSource<T>>?)?.takeIf { it.first == which }?.second
        before?.also { it.shownAgain(scope, total, fetch) } ?: PagedSource(graph, scope, pageSize, total, fetch).also { kept?.put(LIST, which to it) }
    }
}

/** What a long list is of: another sorting is another list. */
private data class ListOf(val keys: List<Any?>)

private const val LIST = "list"

/** [rememberPagedSource] for a lazy grid. */
@Composable
fun <T> rememberPagedGridSource(
    gridState: LazyGridState,
    revision: Long,
    vararg keys: Any?,
    pageSize: Int = 100,
    rowOffset: Int = 0,
    total: ((CoreClient) -> Int)? = null,
    fetch: (CoreClient, Int, Int) -> List<T>,
): PagedSource<T> {
    val source = rememberSource(pageSize, keys, total, fetch)
    LaunchedEffect(source, revision) {
        snapshotFlow {
            val shown = gridState.layoutInfo.visibleItemsInfo
            range((shown.firstOrNull()?.index ?: 0) - rowOffset, (shown.lastOrNull()?.index ?: 0) - rowOffset)
        }.distinctUntilChanged().collect { source.request((it shr 32).toInt(), it.toInt(), revision) }
    }
    return source
}

/** The value of an answered query, else null. */
val <T> State<QueryResult<T>>.ok: T?
    get() = (value as? QueryResult.Ok<T>)?.value
