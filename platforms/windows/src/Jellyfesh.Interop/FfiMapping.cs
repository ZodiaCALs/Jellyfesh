// Maps the Jellyfesh.Ffi mirror types (core/jf-ffi/csharp, docs/ffi.md) to the shell's model in
// Jellyfesh.Core and back. Every name of the binding the app depends on is in this file and in
// FfiCoreClient.cs, so a renamed binding member is fixed here only.

using System;
using System.Collections.Generic;
using System.Linq;
using F = Jellyfesh.Ffi;
using M = Jellyfesh.Core;

namespace Jellyfesh.Interop;

public static class FfiMapping
{
    // ---- from the core ------------------------------------------------------------------------

    public static M.CoreSnapshot ToModel(F.Snapshot s) => new(
        ToModel(s.Playback),
        ToModel(s.Queue),
        s.NowPlaying is null ? null : ToModel(s.NowPlaying),
        s.Lyrics is null ? null : ToModel(s.Lyrics),
        s.Theme is null ? null : ToModel(s.Theme),
        s.LibraryRevision,
        s.Scanning,
        ToModel(s.Settings),
        ToModel(s.Devices),
        ToModel(s.Sources),
        s.Muted,
        s.Remote is null ? M.RemoteState.Initial : ToModel(s.Remote),
        s.AiLyrics is null ? M.AiLyricsState.Initial : ToModel(s.AiLyrics),
        s.Look is null ? M.LookState.Default : ToModel(s.Look),
        s.Pro is null ? M.ProState.Initial : ToModel(s.Pro),
        s.Update is null ? M.UpdateState.Initial : ToModel(s.Update),
        s.SourceLibrary is null ? M.SourceLibraryState.Initial : ToModel(s.SourceLibrary),
        s.Downloads is null ? M.DownloadsState.Initial : ToModel(s.Downloads))
    {
        AiSorting = s.AiSorting is null ? M.AiSortingState.Initial : ToModel(s.AiSorting),
        Radio = s.Radio is null ? M.RadioState.Off : ToModel(s.Radio),
        Trial = s.Trial is null ? M.TrialState.None : ToModel(s.Trial),
    };

    // ---- Trying looks (ADR-0046) ----

    public static M.TrialState ToModel(F.TrialSnapshot t) => new(
        t.Version,
        t.Active,
        List(t.Changes, c => c switch
        {
            F.TrialChange.Theme => M.TrialChange.Theme,
            F.TrialChange.Accent => M.TrialChange.Accent,
            F.TrialChange.Transparency => M.TrialChange.Transparency,
            F.TrialChange.GlassStyle => M.TrialChange.GlassStyle,
            F.TrialChange.PanelMaterial => M.TrialChange.PanelMaterial,
            F.TrialChange.Backdrop => M.TrialChange.Backdrop,
            F.TrialChange.FluidMotion => M.TrialChange.FluidMotion,
            F.TrialChange.LyricsSize => M.TrialChange.LyricsSize,
            F.TrialChange.LyricsAlign => M.TrialChange.LyricsAlign,
            F.TrialChange.Translation => M.TrialChange.Translation,
            F.TrialChange.Romanization => M.TrialChange.Romanization,
            F.TrialChange.LyricsBar => M.TrialChange.LyricsBar,
            F.TrialChange.LyricsGradual => M.TrialChange.LyricsGradual,
            F.TrialChange.Navigation => M.TrialChange.Navigation,
            F.TrialChange.HomeLayout => M.TrialChange.HomeLayout,
            F.TrialChange.LyricsFont => M.TrialChange.LyricsFont,
            F.TrialChange.LyricsWeight => M.TrialChange.LyricsWeight,
            F.TrialChange.LyricsColour => M.TrialChange.LyricsColour,
            F.TrialChange.WordByWord => M.TrialChange.WordByWord,
            _ => M.TrialChange.Plugin,
        }),
        t.Plugin,
        t.PluginSettingsJson,
        t.NeedsPro,
        t.Keeping);

    // ---- Radio (v0.1.0, ADR-0035) ----

    public static M.RadioState ToModel(F.RadioSnapshot r) => new(r.Version, r.On, r.Seeds, r.Finding);

    // ---- AI Sorting (ADR-0030) ----

    public static M.AiSortingState ToModel(F.AiSortingSnapshot a) => new(
        a.Version,
        a.Available,
        a.Plugin,
        a.Engine,
        List(a.Facets, f => new M.AiSortingFacet(ToModel(f.By), f.Need switch
        {
            F.AiSortingNeed.Pro => new M.AiSortingNeed.Pro(),
            F.AiSortingNeed.Model m => new M.AiSortingNeed.Model(m.Id, m.Name, m.Bytes),
            F.AiSortingNeed.Unavailable u => new M.AiSortingNeed.Unavailable(u.Reason),
            _ => new M.AiSortingNeed.Nothing(),
        })),
        List(a.Models, m => new M.TextModelState(m.Id, m.Name, m.Bytes, m.State switch
        {
            F.TextModelStatus.Downloading d => new M.TextModelStatus.Downloading(d.Fraction),
            F.TextModelStatus.Ready => new M.TextModelStatus.Ready(),
            F.TextModelStatus.Failed f => new M.TextModelStatus.Failed(f.Message),
            _ => new M.TextModelStatus.NotDownloaded(),
        })
        {
            Facts = new(m.KeptBytes, (M.ModelNote?)(int?)m.Note, m.MemoryBytes, m.Languages, m.Language, m.Recommended, m.InUse, m.Next),
        }),
        a.Grouping is not { } g ? null : new M.Grouping(
            g.Id,
            ToModel(g.Collection),
            ToModel(g.By),
            g.State switch
            {
                F.GroupingState.Running r => new M.GroupingState.Running(r.Progress),
                F.GroupingState.Done => new M.GroupingState.Done(),
                F.GroupingState.Failed f => new M.GroupingState.Failed(f.Message),
                _ => new M.GroupingState.Cancelled(),
            },
            g.CanSortPlaylist,
            g.CanMakePlaylists,
            List(g.Groups, group => new M.SongGroup(group.Key, group.Name, List(group.Songs, song =>
                new M.GroupedSong(song.Position, ToModel(song.Track), song.Entry, (M.GroupBasis)(int)song.Basis, song.Confidence))))));

    public static M.GroupBy ToModel(F.GroupBy by) => by switch
    {
        F.GroupBy.Singer => M.GroupBy.Singer,
        F.GroupBy.Style => M.GroupBy.Style,
        F.GroupBy.Mood => M.GroupBy.Mood,
        _ => M.GroupBy.Language,
    };

    public static F.GroupBy ToFfi(M.GroupBy by) => by switch
    {
        M.GroupBy.Singer => F.GroupBy.Singer,
        M.GroupBy.Style => F.GroupBy.Style,
        M.GroupBy.Mood => F.GroupBy.Mood,
        _ => F.GroupBy.Language,
    };

    /// <summary>A collection the core names (a grouping's).</summary>
    public static M.Collection ToModel(F.Collection c) => c switch
    {
        F.Collection.Album a => new M.Collection.Album(a.Id),
        F.Collection.Artist a => new M.Collection.Artist(a.Id),
        F.Collection.Playlist p => new M.Collection.Playlist(p.Id),
        F.Collection.Favorites => new M.Collection.Favorites(),
        F.Collection.Songs s => new M.Collection.Songs(ToModel(s.Sort), s.Descending),
        F.Collection.Tracks t => new M.Collection.Tracks(List(t.Value, ToModel)),
        F.Collection.Source s => new M.Collection.Source(s.Plugin, s.Id, ToModel(s.ItemKind)),
        F.Collection.LikedSongs l => new M.Collection.LikedSongs(l.Plugin),
        _ => new M.Collection.Tracks([]),
    };

    public static M.CoreEvent ToModel(F.Event e) => e switch
    {
        F.Event.Playback p => new M.CoreEvent.Playback(ToModel(p.Snapshot)),
        F.Event.Queue q => new M.CoreEvent.Queue(ToModel(q.Snapshot)),
        F.Event.NowPlaying n => new M.CoreEvent.NowPlaying(n.Snapshot is null ? null : ToModel(n.Snapshot)),
        F.Event.Lyrics l => new M.CoreEvent.Lyrics(ToModel(l.Snapshot)),
        F.Event.Theme t => new M.CoreEvent.Theme(ToModel(t.Snapshot)),
        F.Event.Scan s => new M.CoreEvent.Scan(ToModel(s.Status)),
        F.Event.LibraryChanged lc => new M.CoreEvent.LibraryChanged(lc.Revision),
        F.Event.PlaylistCreated pc => new M.CoreEvent.PlaylistCreated(pc.Request, pc.Id),
        F.Event.Settings st => new M.CoreEvent.Settings(ToModel(st.Snapshot)),
        F.Event.Devices d => new M.CoreEvent.Devices(ToModel(d.Snapshot)),
        F.Event.Sources so => new M.CoreEvent.Sources(ToModel(so.Snapshot)),
        F.Event.Remote r => new M.CoreEvent.Remote(ToModel(r.Snapshot)),
        F.Event.Auth a => new M.CoreEvent.Auth(ToModel(a.Update)),
        F.Event.SearchResults sr => new M.CoreEvent.SearchResults(ToModel(sr.Update)),
        F.Event.BrowsePage bp => new M.CoreEvent.BrowsePage(ToModel(bp.Update)),
        F.Event.Buffering b => new M.CoreEvent.Buffering(b.Uid, b.Value),
        F.Event.CommandFailed cf => new M.CoreEvent.CommandFailed(cf.Id, cf.Message),
        F.Event.Error err => new M.CoreEvent.Error(err.Message),
        F.Event.AiLyrics ai => new M.CoreEvent.AiLyrics(ToModel(ai.Snapshot)),
        F.Event.Look lk => new M.CoreEvent.Look(ToModel(lk.Snapshot)),
        F.Event.Pro pr => new M.CoreEvent.Pro(ToModel(pr.Snapshot)),
        F.Event.UpdateStatus up => new M.CoreEvent.UpdateStatus(ToModel(up.Snapshot)),
        F.Event.Discover dp => new M.CoreEvent.Discover(ToModel(dp.Page)),
        F.Event.Details dt => new M.CoreEvent.Details(ToModel(dt.Page)),
        F.Event.Comments cm => new M.CoreEvent.Comments(ToModel(cm.Page)),
        F.Event.Artwork aw => new M.CoreEvent.Artwork(new M.ArtworkReady(aw.Ready.Url, aw.Ready.SizePx, aw.Ready.Path)),
        F.Event.SearchPage sp => new M.CoreEvent.SearchPage(ToModel(sp.Page)),
        F.Event.SourceLibrary sl => new M.CoreEvent.SourceLibrary(ToModel(sl.Snapshot)),
        F.Event.SourceLibraryPage lp => new M.CoreEvent.SourceLibraryPage(ToModel(lp.Page)),
        F.Event.Downloads dl => new M.CoreEvent.Downloads(ToModel(dl.Snapshot)),
        F.Event.PlaylistImport pi => new M.CoreEvent.PlaylistImport(new M.PlaylistImportUpdate(
            pi.Update.Request, pi.Update.Name, pi.Update.Total, pi.Update.Done, pi.Update.Found, pi.Update.Searching, pi.Update.Finished,
            pi.Update.Playlist, List(pi.Update.Missing, m => new M.MissingSong(m.Title, m.Artist)))),
        F.Event.AiSorting ais => new M.CoreEvent.AiSorting(ToModel(ais.Snapshot)),
        F.Event.Radio radio => new M.CoreEvent.Radio(ToModel(radio.Snapshot)),
        F.Event.Trial trial => new M.CoreEvent.Trial(ToModel(trial.Snapshot)),
        F.Event.Refreshed rf => new M.CoreEvent.Refreshed(rf.Request, rf.Message),
        F.Event.CollectionLoading cl => new M.CoreEvent.CollectionLoading(new M.CollectionLoadingUpdate(
            cl.Update.Request, cl.Update.Loaded, cl.Update.Total, cl.Update.Limit, cl.Update.Done, cl.Update.Capped, cl.Update.Notice switch
            {
                F.ListNotice.Busy n => new M.ListNotice.Busy(n.Service),
                F.ListNotice.Unreachable n => new M.ListNotice.Unreachable(n.Service),
                F.ListNotice.Failed n => new M.ListNotice.Failed(n.Service, n.Error),
                _ => null,
            })),
        F.Event.ForYou fy => new M.CoreEvent.ForYou(new M.ForYouSnapshot(
            fy.Snapshot.Version,
            List(fy.Snapshot.Sources, s => new M.ForYouSource(s.Plugin, s.Name, s.Attribution, List(s.Items, ToModel), s.RefreshedAtMs, s.Loading, s.Error)),
            List(fy.Snapshot.Because, b => new M.BecauseYouPlayed(b.Artist, List(b.Items, ToModel))),
            fy.Snapshot.BecauseLoading,
            fy.Snapshot.BecauseRefreshedAtMs)),
        _ => new M.CoreEvent.Error($"unknown core event {e.GetType().Name}"),
    };

