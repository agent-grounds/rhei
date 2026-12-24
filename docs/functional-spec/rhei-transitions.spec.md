# FS-rhei-transitions: Rhei Transitions Specification

Formal specification for state transitions with associated function callbacks.

State transitions will be defined declaratively in YAML and executed through platform-specific mechanisms:
- **CLI**: Bash function calls
- **JavaScript**: Native callbacks via NAPI to javascript functions.
- **Python**: Native callbacks via PyO3 bindings to python functions
- **Java**: Calls to Java functions with JNI

**Goals**

1. Define state transition rules in YAML that specify valid `from -> to` state changes
2. Associate each transition with a function identifier that gets invoked:
  1. entering the state has one call
  2. leaving the state has another call that returns what is the next state
3. Provide a consistent API across CLI, JavaScript, Python, and Java

**Requirements**
- State transitions must be explicitly declared; unlisted transitions are
  forbidden to ordinary callers. The only exception is the attended,
  operator-only missing-edge recovery in [§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery).
- Transitions trigger callbacks/functions that receive context about the task
- Callbacks can reject transitions by returning an error (for conditional logic)
- Failed transitions should be reportable and recoverable
- Registered callbacks must be verified as callable before execution begins (callback existence validation)
- Callbacks (`on_leave`, `on_enter`) are optional per transition - omitted callbacks are treated as implicit success

---

## 1. TransitionContext Data Structure

The `TransitionContext` is the core data structure passed to all transition callbacks. It provides complete context about the rhei, the transitioning task, and the execution environment.

```typescript
/**
 * Project-qualified ticket id (`"auth.1"`). Always a string on the wire: the
 * qualification prefix means even numerically-authored tickets serialize as
 * dotted strings (§FS-rhei-panta.6).
 */
type TaskId = string;

/**
 * A ticket id as written inside its rhei file (`"1"`, `"setup"`). Always
 * serialized as a string, including numerically-authored headings.
 */
type LocalTaskId = string;

/**
 * Metadata associated with a task.
 *
 * Note: `state` and `dependsOn` (prior) are always present as implicit fields
 * and don't need to be declared in the metadata section.
 *
 * Custom metadata (like retryCount, priority, etc.) is stored in the YAML
 * metadata section of the rhei file and is available here.
 */
interface TaskMetadata {
  /** Current state of the task - always present, managed by Rhei */
  state: string;
  /** Task dependencies (prior tasks) - always present */
  dependsOn: Array<string | number>;
  /** Custom metadata fields - any additional key-value pairs from YAML */
  [key: string]: any;
}

/**
 * A task being transitioned within the rhei. Task nodes that appear as
 * summaries (`children`, `rhei.tasks`) carry the owning file's rhei-local id
 * in `id` and omit `localId`; the top-level `task` node carries the qualified
 * id in `id` and the heading id in `localId`.
 */
interface TaskNode {
  id: TaskId;
  /** The id as written in the owning rhei file's heading (§AR-rhei-panta.3) */
  localId?: LocalTaskId;
  title: string;
  kind: string;
  metadata: TaskMetadata;
  content: string;
  children: TaskNode[];
}

/** A required file artifact declared by the active state */
interface StateArtifact {
  name: string;
  path: string;
  format?: string;
  description?: string;
  exists: boolean;
}

/** Active state definition after template resolution */
interface StateDefinition {
  name: string;
  description: string;
  instructions?: string;
  personality?: string;
  final?: boolean;
  gating?: boolean;
  visits?: number;
  inputs?: StateArtifact[];
  outputs?: StateArtifact[];
}

/** The rhei containing the transitioning task */
interface Rhei {
  title: string;
  /** Path to the plan file */
  path: string;
  tasks: TaskNode[];
}

/** Details about the state transition being performed */
interface TransitionInfo {
  from: string;
  to: string;
  /** Opaque identity shared by every callback in this firing attempt. */
  firingId: string;
  /** Whether this firing's central transition-ledger row has been appended. */
  ledgerStatus: 'pending';
  /**
   * How this transition was initiated:
   * - 'user': Explicitly triggered via API (CLI command, programmatic call)
   * - 'callback': Triggered by a callback's nextState override
   * - 'system': Triggered by condition evaluation or timeout
   * - 'engine': Triggered by the Rhei engine during autonomous workflow execution
   */
  triggeredBy: 'user' | 'callback' | 'system' | 'engine';
  timestamp: string;  // ISO 8601 format (e.g., "2024-01-15T10:30:00Z")
}

/** Execution environment information */
interface Environment {
  /** Runtime platform. Use 'nodejs' for JavaScript/TypeScript environments. */
  platform: 'cli' | 'nodejs' | 'python' | 'java';
  version: string;
  workingDirectory: string;
}

/**
 * The context object passed to all transition callbacks.
 *
 * This provides complete information about:
 * - The rhei being executed
 * - The specific task transitioning between states
 * - Details about the transition itself
 * - Data accumulated during this transition
 * - The execution environment
 */
interface TransitionContext {
  /** The rhei being executed */
  rhei: Rhei;

  /** The specific task transitioning */
  task: TaskNode;

  /** Active state definition for the task, including resolved artifact contracts */
  state: StateDefinition;

  /** Transition details */
  transition: TransitionInfo;

  /** Data accumulated during this transition (from on_leave to on_enter) */
  transitionData: Record<string, any>;

  /** Execution environment */
  environment: Environment;
}

/**
 * The result returned from transition callbacks.
 *
 * Callbacks return one of three distinct outcomes:
 *
 * 1. **Success**: Transition proceeds to the declared target state.
 *    ```typescript
 *    return { success: true };
 *    return { success: true, data: { ... } };
 *    ```
 *
 * 2. **Redirect**: Transition proceeds, but to a different valid target state.
 *    The redirected transition MUST be declared in the state machine.
 *    ```typescript
 *    return { success: true, nextState: 'other-state' };
 *    ```
 *
 * 3. **Rejection**: Transition is blocked; task remains in current state.
 *    ```typescript
 *    return { success: false, error: 'Reason for rejection' };
 *    ```
 *
 * Note: `success: false` with `nextState` is invalid and will be treated as rejection.
 */
interface TransitionResult {
  /** Whether the callback approves the transition proceeding */
  success: boolean;
  /** Error message explaining why the transition was rejected (only when success=false) */
  error?: string;
  /**
   * Redirect to a different target state (only when success=true).
   * The redirect MUST correspond to a declared transition from the current state.
   */
  nextState?: string;
  /** Data to pass to subsequent callbacks in this transition */
  data?: Record<string, any>;
}
```

### 1.1. Usage Example

```typescript
function findTask(nodes: TaskNode[], id: string | number): TaskNode | undefined {
  for (const node of nodes) {
    if (node.id === id) return node;
    const nested = findTask(node.children, id);
    if (nested) return nested;
  }
  return undefined;
}

rhei.onLeave('pending', 'processing', async (ctx: TransitionContext): Promise<TransitionResult> => {
  // Check dependencies before allowing transition
  for (const depId of ctx.task.metadata.dependsOn) {
    const depTask = findTask(ctx.rhei.tasks, depId);
    if (depTask && depTask.metadata.state !== 'completed') {
      return { success: false, error: `Dependency ${depId} not completed` };
    }
  }
  return { success: true, data: { validatedAt: ctx.transition.timestamp } };
});
```

> **More examples:** See [Transition Callback Examples](rhei-callbacks.spec.md) for comprehensive examples across all supported languages (TypeScript, Python, Java, Bash) covering dependency validation, data passing, state redirection, custom metadata access, and environment-aware logic.

### 1.2. Firing Identity and Callback-Time Visibility

Every callback-bearing transition attempt for which callbacks are enabled gets
one opaque, non-empty `firingId`. The shared transition executor allocates it
after compare-and-swap, supervisor, edge, condition, and descendants-first
guards have accepted the attempt and immediately before the `on_leave` phase
(whether or not that edge declares an `on_leave` callback). Every `on_leave`
invocation in model fan-out and the eventual
`on_enter` invocation receive that same value, including when `on_leave`
redirects the effective target. A later real firing, including a repetition of
the same edge or a self-loop, gets a different value. An ID can therefore be
spent by a rejected or rolled-back attempt; it identifies a firing attempt,
not a successful move or a ledger row.

The value is transient callback input. Rhei does not persist it, derive it from
ledger length, expose its representation as an ordering contract, reserve a
future ordinal for it, or promise that lexicographic identity order matches
commit order. Concurrent firings have independent identities; successful
central-ledger rows retain the append order chosen by the existing ledger
lock.

During every callback, `transition.ledgerStatus` is the literal `"pending"`.
It means that this firing's line is not yet present in
`runtime/state-transitions.log`; it does not mean that the firing will
eventually succeed. The observable order is:

1. `on_leave` sees the task in the source state, the firing ID, pending status,
   no central-ledger row for this firing, and no run-journal release event for
   the invocation.
2. After successful leave callbacks and pre-write checks, Rhei atomically
   writes the effective target. `on_enter` sees that state and the same ID and
   pending status, while the firing's central row and the invocation's later
   `end@<from>` event are still absent.
3. Successful `on_enter` is followed by exactly the existing
   `<task-id> <from>@<effective-to>` central-ledger append and existing terminal
   finalization. For `rhei run`, transition processing returns before the
   invocation's release event is appended.

Leave rejection preserves the source state and appends no row. Enter failure
preserves the existing rollback behavior and appends no row. A valid redirect
keeps the ID while changing the target observed by `on_enter` and the eventual
row to the effective edge. Both ledger formats and all existing rejection,
rollback, redirect, and terminal-finalization behavior remain unchanged.

Captured callback input is ordinary data: replaying it retains the captured
ID and `pending` status, while directly invoking a callback outside Rhei gets
no newly issued identity. This is useful for consumer-side deduplication but
provides neither replay authentication nor exactly-once callback execution.

The canonical JSON names are `transition.firingId` and
`transition.ledgerStatus`. TypeScript and JavaScript models use `firingId` and
`ledgerStatus`; Python models use `firing_id` and `ledger_status`; Java models
expose `getFiringId()` and `getLedgerStatus()`. These names define the typed
callback models even where a native callback-registration implementation is
not shipped yet.

---

## 2. Rhei File Metadata Format

Auxiliary task metadata is stored in a **YAML frontmatter section** at the plan
root: in the plan file for single-file plans, or in `index.rhei.md` for
Directory Workspaces. Core markdown task fields such as `**State:**`,
`**Prior:**`, `**Assignee:**`, and `> **Result:**` remain authored in markdown
rather than frontmatter.

