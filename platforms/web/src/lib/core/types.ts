// The JSON shapes jf-web (core/jf-web, jf-plugin-model, jf-lyrics, jf-palette) reads and writes:
// serde's defaults, so field names are snake_case, unit enum variants are their Rust names
// ("Track") and payload variants are one-key objects ({"InvalidInput": "…"}).

import type { LyricTimeline } from '../drawing/lyricCursor';

export type ItemKind = 'Track' | 'Album' | 'Artist' | 'Playlist' | 'Folder';

export interface Header {
  name: string;
  value: string;
}

export interface ImageRef {
  url: string;
  headers: Header[];
  width: number | null;
  height: number | null;
}

export interface Unplayable {
  reason: 'Paywall' | 'Region' | 'Unavailable' | 'Other';
  message: string | null;
}

export interface Item {
  id: string;
  kind: ItemKind;
  title: string;
  artist: string | null;
  album: string | null;
  album_id: string | null;
  artist_id: string | null;
  duration_ms: number | null;
  track_number: number | null;
  disc_number: number | null;
  year: number | null;
  child_count: number | null;
  isrc: string | null;
  artwork: ImageRef | null;
  explicit: boolean;
  playable: boolean;
  unplayable: Unplayable | null;
}

export interface ItemPage {
  items: Item[];
  next: string | null;
  total: number | null;
}

/** A streaming level; Hi-Res and Master come with plugin API 1.4 (ADR-0029 §2). */
export type Quality = 'Low' | 'Normal' | 'High' | 'Lossless' | 'HiRes' | 'Master';

/** Streaming Quality (ADR-0026 §1; the core's `StreamingQuality`): Auto is Lossless, or High on a
 *  metered connection; Master and Hi-Res where a source offers them (ADR-0029 §2). */
export type StreamingQuality = 'auto' | 'master' | 'hi_res' | 'lossless' | 'high' | 'normal' | 'low';

/** Why the quality menu offers no levels (jf_web::quality::QualityNote). */
export type QualityNote = { kind: 'files_play_as_they_are' } | { kind: 'set_in_service'; service: string };

/** The quality menu for what plays (jf_web::quality::Menu). */
export interface QualityMenuInfo {
  /** Auto, then the source's levels best first; empty when there is no choice. */
  qualities: StreamingQuality[];
  note: QualityNote | null;
}

export interface StreamInfo {
  url: string;
  headers: Header[];
  expires_at_ms: number | null;
  codec: string | null;
  bitrate_kbps: number | null;
  cacheable: boolean;
}

export type LyricFormat = 'Plain' | 'Lrc' | 'Elrc' | 'Ttml' | 'Vtt' | 'JsonSyllables';

export interface LyricPayload {
  format: LyricFormat;
  text: string;
  language: string | null;
  attribution: string | null;
}

export type Capability =
  | 'Auth'
  | 'Search'
  | 'Browse'
  | 'ResolveStream'
  | 'Lyrics'
  | 'Artwork'
  | 'Recommendations'
  /** API 1.1: plays on the person's own devices (a manifest capability; Jellyfesh Web refuses such plugins). */
  | 'Remote'
  /** API 1.2 (manifest capabilities): making lyrics and the look (Pro), Discover, details, comments. */
  | 'MakeLyrics'
  | 'Appearance'
  | 'Discover'
  | 'Details'
  | 'Comments'
  /** API 1.3 (manifest capabilities): the person's likes and playlists, and downloads. */
  | 'Library'
  | 'Download'
  /** API 1.4 (a manifest capability): grouping songs (Pro, ADR-0030). */
  | 'SortSongs'
  /** API 1.5 (a manifest capability): songs like one of its own, for Radio (ADR-0035). */
  | 'Similar';

/** API 1.2: a host import the manifest declares (`Text` from API 1.4). */
export type Permission = 'Audio' | 'Speech' | 'Text';
export type AuthKind = 'Qr' | 'Oauth' | 'CookieImport' | 'PasswordExchange' | 'ApiKey';
export type FieldKind = 'Text' | 'Email' | 'Url' | 'Number' | 'CookieHeader';

export interface FieldSpec {
  name: string;
  label: string;
  kind: FieldKind;
  secret: boolean;
  required: boolean;
  placeholder: string | null;
  help: string | null;
}

export interface FieldValue {
  name: string;
  value: string;
}

export interface Flow {
  id: string;
  kind: AuthKind;
  state: string;
  oauth: null | {
    redirect_uri: string;
    code_challenge: string;
    code_challenge_method: string;
    state: string;
  };
}

export type Step =
  | { ShowQr: { data: string; hint: string | null; expires_at_ms: number | null } }
  | { ShowCode: { code: string; hint: string; expires_at_ms: number | null } }
  | { OpenUrl: { url: string; capture: 'None' | 'Loopback' } }
  | { AskFields: FieldSpec[] }
  | { Waiting: string }
  | { Done: string }
  | { Failed: string };

export interface FlowStep {
  step: Step;
  state: string;
  poll_after_ms: number | null;
}

/** One step for the sign-in sheet (jf_plugin_model::AuthStep). */
export type AuthStep =
  | { ShowQr: { data: string; hint: string | null; expires_at_ms: number | null } }
  /** `qr` (API 1.5, ADR-0036): the page where the code goes, drawn as a QR code beside it. */
  | { ShowCode: { code: string; hint: string; expires_at_ms: number | null; qr?: string | null } }
  | { OpenUrl: { url: string } }
  | { AskFields: { fields: FieldSpec[] } }
  | { Waiting: { message: string } }
  | { Done: { account: string } }
  | { Failed: { message: string } };