    public static M.PlaybackState ToModel(F.PlaybackSnapshot p) => new(
        p.Version, ToModel(p.Status), ToModel(p.Anchor), p.Volume, ToModel(p.Eq), ToModel(p.ReplaygainMode), p.PreampDb);

    public static M.PlaybackAnchor ToModel(F.PlaybackAnchor a) =>
        new(a.TrackGeneration, a.PositionUs, a.AnchorMonoNs, a.Rate, a.DurationUs);

    public static M.PlaybackStatus ToModel(F.Status s) => s switch
    {
        F.Status.Playing => M.PlaybackStatus.Playing,
        F.Status.Paused => M.PlaybackStatus.Paused,
        F.Status.Ended => M.PlaybackStatus.Ended,
        _ => M.PlaybackStatus.Stopped,
    };

    public static M.QueueState ToModel(F.QueueSnapshot q) => new(
        q.Version, q.Len, q.Position, q.Current is null ? null : ToModel(q.Current), q.Shuffle, ToModel(q.Repeat),
        List(q.UpNext, ToModel));

    public static M.QueueItem ToModel(F.QueueItem i) => new(i.Uid, ToModel(i.Track), i.Link);

    public static M.HistoryEntry ToModel(F.HistoryEntry h) => new(ToModel(h.Track), h.PlayedAtMs);

    public static M.TrackRef ToModel(F.TrackRef t) => t switch
    {
        F.TrackRef.Library l => new M.TrackRef.Library(l.Id),
        F.TrackRef.File f => new M.TrackRef.File(f.Path),
        F.TrackRef.Source s => new M.TrackRef.Source(ToModel(s.Track)),
        _ => throw new ArgumentOutOfRangeException(nameof(t), t, "unknown track reference"),
    };

    public static M.SourceTrack ToModel(F.SourceTrack s) =>
        new(s.Plugin, s.Id, s.Title, s.Artist, s.Album, s.DurationMs, s.ArtworkUrl, s.Isrc, s.ArtistId, s.AlbumId);

    public static M.RepeatMode ToModel(F.RepeatMode r) => r switch
    {
        F.RepeatMode.All => M.RepeatMode.All,
        F.RepeatMode.One => M.RepeatMode.One,
        _ => M.RepeatMode.Off,
    };

    public static M.ReplayGainMode ToModel(F.ReplayGainMode r) => r switch
    {
        F.ReplayGainMode.Track => M.ReplayGainMode.Track,
        F.ReplayGainMode.Album => M.ReplayGainMode.Album,
        _ => M.ReplayGainMode.Off,
    };

    public static M.EqSettings ToModel(F.EqSettings e) => new(e.Enabled, e.PreampDb, List(e.Bands, ToModel));

    public static M.EqPreset ToModel(F.EqPreset p) => new(p.Id, ToModel(p.Settings));

    public static M.EqBand ToModel(F.EqBand b) => new(ToModel(b.Kind), b.FreqHz, b.GainDb, b.Q, b.Enabled);

    public static M.EqBandKind ToModel(F.BandKind k) => k switch
    {
        F.BandKind.LowShelf => M.EqBandKind.LowShelf,
        F.BandKind.HighShelf => M.EqBandKind.HighShelf,
        _ => M.EqBandKind.Peaking,
    };

    public static M.NowPlayingInfo ToModel(F.NowPlaying n) => new(
        n.Uid, ToModel(n.Track), n.Path, n.Title, n.Artist, n.Album, n.DurationMs,
        n.Artwork is null ? null : ToModel(n.Artwork),
        n.Format is null ? null : new M.TrackFormat(
            n.Format.Codec, n.Format.SampleRate, n.Format.Channels, n.Format.DurationUs, n.Format.Gapless, n.Format.Bitrate,
            n.Format.BitsPerSample),
        n.Link,
        n.Quality is null ? null : ToModel(n.Quality),
        n.Qualities is null ? null : List(n.Qualities, ToModel),
        n.QualityNote is null ? null : ToModel(n.QualityNote),
        n.QualityLevel is { } level ? ToModel(level) : null,
        n.Artists is null ? null : List(n.Artists, ToModel),
        n.AlbumPage is null ? null : ToModel(n.AlbumPage));

    /// <summary>A piece of Now Playing's artist line (ADR-0038 §3).</summary>
    public static M.ArtistLink ToModel(F.ArtistLink a) => new(a.Text, a.Page is null ? null : ToModel(a.Page));

    public static M.ArtworkRef ToModel(F.ArtworkRef a) => a switch
    {
        F.ArtworkRef.File f => new M.ArtworkRef.File(f.Path),
        F.ArtworkRef.Url u => new M.ArtworkRef.Url(u.Value),
        _ => throw new ArgumentOutOfRangeException(nameof(a), a, "unknown artwork reference"),
    };

    public static M.LyricsState ToModel(F.LyricsSnapshot l) => new(
        l.Uid,
        l.Doc is null ? null : ToModel(l.Doc),
        l.Timeline is null ? null : ToModel(l.Timeline),
        l.Source switch
        {
            F.LyricsSource.Sidecar s => new M.LyricsOrigin.Sidecar(s.Path),
            F.LyricsSource.Embedded => new M.LyricsOrigin.Embedded(),
            F.LyricsSource.Plugin p => new M.LyricsOrigin.Plugin(p.Id),
            F.LyricsSource.Made m => new M.LyricsOrigin.Made(m.PluginId, m.Engine),
            _ => null,
        },
        l.Estimated);

    public static M.LyricDocument ToModel(F.LyricDoc d) => new(
        d.Language,
        d.Timing switch
        {
            F.Timing.Line => M.LyricTiming.Line,
            F.Timing.Word => M.LyricTiming.Word,
            _ => M.LyricTiming.Unsynced,
        },
        d.OffsetMs,
        List(d.Lines, ToModel),
        List(d.Tracks, ToModel),
        d.Source.Format.ToString(),
        d.Source.Origin);

    public static M.LyricLine ToModel(F.Line l) => new(
        l.Id, l.StartMs, l.EndMs, l.Agent, l.Text, List(l.Words, ToModel), List(l.Background, ToModel),
        l.Direction switch
        {
            F.Direction.Ltr => M.TextDirection.Ltr,
            F.Direction.Rtl => M.TextDirection.Rtl,
            _ => M.TextDirection.Auto,
        });

    public static M.LyricWord ToModel(F.Word w) => new(w.StartMs, w.EndMs, w.Text, w.JoinsNext);

    public static M.AuxTrack ToModel(F.AuxTrack t) => new(
        t.Kind == F.AuxKind.Romanization ? M.AuxKind.Romanization : M.AuxKind.Translation,
        t.Language,
        t.Lines.ToDictionary(kv => kv.Key, kv => new M.AuxLine(kv.Value.Text, List(kv.Value.Words, ToModel))));

    public static M.LyricTimelineData ToModel(F.LyricTimeline t) => new(
        t.LineStarts.ToArray(), t.LineEnds.ToArray(), t.SegmentStarts.ToArray(), t.SegmentLines.ToArray(),
        t.WordOffsets.ToArray(), t.WordStarts.ToArray(), t.WordEnds.ToArray())
    {
        LineKinds = List(t.LineKinds, k => k switch
        {
            F.LyricLineKind.Dots => M.LyricLineKind.Dots,
            F.LyricLineKind.End => M.LyricLineKind.End,
            _ => M.LyricLineKind.Words,
        }),
        PlaceStarts = t.PlaceStarts.ToArray(),
        PlaceLines = t.PlaceLines.ToArray(),
        PlaceCurrent = t.PlaceCurrent.ToArray(),
        WordHeld = t.WordHeld?.ToArray() ?? [],
    };

    public static M.ThemeState ToModel(F.ThemeSnapshot t) => new(
        t.Uid, t.Hue, t.FromArtwork, ToModel(t.Light), ToModel(t.Dark), t.BackdropLight, t.BackdropDark, t.BlurredCoverLight, t.BlurredCoverDark,
        List(t.FluidLight ?? [], M.Rgba.FromPacked), List(t.FluidDark ?? [], M.Rgba.FromPacked));

    public static M.ThemePalette ToModel(F.Theme t)
    {
        var colors = new Dictionary<string, M.Rgba>(t.Colors.Count, StringComparer.Ordinal);
        foreach (var c in t.Colors)
        {
            colors[c.Name] = M.Rgba.FromPacked(c.Rgba);
        }

        return new M.ThemePalette(t.Hue, t.Appearance == F.Appearance.Dark ? M.Appearance.Dark : M.Appearance.Light, colors);
    }

    public static M.AppSettings ToModel(F.Settings s) => new(
        s.Appearance switch
        {
            F.AppearancePref.Light => M.AppearancePreference.Light,
            F.AppearancePref.Dark => M.AppearancePreference.Dark,
            _ => M.AppearancePreference.System,
        },
        s.Style == F.BackdropStyle.Misty ? M.BackdropStyle.Misty : M.BackdropStyle.Artwork,
        s.AppIcon,
        s.HueSource is F.HueSource.Fixed f ? new M.HueSource.Fixed(f.Hue) : new M.HueSource.Artwork(),
        s.ReduceEffects,
        s.Transparency,
        s.LyricsScale,
        s.LyricsAlign == F.LyricsAlign.Center ? M.LyricsAlign.Center : M.LyricsAlign.Start,
        s.ShowTranslation,
        s.ShowRomanization,
        new M.CrossfadeSettings(s.Crossfade.Enabled, s.Crossfade.DurationMs, s.Crossfade.AlbumContinuity),
        ToModel(s.ReplaygainMode),
        s.PreampDb,
        ToModel(s.Eq),
        s.OutputDevice,
        s.ResumeOnLaunch,
        s.WatchFolders,
        s.AllowCommunityPlugins,
        s.CheckForUpdates,
        s.ShowLyricsBar,
        s.DesktopLyrics,
        ToModel(s.StreamingQuality),
        s.Downloads is null ? M.DownloadSettings.Default : ToModel(s.Downloads),
        s.MiniPlayer is null ? M.MiniPlayerSettings.Default : ToModel(s.MiniPlayer),
        ToModel(s.NowPlayingBackground),
        s.PanelMaterial == F.PanelMaterial.Frosted ? global::Jellyfesh.Appearance.PanelMaterial.Frosted : global::Jellyfesh.Appearance.PanelMaterial.Solid,
        s.RadioExplore switch
        {
            F.RadioExplore.Familiar => M.RadioExplore.Familiar,
            F.RadioExplore.Adventurous => M.RadioExplore.Adventurous,
            _ => M.RadioExplore.Balanced,
        },
        ToModel(s.GlassStyle),
        ToModel(s.FluidMotion),
        s.Vinyl,
        s.WelcomeSeen,
        s.PluginGuideSeen,
        s.OpeningAnimation,
        s.Navigation switch
        {
            F.Navigation.TopBar => M.Navigation.TopBar,
            F.Navigation.Rail => M.Navigation.Rail,
            _ => M.Navigation.Sidebar,
        },
        s.HomeLayout == F.HomeLayout.Compact ? M.HomeLayout.Compact : M.HomeLayout.Shelves,
        s.LyricsGradual,
        s.LyricsFont,
        s.LyricsWeight is { } weight ? ToModel(weight) : null,
        s.LyricsColour is { } colour ? ToModel(colour) : null,
        s.WordByWord,
        s.WordRise,
        s.WordGrow,
        s.WordEstimate,
        s.Animations switch
        {
            F.Animations.Calm => M.Animations.Calm,
            F.Animations.Off => M.Animations.Off,
            _ => M.Animations.Lively,
        },
        s.Proxy is { } proxy ? ToModel(proxy) : null);

    public static M.ProxySettings ToModel(F.ProxySettings p) => new(
        p.Mode switch
        {
            F.ProxyMode.None => M.ProxyMode.None,
            F.ProxyMode.Custom => M.ProxyMode.Custom,
            _ => M.ProxyMode.System,
        },
        p.Address,
        p.Name,
        p.HasPassword);

    public static M.NowPlayingBackground ToModel(F.NowPlayingBackground b) => b switch
    {
        F.NowPlayingBackground.BlurredCover => M.NowPlayingBackground.BlurredCover,
        F.NowPlayingBackground.Misty => M.NowPlayingBackground.Misty,
        F.NowPlayingBackground.Fluid => M.NowPlayingBackground.Fluid,
        _ => M.NowPlayingBackground.Artwork,
    };

