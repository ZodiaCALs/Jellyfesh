using Jellyfesh.Collections;
using Xunit;

namespace Jellyfesh.Tests;

public class RecentTests
{
    [Fact]
    public void What_was_used_longest_ago_goes_for_what_comes()
    {
        var recent = new Recent<string, int>(3);
        recent.Keep("a", 1);
        recent.Keep("b", 2);
        recent.Keep("c", 3);
        Assert.True(recent.TryGet("a", out var a)); // used again: b is the oldest now
        Assert.Equal(1, a);
        recent.Keep("d", 4);
        Assert.False(recent.TryGet("b", out _));
        Assert.True(recent.TryGet("c", out _) && recent.TryGet("a", out _) && recent.TryGet("d", out _));

        recent.Keep("a", 5); // another for the same key
        Assert.Equal(3, recent.Count);
        Assert.True(recent.TryGet("a", out a));
        Assert.Equal(5, a);
        recent.Forget("a");
        recent.Forget("nothing");
        Assert.Equal(2, recent.Count);
        Assert.False(recent.TryGet("a", out _));
    }

    [Fact]
    public void What_counts_for_more_takes_the_room_of_several()
    {
        List<string> gone = [];
        var recent = new Recent<string, string>(10, weigh: key => key.Length, gone: gone.Add);
        recent.Keep("aaa", "a");
        recent.Keep("bbbb", "b");
        recent.Keep("ccc", "c"); // ten in all
        Assert.Empty(gone);
        recent.Keep("ddddd", "d"); // five more: the two oldest go
        Assert.Equal(["a", "b"], gone);
        Assert.Equal(2, recent.Count);

        recent.Keep("eeeeeeeeeeee", "e"); // more than there is room for: it stays, alone
        Assert.Equal(["a", "b", "c", "d"], gone);
        Assert.True(recent.TryGet("eeeeeeeeeeee", out _));
        recent.Keep("f", "f");
        Assert.Equal(["a", "b", "c", "d", "e"], gone);
        recent.Keep("f", "another"); // in the place of what the key had, which goes too
        recent.Forget("f");
        Assert.Equal(["f", "another"], gone[5..]);
        Assert.Equal(0, recent.Count);
    }
}
