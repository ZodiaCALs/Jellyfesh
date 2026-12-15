using System.Runtime.InteropServices;
using System.Runtime.InteropServices.Marshalling;
using Jellyfesh.Appearance;

namespace Jellyfesh.App.Platform;

/// <summary>
/// The font families installed on this PC, for Customize's Typeface (ADR-0039): DirectWrite's system
/// font collection, each family by its English name where it has one (XAML finds a family by any of
/// its names), through source-generated COM as the other shell interfaces (ComInterop.cs). Read once,
/// off the UI thread; an empty list when DirectWrite cannot answer, and the picker then offers the
/// presets alone.
/// </summary>
internal static partial class SystemFonts
{
    private const int FactoryShared = 0;

    private static readonly StrategyBasedComWrappers Wrappers = new();
    private static Task<IReadOnlyList<string>>? _families;

    /// <summary>The families, sorted, each once (FontChoices.Families), read the first time they are asked for.</summary>
    public static Task<IReadOnlyList<string>> FamiliesAsync() => _families ??= Task.Run(Read);

    private static IReadOnlyList<string> Read()
    {
        try
        {
            Marshal.ThrowExceptionForHR(DWriteCreateFactory(FactoryShared, typeof(IDWriteFactory).GUID, out var pointer));
            IDWriteFactory factory;
            try
            {
                factory = (IDWriteFactory)Wrappers.GetOrCreateObjectForComInstance(pointer, CreateObjectFlags.None);
            }
            finally
            {
                Marshal.Release(pointer);
            }

            factory.GetSystemFontCollection(out var collection, 0);
            var count = collection.GetFontFamilyCount();
            var names = new List<string>((int)count);
            for (uint i = 0; i < count; i++)
            {
                collection.GetFontFamily(i, out var family);
                family.GetFamilyNames(out var localized);
                if (Name(localized) is { Length: > 0 } name)
                {
                    names.Add(name);
                }
            }

            return FontChoices.Families(names);
        }
        catch (Exception e) when (e is COMException or InvalidCastException or DllNotFoundException or EntryPointNotFoundException)
        {
            return [];
        }
    }

    /// <summary>The family's English name, else its first.</summary>
    private static unsafe string? Name(IDWriteLocalizedStrings strings)
    {
        if (strings.GetCount() == 0)
        {
            return null;
        }

        strings.FindLocaleName("en-us", out var index, out var exists);
        if (exists == 0)
        {
            index = 0;
        }

        strings.GetStringLength(index, out var length);
        var buffer = new char[length + 1];
        fixed (char* text = buffer)
        {
            strings.GetString(index, text, length + 1);
        }

        return new string(buffer, 0, (int)length);
    }

    [LibraryImport("dwrite.dll")]
    private static partial int DWriteCreateFactory(int factoryType, in Guid iid, out nint factory);
}

// DirectWrite's interfaces (dwrite.h), methods in vtable order, base interfaces flattened; only what
// the list needs is called.

[GeneratedComInterface]
[Guid("b859ee5a-d838-4b5b-a2e8-1adc7d93db48")]
internal partial interface IDWriteFactory
{
    void GetSystemFontCollection(out IDWriteFontCollection fontCollection, int checkForUpdates);
}

[GeneratedComInterface]
[Guid("a84cee02-3eea-4eee-a827-87c1a02a0fcc")]
internal partial interface IDWriteFontCollection
{
    [PreserveSig]
    uint GetFontFamilyCount();

    void GetFontFamily(uint index, out IDWriteFontFamily fontFamily);
}

[GeneratedComInterface]
[Guid("da20d8ef-812a-4c43-9802-62ec4abd7add")]
internal partial interface IDWriteFontFamily
{
    // IDWriteFontList
    void GetFontCollection(out IDWriteFontCollection fontCollection);

    [PreserveSig]
    uint GetFontCount();

    void GetFont(uint index, out nint font);

    // IDWriteFontFamily
    void GetFamilyNames(out IDWriteLocalizedStrings names);
}

[GeneratedComInterface(StringMarshalling = StringMarshalling.Utf16)]
[Guid("08256209-099a-4b34-b86d-c22b110e7771")]
internal unsafe partial interface IDWriteLocalizedStrings
{
    [PreserveSig]
    uint GetCount();

    void FindLocaleName(string localeName, out uint index, out int exists);

    void GetLocaleNameLength(uint index, out uint length);

    void GetLocaleName(uint index, char* localeName, uint size);

    void GetStringLength(uint index, out uint length);

    void GetString(uint index, char* stringBuffer, uint size);
}
