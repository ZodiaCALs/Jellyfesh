//! `manifest.toml`: the strict schema of ADR-0004.
//!
//! ```toml
//! id = "org.jellyfesh.subsonic"      # reverse-DNS, lowercase, unique
//! name = "Subsonic"
//! version = "1.0.0"                  # semver of the plugin
//! api_version = "1.0"                # WIT package major.minor it targets
//! author = "Jellyfesh"
//! description = "Navidrome and other Subsonic servers"   # optional
//! official = true                    # display claim only; trust comes from the signature
//! capabilities = ["auth", "search", "browse", "resolve_stream", "lyrics", "artwork"]
//! playback_mode = "stream"           # stream | vendor | remote
//! auth = ["password-exchange", "api-key"]   # qr | oauth | cookie-import | password-exchange | api-key
//!
//! [network]
//! allow = ["${settings.server_url}", "api.example.com", "*.cdn.example.com", "example.org:8443"]
//! max_rps = 10                       # 1–20, default 5; larger values are capped at 20
//!
//! [settings]
//! schema = "settings.schema.json"    # a file in the package, see `schema`
//!
//! [content_policy]                   # optional; permissive defaults
//! unified_search = true
//! mixed_queue = true
//! library_storage = "full"           # none | metadata | full
//! metadata_ttl = "24h"               # <n>s | <n>m | <n>h | <n>d
//! lyrics_sync = true
//! attribution = "example"
//! ai_processing = true               # API 1.5: false keeps the songs out of AI features
//!
//! [cookie_import]                    # required with auth = ["cookie-import"]
//! url = "https://music.example.com/" # or "${settings.<key>}"; must be allowlisted
//! names = ["session", "csrf"]        # cookies the host accepts from the pasted header
//!
//! [links]                            # API 1.1: open an item in its service
//! track = "https://music.example.com/song/{id}"    # also album, artist, playlist
//!
//! [oauth]                            # API 1.1, with auth = ["oauth"]
//! redirect_port = 29817              # 1024–65535: the browser comes back to
//!                                    # http://127.0.0.1:29817/callback
//!
//! [qr]                               # API 1.5, with auth = ["qr"]
//! code_link = true                   # the code-link export gives the page where
//!                                    # a show-code code goes: a QR code beside it
//!
//! permissions = ["audio", "speech"]  # API 1.2: host imports the plugin uses
//! ```
//!
//! API 1.3 adds the capabilities `library` (the person's likes and
//! playlists, ADR-0024) and `download` (files from the person's own server,
//! ADR-0025; in official packages only with `library_storage = "full"`,
//! which [`crate::package::read`] checks once the signature is known:
//! a community plugin may offer downloads behind the core's warning,
//! ADR-0029 §3), and
//! `content_policy.qualities`, the streaming levels `resolve-stream` honours
//! (`["lossless", "high", "normal", "low"]`, any of them; ADR-0026).
//!
//! API 1.4 adds the levels `"hi-res"` and `"master"` to
//! `content_policy.qualities` (ADR-0029 §2); a plugin that lists either
//! exports `streaming`, which the host asks for every level.
//!
//! API 1.5 adds `[qr] code_link` (ADR-0036): while a `qr` login shows a code
//! to type elsewhere (`show-code`), the host asks the `code-link` export for
//! the page where that code goes, with the code filled in, and draws it as a
//! QR code beside the code. It also adds the capability `similar` (songs like
//! a song, for Radio) and `content_policy.ai_processing` (`false`: the
//! source's songs are kept out of AI Sorting and AI Lyrics; ADR-0035).
//!
//! API 1.2 adds the capabilities `make_lyrics` and `appearance` (Jellyfesh
//! Pro, ADR-0019, ADR-0020), `discover`, `details` and `comments`, and the
//! top-level `permissions` (`audio`, `speech`): an import the manifest does
//! not declare answers `not-declared`. (`permissions` is a top-level key, so
//! it goes before the first table.)
//!
//! API 1.1 also adds the `remote` capability, which goes with
//! `playback_mode = "remote"` (ADR-0018). Without `redirect_port` an oauth
//! login listens on a random port; services where each person registers
//! their own app need the exact redirect URI in advance, so such a plugin
//! names a fixed one (and shows it to the person).
//!
//! Unknown keys anywhere are an error, so a typo never silently weakens a
//! policy. `network.allow` entries are a settings reference (the origin the
//! person entered, any scheme and address) or a fixed host name with an
//! optional port and an optional leading `*.` (https only, public addresses
//! only); IP literals, schemes and paths are not accepted there.

use serde::{Deserialize, Serialize};

use crate::error::HostError;
use crate::links::Links;
use crate::types::{AuthKind, Capability, ContentPolicy, LibraryStorage, Permission, PlaybackMode, Quality};
use crate::{API_MAJOR, API_MINOR};

/// Most entries allowed in `network.allow`.
const MAX_ALLOW_RULES: usize = 32;
/// The cap on `network.max_rps` (ADR-0004).
pub const MAX_RPS_CAP: u32 = 20;
/// `network.max_rps` when the manifest has none.
const DEFAULT_MAX_RPS: u32 = 5;

/// A validated manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// Reverse-DNS id: lowercase labels of `a-z 0-9 -`, at least two, ≤ 64 bytes.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Plugin version.
    pub version: semver::Version,
    /// Targeted WIT version.
    pub api_version: ApiVersion,
    /// Author.
    pub author: String,
    /// Optional one-line description.
    pub description: Option<String>,
    /// The manifest's own claim to be official: display metadata only.
    pub official_claim: bool,
    /// Declared capabilities, without duplicates.
    pub capabilities: Vec<Capability>,
    /// Playback mode.
    pub playback_mode: PlaybackMode,
    /// Login kinds, without duplicates.
    pub auth: Vec<AuthKind>,
    /// Network allowlist rules.
    pub allow: Vec<AllowRule>,
    /// Request rate limit, 1–20 per second.
    pub max_rps: u32,
    /// File name of the settings schema in the package.
    pub settings_schema: Option<String>,
    /// Content policy.
    pub content_policy: ContentPolicy,
    /// Cookie import rules, present when `auth` lists `cookie-import`.
    pub cookie_import: Option<CookieImport>,
    /// Link templates (API 1.1).
    pub links: Links,
    /// `[oauth] redirect_port` (API 1.1): the loopback port an oauth login
    /// listens on, so the redirect URI is `http://127.0.0.1:<port>/callback`;
    /// `None` picks a random free port.
    pub oauth_redirect_port: Option<u16>,
    /// Host imports the plugin may use (API 1.2), without duplicates.
    pub permissions: Vec<Permission>,
    /// `[qr] code_link` (API 1.5, ADR-0036): the plugin exports `code-link`,
    /// which the host asks for the page where a code shown with `show-code`
    /// goes, drawn as a QR code beside the code.
    pub qr_code_link: bool,
}

