package org.jellyfesh.logic.core

/** Everything a UI can ask the core to do (docs/core-api.md, "Commands"). Fire and forget. */
sealed interface Command {
    // ---- transport
    data object Play : Command
    data object Pause : Command
    data object TogglePlayPause : Command
    data object Stop : Command
    data object Next : Command
    /** Restarts the current track after its first three seconds, else goes back one entry. */
    data object Previous : Command
    data class Seek(val positionMs: Long) : Command
    /** Linear volume, 0 to 1. */
    data class SetVolume(val volume: Float) : Command
    data class SetMuted(val muted: Boolean) : Command

    // ---- queue
    data class PlayTracks(val tracks: List<TrackRef>, val start: Int) : Command
    data class PlayCollection(val collection: CollectionRef, val start: Int, val shuffle: Boolean) : Command
    data class Enqueue(val tracks: List<TrackRef>, val playNext: Boolean) : Command
    data class EnqueueCollection(val collection: CollectionRef, val playNext: Boolean) : Command
    data class RemoveFromQueue(val uid: Long) : Command
    /** Moves an entry to `to` in playback order. */
    data class MoveInQueue(val uid: Long, val to: Int) : Command
    data class JumpTo(val uid: Long) : Command
    data object ClearQueue : Command
    data class SetShuffle(val on: Boolean) : Command
    data class SetRepeat(val mode: RepeatMode) : Command

    // ---- settings and output
    data class SetSettings(val settings: Settings) : Command

    /**
     * The password of the Proxy setting's name, for the proxy it names now; blank forgets it. It goes to the
     * keystore, never into the settings ([ProxySettings.hasPassword]).
     */
    data class SetProxyPassword(val password: String) : Command {
        /** Never the password. */
        override fun toString(): String = "SetProxyPassword"
    }
    data class SetEq(val eq: EqSettings) : Command
    data class SetReplayGain(val mode: ReplayGainMode, val preampDb: Float) : Command
    data class SetCrossfade(val crossfade: CrossfadeSettings) : Command
    /** A device id from the Devices slice; null follows the system default. */
    data class SetOutputDevice(val id: String?) : Command
    /** Sent on the OS's device notifications; the core never polls. */
    data object RefreshDevices : Command

    // ---- library
    data class AddRoot(val path: String) : Command
    data class RemoveRoot(val path: String) : Command
    data object Rescan : Command
    data class CreatePlaylist(val name: String, val tracks: List<TrackRef>) : Command
    data class RenamePlaylist(val id: Long, val name: String) : Command
    data class DeletePlaylist(val id: Long) : Command
    data class AddToPlaylist(val id: Long, val tracks: List<TrackRef>) : Command

    /**
     * Add to Playlist… on a whole album or playlist: the core reads its songs (a source's through
     * its plugin, every page) and appends the playable ones to playlist [id] (ADR-0028). The
     * library's revision shows the change; a failure is this command's error.
     */
    data class AddCollectionToPlaylist(val id: Long, val collection: CollectionRef) : Command
    data class RemoveFromPlaylist(val id: Long, val entries: List<Long>) : Command
    data class MovePlaylistEntry(val id: Long, val entry: Long, val to: Int) : Command
    data class ImportPlaylist(val path: String) : Command
    data class SetFavorite(val track: TrackRef, val favorite: Boolean) : Command

    // ---- online sources
    data class InstallPlugin(val path: String) : Command
    data class UninstallPlugin(val id: String) : Command
    data class SetPluginEnabled(val id: String, val enabled: Boolean) : Command
    data class SetPluginSettings(val id: String, val settingsJson: String) : Command
    /**
     * Allow Unofficial Plugins, its one warning accepted now or before (ADR-0033): the core turns it
     * on, and every unofficial plugin with it. Off is [SetSettings] with it off.
     */
    data object AllowCommunityPlugins : Command
    data class BeginLogin(val plugin: String, val method: AuthMethod) : Command
    /**
     * Connects to a service from [SourcesSnapshot.presets]: sets the server's address (null for a
     * service that takes none), turns its plugin on and starts signing in, as [BeginLogin] does.
     * The steps arrive as Auth events for the service's plugin.
     */
    data class ConnectSource(val preset: String, val address: String?, val method: AuthMethod) : Command
    /** Secrets pass through once and are never stored (ADR-0015). */
    data class SubmitLogin(val plugin: String, val flow: Long, val fields: Map<String, String>) : Command
    data class CancelLogin(val plugin: String, val flow: Long) : Command
    /** Signs out of the source's active account; the next account becomes active. */
    data class Logout(val plugin: String) : Command

    /**
     * Adds an account to a source (ADR-0029 §1): the sign-in steps arrive as for [BeginLogin]
     * ([SubmitLogin] and [CancelLogin] take its flow); when done the new account is active.
     */
    data class AddAccount(val plugin: String, val method: AuthMethod) : Command

