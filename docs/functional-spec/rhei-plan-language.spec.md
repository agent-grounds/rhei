# FS-rhei-plan-language: Rhei Plan Language Specification

This document specifies the grammar and semantics of the Rhei Plan language — a structured subset of Markdown for hierarchical task management shared by humans and AI agents.

**Overview**

The Rhei Plan language is a **context-sensitive subset of Markdown** designed for:

- AI agent memory
- AI agent coordination
- Human oversight of work progress

**Quick Start**

**Write a plan**

Create a `.rhei.md` file. At minimum, a plan needs a title, a `## Tasks` section, and at least one task with a `**State:**` field:

```markdown
# Rhei: Add user avatars

## Tasks

### Task 1: Add avatar column to users table
**State:** pending

Add a nullable `avatar_url` column to the `users` table and generate a migration.

### Task 2: Build upload endpoint
**State:** pending
**Prior:** Task 1

Create a POST /api/users/:id/avatar endpoint that accepts an image, stores it in S3, and writes the URL to the new column.

### Task 3: Display avatars in the UI
**State:** pending
**Prior:** Task 2

Render the avatar in the profile header and comment list. Fall back to initials when no avatar is set.
```

`**Prior:**` declares dependencies — Task 2 cannot be claimed until Task 1 is
in a successful terminal state as defined by the active state machine
(`final: true` and without cancellation role ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)); in the built-in `rhei` machine,
`completed`). Tasks without `**Prior:**` are immediately dependency-ready.

Tasks may also be decomposed hierarchically when the plan's optional
`structure.maxLevels` setting allows more than one level:

```markdown
# Rhei: Stabilize release
---
structure:
  maxLevels: 3
  nodeKinds: [task, bug]
---

## Tasks

### Task 1: Release readiness
**State:** pending

#### Task 1.1: Verify release notes
**State:** pending

##### Task 1.1.1: Compare changelog and notes
**State:** pending

#### Bug 1.2: Fix null-cache panic
**State:** pending
```

**Validate the plan**

```bash
rhei validate plan.rhei.md
```

The CLI checks syntax, state validity, dependency integrity, and that the dependency graph has no cycles.
When the active state machine declares artifact contracts, runtime commands also
enforce required state inputs and outputs as described in the states and
transitions specifications.

**Have an agent execute it**

Tell an agent with the `rhei-plan-worker` skill to work the plan:

```bash
/rhei-plan-worker plan.rhei.md
```

The worker reads the plan, loads the state machine, and enters a loop: claim
the next eligible task with `rhei next`, work in that task's current state,
use `rhei transition` when the workflow requires an explicit state change (for
example `draft` to `pending`, where the machine declares `draft`), finish with
`rhei complete` when the task reaches a terminal outcome, and repeat. This
manual worker flow is distinct from
`rhei run` agent mode, where spawned agents do the work of the current state and
the `rhei run` orchestrator performs the transition after the subprocess exits.
The worker stops when no eligible tasks remain or a gating state such as
`human-review` requires a human decision.

The plan file is the single source of truth — multiple agents or humans can read it to see what is done, what is in progress, and what is blocked.

