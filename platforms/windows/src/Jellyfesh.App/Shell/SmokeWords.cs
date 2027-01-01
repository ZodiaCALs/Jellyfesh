using System.Diagnostics;
using System.Globalization;
using System.Security;
using System.Text;
using Jellyfesh.App.Views;
using Jellyfesh.Core;

namespace Jellyfesh.App.Shell;

/// <summary>
/// The smoke test's look at words that light one by one (docs/ui.md, "The lyrics' menu, and words one by one"), in a song of
/// its own: thirteen seconds of many short words, for what the lyrics cost while they are sung, then a line each in Latin,
/// Chinese, Japanese and Korean with a long note in it. Every word of it is made up, and the song is silence.
/// </summary>
internal sealed class SmokeWords(MainWindow window)
{
    private const string Title = "One after Another";
    private const int Seconds = 42;

    /// <summary>
    /// The lines: when each begins, its words with their length in ms (<c>|</c> before a word that joins the one before it),
    /// and what stands under it.
    /// </summary>
    private static readonly (int From, string Words, string? Translation, string? Romanization)[] Lines =
    [
        (1000, "Now:250 every:350 word:300 of:200 this:300 comes:350 quickly:450 as:200 we:250 hurry:400 on:300 the:200 road:400 tonight:600", "现在每个字都来得很快", null),
        (5900, "Some:300 words:350 are:250 long:400 and:200 others:400 short:350 and:200 all:300 of:200 them:300 light:400 one:300 by:250 one:500", "有的字长，有的字短", null),
        (11000, "And:250 when:300 the:200 line:400 is:250 over:450 then:300 the:200 next:350 one:300 comes:400 along:600", "一行结束，下一行就来了", null),
        (16000, "Hold:400 on:300 to:250 the:250 light:1800", "抓住那道光", null),
        (20500, "我们:500 |在:300 |月光:600 |下:300 |慢:1400 |慢:400 |走:600", "We walk slowly in the moonlight", null),
        (26000, "夜:400 |の:300 |海:1300 |を:300 |見て:600 |いた:800", "晚上我看着大海", "yoru no umi wo mite ita"),
        (31500, "천천히:700 걸어:1500 가요:600 우리:700", "Let us walk slowly", null),
        (36500, "Good:400 night:1200", null, null),
    ];

    private static Drawing.LyricsPresenter Presenter => AppHost.App.Lyrics;

    /// <summary>What the lyrics cost in the Lyrics pane while many short words are sung, and while the same line stands still (docs/windows.md, "What the lyrics cost").</summary>
    public async Task MeasureAsync()
    {
        await PlayAsync();
        window.OpenNowPlaying(NowPlayingPanel.Lyrics);
        await Task.Delay(1500);
        AppHost.App.Player.SeekToUs(1_000_000);
        await Task.Delay(500);
        var sung = await CostAsync(12);
        AppHost.Services.Send(new CoreCommand.Pause());
        await SmokeTest.UntilAsync(() => !AppHost.App.Player.IsPlaying, "the song pauses");
        await Task.Delay(700);
        var still = await CostAsync(4);
        AppLog.Write(string.Create(CultureInfo.InvariantCulture,
            $"timing: the lyrics while they are sung, word by word: {sung.All:F1} % of a processor, the window's thread {sung.Window:F1} %; paused {still.All:F1} % and {still.Window:F1} %"));
        window.CloseNowPlaying();
        await Task.Delay(600);
    }

    /// <summary>Puts the song into the library and plays it, with Windows' animations on.</summary>
    public static async Task PlayAsync()
    {
        if (SmokeDesktop.IsThere)
        {
            SmokeDesktop.Animate(); // CI's machine has them off, and words light one by one only with them
        }

        AppHost.App.SetSystemPreferences(isDark: false, standsStill: false);
        AppHost.Services.Send(new CoreCommand.AddRoot(await Task.Run(Write)));
        Album? album = null;
        await SmokeTest.UntilAsync(() => (album = AppHost.Services.Core.Albums(0, 500).FirstOrDefault(a => a.Title == Title)) is not null, "the song with many words is read", 20);
        AppHost.Services.Send(new CoreCommand.PlayCollection(new Collection.Album(album!.Id), 0, false));
        await SmokeTest.UntilAsync(() => AppHost.App.Player.IsPlaying && Presenter.IsSynced && Presenter.Lines.Count == Lines.Length, "the song with many words plays", 15);
    }

    /// <summary>How much of one processor the app takes, and the window's thread alone, over some seconds.</summary>
    private static async Task<(double All, double Window)> CostAsync(int seconds)
    {
        GC.Collect();
        using var process = Process.GetCurrentProcess();
        var (all, thread, started) = (process.TotalProcessorTime, SmokeScroll.BusyMs, Stopwatch.GetTimestamp());
        await Task.Delay(TimeSpan.FromSeconds(seconds));
        process.Refresh();
        var took = Timing.Since(started);
        return ((process.TotalProcessorTime - all).TotalMilliseconds / took * 100, (SmokeScroll.BusyMs - thread) / took * 100);
    }

    /// <summary>Writes the song and its lyrics, which have the same name beside it, and returns their folder; from any thread.</summary>
    private static string Write()
    {
        var folder = Path.Combine(Path.GetTempPath(), "jellyfesh-smoke-words");
        Directory.CreateDirectory(folder);
        File.WriteAllBytes(Path.Combine(folder, "cover.png"), SmokeLibrary.Cover(3));
        File.WriteAllBytes(Path.Combine(folder, "01.wav"), SmokeLibrary.Song("Word after Word", "Jellyfesh", Title, 1, 2026, Seconds));
        File.WriteAllText(Path.Combine(folder, "01.ttml"), Lyrics(), new UTF8Encoding(false));
        return folder;
    }

    private static string Lyrics()
    {
        var text = new StringBuilder();
        text.Append("<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" itunes:timing=\"Word\"><body><div>");
        foreach (var (from, words, translation, romanization) in Lines)
        {
            var at = from;
            var line = new StringBuilder();
            foreach (var word in words.Split(' '))
            {
                var joins = word[0] == '|';
                var (sung, length) = (word.Trim('|').Split(':')[0], int.Parse(word.Split(':')[1], CultureInfo.InvariantCulture));
                line.Append(line.Length == 0 || joins ? string.Empty : " ").Append(CultureInfo.InvariantCulture, $"<span begin=\"{Time(at)}\" end=\"{Time(at + length)}\">{SecurityElement.Escape(sung)}</span>");
                at += length;
            }

            text.Append(CultureInfo.InvariantCulture, $"<p begin=\"{Time(from)}\" end=\"{Time(at)}\">{line}");
            if (translation is not null)
            {
                text.Append(CultureInfo.InvariantCulture, $"<span ttm:role=\"x-translation\" xml:lang=\"{(translation[0] > 0x2E80 ? "zh-Hans" : "en")}\">{translation}</span>");
            }

            if (romanization is not null)
            {
                text.Append(CultureInfo.InvariantCulture, $"<span ttm:role=\"x-roman\" xml:lang=\"ja-Latn\">{romanization}</span>");
            }

            text.Append("</p>");
        }

        return text.Append("</div></body></tt>").ToString();

        static string Time(int ms) => string.Create(CultureInfo.InvariantCulture, $"{ms / 1000.0:F3}");
    }
}