    /** Makes another of the source's accounts active; its likes and playlists follow. */
    data class SwitchAccount(val plugin: String, val account: String) : Command

    /** Signs out of one of the source's accounts. */
    data class SignOutAccount(val plugin: String, val account: String) : Command
    data class Search(val query: String, val scope: SearchScope) : Command
    data class Browse(val plugin: String, val node: String?, val page: Int) : Command

    /**
     * The remote session (ADR-0018): what the transport commands cannot say. While a session runs,
     * Play, Pause, TogglePlayPause, Stop, Next, Previous, Seek, SetShuffle and SetRepeat control
     * the service's player instead of the engine (the core routes them).
     */
    data class Remote(val action: RemoteAction) : Command

    /** Reset to Defaults: the plugin's settings back to its schema's defaults. */
    data class ResetPluginSettings(val plugin: String) : Command

    // ---- AI Lyrics (ADR-0019)
    /** Makes synced lyrics for a song (a job in the AiLyrics slice). */
    data class MakeLyrics(val song: SongRef) : Command
    data class CancelLyrics(val job: Long) : Command
    data class DeleteMadeLyrics(val song: SongRef) : Command

    /** The person allowed sending songs' audio to [origin] for [plugin]. */
    data class AllowAudioUpload(val plugin: String, val origin: String) : Command

    /** Stop Allowing. */
    data class RevokeAudioUpload(val plugin: String, val origin: String) : Command

    /**
     * On-Device Models: lyrics are made with this speech model from now on. One that is not here
     * is downloaded first (ask first), and the one in use is used until it is.
     */
    data class ChooseSpeechModel(val id: String) : Command
    data class DownloadSpeechModel(val id: String) : Command

    /** Stops a model download; what came so far is kept to resume. */
    data class CancelSpeechModelDownload(val id: String) : Command
    data class DeleteSpeechModel(val id: String) : Command

    // ---- Jellyfesh Pro and updates (ADR-0021, ADR-0032)
    /** Enter Code: the core reads the code list and keeps the code when it is listed. */
    data class EnterCode(val code: String) : Command

    /** Remove Code: forgets the code and what its checks said. */
    data object RemoveCode : Command

    /** Check Again: the core checks the code now. */
    data object CheckCode : Command

    /** Sign In This Device (ADR-0054): signs this device in with the code kept on it; a refusal is [ProSignIn.error]. */
    data object SignInDevice : Command

    /** Not Now: the offer to sign this device in was seen, and isn't shown by itself again. */
    data object PutOffSignIn : Command

    // ---- Jellyfesh Pro accounts (ADR-0057; docs/accounts.md); a refusal is [ProSnapshot.accountError]
    /**
     * Sign In… was opened: the core finds the Pro server and asks it who makes accounts ([ProSnapshot.signUp]).
     * Nothing about the person is sent.
     */
    data object LookForAccounts : Command

    /** Sign In; [insteadOf] is a device of [ProSnapshot.accountDevices] to sign out first, after [AccountError.Limit]. */
    data class SignInAccount(val name: String, val password: String, val insteadOf: String? = null) : Command {
        /** Never the password. */
        override fun toString(): String = "SignInAccount(name=$name, insteadOf=$insteadOf)"
    }

    /**
     * Make an Account, and sign this device in to it, with the [code] that was typed or the one kept here. After
     * [AccountError.Limit] the account was made all the same: [SignInAccount] with `insteadOf` goes on.
     */
    data class MakeAccount(val name: String, val password: String, val code: String? = null) : Command {
        /** Never the password, nor the code. */
        override fun toString(): String = "MakeAccount(name=$name)"
    }

    /**
     * Sign Out: this device leaves its Jellyfesh Pro account, at once and offline too ([SignOutAccount] is for a
     * source's accounts).
     */
    data object LeaveAccount : Command

    /** Change Password…; the account's other devices stay signed in. */
    data class ChangeAccountPassword(val current: String, val new: String) : Command {
        /** Never the passwords. */
        override fun toString(): String = "ChangeAccountPassword"
    }

    /** Loads [ProSnapshot.accountDevices]. */
    data object LoadAccountDevices : Command

    /** Signs another [device] out of the account (its [AccountDevice.id]), or all others (null). */
    data class SignOutAccountDevices(val device: String? = null) : Command

    /** Delete Account…: the account, its devices and its history, at once. */
    data class DeleteAccount(val password: String) : Command {
        /** Never the password. */
        override fun toString(): String = "DeleteAccount"
    }

    /** [ProSnapshot.accountError] was read, or its sheet closed. */
    data object ForgetAccountError : Command
    data object CheckForUpdates : Command

    // ---- Discover, details and comments (ADR-0022)
    /** A source's Discover page (`library` for the library's); answered by [CoreEvent.Discover]. */
    data class Discover(val source: String) : Command

    /** More about an item; answered by [CoreEvent.Details]. */
    data class Details(val item: ItemRef) : Command

