//! Write Jellyfesh plugins in Rust.
//!
//! A plugin is a WebAssembly component for the `jellyfesh:plugin@1.5`
//! world `plugin` (`plugins/wit`): the `source` world of API 1.0, the
//! `remote` interface of 1.1, the 1.2 imports (`audio`, `speech`) and
//! exports (`maker`, `appearance`, `discover`, `details`, `comments`), the
//! 1.3 exports (`library`, `download`), the 1.4 export `streaming`, the
//! 1.4 import `text` and the 1.4 export `sorter`, and the 1.5 export
//! `code-link` and `similar`. This
//! crate generates the bindings, turns a [`Plugin`] implementation into the
//! world's exports, and wraps the host imports in small helpers. Plugins
//! build for `wasm32-unknown-unknown` and end up with **no WASI imports at
//! all**.
//!
//! Older hosts load SDK 1.2 plugins as long as the manifest names their
//! `api_version` and the plugin uses nothing newer: exports the manifest
//! does not declare are never looked up, and imports a plugin never calls
//! are not in its component. Declare `api_version = "1.1"` for the `remote`
//! capability and `[links]` (ADR-0018), and `"1.2"` for the capabilities
//! `make_lyrics`, `appearance`, `discover`, `details` and `comments`, the
//! permissions `audio` and `speech`, and settings schema profile 1.2
//! (ADR-0019, ADR-0020); `"1.3"` for the capabilities `library` and
//! `download` and `content_policy.qualities` (ADR-0024 to ADR-0026); and
//! `"1.4"` for the levels `"hi-res"` and `"master"` in
//! `content_policy.qualities`, which the host asks for through
//! [`Plugin::resolve_stream_at`] (ADR-0029), and for the capability
//! `sort_songs` and the permission `text` (ADR-0030); and `"1.5"` for
//! `[qr] code_link = true`, the page of a shown code that the host draws as a
//! QR code ([`Plugin::code_link`], ADR-0036), and for the capability
//! `similar` ([`Plugin::similar`], songs like a song for Radio) and
//! `content_policy.ai_processing` (ADR-0035).
//!
//! # A plugin
//!
//! ```no_run
//! use jf_plugin_sdk::prelude::*;
//!
//! struct Example;
//!
//! impl Plugin for Example {
//!     fn capabilities() -> Vec<Capability> {
//!         vec![Capability::Search]
//!     }
//!
//!     fn search(query: String, _filters: SearchFilters, page: PageRequest) -> Result<ItemPage> {
//!         #[derive(serde::Deserialize)]
//!         struct Hit { id: String, title: String, artist: String, ms: u32 }
//!         let hits: Vec<Hit> = http::Request::get("https://api.example.com/search")
//!             .query(&[("q", &query), ("limit", &page.limit.to_string())])
//!             .send_json()?;
//!         let items = hits
//!             .into_iter()
//!             .map(|h| Item::new(ItemKind::Track, h.id, h.title).artist(h.artist).duration_ms(h.ms))
//!             .collect();
//!         Ok(ItemPage::new(items))
//!     }
//! }
//!
//! jf_plugin_sdk::export_plugin!(Example);
//! ```
//!
//! Everything a plugin does not implement answers
//! [`PluginError::Unsupported`]; the host only calls what the manifest
//! declares anyway. A remote-control plugin (`playback_mode = "remote"`)
//! implements the `remote_*` methods instead of [`Plugin::resolve_stream`]. Keep state between calls in `thread_local!` cells (a
//! plugin is single-threaded); the host may restart an instance at any time
//! (after a trap, a limit violation or a password login), so anything that
//! must survive goes to [`kv`] or, for credentials, [`kv::secret`].
//!
//! # Crate setup and building
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//!
//! [dependencies]
//! jf-plugin-sdk = { workspace = true }
//! serde = { workspace = true }
//! ```
//!
//! Build with `cargo xtask plugin build <package>` or `jf-plugin build`
//! (`tools/jf-plugin`; both share `jf-plugin-build`): it compiles for `wasm32-unknown-unknown` with
//! `--cfg getrandom_backend="custom"`, wraps the module into a component
//! with `wit-component`, checks that it imports nothing but
//! `jellyfesh:plugin/*@1`, and writes `target/plugins/<package>.wasm`. Pack it
//! with its `manifest.toml` into a `.jfpkg` (see `jf_plugin_host::package`).
//!
//! # What the SDK provides
//!
//! * [`http`]: a request builder with query and form encoding, JSON bodies,
//!   [`http::Request::send_json`], and status-to-error mapping;
//! * [`kv`]: plain values (with JSON helpers) and [`kv::secret`]s;
//! * [`crypto`]: digests, HMAC, AES, RSA encryption, RSA signing with a key
//!   from the keystore (API 1.1) and random bytes, done by the host;
//! * [`clock`]: wall and monotonic time (`std::time::SystemTime::now()`
//!   panics on this target);
//! * [`audio`] and [`speech`] (API 1.2, inside [`Plugin::make_lyrics`]): the
//!   song's audio as WAV, and recognition on the device;
//! * [`text`] (API 1.4, inside [`Plugin::sort_songs`]): sentence vectors from
//!   the text model on the device;
//! * a `getrandom` backend over `crypto.random-bytes`, so crates such as
//!   `rand` or `uuid` work (getrandom 0.3 and 0.4 share the hook);
//! * logging macros ([`info!`], [`warn!`], …) and a panic hook that logs the
//!   panic message before the instance traps;
//! * [`PluginError`] conversions from every import's error type.

