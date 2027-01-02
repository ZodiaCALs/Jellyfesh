using System.Collections.ObjectModel;
using Jellyfesh.Core;

namespace Jellyfesh.Collections;

/// <summary>A row that starts as a placeholder and fills in when its page arrives.</summary>
public interface IPagedItem<in TModel>
{
    /// <summary>Its place in the list.</summary>
    int Index { get; set; }

    bool IsLoaded { get; }

    void Load(TModel model);
}

/// <summary>
/// A virtualised list backed by a paged core query. With a known count it holds that many
/// placeholders at once (so the scroll bar is right from the start) and loads the pages the list
/// realises; with an unknown count it grows a page at a time as the end comes into view. Pages
/// load on the thread pool and are applied on the UI thread; a list that was replaced (in another
/// order) ignores late pages. What it lists may change under it: <see cref="Renew"/> reads it again in place.
/// </summary>
public sealed class PagedList<TItem, TModel>
    where TItem : class, IPagedItem<TModel>
{
    /// <summary>The pages whose rows were realised last are those in view: two, and a third while it is scrolled.</summary>
    private const int InView = 3;

    /// <summary>More rows than these come or go as a new list, not one by one.</summary>
    private const int MostChanged = 1000;

    private readonly Func<ulong, ulong, IReadOnlyList<TModel>> _load;
    private readonly Func<int, TItem> _placeholder;
    private readonly Func<TItem, TModel, bool> _same;
    private readonly IUiDispatcher _ui;
    private readonly HashSet<int> _requested = [];
    private readonly List<int> _inView = [];
    private readonly bool _countKnown;
    private int _count;
    private int _version;

    /// <param name="same">Whether a row shows this item already, for <see cref="Renew"/>; without it the rows are renewed by their places.</param>
    public PagedList(
        long? count,
        Func<int, TItem> placeholder,
        Func<ulong, ulong, IReadOnlyList<TModel>> load,
        IUiDispatcher ui,
        int pageSize = 100,
        Func<TItem, TModel, bool>? same = null)
    {
        _load = load;
        _placeholder = placeholder;
        _same = same ?? ((_, _) => false);
        _ui = ui;
        PageSize = pageSize;
        _countKnown = count is not null;
        _count = (int)Math.Min(count ?? 0, int.MaxValue);
        Items = new ObservableCollection<TItem>(Enumerable.Range(0, _count).Select(placeholder));
        HasMore = count is null;
    }

    public ObservableCollection<TItem> Items { get; }

    public int PageSize { get; }

    /// <summary>For unknown counts: whether another page may follow.</summary>
    public bool HasMore { get; private set; }

    /// <summary>Raised on the UI thread when a page failed (for example "not available in this build yet").</summary>
    public event Action<CoreQueryException>? Failed;

    /// <summary>Raised on the UI thread after a page was applied.</summary>
    public event Action? PageLoaded;

    /// <summary>Raised on the UI thread with the rows that a page has filled, before <see cref="PageLoaded"/>.</summary>
    public event Action<IReadOnlyList<TItem>>? RowsLoaded;

    /// <summary>The list realised the row at <paramref name="index"/>: make sure its page loads.</summary>
    public void Realize(int index)
    {
        if (index < 0 || index >= Items.Count)
        {
            return;
        }

        var page = index / PageSize;
        if (_inView.Count == 0 || _inView[^1] != page)
        {
            _inView.Remove(page);
            _inView.Add(page);
            if (_inView.Count > InView)
            {
                _inView.RemoveAt(0);
            }
        }

        if (_countKnown)
        {
            Request(page);
        }
        else if (HasMore && index >= Items.Count - (PageSize / 2))
        {
            Request(Items.Count / PageSize);
        }
    }

    /// <summary>Loads the first page (unknown counts) or the page of the first rows.</summary>
    public void Start() => Request(0);

    /// <summary>Forgets loaded pages; late pages from before are ignored.</summary>
    public void Invalidate()
    {
        _version++;
        _requested.Clear();
    }

    /// <summary>
    /// What it lists has changed: it is read again, page by page, and the rows stay where they are and show what they did until
    /// their page has come. The pages in view are read now, the others as they come into view.
    /// </summary>
    /// <param name="count">How many there are now; null for a list that does not know.</param>
    /// <returns>False when so much has changed that a new list is better.</returns>
    public bool Renew(long? count)
    {
        if (Items.Count == 0 || count == 0 || _countKnown != count is not null || Math.Abs((count ?? Items.Count) - Items.Count) > MostChanged)
        {
            return false;
        }

        Invalidate();
        if (!_countKnown)
        {
            // All there is of it so far, in one question.
            var pages = Math.Max(1, (Items.Count + PageSize - 1) / PageSize);
            _requested.UnionWith(Enumerable.Range(0, pages));
            Load(0, pages);
            return true;
        }

        _count = (int)count!.Value;
        foreach (var page in _inView.Count > 0 ? _inView.Where(page => page * PageSize < _count).ToArray() : [0])
        {
            Request(page);
        }

        if (_requested.Count == 0)
        {
            Rows.Fit(Items, _count, _placeholder); // what was in view is no more
        }

        return true;
    }

    private void Request(int page)
    {
        if (_requested.Add(page))
        {
            Load(page, 1);
        }
    }

    private void Load(int page, int pages)
    {
        var version = _version;
        var offset = (ulong)page * (ulong)PageSize;
        _ = Task.Run(() =>
        {
            IReadOnlyList<TModel> rows;
            try
            {
                rows = _load(offset, (ulong)PageSize * (ulong)pages);
            }
            catch (CoreQueryException e)
            {
                _ui.Post(() =>
                {
                    if (version == _version)
                    {
                        HasMore = false;
                        Failed?.Invoke(e);
                    }
                });
                return;
            }

            _ui.Post(() => Apply(version, page * PageSize, rows, PageSize * pages));
        });
    }

    private void Apply(int version, int start, IReadOnlyList<TModel> rows, int asked)
    {
        if (version != _version)
        {
            return;
        }

        if (!_countKnown)
        {
            Rows.Renew(Items, start, rows, _same, _placeholder);
            HasMore = rows.Count == asked;
            if (!HasMore)
            {
                Rows.Fit(Items, start + rows.Count, _placeholder);
            }
        }
        else
        {
            // Rows that came or went on this page have moved those below it, and the list is as long as it is to be.
            Rows.Renew(Items, start, rows.Count > _count - start ? [.. rows.Take(_count - start)] : rows, _same, _placeholder);
            Rows.Fit(Items, _count, _placeholder);
        }

        List<TItem> filled = [.. Items.Skip(start).Take(rows.Count)];
        RowsLoaded?.Invoke(filled);
        PageLoaded?.Invoke();
    }
}
