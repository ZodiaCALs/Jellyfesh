using System.Text.Json;
using Jellyfesh.Interop;
using Xunit;
using F = Jellyfesh.Ffi;
using M = Jellyfesh.Core;

namespace Jellyfesh.Tests;

/// <summary>The Proxy setting (docs/proxy.md) between the page and the core.</summary>
public class ProxyMappingTests
{
    [Fact]
    public void The_proxy_reaches_the_core_and_comes_back()
    {
        foreach (var mode in Enum.GetValues<M.ProxyMode>())
        {
            var proxy = new M.ProxySettings(mode, "socks5://127.0.0.1:7891", "someone", HasPassword: true);
            var sent = M.AppSettings.Default with { Proxy = proxy };
            var json = JsonSerializer.Serialize(FfiMapping.ToFfi(new M.CoreCommand.SetSettings(sent)), F.JellyfeshJsonContext.Default.Command);
            Assert.Contains($"\"proxy\":{{\"mode\":\"{mode}\",\"address\":\"socks5://127.0.0.1:7891\",\"name\":\"someone\",\"has_password\":true}}", json, StringComparison.Ordinal);
            var command = Assert.IsType<F.Command.SetSettings>(JsonSerializer.Deserialize(json, F.JellyfeshJsonContext.Default.Command));
            Assert.Equal(proxy, FfiMapping.ToModel(command.Settings).Proxy);
        }
    }

    [Fact]
    public void Settings_without_a_proxy_leave_the_cores_as_it_is()
    {
        Assert.Null(M.AppSettings.Default.Proxy);
        var json = JsonSerializer.Serialize(FfiMapping.ToFfi(new M.CoreCommand.SetSettings(M.AppSettings.Default)), F.JellyfeshJsonContext.Default.Command);
        Assert.DoesNotContain("proxy", json, StringComparison.Ordinal);
    }

    [Fact]
    public void The_password_goes_on_its_own()
    {
        var command = Assert.IsType<F.Command.SetProxyPassword>(FfiMapping.ToFfi(new M.CoreCommand.SetProxyPassword("invented")));
        Assert.Equal("invented", command.Password);
    }
}
