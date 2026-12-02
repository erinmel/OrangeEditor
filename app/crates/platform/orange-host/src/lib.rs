//! The session an editor, a terminal or a service attaches to.
//!
//! A [`Host`] owns what no single graph does: the installed packages and their registry,
//! the bundled native kernels, a pool of effect workers, and every running graph. Each
//! opened document becomes a *flow*: its own run on its own thread, driven against real
//! time. Flows are independent, so pausing or faulting one never holds another.
//!
//! All control goes through the host by [`FlowId`] and never blocks on a run. What the
//! flows do comes back on one bounded channel of [`HostEvent`]s. This crate has no UI,
//! window or network dependency; a front end is one consumer of this API among several.
// Product code reports failures as typed errors; each remaining panic is a documented
// internal invariant (10, "Panic policy").
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used))]

mod armed;
/// The standard clock, or the browser's where std has none.
pub(crate) mod clock {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) use std::time::{Instant, SystemTime, UNIX_EPOCH};
    #[cfg(target_arch = "wasm32")]
    pub(crate) use web_time::{Instant, SystemTime, UNIX_EPOCH};
}
mod authoring;
mod clip;
mod convert;
mod credentials;
mod declare;
mod documents;
mod draft;
mod edit;
mod effects;
mod flow;
pub use flow::Events;
/// The IDs of the core language nodes, so front ends name them by constant, not text.
pub use orange_model::catalog::intrinsic_id as intrinsic;
pub use orange_model::value::{RGBA_TYPE, parse_rgba_hex, rgba_hex};
mod bundled_hints;
mod flows;
mod graphs;
pub mod i18n;
mod literals;
mod names;
mod organise;
mod packages;
mod persist;
mod port_authority;
pub mod preset;
mod preview;
mod search;
mod services;
mod state;
mod streams;
mod suggest;
mod variables;
mod view;

use clock::{Instant, SystemTime, UNIX_EPOCH};
use effects::Pool;
use flow::{Context, Keep, Query, Shared, Sink};
use graphs::{GraphNode, Graphs};
use orange_bundled::MathPackage;
use orange_compiler::{CompileError, CompileOptions, compile_control_with_effects};
use orange_guest::{GuestAccess, GuestEngine, GuestLoadError, GuestPackage, WithGuests};
use orange_kernel::{
    BindingRequest, EffectBinding, EffectResolver, EntropyBinding, EntropyKernelResolver,
    KernelBinding, PureKernelResolver, ResolveError,
};
use orange_model::catalog::{ProviderDescriptor, RegistryBuilder, RegistrySnapshot};
use orange_model::document::ConnectionDecl;
pub use orange_model::document::{
    ConnectionScope, EventDecl, EventTiming, PortDirection, VarScope,
};
use orange_model::replace::{Replaced, Replacements, replace_definitions};
use orange_model::validation::HostOrigin;
use orange_model::validation::{LeafEffects, ValidationAnalysis};
use orange_model::{GraphDocument, analyze_with_effects, from_json, to_json};
use orange_packages::{
    ArchiveFiles, ArchiveLimits, ArchivePath, DiscardSink, Execution, HOST_API_VERSION,
    MemoryJournal, MemorySink, PackageState, PackageStore, ProviderSlot, read_archive,
};
use orange_runtime::{
    HostInput, InboxError, Run, RunDriver, RunEventSource, Workspace, WorkspaceLimits,
};
use services::Services;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

pub use convert::{Connected, Conversion};
pub use declare::{AdapterInfo, Connection, Declarations, Variable, secret_name};
pub use documents::{
    Bundle, FunctionPackagePreview, MAX_DOCUMENT_BYTES, Publish, Recovery, Requirement,
    autosave_document, discard_autosave, publish_function, read_document, recover_document,
    save_document,
};
pub use draft::{Draft, MAX_UNDO, OpenReport};
pub use edit::{ForEachModeImpact, NEW_WHILE_BOUND, PortEnd, WireEnds, new_document};
pub use flows::ManualPayload;
pub use graphs::{GRAPH_NODE_FORMAT, GRAPH_PROVIDER};
pub use i18n::{Arg, CatalogError, Catalogs, PSEUDO_LANGUAGE, SOURCE_LANGUAGE, canonical_locale};
pub use literals::{InputState, LiteralEditor, PortDetails};
pub use names::{
    MAX_INSPECT_BYTES, MAX_INSPECT_CHARS, Names, describe, inspect, lines, literal, plain, said,
};
pub use orange_guest::{
    Grants, GuestLimits, HEAVY_COMPUTE_FACTOR, HttpClient, HttpRequest, HttpResponse, Reach,
    is_local, is_local_address,
};
pub use orange_kernel::{FaultText, KernelFault};
pub use orange_model::Value;
pub use orange_model::catalog::BUILT_IN_PACKAGE_VERSION;
pub use orange_model::catalog::ReferenceKind;
pub use orange_model::catalog::controls;
pub use orange_model::catalog::{NodeDefinition, PathInput, Presentation, ProviderKey, TextRef};
pub use orange_model::document::DefinitionRef;
pub use orange_model::document::literal::{Literal, LiteralPayload};
pub use orange_model::document::{FieldDecl, LocalTypeDecl, TypeShape, VariantDecl};
pub use orange_model::id::{ConnectionId, EdgeId, PortKey};
pub use orange_model::id::{EventDeclId, GraphId, NodeId, TypeDeclId, TypeExpr, VariableId};
pub use orange_model::validation::{Diagnostic, EditStats, SessionWork, Severity};
pub use orange_packages::{
    About, FeedError, PackageId, PackageKey, PackageManifest, Release, UpdateFeed, UpdateSource,
};
pub use orange_runtime::EffectLease;
pub use orange_runtime::{
    ControlOutcome, RefusedReason, RunError, RunEvent, RunOptions, RunState, StopMode,
};
pub use orange_sdk::{
    AdapterAbout, Call, ConnectionAdapter, EmitError, Emitter, Items, Probe, SERVICE_PROVIDER,
    ServiceNode, ServicePackage, ServiceSource, ServiceStream, Session, SettingChoices,
    SettingField, SettingText, SettingToggle, TARGET, TypeDecl,
};
pub use orange_sdk::{Renew, SECRET_PREFIX, SecretError, SecretStore, is_secret_name};
pub use organise::{CanvasComment, Extraction, GROUP_COLORS, Group};
pub use preview::Previewed;
pub use search::{
    CONCEPTS, Found, Match, SEARCH_LANGUAGES, SearchQuery, SearchRank, UNLISTED, fold_search,
    word_finds,
};
pub use state::StoredVariable;
pub use suggest::{Giver, SpliceSuggestion, Suggestion};
pub use view::{
    AuthoringView, EnumChoice, FailureRoutes, GraphView, MissingPackage, NodeView, PortView,
    TypeChoice, VariadicView, WireView, formula,
};

