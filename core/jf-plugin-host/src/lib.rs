//! The Jellyfesh plugin host: runs source plugins (WebAssembly components
//! for the `jellyfesh:plugin/source@1` world in `plugins/wit`) in a sandbox,
//! and gives the core an asynchronous API over them (ADR-0003, ADR-0004,
//! ADR-0012, ADR-0015; `docs/architecture.md` section 10).
//!
//! # Using it
//!
//! ```no_run
//! use std::sync::Arc;
//! use jf_plugin_host::*;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let host = PluginHost::new(HostConfig {
//!     dir: "/app-data/plugins".into(),
//!     cache_dir: "/app-cache/plugins".into(),
//!     secrets: Arc::new(MemorySecretStore::new()), // the OS keystore in the app
//!     allow_community: false,
//! })?;
//! let info = host.install("subsonic-1.0.0.jfpkg".as_ref())?;
//! host.set_settings(&info.id, r#"{"server_url": "http://192.168.1.20:4533"}"#)?;
//!
//! // Calls never block: each returns a channel that receives one answer.
//! let reply = host.search(&info.id, "blue", SearchFilters { kinds: vec![] },
//!                         PageRequest { cursor: None, limit: 50 });
//! match wait(&reply) {
//!     Ok(page) => println!("{} results", page.items.len()),
//!     Err(error) => eprintln!("search failed: {error}"),
//! }
//!
//! // Logins are host-driven state machines; the UI renders each step.
//! let flow = host.begin_auth(&info.id, AuthKind::PasswordExchange)?;
//! while let Ok(step) = flow.steps().recv() {
//!     match step {
//!         AuthStep::AskFields { .. } => flow.submit(vec![/* what the person typed */]),
//!         AuthStep::Done { account } => println!("logged in as {account}"),
//!         _ => {}
//!     }
//! }
//! # Ok(()) }
//! ```
//!
//! # The API
//!
//! Management (synchronous):
//!
//! * [`PluginHost::new`]`(HostConfig { dir, cache_dir, secrets, allow_community })`
//!   and [`PluginHost::with_options`] (trust list, resolver, limits, workers);
//! * [`PluginHost::install`]`(path) -> Result<PluginInfo, HostError>`,
//!   [`PluginHost::install_bundled`] (a package the app ships: a community
//!   one installs, off, while community plugins are off) and
//!   [`PluginHost::uninstall`]`(id)`;
//! * [`PluginHost::plugins`] / [`PluginHost::plugin`] → [`PluginInfo`] (id,
//!   name, version, author, `official` = signed by a trusted key, signature,
//!   capabilities, playback mode, login kinds, enabled, disabled reason,
//!   account, settings schema and values, content policy), and
//!   [`PluginHost::icon`];
//! * [`PluginHost::set_enabled`], [`PluginHost::set_allow_community`],
//!   [`PluginHost::set_settings`]`(id, json)`;
//! * [`PluginHost::refresh`]`(id)` (what the plugin keeps in its memory is
//!   gone: for Refresh), [`PluginHost::retry_after`]`(id)` (how long a busy
//!   service asked to be left alone) and [`PluginHost::in_background`], the
//!   same host for calls nobody is waiting for (ADR-0053).
//!
//! Calls (asynchronous: each returns a [`Reply`], a channel that receives
//! exactly one `Result<T, CallError>`; [`wait`] blocks on one):
//! [`PluginHost::search`], [`PluginHost::browse`],
//! [`PluginHost::resolve_stream`], [`PluginHost::lyrics`],
//! [`PluginHost::artwork`], [`PluginHost::recommendations_for_item`],
//! [`PluginHost::recommendations_for_user`], [`PluginHost::capabilities`],
//! [`PluginHost::logout`]. Logins: [`PluginHost::begin_auth`] →
//! [`AuthFlow`] (steps on a channel, [`AuthFlow::submit`],
//! [`AuthFlow::cancel`]).
//!
//! API 1.2 (ADR-0019, ADR-0020): [`PluginHost::maker_plan`],
//! [`PluginHost::make_lyrics`] (with a [`MakeJob`]: the song, the
//! embedder's [`MakerAccess`] that serves `audio` and `speech`, the consent
//! and a cancel flag), [`PluginHost::appearance_look`],
//! [`PluginHost::discover`], [`PluginHost::details`],
//! [`PluginHost::comments`]; [`PluginHost::set_pro`] (Pro capabilities
//! answer [`CallError::ProRequired`] while it is off),
//! [`PluginHost::set_speech_models`] and
//! [`PluginHost::localized_settings_schema`].
//!
//! API 1.3 (ADR-0024, ADR-0025): [`PluginHost::library_likes`],
//! [`PluginHost::library_playlists`] and [`PluginHost::download`], each only
//! for plugins whose manifest declares `library` or `download`.
//!
//! API 1.5 (ADR-0036): a login that shows a code to type elsewhere asks a
//! plugin with `[qr] code_link = true` for the page where the code goes;
//! [`AuthStep::ShowCode`] carries it as `qr`, for a QR code beside the code.
//! Also API 1.5 (ADR-0035): [`PluginHost::similar`], songs like a song for
//! Radio, only for plugins whose manifest declares `similar`: 1–50 songs
//! asked for, the answer checked and cut to the count.
//!
//! Unified search: [`merge::merge`] merges per-source result lists (ISRC,
//! then normalised title + primary artist + duration within 2 s), keeping
//! each source's order. Fanning out and deadlines are the caller's.
//!
//! Packages: [`package`] reads, verifies and builds `.jfpkg` files and
//! defines the signature format; [`manifest`] and [`schema`] the strict
//! manifest and settings-schema profiles; [`trust`] the trust list.
//!
//! These modules, the data types, the merge, the answer checks, the login
//! state machine and the `crypto` primitives come from `jf-plugin-model`,
//! which needs no WebAssembly runtime: Jellyfesh Web (`core/jf-web`) runs
//! them in the browser. This crate adds wasmtime, the host imports, the
//! threads and the files.
//!
//! # The sandbox
//!
//! | Limit | Default | How |
//! | --- | --- | --- |
//! | CPU per call | 200 ms (2 s for `auth.begin` and start-up), and 100 ms for every MiB received | epoch interruption every 5 ms; guest time = wall time minus time in host imports |
//! | Wall clock per call | 10 s (30 s for login steps), and up to 10 s of waiting for `max_rps` | the same epoch callback; HTTP waits are bounded by it |
//! | Memory | 64 MiB linear memory, 10 000 table elements | `StoreLimits`, growth past them traps |
//! | Network | manifest allowlist, re-checked on every redirect hop; fixed hosts https only | `http` import |
//! | Addresses | private, loopback, link-local, ULA, CGNAT… only for the person's own server; one lookup per hop, connection to the checked address | resolver inside the HTTP client |
//! | Proxies | the person's Proxy setting; only names on the allowlist, never an address on the local network | `jf_net::Proxies` |
//! | HTTP | `max_rps` (≤ 20) per plugin, 16 MiB per response, 64 MiB per call, 30 s per request | token bucket (a request waits for its turn), body limits |
//! | Storage | kv 1 MiB per plugin; secrets only in `jellyfesh/<id>/…`; cookie jar per plugin, AES-256-GCM on disk | `kv` import, [`SecretStore`] |
//! | Strikes | 3 violations in a row turn a plugin off with a reason | host |
//! | `maker.make` (1.2) | 30 min wall (recognition in the app excluded), 10 s CPU (imports excluded), 128 MiB, own instance and thread; cancellable | `make_lyrics` |
//! | `audio` (1.2) | `audio` permission, this call's handle, consent, 8 min per `wav`; afterwards HTTP only to allowed origins, no `kv` writes | imports |
//! | `speech` (1.2) | `speech` permission, this call's handle; transcripts checked | imports |
//! | Pro (1.2) | `make_lyrics` and `appearance` calls refused while Pro is off | host |
//! | `code-link` (1.5) | the call limits above, once per code shown; only an http(s) page of at most 2 KiB on the allowlist, without user name or password; a failure leaves the QR code out and the login goes on | `auth` |
//! | `similar` (1.5) | the call limits above; 1–50 songs asked for; only playable tracks other than the song itself, each once, at most the count, from the first 200 items of an answer | host, `sanitize::similar` |
//!
//! A trap or violation drops the plugin's instance; the next call starts a
//! fresh one. There are no WASI imports at all: a component that imports
//! anything but `jellyfesh:plugin/*@1` does not link. Plugin answers are
//! checked before they reach the caller: strings are cut, pages limited, and
//! URLs the engine will fetch (streams, artwork) must be on the allowlist.
//!
//! # Threads
//!
//! Eight worker threads ([`WORKERS`]) run plugin calls. A plugin's calls run
//! one at a time, in order, on one worker at a time, and each plugin goes to
//! the back of the queue after a call, so a stuck plugin can hold at most one
//! worker and only until its deadline; the caller never waits. Background
//! calls ([`PluginHost::in_background`]) run after the others. One extra
//! thread ticks the epoch while plugin code runs and parks otherwise, so an
//! idle host uses no CPU; each login flow runs on its own thread.
//!
//! # Files
//!
//! `<dir>/packages/<id>.jfpkg` (re-verified at every start),
//! `<dir>/data/<id>/{state,settings,kv}.json` and `cookies.jar`, and each
//! signed-in account's own `kv.json` and `cookies.jar` in
//! `<dir>/data/<id>/accounts/<account>/` (ADR-0029 §1).
//! Components are compiled when installed and, after a restart, on first
//! use: loading a precompiled artifact (`Component::deserialize`) is `unsafe`
//! and the workspace denies `unsafe_code`, so `cache_dir` is reserved for
//! that cache and unused in v0.0.3.

