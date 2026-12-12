// Radio (v0.1.0, ADR-0035; docs/core-api.md, "Radio"): songs like the person's liked songs, from the
// library and the sources, a few queued at a time, until something else plays or Stop Radio. The
// core picks the songs; the app shows the slice and sends StartRadio and StopRadio.

namespace Jellyfesh.Core;

/// <summary>The Radio slice.</summary>
/// <param name="On">Radio plays: the player and the queue say "Playing from Radio" and offer Stop Radio.</param>
/// <param name="Seeds">The liked songs Radio can start from; none: "Like a few songs, then start Radio."</param>
/// <param name="Finding">Radio is finding the next songs (asking the sources).</param>
public sealed record RadioState(ulong Version, bool On, uint Seeds, bool Finding)
{
    public static RadioState Off { get; } = new(0, false, 0, false);
}
