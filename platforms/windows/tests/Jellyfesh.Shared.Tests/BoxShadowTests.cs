using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>The glass surfaces' shadows (Misty 1.2: one edge and one shadow each), drawn as a nine-grid image as the web's box-shadow draws them.</summary>
public class BoxShadowTests
{
    // shadow-2 in the light appearance: 0 2 6 0 and 0 22 48 -24 (design/tokens.json).
    private static readonly BoxShadowLayer[] Shadow2 =
    [
        new(0, 2, 6, 0, new Rgba(30, 47, 65, 15)),
        new(0, 22, 48, -24, new Rgba(4, 47, 84, 77)),
    ];

    [Fact]
    public void The_image_frames_the_element_and_stretches_its_middle()
    {
        var image = BoxShadowImage.Render(Shadow2, radius: 24);
        Assert.Equal(1 + 48 + 22, image.Extent); // the blur, the offset and one more pixel
        Assert.Equal(image.Extent + 24 + 1, image.Inset);
        Assert.Equal(image.Size * image.Size * 4, image.Pixels.Length);
        Assert.True(image.Size > (2 * image.Inset) + 1); // a middle row and column to stretch
    }

    [Fact]
    public void Nothing_is_drawn_under_the_element_and_the_shadow_falls_below_it()
    {
        var image = BoxShadowImage.Render(Shadow2, radius: 24);
        int Alpha(int x, int y) => image.Pixels[(((y * image.Size) + x) * 4) + 3];
        var middle = image.Size / 2;
        Assert.Equal(0, Alpha(middle, middle)); // under the glass: clear
        var below = Alpha(middle, image.Size - image.Extent + 10);
        var above = Alpha(middle, image.Extent - 10);
        Assert.True(below > above, $"{below} <= {above}"); // offset down
        Assert.True(below > 0);
        Assert.Equal(0, Alpha(0, 0)); // the far corner: nothing reaches it

        // Premultiplied: no channel exceeds its alpha.
        for (var i = 0; i < image.Pixels.Length; i += 4)
        {
            Assert.True(image.Pixels[i] <= image.Pixels[i + 3] && image.Pixels[i + 1] <= image.Pixels[i + 3] && image.Pixels[i + 2] <= image.Pixels[i + 3]);
        }
    }

    [Fact]
    public void A_rounded_rectangle_covers_what_is_inside_it()
    {
        Assert.Equal(1f, BoxShadowImage.Coverage(50, 50, 0, 0, 100, 100, 20));
        Assert.Equal(0f, BoxShadowImage.Coverage(1, 1, 0, 0, 100, 100, 20)); // cut off by the corner
        Assert.Equal(0.5f, BoxShadowImage.Coverage(50, 100, 0, 0, 100, 100, 20)); // on the edge
        Assert.Equal(0f, BoxShadowImage.Coverage(50, 50, 0, 0, 0, 100, 20));
    }
}
