# ADR-0027: Source songs keep their album, artist and link; search asks ready sources; one Keychain item on macOS

* Status: **Accepted**
* Date: 2026-11-27
* Amends: ADR-0015 §2 (one keystore entry per secret, on macOS), ADR-0018
  (links on rows), ADR-0024 §4 (the sources a search asks)
* Amended by: ADR-0028 (§2: queue entries carry links too; §3: the rule is
  `PluginSummary::searchable`), ADR-0029 §1 (the one Keychain item keys each
  account's secrets apart), amendment 1 below (v0.1.1: secrets longer than
  one Credential Manager entry on Windows)

## Context

After v0.0.8 the owner sent screenshots of the macOS app (2026-11-27):
* a keychain prompt, "Jellyfesh wants to access key "Jellyfesh" in your
  keychain";
* the player bar's lines overlapping its controls;
* Favourites with nothing from the source;
* Home rows needing a play button and a right-click menu ("play next,
  download, view artist");
* search not reaching the source.

**What we found:**
* **The keychain.**
  * The direct download is ad-hoc signed until there is a Developer ID.
    The login keychain ties each item to the exact build that saved it.
    For code without a team ID, macOS ties the item to that build's code
    hash.
  * So after every update macOS asks for the login password once per item
    before the new build may read it.
  * Plugin secrets are one item each (`jellyfesh/<plugin>/<name>`). The
    official NetEase plugin alone keeps three: App ID, private key and
    tokens.
  * The core read the keychain on every request, so answering Allow
    (rather than Always Allow) brought the prompt back on the next request.
  * The data protection keychain needs a provisioning profile, which an
    ad-hoc signed app cannot have.
* **Rows.**
  * `TrackRow` (history, favourites, playlists) has a source song's plugin
    and ID, but not its album, artist or link. The queue's `SourceTrack`
    keeps only the plugin, ID, title, artist name, album name, length,
    artwork and ISRC.
  * So Go to Album, Go to Artist and Open in {Service} appeared for source
    songs only in search and browse.
* **Search.**
  * Every switched-on plugin with `search` was asked, signed in or not.
  * An unset Jellyfin answered "invalid input: Enter your server's
    address…", and the app showed it as is. `plugin_error_text` puts
    "invalid input:" before text that plugins write for people.
* **NetEase search.**
  * The official NetEase plugin had no search: its note said the path was
    not in the official client.
  * That client's README documents `ncm-cli search song --keyword`.
    Independent public clients of the open platform all call
    `GET /openapi/music/basic/search/song/get/v3` with `keyword`, `limit`
    and `offset`, and `search/album/get/v2`, `search/artists/get/v2` and
    `search/playlist/get/v2`.
  * NetEase's documentation cannot be reached from our build environment,
    so these follow those clients and are not tested against the live
    service.
* **NetEase likes.** The plugin answered an empty page when it could not
  find the liked songs' playlist in NetEase's answer. Favourites showed
  nothing and no reason.

## Decision

1. **One Keychain item on macOS.**
   * The core keeps every secret in one item: service "Jellyfesh", account
     `jellyfesh/secrets`, a JSON map.
   * It reads the item once per run, at the keystore check, and keeps it in
     memory. On macOS the check waits up to ten minutes, because it may be
     waiting for the person to answer the prompt.
   * Each write reads the item again and merges into it, so two processes
     don't drop each other's keys.
   * **Older items.** Items saved by v0.0.8 and earlier move into the item
     the first time each is read, and are then deleted. A deleted secret is
     remembered as removed, so a leftover old item never brings it back.
   * **Denied access.** If the person denies access, that run keeps
     sign-ins in memory (the existing session-only state) and never
     overwrites the stored item.
   * **Windows and Linux** keep one entry per secret. Credential Manager
     limits a credential to 2,560 bytes, and neither system asks per app.
   * **The result:** after an update, at most one prompt, which Always Allow
     ends until the next update. A Developer ID signature removes the
     prompts entirely; the release workflow uses one when its secrets are
     set.
2. **Source songs keep their album, artist and link.**
   * `SourceTrack` gains `artist_id` and `album_id`. Both are optional, so
     queues, histories and playlists stored before still read.
   * They are filled whenever a source item is played, queued or added to a
     playlist.
   * `TrackRow` gains `artist_id`, `album_id` and `link`. The core fills
     `link` from the plugin's link templates, as it does for `SourceItem`.
   * The apps' song menus use them wherever a row shows.
3. **Search asks ready sources only.** A source is asked when it is
   switched on, allowed (official, or community when allowed), has
   `search`, and is signed in when it needs a sign-in. This is the rule
   `SourceLibrary` already uses.
4. **Plain error text.** `plugin_error_text` shows a plugin's
   `invalid-input` text without the prefix, as it already does for
   `service`.
5. **NetEase search and likes.**
   * The official NetEase plugin gains `search` (songs, albums, artists,
     playlists) on the paths above.
   * A liked-songs answer it cannot read becomes an error instead of an
     empty list.

## Consequences

* FFI contract change: new `SourceTrack` and `TrackRow` fields in Swift,
  Kotlin and C#, with contract and golden tests.
* macOS: the first update to this version asks once more for each item saved
  before (the move). After that, at most once per update.

## Tests

* **Secrets.**
  * One keychain read serves every secret in a run.
  * Old items move in once and are deleted.
  * A denied read is not retried in that run, and nothing is overwritten.
  * A deleted secret stays deleted when an old item is left behind.
  * Two stores writing different keys keep both.
  * A corrupt item counts as empty.
* **Rows.**
  * A source song played from search keeps its artist, album and link in
    history, favourites and playlists.
  * Rows stored before still read.
* **Search.** A plugin that needs a sign-in and has none is not asked.
* **Error text:** golden strings.
* **NetEase.**
  * Search requests and answers against the mock server.
  * An unreadable liked-songs answer is an error.

## Amendment 1 (v0.1.1, 2026-12-16): secrets longer than one Credential Manager entry

### Context

After v0.1.0 the owner reported that neither NetEase plugin finishes signing
in on Windows. One cause is in the core:

* On Windows the core keeps each secret as one Credential Manager entry
  through `keyring` 4.2. `windows-native-keyring-store` 1.1.0 encodes the
  password as UTF-16 and refuses a blob over `CRED_MAX_CREDENTIAL_BLOB_SIZE`,
  2,560 bytes, with `TooLong` (`src/utils.rs`, `validate_password`): at most
  1,280 UTF-16 code units, about 1,280 characters. The error reads "Value of
  'password encoded as UTF-16' is longer than the platform limit of 2560
  chars".
* The official NetEase plugin stores the person's RSA private key at the
  form (a 2048-bit key in PEM is about 1,700 characters; as base64 without
  its lines, about 1,620) and its tokens at status 803. The key fails at
  once on Windows; the tokens fail whenever NetEase's answer is long. macOS
  (one item, §1) and Linux (the Secret Service) have no such limit.
* The host lets a plugin keep up to 64 KiB in one secret, so any plugin with
  a long secret was at risk on Windows.
* The packaged app and the `jf` CLI can use different data folders, but they
  share the person's Credential Manager.

### Decision

On Windows the core keeps a secret that does not fit one entry in several
(`core/jf-core/src/secrets/split.rs`):

* **A value that fits stays one entry**, exactly as before, so earlier
  versions, the `jf` CLI of v0.1.0 included, read it.
* **A longer one** takes a head entry under its own key and parts under
  `<key>~a1`, `<key>~a2`, … (or `~b1`, …). The head starts with a marker
  (`NUL`, `jellyfesh-parts:1`), the slot, the number of parts, the length in
  UTF-8 bytes and the first 32 hex digits of the value's BLAKE3 hash, then
  the value's first characters. Each entry holds at most 1,280 UTF-16 code
  units, and a character is never cut in half. Plugin secret names cannot
  hold `~` and the host's own names only start with one, so no key looks
  like another's part. Part names come from the key, never from an entry.
* **Updates are atomic enough.** A write puts its parts in the slot the head
  does not name, then replaces the head (one entry, replaced whole), then
  deletes the old slot's parts, last first. A write that fails or stops
  halfway leaves the old value whole; the parts it left are always a run
  from 1, which the next write to that slot, or a delete, removes.
* **Reads** check the length and the hash. A value read while another process
  replaced it is read again once; one still broken counts as none (logged,
  never the value), so the plugin asks to sign in again and the new value
  replaces it. A part the keystore refuses to read is an error, like a
  refused head.
* **Deletes** remove the head, its parts and whatever either slot still
  holds, so signing out leaves no part behind.
* **Entries from before** (one per secret) read as they are. An entry that
  cannot be read at all (another program's, in another form) is replaced by
  the next write, as one entry per secret always was.
* **The `jf` CLI** uses the same store and format. Within one process every
  call holds one lock; between the app and the CLI the head is the commit,
  and the hash catches a read that met another process's write.
* A value too long even in parts (over about 83,000 characters; the host
  stops at 64 KiB) is refused in words.
* Linux keeps one Secret Service entry per secret; macOS keeps §1's one
  Keychain item.

**Not chosen: an encrypted file** with its key in the keystore, as cookie
jars are kept (ADR-0015 §2). The packaged app and the `jf` CLI can have
different data folders, so they would stop sharing sign-ins, and a secret
would then live in two places, each of which can be lost on its own.

**macOS, the one Keychain item (§1).** It holds every secret as one JSON
map. Keychain Services document no size limit for an item's data. What is
known from others' tests (Square's Valet, issue 246, iOS 12–14): the
security daemon's decoder refuses a payload over 16 MB (error -50), writes
of a few MB can fail under memory pressure, and Apple's engineers call about
4 KB a reasonable size. A NetEase sign-in (App ID, a 2048-bit key, tokens)
is about 2–4 KB; ten such accounts and every other source together stay far
below a megabyte. The item stays as it is; a person with many large secrets
would first see slower prompts, not a refusal.

### Consequences

* Signing in with a 2048-bit private key, and keeping long tokens, works on
  Windows.
* A split value reads as its head in Jellyfesh v0.1.0 and earlier (such a
  value could not be stored there at all).
* Each long secret takes two or more Credential Manager entries, all filed
  under "Jellyfesh".

### Tests

On Linux, against an in-memory Credential Manager that refuses a password
whose UTF-16 encoding is over 2,560 bytes (`split.rs`):

* one entry refuses a private key's length; a value that fits stays one
  entry and reads as before; entries from before read as they are;
* a private key and the host's largest secret (64 KiB) are kept in parts and
  read back; characters (emoji, CJK) are never cut in half;
* writes take turns in two slots and remove the old parts; a short value
  goes back to one entry; a delete removes every part and what an
  interrupted write left;
* a failed part or head write leaves the old value whole; parts a crash left
  behind are replaced and swept;
* a value another process replaced while it was read is read again; a
  damaged value counts as none and storing again replaces it; a part the
  keystore will not read is an error;
* the app and the CLI share the entries; a value that starts like a head
  reads back as it was; one too long even in parts is refused in words; the
  keystore check and long secrets pass through `Selection`.

On Windows (the CI runner's own Credential Manager, `secrets.rs`): one entry
refuses a 3,000-character value, and the core's store keeps it in parts,
reads it back, goes back to one entry for a short value and deletes every
part.
