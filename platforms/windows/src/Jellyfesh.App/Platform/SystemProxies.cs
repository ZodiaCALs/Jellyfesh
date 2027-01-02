using System.Net.Http;

namespace Jellyfesh.App.Platform;

/// <summary>
/// Which proxy Windows has for an address (docs/proxy.md), for the core to ask while the Proxy setting is System. .NET
/// reads Windows' own settings, runs a setup script or the one the network offers, and notices changes.
/// </summary>
internal static class SystemProxies
{
    /// <summary>The proxies for a scheme, a host and a port, none for a direct way. From the core's threads; the first question may take seconds (the script is fetched).</summary>
    public static IReadOnlyList<string> For(string url)
    {
        var address = new Uri(url);
        return HttpClient.DefaultProxy.GetProxy(address) is { } proxy && proxy != address ? [proxy.ToString()] : [];
    }
}
