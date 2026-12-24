# FS-rhei-note: `rhei note`

Leave one fact for whoever works next, anywhere in this project. `rhei note` is
the only writer of the project note store ([§FS-rhei-memory.2](rhei-memory.spec.md#2-the-store)), the one file
whose entries compose into `### Project Notes` in every ordinary prompt
([§FS-rhei-memory.3.1](rhei-memory.spec.md#31--position)). A task that finds out something the next ticket would
otherwise pay to rediscover spends its one slot at the moment it finds out, and
every prompt composed afterwards carries it. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

Every other channel rhei has runs in a fixed direction. A brief goes down from
a supervisor ([§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)), a handoff goes between the states of
one task ([§FS-rhei-states.3.2](rhei-states.spec.md#32-state-handoffs)), an export goes along a declared prior
([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)), and a result reaches a task that did not declare
the edge as one line of Plan History ([§FS-rhei-memory.4.3](rhei-memory.spec.md#43-plan-history)). None of them
carries a fact **sideways into the future** — to a ticket that did not, and
could not, know to name its source. This verb is that channel, and the cost of
having it is one bounded section on every prompt.

What it is not: a second result file, a log, or a place to restate the plan.
The store is run state under `runtime/`, it dies with `rhei reset`
([§FS-rhei-reset.2](rhei-reset.spec.md#2-behavior)), and it does not replace a standing convention a person
writes into a project's own context — it spares one run from rediscovering
inside itself what one of its own tickets already paid for.

## 1. Usage

```bash
rhei note "<text>"              # record: leave a fact
rhei note --restate <TASK_ID>   # endorse an entry: make it the newest
rhei note --strike  <TASK_ID>   # take an entry out of composition
```

| Flag                 | Required | Description                                                          |
|----------------------|----------|----------------------------------------------------------------------|
| `--restate <TASK_ID>`| No       | Move the named entry to this record's position.                       |
| `--strike <TASK_ID>` | No       | Remove the named entry from composition.                              |
| `--task <ID>`        | No       | Name the writing task. Defaults to `RHEI_TASK_ID` where rhei sets it. |
| `--arm <IDENTITY>`   | No       | Name the fan-out arm writing, so the entry fills that arm's own slot. |

Exactly one of the text positional, `--restate`, and `--strike` is given. Two
of them together, or none of them, is a usage error ([§FS-rhei-note.4](rhei-note.spec.md#4-refusals)).

`rhei note --help` says what the store does with a second call, because a
caller who later reads the file sees both records: it carries the sentence
`A second call replaces this task's entry, or with --arm that arm's, in every
later prompt, but runtime/notes.md keeps every record: each writer's last record
there is its live one, each fan-out arm a writer apart from its task.`
([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position) step 2, stated per writer as [§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering) words it). It lists
`--arm <IDENTITY>` with the table's description, so a caller can see that an
arm's slot is its own.

The **writer** is the writing task alone or, with `--arm <IDENTITY>`, that
task's arm `<IDENTITY>` of a fanned-out state, spelled `<task-id>@<identity>`
wherever an entry is named ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot), [§FS-rhei-note.3.2](rhei-note.spec.md#32-the-record-grammar)). Only an agent on a fanned-out
state needs the flag, and its trail line prints it with the identity filled in
([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)). `<IDENTITY>` is one id-shaped token: non-empty, with no
whitespace, no `@` and no `]`, so the writer token stays one word inside the
record's bracket. Any other value is usage, exit `2`, with nothing written. The
verb resolves no state machine, so it does not check the value against the
state's declared arms; the trail line is what keeps the two equal.

`--restate` and `--strike` name an entry the way `### Project Notes` prints it:
a task id names the entry that task wrote without `--arm`, and
`<task-id>@<identity>` names one arm's entry and no other. The task part is
qualified as a bare task id is, and the identity is kept as written; a target
the plan cannot place is carried through as written ([§FS-rhei-note.4](rhei-note.spec.md#4-refusals)). A target's
surrounding whitespace is trimmed first, as `--task`'s is, and the record and the
success line carry the trimmed token. A target the record's bracket cannot carry
back even so — one with an empty part, or whitespace or `]` inside either part —
is usage, exit `2`, naming the flag, with nothing written: the fold would skip
the record while the call reported success.

The writing task is `--task <ID>` when it is given, and otherwise the value of
`RHEI_TASK_ID` where rhei itself sets that variable: in a program state's
subprocess ([§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables)), in a `cli:` transition callback, `on_leave` or
`on_enter` ([§FS-rhei-transitions.4.7](rhei-transitions.spec.md#47-callback-declaration)), and in the session
`rhei snapshot continue` opens ([§FS-rhei-snapshot-operations.1.5](rhei-snapshot-operations.spec.md#15-rhei-snapshot-continue-ref)). `--task` wins
over the environment where both are set.

An agent `rhei run` spawns has no `RHEI_TASK_ID`: the run removes it before the
spawn, because the prompt is the authoritative source of the task identity
([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)). An agent therefore passes `--task` with the qualified id in
its prompt's task heading, and the prompt's trail line prints that command with
the id already in it ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)). A manual worker driving `rhei next`
has no such environment either, and names the task the same way. With neither
`--task` nor the variable the verb exits `2` ([§FS-rhei-note.5](rhei-note.spec.md#5-output-and-exit-codes)), and its message names
`--task` and where the id is found. It never tells the caller to run under
`rhei run`, because an agent is already there. Task-id arguments complete from
the plan like every other ([§FS-rhei-completions](rhei-completions.spec.md#fs-rhei-completions-rhei-completion-ux-specification)).

`rhei note` resolves the project from the working directory, the way
`rhei complete` resolves a bare ticket id ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)): beside several
loose plans, the writing task's rhei prefix picks the plan ([§FS-rhei-panta.6.7](rhei-panta.spec.md#67-a-ticket-picks-its-rhei-among-loose-plans)).
`--restate` and `--strike` name entries, not the plan, and take no part in that
choice. It takes no plan
positional: the store is not plan markdown, and the verb never reads, locks, or
rewrites a plan.

## 2. The Slot

A writer holds exactly **one slot**: a task, or on a fanned-out state each arm
of it ([§FS-rhei-note.1](rhei-note.spec.md#1-usage)). The slot is keyed to the writer and not to the invocation,
so a retry, a second visit, or a re-entered state cannot multiply one ticket's
cost to every later reader. The slot has three uses and they are exclusive:

1. **Record** a fact of its own.
2. **Restate** another task's live entry, which makes that entry the newest
   thing in the composed list.
3. **Strike** another task's live entry, which takes it out of composition.

Spending the slot on `--restate` or `--strike` leaves the task none of its own,
and a later call replaces whatever the task spent it on before. Because
endorsing or removing someone else's entry costs a task its own entry, no task
can endorse everything.

**Each arm of a fanned-out state is a writer of its own.** A state that fans
out (`all_targets`, `all_models` — [§FS-rhei-transitions.4.2](rhei-transitions.spec.md#42-state-definition)) runs several workers
over one ticket, each with its own account, and one shared slot would let the
arm that finishes last decide what every later ticket learns — the argument
[§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result) makes for result fragments. Each arm therefore holds its own
slot, keyed `<task-id>@<identity>` by the same `<identity>` its result fragment
is keyed by, as the rule that names the fragment computes it: the target slug
for `all_targets`, the model id's slug for `all_models` (`Alpha` → `alpha`).
Two arms noting on one visit both stay live, and neither call replaces, or is
reported as replacing, the other's entry ([§FS-rhei-note.5.1](rhei-note.spec.md#51-a-replacing-call-says-what-it-replaced)).

The arm's key is its identity alone, not the state or the visit. One arm
retrying, revisiting, or re-entering the state, or fanned out again under the
same identity by a later state, is still one writer acting again and spends
the same slot. A fanned-out task therefore costs later prompts at most one
entry per distinct arm identity its machine declares, a number the machine
fixes, beside the one it holds as a task. Off fan-out nothing changes: a
`program:` state is not fanned out ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)), and every state that runs
one invocation writes as the task.

Removal authority is **project-wide**: a task in one rhei may strike an entry
written by a task in another. The store charges every plan in the project, so
whoever pays may stop the charge. A striking task judges the entry on its words
alone, plus the standing rules already in its own prompt; it is not given the
origin's history and must not act as though it were.

## 3. The Store

### 3.1. Where It Lives

One file, `runtime/notes.md`, at the **project execution root** — beside
`runtime/state-transitions.log` and the other cross-rhei rollups
([§AR-rhei-panta.5](../architecture/rhei-panta.spec.md#5-execution-root-and-per-rhei-runtime)). It is project-level rather than one file per rhei, because
a fact one ticket pays for is as often about the machine, the repository, or
the toolchain as it is about the rhei that found it.

For a bare rhei with no `index.panta.md`, the project is the rhei itself and
the file sits at its execution root, which is the same implicit Panta every
other memory section already resolves against ([§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis)).

The file is created on the first successful write. A project that never calls
the verb has no store and composes no block ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)).

### 3.2. The Record Grammar

The file is **append-only**, and one markdown list item is one record. Three
forms, and no fourth:

```markdown
- [auth.2] Three concurrent cargo builds under /tmp fill the root disk; build under ~/ag/tmp with --target-dir.
- [billing.1 restates auth.2]
- [reporting.1 strikes auth.1]
```

The bracket is a **closed grammar** — `[<writer>]`, `[<writer> restates
<writer>]`, `[<writer> strikes <writer>]` — read only at the start of a list
item, so a note whose own text begins with the word "strikes" is never mistaken
for a verb. A `<writer>` is a `<task-id>`, or `<task-id>@<identity>` for one arm
of a fanned-out state ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)). Ids are project-qualified, as every id in
a prompt already is ([§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering)):

```markdown
- [paper599.1@mock-mock-codex-reviewer] Section 2 states the profiling overhead with no baseline.
- [paper599.1@mock-mock-claude-reviewer] Figure 1 motivates with an example never measured.
- [paper599.2 strikes paper599.1@mock-mock-codex-reviewer]
```

An entry is identified by the writer that wrote it, exactly as the bracket
spells it: a writer has at most one live entry, so there is no second
identifier to carry. The writer token is one word with no whitespace, so a rhei
that predates arms reads `paper599.1@mock-mock-codex-reviewer` as one more
writer and already keeps the arms' entries apart, and a store written before
arms holds no `@` and composes exactly as it always did. There is no timestamp — a
clock is not among composition's inputs ([§FS-rhei-memory.1.2](rhei-memory.spec.md#12-composition-is-algorithmic)), and file
position is the order ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)).

A record's text may run to three lines; continuation lines are indented under
the list item, as markdown already requires.

### 3.3. The Lock

A record is appended under the same discipline the transition ledger already
uses for a project-level file several processes append to
([§FS-rhei-complete.3.1](rhei-complete.spec.md#31-state-transition-ledger)): an exclusive `fs2` hold on a stable sidecar that lives
*outside* the replaceable runtime tree, the data file opened only after the
lock is taken, and a partial append truncated back to the length recorded at
open. The sidecar for `runtime/notes.md` is `runtime.notes.md.lock` at the same
root, the spelling the ledger's sidecar already follows.

`fs2` rather than an append-mode handle, so the behaviour is the same on
Windows ([§REQ-cross-platform](../requirements/cross-platform.md#req-cross-platform-one-tool-on-linux-macos-and-windows)). **Readers take no lock**: a record is appended
whole under the lock or rolled back, and composition skips a record it cannot
parse rather than failing ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)).

### 3.4. Nothing Rewrites It

A strike marks in place. Nothing in the store is ever deleted, edited, or
compacted, which is what makes the concurrent append safe and what keeps a
struck entry's bytes reachable by path ([§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable)).

An agent may not edit `runtime/notes.md` by hand ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)). The
verb is what enforces the slot, the line bound, the duplicate rule, and the
lock; an entry written around it holds none of them.

## 4. Refusals

Both refusals happen at write time, before anything is appended, and both exit
non-zero with nothing written.

**An over-long entry.** An entry is bounded at **3 lines**. Over that the
command refuses and names the bound and the count. It refuses rather than
truncating: an agent can retry in the same breath, and a silently halved fact
is worse than no fact. The bound is on lines rather than on entries alone
because the cost the cap exists to hold flat is lines read by every later
spawn ([§FS-rhei-memory.4.5](rhei-memory.spec.md#45-fencing-and-rendering)).

**A duplicate.** An entry whose text already appears — after whitespace
normalization — among the live entries, or in the writing task's own
`### Rhei Context` or `### Project Context`, is refused. The match is **exact**
after normalization and nothing fuzzier: selection by similarity would make the
refusal unpredictable and has no place this close to composition
([§FS-rhei-memory.1.2](rhei-memory.spec.md#12-composition-is-algorithmic)). `--restate` is the single exception, and it is one
precisely because restating costs the restater its own slot ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)).

A duplicate's refusal names the writer of the live entry it matched, by the token
the block prints ([§FS-rhei-note.3.2](rhei-note.spec.md#32-the-record-grammar)). Its help offers the restate instead, as
`rhei note --restate <task-id>` when neither the call nor the matched entry is an
arm's. Otherwise it offers the whole command, which runs as pasted where no
`RHEI_TASK_ID` is set: the call's `--task`, its `--arm` when it carried one, and
that token as `--restate`'s argument, in backticks so the sentence's period stays
outside it: ``… same slot: `rhei note --task auth.2 --arm mock-beta --restate auth.2@mock-alpha`.``

A `--restate` or `--strike` naming a writer with no live entry is **not** a
refusal. It is accepted, appended, and inert in composition ([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position)) —
the entry may be struck already, or may arrive later, and a writer has no lock
on the fold.

## 5. Output and Exit Codes

A successful record says what was written and what it costs:

```console
$ rhei note "Three concurrent cargo builds under /tmp fill the root disk; build under ~/ag/tmp with --target-dir."
noted as auth.2 — 1 line, composed into later prompts from now on
```

A restate and a strike each name the entry they moved:

```console
$ rhei note --restate auth.2
restated auth.2 — now the newest entry, and this task's slot is spent

$ rhei note --strike auth.1
struck auth.1 — out of composition; its bytes stay in runtime/notes.md
```

`noted as` names the writer, by the token the store records it under
([§FS-rhei-note.3.2](rhei-note.spec.md#32-the-record-grammar)): the task, or `<task-id>@<identity>` for an arm. A restate or
a strike of an arm's entry names that entry the same way:

```console
$ rhei note --task paper599.1 --arm mock-mock-codex-reviewer "Section 2 states the profiling overhead with no baseline."
noted as paper599.1@mock-mock-codex-reviewer — 1 line, composed into later prompts from now on

$ rhei note --task paper599.2 --strike paper599.1@mock-mock-codex-reviewer
struck paper599.1@mock-mock-codex-reviewer — out of composition; its bytes stay in runtime/notes.md
```

An arm's restate says `this arm's slot is spent`: the slot is the arm's, and
its task's own slot is untouched ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)).

### 5.1. A Replacing Call Says What It Replaced

A call whose writer already holds a record in the store — its slot's
last record, of any of the three forms ([§FS-rhei-note.2](rhei-note.spec.md#2-the-slot)) — replaces that
record in composition, and the store keeps both ([§FS-rhei-note.3.4](rhei-note.spec.md#34-nothing-rewrites-it)). The
success line says so, because the file alone cannot: a writer who reads both
records there, unmarked, concludes the replacement failed. The writer learns
what its slot held from the same read under the lock that judges duplicates
([§FS-rhei-note.3.3](rhei-note.spec.md#33-the-lock)), taken for every form.

The slot is the writer's own, so only the writer's own records are read for it.
A record a sibling arm wrote, or the task wrote without `--arm`, is another
writer's: it is never replaced by this call and never reported as `its earlier
entry`. An arm's first record prints the line with no clause however many
records its task's other writers hold, and its second says `replacing its
earlier entry` and replaces that arm's entry alone.

The line carries one clause, `replacing {what}`, where `{what}` names the
replaced record:

| The slot held | `{what}` in a fact's line | `{what}` after a restate or a strike |
|---|---|---|
| a fact | `its earlier entry` | `this task's earlier entry` |
| a restate of `T` | `its restate of T` | `this task's restate of T` |
| a strike of `T` | `its strike of T` | `this task's strike of T` |

When the writer is an arm, `this arm's` stands wherever the table says `this
task's`: the record replaced is that arm's, and the task's own slot is untouched.

Replacing a strike lifts it, so the struck entry may come back
([§FS-rhei-memory.4.2](rhei-memory.spec.md#42-position) step 4). When the fold of the store *after* the
append holds a live entry for `T`, the strike clause gains `, whose entry is
back in composition`; when it does not — `T` has no entry, or another strike
still holds it — the clause stops at `T`. A fact's line puts the clause before
the cost of composition; a restate's or a strike's appends it:

```console
$ rhei note --task auth.2 "What it actually was."
noted as auth.2 — 1 line, replacing its earlier entry; composed into later prompts from now on

$ rhei note --task reporting.1 "The rollup reads the refreshed session."
noted as reporting.1 — 1 line, replacing its strike of auth.2, whose entry is back in composition; composed into later prompts from now on

$ rhei note --task reporting.1 --strike auth.1
struck auth.1 — out of composition; its bytes stay in runtime/notes.md; replacing this task's earlier entry
```

A first record by a task prints exactly the lines above this section, with no
clause.

### 5.2. Streams and Exit Codes

Text goes to stdout and diagnostics to stderr ([§FS-rhei-usage.2.2](rhei-usage.spec.md#22-command-surface)).

| Exit | When |
|---|---|
| `0` | The record was appended. |
| `1` | A refusal of [§FS-rhei-note.4](rhei-note.spec.md#4-refusals), or the store could not be written. |
| `2` | Usage: no form given, two forms given, no task id from `--task` or the environment, an `--arm` that is not one id-shaped token, or a `--restate` / `--strike` target the record cannot carry ([§FS-rhei-note.1](rhei-note.spec.md#1-usage)). |

An unresolvable `--task` id is [§FS-rhei-errors.1.3](rhei-errors.spec.md#13-near-misses)'s near miss, under the help
line that names `rhei list`, exactly as every other ticket-taking command
reports one.

## 6. Related Specifications

- [Mid-Term Memory](rhei-memory.spec.md) — the store, the block, and the fold
- [Reset Command](rhei-reset.spec.md) — what a reset takes with it
- [Complete Command](rhei-complete.spec.md) — the ledger this lock is borrowed from
- [Panta root architecture](../architecture/rhei-panta.spec.md) — the project execution root