extern crate self as jf_plugin_sdk;

pub mod audio;
pub mod clock;
pub mod crypto;
mod error;
pub mod http;
pub mod kv;
#[doc(hidden)]
pub mod log;
mod plugin;
mod rt;
pub mod speech;
pub mod text;
mod types;

pub use plugin::Plugin;

/// Bindings generated by `wit-bindgen` from `plugins/wit`. Most plugins only
/// need the re-exports in [`prelude`].
#[allow(unsafe_code, reason = "canonical ABI glue generated by wit-bindgen")]
#[allow(missing_debug_implementations, reason = "generated code")]
pub mod bindings {
    wit_bindgen::generate!({
        world: "plugin",
        path: "../wit",
        pub_export_macro: true,
        export_macro_name: "__export_source_world",
        default_bindings_module: "jf_plugin_sdk::bindings",
        runtime_path: "jf_plugin_sdk::__private::wit_bindgen::rt",
        additional_derives: [PartialEq, serde::Serialize, serde::Deserialize],
    });
}

pub use bindings::exports::jellyfesh::plugin::appearance::{
    AppearanceLook as Look, Density, Highlight, HomeSection, LyricsWeight, MiniPlayerStyle, NowPlayingLayout,
    Place, Typeface,
};
pub use bindings::exports::jellyfesh::plugin::auth::{
    AuthKind, CodeDisplay, FieldKind, FieldSpec, FieldValue, Flow, FlowStep, OauthRequest, OpenUrl, QrCode,
    RedirectCapture, Step,
};
pub use bindings::exports::jellyfesh::plugin::catalog::SearchFilters;
pub use bindings::exports::jellyfesh::plugin::comments::{Comment, CommentPage};
pub use bindings::exports::jellyfesh::plugin::details::{Fact, FactKey, ItemDetails};
pub use bindings::exports::jellyfesh::plugin::discover::{Shelf, ShelfStyle};
pub use bindings::exports::jellyfesh::plugin::download::{DownloadInfo, DownloadQuality};
pub use bindings::exports::jellyfesh::plugin::library::{PlaylistEntry, PlaylistPage};
pub use bindings::exports::jellyfesh::plugin::lyrics::{LyricFormat, LyricPayload};
pub use bindings::exports::jellyfesh::plugin::maker::{
    Made, MakerPlan, Mode as MakerMode, Need as MakerNeed, Song,
};
pub use bindings::exports::jellyfesh::plugin::meta::Capability;
pub use bindings::exports::jellyfesh::plugin::playback::{Quality, StreamInfo};
pub use bindings::exports::jellyfesh::plugin::remote::{
    Device as RemoteDevice, DeviceKind as RemoteDeviceKind, PlaybackState as RemoteState,
    Repeat as RemoteRepeat,
};
pub use bindings::exports::jellyfesh::plugin::sorter::{
    Basis as SortBasis, Facet as SortFacet, FacetPlan, Need as SortNeed, Song as SortSong, SorterPlan,
    Verdict,
};
pub use bindings::exports::jellyfesh::plugin::streaming::Quality as StreamLevel;
pub use bindings::jellyfesh::plugin::audio::TrackHandle;
pub use bindings::jellyfesh::plugin::types::{
    Header, ImageRef, Item, ItemKind, ItemPage, PageRequest, PluginError, Unplayable, UnplayableReason,
};

