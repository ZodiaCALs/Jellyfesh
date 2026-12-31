namespace Jellyfesh.Services;

/// <summary>
/// The folders of the installed app (src/Jellyfesh.App/Folders.targets; docs/windows.md, "The app's
/// folder"): Jellyfesh.exe with a few folders beside it. AppContext.BaseDirectory is the one named App,
/// with everything the app needs; what a person may look for lies beside the executable. A build that
/// is not published and the Microsoft Store package have everything in the executable's own folder.
/// </summary>
public static class AppFolders
{
    /// <summary>The notices of what Jellyfesh is made with (scripts/build.ps1 writes them).</summary>
    public const string LicencesName = "Licences";

    /// <summary>Jellyfesh's own list among them, with the licences of the core's parts.</summary>
    public const string NoticesName = "Third-Party Notices.txt";

    /// <summary>Jellyfesh's folder, as a person knows it: the one with Jellyfesh.exe, without a separator at its end.</summary>
    public static string Home { get; } = HomeOf(Environment.ProcessPath, AppContext.BaseDirectory);

    /// <summary>The file Settings › About opens for the third-party licences; a build from source may have none.</summary>
    public static string Notices { get; } = Path.Combine(Home, LicencesName, NoticesName);

    /// <summary>The folder of <paramref name="executable"/>; <paramref name="baseDirectory"/> when Windows does not say what runs.</summary>
    public static string HomeOf(string? executable, string baseDirectory) =>
        Path.TrimEndingDirectorySeparator(Path.GetDirectoryName(executable) is { Length: > 0 } folder ? folder : baseDirectory);
}
