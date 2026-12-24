# FS-rhei-memory: Mid-Term Memory

A Rhei project is the **mid-term memory** of the work it governs: longer-lived
than any agent session, shorter-lived than the repository's specs and code. It
holds what was decided, what was produced, what failed, and what is still open
— in plan files, result files, exports, briefs, logs, and the transition
ledger. [§GND-rhei-purpose](../grund.md#gnd-rhei-purpose-governed-agent-work) [§FS-rhei-usage.4](rhei-usage.spec.md#4-the-plan-as-shared-memory)

This document specifies how an invocation of a task **reads** that memory. Under
`rhei run` every invocation is cold: the agent knows nothing but its prompt. So
the prompt must *reconstitute* the memory — tell the agent where it stands,
what happened before it, what happened to it, and how to find anything the
prompt left out — and it must do so by a fixed algorithm, at a bounded cost in
tokens. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

This spec extends the prompt of [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition) with four sections. The
sections are graph- and runtime-level context, not configured in `states.yaml`,
and `rhei next` renders them for a manual worker exactly as `rhei run` does
([§FS-rhei-memory.5](rhei-memory.spec.md#5-surfaces)). It depends on:

- [§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification) for the task hierarchy, plan formats, and content sections
- [§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis) and [§AR-rhei-panta.5](../architecture/rhei-panta.spec.md#5-execution-root-and-per-rhei-runtime) for rheis, execution roots, and qualified ids
- [§FS-rhei-complete.3](rhei-complete.spec.md#3-result-file) for result files and the transition ledger
- [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition) for the prompt this spec extends, and [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming) for log paths
- [§FS-rhei-supervision.5](rhei-supervision.spec.md#5-prompt-composition) for the sections a supervisor already gets

## 1. Requirements

### 1.1. Everything Before Is Reachable

From any invocation, the agent can determine — without guessing, and without
help from anything outside the prompt and the files it names — for **every
task in the Panta** that is terminal when the prompt is composed: its qualified
id, its title, its final state, and its result. Tasks in the invocation's own
rhei are **listed, or reachable by the command a folded line or an
`### In Flight` progress row names** ([§FS-rhei-memory.3.2](rhei-memory.spec.md#32--plan-history)) — the row carries the pointer where
the subtree's open parent has no line of its own to fold into;
every transitive prior is listed; every
other rhei is reachable through the map in [§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions), which names each rhei's
execution root, so no terminal task in the project is unreachable from any
other. The ledger of each execution root ([§FS-rhei-complete.3.1](rhei-complete.spec.md#31-state-transition-ledger)) gives the
order in which they finished.

The own-rhei clause was **amended deliberately** to admit that second way, and
it is the only way this requirement is satisfied other than by a line in the
prompt. The reason is [§FS-rhei-memory.1.3](rhei-memory.spec.md#13-bounded-and-progressive): that point already pairs every cap with an overflow
line naming the **command or file** that holds the rest, so the specification
had already decided that a command is an acceptable holder of what the prompt
leaves out — [§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable) and [§FS-rhei-memory.1.3](rhei-memory.spec.md#13-bounded-and-progressive) simply did not agree. The 40-line cap made the
earlier clause false whenever a decomposed parent pushed the list past it
(step 4 of [§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history)), so the amendment widens an exception the spec admits rather than
opening a new one. A folded line ([§FS-rhei-memory.3.2](rhei-memory.spec.md#32--plan-history)) is therefore not an omission: it counts
every descendant it stands for and names the command that lists the next rung
down, which reaches the whole subtree one rung at a time ([§FS-rhei-memory.1.3](rhei-memory.spec.md#13-bounded-and-progressive)).

Reachability is navigation, not permission to read every payload. A task's
resolved `**Excludes:**` policy ([§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions)) may remove source bytes, but it never removes a task's
qualified id, title, state, relationships, result location, or the complete
project and execution-root map. An excluded result therefore remains findable
as a location even when its contents are not composed.

### 1.2. Composition Is Algorithmic

The prompt is a **pure function** of: the merged project graph, the `runtime/`
tree of every execution root, the resolved state machines, the resolved
settings, the invocation identity (task, state, visit count, execution
identity), the invocation's resolved exclusions, and the set of invocations of the current `rhei run` still in flight
when the prompt is composed (step 5 of [§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history)). Composition performs no summarization,
ranking, or selection beyond the rules written in [§FS-rhei-memory.4](rhei-memory.spec.md#4-composition-algorithm): a summary is a fixed
slice of a file, an order is a stated order, a cap is a stated number, and a
truncation leaves a stated overflow line. The same inputs produce the same
bytes. Nothing that varies per run — a run id, a timestamp, a pid — appears in
the prompt; those travel in the environment ([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)).

The in-flight set is the one input not derivable from disk: it is what the
scheduler happens to have spawned and not yet reaped. Under `--parallel 1` it
is empty or a single ticket and the prompt is reproducible; under
`--parallel > 1` it depends on scheduling, so `### In Flight` is not
reproducible there and a test must not pin its contents.

### 1.3. Bounded and Progressive

Every section is omitted when it has nothing to say, so a one-task plan under
the built-in machine gains a few lines, not a page. Every section that can
grow has a cap, and every cap is paired with an overflow line naming the
command or file that holds the rest. Detail is pasted once: a result already
pasted in full elsewhere in the prompt is referred to, not repeated. The prompt
gives the agent the map and the nearest detail; the agent fetches the rest.

## 2. The Store

The memory is almost entirely whatever the project already writes. This spec
adds exactly one store of its own — the last row below — because every other
row is written along an edge somebody declared, and a fact one ticket pays for
is most needed by a ticket that could not have known to declare it.

| Memory | Where | Written by |
|---|---|---|
| Intent, decomposition, progress notes | plan files: task bodies, `**Prior:**`, `**Consumes:**`/`**Provides:**` | plan writer, workers, supervisors |
| Plan-level context | content sections of the rhei (`index.rhei.md`, or the H2 sections before `## Tasks`) and of `index.panta.md` | plan writer |
| Outcome of a task | `runtime/results/<task-id>.md` ([§FS-rhei-complete.3.2](rhei-complete.spec.md#32-result-file-format)) | `rhei complete`, `rhei transition --result`, workers, the engine's failure routes |
| Order of events | `runtime/state-transitions.log` ([§FS-rhei-complete.3.1](rhei-complete.spec.md#31-state-transition-ledger)) | every transition |
| Published outputs | `runtime/exports/<task-id>/<name>.md` ([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)) | the producing task |
| Direction from above | `runtime/supervise/<task-id>[/<state>].md` ([§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)) | supervisors |
| Same-task state handoffs | declared `outputs:` of an earlier state ([§FS-rhei-states.3.2](rhei-states.spec.md#32-state-handoffs)) | the earlier state |
| Raw transcripts | `runtime/logs/task-…log` under the root `rhei run` was started from ([§FS-rhei-agents.8](rhei-agents.spec.md#8-log-capture)) | `rhei run` |
| A fact one ticket leaves for later tickets | `runtime/notes.md` at the **project** execution root ([§FS-rhei-note.3.1](rhei-note.spec.md#31-where-it-lives)) | any task, through `rhei note` and nothing else |

Each path is relative to the **execution root** of the rhei that owns the
task ([§AR-rhei-panta.5](../architecture/rhei-panta.spec.md#5-execution-root-and-per-rhei-runtime)): the workspace directory of a Directory Workspace rhei,
the project directory for single-file rheis. Transcripts are the exception:
one `rhei run` writes one log tree, under the root it was started from, so in a
Panta the transcripts of every member rhei sit together at the project root and
not under the member. A prompt therefore names that directory outright ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions))
rather than describing it as a path under something else. The note store is the
other exception, and for the opposite reason: it is one file for the whole
project, so a fact found in one rhei reaches a ticket in another ([§FS-rhei-note.3.1](rhei-note.spec.md#31-where-it-lives)).

## 3. The Sections

The four sections below join the prompt of [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition) in this order:
`## Position` directly after `## State:` and the personality, before
`## Instructions`; `## Plan History` and `## Previous Visits` after
`## Supervisor Brief`; and two sub-sections inside `## Rhei Commands`.
Orientation comes before the instructions so the instructions are read with
the goal in mind; the broader memory comes after the task's own inputs because
the inputs are what the task acts on and the history is what it acts *within*.
Every source payload named below is filtered before its file bytes are read;
the navigation-only fields remain as [§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable) requires.

### 3.1. `## Position`

Where this invocation sits in the project, top down. The complete shape below
is for an ordinary task; a supervising task stops before the two context
blocks, as specified after the example.

```
## Position

Panta: {panta-title} › rhei `{rhei-id}`: {rhei-title} › {Kind} {ancestor-id}: {title} [{state}] › …
› **{Kind} {task_id}: {title} [{state}]** ← this invocation (visit {visit_count})

### Siblings

- {Kind} {id}: {title} [{state}]
- {Kind} {id}: {title} [{state}] — {n} subtasks
- {Kind} {id}: {title} [{state}] — waits on this task — {n} subtasks

### Parent: {Kind} {parent-id}: {title}

    ```markdown
    {the parent's body}
    ```

### Rhei Context

    ```markdown
    {content sections of the owning rhei, verbatim}
    ```

### Project Context

    ```markdown
    {content sections of index.panta.md, verbatim}
    ```

### Project Notes

Facts earlier tickets left for whoever came next, newest first.

… {n} earlier notes not shown — read {store path}; a task's last record there is its live one
- [{task-id}] {entry}
- [{task-id}] {entry}
```

- The chain line names every ancestor, root first, each with its state. A
  root task's chain is the Panta and the rhei alone.
- `{Kind}` is the node's own kind, title-cased — `Task`, `Bug`, whatever the
  plan's `structure.nodeKinds` declares ([§FS-rhei-plan-language.3.7](rhei-plan-language.spec.md#37-node-kind-validity)) — the form
  `## Child Tasks` and `rhei list` already print. `{state}` is the machine's
  name for the state, with the `-<visit>` suffix a counted loop writes into
  `**State:**` dropped ([§FS-rhei-plan-language.3.2](rhei-plan-language.spec.md#32-state-validity)), so every state name in the
  prompt has one form.
- `### Siblings` renders only when the task has a parent: the parent's other
  children, in plan order. A sibling that lists this task in `**Prior:**` or
  consumes one of its exports carries ` — waits on this task`. A sibling that
  has descendants of its own carries a trailing ` — {n} subtasks`, after that
  marker where both apply: the set this section lists is the current level, and
  the suffix says where a level continues below it. A root task has
  no sibling list; `## Plan History` and `### In Flight` cover the rest of the
  rhei.
- `### Parent` pastes the nearest ancestor's body in full, fenced, unless that
  task source is excluded; in that case the heading identifies the parent and
  names its source location without reading or rendering the body. Higher
  ancestors contribute one line each to the chain and nothing more — a
  four-level tree does not paste four bodies. The parent's body is the memory
  that matters most to a leaf: it is where the decomposition was decided and
  where the acceptance for the whole subtree is written.
- A task is **supervising** for prompt composition exactly when its current
  normalized state declares `execute_on` ([§FS-rhei-supervision.1.1](rhei-supervision.spec.md#11-the-execute_on-field)). The role follows the
  state declaration, not the task's depth, whether it has children, or the
  event that selected the visit.
- For an ordinary, non-supervising task, `### Rhei Context` and `### Project
  Context` paste the content sections of the owning rhei and of the Panta
  manifest, verbatim and in authored order. These are the plan writer's
  standing notes, and until now only a worker that opened the file read them.
  A bare rhei with no Panta manifest has no `### Project Context`. Excluded
  source files contribute no payload; required current task and machine
  sources cannot reach composition because validation rejects that overlap.
- `### Project Notes` renders the live entries of the project note store
  ([§FS-rhei-note.3](rhei-note.spec.md#3-the-store)), newest first, for an ordinary task. It is a block of its own rather
  than an addition to `### Project Context`, because that section is the plan
  writer's content *verbatim*: folding agent-written entries into it would make
  a verbatim block no longer verbatim and leave one overflow line pointing at
  two sources. A bare rhei has no `### Project Context` but does get
  `### Project Notes` — its project is itself ([§FS-rhei-note.3.1](rhei-note.spec.md#31-where-it-lives)). The block is **omitted
  entirely** when the store composes nothing, so a project that never calls
  `rhei note` pays nothing for the capability. A task that excludes the store
  gets no block; the map still names the path, as [§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable) requires.
- For a supervising task, omit both context headings and their bodies, and
  `### Project Notes` with them — one rule for the context blocks and no new
  exception, so every supervisor prompt is unchanged. The
  rest of `## Position` is unchanged, and the prompt still carries the task's
  own content, child map, checkpoints, supervisor brief and declared inputs,
  previous-visit memory, and other applicable sections defined by
  [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition), [§FS-rhei-supervision.5](rhei-supervision.spec.md#5-prompt-composition), and this spec. `### Reading the rhei` ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)) names
  the owning rhei document, project root, the note store, and read-only
  navigation commands, so the full standing context remains directly reachable
  without its bytes being copied into every supervisory handoff.

### 3.2. `## Plan History`

What finished before this invocation **on the way from the plan's roots to it**,
one line per task, and one line for each whole subtree a listed task speaks for.

```
## Plan History

Finished work on the way from the plan's roots to this task, oldest first. Full text: `runtime/results/<id>.md` under the owning rhei's execution root; a folded subtree: `rhei list --parent <id>`.

- {Kind} {id}: {title} — {state} — {summary}
- {Kind} {id}: {title} — {state} — {summary} — {n} subtasks: {breakdown}
- {Kind} {id}: {title} — {state} — see above
- {Kind} {rhei}.{id}: {title} — {state} — {summary}   (rhei `{rhei}`, prior)
… {n} earlier tasks not shown — `rhei list --rhei {rhei-id} --terminal`

### In Flight

- {Kind} {id}: {title} [{state}] — {assignee}
- {Kind} {id}: {title} [{state}] — this run — {k} of {n} subtasks finished
- {Kind} {id}: {title} [{state}] — {k} of {n} subtasks finished

### Dependents

- {Kind} {id}: {title} [{state}] — prior
- {Kind} {id}: {title} [{state}] — consumes `{export}`
```

- The list covers the terminal tasks of the **owning rhei that are on this
  invocation's path** — the rhei's top-level tasks, and the children of this
  task and of each of its ancestors — and every **transitive prior** of this
  task in any rhei, including cancelled tasks: why something was not done is
  memory too. An off-path finished task contributes no line of its own; the
  listed ancestor above it counts it. The predicate is [§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history) step 1. Tasks
  outside the owning rhei carry a trailing `(rhei `<id>`, prior)`.
- **A listed task with descendants folds its subtree into its own line**, with
  the clause ` — {n} subtasks: {breakdown}`. `{n}` is every descendant at any
  depth; `{breakdown}` buckets **every** descendant by its normalized state
  name, so the numbers always sum to `{n}`, and a parent cancelled with children
  left pending reads `5 subtasks: 1 pending, 3 completed, 1 cancelled` rather
  than a line that does not add up. Buckets render in the order the resolved
  state machine declares those states, and a bucket with no members is omitted,
  so a custom terminal state appears under its own name. A task with no
  descendant renders no such clause, and its line is the shape it has always
  had. The preamble names the drill-down once — `rhei list --parent <id>` — so
  no folded line repeats it.
- `{summary}` is derived by the rule in [§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history), never written by a model. An
  excluded result is not opened and renders `payload excluded` while keeping
  the task, state, and result location visible. A task
  whose result is already pasted in full in this prompt — under `## Prior Task
  Results`, `## Child Task Results`, or `## Checkpoints` — shows `see above`
  instead.
- `### In Flight` lists every non-terminal task in the Panta, other than this
  one and other than its own ancestors, that carries an `**Assignee:**`, is
  spawned by the same `rhei run` pass, or **has at least one terminal
  descendant**: what other agents are touching right now, and which subtrees
  something has already happened in. A row whose task has any descendant
  carries ` — {k} of {n} subtasks finished`, appended after the assignee or
  `this run` where there is one and standing alone as the whole trailing column
  where there is neither — which is how an open off-path parent is accounted
  for once its finished children no longer have lines of their own. The clause
  renders even at `0 of {n}`: that a subtree exists and is untouched is worth a
  reader knowing. Omitted when there is no row.
- `### Dependents` lists every task in the Panta that names this task in
  `**Prior:**` or names one of its exports in `**Consumes:**`, with the
  relation. This is who reads what this task writes; omitted when there is
  none.

### 3.3. `## Previous Visits`

What already happened to this task — rendered only when the task has at least
one ledger line or a result file, i.e. never on a task's first invocation.

```
## Previous Visits

Trail for this task: {from} → {to} → … → {state} (this visit, visit {visit_count}).

Result entries so far:

    ```markdown
    {runtime/results/<task-id>.md}
    ```

Previous log: `runtime/logs/{log file of the previous visit of this state}`

Retrying this visit: attempt {n}. The previous attempt {ending}{unmet}. It did
not write what this visit still owes: {name} (`{path}`), … . Its transcript is
`{previous attempt log}`. Its edit broke the plan at `{file}:{line}` ({message}),
so the run reverted this task's text to what it was before that attempt; what
it wrote is in `{reverted-text file}`.
```

- The trail is the state sequence of this task's ledger lines, in order — the
  first line's `from`, then every line's `to` — with the state being entered
  marked as this visit (step 1 of [§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)). The engine has already written the line that
  moved the task here, so that state is annotated in place rather than
  repeated.
- The result file is pasted because it is where every earlier verdict on this
  task landed: a worker's `--result` message, and the engine's own entries when
  an earlier visit timed out or exited without its required outputs
  ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)). An agent retrying a state that stalled must know
  why it stalled. When the result is excluded, its path and the state trail
  remain but its contents are not read or pasted.
- `Previous log:` names the log file of the previous visit of this same state
  by the naming rule of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming), only if that file exists. The
  log is not pasted; it is a transcript, and the path is enough. It is keyed
  to `{visit_count}`, so only a counted state renders it: an uncounted state's
  re-entry has its own entry-numbered log but renders no `Previous log:` line.
- The retry paragraph is rendered only when *this visit* has already been
  spawned — when a spawn record for this invocation belongs to this visit
  ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)), found by the name this invocation itself
  is given, entry number included. It exists because a re-spawn that is handed the same
  prompt as the attempt it is recovering from will do the same thing again: the
  invocation has to be told that it is a retry, what ended the last attempt, and
  which file that attempt was obliged to write and did not.
- The owed clause names **every required artifact of this invocation's
  completion condition that is not on disk when the prompt is composed**, under
  the same names and in the same order as the missing-output warning of
  ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)) — so the clause and that warning are two
  renderings of one list rather than two answers to one question. It is omitted
  when there is none: a retry whose artifacts are all present is told that it is
  a retry and nothing about files, because naming no file beats naming a file
  that is there.
- The result path is named when the result is **one of** those unmet artifacts,
  and naming it there is the whole point — the built-in prompt already shows it
  as where a finished task's result is *read from*, which agents read as
  description rather than obligation. Naming it when it is already on disk is
  the same mistake in the other direction, and worse: `Result entries so far:`
  pastes that file's contents four lines above, so the paragraph refutes itself
  and the artifact actually missing appears in neither place.

### 3.4. `## Rhei Commands` Additions

Two fixed sub-sections follow the existing authority text and transition list.

```
### Reading the rhei

- This rhei: `{execution root}` — plan `{plan or index path}`, this task's file `{task file path}`
- Every rhei in this project and its execution root:
  - `{rhei-id}` — `{execution root}`
- Under each execution root: `runtime/results/<task-id>.md` (results),
  `runtime/exports/<task-id>/<name>.md` (exports), `runtime/supervise/<task-id>[/<state>].md` (briefs),
  `runtime/state-transitions.log` (order of events)
- Notes left for later tickets: `{project note store}` — append-only; a task's last record there is its live one
- Agent transcripts: `{logs directory of this run}`
- Read-only commands, always safe: `rhei list [--rhei <id>] [--terminal] [--has-prior <id>] [--parent <id>]`,
  `rhei render <plan> --format json --pretty`

### Leaving a trail

What you write is what the next agent and the human see.
- `runtime/results/<task-id>.md`: the first line is the one-line summary every later Plan History shows; detail below it.
- You may append progress paragraphs to your own task body — files touched, commands run, decisions made — and append child tasks under your own task. Do not edit `**State:**` lines or any other task's body.
- You may leave **one** note for later tickets anywhere in this project: `rhei note --task {qualified task id} "<fact>"`, at most 3 lines, for something the next ticket would otherwise rediscover. A second call replaces it: `runtime/notes.md` keeps every record, and a task's last record there is its live one. Spending it on `--restate <id>` or `--strike <id>` in place of the fact leaves you none of your own. Never edit `runtime/notes.md` by hand.
- Write progress as plain paragraphs or lists, never Markdown headings: a heading inside a task body declares a child task, so one such as `#### Notes` breaks the plan; the run reverts your task body to what it was before this attempt and spends the attempt.
```

`Reading the rhei` is the map that makes [§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable) true across rheis: it names
every execution root in the project, so the results of a rhei the prompt does
not list are one path away. A rhei whose execution root holds no plan document
— the synthetic `basin`, whose manifest is never authored ([§FS-rhei-panta.4](rhei-panta.spec.md#4-invisibility)) —
omits the `— plan …` clause and names this task's file alone. `Agent transcripts`
names the resolved `runtime/logs/` directory of this run — the one `Previous
log:` resolves against (§FS-rhei-memory.3.3) — because that tree belongs to the run and not to
a rhei ([§FS-rhei-memory.2](rhei-memory.spec.md#2-the-store)). Paths are rendered relative to the execution root named in the
prompt, or absolute when `RHEI_CHECKOUT_ROOT` differs from it, by the same rule
`{output.<name>.path}` follows ([§FS-rhei-states.4](rhei-states.spec.md#4-template-variables-in-instructions-and-personality)). `rhei next`, which exports
no checkout-root context, renders every such path absolute. `Notes left for
later tickets` names `runtime/notes.md` at the **project** execution root
([§FS-rhei-note.3.1](rhei-note.spec.md#31-where-it-lives)), the one memory path that is not under each execution root, which is
why it gets a line of its own rather than joining the list above; the line is
rendered whether or not the store exists yet, because a verb that creates it on
first write needs the path named before there is anything to read. It and the
trail bullet state the fold's step 2 beside the path, as the overflow line of
[§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering) does and for its reason.
`Leaving a trail`
describes artifacts and permitted edits; it says nothing about when to stop or
how completion is detected, which stay with the completion condition
([§FS-rhei-agents.3.1](rhei-agents.spec.md#31-completion-authority)). Its note bullet is the one write it permits outside the
task's own body, and it is permitted only through the verb: the slot, the line
bound, the duplicate refusal and the lock live there ([§FS-rhei-note](rhei-note.spec.md#fs-rhei-note-rhei-note)).
The bullet prints the whole command with `{qualified task id}` filled in: the id
`## Position` and the task heading carry. An agent has no `RHEI_TASK_ID` for the
verb to default to ([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)), so the bare `rhei note "<fact>"` would
exit `2` inside it ([§FS-rhei-note.1](rhei-note.spec.md#1-usage)). `--restate` and `--strike` take the
fact's place in that same command, `--task` included, which is why the bullet
names them as flags rather than as commands of their own.

On a fanned-out state ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)) each arm holds a slot of its own
([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)), and an arm told "a second call replaces it" with the same command
as its siblings would take a sibling's call for its own. Its note bullet
therefore names the arm's slot instead, `--arm` included:

```
- You may leave **one** note for later tickets anywhere in this project: `rhei note --task {qualified task id} --arm {identity} "<fact>"`, at most 3 lines, for something the next ticket would otherwise rediscover. This state fans out, so the slot is this arm's own: every other arm of this task has its own, and no other arm's call replaces yours. A second call by this arm replaces it: `runtime/notes.md` keeps every record, and an arm's last record there is its live one. Spending it on `--restate <id>` or `--strike <id>` in place of the fact leaves you none of your own. Never edit `runtime/notes.md` by hand.
```

`{identity}` is the identity this arm's result fragment is keyed by, computed by
the one rule that names the fragment ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)), so the slot an arm
is told to fill and the fragment it is told to write never disagree. The
`Notes left for later tickets` line states the fold's step 2 per writer, in the words of [§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering),
exactly when that overflow line does — this invocation is an arm, or the store holds a record an arm wrote — so a
prompt states one rule. A state that runs one invocation, a `program:` state included, renders its note bullet as
above byte for byte, and its map line too until an arm has written to the store.

`Leaving a trail`'s heading bullet says what a broken edit costs the agent that made it, and nothing more: the run
reverts that task's body and spends the attempt, and the other tasks keep going ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)),
so the agent is told the consequence that is actually its own. A supervising state under `rhei run`
renders a variant of the edit bullet ([§FS-rhei-supervisor-rewrite.13](rhei-supervisor-rewrite.spec.md#13-the-prompt)); every other worker's text stays as above.
The map is never filtered by exclusions. A listed path may therefore identify
an excluded source; `## Exclusions` in the agent prompt states the applicable
guarantee and prevents the map from being mistaken for permission.

## 4. Composition Algorithm

Given an invocation `I = (task, state, visit_count, identity)`:

### 4.1. Inputs

1. `G` — the merged project graph in plan order ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency));
   for a bare rhei, its implicit Panta ([§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis)).
2. For every rhei `R` in `G`: its execution root `root(R)` and, under it, the
   ledger `L(R)` and the `runtime/` tree.
3. The owning rhei `R₀ = rhei(task)`.
4. The `runtime/` directory of the invoking run — the one it writes `logs/`
   under ([§FS-rhei-agents.8](rhei-agents.spec.md#8-log-capture)), which is the root the run was started from and
   need not be `root(R₀)`.
5. `X` — the task's exclusions resolved against its effective checkout, every
   owning-rhei execution root, and the authored project graph immediately
   before composition ([§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions)).
6. `N` — the bytes of the project note store, `runtime/notes.md` at the
   **project** execution root ([§FS-rhei-note.3.1](rhei-note.spec.md#31-where-it-lives)), or nothing when the file does not exist.
   Input 2 enumerates each *rhei's* execution root, which does not reach the
   project root in a Panta whose members are all directory workspaces, so the
   store is named as an input of its own.

Before opening any candidate payload in [§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)–[§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits) or the prompt sections owned
by [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition), compare its logical and canonical source to `X`. Omit an exact file match or a descendant of an
excluded directory. This check precedes reading, summarizing, truncating,
fencing, or rendering. It covers exports, prior/child/current results, history,
parent and project context, checkpoints, briefs, state handoffs, and previous
visits. Required invocation inputs have already been rejected on overlap; they
are never silently omitted here.

### 4.2. Position

1. `chain` = ancestors of `task` from the root down; render each as
   `<Kind> <id>: <title> [<state>]`, joined by ` › `, prefixed by the Panta
   title and `rhei <R₀>: <title>`.
2. If `task` has a parent `P`: `siblings` = children of `P` in plan order
   minus `task`; cap 30, overflow line
   `… {n} more — rhei list --parent <P>`. Mark a sibling `— waits on this task`
   when `task ∈ Prior(sibling)` or `Consumes(sibling)` names an export of
   `task`, and append `— {n} subtasks` where the sibling has `n > 0`
   descendants at any depth — the set, the cap and the overflow line are
   unchanged; only the line gains that suffix. Paste `body(P)`, fenced ([§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering)); cap 200 lines, overflow line
   `… truncated; read <task file path of P>`.
3. If the normalized `state(task)` declares `execute_on`, render neither
   `### Rhei Context` nor `### Project Context`. Otherwise, `### Rhei Context`
   = the content sections of `R₀`'s index (or the H2 sections before `## Tasks`
   of its single-file plan), verbatim, in authored order; `### Project Context`
   = the content sections of `index.panta.md`. Each rendered context is capped
   at 1000 lines with the overflow line `… truncated; read <path>`. Omit either
   when empty.
4. If the normalized `state(task)` declares `execute_on`, or `N` is empty or
   excluded, render no `### Project Notes`. Otherwise fold `N` into the live
   entries and render them after `### Project Context`:
   1. Read `N` top to bottom. **File position is write order.**
   2. For each writer — a task, or one arm `<task-id>@<identity>` of a
      fanned-out task ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)) — keep only its **last** record; every
      earlier record by that writer is superseded. This is how a second note by
      one writer replaces its first — by the fold, not by rewriting the file —
      and why one arm's note never supersedes a sibling arm's.
   3. Apply the surviving records in file position order. A `strikes` record
      removes the named writer's entry from the composed list; a `restates`
      record moves it to the restating record's own position. A bare task id
      names the task's own entry and no arm's. A record naming a writer with
      no live entry at that point is **inert**.
   4. Render what is left **newest first** — descending file position — as
      `- [<writer>] <entry>`, with the cap and overflow line of
      [§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering). Omit the
      whole block when nothing is left.
   A record composition cannot parse against the grammar of [§FS-rhei-note.3.2](rhei-note.spec.md#32-the-record-grammar) is
   **skipped**, not fatal: a prompt must compose. One consequence follows from
   step 2 rather than from a rule of its own — a task that strikes an entry and
   later records a note of its own supersedes its own strike along with
   everything else it wrote, and the struck entry comes back.

### 4.3. Plan History

1. `own` = every terminal task `T` of `R₀` that is **on the path** of this
   invocation. `T` is on the path when either `T` is a top-level task of `R₀`'s
   plan, or the parent of `T` is `task` or an ancestor of `task`. Excluded:
   `task` itself; every ancestor of `task`, since `## Position` already names
   each one with its state and pastes the nearest one's body ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)); and every
   descendant of `task` already rendered under `## Child Task Results` or
   `## Checkpoints`. Membership is a predicate on `T` rather than a walk, so a
   task on the path that belongs to another rhei contributes no line and prunes
   nothing: its own children are still candidates, and it is itself reached
   through the map of [§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions) and through `priors` where it is one. Order:
   unchanged — by the position in `L(R₀)` of each task's last line entering a
   terminal state; tasks with no ledger line (imported plans) come first, in
   plan order.

   A listed `T` with `n > 0` descendants at any depth renders the fold clause of
   [§FS-rhei-memory.3.2](rhei-memory.spec.md#32--plan-history): `— {n} subtasks: {breakdown}`, where `{breakdown}` buckets all `n`
   descendants by the normalized state name [§FS-rhei-memory.3.1](rhei-memory.spec.md#31--position) defines, in the resolved
   machine's declaration order, omitting empty buckets. `n` is the size of the
   subtree rather than a selection from it: every descendant counts, whatever
   its state and whatever rhei owns it, and whether or not it also keeps a line
   of its own under step 2. A count is navigation, so it is unaffected by
   `X`: no fold clause opens a file, and an excluded subtree is still counted in
   full ([§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable), [§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions)).
2. `priors` = the transitive closure of `Prior(task)` minus `own`, in plan
   order, each tagged `(rhei <R>, prior)`.
3. When `T`'s result source is excluded, do not open it and render `payload
   excluded`; otherwise `summary(T)` = the first non-blank line of the **last** `## Result` entry
   of `runtime/results/<T>.md` under `root(rhei(T))`, excluding the heading
   line, cut to the first 120 characters followed by `…` — characters, not
   display columns; `(no result)` when the file is missing or empty. An entry
   opens with a plain `## Result` heading or with the `## Result — <identity>`
   a fanned-out fold writes ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)); the last of either kind is
   the standing verdict. A heading inside a fenced code block is **not** an
   entry: a file that quotes a verdict is showing one, not casting it
   ([§FS-rhei-plan-language.3.6](rhei-plan-language.spec.md#36-link-integrity)). If `T`'s result is pasted in full elsewhere
   in this prompt, `see above` replaces the summary. When that file does not
   exist and `T`'s body carries a `> **Result:**` block, the file **that block
   links**, resolved against `root(rhei(T))`, is read instead
   ([§FS-rhei-plan-language.3.8](rhei-plan-language.spec.md#38-result-block-consistency)) — a plan finished before ids were qualified
   keeps its account under the rhei-local name, and `(no result)` printed
   under a body that shows the link is a false statement. Nothing else is
   consulted.
4. Cap: 40 lines. Entries in `priors` are never dropped; entries in `own` are
   dropped **oldest first** until the cap holds, and the overflow line
   `… {n} earlier tasks not shown — rhei list --rhei <R₀> --terminal` is
   emitted once, first.
5. `### In Flight` = non-terminal tasks of `G` other than `task` and other than
   every ancestor of `task`, that carry an `**Assignee:**`, were spawned by the
   current `rhei run` pass, or have at least one terminal descendant. Plan
   order; cap 20, and when more than 20 qualify, rows admitted only by a
   terminal descendant are dropped first, so a row naming a real agent is never
   pushed out by one reporting progress; overflow
   `… {n} more — rhei list --non-terminal`, unchanged. The trailing column is
   the `**Assignee:**` value, or the literal `this run` for a ticket this pass
   spawned — `rhei run` claims by spawning and writes no assignee, so the
   pass's own set is the only witness for its workers; a row whose task has any
   descendant appends `— {k} of {n} subtasks finished`, where `n` counts every
   descendant and `k` those in a terminal state, and where there is neither an
   assignee nor `this run` that clause is the whole trailing column.
6. `### Dependents` = tasks of `G` with `task ∈ Prior(·)` or consuming an
   export of `task`; plan order; each with `— prior` and/or
   `— consumes <export>`; cap 30, overflow
   `… {n} more — rhei list --has-prior <task>`.
7. Omit `## Plan History` entirely when `own ∪ priors` is empty and neither
   sub-section renders. The preamble introduces the list, so it is emitted only
   when the list has at least one entry: with nothing finished but somebody
   working or waiting, `### In Flight` and `### Dependents` render under a bare
   `## Plan History`.

### 4.4. Previous Visits

1. `trail` = the state sequence of `L(R₀)`'s lines for `task`: the first
   line's `from`, then each line's `to`. Render when `trail` is non-empty or
   `runtime/results/<task>.md` exists; otherwise omit the section. If the last
   state of `trail` equals `state`, annotate that last state with
   ` (this visit, visit <visit_count>)`; otherwise append
   ` → <state> (this visit, visit <visit_count>)`. A self-loop leaves the state
   in `trail` twice and both stay: the second is the previous visit, not this
   one.
   The ledger retains state-only navigation and is not filtered.
2. If the current result source is excluded, keep its path but do not open it;
   otherwise paste `runtime/results/<task>.md`, fenced; cap 100 lines, keeping the
   **last** 100 with the overflow line `… earlier entries omitted; read <path>`
   first. The legacy fallback of step 3 of [§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history) applies here too, and `<path>` names
   whichever file was read.
3. `prev_log` = the log named by the spawn record ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) of
   `(task, state, identity, visit_count − 1)` — the last thing that actually
   ran there, whichever attempt of that visit it was — falling back to that
   visit's unsuffixed log file where no record answers, which is what a runtime
   written before records existed has. Emit the `Previous log:` line only when
   the named file is on disk. `prev_log` stays keyed to `visit_count − 1`, never
   to the entry number, so an uncounted state — `visit_count` 1 on every entry —
   renders no `Previous log:` line on a re-entry.
4. `retry` = the spawn record of this invocation's own name, `(task, state,
   identity, number)`, where `number` is the one §FS-rhei-agents.8.1 gives this
   spawn — `visit_count` for a counted state, the entry number for an uncounted
   one — when one exists **and** it belongs to this visit: its `moves` equals the number of
   moves the ticket has made, i.e. the ticket has not left the state since that
   spawn. Render the retry paragraph from it — `attempt` + 1 as `{n}`, its
   `ending` and `code` as `{ending}`, its `log` as `{previous attempt log}`. A
   record from an earlier visit is not a retry and renders nothing: re-entering
   a state is a fresh start, not a second attempt.
   `{ending}` is the sentence of the `Re-spawning` line
   ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)), word for word, so the operator and the retry
   read one ending: the record's `ending` before its `code`, and a record with
   no `code` is `ended without an exit code (a signal ended it)`, never
   `exited 0`. `{unmet}` is ` without meeting this state's completion
   condition` when the record is `exited` with code `0` **and** `owed`
   (item 5) is non-empty, and empty otherwise. The paragraph claims the
   condition unmet only where the owed clause beside it names what is unmet,
   from the same reading, so the two cannot disagree:

   ```
   The previous attempt exited 0 without meeting this state's completion condition. It did not write what this visit still owes: issue (`runtime/triage/plan.1.issue.md`).
   The previous attempt exited 0. Its transcript is `runtime/logs/task-plan.1-publishing.log`.
   The previous attempt ended without an exit code (a signal ended it). It did not write what this visit still owes: issue (`runtime/triage/plan.1.issue.md`).
   The previous attempt ended without an exit code (a signal ended it). Its transcript is `runtime/logs/task-plan.1-publishing.log`.
   ```
5. `owed` = the required artifacts of *this* invocation's completion condition
   that are not on disk when the prompt is composed, computed as
   ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)) computes it for one resolved invocation:
   `state`'s declared `outputs:`, resolved for this invocation's identity and
   `visit_count`, in declaration order and each judged by whether its resolved
   path exists; followed by the ticket's result under the name `result`, where
   some edge declared out of `state` by name reaches a `final: true` state and
   this invocation's result file ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)) has no content. That
   terminal-edge question is the one `## Result` already asks, asked once and
   answered for both, so the obligation that section states and the obligation
   this clause reports cannot disagree. A fanned-out invocation is told about
   its own fragment and its own declared paths; a sibling identity's are not
   its business.
6. Render `owed` as ` It did not write what this visit still owes: ` followed
   by one entry per element, comma-separated in the order of item 5, and a
   closing `.`. An entry is the artifact's name, then its path in backticks in
   parentheses — the entry of the missing-output warning of
   ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)), with the path spelled for a prompt:

   ```
   issue (`runtime/triage/plan.1.issue.md`), result (`runtime/results/plan.1.md`)
   ```

   A path is spelled by ([§FS-rhei-agents.4.1](rhei-agents.spec.md#41-paths-in-the-prompt)), the rule the transcript
   path beside it follows, so the two cannot read against different bases. A
   path that still carries an unresolved `{...}` template keeps the warning's
   own marker — the one answer the warning prints, decided from the authored
   relative path and never from its root ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)) — inside the
   parentheses and after the path:

   ```
   issue (`runtime/triage/{reviewer}.issue.md`, unresolved template)
   ```

   A template is not a path that was checked, and the clause may not present
   one as though it were.

   Omit the whole clause, and the space before it, when `owed` is empty. The
   precedent is the clause's own: it was already omitted on a state no terminal
   edge leaves, which is one case of nothing being owed rather than a rule of
   its own.
7. `reverted` = the revert the `retry` record carries, when the previous
   attempt's edit broke the plan and the run restored the task's region
   ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). Render it as the paragraph's last sentence, after the
   transcript: ` Its edit broke the plan at `{file}:{line}` ({message}), so the
   run reverted this task's text to what it was before that attempt; what it
   wrote is in `{reverted-text file}`.` — the location, the loader's message and
   the file the warning of [§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan) names, read from the record and
   spelled by ([§FS-rhei-agents.4.1](rhei-agents.spec.md#41-paths-in-the-prompt)) like the transcript path. A retry is told
   where its predecessor's text went because the revert took legitimate child tasks with it, and
   the retry is the one that can add them again. Omit the sentence, and the space before it, when
   the record carries no revert; a supervisor's put-back has its own ([§FS-rhei-supervisor-rewrite.10](rhei-supervisor-rewrite.spec.md#10-what-the-operator-and-the-retry-read)).

   ```
   The previous attempt exited 0. Its transcript is `runtime/logs/task-ws.1-cover.log`. Its edit broke the plan at `tasks/01-cover.md:6` (Malformed node heading: expected '### <Kind> <id>: <title>'), so the run reverted this task's text to what it was before that attempt; what it wrote is in `runtime/logs/task-ws.1-cover.reverted.md`.
   ```

### 4.5. Fencing and Rendering

1. Every pasted body is fenced with a backtick run one longer than the longest
   run it contains, so a pasted `## Result` never becomes a prompt heading
   ([§FS-rhei-supervision.5.1](rhei-supervision.spec.md#51-the-supervisors-prompt)). `## Prior Task Results`, `## Consumed Exports`,
   and the handoff sections adopt the same fence.
2. Ids are **qualified** everywhere ([§FS-rhei-panta.6.3](rhei-panta.spec.md#63-completion-and-rollup)) — the form
   `rhei list` prints and `rhei transition` accepts.
3. Truncation is by whole lines, never mid-line, and the overflow line is a
   literal of this spec so tests can match it.
4. Caps are the numbers in this section. A settings surface may later override
   a cap with another number; it cannot introduce selection by relevance, and
   a cap of `0` removes the section rather than the overflow line.
5. `### Project Notes` is capped at **24 lines** of entries, with the overflow
   line `… {n} earlier notes not shown — read <store path>; a task's last
   record there is its live one` emitted **first**, as one line, where `{n}`
   counts the live entries the cap dropped. That file also keeps every
   superseded record unmarked ([§FS-rhei-note.3.4](rhei-note.spec.md#34-nothing-rewrites-it)), so the line states the fold's
   step 2 ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)) that tells a live entry from one it replaced. When
   this invocation is a fan-out arm or the store holds a record an arm wrote — one
   gate, which the map line of [§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions) shares — the line states it per writer: `each
   writer's last record there is its live one, each fan-out arm a writer apart
   from its task`. One entry is bounded at
   **3 lines** at write time ([§FS-rhei-note.4](rhei-note.spec.md#4-refusals)); the block's cap is on lines rather than on
   entries because an entry cap alone does not bound the line cost. 24 is
   smaller than every other cap here except `### Siblings`, because this is the
   only block an agent rather than a plan writer fills: a 40-ticket rhei at
   three spawns each reads at most 2,880 lines of notes.

## 5. Surfaces

- `rhei run` composes the sections for every spawned agent, in every mode. The
  shared `## Position` renderer applies the role rule of [§FS-rhei-memory.3.1](rhei-memory.spec.md#31--position) and [§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position).
- `rhei next` text output renders the same sections in the same order after
  the instructions, as it does for the supervision sections today
  ([§FS-rhei-supervision.3.4](rhei-supervision.spec.md#34-manual-workers)); JSON output carries each as a string field named
  after the section: `position`, `plan_history`, `previous_visits`,
  `navigation`. It uses that same role-aware `## Position` renderer, so a
  supervising task omits inline rhei and project context — and
  `### Project Notes` — on both surfaces, and an ordinary task keeps all
  three on both. Two differences follow from what that
  surface prints:
  - `rhei next` renders no `## Rhei Commands`, so the two sub-sections of [§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)
    would arrive with no `##` parent. On this surface they are wrapped in
    `## Rhei Navigation`; the JSON field stays `navigation`.
  - `rhei next` pastes neither `## Prior Task Results` nor `## Child Task
    Results`, so `see above` would point at nothing: a task whose result is
    pasted only under those sections shows its real summary here instead.
    `## Checkpoints` is rendered on both surfaces and counts on both.
- `rhei run --dry-run` keeps its `<prompt...>` placeholder ([§FS-rhei-agents.9](rhei-agents.spec.md#9-dry-run-output)).
  There is no command yet that prints the full composed prompt without
  claiming a ticket; claim-mode `rhei next` output ([§FS-rhei-next.3.2](rhei-next.spec.md#32-output-claim-mode)) is the
  way to see it today, and a dry-run form is tracked on the roadmap.

## 6. Examples

### 6.1. A Flat Subtree, Two Levels Deep

In the supervised-delivery example, the second invocation of
`deliver.fix-1` in state `fix`, after round-1 reviews finished and the first
`fix` visit timed out. Every task of that plan is a leaf, so no line folds and
the path set is the whole finished list:

```
## Position

Panta: Rhei › rhei `delivery`: Supervised delivery › Task delivery.deliver: Deliver subtree supervision [supervising]
› **Task delivery.deliver.fix-1: Fix round 1 [fix]** ← this invocation (visit 2)

### Siblings

- Task delivery.deliver.implement: Implement docs/functional-spec/rhei-supervision.spec.md [completed]
- Task delivery.deliver.review-1: Code review round 1 [completed]
- Task delivery.deliver.pm-1: Product review round 1 [completed]
- Task delivery.deliver.review-2: Code review round 2 [review] — waits on this task
…

### Project Notes

Facts earlier tickets left for whoever came next, newest first.

- [delivery.deliver.review-1] The checkpoint fixture needs `maxLevels: 3`; without it the subtree never loads and the failure reads as a missing state.
- [delivery.deliver.implement] Three concurrent cargo builds under /tmp fill the root disk; build under ~/ag/tmp with --target-dir.

## Plan History

Finished work on the way from the plan's roots to this task, oldest first. Full text: `runtime/results/<id>.md` under the owning rhei's execution root; a folded subtree: `rhei list --parent <id>`.

- Task delivery.deliver.implement: Implement … — completed — Landed execute_on, hold/release, checkpoints; 41 tests
- Task delivery.deliver.review-1: Code review round 1 — completed — see above
- Task delivery.deliver.pm-1: Product review round 1 — completed — see above

### Dependents

- Task delivery.deliver.review-2: Code review round 2 [review] — prior, consumes `resolutions`
- Task delivery.deliver.pm-2: Product review round 2 [pm-review] — prior, consumes `resolutions`

## Previous Visits

Trail for this task: pending → fix → fix (this visit, visit 2).

Result entries so far:

    ```markdown
    ## Result

    agent timed out in state 'fix' after 30m
    ```

Previous log: `runtime/logs/task-delivery.deliver.fix-1-fix.log`
```

The two reviews are `see above` because they are this task's direct priors and
already pasted in full under `## Prior Task Results`; the agent pays for each
result once. The two notes are `review-1`'s and `implement`'s one entry each,
newest first, and they would reach a ticket in another rhei of this project
just as they reach this one — that is the whole of what the store is for. The
supervising parent, `delivery.deliver`, gets none of the three blocks.

### 6.2. A Depth-3 Invocation Under a Finished Subtree

The case the path rule and the fold exist for. A release plan four roots wide and
three deep; the invocation is `release.ship.gate.test`, at depth 3 under the
second root. Ledger order of the finishes: `audit.scan`, `audit.triage`,
`audit`, `announce.draft`, `ship.notes`, `archive.pack`, `ship.gate.lint`.

```text
Task release.audit: Audit the dependencies [completed]
  Task release.audit.scan: Scan the lockfile [completed]
  Task release.audit.triage: Triage the findings [cancelled]
Task release.ship: Ship 2.0 [pending]
  Task release.ship.notes: Write the notes [completed]
  Task release.ship.gate: Clear the gate [pending]
    Task release.ship.gate.lint: Run the linter [completed]
    Task release.ship.gate.test: Run the suite [pending]       <- this invocation
    Task release.ship.gate.perf: Run the benchmarks [pending]  Assignee: bob
      Task release.ship.gate.perf.micro: Microbenchmarks [pending]
      Task release.ship.gate.perf.macro: End-to-end timings [pending]
Task release.announce: Announce it [pending]                   Assignee: alice
  Task release.announce.draft: Draft the post [completed]
  Task release.announce.send: Send it [pending]
Task release.archive: Archive the artifacts [pending]
  Task release.archive.pack: Pack the binaries [completed]
  Task release.archive.upload: Upload them [pending]
```

```
## Position

Panta: Rhei › rhei `release`: Release 2.0 › Task release.ship: Ship 2.0 [pending] › Task release.ship.gate: Clear the gate [pending]
› **Task release.ship.gate.test: Run the suite [pending]** ← this invocation (visit 1)

### Siblings

- Task release.ship.gate.lint: Run the linter [completed]
- Task release.ship.gate.perf: Run the benchmarks [pending] — 2 subtasks
…

## Plan History

Finished work on the way from the plan's roots to this task, oldest first. Full text: `runtime/results/<id>.md` under the owning rhei's execution root; a folded subtree: `rhei list --parent <id>`.

- Task release.audit: Audit the dependencies — completed — Lockfile clean after two pins moved. — 2 subtasks: 1 completed, 1 cancelled
- Task release.ship.notes: Write the notes — completed — Notes at docs/changelog.md under 2.0.
- Task release.ship.gate.lint: Run the linter — completed — Clean; two allow attributes removed.

### In Flight

- Task release.ship.gate.perf: Run the benchmarks [pending] — bob — 0 of 2 subtasks finished
- Task release.announce: Announce it [pending] — alice — 1 of 2 subtasks finished
- Task release.archive: Archive the artifacts [pending] — 1 of 2 subtasks finished
```

The `…` stands for the parent body and the two context blocks of [§FS-rhei-memory.3.1](rhei-memory.spec.md#31--position), which
this example does not pin; every other line above is the exact bytes.

Read the three sections against each other and the rule is visible:

- **Three history lines where the earlier rule gave seven.** The path is the
  root tasks, then the children of `ship` and of `ship.gate` — the two
  ancestors. `audit.scan`, `audit.triage`, `announce.draft` and `archive.pack`
  are off the path and get no line; `ship.gate.perf` and `announce.send` never
  finished.
- **The fold says where the four went.** `audit`'s own line carries
  `2 subtasks: 1 completed, 1 cancelled`, so the cancelled `audit.triage` is
  accounted for by state even though its reason is now a number, and the
  preamble names `rhei list --parent release.audit` as the way to its text. The
  two leaf lines carry no clause and are byte-identical to what they would have
  been before.
- **`### In Flight` carries the open subtrees.** `archive` qualifies on a
  terminal descendant alone, with no assignee, so its count is the whole
  trailing column; `announce` and `ship.gate.perf` have assignees and append to
  them. `ship.gate.perf` renders `0 of 2` because the subtree exists, which is
  the honest report of two children nobody has started.
- **The reader's ancestors appear once, in `## Position`.** `ship` and
  `ship.gate` are non-terminal with terminal descendants, so the bare predicate
  would admit both to `### In Flight`; step 5 excludes them, because the chain
  line already names each with its state and the nearest one's body is pasted in
  full.
