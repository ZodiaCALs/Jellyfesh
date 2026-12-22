using System.Text.Json;
using Jellyfesh.Appearance;
using Jellyfesh.Core;
using Jellyfesh.Drawing;
using Jellyfesh.Interop;
using Jellyfesh.Settings;
using Jellyfesh.Tests.Support;
using Xunit;
using F = Jellyfesh.Ffi;

namespace Jellyfesh.Tests;

/// <summary>
/// Customize looks (ADR-0039): glass styles on acrylic, the Fluid backdrop (Pro) and its motion,
/// and Typeface's installed fonts, as the core sends them (tests/contract/ffi-types.json).
/// </summary>
public class CustomizeLooksTests
{
    private static F.LookSnapshot CustomLook()
    {
        using var contract = Contract.Read("ffi-types.json");
        return contract.RootElement.GetProperty("samples").EnumerateArray()
            .Where(s => s.GetProperty("name").GetString() == "Event")
            .Select(s => s.GetProperty("json"))
            .Where(j => j.GetProperty("type").GetString() == "Look")
            .Select(j => Assert.IsType<F.Event.Look>(j.Deserialize(F.JellyfeshJsonContext.Default.Event)).Snapshot)
            .Single(l => l.Customized);
    }

    [Fact]
    public void The_look_carries_the_font_the_glass_style_and_the_fluid_backdrop()
    {
        var ffi = CustomLook();
        var look = FfiMapping.ToModel(ffi);
        Assert.Equal(ffi.FontFamily, look.FontFamily);
        Assert.Equal(GlassStyle.Smoked, look.GlassStyle);
        Assert.Equal("glass-styles.smoke", look.Recipe.Tint);
        Assert.Equal(NowPlayingBackground.Fluid, look.Backdrop);
        var spec = Assert.IsType<FluidSpec>(look.Fluid);
        Assert.Equal(FluidMotion.Lively, spec.Motion);
        Assert.Equal(ffi.Fluid!.Glows.Count, spec.Glows.Count);

        // The formula the compositor runs is the core's: its path samples it at eight times.
        for (var g = 0; g < spec.Glows.Count; g++)
        {
            var glow = spec.Glows[g];
            var path = ffi.Fluid.Glows[g].Path;
            for (var k = 0; k < path.Count; k++)
            {
                var (dx, dy, scale) = FluidField.At(glow, glow.PeriodMs * k / (double)path.Count);
                Assert.Equal(path[k].Dx, dx, 4);
                Assert.Equal(path[k].Dy, dy, 4);
                Assert.Equal(path[k].Scale, scale, 4);
            }
        }
    }

    [Fact]
    public void A_glass_style_scales_the_tint_and_brings_its_own_colour()
    {
        var palette = FallbackTheme.Value.Light;
        var grade = palette["glass.tint-mist"]!.Value;
        Assert.Equal(grade, GlassStyles.Tint(grade, GlassRecipe.Standard, palette));

        var smoked = new GlassRecipe(1.1f, 1.15f, 0.8f, "glass-styles.smoke", 0);
        var tint = GlassStyles.Tint(grade, smoked, palette);
        var smoke = palette["glass-styles.smoke"]!.Value;
        Assert.Equal((smoke.R, smoke.G, smoke.B), (tint.R, tint.G, tint.B));
        Assert.Equal((byte)Math.Round(Math.Min(1, grade.A / 255f * 1.1f) * 255), tint.A);

        Assert.Equal(0.231f, GlassStyles.StyledAlpha(0.42f, new GlassRecipe(0.55f, 0.5f, 1.5f, null, -1)), 3);
        Assert.Equal(1f, GlassStyles.StyledAlpha(0.8f, new GlassRecipe(1.45f, 1.25f, 1.1f, "glass-styles.milk", 2)));
        Assert.Equal(0f, GlassStyles.StyledAlpha(float.NaN, GlassRecipe.Standard));
        Assert.False(GlassStyles.NeedsPro(GlassStyle.Standard));
        Assert.All(GlassStyles.All.Skip(1), s => Assert.True(GlassStyles.NeedsPro(s)));
    }

    [Fact]
    public void Fluid_shows_only_while_the_core_draws_it()
    {
        var settings = NowPlayingBackdrops.Choose(AppSettings.Default, NowPlayingBackground.Fluid);
        Assert.Equal(BackdropStyle.Artwork, settings.Style);
        var theme = new ThemeState(1, 250, true, FallbackTheme.Value.Light, FallbackTheme.Value.Dark, "/b-light.png", "/b-dark.png");
        // Pro off: the core draws Artwork in Fluid's place.
        Assert.Equal(NowPlayingBackground.Artwork, NowPlayingBackdrops.Drawn(settings, LookState.Default));
        Assert.Equal("/b-light.png", NowPlayingBackdrops.PathFor(settings, theme, Core.Appearance.Light, LookState.Default));
        var spec = new FluidSpec(FluidMotion.Calm, [new FluidGlow(1, 0.2f, 0.22f, 0.62f, 56_000, 0.06f, 0.045f, 0.06f, 0f, 0.6f)]);
        var drawn = LookState.Default with { Backdrop = NowPlayingBackground.Fluid, Fluid = spec };
        Assert.Equal(NowPlayingBackground.Fluid, NowPlayingBackdrops.Drawn(settings, drawn));
        Assert.Null(NowPlayingBackdrops.PathFor(settings, theme, Core.Appearance.Light, drawn)); // the glows over the field
        Assert.True(NowPlayingBackdrops.NeedsPro(NowPlayingBackground.Fluid));

        // An older core sends no colours: the field's sky and aurora stand in.
        var colours = FluidField.Colors(theme, FallbackTheme.Value.Light, Core.Appearance.Light);
        Assert.Equal(FallbackTheme.Value.Light["field.sky"], colours[0]);
        var cored = theme with { FluidLight = [new Rgba(1, 2, 3, 255), new Rgba(4, 5, 6, 255), new Rgba(7, 8, 9, 255), new Rgba(10, 11, 12, 255)] };
        Assert.Equal(new Rgba(1, 2, 3, 255), FluidField.Colors(cored, FallbackTheme.Value.Light, Core.Appearance.Light)[0]);
    }