    public static M.GlassStyle ToModel(F.GlassStyle g) => g switch
    {
        F.GlassStyle.Clear => M.GlassStyle.Clear,
        F.GlassStyle.Frosted => M.GlassStyle.Frosted,
        F.GlassStyle.Smoked => M.GlassStyle.Smoked,
        F.GlassStyle.Milky => M.GlassStyle.Milky,
        F.GlassStyle.Deep => M.GlassStyle.Deep,
        _ => M.GlassStyle.Standard,
    };

    public static M.FluidMotion ToModel(F.FluidMotion m) => m switch
    {
        F.FluidMotion.Calm => M.FluidMotion.Calm,
        F.FluidMotion.Lively => M.FluidMotion.Lively,
        _ => M.FluidMotion.Flowing,
    };

    public static M.GlassRecipe ToModel(F.GlassRecipe r) => new(r.Alpha, r.Blur, r.Saturation, r.Tint, r.Thickness);

    public static M.FluidSpec ToModel(F.FluidSpec s) => new(
        ToModel(s.Motion),
        List(s.Glows, g => new M.FluidGlow(g.Color, g.X, g.Y, g.Radius, g.PeriodMs, g.TravelX, g.TravelY, g.Pulse, g.PhaseX, g.PhaseY)));

    public static M.DevicesState ToModel(F.DevicesSnapshot d) => new(d.Version, List(d.Devices, ToModel), d.Selected);

    public static M.DeviceInfo ToModel(F.DeviceInfo d) => new(d.Id, d.Name, d.IsDefault, d.SampleRates.ToArray());

    public static M.SourcesState ToModel(F.SourcesSnapshot s) =>
        new(s.Version, List(s.Plugins, ToModel), List(s.Presets, ToModel), s.AllowCommunity, s.CanInstallPlugins,
            string.IsNullOrWhiteSpace(s.CommunityPluginsUrl) ? null : s.CommunityPluginsUrl, s.CommunityWarning);

    public static M.SourcePreset ToModel(F.SourcePreset p) => new(
        p.Id, p.Name, p.Plugin, List(p.AuthMethods, ToModel), p.NeedsAddress, p.Address, p.AddressExample, p.Account);

    public static M.PluginInfo ToModel(F.PluginSummary p) => new(
        p.Id, p.Name, p.Version, p.Author,
        p.Badge == F.PluginBadge.Official ? M.PluginBadge.Official : M.PluginBadge.Community,
        p.VendorPlayback, p.Capabilities.ToArray(), List(p.AuthMethods, ToModel), p.Enabled, p.Account,
        p.SettingsSchemaJson, p.SettingsJson, p.Icon, p.RemotePlayback,
        string.IsNullOrWhiteSpace(p.Attribution) ? null : p.Attribution,
        p.Kind == F.PluginKind.Extension ? M.PluginKind.Extension : M.PluginKind.Source,
        p.RequiresPro,
        p.Permissions?.ToArray() ?? [],
        p.Discover,
        p.Details,
        p.Comments,
        string.IsNullOrWhiteSpace(p.Description) ? null : p.Description,
        p.Library,
        p.Download,
        p.Qualities is null ? null : List(p.Qualities, ToModel),
        p.LocalNetwork,
        p.Searchable,
        p.Accounts is null ? null : List(p.Accounts, a => new M.SourceAccount(a.Id, a.Name, a.Active)),
        p.Offers?.Select(o => Enum.TryParse<M.SourceOffer>(o.ToString(), out var offer) ? offer : (M.SourceOffer?)null).OfType<M.SourceOffer>().ToArray(),
        string.IsNullOrWhiteSpace(p.Update) ? null : p.Update);

    public static M.AuthMethod ToModel(F.AuthMethod a) => a switch
    {
        F.AuthMethod.Qr => M.AuthMethod.Qr,
        F.AuthMethod.Oauth => M.AuthMethod.Oauth,
        F.AuthMethod.CookieImport => M.AuthMethod.CookieImport,
        F.AuthMethod.PasswordExchange => M.AuthMethod.PasswordExchange,
        _ => M.AuthMethod.ApiKey,
    };

    public static M.AuthUpdate ToModel(F.AuthUpdate u) => new(u.Plugin, u.Flow, u.Step switch
    {
        F.AuthStep.ShowQr q => new M.AuthStep.ShowQr(q.Data, q.ExpiresAtMs, q.Hint),
        F.AuthStep.ShowCode c => new M.AuthStep.ShowCode(c.Code, c.Hint, c.ExpiresAtMs, c.Qr),
        F.AuthStep.OpenUrl o => new M.AuthStep.OpenUrl(o.Url),
        F.AuthStep.AskFields a => new M.AuthStep.AskFields(List(a.Fields, ToModel)),
        F.AuthStep.Waiting w => new M.AuthStep.Waiting(w.Message),
        F.AuthStep.Done d => new M.AuthStep.Done(d.Account),
        F.AuthStep.Failed f => new M.AuthStep.Failed(f.Message),
        _ => new M.AuthStep.Failed("unknown sign-in step"),
    });

    public static M.AuthField ToModel(F.AuthField f) => new(
        f.Name,
        f.Label,
        f.Secret,
        f.Placeholder,
        f.Kind switch
        {
            F.AuthFieldKind.Email => M.AuthFieldKind.Email,
            F.AuthFieldKind.Url => M.AuthFieldKind.Url,
            F.AuthFieldKind.Number => M.AuthFieldKind.Number,
            F.AuthFieldKind.CookieHeader => M.AuthFieldKind.CookieHeader,
            _ => M.AuthFieldKind.Text,
        },
        f.Required,
        f.Help);

    public static M.SearchUpdate ToModel(F.SearchUpdate u) =>
        new(u.Request, u.Query, u.Source, List(u.Items, ToModel), u.Error, u.Done, u.Merged,
            u.Groups is null ? null : List(u.Groups, g => new M.SearchGroup(ToModel(g.Kind), List(g.Items, ToModel), g.Next, g.Total)));

    public static M.SearchMorePage ToModel(F.SearchPage p) =>
        new(p.Request, p.Query, p.Source, ToModel(p.Kind), List(p.Items, ToModel), p.Next, p.Error);

    public static M.BrowseUpdate ToModel(F.BrowseUpdate u) =>
        new(u.Request, u.Plugin, u.Node, List(u.Items, ToModel), u.NextPage, u.Error);

    public static M.SourceItem ToModel(F.SourceItem i) => new(
        i.Source,
        ToModel(i.Kind),
        i.Id, i.Title, i.Subtitle, i.Album, i.DurationMs,
        i.Artwork is null ? null : ToModel(i.Artwork),
        i.Playable, i.UnplayableReason,
        i.Track is null ? null : ToModel(i.Track),
        i.AlsoIn.ToArray(),
        i.Link,
        string.IsNullOrEmpty(i.ArtistId) ? null : i.ArtistId,
        string.IsNullOrEmpty(i.AlbumId) ? null : i.AlbumId,
        i.Downloaded,
        string.IsNullOrEmpty(i.ArtworkHash) ? null : i.ArtworkHash);

    public static M.ItemKind ToModel(F.ItemKind k) => k switch
    {
        F.ItemKind.Album => M.ItemKind.Album,
        F.ItemKind.Artist => M.ItemKind.Artist,
        F.ItemKind.Playlist => M.ItemKind.Playlist,
        F.ItemKind.Folder => M.ItemKind.Folder,
        _ => M.ItemKind.Track,
    };

    public static M.RemoteState ToModel(F.RemoteSnapshot r) => new(
        r.Version,
        r.Source,
        r.SourceName,
        ToModel(r.Status),
        r.Item is null ? null : ToModel(r.Item),
        r.Context is null ? null : ToModel(r.Context),
        ToModel(r.Anchor),
        r.Shuffle,
        ToModel(r.Repeat),
        r.Device is null ? null : ToModel(r.Device),
        List(r.Devices, ToModel),
        r.Error,
        r.QualityNote is null ? null : ToModel(r.QualityNote),
        r.Artists is null ? null : List(r.Artists, ToModel),
        r.AlbumPage is null ? null : ToModel(r.AlbumPage));

    public static M.RemoteDevice ToModel(F.RemoteDevice d) => new(
        d.Id,
        d.Name,
        d.Kind switch
        {
            F.RemoteDeviceKind.Computer => M.RemoteDeviceKind.Computer,
            F.RemoteDeviceKind.Smartphone => M.RemoteDeviceKind.Smartphone,
            F.RemoteDeviceKind.Speaker => M.RemoteDeviceKind.Speaker,
            F.RemoteDeviceKind.Tv => M.RemoteDeviceKind.Tv,
            F.RemoteDeviceKind.Car => M.RemoteDeviceKind.Car,
            _ => M.RemoteDeviceKind.Other,
        },
        d.Active,
        d.VolumePercent);

    public static M.ScanStatus ToModel(F.ScanStatus s) => s switch
    {
        F.ScanStatus.Progress p => new M.ScanStatus.Progress(new M.ScanProgress(p.Value.FilesSeen, p.Value.FilesChanged, p.Value.Current)),
        F.ScanStatus.Finished f => new M.ScanStatus.Finished(new M.ScanReport(
            f.Report.Added, f.Report.Updated, f.Report.Removed, f.Report.Unchanged,
            List(f.Report.Errors, e => new M.ScanError(e.Path, e.Message)))),
        F.ScanStatus.Failed x => new M.ScanStatus.Failed(x.Message),
        _ => new M.ScanStatus.Failed("unknown scan status"),
    };

    public static M.Track ToModel(F.Track t) => new(
        t.Id, t.Path, t.Title, t.Artist, t.Album, t.AlbumArtist, t.AlbumId, t.TrackNo, t.DiscNo, t.Year, t.Genre,
        t.DurationMs, t.Codec, t.ArtworkHash);

    public static M.Album ToModel(F.Album a) => new(a.Id, a.Title, a.AlbumArtist, a.Year, a.TrackCount, a.ArtworkHash);

    public static M.Artist ToModel(F.Artist a) => new(a.Id, a.Name, a.TrackCount);

    public static M.TrackRow ToModel(F.TrackRow r) => new(
        ToModel(r.Track), r.Title, r.Artist, r.Album, r.DurationMs,
        r.Artwork is null ? null : ToModel(r.Artwork), r.ArtworkHash, r.Favorite, r.Missing, r.Downloaded,
        r.ArtistId, r.AlbumId, r.Link);

    public static M.PlaylistSummary ToModel(F.PlaylistSummary p) =>
        new(p.Id, p.Name, p.EntryCount, p.DurationMs, p.UpdatedAtMs, p.ArtworkHash);

    public static M.PlaylistEntry ToModel(F.PlaylistEntry e) => new(e.EntryId, e.Position, ToModel(e.Row));

    public static M.SearchResults ToModel(F.SearchResults r) =>
        new(List(r.Tracks, ToModel), List(r.Albums, ToModel), List(r.Artists, ToModel));

    public static M.LibraryStats ToModel(F.LibraryStats s) =>
        new(s.Roots, s.Tracks, s.Albums, s.Artists, s.Artwork, s.TotalDurationMs, s.TotalBytes);

    // ---- v0.0.7: AI Lyrics, the look, Pro, updates ---------------------------------------------

    public static M.AiLyricsState ToModel(F.AiLyricsSnapshot a) => new(
        a.Version,
        a.Available,
        a.Plugin,
        a.Plan is null ? null : new M.AiLyricsPlan(
            a.Plan.Mode == F.AiLyricsMode.Online ? M.AiLyricsMode.Online : M.AiLyricsMode.OnDevice,
            a.Plan.Engine, a.Plan.UploadTo, a.Plan.Automatic),
        a.Need switch
        {
            F.AiLyricsNeed.Nothing => new M.AiLyricsNeed.Nothing(),
            F.AiLyricsNeed.Pro => new M.AiLyricsNeed.Pro(),
            F.AiLyricsNeed.SignIn => new M.AiLyricsNeed.SignIn(),
            F.AiLyricsNeed.Consent c => new M.AiLyricsNeed.Consent(c.Origin),
            F.AiLyricsNeed.Model m => new M.AiLyricsNeed.Model(m.Id, m.Name, m.Bytes),
            F.AiLyricsNeed.Unavailable u => new M.AiLyricsNeed.Unavailable(u.Reason),
            _ => new M.AiLyricsNeed.Unavailable(string.Empty),
        },
        List(a.Jobs, ToModel),
        List(a.Models, m => new M.SpeechModel(m.Id, m.Name, m.Bytes, m.State switch
        {
            F.SpeechModelStatus.Downloading d => new M.SpeechModelStatus.Downloading(d.Fraction),
            F.SpeechModelStatus.Ready => new M.SpeechModelStatus.Ready(),
            F.SpeechModelStatus.Failed f => new M.SpeechModelStatus.Failed(f.Message),
            _ => new M.SpeechModelStatus.NotDownloaded(),
        })
        {
            Facts = new(m.KeptBytes, (M.ModelNote?)(int?)m.Note, m.MemoryBytes, m.Languages, m.Language, m.Recommended, m.InUse, m.Next),
        }),
        List(a.Consents, c => new M.AudioConsent(c.Plugin, c.Origin)));

