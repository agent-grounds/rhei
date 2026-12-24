# Rhei

Claude Code family agents that `rhei run` spawns use strict MCP configuration.
If you relied on native MCP registrations, see the [compatibility and migration guidance](docs/functional-spec/rhei-usage.spec.md#31-pattern-0-zero-config-agent-execution).

Rhei is an agent runtime for governed work. It turns Markdown workflows into
predictable agent and program execution with explicit state, dependencies,
artifacts, monitoring, snapshots, and reusable templates. The runtime can be
driven from the `rhei` CLI, embedded Rust crates, and language bindings.

## Why Rhei

Rhei is the only agent runtime that combines all of:

- **Markdown is the source of truth.** A plan is a `.rhei.md` file you can read,
  diff, and edit in any editor — not a database, not a chat scratchpad.
- **Explicit prerequisite DAG.** `**Prior:**` declares dependencies, validated
  for cycles, missing references, and kind mismatches.
- **Hierarchical tasks** with configurable depth (`structure.maxLevels` 1–4,
  default 2). A child is the same keyword one heading deeper — `### Task 1:`
  holds `#### Task 1.1:` — so nesting needs no configuration.
- **Custom node kinds.** Plans start with `Task` alone; declare
  `structure.nodeKinds: [task, subtask, bug, spike]` to author `#### Subtask
  1.1: …`, `### Bug 3: …`, or `### Spike 4: …`. The list *replaces* the
  default, so keep `task` in it — and add `subtask` if you want that spelling
  for children. The frontmatter block goes **below** the `# Rhei:` heading, not at
  the top of the file:

  ```markdown
  # Rhei: Beta

  ---
  structure:
    nodeKinds: [task, subtask, bug, spike]
    maxLevels: 3
  ---

  ## Tasks
  ```
- **Pluggable YAML state machines.** Define your own states, allowed transitions,
  per-node-kind profiles, and required input/output artifact contracts per
  state — including counted review loops via `visits: n` and `state-2` suffixes.
- **Multi-agent coordination over git.** Directory Workspace mode shards tasks
  into per-file markdown so swarms can advance in parallel without merge
  conflicts; `rhei transition` provides atomic compare-and-swap on state.
- **Deterministic ready-work selection.** `rhei next` claims the next eligible
  task by terminal-state prerequisites and node policy, no LLM guesswork.
  Pre-commit claim failures restore the task for retry unless restoration fails.
- **Runtime orchestration from CLI or API.** `rhei run` advances ready work
  through state machines, spawns agents or deterministic programs, captures
  logs and artifacts, and exposes the same model through reusable crates and
  bindings. `--until-idle` lets a timer drive it: the run returns at idle with
  the earliest next attempt instead of holding a process. `--strict-inputs`
  seals each rhei's machine, scripts, settings and price book, and refuses to
  start work after one changed until `rhei seal` accepts the change.
- **The whole schedule, before anything runs.** `rhei schedule` projects which
  ticket runs when, alongside what, at which visit, and where the plan stops,
  read-only and under a written outcome policy, through the same scheduling
  decisions `rhei run` makes. See
  [`docs/functional-spec/rhei-schedule.spec.md`](docs/functional-spec/rhei-schedule.spec.md).
- **Parents that supervise, not just integrate.** A state declaring
  `execute_on: <scope>-<event>` turns the task holding it into a *supervisor*: the
  orchestrator wakes it after every finished child, every child transition,
  every finished descendant, or every descendant transition, holds the rest of
  the subtree in between, and lets it steer with
  briefs, appended children, cancellations, and rewrites of steps nothing has
  acted on yet. A review/fix chain no longer runs
  unattended to the end with the parent's context out of the room. See
  [`examples/subtree-supervision/`](examples/subtree-supervision/) and
  [`docs/functional-spec/rhei-supervision.spec.md`](docs/functional-spec/rhei-supervision.spec.md).
- **Full validator.** `rhei validate` checks syntax, state validity, dependency
  integrity, hierarchy/id alignment, link integrity, terminal-tree coherence,
  artifact contracts, and execution references resolved from merged settings.
- **Templates: automate your complex daily routines in minutes.** Capture a
  recurring workflow — code review loops, release checklists, onboarding,
  audits — once as a parameterized template (plan skeleton + state machine +
  typed inputs), then `rhei instantiate` it with concrete values to spin up a
  ready-to-execute workspace. Eleven templates ship inside the binary, so
  `rhei templates` is populated the moment `rhei` is installed. See
  [`docs/functional-spec/rhei-templates.spec.md`](docs/functional-spec/rhei-templates.spec.md).
  A template can also be placed into a plan that already exists —
  `rhei instantiate <template> --into <rhei>[.<task>]` adds its states, edges,
  profile and tickets to what is there — and a template can be built out of
  templates with `includes:`. Composition is graph union over the names their
  authors wrote, so the result reads like a machine somebody wrote. See
  [`docs/functional-spec/rhei-library.spec.md`](docs/functional-spec/rhei-library.spec.md).
  A *project template* carries `index.panta.md` instead of a plan and lays a
  whole Panta project — its default machine, the scripts and prompts that
  machine runs, its settings and its member rheis — with `--output <dir>` for
  a new project or `--into <project>` for one that already exists.

See [`docs/functional-spec/comparison.md`](docs/functional-spec/comparison.md) for a detailed comparison against
beads, beans, opencode, Claude Code TodoWrite, Cline, Cursor, Roo, Devin, and
Augment.

Two crates are published to crates.io:
- `rhei-plan` (`rhei_core`): core plan model for the agent runtime,
  including AST types, parsing, callbacks, and workspace primitives
- `rhei-cli`: `rhei` command-line driver (also installed as `rh`) for validation,
  execution, monitoring, snapshots, templating, and rendering

Validation, rendering, the terminal UI, and the flow visualization are modules
inside `rhei-cli` rather than separate packages — a crate that only divides the
CLI's own source would otherwise become a permanent public package name for no
one's benefit.

Also in the workspace, unpublished:
- `rhei-agent-core`: re-export facade over `rhei-plan`, awaiting an API of
  its own
- `rhei-api`: language API package surface on npm and PyPI; the N-API
  implementation lives in `crates/rhei-napi`

## Operator recovery

An attended human operator can correct a missing state-machine edge:

```bash
rhei transition plan.rhei.md --task 1 --from human-gate --to implement \
  --force --reason "Correct the route after review"
```

Type the exact qualified hop printed by the command. Final entry also needs a
fresh `--result`. Claims, active runs and transition safeguards still apply;
no callbacks run. Agents must not invoke operator recovery.

An existing held run lock refuses before asking you to type. The lock excludes
the whole project even if the run schedules other rheis. The refusal names any
verified run and scheduling scope, gives a safe way to wait or stop it, and
prints the full retry and exact typing instruction. No lock is retained while
you type: a run starting meanwhile can still refuse the move after confirmation,
so retry only after it ends, with fresh confirmation
([§FS-rhei-transition-cmd.6](docs/functional-spec/rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)).

If interrupted, commands refuse the root and print `rhei recover <execution-root>`.
That command requires fresh confirmation and restores the complete recorded
outcome without duplicate results or audit pairs. Older binaries cannot enforce
the interlock and must not access a root with pending recovery. Basin recovery
uses `rhei recover <project>/basin` and restores its shared project manifest as
part of the same operation; project and member access also waits for recovery.

See [operator transitions](docs/functional-spec/rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)
and [explicit recovery](docs/functional-spec/rhei-recover.spec.md) for audit,
terminal history, trust boundaries and interruption handling.

## Agent runtime

The runtime currently supports:
- parsing Rhei, task, and subtask structure from Markdown workflows
- validating task metadata, dependencies, state machines, and artifact
  contracts against [`docs/functional-spec/states.yaml`](docs/functional-spec/states.yaml)
- selecting ready work deterministically with `rhei next`
- reading one ticket's body by id with `rhei show`, in any state and without
  rendering the plan around it
- atomically advancing work with `rhei transition`, `rhei complete`, and
  `rhei reset`
- orchestrating agents and deterministic programs with `rhei run`
- reverting and retrying a worker whose edit breaks the plan, while the rest of the run carries on ([§FS-rhei-run.3.7](docs/functional-spec/rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan))
- waiting out a provider outage without spending a state's attempts, for `pi` and Claude Code workers ([§FS-rhei-agents.2.5](docs/functional-spec/rhei-agents.spec.md#25-recognized-provider-unavailability))
- waiting out a model at capacity for Codex workers, then spawning the step again in the same run ([§FS-rhei-provider-unavailability.4](docs/functional-spec/rhei-provider-unavailability.spec.md#4-codex))
- carrying one fact sideways with `rhei note` — a task spends its single
  slot on what the next ticket would otherwise rediscover (on a fanned-out
  state each arm has its own, named by the `--arm <identity>` its trail
  line prints), every later
  prompt anywhere in the project carries it, and `rhei reset` clears it
- recording runtime logs, results, snapshots, and dashboard state under
  `runtime/`
- recording what each process a run started was handed, and checking later
  that it is still what the run wrote, with `rhei verify`
- packing one run's evidence into a single file with `rhei archive`, which
  `rhei verify` checks away from the workspace it ran in
- rendering plans as JSON, GitHub-style markdown, or terminal-oriented progress
  output
- rendering a self-contained HTML **Flow** visualization of a plan or workspace
  with `rhei viz` (the same surface `rhei run` serves live)

The primary reference documents are:
- [`docs/architecture/overview.md`](docs/architecture/overview.md) — **start here** for tool usage and specification index
- [`docs/architecture/agent-orchestrator-workflow.spec.md`](docs/architecture/agent-orchestrator-workflow.spec.md) — orchestrator/worker interaction model
- [`docs/functional-spec/rhei-language-reference.spec.md`](docs/functional-spec/rhei-language-reference.spec.md) — canonical entry point for the authored Rhei language surface
- [`docs/functional-spec/rhei-plan-language.spec.md`](docs/functional-spec/rhei-plan-language.spec.md) — plan language specification
- [`docs/functional-spec/rhei-states.spec.md`](docs/functional-spec/rhei-states.spec.md) — states specification
- [`docs/what-an-agent-is-given.md`](docs/what-an-agent-is-given.md) — which of the settings, the state, the task and the run wins for an agent's model, MCP servers and skills, and what happens when a server cannot be reached
- [`docs/functional-spec/states.yaml`](docs/functional-spec/states.yaml) — default validation states definition

## First 10 minutes

After installing from Cargo or running from this checkout, start with a
mock-backed example that does not require external agent credentials:

```bash
cargo xtask examples validate agent-discussion
cargo xtask examples run agent-discussion
```

That validates a real workspace, runs deterministic mock agents in a temporary
copy, and leaves runtime logs and artifacts in the copied workspace. To inspect
the larger dashboard fixture without executing subprocesses:

```bash
cargo run -p rhei-cli -- run examples/ui-test-canonical-example --dry-run
cargo run -p rhei-cli -- viz examples/ui-test-canonical-example --output /tmp/rhei-ui-test.html
```

Use [`examples/README.md`](examples/README.md) as the cookbook once the basic
loop is clear. It maps common jobs such as code review, snapshots, multi-agent
analysis, and dashboard testing to concrete examples.

## What bounds a run

Every plan is bounded before it starts and nothing has to be declared for it to
be: a ticket may make at most **80 applied moves** over the life of its
identity, a project at most **200 agent starts per UTC day**, and at most
**$400.00 of measured spend per UTC day**, charged from the cost accounting an
invocation already produces. Raise any of them for the whole machine with
`defaults.transition_limit`, `defaults.invocations_per_day` or
`defaults.spend_per_day` in `~/.config/rhei/settings.json`; a project may ask
for less of any, a plan only of a ticket's travel, and more is reported rather
than refused. A machine that trusts the repositories it runs may set
`defaults.clamp_projects: false` there, so that a project's own
`transition_limit` and `invocations_per_day` become the ceiling on that machine.
A ticket's travel bound is per *identity*, so a copied task
definition is refused rather than handed the history of the ticket it was copied
from. `rhei budget show <plan-or-project>` says where a project stands, and
takes what `rhei list` takes: a lone plan is named by its file, as in
`rhei budget show lone/plan.rhei.md`, because its parent directory is refused
like any directory without a manifest, even where earlier releases printed that
directory in a budget command. See
[Bounded ticket travel, project invocations, and a day's spend](docs/functional-spec/rhei-budgets.spec.md),
the reference.

A valid budget journal that runs ahead of its witness is damaged as
`journal_ahead`: the extra receipts are unwitnessed. `rhei budget show` lists
them and their charges, with two deliberate choices: accept the journal into
the witness, or discard its extra receipts. Stop account writers and inspect
before choosing; both commands keep the original histories beside the witness.
Discarding returns the tail's charged capacity but does not undo task state.
Work stays refused until reconciliation; inspection changes nothing.
See [§FS-rhei-budgets.5.4.4](docs/functional-spec/rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness).

An explicit `rhei budget init <plan-or-project> --invocations <N> --reason <TEXT>`
instead establishes a lifetime invocation allowance. Reports identify its
source as `account`; changing `defaults.invocations_per_day` does not raise it.
Use `rhei budget adjust <plan-or-project> --invocations <N> --reason <TEXT>`.
If the allowance has reached the permitted lifetime grant, the halt first names
the `defaults.invocation_lifetime_max` settings and files to raise, then the
audited adjustment: a settings edit alone grants no lifetime capacity.

The spend bound only bounds spending on runs that are priced: an invocation
whose model the price book does not price is charged a flat reserve instead of
what it cost. Name one book in `defaults.prices` and every run on the machine
prices from it without `rhei run --prices`. `rhei validate`, and `rhei run`
before its first reserve, warn about every targeted provider/model pair the
selected book has no entry for, and a halt and `rhei budget show` name the
unpriced pairs and the book that lacked them. Adding the entries prices later
invocations; it does not change charges already settled. See
[Cost accounting](docs/functional-spec/rhei-cost-accounting.spec.md).

A project laid down at a path a *different* project used before it is refused,
because nothing on disk tells that apart from a journal somebody rolled back to
buy capacity. `rhei budget show` says so and names both readings, and
`rhei budget forget <plan-or-project> --reason <TEXT>` retires the stale record
once you know which it was — it refuses every account whose journal is still
there, verifying or damaged, so it recovers a reused path and never resets a
working balance or gives up a journal that should be restored instead. A project
copied with `cp -r` still presents the original's account, so it is refused at its first
charge until `rhei budget forget` gives it one of its own; a moved project keeps its account.

A charge whose write fails, on a full disk or past a file-size limit, leaves the
account as it was: what part of the receipt reached either file is cut back
before the failure is reported. A witness that a killed process or a power cut
left ending mid-receipt is refused as `witness_torn`, and `rhei budget show`
prints the one command that keeps a copy of it and cuts it back to its last
whole receipt. Copying the witness over the journal is never suggested, because
it would carry the fragment along; where there is no journal at all,
`rhei budget forget` is offered as well, for a path that was reused.

## Install

### Cargo

Install the `rhei` CLI from this checkout with Cargo:

```bash
cargo install --path crates/rhei-cli --locked --force
```

Install the published CLI package from crates.io:

```bash
cargo install rhei-cli --locked
```

The crates.io package is named `rhei-cli` because the crate name `rhei` belongs
to an unrelated project. The installed commands are `rhei` and its short alias
`rh` — the same binary under both names.

Use `--locked` so Cargo respects the repository lockfile. This avoids resolving newer dependency versions that may require a newer Rust compiler than the project currently targets.

Cargo installs the binary to `~/.cargo/bin/rhei`. Make sure `~/.cargo/bin` is on `PATH` before any older system install location:

```bash
type -a rhei
rhei version
rh version
```

`rhei version` names each component's version and, last, the commit the binary
was built from, or `unknown` when the build could not tell:

```text
rhei-cli 0.6.4-dev
rhei-core 0.6.4-dev
rhei-validator 0.6.4-dev
rhei-output 0.6.4-dev
rhei-build d0446a7aa9c3e1f0b2d4c6a8e0f1a2b3c4d5e6f7
```

If an older `/usr/local/bin/rhei` appears before `~/.cargo/bin/rhei`, either adjust `PATH` or invoke the Cargo-installed binary directly:

```bash
~/.cargo/bin/rhei version
```

### npm

Install the CLI from npm:

```bash
npm install -g rhei
rhei version   # or: rh version
```

Use the JavaScript helper API:

```bash
npm install rhei-api
```

```js
const { version, runCaptureSync } = require("rhei-api");

console.log(version());
const result = runCaptureSync(["validate", "plan.rhei.md"]);
```

The npm packages install the Rust CLI through Cargo during installation, so
Rust and Cargo must be available on `PATH`.
These alpha packages are thin wrappers around the Rust CLI; they are useful for
distribution and helper APIs today, not a replacement for the native runtime
crates.

### PyPI

Install the CLI from PyPI:

```bash
python3 -m pip install rhei-cli
rhei version   # or: rh version
```

Use the Python helper API:

```bash
python3 -m pip install rhei-api
```

```python
import rhei_api

print(rhei_api.version())
result = rhei_api.run(["validate", "plan.rhei.md"], capture_output=True)
```

The PyPI package name is `rhei-cli` because `rhei` is already taken on PyPI.
The installed commands are still `rhei` and `rh`.
These alpha packages are thin wrappers around the Rust CLI; they are useful for
distribution and helper APIs today, not a replacement for the native runtime
crates.

### Completions

Install shell completions for the current user:

```bash
rhei completions bash --install
rhei completions zsh --install
rhei completions fish --install
rhei completions powershell --install
rhei completions elvish --install
```

Installed completions are dynamic, so `rhei instantiate <TAB>` offers the
nearest copy of each template name found in `.agent-grounds/rhei/templates/`
or deprecated `.agents/rhei/templates/` at every ancestor, followed by user
templates and the built-in library shipped with the binary
([§FS-rhei-templates.1.2](docs/functional-spec/rhei-templates.spec.md#12-the-ancestor-walk-checks-both-names-at-each-level)).

See [Tab Completions](docs/functional-spec/tab-completions.md) for shell-specific setup notes,
default install paths, and system-wide installation.

## CLI usage

See [CLI examples](docs/cli-examples.md) for validation, rendering, execution,
completion and reset commands, and for `rhei remove`, which takes back a ticket
nothing has acted on and retires its id. Run examples from the repository root.

## Development hooks

Install the hooks to run the repository's gates before each commit and push:

```bash
pre-commit install --install-hooks
```

That installs the whole `.pre-commit-config.yaml`, the Rust suite included, so
`cargo fmt`, `cargo clippy`, `cargo build` and `cargo test` run before a commit
and `cargo test` again before a push. The cheap ones, which is where a refusal
usually comes from, are:

```bash
grund check .                                        # grounding
fissile check --staged                               # file size budgets
python -m unittest discover -s scripts/tests -t .    # the release scripts' tests
```

The rest — `grund config validate`, `lychee`, and the two checks for
AI-attribution boilerplate — are in
[`.pre-commit-config.yaml`](.pre-commit-config.yaml), which is the list itself.

The hooks run the tools on your `PATH`, and the gate runs grund 0.18.0;
[CONTRIBUTING.md](CONTRIBUTING.md#install-the-hooks-first) has the install command.

The release writes the changelog from the merged pull requests' titles — see
[CONTRIBUTING.md](CONTRIBUTING.md).

## Library usage

Typical flow inside Rust code that embeds the runtime model:

1. Add `rhei_agent_core = { package = "rhei-agent-core", version = "0.1.0" }`
2. Parse markdown with `rhei_agent_core::parse`
3. Load a states definition with `rhei_validator::StateMachine::from_yaml_file`
4. Validate with `rhei_validator::validate_with_machine` or `rhei_validator::validate_from_machine_file`
5. Render with helpers from `rhei_output`

The published package names are conflict-free, while the Rust crate import
names include `rhei_agent_core`, `rhei_core`, `rhei_validator`, and
`rhei_output`.

## Status notes

This documentation reflects the current repository behavior. In particular:
- parsing retains rhei-level text and subtask body content
- validation enforces required `**State:**` metadata, dependency existence, metadata ordering, cycle detection, and subtask numbering checks
- runtime execution is available through `rhei run`, `rhei next`,
  `rhei transition`, `rhei complete`, `rhei reset`, and `rhei snapshot`
- rendering is available for JSON, GitHub-style markdown, and progress reports
- examples beyond repository documents are tracked separately by subtask 8.4
