package org.jellyfesh.logic.library

/**
 * Android library access, option C of the Step 0 index (decided for v0.0.3 here, still open in
 * the index): MediaStore gives an instant list of the folders that hold music, which become the
 * core's library roots (the core then reads every file's tags itself), and the person can add
 * folders the system does not index with the Storage Access Framework, or use only those when
 * they decline the media permission.
 *
 * Both paths end as filesystem paths for `AddRoot`: on Android 11+ the core reads shared storage
 * through the media permission's FUSE access. These helpers are the pure parts.
 */
object LibraryRoots {
    /**
     * The folders to scan for the audio files MediaStore listed: each file's folder, folded into
     * the shortest set of folders that covers them (a folder inside another root is dropped), and
     * never a storage volume's top level (the core would walk Android/ and every app's files).
     *
     * @param volumes storage volume roots such as `/storage/emulated/0`.
     */
    fun fromMediaFiles(paths: Iterable<String>, volumes: List<String>): List<String> {
        val roots = volumes.map { it.trimEnd('/') }.toSet()
        val folders = sortedSetOf<String>()
        for (path in paths) {
            val folder = path.substringBeforeLast('/', missingDelimiterValue = "")
            if (folder.isEmpty() || folder in roots) continue
            folders += topFolderUnderVolume(folder, volumes) ?: folder
        }
        return minimalCover(folders)
    }

    /**
     * The first folder below a volume root, so that `/storage/emulated/0/Music/A/B` becomes
     * `/storage/emulated/0/Music`; null when [folder] is not on a known volume.
     */
    fun topFolderUnderVolume(folder: String, volumes: List<String>): String? {
        val volume = volumes.map { it.trimEnd('/') }.filter { folder == it || folder.startsWith("$it/") }.maxByOrNull { it.length }
            ?: return null
        if (folder == volume) return null
        val rest = folder.removePrefix("$volume/")
        return "$volume/${rest.substringBefore('/')}"
    }

    /** Drops every folder that lies inside another one of the set. */
    fun minimalCover(folders: Collection<String>): List<String> {
        val out = ArrayList<String>()
        for (folder in folders.map { it.trimEnd('/') }.distinct().sorted()) {
            if (out.none { folder == it || folder.startsWith("$it/") }) out += folder
        }
        return out
    }

    /** Roots to add: the wanted ones the core does not have yet. */
    fun missing(wanted: List<String>, existing: List<String>): List<String> {
        val have = existing.map { it.trimEnd('/') }
        return wanted.filter { w -> have.none { w == it || w.startsWith("$it/") } }
    }

    /**
     * The filesystem path of a Storage Access Framework tree on external storage, from its tree
     * document id (`primary:Music/Rock` or `1A2B-3C4D:Albums`); null for other providers (a cloud
     * drive), whose files the core cannot read by path in this release.
     */
    fun pathOfTreeDocument(documentId: String, primaryRoot: String = "/storage/emulated/0"): String? {
        val colon = documentId.indexOf(':')
        if (colon <= 0) return null
        val volume = documentId.substring(0, colon)
        val relative = documentId.substring(colon + 1).trim('/')
        val root = when {
            volume.equals("primary", ignoreCase = true) -> primaryRoot.trimEnd('/')
            VOLUME_ID.matches(volume) -> "/storage/$volume"
            else -> return null
        }
        return if (relative.isEmpty()) root else "$root/$relative"
    }

    /** A removable volume's id, as in `/storage/1A2B-3C4D`. */
    private val VOLUME_ID = Regex("[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}")
}