    public static M.LyricsJob ToModel(F.LyricsJob j) => new(j.Id, j.Title, j.Artist, j.Uid, j.LibraryId, j.Stage switch
    {
        F.LyricsJobStage.ReadingAudio => new M.LyricsJobStage.ReadingAudio(),
        F.LyricsJobStage.Sending s => new M.LyricsJobStage.Sending(s.Origin),
        F.LyricsJobStage.Recognising r => new M.LyricsJobStage.Recognising(r.Fraction),
        F.LyricsJobStage.TimingWords => new M.LyricsJobStage.TimingWords(),
        F.LyricsJobStage.Done => new M.LyricsJobStage.Done(),
        F.LyricsJobStage.Failed f => new M.LyricsJobStage.Failed(f.Message),
        F.LyricsJobStage.Cancelled => new M.LyricsJobStage.Cancelled(),
        _ => new M.LyricsJobStage.Waiting(),
    });

    public static M.LookState ToModel(F.LookSnapshot l) => new(
        l.Version,
        l.CornerScale,
        l.Glass,
        l.Aurora,
        ToModel(l.Typeface),
        l.TextScale,
        l.Density switch
        {
            F.Density.Compact => M.Density.Compact,
            F.Density.Roomy => M.Density.Roomy,
            _ => M.Density.Standard,
        },
        ToModel(l.LyricsWeight),
        ToModel(l.LyricsHighlight),
        List(l.Sidebar, p => p switch
        {
            F.Place.Albums => M.Place.Albums,
            F.Place.Artists => M.Place.Artists,
            F.Place.Songs => M.Place.Songs,
            F.Place.Playlists => M.Place.Playlists,
            F.Place.Favourites => M.Place.Favourites,
            F.Place.Search => M.Place.Search,
            F.Place.Sources => M.Place.Sources,
            _ => M.Place.Home,
        }),
        List(l.Home, h => h switch
        {
            F.HomeSection.RecentlyAdded => M.HomeSection.RecentlyAdded,
            F.HomeSection.RecentlyPlayed => M.HomeSection.RecentlyPlayed,
            F.HomeSection.MostPlayed => M.HomeSection.MostPlayed,
            F.HomeSection.Favourites => M.HomeSection.Favourites,
            _ => M.HomeSection.Summary,
        }),
        l.NowPlaying switch
        {
            F.NowPlayingLayout.Artwork => M.NowPlayingLayout.Artwork,
            F.NowPlayingLayout.Lyrics => M.NowPlayingLayout.Lyrics,
            _ => M.NowPlayingLayout.Stage,
        },
        l.MiniPlayer switch
        {
            F.MiniPlayerStyle.Compact => M.MiniPlayerStyle.Compact,
            F.MiniPlayerStyle.Floating => M.MiniPlayerStyle.Floating,
            _ => M.MiniPlayerStyle.Bar,
        },
        l.Customized,
        l.Plugin,
        l.FontFamily,
        ToModel(l.GlassStyle),
        l.GlassRecipe is null ? null : ToModel(l.GlassRecipe),
        ToModel(l.Backdrop),
        l.Fluid is null ? null : ToModel(l.Fluid),
        l.Vinyl,
        l.MiniWindow is null ? M.MiniWindow.Default : ToModel(l.MiniWindow),
        List(l.Shortcuts, ToModel),
        ToModel(l.LyricsTypeface),
        l.LyricsFontFamily);

    public static M.Typeface ToModel(F.Typeface t) => t switch
    {
        F.Typeface.Rounded => M.Typeface.Rounded,
        F.Typeface.Serif => M.Typeface.Serif,
        F.Typeface.Mono => M.Typeface.Mono,
        _ => M.Typeface.System,
    };

    public static M.LyricsWeight ToModel(F.LyricsWeight w) => w switch
    {
        F.LyricsWeight.Regular => M.LyricsWeight.Regular,
        F.LyricsWeight.Medium => M.LyricsWeight.Medium,
        F.LyricsWeight.Semibold => M.LyricsWeight.Semibold,
        F.LyricsWeight.Heavy => M.LyricsWeight.Heavy,
        _ => M.LyricsWeight.Bold,
    };

    public static F.LyricsWeight ToFfi(M.LyricsWeight w) => w switch
    {
        M.LyricsWeight.Regular => F.LyricsWeight.Regular,
        M.LyricsWeight.Medium => F.LyricsWeight.Medium,
        M.LyricsWeight.Semibold => F.LyricsWeight.Semibold,
        M.LyricsWeight.Heavy => F.LyricsWeight.Heavy,
        _ => F.LyricsWeight.Bold,
    };

    public static M.LyricsHighlight ToModel(F.LyricsHighlight h) => h switch
    {
        F.LyricsHighlight.Accent => new M.LyricsHighlight.Accent(),
        F.LyricsHighlight.Custom c => new M.LyricsHighlight.Custom(c.Rgb & 0xFF_FFFF),
        _ => new M.LyricsHighlight.Artwork(),
    };

    public static F.LyricsHighlight ToFfi(M.LyricsHighlight h) => h switch
    {
        M.LyricsHighlight.Accent => new F.LyricsHighlight.Accent(),
        M.LyricsHighlight.Custom c => new F.LyricsHighlight.Custom(c.Rgb & 0xFF_FFFF),
        _ => new F.LyricsHighlight.Artwork(),
    };

    public static M.LibraryRevisions ToModel(F.LibraryRevisions r) => new(r.All, r.Songs, r.Playlists, r.Favorites, r.Plays);

    // ---- shortcut keys (ADR-0052): the commands, groups and reasons have the same names in both ----

    public static M.ShortcutCommand ToModel(F.ShortcutCommand c) => Enum.Parse<M.ShortcutCommand>(c.ToString());

    public static F.ShortcutCommand ToFfi(M.ShortcutCommand c) => Enum.Parse<F.ShortcutCommand>(c.ToString());

    public static M.Shortcut ToModel(F.Shortcut s) => new(
        ToModel(s.Command),
        s.Group switch
        {
            F.ShortcutGroup.View => M.ShortcutGroup.View,
            F.ShortcutGroup.Go => M.ShortcutGroup.Go,
            _ => M.ShortcutGroup.Playback,
        },
        List(s.Chords, ToModel),
        s.Changed);

    public static M.ShortcutChord ToModel(F.ShortcutChord c) => new(c.Text, c.Caps, c.WhileTyping);

    public static F.PressedKey ToFfi(M.PressedKey k) => new(k.Key, k.Ctrl, k.Cmd, k.Alt, k.Shift, k.Shifted, k.Latin);

    public static M.ShortcutRow ToModel(F.ShortcutRow r) => new(r.Setting, ToModel(r.Shortcut));

    public static F.ShortcutChoice ToFfi(M.ShortcutChoice c) => c switch
    {
        M.ShortcutChoice.Press p => new F.ShortcutChoice.Press(ToFfi(p.Key)),
        M.ShortcutChoice.NoKey => new F.ShortcutChoice.NoKey(),
        _ => new F.ShortcutChoice.Reset(),
    };

    public static M.ShortcutAnswer ToModel(F.ShortcutAnswer a) => a switch
    {
        F.ShortcutAnswer.Waiting => new M.ShortcutAnswer.Waiting(),
        F.ShortcutAnswer.Done d => new M.ShortcutAnswer.Done(List(d.Changes, ToModel)),
        F.ShortcutAnswer.InUse u => new M.ShortcutAnswer.InUse(ToModel(u.Chord), ToModel(u.By), List(u.Changes, ToModel)),
        F.ShortcutAnswer.Refused r => new M.ShortcutAnswer.Refused(r.Chord is null ? null : ToModel(r.Chord), r.Reason switch
        {
            F.ShortcutRefusal.TextEditing => M.ShortcutRefusal.TextEditing,
            F.ShortcutRefusal.Navigation => M.ShortcutRefusal.Navigation,
            F.ShortcutRefusal.System or F.ShortcutRefusal.Browser => M.ShortcutRefusal.System, // no app but the web has a browser's
            F.ShortcutRefusal.App => M.ShortcutRefusal.App,
            _ => M.ShortcutRefusal.UnknownKey,
        }),
        _ => new M.ShortcutAnswer.Cancelled(),
    };

    public static M.ShortcutChange ToModel(F.ShortcutChange c) => new(c.Setting, c.Value);

    public static M.ProState ToModel(F.ProSnapshot p) => new(
        p.Version,
        p.Active,
        p.Source switch
        {
            F.ProSource.Preview => new M.ProSource.Preview(),
            F.ProSource.Store s => new M.ProSource.Purchased(ToModel(s.Value)),
            F.ProSource.Code c => new M.ProSource.Code(c.Suffix),
            F.ProSource.Account a => new M.ProSource.Account(a.Name),
            _ => new M.ProSource.None(),
        },
        p.Preview,
        List(p.Stores, ToModel),
        p.Codes,
        p.Code is { } code ? ToModel(code) : null,
        p.Entering,
        ToModel(p.CodeError),
        p.DevicesInUse,
        p.SignsIn,
        p.SignIn is { } signIn ? ToModel(signIn) : null,
        p.Accounts,
        p.Account is { } account ? ToModel(account) : null,
        p.AccountTask switch
        {
            null => null,
            F.AccountTask.SigningIn => M.AccountTask.SigningIn,
            F.AccountTask.Making => M.AccountTask.Making,
            F.AccountTask.ChangingPassword => M.AccountTask.ChangingPassword,
            F.AccountTask.LoadingDevices => M.AccountTask.LoadingDevices,
            F.AccountTask.SigningOut => M.AccountTask.SigningOut,
            F.AccountTask.Deleting => M.AccountTask.Deleting,
            _ => M.AccountTask.LookingUp,
        },
        ToModel(p.AccountError),
        p.AccountWaitMs,
        p.AccountDevices is { } devices ? List(devices, ToModel) : null,
        p.SignUp switch
        {
            null => null,
            F.SignUp.Open => M.SignUp.Open,
            F.SignUp.WithCode => M.SignUp.WithCode,
            _ => M.SignUp.Closed,
        });

    public static M.ProAccount ToModel(F.ProAccount a) => new(
        a.Name,
        a.State switch
        {
            F.AccountState.On => M.AccountState.On,
            F.AccountState.NoPro => M.AccountState.NoPro,
            F.AccountState.Checking => M.AccountState.Checking,
            F.AccountState.Unchecked => M.AccountState.Unchecked,
            F.AccountState.Paused => M.AccountState.Paused,
            F.AccountState.Expired => M.AccountState.Expired,
            _ => M.AccountState.SignedOut,
        },
        a.CheckedAtMs,
        a.UntilMs,
        ToModel(a.Problem),
        a.ExpiresMs,
        a.Devices,
        a.Limit,
        a.FromCode,
        a.TemporaryPassword);

    public static M.AccountDevice ToModel(F.AccountDevice d) => new(
        d.Id, d.Platform, d.Os, d.Model, d.App, d.FirstMs, d.LastMs, d.ThisDevice);

    private static M.AccountError? ToModel(F.AccountError? e) => e switch
    {
        null => null,
        F.AccountError.Name => M.AccountError.Name,
        F.AccountError.Password => M.AccountError.Password,
        F.AccountError.Wrong => M.AccountError.Wrong,
        F.AccountError.Taken => M.AccountError.Taken,
        F.AccountError.Closed => M.AccountError.Closed,
        F.AccountError.CodeNeeded => M.AccountError.CodeNeeded,
        F.AccountError.CodeInvalid => M.AccountError.CodeInvalid,
        F.AccountError.CodeTaken => M.AccountError.CodeTaken,
        F.AccountError.Limit => M.AccountError.Limit,
        F.AccountError.Blocked => M.AccountError.Blocked,
        F.AccountError.TooManyTries => M.AccountError.TooManyTries,
        F.AccountError.Full => M.AccountError.Full,
        F.AccountError.NoServer => M.AccountError.NoServer,
        F.AccountError.Offline => M.AccountError.Offline,
        F.AccountError.Invalid => M.AccountError.Invalid,
        _ => M.AccountError.Unavailable,
    };

    private static M.CodeError? ToModel(F.CodeError? e) => e switch
    {
        null => null,
        F.CodeError.Malformed => M.CodeError.Malformed,
        F.CodeError.NotListed => M.CodeError.NotListed,
        F.CodeError.Offline => M.CodeError.Offline,
        F.CodeError.Unavailable => M.CodeError.Unavailable,
        F.CodeError.Limit => M.CodeError.Limit,
        F.CodeError.Expired => M.CodeError.Expired,
        F.CodeError.Taken => M.CodeError.Taken,
        _ => M.CodeError.Invalid,
    };

