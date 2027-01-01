//! `From` conversions between the `jf-core` types and their mirrors, in both directions.
//!
//! Structs convert field by field through [`Conv`], so both directions name every field: a field
//! added to either side without the other fails to compile. Enums convert with exhaustive
//! matches. Paths that are not UTF-8 are converted lossily (the library skips such files anyway).

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::path::PathBuf;
use std::sync::Arc;

use jf_core as jf;

use crate::types::*;

/// A value conversion used field by field; [`From`] for the mirror types is built on it.
pub(crate) trait Conv<T> {
    fn conv(self) -> T;
}

macro_rules! identity {
    ($($t:ty),*) => {
        $(impl Conv<$t> for $t {
            fn conv(self) -> $t {
                self
            }
        })*
    };
}
identity!((), bool, u8, u16, u32, u64, i8, i32, i64, f32, String);

impl Conv<String> for PathBuf {
    fn conv(self) -> String {
        self.to_string_lossy().into_owned()
    }
}

impl Conv<PathBuf> for String {
    fn conv(self) -> PathBuf {
        PathBuf::from(self)
    }
}

/// Counts and indices cross as `u32`; larger values saturate.
impl Conv<u32> for usize {
    fn conv(self) -> u32 {
        u32::try_from(self).unwrap_or(u32::MAX)
    }
}

impl Conv<usize> for u32 {
    fn conv(self) -> usize {
        self as usize
    }
}

impl<A: Conv<B>, B> Conv<Option<B>> for Option<A> {
    fn conv(self) -> Option<B> {
        self.map(Conv::conv)
    }
}

impl<A: Conv<B>, B> Conv<Vec<B>> for Vec<A> {
    fn conv(self) -> Vec<B> {
        self.into_iter().map(Conv::conv).collect()
    }
}

/// Shared slices are flattened: the value is cloned out of the `Arc` unless this was the last
/// reference.
impl<A: Conv<B> + Clone, B> Conv<B> for Arc<A> {
    fn conv(self) -> B {
        Arc::unwrap_or_clone(self).conv()
    }
}

impl<K: Ord + Hash + Eq, A: Conv<B>, B> Conv<HashMap<K, B>> for BTreeMap<K, A> {
    fn conv(self) -> HashMap<K, B> {
        self.into_iter().map(|(k, v)| (k, v.conv())).collect()
    }
}

impl<K: Ord + Hash + Eq, A: Conv<B>, B> Conv<BTreeMap<K, B>> for HashMap<K, A> {
    fn conv(self) -> BTreeMap<K, B> {
        self.into_iter().map(|(k, v)| (k, v.conv())).collect()
    }
}

/// The Download sheet's choices: boxed in the core's `Command::Download`, a record here.
impl Conv<Box<jf::DownloadChoices>> for DownloadChoices {
    fn conv(self) -> Box<jf::DownloadChoices> {
        Box::new(self.into())
    }
}

impl Conv<DownloadChoices> for Box<jf::DownloadChoices> {
    fn conv(self) -> DownloadChoices {
        (*self).into()
    }
}

/// `SubmitLogin` fields: pairs in the core, a map across the FFI.
impl Conv<HashMap<String, String>> for Vec<(String, String)> {
    fn conv(self) -> HashMap<String, String> {
        self.into_iter().collect()
    }
}

/// Map to pairs, sorted by field name so the order is stable.
impl Conv<Vec<(String, String)>> for HashMap<String, String> {
    fn conv(self) -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = self.into_iter().collect();
        pairs.sort();
        pairs
    }
}

impl Conv<ScanError> for (PathBuf, String) {
    fn conv(self) -> ScanError {
        ScanError {
            path: self.0.conv(),
            message: self.1,
        }
    }
}

impl Conv<(PathBuf, String)> for ScanError {
    fn conv(self) -> (PathBuf, String) {
        (self.path.conv(), self.message)
    }
}

/// Theme colours: a name-ordered map of `[r, g, b, a]` in the core, `0xRRGGBBAA` records here.
impl Conv<Vec<ThemeColor>> for BTreeMap<String, [u8; 4]> {
    fn conv(self) -> Vec<ThemeColor> {
        self.into_iter()
            .map(|(name, rgba)| ThemeColor {
                name,
                rgba: u32::from_be_bytes(rgba),
            })
            .collect()
    }
}

impl Conv<BTreeMap<String, [u8; 4]>> for Vec<ThemeColor> {
    fn conv(self) -> BTreeMap<String, [u8; 4]> {
        self.into_iter().map(|c| (c.name, c.rgba.to_be_bytes())).collect()
    }
}

/// `Conv` in both directions for a pair of types that already convert with `From`.
macro_rules! conv_via_from {
    ($($core:ty => $ffi:ty),* $(,)?) => {
        $(
            impl Conv<$ffi> for $core {
                fn conv(self) -> $ffi {
                    self.into()
                }
            }
            impl Conv<$core> for $ffi {
                fn conv(self) -> $core {
                    self.into()
                }
            }
        )*
    };
}

/// `From` in both directions for a struct and its mirror, field by field.
macro_rules! mirror_struct {
    ($core:path => $ffi:ident { $($field:ident),* $(,)? }) => {
        impl From<$core> for $ffi {
            fn from(value: $core) -> Self {
                $ffi { $($field: value.$field.conv()),* }
            }
        }
        impl From<$ffi> for $core {
            fn from(value: $ffi) -> Self {
                $core { $($field: value.$field.conv()),* }
            }
        }
        conv_via_from!($core => $ffi);
    };
}

/// `From` in both directions for an enum and its mirror whose variants have the same names and
/// fields. `$core` must be a plain identifier (import the core enum under an alias).
macro_rules! mirror_enum {
    ($core:ident => $ffi:ident { $($variant:ident $({ $($field:ident),* })?),* $(,)? }) => {
        impl From<$core> for $ffi {
            fn from(value: $core) -> Self {
                match value {
                    $($core::$variant $({ $($field),* })? => $ffi::$variant $({ $($field: $field.conv()),* })?,)*
                }
            }
        }
        impl From<$ffi> for $core {
            fn from(value: $ffi) -> Self {
                match value {
                    $($ffi::$variant $({ $($field),* })? => $core::$variant $({ $($field: $field.conv()),* })?,)*
                }
            }
        }
        conv_via_from!($core => $ffi);
    };
}

/// Mirrors that the core shares behind an `Arc`.
macro_rules! into_arc {
    ($($ffi:ty => $core:ty),* $(,)?) => {
        $(impl Conv<Arc<$core>> for $ffi {
            fn conv(self) -> Arc<$core> {
                Arc::new(self.into())
            }
        })*
    };
}

// ---- setup --------------------------------------------------------------------------------------

use jf::OutputKind as CoreOutputKind;
mirror_enum!(CoreOutputKind => OutputKind {
    Device { name },
    WavFile { path, realtime },
    Null { realtime },
});

/// The core's `Config` beyond these fields (the plugin host's options, the secret store) keeps
/// its defaults; `JellyfeshCore::with_secret_store` sets the store.
impl From<CoreConfig> for jf::Config {
    fn from(value: CoreConfig) -> Self {
        jf::Config {
            output: value.output.conv(),
            buffer_ms: value.buffer_ms,
            restore_session: value.restore_session,
            persist_session: value.persist_session,
            watch_folders: value.watch_folders,
            resume_on_start: value.resume_on_start,
            bundled_plugins: value.bundled_plugins.conv(),
            distribution: value.distribution.conv(),
            downloads_dir: value.downloads_dir.conv(),
            device: value.device.map(jf::DeviceDetails::from).unwrap_or_default(),
            ..jf::Config::new(value.data_dir, value.cache_dir)
        }
    }
}

impl From<jf::Config> for CoreConfig {
    fn from(value: jf::Config) -> Self {
        CoreConfig {
            data_dir: value.data_dir.conv(),
            cache_dir: value.cache_dir.conv(),
            output: value.output.conv(),
            buffer_ms: value.buffer_ms,
            restore_session: value.restore_session,
            persist_session: value.persist_session,
            watch_folders: value.watch_folders,
            resume_on_start: value.resume_on_start,
            bundled_plugins: value.bundled_plugins.conv(),
            distribution: value.distribution.conv(),
            downloads_dir: value.downloads_dir.conv(),
            device: (value.device != jf::DeviceDetails::default()).then(|| value.device.into()),
        }
    }
}
conv_via_from!(jf::Config => CoreConfig);

mirror_struct!(jf::DeviceDetails => DeviceDetails { platform, os, model });

use jf::Distribution as CoreDistribution;
mirror_enum!(CoreDistribution => Distribution { Direct, AppStore, MicrosoftStore, GooglePlay, Web, Source });

