using Jellyfesh.Core;
using Jellyfesh.Formatting;
using Jellyfesh.Interop;
using Jellyfesh.Services;
using Jellyfesh.ViewModels;

namespace Jellyfesh.Tests.Support;

/// <summary>Answers platform questions from fields and records what was asked.</summary>
internal sealed class FakePlatform : IShellPlatform
{
    public string? Folder { get; set; } = "/music/new";

    public string? File { get; set; } = "/downloads/plugin.jfpkg";

    public string? SavePath { get; set; } = "/tmp/list.m3u8";

    /// <summary>What Open Files… picks.</summary>
    public List<string> Files { get; } = [];

    public bool Confirm { get; set; } = true;

    public string? Prompt { get; set; } = "Road trip";

    public List<string> Opened { get; } = [];

    public List<string> Copied { get; } = [];

    public List<string> Confirmations { get; } = [];

    /// <summary>The (title, body, primary) of each confirmation, in order.</summary>
    public List<(string Title, string Body, string Primary)> Asked { get; } = [];

    public List<string> Shown { get; } = [];

    public Task<string?> PickFolderAsync() => Task.FromResult(Folder);

    public Task<string?> PickFileAsync(IReadOnlyList<string> extensions) => Task.FromResult(File);

    public Task<IReadOnlyList<string>> PickFilesAsync(IReadOnlyList<string> extensions) => Task.FromResult<IReadOnlyList<string>>([.. Files]);

    public List<IReadOnlyList<string>> SaveTypes { get; } = [];

    public Task<string?> PickSaveFileAsync(string suggestedName, IReadOnlyList<string> extensions)
    {
        SaveTypes.Add(extensions);
        return Task.FromResult(SavePath);
    }

    public void OpenUrl(string url) => Opened.Add(url);

    public void ShowInExplorer(string path) => Shown.Add(path);

    public void CopyText(string text) => Copied.Add(text);

    /// <summary>How many times Restart Now was pressed.</summary>
    public int Restarts { get; private set; }

    public void Restart() => Restarts++;

    public Task<bool> ConfirmAsync(string title, string body, string primary, string secondary, bool deletes = true)
    {
        Confirmations.Add(title);
        Asked.Add((title, body, primary));
        return Task.FromResult(Confirm);
    }

    public Task<string?> PromptTextAsync(string title, string initial, string primary) => Task.FromResult(Prompt);

    /// <summary>The Download sheet's answer: true for Download.</summary>
    public bool DownloadSheetAnswer { get; set; } = true;

    /// <summary>What the person changes in the Download sheet before answering.</summary>
    public Action<DownloadSheetViewModel>? InDownloadSheet { get; set; }

    /// <summary>The Download sheets shown, in order.</summary>
    public List<DownloadSheetViewModel> DownloadSheets { get; } = [];

    public Task<bool> ShowDownloadSheetAsync(DownloadSheetViewModel sheet)
    {
        DownloadSheets.Add(sheet);
        InDownloadSheet?.Invoke(sheet);
        return Task.FromResult(DownloadSheetAnswer);
    }
}

/// <summary>
/// An AppViewModel over a FakeCore, with a dispatcher, clock and timer the test drives. All of it runs on the test's own
/// thread, as it runs on the UI thread in the app: queries are answered where they are asked, and the slices' changes
/// come when the test runs <see cref="Ui"/>.
/// </summary>
internal sealed class AppHarness : IDisposable
{
    public AppHarness(ILocalizer? localizer = null, DevicePreferences? device = null)
    {
        App = new AppViewModel(Core, Ui, localizer ?? KeyLocalizer.Instance, Platform, PortDrawingTime.Instance, Clock, Timer, device: device);
        App.Services.Background = new HereScheduler();
        App.Player.NextAfter = Timeout.InfiniteTimeSpan; // nothing of a test goes on by itself
    }

    public FakeCore Core { get; } = new();

    public QueueDispatcher Ui { get; } = new();

    public FakePlatform Platform { get; } = new();

    public ManualClock Clock { get; } = new();

    public ManualTimer Timer { get; } = new();

    public AppViewModel App { get; }

    public ShellServices S => App.Services;

    public AppHarness Started()
    {
        App.Start();
        Ui.RunAll();
        return this;
    }

    /// <summary>Emits events and applies them as the UI thread would.</summary>
    public void Emit(params CoreEvent[] events)
    {
        foreach (var e in events)
        {
            Core.Emit(e);
        }

        Ui.RunAll();
    }

    public void Dispose()
    {
    }

    /// <summary>Runs a task at once, on the thread that starts it.</summary>
    private sealed class HereScheduler : TaskScheduler
    {
        protected override void QueueTask(Task task) => TryExecuteTask(task);

        protected override bool TryExecuteTaskInline(Task task, bool taskWasPreviouslyQueued) => TryExecuteTask(task);

        protected override IEnumerable<Task> GetScheduledTasks() => [];
    }
}