    public static M.ProSignIn ToModel(F.ProSignIn s) => new(
        s.UntilMs,
        s.Needed,
        s.Prompt,
        s.SigningIn,
        ToModel(s.Error),
        s.DevicesInUse,
        s.CodeNeeded);

    public static M.ProCodeStatus ToModel(F.ProCodeStatus c) => new(
        c.Suffix,
        c.State switch
        {
            F.CodeState.On => M.CodeState.On,
            F.CodeState.Checking => M.CodeState.Checking,
            F.CodeState.Unchecked => M.CodeState.Unchecked,
            F.CodeState.Paused => M.CodeState.Paused,
            F.CodeState.Expired => M.CodeState.Expired,
            F.CodeState.SignedOut => M.CodeState.SignedOut,
            _ => M.CodeState.Removed,
        },
        c.CheckedAtMs,
        c.UntilMs,
        ToModel(c.Problem),
        c.CheckAtLaunch,
        c.ExpiresMs,
        c.SignedIn);

    private static M.CodeProblem? ToModel(F.CodeProblem? p) => p switch
    {
        null => null,
        F.CodeProblem.Offline => M.CodeProblem.Offline,
        F.CodeProblem.Unavailable => M.CodeProblem.Unavailable,
        _ => M.CodeProblem.Invalid,
    };

    public static M.ProStore ToModel(F.Store s) => s switch
    {
        F.Store.AppStore => M.ProStore.AppStore,
        F.Store.GooglePlay => M.ProStore.GooglePlay,
        _ => M.ProStore.MicrosoftStore,
    };

    public static M.UpdateState ToModel(F.UpdateSnapshot u) => new(
        u.Version, u.Supported, u.Checking,
        u.Available is null ? null : new M.UpdateInfo(u.Available.Version, u.Available.Url),
        u.LastCheckedMs, u.Auto, u.Error);

    // ---- v0.0.7: Discover, details, comments ------------------------------------------------

    public static M.DiscoverPage ToModel(F.DiscoverPage d) => new(
        d.Request, d.Source,
        List(d.Shelves, s => new M.Shelf(
            s.Id, s.Title,
            s.Style switch
            {
                F.ShelfStyle.Grid => M.ShelfStyle.Grid,
                F.ShelfStyle.Chart => M.ShelfStyle.Chart,
                _ => M.ShelfStyle.Row,
            },
            List(s.Items, ToModel), s.More)),
        d.Error);

    public static M.DetailsPage ToModel(F.DetailsPage d) => new(
        d.Request, ToModel(d.Item), d.Title, d.Subtitle, d.Description,
        d.Image is null ? null : ToModel(d.Image),
        List(d.Facts, ToModel),
        d.Technical is null ? null : new M.TechnicalInfo(
            ToModel(d.Technical.Format), d.Technical.Container, d.Technical.FileSizeBytes, d.Technical.DurationMs,
            d.Technical.Replaygain is null ? null : new M.ReplayGainValues(
                d.Technical.Replaygain.TrackGainDb, d.Technical.Replaygain.TrackPeak,
                d.Technical.Replaygain.AlbumGainDb, d.Technical.Replaygain.AlbumPeak),
            d.Technical.Path),
        d.CommentCount, d.Attribution, d.Error);

    public static M.Fact ToModel(F.Fact f) => f.Key switch
    {
        F.FactKey.Version => new M.Fact(M.FactKind.Version, f.Value),
        F.FactKey.Genre => new M.Fact(M.FactKind.Genre, f.Value),
        F.FactKey.Language => new M.Fact(M.FactKind.Language, f.Value),
        F.FactKey.Released => new M.Fact(M.FactKind.Released, f.Value),
        F.FactKey.Label => new M.Fact(M.FactKind.Label, f.Value),
        F.FactKey.Composer => new M.Fact(M.FactKind.Composer, f.Value),
        F.FactKey.Lyricist => new M.Fact(M.FactKind.Lyricist, f.Value),
        F.FactKey.Arranger => new M.Fact(M.FactKind.Arranger, f.Value),
        F.FactKey.Producer => new M.Fact(M.FactKind.Producer, f.Value),
        F.FactKey.Popularity => new M.Fact(M.FactKind.Popularity, f.Value),
        F.FactKey.Quality => new M.Fact(M.FactKind.Quality, f.Value),
        F.FactKey.Isrc => new M.Fact(M.FactKind.Isrc, f.Value),
        F.FactKey.Disc => new M.Fact(M.FactKind.Disc, f.Value),
        F.FactKey.Track => new M.Fact(M.FactKind.Track, f.Value),
        F.FactKey.Other o => new M.Fact(M.FactKind.Other, f.Value, o.Text),
        _ => new M.Fact(M.FactKind.Other, f.Value, string.Empty),
    };

    public static M.AudioFormat ToModel(F.AudioFormat a) => new(
        a.Codec, a.SampleRateHz, a.BitDepth, a.Channels, a.BitrateKbps, a.Lossless,
        a.Quality switch
        {
            null => null,
            F.QualityLabel.HiResLossless => M.QualityLabel.HiResLossless,
            F.QualityLabel.Lossless => M.QualityLabel.Lossless,
            F.QualityLabel.High => M.QualityLabel.High,
            _ => M.QualityLabel.Standard,
        });

    public static M.CommentsPage ToModel(F.CommentsPage c) => new(
        c.Request, ToModel(c.Item), List(c.Hot, ToModel), List(c.Comments, ToModel), c.Total, c.Next, c.Attribution, c.Error);

    public static M.CommentEntry ToModel(F.CommentEntry c) =>
        new(c.Id, c.Author, c.Avatar is null ? null : ToModel(c.Avatar), c.Text, c.Likes, c.TimeMs, c.Replies);

    public static M.ItemRef ToModel(F.ItemRef i) => i switch
    {
        F.ItemRef.Track t => new M.ItemRef.Track(t.Id),
        F.ItemRef.Album a => new M.ItemRef.Album(a.Id),
        F.ItemRef.Artist a => new M.ItemRef.Artist(a.Id),
        F.ItemRef.File f => new M.ItemRef.File(f.Path),
        F.ItemRef.Source s => new M.ItemRef.Source(s.Plugin, ToModel(s.ItemKind), s.Id),
        _ => throw new ArgumentOutOfRangeException(nameof(i), i, "unknown item reference"),
    };

    // ---- v0.0.8 (ADR-0024 to ADR-0026) -----------------------------------------------------------

    public static M.StreamingQuality ToModel(F.StreamingQuality q) => q switch
    {
        F.StreamingQuality.Master => M.StreamingQuality.Master,
        F.StreamingQuality.HiRes => M.StreamingQuality.HiRes,
        F.StreamingQuality.Lossless => M.StreamingQuality.Lossless,
        F.StreamingQuality.High => M.StreamingQuality.High,
        F.StreamingQuality.Normal => M.StreamingQuality.Normal,
        F.StreamingQuality.Low => M.StreamingQuality.Low,
        _ => M.StreamingQuality.Auto,
    };

    public static M.DownloadQuality ToModel(F.DownloadQuality q) => q switch
    {
        F.DownloadQuality.High => M.DownloadQuality.High,
        F.DownloadQuality.Normal => M.DownloadQuality.Normal,
        F.DownloadQuality.Low => M.DownloadQuality.Low,
        _ => M.DownloadQuality.Original,
    };

    public static M.DownloadTags ToModel(F.DownloadTags t) =>
        new(t.Title, t.Artist, t.Album, t.AlbumArtist, t.Track, t.Disc, t.Year, t.Genre, t.Cover, t.Lyrics);

    public static M.DownloadSettings ToModel(F.DownloadSettings d) => new(
        d.Folder, ToModel(d.Quality), d.NameTemplate, d.AddMissingTags, ToModel(d.Tags ?? new F.DownloadTags()), d.SaveLrcFiles,
        d.SaveCoverImage, d.WifiOnly, d.AtOnce, d.AskEachTime);

    /// <summary>The Download sheet's choices (ADR-0041); null tags are all on.</summary>
    public static M.DownloadChoices ToModel(F.DownloadChoices c) => new(
        c.Folder, ToModel(c.Quality), c.AddMissingTags, ToModel(c.Tags ?? new F.DownloadTags()), c.SaveLrcFiles, c.SaveCoverImage,
        c.UseNextTime, c.DontAskAgain);

    public static M.MiniPlayerSettings ToModel(F.MiniPlayerSettings m) => new(
        m.KeepOnTop, m.OpenWhenWindowClosed, m.ShowLyricsLine, m.AndroidPip,
        ToModel(m.Layout),
        ToModel(m.Shape),
        m.Size switch
        {
            F.MiniPlayerSize.Small => M.MiniPlayerSize.Small,
            F.MiniPlayerSize.Large => M.MiniPlayerSize.Large,
            F.MiniPlayerSize.Custom => M.MiniPlayerSize.Custom,
            _ => M.MiniPlayerSize.Medium,
        },
        m.Width, m.Height, m.HideAtEdge);

    private static M.MiniPlayerLayout ToModel(F.MiniPlayerLayout l) => l switch
    {
        F.MiniPlayerLayout.Cover => M.MiniPlayerLayout.Cover,
        F.MiniPlayerLayout.Bar => M.MiniPlayerLayout.Bar,
        _ => M.MiniPlayerLayout.Card,
    };

    private static M.MiniPlayerShape ToModel(F.MiniPlayerShape s) => s switch
    {
        F.MiniPlayerShape.Square => M.MiniPlayerShape.Square,
        F.MiniPlayerShape.Capsule => M.MiniPlayerShape.Capsule,
        _ => M.MiniPlayerShape.Rounded,
    };

    /// <summary>The mini player's window (ADR-0049), every length as the core has it.</summary>
    public static M.MiniWindow ToModel(F.MiniWindow w) => new(
        ToModel(w.Layout),
        ToModel(w.Shape),
        w.Width,
        w.Height,
        new M.MiniWindowLimits(w.Limits.MinWidth, w.Limits.MinHeight, w.Limits.MaxWidth, w.Limits.MaxHeight, w.Limits.Square),
        w.Corner,
        w.Padding,
        w.EndPadding,
        w.Inset,
        w.Cover,
        w.CoverCorner,
        w.Gap,
        w.Lines switch
        {
            F.MiniWindowLines.One => M.MiniWindowLines.One,
            F.MiniWindowLines.Three => M.MiniWindowLines.Three,
            _ => M.MiniWindowLines.Two,
        },
        w.Lyrics,
        w.LyricsLine,
        w.Title,
        w.Second,
        w.Lyric,
        w.Play,
        w.Skip,
        w.Glyph,
        w.Close,
        w.CloseAt switch
        {
            F.MiniWindowClose.End => M.MiniWindowClose.End,
            F.MiniWindowClose.Top => M.MiniWindowClose.Top,
            _ => M.MiniWindowClose.Corner,
        },
        w.Progress == F.MiniWindowProgress.Ring ? M.MiniWindowProgress.Ring : M.MiniWindowProgress.Line,
        w.ProgressWidth,
        w.ProgressInset,
        w.HideAtEdge,
        w.CornerScale,
        w.TextScale);

    public static M.WindowRect ToModel(F.WindowRect r) => new(r.X, r.Y, r.Width, r.Height);

    public static M.WindowDock ToModel(F.WindowDock d) => new(
        d.Edge switch
        {
            F.WindowEdge.Right => M.WindowEdge.Right,
            F.WindowEdge.Top => M.WindowEdge.Top,
            _ => M.WindowEdge.Left,
        },
        ToModel(d.Shown), ToModel(d.Hidden), ToModel(d.Tab));

    public static M.NameField ToModel(F.TemplateField f) => f switch
    {
        F.TemplateField.Artist => M.NameField.Artist,
        F.TemplateField.AlbumArtist => M.NameField.AlbumArtist,
        F.TemplateField.Album => M.NameField.Album,
        F.TemplateField.Title => M.NameField.Title,
        F.TemplateField.Track => M.NameField.Track,
        F.TemplateField.Disc => M.NameField.Disc,
        F.TemplateField.Year => M.NameField.Year,
        _ => M.NameField.Source,
    };

    public static M.NameSeparator ToModel(F.TemplateSeparator s) => s switch
    {
        F.TemplateSeparator.Dash => M.NameSeparator.Dash,
        F.TemplateSeparator.Dot => M.NameSeparator.Dot,
        _ => M.NameSeparator.Space,
    };

    public static M.NamePart ToModel(F.TemplatePart p) => p switch
    {
        F.TemplatePart.Field f => new M.NamePart.Field(ToModel(f.Value)),
        F.TemplatePart.Separator s => new M.NamePart.Separator(ToModel(s.Value)),
        F.TemplatePart.Text t => new M.NamePart.Text(t.Value),
        _ => new M.NamePart.Folder(),
    };