use jf::Store as CoreStore;
mirror_enum!(CoreStore => Store { AppStore, MicrosoftStore, GooglePlay });

mirror_struct!(jf::StoreEntitlement => StoreEntitlement { store, product, active, transaction });

// ---- commands -----------------------------------------------------------------------------------

use jf::Command as CoreCommand;
mirror_enum!(CoreCommand => Command {
    PlayTracks { tracks, start },
    Enqueue { tracks, play_next },
    RemoveFromQueue { uid },
    MoveInQueue { uid, to },
    JumpTo { uid },
    ClearQueue,
    SetShuffle { on },
    SetRepeat { mode },
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    Next,
    Previous,
    Seek { position_ms },
    SetVolume { volume },
    SetEq { eq },
    SetReplayGain { mode, preamp_db },
    AddRoot { path },
    RemoveRoot { path },
    Rescan,
    PlayCollection { collection, start, shuffle },
    EnqueueCollection { collection, play_next },
    SetSettings { settings },
    SetProxyPassword { password },
    SetMuted { muted },
    SetCrossfade { crossfade },
    SetOutputDevice { name },
    RefreshDevices,
    CreatePlaylist { name, tracks },
    RenamePlaylist { id, name },
    DeletePlaylist { id },
    AddToPlaylist { id, tracks },
    AddCollectionToPlaylist { id, collection },
    RemoveFromPlaylist { id, entries },
    MovePlaylistEntry { id, entry, to },
    ImportPlaylist { path },
    CancelPlaylistImport { request },
    SetFavorite { track, favorite },
    InstallPlugin { path },
    UninstallPlugin { id },
    SetPluginEnabled { id, enabled },
    SetPluginSettings { id, settings_json },
    AllowCommunityPlugins,
    BeginLogin { plugin, method },
    ConnectSource { preset, address, method },
    SubmitLogin { plugin, flow, fields },
    CancelLogin { plugin, flow },
    Logout { plugin },
    AddAccount { plugin, method },
    SwitchAccount { plugin, account },
    SignOutAccount { plugin, account },
    Search { query, scope },
    Browse { plugin, node, page },
    Remote { action },
    MakeLyrics { song },
    CancelLyrics { job },
    DeleteMadeLyrics { song },
    AllowAudioUpload { plugin, origin },
    RevokeAudioUpload { plugin, origin },
    ChooseSpeechModel { id },
    DownloadSpeechModel { id },
    CancelSpeechModelDownload { id },
    DeleteSpeechModel { id },
    ResetPluginSettings { plugin },
    EnterCode { code },
    RemoveCode,
    CheckCode,
    SignInDevice,
    PutOffSignIn,
    LookForAccounts,
    SignInAccount { name, password, instead_of },
    MakeAccount { name, password, code },
    LeaveAccount,
    ChangeAccountPassword { current, new },
    LoadAccountDevices,
    SignOutAccountDevices { device },
    DeleteAccount { password },
    ForgetAccountError,
    CheckForUpdates,
    Discover { source },
    Details { item },
    Comments { item, page },
    SetNetworkState { online, metered },
    SearchMore { plugin, kind, cursor },
    RefreshSourceLibrary { plugin },
    RefreshForYou { plugin },
    SourceLibraryMore { plugin, part, cursor },
    SavePlaylistCopy { plugin, id, name },
    Download { target, choices },
    CancelDownload { id },
    RetryDownload { id },
    RemoveDownload { id },
    RemoveAllDownloads,
    GroupSongs { collection, by },
    CancelGrouping,
    SortPlaylistByGroups { id },
    MakeGroupPlaylists { names },
    ChooseTextModel { id },
    DownloadTextModel { id },
    CancelTextModelDownload { id },
    DeleteTextModel { id },
    ClearSortingResults,
    StartRadio,
    StopRadio,
    Refresh { page },
    CancelCollectionLoading { request },
    TrySettings { settings },
    TryPluginSettings { id, settings_json },
    KeepTrial,
    UndoTrial,
});

use jf::RefreshPage as CoreRefreshPage;
mirror_enum!(CoreRefreshPage => RefreshPage {
    Home { for_you },
    ForYou,
    Songs,
    Albums,
    Artists,
    Playlists,
    Favourites,
    Playlist { id },
    Album { id },
    Artist { id },
    Search { query, scope },
    Discover { source },
    Source { plugin, node, item_kind },
});

mirror_struct!(jf::CollectionLoadingUpdate => CollectionLoadingUpdate {
    request,
    loaded,
    total,
    limit,
    done,
    capped,
    notice,
});

use jf::ListNotice as CoreListNotice;
mirror_enum!(CoreListNotice => ListNotice {
    Busy { service },
    Unreachable { service },
    Failed { service, error },
});

use jf::DownloadTarget as CoreDownloadTarget;
mirror_enum!(CoreDownloadTarget => DownloadTarget {
    Track { track },
    Collection { plugin, id, item_kind },
});

use jf::SongRef as CoreSongRef;
mirror_enum!(CoreSongRef => SongRef { Current, Library { id } });

use jf::ItemRef as CoreItemRef;
mirror_enum!(CoreItemRef => ItemRef {
    Track { id },
    Album { id },
    Artist { id },
    File { path },
    Source { plugin, item_kind, id },
});

use jf::RemoteAction as CoreRemoteAction;
mirror_enum!(CoreRemoteAction => RemoteAction {
    Refresh,
    Transfer { device },
    SetVolume { percent },
    End,
});

impl From<jf::TrackRef> for TrackRef {
    fn from(value: jf::TrackRef) -> Self {
        match value {
            jf::TrackRef::Library(id) => TrackRef::Library { id },
            jf::TrackRef::File(path) => TrackRef::File { path: path.conv() },
            jf::TrackRef::Source(track) => TrackRef::Source { track: track.into() },
        }
    }
}

impl From<TrackRef> for jf::TrackRef {
    fn from(value: TrackRef) -> Self {
        match value {
            TrackRef::Library { id } => jf::TrackRef::Library(id),
            TrackRef::File { path } => jf::TrackRef::File(path.conv()),
            TrackRef::Source { track } => jf::TrackRef::Source(track.into()),
        }
    }
}
conv_via_from!(jf::TrackRef => TrackRef);

mirror_struct!(jf_session::SourceTrack => SourceTrack {
    plugin,
    id,
    title,
    artist,
    album,
    duration_ms,
    artwork_url,
    isrc,
    artist_id,
    album_id,
});

use jf::Collection as CoreCollection;
mirror_enum!(CoreCollection => Collection {
    Album { id },
    Artist { id },
    Playlist { id },
    Favorites,
    Songs { sort, descending },
    Tracks { tracks },
    Source { plugin, id, item_kind },
    LikedSongs { plugin },
});

use jf::SearchScope as CoreSearchScope;
mirror_enum!(CoreSearchScope => SearchScope { All, Library, Plugin { id } });

use jf::AuthMethod as CoreAuthMethod;
mirror_enum!(CoreAuthMethod => AuthMethod { Qr, Oauth, CookieImport, PasswordExchange, ApiKey });

use jf::RepeatMode as CoreRepeatMode;
mirror_enum!(CoreRepeatMode => RepeatMode { Off, All, One });

// ---- settings -----------------------------------------------------------------------------------

mirror_struct!(jf::CrossfadeSettings => CrossfadeSettings { enabled, duration_ms, album_continuity });

use jf::AppearancePref as CoreAppearancePref;
mirror_enum!(CoreAppearancePref => AppearancePref { System, Light, Dark });

use jf::BackdropStyle as CoreBackdropStyle;
mirror_enum!(CoreBackdropStyle => BackdropStyle { Artwork, Misty });

use jf::HueSource as CoreHueSource;
mirror_enum!(CoreHueSource => HueSource { Artwork, Fixed { hue } });

use jf::Animations as CoreAnimations;
mirror_enum!(CoreAnimations => Animations { Lively, Calm, Off });

use jf::LyricsAlign as CoreLyricsAlign;
mirror_enum!(CoreLyricsAlign => LyricsAlign { Start, Center });

use jf::ProxyMode as CoreProxyMode;
mirror_enum!(CoreProxyMode => ProxyMode { System, None, Custom });
mirror_struct!(jf::ProxySettings => ProxySettings { mode, address, name, has_password });

/// The core always has the setting; an app that does not know it sends none, which
/// `JellyfeshCore::send` fills in before this reads it.
impl Conv<Option<ProxySettings>> for jf::ProxySettings {
    fn conv(self) -> Option<ProxySettings> {
        Some(self.into())
    }
}