/** What the page does next in a sign-in flow (jf_web::sources::FlowAction). */
export type FlowAction =
  | {
      next: 'call';
      call: 'begin' | 'poll' | 'submit';
      flow: Flow;
      fields: FieldValue[];
      protect: string[];
      keystore: boolean;
      restart: boolean;
    }
  /** Ask the plugin's `code-link.link` (API 1.5), then `linked` with its answer. */
  | { next: 'link'; code: string; state: string }
  | { next: 'poll'; step: AuthStep; after_ms: number }
  | { next: 'form'; step: AuthStep }
  | { next: 'redirect'; step: AuthStep }
  | { next: 'finish'; step: AuthStep };

export type PluginError =
  | 'Unsupported'
  | 'AuthRequired'
  | 'NotFound'
  | 'RateLimited'
  | { InvalidInput: string }
  | { Network: string }
  | { Service: string }
  | { Internal: string };

export type AllowRule = { Setting: string } | { Host: { host: string; wildcard: boolean; port: number } };

export interface ContentPolicy {
  unified_search: boolean;
  mixed_queue: boolean;
  library_storage: 'None' | 'Metadata' | 'Full';
  metadata_ttl_secs: number | null;
  lyrics_sync: boolean;
  attribution: string | null;
  /** API 1.3: the streaming levels the source honours, best first (missing before). */
  qualities?: Quality[];
  /** API 1.5: false keeps the source's songs out of AI features (missing before: allowed). */
  ai_processing?: boolean;
}

export type SignatureStatus =
  | 'Unsigned'
  | { Trusted: { key_id: string; label: string } }
  | { Community: { key_id: string } };

/** The manifest's `[links]` (API 1.1): https URL templates holding `{id}`, filled in by jf-web. */
export interface Links {
  track: string | null;
  album: string | null;
  artist: string | null;
  playlist: string | null;
}

/** A package as a plugin worker read and verified it (jf_web_sandbox::PackageInfo). */
export interface PackageInfo {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string | null;
  official: boolean;
  signature: SignatureStatus;
  api_version: string;
  capabilities: Capability[];
  auth_kinds: AuthKind[];
  playback_mode: 'Stream' | 'Vendor' | 'Remote';
  allow: AllowRule[];
  max_rps: number;
  settings_schema: SettingsSchema;
  settings_defaults: Record<string, unknown>;
  content_policy: ContentPolicy;
  /** Missing from packages kept before API 1.1. */
  links?: Links;
  wasm_sha256: string;
  has_icon: boolean;
  /** API 1.2; missing from packages kept before it. */
  permissions?: Permission[];
  /** The schema translated by the package, by language tag (API 1.2). */
  localized_schemas?: Record<string, SettingsSchema>;
  /** What the package tells people, by language tag: `messages.<English text>` and its words (API 1.8). */
  messages?: Record<string, Record<string, string>>;
  requires_pro?: boolean;
  extension?: boolean;
  /** `[qr] code_link` (API 1.5, ADR-0036): a QR code beside a code a login shows. */
  code_link?: boolean;
}

// ---- API 1.3 answers (jf_plugin_model's types, as serde writes them) --------------------------

/** A playlist in the person's library on a service (`library.playlist-entry`). */
export interface SourcePlaylistEntry {
  item: Item;
  /** The person's own playlist, or one they collaborate on. */
  owned: boolean;
  /** The service lists its songs here (false: only in its own app). */
  songs_listed: boolean;
}

export interface PlaylistPage {
  entries: SourcePlaylistEntry[];
  next: string | null;
  total: number | null;
}

/** Where to fetch a song's file (`download.download-info`), checked by jf-web. */
export interface DownloadInfo {
  url: string;
  headers: { name: string; value: string }[];
  /** The file's extension, without the dot. */
  container: string;
  size: number | null;
  /** The file exactly as the server keeps it. */
  original: boolean;
  file_name: string | null;
}

// ---- the sources' likes and playlists (jf_web::source_library) --------------------------------

export type SourceLibraryPart = 'liked_songs' | 'liked_albums' | 'liked_artists' | 'playlists';

export interface SourceLibraryEntry {
  item: Item;
  owned: boolean;
  songs_listed: boolean;
}

export interface SourceLibraryList {
  part: SourceLibraryPart;
  entries: SourceLibraryEntry[];
  total: number | null;
  next: string | null;
  refreshed_at_ms: number | null;
  loading: boolean;
  error: string | null;
}

export interface SourceLibrary {
  plugin: string;
  name: string;
  attribution: string | null;
  /** In the order Liked Songs, Liked Albums, Liked Artists, Playlists; lists it does not keep left out. */
  lists: SourceLibraryList[];
  /** The lists it answered `unsupported` for. */
  unsupported?: SourceLibraryPart[];
}

// ---- API 1.2 answers (jf_plugin_model's types, as serde writes them) --------------------------

export type ShelfStyle = 'Row' | 'Grid' | 'Chart';

export interface Shelf {
  id: string;
  title: string;
  style: ShelfStyle;
  items: Item[];
  /** A node for See All (browse it). */
  more: string | null;
}

// ---- details (jf_web::details) --------------------------------------------------------------

export type QualityLabel = 'HiResLossless' | 'Lossless' | 'High' | 'Standard';

/** The format of what plays or of a file, with the core's quality label. */
export interface AudioFormat {
  codec: string | null;
  sample_rate_hz: number | null;
  bit_depth: number | null;
  channels: number | null;
  bitrate_kbps: number | null;
  lossless: boolean | null;
  quality: QualityLabel | null;
}

/** One row of Get Info, by key; the page words it. */
export type InfoRow =
  | { key: 'Title' | 'Artist' | 'Album' | 'Version' | 'Year' | 'Genre' | 'Composer' | 'Lyricist' | 'Label' | 'File' | 'Source'; value: string }
  | { key: 'Length' | 'Size'; value: number }
  | { key: 'Bitrate'; value: number }
  | { key: 'Quality'; value: QualityLabel }
  | { key: 'Format'; value: { codec: string | null; bit_depth: number | null; sample_rate_hz: number | null; channels: number | null } }
  | { key: 'ReplayGain'; value: ReplayGainInfo };

