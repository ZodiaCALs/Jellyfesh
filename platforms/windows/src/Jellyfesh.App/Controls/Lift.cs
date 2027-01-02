using System.Numerics;
using Jellyfesh.Drawing;
using Microsoft.UI.Xaml;

namespace Jellyfesh.App.Controls;

/// <summary>
/// A cover that answers the pointer, the finger and the keyboard (ADR-0056): pointed at or focused it rises onto shadow-3 and
/// grows a little, held down it is a little smaller, and it springs back. <c>controls:Lift.On="True"</c> on the cover of a card
/// gives it that for the card it is in; Controls/AlbumTile, which makes its buttons as it lifts, asks <see cref="Show"/> itself.
/// </summary>
public static class Lift
{
    public static readonly DependencyProperty OnProperty =
        DependencyProperty.RegisterAttached("On", typeof(bool), typeof(Lift), new PropertyMetadata(false, OnChanged));

    public static bool GetOn(DependencyObject cover) => (bool)cover.GetValue(OnProperty);

    public static void SetOn(DependencyObject cover, bool on) => cover.SetValue(OnProperty, on);

    /// <summary>The cover as it is to be now, from where it is.</summary>
    internal static void Show(UIElement cover, bool lifted, bool held)
    {
        var (lift, grown, pace) = Movement.Hover(Motion.Moving);
        var (small, press) = Movement.Press(Motion.Moving);
        Motion.Translate(cover, new Vector3(0, lifted ? -(float)lift : 0, lifted ? Elevation.Shadow3 : Elevation.Shadow2), pace);
        Motion.Scale(cover, held ? small : lifted ? grown : 1, held ? press : pace);
    }

    private static void OnChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not FrameworkElement cover || e.NewValue is not true)
        {
            return;
        }

        Elevation.Cast(cover, Elevation.Shadow2);
        cover.SizeChanged += (_, _) => Motion.Centre(cover);
        var held = false;
        RowHover? card = null;
        card = new RowHover(cover, () =>
        {
            held &= card!.IsActive;
            Show(cover, card!.IsActive, held);
        });
        cover.PointerPressed += (_, args) =>
        {
            if (Presses.ButtonOf(args.OriginalSource as DependencyObject, cover) is null)
            {
                Hold(true);
            }
        };
        cover.PointerReleased += (_, _) => Hold(false);
        cover.PointerCanceled += (_, _) => Hold(false);
        cover.PointerCaptureLost += (_, _) => Hold(false);

        void Hold(bool down)
        {
            if (down != held)
            {
                held = down;
                Show(cover, card!.IsActive, held);
            }
        }
    }
}
