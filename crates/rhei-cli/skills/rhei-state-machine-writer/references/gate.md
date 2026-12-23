# The `gate:` block

A `gating: true` state is where a ticket waits on a person. Left bare, it asks
only where the ticket goes and why. A `gate:` block on the state says what the
person is asked instead: the one file they read, the questions they answer, and
where each answer sends the ticket. rhei checks the block when the machine
loads, before anyone is asked anything. People and programs read the ask with
`rhei gate show` and answer it with `rhei gate answer`.

These are the rules of [§FS-rhei-gate-brief](../../../../../docs/functional-spec/rhei-gate-brief.spec.md#fs-rhei-gate-brief-gate-briefs)
that a machine's author needs, stated here so that the skill needs no checkout
of rhei.

## Where it goes

`gate:` goes only on a `gating: true` state; on any other state the machine is
refused when it loads. A gating state without the block is still a gate: it
asks the person where the ticket goes (`destination`) and why (`reason`).

## Fields

Every field is optional, and a field the table does not name is refused.

| Field | Type | What it holds |
|-------|------|---------------|
| `title` | string | One-line title of the ask. Takes `{task_id}`, `{task_id_local}`, `{rhei_id}`, `{state}`, `{task_title}`, `{plan_title}`, `{plan_path}` and `{meta.<key>}`. A request file's title wins over it. |
| `summary` | string | What was done and what is asked, in prose. Takes `{task_id}`, `{task_id_local}`, `{rhei_id}`, `{state}`, `{task_title}`, `{plan_title}`, `{plan_path}` and `{meta.<key>}`. A request file's summary wins over it. |
| `display` | path | The one file the person reads before answering. Takes `{task_id}`, `{task_id_local}`, `{rhei_id}` and `{state}`. It must exist when the ticket enters the gate. |
| `request` | path | A JSON file of questions that the state before the gate writes (see *Questions*). Takes `{task_id}`, `{task_id_local}`, `{rhei_id}` and `{state}`. It must exist, and be valid, when the ticket enters the gate. Excludes `questions`. |
| `questions` | list of questions | Static questions, in the format under *Questions*. Excludes `request`: a block with both is refused. |
| `routes` | list of routes | Which answer leads to which state, as `{ to, when }` entries tried in order (see *Routes*). |

## Placeholders

`{task_id}` is the project-qualified ticket id (`auth.3`), `{task_id_local}` the
id its heading carries in the plan file (`3`), `{rhei_id}` the owning rhei's id
(`auth`), and `{state}` the gate's state name. `{task_title}`, `{plan_title}`,
`{plan_path}` and `{meta.<key>}` are the ticket's title, the plan's title, the
plan's path, and a value from the ticket's metadata; a `{meta.<key>}` the ticket
does not carry is left as written ([§FS-rhei-gate-brief.1.1](../../../../../docs/functional-spec/rhei-gate-brief.spec.md#11-template-variables)).

Any `{name}` that a field's row does not list is refused when the machine
loads, naming the field, the state and the placeholder. That includes
`{visit_count}`, `{model}`, `{target}` and `{agent}`, which a state's
`instructions` take: a gate runs nothing, so they have no value there. Braces
around anything but a name, such as `{ a, b }`, are left as text.

`display` and `request` are relative to the execution root (the directory of a
single-file plan, or the root of a workspace). Neither may be empty, absolute,
or climb out of the root with `..` ([§FS-rhei-gate-brief.1.2](../../../../../docs/functional-spec/rhei-gate-brief.spec.md#12-validation)).

## Questions

A question has these fields, and a field not listed is refused
([§FS-rhei-gate-brief.3.1](../../../../../docs/functional-spec/rhei-gate-brief.spec.md#31-question)):

| Question field | Rule |
|----------------|------|
| `id` | Required. Lowercase, starting with a letter: `^[a-z][a-z0-9_-]*$`. Unique in the gate. |
| `kind` | Required. `boolean`, `choice`, `multi` or `text`. |
| `prompt` | Required, and not blank. |
| `required` | `true` or `false`; defaults to `true`. |
| `options` | For `choice` and `multi` only: `choice` needs at least two, `multi` at least one, and values are unique. Refused on `boolean` and `text`. |
| `help` | A longer explanation shown under the prompt. |

The four kinds take these answers:

- `boolean` — `true` or `false`.
- `choice` — exactly one option's `value`.
- `multi` — a list of distinct option values; a required one needs at least one.
- `text` — free text. It cannot be routed on (see *Routes*).

An option is `value` (required, not empty), `label` (what the person sees;
defaults to `value`) and `description` (optional).

The ids `destination` and `reason` are reserved: rhei asks those two itself,
`destination` when a gate has no routes and `reason` when it has no questions
of its own. `questions: []` is refused; leave the field out instead.

When the questions depend on the work, such as one question per disputed entry,
use `request` instead of `questions`. `request` names a JSON file that the state
before the gate writes, holding `"version": 1`, a `title`, and a non-empty
`questions` list in the format above, with an optional `summary`, `attachments`,
and `display` when the block has none; `rhei gate schema request` prints its
JSON Schema. A request that
is missing or invalid when the ticket would enter the gate refuses that edge, so
the ticket stays in the state that should have written it.

## Routes

A route is `{ to, when }`. Its `to` names the target of an edge the gate state
declares, an exact `from: <state>` edge or a `from: "*"` edge; a `to` with no
such edge is refused. Its `when` maps question ids to the answer each must have
([§FS-rhei-gate-brief.5](../../../../../docs/functional-spec/rhei-gate-brief.spec.md#5-routes)).

1. Routes are tried in the order they are written, and the first match wins. A
   route matches when every key of its `when` matches.
2. A route with no `when` matches every answer. It is the fallback, and it goes
   last: a fallback written first still loads, but every route after it can
   never be taken.
3. A `text` question may not appear in a `when`; the machine is refused when it
   loads. Nor may a key that names no question, or a value of the wrong type or
   outside the question's options. Under `request` these are checked against
   the request file when the ticket enters the gate.
4. `boolean` and `choice` match by equality. `multi` matches an expected string
   when the answer contains it, and an expected list when the answer holds
   exactly that set. An optional question left unanswered matches nothing.
5. An answer no route matches is refused as `unrouted`, and nothing moves.
6. A gate without `routes` asks the person for the destination itself, among
   the targets of the state's edges.

## Example

This state goes under a machine's `states:` as written. The machine must
declare an edge from `human-review` to each route's `to`: `completed`,
`rescoping` and `drafting`.

<!-- rhei:gate-example -->
```yaml
human-review:
  description: A person rules on the finished draft
  gating: true
  instructions: |
    A person reads the summary and answers with `rhei gate answer`.
    Do not transition out of this state autonomously.
  gate:
    title: "Rule on {task_title}"
    summary: "{task_id} finished drafting; rule on it."
    display: runtime/summaries/{task_id}.md
    questions:
      - { id: approve, kind: boolean, prompt: "Ship it?" }
      - id: scope
        kind: choice
        prompt: "How far should it go?"
        options:
          - { value: narrow, label: "Only what was asked" }
          - { value: wide, label: "Everything it touches" }
      - { id: note, kind: text, prompt: "Anything to respect?", required: false }
    routes:
      - { to: completed, when: { approve: true, scope: narrow } }
      - { to: rescoping, when: { approve: true, scope: wide } }
      - { to: drafting }    # no `when`: the fallback, so it goes last
```
<!-- /rhei:gate-example -->

The state before the gate, here `drafting`, writes the file the gate shows,
`runtime/summaries/{task_id}.md`. Declare that same path, with `{task_id}` as
here, among that state's `outputs:` (there `{state}` would name that state, not
the gate), so the ticket leaves it only once the file is written: a ticket
cannot enter a gate whose `display` is missing.

## After the answer

`rhei gate answer` records the answer under `runtime/gates/` and takes the edge
the routes chose, as `rhei transition` would. From the state it leads to
onward, `{gate_answer}` (or `{input.gate-answer.path}`) is the path of that
answer file, so the next state's `instructions` can read the ruling. At a gate
that asks a required question of its own, `rhei transition` out of it is
refused and points at `rhei gate answer`.