/// Identifies one flow for the life of its host. Never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FlowId(u64);
impl std::fmt::Display for FlowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Something a flow did, in the order its thread observed it.
#[derive(Debug, Clone)]
pub struct HostEvent {
    pub flow: FlowId,
    pub kind: FlowEvent,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum FlowEvent {
    /// The run entered this state.
    State(RunState),
    /// A control node finished a step.
    Node(RunEvent),
    /// This many node steps happened between two observations and were not kept.
    TraceLost(u64),
    /// The run did not take an input sent to it.
    Refused(RefusedReason),
    /// The run reported an error while being driven.
    Fault(RunError),
    /// Variables whose value differs from the last one reported, with the value now
    /// (`None` while unset). Sent only while the flow is observed; the first one after
    /// observation starts holds every variable the graph uses. Several writes between
    /// two reports appear as the latest value only.
    Variables(Vec<(VariableId, Option<Value>)>),
    /// Output ports whose value differs from the last one reported, with the value now.
    /// Sent only while the flow is observed. A port appears once a node has read it;
    /// constants, faults and outputs nothing reads are not reported, and several values
    /// between two reports appear as the latest only.
    Ports(Vec<(NodeId, PortKey, Value)>),
    /// Continuous outputs whose reading became unavailable.
    PortsCleared(Vec<(NodeId, PortKey)>),
    /// The flow's graph was replaced by an edited version. Events after this come
    /// from the new graph, starting with its state.
    Updated {
        kept_variables: usize,
        reset_variables: usize,
    },
    /// The provider of a live node or of an entry with data inputs did not start, so
    /// the node publishes or fires nothing until its inputs change again.
    SourceRefused { node: NodeId, reason: String },
    /// A running package entry reported a diagnostic without firing.
    SourceFault { node: NodeId, fault: KernelFault },
    /// The flow's thread has ended and its run is disposed. Last event of a flow.
    Finished,
}

/// What a graph asks to open. For a shared connection, settings come from the
/// host's registration. Credential references in these settings are unresolved.
#[derive(Debug, Clone, Copy)]
pub struct ConnectionRequest<'a> {
    pub graph: GraphId,
    pub id: ConnectionId,
    pub adapter: &'a str,
    pub scope: ConnectionScope,
    pub settings: &'a serde_json::Map<String, serde_json::Value>,
}

/// Native service work that a graph asks the host to carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceOperation {
    Effect,
    Entry,
    LiveValue,
}

/// An operation at the service boundary. Inputs are in the provider's declared
/// order and have already been validated by the runtime.
#[derive(Clone, Copy)]
pub struct ServiceRequest<'a> {
    pub graph: GraphId,
    pub node: NodeId,
    pub definition: &'a DefinitionRef,
    pub operation: ServiceOperation,
    pub connection: Option<ConnectionId>,
    pub inputs: &'a [Value],
}

impl std::fmt::Debug for ServiceRequest<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceRequest")
            .field("graph", &self.graph)
            .field("node", &self.node)
            .field("definition", self.definition)
            .field("operation", &self.operation)
            .field("connection", &self.connection)
            .field("input_count", &self.inputs.len())
            .finish()
    }
}

/// Embedding policy for service connections and operations. Keep checks local and
/// cheap. A policy that only authorizes connections refuses all service operations.
pub trait ConnectionAuthorizer: std::fmt::Debug + Send + Sync + 'static {
    fn allows(&self, request: ConnectionRequest<'_>) -> bool;

    fn allows_operation(&self, _request: ServiceRequest<'_>) -> bool {
        false
    }
}

/// Sizes and limits of a host. Defaults suit an interactive session.
///
/// Start from [`HostOptions::default`] and change what the application needs with
/// the `with_*` methods, or assign a field. New options can be added in a minor
/// release without breaking a host, so the struct cannot be built with a literal
/// outside this crate.
///
/// ```
/// let options = orange_host::HostOptions::default()
///     .with_package_dir(Some("packages".into()))
///     .with_base_nodes(true);
/// assert_eq!(options.effect_workers, 4);
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct HostOptions {
    /// Threads that execute work runs hand to the host, kept while idle.
    ///
    /// `0` starts no threads at all: each flow and the work it hands the host run on
    /// the thread that owns the [`Host`], which calls [`Host::pump`] to drive them, as
    /// a game loop or a browser page does once a frame. A host built for the browser
    /// (`wasm32`) always works this way.
    pub effect_workers: usize,
    /// Most such threads at once. While every thread is busy, as when sounds play to
    /// their end or a server is slow, the pool adds threads up to this many so other
    /// nodes still run; threads above [`effect_workers`](Self::effect_workers) end
    /// when idle.
    pub max_effect_workers: usize,
    /// Inputs one flow may have waiting; senders are refused beyond it.
    pub inbox_capacity: usize,
    /// Observations waiting to be read; further ones are counted as dropped, except
    /// lifecycle events, which wait beside the queue (see [`Events`]).
    pub event_capacity: usize,
    /// Work items waiting for a host worker across every flow. Past it, new work fails
    /// at once with `host/Busy` instead of queueing without bound.
    pub max_queued_effects: usize,
    /// Inputs and graph work items one flow handles before observing again.
    pub turn_inputs: usize,
    pub turn_budget: usize,
    pub run: RunOptions,
    pub guest: GuestLimits,
    /// Where installed packages are kept between sessions. With a directory, every
    /// installation is saved there and a host started on it installs them again.
    /// `None` keeps packages for this session only.
    pub package_dir: Option<PathBuf>,
    /// Whether the bundled base nodes (arithmetic, comparison, text and collection
    /// operations) are registered. Without them a document can use only the core
    /// language and what the application and installed packages provide.
    pub base_nodes: bool,
    /// IDs of packages the application leaves out of this host: the base nodes
    /// ([`BASE_PACKAGE`]), service packages and installed packages alike. They are
    /// listed by [`Host::packages`] but cannot be turned on; the user's own choices are
    /// made with [`Host::set_enabled`].
    pub disabled_packages: BTreeSet<String>,
    /// Where packages holding the `files` grant keep their data: each gets the
    /// directory `<plugin_data_dir>/<package ID>` and can name nothing outside it.
    /// `None` leaves that grant with nothing to reach.
    pub plugin_data_dir: Option<PathBuf>,
    /// The network client for packages holding the `http` grant. `None` leaves that
    /// grant with nothing to reach.
    pub plugin_http: Option<Arc<dyn HttpClient>>,
    /// Most bytes each package's data directory may hold, for a package whose
    /// [`PackageAccess::data_quota`] sets none. `None` is no limit.
    pub plugin_data_quota: Option<u64>,
    /// The hosts packages holding the `http` grant may reach, for a package whose
    /// [`PackageAccess::http_hosts`] sets none; a name starting with `.` allows every
    /// host under that domain. `None` allows any host.
    pub plugin_http_hosts: Option<Vec<String>>,
    /// Where connection settings' `credential://<name>` references are read from.
    /// `None` refuses a connection that names a credential.
    pub secrets: Option<Arc<dyn SecretStore>>,
    /// Optional per-graph policy evaluated before opening sessions and operating
    /// native services. Credential and Wasm grants apply independently.
    pub connection_authorizer: Option<Arc<dyn ConnectionAuthorizer>>,
    /// Where variables declared `persistent` are stored. With a directory, a flow's
    /// persistent run variables are saved as they change and a flow opened later on
    /// the same graph starts with them; persistent shared variables likewise. `None`
    /// keeps values for the life of each flow only.
    pub state_dir: Option<PathBuf>,
}
impl Default for HostOptions {
    fn default() -> Self {
        Self {
            effect_workers: 4,
            max_effect_workers: 64,
            inbox_capacity: 1024,
            event_capacity: 4096,
            max_queued_effects: 4096,
            turn_inputs: 64,
            turn_budget: 1024,
            run: RunOptions::default(),
            guest: GuestLimits::default(),
            package_dir: None,
            base_nodes: true,
            disabled_packages: BTreeSet::new(),
            plugin_data_dir: None,
            plugin_http: None,
            plugin_data_quota: None,
            plugin_http_hosts: None,
            secrets: None,
            connection_authorizer: None,
            state_dir: None,
        }
    }
}

/// One `with_<field>` method per option: it replaces that field and returns the options.
macro_rules! host_option_setters {
    ($($setter:ident => $field:ident: $type:ty),+ $(,)?) => {
        impl HostOptions {
            $(
                #[doc = concat!("These options with [`", stringify!($field), "`](Self::", stringify!($field), ") replaced.")]
                #[must_use]
                pub fn $setter(mut self, $field: $type) -> Self {
                    self.$field = $field;
                    self
                }
            )+
        }
    };
}

