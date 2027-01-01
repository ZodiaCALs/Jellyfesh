using System.Diagnostics.CodeAnalysis;

namespace Jellyfesh.Collections;

/// <summary>The last <paramref name="most"/> things that were used, by their keys: what was used longest ago goes for what comes.</summary>
public sealed class Recent<TKey, TValue>(int most)
    where TKey : notnull
{
    private readonly Dictionary<TKey, LinkedListNode<(TKey Key, TValue Value)>> _nodes = [];
    private readonly LinkedList<(TKey Key, TValue Value)> _order = [];

    public int Count => _nodes.Count;

    /// <summary>What is kept for the key, which counts as used now.</summary>
    public bool TryGet(TKey key, [MaybeNullWhen(false)] out TValue value)
    {
        if (!_nodes.TryGetValue(key, out var node))
        {
            value = default;
            return false;
        }

        _order.Remove(node);
        _order.AddFirst(node);
        value = node.Value.Value;
        return true;
    }

    /// <summary>Keeps it, in the place of what the key had.</summary>
    public void Keep(TKey key, TValue value)
    {
        Forget(key);
        _nodes[key] = _order.AddFirst((key, value));
        if (_nodes.Count > most && _order.Last is { } oldest)
        {
            Forget(oldest.Value.Key);
        }
    }

    public void Forget(TKey key)
    {
        if (_nodes.Remove(key, out var node))
        {
            _order.Remove(node);
        }
    }
}