    public static M.NameIssue ToModel(F.TemplateIssue i) => i switch
    {
        F.TemplateIssue.UnknownField u => new M.NameIssue.UnknownField(u.Name),
        F.TemplateIssue.Unclosed => new M.NameIssue.Unclosed(),
        F.TemplateIssue.EmptyFolder => new M.NameIssue.EmptyFolder(),
        F.TemplateIssue.EndsWithFolder => new M.NameIssue.EndsWithFolder(),
        F.TemplateIssue.NoTitle => new M.NameIssue.NoTitle(),
        _ => new M.NameIssue.Empty(),
    };

    public static M.ShownTemplate ToModel(F.DownloadTemplate t) =>
        new(List(t.Parts, ToModel), List(t.Issues, ToModel), t.Valid, t.Preview);

    public static M.QualityNote ToModel(F.QualityNote n) => n switch
    {
        F.QualityNote.SetInService s => new M.QualityNote.SetInService(s.Service),
        _ => new M.QualityNote.FilesPlayAsTheyAre(),
    };

    public static M.SourceLibraryPart ToModel(F.SourceLibraryPart p) => p switch
    {
        F.SourceLibraryPart.LikedAlbums => M.SourceLibraryPart.LikedAlbums,
        F.SourceLibraryPart.LikedArtists => M.SourceLibraryPart.LikedArtists,
        F.SourceLibraryPart.Playlists => M.SourceLibraryPart.Playlists,
        _ => M.SourceLibraryPart.LikedSongs,
    };

    public static M.SourceLibraryEntry ToModel(F.SourceLibraryEntry e) => new(ToModel(e.Item), e.Owned, e.SongsListed);

    public static M.SourceLibraryState ToModel(F.SourceLibrarySnapshot s) => new(
        s.Version,
        List(s.Sources, source => new M.SourceLibrary(
            source.Plugin,
            source.Name,
            string.IsNullOrWhiteSpace(source.Attribution) ? null : source.Attribution,
            List(source.Lists, l => new M.SourceLibraryList(ToModel(l.Part), List(l.Entries, ToModel), l.Total, l.Next, l.RefreshedAtMs, l.Loading, l.Error)))));

    public static M.SourceLibraryMorePage ToModel(F.SourceLibraryPage p) =>
        new(p.Request, p.Plugin, ToModel(p.Part), List(p.Entries, ToModel), p.Next, p.Error);

    public static M.DownloadsState ToModel(F.DownloadsSnapshot d) => new(
        d.Version,
        d.Folder,
        List(d.Items, i => new M.DownloadItem(i.Id, ToModel(i.Track), ToModel(i.State), i.BytesDone, i.BytesTotal, i.Path, i.LibraryId, i.Original, i.Source)),
        d.BytesUsed,
        d.Paused switch
        {
            F.DownloadsPaused.Offline => M.DownloadsPaused.Offline,
            F.DownloadsPaused.Metered => M.DownloadsPaused.Metered,
            _ => null,
        });

    public static M.DownloadState ToModel(F.DownloadState s) => s switch
    {
        F.DownloadState.Downloading => new M.DownloadState.Downloading(),
        F.DownloadState.Done => new M.DownloadState.Done(),
        F.DownloadState.Failed f => new M.DownloadState.Failed(f.Error switch
        {
            F.DownloadError.NotAllowed n => new M.DownloadError.NotAllowed(n.Service),
            F.DownloadError.NotOffered n => new M.DownloadError.NotOffered(n.Service),
            F.DownloadError.Preview p => new M.DownloadError.Preview(p.Service),
            F.DownloadError.Protected p => new M.DownloadError.Protected(p.Service),
            F.DownloadError.Network n => new M.DownloadError.Network(n.Message),
            F.DownloadError.Storage n => new M.DownloadError.Storage(n.Message),
            F.DownloadError.Other o => new M.DownloadError.Other(o.Message),
            _ => new M.DownloadError.Other(string.Empty),
        }),
        _ => new M.DownloadState.Queued(),
    };

    public static F.StreamingQuality ToFfi(M.StreamingQuality q) => q switch
    {
        M.StreamingQuality.Master => F.StreamingQuality.Master,
        M.StreamingQuality.HiRes => F.StreamingQuality.HiRes,
        M.StreamingQuality.Lossless => F.StreamingQuality.Lossless,
        M.StreamingQuality.High => F.StreamingQuality.High,
        M.StreamingQuality.Normal => F.StreamingQuality.Normal,
        M.StreamingQuality.Low => F.StreamingQuality.Low,
        _ => F.StreamingQuality.Auto,
    };

    public static F.DownloadQuality ToFfi(M.DownloadQuality q) => q switch
    {
        M.DownloadQuality.High => F.DownloadQuality.High,
        M.DownloadQuality.Normal => F.DownloadQuality.Normal,
        M.DownloadQuality.Low => F.DownloadQuality.Low,
        _ => F.DownloadQuality.Original,
    };

    public static F.DownloadTags ToFfi(M.DownloadTags t) =>
        new(t.Title, t.Artist, t.Album, t.AlbumArtist, t.Track, t.Disc, t.Year, t.Genre, t.Cover, t.Lyrics);

    public static F.DownloadSettings ToFfi(M.DownloadSettings d) => new(
        d.Folder, ToFfi(d.Quality), d.NameTemplate, d.AddMissingTags, ToFfi(d.Tags), d.SaveLrcFiles, d.SaveCoverImage, d.WifiOnly,
        Math.Clamp(d.AtOnce, M.DownloadSettings.MinAtOnce, M.DownloadSettings.MaxAtOnce), d.AskEachTime);

    /// <summary>The Download sheet's choices (ADR-0041).</summary>
    public static F.DownloadChoices ToFfi(M.DownloadChoices c) => new(
        c.Folder, ToFfi(c.Quality), c.AddMissingTags, ToFfi(c.Tags), c.SaveLrcFiles, c.SaveCoverImage, c.UseNextTime, c.DontAskAgain);

    public static F.MiniPlayerSettings ToFfi(M.MiniPlayerSettings m) => new(
        m.KeepOnTop, m.OpenWhenWindowClosed, m.ShowLyricsLine, m.AndroidPip,
        ToFfi(m.Layout),
        ToFfi(m.Shape),
        m.Size switch
        {
            M.MiniPlayerSize.Small => F.MiniPlayerSize.Small,
            M.MiniPlayerSize.Large => F.MiniPlayerSize.Large,
            M.MiniPlayerSize.Custom => F.MiniPlayerSize.Custom,
            _ => F.MiniPlayerSize.Medium,
        },
        m.Width, m.Height, m.HideAtEdge);

    private static F.MiniPlayerLayout ToFfi(M.MiniPlayerLayout l) => l switch
    {
        M.MiniPlayerLayout.Cover => F.MiniPlayerLayout.Cover,
        M.MiniPlayerLayout.Bar => F.MiniPlayerLayout.Bar,
        _ => F.MiniPlayerLayout.Card,
    };

    private static F.MiniPlayerShape ToFfi(M.MiniPlayerShape s) => s switch
    {
        M.MiniPlayerShape.Square => F.MiniPlayerShape.Square,
        M.MiniPlayerShape.Capsule => F.MiniPlayerShape.Capsule,
        _ => F.MiniPlayerShape.Rounded,
    };

    /// <summary>The window as the core has it, to be made again at another size.</summary>
    public static F.MiniWindow ToFfi(M.MiniWindow w) => new(
        ToFfi(w.Layout),
        ToFfi(w.Shape),
        w.Width,
        w.Height,
        new F.MiniWindowLimits(w.Limits.MinWidth, w.Limits.MinHeight, w.Limits.MaxWidth, w.Limits.MaxHeight, w.Limits.Square),
        w.Corner,
        w.Padding,
        w.EndPadding,
        w.Inset,
        w.Cover,
        w.CoverCorner,
        w.Gap,
        w.Lines switch
        {
            M.MiniWindowLines.One => F.MiniWindowLines.One,
            M.MiniWindowLines.Three => F.MiniWindowLines.Three,
            _ => F.MiniWindowLines.Two,
        },
        w.Lyrics,
        w.LyricsLine,
        w.Title,
        w.Second,
        w.Lyric,
        w.Play,
        w.Skip,
        w.Glyph,
        w.Close,
        w.CloseAt switch
        {
            M.MiniWindowClose.End => F.MiniWindowClose.End,
            M.MiniWindowClose.Top => F.MiniWindowClose.Top,
            _ => F.MiniWindowClose.Corner,
        },
        w.Progress == M.MiniWindowProgress.Ring ? F.MiniWindowProgress.Ring : F.MiniWindowProgress.Line,
        w.ProgressWidth,
        w.ProgressInset,
        w.HideAtEdge,
        w.CornerScale,
        w.TextScale);

    public static F.WindowRect ToFfi(M.WindowRect r) => new(r.X, r.Y, r.Width, r.Height);

    public static F.WindowScreen ToFfi(M.WindowScreen s) => new(ToFfi(s.Bounds), ToFfi(s.Work));

    public static F.TemplateField ToFfi(M.NameField f) => f switch
    {
        M.NameField.Artist => F.TemplateField.Artist,
        M.NameField.AlbumArtist => F.TemplateField.AlbumArtist,
        M.NameField.Album => F.TemplateField.Album,
        M.NameField.Title => F.TemplateField.Title,
        M.NameField.Track => F.TemplateField.Track,
        M.NameField.Disc => F.TemplateField.Disc,
        M.NameField.Year => F.TemplateField.Year,
        _ => F.TemplateField.Source,
    };

    public static F.TemplateSeparator ToFfi(M.NameSeparator s) => s switch
    {
        M.NameSeparator.Dash => F.TemplateSeparator.Dash,
        M.NameSeparator.Dot => F.TemplateSeparator.Dot,
        _ => F.TemplateSeparator.Space,
    };

    public static F.TemplatePart ToFfi(M.NamePart p) => p switch
    {
        M.NamePart.Field f => new F.TemplatePart.Field(ToFfi(f.Value)),
        M.NamePart.Separator s => new F.TemplatePart.Separator(ToFfi(s.Value)),
        M.NamePart.Text t => new F.TemplatePart.Text(t.Value),
        _ => new F.TemplatePart.Folder(),
    };

    /// <summary>A picker's edit; indexes below 0 (Move Left on the first chip) are 0.</summary>
    public static F.TemplateEdit ToFfi(M.NameEdit e) => e switch
    {
        M.NameEdit.Add a => new F.TemplateEdit.Add(ToFfi(a.Part)),
        M.NameEdit.Remove r => new F.TemplateEdit.Remove((uint)Math.Max(r.Index, 0)),
        M.NameEdit.Move m => new F.TemplateEdit.Move((uint)Math.Max(m.From, 0), (uint)Math.Max(m.To, 0)),
        _ => throw new ArgumentException("not one of the name picker's edits", nameof(e)),
    };

    public static F.SourceLibraryPart ToFfi(M.SourceLibraryPart p) => p switch
    {
        M.SourceLibraryPart.LikedAlbums => F.SourceLibraryPart.LikedAlbums,
        M.SourceLibraryPart.LikedArtists => F.SourceLibraryPart.LikedArtists,
        M.SourceLibraryPart.Playlists => F.SourceLibraryPart.Playlists,
        _ => F.SourceLibraryPart.LikedSongs,
    };

    public static F.DownloadTarget ToFfi(M.DownloadTarget t) => t switch
    {
        M.DownloadTarget.Track track => new F.DownloadTarget.Track(ToFfi(track.Value)),
        M.DownloadTarget.Collection c => new F.DownloadTarget.Collection(c.Plugin, c.Id, ToFfi(c.Kind)),
        _ => throw new ArgumentOutOfRangeException(nameof(t), t, "unknown download target"),
    };

    // ---- to the core --------------------------------------------------------------------------

