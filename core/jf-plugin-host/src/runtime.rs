//! The wasmtime side: engine configuration, the per-store state that host
//! imports run against, sandbox limits, and instance lifecycles.
//!
//! * One [`Engine`] per host: Cranelift, component model, epoch interruption;
//!   no WASI, no async, no fuel. Components are compiled when a plugin is
//!   installed and again, lazily, on its first call after the app starts,
//!   unless the embedder keeps them on disk (`compiled`, ADR-0003 step 3,
//!   ADR-0037; the apps do): then that first call loads the compiled code.
//! * One long-lived instance per plugin, created on first use from a
//!   pre-linked [`Prepared`] component. A trap or limit violation drops it;
//!   the next call instantiates a fresh one ("restarted lazily").
//! * CPU: an epoch ticker advances the engine every [`EPOCH_TICK`] while guest
//!   code runs (it parks otherwise, so an idle host wakes nobody); the store's
//!   deadline callback runs on every tick while guest code executes and
//!   compares the call's guest time (wall time minus time spent in host
//!   imports) with the budget, which grows with what the call received. The
//!   same callback enforces the wall-clock deadline; host imports bound their
//!   own waits by it. Time a call waits for its request rate comes on top.
//! * Memory: `StoreLimits` (64 MiB, one table of at most 10 000 elements)
//!   wrapped so a refused growth traps with a recognisable error.
//! * `maker.make` (API 1.2) runs in an instance of its own with its own
//!   limits (30 minutes, 10 s of CPU, 128 MiB), on a thread of its own, so
//!   the plugin's other calls go on meanwhile; a cancelled call traps at the
//!   next epoch tick.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use wasmtime::component::{Component, HasSelf, InstancePre, Linker};
use wasmtime::{Config, Engine, ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder, UpdateDeadline};
use zeroize::Zeroizing;

use crate::accounts::{Owner, Space};
use crate::bindings::appearance::{AppearancePart, AppearancePartIndices};
use crate::bindings::code_link::{CodeLinkPart, CodeLinkPartIndices};
use crate::bindings::comments::{CommentsPart, CommentsPartIndices};
use crate::bindings::details::{DetailsPart, DetailsPartIndices};
use crate::bindings::discover::{DiscoverPart, DiscoverPartIndices};
use crate::bindings::download::{DownloadPart, DownloadPartIndices};
use crate::bindings::library::{LibraryPart, LibraryPartIndices};
use crate::bindings::maker::{MakerPart, MakerPartIndices};
use crate::bindings::remote::{RemoteControl, RemoteControlIndices};
use crate::bindings::similar::{SimilarPart, SimilarPartIndices};
use crate::bindings::sorter::{SorterPart, SorterPartIndices};
use crate::bindings::streaming::{StreamingPart, StreamingPartIndices};
use crate::bindings::{Source, SourceIndices};
use crate::error::{CallError, HostError};
use crate::http::NetBudget;
use crate::maker::{MakeStage, MakerAccess};
use crate::services::Services;
use crate::sorter::TextAccess;
use crate::types::Capability;

/// How often the epoch advances.
pub const EPOCH_TICK: Duration = Duration::from_millis(5);