host_option_setters! {
    with_effect_workers => effect_workers: usize,
    with_max_effect_workers => max_effect_workers: usize,
    with_inbox_capacity => inbox_capacity: usize,
    with_event_capacity => event_capacity: usize,
    with_max_queued_effects => max_queued_effects: usize,
    with_turn_inputs => turn_inputs: usize,
    with_turn_budget => turn_budget: usize,
    with_run => run: RunOptions,
    with_guest => guest: GuestLimits,
    with_package_dir => package_dir: Option<PathBuf>,
    with_base_nodes => base_nodes: bool,
    with_disabled_packages => disabled_packages: BTreeSet<String>,
    with_plugin_data_dir => plugin_data_dir: Option<PathBuf>,
    with_plugin_http => plugin_http: Option<Arc<dyn HttpClient>>,
    with_plugin_data_quota => plugin_data_quota: Option<u64>,
    with_plugin_http_hosts => plugin_http_hosts: Option<Vec<String>>,
    with_secrets => secrets: Option<Arc<dyn SecretStore>>,
    with_connection_authorizer => connection_authorizer: Option<Arc<dyn ConnectionAuthorizer>>,
    with_state_dir => state_dir: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HostError {
    #[error("the host could not start: {0}")]
    Start(String),
    #[error("shared variables: {0}")]
    Workspace(String),
    #[error("the variable could not be set: {0}")]
    Variable(String),
    #[error("stored variables: {0}")]
    State(String),
    #[error("installed packages could not be stored: {0}")]
    Storage(String),
    #[error("the package archive was refused: {0}")]
    Archive(String),
    #[error("the package has no definition file `{0}`")]
    MissingDefinition(String),
    #[error("a package node definition was refused: {0}")]
    Definition(String),
    #[error("the package component was refused: {0}")]
    Guest(#[from] GuestLoadError),
    #[error("the package graph `{0}` was refused: {1}")]
    Graph(String, String),
    #[error("the graphs of package `{0}` have blocking diagnostics")]
    GraphInvalid(String, Vec<Diagnostic>),
    #[error("the package could not be installed: {0}")]
    Install(String),
    #[error("the package could not be removed: {0}")]
    Uninstall(String),
    #[error("the package could not be turned off or on: {0}")]
    Switch(String),
    #[error("the document could not be read: {0}")]
    Document(String),
    #[error("the document has {} blocking diagnostics", .0.len())]
    Invalid(Vec<Diagnostic>),
    #[error("the document could not be compiled: {0}")]
    Compile(#[from] CompileError),
    #[error("the run could not start: {0}")]
    Run(#[from] RunError),
    #[error("connection `{0}` cannot be used: {1}")]
    Connection(String, String),
    #[error("entry node `{0}` cannot be fed: {1}")]
    Source(NodeId, String),
    #[error("no such flow")]
    UnknownFlow,
    #[error("the flow has ended")]
    FlowEnded,
    #[error("the flow's mailbox is full")]
    Busy,
    #[error("the flow declares no such host event")]
    UnknownEvent,
}

/// What a front end needs to offer controls for a flow.
#[derive(Debug, Clone)]
pub struct FlowInfo {
    pub graph: GraphId,
    /// Root manual entries the host can trigger, and whether each takes a payload.
    pub manual_entries: Vec<(NodeId, bool)>,
    /// Declared events the host can raise.
    pub events: Vec<EventDeclId>,
}

/// Code compiled into the host: bundled kernels for pure and entropy nodes, and the
/// service packages' asynchronous nodes.
#[derive(Debug, Clone)]
struct Native(Arc<MathPackage>, Services);
impl PureKernelResolver for Native {
    fn resolve_binding(&self, request: &BindingRequest<'_>) -> Result<KernelBinding, ResolveError> {
        self.0.resolve_binding(request)
    }
}
impl EntropyKernelResolver for Native {
    fn resolve_entropy_binding(
        &self,
        request: &BindingRequest<'_>,
    ) -> Result<EntropyBinding, ResolveError> {
        self.0.resolve_entropy_binding(request)
    }
}
impl EffectResolver for Native {
    fn resolve_effect(&self, request: &BindingRequest<'_>) -> Result<EffectBinding, ResolveError> {
        self.1.resolve(request)
    }
}

/// Validates a document with what the host knows about package nodes used inside
/// functions: none of them writes a graph variable. Package code, whether a component
/// or a native service, has no access to a run's variables, so this is a fact about the
/// execution boundary, not a claim taken from the package.
fn analyzed(document: &GraphDocument, registry: &RegistrySnapshot) -> ValidationAnalysis {
    analyze_with_effects(document, registry, draft::leaf_effects(document))
}

/// Sessions by connection, with the declaration each was opened from.
type Opened = BTreeMap<ConnectionId, (ConnectionDecl, Arc<dyn Session>)>;
/// An entry to start: its node, its source, the session it names and its settings.
type Feed = (
    NodeId,
    DefinitionRef,
    Arc<dyn ServiceSource>,
    Option<Arc<dyn Session>>,
    orange_model::document::ConfigValue,
);

fn sessions_of(opened: &Opened) -> BTreeMap<ConnectionId, Arc<dyn Session>> {
    opened
        .iter()
        .map(|(id, (_, session))| (*id, Arc::clone(session)))
        .collect()
}

/// A saved document without its layout and edit counter: equal texts mean the two
/// documents run identically.
fn semantic(json: &str) -> Result<String, HostError> {
    let mut saved: serde_json::Value =
        serde_json::from_str(json).map_err(|error| HostError::Document(error.to_string()))?;
    if let Some(root) = saved.as_object_mut() {
        let _ = root.remove("editor");
        let _ = root.remove("revision");
    }
    Ok(saved.to_string())
}

/// A document ready to run.
struct Prepared {
    document: GraphDocument,
    packages: graphs::PackageVersions,
    registry: Arc<RegistrySnapshot>,
    plan: Arc<orange_compiler::ControlPlan>,
    opened: Opened,
    feeds: Vec<Feed>,
    /// Live nodes and entries with data inputs, armed on the flow's thread.
    armables: Vec<armed::Armable>,
    manual_entries: Vec<(NodeId, bool)>,
    semantic: String,
}

/// What [`Host::update`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Updated {
    /// `false` when the edit changed nothing that runs; the flow was not touched.
    pub changed: bool,
    /// Run variables that kept their value.
    pub kept_variables: usize,
    /// Run variables that are new or changed type and started from their initial value.
    pub reset_variables: usize,
}

/// What the user lets one installed package's code reach: its grants and its own
/// limits. It is kept with the package between sessions, and
/// [`Host::set_access`] changes or revokes it. Flows opened afterwards use the new
/// access; running flows keep the instances they started with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageAccess {
    /// Capabilities the user approved; never more than the package asks for.
    pub grants: Grants,
    /// The hosts its `http` grant may reach (a name starting with `.` allows every host
    /// under that domain). `None` uses [`HostOptions::plugin_http_hosts`]. Local
    /// addresses reached through `http-local` are not limited by it.
    pub http_hosts: Option<Vec<String>>,
    /// Most bytes its data directory may hold. `None` uses
    /// [`HostOptions::plugin_data_quota`].
    pub data_quota: Option<u64>,
}

impl From<Grants> for PackageAccess {
    fn from(grants: Grants) -> Self {
        Self {
            grants,
            ..Self::default()
        }
    }
}

/// The grants a manifest's `permissions` section asks for: a list of `"log"`,
/// `"files"`, `"http"`, `"http-local"`, `"compute"` and `"websocket"`. No section asks
/// for nothing.
fn asked(manifest: &PackageManifest) -> Result<Grants, HostError> {
    let refused = || {
        HostError::Install(
            "`permissions` must be a list of `log`, `files`, `http`, `http-local`, `compute` and `websocket`"
                .to_owned(),
        )
    };
    let mut grants = Grants::default();
    let Some(section) = manifest.permissions() else {
        return Ok(grants);
    };
    for permission in section.as_array().ok_or_else(refused)? {
        if !permission.as_str().is_some_and(|name| grants.grant(name)) {
            return Err(refused());
        }
    }
    Ok(grants)
}

/// A connection the host holds for every document that declares its ID as shared.
struct SharedConnection {
    adapter: String,
    settings: serde_json::Map<String, serde_json::Value>,
    /// Opened when the first flow needs it, then the same session for all of them.
    session: Option<Arc<dyn Session>>,
}
/// Settings are left out: they are the user's and may name private hosts.
impl std::fmt::Debug for SharedConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedConnection")
            .field("adapter", &self.adapter)
            .field("open", &self.session.is_some())
            .finish_non_exhaustive()
    }
}

