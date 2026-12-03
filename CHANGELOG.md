# Changelog

Notable changes to OrangeEditor, newest first. Versions follow
[Semantic Versioning](https://semver.org/) for the `0.x` series: a minor version
(0.2, 0.3) may change the supported Rust API described in
[docs/02](docs/02-architecture.md#embedding-surface), with a migration note here;
a patch version does not. Graph and package formats are versioned on their own
([12](docs/12-graph-data-structures.md), [04](docs/04-expansion-plugins.md)).

## 0.2.1-preview (2026-12-02)

Windows fixes from trying 0.2.0-preview, and license notices for every download. The
embedding API only gains the `Editor::licenses` field; nothing is removed or changed.

- Windows: opening OrangeEditor no longer opens a console window as well. Problems
  that stop it from starting appear in a dialog.
- Windows: the download is the bare `orange-editor-…-windows-x86_64.exe` instead of a
  zip.
- Settings → Licenses shows OrangeEditor's license and the license notices of every
  open-source package built into the program, on all platforms. Embedding hosts can
  show their own through the new `Editor::licenses` field (`Licenses`, `LicenseText`,
  `LicensedPackage`); leaving it `None` hides the page.

## 0.2.0-preview (2026-12-02)

The first release of the supported embedding API, published as a preview. Desktop
packages are not code-signed yet; the release notes explain the first-launch
warnings on Windows and macOS.

### Added

- `orange new plugin <package-id> <dir>` makes a native plugin crate with one example
  node, its Spanish text, and the release's toolchain and lockfile, ready to build.
- `orange_host::PackageId` is re-exported, to check a package ID.
- `Names::of_document_without_ids` for front ends that show node names without ID endings.
- Comments on the canvas, and a system status view in the desktop app (#217).
- Unsigned stable releases can be enabled with `unsigned_stable` in `.github/release.json`.
- Tutorials show the example graphs in the editor's own canvas, live in the browser:
  readers pan, zoom and select cards to read Properties, in the page's theme.
- `orange-host` and `orange-guest` have a default `wasmtime` feature. Without it the
  host builds for the browser (`wasm32-unknown-unknown`): it opens, draws and runs
  graphs but loads no Wasm package component.
- Tutorial graphs run in the browser: Run, then Fire on an entry card, and watch
  values change on the canvas.
- `HostOptions::effect_workers` at 0 starts no threads: the application drives its
  flows with `Host::pump` from its own loop, as a game loop or a web page does.
- Tutorials on conditions, JSON, time and events, and a garden automation that
  combines them, each with a live graph per step; a how-to for MQTT; and a guide to
  running graphs in a game loop with nodes that reach the program's own scene. All in
  English and Spanish, with example graphs checked by host tests.
- Guides quote code with `<!-- snippet: <file> <region> -->`, taken at build time from
  examples that CI compiles and runs.

### Changed

- CI checks the public API of `orange-host`, `orange-sdk` and `orange-editor-ui`
  against `app/api`, so each change to the embedding surface is visible in review.
- Every public item of `orange-kernel` and `orange-sdk` is documented, and both
  crates now warn on missing docs. Every product crate follows the panic policy.
- Edits on large graphs are about a third faster: the canvas view no longer names
  and indexes the whole graph for each edit (42 ms to 28 ms on a 5,000-node graph).
- `orange-measure --help` lists its options and workloads instead of panicking.
- `HostOptions` has a `with_<field>` method for each option (see Migration).
- Every bundled operation family declares its nodes in one table
  (`operation_catalog!`), so adding a bundled node is one row plus its evaluation.
- Release qualification of the desktop package on Linux, Windows and macOS (#210–#213).
- A camera opened at full resolution (`orange_media::CameraOptions::NATIVE`) now opens
  `orange_media::default_camera_mode`: the highest resolution at the highest frame
  rate. Among modes of about 30 fps or more (29.97 counts) it takes the largest size
  at its highest rate, else the same among modes of 24 fps or more, else the largest
  mode. A Logitech C920 opens 1920×1080 at 30 fps instead of its 2560×1472
  still-photo mode at about 2 fps.
- `orange_media::camera_modes` lists the sizes and frame rates a camera supports, and
  `CameraOptions::with_mode` opens exactly one of them, without scaling frames. A mode
  the camera does not offer fails with `MediaError::UnsupportedMode`. For pickers,
  `CameraMode::resolution`, `camera_resolutions` (largest first), `camera_rates_at`
  (fastest first) and `closest_camera_mode` (keeps the rate when the size changes)
  group the list, and `Camera::mode` reports the mode a camera opened in. The
  gallery's camera card has Resolution and Frame rate pickers filled from the selected
  camera, shows the active mode and the frame rate the preview really shows, and
  replaces the "Full camera resolution" checkbox.
- Camera previews (`orange_ui_controls::media::CameraPreview`) start mirrored, so the
  picture moves like a mirror; set `mirrored` to `false` for the camera's own view.
- Native plugins: the `orange-native` and `export_plugin!` docs state that a plugin
  must not declare its own `#[global_allocator]`, since the application and the plugin
  free each other's memory. `orange-native` now denies unsafe operations without an
  `unsafe` block and unsafe blocks without a SAFETY note, like the other crates with
  unsafe code. So does `orange-audio`.
- CI also runs clippy on the Windows test leg, so Windows-only code (WASAPI capture,
  Media Foundation, WIC, the screen color picker) is linted like the rest.

### Security

- A plugin with only the `http` grant can no longer reach the local network through
  an IPv6 address a NAT64 or 6to4 gateway translates to a local IPv4 address (such as
  `64:ff9b::7f00:1` for 127.0.0.1). Those addresses, and local-use NAT64
  `64:ff9b:1::/48`, now count as local, and multicast addresses are in neither reach.

### Migration

- `HostOptions` is `#[non_exhaustive]`, so it can gain options in a minor release
  without breaking a host. Replace a struct literal such as
  `HostOptions { package_dir: Some(dir), ..HostOptions::default() }` with
  `HostOptions::default().with_package_dir(Some(dir))`; every field has a
  `with_<field>` method, and fields can still be assigned.
- `orange_media::CameraOptions` is `#[non_exhaustive]` and has a new `mode` field.
  Replace a struct literal with `CameraOptions::default()` or `CameraOptions::NATIVE`,
  then `.with_mode(...)` to choose a mode; the size fields can still be assigned.
  `MediaError` has a new `UnsupportedMode` variant, so exhaustive matches need an arm.

## 0.1.1-preview

- Licensed under MIT or Apache-2.0 (#209).

## 0.1.0-preview.1

- First unsigned preview of the editor, terminal runner, embeddable core and SDK.
