# Architecture

Nothing here is built yet. This is the shape the work packages in [work-packages.md](work-packages.md) build to. Decisions are in [decisions.md](decisions.md) (`PLT-n`).

## Crates and the dependency rule

```text
platen-core  (capabilities, settings, job, geometry, errors; no I/O, no platform)
     |
     +---- platen-backend  (the Backend trait, the mock backend, the backend thread)
     |          |
     |          +---- platen-sane   (libsane behind the trait; the only crate with unsafe)
     |          +---- (later) platen-escl, platen-gtx750
     |
     +---- platen-imaging  (detect, crop, deskew, adjustments, resampling)
     |
     +---- platen-output   (naming, destination, JPEG/PNG/TIFF/PDF, later OCR)
     |
apps/platen  (the Lintel app: model, update, view, app-local widgets, messages)
```

| Crate | Role | May depend on |
|---|---|---|
| `platen-core` | Capability model, option values, scan settings, selections and geometry, the scan job and page model, the error type, units. Pure data and arithmetic | `serde`, `thiserror` |
| `platen-backend` | `Backend`, `Device` and `ScanStream` traits, `BackendThread` (the worker that owns a backend), `MockBackend` with synthetic pages and scripted faults | `platen-core` |
| `platen-sane` | `SaneBackend`: libsane loaded at run time, option descriptors mapped onto the capability model | `platen-core`, `platen-backend`, `libloading` |
| `platen-imaging` | `detect` (item detection), `geometry` (crop, rotate, deskew), `adjust` (tone, unsharp mask, descreen, dust, backlight, colour restoration), `resample`. Works on `platen-core`'s `Raster` | `platen-core` |
| `platen-output` | File naming template, collision handling, destination resolution, encoders, PDF assembly, later the OCR text layer | `platen-core`, the encoder crates |
| `apps/platen` | The app. Its own Cargo workspace (PLT-3) | every crate above, Lintel by path |

Rules that keep it honest:

- **Core first.** `platen-core`, `platen-imaging` and `platen-output` have no UI and no scanner dependency. Everything the app can do is callable and testable without a window.
- **One trait, many backends.** The app and the tests only ever see `platen-backend`'s traits. Nothing outside `platen-sane` names a SANE type, status code or option name.
- **Capabilities are discovered.** No crate hard-codes a resolution list, a source list or a scan area. The mock backend is where test fixtures say what a device reports.
- **`unsafe` lives in `platen-sane` only.** Every other crate has `unsafe_code = "forbid"`.
- **Text is `UiText`.** No crate below the app holds user-facing copy. Errors carry a typed kind and data; the app maps kinds to catalogue keys.
- **No Python, no OpenCV.** Imaging is plain Rust (PLT-15).

### Two workspaces

The root workspace holds the five library crates and is what CI builds. `apps/platen` is a workspace of its own, excluded from the root, because Lintel is a path dependency on a sibling clone (`../../../lintel/crates/...`) that CI does not have, and because Lintel's winit patch (`[patch.crates-io] winit = { path = "../../../lintel/third_party/winit" }`) applies only at a workspace root. This is the arrangement Remix Builder uses. When Lintel gains a remote, the path becomes a pinned git dependency and the app joins CI (PLT-3).

## The backend trait

A sketch, not final signatures. The builder of WP-PLT-2 settles names.

```rust
pub trait Backend: Send {
	/// A short stable id: "sane", "mock", later "escl", "gtx750".
	fn id(&self) -> &'static str;
	/// Finds devices. May take seconds (network probing).
	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError>;
	/// Opens one. Fails with Busy, Offline or AccessDenied.
	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError>;
}

pub trait Device: Send {
	/// What the device offers now, given the current option values.
	fn capabilities(&mut self) -> Result<Capabilities, ScanError>;
	/// Sets one option. The answer says whether the value was rounded and whether
	/// capabilities must be read again (a source change alters the scan area).
	fn set(&mut self, option: &OptionId, value: OptionValue) -> Result<SetOutcome, ScanError>;
	/// Starts one page. For a feeder, call again until `ScanError::FeederEmpty`.
	fn start(&mut self, request: &ScanRequest) -> Result<Box<dyn ScanStream + '_>, ScanError>;
}

pub trait ScanStream {
	/// Geometry and pixel format. `lines` is `None` when the device cannot say (feeders).
	fn params(&self) -> PageParams;
	/// Fills `buf` with whole rows. `Ok(0)` is the end of the page.
	fn read_rows(&mut self, buf: &mut RowBuf) -> Result<usize, ScanError>;
	/// Stops the page. Safe to call at any point; idempotent.
	fn cancel(&mut self);
}
```

`ScanRequest` carries the well-known settings (source, mode, depth, resolution, area in millimetres, preview flag) plus any device options by id. `PageParams` carries pixels per line, lines if known, channel count, bits per sample and the resolution the device actually used, which may differ from the one asked for.

## Threads

Lintel is Elm-style: `update(&mut self, Msg) -> Task<Msg>` on the UI thread, `Task::spawn` for work, and `Proxy<Msg>` to post messages from any thread. Nothing blocks `update`.

