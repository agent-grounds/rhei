# AR-agent-orchestrator-workflow: Agent-Orchestrator Workflow Architecture

This document describes how a user-directed agent creates a Rhei plan, validates
and fixes syntax, and passes it to the orchestrator for state-managed execution.
It expands the plan language, state machine, transition, and run-command
contracts into the component workflow they imply. [§FS-rhei-plan-language](../functional-spec/rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification)
[§FS-rhei-states](../functional-spec/rhei-states.spec.md#fs-rhei-states-rhei-states-specification) [§FS-rhei-transitions](../functional-spec/rhei-transitions.spec.md#fs-rhei-transitions-rhei-transitions-specification) [§FS-rhei-run](../functional-spec/rhei-run.spec.md#fs-rhei-run-rhei-run) [§FS-rhei-agents](../functional-spec/rhei-agents.spec.md#fs-rhei-agents-rhei-agents-specification)

## 1. High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                              USER-DIRECTED AGENT                                     │
│  ┌─────────────┐    ┌──────────────────┐    ┌──────────────────┐                   │
│  │   User      │───▶│  Agent (e.g.,    │───▶│  Generate Rhei   │                   │
│  │   Request   │    │  Claude/Kilo)    │    │  Plan (.rhei.md) │                   │
│  └─────────────┘    └──────────────────┘    └────────┬─────────┘                   │
└────────────────────────────────────────────────────────┼───────────────────────────┘
                                                         │
                                                         ▼
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                           SYNTAX VALIDATION & REPAIR LOOP                           │
│                                                                                     │
│  ┌──────────────┐    ┌──────────────────┐    ┌──────────────────┐                  │
│  │  rhei-core   │───▶│  rhei-validator  │───▶│  Validation      │                  │
│  │  (Lexer +    │    │  (Semantic       │    │  Result          │                  │
│  │   Parser)    │    │   Checks)        │    │                  │                  │
│  └──────────────┘    └──────────────────┘    └────────┬─────────┘                  │
│         ▲                                             │                            │
│         │            ┌──────────────────┐             │                            │
│         └────────────│  Agent Fixes     │◀────────────┘                            │
│           (if errors)│  Syntax Errors   │    (errors returned)                     │
│                      └──────────────────┘                                          │
└────────────────────────────────────────────────────────────────────────────────────┘
                                                         │
                                                         │ (valid AST)
                                                         ▼
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                               ORCHESTRATOR ENGINE                                    │
│                                                                                     │
│  ┌──────────────────────────────────────────────────────────────────────────────┐  │
│  │                         State Machine (YAML)                                  │  │
│  │  ┌─────────┐    ┌─────────────┐    ┌─────────┐    ┌───────────┐              │  │
│  │  │ pending │───▶│ in-progress │───▶│ review  │───▶│ completed │              │  │
│  │  └─────────┘    └─────────────┘    └─────────┘    └───────────┘              │  │
│  └──────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                     │
│  ┌──────────────────────────────────────────────────────────────────────────────┐  │
│  │                    Transition Management                                      │  │
│  │                                                                               │  │
│  │   1. Find ready tasks (dependencies satisfied)                               │  │
│  │   2. Trigger on_leave callback                                               │  │
│  │   3. Update task state in .rhei.md                                           │  │
│  │   4. Trigger on_enter callback                                               │  │
│  │   5. Handle callback results (success/redirect/reject)                       │  │
│  │   6. Loop until all tasks reach final states                                 │  │
│  │                                                                               │  │
│  └──────────────────────────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Detailed Sequence Diagram

```mermaid
sequenceDiagram
    participant User
    participant Agent as User-Directed Agent
    participant Rhei as Rhei Core<br/>(Lexer + Parser)
    participant Validator as Rhei Validator
    participant Orch as Orchestrator
    participant SM as State Machine
    participant CB as Callbacks

    %% Phase 1: Plan Creation
    rect rgb(240, 248, 255)
        Note over User,Agent: Phase 1: Plan Creation
        User->>Agent: Describe project/workflow
        Agent->>Agent: Analyze requirements
        Agent->>User: Propose plan structure
        User->>Agent: Approve/refine plan
        Agent->>Agent: Generate .rhei.md plan
    end

    %% Phase 2: Validation Loop
    rect rgb(255, 250, 240)
        Note over Agent,Validator: Phase 2: Validation & Repair Loop
        loop Until Valid
            Agent->>Rhei: Submit plan for parsing
            Rhei->>Rhei: Tokenize (Lexer)
            Rhei->>Rhei: Parse to AST (Parser)

            alt Parse Error
                Rhei-->>Agent: Syntax errors with spans
                Agent->>Agent: Fix syntax issues
            else Parse Success
                Rhei->>Validator: Pass AST
                Validator->>Validator: Check dependency integrity
                Validator->>Validator: Validate state values
                Validator->>Validator: Detect cycles (DAG check)
                Validator->>Validator: Verify child task id numbering

                alt Validation Errors
                    Validator-->>Agent: Semantic errors
                    Agent->>Agent: Fix semantic issues
                else Validation Success
                    Validator-->>Agent: ✓ Plan is valid
                end
            end
        end
    end

    %% Phase 3: Orchestration
    rect rgb(240, 255, 240)
        Note over Orch,CB: Phase 3: Orchestrator State Management
        User->>Agent: Approve plan execution
        Agent->>Orch: Execute plan (rhei.run())
        Note over User,Agent: User & Agent coordinate execution
        Orch->>SM: Load state machine (YAML)

        loop While tasks remain non-final
            Orch->>Orch: Find ready tasks<br/>(deps satisfied, non-final)

            alt No ready tasks
                Orch->>Orch: Wait for external trigger<br/>or condition/timeout
            else Ready task found
                Note over Orch,CB: Transition: current_state → target_state

                %% on_leave
                Orch->>SM: Validate transition allowed
                SM-->>Orch: TransitionRule
                Orch->>CB: Invoke on_leave(ctx)

                alt Callback rejects
                    CB-->>Orch: {success: false, error}
                    Orch->>Orch: Task stays in current state
                else Callback redirects
                    CB-->>Orch: {success: true, nextState: X}
                    Orch->>SM: Validate redirect X allowed
                else Callback approves
                    CB-->>Orch: {success: true, data}
                end

                %% State update
                Orch->>Orch: Update task state in .rhei.md

                %% on_enter
                Orch->>CB: Invoke on_enter(ctx)

                alt on_enter fails
                    CB-->>Orch: {success: false}
                    Orch->>Orch: Rollback state
                    Orch->>Orch: Apply error_handling policy
                else on_enter succeeds
                    CB-->>Orch: {success: true}
                    Orch->>Orch: Transition complete
                end
            end
        end

        Orch-->>Agent: All tasks in final states
    end

    Agent-->>User: Workflow complete
```

---

## 3. Component Responsibilities

### 3.1. User-Directed Agent

The agent (e.g., a coding assistant like Claude) interprets user intent and generates structured plans:

| Responsibility | Description |
|----------------|-------------|
| **Interpret Requirements** | Understand user's project goals and constraints |
| **Generate Plan** | Create a `.rhei.md` file following the [Plan Language Specification](../functional-spec/rhei-plan-language.spec.md) |
| **Fix Errors** | Iteratively correct syntax and semantic errors until validation passes |
| **Monitor Progress** | Track task completion and adjust plans as needed |

### 3.2. Validation Pipeline

The validation pipeline ensures plan correctness before execution:

```
┌─────────────────────────────────────────────────────────────────┐
│                      rhei-core                                   │
├─────────────────────────────────────────────────────────────────┤
│  Lexer (lexer.rs)                                               │
│  ├── Tokenizes markdown into structured tokens                  │
│  ├── Identifies: RheiHeader, TaskHeader, MetadataState, etc.   │
│  └── Produces token stream with span information                │
│                                                                  │
│  Parser (parser.rs)                                              │
│  ├── Consumes token stream                                       │
│  ├── Builds AST (Plan → recursive Task tree)                    │
│  └── Reports parse errors with line/column info                 │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    rhei-validator                                │
├─────────────────────────────────────────────────────────────────┤
│  Semantic Checks:                                                │
│  ├── Dependency integrity (all Prior refs exist)                │
│  ├── State validity (states match states.yaml)                  │
│  ├── Acyclic check (DAG via topological sort)                   │
│  └── Child task ids (Task N.M under Task N; depth ≤ maxLevels)  │
└─────────────────────────────────────────────────────────────────┘
```

### 3.3. Orchestrator Engine

The orchestrator manages workflow execution through state transitions:

```
┌─────────────────────────────────────────────────────────────────┐
│                    Orchestrator Engine                           │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌──────────────────┐    ┌──────────────────┐                   │
│  │  Task Scheduler  │    │  State Machine   │                   │
│  │                  │    │                  │                   │
│  │ • Find ready     │◀──▶│ • Load YAML      │                   │
│  │   tasks          │    │ • Validate       │                   │
│  │ • Check deps     │    │   transitions    │                   │
│  │ • Queue work     │    │ • Track states   │                   │
│  └──────────────────┘    └──────────────────┘                   │
│           │                       │                              │
│           ▼                       ▼                              │
│  ┌──────────────────────────────────────────────────────┐       │
│  │              Transition Executor                      │       │
│  │                                                       │       │
│  │  1. on_leave(ctx) → validate exit from current       │       │
│  │  2. Update .rhei.md file with new state              │       │
│  │  3. on_enter(ctx) → initialize in new state          │       │
│  │  4. Handle: success / redirect / rejection / error   │       │
│  └──────────────────────────────────────────────────────┘       │
│                              │                                   │
│                              ▼                                   │
│  ┌──────────────────────────────────────────────────────┐       │
│  │              Callback Dispatcher                      │       │
│  │                                                       │       │
│  │  Platform-specific invocation:                        │       │
│  │  • CLI:     bash functions (stdin/stdout JSON)       │       │
│  │  • Node.js: NAPI native callbacks                    │       │
│  │  • Python:  PyO3 bindings                            │       │
│  │  • Java:    JNI method calls                         │       │
│  └──────────────────────────────────────────────────────┘       │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

#### 3.3.1. Stable Writer Exclusion

Before file-sidecar acquisition, ordinary writers retain the complete sorted
shared owner guards of [§FS-rhei-recover.4](../functional-spec/rhei-recover.spec.md#4-pending-root-interlock). A basin's project manifest is a
shared owner: its writer checks the reserved basin marker without parsing the
manifest and holds both owners across dependent reads and writes. Force and
explicit replay derive identical affected owners from the canonical root and
typed images, acquire their run locks nonblocking in canonical order, then
exclusive owner guards in that order, then canonical sorted image sidecars and
the basin ledger lock. They revalidate mutable inputs under those locks. An
existing manifest writer completes before capture; no writer can slip between
capture and recovery. Only the basin ledger pair is a commit witness.
[§FS-rhei-recover.3](../functional-spec/rhei-recover.spec.md#3-recovery-decision) [§FS-rhei-transition-cmd.6.1](../functional-spec/rhei-transition-cmd.spec.md#61-durable-transaction-and-audit-pair)

Every command that rewrites plan or metadata Markdown locks a persistent
sidecar beside the destination before it reads the authoritative pathname. The
sidecar identity is the canonical parent directory plus the destination's exact
file name and the suffix `.lock`: `tasks/01-work.md` is guarded by
`tasks/01-work.md.lock`. Atomic replacement changes the destination inode but
never this identity, so a writer that waited across one or more replacements
opens and reads the current destination only after it acquires the sidecar.
This sidecar is the writer's sole filesystem lock: Rhei never locks the
replaceable destination itself, never substitutes a handle read for a failed
pathname read, and never drops exclusion to make a rename possible. A failed
authoritative pathname read is an I/O failure, not permission to use stale
bytes or write without the shared protocol.
[§FS-rhei-next.3.1](../functional-spec/rhei-next.spec.md#31-behavior)
[§FS-rhei-transition-cmd.3](../functional-spec/rhei-transition-cmd.spec.md#3-behavior)

Rhei creates a sidecar when the destination is first locked and leaves the
empty file in place permanently. It never renames, truncates, or removes one,
including during reset, rollback, or failed-create cleanup. The file itself is
not evidence that a writer is live: ownership is the operating-system lock on
its open handle, which closes on ordinary release or process exit. Keeping the
pathname stable prevents cleanup from installing a second lock identity while
a prior handle is still held.

Every containing directory needed to keep an established sidecar at that
pathname is permanent coordination state too. Creation prepares missing
parents while holding its scope sidecar, then establishes the destination
sidecar before deciding authoritatively whether the destination is absent or
admissible. Failed creates, dry runs, and candidates abandoned during
re-decision retain those coordination paths; cleanup may remove only other
empty directories the invocation created. Sidecars are empty regular files.
Their presence and age prove neither ownership, origin, nor that an upgrade is
complete; only successful acquisition of the operating-system lock proves
ownership.

The central transition ledger uses the same stable-identity rule across
replacement of both its data file and its containing runtime directory. Its
sidecar is `<execution-root>/runtime.state-transitions.log.lock`, outside the
replaceable `runtime/` tree. A writer locks that sidecar before it creates
`runtime/` or opens `runtime/state-transitions.log`, then opens the current data
pathname after acquisition. Reset takes the same sidecar before reading,
pruning, replacing, or removing the ledger and retains it while a full reset
removes the runtime tree. The sidecar remains after reset, so a waiter that
started before cleanup cannot append through an unlinked ledger or acquire a
replacement synchronization identity. [§FS-rhei-reset.3](../functional-spec/rhei-reset.spec.md#3-safety)

Writers use one order: metadata sidecar, then a distinct task-file sidecar,
then the transition ledger. They release in reverse order. A single-file plan
uses its one sidecar for both metadata and task content. Creation treats its
scope file as metadata and every chosen destination, including an absent one,
as the task file. It takes the scope sidecar before its first load, prepares
missing destination parents, and takes or reuses the destination sidecar before
the authoritative admission or absence check and first publication. Callback
redirects and terminal finalization reuse the locks already held; configured
recovery releases the ledger and plan sidecars before it invokes a separate
ordinary transition. Removal takes force's order with every acquisition
nonblocking — run locks, exclusive owner guards, then the retirement document,
metadata, task-file and ledger sidecars — and refuses rather than waits on any
of them ([§FS-rhei-remove.6.1](../functional-spec/rhei-remove.spec.md#61-lock-order)). Every lock remains held through the command's existing
commitment or restoration boundary, including callbacks, rollback,
bookkeeping, results, redirects, and terminal finalization.

Reset applies that order across the whole selected scope: it sorts and
deduplicates metadata paths, then distinct task paths, then ledger roots. It
holds every acquired sidecar while it re-reads authoritative plan and ledger
paths, collects and prints the destructive preview, waits for confirmation,
restores plan state and ownership, and completes scoped pruning or full runtime
removal. The preview, cleanup, and success summary use that one locked decision
snapshot. Cancellation and refusal release the stack without reset mutation;
errors and success release it through the same ownership lifetime. This makes
an ordinary writer run wholly before the preview or after the reset persistence
boundary, never between consent and destruction.
[§FS-rhei-reset.1.2](../functional-spec/rhei-reset.spec.md#12-confirmation)
[§FS-rhei-reset.3](../functional-spec/rhei-reset.spec.md#3-safety)
[§FS-rhei-reset.4](../functional-spec/rhei-reset.spec.md#4-output)

The multi-file export-prior migration is another writer under this protocol.
It refuses contended execution-root run locks, sorts and holds every affected
plan sidecar, re-reads and replans the complete graph under those locks, stages
and prevalidates all rewrites, and then performs same-directory atomic
replacement per file. A failure before the first replacement writes no plan;
a later-file failure may leave completed files but reports the completed and
remaining sets so the idempotent operation can be retried.
[§FS-rhei-migrate.4](../functional-spec/rhei-migrate.spec.md#4-exclusion-and-commitment)

This protocol has an upgrade boundary: stop every older writer that shares a
plan directory, upgrade every writer, and only then resume writing. Existing
sidecars remain and are reused, but Rhei does not detect or support concurrent
mixed-version writing. In particular, the presence of a sidecar does not prove
that every writer follows this protocol.

The forced-transition coordinator adds a root-level exclusion layer because a
process-crash transaction spans plan/metadata, result, checkpoint, and ledger
files: ordinary callback rollback cannot make that set atomic. Every access
takes a shared guard keyed by canonical execution root in rhei's platform state
directory and holds it through its derived reads/writes; force and explicit
recovery take it exclusively. Where the account's state directory cannot hold
the lock, shared access proceeds unguarded with the marker checks intact
([§FS-rhei-recover.4.1](../functional-spec/rhei-recover.spec.md#41-when-the-account-cannot-hold-a-lock)). Readers check the durable marker on both sides
of acquisition, closing the race between a load and marker publication without
requiring write permission inside the project. Multi-root operations acquire
all run locks first, then all root guards, each set sorted by canonical root;
stable metadata, task, and ledger locks follow in their existing order.
[§FS-rhei-transition-cmd.6.1](../functional-spec/rhei-transition-cmd.spec.md#61-durable-transaction-and-audit-pair) [§FS-rhei-recover.4](../functional-spec/rhei-recover.spec.md#4-pending-root-interlock)

The versioned marker contains complete before/after file images and the exact
ledger pair. It is published and directory-synced before any effect; the
synced adjacent audit pair is the commit witness. Only `rhei recover` may
restore the before-images before that witness or install after-images after it.
No ordinary loader performs recovery. [§FS-rhei-recover](../functional-spec/rhei-recover.spec.md#fs-rhei-recover-rhei-recover)

##### 3.3.1.1. A Replacement Refused by an Open Handle

Atomic replacement renames a staged same-directory temp file over the
destination pathname. Linux and macOS never refuse that rename because another
process has the destination open. Windows does: its classic replace is refused
while any other handle on the destination is open, a plain read handle
included, and it reports the refusal as access denied (os error 5) or as a
sharing or lock violation (os errors 32 and 33). Readers take no lock, so the
holder can be anything that reads the plan by its pathname - an editor,
`rhei list`, the dashboard, a parked run re-reading its waits, a test polling
the workspace - and nothing in this protocol can, or should, keep it away:
locking the destination is exactly what the sidecar exists to avoid.

A writer therefore treats a refused replacement as transient. It retries the
same staged temp file for a bounded time, pausing briefly between attempts,
and it keeps holding the sidecar it already took, so no other writer can slip
in between two attempts and the replacement stays atomic. It classifies the
refusal by what the error says, not by the platform it ran on: a permission
refusal (`PermissionDenied`) is retried on every platform, and the Windows
sharing and lock violations are retried where they do not already read as one.
One code path runs everywhere; on Linux and macOS a genuine permission refusal
costs at most the bound before the same error. Any other failure is reported
at once, after a single attempt.

Only a refusal that outlasts the bound is reported, as the I/O failure it is:
the last error unchanged and the destination's previous bytes intact.
Exclusion is never dropped, and the destination never locked, to make the
rename possible. [§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity) [§FS-rhei-transition-cmd.3](../functional-spec/rhei-transition-cmd.spec.md#3-behavior)

###### 3.3.1.1.1. The Budget Witness Index

The budget witness index, `rhei/budget-authority/roots.json` under the state
directory ([§FS-rhei-budgets.5.3](../functional-spec/rhei-budgets.spec.md#53-the-witness)), is one file every rhei on the machine shares.
Every account a process establishes, locates, or retires reads it; establishing
and retiring replace it; the ancestry note reads it to name a project. So any
other rhei's read handle on it is exactly the open handle above, and the same
rule governs it: a refusal is transient and waited out, by the same refusal
test, for the same bounded time, with the same pause between attempts. No
setting widens or narrows it.

The rule covers the index's **read** as well as its replacement. Windows
refuses a read while a replacement holds the destination, so a process reading
the index while another replaces it meets the same refusal from the other
side. Absence is not a refusal: a missing index is an empty one at once, as it
always was. Any other failure is reported after a single attempt.

Only a refusal that outlasts the bound is reported, and it is reported as
before: the budget path could not be reached, naming the index. A charge that
needed the index is then refused, with the account and its journal untouched.
The pending file a replacement stages has a fresh name no other process opens,
so its write is not retried. [§FS-rhei-budgets.5.4](../functional-spec/rhei-budgets.spec.md#54-absent-damaged-adopted) [§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity)

#### 3.3.2. One Run Driver for Both Execution Modes

`rhei run` executes a plan in one of two modes ([§FS-rhei-run.3](../functional-spec/rhei-run.spec.md#3-execution-loop)): agent mode,
which spawns agents and programs, and callback mode, which `--no-agent`,
`--no-program`, or a machine with no autonomous state selects. Both run the
**same** run lifecycle and pass loop, written once: run identity and the run
report guard, frontend start and the opening lines, `--rhei` scope, the
interrupt check, checkpoint and admission, the ready scan, activity
publication, the human-gate wait and the first-pass halt report, the pass
header and held tickets, the `--until-idle` stop decision, the dry-run and idle
endings, and end-of-run finalization (the evidence manifest, `RunFinished`, the
run report, and the halt error). A user-visible line either mode prints from
that lifecycle is therefore one line, never a copy per mode — the dry run's
closing phrase of [§FS-rhei-run-report.3.5](../functional-spec/rhei-run-report.spec.md#35-dry-runs-and-empty-runs) among them.

A mode contributes only its **work hook**, the operations the other mode does
not have. Agent mode supplies agent and program scheduling: the subprocess
shutdown guard, the provider-held and spent-bound filter on the ready set, work
collection, spawning and the worker pool, refusals and stalls, and the
accounting rollup. Callback mode supplies nothing beyond what the driver
already does.

Callback-only advancement — moving a ticket whose state has no worker through
its transition callback — is likewise written once and called by both modes.
Where the specification leaves the two modes free to differ (how many such
advances a pass makes, how a repeated visit is reported, the result and help
lines, the deadline the driver sleeps on and how it announces it), the
difference is an explicit per-mode parameter the hook passes in, not a second
copy of the code. A difference that is not such a parameter is a defect: the
two modes cannot drift apart unseen. [§FS-rhei-run.5.1.1](../functional-spec/rhei-run.spec.md#511-a-blocker-no-clock-releases)

#### 3.3.3. A Schedule Projection Shares the Pass Decisions

`rhei schedule` ([§FS-rhei-schedule](../functional-spec/rhei-schedule.spec.md#fs-rhei-schedule-rhei-schedule)) walks a plan forward in memory under a
fixed outcome policy. It is a third consumer of the pass loop's **decisions**,
not a third copy of them: where the run driver of [§AR-agent-orchestrator-workflow.3.3.2](agent-orchestrator-workflow.spec.md#332-one-run-driver-for-both-execution-modes)
decides what is ready, what is held, what may start beside what, and why a
ticket halted, the projection calls the same function.

Shared, each with a parity test that drives one plan through the run's path and
the projection's and compares the decision:

- the ready scan, `find_runnable_tasks_with_options`, narrowed by
  `narrow_to_rhei_scope` for `--rhei`;
- the supervision hold, `find_held_tasks`, and the barrier verdict the driver
  reads before it releases or resumes a supervisor;
- the pass plan, `PassPlan`: from one ready scan sorted by
  `collect_ready_pass_work`, every callback-only candidate once at the pass's
  start, then the programs (one after another at `--parallel 1`, in the worker
  pool above it), then the agent batch `--parallel` admits, with the
  non-concurrent claims. The pass carries it out by spawning, the projection by
  settling each step under the policy;
- the refill of the worker pool, `collect_ready_program_work_items` and
  `collect_ready_agent_work_items` under `free_task_capacity`, which take only
  programs and agents, never a callback-only ticket;
- the completion condition, `agent_invocations_to_spawn`, which decides whether
  a visit's work is already done;
- edge selection: `find_next_transition_from` for an agent's clean exit and
  `find_program_exit_transition` for a program's exit `0`;
- the stall classifier, `halted_task_report`.

Every check among them that asks whether a ticket's work left something — a
declared input or output, a result, a ledger move — asks one
`ArtifactObservation`. The run's observation is the filesystem. The
projection's is the filesystem plus what its settled steps left: their declared
outputs, exports and results, and their moves, held in memory beside the plan
([§FS-rhei-schedule.2](../functional-spec/rhei-schedule.spec.md#2-the-outcome-policy)). A projected move counts toward the ticket's visits
as a ledger line would, so a re-entered state's new visit is not read as done.

Replaced, because a projection has nothing of them to do: setup (run identity,
the run report guard, the evidence manifest), the run locks, the frontend (TUI,
plain lines, JSONL), the run report, and every sleep and deadline wait. Spawns
and callbacks are replaced by the outcome policy's endings.

The extraction of the pass plan and the observation out of the pass lands as
its own change with no behaviour change, before the projection that calls it,
so a change to live scheduling is reviewed apart from the new surface.

### 3.4. Durable State and Git Boundary

Rhei-owned durable state is the authored plan/workspace task state plus the
result ledger under `runtime/results`. The ticket's own result file there is
the one Rhei-owned path a subprocess *does* write: a `final: true` state is not
entered without it, and under orchestrator authority the subprocess is the
worker that knows why the ticket is finishing ([§FS-rhei-states.3.3](../functional-spec/rhei-states.spec.md#33-terminal-result)). The
orchestrator still owns the transition and the finalization around it. Agent
subprocesses may otherwise edit repository files and may even create Git commits
as part of their domain work, but they do not own Rhei state transitions under
orchestrator authority.
The orchestrator therefore treats Git commit creation as an external side
effect, not as a state-transition persistence mechanism. [§FS-rhei-agents.3.1](../functional-spec/rhei-agents.spec.md#31-completion-authority)
[§FS-rhei-run.3](../functional-spec/rhei-run.spec.md#3-execution-loop)

Two runtime artifact families sit on opposite sides of this durability line.
Metric iteration records under `runtime/metrics/` are engine-owned durable
facts: the orchestrator appends each record at the moment it confirms a
measurement, because only at that moment does it know first-hand which sessions
ran inside the measurement's window — a later reader must never have to
reconstruct that binding from transition history or file timestamps.
[§FS-rhei-metrics.3](../functional-spec/rhei-metrics.spec.md#3-iteration-record) Session reports under `runtime/reports/` are the
opposite: derived views computed from session logs and recorded facts,
regenerable at any time and never load-bearing. [§FS-rhei-session-reports.1](../functional-spec/rhei-session-reports.spec.md#1-report-artifact)

Per-invocation evidence under `runtime/evidence/` joins the engine-owned durable
facts: the orchestrator writes each start record as it publishes a spawn and
each end record after the log is closed, because only then does it know
first-hand what the process was given and produced; nothing reconstructs it
later, and no decision reads it. The run manifest is written once at run end
over those records. [§FS-rhei-evidence](../functional-spec/rhei-evidence.spec.md#fs-rhei-evidence-per-invocation-evidence) [§FS-rhei-verify](../functional-spec/rhei-verify.spec.md#fs-rhei-verify-rhei-verify)

At `rhei run` entry, the CLI records the repository root and `HEAD` only when
the execution workspace is inside Git. At successful run exit, it re-reads
`HEAD`; if `HEAD` moved, the CLI performs a read-only tracked-status check over
the actual plan/workspace path and `runtime/results`. The pathspecs are derived
from resolved filesystem paths and converted to repository-relative paths, so
relative invocations from nested directories and repository-root invocations
cover the same Rhei-owned files. A dirty tracked Rhei-owned path turns the
would-be success into a clear error; non-Git workspaces, unchanged `HEAD`, and
untracked runtime artifacts are ignored. [§FS-rhei-run.3.1](../functional-spec/rhei-run.spec.md#31-git-consistency-after-subprocess-commits)

This boundary deliberately does not stage, commit, or roll back files. Rhei can
detect that a subprocess commit made `HEAD` stale relative to the final
orchestrator-owned transition, but deciding how to commit or discard that
transition remains an operator or surrounding workflow responsibility.
[§FS-rhei-run.3.1](../functional-spec/rhei-run.spec.md#31-git-consistency-after-subprocess-commits)

---

## 4. State Transition Flow

The orchestrator advances tasks through states based on the state machine definition:

```
                          ┌─────────────────────────────────────┐
                          │         State Machine YAML          │
                          │                                     │
                          │  states:                            │
                          │    pending:     {}                  │
                          │    in-progress: {}                  │
                          │    review:      {}                  │
                          │    completed:   {final: true}       │
                          │                                     │
                          │  transitions:                       │
                          │    - from: pending                  │
                          │      to: in-progress               │
                          │      on_leave: validate_deps       │
                          │      on_enter: start_work          │
                          │    ...                              │
                          │                                     │
                          │  profiles:                          │
                          │    default:                         │
                          │      initial: pending               │
                          │      allowed: [pending,             │
                          │        in-progress, review,         │
                          │        completed]                   │
                          │  node_policy:                       │
                          │    root: default                    │
                          │    default: default                 │
                          └───────────────┬─────────────────────┘
                                          │
                                          ▼
    ┌─────────────────────────────────────────────────────────────────────┐
    │                    Task Lifecycle Example                            │
    │                                                                      │
    │   Task 2: Implement Feature                                          │
    │   **Prior:** Task 1                                                  │
    │                                                                      │
    │   ┌─────────┐  deps met   ┌─────────────┐  work done  ┌─────────┐   │
    │   │ pending │────────────▶│ in-progress │────────────▶│ review  │   │
    │   └─────────┘             └─────────────┘             └────┬────┘   │
    │        │                                                   │        │
    │        │                                       ┌───────────┴───┐    │
    │        │                                       │               │    │
    │        ▼                                  approved        changes   │
    │   Waiting for                                  │          needed    │
    │   Task 1 to                                    ▼               │    │
    │   complete                              ┌───────────┐          │    │
    │                                         │ completed │          │    │
    │                                         └───────────┘          │    │
    │                                                                │    │
    │                                         ◀──────────────────────┘    │
    │                                         (back to in-progress)       │
    └─────────────────────────────────────────────────────────────────────┘
```

---

## 5. Trigger Types

The orchestrator responds to different trigger sources:

| Trigger | `triggeredBy` | Description |
|---------|---------------|-------------|
| **User** | `'user'` | Explicit API call (CLI command, programmatic transition) |
| **Callback** | `'callback'` | Callback returns `nextState` override |
| **System** | `'system'` | Condition met or timeout elapsed |
| **Engine** | `'engine'` | Orchestrator auto-advances ready tasks during `rhei.run()` |

---

## 6. Error Handling

```
┌─────────────────────────────────────────────────────────────────┐
│                     Error Scenarios                              │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  on_leave Rejection (success: false)                            │
│  ┌──────────────────────────────────────────────────────────┐   │
│  │  • Task remains in current state                          │   │
│  │  • Error message logged/returned                          │   │
│  │  • No state file modification                             │   │
│  └──────────────────────────────────────────────────────────┘   │
│                                                                  │
│  on_enter Failure                                                │
│  ┌──────────────────────────────────────────────────────────┐   │
│  │  1. State is rolled back to original                      │   │
│  │  2. error_handling.on_enter_failure policy applied        │   │
│  │  3. May trigger transition to 'retrying' state            │   │
│  └──────────────────────────────────────────────────────────┘   │
│                                                                  │
│  Invalid Redirect                                                │
│  ┌──────────────────────────────────────────────────────────┐   │
│  │  • Callback returns nextState not in state machine        │   │
│  │  • TransitionForbiddenError raised                        │   │
│  │  • Task remains in current state                          │   │
│  └──────────────────────────────────────────────────────────┘   │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

---

## 7. Summary

1. **Agent Creates Plan**: User-directed agent generates a `.rhei.md` file with hierarchical tasks
2. **Validation Loop**: Rhei lexer/parser and validator check syntax and semantics; agent fixes any errors
3. **Orchestrator Executes**: Once valid, the orchestrator loads the state machine and manages transitions
4. **State Progression**: Tasks advance through one firing context
   (`on_leave` → state update → `on_enter` → central-ledger append); a run
   invocation's release event follows transition processing. The firing ID is
   allocated after pre-callback guards, remains stable through redirects and
   callback fan-out, and is not a ledger ordinal.
5. **Completion**: Workflow finishes when all tasks reach final states (`completed`, `cancelled`, etc.)

## 8. Related Documentation

- [Plan Language Specification](../functional-spec/rhei-plan-language.spec.md) — Formal EBNF grammar
- [States Specification](../functional-spec/rhei-states.spec.md) — State machine format and default states
- [Transitions Specification](../functional-spec/rhei-transitions.spec.md) — Advanced state machine with callbacks
- [Run Specification](../functional-spec/rhei-run.spec.md) — Orchestrated execution loop
- [Overview](overview.md) — Project architecture and crate responsibilities