    /** A page of comments ([page] null for the first); answered by [CoreEvent.Comments]. */
    data class Comments(val item: ItemRef, val page: String?) : Command

    // ---- v0.0.8 (ADR-0024 to ADR-0026)
    /**
     * The network as Android reports it, at start and on every change: the core decides Auto
     * quality (High while metered) and whether downloads run.
     */
    data class SetNetworkState(val online: Boolean, val metered: Boolean) : Command

    /** Show More: more of one kind of a source's results for the newest search ([cursor]: the group's `next`). */
    data class SearchMore(val plugin: String, val kind: ItemKind, val cursor: String) : Command

    /** Reloads a source's likes and playlists (null: every source), when Favourites or Playlists opens. */
    data class RefreshSourceLibrary(val plugin: String?) : Command

    /** The next page of a source's list; answered by [CoreEvent.SourceLibraryPage]. */
    data class SourceLibraryMore(val plugin: String, val part: SourceLibraryPart, val cursor: String) : Command

    /** Save as Playlist…: a Jellyfesh playlist of a source playlist's songs; answered by [CoreEvent.PlaylistCreated]. */
    data class SavePlaylistCopy(val plugin: String, val id: String, val name: String) : Command

    /**
     * Downloads a song, or every song of an album or playlist (ADR-0025), with the Download sheet's
     * [choices] (ADR-0041) or, null, with Settings › Downloads.
     */
    data class Download(val target: DownloadTarget, val choices: DownloadChoices? = null) : Command

    // AI Sorting (ADR-0030): the core groups and keeps the results; the app words the groups.
    data class GroupSongs(val collection: CollectionRef, val by: GroupBy) : Command
    data object CancelGrouping : Command
    data class SortPlaylistByGroups(val id: Long) : Command
    data class MakeGroupPlaylists(val names: List<GroupName>) : Command

    /** On-Device Models: songs are sorted with this text model from now on, as [ChooseSpeechModel] does. */
    data class ChooseTextModel(val id: String) : Command
    data class DownloadTextModel(val id: String) : Command
    data class CancelTextModelDownload(val id: String) : Command
    data class DeleteTextModel(val id: String) : Command
    data object ClearSortingResults : Command

    /** Cancel during a CSV import's search: the songs found so far are kept, then the result (v0.0.10). */
    data class CancelPlaylistImport(val request: Long) : Command

    /** For You's shelves: every part ([plugin] null) as the page shows, or one source's again (Try Again). */
    data class RefreshForYou(val plugin: String?) : Command

    /**
     * Start Radio (v0.1.0, ADR-0035): the queue becomes one of the liked songs, and songs like them
     * follow a few at a time. Fails without liked songs ("Like a few songs, then start Radio.").
     */
    data object StartRadio : Command

    /** Stop Radio: the songs Radio queued after the one playing go; the one playing plays on. */
    data object StopRadio : Command

    /**
     * A page's Refresh (v0.1.1, ADR-0044): reloads what [page] shows past what the core keeps for it;
     * the page's usual events answer, then [CoreEvent.Refreshed] with this command's id.
     */
    data class Refresh(val page: RefreshPage) : Command

    /** Stops a Shuffle gathering its source's list ([request]: its PlayCollection command). */
    data class CancelCollectionLoading(val request: Long) : Command

    /**
     * Tries the looks of a modified copy of the Settings slice (Settings › Appearance; ADR-0046): the
     * whole app shows them, nothing is saved; its other fields are ignored. Several tries make one
     * trial, which the Trial slice describes.
     */
    data class TrySettings(val settings: Settings) : Command

    /** Tries an appearance plugin's settings (Customize's page): its look shows, Pro or not; nothing is stored. */
    data class TryPluginSettings(val id: String, val settingsJson: String) : Command

    /** Keep: saves the trial; one with a Pro look while Pro is off waits for Pro (the Pro sheet opens). */
    data object KeepTrial : Command

    /** Undo: the saved looks again. Sent when the page is left without Keep. */
    data object UndoTrial : Command

    /** Stops an unfinished download and forgets it. */
    data class CancelDownload(val id: Long) : Command

    /** Try Again for a failed download. */
    data class RetryDownload(val id: Long) : Command

    /** Remove Download…: deletes a finished download's file (asks first). */
    data class RemoveDownload(val id: Long) : Command

    /** Remove All Downloads… (asks first). */
    data object RemoveAllDownloads : Command
}

/** What [Command.Remote] asks of the remote session. */
sealed interface RemoteAction {
    /** Asks the service for its devices and state now (the Devices sheet opens). */
    data object Refresh : RemoteAction

    /** Moves playback to the device with this id, playing there. */
    data class Transfer(val device: String) : RemoteAction

    /** The playing device's volume, 0–100. */
    data class SetVolume(val percent: Int) : RemoteAction

    /** Stops controlling the service (Stop Controlling); its player carries on as it was. */
    data object End : RemoteAction
}
