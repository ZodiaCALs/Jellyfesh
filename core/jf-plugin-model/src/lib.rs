//! The parts of the Jellyfesh plugin host that need no WebAssembly runtime.
//!
//! `jf-plugin-host` runs plugins in wasmtime and re-exports everything here,
//! so the core and the tools keep using `jf_plugin_host::…` as before.
//! Jellyfesh Web (`core/jf-web`), which runs plugins on the browser's own
//! WebAssembly engine, uses these modules directly: they build for
//! `wasm32-unknown-unknown` and read no clock, file or socket of their own.
//!
//! * [`types`]: the WIT records, enums and variants of `plugins/wit` as plain
//!   Rust (mirrored, with the same `serde` shapes as wasmtime's generated
//!   types), plus installed-plugin and login-step types.
//! * [`package`], [`manifest`], [`schema`], [`trust`]: reading, verifying,
//!   signing and building `.jfpkg` files; the strict manifest and
//!   settings-schema profiles; the trust list with the release key.
//! * [`allow`]: a plugin's effective network allowlist.
//! * [`http`]: the `http` import's request rules and limits.
//! * [`sanitize`]: the checks every plugin answer passes before it is used.
//! * [`merge`]: unified search merging.
//! * [`auth`]: login flows as a state machine without I/O.
//! * [`pasted`]: the cookies a person pastes to sign in, however the browser wrote them.
//! * [`install`]: which packages may be installed, and the words for refusals.
//! * [`community`]: Allow Unofficial Plugins, the one switch for every
//!   community plugin (ADR-0033), and the community plugins this build ships.
//! * [`links`]: links that open an item in its service (API 1.1).
//! * [`l10n`]: package translations of the settings schema (API 1.2) and of
//!   the plugin's messages (API 1.8).
//! * [`messages`]: what plugins and the host tell people, in their language.
//! * [`crypto`] (feature `crypto`): the `crypto` import's primitives.
//! * [`filenames`]: download file names, from the person's template, safe on
//!   every platform (ADR-0025; the core and Jellyfesh Web share them).
//! * [`gather`]: every page of a source's list before a Shuffle, up to a
//!   limit (ADR-0044; the core and Jellyfesh Web share it).
//! * [`patience`]: how long to wait for a source that is busy or out of
//!   reach before asking again (ADR-0053; the core and Jellyfesh Web share it).
//! * [`shortcuts`]: shortcut keys: the commands, the keys each app has for them,
//!   and the ones a person records in Customize (API 1.7, ADR-0052; the core
//!   and Jellyfesh Web share them).
//! * [`HostError`], [`CallError`]: the host API's errors.

pub mod allow;
pub mod auth;
pub mod community;
#[cfg(feature = "crypto")]
pub mod crypto;
mod error;
pub mod filenames;
pub mod gather;
pub mod http;
pub mod install;
pub mod l10n;
pub mod links;
pub mod manifest;
pub mod merge;
pub mod messages;
pub mod package;
pub mod pasted;
pub mod patience;
pub mod presets;
pub mod sanitize;
pub mod schema;
pub mod shortcuts;
pub mod trust;
pub mod types;

pub use error::{CallError, HostError, plugin_error_text};
pub use types::*;

/// The WIT package major version hosts implement (`jellyfesh:plugin@1`).
pub const API_MAJOR: u64 = 1;
/// The WIT package minor version hosts implement: 1.1 added the `remote`
/// interface and manifest links (ADR-0018); 1.2 the `audio` and `speech`
/// imports, the `maker`, `appearance`, `discover`, `details` and `comments`
/// exports, manifest permissions, settings schema profile 1.2 and package
/// translations (ADR-0019, ADR-0020); 1.3 the `library` and `download`
/// exports and `content_policy.qualities` (ADR-0024, ADR-0025, ADR-0026);
/// 1.4 the `streaming` export with the levels `hi-res` and `master`
/// (ADR-0029 §2), the `text` import and the `sorter` export (ADR-0030); 1.5
/// the `code-link` export and the manifest's `[qr] code_link` (ADR-0036),
/// and the `similar` export and `content_policy.ai_processing` (ADR-0035);
/// 1.6 settings schema profile 1.6, whose `"format": "font"` is the
/// interface font (ADR-0039); 1.7 settings schema profile 1.7, whose
/// `"format": "shortcut"` is the key of one of the app's commands (ADR-0052).
/// 1.8 translated messages in the package's `l10n/<language>.json`
/// ([`messages`]). 1.6 to 1.8 changed no WIT interface: the WIT package stays
/// 1.5.0, and plugins built with SDK 1.5 may declare them.
pub const API_MINOR: u64 = 8;
