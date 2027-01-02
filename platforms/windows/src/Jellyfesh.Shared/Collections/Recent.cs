using System.Diagnostics.CodeAnalysis;

namespace Jellyfesh.Collections;

/// <summary>
/// What was used last, by its key: what was used longest ago goes for what comes, as soon as all of it together is more than
/// <paramref name="most"/>.
/// </summary>
/// <param name="weigh">What each counts for; 1 without it, and <paramref name="most"/> is how many there are.</param>
/// <param name="gone">Hears of each that goes, whatever it goes for.</param>
public sealed class Recent<TKey, TValue>(long most, Func<TKey, long>? weigh = null, Action<TValue>? gone = null)
    where TKey : notnull
{
    private readonly Dictionary<TKey, LinkedListNode<(TKey Key, TValue Value)>> _nodes = [];
    private readonly LinkedList<(TKey Key, TValue Value)> _order = [];
    private long _all;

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

    /// <summary>Keeps it, in the place of what the key had; the one that came last stays, however much it counts for.</summary>
    public void Keep(TKey key, TValue value)
    {
        Forget(key);
        _nodes[key] = _order.AddFirst((key, value));
        _all += Weight(key);
        while (_all > most && _nodes.Count > 1)
        {
            Forget(_order.Last!.Value.Key);
        }
    }

    public void Forget(TKey key)
    {
        if (_nodes.Remove(key, out var node))
        {
            _order.Remove(node);
            _all -= Weight(key);
            gone?.Invoke(node.Value.Value);
        }
    }

    private long Weight(TKey key) => weigh?.Invoke(key) ?? 1;
}