struct Flow {
    info: FlowInfo,
    packages: graphs::PackageVersions,
    manual_types: BTreeMap<NodeId, TypeExpr>,
    manual_registry: Arc<RegistrySnapshot>,
    manual_generation: Arc<()>,
    inbox: orange_runtime::RunInbox,
    sources: BTreeMap<EventDeclId, RunEventSource>,
    shared: Arc<Shared>,
    worker: flow::Worker,
    /// Guards of the running service sources; dropping them stops the sources.
    feeds: Vec<flows::ActiveFeed>,
    /// The connections this flow holds, with the declarations they were opened from.
    opened: Opened,
    /// The saved document without layout, to tell a real edit from a moved node.
    semantic: String,
}
impl std::fmt::Debug for Flow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flow")
            .field("info", &self.info)
            .field("feeds", &self.feeds.len())
            .finish_non_exhaustive()
    }
}
impl Flow {
    fn enqueue_query(&self, query: Query, capacity: usize) -> Result<(), HostError> {
        let mut pending = self
            .shared
            .queries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let queries = pending.as_mut().ok_or(HostError::FlowEnded)?;
        if queries.len() >= capacity.max(1) {
            return Err(HostError::Busy);
        }
        queries.push_back(query);
        drop(pending);
        self.wake();
        Ok(())
    }

    fn wake(&self) {
        self.worker.wake();
    }

    /// Whether the host's owner steps this flow, instead of its own thread.
    fn inline(&self) -> bool {
        matches!(self.worker, flow::Worker::Inline(_))
    }

    /// The answer to a query this flow was given. An inline flow has answered by now
    /// or will not.
    fn answer<T>(&self, answer: &std::sync::mpsc::Receiver<T>) -> Result<T, ()> {
        if self.inline() {
            return answer.try_recv().map_err(drop);
        }
        answer.recv().map_err(drop)
    }
}

/// One node a document can use, as [`Host::nodes`] lists it.
#[derive(Debug, Clone, Copy)]
pub struct NodeInfo<'a> {
    /// Identity, kind and ports.
    pub definition: &'a NodeDefinition,
    /// Label, description and category from the node's definition file. `None` for
    /// core and bundled nodes, whose text comes from the host application's catalogue.
    pub presentation: Option<&'a Presentation>,
    /// The implementation a newly placed node binds to. `None` for core nodes, which
    /// the language implements, and for a definition nothing implements.
    pub provider: Option<&'a ProviderKey>,
}
impl NodeInfo<'_> {
    /// The complete static port contract, or `None` when declarations or
    /// configuration determine the ports.
    pub fn declared_ports(&self) -> Option<&[orange_model::document::PortDescriptor]> {
        match &self.definition.ports {
            orange_model::catalog::Ports::Declared(ports) => Some(ports),
            _ => None,
        }
    }

    /// The names and directions of fixed ports visible before a node is placed.
    /// Configuration-dependent ports are resolved for the placement preview.
    pub fn declared_port_names(&self) -> impl Iterator<Item = (&str, bool)> {
        let ports = self.declared_ports().unwrap_or_default();
        ports.iter().map(|port| {
            (
                port.port_id.as_str(),
                port.direction == PortDirection::Input,
            )
        })
    }

    /// The node's name in the default language: its definition file's label, or a name
    /// made from its ID (`core/set-variable` is "Set variable") when it has none.
    pub fn label(&self) -> Cow<'_, str> {
        match self.presentation.and_then(|shown| shown.label.as_ref()) {
            Some(label) => Cow::Borrowed(label.fallback.as_str()),
            None => {
                let id = self.definition.definition.id.as_str();
                match short_label(id) {
                    Some(label) => Cow::Borrowed(label),
                    None => Cow::Owned(words(id.rsplit('/').next().unwrap_or(id))),
                }
            }
        }
    }
    /// Other words a person may search for this node by in English, such as `integer`
    /// for Int, from the built-in search words. [`Host::search_nodes`] also uses the
    /// active language's words and any added ones.
    pub fn aliases(&self) -> Vec<String> {
        Catalogs::built_in().aliases(SOURCE_LANGUAGE, self.definition.definition.id.as_str())
    }
    /// The palette category in the default language: its definition file's category,
    /// "Triggers" for entries with no explicit category, or one made from its namespace.
    pub fn category(&self) -> Cow<'_, str> {
        match self.presentation.and_then(|shown| shown.category.as_ref()) {
            Some(category) => Cow::Borrowed(category.fallback.as_str()),
            None if self.definition.kind == orange_model::document::NodeKind::Entry => {
                Cow::Borrowed("Triggers")
            }
            None => {
                let id = self.definition.definition.id.as_str();
                let namespace = id.split('/').next().unwrap_or(id);
                Cow::Owned(words(namespace.rsplit('.').next().unwrap_or(namespace)))
            }
        }
    }
}
/// ID under which [`Host::packages`] lists the bundled base nodes (arithmetic,
/// comparison, text, collection and JSON operations). They are core: always on unless
/// the application leaves them out.
pub const BASE_PACKAGE: &str = "org.orange.base";

/// The host's own clock nodes, registered with the base nodes and core like them.
const CLOCK_PACKAGE: &str = "org.orange.clock";

/// Whether package `id` is core: part of every host, never turned off by the user.
fn is_core(id: &str) -> bool {
    id == BASE_PACKAGE || id == CLOCK_PACKAGE
}

/// Where a package of a host comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackageKind {
    /// The bundled base nodes.
    Base,
    /// A native service package: compiled into the application or loaded from a
    /// plugin library when it started.
    Native,
    /// A package installed from an archive.
    Installed,
}

/// One package of a host, as [`Host::packages`] lists it.
#[derive(Debug, Clone, Copy)]
pub struct PackageInfo<'a> {
    pub id: &'a str,
    pub version: &'a str,
    pub kind: PackageKind,
    /// Whether the package is in use now: new documents can use its nodes.
    pub active: bool,
    /// Whether the package is turned on: neither turned off with [`Host::set_enabled`]
    /// nor left out by the application ([`HostOptions::disabled_packages`]).
    pub enabled: bool,
    /// Whether [`Host::set_enabled`] can turn the package off and on. Core packages
    /// ([`BASE_PACKAGE`] and the host's clock nodes) and packages the application
    /// leaves out cannot be switched.
    pub switchable: bool,
    /// The manifest of an installed package: its `about` text, its `update` source,
    /// its nodes and its digest. `None` for other kinds, and for an installed package
    /// whose archive could not be read.
    pub manifest: Option<&'a PackageManifest>,
    name: Option<&'a str>,
    description: Option<&'a str>,
    update: Option<&'a UpdateSource>,
}
impl<'a> PackageInfo<'a> {
    /// Where newer versions of the package are announced, when it says so.
    pub fn update(&self) -> Option<&'a UpdateSource> {
        self.update
            .or_else(|| self.manifest.and_then(PackageManifest::update))
    }
    /// A display name, when the package gives one.
    pub fn name(&self) -> Option<&'a str> {
        self.name
            .or_else(|| self.manifest.and_then(|manifest| manifest.about().name()))
    }
    /// One paragraph on what the package adds, when it says so.
    pub fn description(&self) -> Option<&'a str> {
        self.description.or_else(|| {
            self.manifest
                .and_then(|manifest| manifest.about().description())
        })
    }
}

