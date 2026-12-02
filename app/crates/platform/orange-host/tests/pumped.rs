//! A host without threads: its owner drives every flow with `Host::pump`, as a browser
//! page does once a frame.
use orange_host::{
    Call, ControlOutcome, FlowEvent, Host, HostOptions, KernelFault, RunState, ServiceNode,
    ServicePackage, StopMode, Value,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const PACKAGE: &str = "example.pumped";
const REQUEST: &str = "example.pumped/request";

/// A service node that counts its calls and answers at once.
struct Request(Arc<AtomicUsize>);

impl ServiceNode for Request {
    fn run(&self, _: &Call<'_>) -> Result<Vec<Value>, KernelFault> {
        let calls = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(vec![Value::I64(i64::try_from(calls).unwrap())])
    }
}

fn pumped_host(calls: &Arc<AtomicUsize>) -> (Host, orange_host::Events) {
    host_with(calls, HostOptions::default().with_effect_workers(0))
}

fn host_with(calls: &Arc<AtomicUsize>, options: HostOptions) -> (Host, orange_host::Events) {
    let definition = orange_sdk::Definition::node(PACKAGE, "request", "Request")
        .output("calls", "core/i64@1")
        .build();
    let package = ServicePackage::new(PACKAGE, "1.0.0")
        .node(&definition, Request(Arc::clone(calls)))
        .unwrap();
    Host::with_services(options, vec![package]).unwrap()
}

/// On manual → Request → Wait 30 ms. Returns the document with the request and wait.
fn graph(host: &Host) -> (String, orange_host::NodeId, orange_host::NodeId) {
    let mut draft = host.draft(&orange_host::new_document().unwrap()).unwrap();
    let entry = host
        .add_node(&mut draft, "core/on-manual", [0.0, 0.0])
        .unwrap();
    let request = host.add_node(&mut draft, REQUEST, [300.0, 0.0]).unwrap();
    let wait = host
        .add_node(&mut draft, "core/wait", [600.0, 0.0])
        .unwrap();
    host.set_input(&mut draft, (wait, "duration"), Some("30000000"))
        .unwrap();
    host.connect(&mut draft, (entry, "then"), (request, "in"))
        .unwrap();
    host.connect(&mut draft, (request, "then"), (wait, "in"))
        .unwrap();
    (draft.text().unwrap(), entry, wait)
}

/// Pumps the host as a page would between frames until `done`, or panics.
fn pump_until(host: &mut Host, what: &str, mut done: impl FnMut(&mut Host) -> bool) {
    let started = Instant::now();
    while !done(host) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "timed out waiting for {what}"
        );
        let next = host.pump().unwrap_or(Duration::from_millis(5));
        std::thread::sleep(next.min(Duration::from_millis(5)));
    }
}

#[test]
fn a_pumped_host_runs_effects_and_timers_on_its_owners_thread() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (mut host, events) = pumped_host(&calls);
    let (text, entry, wait) = graph(&host);
    let flow = host.open(&text).unwrap();
    // Nothing drives the flow but the owner.
    assert!(host.pump().is_some());
    assert_eq!(host.state(flow), Some(RunState::Running));

    // A trigger runs at once: the request is a service effect, run inline.
    let triggered = Instant::now();
    host.trigger(flow, entry, None).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // The wait finishes only once its time has passed and the host is pumped again.
    let waited = |events: &orange_host::Events| {
        events.try_iter().any(|event| {
            matches!(&event.kind, FlowEvent::Node(step)
                if step.node == wait && step.outcome == ControlOutcome::Then)
        })
    };
    let next = host.pump().expect("a running flow needs pumping");
    assert!(next <= Duration::from_millis(30), "{next:?}");
    pump_until(&mut host, "the wait", |_| waited(&events));
    assert!(triggered.elapsed() >= Duration::from_millis(30));

    // Queries and variable reads answer at once.
    assert!(host.inspect(flow, |run| run.state()).is_ok());

    host.stop(flow, StopMode::Graceful).unwrap();
    pump_until(&mut host, "the stop", |host| {
        matches!(
            host.state(flow),
            Some(RunState::Stopped | RunState::Disposed)
        )
    });
    host.close(flow).unwrap();
    assert_eq!(host.pump(), None);
    assert!(
        events
            .try_iter()
            .any(|event| matches!(event.kind, FlowEvent::Finished))
    );
}

#[test]
fn closing_a_pumped_flow_ends_it_without_waiting() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (mut host, _events) = pumped_host(&calls);
    let (text, entry, _) = graph(&host);
    let flow = host.open(&text).unwrap();
    host.trigger(flow, entry, None).unwrap();
    // The wait is still pending; close ends the flow at once.
    let started = Instant::now();
    host.close(flow).unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(host.pump(), None);
}

#[test]
fn a_host_with_threads_never_needs_pumping() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (mut host, _events) = host_with(&calls, HostOptions::default());
    let (text, _, _) = graph(&host);
    let flow = host.open(&text).unwrap();
    assert_eq!(host.pump(), None);
    host.close(flow).unwrap();
}