/** What the page knows of a song, for its rows (jf_web::details::Known). */
export interface KnownSong {
  title?: string | null;
  artist?: string | null;
  album?: string | null;
  year?: string | null;
  duration_ms?: number | null;
  size_bytes?: number | null;
  replaygain?: ReplayGainInfo | null;
  file?: string | null;
  source?: string | null;
}

export interface SongRows {
  about: InfoRow[];
  audio: InfoRow[];
}

/** A source's Discover page (jf_web::discover). */
export interface DiscoverPage {
  shelves: Shelf[];
  error: string | null;
  /** What See All browses, by shelf id. */
  see_all: Record<string, Item>;
  /** Made by Jellyfesh rather than the plugin: shelves are worded by id (`for_you`). */
  made: boolean;
}

export type FactKey =
  | 'Version'
  | 'Genre'
  | 'Language'
  | 'Released'
  | 'Label'
  | 'Composer'
  | 'Lyricist'
  | 'Arranger'
  | 'Producer'
  | 'Popularity'
  | 'Quality'
  | { Other: string };

export interface Fact {
  key: FactKey;
  value: string;
}

export interface ItemDetails {
  description: string | null;
  image: ImageRef | null;
  facts: Fact[];
  comment_count: number | null;
}

export interface Comment {
  id: string;
  author: string;
  avatar: ImageRef | null;
  text: string;
  likes: number | null;
  time_ms: number | null;
  replies: number | null;
}

export interface CommentPage {
  hot: Comment[];
  comments: Comment[];
  total: number | null;
  next: string | null;
}

export type MakerNeed = 'Nothing' | 'SignIn' | { Model: string } | { Unavailable: string };

export interface MakerPlan {
  mode: 'OnDevice' | 'Online';
  engine: string;
  upload_to: string | null;
  need: MakerNeed;
  automatic: boolean;
}

export interface MakeSong {
  title: string;
  artist: string | null;
  album: string | null;
  duration_ms: number;
  text: string | null;
  language: string | null;
}

export interface Made {
  lyrics: LyricPayload;
  engine: string;
}

// ---- API 1.4 answers: AI Sorting (jf_plugin_model's types, as serde writes them) ----------------

/** What songs are grouped by in `sorter.classify` (the core decides Singer). */
export type SortFacet = 'Language' | 'Style' | 'Mood';

/** What `sorter.classify` needs first for a facet. */
export type SortNeed = 'Nothing' | { Model: string } | { Unavailable: string };

/** What `sorter.classify` would do now (`sorter.plan`). */
export interface SorterPlan {
  engine: string;
  facets: { facet: SortFacet; need: SortNeed }[];
  /** Whether the plugin wants the songs' lyrics. */
  lyrics: boolean;
}

/** A song as `sorter.classify` gets it: text only. */
export interface SortSong {
  key: number;
  title: string;
  artist: string | null;
  album: string | null;
  genres: string[];
  language: string | null;
  lyrics: string | null;
}

/** The group a plugin put one song in. */
export interface SortVerdict {
  key: number;
  group: string;
  basis: 'Stated' | 'Lyrics' | 'Title' | 'Model';
  confidence: number;
}

export type Typeface = 'System' | 'Rounded' | 'Serif' | 'Mono';
export type Density = 'Compact' | 'Standard' | 'Roomy';
export type LyricsWeight = 'Regular' | 'Medium' | 'Semibold' | 'Bold' | 'Heavy';
export type Highlight = 'Artwork' | 'Accent' | { Custom: number };
export type Place = 'Home' | 'Albums' | 'Artists' | 'Songs' | 'Playlists' | 'Favourites' | 'Search' | 'Sources';
export type HomeSection = 'Summary' | 'RecentlyAdded' | 'RecentlyPlayed' | 'MostPlayed' | 'Favourites';
export type NowPlayingLayout = 'Stage' | 'Artwork' | 'Lyrics';
export type MiniPlayerStyle = 'Bar' | 'Compact' | 'Floating';

/** An appearance plugin's look (API 1.2); every field optional. */
export interface Look {
  corner_scale: number | null;
  glass: number | null;
  aurora: number | null;
  typeface: Typeface | null;
  text_scale: number | null;
  density: Density | null;
  lyrics_weight: LyricsWeight | null;
  lyrics_highlight: Highlight | null;
  sidebar: Place[] | null;
  home: HomeSection[] | null;
  now_playing: NowPlayingLayout | null;
  mini_player: MiniPlayerStyle | null;
}

/** One setting of a plugin's schema (profiles 1.1 and 1.2). */
export interface SettingSpec {
  type: 'string' | 'integer' | 'number' | 'boolean' | 'array';
  title?: string;
  description?: string;
  default?: unknown;
  enum?: string[];
  /** Profile 1.2: `color` is `#RRGGBB` (a colour well); profile 1.6: `font`, a font picker (ADR-0039);
   *  profile 1.7: `shortcut`, the key of the command `x-jf-command` names (ADR-0052). */
  format?: 'uri' | 'email' | 'color' | 'font' | 'shortcut';
  minLength?: number;
  maxLength?: number;
  minimum?: number;
  maximum?: number;
  /** Profile 1.2: a slider's step. */
  multipleOf?: number;
  /** Profile 1.2: choices with titles. */
  oneOf?: { const: string | number; title?: string }[];
  /** Profile 1.2: an ordered checklist's items (`type: "array"`, `uniqueItems`). */
  items?: { type?: string; enum?: string[]; oneOf?: { const: string; title?: string }[] };
  uniqueItems?: boolean;
  /** Profile 1.2: consecutive settings with the same group share a heading. */
  'x-jf-group'?: string;
  /** Profile 1.7, with `format: shortcut`: the command whose key it is. */
  'x-jf-command'?: string;
}