impl Conv<jf::ProxySettings> for Option<ProxySettings> {
    fn conv(self) -> jf::ProxySettings {
        self.map(Into::into).unwrap_or_default()
    }
}

mirror_struct!(jf::Settings => Settings {
    appearance,
    style,
    app_icon,
    hue_source,
    reduce_effects,
    transparency,
    lyrics_scale,
    lyrics_align,
    show_translation,
    show_romanization,
    crossfade,
    replaygain_mode,
    preamp_db,
    eq,
    output_device,
    resume_on_launch,
    watch_folders,
    allow_community_plugins,
    check_for_updates,
    show_lyrics_bar,
    desktop_lyrics,
    streaming_quality,
    downloads,
    mini_player,
    now_playing_background,
    panel_material,
    radio_explore,
    glass_style,
    fluid_motion,
    vinyl,
    welcome_seen,
    plugin_guide_seen,
    opening_animation,
    navigation,
    home_layout,
    lyrics_gradual,
    lyrics_font,
    lyrics_weight,
    lyrics_colour,
    word_by_word,
    word_rise,
    word_grow,
    word_estimate,
    animations,
    proxy,
});

use jf::Navigation as CoreNavigation;
mirror_enum!(CoreNavigation => Navigation { Sidebar, TopBar, Rail });
use jf::HomeLayout as CoreHomeLayout;
mirror_enum!(CoreHomeLayout => HomeLayout { Shelves, Compact });

use jf::NowPlayingBackground as CoreNowPlayingBackground;
mirror_enum!(CoreNowPlayingBackground => NowPlayingBackground { Artwork, BlurredCover, Misty, Fluid });

// ---- glass styles and the Fluid backdrop (ADR-0039) ---------------------------------------------

use jf::GlassStyle as CoreGlassStyle;
mirror_enum!(CoreGlassStyle => GlassStyle { Standard, Clear, Frosted, Smoked, Milky, Deep });
use jf::FluidMotion as CoreFluidMotion;
mirror_enum!(CoreFluidMotion => FluidMotion { Calm, Flowing, Lively });

impl From<jf::GlassRecipe> for GlassRecipe {
    fn from(r: jf::GlassRecipe) -> Self {
        GlassRecipe {
            alpha: r.alpha,
            blur: r.blur,
            saturation: r.saturation,
            tint: r.tint.map(str::to_owned),
            thickness: r.thickness,
        }
    }
}
impl From<GlassRecipe> for jf::GlassRecipe {
    fn from(r: GlassRecipe) -> Self {
        // The core's tints are its theme's keys: a key it does not know reads as none.
        let tint = r.tint.and_then(|key| {
            jf::GlassStyle::ALL
                .iter()
                .find_map(|style| jf::glass_recipe(*style).tint.filter(|known| *known == key))
        });
        jf::GlassRecipe {
            alpha: r.alpha,
            blur: r.blur,
            saturation: r.saturation,
            tint,
            thickness: r.thickness,
        }
    }
}
conv_via_from!(jf::GlassRecipe => GlassRecipe);

mirror_struct!(jf::FluidKeyframe => FluidKeyframe { dx, dy, scale });
mirror_struct!(jf::FluidGlow => FluidGlow {
    color,
    x,
    y,
    radius,
    period_ms,
    travel_x,
    travel_y,
    pulse,
    phase_x,
    phase_y,
    path,
});
mirror_struct!(jf::FluidSpec => FluidSpec { motion, glows });

use jf::PanelMaterial as CorePanelMaterial;
mirror_enum!(CorePanelMaterial => PanelMaterial { Solid, Frosted });

use jf::RadioExplore as CoreRadioExplore;
mirror_enum!(CoreRadioExplore => RadioExplore { Familiar, Balanced, Adventurous });

use jf::StreamingQuality as CoreStreamingQuality;
mirror_enum!(CoreStreamingQuality => StreamingQuality { Auto, Master, HiRes, Lossless, High, Normal, Low });

use jf::DownloadQuality as CoreDownloadQuality;
mirror_enum!(CoreDownloadQuality => DownloadQuality { Original, High, Normal, Low });

mirror_struct!(jf::DownloadTags => DownloadTags {
    title,
    artist,
    album,
    album_artist,
    track,
    disc,
    year,
    genre,
    cover,
    lyrics,
});

mirror_struct!(jf::DownloadSettings => DownloadSettings {
    folder,
    quality,
    name_template,
    add_missing_tags,
    tags,
    save_lrc_files,
    save_cover_image,
    wifi_only,
    at_once,
    ask_each_time,
});

mirror_struct!(jf::DownloadChoices => DownloadChoices {
    folder,
    quality,
    add_missing_tags,
    tags,
    save_lrc_files,
    save_cover_image,
    use_next_time,
    dont_ask_again,
});

use jf::TemplateField as CoreTemplateField;
mirror_enum!(CoreTemplateField => TemplateField { Artist, AlbumArtist, Album, Title, Track, Disc, Year, Source });

use jf::TemplateSeparator as CoreTemplateSeparator;
mirror_enum!(CoreTemplateSeparator => TemplateSeparator { Space, Dash, Dot });

use jf::TemplatePart as CoreTemplatePart;
mirror_enum!(CoreTemplatePart => TemplatePart {
    Field { field },
    Folder,
    Separator { separator },
    Text { text },
});

use jf::TemplateIssue as CoreTemplateIssue;
mirror_enum!(CoreTemplateIssue => TemplateIssue {
    Empty,
    UnknownField { name },
    Unclosed,
    EmptyFolder,
    EndsWithFolder,
    NoTitle,
});

use jf::TemplateEdit as CoreTemplateEdit;
mirror_enum!(CoreTemplateEdit => TemplateEdit {
    Add { part },
    Remove { index },
    Move { from, to },
});

mirror_struct!(jf::DownloadTemplate => DownloadTemplate { parts, issues, valid, preview });

mirror_struct!(jf::MiniPlayerSettings => MiniPlayerSettings {
    keep_on_top,
    open_when_window_closed,
    show_lyrics_line,
    android_pip,
    layout,
    shape,
    size,
    width,
    height,
    hide_at_edge,
});

// ---- the mini player's window (ADR-0049) --------------------------------------------------------

use jf::MiniPlayerLayout as CoreMiniPlayerLayout;
mirror_enum!(CoreMiniPlayerLayout => MiniPlayerLayout { Card, Cover, Bar });
use jf::MiniPlayerShape as CoreMiniPlayerShape;
mirror_enum!(CoreMiniPlayerShape => MiniPlayerShape { Rounded, Square, Capsule });
use jf::MiniPlayerSize as CoreMiniPlayerSize;
mirror_enum!(CoreMiniPlayerSize => MiniPlayerSize { Small, Medium, Large, Custom });
use jf::MiniWindowLines as CoreMiniWindowLines;
mirror_enum!(CoreMiniWindowLines => MiniWindowLines { One, Two, Three });
use jf::MiniWindowClose as CoreMiniWindowClose;
mirror_enum!(CoreMiniWindowClose => MiniWindowClose { Corner, End, Top });
use jf::MiniWindowProgress as CoreMiniWindowProgress;
mirror_enum!(CoreMiniWindowProgress => MiniWindowProgress { Line, Ring });
mirror_struct!(jf::MiniWindowLimits => MiniWindowLimits {
    min_width,
    min_height,
    max_width,
    max_height,
    square,
});
mirror_struct!(jf::MiniWindow => MiniWindow {
    layout,
    shape,
    width,
    height,
    limits,
    corner,
    padding,
    end_padding,
    inset,
    cover,
    cover_corner,
    gap,
    lines,
    lyrics,
    lyrics_line,
    title,
    second,
    lyric,
    play,
    skip,
    glyph,
    close,
    close_at,
    progress,
    progress_width,
    progress_inset,
    hide_at_edge,
    corner_scale,
    text_scale,
});
mirror_struct!(jf::WindowRect => WindowRect { x, y, width, height });
mirror_struct!(jf::WindowScreen => WindowScreen { bounds, work });
use jf::WindowEdge as CoreWindowEdge;
mirror_enum!(CoreWindowEdge => WindowEdge { Left, Right, Top });
mirror_struct!(jf::WindowDock => WindowDock { edge, shown, hidden, tab });

use jf::ReplayGainMode as CoreReplayGainMode;
mirror_enum!(CoreReplayGainMode => ReplayGainMode { Off, Track, Album });

mirror_struct!(jf::EqSettings => EqSettings { enabled, preamp_db, bands });
mirror_struct!(jf::EqBand => EqBand { kind, freq_hz, gain_db, q, enabled });
mirror_struct!(jf::EqPreset => EqPreset { id, settings });

