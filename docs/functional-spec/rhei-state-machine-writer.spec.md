# FS-rhei-state-machine-writer: Rhei State Machine Writer

This document specifies a new role in the Rhei ecosystem: the **State Machine Writer**. It designs custom state machines (YAML files) tailored to a project's specification, team structure, and workflow requirements.

For the YAML schema and transition callback system see the [Transitions Specification](rhei-transitions.spec.md). For the default state machine see the [States Specification](rhei-states.spec.md).

**Purpose**

The default `rhei` state machine is a minimal `pending` -> `completed` workflow with only basic task instructions. Many projects need domain-specific workflows:

- A compliance-heavy project may require multiple approval gates from distinct teams.
- A data pipeline project may model stages like `ingesting`, `transforming`, `validating`, `published`.
- A release process may need `staging`, `canary`, `rollout`, `stable`.

The state machine writer analyzes two inputs — the **project specification** and the **project teams** — and produces a state machine YAML file that encodes the project's real workflow as Rhei states and transitions.

## 1. Inputs

### 1.1. Project Specification

The project specification describes what the project does, its deliverables, phases, quality gates, and constraints. This can come from:

- A requirements document, PRD, or design doc.
- A README or AGENTS.md in the repository.
- Verbal description from the user.
- An existing Rhei plan whose workflow doesn't match the default machine.

The state machine writer extracts from the specification:

| Extract | Maps to |
|---------|---------|
| Distinct workflow phases | States |
| Phase ordering and branching | Transitions |
| Quality gates and checkpoints | Gating states (no autonomous exit) |
| Failure modes and recovery paths | Error/retry states and transitions |
| Automated checks | Callback-eligible transitions |

### 1.2. Project Teams

The team structure describes who is involved and what authority each team or role has. This can come from:

- An explicit team list with roles.
- Organizational context described by the user.
- Existing approval workflows (PR reviewers, sign-off chains).

The state machine writer maps teams to workflow elements:

| Team aspect | Maps to |
|-------------|---------|
| Teams that must approve before proceeding | Gating states with team name (e.g., `security-review`, `legal-review`) |
| Teams that perform work | Work states with team-specific instructions |
| Handoff points between teams | Transitions between team-owned states |
| Autonomous agents | Non-gating states with agent instructions |
| Human decision-makers | Gating states (no autonomous exit) |

## 2. Output