/// A base or native package of this host.
#[derive(Debug)]
struct BuiltIn {
    id: String,
    version: String,
    kind: PackageKind,
    active: bool,
    name: Option<String>,
    description: Option<String>,
    update: Option<UpdateSource>,
    /// A native package's provider, withdrawn from the registry while it is off; `None`
    /// for the base nodes and for a package the application leaves out.
    provider: Option<ProviderDescriptor>,
    /// A native package's connection adapters, by kind.
    adapters: Vec<(String, Arc<dyn ConnectionAdapter>)>,
}

/// An installed package that is turned off: its files and grants are kept, and its
/// archive installs it again when it is turned on.
#[derive(Debug)]
struct Inactive {
    id: String,
    version: String,
    manifest: Option<PackageManifest>,
    /// The archive bytes, or why they could not be read.
    archive: Result<Arc<[u8]>, String>,
}

/// `set-variable` as "Set variable".
fn words(slug: &str) -> String {
    let mut text = slug.replace(['-', '_'], " ");
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

/// See the crate documentation.
#[derive(Debug)]
pub struct Host {
    options: HostOptions,
    native: Native,
    engine: GuestEngine,
    guests: Vec<GuestPackage>,
    graphs: Graphs,
    adapters: BTreeMap<String, Arc<dyn ConnectionAdapter>>,
    credential_approvals: Mutex<BTreeSet<String>>,
    /// The node search's setting words per node, built once per language and registry.
    search_index: Mutex<search::SearchIndex>,
    shared: BTreeMap<ConnectionId, SharedConnection>,
    store: PackageStore<MemoryJournal>,
    presentations: BTreeMap<DefinitionRef, Presentation>,
    /// Older definitions that a package's nodes replace; applied when a document opens.
    replacements: Replacements,
    /// Registries with the types of recently seen documents, oldest first.
    local_registries: Mutex<Vec<LocalRegistry>>,
    /// The words the node search finds nodes by.
    catalogs: Catalogs,
    not_restored: Vec<(String, HostError)>,
    /// What the user lets each installed package reach, by package ID and version.
    access: BTreeMap<(String, String), PackageAccess>,
    /// The base nodes and each service package the application was started with.
    built_in: Vec<BuiltIn>,
    /// IDs of the packages the user turned off, saved in the package directory.
    disabled: BTreeSet<String>,
    /// Installed packages that are turned off or left out by the application.
    inactive: Vec<Inactive>,
    /// The archive of each active installed package, by ID and version: what turning
    /// it on again after it was turned off installs.
    archives: BTreeMap<(String, String), Arc<[u8]>>,
    /// The shared variables, in declaration order.
    shared_variables: Vec<VariableId>,
    space: Arc<flow::Space>,
    pool: Pool,
    sink: Sink,
    clock: Instant,
    flows: BTreeMap<FlowId, Flow>,
    next_flow: u64,
    /// Made at the first preview.
    preview: Option<preview::Engine>,
}

/// Documents with their own types whose registries [`Host::registry_for`] keeps.
const LOCAL_REGISTRIES: usize = 8;

/// A registry made for one set of document types over one package registry.
#[derive(Debug)]
struct LocalRegistry {
    base: u64,
    types: Vec<LocalTypeDecl>,
    registry: Arc<RegistrySnapshot>,
}

/// Registers one declared type of package `id` in a registry being built. A type the
/// registry already has with the same schema is left as it is.
pub(crate) fn register_type(
    types: &mut orange_model::types::TypeRegistryBuilder,
    id: &str,
    declaration: &TypeDecl,
) -> Result<(), String> {
    use orange_model::type_term::TypeTerm;
    use orange_model::value::literal_codec::{
        EnumSchema, FieldSchema, RecordSchema, VariantSchema,
    };
    let (TypeDecl::Record { name, .. } | TypeDecl::Enum { name, .. }) = declaration;
    let refused = |what: &str| format!("package {id}: type `{name}`: {what}");
    let term = |ty: &str| {
        ty.parse()
            .ok()
            .and_then(|expr| TypeTerm::parse(&expr).ok())
            .ok_or_else(|| refused(&format!("`{ty}` is not a type")))
    };
    let ty = format!("{id}/{name}@1")
        .parse()
        .map_err(|_| refused("the name is not valid"))?;
    let registered = match declaration {
        TypeDecl::Record { fields, .. } => {
            let fields = fields
                .iter()
                .map(|(field_id, ty, optional)| {
                    Ok(FieldSchema {
                        field_id: field_id.clone(),
                        ty: term(ty)?,
                        optional: *optional,
                    })
                })
                .collect::<Result<_, String>>()?;
            types.ensure_record(id, &ty, RecordSchema { fields })
        }
        TypeDecl::Enum { variants, .. } => {
            let variants = variants
                .iter()
                .map(|(variant_id, payload)| {
                    Ok(VariantSchema {
                        variant_id: variant_id.clone(),
                        payload: payload.as_deref().map(term).transpose()?,
                    })
                })
                .collect::<Result<_, String>>()?;
            types.ensure_enum(id, &ty, EnumSchema { variants })
        }
    };
    registered.map_err(|error| refused(&error.to_string()))
}

/// The type registry with the types the active service packages declare; `None` when
/// they declare none and the core registry serves.
fn package_types(
    packages: &[ServicePackage],
    disabled: &BTreeSet<String>,
) -> Result<Option<orange_model::types::TypeRegistry>, String> {
    let mut types = orange_model::types::TypeRegistryBuilder::core();
    let mut any = false;
    for package in packages {
        if disabled.contains(package.id()) {
            continue;
        }
        let mut declared = Vec::new();
        for declaration in package.types() {
            let (TypeDecl::Record { name, .. } | TypeDecl::Enum { name, .. }) = declaration;
            if declared.contains(&name) {
                return Err(format!(
                    "package {}: type `{name}` is declared twice",
                    package.id()
                ));
            }
            declared.push(name);
            register_type(&mut types, package.id(), declaration)?;
            any = true;
        }
    }
    if !any {
        return Ok(None);
    }
    types
        .build()
        .map(Some)
        .map_err(|error| format!("package types: {error}"))
}

/// A stable identity for code compiled into this host at a package version, in the form
/// package digests use. Graphs lock it with the version, so it must not change while the
/// version stays the same.
fn built_in_digest(what: &str, version: &str) -> String {
    let hash = Sha256::digest(format!("{what}@{version}").as_bytes());
    format!("sha256:{}", hex(&hash))
}

/// Lowercase hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn wall_ns() -> Option<i64> {
    let nanos = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i128::try_from(elapsed.as_nanos()).ok()?,
        Err(before) => -i128::try_from(before.duration().as_nanos()).ok()?,
    };
    i64::try_from(nanos).ok()
}

#[derive(Debug)]
struct UtcTimestamp;

impl ServiceNode for UtcTimestamp {
    fn run(&self, _call: &Call<'_>) -> Result<Vec<Value>, KernelFault> {
        wall_ns()
            .map(|now| vec![Value::Timestamp(now)])
            .ok_or(KernelFault {
                code: "org.orange.clock/OutOfRange".into(),
                message_key: "core/kernel-out-of-range".into(),
                message: "The host clock is outside the timestamp range.",
            })
    }
}

impl Host {
    /// Starts a host with the core language and the bundled base nodes registered and no
    /// flows. The receiver carries every flow's events; dropping it only stops
    /// observation.
    pub fn new(options: HostOptions) -> Result<(Self, Events), HostError> {
        Self::with_services(options, Vec::new())
    }