// ---- shortcut keys (jf_plugin_model::shortcuts; ADR-0052) ---------------------------------------

/** What a key can do (`ShortcutCommand`; the web has no Downloads). */
export type ShortcutCommand =
  | 'play_pause'
  | 'stop'
  | 'next'
  | 'previous'
  | 'skip_forward'
  | 'skip_back'
  | 'volume_up'
  | 'volume_down'
  | 'mute'
  | 'shuffle'
  | 'repeat'
  | 'like'
  | 'now_playing'
  | 'lyrics'
  | 'queue'
  | 'translations'
  | 'desktop_lyrics'
  | 'mini_player'
  | 'refresh'
  | 'home'
  | 'for_you'
  | 'albums'
  | 'artists'
  | 'songs'
  | 'playlists'
  | 'favourites'
  | 'search'
  | 'sources'
  | 'settings'
  | 'back';

export interface ShortcutChord {
  /** The text that is stored (`Ctrl+Shift+K`); never shown. */
  text: string;
  /** The key caps to show, in order; only `Space` is a word to translate. */
  caps: string[];
  ctrl: boolean;
  cmd: boolean;
  alt: boolean;
  shift: boolean;
  key: string;
  while_typing: boolean;
}

/** A command and the keys it has now: the one to show first; none when it has none. */
export interface Shortcut {
  command: ShortcutCommand;
  group: 'playback' | 'view' | 'go';
  chords: ShortcutChord[];
  /** They are not the page's own. */
  changed: boolean;
}

/** A shortcut setting's row in its plugin's form. */
export interface ShortcutRow {
  setting: string;
  shortcut: Shortcut;
}

/** A setting to change, and its new value. */
export interface ShortcutChange {
  setting: string;
  value: string;
}

export type ShortcutRefusal = 'unknown_key' | 'text_editing' | 'navigation' | 'system' | 'browser' | 'app';

/** What comes of a key pressed in a row, or of Use Default. */
export type ShortcutAnswer =
  | { type: 'waiting' }
  | { type: 'cancelled' }
  | { type: 'done'; changes: ShortcutChange[] }
  | { type: 'in_use'; chord: ShortcutChord; by: ShortcutCommand; changes: ShortcutChange[] }
  | { type: 'refused'; chord: ShortcutChord | null; reason: ShortcutRefusal };

export interface SettingsSchema {
  title?: string;
  description?: string;
  type?: 'object';
  properties?: Record<string, SettingSpec>;
  required?: string[];
}

// ---- the session ------------------------------------------------------------------------------

export type RepeatMode = 'off' | 'all' | 'one';

/** A queue entry as the views show it (jf_web::session::Row). */
export interface Row {
  uid: number;
  kind: 'source' | 'file';
  plugin: string | null;
  id: string;
  title: string;
  artist: string | null;
  album: string | null;
  duration_ms: number | null;
  artwork_url: string | null;
  album_key: string | null;
}

export interface QueueSnapshot {
  revision: number;
  length: number;
  position: number | null;
  current: Row | null;
  shuffle: boolean;
  repeat: RepeatMode;
  up_next: Row[];
}

export interface HistoryRow {
  title: string;
  artist: string | null;
  plugin: string | null;
  played_at_ms: number;
}

export type NewEntry = { kind: 'source'; plugin: string; item: Item } | { kind: 'file'; id: string };

export type Transition = { kind: 'gapless' } | { kind: 'crossfade'; overlap_ms: number };

export type PreviousAction = { action: 'restart' } | { action: 'play'; row: Row };

/** A remote session's devices (the core's `Remote` slice, ADR-0018), for the device button. */
export interface RemoteDevices {
  devices: { id: string; name: string; active: boolean }[];
}

export interface ReplayGainInfo {
  track_gain_db: number | null;
  track_peak: number | null;
  album_gain_db: number | null;
  album_peak: number | null;
}

export interface FileMeta {
  id: string;
  name: string;
  title: string;
  artist: string | null;
  album: string | null;
  duration_ms: number | null;
  replaygain: ReplayGainInfo | null;
}

/** A dragged-in file's tags (jf_web_media::tags::FileTags). */
export interface FileTags {
  title: string | null;
  artist: string | null;
  album: string | null;
  album_artist: string | null;
  /** Each ARTIST value and the ARTISTS list as tagged (the library splits them into artists). */
  artist_values: string[];
  explicit_artists: string[];
  year: number | null;
  track_no: number | null;
  disc_no: number | null;
  duration_ms: number | null;
  codec: string | null;
  sample_rate: number | null;
  channels: number | null;
  bitrate_kbps: number | null;
  replaygain: ReplayGainInfo | null;
  lyrics: string | null;
  /** The GENRE tags joined as the library keeps them, and the LANGUAGE tag (AI Sorting). */
  genre: string | null;
  language: string | null;
  cover_mime: string | null;
}

// ---- settings ---------------------------------------------------------------------------------

export type BandKind = 'Peaking' | 'LowShelf' | 'HighShelf';

export interface EqBand {
  kind: BandKind;
  freq_hz: number;
  gain_db: number;
  q: number;
  enabled: boolean;
}

export interface EqSettings {
  enabled: boolean;
  preamp_db: number;
  bands: EqBand[];
}

export interface CrossfadeSettings {
  enabled: boolean;
  duration_ms: number;
  album_continuity: boolean;
}

