//! Measurement baselines for core workloads: allocation count, allocated bytes, peak
//! live bytes and the per-pump wall-time distribution.
//!
//! ```text
//! cargo run --release -p orange-measure --locked -- [--budget N] [--warmup N] [--runs N] [FILTER]
//! ```
//!
//! `FILTER` keeps workloads whose name contains it. Numbers describe the machine they ran
//! on; they are evidence for choosing optimizations, not acceptance thresholds.

mod authoring;
#[cfg_attr(not(any(feature = "allocation-counting", test)), allow(dead_code))]
mod counter;
mod execution;
mod graph;
mod harness;
mod import_measure;
mod index_measure;
mod lifecycle_measure;
mod verification;
mod workloads;

use harness::{Config, Row};

#[cfg(any(feature = "allocation-counting", test))]
#[global_allocator]
static ALLOCATOR: counter::CountingAllocator = counter::CountingAllocator;

type Workload = (&'static str, fn(Config) -> Row);

const USAGE: &str = "\
usage: orange-measure [--budget N] [--warmup N] [--warmup-seconds N] [--runs N] [--execution] [FILTER]

Runs every workload whose name contains FILTER, in release builds for representative
numbers. Besides the workloads below, FILTER selects the reports index-update,
import-profile and ownership-memory (exact name), and authoring-compare,
oversized-map-zone, oversized-json-literal, string-list-eq, disposed-run, w9,
session-edit and analysis-worker (any part of the name).

workloads:";

const WORKLOADS: &[Workload] = &[
    ("scalar-chain", workloads::scalar_chain),
    ("host-inputs-384", workloads::host_inputs_384),
    ("function-call", workloads::function_call),
    ("nested-for-each", workloads::nested_for_each),
    ("fork-cancel", workloads::fork_cancel),
    ("fork-fanout-256", workloads::fork_fanout_256),
    ("fork-fanout-4000", workloads::fork_fanout_4000),
    ("map-cas-16", workloads::map_cas_16),
    ("map-cas-1000", workloads::map_cas_1000),
    ("map-cas-reordered-16", workloads::map_cas_reordered_16),
    ("map-cas-reordered-1000", workloads::map_cas_reordered_1000),
    ("enum-map-cas-16", workloads::enum_map_cas_16),
    ("enum-map-cas-1000", workloads::enum_map_cas_1000),
    ("host-map-16", workloads::host_map_16),
    ("host-map-1000", workloads::host_map_1000),
    ("map-zone", workloads::map_zone),
];

fn main() {
    let mut config = Config {
        budget: 64,
        warmup: 3,
        warmup_seconds: 0,
        runs: 15,
    };
    let mut filter = String::new();
    let mut execution = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = |name: &str| -> usize {
            args.next()
                .and_then(|value| value.parse().ok())
                .filter(|value| *value > 0)
                .unwrap_or_else(|| panic!("{name} needs a positive integer"))
        };
        match arg.as_str() {
            "--budget" => config.budget = number("--budget"),
            "--warmup" => config.warmup = number("--warmup"),
            "--warmup-seconds" => config.warmup_seconds = number("--warmup-seconds") as u64,
            "--runs" => config.runs = number("--runs"),
            "--execution" => execution = true,
            "--help" | "-h" => {
                println!("{USAGE}");
                for (name, _) in WORKLOADS {
                    println!("  {name}");
                }
                return;
            }
            _ if arg.starts_with('-') => panic!("unknown option: {arg}"),
            _ => filter = arg,
        }
    }
    assert!(
        execution || cfg!(feature = "allocation-counting"),
        "profiles without allocation-counting require --execution; memory profiles need the default features"
    );
    if verification::run(config, &filter) {
        return;
    }
    if execution {
        execution::run(config, &filter);
        return;
    }
    let profile = if cfg!(debug_assertions) {
        "debug (not representative; use --release)"
    } else {
        "release"
    };
    println!(
        "profile={profile} target={}-{} budget={} warmup={} runs={}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        config.budget,
        config.warmup,
        config.runs
    );
    if filter == "index-update" {
        index_measure::run(config);
        return;
    }
    if filter == "import-profile" {
        import_measure::run(config);
        return;
    }
    if filter == "ownership-memory" {
        lifecycle_measure::run(config);
        return;
    }
    let rows: Vec<Row> = WORKLOADS
        .iter()
        .filter(|(name, _)| name.contains(filter.as_str()))
        .map(|(_, workload)| workload(config))
        .collect();
    harness::print_table(&rows);
    if "authoring-compare".contains(filter.as_str()) {
        authoring::run(config);
    }
    if "oversized-map-zone".contains(filter.as_str()) {
        println!(
            "oversized map zone: {} peak heap bytes before ResourceLimit",
            workloads::oversized_map_zone_peak_bytes()
        );
    }
    if "oversized-json-literal".contains(filter.as_str()) {
        println!(
            "oversized json literal: {} heap bytes allocated before TooLarge",
            workloads::oversized_json_literal_allocated_bytes()
        );
    }
    if "string-list-eq".contains(filter.as_str()) {
        println!(
            "string list equality (65536 shared elements, 16 compares) p50: {:.3} ms",
            workloads::string_list_equality(config).as_secs_f64() * 1e3
        );
    }
    if "disposed-run".contains(filter.as_str()) {
        println!(
            "disposed run: {} heap bytes released only on drop",
            workloads::disposed_run_retained_bytes()
        );
    }
    if "w9".contains(filter.as_str()) {
        let ms = |duration: std::time::Duration| duration.as_secs_f64() * 1e3;
        for (connected, adds, shared_get, kind) in [
            (false, 8, false, "clustered"),
            (true, 8, false, "connected"),
            (false, 9, false, "clustered 20k"),
            (true, 9, false, "connected 20k"),
            (false, 9, true, "shared-get 20k"),
        ] {
            let run = workloads::w9_session_edits(workloads::W9Shape {
                connected,
                adds,
                shared_get,
            });
            let mib = |bytes: usize| bytes as f64 / (1024.0 * 1024.0);
            println!(
                "w9 {kind} ({} nodes, {} edges): session {:.1} MiB after its first analysis (peak {:.1} MiB), {:.1} MiB after the edits; document {:.1} MiB after the edits",
                run.nodes,
                run.edges,
                mib(run.memory.session),
                mib(run.memory.session_peak),
                mib(run.memory.session_after_edits),
                mib(run.memory.document)
            );
            let core = std::iter::once(("seeded connect/disconnect/literal/type", &run.core));
            let kinds = run.kinds.iter().map(|(edit, bucket)| (edit.name(), bucket));
            for (name, bucket) in core.chain(kinds) {
                println!(
                    "  {name}: {} edits, p50 {:.3} ms, p95 {:.3} ms, p99 {:.3} ms, max {:.3} ms; scoped {}, full {}; at most {} nodes re-resolved",
                    bucket.edits,
                    ms(bucket.p50),
                    ms(bucket.p95),
                    ms(bucket.p99),
                    ms(bucket.max),
                    bucket.scoped,
                    bucket.edits - bucket.scoped,
                    bucket.max_resolved
                );
                println!(
                    "    visited p50/p95/max: nodes {}, edges {}, ports {}, diagnostics {}, bodies {}",
                    bucket.nodes, bucket.edges, bucket.ports, bucket.diagnostics, bucket.bodies
                );
                for (cause, count) in &bucket.full {
                    println!("    full analysis, {cause}: {count}");
                }
            }
            // Every edit has one kind, so the kinds' causes sum to the run's.
            let mut full = std::collections::BTreeMap::<&str, usize>::new();
            for (_, bucket) in &run.kinds {
                for (cause, count) in &bucket.full {
                    *full.entry(cause).or_default() += count;
                }
            }
            if full.is_empty() {
                println!("  full analyses by reason: none");
            } else {
                let causes: Vec<String> = full
                    .iter()
                    .map(|(cause, count)| format!("{cause} {count}"))
                    .collect();
                println!("  full analyses by reason: {}", causes.join(", "));
            }
        }
    }
    if "session-edit".contains(filter.as_str()) {
        let ms = |duration: std::time::Duration| duration.as_secs_f64() * 1e3;
        use workloads::SessionEdit;
        for (edit, kind) in [
            (SessionEdit::Literal, "literal"),
            (SessionEdit::Wire, "disconnect/connect"),
            (SessionEdit::Pin, "pin"),
            (SessionEdit::Config, "config"),
            (SessionEdit::Node, "add/remove node"),
            (
                SessionEdit::WireBesideError,
                "disconnect/connect beside an input error",
            ),
            (
                SessionEdit::WireBesideIncomplete,
                "disconnect/connect beside an incomplete node",
            ),
            (
                SessionEdit::WireIntoExport,
                "disconnect/connect into an export",
            ),
            (
                SessionEdit::WireAfterFull,
                "disconnect/connect after a full analysis",
            ),
            (
                SessionEdit::WireBesideZone,
                "disconnect/connect beside a zone",
            ),
        ] {
            for (chains, length) in [(1000, 10), (1, 10_000)] {
                let (p50, p95) = workloads::session_edit(config, chains, length, edit);
                println!(
                    "session {kind} edit ({chains} chains of {length} nodes) p50: {:.3} ms, p95: {:.3} ms",
                    ms(p50),
                    ms(p95)
                );
            }
        }
        for (paste, kind) in [(false, "exec edge"), (true, "exec node")] {
            for entries in [1, 100] {
                let (p50, p95) = workloads::session_exec_edit(config, entries, paste);
                println!(
                    "session {kind} edit (1000 sets with 9-add chains, {entries} activations) p50: {:.3} ms, p95: {:.3} ms",
                    ms(p50),
                    ms(p95)
                );
            }
        }
    }
    if "analysis-worker".contains(filter.as_str()) {
        let times = workloads::analysis_worker_latency(config);
        let ms = |duration: std::time::Duration| duration.as_secs_f64() * 1e3;
        println!(
            "analysis worker (2000 nodes) p50: snapshot {:.3} ms, submit {:.3} ms, \
             full {:.3} ms, resubmission {:.3} ms, shutdown request {:.3} ms, join {:.3} ms",
            ms(times.snapshot),
            ms(times.submit),
            ms(times.full),
            ms(times.superseded),
            ms(times.shutdown),
            ms(times.join)
        );
    }
}
