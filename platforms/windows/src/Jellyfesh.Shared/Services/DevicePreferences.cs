using System.Text.Json;

namespace Jellyfesh.Services;

/// <summary>
/// Choices kept on this device beside the core's settings, for what the core does not hold yet
/// (docs/ui.md, v0.0.10: the Panel Material until Settings.panel_material). One small JSON object
/// of strings in a file; without a file (tests) they live in memory. It never throws: a missing or
/// broken file reads as empty, and a write that fails keeps the value for this run.
/// </summary>
public sealed class DevicePreferences
{
    private readonly string? _path;
    private readonly Dictionary<string, string> _values;
    private readonly object _gate = new();

    /// <param name="path">The file, or null to keep the choices in memory.</param>
    public DevicePreferences(string? path)
    {
        _path = path;
        _values = Read(path);
    }

    /// <summary>A choice changed (its key), on the thread that changed it.</summary>
    public event Action<string>? Changed;

    public string? Get(string key)
    {
        lock (_gate)
        {
            return _values.TryGetValue(key, out var value) ? value : null;
        }
    }

    /// <summary>Keeps <paramref name="value"/> for <paramref name="key"/> (null forgets it) and writes the file.</summary>
    public void Set(string key, string? value)
    {
        lock (_gate)
        {
            var same = _values.TryGetValue(key, out var old) ? old == value : value is null;
            if (same)
            {
                return;
            }

            if (value is null)
            {
                _values.Remove(key);
            }
            else
            {
                _values[key] = value;
            }

            Write();
        }

        Changed?.Invoke(key);
    }

    private static Dictionary<string, string> Read(string? path)
    {
        var values = new Dictionary<string, string>(StringComparer.Ordinal);
        try
        {
            if (path is null || !File.Exists(path))
            {
                return values;
            }

            using var json = JsonDocument.Parse(File.ReadAllBytes(path));
            if (json.RootElement.ValueKind != JsonValueKind.Object)
            {
                return values;
            }

            foreach (var property in json.RootElement.EnumerateObject())
            {
                if (property.Value.ValueKind == JsonValueKind.String && property.Value.GetString() is { } value)
                {
                    values[property.Name] = value;
                }
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
        {
            System.Diagnostics.Debug.WriteLine($"device preferences {path}: {e.Message}");
        }

        return values;
    }

    private void Write()
    {
        if (_path is null)
        {
            return;
        }

        try
        {
            using var buffer = new MemoryStream();
            using (var writer = new Utf8JsonWriter(buffer, new JsonWriterOptions { Indented = true }))
            {
                writer.WriteStartObject();
                foreach (var (key, value) in _values.OrderBy(p => p.Key, StringComparer.Ordinal))
                {
                    writer.WriteString(key, value);
                }

                writer.WriteEndObject();
            }

            // Nothing left to keep: the file goes.
            if (_values.Count == 0)
            {
                if (File.Exists(_path))
                {
                    File.Delete(_path);
                }

                return;
            }

            if (Path.GetDirectoryName(_path) is { Length: > 0 } folder)
            {
                Directory.CreateDirectory(folder);
            }

            // Written beside it, then moved over it, so a crash never leaves half a file.
            var temporary = _path + ".tmp";
            File.WriteAllBytes(temporary, buffer.ToArray());
            File.Move(temporary, _path, overwrite: true);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            System.Diagnostics.Debug.WriteLine($"device preferences {_path}: {e.Message}");
        }
    }
}