/** How much the page moves (Settings › Appearance › Animations; ADR-0056). */
export type Animations = 'lively' | 'calm' | 'off';
export type LyricsAlign = 'start' | 'center';
/** How heavy the lyrics are, as the settings have it (ADR-0059, Jellyfesh Pro). */
export type LyricsWeightChoice = 'regular' | 'medium' | 'semibold' | 'bold' | 'heavy';
/** The colour of the words already sung (ADR-0059, Jellyfesh Pro); `rgb` is 0xRRGGBB. */
export type LyricsColour = { kind: 'artwork' } | { kind: 'accent' } | { kind: 'custom'; rgb: number };

/** The Now Playing backdrop (Blurred Cover from v0.0.10, ADR-0029 §6; Fluid from v0.1.1, ADR-0039, Pro). */
export type BackdropStyle = 'artwork' | 'blurred_cover' | 'misty' | 'fluid';

/** What a trial of looks changes (ADR-0046; jf-web's trial::TrialChange, the core's names). */
export type TrialChange =
  | 'Theme'
  | 'Accent'
  | 'Transparency'
  | 'GlassStyle'
  | 'PanelMaterial'
  | 'Backdrop'
  | 'FluidMotion'
  | 'LyricsSize'
  | 'LyricsAlign'
  | 'Translation'
  | 'Romanization'
  | 'LyricsBar'
  | 'LyricsGradual'
  | 'LyricsFont'
  | 'LyricsWeight'
  | 'LyricsColour'
  | 'WordByWord'
  | 'Navigation'
  | 'HomeLayout'
  | 'Plugin';

/** Looks being tried (ADR-0046; jf-web's trial::TrialSnapshot, the core's Trial slice). */
export interface TrialSnapshot {
  /** A trial is on: the page shows the bar with Undo and Keep. */
  active: boolean;
  /** What it changes, in the pages' order. */
  changes: TrialChange[];
  /** The appearance plugin whose settings it tries. */
  plugin: string | null;
  /** Those settings (JSON): the plugin's form shows them while they are tried. */
  plugin_settings_json: string | null;
  /** It tries a Pro look while Pro is off: Keep opens the Pro sheet. */
  needs_pro: boolean;
  /** Keep was chosen and waits for Pro: kept once Pro is active. */
  keeping: boolean;
}

/** What a trial shows without Pro because it tries it (jf-web's trial::Unlocks). */
export interface TrialUnlocks {
  glass_style: boolean;
  backdrop: boolean;
  lyrics_weight: boolean;
  lyrics_colour: boolean;
}

export interface WebSettings {
  appearance: 'system' | 'light' | 'dark';
  /** The Now Playing backdrop (Blurred Cover from v0.0.10, ADR-0029 §6; Fluid from v0.1.1, ADR-0039, Pro). */
  style: BackdropStyle;
  /** Settings › Appearance › Panel Material (Misty 1.2 MAT-05). */
  panel_material: 'solid' | 'frosted';
  /** Settings › Appearance › Transparency › Glass Style (ADR-0039, Jellyfesh Pro). */
  glass_style: GlassStyle;
  /** How the Fluid backdrop moves (ADR-0039). */
  fluid_motion: FluidMotion;
  hue_source: { kind: 'artwork' } | { kind: 'fixed'; hue: number };
  reduce_effects: boolean;
  /** How see-through glass is: 0 solid … 1 clearest, 0.5 the tokens' own alphas (clamped by the core). */
  transparency: number;
  /** Lyrics Size (ADR-0059): 0.6 to 2.0 in steps of 0.05; Now Playing's lyrics multiply by it. */
  lyrics_scale: number;
  lyrics_align: LyricsAlign;
  show_translation: boolean;
  show_romanization: boolean;
  crossfade: CrossfadeSettings;
  replaygain_mode: 'Off' | 'Track' | 'Album';
  preamp_db: number;
  eq: EqSettings;
  resume_on_launch: boolean;
  /** Streaming Quality; `auto` by default. */
  streaming_quality: StreamingQuality;
  language: string | null;
  /** Show Lyrics Bar (Settings › Appearance › Lyrics); on by default. */
  show_lyrics_bar: boolean;
  /** Desktop Lyrics: a Document Picture-in-Picture window, where the browser offers one; off by default. */
  desktop_lyrics: boolean;
  /** Settings › Appearance › Mini Player (the core's; the web shows Layout, Size and Show Lyrics Line). */
  mini_player: MiniPlayerSettings;
  /** Settings › Downloads (ADR-0034 §4): the core's names and defaults. */
  downloads: WebDownloadSettings;
  /** Settings › Playback › Radio › Explore (ADR-0040): how far Radio reaches; `balanced` by default. */
  radio_explore: RadioExplore;
  /** Vinyl (Now Playing's vinyl button, ADR-0038 §4); shown only while Pro is active. Off by default. */
  vinyl: boolean;
  /** The welcome guide has been seen (ADR-0042); off by default, as in the core. */
  welcome_seen: boolean;
  /** The plugin guide has been seen (ADR-0048); off by default, as in the core. */
  plugin_guide_seen: boolean;
  /** Opening Animation (ADR-0047); on by default. */
  opening_animation: boolean;
  /** Settings › Appearance › Layout › Navigation: where the places are in a wide window. */
  navigation: Navigation;
  /** Settings › Appearance › Layout › Home. */
  home_layout: HomeLayout;
  /** Settings › Appearance › Lyrics › Gradual Change (ADR-0051); on by default. */
  lyrics_gradual: boolean;
  /** The lyrics' font (ADR-0059): `system`, `rounded`, `serif`, `mono` or a family's name; null is the
   *  page's own. */
  lyrics_font: string | null;
  /** How heavy the lyrics are, and the colour of the words already sung (Jellyfesh Pro); null leaves it
   *  to the look. */
  lyrics_weight: LyricsWeightChoice | null;
  lyrics_colour: LyricsColour | null;
  /** Word by Word, with Words Rise and Long Notes Grow: on by default. */
  word_by_word: boolean;
  word_rise: boolean;
  word_grow: boolean;
  /** Estimate the Words of lyrics with times for lines only; off by default. */
  word_estimate: boolean;
  /** Animations (ADR-0056); Lively by default. */
  animations: Animations;
}