/// `Result` with [`PluginError`].
pub type Result<T, E = PluginError> = core::result::Result<T, E>;

/// Everything a plugin usually needs.
pub mod prelude {
    pub use crate::{
        AuthKind, Capability, CodeDisplay, Comment, CommentPage, Density, DownloadInfo, DownloadQuality,
        FacetPlan, Fact, FactKey, FieldKind, FieldSpec, FieldValue, Flow, FlowStep, Header, Highlight,
        HomeSection, ImageRef, Item, ItemDetails, ItemKind, ItemPage, Look, LyricFormat, LyricPayload,
        LyricsWeight, Made, MakerMode, MakerNeed, MakerPlan, MiniPlayerStyle, NowPlayingLayout, OauthRequest,
        OpenUrl, PageRequest, Place, PlaylistEntry, PlaylistPage, Plugin, PluginError, QrCode, Quality,
        RedirectCapture, RemoteDevice, RemoteDeviceKind, RemoteRepeat, RemoteState, Result, SearchFilters,
        Shelf, ShelfStyle, Song, SortBasis, SortFacet, SortNeed, SortSong, SorterPlan, Step, StreamInfo,
        StreamLevel, TrackHandle, Typeface, Unplayable, UnplayableReason, Verdict, audio, clock, crypto,
        http, kv, speech, text,
    };
}

#[doc(hidden)]
pub mod __private {
    pub use crate::rt::{enter, settings_changed};
    pub use std::string::String;
    pub use std::vec::Vec;
    pub use wit_bindgen;
}