use jf::BandKind as CoreBandKind;
mirror_enum!(CoreBandKind => BandKind { Peaking, LowShelf, HighShelf });

// ---- devices and sources ------------------------------------------------------------------------

mirror_struct!(jf::DeviceInfo => DeviceInfo { id, name, is_default, sample_rates });
mirror_struct!(jf::DevicesSnapshot => DevicesSnapshot { version, devices, selected });

use jf::PluginBadge as CorePluginBadge;
mirror_enum!(CorePluginBadge => PluginBadge { Official, Community });

mirror_struct!(jf::PluginSummary => PluginSummary {
    id,
    name,
    version,
    author,
    description,
    badge,
    signing_key,
    vendor_playback,
    remote_playback,
    capabilities,
    auth_methods,
    enabled,
    disabled_reason,
    account,
    attribution,
    settings_schema_json,
    settings_json,
    icon,
    kind,
    requires_pro,
    permissions,
    discover,
    details,
    comments,
    library,
    download,
    qualities,
    local_network,
    searchable,
    accounts,
    offers,
    update,
});

use jf::SourceOffer as CoreSourceOffer;
mirror_enum!(CoreSourceOffer => SourceOffer {
    Search,
    LikedSongs,
    LikedAlbums,
    LikedArtists,
    Playlists,
    Recommendations,
    Discover,
    Lyrics,
    Comments,
    Details,
    Downloads,
    QualityLevels,
    RemotePlayback,
});

mirror_struct!(jf::SourceAccount => SourceAccount { id, name, active });

use jf::PluginKind as CorePluginKind;
mirror_enum!(CorePluginKind => PluginKind { Source, Extension });

use jf::SecretStorage as CoreSecretStorage;
mirror_enum!(CoreSecretStorage => SecretStorage { Keystore, SessionOnly });

mirror_struct!(jf::SourcePreset => SourcePreset {
    id,
    name,
    plugin,
    auth_methods,
    needs_address,
    address,
    address_example,
    account,
});

mirror_struct!(jf::SourcesSnapshot => SourcesSnapshot {
    version,
    plugins,
    presets,
    allow_community,
    secret_storage,
    unavailable,
    can_install_plugins,
    community_plugins_url,
    community_warning,
});

use jf::AuthFieldKind as CoreAuthFieldKind;
mirror_enum!(CoreAuthFieldKind => AuthFieldKind { Text, Email, Url, Number, CookieHeader });

mirror_struct!(jf::AuthField => AuthField { name, label, kind, secret, required, placeholder, help });

use jf::AuthStep as CoreAuthStep;
mirror_enum!(CoreAuthStep => AuthStep {
    ShowQr { data, hint, expires_at_ms },
    ShowCode { code, hint, expires_at_ms, qr },
    OpenUrl { url },
    AskFields { fields },
    Waiting { message },
    Done { account },
    Failed { message },
});

mirror_struct!(jf::AuthUpdate => AuthUpdate { plugin, flow, step });

// ---- search, browse and lists -------------------------------------------------------------------

use jf::ItemKind as CoreItemKind;
mirror_enum!(CoreItemKind => ItemKind { Track, Album, Artist, Playlist, Folder });

impl From<jf::ArtworkRef> for ArtworkRef {
    fn from(value: jf::ArtworkRef) -> Self {
        match value {
            jf::ArtworkRef::File(path) => ArtworkRef::File { path: path.conv() },
            jf::ArtworkRef::Url(url) => ArtworkRef::Url { url },
        }
    }
}

impl From<ArtworkRef> for jf::ArtworkRef {
    fn from(value: ArtworkRef) -> Self {
        match value {
            ArtworkRef::File { path } => jf::ArtworkRef::File(path.conv()),
            ArtworkRef::Url { url } => jf::ArtworkRef::Url(url),
        }
    }
}
conv_via_from!(jf::ArtworkRef => ArtworkRef);

mirror_struct!(jf::SourceItem => SourceItem {
    source,
    kind,
    id,
    title,
    subtitle,
    album,
    duration_ms,
    artwork,
    playable,
    unplayable_reason,
    track,
    also_in,
    link,
    artist_id,
    album_id,
    downloaded,
    artwork_hash,
});

impl Conv<u64> for jf::CommandId {
    fn conv(self) -> u64 {
        self.0
    }
}

impl Conv<jf::CommandId> for u64 {
    fn conv(self) -> jf::CommandId {
        jf::CommandId(self)
    }
}

mirror_struct!(jf::SearchUpdate => SearchUpdate {
    request,
    query,
    source,
    items,
    merged,
    groups,
    error,
    done,
});
mirror_struct!(jf::SearchGroup => SearchGroup { kind, items, next, total });
mirror_struct!(jf::SearchPage => SearchPage { request, query, source, kind, items, next, error });
mirror_struct!(jf::BrowseUpdate => BrowseUpdate { request, plugin, node, items, next_page, error });
mirror_struct!(jf::TrackRow => TrackRow {
    track,
    title,
    artist,
    album,
    duration_ms,
    artwork,
    artwork_hash,
    favorite,
    missing,
    downloaded,
    artist_id,
    album_id,
    link,
});
mirror_struct!(jf::PlaylistSummary => PlaylistSummary {
    id,
    name,
    entry_count,
    duration_ms,
    updated_at_ms,
    artwork_hash,
});
mirror_struct!(jf::PlaylistEntry => PlaylistEntry { entry_id, position, row });

// ---- library ------------------------------------------------------------------------------------

mirror_struct!(jf::Track => Track {
    id,
    path,
    title,
    artist,
    album,
    album_artist,
    album_id,
    track_no,
    disc_no,
    year,
    genre,
    duration_ms,
    sample_rate,
    channels,
    bit_depth,
    codec,
    replaygain,
    isrc,
    has_embedded_lyrics,
    artwork_hash,
    file_size,
    mtime_ns,
});
mirror_struct!(jf_library::ReplayGain => ReplayGain {
    track_gain_db,
    track_peak,
    album_gain_db,
    album_peak,
});
mirror_struct!(jf::Album => Album { id, title, album_artist, year, track_count, artwork_hash });
mirror_struct!(jf::Artist => Artist { id, name, track_count });

use jf::TrackSort as CoreTrackSort;
mirror_enum!(CoreTrackSort => TrackSort { Artist, Title, Album, Year, Duration, Path, Added });

use jf::AlbumSort as CoreAlbumSort;
mirror_enum!(CoreAlbumSort => AlbumSort { Title, Artist, Year, Added });

mirror_struct!(jf::TrackQuery => TrackQuery { offset, limit, sort, descending, album_id, artist_id });
mirror_struct!(jf::SearchResults => SearchResults { tracks, albums, artists });
mirror_struct!(jf::LibraryRevisions => LibraryRevisions {
    all,
    songs,
    playlists,
    favorites,
    plays,
});

mirror_struct!(jf::LibraryStats => LibraryStats {
    roots,
    tracks,
    albums,
    artists,
    artwork,
    total_duration_ms,
    total_bytes,
});
mirror_struct!(jf::ScanProgress => ScanProgress { files_seen, files_changed, current });
mirror_struct!(jf::ScanReport => ScanReport { added, updated, removed, unchanged, errors });

impl From<jf::ScanStatus> for ScanStatus {
    fn from(value: jf::ScanStatus) -> Self {
        match value {
            jf::ScanStatus::Progress(progress) => ScanStatus::Progress {
                progress: progress.into(),
            },
            jf::ScanStatus::Finished(report) => ScanStatus::Finished {
                report: report.into(),
            },
            jf::ScanStatus::Failed(message) => ScanStatus::Failed { message },
        }
    }
}

impl From<ScanStatus> for jf::ScanStatus {
    fn from(value: ScanStatus) -> Self {
        match value {
            ScanStatus::Progress { progress } => jf::ScanStatus::Progress(progress.into()),
            ScanStatus::Finished { report } => jf::ScanStatus::Finished(report.into()),
            ScanStatus::Failed { message } => jf::ScanStatus::Failed(message),
        }
    }
}

// ---- playback and queue -------------------------------------------------------------------------

use jf::Status as CoreStatus;
mirror_enum!(CoreStatus => Status { Stopped, Playing, Paused, Ended });