/// Sandbox limits (ADR-0004). Tests shrink some of them to stay fast.
#[derive(Debug, Clone)]
pub struct Limits {
    /// CPU per call.
    pub cpu: Duration,
    /// CPU for `auth.begin` (and for instantiation).
    pub cpu_long: Duration,
    /// CPU on top of that for every MiB a call receives: a list of a thousand songs is 2 to 3 MB
    /// of JSON, and reading it takes a slow phone longer than the rest of a call.
    pub cpu_per_mib: Duration,
    /// Wall-clock time per call.
    pub wall: Duration,
    /// How long a call may wait, on top of that, for its request rate (`max_rps`).
    pub pacing: Duration,
    /// Wall-clock time per login step.
    pub wall_login: Duration,
    /// Linear memory per instance, in bytes.
    pub memory: usize,
    /// Elements per table.
    pub table_elements: usize,
    /// Consecutive violations that turn a plugin off.
    pub strikes: u32,
    /// CPU per `maker.make` call (time inside imports does not count).
    pub make_cpu: Duration,
    /// Wall-clock time per `maker.make` call.
    pub make_wall: Duration,
    /// Linear memory of a `maker.make` instance, in bytes.
    pub make_memory: usize,
    /// CPU per `sorter.classify` call (time inside imports does not count).
    pub sort_cpu: Duration,
    /// Wall-clock time per `sorter.classify` call.
    pub sort_wall: Duration,
    /// Linear memory of a `sorter.classify` instance, in bytes.
    pub sort_memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            cpu: Duration::from_millis(200),
            cpu_long: Duration::from_secs(2),
            cpu_per_mib: Duration::from_millis(100),
            wall: Duration::from_secs(10),
            pacing: Duration::from_secs(10),
            wall_login: Duration::from_secs(30),
            memory: 64 * 1024 * 1024,
            table_elements: 10_000,
            strikes: 3,
            make_cpu: Duration::from_secs(10),
            make_wall: Duration::from_secs(30 * 60),
            make_memory: 128 * 1024 * 1024,
            sort_cpu: Duration::from_secs(5),
            sort_wall: Duration::from_secs(5 * 60),
            sort_memory: 128 * 1024 * 1024,
        }
    }
}

/// CPU and wall-clock budget of one call.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    pub cpu: Duration,
    /// More CPU for every MiB received.
    pub cpu_per_mib: Duration,
    pub wall: Duration,
    /// More wall-clock time while the call waits for its request rate, up to this.
    pub pacing: Duration,
}

impl Budget {
    pub(crate) fn call(limits: &Limits) -> Budget {
        Budget {
            cpu: limits.cpu,
            cpu_per_mib: limits.cpu_per_mib,
            wall: limits.wall,
            pacing: limits.pacing,
        }
    }
    pub(crate) fn start(limits: &Limits) -> Budget {
        Budget {
            cpu: limits.cpu_long,
            ..Budget::call(limits)
        }
    }
    pub(crate) fn auth_begin(limits: &Limits) -> Budget {
        Budget {
            cpu: limits.cpu_long,
            wall: limits.wall_login,
            ..Budget::call(limits)
        }
    }
    pub(crate) fn auth_step(limits: &Limits) -> Budget {
        Budget {
            wall: limits.wall_login,
            ..Budget::call(limits)
        }
    }
    pub(crate) fn make(limits: &Limits) -> Budget {
        Budget {
            cpu: limits.make_cpu,
            wall: limits.make_wall,
            ..Budget::call(limits)
        }
    }
    pub(crate) fn sort(limits: &Limits) -> Budget {
        Budget {
            cpu: limits.sort_cpu,
            wall: limits.sort_wall,
            ..Budget::call(limits)
        }
    }
}

/// A limit the guest ran into; carried by the trap that stops it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Violation {
    #[error("the CPU budget is used up")]
    Cpu,
    #[error("the wall-clock deadline has passed")]
    Wall,
    #[error("the memory limit is reached")]
    Memory,
    #[error("the call was cancelled")]
    Cancelled,
}

/// The song a `maker.make` call is about, and what the call has done with
/// it (ADR-0019 §4).
pub(crate) struct MakerCall {
    /// The handle this call's song has; any other is refused.
    pub track: u64,
    pub access: Arc<dyn MakerAccess>,
    /// Where audio may go (consent), as `sanitize::origin` writes them.
    pub allowed: Vec<String>,
    /// The plan's `upload-to`, named when consent is missing.
    pub upload_to: Option<String>,
    /// Set once the call has read audio: from then on HTTP goes only to
    /// `allowed` and `kv` takes no writes.
    pub read_audio: bool,
    /// The stage last reported, so each is reported once.
    pub stage: Option<MakeStage>,
}

impl std::fmt::Debug for MakerCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MakerCall")
            .field("track", &self.track)
            .field("allowed", &self.allowed)
            .field("read_audio", &self.read_audio)
            .finish_non_exhaustive()
    }
}