### 2.1. Naming conventions
- In markdown syntax: Use `**Prior:** Task N` to declare dependencies
- In TypeScript/JavaScript: Access via `task.metadata.dependsOn` (camelCase)
- In Python: Access via `task.metadata.depends_on` (snake_case, idiomatic Python)
- In Java: Access via `task.getMetadata().getDependsOn()` (camelCase getters)
- In CLI JSON: Access via `task.metadata.dependsOn` (camelCase, raw JSON) — per
  task on `rhei list --json`, which carries the author's own keys for each listed
  ticket ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)), and for the
  whole document on `rhei render --format json`
  ([§FS-rhei-render.3.1](rhei-render.spec.md#31-json))

Each platform's SDK exposes the shared data model using its idiomatic naming convention. The bindings handle translation between platform-idiomatic names and the canonical camelCase JSON form.

The camelCase in the CLI row is the **authoring convention** this document
recommends, not a normalization rhei performs. Frontmatter is stored as the
author wrote it and no surface renames a key: a plan that writes `depends_on`
reaches a CLI caller as `depends_on`. Only the bindings translate, and they
translate between their own idiom and the key on disk.

### 2.2. Metadata Storage Example

```markdown
# Rhei: Feature Branch CI Pipeline

---
metadata:
  tasks:
    1:
      retryCount: 2
      stateVisits:
        agent-review: 1
      lastAttempt: "2024-01-15T10:30:00Z"
    3:
      priority: "high"
      estimatedDuration: "30m"
---

## Tasks

### Task 1: Code Analysis
**State:** pending

...
```

The YAML frontmatter between `---` markers contains:
- `metadata.tasks.<id>` - Custom metadata for each task, keyed by task ID
- Any key-value pairs needed by callbacks or conditions (e.g., `retryCount`, `priority`)
- `metadata.tasks.<id>.stateVisits.<state-name>` - Runtime-maintained counted-loop counters for states that declare a `visits` limit

`stateVisits` is one of five keys rhei maintains in this same flat map, and it is
not a special case: the whole set, and what a surface may do with it, is
[§FS-rhei-transitions.2.5](rhei-transitions.spec.md#25-keys-rhei-writes). An
author reads that register to know which names are not theirs.

These on-disk `<id>` keys stay rhei-local (matching the task headings in the
same file); the merged project graph re-keys them to project-qualified ticket
ids at load.

Markdown-owned task fields are not duplicated in frontmatter. In particular,
`**Assignee:**` remains a markdown field even when runtimes expose it through
callback APIs.

### 2.3. Counted Loop Metadata

When a state declares `visits: <n>`, the engine tracks the current per-task loop count in:

- `metadata.tasks.<id>.stateVisits.<state-name>`

These counters are maintained by the runtime rather than authored manually in normal workflows. Entering a counted state records the first visit as `1`, including when a task starts in that state. Each later re-entry increments the counter again.

The active visit is also visible in markdown:

- first visit: `**State:** review`
- second visit: `**State:** review-2`
- third visit: `**State:** review-3`

The `-1` suffix is never written; first visit is implicit. The suffixed form is
valid only when the base state declares `visits`, and the suffix must not
exceed that state's declared visit budget.

`stateVisits` is **not** the ticket's travel count. It records entries into one
state and is cleared by `rhei reset`; travel counts every applied edge of the
ticket over the lifetime of its identity and survives reset
([§FS-rhei-budgets.4.1](rhei-budgets.spec.md#41-travel)). Neither is derived from the other, and neither is
refunded when the other is.

### 2.4. Metadata Access in Callbacks

When a transition callback is invoked, the metadata is merged into `task.metadata`:

```typescript
rhei.onLeave('retrying', 'processing', (ctx: TransitionContext) => {
  // Access custom metadata fields
  const retryCount = ctx.task.metadata.retryCount ?? 0;
  const maxRetries = 3;  // Could also be from state machine config

  if (retryCount >= maxRetries) {
    return { success: true, nextState: 'manual-intervention' };
  }

  return { success: true };
});
```

Runtimes may additionally project markdown-owned fields into the callback view
for convenience. For example, `task.metadata.assignee` may mirror the current
`**Assignee:**` line when one exists. This is a computed projection for callback
consumers, not a second persisted `metadata.tasks.<id>.assignee` source of
truth.

For counted loops, runtimes should additionally expose:

- `ctx.task.metadata.stateVisits` for the persisted per-state counters
- `ctx.task.metadata.visitCount` as the active state's current loop count
- `ctx.state.visits` as the active state's configured loop budget

### 2.5. Keys rhei writes

`metadata.tasks.<id>` is one flat map, and
[§FS-rhei-transitions.2.2](rhei-transitions.spec.md#22-metadata-storage-example)
puts an author's `priority` and the runtime's `stateVisits` side by side in it
with nothing in the shape to tell them apart. This register is what tells them apart. It is the whole set of keys
**rhei itself** writes into a task's map:

| Key | What it holds | Specified at | Cleared by `rhei reset` |
|---|---|---|---|
| `stateVisits` | entry counters per state, for a counted loop or a poll's attempts | [§FS-rhei-transitions.2.3](rhei-transitions.spec.md#23-counted-loop-metadata) | yes |
| `pollNextAttemptAt` | the instant a polling state may be attempted again, per state | [§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics) | no |
| `providerLimits` | a parked provider-limit wait, per state | [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking) | yes |
| `supervision` | a supervising task's phase and its undelivered checkpoints | [§FS-rhei-supervision.3.3](rhei-supervision.spec.md#33-supervision-metadata) | yes |
| `budgetTicketId` | the ticket's budget identity | [§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal) | no |

Two rules attach to the register, and they are why it is one declaration rather
than a sentence repeated at each of the five points above.

- **A key in the register is never published as author metadata.** A surface
  that offers a caller "this task's metadata" as a stable contract offers what
  the author wrote, so it emits the task's stored map minus these keys —
  including when that leaves nothing to emit. `rhei list --json` is the surface
  this binds ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)). A surface
  that publishes the *stored* map whole is not bound by it and says so at its own
  point: the callback view does
  ([§FS-rhei-transitions.2.4](rhei-transitions.spec.md#24-metadata-access-in-callbacks)),
  and so does `rhei render --format json`
  ([§FS-rhei-render.3.1](rhei-render.spec.md#31-json)).
- **A point that introduces a new runtime key adds a row here.** The register is
  where the set lives; the row's third column is the point that specifies the key
  and owns its meaning. Without that rule the first runtime key added after this
  register was written would be published as author metadata by omission —
  silently, on a read-only command, which is the one place a mistake becomes a
  contract.

`rhei reset` deletes exactly the rows marked cleared
([§FS-rhei-reset.2](rhei-reset.spec.md#2-behavior)). Two survive it:
`budgetTicketId`, deliberately and for the reason argued there, and
`pollNextAttemptAt`, which is one state's own scheduling and is cleared by that
state's exit instead ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)).

One key rhei writes sits outside every task's map and so outside this
register's rows: `metadata.retiredTickets`, the project's record of the ids
`rhei remove` retired ([§FS-rhei-remove.5.1](rhei-remove.spec.md#51-where-it-is-recorded)). It is project bookkeeping, not
author task metadata; no author-metadata surface publishes it, `rhei render
--format json` may show it with the rest of the stored metadata, and
`rhei reset` never clears it. Unlike the task keys above, it **is** reserved: a
value there that is not a retirement map is a validation error, because
overwriting it would silently retire or revive ids.

The register reserves nothing. A plan may author a key it names and still
validate; the key keeps its runtime meaning, stays out of the author view, and
raises no diagnostic. Turning a collision into a `rhei validate` error is a
change of its own and deliberately not taken here: it would refuse plans that
validate today.

---

## 3. Transition Triggers

Transitions can be produced by seven distinct mechanisms. The `triggeredBy` field has four values (`user`, `callback`, `system`, `engine`) that classify these mechanisms — the three system-driven mechanisms (program exit-code, agent timeout, tooling-unavailable) all report `triggeredBy: 'system'`:

### 3.1. User Trigger (`triggeredBy: 'user'`)

Explicitly initiated by a human or external system call via the Rhei API:

**CLI:**
```bash
# Transition a specific task to a new state (compare-and-swap via --from)
rhei transition my-rhei.rhei.md --task 1 --from pending --to running

# Or during interactive execution
rhei run my-rhei.rhei.md --interactive
```

**JavaScript:**
```typescript
const rhei = new Rhei({ rheiPath: './my-rhei.rhei.md' });
await rhei.transition(taskId, 'running');  // triggeredBy: 'user'
```

**Python:**
```python
rhei = Rhei(rhei_path="./my-rhei.rhei.md")
rhei.transition(task_id, "running")  # triggeredBy: 'user'
```

### 3.2. Callback Trigger (`triggeredBy: 'callback'`)

Occurs when a callback returns a `nextState` override, causing an automatic follow-up transition:

```typescript
rhei.onLeave('processing', 'review', (ctx) => {
  if (ctx.task.metadata.autoApprove) {
    // Skip review, go directly to done
    return { success: true, nextState: 'done' };  // triggeredBy: 'callback'
  }
  return { success: true };  // Normal flow to 'review'
});
```

### 3.3. System Trigger (`triggeredBy: 'system'`)

Automatic transitions based on conditions, timers, or events configured in the state machine:

```yaml
transitions:
  - from: retrying
    to: manual-intervention
    condition: retryCount >= 3  # System evaluates this automatically

  - from: pending
    to: expired
    timeout: 24h  # System triggers after timeout
```

### 3.4. Engine Trigger (`triggeredBy: 'engine'`)

When using `rhei.run()` or similar autonomous execution modes, the Rhei engine advances the workflow by triggering transitions on tasks whose dependencies are satisfied:

```typescript
// Engine-driven execution
const rhei = new Rhei({ rheiPath: './my-rhei.rhei.md' });
await rhei.run();  // Engine triggers transitions as tasks become ready
```

This is distinct from `system` triggers (which are condition/timer-based) and `user` triggers (which are explicit API calls). Engine triggers represent the normal workflow progression during autonomous execution.

### 3.5. Program Exit-Code Trigger (`triggeredBy: 'system'`)

When a program state's subprocess exits and has not already advanced the task (via `rhei transition` or `rhei complete`), the engine evaluates exit-code transitions:

1. Collect all transitions from the current state that declare an `exit_code` field.
2. Match the actual exit code against specific integers and arrays first.
3. If no specific match and exit code is non-zero, try `"nonzero"` transitions.
4. If multiple transitions match, evaluate `condition` fields to disambiguate.
5. The transition steps 2–4 selected fires with `triggeredBy: 'system'` — that
   rule, not merely its target state. The engine does not resolve the edge again
   from `from` and `to`, so a different rule declared for the same pair neither
   fires nor refuses this move ([§FS-rhei-transitions.4.4](rhei-transitions.spec.md#44-transition-definition)).
6. That rule's own `on_leave` and `on_enter` callbacks execute normally.

```yaml
states:
  build:
    program: "make build"
    program_timeout: 10m

  test:
    description: Run tests
    program: "make test"

transitions:
  - from: build
    to: test
    description: Build succeeded
    exit_code: 0

  - from: build
    to: failed
    description: Build failed
    exit_code: nonzero
    on_enter: "cli:bash ./workflow.sh notify-build-failure"
```

The `exit_code` field on the transition is only meaningful for program states. Declaring `exit_code` on a transition from a non-program state is a validation error, and so are two `exit_code` rules from one state that can match the same code with no condition to tell them apart ([§FS-rhei-programs.8.2](rhei-programs.spec.md#82-transition-level)). See [Program States Specification](rhei-programs.spec.md) for the complete exit-code evaluation algorithm and validation rules.

### 3.6. Agent Timeout Trigger (`triggeredBy: 'system'`)

When `rhei run` spawns an agent for a state that declares `agent_timeout`, the engine monitors the agent process duration. If the agent exceeds the timeout:

1. The engine sends `SIGTERM` to the agent, then `SIGKILL` after a 10-second grace period.
2. The engine evaluates transitions from the current state that have a `timeout` field.
3. If a matching timeout transition exists, it fires with `triggeredBy: 'system'`.
4. The transition's `on_leave` and `on_enter` callbacks execute normally.
5. If no timeout transition exists, the task remains in its current state and a warning is logged.

```yaml
states:
  pending:
    agent: claude-code
    agent_timeout: 30m

  timed-out:
    gating: true
    description: Agent exceeded time budget. Human must decide next step.

transitions:
  - from: pending
    to: timed-out
    description: Agent exceeded the time budget
    timeout: 30m
    on_enter: "cli:bash ./workflow.sh notify-timeout"

  - from: timed-out
    to: pending
    description: Human decided to retry after timeout

  - from: timed-out
    to: cancelled
    description: Human decided to abandon after timeout
```

The `timeout` field on the transition serves dual purpose: it marks the transition as a timeout handler for `rhei run` agent mode, and it can be used by other runtimes for time-based system triggers. The `transitionData` for timeout-triggered transitions includes `{ "timeout": "<duration>", "agent": "<agent-id>" }`.

See [Agents Specification — Timeout Handling](rhei-agents.spec.md#7-timeout-handling) for the full timeout configuration and behavior.

### 3.7. Tooling-Unavailable Trigger (`triggeredBy: 'system'`)

When `rhei run` is about to spawn an agent whose effective set holds required
MCP servers or skills (`optional: false`, the default), the engine first
checks availability. The set includes a required entry the task added with
`**MCP servers:**` or `**Skills:**`, which is checked and routed like one the
state declares ([§FS-rhei-task-tooling.5](rhei-task-tooling.spec.md#5-a-required-task-entry-that-fails)).
If any required entry fails its availability check:

1. The engine does not spawn the agent.
2. It collects the ids of the failed required entries.
3. It evaluates transitions from the current state whose `mcp_unavailable`
   or `skill_unavailable` field matches. `true` matches any failure of that
   kind, a task-added id included; an explicit id list matches only when one of
   the listed ids failed.
4. If a matching transition exists, it fires with `triggeredBy: 'system'`.
5. The transition's `on_leave` and `on_enter` callbacks execute normally.
6. If no matching transition exists, the task remains in its current state
   and `rhei run` logs an error listing the unavailable ids.

```yaml
states:
  agent-review:
    description: Independent review with required tooling.
    agent: codex
    mcp_servers:
      - id: postgres
      - id: grafana
        optional: true

  tooling-missing:
    gating: true
    description: Required tooling is unavailable. Human must decide next step.

transitions:
  - from: agent-review
    to: tooling-missing
    description: A required MCP server was unavailable
    mcp_unavailable: true
    on_enter: "cli:bash ./workflow.sh notify-tooling-missing"

  - from: tooling-missing
    to: agent-review
    description: Human confirmed tooling is back, retry review

  - from: tooling-missing
    to: cancelled
    description: Human abandoned after persistent tooling failure
```

A transition may also target specific ids:

```yaml
transitions:
  - from: deploy
    to: blocked-on-cloud
    description: Cloud MCP specifically is unavailable
    mcp_unavailable: [cloud-provider]
```

The `transitionData` for tooling-triggered transitions includes
`{ "unavailable": ["<id>", ...], "kind": "mcp" | "skill" }`. Optional
(`optional: true`) entries never trigger these transitions — they are dropped
with a warning regardless.

See [Agents Specification — Missing Tooling](rhei-agents.spec.md#6-missing-tooling)
for availability semantics and
[States Specification — MCP Servers and Skills](rhei-states.spec.md#7-mcp-servers-and-skills)
for the per-state `mcp_servers` and `skills` fields.

---

## 4. YAML State Machine Format Specification

This section defines the formal structure of YAML state machine configuration files. All state machines must conform to this specification.

### 4.1. Root-Level Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | Yes | Unique identifier for the state machine |
| `models` | string array | No | Declared model profile identifiers available to states in this machine |
| `version` | string | Yes | Semantic version of the state machine definition |
| `states` | object | Yes | Map of state names to state definitions |
| `transitions` | array | Yes | List of allowed state transitions |
| `callbacks` | object | No | Each logical callback name's implementation per platform; rhei resolves through `cli` alone. See [§FS-rhei-transitions.4.8](rhei-transitions.spec.md#48-callback-mappings). |
| `error_handling` | object | No | Error handling and recovery configuration |
| `callback_timeout` | string | No | The machine's time bound on each `cli:` callback run, for every edge that declares none of its own (e.g., `2m`). Absent, callbacks run unbounded. See [§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound). |

### 4.2. State Definition

Each state is defined as a key-value pair in the `states` object:

```yaml
states:
  <state-name>:
    description: <string>       # Required: Human-readable description of the state
    instructions: <string>      # Optional: Agent-facing instructions for work in this state
    final: <boolean>            # Optional: true if this is a terminal state (no outgoing transitions)
    gating: <boolean>           # Optional: true if no autonomous (agent/engine) transitions are allowed out
    visits: <integer>           # Optional: maximum number of visits permitted for this state
    target: <string>            # Optional: inline execution target selector
    all_targets: [<string>]     # Optional: run this state once per listed target
    all_models: [<string>]      # Optional: list of declared model profiles; run this state once per listed model
    snapshot: <object>          # Optional: session snapshot emit/inherit contract
    model: <string>             # Optional: one declared model profile allowed for this state
    agent: <string>             # Optional: coding agent id for this state (see Agents Specification)
    agent_mode: <string>        # Optional: named mode on the resolved agent
    effort: <string>            # Optional: off|minimal|low|medium|high|xhigh|max
    agent_timeout: <duration>   # Optional: max time an agent may work in this state (e.g., "30m")
    program: <string|object>    # Optional: deterministic program to execute (see Program States Specification)
    program_timeout: <duration> # Optional: max time a program may run in this state (e.g., "10m")
    mcp_servers: [<string|object>]  # Optional: MCP servers attached to the agent for this state
    skills: [<string|object>]       # Optional: agent skills enabled for this state
    withhold_task_tooling: <boolean> # Optional: run without the tooling a task adds
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `description` | string | Yes | Human-readable explanation of what this state represents |
| `instructions` | string | No | Agent-facing guidance for work in this state. Supports [template variables](rhei-states.spec.md#4-template-variables-in-instructions-and-personality) resolved by `rhei next` at output time. |
| `personality` | string | No | Optional role framing printed alongside the next claimed task when this state is active. Supports [template variables](rhei-states.spec.md#4-template-variables-in-instructions-and-personality). |
| `final` | boolean | No | Marks this as a terminal state. Tasks in final states cannot transition further |
| `gating` | boolean | No | Marks this as a gating state. When `true`, autonomous commands (`rhei next`, `rhei complete`, engine-triggered transitions) must not transition out of this state. Only explicit human-initiated transitions (`rhei transition` with `triggeredBy: 'user'`) are allowed. |
| `visits` | integer | No | Maximum number of visits permitted for this state before the loop budget is exhausted |
| `target` | string | No | Inline execution target selector. Preferred over the legacy `model` + `agent` split for new workflows. |
| `all_targets` | string array | No | Explicit list of execution target selectors; the state runs once for each listed target. Preferred over `all_models` for new fanout workflows. |
| `all_models` | string array | No | Explicit list of declared model profile identifiers; the state runs once for each listed model |
| `snapshot` | object | No | Per-state session snapshot emit/inherit contract. See [Snapshots Specification](rhei-snapshots.spec.md). |
| `model` | string | No | Restricts the state to one model profile declared in the machine-level `models` list |
| `agent` | string | No | Coding agent id for this state. Must resolve against the merged `agents` registry (built-ins + `settings.json`). Inline agent objects are not accepted — declare custom agents in `agents.<id>` first. See [Agents Specification](rhei-agents.spec.md). |
| `agent_mode` | string | No | Named flag set from the resolved agent's `modes` map (e.g., `yolo`, `safe`). See [Agents Specification — Modes](rhei-agents.spec.md#22-modes). |
| `effort` | string | No | Canonical reasoning effort (`off`, `minimal`, `low`, `medium`, `high`, `xhigh`, or `max`) applied independently of execution identity and mode. See [States Specification — Agent Field](rhei-states.spec.md#5-agent-field). |
| `agent_timeout` | string | No | Maximum time an agent may work in this state (e.g., `30m`, `1h`). When exceeded, `rhei run` kills the agent and fires a timeout transition if one is declared. |
| `program` | string or object | No | Deterministic program command for this state. String form runs via shell. Object form specifies `command`, `env`, `working_directory`. Mutually exclusive with `agent`. See [Program States Specification](rhei-programs.spec.md). |
| `program_timeout` | string | No | Maximum time a program may run in this state (e.g., `10m`, `1h`). Same timeout mechanism as `agent_timeout`. |
| `inputs` | artifact array | No | Required file artifacts that must exist before entering or working this state |
| `outputs` | artifact array | No | Required file artifacts that must exist before leaving this state |
| `mcp_servers` | array | No | MCP server entries (ids or inline definitions) attached to the agent subprocess. Individual entries may be marked `optional: true`. Mutually exclusive with `gating: true` and `program:`. See [States Specification — MCP Servers and Skills](rhei-states.spec.md#7-mcp-servers-and-skills). |
| `skills` | array | No | Skill entries enabled for the agent in this state. Same shape and exclusions as `mcp_servers`. |
| `withhold_task_tooling` | boolean | No | When `true`, the state's invocations run without the MCP servers and skills a task names; the state's own lists and the defaults are unchanged and the plan is not rejected. Same exclusions as `mcp_servers`. See [§FS-rhei-task-tooling.4](rhei-task-tooling.spec.md#4-a-state-that-withholds). |

Model selection rules:
- The machine-level `models` list is optional. When omitted, states are not model-constrained.
- A state may set `target: <selector>` or `all_targets: [<selector>, ...]` as
  an inline execution selector.
- `target` and `all_targets` are mutually exclusive.
- `target` / `all_targets` must not be combined with `model`, `all_models`,
  `agent`, or `agent_mode`.
- Target selectors must use one of these forms:
  `<agent>:<model>`, `<agent>[<mode>]:<model>`,
  `<agent>:<provider>:<model>`, or
  `<agent>[<mode>]:<provider>:<model>`.
- `all_targets`, when present, must be a non-empty list of unique selectors.
- Normalized target slugs must not collide within the resolved plan/fanout set
  for any snapshot-capable agent invocation.
- In a target selector, `<agent>` must resolve against the merged `agents`
  registry.
- In a target selector, `<mode>`, when present, must resolve against the
  selected agent's declared modes.
- In a target selector, `<provider>`, when present, must be non-empty.
- In a target selector, `<model>` must be non-empty.
- A state may set `all_models: [<name>, ...]` or `model: <name>`, but not both.
- `model` must reference a value declared in the machine-level `models` list.
- `all_models`, when present, must be a non-empty list of unique values declared in the machine-level `models` list.
- A state with `all_models` is executed once per listed model.
- A state with `all_targets` is executed once per listed target.
- For snapshot semantics, `all_models` is resolved to one effective target
  tuple and `target.slug` per model invocation, matching `all_targets`.
- `visits` may be combined with either `all_models` or `model`.
- `visits` may also be combined with either `all_targets` or `target`.
- `visits`, when present, must be an integer greater than or equal to `1`.
- `inputs` and `outputs`, when present, must be arrays of unique artifact definitions keyed by `name`.
- Artifact `path` values are execution-root-relative templates; see [main spec — State Artifact Contracts](rhei-plan-language.spec.md#310-state-artifact-contracts) for the definition of execution root. After expansion, they must remain within that root.
- `snapshot.emit` and `snapshot.inherit` validation, including polling-state
  restrictions and `all_targets`/`all_models` selector rules, is defined in
  [Snapshots Specification](rhei-snapshots.spec.md).

Artifact definition:

```yaml
states:
  review:
    outputs:
      - name: findings
        path: runtime/findings/{task_id}.md
        description: Concrete review findings for the task
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | Yes | Stable identifier for the artifact within that state |
| `path` | string | Yes | Workspace-relative file path template |
| `description` | string | No | Human-readable explanation of the artifact |

Supported template variables:

- `{task_id}` - current task id
- `{state}` - canonical unsuffixed state name
- `{visit_count}` - current visit number for counted-loop states (only available when the state declares `visits`)
- `{target}` - current execution target selector (only available when the state declares `target` or `all_targets`)
- `{target.slug}` - filesystem-safe slug for the current target selector
- `{agent}` - current agent id
- `{agent.mode}` - current agent mode, if any
- `{model}` - current model identifier (available when the state declares `target`, `all_targets`, `model`, or `all_models`)
- `{model.provider}` - current model provider id
- `{model.name}` - current provider model name

### 4.3. Counted Loops

This section describes the runtime semantics of the `visits` field, also
called *counted visits* in the main plan specification and the states
specification. The three terms — `visits`, *counted visits*, and *counted
loops* — refer to the same mechanism.

`visits` is a state-level loop budget. It is used when a workflow intentionally cycles through the same state multiple times before taking a non-loop exit.

Rules:

- `visits` applies to every entry into that state, including the initial entry and later loop-back re-entries.
- Starting in a counted state records `metadata.tasks.<id>.stateVisits.<state-name> = 1`.
- Each later loop-back re-entry increments `metadata.tasks.<id>.stateVisits.<state-name>` by `1`.
- Every completed move into an agent state starts a fresh visit for orchestrated
  completion, including manual and automatic loop-backs and states without a
  `visits:` field or suffixed authored state. The transition-ledger move count,
  rather than the optional displayed visit suffix, distinguishes that entry
  from a restart which has not moved the ticket ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)).
- A state this section keeps no counter for still numbers its entries for log
  naming: the **entry number** of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming) counts the ticket's
  arrivals in the state from the transition ledger, never from a frontmatter
  counter, and writes nothing to `stateVisits`. It names logs, spawn records
  and session reports only; `{visit_count}` keeps its meaning everywhere it is
  read — prompts, `RHEI_VISIT_COUNT`, `visitCount`, and declared `inputs:`/
  `outputs:` paths — so on the second entry of an uncounted state a declared
  `report-{visit_count}.json` is still `report-1.json` while its log is `-2`.
- The task's active `**State:**` value mirrors that count by writing `<state>-<n>` for visits greater than `1`; visit `1` stays as the bare state name.
- When evaluating transitions from a counted-loop state, runtimes should expose:
  - `visitCount`: the current value of `metadata.tasks.<id>.stateVisits.<state-name>`
  - `visits`: the configured state-level loop budget
- Once `visitCount >= visits`, further loop-back transitions into that state are exhausted and the machine must take another allowed transition such as escalation, human review, or completion.
- When a state also declares `all_models`, visit accounting is scoped to each model-specific execution of that state.
- When a state also declares `all_targets`, visit accounting is scoped to each target-specific execution of that state.
- A transition whose `from` equals its `to` on a state that does **not** declare `poll:` is a loop-back re-entry like any other: it increments `stateVisits.<state-name>`, is bounded by `visits`, and emits and inherits snapshots per visit. On a supervising state it is the release edge ([§FS-rhei-supervision.4.2](rhei-supervision.spec.md#42-self-loops-on-agent-states)).
- An applied self-loop spends one of the ticket's travel units, like any other
  applied edge; a **poll wait** spends none, because no edge is applied
  ([§FS-rhei-budgets.4.1](rhei-budgets.spec.md#41-travel)). `visits` is the **adjacent** state-entry bound of
  [§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels) and neither substitutes for the ticket's travel
  bound nor is charged by it.
- On a state that declares [`poll:`](rhei-states.spec.md#2-polling-states), the same `stateVisits` entry records poll attempts. Transitions from that state may use `pollAttempts` (alias for `visitCount`) and `pollMaxAttempts` (alias for `poll.max_attempts`) for clarity; both names are only defined on transitions whose `from` state declares `poll:`. A self-loop transition from a poll state is interpreted by `rhei run` as "retry after `poll.interval`" and releases the `--parallel` slot between attempts; once `pollAttempts >= pollMaxAttempts`, the engine refuses self-loops and picks a non-self-loop transition instead, the exit's own applicable exact `exit_code:` edge ahead of a rule that declares none ([§FS-rhei-programs.3.2.1](rhei-programs.spec.md#321-the-last-attempts-own-edge)).

Example:

```yaml
states:
  agent-review:
    description: Review the implementation
    instructions: |
      Review the implementation. If changes are needed and loop budget remains,
      transition to `agent-review-fix`. If the loop budget is exhausted,
      transition to `human-review`.
    visits: 3

  agent-review-fix:
    description: Apply reviewer findings
    instructions: |
      Address reviewer findings only, then transition back to `agent-review`.

  human-review:
    description: Human escalation after repeated review/fix cycles

transitions:
  - from: pending
    to: agent-review
    description: Submit implementation for review

  - from: agent-review
    to: agent-review-fix
    description: Review requested changes while loop budget remains
    condition: visitCount < visits

  - from: agent-review
    to: human-review
    description: Escalate after the counted review/fix loop is exhausted
    condition: visitCount >= visits

  - from: agent-review-fix
    to: agent-review
    description: Re-submit after fixes; increments the `agent-review` visit counter to the next visit
```

### 4.4. Transition Definition

Each transition in the `transitions` array specifies an allowed state change:

```yaml
transitions:
  - from: <state-name|"*">  # Required: Source state or wildcard
    sources: [<state-name>] # Optional: restrict a wildcard to these states
    to: <state-name>        # Required: Target state
    description: <string>   # Required: Explanation of when/why this transition occurs
    on_leave: <callback>    # Optional: Callback invoked when leaving the source state
    on_enter: <callback>    # Optional: Callback invoked when entering the target state
    condition: <expression> # Optional: Condition that must be true for system-triggered transitions
    timeout: <duration>     # Optional: Duration after which system triggers this transition
    exit_code: <int|array|"nonzero">  # Optional: Exit-code condition for program state transitions
    mcp_unavailable: <bool|[<id>, ...]>    # Optional: Fires when a required MCP server is unavailable
    skill_unavailable: <bool|[<id>, ...]>  # Optional: Fires when a required skill is unavailable
    max_retries: <integer>  # Optional: Maximum retry attempts for this transition
    retry_delay: <duration> # Optional: Delay between retry attempts
    callback_timeout: <duration>  # Optional: Time bound on each callback run of this edge
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `from` | string | Yes | Source state name, or `"*"` for wildcard (matches any non-final state) |
| `sources` | string array | No | Explicit source set for `from: "*"`; absent means every state. See [§FS-rhei-transitions.4.6](rhei-transitions.spec.md#46-wildcard-semantics). |
| `to` | string | Yes | Target state name |
| `description` | string | Yes | Human-readable explanation of the transition's purpose and when it occurs |
| `on_leave` | string | No | Callback function identifier invoked before leaving the source state |
| `on_enter` | string | No | Callback function identifier invoked after entering the target state |
| `condition` | string | No | Expression evaluated for system-triggered transitions. Operands are integer literals, `visitCount` and `visits` ([§FS-rhei-transitions.4.3](rhei-transitions.spec.md#43-counted-loops)), `pollAttempts` and `pollMaxAttempts` on poll states ([§FS-rhei-states.2.3](rhei-states.spec.md#23-variables-for-transition-conditions)), and `openDescendants`, the number of non-terminal descendants of the task ([§FS-rhei-supervision.4.1](rhei-supervision.spec.md#41-the-opendescendants-operand)). |
| `timeout` | string | No | Duration (e.g., `24h`, `30m`) after which system triggers this transition |
| `exit_code` | integer, integer array, or `"nonzero"` | No | Exit-code condition for transitions from program states. Only evaluated when a program exits without calling `rhei transition`. See [Program States Specification](rhei-programs.spec.md#3-exit-code-transitions). |
| `mcp_unavailable` | boolean or string array | No | When `true`, fires when any required MCP server on the source state fails its availability check. When an array, fires only when one of the listed ids failed. Only valid on transitions from agent states. See [Tooling-Unavailable Trigger](#37-tooling-unavailable-trigger-triggeredby-system). |
| `skill_unavailable` | boolean or string array | No | Same shape as `mcp_unavailable`, for skills. |
| `max_retries` | integer | No | Maximum automatic retry attempts |
| `retry_delay` | string | No | Delay between retries (e.g., `30s`, `5m`) |
| `callback_timeout` | string | No | Time bound on each `cli:` callback run of this edge (e.g., `2m`). Wins over the machine's top-level `callback_timeout`. See [§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound). |

**Several rules may share one `(from, to)` pair.** Nothing forbids two
transitions with the same source and target: they differ in their `exit_code:`,
their `condition:`, or their callbacks, and a poll state normally has this shape
— a condition-only exhaustion edge to the state a person waits in
([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)) beside an
exit-coded edge to the same place. Which rule of the pair fires depends on what
the trigger named, and that is a property of the trigger rather than of the
declaration order:

- A trigger that **selects a rule** fires the rule it selected, with that rule's
  own `on_leave` and `on_enter`. The program exit-code trigger
  ([§FS-rhei-transitions.3.5](rhei-transitions.spec.md#35-program-exit-code-trigger-triggeredby-system)) is one: its
  algorithm evaluates each candidate's `condition:` while choosing, so the rule
  it chose is the rule applied, and a rule it never collected as a candidate
  cannot refuse the move
  ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)).
  Declaration order does not decide the outcome. A spent poll budget is the same
  algorithm choosing the non-self-loop edge
  ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), so it selects a rule
  too — whether the poll state runs a program or an agent, and whichever of the
  pair's rules the choice landed on.
- A caller that **names only a state pair** takes the **first declared exact**
  rule for the pair — and a wildcard-source rule to that target only where the
  pair declares no exact rule at all
  ([§FS-rhei-transitions.4.6](rhei-transitions.spec.md#46-wildcard-semantics)) — and that rule's `condition:`
  governs. `rhei transition --from/--to`
  ([§FS-rhei-transition-cmd.3](rhei-transition-cmd.spec.md#3-behavior)),
  `rhei complete`, and an `on_leave` callback's `nextState` redirect are all of
  this kind: they carry no rule identity, so the pair's other rules are never
  reached and their callbacks do not run. A move refused this way is refused
  because of the governing rule, whatever another rule for the pair declares —
  and declaration order decides only among the pair's exact rules, so an
  applicable wildcard rule to the same target is not what refused it, wherever
  it was declared.

### 4.5. Artifact Enforcement

State artifact contracts (see [States Specification — Artifact Contracts](rhei-states.spec.md#3-artifact-contracts) for the schema) are enforced around transitions:

1. After `on_leave` callbacks complete, but before the state write is
   committed, the runtime resolves `source.outputs` and rejects the transition
   if any required output file does not exist. One exception: when the
   transition's effective target has the cancellation role, explicitly or by
   legacy spelling ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)) — source outputs are
   not enforced. Cancellation abandons the work rather than finishing it, so
   the source state's artifact contract is moot; the target's `inputs` and the
   terminal-result obligation still apply. The refusal on a transition into any
   other `final: true` state names the waiver and `role: cancellation` remedy.
2. Before writing the target state and invoking `on_enter`, the runtime resolves
   `target.inputs` and rejects the transition if any required input file does
   not exist. Optional inputs are resolved but do not block entry.
3. `rhei complete` applies the same transition artifact order as
   `rhei transition`. `rhei run` uses source outputs as the successful-work
   completion condition and applies the command-specific success and failure
   ordering defined in the main plan-language spec.
4. In v1, enforcement is file-existence only. Content validation is out of
   scope. Orchestrated pre-spawn completion additionally requires the
   current-visit eligibility defined by [§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition): an artifact left
   by an earlier visit remains on disk and available to the next worker, but
   its existence alone cannot authorize advancement after re-entry. Rhei does
   not delete it or compare timestamps, hashes, or bytes.

This makes artifact production and consumption part of the state-machine
contract instead of a convention in free-form instructions.

### 4.6. Wildcard Semantics

The special value `"*"` in the `from` field matches any state with these rules:
- Matches any state **except** final states (states with `final: true`)
- Specific transitions take precedence over wildcard transitions
- A declared transition from a final state is always forbidden, even with
  wildcards. A valid machine cannot declare an exact final-source rule
  ([§FS-rhei-states.1.3](rhei-states.spec.md#13-validation-rules)); leaving a final state is therefore possible only as an
  operator-forced missing-edge recovery ([§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)).

Optional `sources: [work, review]` restricts a `from: "*"` rule to exactly the
listed declared state names. An absent set means all states; an empty set
matches none. Entries must be unique existing names, and `sources` on an exact
`from` is invalid. Errors name the rule and invalid source, suggesting a declared
state or removal of `sources`. Final states may occur in the set but never
match while final. The field is a source filter, not an exact edge: all wildcard
precedence, escape, completion, callback, automatic-selection, and reachability
rules below apply unchanged. Every ordinary consumer uses this same matching
rule, including manual transitions, diagnostics, and graph views.

Wildcards are optional. When a machine omits wildcards, only explicitly declared transitions are valid. Engines must not synthesize wildcard transitions; if cancellation from a particular state is desired, it must be declared explicitly by that machine.

**A wildcard edge is not always a state's way forward.** A wildcard whose target
is `final: true` is an escape hatch — the way work is abandoned — rather than
progress, and `rhei run` never selects one to advance a task. A state whose only
matching rule is such an edge therefore strands every task that reaches it: the
work in the state finishes, and no edge the engine will take leads anywhere. Out
of a `gating: true` state the same edge *is* a way out, because it is a human who
moves the task, with `rhei transition`, and that command honours every declared
edge.

So, for the question **can this state be left**:

- for an ordinary state, every `from: <state>` edge counts, and a `from: "*"`
  edge counts only when its target is **not** `final: true`;
- for a `gating: true` state, every edge counts, wildcards included.

Two consequences follow from how that is worded. It is written against
terminality, not against the reserved name `cancelled`
([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)): a machine
whose only wildcard reached `completed` strands a task exactly as one whose
wildcard reaches `cancelled` does. And an **explicit** `from: <state>` edge
counts whatever its target, including an explicit edge to `cancelled` — the
engine takes a declared edge for the state it names, so a machine whose author
means a state to end only in cancellation says so with that edge.

Exactly one question reverses the first of those and keys on cancellation role:
whether a supervising state can *finish*, which reaching `cancelled` does not
answer, because abandonment is not the work being declared done
([§FS-rhei-supervision.1.2](rhei-supervision.spec.md#12-validation-rules)). It
borrows the edge rule above unchanged and narrows only which final states count
as arriving.

A machine in which some non-final state cannot reach a `final: true` state under
these rules is rejected when it is loaded
([§FS-rhei-states.1.3](rhei-states.spec.md#13-validation-rules)), and the same
question is asked again of each profile's narrowed state set
([§FS-rhei-states.8.2](rhei-states.spec.md#82-per-profile-validation)).

### 4.7. Callback Declaration

There are two valid ways to declare callbacks on transitions:

**1. Platform-prefixed inline identifiers.** The `on_leave`/`on_enter` value includes a platform prefix (`cli:`, `js:`, `py:`, `java:`) followed by the implementation reference. No separate `callbacks:` mapping is needed. Use this when the machine targets a single platform or when each transition has a single implementation.

```yaml
transitions:
  - from: pending
    to: running
    on_leave: "cli:bash hooks/validate.sh"   # A command for the platform's shell
    on_enter: "cli:./hooks/start.sh"
```

**2. Logical names with a `callbacks:` mapping.** The `on_leave`/`on_enter` values use platform-agnostic logical names. A top-level `callbacks:` section maps each logical name to platform-specific implementations ([§FS-rhei-transitions.4.8](rhei-transitions.spec.md#48-callback-mappings)). Use this when the same machine must work across multiple platforms.

```yaml
transitions:
  - from: pending
    to: active
    on_leave: prepare_activation   # Logical name, resolved via callbacks:

callbacks:
  cli:
    prepare_activation: bash ./handlers.sh prepare_activation
  nodejs:
    prepare_activation: ./handlers.js:prepareActivation
  python:
    prepare_activation: handlers:prepare_activation
```

Both models are valid, and one edge may name its `on_leave` one way and its `on_enter` the other. A value that starts with a platform prefix is prefixed and any other value is logical, so no value is both. A prefixed value is never looked up in `callbacks:`, even where the mapping has an entry of the same text.

Every callback platform receives the firing identity and ledger status defined
by [§FS-rhei-transitions.1.2](rhei-transitions.spec.md#12-firing-identity-and-callback-time-visibility).
The canonical JSON payload is delivered on stdin to a shipped `cli:` callback.
Its environment additionally contains `RHEI_TRANSITION_FIRING_ID` with the
same value as `transition.firingId` and
`RHEI_TRANSITION_LEDGER_STATUS=pending`, alongside the existing callback
variables. These are callback-only inputs: ordinary program-state subprocesses
do not receive them. Additive JSON fields can break consumers that reject
unknown properties; callback decoders must permit fields added by a compatible
Rhei release.

A `cli:` callback runs under the time bound its edge resolves
([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)); where the edge and the
machine declare none, it runs unbounded, as it always has.

Under `rhei run --strict-inputs` a transition that runs a callback is a check
point: the rhei's sealed inputs are compared with its seal before the callback
runs, and a refused callback leaves the exit unrouted
([§FS-rhei-seal.8.5](rhei-seal.spec.md#85-an-exit-found-after-drift)). The callback command stays opaque.

#### 4.7.1. What Rhei Runs

Rhei runs callbacks on one platform, `cli`: a command run in the platform's
shell ([§FS-rhei-programs.1.1](rhei-programs.spec.md#11-string-form)). It ships no host for `js:`, `py:` or `java:`.
So every `on_leave` and `on_enter` is resolved when the machine loads, and one
rhei could not run is refused there, naming the edge, the field and the value
([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)), rather than at the first transition that crosses the edge:

- `cli:<command>` runs `<command>`.
- A logical name runs the command its `callbacks.cli` entry gives, exactly as
  `cli:<command>` would: the same environment, stdin payload, working
  directory and time bound. A logical name with no `cli` entry is refused,
  whatever the other platforms map it to.
- A `js:`, `py:` or `java:` value is refused.

Failure messages and `rhei states` name a callback as declared, a logical name
included; the evidence record of a run carries the `cli:` value it resolved to
([§FS-rhei-evidence.6](rhei-evidence.spec.md#6-the-configuration-actually-consumed)).

### 4.8. Callback Mappings

The top-level `callbacks:` mapping gives each logical callback name its
implementation on each platform:

```yaml
callbacks:
  <platform>:
    <callback-name>: <implementation>
```

The platforms match `Environment.platform` values: `cli` (a command for the
platform's shell), `nodejs` (JavaScript/TypeScript via NAPI), `python` (Python
via PyO3) and `java` (Java via JNI). Another platform key, a `callbacks:` that
is not a mapping of mappings, or an entry that is not a string is refused when
the machine loads.

Rhei resolves a logical name through `cli` alone ([§FS-rhei-transitions.4.7.1](rhei-transitions.spec.md#471-what-rhei-runs)).
A `cli` entry is a command, the text that follows `cli:` in an inline value,
and never a reference. An empty entry is refused, and so is one written as a
prefixed value (`cli:bash sync.sh`) or as one word in the `<file>:<function>`
or `<class>::<method>` shape the other platforms use
(`./handlers.sh:prepare_activation`): the shell would look for a program of
that name. The `nodejs`, `python` and `java` entries are read and shown by
`rhei states` ([§FS-rhei-states-cmd.4](rhei-states-cmd.spec.md#4-text-output)), but nothing in rhei runs them.

### 4.9. Error Handling Configuration

```yaml
error_handling:
  on_enter_failure:
    - <action>              # Actions to take when on_enter callback fails
  on_leave_rejection:
    - <action>              # Actions to take when on_leave callback rejects
```

A callback that exceeds its `callback_timeout`
([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)) is an `on_enter`
failure or an `on_leave` rejection like any other, so whatever these actions do
for one applies to it unchanged. Today the only action executed is the claim
path's `transition_to` ([§FS-rhei-next.3.1](rhei-next.spec.md#31-behavior)).

### 4.10. Callback Time Bound

A machine author bounds how long one callback may hold a transition with
`callback_timeout`. Callbacks are the one subprocess on the transition path
that has no bound of its own otherwise, and `rhei transition` holds the plan's
writer lock through them ([§FS-rhei-transition-cmd.3](rhei-transition-cmd.spec.md#3-behavior)), so an unbounded callback
whose network call hangs holds every other writer on the plan for as long as it
hangs. The bound serves the requirement above that failed transitions be
reportable and recoverable: a hung callback becomes an ordinary, named failure.

```yaml
callback_timeout: 2m              # the machine's bound, for every edge without one

transitions:
  - from: human-gate
    to: opening
    description: Approved; open the pull request
    on_enter: "cli:bash scripts/lifecycle-sync.sh"
  - from: opening
    to: reviewing
    description: The pull request is open
    on_enter: "cli:bash scripts/slow-but-fine.sh"
    callback_timeout: 20m         # this edge's own bound wins over the machine's
```

**Where it is declared.** `callback_timeout` is a duration in the syntax
`agent_timeout` and `program_timeout` accept (`30s`, `5m`, `1h`, `2h30m`), and
it may be written at two levels: on a transition rule ([§FS-rhei-transitions.4.4](rhei-transitions.spec.md#44-transition-definition)) and at the
machine's root ([§FS-rhei-transitions.4.1](rhei-transitions.spec.md#41-root-level-fields)). The bound a callback runs under is resolved as the
firing edge's `callback_timeout`, then the machine's, then **no bound** — which
is the behaviour of a machine that declares neither. A redirected rule
(`nextState`) resolves its own callbacks' bound from that rule, then from the
machine. There is no per-state key, no `settings.json` default, no CLI flag,
and no built-in default: a callback is the machine author's code, and a number
nobody authored would bound it at a value nobody chose
([§REQ-bounded-neural-work.2](../requirements/bounded-neural-work.spec.md#2-bounded-by-default-refusing-nothing-that-runs-today)). A zero bound is refused, at either level, by
validation ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)).

**What it bounds.** The bound applies to each callback run separately: the
edge's `on_leave` gets the full bound, its `on_enter` gets the full bound, and
an `on_leave` that fans out once per model gets it once per model. It covers
the whole run — writing the transition context to the callback's stdin, waiting
for it to exit, and reading its stdout and stderr to their end — so a callback
that never reads a large payload, or that exits while a background child still
holds its output open, is bounded as well. After the process tree is stopped,
rhei waits a short drain window for the output pipes and then abandons them
with what they hold, so a descendant that escaped the tree and keeps a pipe
open cannot turn the bound back into a hang.

**How expiry stops the callback.** The callback is started as the root of its
own process tree, and expiry stops the whole tree, so the network client a
script started (`gh` under `bash`) goes with the script:

- On Linux and macOS the callback leads its own process group. Expiry sends
  `SIGTERM` to the group, waits a 10-second grace for it to exit, then sends
  `SIGKILL` to the group — the sequence `program_timeout` and `agent_timeout`
  use ([§FS-rhei-agents.7.3](rhei-agents.spec.md#73-timeout-behavior)). A callback that traps `SIGTERM` can clean up in
  the grace.
- On Windows the callback is assigned to a Job Object when it starts, and expiry
  terminates the job, which ends every process in it at once. Windows has no
  `SIGTERM` to ask with, so there is **no grace** there. This is the one
  platform difference in this behaviour, declared here as [§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity)
  requires.

**What expiry reports.** A timed-out callback is an ordinary failed callback
result, never an executor error, so it takes exactly the path a callback that
exits non-zero takes: an `on_enter` timeout rolls the state write back and
appends no ledger row ([§FS-rhei-transitions.1.2](rhei-transitions.spec.md#12-firing-identity-and-callback-time-visibility)), an `on_leave` timeout rejects
the transition before the state write, and `error_handling` applies as for any
other failure ([§FS-rhei-transitions.4.9](rhei-transitions.spec.md#49-error-handling-configuration)). The reason inside the existing frames names the bound as
authored:

```text
on_enter callback '<callback>' failed: exceeded callback_timeout <bound>; its process tree was stopped
on_leave callback '<callback>' rejected the transition: exceeded callback_timeout <bound>; its process tree was stopped
```

`<callback>` is the callback as declared (`cli:bash scripts/lifecycle-sync.sh`)
and `<bound>` the resolved `callback_timeout` exactly as written (`2m`).

**Which callbacks it reaches.** Only callbacks rhei runs as subprocesses, which
today are `cli:` callbacks. `js:`, `py:` and `java:` callbacks run inside their
host process, which rhei cannot stop, so the bound does not apply to them. With
`--no-callbacks` no callback runs and the bound never applies.

**What it is independent of.** `callback_timeout` is not `program_timeout`:
the callbacks of a program's exit-code edge run under `callback_timeout`, not
under the program's remaining time, and an expiry there fails the transition
without re-entering the program's own timeout path
([§FS-rhei-programs.7.2](rhei-programs.spec.md#72-callbacks)). Nor is it the edge's `timeout:`, which decides *when*
the engine fires an edge; `callback_timeout` bounds the callbacks of that
firing like any other. An engine-fired transition whose callback times out
fails the way one whose callback exits non-zero fails there: the task stays in
its source state and the run's log carries the message.

---

## 5. Examples

> The examples in this section focus on state definitions, transitions, and
> callback wiring. For readability they omit the top-level `profiles` and
> `node_policy` blocks required for a profiled machine. For legacy compatibility,
> see [§FS-rhei-states.1.1](rhei-states.spec.md#11-top-level-fields).
> See the [States Specification](rhei-states.spec.md#8-profiles) for the full
> profile and node-policy model and the
> [reference machine](states.yaml) for a complete example. Examples 1 and 7
> name callbacks by logical names they leave unmapped, and Examples 3 to 5 show
> `js:`, `py:` and `java:` callbacks for hosts rhei does not ship, so rhei
> refuses those machines ([§FS-rhei-transitions.4.7.1](rhei-transitions.spec.md#471-what-rhei-runs)).

### 5.1 Example 1: YAML State Machine Definition with Transitions

This extends the existing [`states.yaml`](states.yaml) format to include formal transitions and callbacks:

```yaml
# states-with-transitions.yaml
name: ci-pipeline-states
version: 2.0

states:
  draft:
    description: Task is being planned

  pending:
    description: Task ready to start

  in-progress:
    description: Task currently being worked on

  human-review:
    description: Awaiting human approval
    gating: true

  agent-review:
    description: Automated validation in progress

  completed:
    description: Task finished successfully
    final: true

  cancelled:
    description: Task abandoned
    final: true

# Explicit transition rules - any transition not listed here is FORBIDDEN.
# This includes callback redirects: a nextState override must correspond to
# a declared transition from the current state.
transitions:
  - from: draft
    to: pending
    description: Task planning is complete and ready for execution
    on_leave: validate_task_ready      # Called when leaving 'draft'
    on_enter: notify_task_pending      # Called when entering 'pending'

  - from: pending
    to: in-progress
    description: Work begins on the task
    on_leave: acquire_resources
    on_enter: start_work_timer

  - from: in-progress
    to: human-review
    description: Task requires human approval before completion
    on_leave: package_for_review
    on_enter: notify_reviewers

  - from: in-progress
    to: agent-review
    description: Task requires automated validation before completion
    on_leave: prepare_validation_context
    on_enter: run_automated_checks

  - from: human-review
    to: in-progress
    description: Reviewer requested changes, task returns to active work
    on_leave: collect_feedback
    on_enter: apply_review_changes

  - from: human-review
    to: completed
    description: Human reviewer approved the task
    on_leave: finalize_approval
    on_enter: record_completion

  - from: agent-review
    to: in-progress
    description: Automated checks found issues requiring fixes
    on_leave: report_validation_issues
    on_enter: apply_fixes

  - from: agent-review
    to: completed
    description: Automated validation passed successfully
    on_leave: archive_validation_results
    on_enter: record_completion

  # Any state can be cancelled (wildcard transition)
  - from: "*"
    to: cancelled
    description: Task is abandoned and will not be completed
    on_leave: cleanup_resources
    on_enter: log_cancellation

# Wildcard Semantics:
# - "*" matches any state EXCEPT final states (states with `final: true`)
# - Specific transitions take precedence over wildcard transitions
# - A transition from a final state is always forbidden, even with wildcards
```

---

### 5.2 Example 2: CLI Integration with Bash Functions

When using the CLI, callbacks map to bash functions that receive task context as JSON on stdin:

**states-cli.yaml:**
```yaml
name: cli-workflow
version: 1.0

states:
  pending:
    description: Task is waiting to be executed
  running:
    description: Script execution in progress
  completed:
    description: Task finished successfully
    final: true
  failed:
    description: Task execution failed
    final: true

transitions:
  - from: pending
    to: running
    on_leave: cli:validate_preconditions
    on_enter: cli:start_execution

  - from: running
    to: completed
    on_leave: cli:capture_outputs
    on_enter: cli:report_success

  - from: running
    to: failed
    on_leave: cli:capture_error_context
    on_enter: cli:report_failure
```

**workflow-handlers.sh:**
```bash
#!/usr/bin/env bash
# Handlers sourced by rhei-cli when executing transitions
#
# CLI Callback Contract:
# - Receive TransitionContext as JSON on stdin
# - Return TransitionResult as JSON on stdout (same format as other platforms)
# - Exit code 0 = callback executed successfully (check 'success' field for result)
# - Exit code non-zero = callback crashed (treated as rejection)

# Called when leaving 'pending' state
validate_preconditions() {
    local context
    context=$(cat)  # Read JSON from stdin

    task_id=$(echo "$context" | jq -r '.task.id')
    dependencies=$(echo "$context" | jq -r '.task.metadata.dependsOn[]')

    # Check all dependencies are completed
    for dep in $dependencies; do
        dep_state=$(echo "$context" | jq -r ".rhei.tasks[] | select(.id == \"$dep\") | .metadata.state")
        if [[ "$dep_state" != "completed" ]]; then
            # Return proper TransitionResult with success=false
            echo '{"success": false, "error": "Dependency not met: '$dep'"}'
            return 0  # Exit 0 because callback ran successfully; success=false rejects
        fi
    done

    echo '{"success": true, "data": {"message": "All preconditions met"}}'
    return 0
}

# Called when entering 'running' state
start_execution() {
    local context
    context=$(cat)

    task_id=$(echo "$context" | jq -r '.task.id')
    echo '{"success": true, "data": {"task_id": "'$task_id'", "timestamp": "'$(date -Iseconds)'"}}'
}

# Called when leaving 'running' to determine next state
capture_outputs() {
    local context
    context=$(cat)

    # Return next state based on exit code of the task
    exit_code=$(echo "$context" | jq -r '.execution.exit_code // 0')

    if [[ "$exit_code" -eq 0 ]]; then
        echo '{"success": true, "data": {"outputs": {}}}'
    else
        # Redirect to 'failed' state
        echo '{"success": true, "nextState": "failed", "data": {"errorCode": '$exit_code'}}'
    fi
}
```

**CLI invocation:**
```bash
# Execute a rhei with custom handlers
rhei-cli run examples/release-automation.rhei.md \
    --state-machine states-cli.yaml \
    --handlers ./workflow-handlers.sh
```

---

### 5.3 Example 3: JavaScript Integration via NAPI

JavaScript callbacks are registered as native functions and called synchronously during transitions:

**states-js.yaml:**
```yaml
name: nodejs-workflow
version: 1.0

states:
  idle:
  processing:
    description: Async operation in progress
  awaiting-confirmation:
    description: User confirmation required
  done:
    final: true

transitions:
  - from: idle
    to: processing
    on_leave: js:prepareProcessing
    on_enter: js:startAsyncWork

  - from: processing
    to: awaiting-confirmation
    on_leave: js:packageResults
    on_enter: js:promptUser

  - from: processing
    to: done
    on_leave: js:skipConfirmation
    on_enter: js:finalizeWorkflow

  - from: awaiting-confirmation
    to: done
    on_leave: js:validateConfirmation
    on_enter: js:finalizeWorkflow
```

**workflow.ts:**
```typescript
import { Rhei, TransitionContext, TransitionResult } from 'rhei-api';

// Initialize Rhei with state machine
const rhei = new Rhei({
  stateMachine: './states-js.yaml',
  rheiPath: './my-workflow.rhei.md'
});

function findTask(nodes, id) {
  for (const node of nodes) {
    if (node.id === id) return node;
    const nested = findTask(node.children, id);
    if (nested) return nested;
  }
  return undefined;
}

// Register transition handlers
rhei.onLeave('idle', 'processing', async (ctx: TransitionContext): Promise<TransitionResult> => {
  console.log(`Preparing task ${ctx.task.id} for processing...`);

  // Validate preconditions
  const allDepsComplete = ctx.task.metadata.dependsOn.every(depId => {
    const dep = findTask(ctx.rhei.tasks, depId);
    return dep?.metadata.state === 'done';
  });

  if (!allDepsComplete) {
    return {
      success: false,
      error: 'Dependencies not satisfied'
    };
  }

  return { success: true };
});

rhei.onEnter('processing', async (ctx: TransitionContext): Promise<TransitionResult> => {
  console.log(`Starting async work for task ${ctx.task.id}`);

  // Start background processing
  await startBackgroundJob(ctx.task);

  return {
    success: true,
    data: { jobId: generateJobId() }
  };
});

rhei.onLeave('processing', 'awaiting-confirmation', async (ctx: TransitionContext): Promise<TransitionResult> => {
  // Determine next state based on processing results
  const results = await getProcessingResults(ctx.task.id);

  if (results.requiresConfirmation) {
    return {
      success: true,
      nextState: 'awaiting-confirmation',
      data: { results }
    };
  }

  // Skip confirmation, go directly to done
  return {
    success: true,
    nextState: 'done',
    data: { results }
  };
});

// Execute the workflow
await rhei.run();
```

---

### 5.4 Example 4: Python Integration via PyO3

Python callbacks use decorators to register handlers:

**states-python.yaml:**
```yaml
name: ml-pipeline
version: 1.0

states:
  queued:
    description: Job is registered and waiting for processing
  preprocessing:
    description: Data preparation phase
  training:
    description: Model training in progress
  evaluating:
    description: Model evaluation phase
  deployed:
    description: Model deployed to production
    final: true
  failed:
    description: Pipeline execution failed
    final: true

transitions:
  - from: queued
    to: preprocessing
    on_leave: py:validate_dataset
    on_enter: py:start_preprocessing

  - from: preprocessing
    to: training
    on_leave: py:finalize_features
    on_enter: py:initialize_training

  - from: training
    to: evaluating
    on_leave: py:save_checkpoint
    on_enter: py:run_evaluation

  - from: evaluating
    to: deployed
    on_leave: py:validate_metrics
    on_enter: py:deploy_model

  - from: "*"
    to: failed
    on_leave: py:capture_failure
    on_enter: py:notify_failure
```

**ml_workflow.py:**
```python
from rhei import Rhei, on_leave, on_enter, TransitionContext, TransitionResult
from typing import Optional

rhei = Rhei(
    state_machine="./states-python.yaml",
    rhei_path="./ml-pipeline.rhei.md"
)

@rhei.on_leave("queued", "preprocessing")
def validate_dataset(ctx: TransitionContext) -> TransitionResult:
    """Validate dataset exists and is properly formatted."""
    task = ctx.task

    dataset_path = task.metadata.get("dataset_path")
    if not dataset_path or not Path(dataset_path).exists():
        return TransitionResult(
            success=False,
            error=f"Dataset not found: {dataset_path}"
        )

    # Validate schema
    if not validate_schema(dataset_path):
        return TransitionResult(
            success=False,
            error="Dataset schema validation failed"
        )

    return TransitionResult(success=True)


@rhei.on_enter("training")
def initialize_training(ctx: TransitionContext) -> TransitionResult:
    """Set up training environment and begin model training."""
    task = ctx.task

    # Initialize training configuration
    config = {
        "epochs": task.metadata.get("epochs", 100),
        "batch_size": task.metadata.get("batch_size", 32),
        "learning_rate": task.metadata.get("lr", 0.001),
    }

    # Start training job
    job_id = training_service.start(config)

    return TransitionResult(
        success=True,
        data={"job_id": job_id, "config": config}
    )


@rhei.on_leave("training", "evaluating")
def save_checkpoint(ctx: TransitionContext) -> TransitionResult:
    """Save model checkpoint and determine if evaluation should proceed."""
    task = ctx.task
    job_id = ctx.transition_data.get("job_id")

    # Get training metrics
    metrics = training_service.get_metrics(job_id)

    if metrics["loss"] > 10.0:  # Training diverged
        return TransitionResult(
            success=True,
            next_state="failed",  # Override: go to failed instead of evaluating
            error="Training diverged - loss too high"
        )

    # Save checkpoint
    checkpoint_path = save_model_checkpoint(job_id)

    return TransitionResult(
        success=True,
        data={"checkpoint": checkpoint_path, "metrics": metrics}
    )


@rhei.on_leave("evaluating", "deployed")
def validate_metrics(ctx: TransitionContext) -> TransitionResult:
    """Validate model meets deployment criteria."""
    metrics = ctx.transition_data.get("metrics", {})

    min_accuracy = 0.85
    if metrics.get("accuracy", 0) < min_accuracy:
        return TransitionResult(
            success=False,
            error=f"Accuracy {metrics.get('accuracy')} below threshold {min_accuracy}"
        )

    return TransitionResult(success=True)


if __name__ == "__main__":
    rhei.run()
```

---

### 5.5 Example 5: Java Integration via JNI

Java callbacks are resolved from fully qualified static method names declared by the state machine:

**states-java.yaml:**
```yaml
name: enterprise-workflow
version: 1.0

states:
  submitted:
    description: Workflow request received and awaiting validation
  validating:
    description: Business rule validation
  approved:
    description: Awaiting execution
  executing:
    description: Workflow execution in progress
  completed:
    description: Workflow finished successfully
    final: true
  rejected:
    description: Workflow request rejected by validation
    final: true

transitions:
  - from: submitted
    to: validating
    on_leave: java:com.example.workflow.WorkflowHandlers::prepareValidation
    on_enter: java:com.example.workflow.WorkflowHandlers::runValidation

  - from: validating
    to: approved
    on_leave: java:com.example.workflow.WorkflowHandlers::checkApprovalRules
    on_enter: java:com.example.workflow.WorkflowHandlers::notifyApprovers

  - from: validating
    to: rejected
    on_leave: java:com.example.workflow.WorkflowHandlers::documentRejection
    on_enter: java:com.example.workflow.WorkflowHandlers::notifyRejection

  - from: approved
    to: executing
    on_leave: java:com.example.workflow.WorkflowHandlers::acquireLocks
    on_enter: java:com.example.workflow.WorkflowHandlers::startExecution

  - from: executing
    to: completed
    on_leave: java:com.example.workflow.WorkflowHandlers::releaseLocks
    on_enter: java:com.example.workflow.WorkflowHandlers::recordCompletion
```

**WorkflowHandlers.java:**
```java
package com.example.workflow;

import io.rhei.TransitionContext;
import io.rhei.TransitionResult;

public class WorkflowHandlers {

    public static TransitionResult prepareValidation(TransitionContext ctx) {
        Task task = ctx.getTask();

        // Validate required fields
        if (task.getMetadata().get("requestor") == null) {
            return TransitionResult.failure("Missing required field: requestor");
        }

        return TransitionResult.success();
    }

    public static TransitionResult runValidation(TransitionContext ctx) {
        Task task = ctx.getTask();

        // Run business rules
        ValidationResult validation = BusinessRules.validate(task);

        if (!validation.isValid()) {
            // Trigger transition to rejected instead
            return TransitionResult.builder()
                .success(true)
                .nextState("rejected")
                .data("validation_errors", validation.getErrors())
                .build();
        }

        return TransitionResult.success()
            .withData("validation_id", validation.getId());
    }

    public static TransitionResult checkApprovalRules(TransitionContext ctx) {
        Task task = ctx.getTask();
        BigDecimal amount = task.getMetadata().getDecimal("amount");

        // Amounts over threshold need additional approval
        if (amount.compareTo(APPROVAL_THRESHOLD) > 0) {
            List<String> approvers = ApprovalService.getRequiredApprovers(amount);

            return TransitionResult.success()
                .withData("required_approvers", approvers)
                .withData("approval_level", "elevated");
        }

        return TransitionResult.success();
    }

    public static TransitionResult startExecution(TransitionContext ctx) {
        Task task = ctx.getTask();

        try {
            ExecutionJob job = ExecutionService.start(task);

            return TransitionResult.success()
                .withData("execution_id", job.getId())
                .withData("started_at", Instant.now());

        } catch (ExecutionException e) {
            return TransitionResult.failure(
                "Failed to start execution: " + e.getMessage()
            );
        }
    }
}
```

**Main.java:**
```java
import io.rhei.Rhei;
import io.rhei.RheiConfig;

public class Main {
    public static void main(String[] args) {
        RheiConfig config = RheiConfig.builder()
            .stateMachine("./states-java.yaml")
            .rheiPath("./enterprise-workflow.rhei.md")
            .build();

        Rhei rhei = new Rhei(config);
        rhei.run();
    }
}
```

---

### 5.6 Example 6: Rhei File Using State Transitions

A rhei file that would work with the state machine definitions above, saved as
`states.yaml` beside it:

**ci-pipeline.rhei.md:**
```markdown
# Rhei: Feature Branch CI Pipeline

## Overview
Automated CI pipeline for feature branch validation and deployment.

## Tasks

### Task 1: Code Analysis
**State:** pending

Run static analysis and linting on the feature branch.

#### Task 1.1: Run linters
**State:** pending
Execute ESLint, Prettier, and type checking.

#### Task 1.2: Security scan
**State:** pending
Run dependency vulnerability scanning.

### Task 2: Unit Tests
**State:** pending
**Prior:** Task 1

Execute unit test suite with coverage reporting.

#### Task 2.1: Run test suite
**State:** pending
Execute all unit tests with Jest.

#### Task 2.2: Generate coverage report
**State:** pending
Create coverage report and check thresholds.

### Task 3: Integration Tests
**State:** draft
**Prior:** Task 2

Run integration tests against staging services.

#### Task 3.1: Spin up test environment
**State:** draft
Deploy ephemeral test infrastructure.

#### Task 3.2: Execute integration suite
**State:** draft
Run API and E2E integration tests.

### Task 4: Human Review
**State:** draft
**Prior:** Task 3

Code review by team member before merge.

#### Task 4.1: Request review
**State:** draft
Assign reviewers and notify via Slack.

### Task 5: Deploy to Staging
**State:** draft
**Prior:** Task 4

Deploy approved changes to staging environment.

#### Task 5.1: Deploy artifacts
**State:** draft
Push built artifacts to staging.

#### Task 5.2: Smoke tests
**State:** draft
Run smoke test suite against staging.
```

---

### 5.7 Example 7: Error Handling and Recovery

Demonstrating how transitions handle errors and recovery:

**states-with-recovery.yaml:**
```yaml
name: resilient-workflow
version: 1.0

states:
  ready:
    description: Task is queued and waiting to start
  processing:
    description: Main work phase
  retrying:
    description: Automatic retry in progress
  manual-intervention:
    description: Human operator needed
    gating: true
  completed:
    description: Task finished successfully
    final: true
  abandoned:
    description: Task permanently abandoned after manual review
    final: true

transitions:
  - from: ready
    to: processing
    on_enter: start_processing
    max_retries: 0  # No automatic retry for initial transition

  - from: processing
    to: completed
    on_leave: validate_output
    on_enter: finalize

  - from: processing
    to: retrying
    on_leave: log_failure
    on_enter: schedule_retry
    retry_delay: 30s

  - from: retrying
    to: processing
    on_leave: check_retry_count
    on_enter: start_processing
    max_retries: 3

  - from: retrying
    to: manual-intervention
    on_leave: escalate
    on_enter: notify_operators
    condition: retryCount >= maxRetries

  - from: manual-intervention
    to: processing
    on_leave: operator_approved
    on_enter: start_processing

  - from: manual-intervention
    to: abandoned
    on_leave: document_abandonment
    on_enter: cleanup

# Error handling configuration
#
# Error Handling Lifecycle:
# 1. If on_leave callback rejects (success=false): task stays in current state, no further action
# 2. If on_leave callback redirects (success=true, nextState): redirect is validated, then on_enter runs
# 3. If on_enter callback fails: rollback to original state FIRST, then error_handling policy applies
# 4. Error handling policy determines what happens AFTER rollback (e.g., transition to 'retrying')
#
error_handling:
  # What happens when on_enter callback fails (after rollback to original state)
  on_enter_failure:
    - log_error
    - increment_retry_count
    - transition_to: retrying  # This is a NEW transition from the original state

  # What happens when on_leave callback rejects (success=false)
  on_leave_rejection:
    - log_rejection
    - remain_in_current_state
    - emit_event: transition_rejected
```

---

### 5.8 Example 8: Transition Validation Flow

```mermaid
sequenceDiagram
    participant User
    participant Rhei
    participant StateMachine
    participant OnLeaveCallback
    participant OnEnterCallback

    User->>Rhei: transition task to new_state
    Rhei->>StateMachine: validate transition allowed

    alt Transition not defined
        StateMachine-->>Rhei: TransitionForbiddenError
        Rhei-->>User: Error: transition not allowed
    else Transition defined
        StateMachine-->>Rhei: TransitionRule
        Rhei->>OnLeaveCallback: invoke with context

        alt Callback rejects with success=false
            OnLeaveCallback-->>Rhei: success=false, error message
            Rhei-->>User: Transition rejected + reason
        else Callback redirects with nextState
            OnLeaveCallback-->>Rhei: success=true, nextState=X
            Rhei->>StateMachine: validate redirect transition allowed
            alt Redirect not defined
                StateMachine-->>Rhei: TransitionForbiddenError
                Rhei-->>User: Error: redirect transition not allowed
            else Redirect defined
                Note over Rhei: Continue with redirected target
            end
        else Callback approves normally
            OnLeaveCallback-->>Rhei: success=true, optional data
        end

        Note over Rhei: Update task state to target BEFORE on_enter
        Rhei->>Rhei: update task state in rhei file
        Rhei->>OnEnterCallback: invoke with context, task shows new state

        alt Enter callback fails
            OnEnterCallback-->>Rhei: success=false, error
            Rhei->>Rhei: rollback task state to original
            Rhei->>Rhei: apply error_handling.on_enter_failure policy
            Rhei-->>User: Transition failed during enter
        else Enter callback succeeds
            OnEnterCallback-->>Rhei: success=true
            Rhei-->>User: Transition complete
        end
    end
```

**Key Semantics:**

1. **State Update Timing**: The task state is updated to the target state **before** `on_enter` is called. This means `on_enter` callbacks observe the task in its new state via `ctx.task.metadata.state`.

2. **Redirect Validation**: When `on_leave` returns `nextState`, Rhei validates that this redirect corresponds to a declared transition from the original state. Invalid redirects are rejected.

3. **Redirect Callback Execution**: When `on_leave` redirects via `nextState`, only the original `on_leave` callback executes. The redirected transition's `on_leave` is **not** invoked — the original `on_leave` already handled the leave logic. The `data` from the original `on_leave` result flows to the redirected target's `on_enter` via `transitionData`. The redirected transition's `on_enter` **is** invoked normally.

4. **Rollback on Enter Failure**: If `on_enter` fails, the state is rolled back to the original state, then the `error_handling.on_enter_failure` policy is applied.

5. **Rejection vs Redirect**:
   - `success: false` = rejection, task stays in current state
   - `success: true, nextState: X` = redirect to valid target X
   - `success: true` = proceed to originally requested target

---

### 5.9 Example 9: Multi-Language Callback Registration

Showing how the same state machine can work across platforms:

**universal-states.yaml:**
```yaml
name: cross-platform-workflow
version: 1.0

states:
  pending:
    description: Task is waiting to be picked up
  active:
    description: Work in progress
  review:
    description: Awaiting review
  done:
    description: Task finished successfully
    final: true

transitions:
  - from: pending
    to: active
    # Platform-agnostic callback names
    on_leave: prepare_activation
    on_enter: start_work

  - from: active
    to: review
    on_leave: package_for_review
    on_enter: request_review

  - from: review
    to: done
    on_leave: validate_approval
    on_enter: finalize

# Platform-specific callback mappings
#
# Platform identifiers (must match Environment.platform values):
# - cli: a command for the platform's shell, the one platform rhei runs
# - nodejs: JavaScript/TypeScript via NAPI (use 'js:' prefix in inline callbacks)
# - python: Python via PyO3 bindings (use 'py:' prefix in inline callbacks)
# - java: Java via JNI (use 'java:' prefix in inline callbacks)
#
callbacks:
  cli:
    prepare_activation: bash ./handlers.sh prepare_activation
    start_work: bash ./handlers.sh start_work
    package_for_review: bash ./handlers.sh package_for_review
    request_review: bash ./handlers.sh request_review
    validate_approval: bash ./handlers.sh validate_approval
    finalize: bash ./handlers.sh finalize

  nodejs:
    prepare_activation: ./handlers.js:prepareActivation
    start_work: ./handlers.js:startWork
    package_for_review: ./handlers.js:packageForReview
    request_review: ./handlers.js:requestReview
    validate_approval: ./handlers.js:validateApproval
    finalize: ./handlers.js:finalize

  python:
    prepare_activation: handlers:prepare_activation
    start_work: handlers:start_work
    package_for_review: handlers:package_for_review
    request_review: handlers:request_review
    validate_approval: handlers:validate_approval
    finalize: handlers:finalize

  java:
    prepare_activation: com.example.Handlers::prepareActivation
    start_work: com.example.Handlers::startWork
    package_for_review: com.example.Handlers::packageForReview
    request_review: com.example.Handlers::requestReview
    validate_approval: com.example.Handlers::validateApproval
    finalize: com.example.Handlers::finalize
```

---

## 6. Related Documentation

- [Plan Language Specification](rhei-plan-language.spec.md) — formal grammar and semantic constraints
- [States Specification](rhei-states.spec.md) — state machine format and default states
- [Agents Specification](rhei-agents.spec.md) — agent configuration, invocation, timeout, and log capture
- [Program States Specification](rhei-programs.spec.md) — deterministic program execution, exit-code transitions
- [Transition Callback Examples](rhei-callbacks.spec.md) — practical callback implementations across languages
- [How Rhei Is Used](rhei-usage.spec.md) — roles, coordination patterns, and agent workflows
- [State Machine Writer](rhei-state-machine-writer.spec.md) — designing custom state machines from project specs and teams