mirror_struct!(jf::PlaybackAnchor => PlaybackAnchor {
    track_generation,
    position_us,
    anchor_mono_ns,
    rate,
    duration_us,
});
mirror_struct!(jf::PlaybackSnapshot => PlaybackSnapshot {
    version,
    status,
    anchor,
    volume,
    eq,
    replaygain_mode,
    preamp_db,
});
mirror_struct!(jf::QueueItem => QueueItem { uid, track, link });
mirror_struct!(jf::QueueSnapshot => QueueSnapshot {
    version,
    len,
    position,
    current,
    shuffle,
    repeat,
    up_next,
});
mirror_struct!(jf::HistoryEntry => HistoryEntry { track, played_at_ms });
mirror_struct!(jf::TrackInfo => TrackInfo {
    codec,
    sample_rate,
    channels,
    duration_us,
    gapless,
    bitrate,
    bits_per_sample,
});
mirror_struct!(jf::NowPlaying => NowPlaying {
    uid,
    track,
    path,
    title,
    artist,
    album,
    duration_ms,
    artwork,
    format,
    link,
    artists,
    album_page,
    quality,
    qualities,
    quality_note,
    quality_level,
});
mirror_struct!(jf::ArtistLink => ArtistLink { text, page });

use jf::QualityNote as CoreQualityNote;
mirror_enum!(CoreQualityNote => QualityNote { FilesPlayAsTheyAre, SetInService { service } });

// ---- remote sessions ----------------------------------------------------------------------------

use jf::RemoteDeviceKind as CoreRemoteDeviceKind;
mirror_enum!(CoreRemoteDeviceKind => RemoteDeviceKind { Computer, Smartphone, Speaker, Tv, Car, Other });

mirror_struct!(jf::RemoteDevice => RemoteDevice { id, name, kind, active, volume_percent });

mirror_struct!(jf::RemoteSnapshot => RemoteSnapshot {
    version,
    source,
    source_name,
    status,
    item,
    artists,
    album_page,
    context,
    anchor,
    shuffle,
    repeat,
    device,
    devices,
    error,
    quality_note,
});

// ---- lyrics -------------------------------------------------------------------------------------

mirror_struct!(jf::LyricDoc => LyricDoc {
    language,
    timing,
    offset_ms,
    agents,
    lines,
    tracks,
    source,
    metadata,
});

use jf_lyrics::Timing as CoreTiming;
mirror_enum!(CoreTiming => Timing { Unsynced, Line, Word });

mirror_struct!(jf_lyrics::Agent => Agent { id, name, kind });

use jf_lyrics::AgentKind as CoreAgentKind;
mirror_enum!(CoreAgentKind => AgentKind { Person, Group, Other });

mirror_struct!(jf::Line => Line { id, start_ms, end_ms, agent, text, words, background, direction });
mirror_struct!(jf::Word => Word { start_ms, end_ms, text, joins_next });

use jf_lyrics::Direction as CoreDirection;
mirror_enum!(CoreDirection => Direction { Ltr, Rtl, Auto });

mirror_struct!(jf::AuxTrack => AuxTrack { kind, language, lines });

use jf::AuxKind as CoreAuxKind;
mirror_enum!(CoreAuxKind => AuxKind { Translation, Romanization });

mirror_struct!(jf_lyrics::AuxLine => AuxLine { text, words });
mirror_struct!(jf_lyrics::SourceInfo => SourceInfo { format, origin });

use jf_lyrics::Format as CoreFormat;
mirror_enum!(CoreFormat => Format { Lrc, EnhancedLrc, Ttml, WebVtt, Plain });

use jf_lyrics::LineKind as CoreLineKind;
mirror_enum!(CoreLineKind => LyricLineKind { Words, Dots, End });

mirror_struct!(jf::LyricTimeline => LyricTimeline {
    line_starts,
    line_ends,
    segment_starts,
    segment_lines,
    word_offsets,
    word_starts,
    word_ends,
    word_held,
    line_kinds,
    place_starts,
    place_lines,
    place_current,
});

impl From<jf::LyricsSource> for LyricsSource {
    fn from(value: jf::LyricsSource) -> Self {
        match value {
            jf::LyricsSource::Sidecar(path) => LyricsSource::Sidecar { path: path.conv() },
            jf::LyricsSource::Embedded => LyricsSource::Embedded,
            jf::LyricsSource::Plugin(id) => LyricsSource::Plugin { id },
            jf::LyricsSource::Made { plugin, engine } => LyricsSource::Made { plugin, engine },
        }
    }
}

impl From<LyricsSource> for jf::LyricsSource {
    fn from(value: LyricsSource) -> Self {
        match value {
            LyricsSource::Sidecar { path } => jf::LyricsSource::Sidecar(path.conv()),
            LyricsSource::Embedded => jf::LyricsSource::Embedded,
            LyricsSource::Plugin { id } => jf::LyricsSource::Plugin(id),
            LyricsSource::Made { plugin, engine } => jf::LyricsSource::Made { plugin, engine },
        }
    }
}
conv_via_from!(jf::LyricsSource => LyricsSource);

mirror_struct!(jf::LyricsSnapshot => LyricsSnapshot { uid, doc, timeline, source, estimated });

// ---- theme --------------------------------------------------------------------------------------

use jf::Appearance as CoreAppearance;
mirror_enum!(CoreAppearance => Appearance { Light, Dark });

mirror_struct!(jf::Theme => Theme { hue, appearance, colors });
impl From<jf::ThemeSnapshot> for ThemeSnapshot {
    fn from(t: jf::ThemeSnapshot) -> Self {
        let pack = |colours: [[u8; 4]; jf_core::FLUID_COLORS]| {
            colours.iter().map(|c| u32::from_be_bytes(*c)).collect()
        };
        ThemeSnapshot {
            uid: t.uid,
            hue: t.hue,
            from_artwork: t.from_artwork,
            light: t.light.conv(),
            dark: t.dark.conv(),
            backdrop_light: t.backdrop_light.conv(),
            backdrop_dark: t.backdrop_dark.conv(),
            blurred_cover_light: t.blurred_cover_light.conv(),
            blurred_cover_dark: t.blurred_cover_dark.conv(),
            fluid_light: pack(t.fluid.light),
            fluid_dark: pack(t.fluid.dark),
        }
    }
}
impl From<ThemeSnapshot> for jf::ThemeSnapshot {
    fn from(t: ThemeSnapshot) -> Self {
        // Four colours, or the field's at the hue when they are missing.
        let fallback = jf_core::fluid_palette_for_hue(t.hue);
        let unpack = |colours: &[u32], fallback: [[u8; 4]; jf_core::FLUID_COLORS]| {
            let mut out = fallback;
            if colours.len() >= jf_core::FLUID_COLORS {
                for (slot, rgba) in out.iter_mut().zip(colours) {
                    *slot = rgba.to_be_bytes();
                }
            }
            out
        };
        jf::ThemeSnapshot {
            uid: t.uid,
            hue: t.hue,
            from_artwork: t.from_artwork,
            fluid: jf_core::FluidPalette {
                light: unpack(&t.fluid_light, fallback.light),
                dark: unpack(&t.fluid_dark, fallback.dark),
            },
            light: t.light.conv(),
            dark: t.dark.conv(),
            backdrop_light: t.backdrop_light.conv(),
            backdrop_dark: t.backdrop_dark.conv(),
            blurred_cover_light: t.blurred_cover_light.conv(),
            blurred_cover_dark: t.blurred_cover_dark.conv(),
        }
    }
}
conv_via_from!(jf::ThemeSnapshot => ThemeSnapshot);

// ---- snapshot and events ------------------------------------------------------------------------

into_arc!(
    NowPlaying => jf::NowPlaying,
    LyricsSnapshot => jf::LyricsSnapshot,
    ThemeSnapshot => jf::ThemeSnapshot,
    Settings => jf::Settings,
    DevicesSnapshot => jf::DevicesSnapshot,
    SourcesSnapshot => jf::SourcesSnapshot,
    RemoteSnapshot => jf::RemoteSnapshot,
    SearchUpdate => jf::SearchUpdate,
    BrowseUpdate => jf::BrowseUpdate,
    AiLyricsSnapshot => jf::AiLyricsSnapshot,
    AiSortingSnapshot => jf::AiSortingSnapshot,
    Grouping => jf::Grouping,
    LookSnapshot => jf::LookSnapshot,
    ProSnapshot => jf::ProSnapshot,
    UpdateSnapshot => jf::UpdateSnapshot,
    DiscoverPage => jf::DiscoverPage,
    DetailsPage => jf::DetailsPage,
    CommentsPage => jf::CommentsPage,
    ArtworkReady => jf::ArtworkReady,
    SearchPage => jf::SearchPage,
    SourceLibrarySnapshot => jf::SourceLibrarySnapshot,
    SourceLibraryPage => jf::SourceLibraryPage,
    DownloadsSnapshot => jf::DownloadsSnapshot,
    PlaylistImportUpdate => jf::PlaylistImportUpdate,
    ForYouSnapshot => jf::ForYouSnapshot,
    RadioSnapshot => jf::RadioSnapshot,
    TrialSnapshot => jf::TrialSnapshot,
);