impl MakerCall {
    /// Reports `stage` to the embedder unless it is the current one.
    pub(crate) fn report(&mut self, stage: MakeStage) {
        if self.stage.as_ref() != Some(&stage) {
            self.stage = Some(stage.clone());
            self.access.stage(stage);
        }
    }
}

/// The text model a `sorter.classify` call may use (ADR-0030).
pub(crate) struct SortCall {
    pub access: Arc<dyn TextAccess>,
}

impl std::fmt::Debug for SortCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SortCall").finish_non_exhaustive()
    }
}

/// Values a login submit protects from storage and logs.
#[derive(Debug, Default)]
pub(crate) struct Protected {
    /// Secret field values as typed (wiped when dropped).
    pub values: Vec<Zeroizing<String>>,
    /// Also refuse them in `kv.set-secret` (password-exchange).
    pub keystore: bool,
}

/// Bookkeeping for the call in progress.
#[derive(Debug)]
pub(crate) struct CallState {
    started: Instant,
    budget: Budget,
    /// Time spent inside host imports during this call.
    pub host_time: Duration,
    pub net: NetBudget,
    pub protected: Protected,
    /// The last `panic: …` line the plugin logged.
    pub panic_message: Option<String>,
    pub violation: Option<Violation>,
    /// The song of a `maker.make` call (API 1.2).
    pub maker: Option<MakerCall>,
    /// The text model of a `sorter.classify` call (API 1.4).
    pub sorter: Option<SortCall>,
    /// Set by the caller to stop the call (`maker.make`).
    pub cancel: Option<Arc<AtomicBool>>,
    /// Time the app itself worked for the call ([`CallState::give`]).
    pub given: Duration,
}

impl CallState {
    fn new(budget: Budget) -> CallState {
        let started = Instant::now();
        CallState {
            started,
            budget,
            host_time: Duration::ZERO,
            net: NetBudget {
                deadline: started + budget.wall,
                paced: Duration::ZERO,
                pacing: budget.pacing,
                received: 0,
                only: None,
            },
            protected: Protected::default(),
            panic_message: None,
            violation: None,
            maker: None,
            sorter: None,
            cancel: None,
            given: Duration::ZERO,
        }
    }

    /// Moves the deadline by the time the app's own recogniser worked. That
    /// is as long as the model and the song are, hours with the largest model
    /// on an old computer; the person sees it move on and can stop it, and
    /// what it heard is not thrown away for being late.
    pub(crate) fn give(&mut self, spent: Duration) {
        self.given += spent;
        self.net.deadline += spent;
    }

    /// Whether the caller cancelled the call.
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed))
    }

    fn check(&self, now: Instant) -> Option<Violation> {
        let elapsed = now.saturating_duration_since(self.started);
        let received_mib = self.net.received as f64 / (1024.0 * 1024.0);
        let cpu = self.budget.cpu + self.budget.cpu_per_mib.mul_f64(received_mib);
        if self.cancelled() {
            Some(Violation::Cancelled)
        } else if elapsed > self.budget.wall + self.net.paced + self.given {
            Some(Violation::Wall)
        } else if elapsed.saturating_sub(self.host_time) > cpu {
            Some(Violation::Cpu)
        } else {
            None
        }
    }
}

/// `StoreLimits` that remember why they refused.
#[derive(Debug)]
pub(crate) struct Limiter {
    inner: StoreLimits,
}

impl ResourceLimiter for Limiter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if self.inner.memory_growing(current, desired, maximum)? {
            Ok(true)
        } else {
            Err(wasmtime::Error::new(Violation::Memory))
        }
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if self.inner.table_growing(current, desired, maximum)? {
            Ok(true)
        } else {
            Err(wasmtime::Error::new(Violation::Memory))
        }
    }

    fn instances(&self) -> usize {
        self.inner.instances()
    }

    fn tables(&self) -> usize {
        self.inner.tables()
    }

    fn memories(&self) -> usize {
        self.inner.memories()
    }
}

/// The data of a plugin's store: what host imports run against.
#[derive(Debug)]
pub(crate) struct HostState {
    pub services: Arc<Services>,
    /// The kv values and cookie jar of the account this instance belongs to
    /// (ADR-0029 §1); its secrets follow `space.owner`.
    pub space: Arc<Space>,
    pub limiter: Limiter,
    pub call: CallState,
    pub clock_base: Instant,
    /// Host-wide state: Jellyfesh Pro and the speech models.
    pub global: Arc<crate::host::Global>,
}