/** Where the places are in a window 761 px or wider (ADR-0050). */
export type Navigation = 'sidebar' | 'top_bar' | 'rail';
/** How Home is laid out (ADR-0050). */
export type HomeLayout = 'shelves' | 'compact';

/** How far Radio reaches from the liked songs (ADR-0040), from Familiar to Adventurous. */
export type RadioExplore = 'familiar' | 'balanced' | 'adventurous';

/** The tags Jellyfesh writes into downloads (all on by default). */
export interface DownloadTags {
  title: boolean;
  artist: boolean;
  album: boolean;
  album_artist: boolean;
  track: boolean;
  disc: boolean;
  year: boolean;
  genre: boolean;
  cover: boolean;
  lyrics: boolean;
}

/** Settings › Downloads in Jellyfesh Web: the folder is kept apart, in IndexedDB. */
export interface WebDownloadSettings {
  /** File Names: `{album_artist}/{album}/{track} {title}` by default. */
  name_template: string;
  /** Add Missing Tags: originals stay byte for byte unless this is on. */
  add_missing_tags: boolean;
  tags: DownloadTags;
  save_lrc_files: boolean;
  save_cover_image: boolean;
  /** Ask Each Time (ADR-0041): Download opens the Download sheet first; on by default. */
  ask_each_time: boolean;
}

export interface MiniPlayerSettings {
  keep_on_top: boolean;
  open_when_window_closed: boolean;
  /** The lyrics bar's current line in the mini player; on by default. */
  show_lyrics_line: boolean;
  android_pip: boolean;
  layout: MiniPlayerLayout;
  /** The apps' own windows only: the web's is the browser's. */
  shape: 'rounded' | 'square' | 'capsule';
  size: MiniPlayerSize;
  /** The size the person dragged, read with `custom`. */
  width: number;
  height: number;
  /** The apps' own windows only (Jellyfesh Pro). */
  hide_at_edge: boolean;
}

export type MiniPlayerLayout = 'card' | 'cover' | 'bar';
export type MiniPlayerSize = 'small' | 'medium' | 'large' | 'custom';

/** The mini player's window, every length resolved (jf-window's MiniWindow, ADR-0049). Text sizes are
 *  before the look's text scale; what the web cannot do (the shape's corners, the screen's edge) it
 *  leaves out. */
export interface MiniWindow {
  layout: MiniPlayerLayout;
  shape: 'rounded' | 'square' | 'capsule';
  width: number;
  height: number;
  limits: { min_width: number; min_height: number; max_width: number; max_height: number; square: boolean };
  corner: number;
  /** From the window's edges to the cover; 0 in the Cover layout. */
  padding: number;
  /** From the end edge to the lines and the buttons. */
  end_padding: number;
  /** How far what lies over the cover keeps from its edges (Cover layout). */
  inset: number;
  cover: number;
  cover_corner: number;
  /** Between the cover and the lines. */
  gap: number;
  /** One: "Title · Artist"; two: the title over the artist, whose place the line being sung takes;
   *  three: the line being sung has its own. */
  lines: 'one' | 'two' | 'three';
  /** The line being sung has a place. */
  lyrics: boolean;
  /** Show Lyrics Line. */
  lyrics_line: boolean;
  title: number;
  second: number;
  lyric: number;
  /** Diameters: play, previous and next, and Close; `glyph` is the drawing in play. */
  play: number;
  skip: number;
  glyph: number;
  close: number;
  close_at: 'corner' | 'end' | 'top';
  progress: 'line' | 'ring';
  progress_width: number;
  /** From the window's sides to the line's ends. */
  progress_inset: number;
  hide_at_edge: boolean;
  corner_scale: number;
  text_scale: number;
}

// ---- downloads (jf_web::download, jf_plugin_model::filenames::template; ADR-0034) --------------

export type TemplateField = 'artist' | 'album_artist' | 'album' | 'title' | 'track' | 'disc' | 'year' | 'source';
export type TemplateSeparator = 'space' | 'dash' | 'dot';

/** One part of a File Names template, as the name picker shows it. */
export type TemplatePart =
  | { kind: 'field'; field: TemplateField }
  | { kind: 'folder' }
  | { kind: 'separator'; separator: TemplateSeparator }
  | { kind: 'text'; text: string };

/** What is wrong with a template: all but `no_title` are errors (the template is not saved). */
export type TemplateIssue =
  | { kind: 'empty' }
  | { kind: 'unknown_field'; name: string }
  | { kind: 'unclosed' }
  | { kind: 'empty_folder' }
  | { kind: 'ends_with_folder' }
  | { kind: 'no_title' };

/** One change the name picker makes. */
export type TemplateEdit =
  | { kind: 'add'; part: TemplatePart }
  | { kind: 'remove'; index: number }
  | { kind: 'move'; from: number; to: number };

/** File Names as the picker shows it (`download_template`). */
export interface DownloadTemplate {
  parts: TemplatePart[];
  issues: TemplateIssue[];
  valid: boolean;
  /** One song's path ("Album Artist/Album/01 Title.flac"); empty while there is no part. */
  preview: string;
}

/** Where Save Cover Image puts a song's cover. */
export type CoverPlace = 'album_folder' | 'beside_song';

/** What a song's tags say, for the media worker (its cover goes as bytes). */
export interface SongTags {
  title: string;
  artist: string | null;
  album: string | null;
  album_artist: string | null;
  track: number | null;
  disc: number | null;
  year: number | null;
  genre: string | null;
  lyrics: string | null;
}

