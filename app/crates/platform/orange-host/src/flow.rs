//! One running graph: a thread that owns the run and is the only code that touches it.
//!
//! Everything else reaches the run through its bounded mailbox or through a read-only
//! query the thread executes between turns, so a run needs no lock and two flows never
//! wait on each other. A host without threads, as in a browser, drives the same
//! [`Driving`] steps itself: see [`Inline`].
use crate::clock::Instant;
use crate::effects::Pool;
use crate::services::ServiceEffect;
use crate::state::{self, Kept};
use crate::{FlowEvent, FlowId, HostEvent};
use orange_compiler::ControlPlan;
use orange_guest::{GuestCancellation, guest_effect};
use orange_kernel::{FaultText, KernelFault};
use orange_model::GraphDocument;
use orange_model::Value;
use orange_model::catalog::RegistrySnapshot;
use orange_model::document::{EventScope, VarScope};
use orange_model::id::{ConnectionId, EventDeclId, VariableId};
use orange_runtime::{
    EffectLease, EffectRequest, HostInput, InboxError, Refused, Run, RunDriver, RunError,
    RunEventSource, RunInbox, RunOptions, RunState, SourceOptions, StopMode,
};
use orange_runtime::{
    PortValues, Workspace, WorkspaceBus, WorkspaceBusError, WorkspaceDelivery, WorkspaceQueue,
    WorkspaceSnapshot,
};
use orange_sdk::{Call, Session};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvError, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, Thread};
use std::time::Duration;

/// Longest sleep of an idle flow. Every sender wakes the thread, so this bounds only
/// the cost of a wake-up lost to a bug, not responsiveness.
const IDLE: Duration = Duration::from_secs(1);
/// Poll interval while guest work is running, to forward lease cancellation to it.
const WATCH: Duration = Duration::from_millis(5);
/// Wall time a closing flow gets to finish its stop before its thread leaves anyway.
const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// Work applied between turns. Returns whether it may have scheduled graph work.
pub(crate) type Query = Box<dyn FnOnce(&mut Run) -> bool + Send>;

/// State a flow's thread shares with the host handle.
pub(crate) struct Shared {
    pub state: Mutex<RunState>,
    /// `None` once the thread has ended; queries are then refused instead of lost.
    pub queries: Mutex<Option<VecDeque<Query>>>,
    pub closing: AtomicBool,
    /// Whether variable values are reported as they change.
    pub observed: AtomicBool,
    /// An edited document waiting to replace the running one.
    pub swap: Mutex<Option<Swap>>,
}
impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("state", &self.state)
            .field("closing", &self.closing)
            .finish_non_exhaustive()
    }
}

/// The variables every flow of a host can share. Writes are applied one at a time
/// under the lock, in the order flows reach it; each flow then takes the new values
/// at its next turn.
#[derive(Default)]
pub(crate) struct Space {
    /// Where the persistent shared variables are stored, and which they are.
    pub keep: Mutex<Option<Keep>>,
    /// `None` until the application declares the shared variables.
    pub workspace: Mutex<Option<Workspace>>,
    /// Carries workspace events between flows. `None` until the declaration names one.
    /// Each flow that dispatches or listens to them pumps with it held, so their turns
    /// take it one at a time; flows without workspace events never touch it.
    pub bus: Mutex<Option<WorkspaceBus>>,
    /// Counts committed writes, so a flow can tell it is behind without the lock.
    pub version: AtomicU64,
    /// Threads to wake after a write.
    pub flows: Mutex<BTreeMap<FlowId, Thread>>,
}
impl std::fmt::Debug for Space {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Space")
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}
impl Space {
    pub(crate) fn snapshot(&self) -> Option<WorkspaceSnapshot> {
        self.workspace
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(Workspace::snapshot)
    }
    /// Stores the persistent shared variables as they are now.
    pub(crate) fn store(&self) -> Result<(), String> {
        let keep = self.keep.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(keep) = keep.as_ref() else {
            return Ok(());
        };
        let Some(snapshot) = self.snapshot() else {
            return Ok(());
        };
        let now = state::snapshot(&keep.variables, keep.registry.types(), |id| {
            snapshot.get(id).ok().flatten()
        });
        state::save(&keep.directory, &keep.name, &now)
    }
    /// Wakes every flow, after a write the host itself made.
    pub(crate) fn wake_all(&self) {
        let flows = self.flows.lock().unwrap_or_else(PoisonError::into_inner);
        for thread in flows.values() {
            thread.unpark();
        }
    }
    fn wake_others(&self, me: FlowId) {
        let flows = self.flows.lock().unwrap_or_else(PoisonError::into_inner);
        for (flow, thread) in flows.iter() {
            if *flow != me {
                thread.unpark();
            }
        }
    }
}

/// Whether the graph reads or writes a shared variable, or dispatches or listens to a
/// workspace event: either way it runs against the host's workspace.
pub(crate) fn uses_space(plan: &ControlPlan) -> bool {
    plan.variables()
        .iter()
        .any(|cell| cell.scope() == VarScope::Workspace)
        || uses_workspace_events(plan)
}

/// Whether the graph dispatches or listens to an event other flows share.
pub(crate) fn uses_workspace_events(plan: &ControlPlan) -> bool {
    plan.events()
        .iter()
        .any(|event| event.scope() == EventScope::Workspace)
}

/// Joins a new run to the host's workspace bus when its graph uses workspace events.
pub(crate) fn attach_bus(space: &Space, run: &mut Run, plan: &ControlPlan) -> Result<(), String> {
    if !uses_workspace_events(plan) {
        return Ok(());
    }
    let mut bus = space.bus.lock().unwrap_or_else(PoisonError::into_inner);
    let bus = bus
        .as_mut()
        .ok_or("the document uses workspace events and none are declared")?;
    run.attach_workspace_bus(bus, WorkspaceQueue::default())
        .map_err(|error| format!("the document's workspace events do not match: {error}"))
}