impl HostState {
    /// Runs `f` as host time: it does not count against the CPU budget.
    pub(crate) fn host<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let started = Instant::now();
        let result = f(self);
        self.call.host_time += started.elapsed();
        result
    }
}

/// Engine-wide pieces shared by every plugin. The workers hold it, so the
/// epoch keeps ticking (and a running guest stays interruptible) until the
/// last worker has finished, even after the host itself is dropped.
pub(crate) struct Runtime {
    pub engine: Engine,
    pub linker: Linker<HostState>,
    pub limits: Limits,
    pub clock_base: Instant,
    /// Compiled components on disk, once the embedder turns them on
    /// (`PluginHost::keep_compiled_components`).
    pub compiled: std::sync::OnceLock<crate::compiled::CompiledCache>,
    ticker: EpochTicker,
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runtime")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Runtime {
    pub(crate) fn new(limits: Limits) -> Result<Runtime, HostError> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        config.wasm_component_model(true);
        config.cranelift_opt_level(wasmtime::OptLevel::Speed);
        let engine = Engine::new(&config).map_err(|e| HostError::Other(format!("wasmtime: {e}")))?;
        let mut linker = Linker::<HostState>::new(&engine);
        Source::add_to_linker::<HostState, HasSelf<HostState>>(&mut linker, |state| state)
            .map_err(|e| HostError::Other(format!("linking host imports: {e}")))?;
        // API 1.2's imports (`audio`, `speech`) for every plugin: undeclared,
        // they answer `not-declared`. (Not `MakerPart::add_to_linker`: the
        // maker world also imports `lyrics` for its types, which plugins
        // export rather than import.)
        crate::bindings::maker::jellyfesh::plugin::audio::add_to_linker::<HostState, HasSelf<HostState>>(
            &mut linker,
            |state| state,
        )
        .and_then(|()| {
            crate::bindings::maker::jellyfesh::plugin::speech::add_to_linker::<HostState, HasSelf<HostState>>(
                &mut linker,
                |state| state,
            )
        })
        .and_then(|()| {
            // API 1.4's `text`, likewise for every plugin.
            crate::bindings::sorter::jellyfesh::plugin::text::add_to_linker::<HostState, HasSelf<HostState>>(
                &mut linker,
                |state| state,
            )
        })
        .map_err(|e| HostError::Other(format!("linking the 1.2 and 1.4 host imports: {e}")))?;
        let ticker = EpochTicker::start(engine.clone())?;
        Ok(Runtime {
            engine,
            linker,
            limits,
            clock_base: Instant::now(),
            compiled: std::sync::OnceLock::new(),
            ticker,
        })
    }

    /// Compiles a component and links it against the host's imports. Fails
    /// for invalid components and for components that import anything the
    /// host does not provide (WASI, another WIT version) or lack an export.
    /// The exports added after 1.0 are looked up only for the capabilities
    /// the manifest declares (`remote`, API 1.1; `make_lyrics`, `appearance`,
    /// `discover`, `details` and `comments`, API 1.2; `library` and
    /// `download`, API 1.3; `sort_songs`, API 1.4; `similar`, API 1.5),
    /// `streaming` (API 1.4) only when it lists levels above lossless
    /// (`streaming`), and `code-link` (API 1.5) only with
    /// `[qr] code_link = true` (`code_link`); others never are.
    pub(crate) fn prepare(
        &self,
        plugin: &str,
        wasm: &[u8],
        capabilities: &[Capability],
        streaming: bool,
        code_link: bool,
    ) -> Result<Prepared, HostError> {
        let component = match self.compiled.get() {
            Some(compiled) => compiled.component(&self.engine, plugin, wasm),
            None => Component::new(&self.engine, wasm),
        }
        .map_err(|e| HostError::InvalidComponent(format!("{e:#}")))?;
        let pre = self
            .linker
            .instantiate_pre(&component)
            .map_err(|e| HostError::Incompatible(format!("{e:#}")))?;
        let source = SourceIndices::new(&pre).map_err(|e| HostError::Incompatible(format!("{e:#}")))?;
        let declares = |capability: Capability| capabilities.contains(&capability);
        let missing = |name: &str, e: wasmtime::Error| {
            HostError::Incompatible(format!("the manifest declares {name}, but the component: {e:#}"))
        };
        Ok(Prepared {
            source,
            remote: declares(Capability::Remote)
                .then(|| RemoteControlIndices::new(&pre).map_err(|e| missing("remote", e)))
                .transpose()?,
            maker: declares(Capability::MakeLyrics)
                .then(|| MakerPartIndices::new(&pre).map_err(|e| missing("make_lyrics", e)))
                .transpose()?,
            appearance: declares(Capability::Appearance)
                .then(|| AppearancePartIndices::new(&pre).map_err(|e| missing("appearance", e)))
                .transpose()?,
            discover: declares(Capability::Discover)
                .then(|| DiscoverPartIndices::new(&pre).map_err(|e| missing("discover", e)))
                .transpose()?,
            details: declares(Capability::Details)
                .then(|| DetailsPartIndices::new(&pre).map_err(|e| missing("details", e)))
                .transpose()?,
            comments: declares(Capability::Comments)
                .then(|| CommentsPartIndices::new(&pre).map_err(|e| missing("comments", e)))
                .transpose()?,
            library: declares(Capability::Library)
                .then(|| LibraryPartIndices::new(&pre).map_err(|e| missing("library", e)))
                .transpose()?,
            download: declares(Capability::Download)
                .then(|| DownloadPartIndices::new(&pre).map_err(|e| missing("download", e)))
                .transpose()?,
            streaming: streaming
                .then(|| {
                    StreamingPartIndices::new(&pre).map_err(|e| {
                        HostError::Incompatible(format!(
                            "the manifest lists hi-res or master, but the component: {e:#}"
                        ))
                    })
                })
                .transpose()?,
            sorter: declares(Capability::SortSongs)
                .then(|| SorterPartIndices::new(&pre).map_err(|e| missing("sort_songs", e)))
                .transpose()?,
            code_link: code_link
                .then(|| {
                    CodeLinkPartIndices::new(&pre).map_err(|e| {
                        HostError::Incompatible(format!(
                            "the manifest has [qr] code_link, but the component: {e:#}"
                        ))
                    })
                })
                .transpose()?,
            similar: declares(Capability::Similar)
                .then(|| SimilarPartIndices::new(&pre).map_err(|e| missing("similar", e)))
                .transpose()?,
            pre,
        })
    }

    /// Instantiates a plugin and delivers its settings.
    pub(crate) fn instantiate(
        &self,
        prepared: &Prepared,
        services: &Arc<Services>,
        owner: &Owner,
    ) -> Result<Instance, CallError> {
        self.instantiate_with(prepared, services, owner, self.limits.memory)
    }

    /// Instantiates a plugin with `memory` bytes of linear memory at most
    /// (a `maker.make` instance has more) and delivers its settings.
    pub(crate) fn instantiate_with(
        &self,
        prepared: &Prepared,
        services: &Arc<Services>,
        owner: &Owner,
        memory: usize,
    ) -> Result<Instance, CallError> {
        let mut store = Store::new(
            &self.engine,
            HostState {
                space: services.space(owner),
                services: services.clone(),
                global: services.global.clone(),
                limiter: Limiter {
                    inner: StoreLimitsBuilder::new()
                        .memory_size(memory)
                        .table_elements(self.limits.table_elements)
                        .instances(32)
                        .tables(16)
                        .memories(4)
                        .build(),
                },
                call: CallState::new(Budget::start(&self.limits)),
                clock_base: self.clock_base,
            },
        );
        store.limiter(|state| &mut state.limiter);
        store.epoch_deadline_callback(|mut ctx| {
            let state = ctx.data_mut();
            match state.call.check(Instant::now()) {
                None => Ok(UpdateDeadline::Continue(1)),
                Some(violation) => {
                    state.call.violation = Some(violation);
                    Err(wasmtime::Error::new(violation))
                }
            }
        });
        let mut instance = Instance {
            store,
            exports: None,
            ticker: self.ticker.shared.clone(),
        };
        // Start functions and `settings-changed` are guest code too.
        let _ticking = instance.ticker.ticking();
        instance.begin(CallState::new(Budget::start(&self.limits)));
        let exports = prepared
            .instantiate(&mut instance.store)
            .map_err(|e| instance.classify(e))?;
        let settings = services.settings_json();
        match exports
            .source
            .jellyfesh_plugin_meta()
            .call_settings_changed(&mut instance.store, &settings)
        {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(
                plugin = %services.id,
                error = %crate::error::plugin_error_text(&error.into()),
                "the plugin did not accept its settings"
            ),
            Err(trap) => return Err(instance.classify(trap)),
        }
        instance.exports = Some(exports);
        Ok(instance)
    }
}