/// The lowest `[oauth] redirect_port`: no privileged ports.
pub const MIN_REDIRECT_PORT: u16 = 1024;

/// `api_version`: the WIT package `major.minor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiVersion {
    /// Must equal the host's major version.
    pub major: u64,
    /// Must not be newer than the host's minor version.
    pub minor: u64,
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// One `network.allow` entry. Serialisable, so a host can hand the rules to
/// a sandbox that runs elsewhere (Jellyfesh Web's plugin workers).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AllowRule {
    /// `${settings.<key>}`: the origin of the URL the person entered.
    Setting(String),
    /// A fixed host (https only).
    Host {
        /// The host name, lowercase.
        host: String,
        /// Whether `*.` preceded it: any subdomain of `host`, not `host` itself.
        wildcard: bool,
        /// Port, 443 unless given.
        port: u16,
    },
}

/// `[cookie_import]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieImport {
    /// Where the cookies belong: a settings reference or an https URL.
    pub url: CookieUrl,
    /// The cookie names the host accepts.
    pub names: Vec<String>,
}

/// The URL a cookie import is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookieUrl {
    /// `${settings.<key>}`.
    Setting(String),
    /// A fixed https URL.
    Fixed(url::Url),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    id: String,
    name: String,
    version: String,
    api_version: String,
    author: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    official: bool,
    capabilities: Vec<RawCapability>,
    playback_mode: RawPlaybackMode,
    #[serde(default)]
    auth: Vec<RawAuthKind>,
    #[serde(default)]
    network: Option<RawNetwork>,
    #[serde(default)]
    settings: Option<RawSettings>,
    #[serde(default)]
    content_policy: Option<RawContentPolicy>,
    #[serde(default)]
    cookie_import: Option<RawCookieImport>,
    #[serde(default)]
    links: Option<RawLinks>,
    #[serde(default)]
    oauth: Option<RawOauth>,
    #[serde(default)]
    qr: Option<RawQr>,
    #[serde(default)]
    permissions: Vec<RawPermission>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum RawPermission {
    Audio,
    Speech,
    Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOauth {
    #[serde(default)]
    redirect_port: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawQr {
    #[serde(default)]
    code_link: Option<bool>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum RawCapability {
    Auth,
    Search,
    Browse,
    ResolveStream,
    Lyrics,
    Artwork,
    Recommendations,
    Remote,
    MakeLyrics,
    Appearance,
    Discover,
    Details,
    Comments,
    Library,
    Download,
    SortSongs,
    Similar,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum RawQuality {
    Master,
    #[serde(rename = "hi-res")]
    HiRes,
    Lossless,
    High,
    Normal,
    Low,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLinks {
    #[serde(default)]
    track: Option<String>,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    playlist: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawPlaybackMode {
    Stream,
    Vendor,
    Remote,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum RawAuthKind {
    Qr,
    Oauth,
    CookieImport,
    PasswordExchange,
    ApiKey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNetwork {
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default)]
    max_rps: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSettings {
    schema: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawContentPolicy {
    #[serde(default)]
    unified_search: Option<bool>,
    #[serde(default)]
    mixed_queue: Option<bool>,
    #[serde(default)]
    library_storage: Option<RawLibraryStorage>,
    #[serde(default)]
    metadata_ttl: Option<String>,
    #[serde(default)]
    lyrics_sync: Option<bool>,
    #[serde(default)]
    attribution: Option<String>,
    #[serde(default)]
    qualities: Option<Vec<RawQuality>>,
    #[serde(default)]
    ai_processing: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawLibraryStorage {
    None,
    Metadata,
    Full,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCookieImport {
    url: String,
    names: Vec<String>,
}

fn bad(message: impl Into<String>) -> HostError {
    HostError::Manifest(message.into())
}

/// Parses and validates `manifest.toml`. The API version is checked
/// separately ([`Manifest::check_api_version`]) so a mismatch gets its own error.
pub fn parse(text: &str) -> Result<Manifest, HostError> {
    let raw: RawManifest = toml::from_str(text).map_err(|e| bad(e.to_string()))?;

    if !valid_id(&raw.id) {
        return Err(bad(format!(
            "id {:?} must be reverse-DNS: lowercase labels of a-z, 0-9 and '-', at least two, at most 64 bytes",
            raw.id
        )));
    }
    let name = display_text("name", &raw.name, 64)?;
    let author = display_text("author", &raw.author, 128)?;
    let description = match raw.description {
        Some(d) => Some(display_text("description", &d, 300)?),
        None => None,
    };
    let version = semver::Version::parse(&raw.version)
        .map_err(|e| bad(format!("version {:?} is not semver: {e}", raw.version)))?;
    let api_version = parse_api_version(&raw.api_version)?;

    let mut capabilities = Vec::new();
    for raw_cap in &raw.capabilities {
        let cap = match raw_cap {
            RawCapability::Auth => Capability::Auth,
            RawCapability::Search => Capability::Search,
            RawCapability::Browse => Capability::Browse,
            RawCapability::ResolveStream => Capability::ResolveStream,
            RawCapability::Lyrics => Capability::Lyrics,
            RawCapability::Artwork => Capability::Artwork,
            RawCapability::Recommendations => Capability::Recommendations,
            RawCapability::Remote => Capability::Remote,
            RawCapability::MakeLyrics => Capability::MakeLyrics,
            RawCapability::Appearance => Capability::Appearance,
            RawCapability::Discover => Capability::Discover,
            RawCapability::Details => Capability::Details,
            RawCapability::Comments => Capability::Comments,
            RawCapability::Library => Capability::Library,
            RawCapability::Download => Capability::Download,
            RawCapability::SortSongs => Capability::SortSongs,
            RawCapability::Similar => Capability::Similar,
        };
        if capabilities.contains(&cap) {
            return Err(bad(format!("capability {cap} is listed twice")));
        }
        capabilities.push(cap);
    }
    if capabilities.is_empty() {
        return Err(bad("capabilities must not be empty"));
    }

    let playback_mode = match raw.playback_mode {
        RawPlaybackMode::Stream => PlaybackMode::Stream,
        RawPlaybackMode::Vendor => PlaybackMode::Vendor,
        RawPlaybackMode::Remote => PlaybackMode::Remote,
    };
    let needs_1_1 = |what: &str| -> Result<(), HostError> {
        if api_version.major == 1 && api_version.minor < 1 {
            return Err(bad(format!("{what} needs api_version 1.1")));
        }
        Ok(())
    };
    let needs_1_2 = |what: &str| -> Result<(), HostError> {
        if api_version.major == 1 && api_version.minor < 2 {
            return Err(bad(format!("{what} needs api_version 1.2")));
        }
        Ok(())
    };
    let needs_1_3 = |what: &str| -> Result<(), HostError> {
        if api_version.major == 1 && api_version.minor < 3 {
            return Err(bad(format!("{what} needs api_version 1.3")));
        }
        Ok(())
    };
    let needs_1_4 = |what: &str| -> Result<(), HostError> {
        if api_version.major == 1 && api_version.minor < 4 {
            return Err(bad(format!("{what} needs api_version 1.4")));
        }
        Ok(())
    };
    let needs_1_5 = |what: &str| -> Result<(), HostError> {
        if api_version.major == 1 && api_version.minor < 5 {
            return Err(bad(format!("{what} needs api_version 1.5")));
        }
        Ok(())
    };
    for capability in &capabilities {
        if matches!(
            capability,
            Capability::MakeLyrics
                | Capability::Appearance
                | Capability::Discover
                | Capability::Details
                | Capability::Comments
        ) {
            needs_1_2(&format!("capability {capability}"))?;
        }
        if matches!(capability, Capability::Library | Capability::Download) {
            needs_1_3(&format!("capability {capability}"))?;
        }
        if *capability == Capability::SortSongs {
            needs_1_4(&format!("capability {capability}"))?;
        }
        if *capability == Capability::Similar {
            needs_1_5(&format!("capability {capability}"))?;
        }
    }
    let mut permissions = Vec::new();
    for raw_permission in &raw.permissions {
        let permission = match raw_permission {
            RawPermission::Audio => Permission::Audio,
            RawPermission::Speech => Permission::Speech,
            RawPermission::Text => Permission::Text,
        };
        needs_1_2(&format!("permission {permission}"))?;
        if permission == Permission::Text {
            needs_1_4(&format!("permission {permission}"))?;
        }
        if permissions.contains(&permission) {
            return Err(bad(format!("permission {permission} is listed twice")));
        }
        permissions.push(permission);
    }
    let remote = capabilities.contains(&Capability::Remote);
    if remote {
        needs_1_1("capability remote")?;
        if playback_mode != PlaybackMode::Remote {
            return Err(bad("capability remote needs playback_mode = \"remote\""));
        }
        if capabilities.contains(&Capability::ResolveStream) {
            return Err(bad("capability remote does not go with resolve_stream"));
        }
    } else if playback_mode == PlaybackMode::Remote {
        return Err(bad("playback_mode = \"remote\" needs capability remote"));
    }

    let mut auth = Vec::new();
    for raw_kind in &raw.auth {
        let kind = match raw_kind {
            RawAuthKind::Qr => AuthKind::Qr,
            RawAuthKind::Oauth => AuthKind::Oauth,
            RawAuthKind::CookieImport => AuthKind::CookieImport,
            RawAuthKind::PasswordExchange => AuthKind::PasswordExchange,
            RawAuthKind::ApiKey => AuthKind::ApiKey,
        };
        if auth.contains(&kind) {
            return Err(bad(format!("auth kind {kind} is listed twice")));
        }
        auth.push(kind);
    }
    let has_auth_capability = capabilities.contains(&Capability::Auth);
    if has_auth_capability && auth.is_empty() {
        return Err(bad("capability auth needs at least one kind in `auth`"));
    }
    if !has_auth_capability && !auth.is_empty() {
        return Err(bad("`auth` kinds need the auth capability"));
    }

    let (allow, max_rps) = match raw.network {
        Some(network) => {
            if network.allow.len() > MAX_ALLOW_RULES {
                return Err(bad(format!(
                    "network.allow has more than {MAX_ALLOW_RULES} entries"
                )));
            }
            let allow = network
                .allow
                .iter()
                .map(|entry| parse_allow_rule(entry))
                .collect::<Result<Vec<_>, _>>()?;
            let max_rps = match network.max_rps {
                Some(0) => return Err(bad("network.max_rps must be at least 1")),
                Some(n) => n.min(MAX_RPS_CAP),
                None => DEFAULT_MAX_RPS,
            };
            (allow, max_rps)
        }
        None => (Vec::new(), DEFAULT_MAX_RPS),
    };

    let settings_schema = match raw.settings {
        Some(settings) => {
            let file = settings.schema;
            if !valid_schema_file_name(&file) {
                return Err(bad(format!(
                    "settings.schema {file:?} must be a plain file name ending in .json (no folders)"
                )));
            }
            Some(file)
        }
        None => None,
    };

    let content_policy = match raw.content_policy {
        Some(raw) => {
            let defaults = ContentPolicy::default();
            ContentPolicy {
                unified_search: raw.unified_search.unwrap_or(defaults.unified_search),
                mixed_queue: raw.mixed_queue.unwrap_or(defaults.mixed_queue),
                library_storage: match raw.library_storage {
                    Some(RawLibraryStorage::None) => LibraryStorage::None,
                    Some(RawLibraryStorage::Metadata) => LibraryStorage::Metadata,
                    Some(RawLibraryStorage::Full) | None => LibraryStorage::Full,
                },
                metadata_ttl_secs: match raw.metadata_ttl {
                    Some(ttl) => Some(parse_ttl(&ttl)?),
                    None => None,
                },
                lyrics_sync: raw.lyrics_sync.unwrap_or(defaults.lyrics_sync),
                attribution: match raw.attribution {
                    Some(a) => Some(display_text("content_policy.attribution", &a, 64)?),
                    None => None,
                },
                qualities: match raw.qualities {
                    Some(levels) => {
                        needs_1_3("content_policy.qualities")?;
                        if levels
                            .iter()
                            .any(|l| matches!(l, RawQuality::HiRes | RawQuality::Master))
                        {
                            needs_1_4("the levels hi-res and master")?;
                        }
                        qualities(&levels)?
                    }
                    None => Vec::new(),
                },
                ai_processing: match raw.ai_processing {
                    Some(allowed) => {
                        needs_1_5("content_policy.ai_processing")?;
                        allowed
                    }
                    None => defaults.ai_processing,
                },
            }
        }
        None => ContentPolicy::default(),
    };
    let cookie_import = match raw.cookie_import {
        Some(raw) => {
            if !auth.contains(&AuthKind::CookieImport) {
                return Err(bad("[cookie_import] needs auth kind cookie-import"));
            }
            let url = match setting_reference(&raw.url) {
                Some(key) => {
                    let key = key?;
                    if !allow.contains(&AllowRule::Setting(key.clone())) {
                        return Err(bad(format!(
                            "cookie_import.url ${{settings.{key}}} must also be in network.allow"
                        )));
                    }
                    CookieUrl::Setting(key)
                }
                None => {
                    let url = url::Url::parse(&raw.url)
                        .map_err(|e| bad(format!("cookie_import.url {:?}: {e}", raw.url)))?;
                    if url.scheme() != "https" || url.host_str().is_none() {
                        return Err(bad(
                            "cookie_import.url must be an https URL or a settings reference",
                        ));
                    }
                    let host = url.host_str().unwrap_or_default();
                    let port = url.port_or_known_default().unwrap_or(443);
                    if !allow.iter().any(|rule| rule.matches_fixed(host, port)) {
                        return Err(bad("cookie_import.url must be covered by network.allow"));
                    }
                    CookieUrl::Fixed(url)
                }
            };
            if raw.names.is_empty() || raw.names.len() > 32 {
                return Err(bad("cookie_import.names must list 1–32 cookie names"));
            }
            for name in &raw.names {
                if !valid_cookie_name(name) {
                    return Err(bad(format!("cookie_import.names: {name:?} is not a cookie name")));
                }
            }
            Some(CookieImport {
                url,
                names: raw.names,
            })
        }
        None => {
            if auth.contains(&AuthKind::CookieImport) {
                return Err(bad("auth kind cookie-import needs a [cookie_import] table"));
            }
            None
        }
    };

    let links = match raw.links {
        Some(raw_links) => {
            needs_1_1("[links]")?;
            let check = |key: &str, value: Option<String>| -> Result<Option<String>, HostError> {
                value.map(|t| crate::links::check_template(key, &t)).transpose()
            };
            let links = Links {
                track: check("track", raw_links.track)?,
                album: check("album", raw_links.album)?,
                artist: check("artist", raw_links.artist)?,
                playlist: check("playlist", raw_links.playlist)?,
            };
            if links.is_empty() {
                return Err(bad("[links] must hold at least one template"));
            }
            links
        }
        None => Links::default(),
    };

    let oauth_redirect_port = match raw.oauth {
        Some(raw_oauth) => {
            needs_1_1("[oauth]")?;
            if !auth.contains(&AuthKind::Oauth) {
                return Err(bad("[oauth] needs auth kind oauth"));
            }
            match raw_oauth.redirect_port {
                Some(port) => match u16::try_from(port) {
                    Ok(port) if port >= MIN_REDIRECT_PORT => Some(port),
                    _ => {
                        return Err(bad(format!(
                            "oauth.redirect_port {port} must be {MIN_REDIRECT_PORT}–65535"
                        )));
                    }
                },
                None => return Err(bad("[oauth] needs redirect_port")),
            }
        }
        None => None,
    };

    let qr_code_link = match raw.qr {
        Some(raw_qr) => {
            needs_1_5("[qr]")?;
            if !auth.contains(&AuthKind::Qr) {
                return Err(bad("[qr] needs auth kind qr"));
            }
            raw_qr.code_link.ok_or_else(|| bad("[qr] needs code_link"))?
        }
        None => false,
    };

    Ok(Manifest {
        id: raw.id,
        name,
        version,
        api_version,
        author,
        description,
        official_claim: raw.official,
        capabilities,
        playback_mode,
        auth,
        allow,
        max_rps,
        settings_schema,
        content_policy,
        cookie_import,
        links,
        oauth_redirect_port,
        permissions,
        qr_code_link,
    })
}

impl Manifest {
    /// Whether `content_policy.qualities` lists a level above lossless
    /// (`hi-res`, `master`): such a plugin exports `streaming`, which the
    /// host asks for every level (API 1.4, ADR-0029 §2).
    pub fn streams_beyond_lossless(&self) -> bool {
        self.content_policy
            .qualities
            .iter()
            .any(|q| q.is_beyond_lossless())
    }

    /// Checks `api_version` against the host: same major, minor not newer.
    pub fn check_api_version(&self) -> Result<(), HostError> {
        let v = self.api_version;
        if v.major == API_MAJOR && v.minor <= API_MINOR {
            Ok(())
        } else {
            Err(HostError::ApiVersion {
                found: v.to_string(),
                supported: format!("{API_MAJOR}.{API_MINOR}"),
            })
        }
    }

    /// Settings keys the allowlist (and cookie import) refer to.
    pub fn referenced_settings(&self) -> Vec<&str> {
        let mut keys: Vec<&str> = self
            .allow
            .iter()
            .filter_map(|rule| match rule {
                AllowRule::Setting(key) => Some(key.as_str()),
                AllowRule::Host { .. } => None,
            })
            .collect();
        if let Some(CookieImport {
            url: CookieUrl::Setting(key),
            ..
        }) = &self.cookie_import
        {
            keys.push(key);
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

impl AllowRule {
    /// Whether this fixed-host rule covers `host:port`.
    pub fn matches_fixed(&self, host: &str, port: u16) -> bool {
        match self {
            AllowRule::Setting(_) => false,
            AllowRule::Host {
                host: pattern,
                wildcard,
                port: rule_port,
            } => {
                if port != *rule_port {
                    return false;
                }
                let host = host.trim_end_matches('.').to_ascii_lowercase();
                if *wildcard {
                    host.len() > pattern.len() + 1
                        && host.ends_with(pattern.as_str())
                        && host.as_bytes()[host.len() - pattern.len() - 1] == b'.'
                } else {
                    host == *pattern
                }
            }
        }
    }
}

/// `content_policy.qualities`, best first, each once.
fn qualities(levels: &[RawQuality]) -> Result<Vec<Quality>, HostError> {
    let mut found = Vec::new();
    for level in levels {
        if found.contains(level) {
            return Err(bad("content_policy.qualities lists a level twice"));
        }
        found.push(*level);
    }
    Ok([
        (RawQuality::Master, Quality::Master),
        (RawQuality::HiRes, Quality::HiRes),
        (RawQuality::Lossless, Quality::Lossless),
        (RawQuality::High, Quality::High),
        (RawQuality::Normal, Quality::Normal),
        (RawQuality::Low, Quality::Low),
    ]
    .into_iter()
    .filter(|(raw, _)| found.contains(raw))
    .map(|(_, quality)| quality)
    .collect())
}

fn parse_api_version(text: &str) -> Result<ApiVersion, HostError> {
    let error = || bad(format!("api_version {text:?} must be MAJOR.MINOR, like \"1.0\""));
    let (major, minor) = text.split_once('.').ok_or_else(error)?;
    let number = |s: &str| {
        if s.is_empty() || s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
            Err(error())
        } else {
            s.parse::<u64>().map_err(|_| error())
        }
    };
    Ok(ApiVersion {
        major: number(major)?,
        minor: number(minor)?,
    })
}

fn parse_ttl(text: &str) -> Result<u64, HostError> {
    let error = || {
        bad(format!(
            "content_policy.metadata_ttl {text:?} must look like 30s, 15m, 24h or 7d"
        ))
    };
    let (number, unit) = text.split_at(text.len().saturating_sub(1));
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) || number.len() > 9 {
        return Err(error());
    }
    let n: u64 = number.parse().map_err(|_| error())?;
    let factor = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(error()),
    };
    Ok(n * factor)
}

/// `${settings.<key>}` → `Some(Ok(key))`; anything else → `None`.
fn setting_reference(text: &str) -> Option<Result<String, HostError>> {
    let inner = text.strip_prefix("${settings.")?.strip_suffix('}')?;
    Some(if valid_setting_key(inner) {
        Ok(inner.to_string())
    } else {
        Err(bad(format!(
            "{text:?}: settings keys are lowercase letters, digits and '_'"
        )))
    })
}

fn parse_allow_rule(entry: &str) -> Result<AllowRule, HostError> {
    if let Some(key) = setting_reference(entry) {
        return Ok(AllowRule::Setting(key?));
    }
    let error = |why: &str| bad(format!("network.allow entry {entry:?}: {why}"));
    if entry.contains("://") || entry.contains('/') || entry.contains('@') {
        return Err(error("give a host name (and port), not a URL"));
    }
    let (wildcard, rest) = match entry.strip_prefix("*.") {
        Some(rest) => (true, rest),
        None => (false, entry),
    };
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) => {
            let port: u16 = port
                .parse()
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| error("bad port"))?;
            (host, port)
        }
        None => (rest, 443),
    };
    if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') {
        return Err(error("IP addresses are not allowed; use a host name"));
    }
    if !valid_host_name(host) {
        return Err(error("not a valid lowercase host name"));
    }
    let labels = host.split('.').count();
    if labels < 2 {
        return Err(error("a host name needs at least two labels"));
    }
    if wildcard && labels < 2 {
        return Err(error("a wildcard needs a domain of at least two labels"));
    }
    Ok(AllowRule::Host {
        host: host.to_string(),
        wildcard,
        port,
    })
}

fn valid_host_name(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Reverse-DNS plugin id. Also safe as a path component and a keystore key
/// segment.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 64 && id.split('.').count() >= 2 && valid_host_name(id)
}

pub fn valid_setting_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.as_bytes()[0].is_ascii_lowercase()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn valid_schema_file_name(name: &str) -> bool {
    name.len() <= 64
        && name.ends_with(".json")
        && name.len() > ".json".len()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
        && !name.starts_with('.')
        && !matches!(name, "manifest.toml" | "plugin.wasm" | "icon.png" | "SIGNATURE")
}

/// RFC 6265 cookie name: an HTTP token.
pub fn valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

fn display_text(field: &str, text: &str, max: usize) -> Result<String, HostError> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > max || trimmed.chars().any(char::is_control) {
        return Err(bad(format!(
            "{field} must be 1–{max} bytes of text without control characters"
        )));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"
id = "org.example.music"
name = "Example"
version = "1.2.3"
api_version = "1.0"
author = "Example Ltd"
capabilities = ["search"]
playback_mode = "stream"
"#;

    #[test]
    fn parses_the_adr_example() {
        let text = r#"
id = "org.jellyfesh.subsonic"
name = "Subsonic"
version = "1.0.0"
api_version = "1.0"
author = "Jellyfesh"
official = true
capabilities = ["auth", "search", "browse", "resolve_stream", "lyrics", "artwork"]
playback_mode = "stream"
auth = ["password-exchange", "api-key"]

[network]
allow = ["${settings.server_url}", "api.example.com", "*.cdn.example.com", "example.org:8443"]
max_rps = 10

[settings]
schema = "settings.schema.json"

[content_policy]
unified_search = false
library_storage = "none"
metadata_ttl = "24h"
attribution = "spotify"
"#;
        let m = parse(text).unwrap();
        assert_eq!(m.id, "org.jellyfesh.subsonic");
        assert_eq!(m.version, semver::Version::new(1, 0, 0));
        assert_eq!(m.api_version, ApiVersion { major: 1, minor: 0 });
        assert!(m.official_claim);
        assert_eq!(m.capabilities.len(), 6);
        assert_eq!(m.auth, vec![AuthKind::PasswordExchange, AuthKind::ApiKey]);
        assert_eq!(m.max_rps, 10);
        assert_eq!(
            m.allow,
            vec![
                AllowRule::Setting("server_url".into()),
                AllowRule::Host {
                    host: "api.example.com".into(),
                    wildcard: false,
                    port: 443
                },
                AllowRule::Host {
                    host: "cdn.example.com".into(),
                    wildcard: true,
                    port: 443
                },
                AllowRule::Host {
                    host: "example.org".into(),
                    wildcard: false,
                    port: 8443
                },
            ]
        );
        assert_eq!(m.settings_schema.as_deref(), Some("settings.schema.json"));
        assert!(!m.content_policy.unified_search);
        assert!(m.content_policy.mixed_queue);
        assert_eq!(m.content_policy.library_storage, LibraryStorage::None);
        assert_eq!(m.content_policy.metadata_ttl_secs, Some(86_400));
        assert_eq!(m.referenced_settings(), vec!["server_url"]);
        m.check_api_version().unwrap();
    }

    #[test]
    fn unknown_keys_are_errors() {
        for extra in [
            "colour = \"red\"\n",
            "[network]\nallow = []\nallow_all = true\n",
            "[content_policy]\nmixed = false\n",
            "[settings]\nschema = \"s.json\"\nui = \"x\"\n",
        ] {
            let text = format!("{MINIMAL}{extra}");
            let err = parse(&text).unwrap_err().to_string();
            assert!(err.contains("unknown field"), "{extra}: {err}");
        }
    }

    #[test]
    fn rejects_bad_values() {
        let cases = [
            ("id = \"org.example.music\"", "id = \"Music\""),
            ("id = \"org.example.music\"", "id = \"org/../x\""),
            ("id = \"org.example.music\"", "id = \"single\""),
            ("version = \"1.2.3\"", "version = \"1.2\""),
            ("api_version = \"1.0\"", "api_version = \"1\""),
            ("capabilities = [\"search\"]", "capabilities = []"),
            (
                "capabilities = [\"search\"]",
                "capabilities = [\"search\", \"search\"]",
            ),
            ("capabilities = [\"search\"]", "capabilities = [\"telepathy\"]"),
            ("capabilities = [\"search\"]", "capabilities = [\"auth\"]"),
            ("playback_mode = \"stream\"", "playback_mode = \"magic\""),
            ("name = \"Example\"", "name = \"\""),
        ];
        for (from, to) in cases {
            let text = MINIMAL.replace(from, to);
            assert!(parse(&text).is_err(), "accepted {to}");
        }
    }

    #[test]
    fn auth_kinds_need_the_capability_and_cookie_rules() {
        let with_auth = MINIMAL.replace("[\"search\"]", "[\"search\", \"auth\"]");
        assert!(parse(&format!("{with_auth}auth = [\"qr\"]\n")).is_ok());
        assert!(parse(&format!("{MINIMAL}auth = [\"qr\"]\n")).is_err());
        assert!(parse(&format!("{with_auth}auth = [\"cookie-import\"]\n")).is_err());
        let ok = format!(
            "{with_auth}auth = [\"cookie-import\"]\n[network]\nallow = [\"music.example.com\"]\n\
             [cookie_import]\nurl = \"https://music.example.com/\"\nnames = [\"session\"]\n"
        );
        let m = parse(&ok).unwrap();
        assert_eq!(m.cookie_import.unwrap().names, vec!["session".to_string()]);
        let not_allowed = ok.replace(
            "allow = [\"music.example.com\"]",
            "allow = [\"other.example.com\"]",
        );
        assert!(parse(&not_allowed).is_err());
        let bad_name = ok.replace("[\"session\"]", "[\"sess ion\"]");
        assert!(parse(&bad_name).is_err());
    }

    #[test]
    fn allow_rules_are_host_names_only() {
        for entry in [
            "https://api.example.com",
            "api.example.com/path",
            "127.0.0.1",
            "[::1]",
            "localhost",
            "*.com",
            "API.example.com",
            "api.example.com:0",
            "${settings.Server}",
            "${settings.}",
        ] {
            let text = format!("{MINIMAL}[network]\nallow = [{entry:?}]\n");
            assert!(parse(&text).is_err(), "accepted {entry}");
        }
    }

    #[test]
    fn max_rps_is_capped_and_defaulted() {
        let m = parse(&format!("{MINIMAL}[network]\nmax_rps = 100\n")).unwrap();
        assert_eq!(m.max_rps, MAX_RPS_CAP);
        assert_eq!(parse(MINIMAL).unwrap().max_rps, DEFAULT_MAX_RPS);
        assert!(parse(&format!("{MINIMAL}[network]\nmax_rps = 0\n")).is_err());
    }

    #[test]
    fn api_version_must_match_the_host() {
        for (version, ok) in [
            ("1.0", true),
            ("1.1", true),
            ("1.2", true),
            ("1.3", true),
            ("1.4", true),
            ("1.5", true),
            ("1.6", true),
            ("1.7", true),
            ("1.8", true),
            ("1.9", false),
            ("2.0", false),
            ("0.9", false),
        ] {
            let m = parse(&MINIMAL.replace("\"1.0\"", &format!("{version:?}"))).unwrap();
            assert_eq!(m.check_api_version().is_ok(), ok, "{version}");
        }
    }

    #[test]
    fn wildcard_rules_match_subdomains_only() {
        let rule = AllowRule::Host {
            host: "example.com".into(),
            wildcard: true,
            port: 443,
        };
        assert!(rule.matches_fixed("a.example.com", 443));
        assert!(rule.matches_fixed("a.b.example.com", 443));
        assert!(!rule.matches_fixed("example.com", 443));
        assert!(!rule.matches_fixed("badexample.com", 443));
        assert!(!rule.matches_fixed("a.example.com", 8443));
    }

    #[test]
    fn links_need_api_1_1_and_safe_templates() {
        let links = "[links]\ntrack = \"https://music.example.com/song/{id}\"\n";
        let err = parse(&format!("{MINIMAL}{links}")).unwrap_err().to_string();
        assert!(err.contains("needs api_version 1.1"), "{err}");
        let v11 = MINIMAL.replace("api_version = \"1.0\"", "api_version = \"1.1\"");
        let m = parse(&format!("{v11}{links}")).unwrap();
        assert_eq!(
            m.links.url_for(crate::ItemKind::Track, "x 1").as_deref(),
            Some("https://music.example.com/song/x%201")
        );
        assert!(parse(&format!("{v11}[links]\n")).is_err(), "an empty [links]");
        assert!(parse(&format!("{v11}[links]\ntrack = \"http://e.com/{{id}}\"\n")).is_err());
        assert!(parse(&format!("{v11}[links]\nsong = \"https://e.com/{{id}}\"\n")).is_err());
        assert!(parse(&v11).unwrap().links.is_empty());
    }

    #[test]
    fn oauth_redirect_port_needs_api_1_1_and_oauth() {
        let v11 = MINIMAL
            .replace("api_version = \"1.0\"", "api_version = \"1.1\"")
            .replace("[\"search\"]", "[\"search\", \"auth\"]");
        let oauth = format!("{v11}auth = [\"oauth\"]\n");
        assert_eq!(parse(&oauth).unwrap().oauth_redirect_port, None);
        let m = parse(&format!("{oauth}[oauth]\nredirect_port = 29817\n")).unwrap();
        assert_eq!(m.oauth_redirect_port, Some(29817));
        for (port, ok) in [
            ("1024", true),
            ("65535", true),
            ("1023", false),
            ("0", false),
            ("65536", false),
            ("-1", false),
        ] {
            let text = format!("{oauth}[oauth]\nredirect_port = {port}\n");
            assert_eq!(parse(&text).is_ok(), ok, "port {port}");
        }
        for bad_text in [
            // Not a number, an unknown key, an empty table.
            format!("{oauth}[oauth]\nredirect_port = \"29817\"\n"),
            format!("{oauth}[oauth]\nredirect_port = 29817\nredirect_host = \"0.0.0.0\"\n"),
            format!("{oauth}[oauth]\n"),
            // Only for oauth logins, and only from API 1.1.
            format!("{v11}auth = [\"qr\"]\n[oauth]\nredirect_port = 29817\n"),
            format!("{oauth}[oauth]\nredirect_port = 29817\n")
                .replace("api_version = \"1.1\"", "api_version = \"1.0\""),
        ] {
            assert!(parse(&bad_text).is_err(), "accepted {bad_text}");
        }
        let err = parse(&format!("{oauth}[oauth]\nredirect_port = 80\n"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("1024–65535"), "{err}");
    }

    #[test]
    fn a_code_link_needs_api_1_5_and_qr() {
        let v15 = MINIMAL
            .replace("api_version = \"1.0\"", "api_version = \"1.5\"")
            .replace("[\"search\"]", "[\"search\", \"auth\"]");
        let qr = format!("{v15}auth = [\"qr\", \"password-exchange\"]\n");
        assert!(
            !parse(&qr).unwrap().qr_code_link,
            "off unless the manifest says so"
        );
        assert!(
            parse(&format!("{qr}[qr]\ncode_link = true\n"))
                .unwrap()
                .qr_code_link
        );
        assert!(
            !parse(&format!("{qr}[qr]\ncode_link = false\n"))
                .unwrap()
                .qr_code_link
        );
        for (bad_text, why) in [
            (format!("{qr}[qr]\n"), "[qr] needs code_link"),
            (format!("{qr}[qr]\ncode_link = \"yes\"\n"), "invalid type"),
            (
                format!("{qr}[qr]\ncode_link = true\nimage = true\n"),
                "unknown field",
            ),
            (
                format!("{v15}auth = [\"password-exchange\"]\n[qr]\ncode_link = true\n"),
                "[qr] needs auth kind qr",
            ),
            (
                format!("{qr}[qr]\ncode_link = true\n")
                    .replace("api_version = \"1.5\"", "api_version = \"1.4\""),
                "[qr] needs api_version 1.5",
            ),
        ] {
            let err = parse(&bad_text).unwrap_err().to_string();
            assert!(err.contains(why), "{bad_text}: {err}");
        }
    }

    #[test]
    fn api_1_2_capabilities_and_permissions_need_api_1_2() {
        for capability in ["make_lyrics", "appearance", "discover", "details", "comments"] {
            let text = MINIMAL.replace("[\"search\"]", &format!("[\"search\", \"{capability}\"]"));
            let err = parse(&text).unwrap_err().to_string();
            assert!(err.contains("needs api_version 1.2"), "{capability}: {err}");
            let m = parse(&text.replace("api_version = \"1.0\"", "api_version = \"1.2\"")).unwrap();
            assert_eq!(m.capabilities.len(), 2);
            assert_eq!(m.capabilities[1].to_string(), capability);
        }
        let with_permissions = MINIMAL.replace(
            "playback_mode = \"stream\"",
            "playback_mode = \"stream\"\npermissions = [\"audio\", \"speech\"]",
        );
        assert!(
            parse(&with_permissions)
                .unwrap_err()
                .to_string()
                .contains("permission audio needs api_version 1.2")
        );
        let v12 = with_permissions.replace("api_version = \"1.0\"", "api_version = \"1.2\"");
        assert_eq!(
            parse(&v12).unwrap().permissions,
            vec![Permission::Audio, Permission::Speech]
        );
        assert!(
            parse(&v12.replace("\"speech\"]", "\"audio\"]")).is_err(),
            "listed twice"
        );
        assert!(
            parse(&v12.replace("\"speech\"]", "\"camera\"]")).is_err(),
            "unknown"
        );
        assert!(parse(MINIMAL).unwrap().permissions.is_empty());
    }

    #[test]
    fn sorting_and_the_text_model_need_api_1_4() {
        let text = MINIMAL.replace("[\"search\"]", "[\"sort_songs\"]").replace(
            "playback_mode = \"stream\"",
            "playback_mode = \"stream\"\npermissions = [\"text\"]",
        );
        for older in ["1.0", "1.2", "1.3"] {
            let err = parse(&text.replace("api_version = \"1.0\"", &format!("api_version = \"{older}\"")))
                .unwrap_err()
                .to_string();
            assert!(err.contains("needs api_version 1.4"), "{older}: {err}");
        }
        let m = parse(&text.replace("api_version = \"1.0\"", "api_version = \"1.4\"")).unwrap();
        assert_eq!(m.capabilities, vec![Capability::SortSongs]);
        assert_eq!(m.permissions, vec![Permission::Text]);
        assert!(crate::types::requires_pro(&m.capabilities));
        assert!(crate::types::is_extension(&m.capabilities));
        assert_eq!(m.capabilities[0].to_string(), "sort_songs");
        assert_eq!(m.permissions[0].to_string(), "text");
    }

    #[test]
    fn similar_songs_and_the_ai_policy_need_api_1_5() {
        let text = MINIMAL.replace("[\"search\"]", "[\"search\", \"similar\"]");
        for older in ["1.0", "1.3", "1.4"] {
            let err = parse(&text.replace("api_version = \"1.0\"", &format!("api_version = \"{older}\"")))
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("capability similar needs api_version 1.5"),
                "{older}: {err}"
            );
        }
        let v15 = text.replace("api_version = \"1.0\"", "api_version = \"1.5\"");
        let m = parse(&v15).unwrap();
        assert_eq!(m.capabilities, vec![Capability::Search, Capability::Similar]);
        assert_eq!(m.capabilities[1].to_string(), "similar");
        assert!(m.capabilities[1].manifest_only() && m.capabilities[1].is_source());
        assert!(!m.capabilities[1].requires_pro(), "Radio is free");
        assert!(
            m.content_policy.ai_processing,
            "allowed unless the manifest says otherwise"
        );

        // `ai_processing = false` keeps the songs out of AI features (Spotify's terms).
        let forbidding = format!("{v15}[content_policy]\nai_processing = false\n");
        assert!(!parse(&forbidding).unwrap().content_policy.ai_processing);
        let allowing = format!("{v15}[content_policy]\nai_processing = true\nmixed_queue = false\n");
        let policy = parse(&allowing).unwrap().content_policy;
        assert!(policy.ai_processing && !policy.mixed_queue);
        let on_1_4 = forbidding
            .replace("api_version = \"1.5\"", "api_version = \"1.4\"")
            .replace(", \"similar\"]", "]");
        assert!(
            parse(&on_1_4)
                .unwrap_err()
                .to_string()
                .contains("content_policy.ai_processing needs api_version 1.5")
        );
        assert!(parse(&forbidding.replace("= false", "= \"no\"")).is_err());
        // Policies kept before 1.5 read as allowed.
        let kept: ContentPolicy = serde_json::from_str(
            r#"{"unified_search":true,"mixed_queue":true,"library_storage":"Full","metadata_ttl_secs":null,"lyrics_sync":true,"attribution":null}"#,
        )
        .unwrap();
        assert!(kept.ai_processing);
    }

    #[test]
    fn api_1_3_capabilities_and_qualities_need_api_1_3() {
        for capability in ["library", "download"] {
            let text = MINIMAL.replace("[\"search\"]", &format!("[\"search\", \"{capability}\"]"));
            let err = parse(&text).unwrap_err().to_string();
            assert!(err.contains("needs api_version 1.3"), "{capability}: {err}");
            let m = parse(&text.replace("api_version = \"1.0\"", "api_version = \"1.3\"")).unwrap();
            assert_eq!(m.capabilities[1].to_string(), capability);
            assert!(m.capabilities[1].manifest_only() && m.capabilities[1].is_source());
        }
        let v13 = MINIMAL.replace("api_version = \"1.0\"", "api_version = \"1.3\"");
        let levels = format!("{v13}[content_policy]\nqualities = [\"low\", \"lossless\", \"high\"]\n");
        assert_eq!(
            parse(&levels).unwrap().content_policy.qualities,
            vec![Quality::Lossless, Quality::High, Quality::Low],
            "best first"
        );
        assert!(parse(MINIMAL).unwrap().content_policy.qualities.is_empty());
        let on_1_2 = levels.replace("api_version = \"1.3\"", "api_version = \"1.2\"");
        assert!(
            parse(&on_1_2)
                .unwrap_err()
                .to_string()
                .contains("content_policy.qualities needs api_version 1.3")
        );
        assert!(parse(&levels.replace("\"high\"]", "\"low\"]")).is_err(), "twice");
        assert!(
            parse(&levels.replace("\"high\"]", "\"ultra\"]")).is_err(),
            "unknown"
        );
        // Hi-Res and Master come with API 1.4 (ADR-0029 §2).
        let top = levels.replace("\"high\"]", "\"high\", \"master\", \"hi-res\"]");
        assert!(
            parse(&top)
                .unwrap_err()
                .to_string()
                .contains("hi-res and master needs api_version 1.4")
        );
        let on_1_4 = top.replace("api_version = \"1.3\"", "api_version = \"1.4\"");
        assert_eq!(
            parse(&on_1_4).unwrap().content_policy.qualities,
            vec![
                Quality::Master,
                Quality::HiRes,
                Quality::Lossless,
                Quality::High,
                Quality::Low
            ],
            "best first"
        );
        assert!(parse(&on_1_4.replace("\"hi-res\"", "\"hi_res\"")).is_err());
        // Downloads and `library_storage` are checked with the signature
        // (`package::read`): a community plugin may offer them (ADR-0029 §3).
        let download = v13.replace("[\"search\"]", "[\"search\", \"download\"]");
        assert!(parse(&download).is_ok());
        let metadata = format!("{download}[content_policy]\nlibrary_storage = \"metadata\"\n");
        assert!(parse(&metadata).is_ok());
    }

    #[test]
    fn remote_goes_with_remote_playback_and_api_1_1() {
        let v11 = MINIMAL.replace("api_version = \"1.0\"", "api_version = \"1.1\"");
        let remote = v11
            .replace("[\"search\"]", "[\"search\", \"remote\"]")
            .replace("playback_mode = \"stream\"", "playback_mode = \"remote\"");
        let m = parse(&remote).unwrap();
        assert!(m.capabilities.contains(&Capability::Remote));
        assert_eq!(m.playback_mode, PlaybackMode::Remote);
        // Not in a 1.0 manifest, not with stream playback, not with resolve_stream.
        let on_1_0 = remote.replace("api_version = \"1.1\"", "api_version = \"1.0\"");
        assert!(
            parse(&on_1_0)
                .unwrap_err()
                .to_string()
                .contains("needs api_version 1.1")
        );
        assert!(parse(&remote.replace("playback_mode = \"remote\"", "playback_mode = \"stream\"")).is_err());
        assert!(parse(&remote.replace("\"remote\"]", "\"remote\", \"resolve_stream\"]")).is_err());
        // Remote playback without the capability is an error too.
        assert!(parse(&v11.replace("playback_mode = \"stream\"", "playback_mode = \"remote\"")).is_err());
    }
}