/// Admits what other flows dispatched to this one since its last turn. A delivery the
/// run cannot take yet (its queue is full) waits in `held` for the next turn; one it
/// can never take (it stopped, or the endpoint closed) is dropped.
fn ingest_deliveries(run: &mut Run, bus: &mut WorkspaceBus, held: &mut Option<WorkspaceDelivery>) {
    loop {
        let delivery = match held.take() {
            Some(delivery) => delivery,
            None => match run.take_workspace_delivery(bus) {
                Ok(Some(delivery)) => delivery,
                Ok(None) | Err(_) => return,
            },
        };
        if let Err(refused) = run.ingest_workspace(delivery) {
            if refused.error == WorkspaceBusError::Limit {
                *held = Some(refused.delivery);
            }
            return;
        }
    }
}

/// A compiled replacement for a flow's graph, applied by the flow's own thread.
pub(crate) struct Swap {
    pub plan: Arc<ControlPlan>,
    pub document: GraphDocument,
    pub registry: Arc<RegistrySnapshot>,
    pub options: RunOptions,
    pub inbox_capacity: usize,
    pub sessions: BTreeMap<ConnectionId, Arc<dyn Session>>,
    pub keep: Option<Keep>,
    pub armables: Vec<crate::armed::Armable>,
    pub feeds: Vec<crate::Feed>,
    pub reply: Sender<Result<Swapped, crate::HostError>>,
}

/// What the host needs to reach the replacement run.
pub(crate) struct Swapped {
    pub inbox: RunInbox,
    pub sources: BTreeMap<EventDeclId, RunEventSource>,
    pub kept: usize,
    pub reset: usize,
    pub feeds: Vec<crate::flows::ActiveFeed>,
}

/// Registers a host source for every event the run opens to the host.
pub(crate) fn event_sources(
    driver: &mut RunDriver,
    plan: &ControlPlan,
) -> BTreeMap<EventDeclId, RunEventSource> {
    let mut sources = BTreeMap::new();
    for event in plan.events() {
        // Events the run does not open to the host are simply not offered.
        if let Ok(source) = driver.register_source(event.id(), SourceOptions::default()) {
            let _ = sources.insert(event.id(), source);
        }
    }
    sources
}

