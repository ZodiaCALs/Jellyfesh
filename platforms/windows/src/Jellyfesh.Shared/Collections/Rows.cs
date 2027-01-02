using System.Collections.ObjectModel;

namespace Jellyfesh.Collections;

/// <summary>
/// Rows that show, brought in step with what was read again, with as few changes as there were: a row whose item is still
/// there stays and takes what is new of it, so nobody loses their place, and the view sees what came, went and moved
/// (Controls/RowGlide).
/// </summary>
public static class Rows
{
    /// <summary>How far down an item is looked for. What has moved further takes the words of the row it comes to.</summary>
    private const int Near = 40;

    /// <summary>The rows from <paramref name="start"/> on show <paramref name="read"/>. What is below those stays; the indexes of all are right again.</summary>
    /// <param name="same">Whether a row shows this item already.</param>
    /// <param name="make">A row for a place.</param>
    public static void Renew<TItem, TModel>(
        ObservableCollection<TItem> shown, int start, IReadOnlyList<TModel> read, Func<TItem, TModel, bool> same, Func<int, TItem> make)
        where TItem : class, IPagedItem<TModel>
    {
        ArgumentNullException.ThrowIfNull(shown);
        ArgumentNullException.ThrowIfNull(read);
        ArgumentNullException.ThrowIfNull(same);
        ArgumentNullException.ThrowIfNull(make);
        var moved = false;
        for (var i = 0; i < read.Count; i++)
        {
            moved |= Place(shown, start + i, read, i, same, make);
            shown[start + i].Load(read[i]);
        }

        for (var i = start; moved && i < shown.Count; i++)
        {
            shown[i].Index = i;
        }
    }

    /// <summary>The same for rows that are made of their item and keep it (the queue's entries): another item is another row.</summary>
    /// <param name="make">The row of an item that no row near its place shows.</param>
    public static void Follow<TItem, TModel>(
        ObservableCollection<TItem> shown, int start, IReadOnlyList<TModel> read, Func<TItem, TModel, bool> same, Func<TModel, TItem> make)
        where TItem : class
    {
        ArgumentNullException.ThrowIfNull(shown);
        ArgumentNullException.ThrowIfNull(read);
        ArgumentNullException.ThrowIfNull(same);
        ArgumentNullException.ThrowIfNull(make);
        for (var i = 0; i < read.Count; i++)
        {
            var (at, item) = (start + i, read[i]);
            Place(shown, at, read, i, same, _ => make(item));
            if (!same(shown[at], item))
            {
                shown[at] = make(item);
            }
        }
    }

    /// <summary>
    /// The row at <paramref name="at"/> is the one that shows the item <paramref name="i"/>, if there is one near: what stood there
    /// has gone, or comes after it. Else there is a row for it to take. True when a row that was there came to another place.
    /// </summary>
    private static bool Place<TItem, TModel>(
        ObservableCollection<TItem> shown, int at, IReadOnlyList<TModel> read, int i, Func<TItem, TModel, bool> same, Func<int, TItem> make)
    {
        var moved = false;
        while (at < shown.Count && !same(shown[at], read[i]))
        {
            var below = Below();
            var stays = Stays(shown[at]);
            if (below < 0 && !stays)
            {
                return moved; // another item in this one's place
            }

            moved = true;
            if (below < 0)
            {
                shown.Insert(at, make(at));
                return moved;
            }

            if (stays)
            {
                shown.Move(below, at);
                return moved;
            }

            shown.RemoveAt(at); // it has gone; the row below it is next
        }

        if (at == shown.Count)
        {
            shown.Add(make(at));
        }

        return moved;

        int Below()
        {
            for (var row = at + 1; row <= at + Near && row < shown.Count; row++)
            {
                if (same(shown[row], read[i]))
                {
                    return row;
                }
            }

            return -1;
        }

        bool Stays(TItem row)
        {
            for (var next = i + 1; next <= i + Near && next < read.Count; next++)
            {
                if (same(row, read[next]))
                {
                    return true;
                }
            }

            return false;
        }
    }

    /// <summary>As many rows as this: the last ones go, or places for more come.</summary>
    public static void Fit<TItem>(ObservableCollection<TItem> shown, int count, Func<int, TItem> make)
    {
        ArgumentNullException.ThrowIfNull(shown);
        ArgumentNullException.ThrowIfNull(make);
        while (shown.Count > count)
        {
            shown.RemoveAt(shown.Count - 1);
        }

        while (shown.Count < count)
        {
            shown.Add(make(shown.Count));
        }
    }
}