// ---- AI Lyrics, the look, Pro and updates (ADR-0019 – ADR-0021) ---------------------------------

use jf::AiLyricsMode as CoreAiLyricsMode;
mirror_enum!(CoreAiLyricsMode => AiLyricsMode { OnDevice, Online });
mirror_struct!(jf::AiLyricsPlan => AiLyricsPlan { mode, engine, upload_to, automatic });

use jf::AiLyricsNeed as CoreAiLyricsNeed;
mirror_enum!(CoreAiLyricsNeed => AiLyricsNeed {
    Nothing,
    Pro,
    SignIn,
    Consent { origin },
    Model { id, name, bytes },
    Unavailable { reason },
});

use jf::LyricsJobStage as CoreLyricsJobStage;
mirror_enum!(CoreLyricsJobStage => LyricsJobStage {
    Waiting,
    ReadingAudio,
    Sending { origin },
    Recognising { fraction },
    TimingWords,
    Done,
    Failed { message },
    Cancelled,
});
mirror_struct!(jf::LyricsJob => LyricsJob { id, title, artist, uid, library_id, stage });

use jf::SpeechModelStatus as CoreSpeechModelStatus;
mirror_enum!(CoreSpeechModelStatus => SpeechModelStatus {
    NotDownloaded,
    Downloading { fraction },
    Ready,
    Failed { message },
});
use jf::ModelNote as CoreModelNote;
mirror_enum!(CoreModelNote => ModelNote {
    Quickest,
    Quick,
    QuickEnglish,
    Light,
    Balanced,
    Exact,
    ExactQuick,
    ExactFull,
    MostExactLight,
    MostExact,
    Texts,
});
mirror_struct!(jf::SpeechModelState => SpeechModelState {
    id,
    name,
    bytes,
    state,
    kept_bytes,
    note,
    memory_bytes,
    languages,
    language,
    recommended,
    in_use,
    next,
});
mirror_struct!(jf::AudioConsent => AudioConsent { plugin, origin });
mirror_struct!(jf::AiLyricsSnapshot => AiLyricsSnapshot {
    version,
    available,
    plugin,
    plan,
    need,
    jobs,
    models,
    consents,
});

use jf::GroupBy as CoreGroupBy;
mirror_enum!(CoreGroupBy => GroupBy { Language, Singer, Style, Mood });
use jf::GroupBasis as CoreGroupBasis;
mirror_enum!(CoreGroupBasis => GroupBasis { Tag, Source, Lyrics, Title, Model, Artist, Metadata });
mirror_struct!(jf::GroupedSong => GroupedSong { position, track, entry, basis, confidence });
mirror_struct!(jf::SongGroup => SongGroup { key, name, songs });
use jf::GroupingState as CoreGroupingState;
mirror_enum!(CoreGroupingState => GroupingState {
    Running { progress },
    Done,
    Failed { message },
    Cancelled,
});
mirror_struct!(jf::Grouping => Grouping {
    id,
    collection,
    by,
    state,
    can_sort_playlist,
    can_make_playlists,
    groups,
});
use jf::AiSortingNeed as CoreAiSortingNeed;
mirror_enum!(CoreAiSortingNeed => AiSortingNeed {
    Nothing,
    Pro,
    Model { id, name, bytes },
    Unavailable { reason },
});
mirror_struct!(jf::AiSortingFacet => AiSortingFacet { by, need });
use jf::TextModelStatus as CoreTextModelStatus;
mirror_enum!(CoreTextModelStatus => TextModelStatus {
    NotDownloaded,
    Downloading { fraction },
    Ready,
    Failed { message },
});
mirror_struct!(jf::TextModelState => TextModelState {
    id,
    name,
    bytes,
    state,
    kept_bytes,
    note,
    memory_bytes,
    languages,
    language,
    recommended,
    in_use,
    next,
});
mirror_struct!(jf::GroupName => GroupName { group, name });
mirror_struct!(jf::AiSortingSnapshot => AiSortingSnapshot {
    version,
    available,
    plugin,
    engine,
    facets,
    models,
    grouping,
});

use jf::Typeface as CoreTypeface;
mirror_enum!(CoreTypeface => Typeface { System, Rounded, Serif, Mono });
use jf::Density as CoreDensity;
mirror_enum!(CoreDensity => Density { Compact, Standard, Roomy });
use jf::LyricsWeight as CoreLyricsWeight;
mirror_enum!(CoreLyricsWeight => LyricsWeight { Regular, Medium, Semibold, Bold, Heavy });
use jf::LyricsHighlight as CoreLyricsHighlight;
mirror_enum!(CoreLyricsHighlight => LyricsHighlight { Artwork, Accent, Custom { rgb } });
use jf::Place as CorePlace;
mirror_enum!(CorePlace => Place { Home, Albums, Artists, Songs, Playlists, Favourites, Search, Sources });
use jf::HomeSection as CoreHomeSection;
mirror_enum!(CoreHomeSection => HomeSection { Summary, RecentlyAdded, RecentlyPlayed, MostPlayed, Favourites });
use jf::NowPlayingLayout as CoreNowPlayingLayout;
mirror_enum!(CoreNowPlayingLayout => NowPlayingLayout { Stage, Artwork, Lyrics });
use jf::MiniPlayerStyle as CoreMiniPlayerStyle;
mirror_enum!(CoreMiniPlayerStyle => MiniPlayerStyle { Bar, Compact, Floating });

use jf::ShortcutCommand as CoreShortcutCommand;
mirror_enum!(CoreShortcutCommand => ShortcutCommand {
    PlayPause,
    Stop,
    Next,
    Previous,
    SkipForward,
    SkipBack,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    Repeat,
    Like,
    NowPlaying,
    Lyrics,
    Queue,
    Translations,
    DesktopLyrics,
    MiniPlayer,
    Refresh,
    Home,
    ForYou,
    Albums,
    Artists,
    Songs,
    Playlists,
    Favourites,
    Downloads,
    Search,
    Sources,
    Settings,
    Back,
});
use jf::ShortcutGroup as CoreShortcutGroup;
mirror_enum!(CoreShortcutGroup => ShortcutGroup { Playback, View, Go });
mirror_struct!(jf::ShortcutChord => ShortcutChord { text, caps, ctrl, cmd, alt, shift, key, while_typing });
mirror_struct!(jf::Shortcut => Shortcut { command, group, chords, changed });
mirror_struct!(jf::PressedKey => PressedKey { ctrl, cmd, alt, shift, key, shifted, latin });
mirror_struct!(jf::ShortcutRow => ShortcutRow { setting, shortcut });
mirror_struct!(jf::ShortcutChange => ShortcutChange { setting, value });
use jf::ShortcutRefusal as CoreShortcutRefusal;
mirror_enum!(CoreShortcutRefusal => ShortcutRefusal {
    UnknownKey,
    TextEditing,
    Navigation,
    System,
    Browser,
    App,
});
use jf::ShortcutChoice as CoreShortcutChoice;
mirror_enum!(CoreShortcutChoice => ShortcutChoice { Press { key }, NoKey, Reset });
use jf::ShortcutAnswer as CoreShortcutAnswer;
mirror_enum!(CoreShortcutAnswer => ShortcutAnswer {
    Waiting,
    Cancelled,
    Done { changes },
    InUse { chord, by, changes },
    Refused { chord, reason },
});

mirror_struct!(jf::LookSnapshot => LookSnapshot {
    version,
    corner_scale,
    glass,
    aurora,
    typeface,
    text_scale,
    density,
    lyrics_weight,
    lyrics_highlight,
    sidebar,
    home,
    now_playing,
    mini_player,
    customized,
    plugin,
    font_family,
    glass_style,
    glass_recipe,
    backdrop,
    fluid,
    vinyl,
    mini_window,
    shortcuts,
    lyrics_typeface,
    lyrics_font_family,
});

