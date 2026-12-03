# Development

## Toolchain

- Rust **1.99.1** through rustup, pinned in `rust-toolchain.toml` (rustfmt, clippy, rust-src).
  The workspace declares MSRV **1.97.1**; CI derives and checks it from Cargo metadata.
- Edition 2024, resolver 3, one `Cargo.lock`. Every dependency is pinned to an exact
  version in the root `Cargo.toml`; check a new one against its versioned rustdoc or
  release-tag source, never a main-branch example.
- Node.js 24.18.0 runs the repository scripts in `tools/`.
- Builds go to `target/` inside the checkout. Incremental compilation is off by default
  (`.cargo/config.toml`) because synced folders such as OneDrive reject its hard links;
  set `CARGO_INCREMENTAL=1` on a local disk for faster rebuilds.
- Linux builds need the ALSA headers (`libasound2-dev`).
- The [documentation build](../site/README.md) uses the pinned Rustdoc Markdown
  renderer. Live controls and tutorial graphs use the `wasm32-unknown-unknown` target,
  the size-optimised `docs-web` Cargo profile and a `wasm-bindgen` CLI that matches the
  version in `Cargo.lock`. Check that the browser build still compiles with
  `cargo clippy --locked --target wasm32-unknown-unknown -p orange-docs-web -- -D warnings`.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
