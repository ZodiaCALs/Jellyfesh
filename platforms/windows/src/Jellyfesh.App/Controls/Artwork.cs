using Jellyfesh.App.Platform;
using Jellyfesh.App.Shell;
using Jellyfesh.Collections;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A picture in an Image, by its URI: <c>controls:Artwork.Side="40" controls:Artwork.Uri="{x:Bind Item.ArtworkUri}"</c>. It is
/// decoded to the size it is shown at (Drawing/PictureSize), never whole, and the Image is empty once its row is used for a song
/// without one.
/// </summary>
/// <remarks>
/// WinUI lets a picture's pixels go a second after the last element that shows it has left the window, and decodes it again for
/// the next one: rows scrolled back to, and the page that Back returns to, would be grey for a moment. So each of the covers shown
/// last is also in an Image that nobody sees (<see cref="Room"/>), as many as <see cref="MostKept"/> has room for. One that
/// comes back, or that all of an album's songs have, is then the same picture and not another file to open.
/// </remarks>
public static class Artwork
{
    public static readonly DependencyProperty UriProperty =
        DependencyProperty.RegisterAttached("Uri", typeof(string), typeof(Artwork), new PropertyMetadata(null, (d, _) => Show(d as Image)));

    /// <summary>The largest side the picture is shown at (epx). One that grows beyond what it was decoded for is decoded again.</summary>
    public static readonly DependencyProperty SideProperty =
        DependencyProperty.RegisterAttached("Side", typeof(double), typeof(Artwork), new PropertyMetadata(0.0, OnSideChanged));

    /// <summary>
    /// The picture fades in over its placeholder when it was not there at once (ADR-0056, "Content that was loading"). For the
    /// one large picture of a view; the covers of a list, which comes in as a whole and is scrolled, are simply there.
    /// </summary>
    public static readonly DependencyProperty ArrivesProperty =
        DependencyProperty.RegisterAttached("Arrives", typeof(bool), typeof(Artwork), new PropertyMetadata(false));

    /// <summary>The picture it is to show next, by its URI: it is decoded by then, and comes at once (the cover of the song after the one that plays).</summary>
    public static readonly DependencyProperty NextProperty =
        DependencyProperty.RegisterAttached("Next", typeof(string), typeof(Artwork), new PropertyMetadata(null, OnNextChanged));

    /// <summary>On a picture: it has been decoded.</summary>
    private static readonly DependencyProperty IsDecodedProperty =
        DependencyProperty.RegisterAttached("IsDecoded", typeof(bool), typeof(Artwork), new PropertyMetadata(false));

    /// <summary>On a picture: the Image in <see cref="Room"/> that holds on to it.</summary>
    private static readonly DependencyProperty HolderProperty =
        DependencyProperty.RegisterAttached("Holder", typeof(Image), typeof(Artwork), new PropertyMetadata(null));

    /// <summary>What the kept pictures may take together (bytes): the covers of the last few pages, and of hundreds of rows.</summary>
    private const long MostKept = 48L << 20;

    /// <summary>What the smallest counts for: its Image, and what WinUI keeps with a picture.</summary>
    private const long LeastWeight = 64L << 10;

    /// <summary>The largest that is kept, in pixels across: Now Playing's on a screen of twice the pixels.</summary>
    private const int LargestKept = 1088;

    /// <summary>The side of a picture whose view does not say one (epx).</summary>
    private const double UnknownSide = 256;

    /// <summary>A picture decoded within this (ms) was there already: kept by WinUI, or a small file on this computer.</summary>
    private const int AtOnce = 50;

    private static readonly Recent<(string Uri, int Pixels), BitmapImage> Kept =
        new(MostKept, cover => Math.Max(LeastWeight, PictureSize.Bytes(cover.Pixels)), LetGo);

    /// <summary>Pictures not yet decoded, each with its number in <see cref="Requested"/>; kept only in a smoke test, which times the covers (UI thread).</summary>
    private static readonly Dictionary<BitmapImage, int> Pending = [];

    /// <summary>The scale of the sharpest screen there was when the first picture was asked for.</summary>
    private static double? _sharpest;

    /// <summary>Where the kept pictures stay in the window: a panel of it that is collapsed.</summary>
    internal static Panel? Room { get; set; }

    /// <summary>Pictures asked for since the process started (smoke tests only).</summary>
    internal static int Requested { get; private set; }

    /// <summary>Pictures that did not load (smoke tests only).</summary>
    internal static int Failed { get; private set; }

    public static string? GetUri(DependencyObject d) => (string?)d.GetValue(UriProperty);

    public static void SetUri(DependencyObject d, string? value) => d.SetValue(UriProperty, value);

    public static double GetSide(DependencyObject d) => (double)d.GetValue(SideProperty);

    public static void SetSide(DependencyObject d, double value) => d.SetValue(SideProperty, value);

