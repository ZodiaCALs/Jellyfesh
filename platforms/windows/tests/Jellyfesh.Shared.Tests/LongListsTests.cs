using System.Collections.ObjectModel;
using Jellyfesh.Collections;
using Jellyfesh.Core;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>Long lists while the library changes (docs/core-api.md, "Long lists"): read again only for what they show, and in place.</summary>
public class LongListsTests
{
    private static Track Song(long id, string? title = null) =>
        new(id, $"/{id}.flac", title ?? $"Song {id}", "Band", null, null, null, null, null, null, null, 1_000, "flac", null);

    private static TrackRow Row(long id) => new(new TrackRef.Library(id), $"Song {id}", "Band", null, 1_000, null, null, Favorite: true, Missing: false);

    private static LibraryRevisions Changed(ulong all, ulong songs = 1, ulong playlists = 1, ulong favorites = 1, ulong plays = 1) =>
        new(all, songs, playlists, favorites, plays);

    private static TrackItem[] Shown(ObservableCollection<TrackItem> rows, params long[] ids)
    {
        rows.Clear();
        foreach (var id in ids)
        {
            var row = new TrackItem(rows.Count);
            row.Load(Row(id));
            rows.Add(row);
        }

        return [.. rows];
    }

    private static async Task Poll(Func<bool> done)
    {
        for (var i = 0; i < 200 && !done(); i++)
        {
            await Task.Delay(10, TestContext.Current.CancellationToken);
        }

        Assert.True(done());
    }

    private static long[] Ids(IEnumerable<TrackItem> rows) => [.. rows.Select(row => ((TrackRef.Library)row.Ref!).Id)];

    private static void Renew(ObservableCollection<TrackItem> rows, params long[] ids)
    {
        Rows.Renew(rows, 0, [.. ids.Select(Row)], TrackItem.IsSame, i => new TrackItem(i));
        Rows.Fit(rows, ids.Length, i => new TrackItem(i));
        Assert.Equal(ids, Ids(rows));
        Assert.Equal(Enumerable.Range(0, ids.Length), rows.Select(row => row.Index));
    }

    [Fact]
    public void Rows_that_stay_are_the_same_rows()
    {
        var rows = new ObservableCollection<TrackItem>();
        var before = Shown(rows, 1, 2, 3, 4, 5);
        var changes = new List<string>();
        rows.CollectionChanged += (_, e) => changes.Add($"{e.Action} {e.NewStartingIndex} {e.OldStartingIndex}");

        Renew(rows, 1, 2, 4, 5); // one goes
        Assert.Equal(["Remove -1 2"], changes);
        Assert.Equal([before[0], before[1], before[3], before[4]], rows);

        changes.Clear();
        Renew(rows, 9, 1, 2, 4, 5); // one comes, as the song played last does
        Assert.Equal(["Add 0 -1"], changes);
        Assert.Equal([before[0], before[1], before[3], before[4]], rows.Skip(1));

        changes.Clear();
        Renew(rows, 9, 5, 1, 2, 4); // one is moved up
        Assert.Equal(["Move 1 4"], changes);
        Assert.Same(before[4], rows[1]);

        changes.Clear();
        Renew(rows, 9, 5, 1, 2, 4); // read again, and nothing is new
        Assert.Empty(changes);

        Renew(rows, 20, 21, 22); // all others: the rows take their words
        Assert.Equal(["Remove -1 4", "Remove -1 3"], changes);
    }

    /// <summary>The queue at a song of <paramref name="order"/>, as its slice says it: what plays and the 50 after it.</summary>
    private static CoreEvent.Queue QueueAt(AppHarness h, ulong version, IReadOnlyList<QueueItem> order, int position)
    {
        h.Core.QueueRows.Clear();
        h.Core.QueueRows.AddRange(order);
        return new CoreEvent.Queue(QueueState.Initial with
        {
            Version = version, Length = (uint)order.Count, Position = (uint)position, Current = order[position], UpNext = [.. order.Skip(position + 1).Take(50)],
        });
    }

