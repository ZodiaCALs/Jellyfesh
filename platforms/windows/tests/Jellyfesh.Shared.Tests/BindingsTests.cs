using System.Reflection;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using Jellyfesh.Tests.Support;
using Jellyfesh.ViewModels;
using Xunit;

namespace Jellyfesh.Tests;

/// <summary>
/// What the app's x:Bind functions are given (read as text here; the XAML compiler runs only on Windows).
/// </summary>
public partial class BindingsTests
{
    /// <summary>
    /// The code the XAML compiler makes does not call a function again when its argument becomes null, nor for a
    /// recycled row whose item has null there: "Press the keys…" went and its line stayed, empty. So a value
    /// that a function shows or words is never null: an empty string, or a bool beside it.
    /// </summary>
    [Fact]
    public void No_function_in_XAML_is_given_what_may_be_null()
    {
        var checks = 0;
        var may = new List<string>();
        foreach (var (file, element) in AppXaml.Elements())
        {
            foreach (var attribute in element.Attributes())
            {
                foreach (Match call in Function().Matches(attribute.Value))
                {
                    foreach (var argument in call.Groups["arguments"].Value.Split(',', StringSplitOptions.TrimEntries).Where(a => Path().IsMatch(a)))
                    {
                        if (MayBeNull(file, element, argument) is not { } nullable)
                        {
                            continue;
                        }

                        checks++;
                        if (nullable)
                        {
                            may.Add($"{file}: {AppXaml.Describe(element)}, {attribute.Name.LocalName}: {attribute.Value}");
                        }
                    }
                }
            }
        }

        Assert.True(may.Count == 0, string.Join('\n', may));
        Assert.True(checks > 300, $"only {checks} arguments were looked at");
    }

    /// <summary>Whether the last step of a path may be null; null for a path whose types are not the view models'.</summary>
    private static bool? MayBeNull(string file, XElement element, string path)
    {
        var steps = path.Split('.');
        var template = element.Ancestors().FirstOrDefault(a => a.Name.LocalName == "DataTemplate" && DataType(a) is not null);
        Type? type;
        if (template is not null)
        {
            type = DataType(template);
        }
        else if (Declared(file, steps[0]) is { } declared)
        {
            if (steps.Length == 1)
            {
                return declared.EndsWith('?');
            }

            type = Named("Jellyfesh.ViewModels." + declared.TrimEnd('?')) ?? Named("Jellyfesh.Drawing." + declared.TrimEnd('?'));
            steps = steps[1..];
        }
        else
        {
            return null;
        }

        PropertyInfo? property = null;
        foreach (var step in steps)
        {
            property = type?.GetProperty(step);
            type = property?.PropertyType;
        }

        return property is null ? null
            : property.PropertyType.IsValueType ? Nullable.GetUnderlyingType(property.PropertyType) is not null
            : new NullabilityInfoContext().Create(property).ReadState == NullabilityState.Nullable;
    }

    /// <summary>A template's x:DataType, when it is one of the view models'.</summary>
    private static Type? DataType(XElement template)
    {
        var name = (string?)template.Attribute(XName.Get("DataType", "http://schemas.microsoft.com/winfx/2006/xaml"));
        return name?.Split(':') is [var prefix, var type] && template.GetNamespaceOfPrefix(prefix) is { } space && space.NamespaceName.StartsWith("using:", StringComparison.Ordinal)
            ? Named(space.NamespaceName["using:".Length..] + "." + type)
            : null;
    }

    private static Type? Named(string name) => typeof(AppViewModel).Assembly.GetType(name);

    /// <summary>The type a view's own property is declared with, in the C# beside its XAML.</summary>
    private static string? Declared(string file, string property)
    {
        var code = System.IO.Path.Combine(AppXaml.Folder, file + ".cs");
        return File.Exists(code) && Regex.Match(File.ReadAllText(code), $@"^\s*(?:public|internal|private) (?:static )?([\w.]+\??) {property}\b\s*(?:=>|\{{|$)", RegexOptions.Multiline | RegexOptions.CultureInvariant) is { Success: true } found
            ? found.Groups[1].Value.Split('.')[^1]
            : null;
    }

    [GeneratedRegex(@"\{x:Bind [\w:.]+\((?<arguments>[^)]*)\)")]
    private static partial Regex Function();

    [GeneratedRegex(@"^[A-Za-z_][\w.]*$")]
    private static partial Regex Path();
}