    public static bool GetArrives(DependencyObject d) => (bool)d.GetValue(ArrivesProperty);

    public static void SetArrives(DependencyObject d, bool value) => d.SetValue(ArrivesProperty, value);

    public static string? GetNext(DependencyObject d) => (string?)d.GetValue(NextProperty);

    public static void SetNext(DependencyObject d, string? value) => d.SetValue(NextProperty, value);

    /// <summary>The picture can be seen: it has been decoded.</summary>
    internal static bool IsDecoded(BitmapImage picture) => (bool)picture.GetValue(IsDecodedProperty);

    /// <summary>Whether every picture asked for after the <paramref name="mark"/>th has been decoded, failed, or been replaced.</summary>
    internal static bool SettledSince(int mark) => !Pending.Values.Any(n => n > mark);

    private static void OnNextChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is Image image && e.NewValue is string uri && Of(uri, Pixels(image)) is { } picture)
        {
            Hold(picture);
        }
    }

    private static void OnSideChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not Image { Source: BitmapImage shown } image || GetUri(image) is not { } uri)
        {
            return;
        }

        var pixels = Pixels(image);
        if (shown.DecodePixelWidth >= pixels)
        {
            return;
        }

        // What is shown stays until the larger one is there, so a cover that grows with its column never goes grey.
        if (pixels > LargestKept || Of(uri, pixels) is not { } larger)
        {
            Show(image);
        }
        else if (IsDecoded(larger))
        {
            image.Source = larger;
        }
        else
        {
            larger.ImageOpened += (_, _) =>
            {
                if (ReferenceEquals(image.Source, shown) && GetUri(image) == uri)
                {
                    image.Source = larger;
                }
            };
            Hold(larger); // WinUI loads only what is in a window
        }
    }

    private static int Pixels(Image image)
    {
        _sharpest ??= Displays.All().Select(d => d.Scale).DefaultIfEmpty(1).Max();
        var side = GetSide(image) is > 0 and var said ? said : double.IsNaN(image.Width) ? UnknownSide : image.Width;
        return PictureSize.Pixels(side, Math.Max(_sharpest.Value, image.XamlRoot?.RasterizationScale ?? 1));
    }

    private static void Show(Image? image)
    {
        if (image is null)
        {
            return;
        }

        if (image.Source is BitmapImage replaced)
        {
            Pending.Remove(replaced);
        }

        var picture = GetUri(image) is { } uri ? Of(uri, Pixels(image)) : null;
        if (picture is not null && GetArrives(image) && !IsDecoded(picture))
        {
            var asked = Environment.TickCount64;
            picture.ImageOpened += (_, _) =>
            {
                if (ReferenceEquals(image.Source, picture) && Environment.TickCount64 - asked > AtOnce)
                {
                    Motion.Come(image, Movement.Arrives(Motion.Moving));
                }
            };
        }

        image.Source = picture;
    }

    /// <summary>The picture at this URI, as large as this: the kept one, or a new one. Null when it is no URI.</summary>
    private static BitmapImage? Of(string uri, int pixels)
    {
        if (Kept.TryGet((uri, pixels), out var kept))
        {
            return kept;
        }

        if (!Uri.TryCreate(uri, UriKind.Absolute, out var file))
        {
            return null;
        }

        var picture = new BitmapImage { UriSource = file, DecodePixelWidth = pixels, DecodePixelType = DecodePixelType.Physical };
        if (pixels <= LargestKept)
        {
            Kept.Keep((uri, pixels), picture);
        }

        if (Startup.SmokeTest)
        {
            Pending[picture] = ++Requested;
        }

        picture.ImageOpened += (_, _) =>
        {
            Pending.Remove(picture);
            picture.SetValue(IsDecodedProperty, true);
            if (Kept.TryGet((uri, pixels), out var still) && ReferenceEquals(still, picture))
            {
                Hold(picture);
            }
        };
        picture.ImageFailed += (_, failed) =>
        {
            Pending.Remove(picture);
            Kept.Forget((uri, pixels)); // it is tried again the next time
            if (Startup.SmokeTest)
            {
                Failed++;
                AppLog.Write($"a picture did not load: {uri}: {failed.ErrorMessage}");
            }
        };
        return picture;
    }

    private static void Hold(BitmapImage picture)
    {
        if (Room is { } room && picture.GetValue(HolderProperty) is null)
        {
            var holder = new Image { Source = picture };
            picture.SetValue(HolderProperty, holder);
            room.Children.Add(holder);
        }
    }

    private static void LetGo(BitmapImage picture)
    {
        if (picture.GetValue(HolderProperty) is Image holder)
        {
            picture.ClearValue(HolderProperty);
            Room?.Children.Remove(holder);
            holder.Source = null;
        }
    }
}