    public static F.Command ToFfi(M.CoreCommand c) => c switch
    {
        M.CoreCommand.Play => new F.Command.Play(),
        M.CoreCommand.Pause => new F.Command.Pause(),
        M.CoreCommand.TogglePlayPause => new F.Command.TogglePlayPause(),
        M.CoreCommand.Stop => new F.Command.Stop(),
        M.CoreCommand.Next => new F.Command.Next(),
        M.CoreCommand.Previous => new F.Command.Previous(),
        M.CoreCommand.Seek s => new F.Command.Seek(s.PositionMs),
        M.CoreCommand.SetVolume v => new F.Command.SetVolume(Math.Clamp(v.Volume, 0f, 1f)),
        M.CoreCommand.SetMuted m => new F.Command.SetMuted(m.Muted),
        M.CoreCommand.PlayTracks p => new F.Command.PlayTracks(List(p.Tracks, ToFfi), p.Start),
        M.CoreCommand.Enqueue e => new F.Command.Enqueue(List(e.Tracks, ToFfi), e.PlayNext),
        M.CoreCommand.PlayCollection p => new F.Command.PlayCollection(ToFfi(p.Collection), p.Start, p.Shuffle),
        M.CoreCommand.EnqueueCollection e => new F.Command.EnqueueCollection(ToFfi(e.Collection), e.PlayNext),
        M.CoreCommand.RemoveFromQueue r => new F.Command.RemoveFromQueue(r.Uid),
        M.CoreCommand.MoveInQueue m => new F.Command.MoveInQueue(m.Uid, m.To),
        M.CoreCommand.JumpTo j => new F.Command.JumpTo(j.Uid),
        M.CoreCommand.ClearQueue => new F.Command.ClearQueue(),
        M.CoreCommand.SetShuffle s => new F.Command.SetShuffle(s.On),
        M.CoreCommand.SetRepeat r => new F.Command.SetRepeat(ToFfi(r.Mode)),
        M.CoreCommand.SetSettings s => new F.Command.SetSettings(ToFfi(s.Settings)),
        M.CoreCommand.SetEq e => new F.Command.SetEq(ToFfi(e.Eq)),
        M.CoreCommand.SetReplayGain r => new F.Command.SetReplayGain(ToFfi(r.Mode), r.PreampDb),
        M.CoreCommand.SetCrossfade x => new F.Command.SetCrossfade(ToFfi(x.Crossfade)),
        M.CoreCommand.SetOutputDevice d => new F.Command.SetOutputDevice(d.Name),
        M.CoreCommand.RefreshDevices => new F.Command.RefreshDevices(),
        M.CoreCommand.AddRoot a => new F.Command.AddRoot(a.Path),
        M.CoreCommand.RemoveRoot r => new F.Command.RemoveRoot(r.Path),
        M.CoreCommand.Rescan => new F.Command.Rescan(),
        M.CoreCommand.CreatePlaylist p => new F.Command.CreatePlaylist(p.Name, List(p.Tracks, ToFfi)),
        M.CoreCommand.RenamePlaylist r => new F.Command.RenamePlaylist(r.Id, r.Name),
        M.CoreCommand.DeletePlaylist d => new F.Command.DeletePlaylist(d.Id),
        M.CoreCommand.AddToPlaylist a => new F.Command.AddToPlaylist(a.Id, List(a.Tracks, ToFfi)),
        M.CoreCommand.AddCollectionToPlaylist a => new F.Command.AddCollectionToPlaylist(a.Id, ToFfi(a.Collection)),
        M.CoreCommand.RemoveFromPlaylist r => new F.Command.RemoveFromPlaylist(r.Id, r.Entries.ToArray()),
        M.CoreCommand.MovePlaylistEntry m => new F.Command.MovePlaylistEntry(m.Id, m.Entry, m.To),
        M.CoreCommand.ImportPlaylist i => new F.Command.ImportPlaylist(i.Path),
        M.CoreCommand.CancelPlaylistImport cancel => new F.Command.CancelPlaylistImport(cancel.Request),
        M.CoreCommand.RefreshForYou r => new F.Command.RefreshForYou(r.Plugin),
        M.CoreCommand.StartRadio => new F.Command.StartRadio(),
        M.CoreCommand.StopRadio => new F.Command.StopRadio(),
        M.CoreCommand.GroupSongs gs => new F.Command.GroupSongs(ToFfi(gs.Collection), ToFfi(gs.By)),
        M.CoreCommand.CancelGrouping => new F.Command.CancelGrouping(),
        M.CoreCommand.SortPlaylistByGroups sp => new F.Command.SortPlaylistByGroups(sp.Id),
        M.CoreCommand.MakeGroupPlaylists mg => new F.Command.MakeGroupPlaylists(List(mg.Names, n => new F.GroupName(n.Group, n.Name))),
        M.CoreCommand.ChooseTextModel use => new F.Command.ChooseTextModel(use.Id),
        M.CoreCommand.DownloadTextModel dt => new F.Command.DownloadTextModel(dt.Id),
        M.CoreCommand.CancelTextModelDownload ct => new F.Command.CancelTextModelDownload(ct.Id),
        M.CoreCommand.DeleteTextModel del => new F.Command.DeleteTextModel(del.Id),
        M.CoreCommand.ClearSortingResults => new F.Command.ClearSortingResults(),
        M.CoreCommand.SetFavorite f => new F.Command.SetFavorite(ToFfi(f.Track), f.Favorite),
        M.CoreCommand.InstallPlugin i => new F.Command.InstallPlugin(i.Path),
        M.CoreCommand.UninstallPlugin u => new F.Command.UninstallPlugin(u.Id),
        M.CoreCommand.SetPluginEnabled p => new F.Command.SetPluginEnabled(p.Id, p.Enabled),
        M.CoreCommand.SetPluginSettings p => new F.Command.SetPluginSettings(p.Id, p.SettingsJson),
        M.CoreCommand.AllowCommunityPlugins => new F.Command.AllowCommunityPlugins(),
        M.CoreCommand.BeginLogin b => new F.Command.BeginLogin(b.Plugin, ToFfi(b.Method)),
        M.CoreCommand.ConnectSource cs => new F.Command.ConnectSource(cs.Preset, cs.Address, ToFfi(cs.Method)),
        M.CoreCommand.SubmitLogin s => new F.Command.SubmitLogin(
            s.Plugin, s.Flow, s.Fields.GroupBy(kv => kv.Key).ToDictionary(g => g.Key, g => g.Last().Value)),
        M.CoreCommand.CancelLogin x => new F.Command.CancelLogin(x.Plugin, x.Flow),
        M.CoreCommand.Logout l => new F.Command.Logout(l.Plugin),
        M.CoreCommand.AddAccount a => new F.Command.AddAccount(a.Plugin, ToFfi(a.Method)),
        M.CoreCommand.SwitchAccount sw => new F.Command.SwitchAccount(sw.Plugin, sw.Account),
        M.CoreCommand.SignOutAccount so => new F.Command.SignOutAccount(so.Plugin, so.Account),
        M.CoreCommand.Search s => new F.Command.Search(s.Query, ToFfi(s.Scope)),
        M.CoreCommand.Browse b => new F.Command.Browse(b.Plugin, b.Node, b.Page),
        M.CoreCommand.Remote r => new F.Command.Remote(ToFfi(r.Action)),
        M.CoreCommand.ResetPluginSettings r => new F.Command.ResetPluginSettings(r.Plugin),
        M.CoreCommand.MakeLyrics m => new F.Command.MakeLyrics(ToFfi(m.Song)),
        M.CoreCommand.CancelLyrics x => new F.Command.CancelLyrics(x.Job),
        M.CoreCommand.DeleteMadeLyrics d => new F.Command.DeleteMadeLyrics(ToFfi(d.Song)),
        M.CoreCommand.AllowAudioUpload a => new F.Command.AllowAudioUpload(a.Plugin, a.Origin),
        M.CoreCommand.RevokeAudioUpload r => new F.Command.RevokeAudioUpload(r.Plugin, r.Origin),
        M.CoreCommand.ChooseSpeechModel use => new F.Command.ChooseSpeechModel(use.Id),
        M.CoreCommand.DownloadSpeechModel d => new F.Command.DownloadSpeechModel(d.Id),
        M.CoreCommand.CancelSpeechModelDownload x => new F.Command.CancelSpeechModelDownload(x.Id),
        M.CoreCommand.DeleteSpeechModel d => new F.Command.DeleteSpeechModel(d.Id),
        M.CoreCommand.EnterCode e => new F.Command.EnterCode(e.Code),
        M.CoreCommand.RemoveCode => new F.Command.RemoveCode(),
        M.CoreCommand.CheckCode => new F.Command.CheckCode(),
        M.CoreCommand.SignInDevice => new F.Command.SignInDevice(),
        M.CoreCommand.PutOffSignIn => new F.Command.PutOffSignIn(),
        M.CoreCommand.LookForAccounts => new F.Command.LookForAccounts(),
        M.CoreCommand.SignInAccount a => new F.Command.SignInAccount(a.Name, a.Password, a.InsteadOf),
        M.CoreCommand.MakeAccount a => new F.Command.MakeAccount(a.Name, a.Password, a.Code),
        M.CoreCommand.LeaveAccount => new F.Command.LeaveAccount(),
        M.CoreCommand.ChangeAccountPassword a => new F.Command.ChangeAccountPassword(a.Current, a.New),
        M.CoreCommand.LoadAccountDevices => new F.Command.LoadAccountDevices(),
        M.CoreCommand.SignOutAccountDevices a => new F.Command.SignOutAccountDevices(a.Device),
        M.CoreCommand.DeleteAccount a => new F.Command.DeleteAccount(a.Password),
        M.CoreCommand.ForgetAccountError => new F.Command.ForgetAccountError(),
        M.CoreCommand.CheckForUpdates => new F.Command.CheckForUpdates(),
        M.CoreCommand.Discover d => new F.Command.Discover(d.Source),
        M.CoreCommand.Details d => new F.Command.Details(ToFfi(d.Item)),
        M.CoreCommand.Comments x => new F.Command.Comments(ToFfi(x.Item), x.Page),
        M.CoreCommand.SetNetworkState n => new F.Command.SetNetworkState(n.Online, n.Metered),
        M.CoreCommand.SetProxyPassword p => new F.Command.SetProxyPassword(p.Password),
        M.CoreCommand.SearchMore m => new F.Command.SearchMore(m.Plugin, ToFfi(m.Kind), m.Cursor),
        M.CoreCommand.RefreshSourceLibrary r => new F.Command.RefreshSourceLibrary(r.Plugin),
        M.CoreCommand.SourceLibraryMore m => new F.Command.SourceLibraryMore(m.Plugin, ToFfi(m.Part), m.Cursor),
        M.CoreCommand.SavePlaylistCopy s => new F.Command.SavePlaylistCopy(s.Plugin, s.Id, s.Name),
        M.CoreCommand.Download d => new F.Command.Download(ToFfi(d.Target), d.Choices is null ? null : ToFfi(d.Choices)),
        M.CoreCommand.CancelDownload x => new F.Command.CancelDownload(x.Id),
        M.CoreCommand.RetryDownload r => new F.Command.RetryDownload(r.Id),
        M.CoreCommand.RemoveDownload r => new F.Command.RemoveDownload(r.Id),
        M.CoreCommand.RemoveAllDownloads => new F.Command.RemoveAllDownloads(),
        M.CoreCommand.Refresh r => new F.Command.Refresh(ToFfi(r.Page)),
        M.CoreCommand.CancelCollectionLoading x => new F.Command.CancelCollectionLoading(x.Request),
        M.CoreCommand.TrySettings t => new F.Command.TrySettings(ToFfi(t.Settings)),
        M.CoreCommand.TryPluginSettings t => new F.Command.TryPluginSettings(t.Id, t.SettingsJson),
        M.CoreCommand.KeepTrial => new F.Command.KeepTrial(),
        M.CoreCommand.UndoTrial => new F.Command.UndoTrial(),
        _ => throw new ArgumentOutOfRangeException(nameof(c), c, "unknown command"),
    };

    /// <summary>A page whose Refresh the core runs (ADR-0044).</summary>
    public static F.RefreshPage ToFfi(M.RefreshPage p) => p switch
    {
        M.RefreshPage.Home h => new F.RefreshPage.Home(h.WithForYou),
        M.RefreshPage.ForYou => new F.RefreshPage.ForYou(),
        M.RefreshPage.Songs => new F.RefreshPage.Songs(),
        M.RefreshPage.Albums => new F.RefreshPage.Albums(),
        M.RefreshPage.Artists => new F.RefreshPage.Artists(),
        M.RefreshPage.Playlists => new F.RefreshPage.Playlists(),
        M.RefreshPage.Favourites => new F.RefreshPage.Favourites(),
        M.RefreshPage.Playlist x => new F.RefreshPage.Playlist(x.Id),
        M.RefreshPage.Album x => new F.RefreshPage.Album(x.Id),
        M.RefreshPage.Artist x => new F.RefreshPage.Artist(x.Id),
        M.RefreshPage.Search s => new F.RefreshPage.Search(s.Query, ToFfi(s.Scope)),
        M.RefreshPage.Discover d => new F.RefreshPage.Discover(d.SourceId),
        M.RefreshPage.Source s => new F.RefreshPage.Source(s.Plugin, s.Node, s.Kind is { } kind ? ToFfi(kind) : null),
        _ => throw new ArgumentOutOfRangeException(nameof(p), p, "unknown page"),
    };

