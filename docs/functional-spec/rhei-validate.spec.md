# FS-rhei-validate: `rhei validate`

Validate a Rhei plan or Directory Workspace against the Rhei plan language,
the resolved state machine, project settings, and runtime context checks. The
command is read-only and exists to make execution predictable before a worker
or orchestrator mutates plan state. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

## 1. Usage

```bash
rhei validate [RHEI_PLAN_OR_WORKSPACE]
rhei validate --watch [RHEI_PLAN_OR_WORKSPACE]
rhei --state-machine <PATH> validate [RHEI_PLAN_OR_WORKSPACE]
```

`<RHEI_PLAN_OR_WORKSPACE>` may be a single `.rhei.md` file, a Directory
Workspace root, or a Panta project directory; omitted, the target is resolved
by walking up from the current directory ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)). When a workspace
root is passed, validation loads `index.rhei.md` and the workspace task files.
A project target validates the whole merged graph.

### 1.1. Why there is no `--rhei`

Unlike `rhei list`, `rhei run`, and `rhei reset`, `rhei validate` takes no
`--rhei` narrowing flag. Narrowing those commands selects *tickets to act on*,
which is well defined. Narrowing validation would have to select *diagnostics
to report*, and a project's diagnostics are not partitioned by rhei: the state
machine, merged settings, link bases, and cross-rhei `**Prior:**` resolution
are all project-wide, and a load failure in one rhei is what stops the others
from resolving. A flag that filtered the reported subset would hide real
errors behind an apparently narrower green — the opposite of what validation
is for. Validate the project; the diagnostics name their own rhei.

### 1.2. Explicit workspace task-file targets

An explicitly supplied existing file discovered by a Directory Workspace's
task-file rules ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency)) is refused as a task file unless it parses as a
complete Single-File Plan. A directly addressed complete plan retains its plan
role even inside `tasks/` ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)); discovery alone does not override that role.
The distinction follows the plan parser, including its fence and frontmatter
rules, rather than header text or filename heuristics. For a task file,
`rhei validate` must refuse at the input boundary with a nonzero exit, before
standalone parse diagnostics or filesystem failures can misdiagnose it. The message names the
supplied file and identifies it as a task file of its owning Directory
Workspace, naming that workspace's `index.rhei.md`.