/// Exports a [`Plugin`] implementation as the component's `jellyfesh:plugin`
/// interfaces. Call it once, at the crate root, with the name of the plugin
/// type, a unit struct (`struct MyPlugin;`).
#[macro_export]
macro_rules! export_plugin {
    ($plugin:ident) => {
        const _: () = {
            use $crate::__private::{String, Vec};
            use $crate::bindings::exports::jellyfesh::plugin as jf;
            use $crate::{Plugin as _, PluginError};

            // The type is only used through its trait impls; naming its
            // value here keeps the dead-code lint quiet about it.
            let _ = $plugin;

            impl jf::meta::Guest for $plugin {
                fn capabilities() -> Vec<jf::meta::Capability> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::capabilities()
                }
                fn settings_changed(settings: String) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    $crate::__private::settings_changed::<$plugin>(&settings)
                }
            }

            impl jf::auth::Guest for $plugin {
                fn begin(flow: jf::auth::Flow) -> Result<jf::auth::FlowStep, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::auth_begin(flow)
                }
                fn poll(flow: jf::auth::Flow) -> Result<jf::auth::FlowStep, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::auth_poll(flow)
                }
                fn submit(
                    flow: jf::auth::Flow,
                    fields: Vec<jf::auth::FieldValue>,
                ) -> Result<jf::auth::FlowStep, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::auth_submit(flow, fields)
                }
                fn logout() -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::logout()
                }
            }

            impl jf::code_link::Guest for $plugin {
                fn link(code: String, state: String) -> Result<Option<String>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::code_link(code, state)
                }
            }

            impl jf::catalog::Guest for $plugin {
                fn search(
                    query: String,
                    filters: jf::catalog::SearchFilters,
                    page: $crate::PageRequest,
                ) -> Result<$crate::ItemPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::search(query, filters, page)
                }
                fn browse(
                    node: Option<$crate::Item>,
                    page: $crate::PageRequest,
                ) -> Result<$crate::ItemPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::browse(node, page)
                }
            }

            impl jf::playback::Guest for $plugin {
                fn resolve_stream(
                    item: $crate::Item,
                    quality: jf::playback::Quality,
                ) -> Result<jf::playback::StreamInfo, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::resolve_stream(item, quality)
                }
            }

            impl jf::streaming::Guest for $plugin {
                fn resolve_stream(
                    item: $crate::Item,
                    quality: $crate::StreamLevel,
                ) -> Result<$crate::StreamInfo, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::resolve_stream_at(item, quality)
                }
            }

            impl jf::lyrics::Guest for $plugin {
                fn lyrics(item: $crate::Item) -> Result<Option<jf::lyrics::LyricPayload>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::lyrics(item)
                }
            }

            impl jf::artwork::Guest for $plugin {
                fn artwork(item: $crate::Item, size: u32) -> Result<Option<$crate::ImageRef>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::artwork(item, size)
                }
            }

            impl jf::recommendations::Guest for $plugin {
                fn for_item(
                    item: $crate::Item,
                    page: $crate::PageRequest,
                ) -> Result<$crate::ItemPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::recommendations_for_item(item, page)
                }
                fn for_user(page: $crate::PageRequest) -> Result<$crate::ItemPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::recommendations_for_user(page)
                }
            }

            impl jf::remote::Guest for $plugin {
                fn devices() -> Result<Vec<$crate::RemoteDevice>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_devices()
                }
                fn state() -> Result<Option<$crate::RemoteState>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_state()
                }
                fn play(
                    device: Option<String>,
                    context: Option<$crate::Item>,
                    tracks: Vec<$crate::Item>,
                    start: u32,
                ) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_play(device, context, tracks, start)
                }
                fn resume() -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_resume()
                }
                fn pause() -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_pause()
                }
                fn next() -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_next()
                }
                fn previous() -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_previous()
                }
                fn seek(position_ms: u32) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_seek(position_ms)
                }
                fn set_volume(percent: u32) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_set_volume(percent)
                }
                fn set_shuffle(on: bool) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_set_shuffle(on)
                }
                fn set_repeat(mode: $crate::RemoteRepeat) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_set_repeat(mode)
                }
                fn transfer(device: String, play: bool) -> Result<(), PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::remote_transfer(device, play)
                }
            }

            impl jf::maker::Guest for $plugin {
                fn plan() -> Result<$crate::MakerPlan, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::maker_plan()
                }
                fn make(song: $crate::Song) -> Result<$crate::Made, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::make_lyrics(song)
                }
            }

            impl jf::appearance::Guest for $plugin {
                fn look() -> Result<$crate::Look, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::look()
                }
            }

            impl jf::discover::Guest for $plugin {
                fn discover() -> Result<Vec<$crate::Shelf>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::discover()
                }
            }

            impl jf::details::Guest for $plugin {
                fn details(item: $crate::Item) -> Result<$crate::ItemDetails, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::details(item)
                }
            }

            impl jf::comments::Guest for $plugin {
                fn comments(
                    item: $crate::Item,
                    page: $crate::PageRequest,
                ) -> Result<$crate::CommentPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::comments(item, page)
                }
            }

            impl jf::library::Guest for $plugin {
                fn likes(
                    kind: $crate::ItemKind,
                    page: $crate::PageRequest,
                ) -> Result<$crate::ItemPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::library_likes(kind, page)
                }
                fn playlists(page: $crate::PageRequest) -> Result<$crate::PlaylistPage, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::library_playlists(page)
                }
            }

            impl jf::sorter::Guest for $plugin {
                fn plan() -> Result<$crate::SorterPlan, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::sorter_plan()
                }
                fn classify(
                    facet: $crate::SortFacet,
                    songs: Vec<$crate::SortSong>,
                ) -> Result<Vec<$crate::Verdict>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::sort_songs(facet, songs)
                }
            }

            impl jf::download::Guest for $plugin {
                fn download(
                    item: $crate::Item,
                    quality: $crate::DownloadQuality,
                ) -> Result<$crate::DownloadInfo, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::download(item, quality)
                }
            }

            impl jf::similar::Guest for $plugin {
                fn similar(item: $crate::Item, count: u32) -> Result<Vec<$crate::Item>, PluginError> {
                    $crate::__private::enter();
                    <$plugin as $crate::Plugin>::similar(item, count)
                }
            }
        };

        // The canonical-ABI exports exist only in the WebAssembly build, so
        // the crate also compiles (and lints) for the host.
        #[cfg(target_arch = "wasm32")]
        #[allow(unsafe_code)]
        const _: () = {
    $crate::bindings::__export_source_world!($plugin with_types_in $crate::bindings);
        };
    };
}
