# FS-rhei-run: `rhei run`

Drive a plan end-to-end by repeatedly claiming the next ready task, spawning the state's agent or program, waiting for completion, and performing the resulting transition. `rhei run` operates under `orchestrator` authority: the orchestrator — not the spawned subprocess — owns every state transition. See [Agents Specification — Completion Authority](rhei-agents.spec.md#31-completion-authority) for the full authority contract.

This document specifies the command contract and execution loop. The live terminal UI is specified separately in [rhei-run-tui.spec.md](rhei-run-tui.spec.md).

## 1. Usage

```bash
rhei run <RHEI_PLAN_OR_WORKSPACE> [flags]
```

## 2. Options

Flags are grouped by concern:

### 2.1. Standalone

| Flag                     | Default | Description                                                                |
|--------------------------|---------|----------------------------------------------------------------------------|
| `--dry-run`              | false   | Print the next pass — the work it would start and the transitions it would make — without executing them; see [§FS-rhei-run.4](rhei-run.spec.md#4-dry-run). For the whole schedule under an assumed outcome policy, see `rhei schedule` ([§FS-rhei-schedule](rhei-schedule.spec.md#fs-rhei-schedule-rhei-schedule)) |
| `--no-callbacks`         | false   | Skip execution of `on_leave` / `on_enter` callbacks                        |
| `--continue-on-error`    | false   | Continue to the next task when an agent or program exits non-zero          |
| `--parallel <N>`         | 1       | Maximum number of tasks to run concurrently; each task's `all_targets` / `all_models` arms run alongside it (0 = unlimited); see [§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts) |
| `--prices <PATH>`        | `defaults.prices`, else profile or built-in | Override profile-derived and built-in pricing with a validated local price book and copy it into the run's accounting roots. Its default is the `defaults.prices` settings key ([§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults)), which a machine or project file may set so every run here prices from one book; a path given on the command line wins. Without either, selected profiles with authored rates produce a generated snapshot before execution; otherwise built-in pricing is unchanged. See [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection). |
| `--rhei <RHEI_ID>`       | all     | Narrow this run to the named rheis (repeatable). See [§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei).                  |
| `--strict-inputs`        | false   | Seal this run's execution inputs and refuse a spawn, program or callback whose sealed inputs changed. Without it no seal is written or checked. See [§FS-rhei-run.3.8](rhei-run.spec.md#38-strict-inputs). |
| `--until-idle`           | false   | Run the available work, then return when every open task is waiting on a person or a future deadline, instead of sleeping for it. Exits `3` and reports the earliest next attempt. Implies plain output; conflicts with `--tui` and `--headless`. See [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 9 and [§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states). |
| `--tui`                  | auto    | Force TUI mode even when stdout is not detected as a TTY                   |
| `--no-tui`               | auto    | Force plain stdout output even when stdout is a TTY                        |
| `--json`                 | false   | Emit the run as a JSONL event stream on stdout. See [Run JSON Stream](rhei-run-json.spec.md) |
| `--headless`             | false   | Detach the run into its own session and print its run id. See [Detached Runs](rhei-run-headless.spec.md) |
| `--dashboard`            | auto    | Serve the loopback browser dashboard for this run                          |
| `--no-dashboard`         | auto    | Disable the loopback browser dashboard                                     |

### 2.2. Agent Execution

| Flag                    | Description                                                             |
|-------------------------|-------------------------------------------------------------------------|
| `--no-agent`            | Disable agent spawning; use callback-only advancement                   |
| `--agent <AGENT>`       | Override the agent for this run                                         |
| `--agent-mode <MODE>`   | Override the agent mode (named flag set) for this run                   |
| `--model <MODEL>`       | Override the model for this run                                         |

`--agent` and `--model` independently replace their named dimensions on
ordinary single state and task targets. Dimensions not named on the command
line retain their lower-precedence values, including an explicit target's
provider and optional mode. The composed identity is validated before
scheduling or spawn. `all_targets` is the exception: each fanout selector
retains all four of its encoded identity dimensions. Legacy `all_models`
continues to select each of its declared models while resolving its agent by
the normal precedence rules. [§FS-rhei-agents.1.4](rhei-agents.spec.md#14-resolution-order)

### 2.3. Snapshots

| Flag | Description |
|------|-------------|
| `--from-snapshot <ref>` | Override the concrete source selected by an authored `snapshot.inherit:` after that state's constraints are applied. See [Snapshot Operations Specification — Run Override](rhei-snapshot-operations.spec.md#2-run-override). |
| `--override-inherit` | Explicitly bypass authored source-selection and compatibility constraints for an ad-hoc debug run. The target state must still declare `snapshot.inherit:`. Requires `--from-snapshot`. |
| `--task <id>` | Select the task for an ambiguous snapshot override. |
| `--target <slug>` | Select the fanout target for an ambiguous snapshot override. |

### 2.4. Program Execution

| Flag                           | Description                                                                      |
|--------------------------------|----------------------------------------------------------------------------------|
| `--no-program`                 | Disable program spawning; use callback-only advancement for program states       |
| `--program-timeout <DURATION>` | Override the program timeout for this run (applied per program state)            |

### 2.5. Project Scope (`--rhei`)

`rhei run` drives a whole project by default: every load yields a Panta-rooted
graph, and a bare rhei is simply the single rhei of its implicit Panta
([§FS-rhei-panta.6.2](rhei-panta.spec.md#62-rhei-run)). `--rhei <RHEI_ID>` is repeatable and narrows the run to
the named rheis. With no `--rhei`, successfully published project members may
join the candidate set while the run is live ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)). With one or more `--rhei`
flags, the candidate set is exactly the member ids resolved at startup: later
members still participate in strict graph validation, dependency resolution,
and project-wide locking, but never become candidates in that run.

- An id that names no rhei in the project is an error listing the available
  rhei ids.
- Narrowing selects **candidate** tickets only. It narrows neither where their
  priors resolve nor the project's one invocation account: one account, one
  balance, whatever the selection ([§FS-rhei-budgets.1](rhei-budgets.spec.md#1-the-two-counts-and-the-days-spend)). A narrowing that
  opened a second balance would make `--rhei` the faucet.
  A candidate may still be blocked by a prior in a rhei outside
  the scope, and the no-work diagnostic names that prior as out of scope
  ([§FS-rhei-panta.6.1](rhei-panta.spec.md#61-readiness-and-rhei-next)).
- Before spawning, `rhei run` reports its resolved scope and the rheis it will
  touch, using the shared scope line:

  ```text
  Scope: `rhei run` narrowed to <N> rheis: <ids>
  ```

  A one-rhei project has no fan-out to report and stays quiet
  ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)). Because a TUI run takes over the screen right after
  launch, a narrowed run repeats the scope in the run journal
  (`Scope: narrowed to <ids>`), where the interactive view can show it.
- `--parallel > 1` stays available on a project, but two tickets of one rhei
  file are still concurrent work against a single checkout; the run warns and
  names such a file. Plan-file writes themselves serialize on the file lock.
  Only **top-level tickets** count toward a file: a subtask always executes
  inside its ticket's slot, so a file holding one ticket and its subtasks is
  not shared. When *every* ticket in the run lives in one plan file, parallel
  slots could only ever schedule same-file tickets — the run then falls back
  to sequential execution with a warning, exactly as for a bare single-file
  plan. `rhei validate` tests this same condition and warns before the run
  when a concurrent state would be serialized by it ([§FS-rhei-validate.4.5](rhei-validate.spec.md#45-a-layout-that-serializes-a-concurrent-state)).
- Both layout warnings — the shared file and the fallback to sequential — are
  the run's own records, not a line on stderr alone. Each is emitted into the
  run's one event stream as a warn-level `message` after `run_started`, beside
  the run's other initial validation warnings, so `--json`,
  `runtime/events.jsonl` and the TUI journal all carry it, and each frontend
  shows it where it shows any engine warning ([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)).
  `run_started` keeps reporting the parallelism the run schedules under.
- The run report's header carries that same parallelism
  ([§FS-rhei-run-report.2](rhei-run-report.spec.md#2-markdown-ui)). When the layout lowered it below the `--parallel` asked
  for, its `Mode:` line puts the requested value and the reason beside the
  number, naming the plan file relative to the workspace:
  `Mode: agent · parallel 1 (asked for 3; every ticket lives in tasks/01-fix.md)`.
  A run at the parallelism it asked for — a shared file included, which lowers
  nothing — keeps the bare `Mode: agent · parallel 3`.

### 2.6. Run Lock

At most one live run may drive a rhei's files at a time. A run acquires the
`.rhei/run.lock` of **every** involved execution root — the target's own root
plus each contained rhei's execution root — not just the root it was pointed
at. This is what makes a project-level `rhei run <project>` and a direct
`rhei run <project>/<rhei>` mutually exclusive: both contend on the member
rhei's lock. Locks are acquired in one canonical (sorted, absolute) order so
two multi-root runs cannot deadlock. `--dry-run` takes no locks
([§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)). Narrowing with `--rhei` does not narrow the lock set: a narrowed run
still locks the whole project, keeping lock behavior independent of scheduling
scope.

When a strict reload discovers a published member whose execution root was not
known at startup, the run acquires that root's `.rhei/run.lock` before it uses
the member. This applies even when an explicit `--rhei` keeps the member out of
the candidate set, so the run locks it without admitting it: scope never weakens
exclusion. New roots are added in the
same canonical order and use the same announced, interruptible foreground wait
or immediate detached-child refusal as startup locks. The project lock remains
held throughout; `--dry-run` remains lock-free and makes no live-admission
promise.

An operator-forced transition first observes the existing locks of the same
involved roots after stable validation and before confirmation. Observation is
read-only, creates no files, rewrites no owner and retains no exclusion during
typing; only observed contention refuses, while missing or uncertain evidence
falls through. It acquires those roots non-blocking after confirmation and
before its exclusive root guard, and holds them through marker removal
([§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)). It never queues behind
a live run. Both refusals name the verified run, its known journal-derived
scope and ticket membership, explain whole-project exclusion even outside that
scope, and say how to end the run safely and retry; unknown evidence stays
unknown ([§FS-rhei-errors.1.2](rhei-errors.spec.md#12-help)). A run can start
while the operator types and then prevent acquisition. Conversely, run startup
checks the pending-recovery interlock before and after acquiring its shared root
guards and refuses a marked root rather than completing or undoing the
operator's transaction ([§FS-rhei-recover.4](rhei-recover.spec.md#4-pending-root-interlock)).

A **foreground** run blocks on a lock another run holds — waiting for your turn
is a queueing idiom people use on purpose — but says so first, naming the run it
is waiting for. Blocking in total silence is indistinguishable from a hang. The
line goes to stderr when stdout is a record stream ([§FS-rhei-run-json.1](rhei-run-json.spec.md#1-selecting-the-format)). The
wait is **interruptible**: `Ctrl+C` ends it at once, reporting that it stopped
waiting and leaving the run that holds the lock untouched. A wait a command
announces has to be one the operator can take back, and a wait parked inside a
blocking `flock` cannot see the signal at all ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)). A **detached child** does
not queue: it fails immediately with the diagnostic above, because its launcher
is holding a startup handshake open and would otherwise report a timeout for
what is really a lock refusal ([§FS-rhei-run-headless.1.1](rhei-run-headless.spec.md#11-startup-is-synchronous)).

The lock is also the primary answer to *"is this run still alive?"* for a run
nobody is watching. Because the lock belongs to an opened inode rather than its
pathname, matching non-terminal registry and workspace descriptors stay live
when the held inode is renamed or unlinked only where the recorded process's
stable identity and ownership of that displaced lock can be proved. The two
descriptors must agree on both run id and pid; terminal and superseded identity
still take precedence
([§FS-rhei-run-headless.3](rhei-run-headless.spec.md#3-run-identity-and-liveness)).

### 2.7. Run Identity

Every non-dry run publishes a **run descriptor** naming its id, pid, workspace,
control URL, and status, and a durable **event log** of everything it emitted.
They are what let a separate process watch, attach to, or stop a run it did not
start — see [Detached Runs](rhei-run-headless.spec.md) and
[Run JSON Stream](rhei-run-json.spec.md). A foreground run publishes them too:
the identity belongs to the run, not to `--headless`.

After acquiring the existing run locks, a run selects one id of six lowercase
hexadecimal digits that is absent from retained run reports, descriptors, and durable
invocation records across all involved execution and accounting roots,
including shared roots. Report-only history and accounting-only history each
reserve an id independently. An occupied candidate is rejected and another
candidate checked; retries must progress even with a frozen wall clock and
must refuse safely if no unused id can be selected. A different unchecked
hash is not a uniqueness check. History is neither rewritten nor removed.

The selected in-memory identity is used for lock ownership, descriptors,
registry entries, events, reports, and both sequential and parallel accounting.
Best-effort descriptor publication failure does not trigger a second identity
or bypass collision checking. This preserves the existing short-id format,
artifact schemas, lookup behavior, and dry-run behavior without a new flag,
configuration, or migration.

## 3. Execution Loop

`rhei run` runs passes until no further forward progress is possible:

Mode selection: `rhei run` uses orchestrated subprocess execution whenever any reachable non-terminal, non-gating state declares autonomous work via `program`, `agent`, `target`, `all_targets`, `model`, or `all_models`. Callback-only advancement is entered only when no such state exists, or when the caller explicitly disables spawning with `--no-agent` and/or `--no-program`. If a state declares model/target-driven work but no agent transport resolves, `rhei run` fails with a missing-agent configuration error; it does not silently fall back to callback-only transitions for that state.

For mode selection only, a spawn-enabled program poll that satisfies every
ordinary readiness, scope, and selection constraint except that its persisted
poll deadline is still in the future counts as reachable autonomous work. The
deadline continues to exclude the task from the ready set until it elapses; it
delays the next subprocess attempt rather than hiding that attempt from mode
selection.

The built-in `pending` -> `completed` machine must not complete fresh work by
callbacks alone. A configured agent, including one selected by `defaults.agent`,
may execute a ready task in its profile's initial `pending` state when agent
spawning is enabled; the ordinary result obligations and transition rules still
apply. Without an agent, or with agent spawning disabled, `rhei run` must fail
without changing the task rather than callback-completing it. In that case the
manual worker loop must claim the task with `rhei next`, do the work, and finish
it with `rhei complete`.

Every reload made for scheduling is also a live-member admission checkpoint.
The run performs one after processing each completed worker, before choosing
the next sequential task or refilling a parallel slot, and once immediately
before its normal no-work or gate stopping decision. At a checkpoint the run
strictly reloads the complete project and applies the same complete-graph
semantic and execution-reference validation as startup before any ready-set
scan, parallel refill, or normal stopping decision. This validation runs even
when the discovered member ids are unchanged, so a task appended inside an
initialized member cannot enter the ready set under text that a fresh run
would refuse. An invalid reload stops scheduling through the existing
validation diagnostic and migration help, without rewriting the plan, with one
scoped exception: a break that falls inside the region of a task whose worker
is in flight or has just exited is that worker's edit, and the run waits for it,
restores that one region to its text before the attempt, and goes on
([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). Validation warnings retain
the initial report's once-per-run presentation.

Regression evidence for this checkpoint must first establish that the invalid
consumer was actually authored, including its `**Consumes:**` and missing direct
producer `**Prior:**` declaration. A supervisor that failed before appending has
left a different graph; fresh validation accepting that graph is not evidence
that checkpoint validation failed. A missing append is a fixture setup failure
and reports the live command's status, stdout, stderr and relevant task text
before fresh validation is attempted. With the invalid consumer present, both
live and fresh validation must name the declaration error and migration help,
and the consumer must neither execute nor produce a result.

The parallel regression also establishes that the blocker still occupies the
other live slot at the append. Healthy starts delayed seven seconds must reach
that checkpoint: coordination, slot occupancy and effective agent execution
bounds (including state, default and profile overrides) use the e2e binary's
one named fixture margin ([§REQ-cross-platform.8](../requirements/cross-platform.md#8-a-margin-outlasts-a-stalled-runner)). Successful runs do not wait that margin out. Sequential,
program and callback rejection coverage and the valid-append control retain
their existing obligations.

Under `--strict-inputs` a checkpoint checks each existing member's seal before
its machine is re-adopted from disk: a member whose sealed inputs changed is
not re-adopted and starts nothing more, and a newly admitted member is sealed
on arrival ([§FS-rhei-seal.8.6](rhei-seal.spec.md#86-admission)).

Only after that validation does the run compare discovered member ids with the
initialized set. The membership delta controls initialization and machine
adoption, not whether validation runs. With unchanged membership, the newly
resolved machines are validated but the scheduler continues using its held
machines; successful validation does not imply adoption of an edited `visits`
budget. A successful admission can replace held machines with newly resolved
ones, subject to the strict-input guarantees above. A manual gate release
during an active run explains this risk and stop/restart recovery
([§FS-rhei-transition-cmd.3.4](rhei-transition-cmd.spec.md#34-live-gate-release-into-a-visits-budget)).
A delta becomes eligible only after all of the following
succeed as one admission: merged settings reload; member machine and
callback-base resolution; acquisition of every new execution-root lock; and
initialization of the member's execution and accounting roots. Whole-run
state-machine, agent, and model overrides apply normally. An incompatible
member fails admission instead of inheriting an already initialized member's
machine or runtime paths.

Admission does not introduce a directory watcher or an unbounded idle wait. A
member visible in the final checkpoint snapshot is considered before stopping;
a member published after that snapshot waits for another run. Existing
interactive and headless gate waits keep their existing reload cadence. A
producer may therefore instantiate a follow-on member as its final program
action and have that work considered by the enclosing run, while a future
publication alone cannot keep a run alive indefinitely. Admission and failure
messages use the existing run-message and event-journal channel on text, TUI,
headless, and JSONL surfaces; no new output record family is introduced.
A slice of the worker pool's in-flight wait whose change probe saw a move is
one more checkpoint moment; the probe is not a scheduling reload, and a slice
whose reload fails starts nothing and stops nothing ([§FS-rhei-inflight-refill](rhei-inflight-refill.spec.md#fs-rhei-inflight-refill-refilling-a-free-slot-while-workers-run)).

1. Load the state machine and plan. Validate. Errors stop the run; the
   initial report's validation **warnings** ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)) are emitted once,
   in report order and in the same words `rhei validate` prints them. After the
   selected frontend emits `RunStarted` and before scheduling begins, the run
   emits each through `RunEvent::Message` at warning level. Plain and headless
   frontends write it to stderr; JSON writes one `message` record with
   `level: "warn"`; TUI, dashboard, and the durable event log retain that same
   event. A warning does not change run success. This validation scope and
   frequency are the same for ordinary, `--parallel`, and `--rhei` execution.
   A consumed producer missing only from the consumer's direct `**Prior:**`
   remains such an error: run names both tasks, includes the copyable
   `rhei migrate export-priors TARGET` help of
   [§FS-rhei-migrate.5](rhei-migrate.spec.md#5-recovery-sequence), and exits without changing dependency text. Headless and
   dry-run paths stop at the same boundary; none migrates implicitly.
2. Scan all task nodes, including child and grandchild tasks, and compute the
   *ready set*: tasks all of whose descendants are terminal, whose `**Prior:**`
   are all in successful terminal states
   (terminal and not `cancelled`), whose current state is non-terminal and
   non-gating, and whose current state's required `inputs:` all exist. Task
   counts, terminal counts, final state summaries, and remaining-work checks
   use the same full task tree. Tasks whose current state declares `poll:` and whose
   `metadata.tasks.<id>.pollNextAttemptAt.<state-name>` is later than the
   current wall-clock time are excluded from the ready set until the interval
   elapses, unless their reverted attempts have spent `poll.max_attempts`: then
   the deadline holds nothing back ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), and the ticket is ready for
   its spawn site to halt ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)). A task with an applicable provider-limit record ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)) spawns
   no invocation on that record's identity until its `nextAttemptAt`, and
   queued work sharing that identity is suppressed for the same interval. The
   continuous run, which is neither `--until-idle` nor `--dry-run`, also leaves
   a *held* task out of the ready set before it opens a pass. Holding is judged
   per invocation: a task is held while it has **at least one** invocation still
   to be spawned — one that step 3's pre-spawn completion check does not find
   satisfied — and every such invocation waits on an active deadline of its
   execution identity. One such invocation on a free identity keeps the task
   ready, and that arm spawns while the held arm waits. A task with no
   invocation left to spawn is not held, even while the identity of an arm it
   already satisfied still waits: it stays ready and takes its advance during
   the wait. So a fan-out with one held and one free identity runs its free arm
   during the wait, and once that arm is done the task waits like any other
   held task. When every task the scan returns is held and the deadline sleep of
   [Polling States](#51-polling-states) would find nothing to wake for, the continuous run keeps
   the scan as read, so a held task never turns a wait into a halt the scan
   alone would not have reached. `--until-idle` and `--dry-run` report the scan
   as read: a held task they list as ready is correct output, and its held
   invocations still do not spawn. See [Next Command](rhei-next.spec.md#3-default-behavior-claim-mode)
   for the manual claimability rule and [Polling States](#51-polling-states) for
   the poll scheduling rule.

   The descendant condition is the same eligibility rule `rhei next` applies
   ([§FS-rhei-next.3](rhei-next.spec.md#3-default-behavior-claim-mode)), and it is deliberately shared: a non-leaf task is a task
   in its own right, so the orchestrator schedules it — but only once the
   subtree it integrates is finished ([§FS-rhei-plan-language.3](rhei-plan-language.spec.md#3-semantic-constraints)). A parent with
   an agent state is therefore *not* spawned concurrently with its children;
   it is spawned after them. Nothing stamps a parent terminal because its
   descendants are, and a run that tried to would be rejected by the
   descendants-first guard on the shared transition path
   ([§FS-rhei-transition-cmd.3.1](rhei-transition-cmd.spec.md#31-descendants-first-on-terminal-entry)) rather than leaving behind a plan that fails
   `rhei validate`.

   A task in a *supervising* state, and every descendant of one, follow the
   hold/release rule instead of the descendant condition
   ([§FS-rhei-supervision.3.2](rhei-supervision.spec.md#32-readiness)): the supervisor is ready while its subtree is
   held and nothing beneath it is in flight; its descendants are ready only
   while every supervising ancestor has released them.
3. Up to `--parallel` tasks from the ready set are executed concurrently, subject to the [concurrent-state rule](#5-parallel-execution): at most one ready task per non-concurrent state is scheduled per pass. For each task:
   - Resolve the state's target: either an agent subprocess (`agent` or resolved target selector) or a program (`program`).
   - For an agent state with declared outputs, apply the visit-aware pre-spawn
     completion check of [§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)
     independently to every resolved invocation. Sequential, parallel, and
     dry-run scheduling use the same decision: initial work may be pre-seeded,
     successful work may be reused while the move count is unchanged, and a
     re-entered invocation without successful proof at the current move count
     is spawned even when its old artifacts still exist.
   - If the state declares `snapshot.inherit:`, resolve and preload the source snapshot before spawning the agent. Polling states reject `snapshot.inherit` in v1. See [Snapshots Specification](rhei-snapshots.spec.md).
   - Compose the agent prompt ([Agents Specification — Prompt Composition](rhei-agents.spec.md#3-prompt-composition)). A prompt that cannot be composed — a `required: true` handoff with no content, an unreadable prior result, or any missing or blank consumed export ([§FS-rhei-agents.3.3](rhei-agents.spec.md#33-consumed-export-preflight)) — fails **that task**, not the pass: `rhei run` reports the task and the reason, then applies the same rule as any other task failure, continuing to the next task under `--continue-on-error` and aborting with a non-zero exit code without it. Sibling tasks already spawned in the pass are unaffected. The refused task remains in its existing state and is retryable after the prompt input is repaired.
   - Spawn the subprocess with the state's resolved instructions, remaining
     transport and invocation-detail environment variables defined in
     [Agents Specification — Environment Variables](rhei-agents.spec.md#4-environment-variables), checkout-root working directory, and timeout.
   - Wait for the subprocess to exit, for the timeout to fire, or for the run to be interrupted. Each subprocess runs in its own process group and is terminated as a group — `SIGTERM`, grace 10 s, then `SIGKILL` — whichever of the three reasons ends it ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)).
4. On subprocess exit, evaluate the state's [Completion Condition](rhei-agents.spec.md#32-completion-condition): exit code `0` plus every required `outputs:` artifact present on disk. When the transition this exit would select lands on a `final: true` state, the ticket's non-empty `runtime/results/<task-id>.md` is one more required artifact of that condition ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)) — the subprocess is the worker that knows why the ticket is finishing, and it was told the path in its prompt ([§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition)), or, for a program, in `RHEI_RESULT_PATH` ([§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables)).

   That last artifact is owed on a **declared route** as well as on a zero exit:
   a non-zero exit firing an exact `exit_code:` match is the program choosing
   the edge ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)),
   so it is a worker speaking for itself and the engine has nothing to write in
   its place. Only that half of the condition extends. The state's declared
   `outputs:` are checked on a zero exit and skipped on a non-zero one, before
   a declared route as after it.
5. Select the outgoing transition without applying it yet.

   - **The condition holds, or the exit named its own edge.** Select the first
     declared transition whose `condition` / `exit_code` matches. A non-zero
     exit that fires an *exact* `exit_code:` match — an integer or an
     integer-array condition
     ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)) —
     belongs in this branch and not the next one: it is a **declared route**,
     the program's way of saying where the ticket goes, so the engine takes the
     edge and writes no result entry of its own
     ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)).
     A non-zero agent exit recognized as a provider refusal
     ([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)) or a provider unavailability
     ([§FS-rhei-provider-unavailability.2](rhei-provider-unavailability.spec.md#2-claude-code), [§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)) never reaches transition selection: it settles in
     place under [§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics) step 3, with or without
     `--continue-on-error`, and neither branch below applies to it.
   - **The engine ended the work, or the exit named no edge.** Its timeout
     fired; or the subprocess exited non-zero and matched no transition, or
     matched only a `"nonzero"` catch-all, or spent a poll state's attempt
     budget. Route through the
     state's error or timeout transition per
     [Agents Specification — Execution Loop](rhei-agents.spec.md#52-execution-loop).
     The error route selects only a transition the state declares with
     `exit_code` ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)), except a poll state's exhaustion
     edge: once its attempt budget is spent, a non-self-loop rule that declares
     no `exit_code:` matches too, and it is selected only when the exit has no
     applicable exact non-self-loop edge of its own, whatever order the rules
     are declared in ([§FS-rhei-programs.3.2.1](rhei-programs.spec.md#321-the-last-attempts-own-edge)).
     When no such transition is declared and `--continue-on-error` is unset,
     `rhei run` aborts with a non-zero exit code, saying why where the agent's
     stream did ([§FS-rhei-run.3.9](rhei-run.spec.md#39-an-unrecognized-exit-says-why)). These outcomes are the
     engine's own, so the engine supplies the ticket's result message for them
     ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)).
   - **The completion condition fails** — the subprocess exited `0` and a
     required `outputs:` artifact is missing, or the edge this exit selects
     lands on a `final: true` state and the ticket has no result
     ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). The
     second half holds for a declared route as well: an exact `exit_code:`
     match into a `final: true` state is the program's own answer, and the
     engine writes nothing in its place, so a program that leaves
     `RHEI_RESULT_PATH` empty stalls here
     ([§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables)).
     **No transition fires.** The ticket stays in the
     state it is in, the engine logs the missing-artifact warning of
     [§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics) naming every path it checked — the result under the
     artifact name `result`, so the operator sees which file the run is waiting
     for rather than a ticket that silently stopped advancing — and records the
     ticket as halted on missing outputs for the run report
     ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)). The stalled ticket is not spawned again for the
     rest of the pass, and the run **continues with the other claimable
     tickets**: in sequential mode (`--parallel 1`) exactly as in the worker
     pool, and with or without `--continue-on-error`, which governs non-zero
     exits and has nothing to say here. One ticket's failure to finish its own
     work is never a verdict on the tickets beside it. The run halts only when a
     pass makes no progress at all (step 9), and then exits non-zero with every
     stalled ticket named.

     The recovery is to **run the state again**, and only that. A later pass
     that reaches the ticket — this run's, or the next `rhei run`'s — schedules
     the same invocation, because step 3 skips an invocation only when the whole
     completion condition already holds for it ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)). The engine
     never advances the ticket instead: doing so would put it in a `final: true`
     state with no account of the work, and the only sentence the engine could
     write there would be about a worker it did not watch.

     Running the state again is bounded. One visit to a state — the span
     between two consecutive moves of the ticket — may be spawned at most
     `attempts` plus attended grants times ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)), a budget that is persisted with
     the visit and therefore survives the end of a run: a fresh `rhei run` does
     not buy the ticket a fresh allowance, because "once per run, forever" is
     exactly the unbounded case the budget exists for. Entering the state again
     is a new visit and does bring a fresh budget. When the budget is spent the
     ticket stalls here, through this same path and no other: it stays in its
     state, is out of the running for the rest of the run, is named in the halt
     with the attempts it spent and the artifact it still owes, and the run's
     exit code is the one step 9 gives any run that ends with tickets
     unfinished. No transition fires on an exhausted budget — an error edge, a
     timeout edge, or a move to `cancelled` would record a verdict on work the
     engine never saw.
     The halt preserves `The ticket stays in '{state}'.` and appends
     `rhei retry <ID>` recovery advice ([§FS-rhei-retry.3](rhei-retry.spec.md#3-output-and-halt-advice)). For a supervising
     visit it also names the held subtree and unread checkpoint count and
     warns that its self-loop releases instead. Poll behavior is unchanged.
     The halt is data as well as prose: a `spent_visit_halt` record follows
     the line on the run's JSON stream ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)), and
     `rhei list --json` marks the ticket `spent_visit` until a grant, a move
     or a reset ends the halt ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)).
   - **The subprocess exited `0` in a supervising state and the visit released
     nothing.** The completion condition held, but the edge it selects is the
     supervisor's own self-loop and the visit neither moved the subtree nor
     left it able to move ([§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits)). **No transition
     fires**, by the path above and with the same consequences: the ticket
     keeps its state, the visit is not spent, the engine warns naming the
     descendants left with nowhere to go, and the run carries on with the
     tickets beside it. Firing the self-loop would release the subtree on the
     strength of a visit that released nothing, and a released supervisor is
     woken only by a descendant that moves — so a subtree that cannot move
     would leave the run beyond the reach of a rerun rather than merely
     stalled.

     This is the one stall that does **not** charge the attempt budget above.
     The budget bounds a worker that could not answer for itself; this worker
     answered, and the engine withheld its edge, so the attempt is given back
     and a fresh `rhei run` does visit the state again. "Once per run, forever"
     is accepted here because the alternative is worse than unbounded: a
     supervisor bars its subtree while it is held, so a spent budget requires
     attended recovery ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)), and within a run the
     ticket is re-visited only after something else advanced
     ([§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits)).
   - **The worker's edit broke the plan.** The plan, re-read after the exit
     (step 4), fails to load at a line inside the worker's own task region.
     **No transition fires**, whatever the exit code and whichever edge it would
     have selected: the run restores the region to its text before the attempt,
     keeps what the worker wrote beside the attempt's log, and charges the
     attempt against the visit's budget
     ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). The rest is the missing-output path above: the
     ticket keeps its state, is not spawned again in the pass, and the run
     **continues with the other claimable tickets** in every mode, with or
     without `--continue-on-error`. A later pass retries the visit, and a spent
     budget stalls the ticket and names it in the halt.
6. For agent invocations, extract measured usage and write the accounting
   invocation record when the resolved agent supports accounting. Accounting
   failures affect cost coverage but do not alter transition selection. [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)
7. For agent-bearing states with supported snapshot sessions, write
   auto-emitted `_state` snapshots and any matching named `snapshot.emit:`
   after transition selection and before the transition is applied. Poll
   self-loop attempts do not emit because the selected transition is known;
   terminal poll exits may emit. See
   [Snapshots Specification — Emit on Exit](rhei-snapshots.spec.md#102-emit-on-exit).
8. Apply the selected transition and append one central state-transition entry
   to `runtime/state-transitions.log` as `<task-id> <from>@<to>`.

   **One selected transition does not reach this step: a poll state's
   self-loop.** Step 5 may select it, but the engine has already handled it by
   scheduling the next attempt and releasing the slot
   ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)), so there is no move to apply and no entry is
   appended — the task is in the state it was already in. The pass stops working
   that task and continues with the rest. Every other selected transition,
   including a poll state's exhaustion edge, is applied here.

   When the moved task has a supervising ancestor, the shared path records the
   checkpoint on the nearest one and holds its subtree ([§FS-rhei-supervision.2](rhei-supervision.spec.md#2-checkpoints)). The
   subprocess **must not** call `rhei transition` or `rhei complete`; the
   orchestrator owns the transition. When the effective target is `final:
   true`, the transition passes the terminal-result obligation
   ([§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry)) on the shared path like any other verb, and
   terminal result finalization is performed as defined in
   [Complete Command — Result File](rhei-complete.spec.md#3-result-file).
9. Repeat until no pass makes progress. Exit `0` when the plan reaches a state where every task is terminal. Exit non-zero when progress halts with non-terminal tasks remaining and no further advancement is possible.

   **A halt that follows a transition the engine could not fire says so.**
   When a timeout transition was selected for a task and failed to apply - its
   charge refused, say, because the budget path could not be reached - the run
   has already printed a `warning: failed to fire timeout transition` line
   naming the task and the cause. The halt that follows keeps its exit status,
   but its help does not describe the remaining tasks as blocked, gated, or
   assigned, which that task is not, and does not send the reader to `rhei
   list`, which cannot show why. It says a timeout transition could not be
   fired and points at the warning above.

   **A halt caused by refused spawning identifies that refusal.** If a remaining
   task cannot advance because its spawn was refused, the final halt keeps its
   exit status and names refused spawning, directing the reader to the concrete
   refusal diagnostic and its cause (or repeating the affected task/log and
   cause). It must not describe that task as blocked, gated, or assigned, or
   send the reader only to `rhei list`, which cannot explain the refusal. This
   applies to agents and programs in serial and parallel execution, including
   a polling attempt refused within the same run after its preceding attempt's
   completion record could not be persisted ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). The
   unaccounted log remains unchanged and the worker is not spawned over it;
   polling bounds and existing recovery commands remain in force. Ordinary
   blockage help and the timeout-transition diagnostic above retain their
   meanings when those are the reasons for the halt.

   **With `--until-idle`, this step has a third outcome.** Where a continuous
   run with nothing ready would consult the earliest effective deadline and
   sleep ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), a selected run performs the same final live-member admission
   checkpoint and **returns idle** instead: nothing is ready, nothing is in
   flight, and every in-scope non-terminal task is *idle-compatible*. It exits
   `3`, names the dominant kind of wait, and reports the earliest instant at
   which a next invocation could find work
   ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout), [§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)). Nothing else changes: the
   option drains rather than making one scan — newly ready dependents and
   already-due retries run, parallel slots refill, and an in-flight worker is
   never abandoned, because a sleep site is unreachable while one is running —
   and the pass loop, the readiness rules, the admission checkpoint, and [§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)'s
   three reasons for ending early are untouched. A run that does not select the
   option keeps every exit code and every byte of output it has today.

   A non-terminal task is **idle-compatible** exactly when the single blocker
   the plan-wide classification of [§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout) selects for it
   resumes by a mechanism the plan already declares — a deadline that elapses
   on its own, or a decision the contract is already waiting on a person to
   make — with nothing for an operator to repair in the plan, the workspace, or
   the environment. For the three structural entries at the head of that order,
   a supervisor's hold, an open descendant subtree and an unsatisfied
   `**Prior:**`, the predicate follows the classified blocker at the other end —
   and the open-subtree entry carries the exception that point publishes with
   it: a supervising task is classified by its own gate and its own
   `**Assignee:**` before its subtree, because it is ready while that subtree is
   open, so a claimed supervisor over a waiting child is **not**
   idle-compatible however calm the wait beneath it is. So a task that is both
   gated and claimed classifies as gated and *is* idle-compatible, because
   releasing the claim moves nothing while the gate holds; a task that is both
   polled and claimed classifies as claimed and is not, because a claim really
   does stop a poll from reaching its next attempt. Naming a new blocker kind
   means giving it a rank in that same order, because that is where its
   idle-compatibility is decided. Idle is a property of the whole in-scope
   plan: one in-scope task whose classified blocker is actionable defeats it
   however many tasks wait beside it, so a real problem never hides under a
   waiting result, and an interrupt ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)) defeats both.
   `--continue-on-error` governs how far independent work drains inside a pass
   and never this precedence.

   The stopping boundary is the final admission checkpoint, read against one
   captured `now`. A deadline at or before that instant makes its task ready,
   so the run takes another pass instead of stopping; a deadline after it is
   reported even if it elapses before the caller reads the report. The reported
   instant is a lower bound on when a next invocation could find work, never an
   assertion about when the process stopped: *do not call before this; calling
   after is always safe.*

   This is the **pass loop's** bound, and it is not the attempt budget of step
   5. The two answer different questions and neither substitutes for the other:
   the budget bounds how many times one visit to a state may be spawned, across
   runs; the pass loop bounds how long *this* run keeps trying, given what its
   passes achieve.

   A ticket that stalled under step 5 is out of the running until the run
   releases it, and when the run does is [§FS-rhei-run.3.5](rhei-run.spec.md#35-resumed-program-poll-deadline-regression)'s rule
   ([§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release)).

**Who supplies the result on a terminal edge**

`rhei run` never invents one. Each route says who does:

| Route | Terminal result comes from |
|-------|-----------------------------|
| Agent or program exits `0` and the selected edge is terminal | The subprocess, which wrote `runtime/results/<task-id>.md` before exiting. Missing, and step 4 fails the completion condition (no transition, task stays put). |
| A **fanned-out** state (`all_targets` / `all_models`) whose selected edge is terminal | Every invocation, each into its own fragment `runtime/results/<task-id>/<state>/<visit_count>/<identity>.md`; the completion condition checks the invocation's own fragment, and once the last fragment lands `rhei run` merges them into `runtime/results/<task-id>.md` before applying the transition, idempotently ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). One worker's account never stands in for another's, and no invocation overwrites a sibling. A `program:` state is not fanned out: it runs once and writes the ticket-level file. |
| Timeout ([§FS-rhei-agents.7.3](rhei-agents.spec.md#73-timeout-behavior)) | The engine, which knows the timeout that ended the work and writes it as the result message. |
| Unavailable required tooling ([§FS-rhei-agents.6](rhei-agents.spec.md#6-missing-tooling)) | The engine, which names the kind and the unavailable ids. |
| Non-zero subprocess exit that named no edge — an error transition, an unmatched code, or a `"nonzero"` catch-all | The engine, which names the exit code. |
| Non-zero subprocess exit that fired an **exact** `exit_code:` match ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)) | The subprocess. The exit is a declared route rather than a failure the engine could narrate, so the ticket's result is the program's to write (`RHEI_RESULT_PATH`, [§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables)). Missing, and step 4 fails the completion condition exactly as it does on a zero exit. |
| Callback-only advancement (`--no-agent`, or a machine with no autonomous state) | A callback that wrote the result file, if one did — otherwise the engine, which records that it took the edge itself and that **no worker result was recorded**. What it says about the worker is what it can prove: with a spawn record for the source state on disk ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) the sentence names the worker that ran — `agent '<id>'` or `program \`<command>\`` — its log, and how it ended; only with no such record does it say that no worker ran. |
| Human gate released from a live surface — browser dashboard ([§FS-rhei-viz.5.1](rhei-viz.spec.md#51-human-gate-transitions)) or TUI ([§FS-rhei-run-tui.1.5.5](rhei-run-tui.spec.md#155-live-actions-intervene-and-human-gate)) | The human who released it, through the gate surface's own optional **Result** field. The message rides the transition like `rhei transition --result` does. Left blank with no result on disk, a release into a terminal state is refused, and the refusal names `rhei transition <id> --from <state> --to <state> --result "<why>"`. Releasing a gate into a non-terminal state is unaffected either way. |

The line the table draws is one rule: **the engine writes a result only for the
outcomes the engine itself produced** — a timeout it fired, tooling it could not
start, an exit code it read that no declared route matched, an edge it walked
with no subprocess in the state.
It never speaks for a worker that ran, and it never speaks for a human. Where a
worker ran, a missing result is a failed completion condition, not a sentence
the engine makes up; where a human decided, the human is asked — which is why
the gate surfaces have a field to answer in rather than a refusal to work
around.

The callback-only sentence is a fallback, not boilerplate: it is written only
when the edge really did land on a `final: true` state and the ticket has no
result of its own, so a callback that writes one is never overwritten or
contradicted. Recording "no worker result was recorded" is the point — it is
the fact the old, empty result file withheld, and the reason the audit trail
used to depend on which verb drove the plan.

The clause about the worker is checked, not assumed, and what it is checked
against is the spawn record of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records) — never the presence of a log
file. A log is opened, and its header written, *before* the subprocess starts,
so a `command:` naming a binary that does not exist leaves a log behind for a
worker that never ran; recording that such a worker "ran in that state earlier"
would be the same class of lie as recording that none did. A spawn record is
written when a subprocess **ends**, so its presence is proof one ran.

Where a record is found the recorded sentence names the worker — the agent id,
or the program's command — the log it wrote, how it ended, and that it wrote no
result: the fact the reader needs, and the opposite of what "no agent ran" would
have told them. The record is matched by its `task` and `state` fields, so a
state never inherits the account of a state whose name it is a prefix of. With
no record, the sentence says that no agent or program ran in that state, which
is then true.

The account also says whether the state's declared `outputs:` were verified on
this edge — not asserted, reported: the check either ran and passed immediately
before the result was recorded, or it was waived because the edge lands on the
reserved `cancelled` state ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)), and the sentence says which.
A state that declares no `outputs:` has nothing to report and the clause is
omitted.

The accounting record is deliberately not the evidence: it is written only for
agents that support accounting (step 6), so a missing one proves nothing.

`rhei run` does not transition out of [gating states](rhei-states.spec.md#12-per-state-fields) — exiting one requires an explicit human-initiated `rhei transition` call.

Gating states are a barrier, not an immediate global abort. If one task enters a
gating state while other non-gating tasks are already running, or while other
independent non-gating tasks remain ready, `rhei run` lets that remaining
non-gating work finish. The run halts for human input only when the remaining
non-terminal tasks are either themselves in gating states or blocked behind a
gating dependency. In other words: a gate waits for everyone else to complete,
then stops autonomous progress at the boundary.

### 3.1. Git Consistency After Subprocess Commits

The orchestrator-owned transition in step 8 is a durable-state write to the
authored plan or workspace task file. If a subprocess creates a Git commit
before that write, the commit cannot include the later Rhei-owned transition
without violating orchestrator authority.

When a non-dry-run execution starts inside a Git repository, `rhei run`
records the starting `HEAD`. If the final success path observes that `HEAD`
changed during the run, it must inspect tracked changes under the plan input
and `runtime/results` before returning success. The path check resolves the
actual plan or workspace path independent of the operator's current directory,
so `rhei run plan.rhei.md` from a subdirectory and `rhei run
path/to/plan.rhei.md` from the repository root are equivalent for this
postcondition.

If any of those Rhei-owned tracked paths remain dirty, `rhei run` exits
non-zero with a diagnostic that names the paths instead of silently reporting a
durable success. This check is read-only: it does not create commits, stage
files, or reject untracked runtime artifacts. Outside Git repositories, or
when `HEAD` does not move during the run, the check is a no-op.
[§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

### 3.2. Interruption and Process Ownership

`rhei run` owns the lifetime of every subprocess it starts. There is one
early-termination path and three reasons to take it: the invocation's own
deadline, an operator interrupt, and the supervisor's death. Timeout and
shutdown are two triggers of the same routine.

**What this covers.** Every subprocess `rhei run` starts itself to do a
ticket's work: agents, programs, and the snapshot redactor
([§FS-rhei-snapshots](rhei-snapshots.spec.md#fs-rhei-snapshots-rhei-session-snapshots-specification)). Three are deliberately outside it: a subprocess a
*callback* starts is that callback's own child and is governed by the callback
contract; the `git` queries of the consistency check of [§FS-rhei-run.3.1](rhei-run.spec.md#31-git-consistency-after-subprocess-commits) are short
synchronous bookkeeping that has ended before the check returns; and the editor
the browser dashboard launches ([§FS-rhei-viz.5](rhei-viz.spec.md#5-running-execution-view)) is detached on purpose, because
it is the operator's and outliving the run is the point.

**Process groups.** Each such subprocess starts in its own process group, which
its descendants inherit — MCP servers, shell tools, background jobs.
Termination signals the **group**, never the direct child alone, so an
invocation cannot leave live processes behind by handing its work to a
grandchild. A subprocess never inherits the operator's terminal on standard
input: one that is not handed piped input gets `/dev/null`, so no agent
competes for the keystrokes meant for `rhei run`.

**One termination sequence.** A timeout ([§FS-rhei-agents.7.3](rhei-agents.spec.md#73-timeout-behavior)) and an
interruption both terminate the group with `SIGTERM`, a 10-second grace, then
`SIGKILL`. The invocation is reaped and its log footer closed either way. Every
early termination takes this sequence, including the ones no waiter reached —
an invocation abandoned by an error between its spawn and its wait is asked to
stop and given its grace like any other, because nothing about the way the run
is leaving makes that group less entitled to flush its work and unlink its
temporary files.

**A shutdown outranks a deadline.** An invocation can reach both at once — one
seconds from its timeout when the operator hits Ctrl+C. That invocation is
**interrupted**, not timed out: it fires no timeout transition, and the ticket
keeps the state a shutdown promised to leave it in.

This holds **whenever the shutdown arrives**, including inside the grace the
deadline itself opened. An invocation past its timeout is still owed its ten
seconds to flush and commit, and an operator may interrupt the run at any point
in them; the invocation that grace was running for is then interrupted, not
timed out. Deciding the cause on the way *into* the grace and not again on the
way out fired a timeout transition on a ticket the shutdown had promised to
leave alone, and left the run's own report calling the run interrupted while its
ledger called the ticket timed out.

**A death the shutdown delivered is an interruption.** An invocation that ends
on its own, without exiting successfully, once the run's shutdown has begun is
recorded `interrupted` exactly like one the sequence ended: it fires no
transition and spends no attempt ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)). The usual case is an
agent dead of its own copy of the signal that stopped the run — systemd's
default `KillMode=control-group`, a container stop, or a `kill` to a whole
session delivers it to every process at once, so the agent is gone before the
run reaches it. The same delivery that stops the run must not cost the ticket
an attempt that `rhei stop` would not. An invocation that exits `0` at that
instant keeps its real ending, because it finished its work before the shutdown
could stop it.

**Interruption.** `SIGINT`, `SIGTERM`, and `SIGHUP` delivered to `rhei run`
interrupt the run. Ctrl+C under the TUI is the same event, because the TUI
restores the terminal and re-raises `SIGINT` on the process
([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)). So is `rhei stop`, which delivers the same signal to a
detached run's pid and adds nothing to this contract
([§FS-rhei-run-headless.7](rhei-run-headless.spec.md#7-rhei-stop)). Ctrl+C in an *attached* surface is not this event at
all: it disconnects the surface and never reaches the run
([§FS-rhei-run-headless.5.1](rhei-run-headless.spec.md#51-attaching-does-not-drive)). On the first such signal `rhei run`:

1. schedules no further work — no new pass begins, no freed worker slot
   refills, and the scheduler's waits return at once instead of sleeping out
   their interval. A ticket the pass had already chosen but not yet started is
   **not** started: it is left exactly as an unselected ticket, with no
   subprocess, no log, and no journal entry. Only invocations already in flight
   when the signal arrived are terminated;
2. terminates each in-flight invocation's process group with the sequence above
   and reaps it;
3. **fires no transition for an interrupted invocation.** The ticket keeps the
   state it was in, its task file is not rewritten, and
   `runtime/state-transitions.log` gains no entry. An interruption is neither a
   failure nor a timeout: no error transition, no timeout transition, no
   missing-output stall. The next `rhei run` re-executes the state. A
   *supporting* subprocess that is interrupted — the snapshot redactor — fails
   the step that started it, reporting the interruption and not a timeout; the
   ticket is left in its state by that failure exactly as it is by any other
   redactor failure.
4. records the invocation as `interrupted` — in the run report's ledger and
   invocations ([§FS-rhei-run-report.4](rhei-run-report.spec.md#4-transition-ledger)), in the run journal, and in the agent or
   program log footer ([§FS-rhei-agents.8](rhei-agents.spec.md#8-log-capture)) — and names the log path;
5. exits `128 + signal`: `130` for `SIGINT`, `143` for `SIGTERM`, `129` for
   `SIGHUP`. A run interrupted with non-terminal tickets remaining reports the
   interruption, not the halt diagnostic of [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 9. It reports the
   interruption when the signal cut the run's loop short — which is what the
   points above describe. A run whose loop had already finished when the signal
   arrived, one parked on the TUI's finished screen ([§FS-rhei-run-tui.1.5.7](rhei-run-tui.spec.md#157-liveness-color-and-lifecycle)),
   reports its own result instead: nothing was interrupted. It still exits
   `128 + signal`, because a signalled process reports its signal.

A **second** signal skips the grace and `SIGKILL`s every live group at once.
Only the operator can ask for that, and only by signalling twice. A run tearing
itself down for its own reasons — an error return, a panic unwind — stops its
work without shortening anyone's grace, so a single Ctrl+C is never escalated
into an immediate kill by a failure somewhere else in the run.
The operator is told so once, while the first shutdown is in progress, as a
warning on the run's event stream; the frontend decides where it is legible
([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)). One notice, whichever waiter notices the interrupt
first — not one per invocation:

```text
Interrupted — terminating 2 invocation(s) (auth.1@implement, auth.3@review); press Ctrl+C again to kill immediately.
```

**An interruption is the operator's, not the run's.** The teardown that ends
in-flight invocations serves both an operator's signal and a run unwinding from
its own failure, and the invocations it ends carry the same `interrupted`
record either way. Only the first is an *interrupted run*: only a signal makes
the run report the interruption, exit `128 + signal`, or tell the operator to
re-run to continue. A run that died of an error reports the error, and its
tickets are described by why the run failed — never by "re-run to continue",
which would point the operator away from the failure that killed them.

Either way, every invocation the teardown ends is recorded as item 4 says
before `rhei run` exits — on an interrupt, an error return, or a stop on a break
no exited worker made ([§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed)). Reaping an invocation is not
recording it, so the run waits for the record and never exits between the two.

**Supervisor death.** Termination is not conditional on a signal `rhei run` can
handle. An early error return, a panic unwind, and a normal end all pass
through the same group-termination path before the command returns. On Linux
each subprocess additionally arms a parent-death signal, so a `SIGKILL`ed or
OOM-killed supervisor — which runs no code at all — still delivers `SIGTERM` to
what it started. That backstop is best-effort and Linux-only; the handled paths
above are the contract. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

**After a supervisor's death.** The next `rhei run` finalizes the killed run
before it plans a spawn ([§FS-rhei-evidence.9.3](rhei-evidence.spec.md#93-a-run-killed-outright)), and then picks up where it
died. An agent visit it cut off resumes as its next attempt once its process
group is gone, earlier states are not repeated, and the killed transcript is
kept byte for byte; while anything in the group still runs, the run refuses that
ticket and lists what to stop. A program visit it cut off is refused and left for
a person, because the program may have finished. rhei neither adopts nor reaps
what the dead run started ([§FS-rhei-agents.8.1.1](rhei-agents.spec.md#811-an-agent-killed-with-its-run)).

**Lost console output.** When the run's own output disappears mid-run — the
reader of a pipe stopped (`EPIPE`), or the terminal it was printing to went
away (`EIO`) — `rhei run` ends the way a Unix filter does: quietly, with status
`141`, or `128 + signal` when a signal had already arrived. It ends that way
**after terminating every in-flight process group**, because an exit taken from
inside a failed print runs no destructors and none of the paths above can fire.
`EPIPE` says the reader is gone wherever it points. `EIO` says it only on a
terminal — on a redirected stdout it is an ordinary write failure, a full device
or a dropped mount, and must be reported as one. Which of the two a stream is,
is decided by a reading taken **at startup**: a pty whose master has closed
fails `isatty` with `EIO` like every other ioctl on it, so a stream asked
afterwards denies ever having been a terminal, at exactly the moment the answer
decides whether the run ends quietly or aborts mid-unwind.

No run report is written in that case: there is nowhere left to say so, and
what the run did is in the task files, which are already current. A terminal
that goes away *after* the run has ended finds the report already on disk
([§FS-rhei-run-tui.1.8](rhei-run-tui.spec.md#18-failure-modes)).

**Evidence across an early end.** An invocation that is interrupted gets an
evidence end record with `ending: interrupted`, and an interrupted run still
writes its manifest with the run's status. A run killed outright writes
neither; the next `rhei run` in that workspace finalizes it as `incomplete`
once it holds the run lock ([§FS-rhei-evidence.9.3](rhei-evidence.spec.md#93-a-run-killed-outright)).

#### 3.2.1. Proving Shutdown Inside Deadline-Triggered Grace

A test of shutdown precedence inside the deadline-triggered grace must
establish the order it claims: the stop token is initially unset and the
deadline expired; the real termination sequence enters grace; the shutdown
raise completes; termination and reaping complete; the returned cause is
`Interrupted`. The test must assert that delivery happened inside that
termination path. Raising before the wait proves a different case, and joining
a sleeping raiser after the wait proves only eventual delivery.

Delivery must be ordered independently of how quickly a worker is scheduled.
An invocation-local synchronous test hook at grace entry may provide that
order, but it must run before termination can complete even if a stalled
waiter skips every time-guarded grace poll. A hook reachable only from such a
poll does not establish the premise. Test support must affect only the
invocation under test and leave the normal termination policy unchanged. A
handshake alternative must hold termination until delivery is acknowledged,
bound every wait with a generous finite margin, and release, kill, and reap
on failure. [§REQ-cross-platform.8](../requirements/cross-platform.md#8-a-margin-outlasts-a-stalled-runner)

The test retains the real deadline-triggered termination and its grace bound;
lengthening grace or accepting either cause does not prove the ordering.
[§REQ-cross-platform.8.1](../requirements/cross-platform.md#81-a-bound-that-is-the-behaviour-stays-as-tight-as-the-behaviour)
As a negative control, removing only the final shutdown reread after
termination must make the ordered test fail with `TimedOut` instead of
`Interrupted`. A scheduling measure that delays the old sleeping raiser beyond
grace exposes the harness defect separately: a raise after cause selection
does not establish a mid-grace shutdown or a production classification defect.

### 3.3. Provider-Limit Parking

A recognized provider limit ([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)) parks the invocation
instead of routing its non-zero exit as an agent failure. The task
keeps its authored state, no transition or callback fires, no snapshot is
emitted, and the invocation does not spend the state visit's `attempts:`
budget. Its log, spawn record, and any reported usage remain available.

The observation instant is the subprocess-completion wall clock captured before
classification. The safe boundary is the first instant of the minute following
the reported minute, including a date or year rollover.

For a time-of-day line that prints no date, Rhei resolves the reported reset
against the observation's local date in the printed IANA zone. If that boundary
is not strictly later than the observation, Rhei resolves the same local minute
on the next local date. This named-zone policy is unchanged.

For a time-of-day line that prints a date, Rhei resolves the printed month, day
and minute in the printed IANA zone, first in the observation's year in that
zone and then in the following year, skipping a year in which that date does
not exist, such as Feb 29 outside a leap year. The reset is the first of these
whose safe boundary is strictly later than the observation; Rhei never tries a
third year. The line counts only if that reset is at most its period word's
maximum ([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)) after the observation, inclusive and measured in
elapsed time, so a clock change inside the window neither stretches nor
shrinks it. Both the reset minute and its following minute must resolve
uniquely in the zone, as for a line without a date. Observed at
2026-11-26T08:42:39Z, `You've hit your weekly limit · resets Dec 1, 1pm
(Europe/Zurich)` parks until `2026-12-01T12:01:00Z`, and `resets Jan 2, 1pm`
observed on 2026-12-30 resolves into 2027. A reset already passed this year, or
more than its maximum away, is an ordinary process result.

For the absolute-date Codex grammar, Rhei resolves the printed date and minute
with the machine's OS-local timezone rules. Both the reported minute and its
following-minute boundary must resolve uniquely. Invalid calendar dates,
daylight-saving gaps or overlaps in either minute, unavailable local resolution,
and a safe boundary at or before observation remain ordinary process results.
At an offset transition, the missing or repeated civil-time interval includes
its first instant and excludes its end; the first minute after it is unique.
Rhei never rolls an absolute date forward and never substitutes UTC for an
unavailable local zone. Codex and Rhei must use the same local timezone; a
remote wrapper configured differently can report a different instant.

Both grammars require unique resolution of the reported minute and boundary;
Rhei does not guess through a daylight-saving overlap or gap. The resulting
`nextAttemptAt` is stored as an RFC 3339 UTC instant, in the existing schema.
A final UTC boundary that cannot round-trip through the existing deadline
reader is unavailable conversion and remains an ordinary process result;
Rhei does not clamp it or widen the persisted format.
A later valid deadline
for the same task, state, and identity replaces an earlier one; an earlier or
equal deadline does not shorten an active wait.

The wait is runtime-owned frontmatter metadata with this state-qualified
shape:

```yaml
metadata:
  tasks:
    <task-id>:
      providerLimits:
        <state-name>:
          identity:
            agent: codex
            provider: openai
          signal: "You've hit your session limit · resets 10:20pm (Europe/Zurich)"
          observedAt: "2026-09-16T19:03:12Z"
          nextAttemptAt: "2026-09-16T20:21:00Z"
```

The `agent` field is the resolved agent registry id, recorded verbatim. It says
which invocation observed the limit and it keys the suppression below; it is
not a recognition condition, and a record naming any other entry reads exactly
the same way ([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)).

The execution identity is the pair of resolved agent registry id and resolved
provider. For a `pi` invocation that resolves no provider, the
identity's provider is the one [§FS-rhei-provider-unavailability.1](rhei-provider-unavailability.spec.md#1-pi) derives from its model, so a wait
written under `pi:openai-codex/<model>` holds `pi:openai-codex:<model>` and the
reverse. Model, mode, and task are deliberately not part of it: a refusal's
signal and a give-up's describe a provider session, not one model and not one
ticket, and Codex's capacity sentence ([§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)), the one signal that
does name one model, is keyed on the pair all the same, so its wait also holds
new work on that agent's other models under the provider until its backoff
ends. The agent registry id stays in because no transport exposes an account
identifier, and the registry id is the narrowest thing Rhei can observe that tracks one — a
site running two accounts against one provider runs them under two registry
entries, with different binaries, configuration homes, and credentials. Keying
on the pair therefore under-suppresses across accounts rather than
over-suppresses: two entries on one account each spend at most one refusal per
limit window learning the same limit. That is the better of the two errors,
because over-suppression parks work the provider would have accepted, and a
Codex capacity wait is the one place rhei accepts the other error instead: it
over-suppresses by the agent's other models under that provider, but only for a
backoff that starts at one minute and doubles only while capacity endings
repeat, which costs less than putting the model into the identity of every
wait. Only the reporting task's record is persisted, but every active record
suppresses not-yet-started work with that identity. Already-running work and work with any other identity
continue. If several active records share an identity, suppression lasts until
their latest applicable deadline.

The record survives interruption and process restart. It applies only while
the named task remains in the keyed state; a stale record never blocks or
describes another state. Rhei removes it when that task successfully resumes,
when the task transitions out of the state, or when `rhei reset` removes the
task's runtime metadata. Failed or repeated provider-limited resumptions retain
or update it under the rules above.

A recognized provider unavailability ([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)) writes its wait into
the same record, with `kind: unavailable` beside `identity` and the family's
own give-up text as its `signal` — pi's `finalError`, the text of Claude
Code's `is_api_error_message` event, or Codex's capacity sentence; a record without `kind` is a limit, and an older
rhei reads this one as a limit with the same deadline. Its deadline is a
backoff, not a reset: the visit's `n`-th such ending, counted by the spawn
record's `unavailable` ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)), waits `2^(n-1)` minutes after
`observedAt` — 1, 2, 4, 8, 16 and 32 — and 60 minutes from the seventh on.
Everything else is the rules above. The later deadline wins whichever kind set
it, so a reset at 10 pm outranks a two-minute backoff. A recognized ending is
not a successful resumption, so it updates the record rather than removing it.
The wait suppresses not-yet-started work with its identity, joins the deadline
scan ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), and is deliberate waiting, never Attention. A charged
ending that spends the visit's last attempt writes no wait ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)).

A parked task is in deliberate waiting, not stalled, failed, or in Attention.
When no other runnable work remains, a foreground or headless run stays alive
and sleeps until provider-limited work becomes eligible. An operator interrupt
ends the run under [§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership) without losing the wait; a later run uses
the persisted deadline. Headless launch still returns its run id immediately,
and attach reads the same provider and deadline from the run event stream.

Conformance tests for concurrent provider-limit parking observe every durable,
state-qualified wait while the run remains live, then verify uncharged records
and eventual resumption under a portable controlled delay. Finite test patience
does not establish a provider-parking latency guarantee.

### 3.4. Bound Admission

Every spawn in step 3 passes one admission checkpoint first, at the existing
pre-spawn point and before the subprocess is created
([§FS-rhei-budgets.6.1](rhei-budgets.spec.md#61-the-transaction)). It checks one travel unit for the ticket and one
invocation unit per arm against the bounds in force, reserves them durably, and
only then lets the spawn proceed. Every spawn path enters here: retries, poll
attempts, fanout arms, supervisor wake-ups, appended members, concurrent
passes, and nested runs. `--continue-on-error` does not waive it.

A **refused** admission takes the stall path of step 5 and adds nothing to it.
No transition fires, no task result is written, no terminal outcome is invented,
and the ticket stays exactly where it is with its earned artifacts intact. The
pass stops working that ticket and continues with the others; the run exits
non-zero under step 9 once a pass makes no progress, naming every ticket it
stopped and why.

Budget-admission refusals participate in the final refusal diagnosis of step 9
in both serial and parallel execution, including initial pool fills and refills.
The final halt identifies refused admission (or refused spawning), names every
affected ticket and its refused state, and repeats its concrete cause or points
to the refusal diagnostic above. It must not replace that diagnosis with the
generic blocked, gated, or assigned explanation or send the reader only to
`rhei list`. The diagnostic and help together give an actionable remedy: for an
unavailable inherited ancestor, they identify
`RHEI_BUDGET_PARENT_RESERVATION` as the source and explain how to correct the
inherited descriptor or, for a run outside that ancestor's context, remove it
from the environment before retrying
([§FS-rhei-budgets.7.1](rhei-budgets.spec.md#71-how-the-descriptor-reaches-a-nested-run)).
Refusal evidence remains relevant while the ticket is stranded in that state;
a later successful admission or state change must not leave stale refusal help.
Allocation-refusal, ordinary-blockage, and unfired-timeout diagnoses retain
their meanings when those cause the halt.

The halt names the dimension, the effective bound with its value source and —
when the machine clamped it — its limiting source, the consumed, outstanding
and remaining amounts, the accounting mode, and exactly the one remedy that
raises the limiter that actually stopped the work ([§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion)). It
never names an inner value the ceiling would clamp.

This is a **fourth** distinct bound over the same spawns, and it answers a
question none of the other three asks ([§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels)): the
timeout bounds one round, `attempts:` bounds one visit, the pass loop of step 9
bounds *this* run, and admission bounds the ticket's whole life and the
project's whole day. A run that ends because the pass loop made no progress and
a run that ends because a bound is spent are reported as the different things
they are.

`rhei run --dry-run` ([§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)) runs this checkpoint read-only: it reports
each bound with its value, source, and what the predicted pass would cost, and
debits nothing.

### 3.5. Resumed Program Poll Deadline Regression

Restarting a program poll during its persisted backoff keeps autonomous
execution selected ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)), but must not create the next subprocess before the
original deadline ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)). After that deadline, the resumed run must execute
the program and route from its actual exit ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)). Restart
does not supply an exit code or complete the task without an invocation.

Regression coverage must include an observer delayed between reading the
plan and reading the attempt counter, across a lawful retry at the deadline.
That mixed snapshot must not be rejected as an early spawn merely because
the observer checked its clock before reading it. Conversely, the same
timing oracle must reject evidence of a pre-deadline invocation even when
the counter observation or interpreter entry is after the deadline. A
synthetic negative control must be identified as such and exercise the
regression's oracle, rather than only an independent trace classifier.

Invocation evidence must identify the resumed second attempt and its actual
exit, independently of the observer's earlier clock sample. Completed
records must be awaited with bounded patience: independently published plan,
counter, log, and spawn files are not an atomic snapshot. Any timestamp used
as proof must account for its precision and whether it samples before
process creation; a pre-creation sample is a lower bound, not an exact
creation time. Interpreter-entry time alone cannot exclude an early process.
The ordinary Unix regression must not depend on Linux process tracing.

With a three-attempt exit-75 fixture, coverage must retain restart before the
original deadline, exactly two real attempts at the second checkpoint, state
`triage`, visits increasing from 2 to 3, an advanced retry deadline, actual
exit 75, and no `triage@resolved` transition. No relaxed deadline, extra
timing allowance, skipped waiting assertion, or eventual counter alone
substitutes for this proof.

A window is one fresh workspace's run at this proof, and a window the
scenario's own steps miss is worth nothing. Time spent outside `rhei run` can
carry its first look, stop, or restart to the original deadline; such a window
has not restarted before that deadline and says nothing about `rhei run`, for
or against. It is discarded, and none of its checks count: the proof comes whole
from one fresh workspace that restarts strictly before its own original
deadline and meets every requirement above. Retries are bounded by the fixture
margin ([§REQ-cross-platform.8](../requirements/cross-platform.md#8-a-margin-outlasts-a-stalled-runner)): no new window opens once that margin is spent,
a window already open runs to its end, and running out of windows is a failure
that names each window's step times.

A discard excuses no evidence. A missed window that shows a pre-deadline
invocation or a wrong route fails the regression. A first look that finds
attempts beyond the first has lost the original deadline, so it is called missed
only once enough time has passed since launch for that deadline to have come.
Each discarded window leaves its test's name and its step times in the job log
even when the test passes, so a retry cannot bury a recurring slowdown.

These are observation requirements for the existing scheduling and routing
rules, not new runtime semantics.

### 3.6. Stall Release

A ticket that stalled under step 5 is out of the running for the rest of that
pass, and holds no non-concurrent state from its siblings meanwhile
([§FS-rhei-run.3.6.3](rhei-run.spec.md#363-a-ticket-out-of-the-running-holds-no-non-concurrent-state)). A pass that moved *something* — any ticket, any transition — does not
release those tickets; it records that the run has made progress since the
last release, and the pass loop goes on to the tickets that are still
claimable. A pass that ends with a ticket newly stalled and other claimable
tickets still untried also continues, since it has not yet asked everything
it could ask.

The release happens at the one moment the run would otherwise stop: a pass
that moved nothing and has no untried ticket left. If some earlier pass had
made progress, every stalled ticket is released and given another turn, and
the run continues; if that turn moves nothing either, the run ends and names
every ticket still stalled. So the allowance is not one extra pass per run —
it renews every time the run makes progress — and it is not a bound on how
often one ticket may be re-spawned. That bound is the attempt budget of step
5, which is per state visit and outlives the run.

**A supervisor held for an empty visit is the exception**
([§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits)). Its stall
charges no attempt budget, so nothing but this rule bounds how often one run
spawns it, and the rule has to keep the promise [§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release) makes: within one run, the
held visit is spawned again only after something advanced **after it was
held**. Three things that look like progress are not, for this ticket:

1. **The move that woke it.** A supervisor is woken by a descendant that just
   moved ([§FS-rhei-supervision.2](rhei-supervision.spec.md#2-checkpoints)), so that move always comes in a pass before
   the visit, and the visit has already judged the world it produced. "Some
   earlier pass" counts, for the held supervisor, only from the pass that held
   it.
2. **A poll's self-loop.** Rescheduling the next attempt applies no transition
   (step 8), so it is no advance for any ticket's release.
3. **A deadline sleep.** A run that sleeps until the earliest effective
   deadline ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)) and wakes to find a ticket ready has moved nothing by
   sleeping, so waking does not release the held supervisor; the attempt the
   deadline made due releases it only if that attempt advances something. Nor
   does the held supervisor end the run before the sleep: a stalled ticket
   beside a pending deadline is no reason to halt, so the run waits the
   deadline out and halts only once nothing else is left.

Nor is a slice of the worker pool's in-flight wait, except for the ledger line
it observes ([§FS-rhei-inflight-refill.5](rhei-inflight-refill.spec.md#5-what-a-slice-releases)).

So a run whose held supervisor's subtree cannot move spawns the empty visit
once and halts when nothing else is left, and a run with other work beside it
spawns the visit again at most once for each advance made after the hold — and
advances that land between two releases buy one re-spawn between them, not one
each. The worker pool ([§FS-rhei-run.5](rhei-run.spec.md#5-parallel-execution)) keeps the same rule as the sequential loop. Every
other stall — a missing output, a spent attempt budget, a refused admission
([§FS-rhei-run.3.4](rhei-run.spec.md#34-bound-admission)) — keeps the release of the two paragraphs above unchanged, except that neither a
deadline sleep nor an in-flight slice releases a spent bound or a refused log name ([§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep)),
and a refused log name that a fresh read finds free while the worker pool waits
on its workers is released then, without waiting for one of them to end
([§FS-rhei-run.3.6.2](rhei-run.spec.md#362-a-refused-log-name-during-a-worker-wait)).

#### 3.6.1. A Spent Bound During a Deadline Sleep

A ticket whose spawn site halted it because its visit's attempts are spent
(step 5) is held by a blocker no clock releases ([§FS-rhei-run.5.1.1](rhei-run.spec.md#511-a-blocker-no-clock-releases)), so the
deadline sleep of [§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states) does not let it back in. While the run sleeps, each slice keeps
that stall as it keeps a held ticket out: the ticket opens no pass — no
`Pass N:` header, no `Ready:` line naming it, no repeated halt line — and the
halt naming its spent attempts is printed once, by the pass that halted it.
Three things release it, and only these: a `rhei retry` that gives the visit
new attempts, including one run from another process while the run sleeps; an
advance of the ticket out of the visit that spent them; and the end of the
wait, when the deadline the run slept toward makes other work due and the
release of the paragraphs above applies as it always has. A ticket that
stalled with attempts still left on its visit is not halted on a spent bound:
it keeps getting its next attempt during the sleep, as before. A ticket whose
spawn was refused because its log name cannot be allocated
([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)) stays out of the sleep's passes the same way, and its
refusal is printed once, until a fresh read finds the name free, an advance,
or the end of the wait releases it. The worker pool
([§FS-rhei-run.5](rhei-run.spec.md#5-parallel-execution)) keeps the same rule as the sequential loop, and neither the
run's exit code nor its halt report (step 9) changes: a run that ends with the
ticket still spent names it as it does today. The worker pool's in-flight
wait has the same three releases ([§FS-rhei-inflight-refill.5](rhei-inflight-refill.spec.md#5-what-a-slice-releases)).

#### 3.6.2. A Refused Log Name During a Worker Wait

A ticket whose spawn was refused because its log name is taken by a file no
spawn record accounts for ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)) is stalled like any other, and the
refusal's help tells the operator to move that file away. The worker pool
([§FS-rhei-run.5](rhei-run.spec.md#5-parallel-execution)) acts on that move while it waits: as long as workers are in
flight and a slot is free, the pool does not block until a worker ends but
waits in the 1 s slices of [§FS-rhei-inflight-refill.1](rhei-inflight-refill.spec.md#1-the-slice), whose change probe watches the
log directory of every ticket held for a refused log name
([§FS-rhei-inflight-refill.2](rhei-inflight-refill.spec.md#2-the-change-probe)), and a fresh read that finds the name free releases
that ticket from its stall at once ([§FS-rhei-inflight-refill.5.2](rhei-inflight-refill.spec.md#52-a-spent-or-refused-ticket)). The pool then refills a free slot
with it through the admission checkpoint of [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop), as it refills one
after a worker exits, and the visit runs beside the workers still in flight
rather than after them.

The re-read is silent. A read that finds the name still taken keeps the ticket
out: it opens no pass — no `Pass N:` header, no `Ready:` line, no second
refusal — so the refusal and its help are printed once, by the pass that
refused the spawn, however long the wait lasts. A ticket released by a free
name is spawned by an ordinary pass, which prints as any pass does, and its
log takes the name that was freed. Should the name be taken again before the
spawn, the refusal is printed once more and the ticket stalls again, as any
refusal does.

Beside a refused log name, a slice releases only what
[§FS-rhei-inflight-refill.5](rhei-inflight-refill.spec.md#5-what-a-slice-releases) names; a missing output or a refused admission ([§FS-rhei-run.3.4](rhei-run.spec.md#34-bound-admission))
keeps the release of [§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release) unchanged, so it still waits for a worker
to end. The sequential loop has no worker in flight while it holds a stall, so
it has no wait to re-read during, and it keeps the releases it has. Neither the
run's exit code nor its halt report (step 9) changes: a run that ends with the
name still taken names the refused ticket as it does today.

#### 3.6.3. A Ticket Out of the Running Holds No Non-Concurrent State

A non-concurrent state takes one ticket at a time ([§FS-rhei-run.5.2](rhei-run.spec.md#52-concurrent-vs-serial-states)), and the run
gives that place only to a ticket it will spawn. A ticket out of the running for
the rest of the pass — one that stalled under step 5, whatever stalled it (a
failed exit, an exit that wrote no result or that no transition matches, a
refused spawn), and one whose prompt could not be composed — is passed over
before the place is given, at the first fill of a pass and at every refill of a
freed slot alike. The state goes to the next ticket in it that is still
claimable, which starts beside the workers still in flight rather than after the
last of them ends. A ticket found out of the running only as it is spawned — a
strict run's refusal ([§FS-rhei-seal.8.4](rhei-seal.spec.md#84-the-refusal)), a prompt that cannot be composed — has
taken the place at that admission and holds it no further: the next admission
passes it over. The stalled ticket keeps its release ([§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release)) and its
attempt budget; released, it waits its turn for the state like any other.

### 3.7. A Worker's Edit That Breaks the Plan

A worker may append to its own task body and add child tasks under its own
task ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)), so a worker can leave text that the plan
no longer loads with — a `#### Notes` heading is a malformed node declaration
([§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification)). The run invites that edit, so it survives a bad one: it
puts the worker's task text back as it was when the attempt started, keeps what
the worker wrote in a file beside the attempt's log, charges the attempt, and
goes on with every other ticket. What a plan file may contain does not change,
and no partial graph is ever scheduled from
([§FS-rhei-validate.4.4](rhei-validate.spec.md#44-workspace-task-file-metadata-diagnostics), [§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)): the run repairs the one
region it can attribute and reloads, or it stops. When a supervising visit's
plan still loads, the run also checks what the visit changed in its subtree and
puts back what a supervisor may not change ([§FS-rhei-supervisor-rewrite](rhei-supervisor-rewrite.spec.md#fs-rhei-supervisor-rewrite-rewriting-a-step-nothing-has-acted-on)).

#### 3.7.1. The Region

A task's **region** is its text in the file that declares it: from its own node
heading up to, but not including, the next node heading at the same or a
shallower depth, or the end of the file. It holds the task's body and every
child task under it, which is the text the run guards for that worker; for a
supervisor, the descendants in it are editable only within
[§FS-rhei-supervisor-rewrite.1](rhei-supervisor-rewrite.spec.md#1-what-a-supervising-visit-may-rewrite).
In a directory workspace the region of a top-level task usually ends at the end
of its task file; in a single-file plan it ends at the next sibling's heading.

When the run spawns a worker it keeps, with the in-flight slot, a **snapshot**
of that task's region: the region's text, and the heading line that followed it
(none when the region ends the file). The snapshot is held in memory for the
life of the slot and written nowhere. The invocations of one fanned-out state
share their task's region and one snapshot, and the region is in flight while
any of them runs.

A region is **in flight** only while a worker process for its task is alive. A
task at a gate, parked on a provider limit ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)), or between two attempts of a
poll ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)) holds no process, so its region is not in flight.

#### 3.7.2. Which Case a Failed Reload Is

Every reload the run makes — the one after a worker exits and before its exit is
routed (step 4), and every scheduling checkpoint ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)) — goes through one rule.
When the plan fails to load, the location the loader's error carries, a file and
a line, decides the case:

1. **The region of the task whose worker just exited**, with no other
   invocation of that task still running: the run restores it ([§FS-rhei-run.3.7.3](rhei-run.spec.md#373-the-restore)) and
   charges the attempt ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)).
2. **The region of a task whose worker is still running**: the run waits for it
   ([§FS-rhei-run.3.7.5](rhei-run.spec.md#375-the-wait)).
3. **Anywhere else**, or an error that carries no location: the run stops,
   attributed ([§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed)).

The run cannot tell who wrote a line. An operator's hand edit inside a running
task's region is reverted like the worker's own, and kept in the same file; an
operator's edit anywhere else stops the run as it did before this rule.

#### 3.7.3. The Restore

The restore takes the plan's stable writer lock, the lock `rhei transition` and
every engine write hold ([§AR-agent-orchestrator-workflow.3.3.1](../architecture/agent-orchestrator-workflow.spec.md#331-stable-writer-exclusion)). Under it the
run reads the file again and finds the two boundaries: the task's own heading
line, and the heading line that followed the region at spawn. Each must be
found **exactly once**, the second after the first; the end of the file stands
for a snapshot that had no following heading. The task's heading is found as the
region was ([§FS-rhei-run.3.7.1](rhei-run.spec.md#371-the-region)): only a node heading counts, so a copy of its
line in a fenced block or a frontmatter value does not ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)). The
text above the region is as the run left it, so that reading holds there. The
following heading is matched by its text alone, with no fence carried out of the
region: the worker's broken text is what the restore puts right, and a fence it
left open must not hide the boundary. Read that way, a copy of the line in a
frontmatter value or a later task's fence is indistinguishable from the heading,
so the line is counted over the **whole file**: it must be there exactly once,
and that once below the task's heading. A second copy anywhere, above the
region or below it, refuses the restore. The run then writes the text it
is about to replace to the reverted-text file ([§FS-rhei-run.3.7.7](rhei-run.spec.md#377-what-the-operator-reads)), and replaces only the
text from the task's heading up to the following heading with the snapshot.
Every other byte of the file is kept, so a sibling's transition written to the
same file during the visit, or a supervisor's note under its own task, survives
the restore.

In the shared-file preservation scenario, a sibling that completes during the
culprit's visit keeps both its completed state and its finalized result link.
It runs exactly once. A later task in another file keeps its dependency on that
sibling and can complete after it. The culprit's malformed body is restored,
its bad attempt is charged without a transition ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)), and its successful
retry leaves the reverted text available ([§FS-rhei-run.3.7.7](rhei-run.spec.md#377-what-the-operator-reads)). This scenario uses a complete
current file image for the worker's edit: publishing the edit must not discard
the sibling's intervening finalization. It exercises scoped preservation; it
does not extend recovery to arbitrary external truncate-mode rewrites.

The restore **refuses** rather than guesses. When either boundary is missing or
found more than once — the worker rewrote its own heading, or a concurrent
writer moved the text around it — nothing is written and the run stops,
attributed ([§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed)), saying the restore was refused and which boundary it could
not find.

After the restore the run reloads. A plan that still fails to load was broken by
more than this worker, and the run stops, attributed, at the new location.

##### 3.7.3.1. Shared-file Scenario Harness

The shared-file preservation fixture must reach its malformed edit despite a
temporary access, sharing or lock refusal while polling for the sibling's
transition. It retries only those read refusals within the polling loop's
15-second monotonic deadline. A permanent refusal must terminate at that bound
and identify the task-file path and the last refusal. Unrelated I/O errors,
malformed content and programming errors propagate rather than being retried.
This is a requirement on this test harness, not an engine-wide read retry policy.

A deterministic regression injects one recognizable polling refusal into the
actual concurrent fixture, observes a subsequent successful poll, and still
requires the complete preservation, restoration, charging and retained-text
scenario above ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge),
[§FS-rhei-run.3.7.7](rhei-run.spec.md#377-what-the-operator-reads)). The authoritative
edit read remains under the stable writer sidecar, held through complete-image
staged publication; polling recovery must not replace that exclusion.

Failure diagnostics from this scenario include the culprit program's first
attempt log, `runtime/logs/task-ws.1-cover.log`, alongside the existing task,
transition, spawn and reverted-text evidence. A separate failing program must
remain failed while its traceback and recognizable fault text appear in the
returned diagnostics. This distinguishes failure before publication from a
failed restore without presuming the cause of an intermittent platform failure.

#### 3.7.4. The Charge

The broken visit is a **failed attempt**, not a failed task. **No transition
fires**, whatever the exit code: a zero exit, a non-zero exit, and an exact
`exit_code:` route are all left unrouted, because the plan they would have moved
is not the plan the worker was given. The attempt is charged against the
state's `attempts:` budget ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)) — on a poll state, against
`poll.max_attempts`, the bound that applies there, without firing the
exhaustion edge — and the attempt's spawn record
([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) keeps the location, the loader's message, and the
reverted-text path, so a retry composed in a later run is told the same thing.

From there the ticket takes the path of step 5's other unrouted visits: it stays
in its state, is not spawned again in the pass, and the run continues with the
other claimable tickets, sequentially as in the worker pool and with or without
`--continue-on-error`, which governs routed non-zero exits and has nothing to
say here. A later pass spawns the next attempt with the informed retry line of
[§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits). A worker that breaks the plan on every attempt spends its
own budget and stalls in its state, named in the halt like any other ticket
that ran out of attempts, and the run's exit code is the one step 9 gives a run
that ends with tickets unfinished. A retry never gets a fresh budget
([§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels)). On a poll state, once those attempts have spent `poll.max_attempts`, the
stalled ticket adds no deadline to the sleep of [§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states) or to `--until-idle`'s
published earliest next attempt, whatever `pollNextAttemptAt` its last charge
left behind: no run waits for an attempt that will never spawn.

A worker whose own attempt ended by its **timeout** or by the run's
**interruption** ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)) has its region restored first, by the same rule, and its
ending then keeps the routing it already has: the timeout routes through the
state's timeout transition, and the interruption charges nothing.

The attempt's journal record is `end@<state>` with `outcome=failed` — or the
timeout's and the interruption's own outcome — and one more key,
`reverted=<file>:<line>` ([§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format)).

#### 3.7.5. The Wait

When the location falls in the region of a task whose worker is still running —
at a `--parallel` sibling's post-exit reload, or at a checkpoint — restoring
under a live writer would race it, so the run **waits**. It starts no new work,
makes no stopping decision, and holds the completion it was processing, its
exit not yet routed, until the culprit exits. No in-flight worker is killed for
the wait.

The wait is bounded by the culprit's own process and nothing else, and it ends
when the culprit exits **for any reason**: its own exit, its state's timeout,
which keeps running during the wait, or the operator's Ctrl-C, which keeps its
ordinary meaning ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)). The culprit's exit is processed during the wait, never
behind it, so its own post-exit reload restores its region ([§FS-rhei-run.3.7.3](rhei-run.spec.md#373-the-restore)) and charges
it ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)). Then the run reloads and processes the held completions in the
order the workers exited, against the restored plan. A culprit that has gone to
a gate or parked holds no process and so is never waited on: a break in its
region is the third case of [§FS-rhei-run.3.7.2](rhei-run.spec.md#372-which-case-a-failed-reload-is). A slice of the
worker pool's in-flight wait does not wait ([§FS-rhei-inflight-refill.4](rhei-inflight-refill.spec.md#4-a-failed-slice-reload)).

#### 3.7.6. Stopping, Attributed

A break the run cannot attribute to a worker that has exited — anywhere outside
every in-flight region, or a restore refused or followed by a reload that still
fails — stops the run as an invalid reload always has: it rewrites nothing
further, and it exits non-zero. Workers still in flight are interrupted as on
Ctrl-C and are not charged ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)); the worker whose exit found the break is
recorded the same way, interrupted and uncharged, with its exit unrouted, so a
fixed plan resumes it as an interruption rather than a completion that never
moved.

The diagnostic names the task under whose heading the line falls — the last task
heading above it — if there is one, the `file:line`, and the loader's message,
and its `help:` is about the text that broke, so it follows the same line. Text
under a task's heading is that task's body, text a worker could have written
there: a break in it names the task, and its `help:` is about what a task body
may hold rather than about task metadata: progress as plain paragraphs or lists,
because a heading there declares a child task. A task's own heading line is not
text under it, though its region holds it ([§FS-rhei-run.3.7.1](rhei-run.spec.md#371-the-region)). A break under no
task's heading — a line of the header above the first task, such as a retired
`**States:**`, a `## Tasks` section in a workspace index, or a task file's own
heading on its first line, malformed or repeating another file's id
— names no task, and its `help:` is the loader's plan-authoring help, about the
plan's markup and task metadata. That is the help `rhei validate` gives a parse
error, though its workspace check says more where it applies: for one id in two
task files it says to renumber one. Where the line falls decides it, not whether
a worker has run: the head, the `file:line`, the loader's message and the
non-zero exit are the same either way. A `rhei run` started on a plan that a
crash left broken between a worker's exit and its restore refuses at startup as
before, with the same attribution. A break below the heading of the task whose
restore it missed keeps the task-body `help:`; one on that heading line itself,
the rewritten heading of [§FS-rhei-run.3.7.3](rhei-run.spec.md#373-the-restore), is not that task's body, so where no task
heading is above it, as on a task file's first line, it gets the loader's help,
and anywhere else it falls under the task heading above it and gets the
task-body `help:`.

#### 3.7.7. What the Operator Reads

A restore prints one warning, with the task id as the run prints it elsewhere
(`Task ws.1`), the file relative to the workspace root as the journal spells
paths, and the 1-based line the loader reported:

```text
warning: Task ws.1's edit to its own task body broke the plan at tasks/01-cover.md:6
         (Malformed node heading: expected '### <Kind> <id>: <title>').
         Reverted Task ws.1 to its text before this attempt; attempt 1 of 2 spent.
         The reverted text is runtime/logs/task-ws.1-cover.reverted.md
  help: write progress as plain paragraphs or lists; a heading inside a task body declares a child task
```

The **reverted-text file** sits beside the attempt's own log and takes its name:
the log name of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming), `-attempt{n}` suffix included, with
`.log` replaced by `.reverted.md` — `runtime/logs/task-ws.1-cover.reverted.md`
for a first attempt, `runtime/logs/task-ws.1-cover-attempt2.reverted.md` for the
second. It holds the region as the worker left it, which is the text the restore
replaced, so legitimate child tasks the worker appended in the same attempt are
kept there, and the retry is told to add them again. The warning, the retry
line and the spawn record name this one path; the journal's `reverted=` key
names the location, and its log column the attempt's log beside the file.

### 3.8. Strict Inputs

`rhei run --strict-inputs` checks what it executes against each rhei's seal
([§FS-rhei-seal](rhei-seal.spec.md#fs-rhei-seal-rhei-seal-and-the-run-input-seal)) and refuses to start anything whose sealed inputs changed. It catches
accidental drift — a script edited mid-run, a machine edited between two runs —
under a trusted orchestrator. Without the flag no seal is written or checked,
and a rhei sealed earlier is neither checked nor re-sealed.
[§DA-run-input-seal](../decisions/architectural/run-input-seal.md#da-run-input-seal-a-strict-run-checks-what-it-executes-against-a-seal-the-run-takes)

- **Who seals.** The run, at start, for every in-scope rhei without a seal;
  later runs compare with the latest generation ([§FS-rhei-seal.8.1](rhei-seal.spec.md#81-who-seals)).
- **Check points.** Every agent spawn, program, and transition that runs a
  callback, before bound admission ([§FS-rhei-seal.8.2](rhei-seal.spec.md#82-check-points)). Settings are read
  once, at start ([§FS-rhei-seal.8.3](rhei-seal.spec.md#83-settings-are-read-once)).
- **The refusal.** The ticket stays where it is, nothing is charged, nothing
  more starts in that rhei, and the run exits `1` naming each changed file and
  `rhei seal` ([§FS-rhei-seal.8.4](rhei-seal.spec.md#84-the-refusal)).
- **An exit found after drift** routes normally when its transition runs no
  callback, and is left unrouted as [§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed) records it when its
  callback is refused ([§FS-rhei-seal.8.5](rhei-seal.spec.md#85-an-exit-found-after-drift)).
- **Admission.** A drifted member is not re-adopted; a new member is sealed on
  arrival and runs ([§FS-rhei-seal.8.6](rhei-seal.spec.md#86-admission)).

### 3.9. An Unrecognized Exit Says Why

When an agent exits non-zero and the exit is not recognized as a provider
ending ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking), [§FS-rhei-provider-unavailability](rhei-provider-unavailability.spec.md#fs-rhei-provider-unavailability-recognizing-a-provider-outage-from-an-agents-own-stream)), the `error: agent exited
with code N for task <id>` line and, where the run aborts, its `agent exited
with code N for Task <id>` message quote the last error text the agent's own
stream carried, after the task id and a `: `:

```text
  error: agent exited with code 1 for task agora.open-codex-2: stream disconnected before completion: error sending request for url (https://api.openai.com/v1/responses)
  × agent 'cdx' exited with code 1 for Task agora.open-codex-2: stream disconnected before completion: error sending request for url (https://api.openai.com/v1/responses)
    Use --continue-on-error to skip failures.
```

Codex's capacity sentence is not such an exit when a provider resolves: it is
recognized and waits ([§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)).

- **What is quoted.** The family's own error event, whatever it says: for
  `codex` the last top-level `error` message or `turn.failed` `error.message`;
  for `claude-code` the text of the last `is_api_error_message` event; for `pi`
  its `finalError`. The text is folded onto one line and capped, so a large
  error cannot flood the terminal.
- **Both paths, both modes.** The single worker and the `--parallel` pool say
  the same, with `--continue-on-error` and without.
- **No text, no change.** A stream that carried no error event leaves each line
  exactly as it reads without this point.
- **Display only.** The quote selects no route, wait, charge or exit code, and
  nothing matches its words: Rhei keeps no error grammar of its own
  ([§FS-rhei-provider-unavailability](rhei-provider-unavailability.spec.md#fs-rhei-provider-unavailability-recognizing-a-provider-outage-from-an-agents-own-stream)).

## 4. Dry Run

With `--dry-run`, `rhei run` performs the same scan and selection logic but
prints the work and transitions it predicts instead of executing subprocesses
or callbacks. A pending agent invocation is reported first:

```text
Would spawn: agent '<agent>' for Task <ID> [<state>] [target=<target>]
```

When the current graph also selects an applicable post-work edge, the dry run
additionally reports its transition:

```text
would transition: Task <ID>  <from> -> <to>
```

The spawn line means the pending work must run before that edge can fire; the
edge projection never makes the work reusable or skippable. Both lines carry
the same target label for a fan-out invocation, and a supervising self-loop is
labelled `(release)`. When the graph presently selects no edge, the invocation
still produces its spawn line and no transition is invented.

An invocation whose work is reusable for the current visit produces no spawn
line. It remains on the callback-only path, which reports its selected
transition or the existing `withheld:` outcome when an empty supervising visit
cannot release its descendants.

Before projecting pending agent or program work, a dry run uses the same
read-only spawn planning as the real run, with the same task and runtime roots,
state machine, invocation identity, entry number and attempt. This applies to
both sequential and pooled dispatch. Reusable work and callback-only states
do not plan a new spawn.

If planning refuses an invocation, the dry run reports the concrete cause and
any recovery guidance the real run offers, instead of that invocation's
successful spawn line or projected post-work transition. For example, a file
at the planned log path with no accounting spawn record is reported with that
path and the move-away/reset guidance of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming).
An unreadable entry-numbering ledger is likewise a planning refusal, not a
successful prediction. These are the existing planner's refusals; dry run
neither allocates another log name nor changes which spawns the real run
accepts. It continues reporting the other selected work and exits non-zero
when a pending invocation is refused, as the real run would on the same state.

No file lock is acquired, no markdown is rewritten, and no runtime artifacts are created.

Plain and JSON dry runs use their selected run frontend and carry initial
validation warnings through it with the ordering and frequency in [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop). JSON
stdout remains pure JSONL. The warnings do not change the predicted exit status,
and neither dry-run form creates a run descriptor, journal, event log, report,
or any other runtime file.

A dry run **reports** the manual-only condition of [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) instead of aborting on
the first task that hits it:

```text
manual-only: Task <ID>  <from> -> <to> (claim with `rhei next`, finish with `rhei complete`)
```

The scan continues, so one invocation lists every manual-only task alongside
every transition that would run; the command still exits non-zero when any
were reported. Aborting on the first one defeats the purpose of the flag —
under the built-in machine, whose initial state is manual-only, it made
`--dry-run` fail before printing anything at all.

**A dry run predicts the real run, including its exit status.** When the scan
finds nothing schedulable, it reports why each remaining in-scope ticket is not
moving — the same classification the halt path uses ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)) —
and then ends the way `rhei run` would on the same state:

```text
Nothing to schedule. Why each remaining ticket is not moving:
  Task auth.1 (pending): claimed by alice — `rhei release auth.1` to hand it back, …
  Task auth.2 (pending): waiting on Task auth.1 (pending) — finish the prior first
  Task auth.4 (review): waiting on Task auth.3 (cancelled), a cancelled prior that can never satisfy it — re-point `**Prior:**` (and any `**Consumes:**` naming it) at a completed step, or cancel Task auth.4
```

"Finish the prior first" is said only of a prior that can still finish. A
prior in a cancellation state ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)) never will, so its line says
so and names the remedies that exist instead, exactly as the run report's
Attention row does ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)); a ticket blocked by both names
the cancelled prior.

A ticket the scheduler skips is invisible to the transition scan: it produces
no `would transition:` line and no `manual-only:` line. Without this report a
dry run over a project whose ready tickets were all claimed printed nothing at
all and exited zero, while `rhei run` on the identical state halted non-zero —
so the one command whose job is to answer "what happens if I run this?"
answered it wrongly, and a wedged queue behind a crashed worker's stale claim
read as "nothing to do". The dry run exits non-zero whenever the remaining
tickets need a human; gating states awaiting a decision are a deliberate pause
and do not by themselves fail it.

With `--until-idle`, a dry run predicts the idle outcome the same way: **when
its own scan finds nothing schedulable**, it reports the category, the exit
code, the stop reason and the instant a real selected run would report, through
the no-work classification block above and, under `--json`, through
`run_finished` ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)) — no new console line, no dry-run-only
line, and no new record kind. When the scan finds schedulable work it lists
that work and predicts **nothing** about the eventual stop, because the
deadlines that work would create do not exist yet. A dry run still creates no
descriptor, report, journal or event log, and a dry run without the option
keeps its existing contract.

The prediction is not only of the scan's outcome. An error raised at admission —
before any pass runs, by the validation `rhei run` performs on the plan it is
about to execute — aborts a dry run exactly as it aborts the real run: the same
message, and the same non-zero exit. A dry run never reaches the point of
printing `Would spawn:` for an invocation the real run would refuse before
spawning it. A state that resolves to no finite `agent_timeout` is one such
error ([§FS-rhei-agents.3.2.2](rhei-agents.spec.md#322-timeout-requirement)); the rule is the general one and this is an
instance of it. It differs from the manual-only condition above only in where
the condition is decided: that one is found by the scan, task by task, which is
why it is reported for every task instead of aborting on the first.

## 5. Parallel Execution

With `--parallel N`, up to `N` tasks run concurrently, each with every
invocation its state resolves to; `N` counts tasks, not subprocesses
([§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts)). The orchestrator:

- Assigns each spawn a slot index.
- Writes one line to `runtime/transitions.log` per `SlotAssigned` and one per
  `SlotReleased`; see [Run TUI Specification — Run Event Journal](rhei-run-tui.spec.md#17-journal-format).
- Serializes every state write through its own file lock, so two agents completing at once cannot corrupt the plan.
- Refills freed slots immediately: after any subprocess exits and its result is
  processed, the orchestrator performs the admission checkpoint in [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop),
  recomputes the ready set, and starts newly ready work while the rest of the
  pool keeps running. Admitted work consumes the same ordinary slots; it never
  expands the pool. Each task
  selected during that refill is resolved from its reloaded task metadata with
  the normal execution precedence, including the full task `**Target:**`
  override defined by [§FS-rhei-plan-language.3.11](rhei-plan-language.spec.md#311-task-execution-overrides).
- Refills a free slot while other workers still run, without waiting for an
  exit, once work becomes ready by other means ([§FS-rhei-inflight-refill](rhei-inflight-refill.spec.md#fs-rhei-inflight-refill-refilling-a-free-slot-while-workers-run)), a refused
  log name found free included ([§FS-rhei-run.3.6.2](rhei-run.spec.md#362-a-refused-log-name-during-a-worker-wait)).

Tasks whose transitions would race on the same task node are never scheduled in
parallel: scheduling is driven by the ready set, which excludes tasks already in
flight. A dependent task only becomes schedulable after its `**Prior:**` task has
actually reached a successful terminal state; if sibling work finishes first,
the freed slot is filled only with work whose dependencies are already satisfied.

A supervising task's subtree additionally drains at each checkpoint: once a
checkpoint is delivered, no new descendant of that supervisor starts until the
supervisor has run and released the subtree again ([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)).

### 5.1. Polling States

States that declare a [`poll:`](rhei-states.spec.md#2-polling-states) block are time-triggered: each attempt spawns one subprocess, the engine evaluates transitions, and a self-loop transition means "retry after `poll.interval`". Between attempts, the orchestrator:

- Persists `metadata.tasks.<id>.pollNextAttemptAt.<state-name> = now() + interval` and `metadata.tasks.<id>.stateVisits.<state-name>` (the attempt counter).
- Releases the `--parallel` slot so other ready tasks may run.
- Does not hold a timer thread; the next pass re-scans and picks the task up again only once `pollNextAttemptAt` is in the past.

If, at the end of a pass, every remaining non-terminal task is either in a gating state, blocked behind a gating dependency, or blocked by a pending `pollNextAttemptAt`, `rhei run` sleeps until the earliest `pollNextAttemptAt` among the poll tasks that deadline alone holds ([§FS-rhei-run.5.1.1](rhei-run.spec.md#511-a-blocker-no-clock-releases)), in every mode the run executes in (bounded below by 1 s to avoid busy-looping) and then begins a new pass. If no poll deadline is pending and only gating remains, the run exits as it does today. A poll whose reverted attempts have spent `poll.max_attempts` is not blocked by its `pollNextAttemptAt`, because no attempt follows it ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)). A deadline falling due while workers run starts
within a slice of it, not at the next exit ([§FS-rhei-inflight-refill.3](rhei-inflight-refill.spec.md#3-the-refill)).

Provider-limit waits join this same deadline scan. For one task, eligibility is
the later of its applicable poll deadline and provider-limit deadline. A task's
provider-limit deadline is the **earliest** among its invocations still to be
spawned — the invocations the held-ticket rule below judges — because the first
of them to come free makes the ticket ready, and its pass spawns that arm alone.
A fan-out ticket whose arms wait on different identities is therefore due when
its first held arm frees, not its last. An invocation still to be spawned on an
identity with no wait recorded is free already, so a task with one has no
provider-limit deadline at all, and only its poll deadline, if any, holds it
back. An invocation the pre-spawn completion check already finds satisfied is
not still to be spawned, so it adds no deadline, even while its identity stays
held. The run
sleeps until the earliest such effective eligibility deadline among all
waiting tasks, bounded below by 1 s, and **in the continuous mode** does not
emit `run_finished` merely because all remaining work is provider-limited —
under `--until-idle` that is precisely when it does ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 9). Poll attempt
counters, self-loop selection, and exhaustion are unchanged.

The same pending-invocation rule decides whether a provider wait holds the
ticket for classification, not just for its next-attempt time. With a future
poll deadline and a free invocation still to be spawned, a fan-out ticket waits
on its poll even if it carries a provider record for another arm. Under
`--until-idle`, it contributes one poll wait, its stop blocker is `poll`, and
its next attempt remains the poll deadline. Removing that irrelevant provider
record changes none of those answers. Neither its halt explanation nor its
durable report row attributes the wait to the held arm's provider
([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout),
[§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)). This does not require
a new explanation for a poll without `waiting_on`; its existing generic
explanation may remain. Independently proven blockers retain their precedence
([§FS-rhei-run.5.1.1](rhei-run.spec.md#511-a-blocker-no-clock-releases)).

**A held ticket opens no pass.** A ticket is held while it has at least one
invocation still to be spawned and every such invocation waits on an active
provider deadline of its execution identity. The continuous run leaves a held
ticket out of its ready set ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 2), so while every
ticket the scan would otherwise return is held, the continuous run is in this
sleep, not in a pass. It prints the one
`No ready tasks; sleeping <N>s until the next scheduled attempt.` line and
then nothing more — no `Pass N:` header, no `Ready:` line, no `pass_started`
record, no spawn — until the deadline passes, the operator interrupts
([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)), or other work becomes ready. The sleep is cut into short slices
so an interrupt ends it promptly; a slice that ends with every ticket still
held goes on sleeping and does not begin a pass. This holds for a session
limit and for an outage's wait alike ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)), in the sequential loop
and in the `--parallel` worker pool, and for a run that starts onto a wait an
earlier run persisted: that run sleeps the same way and prints no halt report,
because a held ticket is waiting, not stuck. What the run prints therefore
grows with the work it does, not with the length of the wait. A ticket the
run has already halted on its spent attempts opens no pass during the sleep
either ([§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep)). A ticket with
one invocation on a free identity is ready, and its pass spawns that arm
alone. A ticket with no invocation left to spawn is not held, even while the
identity of an arm it already satisfied still waits: it is ready, and its pass
advances it without a spawn.

**An owed supervisor visit has the same wait.** A supervisor whose phase is
`held`, with no descendant in flight, is otherwise ready even while its
descendants remain open ([§FS-rhei-supervision.3.2](rhei-supervision.spec.md#32-readiness)).
Its applicable provider deadline therefore contributes to this sleep and to
the effective next attempt reported under `--until-idle`, whether the current
run observed the refusal or loaded the persisted wait at startup. An open
subtree alone must not discard that deadline and turn the wait into a halt.
While held by the provider, the supervisor keeps its state and subtree hold;
no child executes, and the quiet-wait rules above apply in both scheduling
loops. This does not admit an ordinary parent with open descendants, a
released supervisor, or a supervisor with a descendant in flight. Claims,
held ancestors, unsatisfied priors, gates, scope and spent bounds retain their
existing exclusions: expiry must itself make the visit schedulable.

**The sleep is the continuous mode's.** With `--until-idle`, each site that
would sleep here returns idle instead, and the deadline scan becomes the
reported **earliest effective next attempt** rather than a sleep duration.
Composition is unchanged and must not diverge from it — the *later* of a task's
applicable poll and provider-limit deadlines, the latter the earliest among its
invocations still to be spawned, then the *earliest* such instant across
waiting tasks, published as an RFC 3339 UTC instant. One filter is added
for the reported value, and it is the whole difference between a schedule hint
and a published contract: a task contributes only when its deadline **alone**
makes it eligible for *this* invocation, under the `--rhei` scope it was given
and with no change to the command line. A future poll behind a gated
`**Prior:**` contributes nothing though it is still idle-compatible, and a
deadline on work outside the candidate scope contributes nothing either,
because expiry cannot make that prior a candidate and the scoped caller would
be woken for work this command cannot run. When no task contributes, the value
is **present and null** — never omitted and never a synthesized far-future
placeholder: null says this plan has no timed retry, absent says this build did
not tell you, and only the first is a fact about the plan. The text and report
surfaces say instead that no timed retry is available, and the stop reason
names the wait.

**Every look at one reading of the plan judges a deadline at the instant that
reading was taken.** The ready scan, the deadline the run sleeps for, the
judgement that the run halts or is idle, and the earliest effective next
attempt it reports all follow from one reading of the plan, and each of them
compares a deadline, provider-limit deadlines included, with the instant that
reading was taken, never with a clock read of its own. A poll the scan held
back because its `pollNextAttemptAt` was still in the future is therefore
pending to every judgement that follows from the same reading, however long
the scan took: the run sleeps for it, or under `--until-idle` returns idle and
reports it, and never drops it as already past, which would leave the ticket
neither ready nor waiting and halt the run with an attempt still owed. A
deadline that falls due while the pass runs is the next scan's to take up.
This adds no wait and moves no deadline. How long the run sleeps is not such a
judgement: it is measured from the clock when the sleep begins, under the 1 s
floor above.

**The run publishes what it waits on.** The same reading that decides whether
the run sleeps also decides the activity the run publishes in its descriptor
([§FS-rhei-run-headless.2.1](rhei-run-headless.spec.md#21-run-activity)): a run about to sleep because every open ticket is
held by a gate or a future `pollNextAttemptAt` publishes `phase: waiting` with
one wait row per gate and poll that holds a ticket directly, each poll row's
next attempt read from the persisted `pollNextAttemptAt`, before the sleep
begins; work that becomes ready or starts publishes `phase: active` before it
is dispatched. This is a report on the reading, not a second scheduler: no
deadline, attempt, slot or exit status moves, and the precedence of
[§FS-rhei-run.5.1.1](rhei-run.spec.md#511-a-blocker-no-clock-releases) decides which tickets are held by a gate or a poll at all.

While `stateVisits.<state-name>` is below `poll.max_attempts`, a matching, applicable self-loop is selected ahead of any non-self-loop rule that matches the same exit at the same specificity, whatever order the two are declared in, so the retry and the exhaustion edge are told apart by the attempt budget and never by line order ([§FS-rhei-programs.8.2](rhei-programs.spec.md#82-transition-level)). Specificity still comes first: an exact `exit_code` edge beats a `"nonzero"` self-loop ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)). Once `stateVisits.<state-name>` reaches `poll.max_attempts`, the engine refuses to select a self-loop transition and picks a non-self-loop instead: the exit's own applicable exact `exit_code:` edge if it has one, whatever order the rules are declared in, and otherwise the first applicable non-self-loop that matches, where a rule that declares no `exit_code:` matches any exit ([§FS-rhei-programs.3.2.1](rhei-programs.spec.md#321-the-last-attempts-own-edge)). If no non-self-loop transition matches, the run halts that task with a "polling exhausted with no matching non-self-loop transition" error — `--continue-on-error` applies as with any other task failure. A non-self-loop exit at any attempt clears both `pollNextAttemptAt.<state-name>` and `stateVisits.<state-name>`.

**What the spent budget's entry says.** When the spent budget selects that edge and the last attempt exited non-zero, the budget ended the state and the exit chose nothing, so the result entry the engine owes ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)) names the budget in the form of [§FS-rhei-errors.1.5](rhei-errors.spec.md#15-the-subject-a-check-measured) and then the last exit, which may still be a crash:

```text
`rhei run`: poll budget for state 'awaiting-checks' is exhausted (3/3 attempts); the last attempt exited 75.
```

This holds for a program and an agent, whatever the last non-zero exit was and whatever `exit_code:` the selected edge declares. The budget ended nothing in the other outcomes, so they keep their own account and name no budget: a `"nonzero"` catch-all that matches while attempts remain, and a timeout on the last attempt, which takes the timeout route. A zero last attempt and an exact route taken while attempts remain write no entry ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)). Attempts spent by reverted edits fire no edge, so they write no entry either ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)).

A poll that declares `waiting_on` ([§FS-rhei-states.2.5](rhei-states.spec.md#25-waiting-on-a-person)) is scheduled by every
rule above, unchanged: same attempts, same slot release, same sleep to the
earliest `pollNextAttemptAt`, same exhaustion edge, and the same contribution
to whether the run ends non-zero ([§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)) — a poll inside its backoff window
already counted as deliberate waiting there. What the field adds is how the run
*reports* the ticket: it is named as waiting on that person rather than left to
read as work in flight ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout), [§FS-rhei-run-report.4](rhei-run-report.spec.md#4-transition-ledger)). Under
`--rhei`, the no-advancement line names it the same way — and under the same
condition, that the poll be the whole reason the ticket is not moving. The
claim answers first there as it does in the classification: a ticket with a
live `**Assignee:**` is named on the halt line above, with `rhei release` as
its remedy, and contributes nothing to this line rather than a second reason
contradicting the first. An unsatisfied `**Prior:**` is named as the prior it
is ([§FS-rhei-panta.6.1](rhei-panta.spec.md#61-readiness-and-rhei-next)).

`snapshot.inherit` is rejected on polling states in v1. Snapshot emit,
including auto-emit, is suppressed for self-loop attempts and runs only on a
terminal non-self-loop exit when the state is otherwise snapshot-capable.

#### 5.1.1. A Blocker No Clock Releases

The rule above that a task contributes a deadline only when that deadline
alone would make it eligible holds for the sleep of the continuous mode as
much as for the reported next attempt, and it covers every reason the ready
scan ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 2) holds a ticket back, not only a claim, an open
subtree, a held supervisor or an unsatisfied `**Prior:**`. A ticket whose
state's required `inputs:` are not on disk is held back for a reason no clock
releases: only the operator writing the file, or marking the input
`optional: true`, does. Such a ticket contributes no deadline, whatever poll
deadline or provider-limit record ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)) it carries, live or
expired.

So a plan whose only remaining work is such a ticket halts at once, in the
continuous mode and under `--until-idle` alike, with the `Nothing to schedule`
report that names the missing file and its remedy
([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)) — the same report, exit status and wording it
gives when the ticket carries no record at all. It prints no
`No ready tasks; sleeping` line, opens no pass, and spawns nothing. Under
`--until-idle` the run is not idle, because a missing input is the operator's
to repair, and the stop's `next_attempt_at` is present and null
([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)).

The spawn site has the last word on whether the run starts a ticket the ready
scan takes, so a ticket it refuses is held the same way. A visit that has spent
its attempt budget ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)), or a poll visit its kills have spent, is
released by `rhei retry` ([§FS-rhei-retry](rhei-retry.spec.md#fs-rhei-retry-rhei-retry)) and by no clock. A poll whose reverted
attempts have spent `poll.max_attempts` ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)) is released by no clock
either, and not by `rhei retry`, which refuses a poll its kills did not halt
([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)). A ticket a strict run refused ([§FS-rhei-seal.8.4](rhei-seal.spec.md#84-the-refusal)) is
released by no clock. None of them contributes a deadline, from its own
record or from another ticket's: a provider record is a deadline for every
ticket on its execution identity ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)), and it is one only for a
ticket the run would spawn once it passes. A run whose remaining work is such a
ticket halts rather than rescanning it every second. Its spawn site prints the
refusal only when it reaches the ticket, which a live provider record prevents.
Where it does, a refusal naming `rhei retry` is also a `spent_visit_halt` record
([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)), and `rhei list --json` marks the ticket `spent_visit`
whether or not any run reaches it ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)).

**One question, every reader of a clock.** A poll deadline or a provider record
is a ticket's wait only when nothing this point names holds the ticket, and
every place the run reads a clock asks that one question. The deadline scan
asks it for the continuous sleep, the worker pool's pass-loop sleep and
`--until-idle`'s next attempt; the callback mode sleeps on the same scan, so a
run has one deadline scan whichever mode executes it. The halt classification
([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)) and the judgement that what remains is deliberately
waiting ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 9) ask it before naming a clock as the ticket's
wait, after their own claim, gate, hold, subtree and prior rungs, which decide:
a ticket an unsatisfied `**Prior:**` holds waits only when that prior does, so
one behind a cancelled prior is never idle, whatever its clock. A ticket missing
its input reads the same with a live record or a pending poll as with none:
reported for the input, exit non-zero, not idle, `next_attempt_at` null.

This changes nothing about a ticket the ready scan would otherwise take and
its spawn site spawn. An expired provider record on such a ticket still means
"eligible now", so a deadline that moved between a worker-pool refill and the
outer check causes one rescan rather than a false halt ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)), and a poll deadline
already past at the instant the pass read its ready set still keeps the pass
loop alive ([§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release) item 3). Expired records all observed before the ticket's
current visit last spawned it are spent: that spawn ran past them, so they are
no deadline and release no stall ([§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release)), unlike a record that spawn wrote,
which is observed after it started. An invocation still to be spawned whose
records are all spent is free, as one on an identity with no wait recorded is,
so a fan-out ticket with one has no provider-limit deadline either.

### 5.2. Concurrent vs. Serial States

The [`concurrent`](rhei-states.spec.md#12-per-state-fields) flag on a `StateDef` determines whether multiple ready tasks in the same state may run at once:

- `concurrent: true` — any number of ready tasks in this state may run together (bounded by `--parallel`).
- `concurrent: false` (the default) — at most one task in this state runs at a time. The other ready tasks in it wait, and the next one takes the state once it is freed: at the refill of a freed slot in the same pass ([§FS-rhei-run.5](rhei-run.spec.md#5-parallel-execution)), or in the next pass. A task the pass will not spawn does not hold it ([§FS-rhei-run.3.6.3](rhei-run.spec.md#363-a-ticket-out-of-the-running-holds-no-non-concurrent-state)).

The flag does not change state entry/exit semantics or transitions, and it does not affect within-task fanout (`all_targets` / `all_models`): every resolved invocation for a single scheduled task is still spawned together. Those invocations take no `--parallel` slot of their own ([§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts)).

#### 5.2.1. Which Tickets Share a Non-Concurrent State

"This state" is the state of the ticket's own machine, the same one its
`concurrent` flag is read from ([§FS-rhei-states.1.2](rhei-states.spec.md#12-per-state-fields)). In a project run each rhei
runs under its own machine ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)), and a machine is
identified by its resolved source: the `states.yaml` that governs the rhei, the
project root's file, the `--state-machine` override, or the built-in default.
The limit is held per (machine source, state name), at every point the run
admits work — the first fill of a pass, the work already in flight, and the
refill of a freed slot:

- Two rheis whose machines come from different sources hold different states,
  even when the states share a name. A ticket in one never waits for a ticket
  in the other, and their `concurrent` flags may differ.
- Two rheis governed by one source — both inheriting the project root's file,
  both under one `--state-machine` override, or both under the built-in
  default — share each of its states, and its non-concurrent limit counts
  their tickets together. Two paths that spell the same file are one source;
  two files with identical contents are two.

### 5.3. What `--parallel` Counts

`--parallel N` bounds the number of **tasks** in flight, not the number of
agents or programs. A task scheduled into the pool spawns every invocation its
state resolves to — each `all_targets` / `all_models` arm
([§FS-rhei-states.1.2](rhei-states.spec.md#12-per-state-fields)) — together, and the arms take no slot of their own. So:

- `N` tasks in a state that fans out to `k` arms keep up to `N × k` agents
  running at once. The default `--parallel 1` runs one task, and so `k` agents
  for a `k`-arm state.
- A task whose fan-out is wider than `N` is still admitted whole: its arms are
  never split across passes or held back to fit `N`.
- A task leaves the pool, freeing its slot for the next ready task, only once
  every one of its arms has exited and been settled.
- `0` removes the bound on tasks; it never limited arms.

To size a run against an agent budget `A` — a provider's rate limit, local CPU,
the spend allowed in flight — pass `--parallel` no greater than `A` divided by
the widest fan-out among the states the run will drive, or set
`concurrent: false` on the fanning state ([§FS-rhei-run.5.2](rhei-run.spec.md#52-concurrent-vs-serial-states)) so that one of its tasks
is in flight at a time. No option caps the arms of a single task: a state with
`k` arms always runs `k` agents for each task it schedules.

The `rhei run --help` entry for `--parallel` names this unit and says that a
task's fan-out arms run alongside it.

## 6. Relationship to Other Commands

`rhei run` drives the full plan forward under orchestrator authority. It is mutually exclusive per execution with the manual-worker flow (`next` / `transition` / `complete`) — they never overlap on the same task because `rhei run` holds transition responsibility for the states it drives.

See [How Rhei Is Used — Command Surface](rhei-usage.spec.md#22-command-surface) for the full table comparing all five coordination commands.

## 7. Related Specifications

- [Agents Specification](rhei-agents.spec.md) — completion authority, completion condition, timeout handling, environment variables
- [Program States Specification](rhei-programs.spec.md) — exit-code transitions and program-specific semantics
- [Snapshots Specification](rhei-snapshots.spec.md) — snapshot side effects and inheritance preload
- [Snapshot Operations Specification](rhei-snapshot-operations.spec.md) — snapshot commands, settings, and `--from-snapshot`
- [Run TUI Specification](rhei-run-tui.spec.md) — live terminal UI and transition journal
- [Run JSON Stream](rhei-run-json.spec.md) — `--json`, the event record contract, and `runtime/events.jsonl`
- [Detached Runs](rhei-run-headless.spec.md) — `--headless`, `rhei attach`, `rhei stop`, `rhei runs`
- [Cost Accounting Specification](rhei-cost-accounting.spec.md) — token/cost ledger and rollups
- [Transitions Specification](rhei-transitions.spec.md) — transition YAML schema and callbacks
- [Next Command](rhei-next.spec.md), [Complete Command](rhei-complete.spec.md), [Transition Command](rhei-transition-cmd.spec.md) — manual-worker counterparts
