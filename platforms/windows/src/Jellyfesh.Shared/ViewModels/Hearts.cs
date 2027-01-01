using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// Whether songs are favourites, for lists that do not say (Songs, an album, an artist, search, a source's pages). All that are
/// asked about in one turn of the window's thread, a page of a long list or the rows a scroll brings into view, are one question
/// to the core. Quiet when the core cannot say: the rows then show no heart rather than a guess.
/// </summary>
public sealed class Hearts(ShellServices s)
{
    private readonly List<(TrackItem Song, TrackRef Track)> _asked = [];

    /// <summary>Asks about a song whose heart is not known yet, once; the heart shows with the answer.</summary>
    public void Ask(TrackItem song)
    {
        ArgumentNullException.ThrowIfNull(song);
        if (!song.AsksHeart(out var track))
        {
            return;
        }

        _asked.Add((song, track));
        if (_asked.Count == 1)
        {
            s.Ui.Post(() => _ = AnswerAsync());
        }
    }

    public void Ask(IEnumerable<TrackItem> songs)
    {
        ArgumentNullException.ThrowIfNull(songs);
        foreach (var song in songs)
        {
            Ask(song);
        }
    }

    private async Task AnswerAsync()
    {
        var asked = _asked.ToArray();
        _asked.Clear();
        IReadOnlyList<bool> known = [];
        try
        {
            TrackRef[] tracks = [.. asked.Select(a => a.Track)];
            known = await Task.Factory.StartNew(() => s.Core.FavoritesAmong(tracks), CancellationToken.None, TaskCreationOptions.DenyChildAttach, s.Background);
        }
        catch (Exception e)
        {
            // Fire and forget from the view: an exception must not end the app. They may be asked about again.
            System.Diagnostics.Debug.WriteLine($"the hearts of {asked.Length} songs: {e.Message}");
        }

        for (var i = 0; i < asked.Length; i++)
        {
            asked[i].Song.TakeHeart(asked[i].Track, i < known.Count ? known[i] : null);
        }
    }
}
