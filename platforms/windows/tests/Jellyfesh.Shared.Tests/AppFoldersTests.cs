using System.Text.RegularExpressions;
using System.Xml.Linq;
using Jellyfesh.Services;
using Jellyfesh.Tests.Support;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// The folders of the installed app (docs/windows.md, "The app's folder"): where the app looks for what
/// lies beside Jellyfesh.exe, and that the project, the build script and Setup mean the same folders.
/// </summary>
public class AppFoldersTests
{
    private static readonly string Targets = Read("src", "Jellyfesh.App", "Folders.targets");

    [Fact]
    public void Jellyfeshs_folder_is_the_one_with_the_executable()
    {
        var home = Path.Combine(Path.GetTempPath(), "Jellyfesh 测试 & Über");
        Assert.Equal(home, AppFolders.HomeOf(Path.Combine(home, "Jellyfesh.exe"), Path.Combine(home, "App") + Path.DirectorySeparatorChar));
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("Jellyfesh.exe")]
    public void Without_the_executables_path_it_is_the_base_directory(string? executable)
    {
        var folder = Path.Combine(Path.GetTempPath(), "Jellyfesh");
        Assert.Equal(folder, AppFolders.HomeOf(executable, folder + Path.DirectorySeparatorChar));
    }

    [Fact]
    public void The_notices_are_in_the_licences_folder_beside_the_executable()
    {
        Assert.Equal(Path.Combine(AppFolders.Home, "Licences", "Third-Party Notices.txt"), AppFolders.Notices);
    }

    [Fact]
    public void The_project_publishes_into_the_folders_the_app_looks_in()
    {
        Assert.Contains("<JfAppFolder>App</JfAppFolder>", Targets, StringComparison.Ordinal);
        Assert.Contains($"RelativePath=\"{AppFolders.LicencesName}\\%(", Targets, StringComparison.Ordinal);
        Assert.Contains($"'^{BundledPlugins.FolderName}[^A-Za-z]'", Targets, StringComparison.Ordinal);
        Assert.Contains($"Link=\"{BundledPlugins.FolderName}\\%(Filename)%(Extension)\"", Read("src", "Jellyfesh.App", "Jellyfesh.App.csproj"), StringComparison.Ordinal);

        var build = Read("scripts", "build.ps1");
        Assert.Contains($"'{AppFolders.LicencesName}\\{AppFolders.NoticesName}'", build, StringComparison.Ordinal);
        foreach (var folder in new[] { "App", BundledPlugins.FolderName, AppFolders.LicencesName })
        {
            Assert.Contains($"'{folder}'", build, StringComparison.Ordinal);
        }
    }

    [Fact]
    public void Setup_puts_its_uninstaller_into_a_folder_of_its_own()
    {
        Assert.Contains("UninstallFilesDir={app}\\Uninstall", Read("installer", "Jellyfesh.iss"), StringComparison.Ordinal);
    }

    /// <summary>What is left out is named as files are: a pattern that names no file would leave nothing out and nobody would see it.</summary>
    [Fact]
    public void What_is_left_out_is_a_list_of_file_names()
    {
        var parts = XDocument.Parse(Targets).Descendants("JfLeftOut").Select(e => e.Value).ToList();
        Assert.Equal(5, parts.Count);
        var names = string.Join('|', parts).Replace("$(JfLeftOut)|", string.Empty, StringComparison.Ordinal);
        Assert.All(names.Split('|'), name => Assert.Matches(@"^[A-Za-z0-9.\[\]*]+\[\.\](dll|exe|html)$", name));

        var leftOut = new Regex("^(" + names + ")$");
        Assert.Matches(leftOut, "mscordaccore_amd64_amd64_10.0.1626.6109.dll");
        Assert.Matches(leftOut, "Microsoft.DiaSymReader.Native.arm64.dll");
        Assert.Matches(leftOut, "Microsoft.Web.WebView2.Core.dll");
        foreach (var needed in new[]
                 {
                     "coreclr.dll", "clrjit.dll", "hostfxr.dll", "hostpolicy.dll", "mscorrc.dll", "Microsoft.WindowsAppRuntime.dll", "Microsoft.ui.xaml.dll",
                     "Microsoft.UI.Xaml.Controls.dll", "WinUIEdit.dll", "jf_ffi.dll", "Jellyfesh.dll", "RestartAgent.exe",
                 })
        {
            Assert.DoesNotMatch(leftOut, needed);
        }
    }

    private static string Read(params string[] path) => File.ReadAllText(Contract.PathOf(["platforms", "windows", .. path]));
}