/// A compiled component linked against the host's imports, with the
/// positions of the exports the host calls.
#[derive(Clone)]
pub(crate) struct Prepared {
    pre: InstancePre<HostState>,
    source: SourceIndices,
    remote: Option<RemoteControlIndices>,
    maker: Option<MakerPartIndices>,
    appearance: Option<AppearancePartIndices>,
    discover: Option<DiscoverPartIndices>,
    details: Option<DetailsPartIndices>,
    comments: Option<CommentsPartIndices>,
    library: Option<LibraryPartIndices>,
    download: Option<DownloadPartIndices>,
    streaming: Option<StreamingPartIndices>,
    sorter: Option<SorterPartIndices>,
    code_link: Option<CodeLinkPartIndices>,
    similar: Option<SimilarPartIndices>,
}

impl Prepared {
    fn instantiate(&self, store: &mut Store<HostState>) -> wasmtime::Result<Exports> {
        let instance = self.pre.instantiate(&mut *store)?;
        let source = self.source.load(&mut *store, &instance)?;
        macro_rules! part {
            ($field:ident) => {
                match &self.$field {
                    Some(indices) => Some(indices.load(&mut *store, &instance)?),
                    None => None,
                }
            };
        }
        Ok(Exports {
            source,
            remote: part!(remote),
            maker: part!(maker),
            appearance: part!(appearance),
            discover: part!(discover),
            details: part!(details),
            comments: part!(comments),
            library: part!(library),
            download: part!(download),
            streaming: part!(streaming),
            sorter: part!(sorter),
            code_link: part!(code_link),
            similar: part!(similar),
        })
    }
}