The state machine writer produces a single YAML file conforming to the [YAML State Machine Format](rhei-transitions.spec.md#4-yaml-state-machine-format-specification). The file is ready to govern a Rhei plan by being saved as `states.yaml` in the plan's own root or the project root.

### 2.1. Output Structure

```yaml
name: <project-derived-name>
version: 1.0
personality: <optional agent persona or role framing text>
models:                              # optional: declare model profile identifiers
  - <model-id>
  - <model-id>

states:
  <state-name>:
    description: <what this state means in the project context>     # required
    instructions: |                                                 # optional
      <agent-facing guidance: what to do in this state, when to transition out>
    personality: <optional state-specific role framing override>
    final: true|false    # at least one state must be final
    gating: true|false   # optional: if true, no autonomous exit allowed
    gate:                # optional, gating states only: what the gate shows, asks and routes (3.5)
      title: <prose template>          # optional
      summary: <prose template>        # optional
      display: <path template>         # optional: the one file the person reads
      request: <path template>         # optional: a request file the state before writes; never with questions
      questions: [<question>, ...]     # optional: static questions; never with request
      routes:                          # optional: tried in order, the first match wins
        - { to: <state>, when: { <question-id>: <value> } }
    visits: <integer>    # optional: max counted visits for loop states
    all_models: [<model-id>, ...] # optional: run once for each listed declared model profile
    model: <model-id>      # optional: exactly one declared model profile may work this state

transitions:
  - from: <source-state>
    to: <target-state>
    description: <when and why this transition occurs>              # required
    # Optional callback fields when automation is needed:
    # on_leave: <callback-name>
    # on_enter: <callback-name>
    # condition: <expression>
    # timeout: <duration>

profiles:                            # required: named state policies
  <profile-name>:
    initial: <state-name>            # starting state for nodes using this profile
    allowed: [<state-name>, ...]     # states any such node may ever hold

node_policy:                         # required: maps nodes to profiles
  root: <profile-name>               # profile the (always-rhei) root runs
  default: <profile-name>            # fallback for non-root kinds not listed
  by_type:                           # optional: per-kind overrides
    <kind>: <profile-name>
  overrides:                         # optional: ordered, first-match-wins
    - match: { type: <kind>, level: <n> }
      profile: <profile-name>

# Optional: what a logical callback name runs (rhei runs only `cli`)
# callbacks:
#   cli:
#     <callback-name>: <shell command>
```

When a machine declares `models`, each state may either:

- omit model selectors entirely
- set `all_models: [<model-id>, ...]`
- set `model: <model-id>`

It must not set both `all_models` and `model` on the same state.

## 3. Design Rules

The state machine writer follows these rules when designing a state machine:

### 3.1. State Design

1. **Every distinct workflow phase gets its own state unless what it writes is read by anyone but the next state of the same task — then it is a task, unless it is that task's own outcome.** A state's outputs reach one reader, so a phase whose product a later step names by hand has to carry an identity, and that identity is a task ([§FS-rhei-shape.2](rhei-shape.spec.md#2-the-memory-test)). A product that cannot be wrong apart from its task's outcome — the pull request the task opened, the kind it gave an issue, the answer it waited for — is the exception: a state writes it into that task's export, and the phase stays a state. Don't overload a single state with multiple meanings. If two phases have different instructions or different exit conditions, they are different states.

2. **Name states after what is happening, not who is doing it.** Prefer `security-review` over `security-team`. The state describes the phase; the instructions describe the actor.

3. **Declare starting states on profiles, not on states.** A state definition never carries an `initial: true` flag. Each profile in the top-level `profiles` block declares its own `initial` state; a node resolves to a profile through `node_policy`, and that profile's `initial` is where the node starts. In most workflows, the initial is a "ready" or "pending" state — not an active work state.

4. **Mark at least one state as `final: true`.** Terminal states are absorbing — no outgoing transitions. Every workflow needs at least a success terminal (`completed`, `deployed`, `published`) and typically a cancellation terminal (`cancelled`, `abandoned`).

5. **Make human approval gates explicit.** Any state where an agent must stop and wait for human judgment is a gating state (`gating: true`), and its instructions say "do not transition out of this state autonomously." Name them to reflect the approver: `legal-review`, `manager-approval`, `security-sign-off`. When the gate shows the person a file, asks them something in particular, or sends the ticket where the answer leads, state that ask in the state's `gate:` block ([§FS-rhei-gate-brief.1](rhei-gate-brief.spec.md#1-declaring-a-gate)) — the file to show, the questions (static, or from a request file the state before the gate writes) and the routes — rather than in the instructions' prose, so that `rhei gate` shows the ask and routes the answer ([§FS-rhei-gate-cmd](rhei-gate-cmd.spec.md#fs-rhei-gate-cmd-rhei-gate)). How the block is written is [§FS-rhei-state-machine-writer.3.5](rhei-state-machine-writer.spec.md#35-gate-design).

6. **Keep state count proportional to workflow complexity.** A simple project needs 4-6 states. A complex multi-team pipeline might need 8-12. More than 15 states suggests the workflow should be split into separate state machines for different plan types.

7. **Include recovery states when failure is expected.** If a phase can fail and be retried, model the retry path explicitly (e.g., `validation-failed` → `fixing` → `validating`). Don't rely on implicit "go back to the previous state."

### 3.2. Transition Design

1. **Every transition must be explicitly declared.** Unlisted transitions are forbidden. This is the core safety property of Rhei state machines.

2. **Transitions encode the project's real workflow, not hypothetical paths.** If a transition never happens in practice, don't declare it. If a transition is rare but valid, declare it.

3. **Fan-out from a state represents decisions.** When a state has multiple outgoing transitions, each target represents a different outcome. Document in the transition's `description` when each path is taken.

4. **The transition graph must be connected.** Every non-terminal state must have a path to at least one final state, counting an edge as [§FS-rhei-transitions.4.6](rhei-transitions.spec.md#46-wildcard-semantics) counts it, and the same must hold inside each profile's `allowed` set, using transitions whose `to` also lies in `allowed`. Every state in a profile's `allowed` set other than its `initial` must be reachable from the `initial` state the same way. A dead-end state is not a design error to be caught in review: the machine is refused when it loads.

5. **Provide a cancellation path.** Use a wildcard transition (`from: "*"`) to a `cancelled` terminal state, or declare explicit cancellation transitions from each non-terminal state. Every task must be cancellable. A wildcard edge to a final state is an escape hatch and never a state's way forward, so it does not discharge rule 4 — the exception is a `gating: true` state, which a human leaves with `rhei transition`.

6. **Team handoffs are transitions.** When work passes from one team to another, model it as a transition between team-owned states. The `on_leave` callback on the source state packages the deliverable; the `on_enter` callback on the target state notifies the receiving team.

### 3.3. Profile and Node Policy Design

1. **Start with a single default profile.** If every node kind in the plan follows the same flow, define one profile (for example `default`) whose `allowed` set is the full list of states, and point both `node_policy.root` and `node_policy.default` at it. Only split into multiple profiles once you have concrete evidence that different kinds need different flows — it's easier to split later than to collapse prematurely fractured profiles.

2. **Name profiles for the policy, not the kind.** Prefer `reviewed`, `simple`, `light-review` over `task-profile`, `bug-profile`. A profile can apply to multiple kinds; naming it after a kind implies a coupling that isn't there.

3. **Each profile's `allowed` is wholesale.** Profiles are referenced by name, never merged. Two profiles that share most of their states still list each state explicitly. This keeps the meaning of `allowed` predictable and removes any "what wins where" resolution rules.

4. **The root always resolves through `node_policy.root`.** The root node's kind is always `rhei` (a reserved kind), so it's never matched by `by_type` or `overrides`. Pick its profile explicitly — often it shares a profile with the top-level work kind, but there's no requirement to.

5. **Use `overrides` only when `by_type` cannot express the rule.** `by_type` covers the common case ("all tasks follow this flow"). Add an `overrides` entry only for genuinely multi-dimensional cases — for example, "leaf-level tasks skip review." Entries are first-match-wins in declaration order; keep the list short enough to read top to bottom.

### 3.4. Instructions Design

1. **Write instructions for the actor in that state.** If the state is for an agent, write what the agent should do. If the state is a human gate, write what the human is expected to decide.

2. **Encode exit conditions structurally, not in instructions.** Under `orchestrator` authority, `rhei run` derives completion from subprocess exit plus the state's required `outputs:`, and it selects the next state from transition `condition` / `exit_code` fields. `instructions` and `personality` therefore describe the domain work only; they must not tell the actor how or when to stop, or when to call transition commands. Gating states (`gating: true`) are the one exception: no subprocess is spawned there, so their instructions address a human reader and should explicitly say "do not transition out of this state autonomously" to mark the hand-off. See [Agents Specification — Completion Authority](rhei-agents.spec.md#31-completion-authority).

3. **Reference concrete artifacts.** Don't write "review the work." Write "review the implementation against the task description and its child task nodes. Check that tests pass and lint is clean."

4. **Use template variables instead of placeholders.** When instructions reference task-specific data, use resolved template variables (`{task_id}`, `{task_title}`, `{visit_count}`, `{visits}`, `{model}`) instead of prose placeholders like `<id>`. When a state declares artifact contracts (`inputs:` / `outputs:` — see [States Specification — Artifact Contracts](rhei-states.spec.md#3-artifact-contracts) for the YAML schema), reference them by name (`{input.<name>.path}`, `{output.<name>.path}`) instead of repeating raw paths. See the [States Specification](rhei-states.spec.md#4-template-variables-in-instructions-and-personality) for the full variable namespace.

### 3.5. Gate Design

A gate that asks something in particular states it in a `gate:` block
([§FS-rhei-gate-brief.1](rhei-gate-brief.spec.md#1-declaring-a-gate)): the file the person reads, what they are asked, and
where each answer sends the ticket. The writer learns how from the shipped
skill alone. An installed rhei carries no `docs/`, so the rules of this point
cannot live only in [§FS-rhei-gate-brief](rhei-gate-brief.spec.md#fs-rhei-gate-brief-gate-briefs) and be reached by a link.

The `rhei-state-machine-writer` skill therefore carries them in
`references/gate.md`. A target that takes the skill as a directory, with its
`references/` — Claude Code and Codex ([§FS-rhei-install-skills.3.1](rhei-install-skills.spec.md#31-claude-code-claude-code)
[§FS-rhei-install-skills.3.7](rhei-install-skills.spec.md#37-openai-codex-codex) [§FS-rhei-install-skills.4.8](rhei-install-skills.spec.md#48-bundled-reference-files)) — installs that file
beside `SKILL.md`, and the file states every rule of
[§FS-rhei-state-machine-writer.3.5.1](rhei-state-machine-writer.spec.md#351-fields) to [§FS-rhei-state-machine-writer.3.5.4](rhei-state-machine-writer.spec.md#354-routes)
in its own prose, outside any code block, and carries the example of
[§FS-rhei-state-machine-writer.3.5.5](rhei-state-machine-writer.spec.md#355-the-example). A link into the repository's
specifications may sit beside a rule; it never stands in its place.

`SKILL.md` names `gate:` in the same paragraph or list as `gating: true` and
links `references/gate.md` there. Every target installs `SKILL.md`, a
single-file one included, so wherever the skill is installed a reader who
finds `gating: true` finds that a gate can say what it asks.

#### 3.5.1. Fields

`references/gate.md` gives the block's six fields — `title`, `summary`,
`display`, `request`, `questions` and `routes`, every one optional — in a table
with one row per field: the field's name in backticks is the row's first cell,
and the row gives its type and meaning ([§FS-rhei-gate-brief.1](rhei-gate-brief.spec.md#1-declaring-a-gate)). The six rows
are the six fields the binary names when it refuses an unknown one, so the
table and the parser cannot part unseen.

The file also states that `gate:` is legal only on a `gating: true` state; that
`request` and `questions` exclude each other, and the row of each names the
other; and that a gating state without the block is still a gate, whose brief
asks where the ticket goes and why ([§FS-rhei-gate-brief.4.1](rhei-gate-brief.spec.md#41-synthesized-questions)).

#### 3.5.2. Placeholders

The row of each of the four template fields names, each in braces, exactly the
placeholders that field takes ([§FS-rhei-gate-brief.1.1](rhei-gate-brief.spec.md#11-template-variables)):

- `display` and `request` are path templates, and take `{task_id}`,
  `{task_id_local}`, `{rhei_id}` and `{state}`.
- `title` and `summary` are prose, and take those four and `{task_title}`,
  `{plan_title}`, `{plan_path}` and `{meta.<key>}`.

These are the lists the binary's refusal of an unknown placeholder names for
the field. Outside the table the file states that any other identifier-shaped
variable — `{visit_count}` and `{model}` among them, which a state's
`instructions` take — is refused when the machine loads, and that `display` and
`request` are relative to the execution root and may be neither absolute nor
climb out of it with `..` ([§FS-rhei-gate-brief.1.2](rhei-gate-brief.spec.md#12-validation)).

#### 3.5.3. Questions

`references/gate.md` gives the format of a static question
([§FS-rhei-gate-brief.3.1](rhei-gate-brief.spec.md#31-question)) — `id`, `kind`, `prompt`, `required` (default
`true`), `options` and `help` — and of an option ([§FS-rhei-gate-brief.3.2](rhei-gate-brief.spec.md#32-option)) —
`value`, `label` and `description`. It names the four kinds, `boolean`,
`choice`, `multi` and `text`, with `choice` needing at least two options and
`multi` at least one; states that `destination` and `reason` are reserved ids;
and says that `request` names a JSON file the state before the gate writes,
holding questions in the same format, whose schema `rhei gate schema request`
prints ([§FS-rhei-gate-brief.3](rhei-gate-brief.spec.md#3-the-request-file)). Each field, kind and option field it gives is
one the binary names when it refuses an unknown one.

#### 3.5.4. Routes

`references/gate.md` states how routes decide ([§FS-rhei-gate-brief.5](rhei-gate-brief.spec.md#5-routes)
[§FS-rhei-gate-brief.5.1](rhei-gate-brief.spec.md#51-matching)):

1. A route is `{ to, when }`, and its `to` is the target of an edge the gate
   state declares, an exact `from: <state>` edge or a `from: "*"` edge.
2. Routes are tried in the order they are written, and the first match wins.
3. A route with no `when` matches every answer. It is the fallback, and it goes
   last: the machine loads with a fallback written first, and every route after
   it is then unreachable, so the reader learns this order from the skill or
   not at all.
4. A `text` question may not appear in a `when`. `boolean` and `choice` match
   by equality; `multi` matches an expected string the answer contains, or an
   expected array that is exactly the answer's set. An optional question left
   unanswered matches nothing.
5. A gate without `routes` asks the person for the destination itself, among
   the targets of the state's edges.

#### 3.5.5. The Example

`references/gate.md` carries one example a reader can copy: a single state with
`gating: true` and a `gate:` block that uses `display`, `questions` and
`routes`, whose last route is the fallback. It is the one fenced `yaml` block
between the marker lines `<!-- rhei:gate-example -->` and
`<!-- /rhei:gate-example -->`, and its one top-level key is the state's name, so
it pastes under a machine's `states:` as it is. Under `states:` of a machine
that declares an edge from that state to each route's `to`, the binary accepts
it unchanged.

The text beside the example names the file its `display` shows, as the state
before the gate writes it, and says to declare that path among that state's
`outputs:` ([§FS-rhei-states.3](rhei-states.spec.md#3-artifact-contracts)), with `{task_id}` as the example writes it.
It also says that `{state}` in that state's `outputs:` names that state, not the
gate. A ticket in such a state that writes the file enters the gate with
`rhei transition`, and `rhei gate show` reads that file.

## 4. Workflow

The state machine writer follows this process:

1. **Gather inputs.** Read the project specification and team structure. If either is missing or incomplete, ask the user before proceeding.

2. **Identify phases.** List the distinct workflow phases from the specification. Each phase becomes a candidate state.

3. **Identify actors.** Map each phase to its actor: which team or agent type performs work in that phase, and who approves the exit.

4. **Draft states.** For each phase, write a state with a description and instructions. Mark final states. Do not mark initial states here — initial states belong to profiles (step 6).

5. **Draft transitions.** For each pair of phases that have a direct handoff, declare a transition. Add a description explaining when the transition fires.

6. **Draft profiles and node policy.** Identify which node kinds in the plan need distinct flows (often there's only one). For each distinct flow, define a profile with an `initial` and `allowed` set. Point `node_policy.root` and `node_policy.default` at profiles, and add `by_type` entries for any non-root kind whose flow differs from `default`. Add `overrides` only for multi-dimensional rules.

7. **Add safety paths.** For every profile, ensure every non-final state in `allowed` has a path to a final state in `allowed`, using only transitions whose `to` is also in `allowed`. Add cancellation transitions. Add recovery/retry paths for phases that can fail.

8. **Add callbacks (optional).** If the project uses programmatic transitions, assign `on_leave` and `on_enter` callbacks to transitions that integrate with external systems: a `cli:<command>` value, or a logical name with a `callbacks.cli` entry. Rhei refuses any other callback when it loads the machine ([§FS-rhei-transitions.4.7.1](rhei-transitions.spec.md#471-what-rhei-runs)).

9. **Validate the design.**
   - Every profile declares an `initial` and a non-empty `allowed` set.
   - Every profile's `initial` is a member of its `allowed` set.
   - Every profile's `allowed` contains at least one final state.
   - `node_policy.root` and `node_policy.default` reference defined profiles.
   - Every `by_type` key is a declared non-root node kind; `rhei` is not used as a `by_type` key.
   - For every profile, every non-final state in `allowed` has a path to a final state in `allowed` using transitions confined to `allowed`.
   - At least one final state exists globally (typically two: success and cancellation).
   - No orphan states (defined in `states` but not referenced by any profile's `allowed`, transition, or override).
   - State names are lowercase, hyphenated identifiers (matching the `IDENTIFIER` grammar production).
   - Non-terminal states encode their exit conditions structurally — through required `outputs:` artifacts and through transition `condition` / `exit_code` fields — not in prose inside `instructions`. Gating states must instead tell the human reader not to transition autonomously.
   - Under `orchestrator` authority, every non-gating, non-final state resolves to a finite `agent_timeout` or `program_timeout` at some level of the timeout chain; see [Agents Specification — Timeout Requirement](rhei-agents.spec.md#322-timeout-requirement).

     The two halves are not held to the same standard, and it is worth knowing which is which before a plan is launched. The `agent_timeout` half is **engine-checked**: a state that resolves to an agent invocation with no finite `agent_timeout` is rejected by `rhei validate`, by `rhei run --dry-run` and by `rhei run` alike, so the writer hears it from the tool ([§FS-rhei-agents.3.2.2](rhei-agents.spec.md#322-timeout-requirement)). The `program_timeout` half is checked **nowhere** — not by validation, not by the run — and stays an obligation the writer is trusted with: a `program:` state with no `program_timeout` at any level passes every check today. That asymmetry is written here rather than left implicit, because a writer who reads this step as one rule will assume the tool enforces both; until the program half is enforced too, review a machine's program states by hand.

10. **Write the YAML file.** Emit the file conforming to the YAML State Machine Format.

11. **Validate with the CLI.** If the `rhei` CLI is available, run `rhei states --state-machine <path>` to verify the file parses correctly.

**Examples**

> **Note:** The instructions in these examples include phrasing like "on
> success, transition to X" for readability. In production state machines
> run under `orchestrator` authority, encode that routing in transition
> `condition` / `exit_code` fields and `outputs:` artifacts instead, and
> keep `instructions` focused on the domain work (see Instructions Design
> rule #2 above). The examples below are shown in the looser convention for
> narrative clarity only.

**Example 1: Data Pipeline Project**

**Input — specification:** "We process customer data through ingestion, transformation, validation, and publication stages. Bad data must be quarantined for manual review."

**Input — teams:** "Data engineering builds and runs the pipeline. Data quality team reviews quarantined records. Product team signs off on publication to production."

**Output:**

```yaml
name: data-pipeline
version: 1.0

states:
  queued:
    description: Data batch is registered and waiting to be processed.
    instructions: |
      Pick up when all Prior tasks are completed. Transition to ingesting
      to begin processing.

  ingesting:
    description: Raw data is being loaded from source systems.
    instructions: |
      Load data from the configured source. Validate schema on ingestion.
      On success, transition to transforming. On schema failure, transition
      to quarantined.

  transforming:
    description: Data is being cleaned, enriched, and reshaped.
    instructions: |
      Apply transformation rules. Log row counts before and after.
      On success, transition to validating.

  validating:
    description: Transformed data is checked against quality rules.
    instructions: |
      Run data quality checks (null rates, range checks, referential
      integrity). On pass, transition to publication-review. On fail,
      transition to quarantined.

  quarantined:
    description: Data failed quality checks and requires manual review.
    instructions: |
      Do not transition out of this state autonomously. Wait for the
      data quality team to investigate, fix, and either return to
      ingesting (reprocess) or cancel.

  publication-review:
    description: Product team reviews data before production publication.
    instructions: |
      Do not transition out of this state autonomously. Wait for
      product team sign-off. On approval, transition to published.
      On rejection, transition to transforming for rework.

  published:
    description: Data is live in production.
    instructions: |
      Terminal state. Do not modify.
    final: true

  cancelled:
    description: Processing abandoned.
    instructions: |
      Terminal state. Skip entirely.
    final: true

transitions:
  - from: queued
    to: ingesting
    description: Begin data processing
  - from: ingesting
    to: transforming
    description: Ingestion succeeded, proceed to transformation
  - from: ingesting
    to: quarantined
    description: Ingestion failed schema validation
  - from: transforming
    to: validating
    description: Transformation complete, run quality checks
  - from: validating
    to: publication-review
    description: Quality checks passed, ready for product review
  - from: validating
    to: quarantined
    description: Quality checks failed
  - from: quarantined
    to: ingesting
    description: Data quality team approved reprocessing
  - from: publication-review
    to: published
    description: Product team approved publication
  - from: publication-review
    to: transforming
    description: Product team requested rework
  - from: "*"
    to: cancelled
    description: Processing abandoned at any stage

profiles:
  default:
    initial: queued
    allowed:
      - queued
      - ingesting
      - transforming
      - validating
      - quarantined
      - publication-review
      - published
      - cancelled

node_policy:
  root: default
  default: default
```

**Example 2: Multi-Team Feature Delivery**

**Input — specification:** "Features go through design, implementation, security review, QA, and release. Security issues block release."

**Input — teams:** "Product designs features. Engineering implements. Security team reviews for vulnerabilities. QA validates functionality. Release engineering manages deployments."

**Output:**

```yaml
name: feature-delivery
version: 1.0

states:
  design:
    description: Feature is being specified by product team.
    instructions: |
      Write the feature specification including acceptance criteria.
      Transition to ready-for-dev when the spec is complete and reviewed.

  ready-for-dev:
    description: Feature spec is approved, waiting for engineering pickup.
    instructions: |
      Pick up when all Prior tasks are completed. Transition to
      implementing to begin development.

  implementing:
    description: Engineering is building the feature.
    instructions: |
      Implement the feature per the specification. Write tests.
      When implementation is complete and self-tested, transition
      to security-review.

  security-review:
    description: Security team inspects the implementation for vulnerabilities.
    instructions: |
      Do not transition out of this state autonomously. Wait for
      the security team to review. On pass, transition to qa.
      On fail with findings, transition to security-fix.

  security-fix:
    description: Engineering addresses security findings.
    instructions: |
      Fix only the issues identified by the security team. No scope
      expansion. Transition back to security-review when fixes are applied.

  qa:
    description: QA team validates the feature against acceptance criteria.
    instructions: |
      Do not transition out of this state autonomously. Wait for
      QA validation. On pass, transition to release-ready.
      On fail, transition to implementing for rework.

  release-ready:
    description: Feature is approved and waiting for release window.
    instructions: |
      Release engineering picks up and transitions to released
      during the next deployment window.

  released:
    description: Feature is deployed to production.
    instructions: |
      Terminal state. Do not modify.
    final: true

  cancelled:
    description: Feature is abandoned.
    instructions: |
      Terminal state. Skip entirely.
    final: true

transitions:
  - from: design
    to: ready-for-dev
    description: Feature spec complete and approved
  - from: ready-for-dev
    to: implementing
    description: Engineering picks up the feature
  - from: implementing
    to: security-review
    description: Implementation complete, ready for security review
  - from: security-review
    to: qa
    description: Security review passed
  - from: security-review
    to: security-fix
    description: Security issues found, needs fixes
  - from: security-fix
    to: security-review
    description: Security fixes applied, ready for re-review
  - from: qa
    to: release-ready
    description: QA validation passed
  - from: qa
    to: implementing
    description: QA found defects, needs rework
  - from: release-ready
    to: released
    description: Deployed to production
  - from: "*"
    to: cancelled
    description: Feature abandoned at any stage

profiles:
  default:
    initial: design
    allowed:
      - design
      - ready-for-dev
      - implementing
      - security-review
      - security-fix
      - qa
      - release-ready
      - released
      - cancelled

node_policy:
  root: default
  default: default
```

**Relationship to Other Roles**

| Role | Relationship |
|------|-------------|
| **Plan Writer** | Uses the state machine produced by this role, which governs the plan by where its `states.yaml` sits. |
| **Plan Worker** | Executes tasks using the states and transitions defined by this role. Follows the `instructions` field on each state. |
| **Reviewer** | Review states in the machine define what the reviewer checks and how they advance work. |
| **Human Operator** | Gating states designed by this role define where human judgment is required. |

The state machine writer runs **before** the plan writer. The plan writer consumes the YAML file; it does not design workflows.

**When to Use a Custom State Machine**

Use the default `rhei` state machine when:
- The project follows a standard agent workflow (implement, review, complete).
- There are no domain-specific phases or team handoffs.
- The plan is small and does not need specialized gates.

Use a custom state machine when:
- The project has domain-specific phases (data stages, compliance gates, deployment tiers).
- Multiple teams are involved with distinct approval authorities.
- The workflow has non-trivial branching (retry loops, conditional paths, escalation chains).
- Automated callbacks should fire on specific transitions.
- The default states don't capture the project's real workflow.

## 5. File Placement

Rhei finds a state machine only where state-machine resolution looks ([§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution)), and only in a file named `states.yaml`. Put the machine where the thing it governs lives:

- **Beside a single-file plan:** `states.yaml` in the plan's directory.
- **At a rhei's own execution root:** `states.yaml` there, for that rhei's own process — a Directory Workspace's root, or a Panta member's root. This is the shape every instantiated template ships, and it governs that rhei whatever the index says.
- **At the Panta project root:** `states.yaml` in the directory holding `index.panta.md`, for the project default. Every rhei with no file of its own runs under it, as do the basin and the project's node policy.

The file's `name:` is the machine's name wherever it resolves, and nothing has to be declared for it to agree. No other directory or file name is searched. A machine kept anywhere else loads only when every invocation passes `--state-machine <path>`.

A `**States:**` line in an index names nothing and is refused ([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)); the placement is the whole of it. `--state-machine` replaces resolution for the whole scope, so it works for a plan, a workspace, or a project that runs a single machine. It cannot supply one machine among several.

## 6. Related Specifications

- [Plan Language Specification](rhei-plan-language.spec.md) — formal grammar and semantic constraints
- [States Specification](rhei-states.spec.md) — default state machine format
- [Transitions Specification](rhei-transitions.spec.md) — YAML schema, callbacks, and transition system
- [How Rhei Is Used](rhei-usage.spec.md) — roles, coordination patterns, and agent workflows