For programmatic execution with `rhei run`, see [Pattern 6: Programmatic State Transitions](rhei-usage.spec.md#38-pattern-6-programmatic-state-transitions).



## 1. Plan Formats

A rhei can be authored as either a **Single-File Plan** or a **Directory
Workspace**. Both are *rhei-level* formats: each describes one flow. A project
groups its rheis under the virtual **Panta** root ([§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis)); the project
container format is defined in [Panta Project](#15-panta-project). A bare rhei
loaded on its own is treated as the single rhei of an implicit Panta
([§AR-rhei-panta](../architecture/rhei-panta.spec.md#ar-rhei-panta-panta-root-architecture)).

### 1.1. Single-File Plan (1 Agent, or low concurrency)

The single-file format is a hierarchical structure:

| Component | Heading Level | Format | Required |
|-----------|---------------|--------|----------|
| Rhei Title | H1 (`#`) | `# Rhei: <title>` | Yes |
| Content Sections | H2 (`##`) | `## <section-name>` | No |
| Tasks Section | H2 (`##`) | `## Tasks` | Yes |
| Root Node | H3 (`###`) | `### <kind> <id>: <title>` | No |
| Child Node | H4-H6 (`####`-`######`) | `<heading> <kind> <id>: <title>` | No |

A `## Tasks` section holding **no** task nodes is a valid, empty rhei — the
section heading is required, its contents are not. This mirrors the Directory
Workspace rule below ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency)) rather than contradicting it: the two formats
describe the same rhei, and a rhei that is empty in one of them cannot be
illegal in the other. It is the state a rhei passes through between being
created and receiving its first ticket, which is exactly what `rhei new`
creates ([§FS-rhei-new.2](rhei-new.spec.md#2-creating-a-rhei)). As in a workspace, `rhei validate` reports the
emptiness as a **warning** naming the rhei, so a rhei whose tickets were
accidentally deleted is not silently green.

A plan names no state machine: the machine it runs under is the `states.yaml`
its execution root resolves ([State Machine Resolution](#13-state-machine-resolution)), and a `**States:**`
line in the plan is a parse error ([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)).

When frontmatter omits a `structure` block, the default structure is:

```yaml
structure:
  maxLevels: 2
  nodeKinds: [task]
```

This establishes the default hierarchical structure for the current language
revision. See [ADR 0002](../adr/0002-hierarchical-task-nodes.md) for the rationale
behind the nested task-node model and for migration rules from pre-revision
plans.

#### 1.1.1. Task Metadata Above the Tasks Section

A single-file plan holds task metadata only under `## Tasks`. Above it, in a
content section or before the first one, the plan obeys the rule the Directory
Workspace index obeys for task metadata ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency)). Outside
YAML frontmatter and fenced code blocks ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)), a line
above `## Tasks` that opens with a recognized task metadata marker is a parse
error. What it says depends on the nearest heading above the line. Under a
task-shaped heading the task, not its field, is what is misplaced, so the
refusal is the one [§FS-rhei-errors.1.7](rhei-errors.spec.md#17-a-task-heading-above--tasks) gives: at the heading's line, naming
`## Tasks`, with the edit that puts the task under it. Under any other heading,
or none, it is *"Metadata field appears outside a task"*, reported at the
field's line. The markers are every task field
of [§FS-rhei-plan-language.2](rhei-plan-language.spec.md#2-grammar-ebnf): the core fields (`**State:**`, `**Prior:**`,
`**Inherits:**`, `**Provides:**`, `**Consumes:**`, `**Excludes:**`,
`**Assignee:**`), the execution overrides (`**Model:**`, `**Target:**`,
[§FS-rhei-plan-language.3.11](rhei-plan-language.spec.md#311-task-execution-overrides)), and the tooling fields (`**MCP servers:**`,
`**Skills:**`, [§FS-rhei-task-tooling.1](rhei-task-tooling.spec.md#1-the-fields)). What follows the marker makes no
difference: `**Model:** sample` is refused exactly as a bare `**Model:**` is.

Such a line must never be absorbed into the section's content. Absorbing it is
how a task written under the wrong chapter would vanish: the plan would load,
and the task, with the model, target or tools its author chose for it, would be
missing with no word said. Which field the author happened to write first under
a misplaced heading must not decide whether the mistake is reported, so every
command loading the plan refuses all of them alike, whether it reaches the plan
directly or through its project. `rhei validate` reports a misplaced task
heading once, never again for its fields or for the `## Tasks` it names; with
no `## Tasks` in the plan, every misplaced heading shares that one cause,
reported at the first. A field line under any other heading is a problem of its
own, and where no `## Tasks` chapter follows it, the structural diagnostic that
explains it comes after. Faults independent of these are still reported
([§FS-rhei-validate.4.2](rhei-validate.spec.md#42-diagnostic-parity-across-scopes)). A prose subheading alone, a task-shaped heading with no metadata line under it,
and a bold label outside the task metadata vocabulary (`**Note:**`,
`**Target audience:**`) remain content.

### 1.2. Directory Workspace (Agent Teams, High Concurrency)

To prevent Git merge conflicts when multiple agents or humans work in parallel across disparate branches, a Rhei plan can be structured as a directory. This functions similarly to distributed issue trackers.

A Directory Workspace consists of:

1. **`index.rhei.md`**: The root configuration. Contains the `Rhei Title`, optional frontmatter, and any `Content Sections`. It contains no `## Tasks` section, authored tasks, or task metadata.
2. **`tasks/` directory**: A folder containing workspace task `.md` files.
3. **Workspace Task Files**: Files within `tasks/` that contain one or more
   node definitions (`### <kind> <id>:`), optionally preceded by a
   metadata-only frontmatter block carrying the authored
   `metadata.tasks.<id>` entries of the tasks that file defines ([§FS-rhei-plan-language.1.4](rhei-plan-language.spec.md#14-directory-workspace-metadata)). They do
   not require the `# Rhei:` header, and `index.rhei.md` remains the
   workspace's only *writable* metadata document.

Outside YAML frontmatter and fenced code blocks
([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)), a
recognized task metadata line (the task fields in
[§FS-rhei-plan-language.2](rhei-plan-language.spec.md#2-grammar-ebnf), including
`**State:**`, `**Prior:**`, and `**Assignee:**`) is a parse error in the index,
whether before the first content section or inside one. Every command loading
the workspace must refuse it, naming `index.rhei.md`, the metadata line's
original source number (including frontmatter lines), and the remedy: move the
task into a task file under `tasks/`. Such a line must never be discarded or
absorbed into content. A prose subheading alone, even one shaped like a task
heading, and a bold label outside the task metadata vocabulary remain prose.

Task-file discovery is recursive and deterministic. Implementations must load
non-hidden files matching `tasks/**/*.md`, where neither the file name nor any
directory segment under `tasks/` starts with `.`. Paths are ordered by their
normalized workspace-relative path using `/` separators and case-sensitive
lexicographic comparison. A discovered task file must parse as
`workspace_task_file` and contain at least one root task node; empty Markdown
files and prose-only Markdown files under `tasks/` are invalid task files.

A workspace that discovers **no** task files is a valid, empty rhei — not an
error. It is the state a workspace passes through between being created and
receiving its first ticket, and the same state a living workspace starts from
before its coordinator appends work. Failing the load instead would let one
freshly created directory break `rhei list` and `rhei validate` for every
sibling rhei in the project, so an empty rhei is treated exactly as an empty
project is ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)): read commands report zero tickets and succeed.
Because a mistyped `tasks/` directory is otherwise indistinguishable from a
deliberately empty one, `rhei validate` reports the emptiness as a **warning**
naming the rhei and where its task files must live ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)).

In a Directory Workspace, all tasks are parsed and merged into a single global
task graph at runtime. Dependency validation (`**Prior:**`) resolves globally
across all discovered task files under `tasks/`. The merged plan order is the
discovered file order, then each file's authored preorder task order. Commands
that scan "in plan order" use this merged order for scheduling and rendering.

To prevent creation collisions in highly distributed swarms, letter-prefixed
`IDENTIFIER` values rather than sequential `NUMBER` task ids are strongly
recommended for Directory Workspaces. Because the grammar requires an
`IDENTIFIER` to start with a letter, distributed ids should use forms such as
`task-550e8400-e29b-41d4-a716-446655440000` rather than a bare UUID or hash.

### 1.3. State Machine Resolution

State-machine resolution is normative for all commands.

`--state-machine <path>` overrides automatic lookup for the whole scope: it
loads the named YAML file for every plan and rhei in scope, and that file's
`name`, whatever it is, becomes the active state-machine name for this
invocation. Nothing in a plan names a machine, so there is nothing for the
override's `name` to disagree with and no mismatch error.

Every command that takes `--state-machine` describes it in its `--help` by
that rule: the flag overrides the automatic `states.yaml` lookup below. The
help never says the built-in machine is what an omitted flag gets, because an
omitted flag gets the lookup, and the built-in machine is only its last step.

Otherwise a rhei's machine is the first of these that resolves:

1. The `states.yaml` in the rhei's **own execution root**, when present —
   whatever its `name:`, and whatever the index says. That file's `name:` is
   the rhei's effective machine name. A single-file plan's execution root is
   the directory holding it, so the `states.yaml` beside a lone plan resolves
   here; a Directory Workspace's root is the workspace directory. A single-file
   member of a Panta project shares the project directory as its root, so for
   it this clause and the next name the same file.
2. Otherwise the **project default**: the `states.yaml` at the Panta project
   root, when present. The file's presence decides, not whether
   `index.panta.md` names it. The project default also governs the Panta root's
   node policy and the synthetic `basin` rhei ([§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis)).
3. Otherwise the built-in `rhei` state machine.

`states.yaml` is the only file name searched and no other directory is
searched; a machine kept anywhere else loads only through `--state-machine`. An
invalid candidate is a load error, never a fallback — it would otherwise
surface as a misleading "no states file found".

The machine a rhei runs under is decided by where its `states.yaml` sits and
by nothing else. No line in a plan, workspace index or project manifest names
it, and a `states.yaml` in **another** rhei's execution root never resolves for
this one, whatever its `name:`. A machine meant for several rheis goes at the
project root; a machine meant for one goes in that rhei's own root.

### 1.4. Directory Workspace Metadata

A Directory Workspace has two places YAML frontmatter may appear, and only one
of them is writable. `index.rhei.md` carries the workspace's plan-wide
frontmatter and is the only file into which a Rhei command ever writes
`metadata.tasks.<id>`. A workspace task file under `tasks/` may additionally
**open** with a metadata-only frontmatter block, carrying authored
`metadata.tasks.<id>` entries for the tasks that file defines, so a task's
custom field lives in the same file as its `**State:**`, `**Prior:**` and
`**Assignee:**` and two agents on two sparse checkouts of one plan each write
exactly one file ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency), [§FS-rhei-authoring.4](rhei-authoring.spec.md#4-metadata)).

Four rules govern that block. Each one is a diagnostic rather than a
convention, and [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) gives the message and the error class of
each:

1. **Metadata only.** Its one permitted top-level key is `metadata`. A
   plan-wide setting such as `structure` is declared once in `index.rhei.md`
   and applies to every task file ([§FS-rhei-authoring.3.3](rhei-authoring.spec.md#33-depth-and-node-kinds)); so is every other
   top-level key. A task file sets nothing that reaches beyond the tasks it
   defines.
2. **Its own tasks only.** Every `metadata.tasks.<id>` entry names an id that
   file defines, spelled as the task's own heading spells it. An entry for any
   other id belongs in the file that defines that task, or in `index.rhei.md`.
3. **Disjoint by key from the index.** The index's entry and a task file's
   entry for the same task are **merged** key by key: the index may hold
   `priority` for a task while the task's own file holds `context`, and both
   reach the merged map. The *same* key in both places is a validation error
   naming both files and the key. A `metadata.tasks` key names a task by its id
   in string form whatever YAML scalar spells it, so `1.2` and `"1.2"` are one
   task with one entry rather than two. The workspace therefore keeps exactly
   one authoritative value for every `metadata.tasks.<id>.<key>` — the guarantee
   holds per key rather than per file, and no reader has to learn a precedence
   rule to predict which value wins.
4. **Authored, never written.** No Rhei command reads the block for its own
   bookkeeping or rewrites it. The runtime leaves it exactly as it found it,
   `rhei reset` included ([§FS-rhei-reset.2](rhei-reset.spec.md#2-behavior)), and the merged map it feeds is
   reachable through the surfaces that already exist — `{meta.<key>}`
   ([§FS-rhei-states.4.1](rhei-states.spec.md#41-variable-namespace)), callback task metadata ([§FS-rhei-transitions.2.2](rhei-transitions.spec.md#22-metadata-storage-example)),
   and `rhei render` ([§FS-rhei-render.3.1](rhei-render.spec.md#31-json)). No read surface is added.

A metadata block under `basin/` is refused instead of admitted: a basin ticket
file has no metadata document of its own, because the basin's manifest is the
project's, so basin ticket metadata lives in `index.panta.md` under
project-qualified ids ([§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis), [§AR-rhei-panta.2](../architecture/rhei-panta.spec.md#2-load-model)). That is a load
error naming the file.

**Runtime-managed metadata is read from and written to `index.rhei.md`, and
nowhere else.** The runtime's keys are named here rather than inferred, because
writing a counter back into whichever file it was read from would move the
shared-write hotspot instead of closing it:
`metadata.tasks.<id>.stateVisits.<state-name>` ([§FS-rhei-transitions.2.3](rhei-transitions.spec.md#23-counted-loop-metadata)),
`metadata.tasks.<id>.pollNextAttemptAt.<state-name>`,
`metadata.tasks.<id>.providerLimits`, `metadata.tasks.<id>.budgetTicketId`
([§FS-rhei-budgets.5.1](rhei-budgets.spec.md#51-where-it-lives)), and the task's `supervision` block
([§FS-rhei-supervision.3.3](rhei-supervision.spec.md#33-supervision-metadata)). Each is keyed by the task id as the workspace's own
files spell it — the rhei-local id, which the load re-keys to the
project-qualified id ([§AR-rhei-panta.2](../architecture/rhei-panta.spec.md#2-load-model)) — and each goes to the index whether or
not that task's file carries a block of its own.

Persistence ownership is normative:

- Markdown task fields remain the source of truth for `**State:**`,
  `**Prior:**`, `**Assignee:**`, and `> **Result:**`. In a
  Directory Workspace, those fields are persisted in the workspace task file
  that contains the task.
- After initial authoring, task state changes must be performed through Rhei
  commands (`rhei transition`, `rhei complete`, `rhei run`, or another command
  that explicitly owns state transitions). Operators and agents must not edit
  `**State:**` lines directly, because direct edits bypass transition
  validation, compare-and-swap conflict checks, callbacks, artifact checks,
  counted-visit metadata, and the result-file audit trail.
- YAML frontmatter under `metadata.tasks.<id>.*` stores auxiliary per-task
  metadata only, such as `stateVisits` counters and custom callback data. It
  must not become a second source of truth for state, dependencies, assignee,
  or result links.
- Runtimes may project the current markdown assignee into callback-facing APIs
  such as `task.metadata.assignee` for convenience, but that value remains a
  view over the markdown `**Assignee:**` line rather than a separately
  persisted frontmatter field.

This keeps task descriptions, `**Assignee:**` changes, `> **Result:**` blocks
and a task's authored metadata all localized to task files, so a
metadata-heavy workflow no longer serializes its per-task fields through
`index.rhei.md`. The shared-write hotspot that remains is the runtime's own,
named above, and it is the narrowest one the format can have: every key the
runtime writes, it also owns.

### 1.5. Panta Project

A **Panta Project** is the directory that groups a project's rheis under the
single virtual Panta root ([§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis)). It mirrors the Directory Workspace
shape one level up: where a workspace is a directory of task files, a Panta is a
directory of rheis. The directory is conventionally named `panta/`, but any name
works — a directory is a Panta Project when it contains `index.panta.md`.

A Panta Project consists of:

1. **`index.panta.md`**: the project manifest — `# Panta: <title>`, optional
   frontmatter, and any `Content Sections`. It contains no `## Tasks`
   section, authored nodes, or task metadata.
2. **Rhei entries**: the rheis live directly in the project directory, beside the
   manifest. Each entry is a direct-child Single-File Plan (`*.rhei.md`) or a
   direct-child Directory Workspace subdirectory. Discovery scans only the
   project directory's immediate children — it does not descend into grouping
   folders — and is deterministic, using the same non-hidden, `/`-normalized,
   case-sensitive ordering rules as workspace task-file discovery
   ([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency)). The `runtime/` artifact tree is never a rhei
   entry.
3. **`basin/` directory** (optional): loose tickets captured without a domain
   rhei. This directory is loaded as a synthetic Directory Workspace rhei with id
   `basin`; its contents are authored as workspace task files. The synthetic
   basin has no authored `index.rhei.md`, runs under the project default
   machine ([§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution) clause 2), and stores per-ticket runtime artifacts relative to `basin/`.

The manifest enforces the same task metadata boundary as a workspace index
([§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency)):
recognized task metadata outside YAML frontmatter and fenced examples is a
parse error, before or within content sections. The diagnostic names
`index.panta.md` and the original offending metadata line and directs the author
to a rhei's task files or to `basin/` task files, rather than to a project-level
`tasks/` directory. Prose subheadings and other bold prose labels remain allowed.

Each rhei's id is derived from its location in the project directory: the
filename stem for a Single-File Plan (`auth.rhei.md` -> `auth`) or the directory
name for a Directory Workspace rhei (`billing/` -> `billing`). The id must be a
valid `IDENTIFIER` and must be unique across the project. `basin` is permanently
reserved for the synthetic basin rhei: a domain rhei with id `basin` is a
validation error whether or not the `basin/` directory exists.

At load time all rheis, including the synthetic `basin` rhei when present, merge
into one graph rooted at Panta. Ticket ids are namespaced by their rhei id and
`**Prior:**` resolves across the whole project; see
[Identifier Uniqueness](#35-identifier-uniqueness) and [§AR-rhei-panta](../architecture/rhei-panta.spec.md#ar-rhei-panta-panta-root-architecture).

## 2. Grammar (EBNF)

```ebnf
(* ============================================== *)
(* DOCUMENT STRUCTURE                             *)
(* ============================================== *)

rhei_document   = rhei_header, { blank_line },
                  [ frontmatter, { blank_line } ],
                  { content_section },
                  tasks_section ;

rhei_header     = "#", header_space, "Rhei:", header_space, title, NEWLINE ;

header_space    = ? one or more Unicode whitespace characters ? ;

content_section = "## ", section_title, NEWLINE, { markdown_block } ;

(* No production names a state machine. A `**States:**` line where the
   retired states_field stood is a parse error, not content: section 2.2. *)

(* ============================================== *)
(* DIRECTORY WORKSPACE STRUCTURE                  *)
(* ============================================== *)

workspace_index = rhei_header, { blank_line },
                  [ frontmatter, { blank_line } ],
                  { content_section } ;

workspace_task_file = [ { blank_line } ],
                      [ task_metadata_frontmatter, { blank_line } ],
                      task_level_1, { task_level_1 } ;

(* A workspace task file's frontmatter is metadata-only: the single top-level
   key `metadata`, carrying `tasks.<id>` entries for the ids this file defines.
   Plan-wide settings such as `structure` belong in `index.rhei.md`
   (section 1.4). *)
task_metadata_frontmatter = "---", NEWLINE, { yaml_line }, "---", NEWLINE ;

(* Entries under `basin/` have no metadata document of their own: the basin's
   manifest is the project's, so basin ticket metadata lives in
   `index.panta.md` under project-qualified ids. They parse as this narrower
   production, which admits no frontmatter at all. *)
basin_task_file = [ { blank_line } ], task_level_1, { task_level_1 } ;


(* ============================================== *)
(* PANTA PROJECT STRUCTURE                        *)
(* ============================================== *)

(* A Panta Project is a directory layout, not a single token stream. The
   productions below describe its individual files; the project tree itself is
   defined structurally in section 1.5. `index.panta.md` parses as
   panta_manifest. Each rhei entry in the project directory is a Single-File Plan
   (rhei_document) or a Directory Workspace (a workspace_index plus
   workspace_task_file files). Entries under the optional `basin/` directory
   parse as basin_task_file and are loaded as the synthetic `basin` rhei. *)

panta_manifest  = panta_header, { blank_line },
                  [ frontmatter, { blank_line } ],
                  { content_section } ;

panta_header    = "#", header_space, "Panta:", header_space, title, NEWLINE ;


(* ============================================== *)
(* YAML FRONTMATTER (optional metadata)           *)
(* ============================================== *)

(* YAML frontmatter stores custom task metadata such as retryCount,
   stateVisits, priority, callback data, and optional plan structure settings.
   Core task fields such as state, prior, assignee, and result links remain in
   markdown. It appears between two `---` fences and is parsed as YAML, not
   Markdown. See the Transitions Specification for the metadata access
   contract. *)
frontmatter     = "---", NEWLINE,
                  { yaml_line },
                  "---", NEWLINE ;

yaml_line       = ? any line that is not exactly "---" ?, NEWLINE ;


(* ============================================== *)
(* TASK TREE                                      *)
(* ============================================== *)

tasks_section   = "## Tasks", NEWLINE, { blank_line },
                  task_level_1, { task_level_1 } ;

task_level_1    = node_header_level_1, NEWLINE, metadata, { task_markdown_block },
                  [ result_block, [ task_final_fence ] ], { task_level_2 } ;

task_level_2    = node_header_level_2, NEWLINE, metadata, { task_markdown_block },
                  [ result_block, [ task_final_fence ] ], { task_level_3 } ;

task_level_3    = node_header_level_3, NEWLINE, metadata, { task_markdown_block },
                  [ result_block, [ task_final_fence ] ], { task_level_4 } ;

task_level_4    = node_header_level_4, NEWLINE, metadata, { task_markdown_block },
                  [ result_block, [ task_final_fence ] ] ;

(* Node headings are recognized after trimming the physical line: section 2.4. *)
node_header_level_1 = "###", node_space, node_kind_keyword, node_space, task_id, ":", node_space, title ;
node_header_level_2 = "####", node_space, node_kind_keyword, node_space, task_id, ":", node_space, title ;
node_header_level_3 = "#####", node_space, node_kind_keyword, node_space, task_id, ":", node_space, title ;
node_header_level_4 = "######", node_space, node_kind_keyword, node_space, task_id, ":", node_space, title ;

node_space = ? one or more Unicode whitespace characters within the physical line ? ;

node_kind_keyword = IDENTIFIER ;

task_id         = task_id_segment, { ".", task_id_segment } ;

task_id_segment = NUMBER | IDENTIFIER ;


(* ============================================== *)
(* METADATA FIELDS                                *)
(* ============================================== *)

(* State field is mandatory and must appear first.
   Prior, an optional snapshot-inheritance override, Assignee, and an optional
   execution override follow; the `complete` command strips the assignee on
   completion. A task may declare at most one
   execution override — either `**Model:**` or `**Target:**`, never both. See
   section 3.11. *)
(* The metadata block is closed: `**State:**`, `**Prior:**`, `**Inherits:**`,
   `**Provides:**`, `**Consumes:**`, `**Excludes:**`, `**Assignee:**`,
   `**Model:**`, `**Target:**`, `**MCP servers:**`, and `**Skills:**` are the
   only fields. A `**<name>:**` line
   with any other name, appearing in the block before a blank line has
   separated it from the heading, is a parse error naming the unknown field.
   Accepting it as content silently discards it, and the field authors most
   often mistype is `**Prior:**` — a dropped dependency leaves a plan that
   validates green and executes in the wrong order, with nothing to point at.
   Past a blank line the same line is ordinary bold text and is kept as task
   content. *)
metadata        = state_field, [ prior_field ], [ inherits_field ],
                  [ provides_field ], [ consumes_field ], [ excludes_field ],
                  [ assignee_field ],
                  [ execution_override ],
                  [ mcp_servers_field ], [ skills_field ] ;

assignee_field  = "**Assignee:** ", title, NEWLINE ;

(* Per-task execution override. `**Model:**` swaps only the model dimension and
   keeps each state's agent/mode/provider; `**Target:**` replaces the full
   inline execution identity. The target selector grammar is the one defined in
   §FS-rhei-states (the four `<agent>[<mode>]:<provider>:<model>` forms).
   Semantic validation is deferred to section 3.11. *)
execution_override = model_field | target_field ;

model_field     = "**Model:** ", model_id, NEWLINE ;

target_field    = "**Target:** ", target_selector, NEWLINE ;

model_id        = { ANY_CHAR - NEWLINE }+ ;

target_selector = { ANY_CHAR - NEWLINE }+ ;

(* Task tooling: registry ids this task's own agent invocations add to each
   state's set, last in the block. Ids only, never inline definitions; a
   trailing ` (optional)` marks an entry optional. Meaning, precedence and
   validation: §FS-rhei-task-tooling. *)
mcp_servers_field = "**MCP servers:** ", tooling_list, NEWLINE ;

skills_field    = "**Skills:** ", tooling_list, NEWLINE ;

tooling_list    = tooling_entry, { ", ", tooling_entry } ;

tooling_entry   = tooling_id, [ " (optional)" ] ;

tooling_id      = tooling_char, { tooling_char } ;

tooling_char    = ? any Unicode character except whitespace, ",", "(", and ")" ? ;

(* Result block links a terminal task to its runtime result/audit file.
   It is inserted by the `complete` command after task content and before child
   tasks. A task whose text ends inside a fence never closed has it above that
   fence (`task_final_fence`), since nothing below the opening line is outside
   the fence, and no child task can follow: see section 3.3 of `rhei complete`.
   The link text is the task id itself, and the target is always
   runtime/results/<task-id>.md. The grammar is form-agnostic: `complete`
   writes the project-qualified id, and the legacy rhei-local id still parses
   in plans completed before ticket ids gained their rhei prefix. Text and
   target must agree — see section 3.8. *)
result_block    = "> **Result:** ", "[", task_id, "](", result_path, ")", NEWLINE ;

result_path     = "runtime/results/", task_id, ".md" ;

task_final_fence = { blank_line }, fence_open, NEWLINE, { fenced_line, NEWLINE } ;

state_field     = "**State:** ", state_value, NEWLINE ;

prior_field     = "**Prior:** ", task_ref_list, NEWLINE ;

inherits_field  = "**Inherits:** ", ( "none" | snapshot_name, " from ",
                    inherit_axis ), NEWLINE ;

inherit_axis    = "self" | "ancestor" | "prior" ;

snapshot_name   = LETTER_LOWER, { LETTER_LOWER | DIGIT | "-" } ;

task_ref_list   = task_ref, { ", ", task_ref } ;

(* The kind keyword is decoration: a reference resolves on its task_id alone,
   so the bare form is accepted too. It exists because every surface that
   *prints* a dependency prints the id by itself — `rhei list` renders
   `(prior: auth.2)` — and an author who pastes that back must not be met with
   a parse error. Writers emit the kind-prefixed form; readers accept both. *)
task_ref        = [ node_kind_keyword, " " ], task_id ;

(* Task exports: the producer names what it publishes, the consumer names the
   task and export it reads. Both are plan-level; neither appears in the state
   machine. See section 3.12. *)
provides_field  = "**Provides:** ", export_name_list, NEWLINE ;

consumes_field  = "**Consumes:** ", export_ref_list, NEWLINE ;

excludes_field  = "**Excludes:** ", exclusion_list, NEWLINE ;

export_name_list = export_name, { ", ", export_name } ;

export_ref_list = export_ref, { ", ", export_ref } ;

export_ref      = task_id, ":", export_name ;

exclusion_list  = exclusion, { ", ", exclusion } ;

exclusion       = "checkout=", exclusion_path
                | "artifact=", exclusion_path
                | export_ref ;

(* Authored paths always use `/`. A final `/` makes the target recursive;
   otherwise it names one exact file, including when it does not yet exist. *)
exclusion_path  = path_component, { "/", path_component }, [ "/" ] ;

path_component  = exclusion_char, { exclusion_char } ;

exclusion_char  = ? any Unicode character except NEWLINE, "/", "\\", and "," ? ;

(* An export name keys a path segment, so it excludes separators and spaces. *)
export_name     = ( LETTER | DIGIT ), { LETTER | DIGIT | "." | "_" | "-" } ;

(* State values have two rendered forms:
   - bare form for canonical names that match IDENTIFIER exactly
   - backticked form for any other canonical state name, including names
     with spaces or punctuation such as `human review`, `qa/review`, or
     `security.review`
   States with a declared `visits` budget may append `-<n>` (where n >= 2)
   to the rendered value to make later visits visible in markdown. A `-1`
   suffix is never rendered — the first visit is the unsuffixed base name.
   Exact-match resolution against loaded state names happens before any
   `-<n>` suffix is interpreted as a counted visit. Inside backticks, `\\`
   escapes a backslash and `\`` escapes a literal backtick. *)
state_value     = IDENTIFIER, [ "-", VISIT_NUMBER ]              (* pending, review-2 *)
                | "`", quoted_state_text, "`" ;                 (* `human review`, `qa/review`, `human review-2` *)

(* VISIT_NUMBER encodes a counted-visit suffix. It must be >= 2 so that the
   unsuffixed base name is the only valid rendering of visit 1. No leading
   zeros. *)
VISIT_NUMBER    = LEADING_2_9, { DIGIT }
                | "1", DIGIT, { DIGIT } ;

LEADING_2_9     = "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" ;

quoted_state_text = quoted_state_char, { quoted_state_char } ;

quoted_state_char = ESCAPED_BACKSLASH
                  | ESCAPED_BACKTICK
                  | ? any Unicode character except NEWLINE, "`", and "\" ? ;


(* ============================================== *)
(* TERMINALS                                      *)
(* ============================================== *)

title           = { ANY_CHAR - NEWLINE }+ ;

(* Section titles must not equal "Tasks" — that prefix is reserved
   for the tasks_section. *)
section_title   = { ANY_CHAR - NEWLINE }+ - "Tasks" ;

(* A task_markdown_block is ordinary task body content. The `> **Result:** `
   prefix is reserved for the dedicated result_block production so the grammar
   can distinguish result metadata from freeform prose. *)
task_markdown_block = ( blank_line
                      | fenced_code_block
                      | task_body_line, NEWLINE ) ;

(* A markdown_block is any non-structural content line for use in sections.
   Blank lines are markdown_blocks. *)
markdown_block  = ( blank_line
                  | fenced_code_block
                  | non_structural_line, NEWLINE ) ;

(* A fenced code block is content, never structure: no production of this
   grammar is recognized between its opening fence and its close, so a plan may
   quote the plan format. What opens and closes one is defined in section 2.1.
   The close is optional because an unclosed fence runs to the end of the text
   that opened it. *)
fenced_code_block = fence_open, NEWLINE,
                    { fenced_line, NEWLINE },
                    [ fence_close, NEWLINE ] ;

fence_open      = ? a run of three or more "`" or of three or more "~",
                    optionally followed by an info string ? ;

fence_close     = ? a run of this block's fence character, at least as long as
                    its fence_open run, followed by nothing but whitespace ? ;

fenced_line     = ? any line that is not this block's fence_close ? ;

task_body_line  = ? any line that does not match a header production above
                   and does not begin with "> **Result:** " ? ;

non_structural_line = ? any line that does not match a header
                        production above and does not open with a
                        task metadata marker (sections 1.1.1, 1.2,
                        1.5) ? ;

blank_line      = NEWLINE ;

NUMBER          = "0" | NONZERO_DIGIT, { DIGIT } ;

DIGIT           = "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" ;

NONZERO_DIGIT   = "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" ;

IDENTIFIER      = LETTER, { LETTER | DIGIT | "-" | "_" } ;

LETTER          = "a" | "b" | ... | "z" | "A" | "B" | ... | "Z" ;

LETTER_LOWER    = "a" | "b" | ... | "z" ;

ANY_CHAR        = ? any Unicode character ? ;

ESCAPED_BACKSLASH = "\\\\" ;

ESCAPED_BACKTICK = "\\`" ;

NEWLINE         = ? line terminator (LF or CRLF) ? ;
```

### 2.1. Fenced Code Blocks

A **fenced code block** opens on a line whose first non-whitespace character
begins a run of three or more backticks or three or more tildes, optionally
followed by an info string. It closes on the first later line that is a run of
the *same* character, *at least as long* as the opening run, followed by nothing
but whitespace. Nothing else closes it: a run of the other character, a shorter
run, and a run carrying an info string are ordinary lines of the block. A fence
that is never closed runs to the end of the text that opened it.

Between an opening fence and its close **no production of this grammar is
recognized**. A `## `, `### <kind> <id>: `, `**State:**`, `---`, or
`> **Result:** ` line there is content — a quotation of the plan format rather
than an instance of it. This is what lets a plan document the plan language: a
content section or task body that shows how to write a task quotes `## Tasks`
and `### Task` lines that were never meant to author anything.

This is the language's only definition of a fence, and every reader of a plan
resolves it the same way — the structural scan that decides which `## ` lines
are chapters and which `### <kind> <id>: ` lines are task nodes, the link
checker that decides which links are references ([§FS-rhei-plan-language.3.6](rhei-plan-language.spec.md#36-link-integrity)),
the result-block scan of section 3.8, and the rewrite `rhei reset` makes of a plan
file ([§FS-rhei-reset.2.4](rhei-reset.spec.md#24-fenced-lines)) alike. A plan must never be read by two different
fence rules, because the same line would then be structure to one reader and
content to another.

Two consequences are normative, and an implementation is held to them:

- **`~~~` is a fence.** A tilde run of three or more opens a block exactly as a
  backtick run does. Tildes are how a plan quotes markdown that itself contains
  backtick fences, so a reader that does not see them cannot read a plan that
  quotes the format. A bare `~~~` line therefore opens a fence, and an unclosed
  one runs to the end of the file.
- **Nesting is the rule, not parity.** An implementation must record the opening
  fence's character and run length and close only on a bare run that matches, so
  a longer fence may contain shorter ones. A reader that instead flips a flag on
  every fence-looking line closes a four-backtick block on the first
  three-backtick line inside it: the `## ` lines after that point become
  chapters, the plan's own `## Tasks` becomes code, and whether the plan is
  accepted at all turns on how many inner fence lines it happens to contain.
  That is not a property of the format, and text pasted into a plan — a forge
  comment, an issue body, a transcript, a truncated quotation — can carry any
  number of them.

The frontmatter delimiter is not a fence and is not governed by this section: it
is `frontmatter` above, opened and closed by a line that is exactly `---`.
The lines between those two delimiters are YAML, in `frontmatter` and in
`task_metadata_frontmatter` alike, and no reader takes one of them as a fence or
as any other production of this grammar. A line of backticks in a YAML value
opens nothing, and a `### <kind> <id>: ` or `**State:**` line in one is neither a
task node nor its metadata. Which of the two blocks a file has is decided by how
the command loaded it, never by where the file sits: a file given as the plan is
read as one even inside a workspace's `tasks/` directory, and a file the loader
read tickets from under a workspace's `tasks/` or a project's `basin/` is a task
file, however its path is spelled.

`````markdown
# Rhei: A plan that quotes a plan

## Notes

~~~markdown
## Tasks                          ← content: the tilde run above opened a fence
### Task demo-1: an illustration  ← content: not a task node
~~~

A transcript someone pasted, in a fence one backtick longer than it contains:

````markdown
```console
$ rhei validate plan.rhei.md
## Terms                          ← content: the run above is three backticks,
                                    too short to close a four-backtick fence
````

## Tasks

### Task real-1: the only task
**State:** pending
`````

### 2.2. The Retired `**States:**` Line

A plan once named its state machine on a `**States:** <name>` line after its
header. The line is no longer part of the language, and it is **refused rather
than ignored**: a line beginning `**States:**` anywhere in a `rhei_document`, a
`workspace_index` (`index.rhei.md`) or a `panta_manifest` (`index.panta.md`) is
a parse error. Dropping it silently would leave a tree that was written to run
under one machine running under whichever `states.yaml` [§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution) now finds, with
nothing to say the machine changed; refusing it makes the moment the line is
deleted the moment the machine moves, and `rhei states` shows where it moved
to.

The error names the file and the line number, and its remedy is to delete the
line, never to change it — there is no value it could be changed to:

```text
error: panta/tool-reports/index.panta.md:2: `**States:**` is no longer part of the
  plan language — delete this line. A rhei runs under the `states.yaml` in its own
  directory, else the project's `states.yaml`, else the built-in `rhei` machine;
  `rhei states` shows which one it resolves.
```

The closing help repeats the precise edit: delete line N of the actual source
file. When a project loads a nested rhei or workspace index, this is the file
containing the retired line, not the outer project or the path used to invoke
the command. It never points at a task's `**State:**`, `**Prior:**`, or
`**Assignee:**` metadata, and the diagnostic carries no generic structural
`Hint:`. An offered retry after deletion preserves the invoking command and
supplied arguments, quoted for the shell, as required by
[§FS-rhei-errors.1.2](rhei-errors.spec.md#12-help), including in JSON `error.help`
and `run`'s loader refusal. Deleting that line from an otherwise valid document
allows validation to succeed; the refusal and state-machine resolution rules
are unchanged.

The refusal is a parse error, so every command that reads the document refuses
it, the read-only ones included: `rhei list`, `rhei validate`, `rhei states`,
`rhei render` and `rhei viz` exit non-zero on such a tree exactly as
`rhei run` does. A shell completion request reading the same tree offers no
candidates rather than printing the error over the prompt.

Two places are not refused, because the line never meant anything there and no
machine changes because of it:

- **Inside a fenced code block** ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)), where every line is content, so a
  document can still quote the old syntax.
- **In a task body or a workspace task file.** The grammar never gave the line
  a meaning below the header, so it is ordinary task text, like any other bold
  line past the metadata block.

### 2.3. The Header

The header is the line a document's name and title are read from: `# Rhei: <title>`
in a plan or a workspace index, `# Panta: <title>` in a project manifest. It is
matched on the line with its surrounding whitespace removed, and any whitespace
separates its parts, so `#  Rhei: Release` and `#<TAB>Rhei: Release` are the same
header as `# Rhei: Release`. Whatever rhei writes uses one space, and rhei does not
rewrite an author's spacing.

A line that reads like a header inside a fenced block is content, by the rule of
[§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks), so a document may quote a header above its own. The first such line
outside a fence is the header. A later one is content as well: it names nothing, and
a `---` block under it is not frontmatter. Such a document is outside the grammar, and
it is read this way rather than refused.

The productions of section 2 start at the header. What the parsers accept above it
is content that no production describes, in `rhei_document`, `workspace_index` and
`panta_manifest` alike.

A document's frontmatter is the `---` block the parsers read under its header. Blank
lines and fenced blocks are passed over on the way to it, and the block is there only
if the next line is `---`. A `---` in a fence above the header, or below any other
content under it, is content.

Every command that looks for the header or the frontmatter finds the ones the parser
reads. A document `rhei validate` accepts is therefore one whose frontmatter every
command can write: over the block where it stands, or, with none, in a new block
directly under the header. The header and every line above it keep their text, and
neither the header's spacing nor a quotation above it may stop that write or move it.
A frontmatter write does not keep line endings: every line break in the document it
leaves is a newline alone, so a CRLF document comes out LF.

### 2.4. Node Headings

A node heading is matched after removing the physical line's leading and
trailing Unicode whitespace. One or more Unicode whitespace characters
separate the hashes from the kind, the kind from the id, and the colon from
the title. Thus two leading spaces, a tab after the hashes, or a tab before
the id do not change the node a heading declares. The id remains immediately
followed by its colon; the kind, id, title and three-to-six-hash depth still
obey the node-heading productions. Trimming and separator recognition do not
normalize the authored line.

Every command that locates a task or finds the end of its body must recognize
the same node headings as the parser. A parser-accepted heading must therefore
be found for state rewriting and must bound the preceding task's result
insertion, in both single-file plans and workspace task files. Recognition
still respects document roles, frontmatter as YAML, and fenced quotations
([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks));
a heading-shaped line there is not a task or a body boundary.

## 3. Semantic Constraints

Beyond the syntactic rules, the following semantic constraints must be validated:

The grammar tolerates optional blank lines immediately after `## Tasks` in a
single-file plan and at the start of a workspace task file. Implementations
should accept those blank lines in both formats.

Throughout this specification, a *task node* means any authored node entry at
heading level `###`, `####`, `#####`, or `######` whose keyword is declared in
`structure.nodeKinds` (or the default `[task]` when omitted). Root task nodes
live directly under `## Tasks`; deeper task nodes are children of the nearest
shallower task node above them.

Throughout this specification, a *terminal state* means any state marked
`final: true` in the active state machine. In the built-in `rhei` machine, the
terminal state is `completed`.

Throughout this specification, a *leaf task node* means a task node with no
child task nodes. A **non-leaf task node is a task in its own right**: it
carries its own `**State:**`, its own journey through the machine, and its own
result. Nothing derives a parent's state from its children — no command stamps
a parent terminal because its descendants are ([§FS-rhei-panta.6.3](rhei-panta.spec.md#63-completion-and-rollup)) — because
once the children are finished the parent may still owe the verification,
review, or integration its machine declares.

Exactly one invariant ties a parent to its children, and it is a property of
the graph rather than of any one command: **a task node may enter a terminal
state only after every one of its descendants is terminal.** Because it is
structural, it is enforced on the shared transition path, identically for every
verb that can move a task ([§FS-rhei-transition-cmd.3.1](rhei-transition-cmd.spec.md#31-descendants-first-on-terminal-entry)); a resting violation is
a `rhei validate` **error** ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)).

Work eligibility follows from that invariant: **a non-leaf task node is
workable only once all of its descendants are terminal.** The same rule governs
manual claim selection ([§FS-rhei-next.3](rhei-next.spec.md#3-default-behavior-claim-mode)) and autonomous scheduling
([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)), so a parent and one of its own descendants are never worked
at the same time, and a parent is never scheduled ahead of the subtree it
integrates. A leaf task node satisfies the rule trivially.

One declared exception refines the eligibility rule without touching the
invariant: a task whose current state is a *supervising* state
([§FS-rhei-supervision](rhei-supervision.spec.md#fs-rhei-supervision-subtree-supervision-specification)) is worked *between* its descendants rather than only
after them. The engine wakes it at checkpoints of its subtree and holds the
subtree while it is owed a visit or running, so a supervisor and one of its
descendants are still never worked at the same time, and the supervisor may
still enter a terminal state only after every descendant is terminal. The
hold/release rule is specified in [§FS-rhei-supervision.3](rhei-supervision.spec.md#3-hold-and-release).

Dependency readiness requires successful terminal dependencies: a task is ready
with respect to `**Prior:**` only when every referenced dependency is in a
terminal state without cancellation role ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)). State-machine
`instructions` text is descriptive guidance for agents and must not narrow or
override this readiness rule unless the machine introduces a separate normative
field for that purpose.

When frontmatter defines a `structure` map, the following keys are meaningful
to this specification:

- `structure.maxLevels` — maximum allowed **ticket depth**, counted from
  depth 1 at `### <kind> ...` (`#### ` is 2, `##### ` is 3, `###### ` is 4).
  Valid values are `1` through `4`. If omitted, the default is `2`, so a plan
  may nest one level of subtasks without declaring anything. This is the same
  number `rhei list --json` reports as a ticket's `depth`.

  Ticket depth is **not** the project-tree level used by node policy and the
  Plan Root Model below, which counts the virtual Panta root as level 0 and
  rheis as level 1 — so ticket depth 1 is project level 2. `maxLevels` and
  `depth` always speak in ticket depth; `node_policy` selectors and the reserved
  `panta`/`rhei` kinds always speak in project level.
- `structure.nodeKinds` — allowed node-kind keywords for task nodes. Values
  must be unique `IDENTIFIER`s. Parsing and validation normalize them
  case-insensitively. If omitted, the default is `[task]`.

`panta` and `rhei` are reserved node-kind names. `panta` denotes the project
itself and is always the kind of the single virtual root at level 0. `rhei`
denotes a plan (flow) and is the kind of every level-1 node directly under Panta.
Neither `panta` nor `rhei` may appear in `structure.nodeKinds`. `panta` must
never be authored; a level-2-or-deeper node must never use the `panta` or `rhei`
kind.

**Plan Root Model**

The level-0 root node is **Panta**, the project root ([§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis)). Panta is
virtual: it is not authored in markdown, has no `**State:**`, `**Prior:**`,
`**Assignee:**`, or `> **Result:**` line, and is not persisted as a node in any
plan file or workspace task file. Runtime commands must not claim, transition,
complete, cancel, or reset Panta. Its rheis are the level-1 nodes beneath it; a
ticket (a `task`-kind node) is level 2 or deeper. The exact id-extension and
load rules for this hierarchy are specified in [§AR-rhei-panta](../architecture/rhei-panta.spec.md#ar-rhei-panta-panta-root-architecture).

`node_policy.root` validates and names the state-machine profile for tools that
model the Panta root internally, but it does not create a persisted or executable
node. UI-level project status, including any `plan_state` shown by visualization
tools, is derived from authored task nodes rather than from a root state field.

The heading keyword is the node kind. By convention, authored headings render
that keyword in Title Case (`task` -> `Task`, `bug` -> `Bug`), but semantic
matching is case-insensitive.

Each node's state policy — which state it starts in and which states it may
ever hold — is resolved from the active state machine's `profiles` and
`node_policy` blocks. The Panta root resolves through `node_policy.root`; all
other nodes resolve through `node_policy.overrides`, then
`node_policy.by_type[<kind>]`, then `node_policy.default`. See the
[States Specification](rhei-states.spec.md#9-node-policy) for the full
resolution order and validation rules.

### 3.1. Dependency Integrity

All task references in `**Prior:**` fields must resolve to existing task nodes
in the same logical plan: in a Single-File Plan that means the same document,
and in a Directory Workspace that means the merged workspace graph across all
task files under `tasks/`. A `**Prior:**` list must not contain duplicate
references, must not reference its own task (self-reference is a 1-cycle), and
must not reference any ancestor of the task. A child task cannot list its
parent as `**Prior:**`; if generated follow-up work must wait for a completed
parent task, author that follow-up as a top-level sibling with `**Prior:**`
pointing at the completed task. Nesting carries no ordering the other way
either: a `**Prior:**` on a parent gates that parent's own visit only and does
not hold its children. A child with no `**Prior:**` of its own is
dependency-ready at once, beside its parent's prerequisites
([§FS-rhei-list.3.1](rhei-list.spec.md#31-what---ready-means)), so each child that must wait for a prerequisite carries the
`**Prior:**` itself. The same holds at every level: a grandchild or deeper
descendant is held only by its own `**Prior:**`, never by one on any of its
ancestors.

```markdown
### Task 2: Implementation
**State:** pending
**Prior:** Task 1, Task 3    ← Task 1 and Task 3 must exist
```

Directory Workspace example:

```markdown
# tasks/backend.md
### Task api: Build API
**State:** pending

# tasks/frontend.md
### Task ui: Build UI
**State:** pending
**Prior:** Task api    ← Valid: resolves across the merged workspace graph
```

When a dependency reference includes a node kind, that kind must match the
declared kind of the referenced node. A kind keyword that is not a declared
node kind of the plan is reported as such; when the reference also resolves to
no task, the error additionally suggests that the author may have pasted a task
*title* — `**Prior:** Design schema` parses as kind `Design`, id `schema` — and
points at referencing the task by id instead. Both checks run in the validator
rather than the parser: a reference may point across rheis in a Panta project
([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)), so the set of declared kinds and the referenced node's kind
are only known once the whole project is loaded.

Invalid child dependency example:

```markdown
### Task fetch-prs: Fetch pull requests
**State:** completed

#### Task fetch-prs.ci-failure-5227: Triage CI failure
**State:** pending
**Prior:** Task fetch-prs    ← ERROR: child cannot depend on its parent
```

A parent's prerequisite, carried by the child that must wait for it:

```markdown
### Task 2: Build on the ground
**State:** pending
**Prior:** Task 1

#### Task 2.1: First part
**State:** pending
**Prior:** Task 1    ← Without this line, Task 2.1 is ready while Task 1 is still open
```

### 3.2. State Validity

All state values must be defined in the associated states configuration resolved
by the state-machine resolution rules in
[State Machine Resolution](#13-state-machine-resolution).

In addition, each authored `**State:**` must be a member of the node's
resolved profile's `allowed` set, as determined by the active state
machine's `node_policy`. A state that is defined in the global `states`
block but excluded from the node's resolved profile is a validation error
on that node.

State-name rendering is normative across the plan and state-machine specs:

- A canonical state name that matches `IDENTIFIER` exactly may be written bare:
  `**State:** pending`.
- Any canonical state name containing whitespace or any character outside
  `IDENTIFIER` must be written in backticks, using the backticked forms shown
  in the examples below.
- Inside the backticked form, `\\` encodes a literal backslash and `\`` encodes
  a literal backtick.
- When related specs describe artifact or transition state names as arbitrary
  YAML strings, this markdown encoding is the corresponding representation in a
  plan file.

When a state machine state declares `visits: <n>`, the authored markdown may
encode later counted visits directly in `**State:**` using a `-<visit>` suffix:

```markdown
**State:** review      ← first visit (implicit)
**State:** review-2    ← second visit
**State:** `human review-3`  ← third visit for a spaced state name
```

The canonical state machine state is the unsuffixed base name (`review`,
`human review`). The suffix is only valid for states that declare `visits`, must
be greater than `1`, and must not exceed the declared visit budget.

Parsing rule for ambiguous names:

1. Remove optional surrounding backticks and first try to match the rendered
   value exactly against a loaded state name.
2. Only if no exact match exists may an implementation interpret a trailing
   `-<digits>` suffix as a counted visit.
3. In that case, the unsuffixed base name must itself exactly match a loaded
   state name, and the parsed visit count becomes the suffix value.

This means a machine that defines a literal state named `review-2` treats
`**State:** review-2` as that canonical state on visit 1. It is only parsed as
"state `review`, visit 2" when no literal `review-2` state exists.

Additional examples:

```markdown
**State:** pending                 ← canonical state `pending`
**State:** `human review`          ← canonical state `human review`
**State:** `qa/review`             ← canonical state `qa/review`
**State:** `security.review-2`     ← canonical state `security.review`, visit 2
**State:** `review-2`              ← either literal state `review-2` or, if absent, state `review` visit 2
```

### 3.3. Acyclic Dependencies

The task dependency graph must be a Directed Acyclic Graph (DAG). Circular dependencies are forbidden:

```markdown
### Task 1: First
**State:** pending
**Prior:** Task 2    ← ERROR: creates cycle

### Task 2: Second
**State:** pending
**Prior:** Task 1    ← ERROR: creates cycle
```

Each cycle is reported as one error, and the text of that error is a function of
the cycle alone, so one fault reads the same in every process and every
validation, whatever else the project holds:

```text
Circular dependency detected among tasks: ["plan.1", "plan.2"]
```

- It names **only the tasks on the cycle**: tasks each reachable from the others
  through `**Prior:**`, and a task whose `**Prior:**` names itself, alone. A task
  that merely waits on a cycle, or sits on a path from one cycle to another, can
  never become ready either, but it is not the fault and no error names it for
  that.
- Cycles that share a task are one cycle and one error, naming all their tasks.
  Cycles that share none are one error each.
- The names are sorted as text, so `plan.10` comes before `plan.2`, and the errors
  are in the order of the name each one lists first.

A write that adds a cycle, adds a task to one, or joins two therefore changes
what is reported and answers for it, and a write that does none of these leaves
the text as it was ([§FS-rhei-new.5.2](rhei-new.spec.md#52-a-create-answers-for-the-errors-it-introduced)).

### 3.4. Hierarchical Task Consistency

Task nodes form a tree. Authored heading depth and task-id path depth must
match:

- a `### <kind> ...` node must use a one-segment id such as `1` or `api`
- a `#### <kind> ...` node must use a two-segment id such as `1.1` or `api.cache`
- a `##### <kind> ...` node must use a three-segment id
- a `###### <kind> ...` node must use a four-segment id

Child task ids must extend their parent id by exactly one segment, and sibling
task ids must be unique within the same parent.

```markdown
### Task 2: Parent Task
**State:** pending

#### Task 2.1: Valid child
**State:** pending

#### Task 3.1: Invalid child
**State:** pending
                         ← ERROR: child id does not extend parent id `2`

#### Task 2.1: Duplicate sibling
**State:** pending
                         ← ERROR: duplicate child id under Task 2
```

Mixed numeric and named path segments are valid so long as the full child id
extends the parent id by one segment:

```markdown
### Task api: Build API
**State:** pending

#### Task api.cache: Add cache layer
**State:** pending

##### Task api.cache.1: Verify cache key behavior
**State:** pending
```

Task id segments are canonical. A numeric segment must be `0` or a decimal
integer with no leading zeroes, and it must fit in the unsigned 32-bit range
`0..=4294967295`. `Task 1` and `Task 01` are not two distinct ids:
`Task 01` is invalid syntax because of the leading zero. `Task 4294967296` is
semantically invalid because the numeric segment is out of range. Result paths,
dependency references, rendered ids, and uniqueness checks all use the canonical
task id written in the plan.

Task depth must not exceed `structure.maxLevels`.

### 3.5. Identifier Uniqueness

Task ids must be unique across the entire plan. In a Single-File Plan, two
task nodes with the same id are an error. In a Directory Workspace, two task
nodes with the same id across *any* files within the `tasks/` directory are an
error.

In a Panta Project, each ticket's project-wide id is its rhei id joined with its
rhei-local id (rhei-local `1` under rhei `auth` is `auth.1`; rhei-local `3`
under the synthetic basin rhei is `basin.3`). Uniqueness is checked on these
fully-qualified ids across the whole project, and rhei ids must themselves be
unique across the project directory plus the optional synthetic `basin` rhei.
Because the rhei
id prefixes every ticket beneath it, authors only need rhei-local uniqueness
within each rhei plus unique rhei ids. Authored rhei-local ids and heading depth
are validated per rhei exactly as in a standalone plan
([§FS-rhei-plan-language.3.4](rhei-plan-language.spec.md#34-hierarchical-task-consistency)); the Panta prefix is applied at merge and is not
authored into task headings.

### 3.6. Link Integrity

All relative markdown links (`[text](target)`) in content sections and task
node content must resolve to existing files. In a Single-File Plan, links
resolve relative to the directory containing the plan file. In a Directory
Workspace, they resolve relative to the workspace root, meaning the directory
containing `index.rhei.md`, even when the link appears in a nested file under
`tasks/`.

A link refused because its target does not exist names the base it was
resolved against and the path it tried, not only the target as written: in a
Directory Workspace it says that links resolve against the workspace root and
names that root, and in a Single-File Plan it names the plan file's directory.
A link written relative to a nested task file is the one that looks right on
disk and is refused, so the refusal is where the rule is taught.

External URLs (`http://`, `https://`, `mailto:`), and fragment-only anchors (`#section`) are not checked. When a link contains a fragment (`file.md#section`), only the file portion is verified.

A link inside a fenced code block ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)) or inside an inline
code span is an illustration of the format, not a reference to a file, and is
not checked. A plan that documents how to write a task quotes links that were
never meant to resolve, in a content section as in a task body. The fence rule
here is the one the structural scan reads, not a second one: a `~~~` run opens a
block, only a bare run of the opening character at least as long closes it, and
an unclosed fence runs to the end of the text that opened it.

For Directory Workspaces, implementations must not resolve `./` or `../`
against the physical path of the task file that contains the link. This keeps
links stable when tasks move between files or when task files are nested under
`tasks/`.

For workspace-relative validation, implementations must join the relative
target to the workspace root and then normalize `.` and `..` path segments. If
the normalized path escapes the workspace root, the link is invalid.
Containment is judged before existence: an escaping link is refused whether or
not a file exists where it lands, and the refusal says the link leaves the
workspace root, naming that root, rather than that a file is missing. A target
that leaves the root and comes back (`../<workspace>/docs/x.md`) normalizes
inside it and is checked like any other link. Containment is a Directory
Workspace rule only: a Single-File Plan's links may reach above the plan file's
directory. In a Panta project each link is held to the rule of the rhei that
owns it ([§AR-rhei-panta.5](../architecture/rhei-panta.spec.md#5-execution-root-and-per-rhei-runtime)).

```markdown
## Overview
See [the spec](specs/language.md) for details.    ← specs/language.md must exist

### Task 1: Setup
**State:** pending

Read [guide](https://example.com/guide)           ← OK: external URL, not checked
See [section](#overview)                           ← OK: fragment-only, not checked
See [missing](docs/nonexistent.md)                 ← ERROR: file does not exist
```

Directory Workspace example with a nested task file:

```markdown
# <workspace>/tasks/backend/api.md
### Task api: Build API
**State:** pending

See [guide](./docs/guide.md)        ← resolves to <workspace>/docs/guide.md
See [shared](shared.md)             ← resolves to <workspace>/shared.md
See [protocol](specs/http.md#post)  ← checks <workspace>/specs/http.md only
See [notes](#api-notes)             ← fragment-only anchor, not checked
```

### 3.7. Node Kind Validity

The heading keyword for each task node must be listed in `structure.nodeKinds`.
When `structure.nodeKinds` is omitted, only `Task` is valid.

Example:

```markdown
---
structure:
  nodeKinds: [task, bug]
---

## Tasks

### Task 1: Stabilize release
**State:** pending

#### Bug 1.1: Fix crash in cache warmer
**State:** pending        ← Valid

#### Spike 1.2: Unknown category
**State:** pending        ← ERROR: `spike` is not a declared node kind
```

### 3.8. Result Block Consistency

When a task contains a `> **Result:**` block, that block must describe the
enclosing task itself. Text and target are validated **as a pair**: both name
the same ticket, in the same form.

Commands writing a result block must place it in that task's own body, before
the next node heading recognized under
[§FS-rhei-plan-language.2.4](rhei-plan-language.spec.md#24-node-headings),
regardless of that heading's whitespace. The following task retains its state
and body and must not acquire its neighbour's result block.

Result lookup, including prompt memory's fallback to a legacy rhei-local
artifact, ignores markers inside fences using [§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks).
A quoted marker cannot replace or hide the real marker after the quotation.
The qualified result file still takes precedence when it exists, and fallback
targets must remain relative paths without parent-directory traversal under
the owning execution root.

- The link text must equal the enclosing task's `task_id`, and the target path
  must be `runtime/results/<task-id>.md` using that same id.
- Because every ticket gained a rhei prefix when bare rheis became implicit
  Pantas ([§FS-rhei-panta.6.3](rhei-panta.spec.md#63-completion-and-rollup)), the id may be written in either form: the
  project-qualified id (`[auth.1](runtime/results/auth.1.md)`) that commands
  write from here on, or the **legacy rhei-local** id
  (`[1](runtime/results/1.md)`) left in plans completed before that change.
  Both validate; there is no migration pass, and no command rewrites the
  result link of a ticket it is not completing. `rhei complete` refreshes the
  completed ticket's link to the qualified artifact it writes
  ([§FS-rhei-panta.6.3](rhei-panta.spec.md#63-completion-and-rollup)).
- A link that **mixes** the two forms (`[auth.1](runtime/results/1.md)`), or
  names any other id, is an error — it would point at an artifact that does not
  hold this ticket's result.

A result block is optional syntax, but it has a lifecycle invariant:

- A non-terminal task must not contain a result block.
- A terminal task may contain one valid result block. Validation does not
  require every terminal task to have one, because terminal states can be
  reached by commands other than `rhei complete` and by imported plans.
- `rhei complete` must create or preserve exactly one valid result block for a
  successful non-cancelled terminal completion.
- Every successful terminal entry, including `rhei transition` and an
  operator-forced entry, performs the shared terminal finalization and leaves
  exactly one valid result block ([§FS-rhei-complete.3](rhei-complete.spec.md#3-result-file)). A forced exit from a
  terminal state removes that block while preserving the append-only result
  file; a later final re-entry appends its fresh result and restores one block.
- `rhei reset` removes result blocks along with other runtime completion
  artifacts.

Example:

In a rhei whose id is `web` (from `web.rhei.md` or the directory `web/`):

```markdown
### Task api: Build API
**State:** completed
> **Result:** [web.api](runtime/results/web.api.md)  ← Valid (qualified)

### Task ui: Build UI
**State:** completed
> **Result:** [ui](runtime/results/ui.md)            ← Valid (legacy rhei-local)

### Task docs: Write docs
**State:** completed
> **Result:** [web.docs](runtime/results/docs.md)    ← ERROR: mixes the two forms

### Task cli: Build CLI
**State:** completed
> **Result:** [web.api](runtime/results/web.api.md)  ← ERROR: references a different task id
```

`result_block` is validated by this task-local rule rather than by the general
link-integrity check above. The file may be created later by runtime commands
such as `rhei complete`.

### 3.9. Terminal Tree Coherence

A task node in a terminal state must not contain any non-terminal descendants.

```markdown
### Task 2: Parent
**State:** completed

#### Task 2.1: Still open
**State:** pending        ← ERROR: terminal parent with non-terminal child
```

### 3.10. State Artifact Contracts

The active state machine may declare required file `inputs` and `outputs` for a
state. These contracts are part of execution semantics, not markdown syntax:

- Entering a state may require one or more input files to already exist.
- Leaving a state may require one or more output files to have been written.
- Artifact paths are resolved relative to the plan root (single-file plan) or
  workspace root (directory workspace).

This section is normative for artifact-path resolution across the Rhei spec
set. The execution root is defined as:

- The directory containing the `.rhei.md` plan file for a Single-File Plan.
- The directory containing `index.rhei.md` for a Directory Workspace.

When related specs describe artifact `path` values as "workspace-relative"
templates, they mean relative to this execution root. In other words, the same
artifact template is interpreted relative to the single-file plan directory in
single-file mode and relative to the workspace root in directory-workspace
mode.

This execution root is the Rhei artifact root, not necessarily the subprocess
checkout root. Agent subprocess cwd resolution is defined by the agents spec so
repository-root instruction files and task worktrees can be used without moving
Rhei runtime artifacts ([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)).

Because artifact existence depends on runtime workspace state, this constraint
is enforced by execution commands such as `rhei transition`, `rhei complete`,
`rhei run`, and `rhei next`, rather than by pure syntax validation of markdown
alone. When a transition also declares `on_leave` or `on_enter` callbacks,
those callbacks are optional per edge: an omitted callback is treated as
implicit success.

This section is canonical for artifact enforcement order across commands:

| Command | Enforced artifacts | Ordering |
|---------|--------------------|----------|
| `rhei next` | Current-state `inputs`; source `outputs` and effective-target `inputs` when a claim advances | Before a task is claimable, resolve the current state's inputs. Required inputs must exist; optional inputs are resolved and exposed but missing optional inputs do not block. Claim mode acquires the selected plan destination's canonical sibling sidecar and re-reads the current pathname before repeating the applicable automatic or explicit readiness check. A passive initial state selected automatically, or an eligible passive state selected explicitly, may advance one non-terminal edge as defined in the next-command spec; that shared transition path checks source outputs after `on_leave` and effective-target inputs before persistence. State, metadata, ownership, callbacks, and the one ledger entry share the claim transaction. `next --peek` does not acquire a writer sidecar, check outputs, run callbacks, write state, or write result files. |
| `rhei transition` | Source-state `outputs`; target-state `inputs`; the target's terminal result | After the compare-and-swap guard and edge validation, execute `on_leave` unless skipped. Then check required source outputs — skipped when the effective target has cancellation role ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)), which abandons the work rather than finishing it — resolve target inputs for the final target state, and reject before the state write if any required artifact is missing. Optional target inputs are skipped for blocking but still resolved. When the final target is `final: true`, its implicit terminal result is checked at the same point ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)): a non-empty `runtime/results/<task-id>.md` or a `--result` message, or the transition is rejected before the state write. Write the target state, execute `on_enter` unless skipped, atomically persist the task file, then append the transition audit entry to `runtime/state-transitions.log` and, for a terminal target, the terminal finalization. |
| `rhei complete` | Source-state `outputs`; completion-target `inputs`; the completion target's terminal result | Select the non-cancelled terminal completion target first, then use the same transition artifact order as `rhei transition`, carrying `--result` as the terminal result. `rhei complete` adds no artifact rule of its own; its target never has cancellation role, so the cancellation waiver never applies to it. |
| `rhei run` | Current-state `inputs`; source-state `outputs` for successful work; target-state `inputs`; the selected target's terminal result | Before spawning work, the ready-set scan checks current-state required inputs and skips missing optional inputs for blocking. After a subprocess exits `0`, required source outputs are part of the completion condition; if any are missing, no transition fires, the task stays in its current state, it is not spawned again within the pass, and the run continues with the other claimable tickets in both execution modes ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 5). When the transition the run would select lands on a `final: true` state, the ticket's non-empty `runtime/results/<task-id>.md` — or, per invocation of a fanned-out state, its own fragment under `runtime/results/<task-id>/<state>/<visit_count>/` — is part of that same completion condition and a missing one is reported exactly like a missing required output ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop), [§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition), [§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). Non-zero, timeout, and tooling-failure routes select error transitions as specified by `rhei run`, do not require normal source outputs, and carry an engine-written result message when they land on a terminal state. For any selected target transition, required target inputs are checked before the state write and optional target inputs do not block. A successful-work transition also re-checks source outputs after `on_leave` and before the state write. Result-file writes, if any, happen only after the transition succeeds. |

One artifact in the table is never declared: the terminal result. Every `final:
true` state requires a non-empty `runtime/results/<task-id>.md` on the edge into
it, checked where that state's `inputs:` are checked, on every path. It is
specified in [§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result) and enforced in [§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry).

For every declared input, required or optional, implementations resolve the path
and expose the path and existence flag to templates, agents, and programs.
`optional: true` is valid only on inputs. Outputs are always required when
declared, and a missing output blocks the transition out of the source state
except for the `rhei run` failure, timeout, and tooling-unavailable routes
described above, and except on a transition into a cancellation-role state ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)).
Cancellation abandons the work, so the source state's artifact contract is
moot: there is no output to require of a step that is not being finished. The
terminal-result obligation is *not* waived with it — a cancel into a cancellation-role terminal
still needs a `--result` message or a result already on disk, because a
cancelled ticket still has to say why.

Examples:

```markdown
# Single-file plan at /repo/plans/release.rhei.md
Artifact path: runtime/reviews/release.md
Resolves to: /repo/plans/runtime/reviews/release.md

# Directory workspace at /repo/release/index.rhei.md
Artifact path: runtime/reviews/release.md
Resolves to: /repo/release/runtime/reviews/release.md
```

### 3.11. Task Execution Overrides

A task may pin the execution identity used when an agent works that task,
independent of the per-state `target` declared by the active state machine
([§FS-rhei-states.1.2](rhei-states.spec.md#12-per-state-fields)). Two optional, mutually exclusive metadata fields express
this at two altitudes:

- `**Model:**` overrides only the *model* dimension. Each state the task enters
  keeps its own agent, mode, and provider; only the resolved model is replaced.
  This is the common case: capability and cost are properties of the work item,
  while agent identity is a property of the phase.
- `**Target:**` overrides the *full* execution identity using an inline target
  selector — one of the four `<agent>[<mode>]:<provider>:<model>` forms defined
  in [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification). It replaces the agent, mode, provider, and model the state
  would otherwise resolve.

Neither override replaces state `effort`. Effort is state policy rather than
execution identity: `**Model:**` carries it to the substituted model, and
`**Target:**` maps it through the newly effective agent profile. A
`target_locked` state continues to reject both overrides for the existing
identity reason; the lock does not otherwise alter effort.

Both fields, when present, apply in **every** state in which the task is run by
an autonomous agent — the override follows the work item across its lifecycle
rather than belonging to a single phase. They have no effect in states that
perform no autonomous agent work (human-gated states, program states).

**Mutual exclusivity.** A single task must declare at most one of `**Model:**`
or `**Target:**`. Declaring both is a validation error, because a `**Target:**`
selector already carries a model and the combined intent would be ambiguous.

**Validation.**

- `**Target:**` must be a non-empty string matching one of the selector forms
  in [§FS-rhei-states.1.3](rhei-states.spec.md#13-validation-rules), and its `<agent>`, `<mode>`, `<provider>`, and
  `<model>` segments must resolve under the same rules a state `target` is held
  to.
- `**Model:**` must name a model profile available to the active state machine —
  the same membership check applied to a state's `model` field
  ([§FS-rhei-states.1.3](rhei-states.spec.md#13-validation-rules)).
- A task override on a *fanout* state — one declaring `all_targets` or
  `all_models` — is a validation error. Fanout means "run once per declared
  target," which a single per-task identity contradicts. A future revision may
  relax this.
- A task override targeting a state that declares `target_locked: true`
  ([§FS-rhei-states.1.2](rhei-states.spec.md#12-per-state-fields)) is rejected: such states pin an execution identity that
  is essential to the phase and must not be reassigned per task.

**Resolution precedence.** A task override sits between the command-line
override and the state in the agent/model resolution chain
([§FS-rhei-agents.1.4](rhei-agents.spec.md#14-resolution-order)):

```
CLI agent/model dimensions  >  task **Target:** / **Model:**  >
ordinary state target / legacy model+agent  >  settings defaults
```

`**Target:**` is resolved exactly as a state `target` selector. `**Model:**`
resolves the state's identity normally and then substitutes the model segment,
whether the state used a modern `target` selector or the legacy `agent`+`model`
split. A supplied CLI agent or model then replaces only that dimension of the
selected single identity; an unspecified CLI dimension retains the task or
state value.

The fanout and `target_locked` validation rules above restrict task metadata,
not run-level flags. CLI agent/model dimensions therefore remain effective on
an ordinary `target_locked` state. They do not alter `all_targets`, whose
selectors retain their encoded identities, or the legacy `all_models` model
fanout. Task overrides remain forbidden on both fanout forms and on
`target_locked` states.

Example — two sibling tasks in the same state, executed with different models:

```markdown
### Task 7: Tricky migration
**State:** pending
**Model:** claude-opus-4-7

### Task 8: Routine follow-up
**State:** pending
**Prior:** Task 7
```

Both tasks pass through the same states, but Task 7 runs on `claude-opus-4-7`
in every agent state while Task 8 uses each state's default model.

### 3.12. Task Exports

A task hands work product to later tasks by publishing a named **export**. The
producer declares what it publishes and the consumer declares what it reads,
both in task metadata:

```markdown
### Task 1: Design the session API
**State:** completed
**Provides:** api-contract

### Task 2: Implement the client
**State:** pending
**Prior:** Task 1
**Consumes:** 1:api-contract
```

An export is a file at a path derived from the producing task's id and the
export name, under the execution root of the rhei that owns that task:

```text
runtime/exports/<task-id>/<name>.md
```

The path is a convention, not a template: it is keyed by the *task*, never by
the state that happened to write it. A consumer resolves it from the plan graph
alone, so producer and consumer need not share a state machine, a workflow
phase, or even a rhei — the export of a cross-rhei prior resolves under that
prior's own root ([§FS-rhei-panta.6.1](rhei-panta.spec.md#61-readiness-and-rhei-next)).

This is a plan-level handoff, deliberately outside the state machine. State
handoffs ([§FS-rhei-states.3.2](rhei-states.spec.md#32-state-handoffs)) carry notes between the states of *one* task and
are declared in `states.yaml`; exports carry work product between *different*
tasks and are declared in the plan, because the dependency graph — not the
workflow — is what orders them. That sentence generalizes past exports
to the whole shape decision in [§FS-rhei-shape.2](rhei-shape.spec.md#2-the-memory-test).

**Fields.** `**Provides:**` is a comma-separated list of export names.
`**Consumes:**` is a comma-separated list of `<task-id>:<name>` references. An
export name starts with a letter or digit and continues with letters, digits,
`.`, `_`, or `-`, so that it is safe as a path segment. Both fields are
optional; both follow `**State:**` as every metadata field does. Repeating a
name within one task's `**Provides:**`, or repeating a reference within one
task's `**Consumes:**`, is a parse error: the first leaves a consumer no way to
say which export it meant, the second is a leftover from an edit.

#### 3.12.1. Declaration Integrity

`**Consumes:**` declares export data-flow for prompt injection; it is not a
filesystem visibility or access-control boundary. A worker can read undeclared
sibling exports under `runtime/exports/`, consistently with the project memory
map ([§FS-rhei-memory.1.1](rhei-memory.spec.md#11-everything-before-is-reachable) [§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)). A template that needs a blind round should schedule its
participants concurrently and brief them not to inspect sibling exports. Those
measures reduce accidental cross-reading; neither enforces blindness once an
export exists. `**Prior:**`, not `**Consumes:**`, determines readiness.

Every `**Consumes:** <producer>:<name>` reference must satisfy all of these
conditions when the plan is validated:

- `<producer>` resolves to another task, and is neither the consumer itself nor
  one of its ancestors;
- that producer declares `<name>` in its own `**Provides:**`; and
- that producer appears directly in the consumer's own `**Prior:**` field.

A transitive dependency does not satisfy the last condition, and
`**Consumes:**` never creates or implies a dependency. Keeping the direct edge
authored makes readiness, `rhei list --blocked`, and graph rendering agree with
the handoff a reader sees. An unused `**Provides:**` is valid: an export may be
for a human or a consumer not yet written. Consumes is data flow, not an access
boundary; it neither restricts which files a worker may read nor changes
readiness independently of `**Prior:**`.

The rule has no inferred-age or unversioned legacy exception: identical plan
text has identical validity whether it was just authored or laid before the
rule existed. An otherwise-valid old-shape plan is brought into the current
language explicitly with
`rhei migrate export-priors` ([§FS-rhei-migrate](rhei-migrate.spec.md#fs-rhei-migrate-rhei-migrate)); validation and execution remain strict and read-only until that
operation authors the missing direct edges.

When a consumed export reference resolves, an exclusion may never overlap it;
[§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions) defines the overlap rule and makes that contradiction a validation error.

#### 3.12.2. Consumer Availability

Before composing a consuming agent's prompt, Rhei resolves every referenced
file under the producing task's execution root and requires it to contain at
least one non-whitespace character. Missing, zero-byte, and whitespace-only
exports are unavailable. All unavailable exports are reported together and the
consumer is not spawned; its state remains unchanged so the same task can be
retried after repair. A cross-rhei producer, including one outside a narrowed
run's candidate set, keeps its own execution root.

Only after this preflight succeeds does Rhei inject the exports under
`## Consumed Exports`, in `**Consumes:**` order
([§FS-rhei-agents.3.3](rhei-agents.spec.md#33-consumed-export-preflight)). A declared export's path remains a normal
root-confined artifact path: an escaping relative path is refused, and a file
left under a pre-qualification task id is diagnosed with a rename hint rather
than treated as valid content.

#### 3.12.3. Producer Completion Obligation

Before a task enters a `final: true` state, every export named by its
`**Provides:**` must exist under that task's execution root and contain at least
one non-whitespace character. The check uses the effective target after any
`on_leave` callback redirect and happens before target inputs, terminal-result
recording, the state write, `on_enter`, the transition ledger, or the result
link. A refusal therefore leaves no false successful completion behind. Source
state `outputs:` are checked first when they apply; their file-existence
semantics do not change.

Only the reserved `cancelled` state (including its accepted `canceled`
spelling) waives this obligation. Any other terminal state, including one named
`failed`, owes its exports. The obligation is shared by manual transition and
completion commands, agent or program exits, callback-only advancement, and
callback redirects ([§FS-rhei-transition-cmd.3.3](rhei-transition-cmd.spec.md#33-declared-exports-on-terminal-entry)). Export files are plain nonblank text;
schemas, required headings, and per-export validation commands are outside this
contract.

### 3.13. Task Read Exclusions

A task may declare source artifacts that its agent must not read. The field is
task-level, optional, and occurs after `**Consumes:**` and before assignee or
execution overrides:

```markdown
**Excludes:** checkout=notes/private.md, artifact=runtime/reviews/, review.2:statement
```

`checkout=<path>` is relative to the task's effective checkout, including a
task-specific worktree. `artifact=<path>` is relative to the execution root of
the rhei that owns the task. An export reference uses the grammar of
`**Consumes:**`: a local task wins; otherwise a name-led dotted id remains
project-qualified and resolves through the merged graph. The referenced task
and export name must be declared, but the export file need not exist.

Authored paths use `/` on every platform and may contain spaces. They may not
be empty, absolute or platform-prefixed, contain `\` or `,`, or contain empty,
`.` or `..` components. A trailing `/` names a directory recursively; without
it, the entry names exactly one file even before that file exists. Resolution
uses path components, never string prefixes: `private/` covers
`private/note.md`, not `private-copy/note.md`.

Rhei resolves every entry to a logical absolute target beneath its declared
root. It canonicalizes the longest existing ancestor and appends the remaining
components, so aliases through an existing symlink cannot evade the boundary
when the leaf does not yet exist. A symlink and its in-root canonical target
are both targets. A symlink that escapes the declared root is invalid.
Resolution and canonicalization run during validation and again immediately
before each agent spawn. This second pass is authoritative when the filesystem
changed after validation.

Two authored entries are duplicates when their logical or canonical targets
are identical, or when one directory entry contains the other target; the
validator reports the redundant spellings rather than silently selecting one.
Containment and equality use normalized path components and resolved identity.
Rhei does not track hard links or content copied to a different artifact: this
is a source-artifact boundary, not content-provenance control.

An exclusion is invalid when its exact or canonical target, or an excluded
ancestor directory, overlaps any of these invocation requirements:

- an export named by the same task's `**Consumes:**`;
- the current task's authored source file, the active state-machine source,
  or the selected `prompt_templates/<name>.md` instruction source;
- a required state `inputs:` artifact or required handoff.

The selected template is a required instruction source, including when reached
through a canonical alias or covered by an excluded directory. Reject that
conflict before composing instructions in both `run` and `next`; never silently
drop the selected template. Loading templates to validate a machine does not
authorize composing their bytes for a task that excludes their source.

An optional prior, child, history, result, brief, checkpoint, context, or
handoff payload may be excluded. Its bytes are then omitted, while the graph
identity and navigation metadata that name the task and artifact remain. A
required-input conflict is invalid rather than being converted to optional
omission. A task that can enter a state with named `snapshot.inherit` may not
declare `**Excludes:**` in v1 ([§FS-rhei-snapshots.11](rhei-snapshots.spec.md#11-validation-rules)).

The resolved entries form one policy reused by prompt composition and process
launch ([§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition)). Plans with no `**Excludes:**` preserve their prior
parse, validation, composition, and execution behavior. Program states,
callbacks, `--no-agent`, and `rhei snapshot continue` do not launch a new agent
under this contract and are unchanged.

### 3.14. Task Snapshot Inheritance Overrides

A task may override the name and lineage axis of the active state's
`snapshot.inherit` rule, or explicitly disable that rule:

```markdown
### Task fix-1: Apply the review
**State:** fix
**Prior:** Task review-1
**Inherits:** reviewed from prior

### Task review-2: Review independently
**State:** review
**Prior:** Task fix-1
**Inherits:** none
```

The value is either `none` or `<snapshot-name> from <axis>`, where `<axis>` is
`self`, `ancestor`, or `prior` and the name obeys the snapshot-name grammar in
[§FS-rhei-snapshots.4.2](rhei-snapshots.spec.md#42-snapshotinherit). The field appears after `**Prior:**` when both are
present and before `**Provides:**`, `**Consumes:**`, `**Excludes:**`,
`**Assignee:**`, `**Model:**`, or `**Target:**`. It may appear at most once. An empty value, an
unsupported axis, extra words, a duplicate, or a recognized metadata field in
the wrong order is a parse error naming `**Inherits:**`.

Omission leaves the state's inheritance rule unchanged. An authored
`<name> from <axis>` replaces only `snapshot.inherit.name` and
`snapshot.inherit.from`, retaining the state's `select`, `compat`, and
`required` values. When the state has no rule, the task value supplies no
selectors and uses the ordinary `compat: native` and `required: false`
defaults. `none` removes the effective inheritance rule for that task; it does
not disable named or automatic emission, artifacts, exports, or handoffs.

Like `**Target:**` and `**Model:**`, the value follows the task through every
autonomous state and counted visit and is re-read immediately before each
spawn. It has no effect on human, final, gating, or program states, and it does
not relax state restrictions such as the prohibition on polling inheritance.
The effective rule and its runtime behavior are defined by
[§FS-rhei-snapshots.4](rhei-snapshots.spec.md#4-state-machine-yaml-grammar).

## 4. Token Types

This section is illustrative and non-normative. A complete implementation must
support every normative grammar production above, including YAML frontmatter,
`**Assignee:**`, and `> **Result:**` blocks. `CodeFence` is listed first because
it decides whether any of the others is a token at all: inside a fenced code
block ([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)) every line is `Text`. A lexer that reduces
`CodeFence` to a boolean flip loses the fence character and run length the
closing rule needs.

For lexer implementation, the following token types are a reasonable minimum:

| Token | Pattern | Example |
|-------|---------|---------|
| `RheiHeader` | `^#\s+Rhei:\s+.*$`, on the line with its surrounding whitespace removed | `# Rhei: My Project` |
| `CodeFence` | A line whose first non-whitespace run is three or more backticks or three or more tildes; the token carries that character, the run length, and whether the rest of the line is blank | a backtick run with the info string `console`; a bare `~~~` |
| `FrontmatterFence` | `^---\s*$` | `---` |
| `FrontmatterYamlLine` | Any line inside frontmatter that is not `---` | `metadata:` |
| `TasksSection` | `^## Tasks\s*$` | `## Tasks` |
| `SectionHeader` | `^## .+$` (matched only if `TasksSection` did not match) | `## Overview` |
| `NodeHeader` | `^(###|####|#####|######) <kind> <id>: .*` | `#### Bug 1.2: Config` |
| `MetadataState` | `\*\*State:\*\* .*` | `**State:** pending` |
| `MetadataPrior` | `\*\*Prior:\*\* .*` | `**Prior:** Bug 1.2` |
| `MetadataInherits` | `\*\*Inherits:\*\* .*` | `**Inherits:** reviewed from prior` |
| `MetadataProvides` | `\*\*Provides:\*\* .*` | `**Provides:** api-contract` |
| `MetadataConsumes` | `\*\*Consumes:\*\* .*` | `**Consumes:** 1:api-contract` |
| `MetadataExcludes` | `\*\*Excludes:\*\* .*` | `**Excludes:** checkout=private.md` |
| `MetadataAssignee` | `\*\*Assignee:\*\* .*` | `**Assignee:** alice` |
| `MetadataModel` | `\*\*Model:\*\* .*` | `**Model:** claude-opus-4-7` |
| `MetadataTarget` | `\*\*Target:\*\* .*` | `**Target:** codex[safe]:openai:gpt-5-codex` |
| `ResultBlock` | `^> \*\*Result:\*\* \[[^]]+\]\([^)]+\)\s*$` | `> **Result:** [task-1](runtime/results/task-1.md)` |
| `Text` | Any other line | Description text |

## 5. AST Node Types

This section is also illustrative and non-normative. It shows one viable shape
for a parser AST, but it is not a complete or exclusive contract.

For parser implementation, the following AST structure is recommended:

```rust
struct Rhei {
    title: String,
    states: String, // state machine name; defaults to "rhei" when omitted
    frontmatter: Option<YamlValue>,
    content_sections: Vec<ContentSection>,
    tasks: Vec<TaskNode>,
}

struct ContentSection {
    title: String,
    content: String,
}

struct TaskNode {
    id: TaskId,
    title: String,
    state: String,
    kind: String,
    prior: Vec<TaskId>,
    inherits: Option<String>,       // normalized task snapshot override or "none"
    provides: Vec<String>,          // export names published (**Provides:**)
    consumes: Vec<ConsumedExport>,  // exports read from prior tasks (**Consumes:**)
    excludes: Vec<Exclusion>,       // authored read exclusions (**Excludes:**)
    assignee: Option<String>,
    model: Option<String>,    // per-task model override (**Model:**)
    target: Option<String>,   // per-task full execution identity (**Target:**)
    content: String,
    result: Option<ResultLink>,
    children: Vec<TaskNode>,
}

struct TaskId {
    segments: Vec<TaskIdSegment>,
}

enum TaskIdSegment {
    // Numeric segments are canonical: no leading zeros and within u32 range.
    Number(u32),
    Named(String),
}

struct ResultLink {
    task_id: TaskId,
    path: String,
}

struct ConsumedExport {
    task: TaskId,
    name: String,
}
```

## 6. Language Classification

The Rhei Plan language is **context-sensitive** because:

1. Child task ids must align with parent task ids and heading depth
2. `Prior` references must resolve to existing task definitions
3. Node-kind keywords depend on plan-level `structure` configuration
4. State values depend on external states configuration
5. State artifact contracts depend on external workspace files at execution time

The language cannot be fully described by a context-free grammar alone; semantic analysis is required for complete validation.

## 7. File Extension

A single-file Rhei Plan document must use the `.rhei.md` extension: the file
stem is the rhei id that prefixes every ticket ([§AR-rhei-panta.3](../architecture/rhei-panta.spec.md#3-identity-and-id-namespacing)), so a plan
without the suffix has no id and the loader rejects it. The bare `.md`
extension remains only for task files under a Directory Workspace's `tasks/`
directory (and basin task files), whose owning rhei supplies the id.

## 8. CLI Command Groups

The `rhei` CLI help currently organizes its subcommands into five groups:

| Group | Commands | Purpose |
| --- | --- | --- |
| **Inspection** | `validate`, `render`, `states`, `list`, `viz` | Read-only commands that examine or render a plan without modifying it |
| **Templates** | `templates`, `instantiate` | Discover and instantiate reusable plan and workspace templates |
| **Execution** | `transition`, `run`, `snapshot`, `next`, `complete`, `reset` | Commands that mutate the plan file or workspace state, or operate on execution runtime artifacts |
| **Setup** | `install-skills`, `completions` | Install packaged Rhei skills and generate shell completion scripts |
| **Info** | `version`, `help` | Meta commands about the tool itself |

`rhei viz` is the read-only **Inspection** command that renders the visualization
behavior surface ([§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization)) as a self-contained HTML page from a plan or
workspace; it appears in the generated help under that group.

## 9. Related Specifications

- [Rhei Language Reference](rhei-language-reference.spec.md) - Entry point for the complete user-authored language surface
- [How Rhei Is Used](rhei-usage.spec.md) - Roles, coordination patterns, and agent workflows
- [Plan Language Usage Guide](rhei-authoring.spec.md) - Practical authoring patterns and walkthroughs
- [States Specification](rhei-states.spec.md) - Defines the states configuration format
- [Transitions Specification](rhei-transitions.spec.md) - Formal state transition system, callbacks, and YAML schema
- [Validate Command](rhei-validate.spec.md) - `rhei validate` semantic checks
- [Render Command](rhei-render.spec.md) - `rhei render` output formats
- [States Command](rhei-states-cmd.spec.md) - `rhei states` state-machine inspection
- [List Command](rhei-list.spec.md) - `rhei list` filter set and output format
- [Next Command](rhei-next.spec.md) - `rhei next` behavioral contract, including `--peek` mode
- [Transition Command](rhei-transition-cmd.spec.md) - `rhei transition` compare-and-swap contract
- [Complete Command](rhei-complete.spec.md) - `rhei complete` behavioral contract
- [Run Command](rhei-run.spec.md) - `rhei run` execution loop under orchestrator authority
- [Reset Command](rhei-reset.spec.md) - `rhei reset` behavior for restoring initial state
- [Completions Command](rhei-completions.spec.md) - `rhei completions` shell completion generation
- [Version Command](rhei-version.spec.md) - `rhei version` component version output
- [State Machine Writer](rhei-state-machine-writer.spec.md) - Designing custom state machines from project specs and teams