    [Fact]
    public async Task A_long_queue_keeps_its_rows_and_its_place_while_it_goes_on()
    {
        using var h = new AppHarness().Started();
        var order = Enumerable.Range(1, 400).Select(i => new QueueItem((ulong)i, new TrackRef.File($"/music/{i}.mp3"))).ToList();
        h.Emit(QueueAt(h, 1, order, 0));
        var queue = h.App.Queue;
        foreach (var loaded in new[] { 150, 250 })
        {
            queue.LoadMoreIfNeeded(queue.UpNext.Count - 1); // whoever scrolls down it pages in more
            await Poll(() => queue.UpNext.Count == loaded);
        }

        var before = queue.UpNext.ToList();
        var changes = new List<string>();
        queue.UpNext.CollectionChanged += (_, e) => changes.Add($"{e.Action} {e.NewStartingIndex} {e.OldStartingIndex}");

        // The next song begins: its row goes, and all the others are the ones they were.
        h.Emit(QueueAt(h, 2, order, 1));
        Assert.Equal(["Remove -1 0"], changes);
        Assert.Equal(before[0], queue.Current);
        Assert.Equal(before.Skip(1), queue.UpNext);
        await Task.Delay(50, TestContext.Current.CancellationToken);
        Assert.Equal(before.Skip(1), queue.UpNext); // read again, and nothing else is new

        // The song before it again: its row comes back.
        changes.Clear();
        h.Emit(QueueAt(h, 3, order, 0));
        Assert.Equal(["Add 0 -1"], changes);
        Assert.Equal(before, queue.UpNext);

        // One far below what the slice says is removed.
        changes.Clear();
        order.RemoveAt(201);
        h.Emit(QueueAt(h, 4, order, 0));
        await Poll(() => changes.Count == 2);
        Assert.Equal(["Remove -1 200", "Add 249 -1"], changes);
        Assert.Equal(before.Where((_, i) => i != 200), queue.UpNext.SkipLast(1));

        // Another order: the next 50 of it, and the rest when someone scrolls there.
        h.Emit(QueueAt(h, 5, [order[0], .. order.Skip(1).Reverse()], 0));
        Assert.Equal(Enumerable.Range(351, 50).Reverse().Select(i => (ulong)i), queue.UpNext.Select(i => i.Uid));
    }

    [Fact]
    public void A_list_of_another_song_shows_nothing_of_the_one_before()
    {
        var row = new TrackItem(0);
        row.Load(Song(1));
        row.TakeHeart(new TrackRef.Library(1), true, row.HeartTurn);
        Assert.True(row.ShowsHeart && row.IsFavorite);
        row.Load(Song(1, "Its new title")); // the same song, read again
        Assert.True(row.ShowsHeart && row.IsFavorite);
        row.Load(Song(2));
        Assert.False(row.ShowsHeart || row.IsFavorite);
    }

    [Fact]
    public void A_long_list_is_renewed_in_place_and_reads_what_is_in_view()
    {
        var songs = Enumerable.Range(0, 1_000).Select(i => Song(i)).ToList();
        var asked = new List<ulong>();
        var ui = new QueueDispatcher();
        var list = new PagedList<TrackItem, Track>(
            songs.Count,
            i => new TrackItem(i),
            (offset, limit) =>
            {
                lock (asked)
                {
                    asked.Add(offset);
                }

                return [.. songs.Skip((int)offset).Take((int)limit)];
            },
            ui,
            same: (row, song) => row.Ref is TrackRef.Library { Id: var id } && id == song.Id);
        list.Start();
        foreach (var index in new[] { 0, 150, 250, 350, 560, 540 }) // scrolled down, and a little up again
        {
            list.Realize(index);
            ui.RunUntil(() => list.Items[index].IsLoaded);
        }

        var (rows, here) = (list.Items, list.Items[560]);
        asked.Clear();
        songs.RemoveAt(555);
        Assert.True(list.Renew(songs.Count));
        Assert.Equal(1_000, rows.Count); // what shows stays until the pages are there
        ui.RunUntil(() => rows.Count == 999);
        ui.RunUntil(() => asked.Count == 3);
        Assert.Equal([200ul, 300ul, 500ul], asked.Order());
        Assert.Same(rows, list.Items);
        Assert.Same(here, rows[559]); // the row below the one that went is a place further up
        Assert.Equal(559, here.Index);

        // A page that was read before is read again when it comes into view, once.
        list.Realize(120);
        list.Realize(121);
        ui.RunUntil(() => asked.Count == 4);
        Assert.Equal(100ul, asked[3]);

        songs.InsertRange(0, [Song(5_000), Song(5_001)]);
        Assert.True(list.Renew(songs.Count));
        ui.RunUntil(() => rows.Count == 1_001);
        Assert.False(list.Renew(0));
        Assert.False(list.Renew(20_000)); // a new list is better
    }

    [Fact]
    public void A_list_without_a_count_is_read_again_as_far_as_it_has_come()
    {
        var core = new FakeCore();
        core.FavoriteRows.AddRange(Enumerable.Range(0, 130).Select(i => Row(i)));
        var ui = new QueueDispatcher();
        var list = new PagedList<TrackItem, TrackRow>(null, i => new TrackItem(i), (o, l) => core.Favorites((uint)o, (uint)l), ui, pageSize: 50, same: TrackItem.IsSame);
        list.Start();
        ui.RunUntil(() => list.Items.Count == 50);
        list.Realize(49);
        ui.RunUntil(() => list.Items.Count == 100);
        var before = list.Items.ToArray();

        core.FavoriteRows.RemoveAt(20);
        Assert.True(list.Renew(null));
        ui.RunUntil(() => !ReferenceEquals(list.Items[20], before[20]));
        Assert.Same(before[21], list.Items[20]);
        Assert.Equal(100, list.Items.Count); // as many as were asked for
        Assert.True(list.HasMore);
        list.Realize(99);
        ui.RunUntil(() => list.Items.Count == 129);
        Assert.False(list.HasMore);
        Assert.Equal(Enumerable.Range(0, 130).Where(i => i != 20).Select(i => (long)i), Ids(list.Items));

        core.FavoriteRows.RemoveRange(1, 128);
        Assert.True(list.Renew(null));
        ui.RunUntil(() => list.Items.Count == 1);
    }

