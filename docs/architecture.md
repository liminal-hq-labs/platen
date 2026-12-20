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
| `platen-core` | Capability model, option values, scan settings, selections and geometry, each selection's `Adjustments` and `AutoAdjust` and the rule that resolves them, the scan job and page model, the error type, units. Pure data and arithmetic | `serde`, `thiserror` |
| `platen-backend` | `Backend`, `Device` and `ScanStream` traits, `BackendThread` (the worker that owns a backend), `MockBackend` with synthetic pages and scripted faults | `platen-core` |
| `platen-sane` | `SaneBackend`: libsane loaded at run time, option descriptors mapped onto the capability model | `platen-core`, `platen-backend`, `libloading` |
| `platen-imaging` | `detect` (item detection), `geometry` (crop, rotate, deskew), `adjust` (measuring a selection, tone, unsharp mask, descreen, dust, backlight, colour restoration, and `render`, the one pipeline the preview and the scan both call), `resample`. Works on `platen-core`'s `Raster` | `platen-core` |
| `platen-output` | File naming template, collision handling, destination resolution, encoders, PDF assembly, later the OCR text layer | `platen-core`, the encoder crates |
| `apps/platen` | The app. Its own Cargo workspace (PLT-3) | every crate above, Lintel by path |

Rules that keep it honest:

- **Core first.** `platen-core`, `platen-imaging` and `platen-output` have no UI and no scanner dependency. Everything the app can do is callable and testable without a window.
- **One trait, many backends.** The app and the tests only ever see `platen-backend`'s traits. Nothing outside `platen-sane` names a SANE type, status code or option name.
- **Capabilities are discovered.** No crate hard-codes a resolution list, a source list or a scan area. The mock backend is where test fixtures say what a device reports.
- **`unsafe` lives in `platen-sane` only.** Every other crate has `unsafe_code = "forbid"`.
- **Text is `UiText`.** No crate below the app holds user-facing copy. Errors carry a typed kind and data; the app maps kinds to catalogue keys.
- **No Python, no OpenCV.** Imaging is plain Rust (PLT-15).
- **One pipeline.** The preview and the final scan produce a selection's picture by calling the same `platen-imaging` function with the same resolved values. The app has no second copy of any adjustment (PLT-62).

### Two workspaces

The root workspace holds the five library crates and is what CI builds. `apps/platen` is a workspace of its own, excluded from the root, because Lintel is a path dependency on a sibling clone (`../../../lintel/crates/...`) that is checked out beside the repository (locally, and in CI at the commit in `.github/lintel.rev`), and because Lintel's winit patch (`[patch.crates-io] winit = { path = "../../../lintel/third_party/winit" }`) applies only at a workspace root. This is the arrangement Remix Builder uses. CI runs the app's own jobs against that pinned checkout (PLT-451).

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

Lintel is Elm-style: `update(&mut self, Msg) -> Task<Msg>` on the UI thread. Work runs as tasks: `Task::blocking` and `Task::blocking_stream` on a pool, `Task::stream` for a channel read on the UI thread, `Task::spawn` for a thread that waits on a person, and `Proxy<Msg>` to post messages from a thread of the app's own. `App::started` runs once per window before its first frame, and the backend starts there (PLT-400). Nothing blocks `update`.