    /// Like [`Host::new`], with native service packages built into the application:
    /// their nodes are registered beside the bundled ones and their connection
    /// adapters become available to documents. A package whose ID is disabled
    /// ([`HostOptions::disabled_packages`], [`Host::set_enabled`]) is listed by
    /// [`Host::packages`] and otherwise left out.
    pub fn with_services(
        options: HostOptions,
        mut packages: Vec<ServicePackage>,
    ) -> Result<(Self, Events), HostError> {
        let start = |error: &dyn std::fmt::Display| HostError::Start(error.to_string());
        if options.base_nodes {
            let definition =
                orange_sdk::Definition::node("org.orange.clock", "utc-timestamp", "UTC Timestamp")
                    .category("time", "Time")
                    .description("Reads the host clock and returns the current UTC timestamp.")
                    .output("timestamp", "core/timestamp@1")
                    .build();
            packages.push(
                ServicePackage::new("org.orange.clock", BUILT_IN_PACKAGE_VERSION)
                    .node(&definition, UtcTimestamp)
                    .map_err(|error| start(&error))?,
            );
        }
        let math = MathPackage::new(built_in_digest("orange-bundled", BUILT_IN_PACKAGE_VERSION))
            .map_err(|e| start(&e))?;
        let origin = HostOrigin::new(
            env!("CARGO_PKG_VERSION"),
            built_in_digest("orange-host", BUILT_IN_PACKAGE_VERSION),
        )
        .map_err(|e| start(&e))?;
        let saved = match &options.package_dir {
            Some(directory) => persist::load(directory).map_err(HostError::Storage)?,
            None => Vec::new(),
        };
        // What the user turned off. Core packages are always on, whatever an older
        // list says.
        let mut disabled = BTreeSet::new();
        if let Some(directory) = &options.package_dir {
            disabled.extend(persist::disabled(directory).map_err(HostError::Storage)?);
        }
        disabled.retain(|id| !is_core(id));
        let left_out = &options.disabled_packages;
        let mut builder = RegistryBuilder::core(origin);
        if let Some(types) = package_types(&packages, left_out).map_err(HostError::Start)? {
            builder = builder.types(Arc::new(types));
        }
        let base_nodes = options.base_nodes && !left_out.contains(BASE_PACKAGE);
        if base_nodes {
            builder = math.register(builder).map_err(|e| start(&e))?;
        }
        let mut services = Services::default();
        let mut built_in = vec![BuiltIn {
            id: BASE_PACKAGE.to_owned(),
            version: BUILT_IN_PACKAGE_VERSION.to_owned(),
            kind: PackageKind::Base,
            active: base_nodes,
            name: Some("Base nodes".to_owned()),
            description: Some(
                "Arithmetic, comparison, text, collection, JSON, color and time operations."
                    .to_owned(),
            ),
            update: None,
            provider: None,
            adapters: Vec::new(),
        }];
        let mut adapters = BTreeMap::new();
        let mut presentations = BTreeMap::new();
        let mut replacements = Replacements::new();
        // Each package's own text in other languages, beside the host's.
        let mut catalogs = Catalogs::built_in().clone();
        for package in &packages {
            let left_out = left_out.contains(package.id());
            // A package the user turned off is registered without its provider, so
            // turning it on publishes the provider again.
            let on = !left_out && !disabled.contains(package.id());
            let mut native = BuiltIn {
                id: package.id().to_owned(),
                version: package.version().to_owned(),
                kind: PackageKind::Native,
                active: on,
                name: package.name().map(str::to_owned),
                description: package.description().map(str::to_owned),
                // A source that breaks the manifest rules is not offered.
                update: package
                    .update_source()
                    .and_then(|(feed, key)| UpdateSource::new(feed, None, key).ok()),
                provider: None,
                adapters: package
                    .adapters()
                    .iter()
                    .map(|(kind, adapter)| (kind.clone(), Arc::clone(adapter)))
                    .collect(),
            };
            if left_out {
                native.adapters.clear();
                built_in.push(native);
                continue;
            }
            presentations.extend(package.presentations().iter().cloned());
            for (locale, catalog) in package.catalogs() {
                catalogs.add(locale, catalog).map_err(|e| {
                    start(&format!("package {} text in {locale}: {e}", package.id()))
                })?;
            }
            for replacement in package.replacements() {
                replacements
                    .add(replacement.clone())
                    .map_err(|e| start(&e))?;
            }
            let key = ProviderKey {
                package: package.id().to_owned(),
                version: package.version().to_owned(),
                content_digest: built_in_digest(package.id(), package.version()),
                id: SERVICE_PROVIDER.to_owned(),
            };
            let mut provider = ProviderDescriptor {
                key: key.clone(),
                implements: Default::default(),
                specializations: Default::default(),
            };
            let definitions = package
                .nodes()
                .iter()
                .map(|(definition, _)| definition)
                .chain(package.sources().iter().map(|(definition, _)| definition))
                .chain(package.lives().iter().map(|(definition, _)| definition));
            for definition in definitions {
                let _ = provider
                    .implements
                    .insert((definition.definition.clone(), definition.config_version));
                let _ = provider
                    .specializations
                    .insert(definition.definition.clone(), vec![Default::default()]);
                builder = builder.definition(definition.clone());
                if on {
                    builder =
                        builder.new_binding_default(definition.definition.clone(), key.clone());
                }
            }
            if on {
                builder = builder.provider(provider.clone());
                for (kind, adapter) in &native.adapters {
                    let _ = adapters.insert(kind.clone(), Arc::clone(adapter));
                }
            }
            native.provider = Some(provider);
            built_in.push(native);
            services.add(&key, package);
        }
        let base = builder.build().map_err(|e| start(&e))?;
        // A newly placed node needs a provider to bind to. Built-in nodes that have
        // one implementation and no choice yet get it, so a front end can place them.
        let mut defaults = RegistryBuilder::from_snapshot(&base);
        let mut chosen = BTreeSet::new();
        for provider in base.providers() {
            for (definition, _) in &provider.implements {
                if base.new_binding_default(definition).is_none()
                    && chosen.insert(definition.clone())
                {
                    defaults =
                        defaults.new_binding_default(definition.clone(), provider.key.clone());
                }
            }
        }
        let base = defaults.build().map_err(|e| start(&e))?;
        let engine = GuestEngine::new(options.guest).map_err(|e| start(&e))?;
        let pool = Pool::new(
            options.effect_workers,
            options.max_effect_workers,
            options.max_queued_effects,
        )
        .map_err(|e| start(&e))?;
        let (events, observer) = sync_channel(options.event_capacity.max(1));
        let overflow = Arc::new(Mutex::new(VecDeque::new()));
        let observer = Events {
            queue: observer,
            overflow: Arc::clone(&overflow),
        };
        // A made-up language for checking layouts, from every English catalogue.
        if cfg!(debug_assertions) {
            catalogs.add_pseudo();
        }
        // The bundled definitions' own control hints; a package's presentation wins.
        for (definition, shown) in bundled_hints::presentations(&base) {
            let _ = presentations.entry(definition).or_insert(shown);
        }
        let host = Self {
            native: Native(Arc::new(math), services),
            adapters,
            credential_approvals: Mutex::default(),
            search_index: Mutex::default(),
            shared: BTreeMap::new(),
            engine,
            guests: Vec::new(),
            graphs: Graphs::new(),
            store: PackageStore::new(base, HOST_API_VERSION, MemoryJournal::new()),
            presentations,
            replacements,
            local_registries: Mutex::new(Vec::new()),
            catalogs,
            not_restored: Vec::new(),
            access: BTreeMap::new(),
            built_in,
            disabled,
            inactive: Vec::new(),
            archives: BTreeMap::new(),
            shared_variables: Vec::new(),
            space: Arc::default(),
            pool,
            sink: Sink {
                events,
                dropped: Arc::new(AtomicU64::new(0)),
                overflow: Arc::clone(&overflow),
            },
            clock: Instant::now(),
            flows: BTreeMap::new(),
            next_flow: 1,
            preview: None,
            options,
        };
        let mut host = host;
        for package in saved {
            if let Some((id, version)) = &package.key
                && (host.disabled.contains(id) || host.options.disabled_packages.contains(id))
            {
                let archive = package.archive.map(Arc::<[u8]>::from);
                let manifest = archive
                    .as_ref()
                    .ok()
                    .and_then(|archive| packages::read_manifest(archive).ok());
                let _ = host
                    .access
                    .insert((id.clone(), version.clone()), package.access);
                host.inactive.push(Inactive {
                    id: id.clone(),
                    version: version.clone(),
                    manifest,
                    archive,
                });
                continue;
            }
            let installed = package
                .archive
                .map_err(HostError::Storage)
                .and_then(|archive| host.install_archive(&archive, &package.access, None));
            if let Err(error) = installed {
                host.not_restored.push((package.file, error));
            }
        }
        Ok((host, observer))
    }