/// What a live instance exports.
pub(crate) struct Exports {
    pub source: Source,
    /// The `remote` interface, for plugins that declare `remote`.
    pub remote: Option<RemoteControl>,
    /// API 1.2's exports, for plugins that declare their capability.
    pub maker: Option<MakerPart>,
    pub appearance: Option<AppearancePart>,
    pub discover: Option<DiscoverPart>,
    pub details: Option<DetailsPart>,
    pub comments: Option<CommentsPart>,
    /// API 1.3's exports, for plugins that declare their capability.
    pub library: Option<LibraryPart>,
    pub download: Option<DownloadPart>,
    /// API 1.4's `streaming`, for plugins whose manifest lists hi-res or
    /// master.
    pub streaming: Option<StreamingPart>,
    /// API 1.4's `sorter`, for plugins that declare `sort_songs`.
    pub sorter: Option<SorterPart>,
    /// API 1.5's `code-link`, for plugins with `[qr] code_link = true`.
    pub code_link: Option<CodeLinkPart>,
    /// API 1.5's `similar`, for plugins that declare `similar`.
    pub similar: Option<SimilarPart>,
}

/// A live plugin instance.
pub(crate) struct Instance {
    pub store: Store<HostState>,
    exports: Option<Exports>,
    ticker: Arc<TickerShared>,
}

impl std::fmt::Debug for Instance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Instance")
            .field("plugin", &self.store.data().services.id)
            .finish_non_exhaustive()
    }
}

impl Instance {
    fn begin(&mut self, call: CallState) {
        self.store.data_mut().call = call;
        self.store.set_epoch_deadline(1);
    }

