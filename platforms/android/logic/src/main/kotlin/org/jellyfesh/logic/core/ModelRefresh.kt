package org.jellyfesh.logic.core

// v0.1.1's Refresh and whole lists (ADR-0044; docs/core-api.md, "Refresh" and "Whole lists"):
// mirrors of the core's types. The core reloads and gathers; the app shows what it says.

/** A page whose Refresh ([Command.Refresh]) reloads what it shows. */
sealed interface RefreshPage {
    /** Home; with [forYou] (phones, where Home shows For You) For You too. */
    data class Home(val forYou: Boolean) : RefreshPage
    /** For You: every shelf and Because You Played, however new. */
    data object ForYou : RefreshPage
    data object Songs : RefreshPage
    /** The library's albums, then the sources' liked albums. */
    data object Albums : RefreshPage
    /** The library's artists, then the sources' followed artists. */
    data object Artists : RefreshPage
    /** Jellyfesh's playlists, then the sources' playlists. */
    data object Playlists : RefreshPage
    /** The hearts, then the sources' likes. */
    data object Favourites : RefreshPage
    data class Playlist(val id: Long) : RefreshPage
    data class Album(val id: Long) : RefreshPage
    data class Artist(val id: Long) : RefreshPage
    /** Search results: every source asked afresh. */
    data class Search(val query: String, val scope: SearchScope) : RefreshPage
    /** A source's Discover page (`library` for the library's), fetched afresh. */
    data class Discover(val source: String) : RefreshPage
    /** A source's page: its top level ([node] null) or an item it listed; its first page afresh. */
    data class Source(val plugin: String, val node: String?, val kind: ItemKind?) : RefreshPage
}

/**
 * How a Shuffle of a source's list gathering every page goes: sent while more pages are to come,
 * and once more when the list is in or gathering stopped ([done]).
 */
data class CollectionLoadingUpdate(
    /** The `PlayCollection` command. */
    val request: Long,
    /** Songs gathered so far. */
    val loaded: Int,
    /** How many items the list has, when the source says. */
    val total: Int?,
    /** The most songs a Shuffle gathers (5,000). */
    val limit: Int,
    val done: Boolean,
    /** The list has more than [limit] songs: its first [limit] are shuffled. */
    val capped: Boolean,
)