/** How one song is saved (`download_plan`): its folders and name, the files beside it, the tags. */
export interface DownloadPlan {
  /** The folders under the chosen folder; none without one. */
  folders: string[];
  stem: string;
  extension: string;
  /** The first choice of name (`stem.extension`); a taken one gets " (2)". */
  file: string;
  /** Save .lrc Files: synced lyrics beside the song. */
  lrc: boolean;
  /** Save Cover Image: where the cover goes; null when it is off. */
  cover: CoverPlace | null;
  /** The tags to add (Add Missing Tags on and something checked); null keeps the file as it is. */
  tags: DownloadTags | null;
  /** The song's own values for its tags (without genre and lyrics). */
  song: SongTags;
  /** What to fetch for it. */
  needs: { lyrics: boolean; tag_cover: boolean; cover_file: boolean; genre: boolean };
}

// ---- lyrics and themes ------------------------------------------------------------------------

export interface Word {
  start_ms: number;
  end_ms: number;
  text: string;
  joins_next: boolean;
}

export interface Line {
  id: number;
  start_ms: number | null;
  end_ms: number | null;
  agent: string | null;
  text: string;
  words: Word[];
  background: Word[];
  direction: 'ltr' | 'rtl' | 'auto';
}

export interface AuxTrack {
  kind: 'translation' | 'romanization';
  language: string | null;
  /** By line id (`Line.id`, as a string key). */
  lines: Record<string, { text: string; words: Word[] }>;
}

/** What has times in lyrics: nothing, each line, or each word. */
export type LyricTiming = 'unsynced' | 'line' | 'word';

export interface LyricDoc {
  language: string | null;
  timing: LyricTiming;
  offset_ms: number;
  lines: Line[];
  tracks: AuxTrack[];
  source: { format: string; origin: string | null };
  metadata: Record<string, string>;
}

export interface Lyrics {
  doc: LyricDoc;
  timeline: LyricTimeline;
  synced: boolean;
}

/** A Misty theme: every colour by token name, as RGBA bytes. */
export interface Theme {
  hue: number;
  appearance: 'light' | 'dark';
  colors: Record<string, [number, number, number, number]>;
}

export interface Themes {
  hue: number;
  from_artwork: boolean;
  light: Theme;
  dark: Theme;
  /** The Fluid backdrop's four colours per appearance, the base first (ADR-0039). */
  fluid?: FluidPalette;
}

// ---- glass styles and the Fluid backdrop (ADR-0039) -------------------------------------------

/** A glass style (Settings › Appearance › Transparency; Jellyfesh Pro). */
export type GlassStyle = 'standard' | 'clear' | 'frosted' | 'smoked' | 'milky' | 'deep';

/** How the Fluid backdrop moves. */
export type FluidMotion = 'calm' | 'flowing' | 'lively';

/** How a glass style draws Misty's grades (jf_palette::GlassRecipe). */
export interface GlassRecipe {
  /** Each grade's tint alpha × this, before the Transparency setting. */
  alpha: number;
  /** Each grade's blur radius × this. */
  blur: number;
  /** The saturation behind the glass. */
  saturation: number;
  /** The theme colour that tints every grade (`glass-styles.smoke`), or each grade's own. */
  tint: string | null;
  /** Steps thicker or thinner, for platform materials (unused on the web). */
  thickness: number;
}

/** The Fluid backdrop's colours, RGBA bytes, the base first. */
export interface FluidPalette {
  light: [number, number, number, number][];
  dark: [number, number, number, number][];
}

/** One keyframe of a glow's path (shares of the window's longer side). */
export interface FluidKeyframe {
  dx: number;
  dy: number;
  scale: number;
}

/** One glow of the Fluid backdrop (jf_palette::FluidGlow, whose comment has the formula). */
export interface FluidGlow {
  color: number;
  x: number;
  y: number;
  radius: number;
  period_ms: number;
  travel_x: number;
  travel_y: number;
  pulse: number;
  phase_x: number;
  phase_y: number;
  path: FluidKeyframe[];
}

/** How the Fluid backdrop moves for a preset. */
export interface FluidSpec {
  motion: FluidMotion;
  glows: FluidGlow[];
}

// ---- the music library (jf_web::library) ----------------------------------------------------------

/** A song in the library as the page keeps it (IndexedDB) and hands it to the catalogue. */
export interface LibTrack {
  /** `<folder>/<path>`. */
  key: string;
  folder: number;
  /** Where the file is inside the folder, `/`-separated. */
  path: string;
  title: string | null;
  artist: string | null;
  artist_values: string[];
  explicit_artists: string[];
  album: string | null;
  album_artist: string | null;
  year: number | null;
  track_no: number | null;
  disc_no: number | null;
  duration_ms: number | null;
  replaygain: ReplayGainInfo | null;
  /** The cover's id in the artwork store. */
  artwork: string | null;
  /** The lyrics file beside it, by its path in the folder. */
  lyrics_path: string | null;
  size: number;
  modified_ms: number;
  added_ms: number;
  /** For Now Playing › Info (the catalogue ignores them). */
  codec: string | null;
  sample_rate: number | null;
  bitrate_kbps: number | null;
  /**
   * For AI Sorting: the GENRE tags (joined as the library keeps them) and the LANGUAGE tag.
   * Songs read before v0.0.10 lack them until a scan reads them again.
   */
  genre?: string | null;
  language?: string | null;
}

export interface LibTrackView {
  key: string;
  title: string;
  artist: string | null;
  artist_id: string | null;
  album: string | null;
  album_id: string | null;
  year: number | null;
  track_no: number | null;
  disc_no: number | null;
  duration_ms: number | null;
  artwork: string | null;
}

export interface LibAlbumView {
  id: string;
  title: string;
  artist: string | null;
  artist_id: string | null;
  year: number | null;
  track_count: number;
  duration_ms: number;
  artwork: string | null;
}