    /// The instance's exports.
    pub(crate) fn exports(&self) -> Option<&Exports> {
        self.exports.as_ref()
    }

    /// The account the instance belongs to (`None`: the plugin's own space).
    pub(crate) fn owner(&self) -> &Owner {
        &self.store.data().space.owner
    }

    /// Runs one export under `budget`. On a trap the caller must drop the
    /// instance.
    pub(crate) fn call<R>(
        &mut self,
        budget: Budget,
        protected: Protected,
        f: impl FnOnce(&Exports, &mut Store<HostState>) -> wasmtime::Result<R>,
    ) -> Result<R, CallError> {
        let mut call = CallState::new(budget);
        call.protected = protected;
        self.call_with(call, f)
    }

    /// Runs one export with the call state prepared by the caller (a
    /// `maker.make` call's song and cancellation).
    pub(crate) fn call_with<R>(
        &mut self,
        call: CallState,
        f: impl FnOnce(&Exports, &mut Store<HostState>) -> wasmtime::Result<R>,
    ) -> Result<R, CallError> {
        self.begin(call);
        let _ticking = self.ticker.ticking();
        let Instance { store, exports, .. } = self;
        let result = f(exports.as_ref().expect("instantiated"), store);
        // Wipe protected values now, not when the next call begins.
        self.store.data_mut().call.protected = Protected::default();
        self.store.data_mut().call.maker = None;
        self.store.data_mut().call.sorter = None;
        result.map_err(|e| self.classify(e))
    }

    /// A call for `maker.make`: its song and cancellation.
    pub(crate) fn make_call(budget: Budget, maker: MakerCall, cancel: Arc<AtomicBool>) -> CallState {
        let mut call = CallState::new(budget);
        call.maker = Some(maker);
        call.cancel = Some(cancel);
        call
    }

    /// A call for `sorter.classify`: its text model and cancellation.
    pub(crate) fn sort_call(budget: Budget, sorter: SortCall, cancel: Arc<AtomicBool>) -> CallState {
        let mut call = CallState::new(budget);
        call.sorter = Some(sorter);
        call.cancel = Some(cancel);
        call
    }

    /// Turns a trap into the error the caller sees.
    fn classify(&self, error: wasmtime::Error) -> CallError {
        let call = &self.store.data().call;
        let violation = error.downcast_ref::<Violation>().copied().or(call.violation);
        match violation {
            Some(Violation::Cpu) => CallError::CpuLimit,
            Some(Violation::Wall) => CallError::Timeout,
            Some(Violation::Memory) => CallError::MemoryLimit,
            Some(Violation::Cancelled) => CallError::Cancelled,
            None => {
                let what = match error.downcast_ref::<wasmtime::Trap>() {
                    Some(trap) => trap.to_string(),
                    None => format!("{error:#}"),
                };
                match &call.panic_message {
                    Some(panic) => CallError::Crashed(format!("{panic} ({what})")),
                    None => CallError::Crashed(what),
                }
            }
        }
    }
}

/// Advances the engine's epoch while guest code may run, until dropped.
///
/// The thread parks while no call is in progress ([`TickerShared::ticking`]
/// counts them), so a host with nothing to do wakes nobody: the app's idle
/// budget allows no timers.
#[derive(Debug)]
pub(crate) struct EpochTicker {
    shared: Arc<TickerShared>,
    thread: Option<JoinHandle<()>>,
}

/// What the ticker thread and the calls share.
#[derive(Debug, Default)]
pub(crate) struct TickerShared {
    state: parking_lot::Mutex<TickerState>,
    wake: parking_lot::Condvar,
    /// Epochs advanced so far.
    ticks: AtomicU64,
}

#[derive(Debug, Default)]
struct TickerState {
    /// Stretches of guest code in progress.
    active: usize,
    stop: bool,
}

impl TickerShared {
    /// Keeps the epoch advancing until the returned guard is dropped.
    pub(crate) fn ticking(self: &Arc<Self>) -> Ticking {
        self.state.lock().active += 1;
        self.wake.notify_one();
        Ticking(self.clone())
    }
}