mod accounts;
mod auth;
pub mod bindings;
mod compiled;
mod convert;
mod cookies;
mod host;
mod http;
mod imports;
pub mod maker;
mod plugin;
mod plugin_log;
mod pool;
mod runtime;
pub mod secrets;
mod services;
mod sorter;
mod storage;
pub mod types;

// Everything that needs no WebAssembly runtime lives in `jf-plugin-model`
// (shared with Jellyfesh Web); it is re-exported here under the paths the
// core and the tools have always used.
/// Names, and what each address may be used for: shared with everything else
/// that fetches (`jf-net`).
pub use jf_net::address as net;
pub(crate) use jf_plugin_model::allow;
/// The checks on what plugins return, for hosts of other answers (the core's external players).
pub use jf_plugin_model::sanitize;
pub use jf_plugin_model::{
    community, filenames, gather, install, l10n, links, manifest, merge, messages, package, patience,
    presets, schema, shortcuts, trust,
};

/// The host API's errors (defined in `jf-plugin-model`).
pub(crate) mod error {
    pub use jf_plugin_model::{CallError, HostError, plugin_error_text};
}

pub use auth::AuthFlow;
pub use error::{CallError, HostError, plugin_error_text};
pub use host::{Cancel, HostConfig, HostOptions, PluginHost, wait};
pub use imports::{MAX_TEXT_BYTES, MAX_TEXTS, MAX_WAV_MS};
pub use maker::{MakeJob, MakeStage, MakerAccess};
pub use net::{Resolve, SystemResolver};
pub use pool::WORKERS;
pub use runtime::Limits;
pub use secrets::{MemorySecretStore, SecretError, SecretStore};
pub use sorter::{SortJob, TextAccess};
pub use types::*;