use jf::ProSource as CoreProSource;
mirror_enum!(CoreProSource => ProSource {
    None,
    Preview,
    Store { store },
    Code { suffix },
    Account { name },
});
use jf::CodeState as CoreCodeState;
mirror_enum!(CoreCodeState => CodeState { On, Checking, Unchecked, Paused, Removed, Expired, SignedOut });
use jf::CodeProblem as CoreCodeProblem;
mirror_enum!(CoreCodeProblem => CodeProblem { Offline, Unavailable, Invalid });
use jf::CodeError as CoreCodeError;
mirror_enum!(CoreCodeError => CodeError {
    Malformed,
    NotListed,
    Offline,
    Unavailable,
    Invalid,
    Limit,
    Expired,
    Taken,
});
mirror_struct!(jf::ProCodeStatus => ProCodeStatus {
    suffix,
    state,
    checked_at_ms,
    until_ms,
    problem,
    check_at_launch,
    expires_ms,
    signed_in,
});
mirror_struct!(jf::ProSignIn => ProSignIn {
    until_ms,
    needed,
    prompt,
    signing_in,
    error,
    devices_in_use,
    code_needed,
});
mirror_struct!(jf::ProSnapshot => ProSnapshot {
    version,
    active,
    source,
    preview,
    stores,
    codes,
    code,
    entering,
    code_error,
    devices_in_use,
    signs_in,
    sign_in,
    accounts,
    account,
    account_task,
    account_error,
    account_wait_ms,
    account_devices,
    sign_up,
});
conv_via_from!(jf::Password => Password);
mirror_struct!(jf::ProAccount => ProAccount {
    name,
    state,
    checked_at_ms,
    until_ms,
    problem,
    expires_ms,
    devices,
    limit,
    from_code,
    temporary_password,
});
use jf::AccountState as CoreAccountState;
mirror_enum!(CoreAccountState => AccountState { On, NoPro, Checking, Unchecked, Paused, Expired, SignedOut });
mirror_struct!(jf::AccountDevice => AccountDevice {
    id,
    platform,
    os,
    model,
    app,
    first_ms,
    last_ms,
    this_device,
});
use jf::AccountTask as CoreAccountTask;
mirror_enum!(CoreAccountTask => AccountTask {
    LookingUp,
    SigningIn,
    Making,
    ChangingPassword,
    LoadingDevices,
    SigningOut,
    Deleting,
});
use jf::AccountError as CoreAccountError;
mirror_enum!(CoreAccountError => AccountError {
    Name,
    Password,
    Wrong,
    Taken,
    Closed,
    CodeNeeded,
    CodeInvalid,
    CodeTaken,
    Limit,
    Blocked,
    TooManyTries,
    Full,
    NoServer,
    Offline,
    Unavailable,
    Invalid,
});
use jf::SignUp as CoreSignUp;
mirror_enum!(CoreSignUp => SignUp { Open, WithCode, Closed });

mirror_struct!(jf::UpdateInfo => UpdateInfo { version, url });
mirror_struct!(jf::UpdateSnapshot => UpdateSnapshot {
    version,
    supported,
    checking,
    available,
    last_checked_ms,
    auto,
    error,
});

// ---- Discover, details and comments (ADR-0022) --------------------------------------------------

use jf::ShelfStyle as CoreShelfStyle;
mirror_enum!(CoreShelfStyle => ShelfStyle { Row, Grid, Chart });
mirror_struct!(jf::Shelf => Shelf { id, title, style, items, more });
mirror_struct!(jf::DiscoverPage => DiscoverPage { request, source, shelves, error });

use jf::FactKey as CoreFactKey;
mirror_enum!(CoreFactKey => FactKey {
    Version,
    Genre,
    Language,
    Released,
    Label,
    Composer,
    Lyricist,
    Arranger,
    Producer,
    Popularity,
    Quality,
    Isrc,
    Disc,
    Track,
    Other { label },
});
mirror_struct!(jf::Fact => Fact { key, value });

use jf::QualityLabel as CoreQualityLabel;
mirror_enum!(CoreQualityLabel => QualityLabel { HiResLossless, Lossless, High, Standard });
mirror_struct!(jf::AudioFormat => AudioFormat {
    codec,
    sample_rate_hz,
    bit_depth,
    channels,
    bitrate_kbps,
    lossless,
    quality,
});
mirror_struct!(jf::ReplayGainValues => ReplayGainValues {
    track_gain_db,
    track_peak,
    album_gain_db,
    album_peak,
});
mirror_struct!(jf::TechnicalInfo => TechnicalInfo {
    format,
    container,
    file_size_bytes,
    duration_ms,
    replaygain,
    path,
});
mirror_struct!(jf::DetailsPage => DetailsPage {
    request,
    item,
    title,
    subtitle,
    description,
    image,
    facts,
    technical,
    comment_count,
    attribution,
    error,
});
mirror_struct!(jf::CommentEntry => CommentEntry { id, author, avatar, text, likes, time_ms, replies });
mirror_struct!(jf::CommentsPage => CommentsPage {
    request,
    item,
    hot,
    comments,
    total,
    next,
    attribution,
    error,
});
mirror_struct!(jf::ArtworkReady => ArtworkReady { url, size_px, path });

// ---- v0.0.8: source libraries and downloads -----------------------------------------------------

use jf::SourceLibraryPart as CoreSourceLibraryPart;
mirror_enum!(CoreSourceLibraryPart => SourceLibraryPart { LikedSongs, LikedAlbums, LikedArtists, Playlists });
mirror_struct!(jf::SourceLibraryEntry => SourceLibraryEntry { item, owned, songs_listed });
mirror_struct!(jf::SourceLibraryList => SourceLibraryList {
    part,
    entries,
    total,
    next,
    refreshed_at_ms,
    loading,
    error,
});
mirror_struct!(jf::SourceLibrary => SourceLibrary { plugin, name, attribution, lists });
mirror_struct!(jf::SourceLibrarySnapshot => SourceLibrarySnapshot { version, sources });
mirror_struct!(jf::SourceLibraryPage => SourceLibraryPage { request, plugin, part, entries, next, error });

// ---- CSV playlists and For You (ADR-0031) -------------------------------------------------------

mirror_struct!(jf::MissingSong => MissingSong { title, artist });
mirror_struct!(jf::PlaylistImportUpdate => PlaylistImportUpdate {
    request,
    name,
    total,
    done,
    found,
    searching,
    finished,
    playlist,
    missing,
});
mirror_struct!(jf::ForYouSource => ForYouSource {
    plugin,
    name,
    attribution,
    items,
    refreshed_at_ms,
    loading,
    error,
});
mirror_struct!(jf::BecauseYouPlayed => BecauseYouPlayed { artist, items });
mirror_struct!(jf::ForYouSnapshot => ForYouSnapshot {
    version,
    sources,
    because,
    because_loading,
    because_refreshed_at_ms,
});
mirror_struct!(jf::RadioSnapshot => RadioSnapshot { version, on, seeds, finding });

use jf::TrialChange as CoreTrialChange;
mirror_enum!(CoreTrialChange => TrialChange {
    Theme,
    Accent,
    Transparency,
    GlassStyle,
    PanelMaterial,
    Backdrop,
    FluidMotion,
    LyricsSize,
    LyricsAlign,
    Translation,
    Romanization,
    LyricsBar,
    LyricsGradual,
    LyricsFont,
    LyricsWeight,
    LyricsColour,
    WordByWord,
    Navigation,
    HomeLayout,
    Plugin,
});
mirror_struct!(jf::TrialSnapshot => TrialSnapshot {
    version,
    active,
    changes,
    plugin,
    plugin_settings_json,
    needs_pro,
    keeping,
});

use jf::DownloadsPaused as CoreDownloadsPaused;
mirror_enum!(CoreDownloadsPaused => DownloadsPaused { Offline, Metered });

use jf::DownloadError as CoreDownloadError;
mirror_enum!(CoreDownloadError => DownloadError {
    NotAllowed { service },
    NotOffered { service },
    Network { message },
    Storage { message },
    Other { message },
    Preview { service },
    Protected { service },
});

use jf::DownloadState as CoreDownloadState;
mirror_enum!(CoreDownloadState => DownloadState { Queued, Downloading, Done, Failed { error } });
mirror_struct!(jf::DownloadItem => DownloadItem {
    id,
    track,
    source,
    state,
    bytes_done,
    bytes_total,
    path,
    library_id,
    original,
});
mirror_struct!(jf::DownloadsSnapshot => DownloadsSnapshot { version, folder, items, bytes_used, paused });

impl From<jf::LyricsBar> for LyricsBar {
    fn from(value: jf::LyricsBar) -> Self {
        LyricsBar {
            line: value.line.conv(),
            next: value.next.conv(),
            words: value.words,
            line_progress: value.line_progress,
            current: value.current,
            dots: value.dots,
        }
    }
}