| Thread | Owns | Talks through |
|---|---|---|
| UI | The app model, the view, the preview `Image` | Receives `Msg` |
| Backend thread (one, long-lived) | The `Backend` and the open `Device`. Every backend call happens here, in order | Takes `BackendCommand` from an `mpsc` channel; sends `BackendEvent` down a Lintel channel that a stream task reads on the UI thread as `Msg::Backend`, and tells the runtime when it has commands outstanding (`StreamSink`, PLT-401) |
| Pipeline worker (a blocking stream task on the `platen-job` pool, one thread, one per scan job) | Rasters, post-processing, encoding, file writes | Reads `Work` from a bounded queue that the backend thread fills through the row router; posts `Msg::Job(JobMsg)` through its `Emitter` (PLT-430 to PLT-433) |
| Detect job (a keyed blocking task on the shared pool, replaced by the next run) | A shared reference to the preview raster | Answers `Msg::Detect(Done)` (PLT-403) |
| Render pool (`platen-render`, one thread, Platen's own) | Keyed blocking jobs, one per selection (`("render", id)`) and one histogram job; each holds a shared reference to the preview raster (`Arc<Raster>`) and reads the half-scale copy | Lintel replaces a job with the same key and sets the old one's cancel token; a job emits `Msg::Render(RenderEvent)` through its `Emitter` (PLT-410, PLT-411) |

Why one backend thread: SANE is not thread-safe, `sane_init` and `sane_exit` are process-wide, and several backends misbehave when calls come from more than one thread. Serializing every call on one thread makes the rule structural (PLT-6).

**Commands.** `Discover`, `Open(DeviceId)`, `Close`, `Set(OptionId, OptionValue)`, `Preview(ScanRequest)`, `Scan(JobPlan)`, `Shutdown`. Each is answered by events: `Devices(..)`, `Opened(Capabilities)`, `OptionSet(SetOutcome)`, `Capabilities(..)`, `PageStarted(PageParams)`, `Rows { page, first_row, rows }`, `PageDone`, `JobDone`, `Failed(ScanError)`, `Cancelled`.

**Cancel.** A shared `Arc<AtomicBool>` per job. The backend thread checks it between reads and then calls the stream's `cancel` itself, on its own thread. Reads use a bounded buffer (at most 64 KiB or about 100 ms of data) so cancel latency is bounded; where a backend supports non-blocking reads, `platen-sane` uses them with a short poll. The UI shows "Cancelling…" until `Cancelled` arrives and never assumes the device stopped at once. The budget is two seconds from click to idle on the mock backend, measured in a test.

**Progress.** Rows arrive as events. The backend thread coalesces them so the UI gets at most about 15 `Rows` events a second however fast the device is. Fraction is `rows_received / lines` when `lines` is known; when it is not (feeders, some hand scanners), the progress bar is indeterminate and the status text counts rows and pages.

## How the preview fills in

1. The app sends `Preview(request)`: the whole scan area of the chosen source, at the preview resolution (PLT-9), in the chosen mode, at 8 bits.
2. On `PageStarted`, the UI allocates an RGBA8 buffer of `pixels_per_line × lines` filled with the "glass" role colour and shows it.
3. Each `Rows` event is converted to RGBA8 (grey is replicated, 1-bit is expanded, 16-bit is reduced) and copied into the buffer. The app builds a new `Image::from_rgba8` and the view shows it. At 75 dpi an A4 platen is 638 × 877 pixels, about 2.2 MB of RGBA, so rebuilding the image 15 times a second is cheap. A partial-update image API in Lintel would make this cheaper still and is listed as a gap, not a blocker ([lintel-gaps.md](lintel-gaps.md)).
4. The unscanned part shows the glass colour with a hairline at the scan head's row.
5. On `PageDone` the app keeps the raster (as an `Arc<Raster>`, not only the RGBA copy) and shares it with the detect worker and the render worker. It is never copied per selection and never changed: every adjusted picture is derived from it.

A full-resolution scan does not go through the UI row by row. The pipeline worker owns it: the backend's sink (`job::route::Router`) sends a scan page's rows straight to the pipeline over a bounded queue, so the UI gets only progress numbers and, per finished output, a small thumbnail (PLT-430).

## Per-selection adjustments and the live preview

The owner's requirement: when a selection is made, automatic adjustment is worked out from that selection, not from the whole scan; the preview can then be refined before the final scan; and all of it is shown live. The UI side is in [ui.md](ui.md), "Adjustments" and "Live adjustments". This is the shape underneath (PLT-60 to PLT-65).

### The data model

In `platen-core`, from WP-PLT-2. A sketch of the shape this plan assumes; that package settles the names.

```rust
pub struct Selection {
	pub rect: RectMm, pub angle: f64, pub rotation: QuarterTurn, pub included: bool,
	/// Manual values only. Every field is optional: `None` follows the layer below.
	pub adjust: Adjustments,
	pub auto: AutoAdjust,
}

pub struct AutoAdjust {
	/// `None` follows the default's Auto switch.
	pub enabled: Option<bool>,
	/// What was measured from this selection's pixels, and from which pixels.
	pub measured: Option<Measured>,
}

/// Fractions of the range (0.0 to 1.0), so they mean the same at 8 and 16 bits.
pub struct Measured {
	pub black: [f32; 3], pub white: [f32; 3], pub mid: f32,
	pub threshold: f32, pub paper: [f32; 3],
	pub quality: MeasureQuality,   // Good, TooSmall, Flat
	pub key: MeasureKey,           // preview generation + rectangle + angle: stale when any differs
}

/// Every field concrete. The only thing the pipeline accepts.
pub struct ResolvedAdjustments { /* levels, brightness, contrast, ... */ }

/// Pure. effective = default, overlaid by what Auto measured, overlaid by manual values.
pub fn resolve(default: &Adjustments, auto: Option<&Measured>, manual: &Adjustments) -> ResolvedAdjustments;
```

- **Three layers, per field.** The default (`ScanSettings::default_adjust`: the kind's values plus edits made with nothing selected), then `Measured` for the fields Auto supplies (levels; the threshold and the paper colour when those steps are on and set to automatic; per-channel levels when Restore faded colour is on), then the selection's manual values. A manual value always wins (PLT-61).
- **Manual values are sparse.** A selection that has changed nothing holds an empty `Adjustments` and follows the default live. "Copy to all selections" copies the manual values and the Auto switch, never `Measured`.
- **`Measured` is a cache, not a setting.** It can always be recomputed from the pixels and the key says whether it is current. It is saved with the last preview so the window reopens as it was.

### The pipeline

All in `platen-imaging::adjust`, all pure functions of their arguments: no clock, no randomness, no global state, and no threading that could change a result. The same input gives the same bytes.

```text
measure(raster, region, dpi)            -> Measured          statistics of one selection's pixels
resolve(default, measured, manual)      -> ResolvedAdjustments          (platen-core)
render(raster, geometry, resolved, dpi) -> Raster            crop, rotate, straighten, then the chain
render_in_place(raster, region, resolved, dpi) -> Raster     the chain on the selection's bounding box, masked
histogram(raster)                       -> [[u32; 256]; 3]
```

- **`measure`** reads the inner 94% of the selection (3% in from each edge; for a turned selection, the pixels inside the turned rectangle), builds a 256-bin histogram per channel and takes the black and white points at 0.1% of the pixels from each end, the midtone from the median, the automatic threshold by Otsu and the paper colour from the brightest populated peak. Input above preview resolution is box-reduced to about 75 dpi first, so a measurement made from a 600 dpi scan is the same kind of measurement as one made from a preview. Under 32 × 32 pixels it returns `TooSmall`, and with a range under 16 levels `Flat`; both resolve to neutral levels.
- **`render`** is the whole per-output pipeline in the fixed order of [scanner-capabilities.md](scanner-capabilities.md). The scan job calls it with the scan's pixels and resolution; the Items view calls it with the preview's. Nothing else produces an output picture.
- **`render_in_place`** is the same chain without the geometry step, for the Glass view, which shows items as they lie. It returns the bounding box with alpha zero outside the selection. For an unturned selection it is `render` without the crop.
- **The point stage is a table.** Levels, brightness, contrast and gamma compose into one lookup table per channel (256 entries at 8 bits, 65,536 at 16), followed by one saturation mix. A tone-only change therefore costs one table build and one pass, which is what makes a slider drag live.
- **The area corrections** (WP-PLT-23, PLT-220 to PLT-230) are `sharpen`, `descreen`, `remove_dust`, `fix_backlight`, `remove_background` and `enhance_text`, each `(&mut Raster, strength, dpi, &Cancel)` and byte-exact when off. Fix backlighting runs inside the point stage, between the levels table and the brightness, contrast and gamma table (the stage splits only when it is on); the other five run after saturation in the order of scanner-capabilities.md.
- **Sizes are physical.** Every radius, window and speck size is in millimetres and converted with the `dpi` argument, so the same setting covers the same amount of paper in a 75 dpi preview and a 600 dpi scan (PLT-64).
- **Cancellation** is an argument: `render` checks a flag every 32 rows and returns early. A cancelled render returns nothing; it never returns a half-made picture.

### The render worker

Keyed blocking jobs on a Lintel `Pool` of one thread that Platen owns (`platen-render`), separate from the backend thread (which must stay free for the scanner), from the pipeline worker (which belongs to a scan job) and from Lintel's shared pool.

```text
UI thread                                  Render pool (one thread)
  slider moved / selection settled
  generation[id] += 1
  Task::blocking_stream(job)
     .keyed(("render", id))  ──────────▶  the live job with this key gets its cancel token set
     .in_group(&preview_group)            and stops at the next 32-row check; a queued one never runs
     .priority(rank)                      lowest rank first: the active selection, then visible ones, then the rest
                                           [measure] ─▶ RenderEvent::Measured {id, generation, measured}
                                           draft (half scale, if over 1/8 megapixel)
                                              ─▶ RenderEvent::Tile {id, generation, Draft, rgba}
                                           full ─▶ RenderEvent::Tile {id, generation, Full, rgba}
  never sees what a replaced job sent;
  drops any event whose generation is
  older than generation[id]; swaps the
  selection's tile image; one redraw
```

- **Latest wins, no fixed delay.** A newer job for a selection replaces the older one, queued or running. An idle pool starts at once. The 150 ms settle delay in [ui.md](ui.md) applies only to measuring after a move or resize, and it is a `Task::after` keyed per selection (PLT-412).
- **Through Lintel's runtime.** The UI thread never waits. Jobs are Lintel tasks; their messages come back through the job's `Emitter` in order. Lintel drops what a replaced or aborted job sent, and `update` still drops by generation and epoch. A new preview drops the old preview's `TaskGroup`, which aborts every job and timer for it. Progress is not reported per row: the two stages are the progress.
- **Measure and render are one request** when the pixels under a selection changed, so the values in the column and the picture change in the same frame.
- **What is drawn.** The canvas paints the unadjusted preview once, dimmed, and over it one small image per selection (its `render_in_place` tile, with alpha), placed at the selection's bounding box. A change to one selection replaces one small image; the glass picture is not rebuilt. This needs nothing Lintel lacks today (`Image::from_rgba8`, `PaintCx::image_with` into a rectangle); what would make it cheaper is in [lintel-gaps.md](lintel-gaps.md), "For per-selection live adjustment".
- **Scan time.** The job plan takes each ticked selection's `ResolvedAdjustments` from the model as it stands, so the scan uses the values on screen. A selection whose `Measured` is missing or stale (no preview, or the preview is out of date) is planned as "measure at scan": the pipeline worker calls `measure` on the scan's own pixels, then `resolve`, then `render`.
- **As built (WP-PLT-16).** A reconcile step at the end of `update` submits what changed (PLT-241); the settle timer is a keyed `Task::after` (PLT-412); the cache is capped at 32 MB (PLT-234); the histogram is left to WP-PLT-24 (PLT-238); the event types are `TileKind`, `Stage` and `RenderEvent` in `src/render/`. A superseded render stops within about 1 ms at the glass's sizes, but the imaging crate's pre-loop source copy is not cancellable.
- **No GPU.** Everything above is CPU code on plain rasters and is budgeted for the CPU renderer. A GPU would change nothing in the design and is not required.

### Budgets

| What | Budget | Where it is checked |
|---|---|---|
| `measure` on a 1-megapixel selection | 10 ms | `platen-imaging` test, release profile |
| `render`, tone only, on 295 × 443 pixels (10 × 15 cm at 75 dpi) | 5 ms | The same |
| `render`, Photo defaults, on a 1-megapixel preview | 30 ms | The same |
| `render`, Photo defaults, on a 600 dpi 10 × 15 cm item | 1 s | The same |
| Slider step to adjusted pixels on screen, typical selection, Photo defaults | 50 ms at the 95th percentile | App test on the mock backend ([work-packages.md](work-packages.md), WP-PLT-16) |
| The same for a selection covering a 1-megapixel glass | 50 ms to the draft, 250 ms to the full result | The same |
| Cancelling a superseded render | 5 ms | Render pool test |

### Memory

For a 1-megapixel preview (the size PLT-9 aims for; an A4 glass at 150 dpi is 2.2 megapixels and scales these by that much):

| Held | Size | Note |
|---|---|---|
| The preview raster, shared | 3 MB (RGB, 8 bits) | One copy, behind an `Arc` |
| Its half-scale copy for drafts | 0.75 MB | Made once per preview |
| The unadjusted RGBA picture on screen | 4 MB | As before |
| Tiles, one per selection | 4 bytes × the selection's bounding box | Selections that do not overlap add up to at most the glass: 4 MB. Overlap can exceed that |
| Tile cache cap | 32 MB | Least recently shown tiles are dropped first and rendered again when they come into view; the active selection's tile is never dropped |
| Worker scratch | Two float planes of the largest selection, about 8 MB | Reused between renders |
| `Measured` and histograms | About 3 KB per selection | |

Budget: per-selection adjustment adds at most 48 MB of RSS over the plain preview, with 50 selections, checked in a test. Items view tiles are the same cache, keyed by kind (in place, or as saved).

## The scan job

A job is a plan made on the UI thread from the settings and the selections, then executed off it:

```text
JobPlan
  source, mode, depth, resolution
  passes: [ Pass { area_mm, outputs: [ OutputPlan { crop_px, rotate, adjust: Resolved(..) | MeasureAtScan { default, manual }, target } ] } ]
  output: format, format options, naming template, destination, multi-page rule
```

- **Flatbed, one selection.** One pass over the selection's bounding box, snapped outward to device steps.
- **Flatbed, several selections.** One pass over the union when the union's area is at most 1.5 times the sum of the selections' areas, otherwise one pass per selection (PLT-10). Each output is cropped from its pass.
- **Rotated selections.** The pass covers the rotated rectangle's bounding box; `platen-imaging` rotates and crops.
- **Feeder.** No selections. One pass per sheet (two page results per sheet in duplex) until the device reports the feeder is empty.

Per output the pipeline is: assemble the pass's rows into a `Raster` → `render` for that selection (crop, rotate and straighten, then its own adjustments in a fixed order, [scanner-capabilities.md](scanner-capabilities.md)), with `measure` first when the plan says so → encode → write to a temporary file in the destination folder → rename into place. A rename is the last step so a cancelled or failed job never leaves a half-written file under the final name.

**Memory.** A 600 dpi A4 colour page is about 105 MB at 8 bits and 210 MB at 16. The pipeline holds one page at a time and streams rows into the encoder when no step needs the whole page (no rotation, no adjustments that look beyond a row window, and adjustment values already resolved rather than measured at scan). When one pass covers several selections, each output is rendered from the pass in turn and dropped before the next. Budget: peak RSS under 3 times the largest page's raster size. A plan that would exceed 1 GiB for one page warns before it starts.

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
| `scanners/<slug>.toml` | Per-scanner state: last source, mode, resolution, area, the default adjustments, device option values, and named presets. `<slug>` is the backend id plus a hash of the device's stable identity (model and serial or address), never the raw SANE device string, which can change between runs |
| `presets/<name>.toml` | Device-independent presets (P8, built): `version`, `name`, a note of the scanner it was made on, kind, source, colour, depth, resolution, size, format, template, default adjustments, destination if asked (PLT-300 to PLT-302). The file name is made from the name; the name inside decides |
| `last-used.toml` | The settings last used on any scanner, in the shape of a preset: what a scanner with no file of its own starts from (PLT-305) |

A value saved for one scanner is applied to another only through the capability model: each setting is re-validated against what the new device reports and falls back to that device's default when it does not fit. Unknown keys are kept on rewrite so a newer build's file survives an older one. A file that fails to parse is renamed to `*.bad` and defaults are used, with a toast that says so.

Cache (`$XDG_CACHE_HOME/platen/`): the last preview per scanner with its selections, each selection's manual adjustments and what Auto measured, so the window does not open empty and reopens as it was left. Per-selection values are not settings: they live and die with the preview they were made on. State (`$XDG_STATE_HOME/platen/`): the log.

## Testing

| Layer | How | Where |
|---|---|---|
| Model and arithmetic | Unit tests: capability validation, unit conversion, selection snapping, template expansion, collision rules | Each crate |
| Backend contract | One test suite, generic over `Backend`, that the mock passes always and SANE passes when asked | `platen-backend/tests/contract.rs` |
| Mock backend | Synthetic glass: a lid-coloured field with rectangles (photos, a card, a document) at known positions and angles, drawn deterministically. Scripted faults: busy, offline, jam after n pages, slow rows, cancel mid-page | `platen-backend/src/mock/` |
| Imaging | Golden rasters as small PNGs. Detection is scored against the mock's known rectangles (intersection over union of at least 0.9, angle within one degree) | `platen-imaging/tests/` |
| Adjustments | A golden per adjustment function at two strengths; identity at neutral values is exact; `measure` against synthetic rasters with known levels; `resolve` as a table test of the three layers | `platen-imaging/tests/`, `platen-core` |
| Preview equals scan | The job's pipeline and the preview's Items path are run on the same pixels at the same resolution with the same resolved values and must give identical bytes; a second test scans the mock glass at 600 dpi, reduces the result to 75 dpi and compares it with the preview's result within a stated tolerance | `platen-imaging/tests/`, `apps/platen/tests/` |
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