    [Fact]
    public void A_song_played_and_a_heart_leave_the_songs_as_they_are()
    {
        using var h = new AppHarness(English.Instance);
        h.Core.TrackRows.AddRange(Enumerable.Range(1, 300).Select(i => Song(i)));
        h.Core.StatsValue = new LibraryStats(1, 300, 1, 1, 0, 0, 0);
        h.Core.Revisions = Changed(1);
        h.Started();
        var page = h.App.CreateSongs();
        page.Activate();
        h.Ui.RunUntil(() => page.Songs?.Items[0].ShowsHeart == true);
        var (list, row) = (page.Songs!, page.Songs!.Items[4]);
        h.Core.TrackQueries.Clear();
        h.Core.FavoriteQuestions.Clear();

        h.Core.Revisions = Changed(2, plays: 2);
        h.Emit(new CoreEvent.LibraryChanged(2));
        Assert.Empty(h.Core.TrackQueries);
        Assert.Empty(h.Core.FavoriteQuestions);

        // A heart given somewhere else: the rows ask for theirs, all in one question, and nothing else is read.
        h.Core.FavoriteRows.Add(Row(5));
        h.Core.Revisions = Changed(3, favorites: 3);
        h.Emit(new CoreEvent.LibraryChanged(3));
        h.Ui.RunUntil(() => row.IsFavorite);
        Assert.Equal([100], h.Core.FavoriteQuestions);
        Assert.Empty(h.Core.TrackQueries);
        Assert.Same(list, page.Songs);

        // A song that got another name: its page is read again, into the same rows.
        h.Core.TrackRows[4] = Song(5, "Its new title");
        h.Core.Revisions = Changed(4, songs: 4);
        h.Emit(new CoreEvent.LibraryChanged(4));
        h.Ui.RunUntil(() => row.Title == "Its new title");
        Assert.Same(list, page.Songs);
        Assert.Same(row, list.Items[4]);
        Assert.True(row.ShowsHeart && row.IsFavorite); // it is the same song

        // Another order is another list.
        page.Sort = TrackSort.Title;
        h.Ui.RunUntil(() => !ReferenceEquals(page.Songs, list));
    }

    [Fact]
    public void A_heart_is_as_it_was_clicked_last_whatever_an_older_answer_says()
    {
        using var h = new AppHarness(English.Instance).Started();
        var (s, song) = (h.App.Services, new TrackItem(0));
        song.Load(Song(7));
        s.Hearts.Ask(song);
        h.Ui.RunAll();
        Assert.True(song is { ShowsHeart: true, IsFavorite: false });

        TrackActions.ToggleFavorite(s, song); // given: the core has it, and the page asks again
        h.Core.FavoriteRows.Add(Row(7));
        s.Hearts.AskAgain([song]);
        TrackActions.ToggleFavorite(s, song); // and taken before the answer came
        h.Ui.RunAll();
        Assert.True(song is { ShowsHeart: true, IsFavorite: false });
        Assert.Equal([new CoreCommand.SetFavorite(new TrackRef.Library(7), true), new CoreCommand.SetFavorite(new TrackRef.Library(7), false)], h.Core.Sent.OfType<CoreCommand.SetFavorite>());
    }

    [Fact]
    public async Task Home_keeps_its_cards_when_a_song_was_played()
    {
        using var h = new AppHarness(English.Instance);
        h.Core.AlbumRows.AddRange([new Album(1, "One", "Band", 2024, 9, null), new Album(2, "Two", "Band", 2024, 9, null)]);
        h.Core.FavoriteRows.AddRange([Row(1), Row(2), Row(3)]);
        h.Core.StatsValue = new LibraryStats(1, 3, 2, 1, 0, 0, 0);
        h.Started();
        var home = h.App.CreateHome();
        await home.LoadAsync();
        var (albums, played) = (home.RecentlyAdded.ToArray(), home.RecentlyPlayed.ToArray());
        h.Core.FavoriteRows.Insert(0, Row(9));
        await home.LoadAsync();
        Assert.Equal(albums, home.RecentlyAdded);
        Assert.Equal([9, 1, 2, 3], Ids(home.RecentlyPlayed));
        Assert.Equal(played, home.RecentlyPlayed.Skip(1));
    }

    [Fact]
    public void Each_page_follows_the_parts_of_the_library_it_shows()
    {
        var revisions = new LibraryRevisions(9, 5, 6, 7, 8);
        Assert.Equal(9ul, revisions.Of(LibraryParts.All));
        Assert.Equal(5ul, revisions.Of(LibraryParts.Songs));
        Assert.Equal(8ul, revisions.Of(LibraryParts.Songs | LibraryParts.Plays));
        Assert.Equal(6ul, revisions.Of(LibraryParts.Songs | LibraryParts.Playlists));
        Assert.Equal(7ul, revisions.Of(LibraryParts.Favorites));
        Assert.Equal(0ul, revisions.Of(LibraryParts.None));
    }
}
