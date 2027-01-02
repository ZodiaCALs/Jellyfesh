using System.Buffers.Binary;
using System.IO.Compression;
using System.Text;
using Jellyfesh.Core;

namespace Jellyfesh.App.Shell;

/// <summary>
/// A long library for the smoke test's scrolling (SmokeScroll): thousands of invented songs, each a moment of
/// silence in a WAV file with its tags (RIFF INFO, which the core reads), in albums that have a cover each. A
/// third of the names are Japanese, Chinese or Korean, as in many a real library: text in another face costs more.
/// </summary>
internal static class SmokeLibrary
{
    private const int Albums = 250;
    private const int SongsInEach = 12;
    private const int CoverSide = 256;

    private static readonly string[] First =
    [
        "Quiet", "Slow", "Paper", "Glass", "Northern", "Half", "Borrowed", "Silver", "Last", "Open", "静かな", "遠い", "青い", "慢慢的", "遠方的", "安静的", "느린", "푸른",
    ];

    private static readonly string[] Second =
    [
        "Harbour", "Lanterns", "Weather", "Staircase", "Orchard", "Signal", "Tide", "Window", "Letters to the Coast", "Morning on the Long Road Home", "港", "灯り", "海岸線", "灯塔", "夜航船", "雨季", "바다", "편지",
    ];

    /// <summary>How many songs there are.</summary>
    public static int Count => Albums * SongsInEach;

    /// <summary>Writes the files and returns their folder; from any thread.</summary>
    public static string Write()
    {
        var root = Path.Combine(Path.GetTempPath(), "jellyfesh-smoke-songs");
        Parallel.For(0, Albums, album =>
        {
            var (title, artist) = (Name(album * 7, album), Name((album / 3 * 5) + 2, album / 3));
            var folder = Path.Combine(root, $"{album / 3:000}", $"{album:000}");
            Directory.CreateDirectory(folder);
            File.WriteAllBytes(Path.Combine(folder, "cover.png"), Cover(album));
            for (var song = 0; song < SongsInEach; song++)
            {
                File.WriteAllBytes(Path.Combine(folder, $"{song + 1:00}.wav"), Song(Name((album * 31) + (song * 11), song), artist, title, song + 1, 1990 + (album % 36)));
            }
        });
        return root;
    }

    /// <summary>A source whose liked songs are as many, as the core would say them, without covers, which would have to be fetched.</summary>
    public static SourceLibraryState LikedSongs()
    {
        const string plugin = "smoke.test.source";
        var songs = Enumerable.Range(0, Count).Select(i =>
        {
            var (id, title, artist, album) = ($"{i}", Name(i * 31, i), Name(i / 36 * 5, i / 36), Name(i / 12 * 7, i / 12));
            var song = new TrackRef.Source(new SourceTrack(plugin, id, title, artist, album, 184_000, null, null));
            return new SourceLibraryEntry(new SourceItem(plugin, ItemKind.Track, id, title, artist, album, 184_000, null, true, null, song, []), true, true);
        }).ToList();
        return new SourceLibraryState(1, [new SourceLibrary(plugin, "Smoke Test", null, [new SourceLibraryList(SourceLibraryPart.LikedSongs, songs, (uint)Count, null, null, false, null)])]);
    }

    private static string Name(int seed, int number) => $"{First[seed % First.Length]} {Second[seed / First.Length % Second.Length]} {number + 1}";

    /// <summary>A song of silence with its tags; a fifth of a second long unless it says how many.</summary>
    internal static byte[] Song(string title, string artist, string album, int track, int year, double seconds = 0.2)
    {
        var info = new MemoryStream();
        info.Write("INFO"u8);
        foreach (var (id, value) in new[] { ("INAM", title), ("IART", artist), ("IPRD", album), ("IPRT", $"{track}"), ("ICRD", $"{year}") })
        {
            Chunk(info, id, Encoding.UTF8.GetBytes(value + "\0"));
        }

        var all = new MemoryStream();
        all.Write("WAVE"u8);
        Chunk(all, "fmt ", [1, 0, 1, 0, 0x40, 0x1F, 0, 0, 0x40, 0x1F, 0, 0, 1, 0, 8, 0]); // one channel of 8 bits, 8,000 a second
        var silence = new byte[(int)(8000 * seconds)];
        Array.Fill(silence, (byte)128);
        Chunk(all, "data", silence);
        Chunk(all, "LIST", info.ToArray());
        var file = new MemoryStream();
        Chunk(file, "RIFF", all.ToArray());
        return file.ToArray();
    }

    private static void Chunk(MemoryStream into, string id, ReadOnlySpan<byte> data)
    {
        Span<byte> length = stackalloc byte[4];
        BinaryPrimitives.WriteInt32LittleEndian(length, data.Length);
        into.Write(Encoding.ASCII.GetBytes(id));
        into.Write(length);
        into.Write(data);
        if (data.Length % 2 != 0)
        {
            into.WriteByte(0);
        }
    }

    /// <summary>A PNG in two colours of the album's own, one corner to the other.</summary>
    internal static byte[] Cover(int album)
    {
        var rows = new byte[CoverSide * (1 + (CoverSide * 3))];
        var (from, to) = (Colour(album * 47), Colour((album * 47) + 150));
        for (var y = 0; y < CoverSide; y++)
        {
            var row = rows.AsSpan(y * (1 + (CoverSide * 3)) + 1);
            for (var x = 0; x < CoverSide; x++)
            {
                for (var c = 0; c < 3; c++)
                {
                    row[(x * 3) + c] = (byte)(from[c] + ((to[c] - from[c]) * (x + y) / (2 * CoverSide)));
                }
            }
        }

        var data = new MemoryStream();
        using (var packed = new ZLibStream(data, CompressionLevel.Fastest, leaveOpen: true))
        {
            packed.Write(rows);
        }

        var png = new MemoryStream();
        png.Write([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        PngChunk(png, "IHDR", [0, 0, CoverSide >> 8, CoverSide & 255, 0, 0, CoverSide >> 8, CoverSide & 255, 8, 2, 0, 0, 0]);
        PngChunk(png, "IDAT", data.ToArray());
        PngChunk(png, "IEND", []);
        return png.ToArray();
    }

    private static int[] Colour(int degrees)
    {
        var at = degrees * Math.PI / 180;
        return [.. new[] { 0.0, 2.1, 4.2 }.Select(shift => (int)(130 + (90 * Math.Cos(at + shift))))];
    }

    private static void PngChunk(MemoryStream into, string type, ReadOnlySpan<byte> data)
    {
        Span<byte> number = stackalloc byte[4];
        BinaryPrimitives.WriteInt32BigEndian(number, data.Length);
        into.Write(number);
        byte[] body = [.. Encoding.ASCII.GetBytes(type), .. data];
        into.Write(body);
        BinaryPrimitives.WriteUInt32BigEndian(number, Checksum(body));
        into.Write(number);
    }

    private static uint Checksum(ReadOnlySpan<byte> bytes)
    {
        var sum = 0xFFFFFFFF;
        foreach (var b in bytes)
        {
            sum ^= b;
            for (var bit = 0; bit < 8; bit++)
            {
                sum = (sum & 1) != 0 ? 0xEDB88320 ^ (sum >> 1) : sum >> 1;
            }
        }

        return ~sum;
    }
}
