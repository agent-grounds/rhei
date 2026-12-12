# FS-rhei-language-reference: Rhei Language Reference

Rhei must have one canonical language-reference entry point so humans and
agents can quickly answer "what files and syntax make up a valid Rhei
workflow?" without reconstructing the model from scattered feature specs. This
supports readable, reviewable plans and predictable execution. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

This page is the entry point for the Rhei language surface. It does not replace
the narrower normative specs; it maps each language surface to the document
that owns it.

## 1. Language Surfaces

Rhei has four user-authored language surfaces. The first — plan and project
markdown — spans several file kinds; the file-kind map below names each one,
its role, and the spec that owns its grammar and behavior:

| File kind | Role | Owner |
|-----------|------|-------|
| `index.panta.md` | Panta project manifest: title, content; no authored nodes | [§FS-rhei-panta.1](rhei-panta.spec.md#1-what-panta-is), [§FS-rhei-plan-language.1.5](rhei-plan-language.spec.md#15-panta-project) |
| rhei entry (in the project dir) | One rhei per entry — a `*.rhei.md` or a Directory Workspace — discovered at project scope | [§FS-rhei-panta.1](rhei-panta.spec.md#1-what-panta-is), [§FS-rhei-plan-language.1.5](rhei-plan-language.spec.md#15-panta-project) |
| `*.rhei.md` | Single-File Plan: a rhei with its `## Tasks` inline | [§FS-rhei-plan-language.1.1](rhei-plan-language.spec.md#11-single-file-plan-1-agent-or-low-concurrency) |
| `index.rhei.md` + `tasks/**/*.md` | Directory Workspace rhei: manifest plus merged workspace task files. The index carries the workspace's plan-wide frontmatter and is its only writable metadata document; a task file may open with a metadata-only block for the tasks it defines | [§FS-rhei-plan-language.1.2](rhei-plan-language.spec.md#12-directory-workspace-agent-teams-high-concurrency), [§FS-rhei-plan-language.1.4](rhei-plan-language.spec.md#14-directory-workspace-metadata) |
| `basin/` task files (optional) | Unfiled tickets loaded as the reserved synthetic `basin` rhei. Nodes only — no frontmatter of any kind, because the basin's metadata document is the project manifest | [§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis), [§FS-rhei-plan-language.1.5](rhei-plan-language.spec.md#15-panta-project) |

A bare rhei — a lone `*.rhei.md` or workspace with no enclosing
`index.panta.md` — loads as a one-rhei project. Load order, id namespacing,
execution roots, and state-machine binding for all of the above are specified in
[§AR-rhei-panta](../architecture/rhei-panta.spec.md#ar-rhei-panta-panta-root-architecture). Which `states.yaml` governs a rhei is decided by where the file
sits ([§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution)); a `**States:**` line in any of these files is a parse error
([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)). The machine belongs to the
state-machine surface below — not to this map.

The remaining three surfaces:

- State machines: `states.yaml`. Owned by [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification) and
  [§FS-rhei-transitions](rhei-transitions.spec.md#fs-rhei-transitions-rhei-transitions-specification); the per-state `session` field is owned jointly by
  [§FS-rhei-states.1.2](rhei-states.spec.md#12-per-state-fields) and [§FS-rhei-snapshots.4.7](rhei-snapshots.spec.md#47-state-local-continuation).
- Templates and their composition: template directories with `template.yaml`
  plus rendered plan and state files. Template discovery, rendering, and
  single-template instantiation are owned by
  [§FS-rhei-templates](rhei-templates.spec.md#fs-rhei-templates-rhei-templates-specification);
  composition is owned by
  [§FS-rhei-library](rhei-library.spec.md#fs-rhei-library-composition-by-graph-union).
  The two composition surfaces a user authors are `--into`, which unions a
  template into a plan that already exists
  ([§FS-rhei-library.2](rhei-library.spec.md#2---into-placing-a-template-into-a-plan-or-a-project)), and the `includes:` manifest field with its
  optional `under:`, which builds a template out of templates
  ([§FS-rhei-library.6](rhei-library.spec.md#6-includes-a-template-built-from-templates)); the rules that decide when two authored names are
  one definition are owned by [§FS-rhei-library.3](rhei-library.spec.md#3-the-union-rules), and how a placed ticket's
  ids, headings and references are rewritten by
  [§FS-rhei-library.4](rhei-library.spec.md#4-placement-ids-tickets-and-frontmatter). There is no other composition syntax: a
  union renames nothing, so nothing in the result needs a second name.
- Execution references: agent, model, MCP server, skill, snapshot, and program
  references. Owned by [§FS-rhei-agents](rhei-agents.spec.md#fs-rhei-agents-rhei-agents-specification), [§FS-rhei-programs](rhei-programs.spec.md#fs-rhei-programs-rhei-program-states-specification), and
  [§FS-rhei-snapshots](rhei-snapshots.spec.md#fs-rhei-snapshots-rhei-session-snapshots-specification).

The plan and project markdown surface is the primary source of truth for project
membership, task state, dependencies, hierarchy, assignees, and result links.
State machines constrain which states and transitions are legal. Cancellation roles ([§FS-rhei-states.1.4](rhei-states.spec.md#14-reserved-state-names)) and scoped wildcard source sets
([§FS-rhei-transitions.4.6](rhei-transitions.spec.md#46-wildcard-semantics)) are ordinary flat-machine properties. Templates are a
preprocessing layer that materializes ordinary plan markdown and optional state
machines before runtime parsing.

Every file on all four surfaces is read as the text after one leading UTF-8
byte order mark, if the file has one, and loads exactly as the same bytes
without it: a plan's header is still its header, a task file's opening
frontmatter is still read, and a YAML file is still one document
([§REQ-cross-platform.9](../requirements/cross-platform.md#9-an-authored-file-reads-the-same-whatever-editor-saved-it)).

## 2. Reading Path

Use this order when learning or auditing the language:

1. Read [§FS-rhei-authoring](rhei-authoring.spec.md#fs-rhei-authoring-rhei-plan-language-usage-guide) for practical authoring patterns.
2. Read [§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification) for the formal markdown grammar and semantic
   constraints, including Panta Project layout and the checked
   `**Provides:**` / `**Consumes:**` handoff contract
   ([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)).
3. Read [§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis) for project-root behavior and command scope.
4. Read [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification) for the state-machine schema and default states.
5. Read [§FS-rhei-transitions](rhei-transitions.spec.md#fs-rhei-transitions-rhei-transitions-specification) when a workflow depends on explicit transition
   rules, callbacks, visits, polling, or artifact enforcement.
6. Read [§FS-rhei-templates](rhei-templates.spec.md#fs-rhei-templates-rhei-templates-specification) when the authored source is a reusable template
   rather than a concrete plan workspace.
7. Read [§FS-rhei-library](rhei-library.spec.md#fs-rhei-library-composition-by-graph-union)
   when a template is placed into a plan that already exists with `--into`, or is
   built out of other templates with `includes:`. Start at
   [§FS-rhei-library.1](rhei-library.spec.md#1-composition-by-graph-union), which is the composition model, and read
   [§FS-rhei-library.3](rhei-library.spec.md#3-the-union-rules) before authoring a template meant to be placed.

Command specs such as [§FS-rhei-validate](rhei-validate.spec.md#fs-rhei-validate-rhei-validate), [§FS-rhei-migrate](rhei-migrate.spec.md#fs-rhei-migrate-rhei-migrate), [§FS-rhei-next](rhei-next.spec.md#fs-rhei-next-rhei-next), [§FS-rhei-transition-cmd](rhei-transition-cmd.spec.md#fs-rhei-transition-cmd-rhei-transition),
[§FS-rhei-recover](rhei-recover.spec.md#fs-rhei-recover-rhei-recover), [§FS-rhei-retry](rhei-retry.spec.md#fs-rhei-retry-rhei-retry), [§FS-rhei-complete](rhei-complete.spec.md#fs-rhei-complete-rhei-complete), [§FS-rhei-note](rhei-note.spec.md#fs-rhei-note-rhei-note), [§FS-rhei-remove](rhei-remove.spec.md#fs-rhei-remove-rhei-remove), and [§FS-rhei-run](rhei-run.spec.md#fs-rhei-run-rhei-run) define command behavior over the language;
they are not the primary grammar reference. Read [§FS-rhei-recover](rhei-recover.spec.md#fs-rhei-recover-rhei-recover) with
[§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery) when auditing operator recovery or an execution root
blocked by `.rhei/forced-recovery.json`.

## 3. Ownership Rules

Language changes must preserve a single discoverable entry point:

- New syntax in plan markdown belongs in [§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification) and must be
  linked from this page.
- Task read boundaries are authored with `**Excludes:**`; their syntax and
  validation are owned by [§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions), while prompt and process enforcement are owned by
  [§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition).
- The tooling one task needs is authored with `**MCP servers:**` and
  `**Skills:**`, and a state refuses it with `withhold_task_tooling`; their
  grammar is [§FS-rhei-plan-language.2](rhei-plan-language.spec.md#2-grammar-ebnf), and what they mean, how they combine
  with a state's tooling and what validation refuses are owned by
  [§FS-rhei-task-tooling](rhei-task-tooling.spec.md#fs-rhei-task-tooling-tooling-one-task-needs).
- Adding, removing, or renaming a user-authored project or rhei file kind or
  directory must update the file-kind map in [§FS-rhei-language-reference.1](rhei-language-reference.spec.md#1-language-surfaces) in the same change as the
  owning spec edit.
- New state-machine fields belong in [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification) or [§FS-rhei-transitions](rhei-transitions.spec.md#fs-rhei-transitions-rhei-transitions-specification)
  and must be linked from this page when users author them directly.
- Per-state `effort` is authored in `states.yaml`; its syntax and applicability
  are owned by [§FS-rhei-states.1](rhei-states.spec.md#1-schema-additions), while
  agent-native mappings and argument composition are owned by
  [§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents) and
  [§FS-rhei-agents.2.2](rhei-agents.spec.md#22-modes).
- New template syntax or manifest fields belong in [§FS-rhei-templates](rhei-templates.spec.md#fs-rhei-templates-rhei-templates-specification) and must
  be linked from this page.
- Composition semantics belong in
  [§FS-rhei-library](rhei-library.spec.md#fs-rhei-library-composition-by-graph-union);
  additions to `template.yaml` or `rhei instantiate` must also update
  [§FS-rhei-templates](rhei-templates.spec.md#fs-rhei-templates-rhei-templates-specification).
  A composition never adds runtime syntax: it ends in the flat plan and state
  files this page already maps, which is why a new composition surface updates
  these two documents and no grammar.
- The bounds a plan or a machine may author — `transition_limit` on a
  `profiles` entry, and the `defaults.transition_limit`,
  `defaults.invocations_per_day`, `defaults.invocation_lifetime_max` and
  `defaults.spend_per_day` settings keys — together with the `rhei budget`
  commands that read and adjust them, are owned by [§FS-rhei-budgets](rhei-budgets.spec.md#fs-rhei-budgets-bounded-ticket-travel-project-invocations-and-a-days-spend). The `profiles` block that carries
  the field is owned by [§FS-rhei-states.8](rhei-states.spec.md#8-profiles) and the `defaults` block by
  [§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults); neither owns what the values bound.
  `defaults.spend_per_day` is the one of the four with no `profiles`
  counterpart: it is authored on the machine and the project settings tiers
  only, never on a plan or a profile
  ([§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys)). `defaults.clamp_projects` is the one key here that bounds
  nothing: it is authored in the machine settings file alone, where `false`
  makes the project's declared `transition_limit` and `invocations_per_day` the
  ceiling in place of the machine's, and it is refused in project settings, a
  plan and a profile ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from), [§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults)).
- The price book a machine or a project names once — the `defaults.prices`
  settings key — is owned by
  [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection), which says what a selected book
  prices and what it bypasses. The `defaults` block that carries the key is
  owned by [§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults) and its merge and path resolution by
  [§FS-rhei-agents.1.3](rhei-agents.spec.md#13-merge-semantics); neither owns what the book prices. Like
  `defaults.spend_per_day` it has no `profiles` counterpart and is authored on
  the machine and project settings tiers only, but unlike it the key bounds
  nothing: it is the default value of `rhei run --prices`
  ([§FS-rhei-run.2](rhei-run.spec.md#2-options)), which still wins when given.
- The time bound on transition callbacks, `callback_timeout`, is authored on a
  transition rule or at the machine's root of `states.yaml`; its precedence,
  what it bounds, and what expiry does on each platform are owned by
  [§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound), and what `rhei validate` refuses about it by
  [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior).
- A transition's `on_leave` and `on_enter`, and the machine's top-level
  `callbacks:` mapping that resolves a logical callback name, are owned by
  [§FS-rhei-transitions.4.7](rhei-transitions.spec.md#47-callback-declaration) and [§FS-rhei-transitions.4.8](rhei-transitions.spec.md#48-callback-mappings); which values rhei runs
  and which it refuses when the machine loads by [§FS-rhei-transitions.4.7.1](rhei-transitions.spec.md#471-what-rhei-runs).
- New execution references that appear in authored files must identify their
  owner spec from this page.
- Which construct a unit of work becomes — a state, a task, a child task, a
  rhei of its own, or body prose — is owned by [§FS-rhei-shape](rhei-shape.spec.md#fs-rhei-shape-state-task-subtask-rhei-or-prose). It adds
  no syntax, so it appears in no map above; it decides which of the constructs
  those maps already carry an author should write, and every skill that states
  the rule extracts its copy from there ([§FS-rhei-shape.7](rhei-shape.spec.md#7-the-one-normative-copy)).

Task metadata may also control execution without changing the state machine:
`**Target:**` and `**Model:**` select an execution identity
([§FS-rhei-plan-language.3.11](rhei-plan-language.spec.md#311-task-execution-overrides)),
while `**Inherits:**` opts a task into or out of snapshot inheritance
([§FS-rhei-plan-language.3.14](rhei-plan-language.spec.md#314-task-snapshot-inheritance-overrides)).
The plan-language specification owns that markdown syntax; the snapshot
specification owns its lineage, selection, compatibility, and fallback behavior
([§FS-rhei-snapshots.4](rhei-snapshots.spec.md#4-state-machine-yaml-grammar)).

If a feature changes what a valid Rhei workflow can contain, this reference must
be updated in the same change. The goal is not to centralize every rule here;
the goal is to make the authoritative rule easy to find.