Help gives a runnable `rhei validate <path-to-index.rhei.md>` command targeting
the actual owning manifest from the invocation directory. Paths containing
spaces are quoted for the platform's shell. A supplied `--state-machine` is
retained from either legal flag position, with its invocation-relative spelling
([§FS-rhei-errors.1.2.1](rhei-errors.spec.md#121-the-target-a-help-names)). The refusal must not claim that
the existing file is missing, suggest checking its spelling, or recommend
adding a `# Rhei:` header or `## Tasks` section to the valid task file.

Relative, `./`-prefixed, and absolute spellings have the same refusal semantics;
rendered path spellings need not be identical. This includes recursively
discovered task files and workspaces that are Panta project members. The
correction retains normal workspace/project validation scope.

Membership follows task-file discovery, including its hidden-path exclusions;
being beneath a workspace alone does not make a file a workspace task file.
Supported Single-File Plans, including complete plans inside the discovered
task-file set, and direct workspace directory or index targets retain their
existing behavior.

#### 1.2.1. Complete plans do not depend on unrelated task discovery

Validation of an explicitly addressed complete Single-File Plan must not
require reading unrelated workspace task directories. An unrelated task-file
discovery failure, such as an unreadable sibling directory, must not prevent
validation of that plan, whether it is inside the discovered task-file set or
under a hidden path excluded from discovery. This holds for relative,
`./`-prefixed, and absolute spellings and preserves the parser-based role
distinction above. Workspace validation still reports task-discovery failures;
task-file refusal still follows the shared discovery rules.

## 2. Options

| Flag | Required | Default | Description |
|------|----------|---------|-------------|
| `--watch` | No | false | Re-run validation when the plan or resolved states file changes |
| `--state-machine <PATH>` | No | built-in/default discovery | Global option selecting an explicit states YAML file |

## 3. State Machine Resolution

Validation uses the state-machine resolution order defined in the
[Plan Language Specification](rhei-plan-language.spec.md#13-state-machine-resolution):
explicit `--state-machine <PATH>` first, then the `states.yaml` in each rhei's
own execution root, then the project root's `states.yaml`, then the built-in
`rhei` machine. No document names a machine: a `**States:**` line is a parse
error naming its line
([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)).

## 4. Behavior

1. Load and parse the plan. Single-file validation and Directory Workspace task
   file validation collect every recoverable parse error before returning so
   users can fix related issues in one pass. Workspace index parse errors remain
   fail-fast because later task-file diagnostics may depend on index structure.
   A workspace task file's metadata-only frontmatter block
   ([§FS-rhei-plan-language.1.4](rhei-plan-language.spec.md#14-directory-workspace-metadata)) is checked in this same pass; its diagnostics
   are [§FS-rhei-validate.4.4](rhei-validate.spec.md#44-workspace-task-file-metadata-diagnostics).
2. Resolve the state machine and validate plan semantics, including state
   values, task ids, dependencies, node policy, terminal and gating states,
   counted-loop syntax, artifact contracts, and task read exclusions. A
   dependency cycle is reported as [§FS-rhei-plan-language.3.3](rhei-plan-language.spec.md#33-acyclic-dependencies) says.
   [§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification) [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification)

   Machine validation refuses a `callback_timeout` that is not a duration in
   the `agent_timeout` syntax, or that is zero, at either level it may be
   written — the machine's root or a transition rule — naming the field, where
   it was written (the machine, or the edge `<from> -> <to>`), and the value as
   authored. It warns, without refusing, about a transition rule that declares
   a `callback_timeout` but neither an `on_leave` nor an `on_enter` for it to
   bound, naming the edge: such a bound changes nothing at runtime, so it is
   reported rather than made an error.
   [§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)

   Machine validation refuses an `on_leave` or `on_enter` that rhei could not
   run, naming the edge `<from> -> <to>`, the field and the value as authored:
   a `js:`, `py:` or `java:` value, and a logical name that `callbacks.cli`
   does not map. It refuses a `callbacks:` mapping of another shape, and a
   `cli` entry that is empty or is a reference rather than a command, naming
   the entry. Each would otherwise pass here and fail at the first transition
   that runs it.
   [§FS-rhei-transitions.4.7.1](rhei-transitions.spec.md#471-what-rhei-runs) [§FS-rhei-transitions.4.8](rhei-transitions.spec.md#48-callback-mappings)

   Validation reads the project's retirement record, `metadata.retiredTickets`
   ([§FS-rhei-remove.5.1](rhei-remove.spec.md#51-where-it-is-recorded)), and refuses three things about it, each naming the
   key: a value that is not a retirement map — the key is reserved, so a
   pre-existing author value under it is an error rather than a record; a live
   ticket whose project-qualified id is retired, which is how a hand-written
   section that resurrects a removed ticket is caught; and a live ticket whose
   `budgetTicketId` is the one a retired record kept, which would rebind a
   retired budget identity ([§FS-rhei-budgets.5.2.1](rhei-budgets.spec.md#521-one-identity-one-live-ticket)). [§FS-rhei-remove.5.2](rhei-remove.spec.md#52-what-a-retired-id-forbids)
3. Load merged global and project settings, then validate referenced agents,
   models, MCP servers, skills, and snapshot settings used by the state
   machine. For each execution that uses static agent and mode selection,
   validation resolves the effective pair and rejects a selected mode that the
   selected agent's non-empty `modes` map does not declare. This check follows
   the same precedence and selector-bypass rules as execution, so it does not
   reject a shadowed settings fallback or speculate about a mode when no agent
   is effective. [§FS-rhei-agents.1.4.1](rhei-agents.spec.md#141-mode-resolution-order) [§FS-rhei-snapshots](rhei-snapshots.spec.md#fs-rhei-snapshots-rhei-session-snapshots-specification)

   Each task's `**MCP servers:**` and `**Skills:**` ids are resolved against
   the same merged registries, once per task and whatever states it passes
   through. An id with no entry is an error naming the task, the field and the
   id. A state that will withhold the entry changes nothing here.
   [§FS-rhei-task-tooling.6](rhei-task-tooling.spec.md#6-validation)

   Validation also resolves each non-gating, non-final state's effective agent
   invocations and rejects one that resolves to no finite `agent_timeout`
   through the four-level chain, naming the state and the agent
   ([§FS-rhei-agents.3.2.2](rhei-agents.spec.md#322-timeout-requirement)). It resolves through the same function execution
   spawns through, per task identity, so a `**Target:**` override is judged as
   it would be spawned and a fan-out is judged member by member; and it honors
   execution's own exemption, so `rhei run --no-agent`, which resolves no agent
   invocation, resolves nothing to reject. `rhei validate` itself judges the
   plan as it would run with agents. Like the mode check, this is a statically
   decidable property of the effective agent binding, so it is decided here
   rather than at the spawn that consumes it.
4. Validate snapshot plan context and report orphaned snapshot diagnostics as
   warnings when a snapshot cache exists, presented as
   [§FS-rhei-validate.4.7](rhei-validate.spec.md#47-orphaned-snapshots-when-a-project-member-is-named).
   [§FS-rhei-snapshot-operations](rhei-snapshot-operations.spec.md#fs-rhei-snapshot-operations-rhei-snapshot-operations-specification)
5. Report every ticket that reached a successful terminal state while one of
   its `**Prior:**` dependencies is still unsatisfied as a **warning** naming
   the ticket and each blocking prior with its state. Such a plan contradicts
   the dependency semantics it declares, and no other surface reveals it: a
   terminal ticket drops out of `rhei list --blocked` and out of readiness
   entirely, so the plan reads as healthy. The condition is reachable through
   the deliberate `rhei transition` escape hatch
   ([§FS-rhei-transition-cmd.3](rhei-transition-cmd.spec.md#3-behavior)), by editing a `**Prior:**` onto an
   already-completed ticket, and by a prior that was later cancelled — all
   legitimate authoring moves. It is therefore a warning, never an error:
   validation must surface the inconsistency without making an existing plan
   unloadable.

   The same holds one step earlier. A ticket that is **not yet terminal**
   whose `**Prior:**` names an existing ticket in a **cancellation** state
   ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)) can never become ready: that prior never satisfies
   it, and it is final. Validation reports it as a **warning**, one per
   ticket, naming the ticket, each cancelled prior with its state, and the two
   remedies — re-point the `**Prior:**` (and any `**Consumes:**` naming that
   prior) at a completed step, or cancel the ticket:

   ```text
   warning: Task plan.4 waits on Task plan.3 (cancelled), Task plan.2 (cancelled), cancelled priors that can never satisfy it: re-point its **Prior:** (and any **Consumes:** naming them) at a completed step, or cancel Task plan.4.
   ```

   Cancellation is judged under the machine of the rhei that owns the prior
   ([§FS-rhei-panta.6.1](rhei-panta.spec.md#61-readiness-and-rhei-next)), so a custom `role: cancellation` state counts and an
   ordinary terminal named `dropped` does not. A ticket that is itself
   cancelled is not warned about — it waits on nothing — and neither is one
   whose prior is merely open, which may yet finish. A ticket already in a
   successful terminal state keeps the warning above and gets no second one.
   It is a warning rather than an error for the reason above: a supervisor
   appending a round behind one it cancelled is a legitimate move that
   produces a fixable plan, and validation exists to say so while the author
   is still writing, not to make the plan unloadable. Without it the plan
   validated clean and the first sign of the dead end was a run that halted
   at once.
6. When at least one task in the loaded graph declares `**Consumes:**`, add
   exactly one graph-level warning, regardless of how many tasks or references
   consume exports:

   ```text
   **Consumes:** declares export data-flow for prompt injection, not filesystem visibility. Workers can read undeclared sibling exports under runtime/exports/. For a blind round, schedule participants concurrently and brief them not to inspect sibling exports; neither measure enforces blindness once an export exists.
   ```

   The warning is advisory: it does not change plan validity, export
   resolution, readiness, or the filesystem a worker can read
   ([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)). Its advice to schedule a round concurrently
   cannot be followed when the plan's file layout makes `rhei run` drop
   `--parallel` to 1; that case gets its own warning,
   [§FS-rhei-validate.4.5](rhei-validate.spec.md#45-a-layout-that-serializes-a-concurrent-state), and this text stays as it is.
7. Report each bound in force as a **warning**, one line per dimension, with
   its effective value, its value source, and — when the active ceiling
   clamped a higher request — the machine or the project as the limiting source
   ([§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued)). Every plan resolves all four settings
   keys — the three bounds in force plus the `invocation_lifetime_max` ceiling
   nothing consumes — so every successful validation reports all four lines; a
   machine that has configured nothing reports `built_in` four times. What is
   counted here is the lines reported, not the dimensions in force
   ([§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys)). The spend bound is reported like the
   three counts, as the bare number its settings key takes
   ([§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys)). Asking for more than the machine allows is **never**
   an error here — the report says the plan asked and the machine limited, and
   validation still succeeds ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)).

   Where the machine delegated a count ceiling to the project
   (`defaults.clamp_projects: false`), the four lines are followed by one
   ceiling line per delegated key and one policy line, in the words of
   [§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued). A machine that delegated nothing prints neither.

   Validation resolves and reports these bounds; it never locks, appends, or
   debits the account ([§FS-rhei-budgets.6.3](rhei-budgets.spec.md#63-what-never-debits)).

   It then warns, once per price book, about every targeted provider/model pair
   that book cannot price ([§FS-rhei-validate.4.6](rhei-validate.spec.md#46-a-targeted-model-the-price-book-cannot-price)).
8. Exit non-zero when any validation error remains. Warnings do not make the
   command fail.

`rhei validate` does not acquire task locks, run callbacks, spawn agents,
spawn programs, create runtime files, or rewrite the plan.

For each `**Excludes:**` entry, validation applies
[§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions) and rejects:

- malformed kinds or paths, root escapes, and symlink escapes;
- a task or export reference that does not resolve in the authored graph;
- duplicate logical, canonical-alias, or contained targets;
- an exact, canonical-alias, or ancestor-directory overlap with a consumed
  export, the current task source, the active state-machine source, or a
  required state input or handoff; and
- an excluded task that can enter a named snapshot-inheritance state.

Resolution uses declared exports rather than runtime file existence, so an
unwritten future export is valid. Diagnostics name the task, authored entry,
resolved target when available, and the conflicting declaration. Readable-root
support is not a validation precondition: a profile with no `deny_read`
adapter is valid and receives composition-only enforcement.

### 4.1. Unresolved `**Prior:**` references

A `**Prior:**` that resolves to no ticket is reported under **the id the author
wrote**. A dotted reference whose leading segment names no rhei is kept
unqualified at load precisely so this error can quote the source
([§AR-rhei-panta.3](../architecture/rhei-panta.spec.md#3-identity-and-id-namespacing)); reporting it under a citing-rhei prefix would name an id
that appears in no file and cannot be searched for.

Such a reference is ambiguous — a mistyped rhei name or a mistyped rhei-local
hierarchical id — so the message rules out both readings: it names the missing
rhei with the project's rhei ids, and states that the citing rhei has no ticket
under that id either.

A correction is offered only when it is actionable. The leading segment is
matched against the project's rhei ids within a small edit distance, and the
resulting id is suggested only when it **resolves to an existing ticket other
than the citing task**. A suggestion that does not resolve trades one dead end
for another, and one that names the citing task proposes a self-dependency.
Names shorter than three characters yield no suggestion at all: below that
length every id is within one edit of every other, so a near miss carries no
signal.

A prior under a *known* rhei is an ordinary missing ticket and is reported
without further explanation — unless the project retired that id. A
`**Prior:**` naming a retired ticket ([§FS-rhei-remove.5.1](rhei-remove.spec.md#51-where-it-is-recorded)) is reported as a
dependency on a **retired** ticket, naming `metadata.retiredTickets`, not as a
missing one: the id was real and was removed on purpose, so the remedy is to
drop or re-point the dependency, never to look for a typo.

### 4.2. Diagnostic parity across scopes

A parse error must read the same whether the plan was reached directly
(`rhei validate plans/auth.rhei.md`) or through its project (`rhei validate`
inside a Panta project). Both forms report **every** recoverable problem in the
offending file, not just the first, and both render the file path relative to
the invocation directory when that is shorter than the absolute path. Whichever
spelling is selected, the complete path is emitted on one physical diagnostic
line even when it is longer than the renderer's wrap width; `/`, `\`, and `-`
inside a path are not line-break opportunities.

Parity matters most for the errors that cascade. A task field authored in a
content section with no task heading above it fails as *"Metadata field appears
outside a task"*, whichever field it is ([§FS-rhei-plan-language.1.1.1](rhei-plan-language.spec.md#111-task-metadata-above-the-tasks-section)), and
where no `## Tasks` chapter follows, only the structural *"Tasks section must
be the final `##` chapter"* diagnostic — which recovery reaches last — explains
the mistake. Reporting one error per file would hide it behind the symptom, in
the invocation form `rhei init` steers new authors toward ([§FS-rhei-init](rhei-init.spec.md#fs-rhei-init-rhei-init)).
A task heading authored above `## Tasks` does not cascade: whichever task field
opens its metadata block, both scopes report it once, at the heading, naming
`## Tasks` and the edit ([§FS-rhei-errors.1.7](rhei-errors.spec.md#17-a-task-heading-above--tasks)), with no separate problem for its
fields or the missing section, and still report every independent fault in the
file.

The project loader still stops at the first failing rhei entry: a project whose
second rhei also fails reports the first one, and the next run reports the next.
Completeness is promised *within* a file, not across a project.

### 4.3. Task export diagnostics

Validation enforces the declaration relationships of
[§FS-rhei-plan-language.3.12.1](rhei-plan-language.spec.md#3121-declaration-integrity) without reading export files. A consumed producer
must exist, must directly appear in the consumer's `**Prior:**`, and must
declare the named export. Self- and ancestor-consumption receive their own
errors. A missing-export error lists every export that the resolved producer
does declare, including an explicit empty list, so a typo can be repaired from
one diagnostic.

When the producer and declared export are otherwise valid and only the direct
edge is absent, the error names both the consumer and producer and ends with
the copyable `help: rhei migrate export-priors TARGET` action specified by
[§FS-rhei-migrate.5](rhei-migrate.spec.md#5-recovery-sequence). Validation does not add the edge. This applies equally to
newly authored and already-laid unversioned plans, and watch mode never invokes
migration in response to a file event.

One authored mistake produces one primary error for a consumed reference. A
missing producer already reported through the same unresolved `**Prior:**` is
not reported again through `**Consumes:**`. A missing producer named only by
`**Consumes:**` gets one missing-producer error and no derivative missing-edge
error. A producer the project retired is reported as a retired producer under
the same suppression rules, in the words of [§FS-rhei-validate.4.1](rhei-validate.spec.md#41-unresolved-prior-references). Self- or ancestor-consumption gets its specific error without pairing or
direct-edge follow-ons. These suppressions do not hide independent errors on
other references.

Unused `**Provides:**` entries produce no diagnostic. Duplicate provided names
and duplicate consumed references remain parse errors. The successful-terminal
consumer warning in [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) remains the sole coherence warning when a direct
producer is non-terminal; export validation does not add a second warning for
the same ordering contradiction. The graph-level `**Consumes:**` visibility
advisory in [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) remains present independently of export-integrity diagnostics.

### 4.4. Workspace task-file metadata diagnostics

A workspace task file may open with a metadata-only frontmatter block
([§FS-rhei-plan-language.1.4](rhei-plan-language.spec.md#14-directory-workspace-metadata)). Six things can be wrong with one, and each is
reported by name rather than passed over: before that format was specified the
block was accepted and then discarded, which is the one outcome none of these
messages may return to. The first four are detectable inside a single file and
are therefore **parse** errors, carrying the task file's own line and a code
frame, collected with every other recoverable parse error of step 1. The last
two are detectable only at the merge and at the load, and are therefore **load**
errors.

| # | What is wrong | Class | What the message names |
|---|---------------|-------|------------------------|
| 1 | `structure` as a top-level key | parse | that `structure` is a plan-wide setting and belongs in `index.rhei.md`, which carries it for every task file ([§FS-rhei-authoring.3.3](rhei-authoring.spec.md#33-depth-and-node-kinds)) |
| 2 | any other top-level key, or a key under `metadata` other than `tasks` | parse | the key at the depth it was written, and that a task file's frontmatter carries only `metadata.tasks.<id>` for the tasks it defines |
| 3 | a `metadata.tasks` key that does not stand for exactly one task this file defines: an id it does not define, or one id spelled twice | parse | the id, and for a foreign id both places the entry may go — the file that defines that task, or `index.rhei.md`; for a repeated id, that two spellings of it are one task |
| 4 | malformed YAML inside the block | parse | the task file's own line |
| 5 | the same key set for one task in both `index.rhei.md` and a task file | load | **both** files and the key, and that a task file's metadata and the index's entry for one task are disjoint by key, so the fix is to keep that key in one of them |
| 6 | a frontmatter block in a `basin/` ticket file | load | the file, and `index.panta.md` as where basin ticket metadata lives ([§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis)) |

Rows 1 and 2 are one check with two messages: `structure` is a top-level key
like any other and earns its own wording only because it is the one plan-wide
key an author plausibly writes into the wrong file. Row 2 reaches one level
down as well — `metadata.taks` is the same mistake as a stray top-level key and
is named the same way, because a key under `metadata` that is not `tasks` would
otherwise be the one thing still accepted and discarded. Row 3 is file-local by
necessity — a parser reading one file does not know which file defines the id
that entry names — and it reads each key by the text the file spells rather
than by the scalar that text resolves to, so `1.10` names task `1.10` and a key
no id can be read out of at all, such as `true`, names no task rather than
being stepped past ([§FS-rhei-plan-language.1.4](rhei-plan-language.spec.md#14-directory-workspace-metadata)).

Both classes fail the load, so `validate`, `render`, `next`, `run`,
`transition`, `complete` and `reset` all refuse and report; a partial graph
cannot decide readiness ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)). `rhei list` remains the one
exception it already is — it skips what it cannot load, warns naming the file
and the error, and lists every other rhei — so a mistake here stops a run, and
the answer to "what can I still see" is the answer a malformed heading already
gets.

A parse error in the **task body** of a file that carries a block still reports
that file's own line number, with or without `structure` declared in the index.
The block changes what the loader reads before the body; it must not change
where the loader says a problem is.

### 4.5. A layout that serializes a concurrent state

`rhei run --parallel N` falls back to sequential execution when every
top-level ticket of the run lives in one plan file and there is more than one
of them ([§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei)). That is a fact about the plan's files, decided
before any task runs, and a `concurrent: true` state
([§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification)) is the author's statement that its tasks should overlap.
Validation therefore reports the contradiction before the run instead of
leaving it to one line of the run's log.

Validation **warns** when both hold:

1. the plan meets the fallback condition of [§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei), judged by the
   same rule `rhei run` applies: only top-level tickets count toward a file,
   every one of them lives in one plan file, and there are at least two; and
2. a state that is `concurrent: true` in the machine governing its tasks
   holds two or more tasks, counted by the tasks' current `**State:**`.

One warning per such state, naming the state and the shared plan file
relative to the plan root, saying that `rhei run` drops `--parallel` to 1 and
that giving a top-level ticket a file of its own avoids it:

```text
warning: state 'propose' is concurrent, but every top-level ticket is in tasks/01-ticket.md, so rhei run drops --parallel to 1; give a top-level ticket a file of its own
```

It is silent when the top-level tickets span two or more files, when a single
top-level ticket holds every concurrent task as its subtasks (that plan
already runs in parallel, [§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei)), and when no concurrent state
holds two tasks. It is a warning, never an error: the fallback is correct
behaviour, the plan is valid, and the exit code is unchanged. The
`**Consumes:**` advisory of [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior), item 6, is printed unchanged
beside it.

### 4.6. A targeted model the price book cannot price

A measured invocation whose provider/model pair has no exact entry in the
selected price book settles as `unpriced` and is charged the spend reserve
([§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle)). Nothing about that is an error — the plan is valid and
the run is bounded — but it is knowable before any agent starts, and an
operator told only at the spend halt has already spent the day. Validation
therefore **warns** about it, as [§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents) warns about a profile
whose invocations cannot be measured at all.

**What is checked.** The book is the one a run of this plan would select
([§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection)) with no `--prices` flag: `defaults.prices` from
the merged settings, otherwise the book composed from profile prices,
otherwise the built-in book. `rhei validate` gains no `--prices` flag. The pairs
are the final provider/model pairs of every agent invocation the plan can reach,
resolved the way [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) step 3 resolves agent timeouts: each
selected task and its descendants, in their current state and every
nonterminal agent state reachable through declared transitions, per task, with
`**Target:**` and fan-out resolved member by member. Program and gating states
contribute no pair but do not stop the walk; unreachable states contribute
nothing. An invocation whose pair cannot be resolved statically contributes
nothing — no warning is guessed for it.

**The warning.** One per book, never one per pair, listing every pair it has no
exact entry for, ascending by provider then model:

```text
warning: price book foundation-site-2026-09-02 (/work/prices.json) has no entry for anthropic/claude-opus-5-5, anthropic/claude-sonnet-5-5: their invocations will be measured but unpriced, and each is charged the spend reserve. Add an entry for each pair to price them.
```

The book is written as the halt writes it ([§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced)):
`price book <id> (<where>)`, with the path for a caller-owned book, `built-in`
for the built-in book, and `composed from profile prices` for a composed one.
One warning per book matters most for the built-in book, which prices one pair
(`anthropic/claude-sonnet-4-6`): a machine with no book of its own gets a
single line naming every other targeted pair, not one line each.

A book that cannot be checked is said once, and validation still succeeds
absent other errors:

```text
warning: price book /work/prices.json (from defaults.prices in /home/me/.config/rhei/settings.json) cannot be read, so the targeted models' prices are not checked: <reason>
warning: profile prices conflict, so the targeted models' prices are not checked: <the composition diagnostic>
```

**Where it sits.** On stdout with the other warnings, after the four bound
lines and any delegation lines of [§FS-rhei-validate.6](rhei-validate.spec.md#6-output), and before every other
conditional warning, because it is about the spend bound those lines report.
It is advisory: it changes no exit code, writes no runtime or account file,
copies no book, and reaches no network. A book that is checked is only read.

**At run start.** `rhei run`, including `--dry-run`, prints the same warning,
once per book, on stderr — the channel the no-family warning uses — after the
price book is selected and before its first reserve, so the operator is told
before anything is charged. It checks the book the run selected, so a `--prices`
book is the one named. `rhei run --no-agent` resolves no agent invocation and
checks nothing. A run keeps its existing fatal refusals for a book it cannot
read; it does not warn about one.

### 4.7. Orphaned snapshots when a project member is named

Naming a member of a Panta project still loads and validates the whole project
as [§FS-rhei-validate.1.1](rhei-validate.spec.md#11-why-there-is-no---rhei) requires. Only the presentation of snapshot cache-hygiene
warnings changes: emit one detail warning per orphaned snapshot owned by the
named rhei, followed by one combined warning for all other rheis' orphaned
snapshots, when any exist. The combined warning states the total record count
and each owning rhei's count, ordered by rhei id. It emits no per-record detail
for those other rheis. An empty other-rhei set produces no combined warning;
an empty own set produces no own detail. Live snapshots produce neither.

Ownership comes from the project-qualified snapshot task identity, including
deleted tickets, rather than requiring a live ticket. A record whose owner
cannot safely be attributed retains its individual warning. Orphan status
continues to be judged under the owning ticket's resolved state machine.

The combined warning includes a read-only `rhei snapshot list` command with
`--orphaned --produced-by all`, using the existing options of
[§FS-rhei-snapshot-operations.1.2](rhei-snapshot-operations.spec.md#12-rhei-snapshot-list). Executed from the validation caller's working directory,
the command must reach the same project cache and list every counted record,
including operator-produced records. It may also list the named rhei's orphans.
Supply project context with the existing `--plan` option when needed; do not
recommend garbage collection to inspect other rheis' records. Exact summary
prose is not prescribed.

Equivalent member directory and index paths, including an omitted target
resolved inside that member, use the same presentation. Each watch pass follows
the same rule. A whole-project target or a standalone rhei keeps one detail
warning per orphan. This changes no validation scope, graph/load/resolution
diagnostic, orphan classification, warning severity, exit status, cache contents
or structured-output contract.

## 5. Watch Mode

With `--watch`, the command resolves the same state machine once, prints a
watch-start message, runs an initial validation pass, and then re-runs
validation when the plan file or resolved states file changes.

Watch mode reports each pass independently. Each successful pass reports the
`**Consumes:**` warning once when that pass's graph contains a consumer; file
events do not repeat it outside a validation pass. When a failed pass reports
the export-prior recovery action, it emits the complete actionable migration
command exactly once. A later pass caused by a genuine watched-input change
may emit that command once for that pass. A failed pass does not terminate the
watcher; file watcher initialization errors do.

## 6. Output

On success:

```text
Validation succeeded
```

Warnings are printed after the success line:

```text
Validation succeeded
warning: <diagnostic>
```

For a graph with `**Consumes:**`, successful output is the success line followed
by the exact advisory from [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) with the normal `warning: ` prefix.
Existing warnings retain their wording and occur once at their existing trigger
frequency.

Successful output always carries the four bound lines of [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) step 7, in
dimension order, after the success line and before any conditional warning:

```text
Validation succeeded
warning: transition_limit: 80 (built_in)
warning: invocations_per_day: 200 (built_in)
warning: invocation_lifetime_max: 6000 (built_in)
warning: spend_per_day: 400.00 (built_in)
```

A clamped bound names both sources on its own line:

```text
warning: transition_limit: 100 (requested 500 by the plan, limited by machine settings)
```

On a machine that delegated both count ceilings to a project declaring 1000 and
500, the delegation lines follow the four bound lines:

```text
Validation succeeded
warning: transition_limit: 1000 (project)
warning: invocations_per_day: 500 (project)
warning: invocation_lifetime_max: 6000 (built_in)
warning: spend_per_day: 400.00 (built_in)
warning: transition_limit ceiling: 1000 (project, /work/forge/.agent-grounds/rhei/settings.json)
warning: invocations_per_day ceiling: 500 (project, /work/forge/.agent-grounds/rhei/settings.json)
warning: count ceiling policy: delegated transition_limit, invocations_per_day by defaults.clamp_projects=false in /home/me/.config/rhei/settings.json
```

The price-book coverage warning of [§FS-rhei-validate.4.6](rhei-validate.spec.md#46-a-targeted-model-the-price-book-cannot-price), where there is one,
follows the bound and delegation lines, before every other conditional warning:

```text
Validation succeeded
warning: transition_limit: 80 (built_in)
warning: invocations_per_day: 200 (built_in)
warning: invocation_lifetime_max: 6000 (built_in)
warning: spend_per_day: 400.00 (built_in)
warning: price book foundation-site-2026-09-02 (/work/prices.json) has no entry for anthropic/claude-opus-5-5, anthropic/claude-sonnet-5-5: their invocations will be measured but unpriced, and each is charged the spend reserve. Add an entry for each pair to price them.
```

These lines are unconditional, because every plan resolves all four of those
settings keys and a bound nobody can see before it is spent is not visible
([§REQ-bounded-neural-work.5](../requirements/bounded-neural-work.spec.md#5-exhaustion-is-a-halt-where-the-ticket-stands)). They therefore replace the earlier promise
that a graph without `**Consumes:**` emits `Validation succeeded\n` byte for
byte: that sentence described the `**Consumes:**` advisory's blast radius and
cannot survive a report that every plan gets.

On a semantic validation failure, the diagnostic names the resolved
state-machine sources that the validation pass used. When the pass used one
source, the existing sentence is retained byte-for-byte, including for a
compatible explicit override and a pass using only the built-in machine:

```text
I validated this plan using '<project>/states.yaml', but found a problem.
```

When the pass used several sources, the diagnostic lists every source before
the existing batched errors. Each file is grouped by source identity, not by
equal machine contents, and names the rheis governed by it. The project default
comes first; remaining groups are ordered by owning rhei id, and owners sharing
a source are ordered by rhei id. Rheis that inherit the project default are
named on its entry. A checked default with no inheriting rheis is identified as
`project default` without claiming a rhei owner.

```text
I validated this plan using these state-machine sources:
  - '<project>/states.yaml' (project default; rhei: audit)
  - '<project>/billing/states.yaml' (rhei: billing)
but found a problem.
```

A built-in source is called `the built-in default state machine`; the
diagnostic never fabricates a path for it. The source set is the same resolved
set used by validation, so reporting does not repeat or alter resolution.

This source presentation is shared by persistent-source semantic validation
failures reached through `validate`, validate watch mode, `new`, `next`,
`complete`, and `run`. The watch startup banner is separate and unchanged.
`instantiate` retains the single-source presentation for its rendered output,
because that output is removed when validation fails and therefore cannot
serve as a persistent source to inspect.

All other failure content is unchanged: the semantic errors and allowed-state
lists, remedy and help, validation scope, and non-zero exit behavior. Success
and warning output are unchanged except for the explicit project override
context below, as are `rhei states` text and JSON output. A
conflicting per-rhei declaration under an explicit override remains a
resolution refusal rather than a semantic validation report.

### 6.1. Explicit project override context

When `rhei validate` uses `--state-machine <file>` on a Panta project, every
successful or semantically failed validation pass explains that the explicit
file governs **every rhei in the project**, including members other than the
named target. This context accompanies the existing single-source failure
sentence; it does not replace it. A successful pass retains its success line,
bound lines and warnings and also emits this context. Watch passes follow the
same rule, once per pass, without repeating it in both scope and result output.

The explanation names the override file and lists the automatic sources it
displaces, associating each source with its owning rhei ids. Source identity,
grouping and ordering follow the source-list rules above: project default
first, then remaining sources by owning rhei id, and shared owners by rhei id.
An automatic source that is the selected override file is not displaced and
must not appear in the displaced list, even if the two paths spell the same
file differently. Distinct files with identical contents remain distinct
sources. Built-in fallback is described as `the built-in default state machine`,
never as a fabricated file path. An unused project default must not claim a
rhei owner. For example, selecting the first member's own file can add:

```text
State-machine override 'csa-selective/states.yaml' applies to every rhei in the project.
Automatic sources displaced:
  - 'csa-loop-design/states.yaml' (rhei: csa-loop-design)
```

The introductory sentences and ownership entries above define the context's
text; source paths retain the command's normal path presentation. When no
automatic source is displaced, it says `No automatic sources displaced.`
instead of listing replacements. Equivalent member directory, member index,
current-directory and direct project targets receive the same truthful
ownership explanation.

This is provenance only. Determine automatic source locations using the lookup
in [§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution), without parsing or validating bypassed YAML.
A malformed bypassed file therefore cannot turn an otherwise successful
override validation into a load failure. Validation scope, override precedence,
semantic errors, allowed states and exit status remain unchanged. Automatic
lookup without an override and standalone validation retain their existing
output.

## 7. Related Specifications

- [Plan Language Specification](rhei-plan-language.spec.md) - parse and semantic constraints
- [States Specification](rhei-states.spec.md) - state machine format and defaults
- [Agents Specification](rhei-agents.spec.md) - settings and agent/model references
- [Snapshots Specification](rhei-snapshots.spec.md) - snapshot runtime model
- [Snapshot Operations Specification](rhei-snapshot-operations.spec.md) - snapshot CLI and orphan diagnostics