| Thread | Owns | Talks through |
|---|---|---|
| UI | The app model, the view, the preview `Image` | Receives `Msg` |
| Backend thread (one, long-lived) | The `Backend` and the open `Device`. Every backend call happens here, in order | Takes `BackendCmd` from an `mpsc` channel; posts `Msg::Backend(BackendEvent)` through the `Proxy` |
| Pipeline worker (one per scan job) | Rasters, post-processing, encoding, file writes | Posts `Msg::Job(JobEvent)` |
| Detect worker (short-lived) | A copy of the preview raster | Posts `Msg::Detected(Vec<Selection>)` |

Why one backend thread: SANE is not thread-safe, `sane_init` and `sane_exit` are process-wide, and several backends misbehave when calls come from more than one thread. Serializing every call on one thread makes the rule structural (PLT-6).

**Commands.** `Discover`, `Open(DeviceId)`, `Close`, `Set(OptionId, OptionValue)`, `Preview(ScanRequest)`, `Scan(JobPlan)`, `Shutdown`. Each is answered by events: `Devices(..)`, `Opened(Capabilities)`, `OptionSet(SetOutcome)`, `Capabilities(..)`, `PageStarted(PageParams)`, `Rows { page, first_row, rows }`, `PageDone`, `JobDone`, `Failed(ScanError)`, `Cancelled`.

**Cancel.** A shared `Arc<AtomicBool>` per job. The backend thread checks it between reads and then calls the stream's `cancel` itself, on its own thread. Reads use a bounded buffer (at most 64 KiB or about 100 ms of data) so cancel latency is bounded; where a backend supports non-blocking reads, `platen-sane` uses them with a short poll. The UI shows "Cancelling…" until `Cancelled` arrives and never assumes the device stopped at once. The budget is two seconds from click to idle on the mock backend, measured in a test.

**Progress.** Rows arrive as events. The backend thread coalesces them so the UI gets at most about 15 `Rows` events a second however fast the device is. Fraction is `rows_received / lines` when `lines` is known; when it is not (feeders, some hand scanners), the progress bar is indeterminate and the status text counts rows and pages.

## How the preview fills in

1. The app sends `Preview(request)`: the whole scan area of the chosen source, at the preview resolution (PLT-9), in the chosen mode, at 8 bits.
2. On `PageStarted`, the UI allocates an RGBA8 buffer of `pixels_per_line × lines` filled with the "glass" role colour and shows it.
3. Each `Rows` event is converted to RGBA8 (grey is replicated, 1-bit is expanded, 16-bit is reduced) and copied into the buffer. The app builds a new `Image::from_rgba8` and the view shows it. At 75 dpi an A4 platen is 638 × 877 pixels, about 2.2 MB of RGBA, so rebuilding the image 15 times a second is cheap. A partial-update image API in Lintel would make this cheaper still and is listed as a gap, not a blocker ([lintel-gaps.md](lintel-gaps.md)).
4. The unscanned part shows the glass colour with a hairline at the scan head's row.
5. On `PageDone` the app keeps the raster (as `platen-core::Raster`, not only the RGBA copy) for detection, for the live adjustment preview and for the zoomed view.

A full-resolution scan does not go through the UI row by row. The pipeline worker owns it; the UI gets only progress numbers and, per finished output, a small thumbnail.

## The scan job

A job is a plan made on the UI thread from the settings and the selections, then executed off it:

```text
JobPlan
  source, mode, depth, resolution
  passes: [ Pass { area_mm, outputs: [ OutputPlan { crop_px, rotate, adjustments, target } ] } ]
  output: format, format options, naming template, destination, multi-page rule
```

- **Flatbed, one selection.** One pass over the selection's bounding box, snapped outward to device steps.
- **Flatbed, several selections.** One pass over the union when the union's area is at most 1.5 times the sum of the selections' areas, otherwise one pass per selection (PLT-10). Each output is cropped from its pass.
- **Rotated selections.** The pass covers the rotated rectangle's bounding box; `platen-imaging` rotates and crops.
- **Feeder.** No selections. One pass per sheet (two page results per sheet in duplex) until the device reports the feeder is empty.

Per page the pipeline is: assemble rows into a `Raster` → crop and rotate → adjustments in a fixed order ([scanner-capabilities.md](scanner-capabilities.md)) → encode → write to a temporary file in the destination folder → rename into place. A rename is the last step so a cancelled or failed job never leaves a half-written file under the final name.

**Memory.** A 600 dpi A4 colour page is about 105 MB at 8 bits and 210 MB at 16. The pipeline holds one page at a time and streams rows into the encoder when no step needs the whole page (no rotation, no adjustments that look beyond a row window). Budget: peak RSS under 3 times the largest page's raster size. A plan that would exceed 1 GiB for one page warns before it starts.

## Errors

One enum in `platen-core`, with data but no prose:

```rust
pub enum ScanError {
	NoBackend { backend: &'static str, detail: String }, // libsane not installed
	NoDevices,
	Busy,
	Offline,
	AccessDenied,
	FeederEmpty,
	FeederJam,
	CoverOpen,
	Cancelled,
	Unsupported { what: String },
	InvalidValue { option: OptionId },
	Io { detail: String },
	OutOfMemory,
	Backend { code: i32, detail: String },
}

pub enum OutputError {
	DestinationMissing { path: PathBuf },
	DestinationNotWritable { path: PathBuf },
	DiskFull { path: PathBuf },
	Encode { format: Format, detail: String },
	Io { path: PathBuf, detail: String },
}
```

The app maps each variant to a catalogue key, a tone (toast, inline banner or dialog) and a recovery action ([ui.md](ui.md), "States"). `detail` strings come from the backend, are shown only under "Details" and are never translated. `FeederEmpty` after at least one page is the normal end of a feeder job, not an error.

## Settings and persistence

Files live under `$XDG_CONFIG_HOME/platen/` (else `~/.config/platen/`), written atomically (temporary file, then rename), TOML through `serde`.

| File | Holds |
|---|---|
| `settings.toml` | Window size and split position, Basic or Advanced, theme choice, units, default destination, naming template, counter, format and format options, "open folder after scan", last device |
| `scanners/<slug>.toml` | Per-scanner state: last source, mode, resolution, area, device option values, and named presets. `<slug>` is the backend id plus a hash of the device's stable identity (model and serial or address), never the raw SANE device string, which can change between runs |
| `presets/<name>.toml` | Device-independent presets (P8): mode, resolution, adjustments, output |

A value saved for one scanner is applied to another only through the capability model: each setting is re-validated against what the new device reports and falls back to that device's default when it does not fit. Unknown keys are kept on rewrite so a newer build's file survives an older one. A file that fails to parse is renamed to `*.bad` and defaults are used, with a toast that says so.

Cache (`$XDG_CACHE_HOME/platen/`): the last preview per scanner, so the window does not open empty. State (`$XDG_STATE_HOME/platen/`): the log.

## Testing

| Layer | How | Where |
|---|---|---|
| Model and arithmetic | Unit tests: capability validation, unit conversion, selection snapping, template expansion, collision rules | Each crate |
| Backend contract | One test suite, generic over `Backend`, that the mock passes always and SANE passes when asked | `platen-backend/tests/contract.rs` |
| Mock backend | Synthetic glass: a lid-coloured field with rectangles (photos, a card, a document) at known positions and angles, drawn deterministically. Scripted faults: busy, offline, jam after n pages, slow rows, cancel mid-page | `platen-backend/src/mock/` |
| Imaging | Golden rasters as small PNGs. Detection is scored against the mock's known rectangles (intersection over union of at least 0.9, angle within one degree) | `platen-imaging/tests/` |
| Output | Encode, then decode with an independent decoder and compare. PDF checked structurally (page count, media box, image filter) | `platen-output/tests/` |
| App | Lintel's harness (`lintel-test`): golden PNGs at 1x and 2x and accessibility-tree text for each state in [ui.md](ui.md), in en-CA, en-XA and ar-XB, in `afterglow` and `afterglow-light`. `assert_a11y` on every screen. Drive-interface requests for flows (preview, drag a handle, scan, cancel) | `apps/platen/tests/` |
| SANE without hardware | sane-backends' own `test` pseudo-device, when `PLATEN_SANE_TEST=1` and libsane is installed. Never on by default | `platen-sane/tests/` |
| Real hardware | `PLATEN_HW_TEST=1` with `PLATEN_HW_DEVICE=<device>`: lists options, runs one preview-resolution scan and one cancel. Never in CI. The person running it loads the glass | `platen-sane/tests/hardware.rs` |

Every app golden uses the mock backend with a fixed seed and a fixed clock (the naming template's date comes from an injected clock), so pixels and file names are stable. Evidence for each phase goes to `~/Documents/Liminal HQ/Platen/<package>/` with a README that says what each picture shows and what it does not verify.

### Gates

`make validate` is the single local gate (added in WP-PLT-1) and CI runs one job per check: format, clippy with `-D warnings`, tests under nextest, SPDX headers, markdownlint, `cargo deny check licenses bans sources` with Lintel's allowlist as the starting policy, and (once the app is in CI) the i18n check, the goldens and a release binary size budget.

## Later backends

The trait is shaped so these fit without touching the app:

- **eSCL over HTTP** (`platen-escl`): `discover` is mDNS (`_uscan._tcp`, `_uscans._tcp`), `capabilities` is `GET /eSCL/ScannerCapabilities`, `start` is `POST /eSCL/ScanJobs` then `GET .../NextDocument`. The device returns whole JPEG, PNG or PDF documents, so the stream decodes and yields rows. Worth doing only if going around SANE buys something (no libsane needed, faster discovery).
- **A native USB driver** (`platen-gtx750`): the Perfection 4490 Photo / GT-X750 (USB `04b8:0119`) speaks an undocumented command family that neither `epson2` nor `epkowa` constructs; the protocol work lives in its own repository. A finished driver would implement `Backend` over `rusb` or `nusb` and report a transparency unit as a source. Platen does not depend on that work and does not wait for it.