    /// Gives every document that declares connection `id` as shared the same session.
    /// The settings stay in the host and are never written into a document. Replacing a
    /// shared connection affects flows opened afterwards; running flows keep theirs.
    pub fn share_connection(
        &mut self,
        id: ConnectionId,
        adapter: impl Into<String>,
        settings: serde_json::Map<String, serde_json::Value>,
    ) -> Result<(), HostError> {
        let adapter = adapter.into();
        if !self.adapters.contains_key(&adapter) {
            return Err(HostError::Connection(
                id.to_string(),
                format!("no adapter `{adapter}` is available"),
            ));
        }
        let _ = self.shared.insert(
            id,
            SharedConnection {
                adapter,
                settings,
                session: None,
            },
        );
        Ok(())
    }

    /// Opens connections named by the document's nodes, keeping unchanged graph
    /// sessions from `previous`. An unused draft profile can stay incomplete.
    fn sessions(
        &mut self,
        document: &GraphDocument,
        registry: &RegistrySnapshot,
        previous: Option<&Opened>,
    ) -> Result<Opened, HostError> {
        let mut sessions = BTreeMap::new();
        let used: BTreeSet<ConnectionId> = document
            .bodies()
            .flat_map(|body| body.nodes.values())
            .filter(|node| {
                registry
                    .definition(&node.definition)
                    .is_some_and(|definition| {
                        definition
                            .references
                            .iter()
                            .any(|field| field.kind == ReferenceKind::Connection)
                    })
            })
            .filter_map(|node| node.config.get("connection")?.as_str()?.parse().ok())
            .collect();
        for decl in document
            .connections()
            .values()
            .filter(|decl| used.contains(&decl.id))
        {
            let refused = |reason: String| HostError::Connection(decl.name.clone(), reason);
            let adapter = self
                .adapters
                .get(&decl.adapter)
                .ok_or_else(|| refused(format!("no adapter `{}` is available", decl.adapter)))?;
            if let Some(policy) = &self.options.connection_authorizer {
                let settings = match decl.scope {
                    ConnectionScope::Graph => &decl.settings,
                    ConnectionScope::Shared => {
                        &self
                            .shared
                            .get(&decl.id)
                            .ok_or_else(|| {
                                refused("the host shares no connection with this ID".into())
                            })?
                            .settings
                    }
                };
                let allowed = effects::guard(|| {
                    policy.allows(ConnectionRequest {
                        graph: document.graph_id(),
                        id: decl.id,
                        adapter: &decl.adapter,
                        scope: decl.scope,
                        settings,
                    })
                })
                .unwrap_or(false);
                if !allowed {
                    return Err(refused(
                        "the host denied the graph's connection request".into(),
                    ));
                }
            }
            let session = match decl.scope {
                ConnectionScope::Graph => match previous.and_then(|opened| opened.get(&decl.id)) {
                    Some((before, session)) if before == decl => Arc::clone(session),
                    _ => {
                        self.check_connection_credentials(
                            document.graph_id(),
                            decl,
                            adapter.as_ref(),
                        )
                        .map_err(refused)?;
                        credentials::open_session(
                            self.options.secrets.as_ref(),
                            adapter.as_ref(),
                            &decl.settings,
                        )
                        .map_err(refused)?
                    }
                },
                ConnectionScope::Shared => {
                    let shared = self.shared.get_mut(&decl.id).ok_or_else(|| {
                        refused("the host shares no connection with this ID".into())
                    })?;
                    if shared.adapter != decl.adapter {
                        return Err(refused(format!(
                            "the shared connection uses adapter `{}`",
                            shared.adapter
                        )));
                    }
                    match &shared.session {
                        Some(session) => Arc::clone(session),
                        None => {
                            let session = credentials::open_session(
                                self.options.secrets.as_ref(),
                                adapter.as_ref(),
                                &shared.settings,
                            )
                            .map_err(refused)?;
                            shared.session = Some(Arc::clone(&session));
                            session
                        }
                    }
                }
            };
            let _ = sessions.insert(decl.id, (decl.clone(), session));
        }
        Ok(sessions)
    }

    /// The registry new documents are checked and compiled against.
    pub fn registry(&self) -> &Arc<RegistrySnapshot> {
        self.store.current()
    }

    /// The registry `document` is checked, compiled and run against: [`Host::registry`]
    /// with the record and enum types the document declares itself (12 §6.5). The same
    /// types give the same snapshot back, so kept analyses stay current.
    pub fn registry_for(&self, document: &GraphDocument) -> Arc<RegistrySnapshot> {
        let base = self.store.current();
        if document.types().is_empty() {
            return Arc::clone(base);
        }
        let mut kept = self
            .local_registries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        kept.retain(|entry| entry.base == base.generation());
        let same = |entry: &&LocalRegistry| entry.types.iter().eq(document.types().values());
        if let Some(entry) = kept.iter().find(same) {
            return Arc::clone(&entry.registry);
        }
        let registry = orange_model::local_types::with_document_types(base, document);
        if kept.len() >= LOCAL_REGISTRIES {
            let _ = kept.remove(0);
        }
        kept.push(LocalRegistry {
            base: base.generation(),
            types: document.types().values().cloned().collect(),
            registry: Arc::clone(&registry),
        });
        registry
    }

    /// Observations that found the event channel full and were discarded.
    pub fn events_dropped(&self) -> u64 {
        self.sink.dropped.load(Ordering::Relaxed)
    }

    /// Decodes a saved document and links the graph-implemented package nodes it uses.
    fn linked(&self, json: &str) -> Result<GraphDocument, HostError> {
        self.link_document(Self::decode_document(json)?)
            .map(|(document, _)| document)
    }

    fn decode_document(json: &str) -> Result<GraphDocument, HostError> {
        from_json(json).map_err(|error| HostError::Document(error.to_string()))
    }

    fn link_document(
        &self,
        mut linked: GraphDocument,
    ) -> Result<(GraphDocument, graphs::PackageVersions), HostError> {
        let document = |error: &dyn std::fmt::Display| HostError::Document(error.to_string());
        let packages = if self.graphs.is_empty() {
            graphs::PackageVersions::new()
        } else {
            let admitted = to_json(&linked).map_err(|error| document(&error))?;
            let mut saved = serde_json::from_str(&admitted).map_err(|error| document(&error))?;
            let packages = graphs::link(&mut saved, &self.graphs, admitted.len())
                .map_err(HostError::Document)?;
            linked = Self::decode_document(&saved.to_string())?;
            packages
        };
        let _ = self.replace_definitions(&mut linked)?;
        Ok((linked, packages))
    }

