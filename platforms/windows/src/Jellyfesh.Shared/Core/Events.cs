namespace Jellyfesh.Core;

/// <summary>What the core tells the shell (jf-core <c>Event</c>). Slices arrive whole.</summary>
public abstract record CoreEvent
{
    private CoreEvent() { }

    public sealed record Playback(PlaybackState State) : CoreEvent;

    public sealed record Queue(QueueState State) : CoreEvent;

    public sealed record NowPlaying(NowPlayingInfo? Info) : CoreEvent;

    public sealed record Lyrics(LyricsState State) : CoreEvent;

    public sealed record Theme(ThemeState State) : CoreEvent;

    public sealed record Scan(ScanStatus Status) : CoreEvent;

    /// <summary>The catalogue, a playlist, a favourite or a play count changed: query lists again.</summary>
    public sealed record LibraryChanged(ulong Revision) : CoreEvent;

    /// <summary>CreatePlaylist or ImportPlaylist (the command with id <paramref name="Request"/>) made playlist <paramref name="Id"/>.</summary>
    public sealed record PlaylistCreated(ulong Request, long Id) : CoreEvent;

    public sealed record Settings(AppSettings Value) : CoreEvent;

    public sealed record Devices(DevicesState State) : CoreEvent;

    public sealed record Sources(SourcesState State) : CoreEvent;

    /// <summary>The remote session changed (ADR-0018).</summary>
    public sealed record Remote(RemoteState State) : CoreEvent;

    public sealed record Auth(AuthUpdate Update) : CoreEvent;

    public sealed record SearchResults(SearchUpdate Update) : CoreEvent;

    public sealed record BrowsePage(BrowseUpdate Update) : CoreEvent;

    /// <summary>A source is buffering the current track (rate-0 anchors meanwhile).</summary>
    public sealed record Buffering(ulong Uid, bool IsBuffering) : CoreEvent;

    public sealed record CommandFailed(ulong Id, string Message) : CoreEvent;

    /// <summary>A problem not tied to a command.</summary>
    public sealed record Error(string Message) : CoreEvent;

    public sealed record AiLyrics(AiLyricsState State) : CoreEvent;

    public sealed record Look(LookState State) : CoreEvent;

    public sealed record Pro(ProState State) : CoreEvent;

    /// <summary>The Update slice changed (the core's <c>Update</c>; Update is a member of Auth and others here).</summary>
    public sealed record UpdateStatus(UpdateState State) : CoreEvent;

    /// <summary>A Discover page, for the <see cref="CoreCommand.Discover"/> with its request id.</summary>
    public sealed record Discover(DiscoverPage Page) : CoreEvent;

    /// <summary>An item's details, for the <see cref="CoreCommand.Details"/> with its request id.</summary>
    public sealed record Details(DetailsPage Page) : CoreEvent;

    /// <summary>A page of comments, for the <see cref="CoreCommand.Comments"/> with its request id.</summary>
    public sealed record Comments(CommentsPage Page) : CoreEvent;

    /// <summary>A source picture asked for with <see cref="ICoreClient.SourceArtwork"/> is cached, or cannot be had.</summary>
    public sealed record Artwork(ArtworkReady Ready) : CoreEvent;

    /// <summary>More of one kind of a source's search results (<see cref="CoreCommand.SearchMore"/>).</summary>
    public sealed record SearchPage(SearchMorePage Page) : CoreEvent;

    /// <summary>The SourceLibrary slice changed.</summary>
    public sealed record SourceLibrary(SourceLibraryState State) : CoreEvent;

    /// <summary>More of a source's list (<see cref="CoreCommand.SourceLibraryMore"/>).</summary>
    public sealed record SourceLibraryPage(SourceLibraryMorePage Page) : CoreEvent;

    /// <summary>How a CSV import goes (ADR-0031): progress, then the result.</summary>
    public sealed record PlaylistImport(PlaylistImportUpdate Update) : CoreEvent;

    /// <summary>The For You shelves changed (ADR-0031).</summary>
    public sealed record ForYou(ForYouSnapshot Snapshot) : CoreEvent;

    /// <summary>The AiSorting slice changed (ADR-0030).</summary>
    public sealed record AiSorting(AiSortingState State) : CoreEvent;

    /// <summary>The Radio slice changed (v0.1.0, ADR-0035).</summary>
    public sealed record Radio(RadioState State) : CoreEvent;

    /// <summary>The Downloads slice changed.</summary>
    public sealed record Downloads(DownloadsState State) : CoreEvent;

    /// <summary>A page's Refresh ended (<paramref name="Request"/>: its command); <paramref name="Message"/> says why a
    /// part of the page could not be reloaded (v0.1.1, ADR-0044).</summary>
    public sealed record Refreshed(ulong Request, string? Message) : CoreEvent;

    /// <summary>How a Shuffle gathering a source's whole list goes (v0.1.1, ADR-0044).</summary>
    public sealed record CollectionLoading(CollectionLoadingUpdate Update) : CoreEvent;

    /// <summary>The Trial slice changed: looks being tried (ADR-0046).</summary>
    public sealed record Trial(TrialState State) : CoreEvent;
}