/// Replaces the flow's run with one compiled from an edited document.
///
/// The new run is started first, with the value of every run variable whose identity and
/// type are unchanged; only then is the old run stopped. If the new run cannot start,
/// the old one is untouched and keeps running.
fn replace(
    driver: &mut RunDriver,
    cx: &mut Context,
    mut swap: Swap,
) -> Result<Swapped, crate::HostError> {
    if let Some(keep) = &mut swap.keep {
        keep.acquire(cx.keep.as_ref())?;
    }
    let old = driver.run();
    let mut values = BTreeMap::new();
    let (mut kept, mut reset) = (0, 0);
    for cell in swap.plan.variables() {
        if cell.scope() != VarScope::Run {
            continue;
        }
        let unchanged = cx.plan.variables().iter().any(|before| {
            before.id() == cell.id() && before.scope() == VarScope::Run && before.ty() == cell.ty()
        });
        if unchanged {
            kept += 1;
            // An unset variable takes the new document's initial value, if it has one.
            if let Some(value) = old.variable(cell.id()) {
                let _ = values.insert(cell.id(), Some(value.clone()));
            }
        } else {
            reset += 1;
        }
    }
    let paused = old.state() == RunState::Paused;
    let snapshot = if uses_space(&swap.plan) {
        Some(cx.space.snapshot().ok_or(RunError::InvalidState)?)
    } else {
        None
    };
    let mut run = match &snapshot {
        Some(snapshot) => Run::start_in_workspace_with_variables(
            Arc::clone(&swap.plan),
            &swap.document,
            &swap.registry,
            0,
            swap.options,
            snapshot,
            &values,
        )?,
        None => Run::start_with_variables(
            Arc::clone(&swap.plan),
            &swap.document,
            &swap.registry,
            0,
            swap.options,
            &values,
        )?,
    };
    attach_bus(&cx.space, &mut run, &swap.plan).map_err(crate::HostError::Workspace)?;
    if paused {
        run.pause()?;
    }
    let now = u64::try_from(cx.clock.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let (mut next, inbox) = RunDriver::new(run, swap.inbox_capacity, now);
    let sources = event_sources(&mut next, &swap.plan);
    let feeds = crate::Host::stage_feeds(
        &cx.sink,
        cx.id,
        &cx.shared,
        &inbox,
        &thread::current(),
        swap.feeds,
        &cx.gate,
    )?;
    crate::effects::guard(|| {
        for session in swap.sessions.values() {
            session.start();
        }
    })
    .map_err(|fault| crate::HostError::Start(fault.message.to_string()))?;

    // Retire the old run: cancel what it was doing and let its cleanup finish. Its
    // On Stop entries do not run, because the graph is being edited, not stopped.
    let mut old = std::mem::replace(driver, next).into_run();
    let _ = old.request_stop(StopMode::Immediate);
    for _ in 0..64 {
        if terminal(old.state()) {
            break;
        }
        match old.pump(cx.turn_budget) {
            Ok(progress) if progress.ready => {}
            Ok(_) => {
                // Nothing runnable: let its cleanup deadline pass.
                let later = old.now().saturating_add(1_000_000_000);
                if old.advance_to(later).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = old.dispose();

    cx.inbox = inbox.clone();
    cx.armed.replace(swap.armables);
    cx.sessions = swap.sessions;
    cx.plan = swap.plan;
    cx.keep = swap.keep;
    for feed in &feeds {
        feed.activate();
    }
    Ok(Swapped {
        inbox,
        sources,
        kept,
        reset,
        feeds,
    })
}

/// Bounded observation delivery. A slow observer cannot block a producer on
/// queue capacity. Lifecycle events can use a bounded overflow list.
#[derive(Debug, Clone)]
pub(crate) struct Sink {
    pub events: SyncSender<HostEvent>,
    pub dropped: Arc<AtomicU64>,
    pub overflow: Arc<Mutex<VecDeque<HostEvent>>>,
}

/// Most lifecycle events waiting beside a full queue.
pub(crate) const MAX_OVERFLOW: usize = 1024;

/// Whether an observer must see this event even when it reads slowly.
fn lifecycle(kind: &FlowEvent) -> bool {
    matches!(
        kind,
        FlowEvent::State(_)
            | FlowEvent::Fault(_)
            | FlowEvent::Refused(_)
            | FlowEvent::Updated { .. }
            | FlowEvent::SourceRefused { .. }
            | FlowEvent::SourceFault { .. }
            | FlowEvent::Finished
    )
}

impl Sink {
    pub(crate) fn send(&self, flow: FlowId, kind: FlowEvent) {
        let _ = self.offer(flow, kind);
    }

    fn offer(&self, flow: FlowId, kind: FlowEvent) -> bool {
        let mut overflow = self.overflow.lock().unwrap_or_else(PoisonError::into_inner);
        let event = if overflow.is_empty() {
            match self.events.try_send(HostEvent { flow, kind }) {
                Ok(()) | Err(std::sync::mpsc::TrySendError::Disconnected(_)) => return true,
                Err(std::sync::mpsc::TrySendError::Full(event)) => event,
            }
        } else {
            HostEvent { flow, kind }
        };
        if lifecycle(&event.kind) {
            // Reserve the oldest replaceable notification for the end of a flow.
            if overflow.len() == MAX_OVERFLOW
                && matches!(event.kind, FlowEvent::Finished)
                && let Some(position) = overflow
                    .iter()
                    .position(|held| !matches!(held.kind, FlowEvent::Finished))
            {
                let _ = overflow.remove(position);
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
            if overflow.len() < MAX_OVERFLOW {
                overflow.push_back(event);
                return true;
            }
        }
        let _ = self.dropped.fetch_add(1, Ordering::Relaxed);
        false
    }
}

/// Ordered best-effort observations. Lifecycle notifications can use a bounded
/// overflow queue. Query `Host::state` for authoritative terminal state.
#[derive(Debug)]
pub struct Events {
    pub(crate) queue: Receiver<HostEvent>,
    pub(crate) overflow: Arc<Mutex<VecDeque<HostEvent>>>,
}

impl From<Receiver<HostEvent>> for Events {
    /// Events read from a plain channel, with nothing waiting beside it: for an
    /// application or test that feeds an observer itself.
    fn from(queue: Receiver<HostEvent>) -> Self {
        Self {
            queue,
            overflow: Arc::default(),
        }
    }
}

impl Events {
    fn waiting(&self) -> Option<HostEvent> {
        self.overflow
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
    }

    /// The next event if there is one now.
    pub fn try_recv(&self) -> Result<HostEvent, TryRecvError> {
        let mut overflow = self.overflow.lock().unwrap_or_else(PoisonError::into_inner);
        match self.queue.try_recv() {
            Ok(event) => Ok(event),
            Err(error) => overflow.pop_front().ok_or(error),
        }
    }

    /// The next event, waiting at most `timeout` for one.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<HostEvent, RecvTimeoutError> {
        match self.try_recv() {
            Ok(event) => return Ok(event),
            Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
            Err(TryRecvError::Empty) => {}
        }
        match self.queue.recv_timeout(timeout) {
            Ok(event) => Ok(event),
            Err(error) => self.waiting().ok_or(error),
        }
    }

    /// Every event there is now, without waiting.
    pub fn try_iter(&self) -> impl Iterator<Item = HostEvent> + '_ {
        std::iter::from_fn(|| self.try_recv().ok())
    }

    /// The next event, waiting for one.
    pub fn recv(&self) -> Result<HostEvent, RecvError> {
        match self.try_recv() {
            Ok(event) => Ok(event),
            Err(TryRecvError::Disconnected) => Err(RecvError),
            Err(TryRecvError::Empty) => self.queue.recv(),
        }
    }
}

/// The run variables a flow stores as they change, and where.
#[derive(Debug, Clone)]
pub(crate) struct Keep {
    pub directory: PathBuf,
    /// The file name: the graph's ID.
    pub name: String,
    pub variables: Vec<Kept>,
    pub registry: Arc<RegistrySnapshot>,
    pub lock: Option<Arc<std::fs::File>>,
}

impl Keep {
    pub(crate) fn acquire(&mut self, previous: Option<&Self>) -> Result<(), crate::HostError> {
        if let Some(previous) = previous
            && previous.directory == self.directory
            && previous.name == self.name
            && let Some(lock) = &previous.lock
        {
            self.lock = Some(Arc::clone(lock));
            return Ok(());
        }
        let lock = state::lock(&self.directory, &self.name).map_err(crate::HostError::State)?;
        self.lock = Some(Arc::new(lock));
        Ok(())
    }
}

pub(crate) struct Context {
    pub gate: crate::services::Gate,
    pub keep: Option<Keep>,
    pub id: FlowId,
    pub shared: Arc<Shared>,
    pub sink: Sink,
    pub pool: Pool,
    pub inbox: RunInbox,
    pub plan: Arc<ControlPlan>,
    pub sessions: BTreeMap<ConnectionId, Arc<dyn Session>>,
    pub space: Arc<Space>,
    pub clock: Instant,
    pub turn_inputs: usize,
    pub turn_budget: usize,
    /// Live nodes and entries with data inputs, armed with what the run evaluates.
    pub armed: crate::armed::Armed,
}

fn terminal(state: RunState) -> bool {
    matches!(
        state,
        RunState::Faulted | RunState::Stopped | RunState::Disposed
    )
}

const UNAVAILABLE: KernelFault = KernelFault {
    code: FaultText::Static("host/EffectUnavailable"),
    message_key: FaultText::Static("host/effect-unavailable"),
    message: "No host service runs this effect.",
};

/// The host already has as much work waiting as it holds.
pub(crate) const BUSY: KernelFault = KernelFault {
    code: FaultText::Static("host/Busy"),
    message_key: FaultText::Static("host/busy"),
    message: "The host has too much work waiting; try again.",
};

const DENIED: KernelFault = KernelFault {
    code: FaultText::Static("host/ServiceDenied"),
    message_key: FaultText::Static("host/service-denied"),
    message: "The host denied this service operation.",
};

const NO_CONNECTION: KernelFault = KernelFault {
    code: FaultText::Static("host/ConnectionUnavailable"),
    message_key: FaultText::Static("host/connection-unavailable"),
    message: "The node names a connection this flow has not opened.",
};

/// Hands a finished effect back to its run. The mailbox is bounded, so a full one is
/// waited on: an effect result is never dropped while its flow is alive. Called from
/// worker threads only; the flow is woken first so it makes room.
fn deliver(inbox: &RunInbox, input: HostInput, flow: &Thread) {
    match inbox.send(input) {
        Ok(()) => {}
        Err(InboxError::Closed(_)) => return,
        // The flow runs on this thread and cannot make room while its job waits.
        Err(InboxError::Full(input)) if crate::effects::in_inline_job() => {
            LATE.with_borrow_mut(|late| late.push((inbox.clone(), input)));
            return;
        }
        Err(InboxError::Full(input)) => {
            flow.unpark();
            if inbox.send_waiting(input).is_err() {
                return;
            }
        }
    }
    flow.unpark();
}

fn start_sources(cx: &mut Context, thread: &Thread, run_id: u64) {
    for (node, reason) in cx.armed.start(run_id, &cx.inbox, thread, (&cx.sink, cx.id)) {
        cx.sink
            .send(cx.id, FlowEvent::SourceRefused { node, reason });
    }
}

/// What drives a flow: its own thread, or the host's owner a step at a time.
pub(crate) enum Worker {
    Thread(thread::JoinHandle<()>),
    Inline(Box<Mutex<Inline>>),
    /// The thread has been joined, or the inline flow closed.
    Gone,
}

impl Worker {
    /// Starts the flow: on its own thread, or, when the host's effect pool has no
    /// threads, as a flow the host's owner steps. `ready` is called with the thread
    /// that will drive it before it takes its first turn; the flow never starts if it
    /// fails.
    pub(crate) fn start(
        driver: RunDriver,
        cx: Context,
        ready: impl FnOnce(&Thread) -> Result<(), crate::HostError>,
    ) -> Result<(Self, Thread), crate::HostError> {
        if cx.pool.is_inline() {
            let me = thread::current();
            ready(&me)?;
            let inline = Inline::new(driver, cx);
            return Ok((Self::Inline(Box::new(Mutex::new(inline))), me));
        }
        let id = cx.id;
        let (launch, launched) = std::sync::mpsc::channel();
        let handle = thread::Builder::new()
            .name(format!("orange-flow-{id}"))
            .spawn(move || {
                if launched.recv().is_ok() {
                    drive(driver, cx);
                }
            })
            .map_err(|error| crate::HostError::Start(error.to_string()))?;
        let me = handle.thread().clone();
        if let Err(error) = ready(&me) {
            // The flow has not pumped On Start or any queued input.
            drop(launch);
            let _ = handle.join();
            return Err(error);
        }
        launch.send(()).map_err(|_| crate::HostError::FlowEnded)?;
        Ok((Self::Thread(handle), me))
    }

    /// Whether the flow is still being driven.
    pub(crate) fn running(&self) -> bool {
        match self {
            Self::Thread(handle) => !handle.is_finished(),
            Self::Inline(inline) => !lock(inline).is_finished(),
            Self::Gone => false,
        }
    }

    /// Tells the flow it has work: a thread is woken; an inline flow is stepped until
    /// it has done it.
    pub(crate) fn wake(&self) {
        match self {
            Self::Thread(handle) => handle.thread().unpark(),
            Self::Inline(inline) => lock(inline).settle(),
            Self::Gone => {}
        }
    }

    /// One step of an inline flow; `None` for a flow on its own thread or one that
    /// has ended.
    pub(crate) fn step(&self) -> Option<Step> {
        match self {
            Self::Inline(inline) => lock(inline).step(),
            Self::Thread(_) | Self::Gone => None,
        }
    }

    /// Waits for a closing flow to end.
    pub(crate) fn join(&mut self) {
        match std::mem::replace(self, Self::Gone) {
            Self::Thread(handle) => {
                let _ = handle.join();
            }
            Self::Inline(inline) => inline
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner)
                .close(),
            Self::Gone => {}
        }
    }
}

fn lock(inline: &Mutex<Inline>) -> std::sync::MutexGuard<'_, Inline> {
    inline.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a flow's driver needs next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Work is ready: step again at once.
    Again,
    /// Nothing is ready for this long, unless something wakes the flow sooner.
    Wait(Duration),
    /// The flow has ended; [`Driving::finish`] releases it.
    Done { interrupted: bool },
}

/// Sends the end of a flow whose driver panicked.
fn interrupted(shared: &Shared, sink: &Sink, id: FlowId) {
    shared.closing.store(true, Ordering::Release);
    finish_requests(shared);
    *shared.state.lock().unwrap_or_else(PoisonError::into_inner) = RunState::Faulted;
    sink.send(id, FlowEvent::Fault(RunError::Interrupted));
    sink.send(id, FlowEvent::State(RunState::Faulted));
    sink.send(id, FlowEvent::Finished);
}

/// Drives a flow on its own thread until it ends.
pub(crate) fn drive(driver: RunDriver, cx: Context) {
    let shared = Arc::clone(&cx.shared);
    let sink = cx.sink.clone();
    let id = cx.id;
    let ran = crate::effects::guard(|| {
        let mut driving = Driving::new(driver, cx, thread::current());
        loop {
            match driving.step() {
                Step::Again => {}
                Step::Wait(wait) => thread::park_timeout(wait),
                Step::Done { interrupted } => return driving.finish(interrupted),
            }
        }
    });
    if ran.is_err() {
        interrupted(&shared, &sink, id);
    }
}

/// A flow driven by whoever owns the host, a step at a time: in a browser there are
/// no threads, so the page steps every flow between frames.
pub(crate) struct Inline {
    driving: Option<Driving>,
    shared: Arc<Shared>,
    sink: Sink,
    id: FlowId,
}

impl Inline {
    pub(crate) fn new(driver: RunDriver, cx: Context) -> Self {
        let (shared, sink, id) = (Arc::clone(&cx.shared), cx.sink.clone(), cx.id);
        Self {
            driving: Some(Driving::new(driver, cx, thread::current())),
            shared,
            sink,
            id,
        }
    }

    /// Whether the flow has ended.
    pub(crate) fn is_finished(&self) -> bool {
        self.driving.is_none()
    }

    /// Takes one step; `None` once the flow has ended.
    pub(crate) fn step(&mut self) -> Option<Step> {
        let driving = self.driving.as_mut()?;
        retry_late();
        match crate::effects::guard(|| driving.step()) {
            Ok(Step::Done { interrupted }) => {
                if let Some(driving) = self.driving.take()
                    && crate::effects::guard(|| driving.finish(interrupted)).is_err()
                {
                    interrupted_end(self);
                }
                Some(Step::Done { interrupted })
            }
            Ok(step) => Some(step),
            Err(_) => {
                self.driving = None;
                interrupted_end(self);
                Some(Step::Done { interrupted: true })
            }
        }
    }

    /// Steps until nothing is ready now, so what the host asked of the flow is done.
    pub(crate) fn settle(&mut self) {
        for _ in 0..SETTLE_STEPS {
            if self.step() != Some(Step::Again) {
                return;
            }
        }
    }

    /// Ends the flow: it was asked to close, and nothing waits for it to finish
    /// stopping, because nothing else can run while it does.
    pub(crate) fn close(&mut self) {
        for _ in 0..SETTLE_STEPS {
            match self.step() {
                Some(Step::Again) => {}
                None | Some(Step::Done { .. }) => return,
                Some(Step::Wait(_)) => break,
            }
        }
        if let Some(driving) = self.driving.take()
            && crate::effects::guard(|| driving.finish(false)).is_err()
        {
            interrupted_end(self);
        }
    }
}

fn interrupted_end(inline: &Inline) {
    interrupted(&inline.shared, &inline.sink, inline.id);
}

/// Most steps an inline flow takes to settle, so a graph that never rests cannot
/// hold the page.
const SETTLE_STEPS: usize = 256;

std::thread_local! {
    /// Effect results that found their flow's mailbox full while every flow is driven
    /// on this thread, which therefore cannot wait for room: they are sent again
    /// before each step.
    static LATE: std::cell::RefCell<Vec<(RunInbox, HostInput)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn retry_late() {
    let late = LATE.with_borrow_mut(std::mem::take);
    for (inbox, input) in late {
        if let Err(InboxError::Full(input)) = inbox.send(input) {
            LATE.with_borrow_mut(|late| late.push((inbox, input)));
        }
    }
}

/// One flow's run and everything its driver remembers between steps.
pub(crate) struct Driving {
    driver: RunDriver,
    cx: Context,
    me: Thread,
    trace_cursor: orange_runtime::TraceCursor,
    last_state: Option<RunState>,
    guest_work: Vec<(EffectLease, GuestCancellation)>,
    errors: u8,
    closing_since: Option<Instant>,
    /// The count of shared writes this flow's run has been given.
    space_seen: u64,
    /// A workspace event this flow's run could not admit yet.
    held_delivery: Option<WorkspaceDelivery>,
    /// The value of each variable as last reported to the observer.
    reported: BTreeMap<VariableId, Option<Value>>,
    /// The persistent variables as last stored. `None` until the first comparison, so
    /// the values a flow starts with are stored once.
    stored: Option<Vec<Option<Value>>>,
    /// Whether this flow wrote a shared variable since the shared ones were stored.
    shared_dirty: bool,
    /// The value of each output port as last reported to the observer.
    ports: PortValues,
}

impl Driving {
    fn new(driver: RunDriver, mut cx: Context, me: Thread) -> Self {
        start_sources(&mut cx, &me, driver.run().id());
        Self {
            space_seen: cx.space.version.load(Ordering::Acquire),
            driver,
            cx,
            me,
            trace_cursor: orange_runtime::TraceCursor::default(),
            last_state: None,
            guest_work: Vec::new(),
            errors: 0,
            closing_since: None,
            held_delivery: None,
            reported: BTreeMap::new(),
            stored: None,
            shared_dirty: false,
            ports: PortValues::new(),
        }
    }

    /// One turn of the run, with everything the host does around it.
    #[allow(clippy::too_many_lines, reason = "one turn, in the order it happens")]
    fn step(&mut self) -> Step {
        let Self {
            driver,
            cx,
            me,
            trace_cursor,
            last_state,
            guest_work,
            errors,
            closing_since,
            space_seen,
            held_delivery,
            reported,
            stored,
            shared_dirty,
            ports,
        } = self;
        let me = &*me;
        if closing_since.is_none() && cx.shared.closing.load(Ordering::Relaxed) {
            *closing_since = Some(Instant::now());
            let _ = driver.run_mut().request_stop(StopMode::Immediate);
        }
        let pending = cx
            .shared
            .swap
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(swap) = pending {
            let reply = swap.reply.clone();
            let same_checkpoint = match (&cx.keep, &swap.keep) {
                (None, None) => true,
                (Some(old), Some(new)) => {
                    old.variables == new.variables
                        && Arc::ptr_eq(old.registry.types(), new.registry.types())
                }
                _ => false,
            };
            let outcome = replace(driver, cx, swap);
            if let Ok(swapped) = &outcome {
                // Work issued by the old run has nowhere to return to.
                for (_, cancellation) in guest_work.drain(..) {
                    cancellation.cancel();
                }
                *trace_cursor = orange_runtime::TraceCursor::default();
                *last_state = None;
                reported.clear();
                ports.clear();
                // The new plan may retain different variables with the same values.
                if !same_checkpoint {
                    *stored = None;
                }
                start_sources(cx, me, driver.run().id());
                cx.sink.send(
                    cx.id,
                    FlowEvent::Updated {
                        kept_variables: swapped.kept,
                        reset_variables: swapped.reset,
                    },
                );
            }
            let _ = reply.send(outcome);
        }
        // Take shared values other flows have written since this one last looked.
        let version = cx.space.version.load(Ordering::Acquire);
        if version != *space_seen && uses_space(&cx.plan) {
            if let Some(snapshot) = cx.space.snapshot() {
                let _ = driver.run_mut().publish_workspace(&snapshot);
            }
            *space_seen = version;
        }
        // Read before the turn, so input sent after observation began is observed.
        let observed = cx.shared.observed.load(Ordering::Relaxed);
        driver.run_mut().keep_port_values(observed);
        // Live values published since the last turn, at most one each per interval.
        let live_deadline = cx.armed.flush(driver.run_mut());
        let turn_started = Instant::now();
        let now =
            u64::try_from(turn_started.duration_since(cx.clock).as_nanos()).unwrap_or(u64::MAX);
        let mut refused = |refusal: Refused| {
            cx.sink.send(cx.id, FlowEvent::Refused(refusal.reason));
        };
        let events = uses_workspace_events(&cx.plan);
        let mut dispatched = false;
        let turn = match crate::effects::guard(|| {
            if !events {
                return driver.turn(now, cx.turn_inputs, cx.turn_budget, &mut refused);
            }
            let mut bus = cx.space.bus.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(bus) = bus.as_mut() else {
                return driver.turn(now, cx.turn_inputs, cx.turn_budget, &mut refused);
            };
            ingest_deliveries(driver.run_mut(), bus, held_delivery);
            let before = bus.stats().enqueued;
            let turn = driver.turn_with_workspace_bus(
                now,
                cx.turn_inputs,
                cx.turn_budget,
                &mut refused,
                bus,
            );
            dispatched = bus.stats().enqueued != before;
            turn
        }) {
            Ok(turn) => turn,
            Err(_) => return Step::Done { interrupted: true },
        };
        if dispatched {
            cx.space.wake_others(cx.id);
        }

        let mut issued = false;
        // Shared writes are applied here, on the flow's thread, one at a time across
        // the host.
        while let Ok(Some(request)) = driver.run_mut().take_shared() {
            issued = true;
            let mut workspace = cx
                .space
                .workspace
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let Some(shared) = workspace.as_mut() else {
                let _ = driver.run_mut().fail_shared(request, UNAVAILABLE);
                continue;
            };
            match shared.apply_shared(request) {
                Ok(receipt) => {
                    let committed = receipt.commit().is_ok();
                    let _ = driver.run_mut().complete_shared(receipt);
                    if committed {
                        *shared_dirty = true;
                        let _ = cx.space.version.fetch_add(1, Ordering::AcqRel);
                        drop(workspace);
                        cx.space.wake_others(cx.id);
                    }
                }
                Err(refused) => {
                    let _ = driver.run_mut().fail_shared(refused.value, UNAVAILABLE);
                }
            }
        }
        // Sources whose data inputs changed are started again with the new values.
        while let Some(arguments) = driver.run_mut().take_arguments() {
            if let Err(reason) = cx.armed.arm(
                arguments.node,
                &arguments.values,
                driver.run().id(),
                &cx.inbox,
                me,
                (&cx.sink, cx.id),
            ) {
                cx.sink.send(
                    cx.id,
                    FlowEvent::SourceRefused {
                        node: arguments.node,
                        reason,
                    },
                );
            }
        }
        while let Some(request) = driver.run_mut().take_effect() {
            issued = true;
            let EffectRequest {
                id,
                node,
                context,
                inputs,
                lease,
                ..
            } = request;
            if let Some(effect) = guest_effect(&context) {
                // A package node that names a connection sends through the session the
                // host opened for it, under the same policy as the host's own nodes.
                let connection = effect.connection();
                if connection.is_some()
                    && !cx.gate.allows(
                        node,
                        effect.definition(),
                        crate::ServiceOperation::Effect,
                        connection,
                        &inputs,
                    )
                {
                    let _ = driver.run_mut().complete_effect(id, Err(DENIED));
                    continue;
                }
                let session = match connection {
                    None => None,
                    Some(connection) => match cx.sessions.get(&connection) {
                        Some(session) => Some(Arc::clone(session)),
                        None => {
                            let _ = driver.run_mut().complete_effect(id, Err(NO_CONNECTION));
                            continue;
                        }
                    },
                };
                let cancellation = effect.cancellation();
                let (inbox, flow) = (cx.inbox.clone(), me.clone());
                let submitted = cx.pool.submit(move || {
                    let outcome = crate::effects::guard(|| effect.run_on(&inputs, session))
                        .and_then(|value| value);
                    deliver(&inbox, HostInput::EffectDone { id, outcome }, &flow);
                });
                // Work the host cannot hold now fails at once instead of queueing.
                if submitted.is_ok() {
                    guest_work.push((lease, cancellation));
                } else {
                    let _ = driver.run_mut().complete_effect(id, Err(BUSY));
                }
            } else if let Ok(service) = context.downcast::<ServiceEffect>() {
                if !cx.gate.allows(
                    node,
                    &service.definition,
                    crate::ServiceOperation::Effect,
                    service.connection,
                    &inputs,
                ) {
                    let _ = driver.run_mut().complete_effect(id, Err(DENIED));
                    continue;
                }
                // A node that names a connection this flow did not open cannot run.
                let session = match service.connection {
                    None => Ok(None),
                    Some(id) => cx.sessions.get(&id).cloned().map(Some).ok_or(NO_CONNECTION),
                };
                match session {
                    Err(fault) => {
                        let _ = driver.run_mut().complete_effect(id, Err(fault));
                    }
                    Ok(session) => {
                        let (inbox, flow) = (cx.inbox.clone(), me.clone());
                        let (shared, pool) = (Arc::clone(&cx.shared), cx.pool.clone());
                        let submitted = cx.pool.submit(move || {
                            let call = Call {
                                inputs: &inputs,
                                session: session.as_deref(),
                                lease: &lease,
                            };
                            let Some(item) = service.stream.clone() else {
                                let outcome = crate::effects::guard(|| service.node.run(&call))
                                    .and_then(|value| value);
                                deliver(&inbox, HostInput::EffectDone { id, outcome }, &flow);
                                return;
                            };
                            match crate::effects::guard(|| service.node.items(&call)) {
                                Ok(Some(Ok(items))) => {
                                    let producer = crate::streams::Pulled::new(
                                        items,
                                        pool,
                                        Arc::clone(&shared),
                                        flow.clone(),
                                    );
                                    crate::streams::ask(&shared, &flow, move |run| {
                                        if let Err(refused) = run.complete_effect_stream(
                                            id,
                                            &item,
                                            Box::new(producer),
                                        ) {
                                            refused
                                                .producer
                                                .close(orange_runtime::CloseReason::Closed);
                                            let _ = run.complete_effect(id, Err(UNAVAILABLE));
                                        }
                                    });
                                }
                                Ok(Some(Err(fault))) | Err(fault) => {
                                    let outcome = Err(fault);
                                    deliver(&inbox, HostInput::EffectDone { id, outcome }, &flow);
                                }
                                Ok(None) => {
                                    let outcome = Err(UNAVAILABLE);
                                    deliver(&inbox, HostInput::EffectDone { id, outcome }, &flow);
                                }
                            }
                        });
                        if submitted.is_err() {
                            let _ = driver.run_mut().complete_effect(id, Err(BUSY));
                        }
                    }
                }
            } else {
                let _ = driver.run_mut().complete_effect(id, Err(UNAVAILABLE));
            }
        }
        guest_work.retain(|(lease, cancellation)| {
            if lease.is_cancelled() {
                cancellation.cancel();
            }
            !lease.is_finished()
        });

        let mut observations_pending = false;
        if observed {
            let mut changed = Vec::new();
            let mut cleared = Vec::new();
            for ((node, port), value) in driver.run_mut().port_values().into_iter().flatten() {
                if cx.plan.live_port_index(*node, port).is_some() {
                    continue;
                }
                let key = (*node, port.clone());
                if ports.get(&key) != Some(value) {
                    changed.push((*node, port.clone(), value.clone()));
                }
            }
            // A live value is on its output whether or not a node has read it yet.
            for live in cx.plan.lives() {
                let key = (live.node(), live.port().clone());
                let Some(value) = driver.run().live_port_value(live.node(), live.port()) else {
                    if ports.contains_key(&key) {
                        cleared.push(key);
                    }
                    continue;
                };
                if ports.get(&key) != Some(value) {
                    changed.push((live.node(), live.port().clone(), value.clone()));
                }
            }
            if !changed.is_empty() {
                if cx.sink.offer(cx.id, FlowEvent::Ports(changed.clone())) {
                    ports.extend(
                        changed
                            .into_iter()
                            .map(|(node, key, value)| ((node, key), value)),
                    );
                } else {
                    observations_pending = true;
                }
            }
            if !cleared.is_empty() {
                if cx
                    .sink
                    .offer(cx.id, FlowEvent::PortsCleared(cleared.clone()))
                {
                    for key in cleared {
                        let _ = ports.remove(&key);
                    }
                } else {
                    observations_pending = true;
                }
            }
        } else if !ports.is_empty() {
            ports.clear();
        }

        // New trace entries since the last turn. The run keeps a bounded window, so a
        // burst larger than the window is reported as lost rather than replayed.
        let run = driver.run();
        let (lost, events) = run.trace_since(trace_cursor);
        if lost != 0 {
            cx.sink.send(cx.id, FlowEvent::TraceLost(lost));
        }
        for event in events {
            cx.sink.send(cx.id, FlowEvent::Node(event.clone()));
        }

        if observed {
            let mut changed = Vec::new();
            for (id, value) in run.variable_values() {
                if reported.get(&id).map(Option::as_ref) != Some(value) {
                    changed.push((id, value.cloned()));
                }
            }
            if !changed.is_empty() {
                if cx.sink.offer(cx.id, FlowEvent::Variables(changed.clone())) {
                    reported.extend(changed);
                } else {
                    observations_pending = true;
                }
            }
        } else if !reported.is_empty() {
            reported.clear();
        }

        let queries = cx
            .shared
            .queries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .map(std::mem::take);
        let mut scheduled = false;
        for query in queries.into_iter().flatten() {
            scheduled |= query(driver.run_mut());
        }
        let run = driver.run();
        if let Some(keep) = &cx.keep {
            let unchanged = stored.as_ref().is_some_and(|last| {
                last.len() == keep.variables.len()
                    && last
                        .iter()
                        .zip(&keep.variables)
                        .all(|(value, kept)| value.as_ref() == run.variable(kept.id))
            });
            if !unchanged {
                let encoded = state::snapshot(&keep.variables, keep.registry.types(), |id| {
                    run.variable(id)
                });
                // A failed write is tried again at the next turn.
                if state::save(&keep.directory, &keep.name, &encoded).is_ok() {
                    let last =
                        stored.get_or_insert_with(|| Vec::with_capacity(keep.variables.len()));
                    last.clear();
                    last.extend(
                        keep.variables
                            .iter()
                            .map(|kept| run.variable(kept.id).cloned()),
                    );
                }
            }
        }
        if *shared_dirty {
            *shared_dirty = cx.space.store().is_err();
        }

        let state = run.state();
        if *last_state != Some(state) {
            *last_state = Some(state);
            *cx.shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = state;
            cx.sink.send(cx.id, FlowEvent::State(state));
        }
        if terminal(state) || closing_since.is_some_and(|since| since.elapsed() > CLOSE_GRACE) {
            return Step::Done { interrupted: false };
        }
        match turn {
            Err(error) => {
                cx.sink.send(cx.id, FlowEvent::Fault(error));
                *errors += 1;
                if *errors == 3 {
                    return Step::Done { interrupted: false };
                }
                let _ = driver.run_mut().request_stop(StopMode::Immediate);
            }
            Ok(turn) => {
                *errors = 0;
                // Stream completions and host writes can make work ready after the pump.
                if turn.progress.ready || turn.inbox_pending || issued || scheduled {
                    return Step::Again;
                }
                let wait = turn_wait(
                    turn_started,
                    Instant::now(),
                    turn.progress
                        .next_wakeup
                        .map(|at| Duration::from_nanos(at.saturating_sub(driver.run().now()))),
                    live_deadline,
                    !guest_work.is_empty() || closing_since.is_some() || observations_pending,
                );
                if !wait.is_zero() {
                    return Step::Wait(wait);
                }
            }
        }
        Step::Again
    }

    /// Releases the run once [`step`](Self::step) is done with it.
    fn finish(self, interrupted: bool) {
        let Self {
            driver,
            mut cx,
            guest_work,
            ..
        } = self;
        if interrupted {
            cx.shared.closing.store(true, Ordering::Release);
        }
        cx.armed.stop();
        for (_, cancellation) in &guest_work {
            cancellation.cancel();
        }
        // A replacement that arrives now is refused by dropping its reply channel.
        finish_requests(&cx.shared);
        let mut run = driver.into_run();
        if interrupted {
            let _ = run.request_stop(StopMode::Immediate);
            if run.state() == RunState::Cancelling {
                // The failed generation must not execute more kernel code.
                let _ = run.request_stop(StopMode::Immediate);
            }
        }
        let _ = run.dispose();
        let state = if interrupted {
            RunState::Faulted
        } else {
            run.state()
        };
        *cx.shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = state;
        if interrupted {
            cx.sink.send(cx.id, FlowEvent::Fault(RunError::Interrupted));
            cx.sink.send(cx.id, FlowEvent::State(state));
        }
        cx.sink.send(cx.id, FlowEvent::Finished);
    }
}

fn finish_requests(shared: &Shared) {
    drop(
        shared
            .swap
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(),
    );
    // Refuse queries from here on, and release any that were waiting.
    drop(
        shared
            .queries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(),
    );
}

// Sample the clock after the turn so work already done counts toward its deadlines.
fn turn_wait(
    turn_started: Instant,
    now: Instant,
    run_delay_at_start: Option<Duration>,
    live_deadline: Option<Instant>,
    watching: bool,
) -> Duration {
    let mut wait = if watching { WATCH } else { IDLE };
    if let Some(delay) = run_delay_at_start {
        wait = wait.min(delay.saturating_sub(now.duration_since(turn_started)));
    }
    if let Some(at) = live_deadline {
        wait = wait.min(at.saturating_duration_since(now));
    }
    wait
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_spent_in_the_turn_counts_toward_run_and_live_deadlines() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let live = Some(start + ms(30));
        let run = Some(ms(25));

        assert_eq!(turn_wait(start, start + ms(17), run, live, false), ms(8));
        assert_eq!(turn_wait(start, start + ms(17), None, live, false), ms(13));
        assert_eq!(
            turn_wait(start, start + ms(26), run, live, false),
            Duration::ZERO
        );
        assert_eq!(
            turn_wait(start, start + ms(31), None, live, false),
            Duration::ZERO
        );
        assert_eq!(turn_wait(start, start, run, live, true), WATCH);
        assert_eq!(turn_wait(start, start, None, None, false), IDLE);
    }

    /// A full queue loses telemetry but never the end of a flow: it waits beside the
    /// queue and is read once the queue is empty.
    #[test]
    fn a_full_queue_drops_telemetry_but_keeps_the_end_of_a_flow() {
        let (events, queue) = std::sync::mpsc::sync_channel(1);
        let overflow = Arc::new(Mutex::new(VecDeque::new()));
        let sink = Sink {
            events,
            dropped: Arc::new(AtomicU64::new(0)),
            overflow: Arc::clone(&overflow),
        };
        let observer = Events { queue, overflow };
        let flow = FlowId(7);
        sink.send(flow, FlowEvent::TraceLost(1));
        sink.send(flow, FlowEvent::TraceLost(2));
        sink.send(flow, FlowEvent::Finished);
        assert_eq!(sink.dropped.load(Ordering::Relaxed), 1);
        let kinds: Vec<_> = observer.try_iter().map(|event| event.kind).collect();
        assert!(matches!(
            kinds.as_slice(),
            [FlowEvent::TraceLost(1), FlowEvent::Finished]
        ));
    }
}