node tools/check-cargo-metadata.mjs          # core stays free of UI, engine and service crates
node --test tools/*.test.mjs                 # repository scripts
node tools/check-automation.mjs --offline    # acceptance suite; --network adds the socket checks
node tools/public-api.mjs                    # embedding API matches app/api; --bless records it
node tools/licenses.mjs --check              # built-in license notices match Cargo.lock
```

After any change to `Cargo.lock`, run `node tools/licenses.mjs` and commit
`app/crates/apps/orange-desktop/licenses/licenses.json`. It needs the pinned
`cargo-about` (`cargo install --locked cargo-about --version 0.9.3 --features cli`).
The file holds OrangeEditor's own license and the license text of every third-party
crate compiled into the desktop program on its release platforms (`about.toml`),
grouped by identical text. The program builds it in and shows it in Settings →
Licenses, so every download, including the bare Windows `.exe`, carries the notices
those licenses ask a binary to include.

CI (`.github/workflows/checks.yml`) runs, in order: formatting, Clippy and rustdoc;
repository and workflow rules; `cargo-deny` for advisories, licenses and sources, and
`cargo-about` for current built-in license notices; the
workspace tests (with `cargo nextest` and the `ci` profile in `.config/nextest.toml`,
plus doctests) on Linux x64, Windows x64 and macOS ARM64 for pull requests, adding Linux
ARM64 and Windows ARM64 on pushes, the weekly run and release validation; optimized
behavior and embedding examples; the Wasm guest probe built from `sdk/`; and the public
API check. The required check is `rust`. Checks have no path filters. A crate with several integration
test files builds them as modules of one `tests/main.rs` binary, which keeps linking
time down. Windows CI links with `rust-lld` from the Rust toolchain.

The public API check lists every public item of `orange-host`, `orange-sdk` and
`orange-editor-ui`, the [embedding surface](02-architecture.md#embedding-surface), and
compares it with `app/api/<crate>.txt`. A pull request that changes that API records
it with `node tools/public-api.mjs --bless`, so the change shows in review; a breaking
one also needs a migration note in `CHANGELOG.md`. It needs
`cargo install --locked cargo-public-api --version 0.53.0` and builds rustdoc JSON with
the pinned toolchain (`RUSTC_BOOTSTRAP=1`) in `target/public-api`.

Release binaries keep their symbol table, so a backtrace from a shipped build names
its functions; that costs about 11 MB on the Linux desktop app.

Static analysis runs with Qodana (`qodana.yaml`). Run it from a clean copy of the
repository, not the working checkout: its container rewrites the IDE settings in
`.idea/`.

```sh
git worktree add --detach ../orange-scan HEAD && cd ../orange-scan && qodana scan
```

## Tests

Tests grow with the code: a focused Rust test for each rule that is implemented and for
each regression found. There is no upfront fixture suite and no coverage target.

- Unit tests sit beside the code; integration tests in each crate's `tests/`.
- Property tests (`proptest`) cover invariants such as round trips and orderings.
- `orange-testkit` holds stable IDs and small graph builders for host and service tests.
- Audio device checks use the `audio-device-tests` feature. Select the test by name
  for the input, output or application capture being qualified. The Linux
  per-application check also requires `ORANGE_AUDIO_TEST_APP`. Live microphone
  checks require `ORANGE_RUN_MICROPHONE_TESTS=1` locally and skip when `CI` or
  `GITHUB_ACTIONS` is set.
- The OS credential store round trip uses the `os-vault-tests` feature.
- Socket fixtures with local servers run in the automated suite. Checks that need
  a public endpoint or running broker use the `network-service-tests` feature.
- File containment tests create Windows junctions (no privilege needed) and Unix symlinks
  by default. Linux checks can run from Windows in WSL with `CARGO_TARGET_DIR` and
  `TMPDIR` on the WSL ext4 disk, not on `/mnt/c`, which is not a Linux filesystem.
- Network tests that need brokers run against the [Docker network lab](../tools/README.md).

## Panic policy

Every library and application crate warns on `clippy::unwrap_used` and
`clippy::expect_used` outside tests, and CI denies warnings. Tests, examples and the
`dev` crates (`orange-measure`, `orange-docs-web`, `orange-plugin-example`, `orange-testkit`)
are exempt. `orange-kernel` and `orange-sdk`, which plugin authors build on, also warn on
`missing_docs`. Input, lifecycle and every other path
that can fail returns a typed error. A panic remains only for an internal invariant,
written as `#[expect(clippy::expect_used, reason = "...")]` that says why it cannot fail.
Replacing such an invariant with a default would hide bugs.

## Performance

Pre-1.0, measure before and after a change; do not chase small regressions or add size
guards.

- `orange-measure` reports allocations, peak bytes and per-pump wall time for core
  workloads: `cargo run --release -p orange-measure --locked -- --help`.
- The `observe-variables`, `collect-composites` and `compile-watches` filters
  measure the variable observation loop, stream collection, and control lowering.
  Run the `composite_live_timing` and `telemetry_poll_timing` tests in
  release mode to measure live publication and editor event polling. Debug runs use
  smaller workloads for the larger model timing probes.
- Set `ORANGE_EDIT_TIMING_PAIRS=2500` and run
  `cargo test --release -p orange-editor-ui edit_timing -- --nocapture` to time each
  step of an edit on a 5,000-node graph. The default test uses 64 pairs.
- Compare a baseline and a candidate built with the same compiler and lockfile, run
  serially, in at least three paired processes with the order reversed.

Current figures (Windows 11, release build, 5,000-node graph):

| Step of one edit | Time |
|---|---:|
| Whole edit, from input to previews | 22–26 ms |
| Graph view rebuild (only changed cards) | 9–11 ms |
| Previews of what the edit touched | 0.6–9 ms |

On a 4-core Linux cloud VM (2026-12-02) the same edit takes 28–31 ms, of which the
graph view rebuild is 9–12 ms and the host edit 1–2 ms. A rewire next to an
incomplete node in one 10,000-node generic chain still takes about 660 ms: the
chain is one inference component, so the scoped check falls back to a full
analysis. Ordinary graphs, such as 1,000 chains of 10 nodes, stay under 1 ms.

Host bounds: at most 4,096 effects wait for a worker (`HostOptions::max_queued_effects`;
past it a node fails with `host/Busy`); an observer that reads slowly loses telemetry,
counted, but never a flow's lifecycle events.

## Gallery media tests

The shared controls and Gallery tests use synthetic input for microphone
capture and recorder gestures. The test runner does not open a microphone,
including when invoked with `--include-ignored`. Check physical input and
output devices interactively in the Gallery.

## Git workflow

- `dev` is the integration branch and every topic PR targets it; `main` receives `dev`
  through a promotion PR. PRs are squash-merged and their branches deleted.
- Branch names: `feat/`, `fix/`, `chore/`, `docs/`, `core/`, `polish/`, `exp/` and a short
  slug.
- Several focused, green commits per change. Use the configured human author; no AI
  co-author trailers or generated-with footers.
- Update the contracts in `docs/` in the same change as the behavior they describe.
- Plans, notes and logs go in the ignored `.artifacts/`, never in `docs/`.

## Releases

`tools/release.mjs` plans, verifies and collects release packages, and
`tools/release/<platform>.ps1` builds them ([contract](../tools/release/README.md)).
Publishing is disabled until a release is qualified.
