package org.jellyfesh.logic.core

// v0.2.0's part of the core's mirror: how much the app moves (ADR-0056), the proxy (docs/proxy.md) and which part
// of the library changed.

/** How much the app moves (Settings › Appearance › Animations; ADR-0056). */
enum class Animations {
    /** Springs, and lists that come in one after another. */
    Lively,

    /** Short, soft movements. */
    Calm,

    /** Every change shows at once. */
    Off,
}

/** Where the proxy comes from: the system, address by address; none at all; or [ProxySettings.address]. */
enum class ProxyMode { System, None, Custom }

/**
 * Which proxy Jellyfesh goes through (Settings › Sources › Proxy), for everything it fetches; the local network
 * is always reached directly.
 */
data class ProxySettings(
    val mode: ProxyMode = ProxyMode.System,
    /** With [ProxyMode.Custom]: `http://…`, `https://…` or `socks5://…`. */
    val address: String = "",
    /** The name the proxy wants; blank when it wants none. */
    val name: String = "",
    /** The keystore has a password for this name and address ([Command.SetProxyPassword]): the core's to say. */
    val hasPassword: Boolean = false,
)

/**
 * When each part of the library last changed, as the library revision that change made: what a list reads again
 * after a [CoreEvent.LibraryChanged], and what it need not.
 */
data class LibraryRevisions(
    val all: Long,
    /** Songs, albums, artists, covers and the folders. */
    val songs: Long,
    val playlists: Long,
    val favorites: Long,
    /** Play and skip counts. */
    val plays: Long,
)