impl From<jf::Snapshot> for Snapshot {
    fn from(value: jf::Snapshot) -> Self {
        Snapshot {
            playback: value.playback.conv(),
            queue: value.queue.conv(),
            now_playing: value.now_playing.conv(),
            lyrics: value.lyrics.conv(),
            theme: value.theme.conv(),
            library_revision: value.library_revision,
            scanning: value.scanning,
            settings: value.settings.conv(),
            devices: value.devices.conv(),
            sources: value.sources.conv(),
            remote: value.remote.conv(),
            muted: value.muted,
            ai_lyrics: value.ai_lyrics.conv(),
            ai_sorting: value.ai_sorting.conv(),
            look: value.look.conv(),
            pro: value.pro.conv(),
            update: value.update.conv(),
            source_library: value.source_library.conv(),
            downloads: value.downloads.conv(),
            radio: value.radio.conv(),
            trial: value.trial.conv(),
        }
    }
}

impl From<Snapshot> for jf::Snapshot {
    fn from(value: Snapshot) -> Self {
        jf::Snapshot {
            playback: value.playback.conv(),
            queue: value.queue.conv(),
            now_playing: value.now_playing.conv(),
            lyrics: value.lyrics.conv(),
            theme: value.theme.conv(),
            library_revision: value.library_revision,
            scanning: value.scanning,
            settings: value.settings.conv(),
            devices: value.devices.conv(),
            sources: value.sources.conv(),
            remote: value.remote.conv(),
            muted: value.muted,
            ai_lyrics: value.ai_lyrics.conv(),
            ai_sorting: value.ai_sorting.conv(),
            look: value.look.conv(),
            pro: value.pro.conv(),
            update: value.update.conv(),
            source_library: value.source_library.conv(),
            downloads: value.downloads.conv(),
            radio: value.radio.conv(),
            trial: value.trial.conv(),
        }
    }
}

impl From<jf::Event> for Event {
    fn from(value: jf::Event) -> Self {
        match value {
            jf::Event::Playback(snapshot) => Event::Playback {
                snapshot: snapshot.conv(),
            },
            jf::Event::Queue(snapshot) => Event::Queue {
                snapshot: snapshot.conv(),
            },
            jf::Event::NowPlaying(snapshot) => Event::NowPlaying {
                snapshot: snapshot.conv(),
            },
            jf::Event::Lyrics(snapshot) => Event::Lyrics {
                snapshot: snapshot.conv(),
            },
            jf::Event::Theme(snapshot) => Event::Theme {
                snapshot: snapshot.conv(),
            },
            jf::Event::Scan(status) => Event::Scan {
                status: status.into(),
            },
            jf::Event::LibraryChanged { revision } => Event::LibraryChanged { revision },
            jf::Event::PlaylistCreated { request, id } => Event::PlaylistCreated {
                request: request.0,
                id,
            },
            jf::Event::Settings(snapshot) => Event::Settings {
                snapshot: snapshot.conv(),
            },
            jf::Event::Devices(snapshot) => Event::Devices {
                snapshot: snapshot.conv(),
            },
            jf::Event::Sources(snapshot) => Event::Sources {
                snapshot: snapshot.conv(),
            },
            jf::Event::Remote(snapshot) => Event::Remote {
                snapshot: snapshot.conv(),
            },
            jf::Event::Auth(update) => Event::Auth {
                update: update.conv(),
            },
            jf::Event::SearchResults(update) => Event::SearchResults {
                update: update.conv(),
            },
            jf::Event::BrowsePage(update) => Event::BrowsePage {
                update: update.conv(),
            },
            jf::Event::Buffering { uid, buffering } => Event::Buffering { uid, buffering },
            jf::Event::CommandFailed { id, error } => Event::CommandFailed { id: id.0, error },
            jf::Event::Error { message } => Event::Error { message },
            jf::Event::AiLyrics(snapshot) => Event::AiLyrics {
                snapshot: snapshot.conv(),
            },
            jf::Event::AiSorting(snapshot) => Event::AiSorting {
                snapshot: snapshot.conv(),
            },
            jf::Event::Look(snapshot) => Event::Look {
                snapshot: snapshot.conv(),
            },
            jf::Event::Pro(snapshot) => Event::Pro {
                snapshot: snapshot.conv(),
            },
            jf::Event::Update(snapshot) => Event::Update {
                snapshot: snapshot.conv(),
            },
            jf::Event::Discover(page) => Event::Discover { page: page.conv() },
            jf::Event::Details(page) => Event::Details { page: page.conv() },
            jf::Event::Comments(page) => Event::Comments { page: page.conv() },
            jf::Event::Artwork(ready) => Event::Artwork { ready: ready.conv() },
            jf::Event::SearchPage(page) => Event::SearchPage { page: page.conv() },
            jf::Event::SourceLibrary(snapshot) => Event::SourceLibrary {
                snapshot: snapshot.conv(),
            },
            jf::Event::SourceLibraryPage(page) => Event::SourceLibraryPage { page: page.conv() },
            jf::Event::Downloads(snapshot) => Event::Downloads {
                snapshot: snapshot.conv(),
            },
            jf::Event::PlaylistImport(update) => Event::PlaylistImport {
                update: update.conv(),
            },
            jf::Event::ForYou(snapshot) => Event::ForYou {
                snapshot: snapshot.conv(),
            },
            jf::Event::Radio(snapshot) => Event::Radio {
                snapshot: snapshot.conv(),
            },
            jf::Event::Refreshed { request, error } => Event::Refreshed {
                request: request.0,
                error,
            },
            jf::Event::CollectionLoading(update) => Event::CollectionLoading {
                update: update.conv(),
            },
            jf::Event::Trial(snapshot) => Event::Trial {
                snapshot: snapshot.conv(),
            },
        }
    }
}

impl From<Event> for jf::Event {
    fn from(value: Event) -> Self {
        match value {
            Event::Playback { snapshot } => jf::Event::Playback(snapshot.conv()),
            Event::Queue { snapshot } => jf::Event::Queue(snapshot.conv()),
            Event::NowPlaying { snapshot } => jf::Event::NowPlaying(snapshot.conv()),
            Event::Lyrics { snapshot } => jf::Event::Lyrics(snapshot.conv()),
            Event::Theme { snapshot } => jf::Event::Theme(snapshot.conv()),
            Event::Scan { status } => jf::Event::Scan(status.into()),
            Event::LibraryChanged { revision } => jf::Event::LibraryChanged { revision },
            Event::PlaylistCreated { request, id } => jf::Event::PlaylistCreated {
                request: jf::CommandId(request),
                id,
            },
            Event::Settings { snapshot } => jf::Event::Settings(snapshot.conv()),
            Event::Devices { snapshot } => jf::Event::Devices(snapshot.conv()),
            Event::Sources { snapshot } => jf::Event::Sources(snapshot.conv()),
            Event::Remote { snapshot } => jf::Event::Remote(snapshot.conv()),
            Event::Auth { update } => jf::Event::Auth(update.conv()),
            Event::SearchResults { update } => jf::Event::SearchResults(update.conv()),
            Event::BrowsePage { update } => jf::Event::BrowsePage(update.conv()),
            Event::Buffering { uid, buffering } => jf::Event::Buffering { uid, buffering },
            Event::CommandFailed { id, error } => jf::Event::CommandFailed {
                id: jf::CommandId(id),
                error,
            },
            Event::Error { message } => jf::Event::Error { message },
            Event::AiLyrics { snapshot } => jf::Event::AiLyrics(snapshot.conv()),
            Event::AiSorting { snapshot } => jf::Event::AiSorting(snapshot.conv()),
            Event::Look { snapshot } => jf::Event::Look(snapshot.conv()),
            Event::Pro { snapshot } => jf::Event::Pro(snapshot.conv()),
            Event::Update { snapshot } => jf::Event::Update(snapshot.conv()),
            Event::Discover { page } => jf::Event::Discover(page.conv()),
            Event::Details { page } => jf::Event::Details(page.conv()),
            Event::Comments { page } => jf::Event::Comments(page.conv()),
            Event::Artwork { ready } => jf::Event::Artwork(ready.conv()),
            Event::SearchPage { page } => jf::Event::SearchPage(page.conv()),
            Event::SourceLibrary { snapshot } => jf::Event::SourceLibrary(snapshot.conv()),
            Event::SourceLibraryPage { page } => jf::Event::SourceLibraryPage(page.conv()),
            Event::Downloads { snapshot } => jf::Event::Downloads(snapshot.conv()),
            Event::PlaylistImport { update } => jf::Event::PlaylistImport(update.conv()),
            Event::ForYou { snapshot } => jf::Event::ForYou(snapshot.conv()),
            Event::Radio { snapshot } => jf::Event::Radio(snapshot.conv()),
            Event::Refreshed { request, error } => jf::Event::Refreshed {
                request: jf::CommandId(request),
                error,
            },
            Event::CollectionLoading { update } => jf::Event::CollectionLoading(Arc::new(update.into())),
            Event::Trial { snapshot } => jf::Event::Trial(snapshot.conv()),
        }
    }
}