    public static F.RemoteAction ToFfi(M.RemoteAction a) => a switch
    {
        M.RemoteAction.Refresh => new F.RemoteAction.Refresh(),
        M.RemoteAction.Transfer t => new F.RemoteAction.Transfer(t.Device),
        M.RemoteAction.SetVolume v => new F.RemoteAction.SetVolume(Math.Min(v.Percent, 100u)),
        M.RemoteAction.End => new F.RemoteAction.End(),
        _ => throw new ArgumentOutOfRangeException(nameof(a), a, "unknown remote action"),
    };

    public static F.SongRef ToFfi(M.SongRef s) => s switch
    {
        M.SongRef.Library l => new F.SongRef.Library(l.Id),
        _ => new F.SongRef.Current(),
    };

    public static F.ItemRef ToFfi(M.ItemRef i) => i switch
    {
        M.ItemRef.Track t => new F.ItemRef.Track(t.Id),
        M.ItemRef.Album a => new F.ItemRef.Album(a.Id),
        M.ItemRef.Artist a => new F.ItemRef.Artist(a.Id),
        M.ItemRef.File f => new F.ItemRef.File(f.Path),
        M.ItemRef.Source s => new F.ItemRef.Source(s.Plugin, ToFfi(s.Kind), s.Id),
        _ => throw new ArgumentOutOfRangeException(nameof(i), i, "unknown item reference"),
    };

    public static F.ItemKind ToFfi(M.ItemKind k) => k switch
    {
        M.ItemKind.Album => F.ItemKind.Album,
        M.ItemKind.Artist => F.ItemKind.Artist,
        M.ItemKind.Playlist => F.ItemKind.Playlist,
        M.ItemKind.Folder => F.ItemKind.Folder,
        _ => F.ItemKind.Track,
    };

    public static F.StoreEntitlement ToFfi(M.StoreEntitlement e) => new(
        e.Store switch
        {
            M.ProStore.AppStore => F.Store.AppStore,
            M.ProStore.GooglePlay => F.Store.GooglePlay,
            _ => F.Store.MicrosoftStore,
        },
        e.Product, e.Active, e.Transaction);

    public static F.TrackRef ToFfi(M.TrackRef t) => t switch
    {
        M.TrackRef.Library l => new F.TrackRef.Library(l.Id),
        M.TrackRef.File f => new F.TrackRef.File(f.Path),
        M.TrackRef.Source s => new F.TrackRef.Source(new F.SourceTrack(
            s.Track.Plugin, s.Track.Id, s.Track.Title, s.Track.Artist, s.Track.Album, s.Track.DurationMs,
            s.Track.ArtworkUrl, s.Track.Isrc, s.Track.ArtistId, s.Track.AlbumId)),
        _ => throw new ArgumentOutOfRangeException(nameof(t), t, "unknown track reference"),
    };

    public static F.Collection ToFfi(M.Collection c) => c switch
    {
        M.Collection.Album a => new F.Collection.Album(a.Id),
        M.Collection.Artist a => new F.Collection.Artist(a.Id),
        M.Collection.Playlist p => new F.Collection.Playlist(p.Id),
        M.Collection.Favorites => new F.Collection.Favorites(),
        M.Collection.Songs s => new F.Collection.Songs(ToFfi(s.Sort), s.Descending),
        M.Collection.Tracks t => new F.Collection.Tracks(List(t.Items, ToFfi)),
        M.Collection.Source s => new F.Collection.Source(s.Plugin, s.Id, ToFfi(s.Kind)),
        M.Collection.LikedSongs l => new F.Collection.LikedSongs(l.Plugin),
        _ => throw new ArgumentOutOfRangeException(nameof(c), c, "unknown collection"),
    };

    public static F.SearchScope ToFfi(M.SearchScope s) => s switch
    {
        M.SearchScope.Library => new F.SearchScope.Library(),
        M.SearchScope.Plugin p => new F.SearchScope.Plugin(p.Id),
        _ => new F.SearchScope.All(),
    };

    public static F.RepeatMode ToFfi(M.RepeatMode r) => r switch
    {
        M.RepeatMode.All => F.RepeatMode.All,
        M.RepeatMode.One => F.RepeatMode.One,
        _ => F.RepeatMode.Off,
    };

    public static F.ReplayGainMode ToFfi(M.ReplayGainMode r) => r switch
    {
        M.ReplayGainMode.Track => F.ReplayGainMode.Track,
        M.ReplayGainMode.Album => F.ReplayGainMode.Album,
        _ => F.ReplayGainMode.Off,
    };

    public static F.AuthMethod ToFfi(M.AuthMethod a) => a switch
    {
        M.AuthMethod.Qr => F.AuthMethod.Qr,
        M.AuthMethod.Oauth => F.AuthMethod.Oauth,
        M.AuthMethod.CookieImport => F.AuthMethod.CookieImport,
        M.AuthMethod.PasswordExchange => F.AuthMethod.PasswordExchange,
        _ => F.AuthMethod.ApiKey,
    };

    public static F.EqSettings ToFfi(M.EqSettings e) => new(e.Enabled, e.PreampDb, e.Bands.Select(b => new F.EqBand(
        b.Kind switch
        {
            M.EqBandKind.LowShelf => F.BandKind.LowShelf,
            M.EqBandKind.HighShelf => F.BandKind.HighShelf,
            _ => F.BandKind.Peaking,
        },
        b.FreqHz, b.GainDb, b.Q, b.Enabled)).ToArray());

    public static F.CrossfadeSettings ToFfi(M.CrossfadeSettings c) => new(
        c.Enabled, Math.Clamp(c.DurationMs, M.CrossfadeSettings.MinDurationMs, M.CrossfadeSettings.MaxDurationMs), c.AlbumContinuity);

    public static F.Settings ToFfi(M.AppSettings s) => new(
        s.Appearance switch
        {
            M.AppearancePreference.Light => F.AppearancePref.Light,
            M.AppearancePreference.Dark => F.AppearancePref.Dark,
            _ => F.AppearancePref.System,
        },
        s.Style == M.BackdropStyle.Misty ? F.BackdropStyle.Misty : F.BackdropStyle.Artwork,
        s.AppIcon,
        s.HueSource is M.HueSource.Fixed f ? new F.HueSource.Fixed(f.Hue) : new F.HueSource.Artwork(),
        s.ReduceEffects,
        s.Transparency,
        s.LyricsScale,
        s.LyricsAlign == M.LyricsAlign.Center ? F.LyricsAlign.Center : F.LyricsAlign.Start,
        s.ShowTranslation,
        s.ShowRomanization,
        ToFfi(s.Crossfade),
        ToFfi(s.ReplayGainMode),
        s.PreampDb,
        ToFfi(s.Eq),
        s.OutputDevice,
        s.ResumeOnLaunch,
        s.WatchFolders,
        s.AllowCommunityPlugins,
        s.CheckForUpdates,
        s.ShowLyricsBar,
        s.DesktopLyrics,
        ToFfi(s.StreamingQuality),
        // The core refuses a null here: a record built without them sends the core's defaults.
        ToFfi(s.Downloads ?? M.DownloadSettings.Default),
        ToFfi(s.MiniPlayer ?? M.MiniPlayerSettings.Default),
        s.NowPlayingBackground switch
        {
            M.NowPlayingBackground.BlurredCover => F.NowPlayingBackground.BlurredCover,
            M.NowPlayingBackground.Misty => F.NowPlayingBackground.Misty,
            M.NowPlayingBackground.Fluid => F.NowPlayingBackground.Fluid,
            _ => F.NowPlayingBackground.Artwork,
        },
        s.PanelMaterial == global::Jellyfesh.Appearance.PanelMaterial.Frosted ? F.PanelMaterial.Frosted : F.PanelMaterial.Solid,
        s.RadioExplore switch
        {
            M.RadioExplore.Familiar => F.RadioExplore.Familiar,
            M.RadioExplore.Adventurous => F.RadioExplore.Adventurous,
            _ => F.RadioExplore.Balanced,
        },
        s.GlassStyle switch
        {
            M.GlassStyle.Clear => F.GlassStyle.Clear,
            M.GlassStyle.Frosted => F.GlassStyle.Frosted,
            M.GlassStyle.Smoked => F.GlassStyle.Smoked,
            M.GlassStyle.Milky => F.GlassStyle.Milky,
            M.GlassStyle.Deep => F.GlassStyle.Deep,
            _ => F.GlassStyle.Standard,
        },
        s.FluidMotion switch
        {
            M.FluidMotion.Calm => F.FluidMotion.Calm,
            M.FluidMotion.Lively => F.FluidMotion.Lively,
            _ => F.FluidMotion.Flowing,
        },
        Vinyl: s.Vinyl,
        WelcomeSeen: s.WelcomeSeen,
        PluginGuideSeen: s.PluginGuideSeen,
        OpeningAnimation: s.OpeningAnimation,
        Navigation: s.Navigation switch
        {
            M.Navigation.TopBar => F.Navigation.TopBar,
            M.Navigation.Rail => F.Navigation.Rail,
            _ => F.Navigation.Sidebar,
        },
        HomeLayout: s.HomeLayout == M.HomeLayout.Compact ? F.HomeLayout.Compact : F.HomeLayout.Shelves,
        LyricsGradual: s.LyricsGradual,
        LyricsFont: s.LyricsFont,
        LyricsWeight: s.LyricsWeight is { } weight ? ToFfi(weight) : null,
        LyricsColour: s.LyricsColour is { } colour ? ToFfi(colour) : null,
        WordByWord: s.WordByWord,
        WordRise: s.WordRise,
        WordGrow: s.WordGrow,
        WordEstimate: s.WordEstimate,
        Animations: s.Animations switch
        {
            M.Animations.Calm => F.Animations.Calm,
            M.Animations.Off => F.Animations.Off,
            _ => F.Animations.Lively,
        },
        Proxy: s.Proxy is { } proxy ? ToFfi(proxy) : null);

    public static F.ProxySettings ToFfi(M.ProxySettings p) => new(
        p.Mode switch
        {
            M.ProxyMode.None => F.ProxyMode.None,
            M.ProxyMode.Custom => F.ProxyMode.Custom,
            _ => F.ProxyMode.System,
        },
        p.Address,
        p.Name,
        p.HasPassword);

    public static F.TrackQuery ToFfi(M.TrackQuery q) => new(q.Offset, q.Limit, ToFfi(q.Sort), q.Descending, q.AlbumId, q.ArtistId);

    public static F.TrackSort ToFfi(M.TrackSort s) => s switch
    {
        M.TrackSort.Title => F.TrackSort.Title,
        M.TrackSort.Album => F.TrackSort.Album,
        M.TrackSort.Year => F.TrackSort.Year,
        M.TrackSort.Duration => F.TrackSort.Duration,
        M.TrackSort.Path => F.TrackSort.Path,
        M.TrackSort.Added => F.TrackSort.Added,
        _ => F.TrackSort.Artist,
    };

    public static M.TrackSort ToModel(F.TrackSort s) => s switch
    {
        F.TrackSort.Title => M.TrackSort.Title,
        F.TrackSort.Album => M.TrackSort.Album,
        F.TrackSort.Year => M.TrackSort.Year,
        F.TrackSort.Duration => M.TrackSort.Duration,
        F.TrackSort.Path => M.TrackSort.Path,
        F.TrackSort.Added => M.TrackSort.Added,
        _ => M.TrackSort.Artist,
    };

    public static F.AlbumSort ToFfi(M.AlbumSort s) => s switch
    {
        M.AlbumSort.Artist => F.AlbumSort.Artist,
        M.AlbumSort.Year => F.AlbumSort.Year,
        M.AlbumSort.Added => F.AlbumSort.Added,
        _ => F.AlbumSort.Title,
    };

    public static F.PlaybackAnchor ToFfi(M.PlaybackAnchor a) =>
        new(a.TrackGeneration, a.PositionUs, a.AnchorMonoNs, a.Rate, a.DurationUs);

    public static F.LyricTimeline ToFfi(M.LyricTimelineData t) =>
        new(
            t.LineStarts,
            t.LineEnds,
            t.SegmentStarts,
            t.SegmentLines,
            t.WordOffsets,
            t.WordStarts,
            t.WordEnds,
            List(t.LineKinds, k => k switch
            {
                M.LyricLineKind.Dots => F.LyricLineKind.Dots,
                M.LyricLineKind.End => F.LyricLineKind.End,
                _ => F.LyricLineKind.Words,
            }),
            t.PlaceStarts,
            t.PlaceLines,
            t.PlaceCurrent,
            t.WordHeld.Length == 0 ? null : t.WordHeld);

    private static TOut[] List<TIn, TOut>(IReadOnlyList<TIn>? items, Func<TIn, TOut> map)
    {
        if (items is null || items.Count == 0)
        {
            return [];
        }

        var result = new TOut[items.Count];
        for (var i = 0; i < result.Length; i++)
        {
            result[i] = map(items[i]);
        }

        return result;
    }
}