    [Fact]
    public void Without_pro_fluid_and_the_glass_styles_are_tried_and_keeping_them_opens_the_pro_sheet()
    {
        using var h = new AppHarness(English.Instance).Started();
        var page = h.App.CreateSettings(_ => null);
        page.Activate();
        var sheets = 0;
        h.App.Pro.SheetRequested += () => sheets++;

        // Chosen without Pro, they are tried on the whole app (ADR-0046): no Pro sheet on choosing.
        page.StyleIndex = 3;
        Assert.Equal(NowPlayingBackground.Fluid, h.Core.LastSent<CoreCommand.TrySettings>().Settings.NowPlayingBackground);
        page.GlassStyleIndex = 3;
        Assert.Equal(GlassStyle.Smoked, h.Core.LastSent<CoreCommand.TrySettings>().Settings.GlassStyle);
        Assert.Equal(0, sheets);
        Assert.True(page.LooksNeedPro); // the badges stay
        Assert.DoesNotContain(h.Core.Sent, c => c is CoreCommand.SetSettings);

        // Fluid Motion shows while the core draws Fluid, tried as it is here.
        Assert.False(page.ShowFluidMotion);
        h.Emit(new CoreEvent.Look(LookState.Default with { Version = 1, Backdrop = NowPlayingBackground.Fluid }));
        Assert.True(page.ShowFluidMotion);
        page.FluidMotionIndex = 0;
        Assert.Equal(FluidMotion.Calm, h.Core.LastSent<CoreCommand.TrySettings>().Settings.FluidMotion);

        // The trial needs Pro: the bar says so, and Keep opens the Pro sheet as it asks the core to keep it.
        h.Emit(new CoreEvent.Trial(new TrialState(1, true, [TrialChange.GlassStyle, TrialChange.Backdrop], null, null, NeedsPro: true, Keeping: false)));
        Assert.True(page.Trial.IsActive);
        Assert.Equal("Keeping it needs Jellyfesh Pro.", page.Trial.Note);
        page.Trial.KeepCommand.Execute(null);
        Assert.Equal(1, sheets);
        Assert.IsType<CoreCommand.KeepTrial>(h.Core.Sent[^1]);
        Assert.Equal(["Standard", "Clear", "Frosted", "Smoked", "Milky", "Deep"], page.GlassStyleNames.Select(n => n.Replace("Glass_", string.Empty, StringComparison.Ordinal)));
    }

    [Fact]
    public void A_font_setting_offers_the_presets_and_the_installed_families()
    {
        const string schema = """
            { "type": "object", "properties": { "typeface": { "type": "string", "format": "font", "title": "Typeface",
              "oneOf": [ { "const": "system", "title": "System" }, { "const": "mono", "title": "Monospaced" } ] } } }
            """;
        var form = PluginSettingsForm.Create(schema, """{ "typeface": "Avenir Next" }""");
        var field = Assert.Single(form.Fields);
        Assert.Equal(SettingFieldKind.Font, field.Kind);
        Assert.Equal(["system", "mono"], field.Choices);
        Assert.Equal("Avenir Next", field.FontTitle);
        field.ChooseFont("mono");
        Assert.Equal("Monospaced", field.FontTitle);
        Assert.Equal("""{"typeface":"mono"}""", form.ToJson());

        var installed = new[] { "Segoe UI", "@MS Gothic", "segoe ui", "Bahnschrift", "", "Serif" };
        Assert.Equal(["Bahnschrift", "Segoe UI", "Serif"], FontChoices.Families(installed));
        Assert.Equal(["Monospaced"], FontChoices.Suggestions(field.Options, installed, "MONO").Select(c => c.Title));
        Assert.Equal(["System", "Monospaced", "Bahnschrift", "Segoe UI", "Serif"], FontChoices.Suggestions(field.Options, installed, string.Empty).Select(c => c.Title));
        Assert.Equal(["Bahnschrift"], FontChoices.Suggestions(field.Options, installed, "bähn").Select(c => c.Value));
        Assert.True(FontChoices.IsMissing("Comic Neue", field.Options, installed));
        Assert.False(FontChoices.IsMissing("SEGOE UI", field.Options, installed));
        Assert.False(FontChoices.IsMissing("mono", field.Options, []));
    }

    [Fact]
    public void The_interface_font_falls_back_to_the_typeface()
    {
        Assert.Equal("Segoe UI Variable Text, Segoe UI", LookRules.FontFamily(LookState.Default));
        var look = LookState.Default with { FontFamily = "Avenir Next", Typeface = Typeface.Serif };
        Assert.Equal("Avenir Next, Georgia", LookRules.FontFamily(look));
        Assert.Equal("Odd Name Here, Segoe UI Variable Text, Segoe UI", LookRules.FontFamily(LookState.Default with { FontFamily = "Odd,Name#Here" }).Replace("  ", " ", StringComparison.Ordinal));
        Assert.Null(FontChoices.ForXaml("   "));
        Assert.Null(FontChoices.ForXaml(new string('a', 129)));
    }
}
