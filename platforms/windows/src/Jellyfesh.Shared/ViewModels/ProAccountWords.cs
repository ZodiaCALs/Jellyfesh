using Jellyfesh.Core;
using Jellyfesh.Formatting;

namespace Jellyfesh.ViewModels;

/// <summary>A device an account is signed in on, as a row says it.</summary>
/// <param name="Id">For the commands, never shown.</param>
/// <param name="Icon">The glyph's name in Styles/Controls.xaml.</param>
/// <param name="Name">"Surface Laptop 5 · Windows 11".</param>
/// <param name="Detail">"Jellyfesh 0.2.0 · last used 3 days ago", or "This Device".</param>
public sealed record AccountDeviceRow(string Id, string Icon, string Name, string Detail, bool IsThisDevice);

/// <summary>
/// What the app says of a Jellyfesh Pro account (ADR-0057): the tables of docs/accounts.md, the line for the account, why
/// something failed, and a device's two lines.
/// </summary>
public static partial class ProWords
{
    /// <summary>Who is signed in, and how its Pro stands.</summary>
    public static string AccountLine(ProAccount account, ILocalizer l, DateTimeOffset now, TimeZoneInfo zone) => account.State switch
    {
        AccountState.On when SameDay(account.CheckedAtMs, now, zone) => l.Format("Account_OnToday", account.Name),
        AccountState.On => l.Format("Account_On", account.Name, Date(account.CheckedAtMs, l, zone)),
        AccountState.NoPro => l.Format("Account_NoPro", account.Name),
        AccountState.Checking => l.Get("Account_Checking"),
        AccountState.Unchecked => l.Format("Account_Unchecked", Date(account.UntilMs ?? account.CheckedAtMs, l, zone)),
        AccountState.Paused => l.Get(account.Problem switch
        {
            CodeProblem.Unavailable => "Account_PausedUnavailable",
            CodeProblem.Invalid => "Account_PausedInvalid",
            _ => "Account_PausedOffline",
        }),
        AccountState.Expired => l.Format("Account_Ended", account.Name, Date((account.ExpiresMs ?? account.CheckedAtMs + 1) - 1, l, zone)),
        _ => l.Format("Account_SignedOut", account.Name),
    };

    /// <summary>"Pro of this account works until {date}.", the day of the last moment it works; null without an end, and when it is over.</summary>
    public static string? AccountEnd(ProAccount account, ILocalizer l, TimeZoneInfo zone) =>
        account is { ExpiresMs: { } expires, State: AccountState.On or AccountState.Unchecked } ? l.Format("Account_WorksUntil", Date(expires - 1, l, zone)) : null;

    /// <summary>Why Check Again brought nothing for an account without Pro, or whose Pro ended; null otherwise.</summary>
    public static string? AccountProblem(ProAccount account, ILocalizer l) =>
        account is { Problem: { } problem, State: AccountState.NoPro or AccountState.Expired }
            ? AccountErrorText(problem switch { CodeProblem.Unavailable => AccountError.Unavailable, CodeProblem.Invalid => AccountError.Invalid, _ => AccountError.Offline }, l)
            : null;

    /// <summary>Why something with accounts failed.</summary>
    /// <param name="devices">With Limit: how many devices the account is signed in on.</param>
    /// <param name="waitMs">With TooManyTries: how long the server wants to be left alone.</param>
    public static string AccountErrorText(AccountError error, ILocalizer l, int devices = 0, long? waitMs = null) => error switch
    {
        AccountError.Name => l.Get("Account_ErrorName"),
        AccountError.Password => l.Get("Account_ErrorPassword"),
        AccountError.Wrong => l.Get("Account_ErrorWrong"),
        AccountError.Taken => l.Get("Account_ErrorTaken"),
        AccountError.Closed => l.Get("Account_ErrorClosed"),
        AccountError.CodeNeeded => l.Get("Account_ErrorCodeNeeded"),
        AccountError.CodeInvalid => l.Get("Account_ErrorCodeInvalid"),
        AccountError.CodeTaken => l.Get("Code_Taken"),
        AccountError.Limit => l.Format("Account_Limit", devices.ToString(l.Culture)),
        AccountError.Blocked => l.Get("Account_ErrorBlocked"),
        AccountError.TooManyTries => l.Plural("Account_ErrorTries", Math.Max(1, ((waitMs ?? 0) + 59_999) / 60_000)),
        AccountError.Full => l.Get("Account_ErrorFull"),
        AccountError.NoServer => l.Get("Account_ErrorNoServer"),
        AccountError.Unavailable => l.Get("Account_ErrorUnavailable"),
        AccountError.Invalid => l.Get("Account_ErrorInvalid"),
        _ => l.Get("Account_ErrorOffline"),
    };

    /// <summary>What the slice says went wrong with an account last, or null.</summary>
    internal static string? AccountErrorText(ProState state, ILocalizer l) =>
        state.AccountError is { } error ? AccountErrorText(error, l, state.AccountDevices?.Count ?? 0, state.AccountWaitMs) : null;

    /// <summary>"Devices (2 of 3)", or Devices while any number may be signed in.</summary>
    /// <param name="listed">How many are listed, once they are.</param>
    public static string DevicesTitle(ProAccount account, int? listed, ILocalizer l) =>
        account.Limit is { } limit ? l.Format("Account_Devices", (listed ?? (int)account.Devices).ToString(l.Culture), limit.ToString(l.Culture)) : l.Get("Account_DevicesAny");

    /// <summary>The devices as rows, this one first, then as the core lists them: the last used first.</summary>
    public static IReadOnlyList<AccountDeviceRow> DeviceRows(IReadOnlyList<AccountDevice>? devices, ILocalizer l, DateTimeOffset now) =>
        devices is null ? [] : [.. devices.OrderBy(d => d.ThisDevice ? 0 : 1).Select(d => DeviceRow(d, l, now))];

    private static AccountDeviceRow DeviceRow(AccountDevice device, ILocalizer l, DateTimeOffset now)
    {
        // What is known of it; an old one may have told nothing but its system's name.
        var name = string.Join(" · ", new[] { device.Model, device.Os }.Where(part => part.Length > 0));
        var used = CommentsViewModel.Age(now.ToUnixTimeMilliseconds() - device.LastMs, l, "Account_JustNow");
        return new AccountDeviceRow(
            device.Id,
            device.Platform switch { "android" => "IconDevicePhone", "web" => "IconGlobe", _ => "IconDeviceComputer" },
            name.Length > 0 ? name : SystemName(device.Platform),
            device.ThisDevice ? l.Get("Account_ThisDevice") : l.Format("Account_DeviceUse", device.App, used).Replace("  ", " ", StringComparison.Ordinal),
            device.ThisDevice);
    }

    private static string SystemName(string platform) => platform switch
    {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "android" => "Android",
        "web" => "Jellyfesh Web",
        _ => platform,
    };
}