/// Held around guest code: the epoch advances while any guard lives.
#[derive(Debug)]
pub(crate) struct Ticking(Arc<TickerShared>);

impl Drop for Ticking {
    fn drop(&mut self) {
        let mut state = self.0.state.lock();
        state.active = state.active.saturating_sub(1);
    }
}

impl EpochTicker {
    pub(crate) fn start(engine: Engine) -> Result<EpochTicker, HostError> {
        let shared = Arc::new(TickerShared::default());
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("jf-plugin-epoch".into())
                .spawn(move || {
                    loop {
                        {
                            let mut state = shared.state.lock();
                            while state.active == 0 && !state.stop {
                                shared.wake.wait(&mut state);
                            }
                            if state.stop {
                                return;
                            }
                        }
                        std::thread::sleep(EPOCH_TICK);
                        engine.increment_epoch();
                        shared.ticks.fetch_add(1, Ordering::Relaxed);
                    }
                })?
        };
        Ok(EpochTicker {
            shared,
            thread: Some(thread),
        })
    }

    /// Epochs advanced so far.
    #[cfg(test)]
    fn ticks(&self) -> u64 {
        self.shared.ticks.load(Ordering::Relaxed)
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        self.shared.state.lock().stop = true;
        self.shared.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reading a long list takes CPU in step with its size, and waiting for the request rate is
    /// not the call's own time: both widen a call's budget, and nothing else does.
    #[test]
    fn a_calls_budget_grows_with_what_it_received_and_with_its_pacing() {
        let limits = Limits::default();
        let mut call = CallState::new(Budget::call(&limits));
        let at = |ms: u64| call.started + Duration::from_millis(ms);
        let (fine, late, much_later) = (at(200), at(201), at(10_001));
        assert_eq!(call.check(fine), None);
        assert_eq!(call.check(late), Some(Violation::Cpu));
        call.net.received = 3 * 1024 * 1024;
        assert_eq!(call.check(call.started + Duration::from_millis(500)), None);
        assert_eq!(
            call.check(call.started + Duration::from_millis(501)),
            Some(Violation::Cpu)
        );
        // Ten seconds, whatever was received; more only for the wait.
        call.host_time = Duration::from_secs(12);
        assert_eq!(call.check(much_later), Some(Violation::Wall));
        call.net.paced = Duration::from_secs(1);
        assert_eq!(call.check(much_later), None);
        assert_eq!(
            call.check(call.started + Duration::from_millis(11_001)),
            Some(Violation::Wall)
        );
        // The app's own work is not the call's time either, for its requests too.
        let deadline = call.net.deadline;
        call.give(Duration::from_secs(5));
        call.host_time += Duration::from_secs(5);
        assert_eq!(call.net.deadline, deadline + Duration::from_secs(5));
        assert_eq!(call.check(call.started + Duration::from_millis(16_000)), None);
        assert_eq!(
            call.check(call.started + Duration::from_millis(16_001)),
            Some(Violation::Wall)
        );
    }

    #[test]
    fn the_epoch_ticker_parks_while_no_guest_code_runs() {
        let engine = Engine::new(Config::new().epoch_interruption(true)).unwrap();
        let ticker = EpochTicker::start(engine).unwrap();
        std::thread::sleep(EPOCH_TICK * 8);
        assert_eq!(ticker.ticks(), 0, "an idle host wakes nobody");

        let guard = ticker.shared.ticking();
        let started = Instant::now();
        while ticker.ticks() < 3 {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the epoch must advance while guest code runs"
            );
            std::thread::sleep(EPOCH_TICK);
        }
        drop(guard);
        // Once the last guard is gone the ticker advances at most once more (the tick already in
        // flight, which a busy machine may deliver late) and then parks. Over 50 ticks' time, a
        // ticker that kept running would advance about 50 times; one that parks, at most once.
        let at_drop = ticker.ticks();
        std::thread::sleep(EPOCH_TICK * 50);
        let after = ticker.ticks();
        assert!(
            after <= at_drop + 1,
            "the epoch kept advancing after the last guard went: {at_drop} then {after}"
        );
    }
}
