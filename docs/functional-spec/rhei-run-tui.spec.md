# FS-rhei-run-tui: `rhei run` TUI and Run Event Journal

This document specifies a live visualization layer for parallel agent execution under `rhei run` and the persistent run-event journal that backs it. The design extracts a reusable frontend crate (`rhei-tui`) that can be driven by any parallel `rhei` subcommand — not only `rhei run` — and preserves the current plain-stdout behavior for non-interactive use.

For the surrounding `rhei run` behavior see [Rhei Usage](rhei-usage.spec.md) and [Agents Specification](rhei-agents.spec.md).

**Goals**

1. **Navigate the whole plan, lead with live work.** When `rhei run` is running in an interactive terminal, the user sees the whole plan as a navigable list and can select any task — running or not — to inspect its surroundings, while live work is foregrounded. Each live task shows its current state, elapsed time, captured agent output, and cost. The terminal surface mirrors the browser Flow view ([§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization)) under one visual language ([§FS-rhei-viz-ux](rhei-viz-ux.spec.md#fs-rhei-viz-ux-console-first-visualization-ux)).
2. **Keep a light run-event log.** Each task slot assignment/release produces one line in a persistent journal. State-transition history is centralized separately in `runtime/state-transitions.log` and is surfaced in the Flow surroundings inspector. [§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector)
3. **Remain CI-friendly.** When stdout is not a TTY (piped, redirected, CI runners), `rhei run` produces the same line-oriented output as today. The journal is written identically in both modes.
4. **Be reusable.** Any future parallel `rhei` subcommand reuses the same event surface and frontend.

**Non-Goals**

- Replacing the current plain-stdout mode. The TUI is an additional view, not a replacement.
- Streaming agent stdout to a central log aggregator. Agents continue to write per-task log files; the TUI tails those files.
- Remote visualization. The TUI renders to the local terminal only.

## 1. Architecture

A single `rhei run` process decomposes into three concerns:

1. **Execution engine** — the existing `run_agent_mode` / `run_callback_mode` logic, refactored to emit events through an `EventSink` instead of calling `println!` directly.
2. **Sinks** — implementations of `EventSink` that consume events. The engine always writes through a `Tee` that fans out to a journal sink and a frontend sink.
3. **Frontend** — either a plain stdout writer (non-TTY) or a TUI renderer (TTY). Frontend selection is decided once at startup based on `stdout.is_terminal()`, with `--tui` and `--no-tui` overrides. The TUI renderer is the terminal sibling of the browser dashboard: both render one run model ([§FS-rhei-viz.8](rhei-viz.spec.md#8-data-contract)) — plan rows, the resolved machine, and the runtime overlay — so either surface is recognizable from the other ([§FS-rhei-viz-ux](rhei-viz-ux.spec.md#fs-rhei-viz-ux-console-first-visualization-ux)).

```
engine ──► Tee ──┬──► JournalSink   (runtime/transitions.log, always on)
                 └──► FrontendSink  (TuiSink if TTY, else StdoutSink)
```

Slot-oriented events (see below) mean the renderer updates exactly one slot per event. The engine assigns a `Slot` when it spawns an agent or program and releases it when that invocation exits. `Slot` is a `u16`, not a byte-sized value, so very large `--parallel` values cannot silently collide after slot 255.

### 1.1. Event Surface

```rust
// crates/rhei-cli/src/rhei_tui/event.rs
pub type Slot = u16;

pub enum TaskOutcome {
    Completed,
    Failed(String),
    Waiting,
    ProviderLimited { provider: String, next_attempt_at: String },
    Cancelled,
    TimedOut,
    Interrupted,
    Unrecognized(String),
}

pub struct RunSummary {
    pub agents_spawned: u32,
    pub programs_spawned: u32,
    pub terminal_tasks: usize,
    pub total_tasks: usize,
    pub accounting: Option<AccountingRunSummary>,
}

pub enum MessageLevel {
    Info,
    Warn,
    Error,
}

pub enum AgentStream {
    Stdout,
    Stderr,
}

pub enum DimensionStatus {
    Measured,
    Partial,
    Unsupported,
    Omitted,
    Unknown,
}

pub struct DimensionSummary {
    pub value: Option<u64>,
    pub status: DimensionStatus,
    pub missing_count: u64,
    pub measured_count: u64,
}

pub enum UsageCoverage {
    Complete,
    Partial,
    Unpriced,
    None,
}

pub enum UsageStatus {
    Measured,
    UnsupportedAgent,
    ExtractorUnavailable,
    ExtractorFailed,
    NoUsageEmitted,
}

pub enum PricingStatus {
    Priced,
    PartialPrice,
    Unpriced,
    NotApplicable,
}

pub enum UsageReport {
    Streamed,
    Final,
}

pub struct UsageSummary {
    pub invocation_id: String,
    pub state: String,
    pub agent: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub input_total: DimensionSummary,
    pub input_cached_read: DimensionSummary,
    pub input_cache_write: DimensionSummary,
    pub output_total: DimensionSummary,
    pub output_cached_read: DimensionSummary,
    pub output_cache_write: DimensionSummary,
    pub cost_micro: Option<u64>,
    pub priced_cost_micro: Option<u64>,
    pub currency: Option<String>,
    pub coverage: UsageCoverage,
    pub status: UsageStatus,
    pub pricing_status: PricingStatus,
}

pub enum RunEvent {
    RunStarted {
        workspace: PathBuf,
        parallel: u16,
        total_tasks: usize,
    },
    PassStarted {
        pass: u32,
        ready: Vec<String>,
    },
    SlotAssigned {
        slot: Slot,
        task: String,
        from: String,
        to: String,
        agent: Option<String>,
        log_path: PathBuf,
        started_at: Instant,
        wall_clock: SystemTime,
    },
    SlotReleased {
        slot: Slot,
        task: String,
        from: String,
        to: String,
        log_path: PathBuf,
        outcome: TaskOutcome,
        finished_at: Instant,
        wall_clock: SystemTime,
        exit_code: Option<i32>,
        duration_ms: u64,
        configuration_fallbacks: Vec<String>,
    },
    PassEnded {
        pass: u32,
        progressed: bool,
    },
    TasksDeferred {
        pass: u32,
        tasks: Vec<String>,
    },
    RunFinished {
        summary: RunSummary,
    },
    Message {
        level: MessageLevel,
        text: String,
    },
    RunLink {
        label: String,
        url: String,
    },
    AgentOutput {
        slot: Slot,
        task: String,
        stream: AgentStream,
        line: String,
        wall_clock: SystemTime,
    },
    UsageReported {
        slot: Option<Slot>,
        task: String,
        invocation_id: String,
        report: UsageReport,
        usage: UsageSummary,
    },
}

pub trait EventSink: Send + Sync {
    fn emit(&self, event: RunEvent);
}
```

`RunStarted` is emitted once per run with the workspace root, resolved
parallelism, and total task count. The total task count includes child and
grandchild task nodes, not only root tasks. `PassStarted` and `PassEnded`
bracket each scheduler pass; `PassStarted.ready` is the current ready set in
source-order task ids.

`SlotAssigned` is emitted at spawn time; `SlotReleased` is emitted when the spawned agent or program exits. Both events carry the slot index so the renderer can update the right slot without reconciliation. Both events also carry `from` and `to`: when `from == to`, the worker started or ended in the same autonomous state and renderers must not present that as a real self-transition.

`SlotAssigned.agent` identifies the resolved agent or target label when the invocation is agent-backed; it is `None` for program-backed work. `SlotReleased.exit_code` is the subprocess exit status when one is available, and `duration_ms` is the invocation duration in milliseconds.

`SlotReleased.configuration_fallbacks` holds the distinct Codex configuration
fallback messages the released invocation's own output carried, in the order
first seen ([§FS-rhei-configuration-fallbacks](rhei-configuration-fallbacks.spec.md#fs-rhei-configuration-fallbacks-codex-configuration-fallbacks)). It is empty for every other invocation, and it is
never carried over from an earlier invocation of the same task.

`SlotReleased.outcome` is what the released invocation earned, and three of its
values are not read off the exit status alone. `Waiting` is a poll state's
handled wait, selected by its self-loop whatever the exit code
([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)). `Interrupted` is a
worker the run itself ended, which is a verdict on the run and not on the ticket
([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)).
`Unrecognized` holds an outcome word read off a `--json` stream that this build
has no variant for: no run emits one, and a frontend that meets one shows and
re-emits the name it was given rather than the nearest word it knows
([§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version)).

`AgentOutput` is emitted for live agent subprocess traffic after the slot is assigned and before it is released. The event is line-oriented and identifies stdout vs stderr with `AgentStream`. Lines are ordered per stream; interleaving between stdout and stderr is best-effort because the two streams are read concurrently. The per-task log file remains the durable transcript, complete unless storage refused a write to it, which the log marks ([§FS-rhei-agent-log-failure.4](rhei-agent-log-failure.spec.md#4-the-gap-marker)); built-in structured result envelopes are decoded to their human-readable result text on both surfaces. [§FS-rhei-cost-accounting.4](rhei-cost-accounting.spec.md#4-extraction-flow)

`UsageReported` is emitted once for each turn a streaming extractor measures,
and once more after the `runtime/accounting/invocations/` record is durably
written; `report` says which of the two a given event is, and only the `Final`
one carries the invocation's settled cost [§FS-rhei-cost-accounting.7.1](rhei-cost-accounting.spec.md#71-line-oriented-frontends). It may
arrive after `SlotReleased`; renderers update the matching task, slot history,
and run totals without assuming the slot is still active. [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)

`TasksDeferred` is emitted when tasks were ready in the current pass but not scheduled because another task in the same non-`concurrent` state consumed the available same-state slot. Deferred tasks remain eligible for later passes.

`Message` carries human-oriented engine diagnostics with `info`, `warn`, or `error` severity. `RunLink` carries URLs or file links produced by the run process, such as dashboard links or callback-emitted artifacts. Terminal frontends render messages in the Journal view and links in the shared links strip; neither represents a task state change.

Warnings from the initial validation report are ordinary `Message` events at
`Warn` level, emitted after `RunStarted` and before the first scheduling event
([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)). Consequently the TUI and dashboard retain them in their
journal model, the JSON frontend and durable event log retain warning message
records, and the plain/headless frontend writes them to stderr. Reusing this
event path preserves the wording and frequency of existing validation warnings.

`BudgetSnapshot` carries every bound in force — for each dimension the
effective bound, its value source, the limiting source where its ceiling
clamped — the machine, or the project where the machine delegated the ceiling
to it — and the consumed, outstanding and remaining amounts. Where the
dimension's ceiling was delegated, the entry also carries that ceiling with the
project file holding it, and the snapshot carries the policy that delegated it,
so the shared chrome can show whose ceiling is in force
([§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued)). The spend
dimension is one of them, and it carries the account's currency so a frontend
renders `$25.00` or `25.00 EUR` rather than a bare number whose unit the reader
has to guess ([§FS-rhei-budgets.5.5](rhei-budgets.spec.md#55-one-currency-per-account)). It is emitted once after `RunStarted` and
before the first scheduling event, so the bounds are on screen *before* any
capacity is spent, and again after each receipt is durable rather than only at
exhaustion. `BudgetHalt` carries the same fields for one refused admission plus
the task, the accounting mode with its window day key, the renewal instant
where the window limited, the one remedy that raises the limiter, and on a
spend halt the three fallback marks ([§FS-rhei-budgets.9](rhei-budgets.spec.md#9-visibility)). Terminal frontends render both in the Journal
view and keep the latest snapshot in the shared chrome; a halt is additionally
an `error`-level `Message` so a frontend that renders neither record still says
why the run stopped.
The shared chrome's bound line is unchanged by the naming of unpriced models
([§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced)): it shows no mark today and gains no names. The halt's
`Message` is the halt text, continuation lines included, so the Journal view
names the unpriced pairs and their book wherever the halt does.

`RunFinished` is emitted once with aggregate counts for spawned agents, spawned programs, terminal tasks, total tasks, and accounting totals when available.

`Tee` is a composite sink implementing `EventSink` by forwarding each event to a fixed list of inner sinks.

### 1.2. Live Agent Traffic

`rhei run` intercepts stdout and stderr for built-in autonomous agents through a shared subprocess capture path:

| Agent id | Output capture |
|----------|----------------|
| `claude-code` | stdout/stderr are piped, logged, and emitted as `AgentOutput` |
| `codex` | stdout/stderr are piped, logged, and emitted as `AgentOutput` |
| `pi` | stdout/stderr are piped, logged, and emitted as `AgentOutput` |

How each agent's prompt reaches it is stated once, with its profile, in
[§FS-rhei-agents.2](rhei-agents.spec.md#2-known-agent-profiles).
Agent-specific behavior belongs only to command construction and prompt delivery. Traffic interception is transport-agnostic once the child process has been spawned.

The TUI keeps a bounded recent traffic buffer per active slot and may drop display events if the render channel is full. Dropped display events do not affect `runtime/logs/*`: the log writer remains the durable sink and receives every captured line unless the filesystem write itself fails. A write that fails costs the log alone: the line is still emitted as `AgentOutput`, and the log marks the gap ([§FS-rhei-agent-log-failure.2](rhei-agent-log-failure.spec.md#2-the-agent-keeps-its-pipes)). Long or control-sequence-heavy lines may be sanitized and truncated for rendering. The log preserves every captured line it could write, decoding a built-in structured result envelope to its human-readable result text before writing it.

### 1.3. Sink Implementations

- **`JournalSink`** — opens `runtime/transitions.log` in append mode at construction and writes one line per `SlotAssigned`, one line per `SlotReleased`, and one `usage` line per invocation, on its `Final` usage report only — every coverage, priced or not ([§FS-rhei-cost-accounting.7.1](rhei-cost-accounting.spec.md#71-line-oriented-frontends)). Its lines are columns in a fixed order, two spaces apart and unpadded, and tail-friendly (see below). The journal is always written, in every mode. State transitions themselves are recorded by command paths in `runtime/state-transitions.log`. [§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector)
- **`StdoutSink`** — reproduces the current `println!` output exactly. It is the default frontend when stdout is not a TTY, and so is what a headless run's `runtime/run.log` is written through. It appends lines rather than keying a view, so on usage it prints one accounting line per invocation, on the `Final` report only ([§FS-rhei-cost-accounting.7.1](rhei-cost-accounting.spec.md#71-line-oriented-frontends)).
- **`JsonSink`** — writes one JSON object per event to stdout and nothing else, selected by `--json`. Its record contract is specified in [Run JSON Stream](rhei-run-json.spec.md); this document owns only its place among the frontends.
- **`EventLogSink`** — appends the same records to `runtime/events.jsonl`, in every mode and whichever frontend is selected, so a separate process can follow a run it did not start ([§FS-rhei-run-json.3](rhei-run-json.spec.md#3-durable-event-log) [§FS-rhei-run-headless.5](rhei-run-headless.spec.md#5-rhei-attach)). Like the journal, its write failures are warnings, never aborts.
- **`TuiSink`** — owns a bounded `crossbeam_channel` and a render thread. It implements `EventSink` by pushing events onto the channel; the render thread consumes events and updates the UI. The render thread maintains the shared run model — plan rows and the resolved machine supplied by the host, overlaid with runtime state from the event stream — and draws the Flow surface defined in [§FS-rhei-run-tui.1.5](rhei-run-tui.spec.md#15-tui-surface).

### 1.4. Frontend Selection

At the entry of `run_plan`, the frontend is decided once:

| Condition                                         | Frontend   |
|--------------------------------------------------|------------|
| `--json`, regardless of TTY detection             | JsonSink   |
| `--until-idle`, regardless of TTY detection       | StdoutSink |
| `--no-tui`, or `stdout` is not a TTY              | StdoutSink |
| `--tui`, regardless of TTY detection              | TuiSink    |
| Default: `stdout.is_terminal()` is true            | TuiSink    |

`--json` is decided first and conflicts with `--tui`: a stream that a program
parses cannot also be a screen a person reads.

`--until-idle` ([§FS-rhei-run.2.1](rhei-run.spec.md#21-standalone)) follows the same settled pattern one row below:
it overrides TTY auto-detection and conflicts with an explicit `--tui`. A
finished TUI run parks on its final surface until the operator presses `q`
([§FS-rhei-run-tui.1.5.7](rhei-run-tui.spec.md#157-liveness-color-and-lifecycle)), so the run loop returns and the process does not — an option whose
whole point is returning cannot use that frontend. The conflict is declared on
the flags, so it is refused at startup with status `2` and a diagnostic naming
`--no-tui`, before any lock, descriptor, journal or event log is written; a
merely *detected* TTY is overridden and never refused, because nobody should be
refused for a flag they never typed. The option's own effect resolves here and
nowhere else, so "the frontend is decided once" still reads true.

Auto-detection uses `std::io::IsTerminal`. The `--tui` override exists for edge cases where detection is wrong (nested shells, certain tmux configurations). The `--no-tui` override is for scripted demos and debugging.

### 1.5. TUI Surface

The TUI is the terminal renderer of the same Flow model the browser dashboard
serves ([§FS-rhei-viz.8](rhei-viz.spec.md#8-data-contract)): plan task rows, the resolved state machine, and the
runtime overlay. It is a tabbed, keyboard-first console surface whose default
view leads with live work while letting the operator select and inspect *any*
task, running or not. The TUI and the dashboard are two renderers of one model
under one visual language, so recognition transfers between them
([§FS-rhei-viz-ux](rhei-viz-ux.spec.md#fs-rhei-viz-ux-console-first-visualization-ux)). This section defines the terminal realization; the view
*content* is defined once in [§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization) and is not repeated here.

The terminal surface diverges from the browser in three deliberate ways:

- **No dependency-graph (DAG) mode.** The prerequisite graph ([§FS-rhei-viz.3](rhei-viz.spec.md#3-graph-mode-dependency-dag)) is
  not drawn in the terminal; per-task prerequisites remain visible in the
  inspector ([§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector)).
- **The state machine renders as a grouped list, not a drawn graph.** The Machine
  view presents the resolved machine ([§FS-rhei-viz.6](rhei-viz.spec.md#6-state-machine-graphs)) as a state list grouped by
  disjoint workflow, with a state-detail panel, rather than a layered graph.
- **Running-now and per-slot worker output fold into Flow.** The browser's
  running-now panel and Slots surface ([§FS-rhei-viz.5](rhei-viz.spec.md#5-running-execution-view)) are not separate terminal
  views; live workers are marked in the plan list, agent processes use the live
  spinner, program processes use a yellow dot, and captured output appears in
  the selected task's inspector.

#### 1.5.1. Shell and shared chrome

Every view shares one frame: a header, tab bar, active body, persistent links
strip, and action bar. The header shows the plan title, derived `plan_state`,
category counts, running count, compact run cost when usage exists, and the live
run status ([§FS-rhei-viz.1.2](rhei-viz.spec.md#12-summary-and-legend) [§FS-rhei-viz.9](rhei-viz.spec.md#9-plan-state-derivation) [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)). The tab
bar exposes the terminal views, the links strip shows the dashboard URL,
workspace, and run-emitted links, and the action bar shows only keys that
currently apply. Run-event lines are shown only in the dedicated Journal view.

A single selected task is shared across views: Flow and Cost move it, Machine
marks its current state, and Cost highlights its rollup. State category, glyph,
and color come from the same map as scrollback and the browser
([§FS-rhei-viz.1.1](rhei-viz.spec.md#11-state-category-and-glyph), [§FS-rhei-viz-ux.3.2](rhei-viz-ux.spec.md#32-state-color-is-shared-calm-and-meaning-bearing)).

#### 1.5.2. Navigation, selection, and keys

The surface is keyboard-driven and does not capture the mouse, so terminal text
selection still works on ids, paths, and journal lines ([§FS-rhei-viz-ux.7](rhei-viz-ux.spec.md#7-density-focus-and-disclosure)).
Selection is two-level: the selected task is global, while local focus belongs to
the active view. The selected task is tracked by id and survives refreshes and
reordering without scroll jumps ([§FS-rhei-viz-ux.4](rhei-viz-ux.spec.md#4-motion-and-liveness)).

Flow has local focus for the outline or inspector. Inspector focus lands on
section headers first so small terminals can scroll by `depends on / unblocks`,
`state history`, `next states`, `prompt`, live agent, artifacts, and children.
`Enter` opens a section's items; opening `prompt` gives the prompt the full
surroundings pane until `Esc` returns to section headers. `Enter` on a navigable
item selects a neighbor task or marks a target state in Machine, matching the
surroundings model of [§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector).

| Key | Action |
| --- | --- |
| `j` / `k`, `↓` / `↑` | move focus down / up in the active view |
| `1`–`4` | jump to Flow, Machine, Cost, Journal |
| `h` / `l`, `←` / `→` | previous / next view |
| `Tab` | (Flow) toggle focus between outline and inspector |
| `PgUp` / `PgDn` | scroll the focused pane |
| `Enter` | (inspector header) open its items; (inspector item) activate it; (Flow outline on gating task) open the gate block; (Flow outline on a folded parent) expand its subtree in place |
| `Esc` | close an open inspector section or clear the active modal/filter |
| `/` | filter the active view (`Flow`/task-cost rows by id, title, or state; `Machine` by state/task text; `Journal` by line text); `Esc` clears |
| `g` | (Cost) cycle grouping: task → agent → model → state |
| `f` | (Journal) cycle severity/kind filter |
| `m` | message the selected running agent when an intervention channel is available ([§FS-rhei-run-tui.1.5.5](rhei-run-tui.spec.md#155-live-actions-intervene-and-human-gate)) |
| `?` | toggle the key-help overlay |
| `q` | quit once the run has finished; during a live run, stop with `Ctrl+C` |
| `Ctrl+C` | restore the terminal and re-raise `SIGINT` ([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)) |

**An attached surface reverses the last two rows.** When the surface is a
client of a run it did not start (`rhei attach`), `q` and `Ctrl+C` both
*detach* — at any time, finished or not — and neither signals the run. The
surface is labelled as attached and its action bar names `rhei stop` rather
than implying a key does it. See [§FS-rhei-run-headless.5.1](rhei-run-headless.spec.md#51-attaching-does-not-drive) for why the reflex
that ends a foreground command must not end somebody else's run.

#### 1.5.3. Flow view (default)

Flow is the default view. It renders the plan outline and the selected task's
surroundings inspector using the browser Flow content order ([§FS-rhei-viz.2](rhei-viz.spec.md#2-list-mode-outline)
[§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector)). Running tasks are marked live even if their persisted state is
idle: agent processes use the animated live marker, while program processes use
a static yellow dot. The selected live task shows captured output, elapsed time,
and latest usage/cost in the inspector ([§FS-rhei-viz.5](rhei-viz.spec.md#5-running-execution-view) [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)).

Terminal artifact rows cannot be clickable links, so the inspector substitutes
content for navigation: an artifact row whose path resolves fully (no template
variable left) to a workspace-relative file that exists is followed by a
bounded head excerpt — up to 8 non-blank lines, each clamped to the pane's
clipping rules, with a trailing dim `…` row when the file continues. Paths that escape
the workspace are never read. The excerpt makes a parked node's report — the
borrowed previous-state outputs of [§FS-rhei-viz.4](rhei-viz.spec.md#4-surroundings-inspector) — readable in place.

The outline folds a terminal parent's subtree by the rule and the clause of
[§FS-rhei-run-report.3.2](rhei-run-report.spec.md#32-task-tree), so one finished forty-child parent is one line
here too. Because the outline is navigable and has no expand key of its own
([§FS-rhei-run-tui.1.5.2](rhei-run-tui.spec.md#152-navigation-selection-and-keys)), `Enter` on a folded parent row expands it in place rather than
leaving finished children unreachable; the inspector's `children` section
remains the other way in. The selection standing inside a folded subtree, or an
active `/` filter, holds that subtree open too, so the outline never hides the
row a person is on or looked for; a filter of only whitespace is no filter and
holds nothing. A gating task under a folded parent cannot arise: a gate anywhere
in the subtree prevents the fold.

On load, the TUI auto-selects the first running task, then the first
state-derived active task, then the first task. The only animated element is the
live spinner, which becomes static under reduced motion ([§FS-rhei-viz-ux.4](rhei-viz-ux.spec.md#4-motion-and-liveness)).

#### 1.5.4. Machine, Cost, and Journal views

Beyond Flow, the tab bar offers three compact views over the same model:

- **Machine** — grouped state list plus the focused state's details; the selected
  task's current state is labeled separately from the keyboard focus row, and
  authored agent/program process kind colors the state glyph and state name
  directly. A global Machine legend explains focus, selected-task, process-kind,
  and state-category markers ([§FS-rhei-viz.6](rhei-viz.spec.md#6-state-machine-graphs)).
- **Cost** — run totals and grouped rollups by task, agent, model, or state;
  coverage gaps carry a glyph, never color alone ([§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)).
- **Journal** — full run-event journal with severity and text filtering ([§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format)).
  Links remain in the shared links strip rather than consuming Journal body
  space.

#### 1.5.5. Live actions: intervene and human gate

The TUI exposes the dashboard's live actions through the same sinks as the
browser, not separate mutation paths ([§FS-rhei-viz.5](rhei-viz.spec.md#5-running-execution-view) [§AR-rhei-viz-flow.7](../architecture/rhei-viz-flow.spec.md#7-the-mutation-boundaries-intervene-and-the-human-gate)).

- **Intervene** — `m` opens a one-line composer only for a selected live task
  whose agent is reachable through the intervention sink. `Enter` sends, `Esc`
  cancels, and delivery/failure is echoed in the journal. Intervene never edits
  or transitions the plan. Sending never waits on the agent: the message is
  delivered away from the screen, which keeps drawing and taking keys, `Ctrl+C`
  included, while an agent that is not reading its stdin holds it. The journal
  echoes a delivery only once the agent's stdin has taken the whole message,
  says the message is waiting when that takes longer than a second, and echoes
  the failure of one the run cancels. Messages to one agent arrive in the order
  they were sent.
- **Pasted input** — the intervention and plain-gate result composers consume
  all queued unbracketed text, including pastes spanning multiple terminal
  reads, without a further key press to wake input. The first `Enter`, whether
  written in the same burst as the text or pressed separately after the paste,
  submits the complete message once, applying the existing composer semantics.
- **Human gate** — `Enter` on a selected live task in a `gating` state opens
  its **gate block**. The block renders the brief the dashboard renders
  ([§FS-rhei-viz.5.1.1](rhei-viz.spec.md#511-the-brief)), from the same model: the title with the ticket, gate state, visit
  and since; the summary; the display file's path and whether it can be read,
  followed by a bounded head excerpt of its content under the inspector's
  artifact excerpt rule ([§FS-rhei-run-tui.1.5.3](rhei-run-tui.spec.md#153-flow-view-default)), read against the ticket's execution
  root; the attachments; at a briefed gate the questions with their kinds,
  required marks and options; the destinations and the routes; and a degraded
  brief's problems. What the block then takes follows the dashboard
  ([§FS-rhei-viz.5.1.2](rhei-viz.spec.md#512-answering-a-briefed-gate), [§FS-rhei-viz.5.1.3](rhei-viz.spec.md#513-releasing-a-plain-gate)), and `Esc` closes it. The block opens only where the
  gate sink can act: a sink that cannot act at all, such as an attached
  surface's when its run serves no control URL ([§FS-rhei-run-headless.5](rhei-run-headless.spec.md#5-rhei-attach)), opens
  nothing, offers no `⏎ gate` hint, and answers `Enter` with a journal line
  naming the remedy. The form opens only where the sink answers gates;
  elsewhere a briefed gate gets the release, and the release's refusal there
  names the commands that answer it.
  - At a **briefed gate** the block is a form. `↑`/`↓` or `Tab`/`Shift+Tab`
    move between questions. A `boolean` takes `y`, `n` or `Space`; a `choice`
    takes `←`/`→` or its option's digit; a `multi` moves among its options with
    `←`/`→` and toggles one with `Space` or its digit; a `text` takes typed
    characters and `Backspace`; `Delete` clears the focused answer. `Enter`
    asks the gate sink for a dry run and shows `this moves <ticket> to
    <state>`; `Enter` again answers, and `Esc` returns to the form. Both go
    through the gate sink to the core `rhei gate answer` uses. A refusal stays
    in the form, beside its question when it names one, with the answers kept,
    and is echoed in the journal; an answer that lands closes the block and is
    journalled with its move.
  - At a **plain gate** the block numbers the brief's destinations as digit
    choices — every edge declared from the state, and every `from: "*"` edge
    that applies to it — and lists no questions, since the choice and the
    composer are its two synthesized ones. Picking one opens the same
    one-line composer intervene uses, this time for the transition's **result message**: `Enter`
    submits the choice through the gate sink carrying whatever was typed, an
    empty line submits with no message, and `Esc` cancels the move entirely.
    The composer is labelled with the chosen `from → to` and says when the
    target is terminal, because that is the case a blank line can be refused
    on — only when the ticket has no result of its own, which is why the hint
    reads as a condition and not a rule ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). The TUI does not
    pre-judge it either: it lets the server answer and echoes the reason in the
    journal, the same as any other rejection.

  Frozen/static surfaces offer no working controls. Interactive runs stay alive
  for non-terminal human gates when the remaining work is gate-blocked or
  poll-blocked; a pending gate remains responsive instead of being hidden behind
  a later poll deadline.

#### 1.5.6. Responsive degradation

Layout is recomputed on resize and degrades from side-by-side Flow panes, to
stacked panes, to a compact one-line task list when the terminal is too small
([§FS-rhei-viz-ux.8](rhei-viz-ux.spec.md#8-accessibility-and-resilience)). Empty views render quiet monochrome placeholders, never a
blank panel or crash ([§FS-rhei-viz-ux.7](rhei-viz-ux.spec.md#7-density-focus-and-disclosure)).

#### 1.5.7. Liveness, color, and lifecycle

The render thread redraws on a periodic tick so elapsed timers, output, and
counts advance without input, and a failed plan reload keeps the last-good model
visible ([§FS-rhei-viz-ux.4](rhei-viz-ux.spec.md#4-motion-and-liveness) [§FS-rhei-viz.7.1](rhei-viz.spec.md#71-dynamic-live-during-rhei-run)). `NO_COLOR` makes chrome and state
markers monochrome and also selects reduced motion; meaning always rides on
glyphs and labels, not color alone ([§FS-rhei-viz-ux.3.3](rhei-viz-ux.spec.md#33-adaptive-theme-and-contrast)).

Interactive TUI runs stay live for a pending human gate only when gates, or work
blocked by those gates or future poll deadlines, are the remaining blockers. The
operator can resolve the gate in the UI or stop with `Ctrl+C`. Non-interactive
runs do not wait **for a human gate** — they still sleep to a future poll or
provider-limit deadline ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), which is a different wait and is
not scoped by this sentence. After `RunFinished`, live actions are disabled but
the final surface remains navigable until `q`; non-TTY and `--no-tui` output
remains line-oriented ([§FS-rhei-run-tui.1.4](rhei-run-tui.spec.md#14-frontend-selection), [§FS-rhei-run-tui.3](rhei-run-tui.spec.md#3-backward-compatibility)).

`--until-idle` ([§FS-rhei-run.2.1](rhei-run.spec.md#21-standalone)) is independent of the frontend: on every
frontend it supports — plain stdout, a non-TTY stdout, explicit `--no-tui`,
`--json`, `--dry-run`, and callback-only runs — it neither waits for a human
gate nor sleeps for a deadline, so a timer's behaviour does not depend on
whether cron handed it a TTY.

The navigable final surface belongs to a run that ended on its own terms. **A
run that ended any other way — the operator interrupted it ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)),
or it is unwinding from its own failure — does not stay navigable.** Neither has
an operator waiting at the screen, and both leave the engine blocked on the
render thread: a failing run parked there never reported its failure at all. The
surface is told by the run that owns it rather than by a reading taken through
the thread that drove it, because by the time the surface asks, that thread has
already given the run up. The
TUI restores the terminal the moment the run ends and returns, so the engine
can finish: write the run report, print the console summary onto the terminal
just restored, and exit `128 + signal`. Parking on the finished screen instead
held the engine in its own shutdown — it blocks joining the render thread — so
an externally signalled run wrote no report, printed nothing, and ignored every
further signal short of `SIGKILL`; the operator who typed `kill` was left
waiting for a `q` they had no reason to think anyone wanted.

**`Ctrl+C` on the finished screen leaves the run its report.** The screen
offers the key and the operator may take it, but the render thread is the one
thing the engine is waiting on: it re-raises the signal and returns, exactly as
it does during a live run, and the engine goes on to write the report, print the
summary, and exit `128 + signal`. Ending the process from the render thread
instead ran no destructor and left a finished run with no report at all — the
same failure as parking on the screen, reached by the key the screen invites.
The run had already finished when the key was pressed, so what the report
records is the result the run reached; nothing was interrupted ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)).

**A terminal that has gone away ends the TUI at once**, whether the run is still
going or already finished. Crossterm reports it as a failed input poll or a
failed read — the pty was closed, the session hung up — and there is then
nothing to draw to and nobody to press a key: the render thread restores what it
can and returns, and the run continues headless ([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)). Treating either as "no
key was pressed" turned a closed terminal into a loop that spun as fast as the
CPU allowed and never returned, which wedged the shutdown waiting on it.

### 1.6. Browser Dashboard

When the TUI frontend is selected, `rhei run` also serves the loopback browser
dashboard unless `--no-dashboard` is set. `--dashboard` force-enables the
dashboard outside TUI mode, while `--no-dashboard` disables it. The dashboard is
a power-user view for both live execution monitoring and static plan-shape
inspection. [§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization)

When the live dashboard is available, the TUI header keeps the dashboard URL
visible at the top of the screen so users do not have to find it in the
scrolling journal.

The dashboard's primary surface is the **Flow view**: a single page that leads
with the work running now, presents plan shape as a navigable list or dependency
graph, opens any node's surroundings (dependencies, transitions, prompt,
artifacts, children), and draws the resolved state machine as one graph per
disjoint workflow. A live task exposes its streaming agent output and a way to
intervene. [§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization) [§FS-rhei-viz.5](rhei-viz.spec.md#5-running-execution-view) The TUI renders this same Flow surface and
a terminal-appropriate subset of these views ([§FS-rhei-run-tui.1.5](rhei-run-tui.spec.md#15-tui-surface)).

Supplementary surfaces share the same `/snapshot` data and console-first
language:

- **Gantt / Cube / Sankey** — dense chart overviews for scanning many nodes at
  once. [§FS-rhei-viz.12](rhei-viz.spec.md#12-supplementary-dense-views)
- **Tasks** — all tasks with state, assignee, dependencies, readiness, and
  current worker slot.
- **Slots** — worker cards and live captured output.
- **Cost** — run, task, subtree, invocation, agent, provider, model, and state
  accounting views. [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)
- **Journal** — recent run events.
- **Links** — workspace shortcuts and run-emitted links.

The dashboard obtains plan data from the lazily reloaded `/snapshot` payload.
That payload includes `plan_state`, derived from top-level task states only, and
the flattened task rows used by all dashboard views. The dashboard remains
self-contained: no external scripts, stylesheets, fonts, or network assets.
Compact accounting rollups live in `/snapshot`; invocation-level accounting
detail is served from a separate loopback dashboard endpoint so polling remains
lightweight. [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)

### 1.7. Journal Format

`runtime/transitions.log` is a UTF-8, append-only, newline-delimited text file. Each line is one run event. Columns are separated by exactly two spaces and none is padded, so a column is as wide as its content and where the next one starts moves from line to line: a reader splits a line on two spaces and never cuts it by position. Column 1 has one width only because a second-precision RFC 3339 timestamp always does. Column 2 is the bare task id, which the log's file name wraps as `task-<task>-<state>`. Column 4 is a path — except on a `usage` line, below — and a `SlotReleased` line's optional trailing fields are comma-separated key=value pairs.

```
2026-04-21T14:03:22Z  plan.042  start@pending  runtime/logs/task-plan.042-pending.log
2026-04-21T14:07:11Z  plan.042  end@pending  runtime/logs/task-plan.042-pending.log  exit=0,duration=3m49s,outcome=completed
2026-04-21T14:12:05Z  plan.043  end@ci-wait  runtime/logs/task-plan.043-ci-wait.log  exit=75,duration=1s,outcome=waiting
2026-04-21T14:13:05Z  plan.044  end@implement  runtime/logs/task-plan.044-implement.log  exit=1,duration=1s,outcome=provider_limited,provider=openai,next_attempt_at=2026-04-21T20:21:00Z
```

Rules:
- Timestamps are UTC, RFC 3339, second precision. One maintained TUI formatter,
  including its forward civil-date conversion, serves assignment, release and
  final-usage journal lines and the JSON event encoder
  ([§FS-rhei-run-json.2](rhei-run-json.spec.md#2-record-envelope)); independent
  copies of that formatting rule are not permitted. Formatting discards
  subseconds and falls back to the Unix epoch for a time before the epoch.
  Assignment and release use the event's wall clock; final usage acquires the
  current wall clock when writing its line. Sharing formatting does not change
  those clock sources or the existing formatter exports and `SystemTime -> String`
  signature. Parsing remains the JSON reader's responsibility, with its accepted
  input unchanged.
- The event column uses `start@<state>` for `SlotAssigned`, `end@<state>` for `SlotReleased`, and `usage` for an invocation's `Final` usage report.
- Paths are workspace-relative if inside the workspace, otherwise absolute.
- Comma-separated trailing metadata is only added on `SlotReleased` events (`exit`, `duration`, `outcome`, and the keys the rules below add: `provider`, `next_attempt_at`, `reverted`).
- `outcome` is one of `completed`, `failed`, `waiting`, `provider_limited`, `provider_unavailable`, `cancelled`, `timeout`, `interrupted` — the vocabulary [§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records) serializes.
- A provider-limited release, and a provider-unavailable one that wrote a wait ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)), adds `provider` and `next_attempt_at`; its task column is the reporting task. The TUI renders that slot as a calm wait carrying the same provider and deadline, never as failed attention.
- A released invocation whose selected transition is a poll state's self-loop records `outcome=waiting`, whatever its exit code: the machine declared that exit as "not done yet", so the attempt is neither a failure nor a finished state ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)). The third line above is one — exit `75` matched a declared self-loop, so the attempt reads as the wait it was. The attempt that *leaves* the state, including by the exhaustion edge, keeps the outcome its own exit earns.
- A released invocation whose edit broke the plan, and whose task region the run restored, adds `reverted=<file>:<line>` — the workspace-relative file and the 1-based line the loader reported ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). Its outcome is `failed`, or `timeout` / `interrupted` when that is what ended it, so the vocabulary does not grow: `reverted` says why a zero exit moved nothing. The attempt that follows is its own pair of lines, under its `-attempt{n}` log.

  ```
  2026-04-21T14:03:22Z  ws.1  end@cover  runtime/logs/task-ws.1-cover.log  exit=0,duration=4s,outcome=failed,reverted=tasks/01-cover.md:6
  ```
- A `usage` line records one invocation's accounting. It is written on the invocation's `Final` usage report and never on a streamed one ([§FS-rhei-cost-accounting.7.1](rhei-cost-accounting.spec.md#71-line-oriented-frontends)), so a streamed running total never reaches the file. Its column 4 is not a path but `invocation=<id>`, the attempt id of [§FS-rhei-cost-accounting.3.7](rhei-cost-accounting.spec.md#37-attempt-identity), followed by `agent=<agent>`, `cost=<cost>` and `coverage=<coverage>`, each after a single space rather than joined by commas as a release line's metadata is. `cost=` is the invocation's final cost with six decimals, or `unpriced` when its record carries no priced cost; `unpriced` is never a zero. `coverage=` is `Complete`, `Partial`, `Unpriced` or `None`. Every invocation that reaches a durable record writes exactly one `usage` line — priced, measured but unpriced, and unmeasured alike — and one that never reaches a record writes none. A reader therefore counts a run's invocations by counting the `usage` lines whose `invocation=` names that run, and totals its priced cost by summing their numeric `cost=` values, with no line to drop first.

  ```
  2026-04-21T14:07:12Z  plan.042  usage  invocation=plan.042::pending::claude-code-anthropic-claude-sonnet-4-6::visit-1::spawn-2d9f6b13-7a4c-4e85-9c01-b3e8f5a6d472::run-4c5985::move-0::attempt-1 agent=claude-code cost=0.216000 coverage=Complete
  2026-04-21T14:09:40Z  plan.045  usage  invocation=plan.045::review::codex-openai-gpt-6::visit-1::spawn-71c0e4d8-2b6a-4f39-8d57-e9a2c1b4f063::run-4c5985::move-0::attempt-1 agent=codex cost=unpriced coverage=Unpriced
  2026-04-21T14:12:31Z  plan.046  usage  invocation=plan.046::draft::claude-code-anthropic-claude-sonnet-4-6::visit-1::spawn-c5a83f2e-9d14-4b70-a6e2-0f7b3d8c5a19::run-4c5985::move-0::attempt-1 agent=claude-code cost=unpriced coverage=None
  ```
- The file is safe to `tail -f` from other shells while `rhei run` is active.

A `SlotAssigned` produces one line; its paired `SlotReleased` produces a second line on the same state (recording exit status and duration). For multi-invocation states (`all_targets`), each invocation is a distinct pair of lines with the target suffix visible in the log path.

A manual transition, including an operator-forced missing-edge recovery, is not
an invocation and holds no run slot, so it emits no event here. Its ordinary or
exceptional state history belongs only in `runtime/state-transitions.log`.
[§FS-rhei-transition-cmd.6.1](rhei-transition-cmd.spec.md#61-durable-transaction-and-audit-pair)

When an invocation selects a task transition, Rhei completes that transition's
processing—including successful `on_enter`, the central
`runtime/state-transitions.log` append, and terminal finalization—before it
emits the invocation's `SlotReleased` event. Consequently the transition's
callbacks do not yet observe this invocation's `end@<from>` journal line; the
line is present after the run releases the slot. This is the run-journal side
of the callback visibility contract in
[§FS-rhei-transitions.1.2](rhei-transitions.spec.md#12-firing-identity-and-callback-time-visibility).

A parked invocation selects no transition, so that paragraph does not reach it,
but its `end@<state>` line is last in the same way: the durable `nextAttemptAt:`
wait written into the task's Markdown and the retained spawn record
([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)) are both
observable before the release is emitted. An observer that has seen the wait or
the record must therefore not assume the `end@<state> … outcome=provider_limited`
line is already in the journal, and must wait for the line itself before reading
it.

### 1.8. Failure Modes

- **Queued input before an interrupt** — the first Ctrl+C after a long paste
  must reach the interruption path without any further key press, even when
  text remains queued in the terminal. This applies while the run is live and
  on its finished screen; the terminal is restored in either case. For a live
  run, the interruption, process cleanup and exit `130` rules below still apply.
- **Panic in the execution engine** — a panic hook registered by `TuiSink` calls `ratatui::restore()` before re-raising, so the terminal is never left in raw mode.
- **Ctrl+C** — because the TUI runs the terminal in raw mode, Ctrl+C arrives as a key event rather than an automatic `SIGINT`. `TuiSink` restores the terminal, explicitly re-raises `SIGINT` for the process, and then exits its render loop. The re-raised signal enters the run's interruption contract ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)) exactly as a `SIGINT` from outside would: in-flight invocations are terminated as process groups and reaped, no ticket transitions, and `rhei run` exits `130`. Because the render loop has already ended, the shutdown notice — including "press Ctrl+C again to kill immediately" — reaches the restored terminal rather than the journal pane; see below.
- **Engine messages after the screen is restored** — from the moment the TUI leaves the alternate screen, by any route (Ctrl+C, the operator quitting, a panic, or the end of the run), warnings and errors the engine emits are written to stderr instead of the journal pane, which no longer exists. Every other event is dropped: a restored terminal has nowhere to show slot state, and nothing that is not text is worth interrupting the operator with. The engine keeps emitting through the one event stream either way — where a message is legible is the frontend's decision, not the engine's. Without this an external `SIGTERM` arriving mid-render wrote the shutdown notice into the alternate screen, and one arriving in the gap between the restore and the render thread's return was accepted by the channel and silently discarded.
- **The terminal goes away** — when reading input fails (the pty was closed, the session hung up), the render thread restores what it can, marks the screen gone, and returns, at any point in the run ([§FS-rhei-run-tui.1.5.7](rhei-run-tui.spec.md#157-liveness-color-and-lifecycle)). The engine keeps running: a `SIGHUP` that accompanied the hangup interrupts it through [§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership), and without one the run finishes headless — warnings and errors on stderr by the rule above, every other event dropped, because the journal pane is gone. Its own console output has nowhere left to go either: writing to the dead terminal fails the way writing to a closed pipe does, and `rhei` ends quietly on it rather than reporting an internal error — after terminating every in-flight process group, because that exit runs no destructors ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)). When the terminal disappears *after* the run has ended, the durable report is already on disk ([§FS-rhei-run-report.1](rhei-run-report.spec.md#1-report-artifact)); that, not the screen, is what the operator comes back to. When it disappears mid-run there is no report to come back to: the run ended before it could write one, and the task files it left behind are the record.
- **Terminal too small for two panes** — auto-degrade to the compact list of [§FS-rhei-run-tui.1.5.6](rhei-run-tui.spec.md#156-responsive-degradation); never crash.
- **Slow log file growth** — the log tailer uses a bounded 50-line ring buffer and never blocks the engine thread.
- **Journal write failure** — log a warning to stderr and continue; journal errors never abort a run.

### 1.9. Reuse

`rhei-tui` is a standalone crate with no dependency on `rhei-cli`. Any future subcommand that fans out to a worker pool constructs:

```rust
rhei_tui::run_with_frontend(
    engine_fn,
    RunParams { parallel, workspace_root, total_tasks },
);
```

and receives an `EventSink` it writes to. The frontend choice (TUI vs stdout) and the journal are handled by the helper. `rhei-cli` only depends on `rhei-tui` for the event types and the helper; it does not see `ratatui` or `crossterm` directly.

## 2. CLI Changes

Two new flags on `rhei run`:

| Flag        | Description                                                              |
|-------------|--------------------------------------------------------------------------|
| `--tui`     | Force TUI mode even when stdout is not detected as a TTY.                |
| `--no-tui`  | Force plain stdout output even when stdout is a TTY.                     |

The two flags are mutually exclusive. When neither is given, the frontend is auto-selected from `IsTerminal`.

Existing flags (`--parallel`, `--dry-run`, `--continue-on-error`, `--agent`, etc.) retain their current semantics.

## 3. Backward Compatibility

- Without `--tui` and in any non-TTY context, output matches the current line-oriented format byte-for-byte. Existing integration tests that grep stdout continue to pass.
- The journal file is new. Runs that never produced a journal before will now produce one at `runtime/transitions.log`. This file is additive and does not alter plan state.
- No existing flags change meaning.
- The interactive TUI now stays open after the run finishes until the operator
  quits ([§FS-rhei-run-tui.1.5.7](rhei-run-tui.spec.md#157-liveness-color-and-lifecycle)); non-TTY and `--no-tui` runs still return when the run ends.

## 4. Implementation Surface

The engine refactor replaces direct `println!` sites in `run_agent_mode` (currently around `crates/rhei-cli/src/main.rs` lines 5007–5700) with `sink.emit(...)` calls. The call sites themselves do not change otherwise; the loop structure, task resolution, and spawn logic are preserved. The behavior of `StdoutSink` is defined to match today's formatted output, so this refactor is observably a no-op for all non-TTY users.

## 5. Dependencies

The new `rhei-tui` crate adds:

- `ratatui` — TUI widgets and layout.
- `crossterm` — terminal backend, input handling.
- `crossbeam-channel` — event channel between engine and render thread.

All three are pure Rust with no C dependencies. `notify` is already a workspace dependency and is reused for log tailing.

## 6. Related Specifications

- [Console-First Visualization UX](rhei-viz-ux.spec.md) — the shared look-and-feel
  this TUI and the browser dashboard both follow. [§FS-rhei-viz-ux](rhei-viz-ux.spec.md#fs-rhei-viz-ux-console-first-visualization-ux)
- [Rhei Usage](rhei-usage.spec.md) — `rhei run` execution modes and roles.
- [Agents Specification](rhei-agents.spec.md) — agent log capture and `runtime/logs/` layout.
- [Program States Specification](rhei-programs.spec.md) — program execution and exit-code transitions.
- [Run JSON Stream](rhei-run-json.spec.md) — the `JsonSink` record contract and `runtime/events.jsonl`.
- [Detached Runs](rhei-run-headless.spec.md) — attaching this surface to a run it did not start.
