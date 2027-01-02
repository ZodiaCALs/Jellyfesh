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
            var at = start + i;
            while (at < shown.Count && !same(shown[at], read[i]))
            {
                var below = Below(at, read[i]);
                var stays = Stays(shown[at], i);
                if (below < 0 && !stays)
                {
                    break; // another item in this one's place
                }

                moved = true;
                if (below < 0)
                {
                    shown.Insert(at, make(at));
                    break;
                }

                if (stays)
                {
                    shown.Move(below, at);
                    break;
                }

                shown.RemoveAt(at); // it has gone; the row below it is next
            }

            if (at == shown.Count)
            {
                shown.Add(make(at));
            }

            shown[at].Load(read[i]);
        }

        for (var i = start; moved && i < shown.Count; i++)
        {
            shown[i].Index = i;
        }

        int Below(int at, TModel item)
        {
            for (var i = at + 1; i <= at + Near && i < shown.Count; i++)
            {
                if (same(shown[i], item))
                {
                    return i;
                }
            }

            return -1;
        }

        bool Stays(TItem row, int i)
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
