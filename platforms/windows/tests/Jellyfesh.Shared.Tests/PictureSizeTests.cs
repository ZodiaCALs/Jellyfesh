using Jellyfesh.Drawing;
using Xunit;

namespace Jellyfesh.Tests;

public class PictureSizeTests
{
    [Theory]
    [InlineData(40, 1, 48)] // a row's cover
    [InlineData(40, 1.5, 64)]
    [InlineData(40, 2, 80)]
    [InlineData(44, 1, 48)] // a compact row's: the same picture as a row's
    [InlineData(168, 1, 192)] // a card's
    [InlineData(190, 1, 192)] // the same while the grid widens it a little
    [InlineData(168, 2, 384)]
    [InlineData(240, 1, 256)] // a page's
    [InlineData(520, 1, 576)] // Now Playing's largest
    public void A_picture_is_as_large_as_it_is_shown_and_little_more(double side, double scale, int pixels)
    {
        Assert.Equal(pixels, PictureSize.Pixels(side, scale));
        Assert.True(pixels >= side * scale);
    }

    [Fact]
    public void A_scale_below_one_or_no_size_still_gives_a_picture()
    {
        Assert.Equal(48, PictureSize.Pixels(40, 0.5));
        Assert.Equal(16, PictureSize.Pixels(0, 1));
        Assert.Equal(4L * 192 * 192, PictureSize.Bytes(192));
    }
}