export interface LibArtistView {
  id: string;
  name: string;
  album_count: number;
  track_count: number;
  artwork: string | null;
}

export interface LibStats {
  tracks: number;
  albums: number;
  artists: number;
  duration_ms: number;
}

export type AlbumSort = 'title' | 'artist' | 'year' | 'added';
export type TrackSort = 'title' | 'artist' | 'album' | 'year' | 'duration' | 'path' | 'added';

// ---- hearts, playlists and plays (jf_web::collections) --------------------------------------

/** A song as hearts, playlists and plays keep it: a source's item with its plugin's id, or a
 *  library song under `library` with its key as id. */
export interface Saved {
  plugin: string;
  item: Item;
}

/** Why the core refused a change to hearts or playlists (the error's message). */
export type CollectionError = 'empty-name' | 'no-playlist' | 'no-entry' | 'not-a-song' | 'changed';

export interface PlaylistSummary {
  id: number;
  name: string;
  entry_count: number;
  duration_ms: number;
  created_at_ms: number;
  updated_at_ms: number;
  /** The first entry with artwork. */
  cover: Saved | null;
}

export interface PlaylistEntry {
  entry_id: number;
  position: number;
  plugin: string;
  item: Item;
}

export interface ItemStats {
  plugin: string;
  item: Item;
  favorite: boolean;
  favorited_at_ms: number | null;
  play_count: number;
  skip_count: number;
  last_played_ms: number | null;
}

/** A play that ended (Core.finish). */
export interface FinishedPlay {
  uid: number;
  counted: boolean;
  started_ms: number;
  /** What the entry is for hearts and plays; null for a dropped file. */
  saved: Saved | null;
}

// ---- AI Sorting (jf_web::ai_sorting) --------------------------------------------------------------

/** What songs are grouped by (Group By). */
export type GroupBy = 'Language' | 'Singer' | 'Style' | 'Mood';

/** What grouping by a facet needs first. */
export type AiSortingNeed = { type: 'Nothing' } | { type: 'Pro' } | { type: 'Unavailable'; reason: string };

/** What is grouped: a Jellyfesh playlist, or a source's playlist. */
export type SortCollection = { kind: 'playlist'; id: number } | { kind: 'source'; plugin: string; id: string; item_kind: ItemKind };

/** The AI Sorting plugin as the page hands it to jf-web: its build, its settings (defaults filled
 *  in; with the build, what its remembered verdicts are kept under), and its plan as asked. */
export interface Sorter {
  plugin: string;
  version: string;
  api_version: string;
  settings: Record<string, unknown>;
  plan: 'asking' | { failed: string } | { ready: SorterPlan };
}

/** What the page does next for the running grouping. */
export type SortingStep =
  | { type: 'Lyrics'; job: number; index: number; song: Saved }
  | { type: 'Classify'; job: number; facet: SortFacet; songs: SortSong[] }
  | { type: 'Idle' };

export type StyleWord =
  | 'pop'
  | 'rock'
  | 'metal'
  | 'hip-hop'
  | 'rnb'
  | 'electronic'
  | 'jazz'
  | 'blues'
  | 'classical'
  | 'folk'
  | 'country'
  | 'latin'
  | 'reggae'
  | 'soundtrack'
  | 'world'
  | 'easy-listening';

export type MoodWord = 'calm' | 'upbeat' | 'sad' | 'romantic' | 'unclear' | 'no-lyrics';

/** What a group is called: a word of the app's, a language by its tag, or a name as written. */
export type GroupWord =
  | { type: 'Cantonese' }
  | { type: 'Instrumental' }
  | { type: 'UnknownLanguage' }
  | { type: 'Language'; tag: string }
  | { type: 'UnknownSinger' }
  | { type: 'UnknownStyle' }
  | { type: 'Style'; style: StyleWord }
  | { type: 'Mood'; mood: MoodWord }
  | { type: 'Name'; name: string }
  /** Songs whose sources (`name`) keep them out of AI: never sorted. */
  | { type: 'NotSorted'; name: string };

/** A group as the sheet lists it. */
export interface GroupView {
  key: string;
  word: GroupWord;
  songs: number;
  /** The text model placed some of its songs ("Guessed"). */
  guessed: boolean;
}

/** Where the sheet "Sort “{playlist}”" is, for the facet chosen. */
export type SheetStep =
  | { type: 'Choose' }
  | { type: 'Pro' }
  | { type: 'Unavailable'; reason: string }
  | { type: 'Starting' }
  | { type: 'Running'; percent: number }
  | { type: 'Failed'; message: string }
  | { type: 'Cancelled' }
  | { type: 'Done'; groups: GroupView[]; can_sort_playlist: boolean; can_make_playlists: boolean };

// ---- search by source (jf_web::search) ------------------------------------------------------------

export interface SearchPlan {
  kinds: ItemKind[];
  limit: number;
  library_limit: number;
}

export interface SectionRow {
  item: Item;
  also_in: string[];
}

export type SearchStatus = 'searching' | 'done' | 'failed';

/** A merging source's section on the All tab (From Your Sources). */
export interface SearchSection {
  source: string;
  name: string;
  status: SearchStatus;
  error: string | null;
  rows: SectionRow[];
}

export interface SearchTabLink {
  source: string;
  name: string;
  merged: boolean;
}

export interface SearchView {
  library: SectionRow[];
  sections: SearchSection[];
  tabs: SearchTabLink[];
  done: boolean;
  empty: boolean;
}

/** One kind of one source's results (the core's `SearchGroup`). */
export interface SearchGroup {
  kind: ItemKind;
  items: Item[];
  /** Show More goes on from here; null when there is no more. */
  next: string | null;
  total: number | null;
}

export interface SearchTab {
  source: string;
  name: string;
  merged: boolean;
  groups: SearchGroup[];
}
