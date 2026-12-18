# Async first

The plan for owner decision 46: Lintel and Platen become async first, so the app scales as more is built on it. No code is written here. A builder can take WP-UIK-33, WP-UIK-34, WP-PLT-34, WP-PLT-35 and WP-PLT-36 from this document alone; the decisions are numbered `ASYNC-n` here and copied into Lintel's `UIK-n` and Platen's `PLT-n` logs by the package that builds them (ORCH-7).

## Decisions at a glance

| # | Decision | Choice | Why |
|---|---|---|---|
| ASYNC-1 | Executor | Lintel's own small executor in `lintel-core`, written on `std` alone, plus `futures-core` for the `Stream` trait. No tokio, smol or async-executor | Nothing to add to the binary budgets or the licence check, nothing platform-specific for the Windows job, a clock the test harness owns, and no runtime forced on apps |
| ASYNC-2 | Where futures run | On the UI thread, polled between frames by the runtime that owns the window; blocking and CPU work on a bounded pool | The UI thread already owns all state; a future is transport, not a second owner |
| ASYNC-3 | Futures are `Send` | `Task::future` and `Task::stream` require `Send + 'static` even though they are polled on one thread | Keeps the swap to a threaded executor (ASYNC-1's escape hatch) a one-line change that breaks no app |
| ASYNC-4 | Futures are transport, not controllers | A task produces messages; `update` holds every state machine. No long-running `async fn` keeps model state across awaits | The view can only draw what the model holds; a jam half-way through an `async fn` would be invisible to the view and to the drive interface |
| ASYNC-5 | Cancellation | Dropping a task cancels it. A `TaskHandle` aborts on demand; `AbortOnDrop` and `TaskGroup` scope tasks to model state (a selection, a preview, a window). A blocking job sees a `CancelToken` | Every scope Platen has (selection, preview epoch, job, window) maps to one of three owners |
| ASYNC-6 | Keyed replacement | `.keyed(key)` aborts the live task with the same key before starting the new one; `.unique(key)` drops the new one instead | Platen's latest-wins slot, its generation counters and its detection generation become one library feature |
| ASYNC-7 | Stale results | A message from a task that was aborted or replaced is never delivered, checked on the UI thread at delivery | Abort and delivery both happen on the UI thread, so the check has no race; apps stop comparing generations |
| ASYNC-8 | Ordering | Messages from one task arrive in the order it produced them, on the UI thread, through `update`. Task output, proxy messages and `Task::done` share one queue | Platen's event handling already assumes FIFO per source |
| ASYNC-9 | Start-up | New `App::started`, called once per window before its first frame, after the first `appearance_changed` and `width_changed`, in every runner | Closes G-PLT-31e for good; PLT-360's nudge and PLT-164's start-on-Refresh go |
| ASYNC-10 | `Proxy` and `Task::spawn` stay | Both keep their meaning (own thread, messages through a proxy). New `Task::with_proxy` hands a proxy to the model without a thread | Remix Builder, the gallery, file dialogs and Platen's dialogs keep working unchanged |
| ASYNC-11 | Time | The runtime's clock drives timers (`sleep`, `interval`, `Task::after`); the shell wakes at the next deadline; the harness moves the clock by hand | Debounce and settle timers become testable without sleeps |
| ASYNC-12 | Idle | The runtime counts tracked work (ready futures, queued or running blocking jobs, due timers, queued messages, producers holding a `Busy` guard). `is_settled` and the drive interface's `settled` read it | Tests and `lintel-mcp` wait for "nothing left to do" exactly, instead of sleeping or waiting for quiet |
| ASYNC-13 | SANE keeps its one thread | Platen's `BackendThread` stays (PLT-6, PLT-37); its events become a Lintel stream. SANE is never called from the shared pool | SANE is not thread-safe; owner decision 46's default ("SANE's blocking calls go to a blocking pool") is corrected here, see the owner decisions |
| ASYNC-14 | Render on its own pool | The render worker becomes keyed blocking jobs on a Lintel `Pool` of one thread owned by Platen; the slot, `Condvar` and generation code go | The library does latest-wins and cancellation; one dedicated thread keeps today's memory and the guarantee that a scan cannot starve the preview |
| ASYNC-15 | Full-resolution rows skip the UI thread | During a scan the backend's rows go straight to the pipeline over a bounded channel; the UI gets progress numbers only | `docs/architecture.md` already says so, but `job/mod.rs` forwards every row through `update` today |

## Where things stand

Read from the code on 2026-12-18 (Lintel `main` at `77b728d`, Platen `main` at `a4a481f`).

### Lintel

- `crates/lintel-core/src/task.rs`: a `Task<Msg>` is a list of actions: `Message`, `Command` and `Spawn(Box<dyn FnOnce(Proxy<Msg>) + Send>)`. The module says it on purpose: "Core does not choose a thread pool or an async runtime".
- `crates/lintel-core/src/runtime.rs`, `run`: every `Spawn` is a fresh `std::thread::spawn` with a clone of the runtime's proxy. There is no pool, no handle, no cancellation and no record of what is running.
- `crates/lintel-core/src/proxy.rs`: a `Proxy` is an `mpsc::Sender` plus a wake function; the runtime's `pump` drains the inbox. In the shell the wake is `ShellEvent::Wake` on winit's `EventLoopProxy` (`crates/lintel-shell/src/proxy.rs`); the headless runner uses a channel.
- `Runtime::is_settled` says itself that "work running on another thread is not visible here until it posts its result". The drive interface makes up for it with `quiet_ms` (`crates/lintel-drive/src/dispatch.rs`, `settle`).
- `App` (`app.rs`) has no start hook. `take_appearance` returns early when the appearance equals `Appearance::default()`, so an app that starts work in `appearance_changed` never starts on a desktop with no settings portal (G-PLT-31e, WP-UIK-32 owns the fix for the first appearance).
- `lintel-widgets/src/progress.rs`, `ticker`: a thread that sleeps in a loop.
- The shell's event loop is `ControlFlow::Wait` with no deadline (`lintel-shell/src/app.rs`).
- **No async runtime is in the tree for Linux or Windows.** `cargo tree --offline` for both targets: `pollster 0.4.0` (used by `lintel-render`'s GPU set-up and by `rfd`), `futures-core 0.3.34` only through `vello` (GPU feature), `polling` only under winit's Wayland `calloop`. `tokio` and `futures-util` are in `Cargo.lock` for the wasm targets only.

### Platen

| Piece | Today | What it costs |
|---|---|---|
| Backend (`crates/platen-backend/src/thread.rs`, `apps/platen/src/backend.rs`) | One named thread owns the `Backend` and the open `Device`; commands over `mpsc`; events through an `EventSink` that the app implements over `Proxy`; cancel is a shared flag checked between 64 KiB reads (PLT-6, PLT-37) | Correct and SANE-safe. Started from a `Task::spawn` in `appearance_changed` because a `Proxy` exists only inside a task (PLT-81), then handed back through `Msg::BackendStarted(Handoff)` |
| Render worker (`src/render/{slot,worker,mod}.rs`) | One long-lived thread; a `Mutex` and `Condvar` slot map with one waiting request per selection, an `AtomicU64` generation per selection checked every 32 rows, a preview epoch, a quit flag, ranks for the active selection first, settle timers as `Condvar` timeouts (PLT-231 to PLT-233) | About 640 lines of concurrency code in the app. Events wait in an `Outbox` until a `Task::spawn` hands the worker a proxy. Measured: slider step to frame, median 5.4 to 5.5 ms, 95th percentile 5.5 ms against 33 and 50 (`~/Documents/Liminal HQ/Platen/WP-PLT-16/README.md`) |
| Scan job (`src/job/{mod,pipeline}.rs`) | A pipeline thread per job takes `Work` over `mpsc`; the UI thread forwards every `BackendEvent::Rows` to it; results come back through a proxy inside a `Task::spawn` | Full-resolution rows (up to 210 MB a page at 600 dpi, 16 bits) pass through the UI queue and `update` |
| Feeder (`src/job/feeder.rs`) | The same worker shape; the jam is a model state (`Stage::Jammed`) and a dialog; Continue starts the backend's job again | The state machine is already in `update`, which is right (ASYNC-4) |
| Detection (`src/preview/detect.rs`) | A thread per run; a generation counter drops stale answers | Hand-rolled latest-wins |
| Test hooks | `with_job_sink`, `with_detect_sink`, `with_render_sink` bypass `Task::spawn`; 15 `thread::sleep` polling loops in 7 test files (`tests/common/{mod,rig}.rs`, `tests/live_preview.rs` and others) | Tests that sleep, and production paths the tests do not take |
| Start-up (PLT-360, PLT-164) | The first layout sends the shell an appearance a millionth of a text scale off the default so `appearance_changed` runs; Refresh starts the backend when no appearance came | A workaround for the missing hook |

## The executor

### Options

Sizes are estimates from the crates' usual footprint, not measurements; WP-UIK-33 measures the chosen one with `cargo xtask size` before and after. The budgets are Lintel's (`SPEC.md`, UIK-17, UIK-230): the gallery's release binary under 24 MB with GPU and CPU, under 13 MB CPU only (12 before UIK-230).

| Option | Crates added | Binary, estimate | Windows | Deterministic tests | Forces a runtime on apps |
|---|---|---|---|---|---|
| **Lintel's own, `std` only** (chosen) | `futures-core` (traits only, no dependencies, MIT or Apache-2.0, already in the GPU build) | 30 to 80 KB | Nothing platform-specific: threads, `Mutex`, `Condvar`, `std::task::Wake`, and the existing proxy wake | Full: the harness owns the clock and can see every task | No |
| `async-executor` with `async-task` (smol family) | About seven (`async-task`, `concurrent-queue`, `fastrand`, `futures-lite`, `slab`, `pin-project-lite`, `async-lock`), more with `async-io` for timers (`polling`, `rustix`) | 80 to 250 KB | Works; `async-io` brings its own reactor thread | Partial: its timers use the wall clock; a manual clock means writing timers anyway | No, but apps meet two task systems |
| tokio (`rt`, `time`, `sync`) | `tokio`, `pin-project-lite`, and more as features grow | 200 to 500 KB | Works | Only with `test-util`'s paused time, which is global per runtime and knows nothing of frames | Yes in practice: a tokio runtime cannot be driven by winit's loop, so it would live on its own threads and own the timers |
| No executor; keep threads and add helpers | None | 0 | — | As today: no | No |

### Recommendation

Lintel's own executor (ASYNC-1). It is a small amount of code (a task slab, a ready queue fed by wakers, a priority queue in front of a few threads, a timer heap) and every part of it is something the harness must see anyway: a borrowed executor would still need Lintel's own idle accounting, clock and keyed replacement around it. It adds no licence to `deny.toml` and no crate the Windows job has not built.

Apps are not tied to it. A future from any runtime that is woken by its own threads (a tokio `JoinHandle`, an `async-channel` receiver, a `oneshot`) can be awaited inside `Task::future`, so an app that needs tokio for network code runs its own tokio runtime and awaits its handles. WP-UIK-33 proves this with a test future woken from a foreign thread.

**The swap if the owner prefers a runtime.** Everything an app sees is `Task`, `TaskHandle`, `TaskGroup`, `CancelToken`, `Pool`, `channel` and the timers; the executor is private to `crates/lintel-core/src/exec/`. The UI-thread half must stay Lintel's (no runtime can be driven by winit's loop), but the blocking pool is one line: `pub(crate) type Blocking = pool::Threads;` in `exec/mod.rs` becomes `tokio_pool::Tokio` behind a `tokio` cargo feature, with an adapter file of about a hundred lines.

### How it works

- **The local executor.** Each `Runtime` (one per window, dialogs included) owns a slab of boxed futures, a ready queue (`Arc<Mutex<VecDeque<TaskId>>>`) and a waker per task (`std::task::Wake` on an `Arc`) that pushes the id once, guarded by a "queued" flag, and calls the runtime's existing wake function. In the shell that is `ShellEvent::Wake`; nothing new reaches winit.
- **The pump.** `Runtime::pump` becomes: fire due timers, poll each ready task at most once, take the inbox, run `update` for everything queued, repeat while work is ready. A task's first poll happens after the `update` that returned it, never inside it, so nothing re-enters `update`.
- **A time slice.** A pump stops after 4 ms of polling and updates (half the 8 ms CPU frame budget) and wakes the loop again, so input and paint are never starved. A single poll over 2 ms writes one line to standard error in debug builds with the task's label.
- **One inbox.** The inbox carries `(Option<TaskId>, Msg)`: proxy messages have no id, task output has one. Delivery drops output whose task was aborted (ASYNC-7).
- **The blocking pool.** A process-wide pool, made on first use, of `available_parallelism − 1` threads clamped to 1..=4, with a priority queue (lower first, first in first out within a priority). Apps can make their own `Pool` (Platen's render and job pools). A pool of one thread runs its jobs in order, which is all a "serial lane" for a non-thread-safe library needs.
- **Timers.** A heap of deadlines on the runtime's clock (the one `Runtime::advance` already keeps for animations). `Runtime::next_deadline()` tells the shell when to wake; the shell sets `ControlFlow::WaitUntil`. With no timers the loop waits as it does today, so the idle budget (no redraws, RSS 100 MB or less) holds.
- **Idle accounting.** A counter of tracked work per runtime (ASYNC-12). Waiting is not work: a future parked on a waker, a stream whose producer is quiet, a pool job blocked in Lintel's `recv_blocking`, a timer not yet due. `Task::spawn` threads are untracked, as today.

## The `Task` API

In `lintel_core::task` and `lintel_core::exec`. Names are settled here; a builder may change a name only with a recorded decision.

### Starting work

```rust
impl<Msg: Send + 'static> Task<Msg> {
	/// Polls `future` on the UI thread; its output goes through `update`.
	pub fn future(future: impl Future<Output = Msg> + Send + 'static) -> Task<Msg>;

	/// Polls `stream` on the UI thread; each item goes through `update`, in order. The task ends with the stream.
	pub fn stream(stream: impl Stream<Item = Msg> + Send + 'static) -> Task<Msg>;

	/// Runs `work` on a blocking pool (the shared one unless `.on(pool)`); its result goes through `update`.
	pub fn blocking(work: impl FnOnce(&CancelToken) -> Msg + Send + 'static) -> Task<Msg>;

	/// Runs `work` on a blocking pool; it sends any number of messages through `emit` as it goes.
	pub fn blocking_stream(work: impl FnOnce(&Emitter<Msg>, &CancelToken) + Send + 'static) -> Task<Msg>;

	/// Sends `message` after `delay` on the runtime's clock (WP-UIK-34).
	pub fn after(delay: Duration, message: Msg) -> Task<Msg>;

	/// Hands a proxy to `f` on the UI thread, at once, and runs the message it returns. No thread.
	pub fn with_proxy(f: impl FnOnce(Proxy<Msg>) -> Msg + 'static) -> Task<Msg>;

	/// Unchanged: `work` on a thread of its own, reporting through the proxy. For work that waits on a person
	/// (a file dialog) or never ends.
	pub fn spawn(work: impl FnOnce(Proxy<Msg>) + Send + 'static) -> Task<Msg>;
}
```

`Stream` is `futures_core::Stream`, so any stream from the ecosystem fits. Inside a future, blocking work is awaited with the free functions:

```rust
/// Runs `work` on the shared pool and resolves to its result. Dropping the future cancels the token.
pub fn blocking<T: Send + 'static>(work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> Blocking<T>;

/// The same on a given pool.
pub fn blocking_on<T: Send + 'static>(pool: &Pool, work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> Blocking<T>;

/// Resolves after `delay` on the clock of the runtime polling it. Polled anywhere else it panics in debug builds.
pub fn sleep(delay: Duration) -> Sleep;

/// Yields every `period` on that clock; missed ticks are skipped, not bunched.
pub fn interval(period: Duration) -> Interval;
```

### Shaping a task

Each applies to the one async action in the task (a debug assertion checks there is exactly one).

```rust
impl<Msg> Task<Msg> {
	/// Aborts the live task with this key first: latest wins.
	pub fn keyed(self, key: impl Into<TaskKey>) -> Task<Msg>;
	/// Drops this task if one with the key is live: first wins (a second Refresh does nothing).
	pub fn unique(self, key: impl Into<TaskKey>) -> Task<Msg>;
	/// Aborted with the group.
	pub fn in_group(self, group: &TaskGroup) -> Task<Msg>;
	/// Blocking jobs: the pool's queue order, lower first. Default 128.
	pub fn priority(self, priority: u8) -> Task<Msg>;
	/// Blocking jobs: run on `pool` instead of the shared one.
	pub fn on(self, pool: &Pool) -> Task<Msg>;
	/// Does not hold the runtime unsettled (a watcher that never ends).
	pub fn untracked(self) -> Task<Msg>;
	/// A name for panics, slow-poll warnings and the harness's "still running" list.
	pub fn label(self, label: &'static str) -> Task<Msg>;
	/// The task and a handle to it.
	pub fn with_handle(self) -> (Task<Msg>, TaskHandle);
}

/// `("render", 7)`, `"detect"` or `("settle", 7)`. Keys are per runtime.
pub struct TaskKey { /* &'static str and u64 */ }
```

### Cancelling

```rust
/// Clone, Send. Dropping a handle does nothing; the task runs on.
impl TaskHandle {
	pub fn abort(&self);
	pub fn is_finished(&self) -> bool;
	/// A guard that aborts the task when dropped: keep it in the model beside what the task is for.
	pub fn abort_on_drop(self) -> AbortOnDrop;
}

/// Every task started `.in_group(&group)`; dropping the group aborts them all.
impl TaskGroup {
	pub fn new() -> TaskGroup;
	pub fn abort_all(&self);
}

/// What a blocking job checks. Set when its task is aborted, replaced, in a dropped group or its window closes.
impl CancelToken {
	pub fn is_cancelled(&self) -> bool;
	/// For code that takes a flag, such as `platen_imaging::adjust::Cancel::Flag`.
	pub fn flag(&self) -> &AtomicBool;
}
```

- **By drop.** A future that is dropped is cancelled at its next await. Closing a window drops its runtime and every task in it; blocking jobs see their token.
- **By handle.** `TaskHandle::abort`, from the model, usually on a message ("Cancel").
- **Scoped to model state.** An `AbortOnDrop` in a selection's entry ends that selection's work when the selection is removed. A `TaskGroup` per preview replaces Platen's preview epoch: a new preview drops the old group.
- **What abort means for a blocking job.** Queued: removed from the queue, never run. Running: its token is set, and whatever it returns or emits afterwards is dropped at delivery. Lintel cannot stop a thread; the job must look at its token (Platen's renders do, every 32 rows).

### Streams from threads, and channels

```rust
/// Clone, Send. `send` returns false once the task is aborted or the window is gone, so a producer can stop.
impl<Msg> Emitter<Msg> {
	pub fn send(&self, message: Msg) -> bool;
}

/// An unbounded or bounded channel between any threads. The receiver is a `Stream` and also blocks on a pool thread.
pub fn channel<T: Send>() -> (Sender<T>, Receiver<T>);
pub fn bounded<T: Send>(capacity: usize) -> (Sender<T>, Receiver<T>);

impl<T> Sender<T> {
	/// Never blocks on an unbounded channel; fails when the receiver is gone.
	pub fn send(&self, value: T) -> Result<(), Closed<T>>;
	/// Bounded: waits for room, or until `cancel` is set.
	pub fn send_blocking(&self, value: T, cancel: &AtomicBool) -> Result<(), Closed<T>>;
}

impl<T> Receiver<T> {
	/// For a pool job. While it waits the job counts as idle (ASYNC-12).
	pub fn recv_blocking(&self) -> Option<T>;
}

/// Held by a producer Lintel cannot see (a thread of the app's own) while it is working: the runtime is not settled.
impl<Msg> Proxy<Msg> {
	pub fn busy(&self) -> Busy;
}
impl<T> Sender<T> {
	pub fn busy(&self) -> Busy;
}
```

### Ordering

1. Messages from one task are delivered in the order it produced them (a stream's items, an emitter's sends).
2. Every message is delivered on the UI thread, through `update`, one at a time.
3. Task output, proxy messages and `Task::done` share one queue. `Task::done` messages run in the same flush as the `update` that returned them, before any later task output.
4. Nothing is promised between two tasks beyond arrival order.
5. After `abort`, `.keyed` replacement or a group drop returns, no message from the old task is delivered (ASYNC-7).

### Errors and panics

- A task has no error type: its message carries the `Result`, as Platen's `BackendEvent::Failed` does now.
- A panic in a poll is caught (`catch_unwind`), the task is dropped and nothing is delivered for it. A panic in a blocking job is caught on its pool thread, which carries on.
- The app is told through a new default method; the default writes the label and the panic text to standard error:

```rust
/// A task panicked. Nothing more comes from it. Does nothing but report by default.
fn task_failed(&mut self, failure: &TaskFailure) -> Task<Self::Msg> {
	Task::none()
}
```

### The first message

```rust
/// Called once, before the window's first frame is painted, after the first `appearance_changed` and
/// `width_changed`. Start long-lived work here.
fn started(&mut self) -> Task<Self::Msg> {
	Task::none()
}
```

**What Lintel guarantees.** For every window (the main window, each dialog window, the headless runner's and the harness's), the runtime calls `appearance_changed` with the shell's first report, default or not (WP-UIK-32, G-PLT-31e), then `width_changed`, then `started`, exactly once each, before the first frame is painted and before any message from a task is handled. A task returned by `started` is running when the first frame is on screen. The harness calls `started` in `Harness::builder().build()`, so tests take the same path as the window.

### Compatibility

- `Task::spawn` and `Proxy` keep their meaning and their tests; `Task::spawn` is not deprecated. It is the right tool for a thread that waits on a person or never ends.
- `Task::none`, `done`, `command`, `batch`, `and` and `is_none` are unchanged, and `batching_keeps_order` still passes.
- Remix Builder (`docs/handover-remix-builder.md` in Lintel) streams `rl` through `Task::spawn` and needs no change.

## Platen on the new tasks

### Start-up and the first search (PLT-360)

`Platen::started` returns the theme task, a `Task::blocking` that builds the backend from the factory and answers `Msg::BackendStarted(Handoff)`, and the stream of backend events (below). The app is in Searching from construction, as now. Deleted: `nudge_appearance`, `startup_appearance`, the `nudged` field, the start in `appearance_changed`, and the backend start in `Msg::Refresh` (PLT-164). `tests/first_search.rs` keeps its slow factory and passes with no nudge. G-PLT-31e is closed in `docs/lintel-gaps.md` and PLT-360 and PLT-164 are marked superseded.

### The backend and SANE

The backend keeps its thread (ASYNC-13). `platen-backend` stays free of Lintel.

- In `started`, the app makes `let (tx, rx) = exec::channel::<Msg>()`, returns `Task::stream(rx).untracked().label("backend events")`, and gives `BackendThread::spawn` a `StreamSink(tx)` that wraps each event as `Msg::Backend`. The `ProxySink` goes.
- The thread tells the runtime when it is working: `EventSink` gains two default methods, `busy(&self)` and `idle(&self)`, called around each command (an additive change to `thread.rs`); the app's sink holds a `Busy` from `tx.busy()` in between. `settled` is then false while a discovery, an open or a preview runs, and true while the thread waits.
- Commands, cancel (PLT-37) and shutdown are unchanged.
- **A SANE call that cannot be interrupted** (an `open` on a network scanner that times out after half a minute) holds the one thread, and later commands wait behind it. That is the price of PLT-6, and it is not new. The UI already shows Connecting; it gains the time waited in the status text after 5 s ("Still connecting… 12 s"), from a `Task::after` tick while the state lasts.

### The render worker

The worker becomes keyed jobs on a Lintel pool of one thread (ASYNC-14).

- `render::Render` owns `pool: Pool` (`Pool::new("platen-render", RENDER_THREADS)`, `RENDER_THREADS = 1`) and `group: TaskGroup` for the current preview.
- `render_reconcile` returns, per selection that differs, `Task::blocking_stream(render_job).on(&pool).keyed(("render", id)).in_group(&group).priority(rank)`, where `rank` is today's order (the active selection 0, visible ones 1, the rest 2). The job emits `Msg::Render(Measured | Tile(Draft) | Tile(Full) | Empty)` as now, and passes `Cancel::Flag(token.flag())` to `platen_imaging::adjust`.
- A new preview replaces `group`: everything for the old raster is aborted. A removed selection aborts its key.
- The histogram is `Task::blocking(..).on(&pool).keyed("histogram").priority(250)`: renders go first, as now.
- The half-scale draft raster moves from the worker's local variable to a `OnceLock<Arc<Raster>>` beside the preview's `Arc<Raster>`; the first job that needs it fills it.
- The 150 ms settle timer (PLT-233) moves to the UI: `Task::after(SETTLE, Msg::Render(Settle { id, ticket })).keyed(("settle", id))`. Re-arming replaces it; a release still measures at once.
- Deleted: `slot.rs` (`Shared`, `Inner`, the `Condvar`, `next`, `superseded`), `worker::spawn`, `Outbox`, `install_sink`, `sink_asked`, the `Task::spawn` that hands over a proxy, and the quit flag. `Counters` stay for `platen.state` and the tests, incremented by the job. The `installed`/`requested` keys of PLT-241 stay: they are how reconcile knows what to ask for.
- **Budgets.** The path keeps the same hops as today (a queue push and a wake to the worker, a channel send and a wake back), so the measured median of 5.5 ms should move by well under a millisecond against the 33 ms median and 50 ms 95th percentile budget. The package measures before and after with `cargo test --release --test adjust budget -- --nocapture` and the live preview test, and treats more than 1 ms of regression in the median as a finding to fix before merge. A superseded render still stops within 5 ms; a handle drag keeps its 16 ms redraw; 50 selections stay under 48 MB.
- **Why not the shared pool.** Detection, file writing and other apps' work would compete with the active selection's picture, and several render threads would multiply the 8 MB scratch against the 48 MB budget. One thread is today's behaviour; a second is a one-line change once memory is measured (owner decision below).

### The scan job and the feeder

- **Rows skip the UI thread (ASYNC-15).** The app's backend sink becomes a router. While a scan job runs (from `PageStarted { job: Scan }` to `JobDone`, `Failed` or `Cancelled`), each `Rows` event's bytes go to the pipeline over `exec::bounded::<Work>(16)` with `send_blocking(.., &backend_cancel)`, so a slow disk slows the scanner instead of filling memory and a cancel still gets through; the UI gets `Msg::Job(JobMsg::Progress { page, rows })`. Preview rows still go to the UI, which draws them (2.2 MB for an A4 glass).
- **The pipeline** is `Task::blocking_stream(pipeline::run).on(&job_pool).with_handle()`, where `job_pool` is `Pool::new("platen-job", 1)`: a job holds its thread for minutes, so it must not take a shared pool thread. It reads `Work` with `recv_blocking` (idle while it waits for the person at a jam or at Save), checks its `CancelToken` where it checks `spec.cancel` today, and emits `JobMsg`. The `JobState` keeps the handle; Cancel calls `abort` and `BackendThread::cancel`, as now.
- **The feeder and the jam** stay a state machine in `update` (ASYNC-4). The jam dialog, Continue, Save and Discard are unchanged; only the transport changes.
- Deleted: `job_sink`, the `Mutex<Proxy>` emitter, `Spec::cancel`'s `Arc<AtomicBool>` (the token replaces it), `std::thread::spawn` in `begin`.
- **Quit mid-page.** `close_requested` during a job asks first, as the jam dialog does (copy in `messages/en-CA/job.toml`); quitting cancels the job and the backend, waits up to `QUIT_GRACE` (2 s) for `Cancelled`, then quits regardless. `BackendThread`'s `Drop` joins its thread; after the grace the app calls `Command::Quit` and the process exits without waiting for a SANE call that will not return.

### Detection

`start_detect` returns `Task::blocking(move |_| Msg::Detect(find(..))).keyed("detect").in_group(&preview_group)`. The generation check in `detected` stays one package as a debug assertion, then goes. `find` cannot be cancelled part way (`platen_imaging::detect` has no cancel argument) and takes tens of milliseconds on a preview, so a superseded run finishes on its pool thread and its answer is dropped. `detect_sink` goes.

### Everything else

| Where | Today | After |
|---|---|---|
| `job/mod.rs`, `open_path` | `Task::spawn` | `Task::blocking` |
| `job/mod.rs`, `ask_about_size`; dialogs that wait on a person | `Task::spawn` | Unchanged |
| Chooser and Preferences sinks (`app.rs`) | A `Task::spawn` thread to get a proxy | `Task::with_proxy` |
| Toasts with a timeout | No timeout, partly for want of a ticker (PLT-144) | Unchanged here; `Task::after` makes a timeout possible later |

## Testing

### How the harness drives tasks

`lintel-test`'s `Harness` gains:

```rust
impl<A: App> Harness<A> {
	/// Delivers queued messages, polls ready futures and waits (on a condition variable, never a sleep) for tracked
	/// blocking jobs, until nothing tracked is left. Panics after 10 s of wall time, listing what is still running by label.
	pub fn run_until_idle(&mut self) -> &mut Self;
	/// One pump: what the shell does on a wake.
	pub fn step(&mut self) -> &mut Self;
	/// Unchanged name: moves the clock `ms` on. Due timers fire, then `run_until_idle`.
	pub fn advance(&mut self, ms: u64) -> Outcome;
	/// Pool jobs run on the test thread, in queue order, inside `run_until_idle`, for tests of exact message order.
	pub fn inline_blocking(self) -> Self;
}
```

- **Time is virtual in the harness.** It moves only with `advance`, the clock animations already use; `sleep`, `interval` and `Task::after` read it. A test of the 150 ms settle is `advance(149)`, check nothing, `advance(1)`, check the measurement.
- **Threads stay real by default.** Blocking jobs run on pool threads in tests as in the app, so a test exercises the code that ships; `run_until_idle` makes the checkpoint exact. Results are deterministic because the work is (renders are pure functions, PLT-62) and because stale output is never delivered.
- **Inline mode** runs pool jobs on the test thread in order. A job that waits for something only the UI can send deadlocks there, so it is for unit tests of ordering, not for the app's integration tests.
- **The release budgets** (live preview latency, adjust budgets) run with real threads and the real clock; `run_until_idle` replaces their polling loops, not their timing.

### Goldens and the drive interface

- Goldens are taken after `run_until_idle`. No golden should change in any of the packages: a changed golden is a bug unless the package says why.
- `Runtime::is_settled` becomes "no queued message, no animation frame wanted, no tracked work" (ASYNC-12). The drive interface's `settled` reads it, so `lintel-mcp`'s `wait_for {"settled": true}` waits through a preview, a render and a detection exactly. `quiet_ms` stays accepted for old scenarios and is no longer needed; the `frame_stamp` waits are unchanged.
- Platen's `make e2e` passes three runs in a row on each Platen package's branch, with no scenario edited except to drop a `quiet_ms` that is no longer needed.

### Migrating the existing tests

- **Lintel.** The progress ticker's tests move to `advance`; `Task` and `Proxy` tests stay. New tests in `crates/lintel-core/tests/exec.rs`: ordering within a task, keyed replacement drops stale output, group and window drop cancel, `CancelToken` seen by a running job, a panic in a poll and in a job reported through `task_failed`, a foreign-thread waker, the time slice, idle accounting with `Busy` and `recv_blocking`, `started` called once in each runner.
- **Platen.** The 15 sleep loops in `tests/common/{mod,rig}.rs`, `tests/live_preview.rs` and the four other files become `run_until_idle` or `advance`. `with_job_sink`, `with_detect_sink` and `with_render_sink` are deleted with the code they bypass; `Rig`'s `with_detect_sink(|_| {})` becomes the Detect after preview setting turned off. The render slot's unit tests become tests of reconcile (which keys it asks for, in which priority) plus Lintel's own keyed-task tests. `platen-backend`'s tests do not change.
- **No test sleeps** in any file a package touches when it is done; a grep for `thread::sleep` in `apps/platen/tests` is empty after WP-PLT-36.

## Packages and order

```text
WP-UIK-32 ──▶ WP-UIK-33 ──▶ WP-UIK-34
WP-UIK-33 + WP-PLT-33 ──▶ WP-PLT-34
WP-PLT-34 + WP-UIK-34 ──▶ WP-PLT-35 ──▶ WP-PLT-36
```

| May run together | Why it is safe |
|---|---|
| WP-UIK-34 and WP-PLT-34 | Different repositories; WP-PLT-34 needs only WP-UIK-33 |
| Anything else | In sequence: the Lintel packages share `runtime.rs` and `task.rs`; the Platen packages share `app.rs`, `msg.rs`, `backend.rs` and `tests/common/` |

At most two builders at once. The Lintel packages are layers of the `gh stack` (ORCH-9), WP-UIK-33 on WP-UIK-32 and WP-UIK-34 on WP-UIK-33, each with its PR text in `~/Documents/Liminal HQ/Rust UI toolkit/<package>/PR.md`. Platen builds against Lintel's local `main` once the orchestrator has merged the layer it needs.

### WP-UIK-33 — Async tasks in Lintel

- **Finish line.** The executor of "How it works" without timers; `Task::future`, `stream`, `blocking`, `blocking_stream`, `with_proxy`; `.keyed`, `.unique`, `.in_group`, `.priority`, `.on`, `.untracked`, `.label`, `.with_handle`; `TaskHandle`, `AbortOnDrop`, `TaskGroup`, `CancelToken`, `Pool`, `Emitter`, `channel`, `bounded`, `Busy`; the free `blocking` and `blocking_on`; the ordering, stale-output and panic rules; `App::started` and `App::task_failed`; idle accounting read by `is_settled` and the drive interface; the harness's `run_until_idle`, `step` and `inline_blocking`. The shell and the headless runner call `started`. `Task::spawn` and `Proxy` unchanged. Lintel's `SPEC.md` (app loop), `docs/architecture.md`, `docs/testing.md` and `docs/decisions.md` (ASYNC-1 to 10 and 12 as UIK ids) updated; the gallery gains one page that runs a keyed blocking job with a Cancel button.
- **Files owned.** `crates/lintel-core/src/{task,proxy,app,runtime,lib}.rs`, new `crates/lintel-core/src/exec/**`, `crates/lintel-core/Cargo.toml` (`futures-core`, pinned with `=`), `crates/lintel-core/tests/exec.rs`, `crates/lintel-test/src/{harness,drive}.rs`, `crates/lintel-drive/src/dispatch.rs` (settled only), `crates/lintel-shell/src/{app,headless}.rs` (calling `started` only), the gallery's new page, the docs above.
- **Must not touch.** `lintel-widgets` (the ticker waits for WP-UIK-34), `lintel-render` and its `pollster` use, `third_party/winit`, the shell's Windows and Linux platform code, existing goldens.
- **Budgets.** CPU-only and combined gallery binaries grow by at most 100 KB each (`cargo xtask size`, before and after in the decision) and stay under 13 MB and 24 MB. One new crate (`futures-core`); `cargo deny` passes. With no task running, the core speed budget (UIK-76) and the idle budget are unchanged. Release test: a blocking job's result reaches `update` within 1 ms at the 95th percentile of its return; a future woken from another thread is polled within 1 ms.
- **Tests.** `make validate`; the new `exec.rs` list in "Migrating the existing tests"; the Windows job green; existing goldens unchanged.

### WP-UIK-34 — Timers and virtual time

- **Finish line.** `sleep`, `interval` and `Task::after` on the runtime's clock; `Runtime::next_deadline`; the winit shell and the headless runner wake at the deadline with `ControlFlow::WaitUntil` (and wait as now with none); the harness's `advance` fires timers and runs to idle; `progress::ticker` rebuilt on `interval` with no thread and no sleep, same signature. Decisions ASYNC-11 as a UIK id.
- **Files owned.** `crates/lintel-core/src/exec/timer.rs`, the timer parts of `runtime.rs`, `crates/lintel-shell/src/{app,headless}.rs`, `crates/lintel-test/src/harness.rs` (`advance`), `crates/lintel-widgets/src/progress.rs`, their tests and docs.
- **Must not touch.** Other widgets, `lintel-render`, `third_party/winit`.
- **Budgets.** In the shell a timer fires within one frame (16 ms) of its deadline on Linux, and within 32 ms on Windows, whose default timer resolution is about 15.6 ms. An idle window with no timer makes no wakes and no redraws.
- **Tests.** Virtual-time tests for `sleep`, `interval` (skipped ticks), `after` with `.keyed` (debounce); a shell test that a 50 ms timer wakes a sleeping loop; the progress tests on `advance`; the Windows job.

### WP-PLT-34 — Platen starts and talks to the backend through tasks

- **Finish line.** "Start-up and the first search", "The backend and SANE" (without the Still connecting tick, which needs WP-UIK-34 and goes in WP-PLT-35), "Detection" and the `with_proxy` and `open_path` rows of "Everything else". PLT-360 and PLT-164 superseded, G-PLT-31e closed, `docs/architecture.md`'s Threads table and PLT-81 rewritten. The shared test helpers (`tests/common/**`) run tasks through the harness with no sleeps.
- **Files owned.** `apps/platen/src/{app,backend,msg}.rs`, `src/preview/detect.rs`, `src/scanner/chooser.rs` and `src/dialogs/preferences.rs` (proxy wiring only), `crates/platen-backend/src/thread.rs` (the two default `EventSink` methods only), `tests/{first_search,scanner,detect}.rs`, `tests/common/**`, `docs/{architecture,decisions,lintel-gaps,progress}.md`.
- **Must not touch.** `src/render/**`, `src/job/**`, `src/preview/` other than `detect.rs`, `crates/` other than the one file, goldens.
- **Budgets.** Cancel to idle 2 s on the mock (SPEC limit); the first search starts on the harness, the headless runner and a window with no settings portal.
- **Tests.** `make validate`; the app tests twice; `make e2e` three times; `first_search.rs` with no nudge; a test that two Refresh presses run one discovery (`.unique`); a stale detection answer never reaches the selections.

### WP-PLT-35 — The render worker becomes keyed jobs

- **Finish line.** "The render worker" in full, and the Still connecting tick. `slot.rs` is gone; `worker.rs` holds only the job function. PLT-231 and PLT-233 superseded; PLT-63's "one long-lived render worker" reworded.
- **Files owned.** `apps/platen/src/render/**`, `tests/live_preview.rs`, the budget part of `tests/adjust.rs`, the registration lines in `app.rs` and `msg.rs`, `src/scanner/states.rs` for the tick, the docs.
- **Must not touch.** `src/job/**`, `src/preview/**`, `crates/`, goldens.
- **Budgets.** Live preview median 33 ms and 95th percentile 50 ms (hard), regression against the measured 5.5 ms median under 1 ms; a superseded render stops within 5 ms; drag redraw 16 ms; 48 MB for 50 selections; the full 1-megapixel selection's draft in 50 ms and full picture in 250 ms.
- **Tests.** Every test in `live_preview.rs` on `run_until_idle` and `advance`; the settle tests on virtual time; a burst of fifty changes still ends on the last value with a handful of renders; tile checksums before and after the package equal.

### WP-PLT-36 — The scan job and the feeder on tasks

- **Finish line.** "The scan job and the feeder" in full: the row router, the pipeline on `platen-job`, the token, quit mid-page with its question. `docs/architecture.md`'s "How the preview fills in" and "The scan job" say where rows go. No `thread::sleep` left in `apps/platen/tests`.
- **Files owned.** `apps/platen/src/job/**`, `src/backend.rs` (the router), `src/dialogs/jam.rs` if the quit question shares it, `messages/en-CA/job.toml`, the registration lines in `app.rs` and `msg.rs`, `tests/{scan,feeder,scan_screens,feeder_screens}.rs`, the docs.
- **Must not touch.** `src/render/**`, `src/preview/**`, `crates/`.
- **Budgets.** Cancel to idle 2 s; peak memory under 3 times the largest page (SPEC limit); a test counts the bytes that reach `update` during a 600 dpi scan and finds only progress numbers; quit mid-page exits within `QUIT_GRACE` plus 0.5 s on the mock.
- **Tests.** Scan, cancel mid-page, a jam with Continue, Save and Discard, the feeder all-in-one file, a slow pipeline throttling the backend without losing a row, quit mid-page; `make e2e` three times.

## Risks

| Risk | What could go wrong | What the plan does |
|---|---|---|
| Announcement order | The runtime keeps one polite and one assertive announcement slot (`runtime.rs`, `announce_with`). With more messages per pump, a second announcement in the same pump replaces the first before a screen reader reads it | WP-UIK-33 queues announcements and gives the accessibility tree one per update, oldest first, with a test that two announcements from two tasks in one pump both reach the tree in order |
| Shutdown or cancel while a scan is mid-page | The window closes and the backend thread is dropped while SANE reads; the scanner head is left mid-glass, or quit hangs | Quit asks first during a job; cancel and wait `QUIT_GRACE`; `BackendThread` still stops the stream on its own thread (PLT-37); after the grace the process exits. Tested on the mock with slow rows |
| A SANE call that cannot be interrupted | An `open` or `start` blocks for many seconds; commands queue; cancel flags are not seen inside the call | Accepted (PLT-6): one thread is the only safe way. The UI says how long it has waited. No second SANE thread is ever started |
| Memory across await points | A future or a running blocking job keeps a large raster alive after it was superseded; rows pile up in an unbounded queue | Rasters travel as `Arc`; scan rows never enter the UI queue (ASYNC-15) and use a bounded channel; aborted jobs see their token at the next 32-row check; the 3× page and 48 MB limits are tested |
| wgpu and pollster | Someone calls `pollster::block_on` inside a task and stalls the UI thread, or moves GPU set-up onto the executor | Left as is: `lintel-render` blocks on wgpu's set-up once, before the loop, and `rfd` blocks on its own thread. The rule "never block inside a future" goes in Lintel's `docs/architecture.md`; the slow-poll warning names the task |
| A future that does CPU work | A long poll on the UI thread misses frames | The 4 ms slice and the 2 ms slow-poll warning; CPU work belongs in `Task::blocking` |
| Pool saturation | Detection, writing and other work wait behind each other on a small machine | Render and the scan job have pools of their own; the shared pool has priorities and at least one thread |
| Inline mode deadlock | A test in inline mode runs a job that waits for the UI | Inline mode is for unit tests; the app's tests use real threads |
| Windows timers | Coarse timer resolution makes `Task::after` late by up to about 16 ms | Nothing in Platen's budgets depends on a timer's precision; the WP-UIK-34 budget allows 32 ms on Windows |
| A changed message order | Platen relied on events from one source arriving in order | One queue, FIFO per task (ASYNC-8), and the backend's events stay one stream |

## Owner decisions

- OWNER DECISION: Lintel's own executor, or adopt a runtime such as tokio or smol? | Lintel's own, on `std` alone, with `futures-core` for `Stream` (ASYNC-1) | `crates/lintel-core/src/exec/mod.rs`, `pub(crate) type Blocking = pool::Threads;`, plus a `tokio` feature and adapter
- OWNER DECISION: Should SANE's blocking calls move to the blocking pool, as owner decision 46's default said? | No: SANE is not thread-safe (PLT-6), so the backend keeps its one thread and its events become a stream (ASYNC-13). This corrects the default rather than choosing between equals | `apps/platen/src/backend.rs`; no safe swap exists
- OWNER DECISION: How many threads may render previews at once? | One, on Platen's own pool, today's behaviour and memory (ASYNC-14) | `RENDER_THREADS` in `apps/platen/src/render/mod.rs`
- OWNER DECISION: Must futures be `Send`? | Yes, so a threaded executor can replace the local one without breaking apps (ASYNC-3) | The bounds on `Task::future` and `Task::stream` in `crates/lintel-core/src/task.rs`
- OWNER DECISION: How large is the shared blocking pool? | `available_parallelism − 1`, clamped to 1..=4 | `DEFAULT_THREADS` in `crates/lintel-core/src/exec/pool.rs`
- OWNER DECISION: What happens when the window is closed mid-scan? | Ask first; on Quit, cancel and wait up to 2 s for the scanner to stop, then exit | `QUIT_GRACE` and `close_requested` in `apps/platen/src/app.rs`
- OWNER DECISION: Deprecate `Task::spawn`? | No: it stays for work that waits on a person or never ends (ASYNC-10) | The doc comment on `Task::spawn`

## Not in these packages

- Async I/O (sockets, files) in Lintel: nothing needs it; an app that does brings its own runtime and awaits its handles.
- A cancellable `platen_imaging::detect`, and a cancellable source copy before `render`'s loop (the 21 ms found in WP-PLT-16).
- Toast timeouts (PLT-144) and an async GPU device-lost recovery: possible on the new API, not planned.
- A generic `Lane<S>` type for libraries that are not thread-safe: a `Pool` of one thread covers it until a second user appears.
