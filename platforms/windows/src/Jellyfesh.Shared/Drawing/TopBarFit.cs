namespace Jellyfesh.Drawing;

/// <summary>How the top bar shows the places, from the widest window to the narrowest.</summary>
public enum TopBarForm
{
    /// <summary>Capsules with icon and name.</summary>
    Names,

    /// <summary>Circles with the icon; the name is in the tooltip.</summary>
    Icons,

    /// <summary>Smaller circles.</summary>
    Small,

    /// <summary>Smaller circles, and no mark before them.</summary>
    SmallAlone,
}

/// <summary>
/// How the top bar's parts share its width (docs/ui.md, "Navigation layouts"; ADR-0050): as the window
/// narrows the search field gives up width first, then the names of the places fold away, all at once,
/// then the places get smaller and at last the mark goes. Windows keeps its caption buttons beside the
/// bar, and Back and Refresh are in it, so in the narrowest windows the field gives up a little more than
/// on the other apps. Pure: the bar tells how wide the names are and lays out what this says.
/// </summary>
/// <param name="Form">How the places show.</param>
/// <param name="Field">The search field's width; 0 without one.</param>
public readonly record struct TopBarFit(TopBarForm Form, double Field)
{
    /// <summary>The search field with room for it, and before the places give anything up for it.</summary>
    public const double FieldWidest = 320;

    /// <inheritdoc cref="FieldWidest"/>
    public const double FieldNarrow = 200;

    /// <summary>The field in the narrowest window with every place; still room for a word or two.</summary>
    public const double FieldLeast = 104;

    /// <summary>Between two places, and between two buttons at the bar's end.</summary>
    public const double Gap = 2;

    /// <summary>A place as a circle (JfPageCircleStyle's size), and in the narrowest windows.</summary>
    public const double Circle = 36;

    /// <inheritdoc cref="Circle"/>
    public const double SmallCircle = 32;

    /// <summary>The mark with the room after it.</summary>
    public const double Mark = 28 + 10;

    /// <summary>What a capsule has beside its name: 12 at both sides, the icon and the gap after it.</summary>
    public const double AroundName = 12 + 16 + 6 + 12;

    /// <summary>The places and the field in <paramref name="room"/> epx.</summary>
    /// <param name="room">The bar's width for the mark, the places and the field with the gap before it; infinite before it is laid out.</param>
    /// <param name="names">How wide each place's name is, in the weight it has while its place is shown.</param>
    /// <param name="field">The bar has a search field.</param>
    /// <param name="gap">Between the places and the field.</param>
    public static TopBarFit For(double room, IReadOnlyCollection<double> names, bool field, double gap = 8)
    {
        ArgumentNullException.ThrowIfNull(names);
        var between = Math.Max(0, names.Count - 1) * Gap;
        foreach (var form in Enum.GetValues<TopBarForm>())
        {
            var places = between + form switch
            {
                TopBarForm.Names => names.Sum() + (names.Count * AroundName),
                TopBarForm.Icons => names.Count * Circle,
                _ => names.Count * SmallCircle,
            };
            var left = room - places - (form == TopBarForm.SmallAlone ? 0 : Mark);
            if (!field)
            {
                if (left >= 0 || form == TopBarForm.SmallAlone)
                {
                    return new(form, 0);
                }

                continue;
            }

            left -= gap;
            if (left >= FieldNarrow || form == TopBarForm.SmallAlone)
            {
                return new(form, Math.Clamp(Math.Floor(left), FieldLeast, FieldWidest));
            }
        }

        return default;
    }
}