    /// Rebuilds the nodes of `document` whose definitions a package replaced and this
    /// host no longer has (12 §6.4).
    fn replace_definitions(
        &self,
        document: &mut GraphDocument,
    ) -> Result<Vec<Replaced>, HostError> {
        replace_definitions(document, self.store.current(), &self.replacements)
            .map_err(|error| HostError::Document(error.to_string()))
    }

    /// The packages a document is locked to and whether this host has each one: what an
    /// import shows before anything is opened. A document with a requirement that is
    /// not available still loads and saves; it does not open as a flow until the
    /// package is installed.
    pub fn requirements(&self, json: &str) -> Result<Vec<Requirement>, HostError> {
        let document = from_json(json).map_err(|error| HostError::Document(error.to_string()))?;
        let registry = self.store.current();
        Ok(document
            .package_lock()
            .iter()
            .map(|entry| Requirement {
                package: entry.id.clone(),
                version: entry.version.clone(),
                content_digest: entry.content_digest.clone(),
                available: registry.providers().any(|provider| {
                    provider.key.package == entry.id
                        && provider.key.version == entry.version
                        && provider.key.content_digest == entry.content_digest
                }),
            })
            .collect())
    }

    /// Builds a bundle of a document and the stored archives of the packages it is
    /// locked to, to hand to someone else. The second value lists the requirements
    /// whose archive this host does not hold (a native package, or a package installed
    /// without [`HostOptions::package_dir`]); the receiver needs those separately.
    pub fn export(&self, json: &str) -> Result<(Bundle, Vec<Requirement>), HostError> {
        let requirements = self.requirements(json)?;
        let saved = match &self.options.package_dir {
            Some(directory) => persist::load(directory).map_err(HostError::Storage)?,
            None => Vec::new(),
        };
        let (mut packages, mut missing) = (Vec::new(), Vec::new());
        for requirement in requirements {
            let archive = saved.iter().find_map(|package| {
                let (id, version) = package.key.as_ref()?;
                (*id == requirement.package && *version == requirement.version)
                    .then(|| package.archive.as_ref().ok().cloned())
                    .flatten()
            });
            match archive {
                Some(archive) => packages.push(archive),
                None => missing.push(requirement),
            }
        }
        let bundle = Bundle {
            document: json.to_owned(),
            packages,
        };
        Ok((bundle, missing))
    }

    /// Checks a document against the current registry without running it. An empty
    /// list means [`Host::open`] would accept it as far as validation goes.
    pub fn check(&self, json: &str) -> Result<Vec<Diagnostic>, HostError> {
        self.check_diagnostics(json, false)
    }

    fn check_diagnostics(
        &self,
        json: &str,
        include_advisories: bool,
    ) -> Result<Vec<Diagnostic>, HostError> {
        let document = self.linked(json)?;
        let registry = self.registry_for(&document);
        let analysis = analyzed(&document, &registry);
        if !include_advisories && analysis.is_ready_for_lowering(&document, &registry) {
            Ok(Vec::new())
        } else {
            Ok(analysis.report().diagnostics.clone())
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        for flow in self.flows.values_mut() {
            flow.feeds.clear();
            flow.shared.closing.store(true, Ordering::Relaxed);
            flow.wake();
        }
        for flow in self.flows.values_mut() {
            flow.worker.join();
        }
    }
}

/// Identity of the throwaway document a package's graphs are validated in.
const SCRATCH_GRAPH: &str = "00000000-0000-4000-8000-000000000000";

/// Builds a `.orangeplug` archive from a manifest and the package's other files, given
/// as archive paths and contents. The manifest's content digest is computed and filled
/// in, and the result is verified as an installer would before it is returned.
pub fn pack(manifest: &[u8], files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, HostError> {
    let refused = |error: &dyn std::fmt::Display| HostError::Archive(error.to_string());
    let mut manifest: serde_json::Value =
        serde_json::from_slice(manifest).map_err(|e| refused(&e))?;
    let mut entries = Vec::with_capacity(files.len());
    for (path, bytes) in files {
        let path: ArchivePath = path.parse().map_err(|e| refused(&e))?;
        entries.push((path, &bytes[..]));
    }
    let entries = ArchiveFiles::new(entries).map_err(|e| refused(&e))?;
    let encode =
        |manifest: &serde_json::Value| serde_json::to_vec(manifest).map_err(|e| refused(&e));
    manifest["integrity"] =
        serde_json::json!({"algorithm": "sha256", "content_digest": "0".repeat(64)});
    let digest = entries
        .content_digest(&encode(&manifest)?)
        .map_err(|e| refused(&e))?;
    manifest["integrity"]["content_digest"] =
        serde_json::json!(digest.strip_prefix("sha256:").unwrap_or(&digest));
    let archive = entries.encode(&encode(&manifest)?);
    let _ = read_archive(&archive[..], &ArchiveLimits::default(), &mut DiscardSink)
        .map_err(|e| refused(&e))?;
    Ok(archive)
}

/// Decodes connection settings from the text of a JSON object, for callers that hold
/// them in a file. Anything but an object is refused.
pub fn settings_from_json(
    text: &[u8],
) -> Result<serde_json::Map<String, serde_json::Value>, HostError> {
    serde_json::from_slice(text)
        .map_err(|error| HostError::Connection("settings".into(), error.to_string()))
}

/// The short names the value nodes go by, as in most node editors.
fn short_label(id: &str) -> Option<&'static str> {
    Some(match id {
        intrinsic::WHOLE_NUMBER => "Int",
        intrinsic::NUMBER => "Float",
        intrinsic::TRUE_OR_FALSE => "Bool",
        intrinsic::TEXT => "Text",
        intrinsic::ON_WATCH => "When",
        intrinsic::RISING_EDGE => "Rising Edge",
        intrinsic::FALLING_EDGE => "Falling Edge",
        intrinsic::CHANGE_BEYOND_TOLERANCE => "When Value Changes Enough",
        intrinsic::INCREMENT_COUNTER => "Increment Counter",
        intrinsic::DECREMENT_COUNTER => "Decrement Counter",
        "org.orange.json/parse" => "Parse JSON",
        _ => return None,
    })
}

/// Sends one package request: method, URL, headers, body, the largest response body,
/// and which resolved addresses it may connect to. Returns the status, the headers in
/// the order received and the body. `orange_net::fetch_parts` is one.
pub type HttpTransport = fn(
    &str,
    &str,
    &[(String, String)],
    &[u8],
    u64,
    fn(std::net::IpAddr) -> bool,
) -> Result<HttpParts, String>;

/// A response as an [`HttpTransport`] returns it: status, headers, body.
pub type HttpParts = (u16, Vec<(String, String)>, Vec<u8>);

/// The network client of installed packages that hold the `http` or `http-local`
/// grant, over the transport an application supplies. The plugin engine has already
/// checked the URL; the transport connects only to addresses the request's [`Reach`]
/// allows, so a public name cannot lead an `http` request into the local network.
#[derive(Debug, Clone, Copy)]
pub struct PluginHttp(pub HttpTransport);

impl HttpClient for PluginHttp {
    fn send(&self, request: &HttpRequest, reach: Reach) -> Result<HttpResponse, String> {
        let connect_to: fn(std::net::IpAddr) -> bool = match reach {
            Reach::Local => |address| Reach::Local.allows(address),
            Reach::Internet if request.url.starts_with("https://") => {
                |address| Reach::Internet.allows(address)
            }
            Reach::Internet => return Err("plain HTTP reaches only local addresses".into()),
        };
        let limit = u64::try_from(request.max_response_bytes).unwrap_or(u64::MAX);
        let Self(transport) = *self;
        transport(
            &request.method,
            &request.url,
            &request.headers,
            &request.body,
            limit,
            connect_to,
        )
        .map(|(status, headers, body)| HttpResponse {
            status,
            headers,
            body,
        })
    }
}
