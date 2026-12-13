# FS-rhei-templates: Rhei Templates Specification

This document specifies **Rhei Templates** — parameterized, reusable plan+state-machine bundles that can be instantiated with concrete inputs to produce ready-to-execute workspaces.

**Motivation**

Rhei plans and state machines today are authored from scratch or copied manually. Common patterns — code review loops, release checklists, onboarding workflows — are recreated each time. Templates let users capture a proven workflow once and instantiate it with project-specific inputs, removing boilerplate and enforcing consistency.

**Concepts**

A **template** is a directory containing:

1. A **manifest** (`template.yaml`) declaring the template's name, description, and typed input parameters.
2. A **state machine** (`states.yaml`) — optional; when absent, instantiation and validation fall back to the built-in `rhei` default.
3. **Prompt templates** (`prompt_templates/*.md`) — optional; when present next
   to `states.yaml`, the directory declares reusable state prompt fragments
   referenced by state-level `prompt_template` fields.
4. A **plan skeleton** — either a single-file plan (`plan.rhei.md`) or a directory-workspace layout (`index.rhei.md` + `tasks/`) — or, for a **project template**, a Panta manifest (`index.panta.md`) in its place ([§FS-rhei-templates.2](rhei-templates.spec.md#2-directory-layout)).
5. **Additional files** — any non-manifest files bundled with the template. Text files are rendered with a restricted MiniJinja template environment; binary files are copied verbatim into the output.

Materialized template files may contain **instantiation templates** (`{{ ... }}`, `{% ... %}`) that are resolved at instantiation time from user-supplied inputs. These are distinct from the single-brace **runtime variables** (`{name}`) defined by the state-machine and plan specifications. Rendering is ordered: first resolve MiniJinja templates across template files during `rhei instantiate`, then let later `rhei` commands resolve runtime `{...}` variables against the instantiated workspace. The manifest (`template.yaml`) is parsed before rendering and is never itself templated.

State-machine prompt templates are runtime prompt fragments, not instantiation
templates. When a template bundles `prompt_templates/*.md` next to
`states.yaml`, their single-brace placeholders are preserved through
`rhei instantiate`, substituted from each state's `prompt_template.values`, and
any runtime variables inside those values are then resolved during `rhei next`
or `rhei run`. Inline state `personality` and `instructions` remain valid.

## 1. Template Discovery

Templates are resolved per name in order, first match wins:

| Priority | Location | Scope |
|----------|----------|-------|
| 1 | each `<ancestor>/.agent-grounds/rhei/templates/<name>/`, then `<ancestor>/.agents/rhei/templates/<name>/` | Project-local, nearest ancestor outward; deprecated second at each level |
| 2 | `~/.agent-grounds/rhei/templates/<name>/` | User-global |
| 3 | `~/.agents/rhei/templates/<name>/` | User-global, deprecated |
| 4 | compiled into the `rhei` binary | Built-in |

`<ancestor>` ranges from the working directory through every filesystem parent
to the filesystem root, or to the nearest ceiling below it ([§FS-rhei-panta.6.8](rhei-panta.spec.md#68-a-ceiling-stops-every-upward-walk)). Section 1.2 defines the project-local walk, including
how it keeps the configured user-global roots in their own tier. Every genuine
project ancestor is searched before the user-global and built-in tiers.

The `<name>` is the directory name and serves as the template identifier used in CLI commands.

**Built-in templates** ship inside the binary. They are the tier every install
has: a fresh `cargo install` — or a downloaded release binary — must be able to
run `rhei templates` and `rhei instantiate` without first authoring a template
or cloning a repository. Shipping them as files beside the binary would make the
feature depend on an installation layout that no distribution channel
guarantees, so the library is embedded at compile time instead.

Because built-ins sit last in the search order, a project or user template of
the same name shadows one, which is how a built-in is customized: copy it into
`.agent-grounds/rhei/templates/<name>/` and edit.

A built-in is extracted to a temporary directory when it is instantiated, so
every later step — manifest validation, layout detection, rendering — sees an
ordinary template directory and behaves identically for all three tiers.

Discovery errors are handled per command:

- `rhei templates` skips unreadable or invalid template directories and prints a warning naming the skipped path. `--source` selects a tier: `project`, `user`, `builtin`, or `all`.
- `rhei instantiate <name>` fails if the matched template directory is unreadable or invalid.
- `rhei instantiate <path>` fails if the explicit template path is unreadable or invalid.

### 1.1. Rhei's project-local home, and its deprecated predecessor

Rhei's own project-local material — templates and project settings — lives
under `.agent-grounds/rhei/`. The former home, `.agents/rhei/`, is still read
and is deprecated.

The two names are separate because the directories hold different kinds of
thing. `.agents/` is where agent *instructions* live, and an agent runtime may
mount it read-only inside a checkout — Codex's managed permission profile does.
Rhei's templates and settings are product files an agent working in the
repository has to be able to edit, so they cannot live behind that protection.
`.agents/skills/` is agent instruction, is discovered there by other runtimes,
and does not move.

Both names exist at every tier that has a project-local or user-global root.
The new name is searched first at a user-global tier and first at each
project-local ancestor level. A template present under both names at the same
level resolves to the `.agent-grounds` copy and is listed once. A nearer
project-local copy under the deprecated name still precedes a farther copy
under the current name.

Rhei never *writes* to `.agents/rhei/`. Every path that creates project-local
rhei material — a template's root `settings.json` on instantiation ([§FS-rhei-templates.4](rhei-templates.spec.md#4-template-shipped-settings)), the
settings hoist into an enclosing project ([§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project)) — writes under
`.agent-grounds/rhei/`, so rhei's own output is never a path rhei then warns
about.

### 1.2. The ancestor walk checks both names at each level

The project-local roots are an ordered ancestor sequence, not one selected
level. Discovery walks upward from the working directory through the filesystem
root. At each level it checks `.agent-grounds/rhei/templates` and then
`.agents/rhei/templates` **before ascending to the parent**. No Git repository,
Panta project, rhei home, or other project marker ends this walk; only a ceiling
does ([§FS-rhei-panta.6.8](rhei-panta.spec.md#68-a-ceiling-stops-every-upward-walk)).

When the configured user home is itself on that ancestor chain, its exact
`.agent-grounds/rhei/templates` and `.agents/rhei/templates` roots are reserved
for the user-global tier and are not also project-local candidates. This
exclusion removes only those two roots: discovery still examines every parent
above the user home through the filesystem root. It therefore neither turns the
user home into a boundary nor hides a genuine project ancestor above it.

Resolution is per template name. The first directory named `<name>` in that
sequence wins. A settings-only rhei home, an empty templates directory, or a
templates directory containing only other names therefore cannot hide an
ancestor copy of `<name>`. The same order aggregates listings and completion
candidates, with the first copy of each name included once. Named detail,
no-name instantiation, and named instantiation inherit that discovery order.
For a valid winning copy, its source, path, manifest content, and rendered
content must agree across those commands.

Checking both names per level preserves nearest-copy-wins without giving the
current name global precedence. A child copy under `.agents/rhei/templates`
therefore beats a parent copy of the same name under
`.agent-grounds/rhei/templates`; at one level, the `.agent-grounds` copy still
beats the `.agents` copy. Every project-local ancestor remains ahead of both
user-global homes and the built-in fallback.

Except for the two user-global roots reserved above, each level holding either
templates directory contributes both candidate paths in current-then-deprecated
order, whether or not both directories exist, so a searched-path display never
advertises the deprecated home alone. When no genuine project ancestor holds
either templates directory, the project root supplies the same
current/deprecated fallback pair for the `Searched:` diagnostic. The fallback
cannot reintroduce an excluded user-global root as project-local, and it does
not cut off or otherwise redefine the ancestor walk.

### 1.3. The deprecation warning

When rhei reads project-local material from a `.agents/rhei/` path, it prints a
warning naming **both** the path it read and the `.agent-grounds` path to move
that material to. A warning that only says "deprecated" sends the reader
hunting for what to do about it.

The warning's contract:

- It is written to **stderr**, never stdout, so `--json` output stays parseable.
- It is a `warning:` line that says the path it read is deprecated, and names
  the `.agent-grounds` path in the same message.
- It fires **once per distinct deprecated path per process**, not once per
  lookup. Templates and settings are resolved repeatedly inside one `rhei run`,
  and a per-lookup warning would bury the run's own output.
- It fires only when a deprecated path is the one actually read, so rhei is
  silent when only `.agent-grounds/rhei/` is present. Where both names exist at
  a tier, what is shadowed decides: a project settings file resolves to exactly
  one file, so the deprecated one is never read and never warned about, while
  discovery reads a *directory* and reports per template — a template found
  only under the deprecated name warns even though the `.agent-grounds`
  directory beside it exists, and a deprecated directory whose every template
  is shadowed says nothing.
- It is suppressed while the process is serving a shell completion request.
  Every completion is a fresh process, so the once-per-process guard cannot
  hold there: without this, a project on the deprecated home prints the whole
  paragraph over the candidate list on every Tab press. A run is serving one
  only when `COMPLETE` names a shell: the values that turn dynamic completion
  *off* — unset, empty, and `0` — are ordinary runs and warn like any other.

## 2. Directory Layout

```
<name>/
├── template.yaml          # Manifest (required)
├── states.yaml            # State machine (optional)
├── prompt_templates/      # Reusable state prompt fragments (optional; requires states.yaml)
│   └── review.md
├── settings.json          # Template-shipped project settings (optional)
├── plan.rhei.md           # Single-file plan skeleton
│   ── OR ──
├── index.rhei.md          # Directory-workspace index skeleton
├── tasks/                 # Directory-workspace task skeletons
│   ├── 01-step.md
│   └── ...
│   ── OR ──
├── index.panta.md         # Project template: the Panta manifest (§FS-rhei-templates.6.4)
└── ...                    # Additional files (text rendered; binary copied)
```

A template must contain exactly one entry point of three: `plan.rhei.md`
(single-file), `index.rhei.md` (directory workspace), or `index.panta.md` (a
**project template**). Containing more than one is an error, and so is having
none: every template stands alone, including one built out of others, which is
what makes it testable at any level
([§FS-rhei-library.6](rhei-library.spec.md#6-includes-a-template-built-from-templates)).
A project template stands alone by laying a whole project with `--output`, which
`rhei validate` then passes ([§FS-rhei-templates.6.4](rhei-templates.spec.md#64-laying-a-panta-project)); its `states.yaml` is the project's default
machine and its `includes:` entries are the project's members. The layout is
the whole of the distinction — no field in `template.yaml` declares it — and
`rhei templates` reports it ([§FS-rhei-templates.6.3](rhei-templates.spec.md#63-rhei-templates)).
For single-file templates the entry-point filename also determines the
ticket-id prefix of every instantiated workspace: the file stem is the rhei id,
so `plan.rhei.md` yields tickets `plan.1`, `plan.2`, ..., regardless of the
`--output` directory name.

**A template's task ids must not repeat the template name.** Every ticket id is
already qualified by its rhei ([§FS-rhei-panta.5](rhei-panta.spec.md#5-identity)), and for an instantiated
template the rhei id is the output directory — the template's own name by
default. A task authored as `### Task spec-review:` inside the `spec-review`
template therefore reads as `spec-review.spec-review` in every listing, error,
and artifact path (`runtime/reviews/task-spec-review.spec-review-review-1.md`).
Name the task for the step it performs — `review`, `loop`, `coordinate` — and
let the prefix say which rhei it belongs to.

## 3. Manifest Schema (`template.yaml`)

```yaml
name: <identifier>             # Template identifier (must match directory name)
version: <yaml-scalar>         # Template version (informational; displayed by `rhei templates`;
                               #   no semantic-version validation in v1)
description: <string>          # One-line human-readable summary

inputs:
  - name: <identifier>        # Variable name, referenced as {{name}} in skeletons
    description: <string>      # What this input controls
    type: <string|number|boolean|path|array|object>  # Value type (default: string)
    required: <boolean>        # Whether the input must be supplied (default: true)
    default: <value>           # Default value (makes the input optional; mutually
                               #   exclusive with required: true)
    positional: <integer>       # Optional 1-based positional CLI slot for short
                               #   `rhei instantiate <template> <value>` input
    validate: <regex>          # Optional regex the value must match
    format: <execution-target>  # Optional named format checked at instantiation time
    items:                     # Required for `type: array`
      type: <...>
      ...
    properties:                # Optional for `type: object`
      <property-name>:
        type: <...>
        required: <boolean>
        default: <value>
      ...

# Templates this one is built out of, unioned in list order. §FS-rhei-library.6
includes: <sequence of names, or of {template, under} mappings>
```

### 3.1. Validation Rules

- `name` must match the enclosing directory name.
- `inputs[].name` values must be unique within the manifest.
- `version` is informational metadata. In v1 it may be any YAML scalar and is not semantically validated.
- An input with `required: true` (the default) must not declare a `default`.
- An input with a `default` is implicitly `required: false`.
- An input with `required: false` and no `default` resolves to the empty string when not supplied by the user. Templates are pure text substitution in v1, so authors should tolerate that empty string directly or prefer declaring a `default`.
- `positional`, when present, must be a positive integer. Positional indexes must be unique within a manifest and contiguous starting at `1`.
- `type: array` inputs must declare `items`.
- `type: object` inputs may declare `properties`. Properties are required by default unless they declare either `required: false` or a `default`.
- `validate` is only valid on scalar input types (`string`, `number`, `boolean`, `path`).
- Optional inputs with no `default` resolve to type-shaped empty values:
  - `string`, `path` → `""`
  - `number`, `boolean` → `null`
  - `array` → `[]`
  - `object` → `{}`
- For `type: array` and `type: object`, positional values, `KEY=VALUE`, `--set KEY=...`, and `--set-file KEY=...` values are parsed as YAML/JSON snippets before validation.
- `type: path` values are rendered exactly as supplied by the user or manifest `default`; instantiation does not rewrite them to absolute paths. Relative `path` values are interpreted relative to the instantiating process `cwd` only when the CLI itself must resolve that path for its own file operations. The exception is an omitted optional `path` input with no `default`, which resolves to the empty string.
- `validate`, when present, is a Rust `regex`-crate pattern applied to the string representation of the resolved scalar value and anchored to the entire rendered value. It is enforced on every scalar it is declared on, including scalars nested inside `object` `properties` and `array` `items`; a failing match aborts instantiation with a path-qualified error (for example, `input 'agents[0].id' does not match validation pattern '…'`).
- `format`, when present, names a built-in value check applied at instantiation time, before any file is rendered. The only format in v1 is `execution-target`, which parses the value as an execution target selector ([§FS-rhei-agents](rhei-agents.spec.md#fs-rhei-agents-rhei-agents-specification)) and reports a malformed value against the input the user supplied rather than against the rendered state machine ([§FS-rhei-errors.3.1](rhei-errors.spec.md#31-execution-target-inputs)). Like `validate`, it is only valid on scalar input types and is enforced on nested `properties` and `items` scalars. `format` and `validate` may be combined; both must pass.
- `includes`, when present, is resolved and validated under
  [§FS-rhei-library.6](rhei-library.spec.md#6-includes-a-template-built-from-templates); its
  entries' inputs join this template's own
  ([§FS-rhei-library.3.4](rhei-library.spec.md#34-inputs-union)).

## 4. Template-Shipped Settings

A template may bundle a `settings.json` file alongside `template.yaml` to
declare project-scoped settings that the instantiated workspace should start
with — most commonly, the MCP server and skill profiles the state machine
references.

The file uses the standard project settings schema documented in
[Agents Specification — Global and Project Settings](rhei-agents.spec.md#11-global-and-project-settings).
It is treated as a text template file: instantiation variables (`{{name}}`)
are resolved at instantiation time so a template can parameterize
workspace-specific values (workspace ids, paths, hostnames) without exposing
host secrets.

On instantiation the rendered file is written to `.agent-grounds/rhei/settings.json`
in the output tree, where `rhei run` and `rhei validate` automatically pick it
up and compose it over the user's global `~/.config/rhei/settings.json`.

When the output joins a Panta project the file is **hoisted to the project**
instead ([§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project)): settings resolve once, at the root the plan loads from, and for
a member rhei that root is the project, not the workspace. Left in the
workspace, a template's own agent registry was silently unread, and the
template's own default targets then failed validation as unknown agents.

Example:

```json
// settings.json inside the template
{
  "mcp_servers": {
    "linear": {
      "command": ["npx", "-y", "@modelcontextprotocol/server-linear"],
      "env": { "LINEAR_WORKSPACE": "{{linear_workspace_id}}" }
    }
  },
  "skills": {
    "review-checklist": { "path": ".rhei/skills/review-checklist" }
  },
  "defaults": {
    "mcp_servers": ["linear"]
  }
}
```

With the matching manifest input:

```yaml
# template.yaml
inputs:
  - name: linear_workspace_id
    description: Linear workspace id used by the Linear MCP server
    type: string
    required: true
```

Rules:

- `settings.json` must be a UTF-8 JSON file. Instantiation fails if parsing
  the rendered file fails.
- References to host secrets use the settings file's standard `${VAR}`
  expansion — **not** template variables — so secrets are resolved at
  `rhei run` time on the user's machine, not baked into the output.
- A template that references MCP or skill ids in its `states.yaml` must
  declare matching registry entries either in its bundled `settings.json`
  or expect the user to provide them in their global settings. `rhei
  validate` (step 7 below) surfaces any remaining dangling references as
  errors.
- Users may edit `.agent-grounds/rhei/settings.json` after instantiation to replace
  template-declared entries, add project-specific overrides, or clear the
  `defaults` lists.

### 4.1. Shipped Codex Launches Ask for No Full Access

A managed ChatGPT workspace refuses `danger-full-access`, and a worker refused
it falls back to read-only, exits `0` and writes nothing. So no launch a shipped
template makes asks for it unless the user selects it:

- Laid with its defaults on a machine with no settings of its own, and again
  with its `.example-values.yaml` where it ships one, no state of a shipped
  template resolves a Codex launch whose arguments contain
  `danger-full-access`. The launch counted is the one `rhei validate` resolves —
  the state's `target` or `all_targets` selectors, or its agent and mode by
  [§FS-rhei-agents.1.4.1](rhei-agents.spec.md#141-mode-resolution-order) — with the mode's flags and the model binding's
  `autonomous_args`. A Codex launch is one whose profile resolves to the
  `codex` family or whose command runs the `codex` binary.
- Every shipped Codex profile that declares `yolo` also declares `workspace`,
  with the built-in's flags ([§FS-rhei-agents.2](rhei-agents.spec.md#2-known-agent-profiles)), and `yolo` keeps its meaning. A
  user who wants the old posture selects `codex[yolo]`.
- A shipped mode that asks for `workspace-write` belongs to a profile that
  resolves `writable_roots` ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)), written by a profile that
  replaces the built-in or inherited through `family: codex`. Without the roots
  the worker could write neither the plan nor Rhei's own state.
- A template that prepares a separate checkout for a later state records it in
  `runtime/worktree-refs/<task-id>.yaml`, so that the later state's checkout
  root, and the roots granted with it, are that checkout
  ([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)).

A plan already laid keeps the settings it was laid with.

## 5. Instantiation Template Syntax

Instantiation rendering uses a restricted [MiniJinja](https://github.com/mitsuhiko/minijinja)-style environment. This is intentionally distinct from the single-brace runtime variables (`{task_id}`, `{visit_count}`, etc.) that later `rhei` commands resolve at execution time.

Supported constructs in v1:

- `{{ expr }}` for interpolation
- `{% for item in items %}` ... `{% endfor %}` for loops
- `{% if cond %}` ... `{% else %}` ... `{% endif %}` for conditionals
- `{% raw %}` ... `{% endraw %}` for literal template syntax
- `|slug` filter for filesystem-safe slugs
- `range(stop)` and `range(start, stop)` for a numeric sequence, half-open at
  the top like Python's
- arithmetic (`+`, `-`, `*`, `/`, `//`, `%`) and comparison (`<`, `<=`, `==`,
  `!=`, `>=`, `>`) inside any expression
- `~` for string concatenation

That list is **closed**. Text that is not one of those constructs is not
instantiation syntax, and is emitted verbatim however a general-purpose
template engine would read it. In particular, **instantiation templates have no
comment syntax**: `{# ... #}` is ordinary text. A bundled shell script's
`${#ARR[@]}`, a Makefile, or any other file holding `{#` passes through
unchanged, never aborts instantiation, and never loses the text that follows
it. Because earlier versions read `{#` as a comment opener and cut everything up
to the next `#}`, rendering a file that contains `{#` also warns ([§FS-rhei-templates.5.3](rhei-templates.spec.md#53-render-diagnostics)), so a
template authored against that behavior is told its output has changed rather
than changing silently.

`range()` with arithmetic is what unrolls a *counted* structure at
instantiation time — one task per round of a loop the plan has to name
individually, because `**Prior:**`, `**Provides:**`, and `**Consumes:**` are
per-task metadata and cannot be written once for a loop the engine repeats:

```jinja
{% for k in range(1, review_rounds + 1) %}
#### Task deliver.review-{{k}}: Code review round {{k}}
**State:** review
**Prior:** Task deliver.{% if k == 1 %}implement{% else %}fix-{{ k - 1 }}{% endif %}
{% endfor %}
```

Blind rounds should also generate task-level `**Excludes:**` entries for the
other participants' statement exports. Serial scheduling and prompt prose are
not blindness guarantees; the instantiated plan must carry the boundary, and
each generated export reference must resolve in the resulting graph
([§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions)).

The same arithmetic sizes a state's own budget from the inputs that shaped the
plan — `visits: {{ 3 * review_rounds + docs_rounds + 3 }}`. Contrast this with
a counted loop (`visits:` plus a `visitCount`-conditioned transition), which
repeats *one* task's state and is the right shape when the rounds need no
per-round identity. Unrolling is for when they do.

The renderer is **strict**:

- Referencing an undefined variable or missing object property is an error.
- The environment does not load external templates; includes/imports are unavailable.

### 5.1. Resolution Rules

- Instantiation templates are resolved **at instantiation time**, producing a concrete plan with no remaining `{{...}}` / `{% ... %}` markers.
- Runtime variables (`{...}`) pass through instantiation untouched — they remain in the output for `rhei next` to resolve later.
- An unresolved `{{name}}` or missing `foo.bar` property is an **error** (fail-closed), unlike runtime variables which fail-open. This catches typos early.
- Instantiation always happens before any runtime `{...}` substitution from bundled or default state machines.
- Instantiation variables can appear in any **text** file that is materialized into the output tree. `template.yaml` is parsed before rendering, is excluded from output, and is never itself templated.
- A file is considered text if it contains no null bytes in its first 8 KiB; all other files are binary.
- Text template files must decode as UTF-8. If a file is classified as text but cannot be decoded as UTF-8, instantiation fails with a file-read error.
- Binary files (images, compiled artifacts) are copied without instantiation-variable resolution or UTF-8 decoding.

### 5.2. Escaping

To emit a literal `{{` or `{%`, prefer MiniJinja raw blocks:

```jinja
{% raw %}{{target.slug}}{% endraw %}
```

For backward compatibility, `\{{` also emits a literal `{{` and the backslash is consumed during instantiation.

`{#` needs no escape, because it is not syntax ([§FS-rhei-templates.5](rhei-templates.spec.md#5-instantiation-template-syntax)): it is emitted as written
whether or not a `#}` follows it anywhere in the file. Wrapping it in a raw
block is harmless and remains supported, so a template that already fences a
shell body in `{% raw %}` ... `{% endraw %}` keeps rendering exactly as it does
today.

### 5.3. Render Diagnostics

Every diagnostic instantiation prints about a template's text names what is in
that text. Help is derived from the failure that actually occurred, never
assigned by the part of the renderer the failure passed through — the general
rule is [§FS-rhei-errors.6](rhei-errors.spec.md#6-coverage), and this section is
what it requires of instantiation:

- A **parse failure** names the file, the opener that was never closed — `{{` or
  `{%` — and the line that opener sits on, written together as `<path>:<line>`.
  The line named is the opener's own, not the later position at which the parser
  ran out of input. The remedy names the closing delimiter that opener wants and
  offers `{% raw %}` ... `{% endraw %}` for braces that are meant to appear in
  the output.
- A **render failure** names the file, the expression that failed, and its line
  in the same `<path>:<line>` form. When the expression names an input the
  manifest does not declare, the remedy names that input, gives `{% raw %}` ...
  `{% endraw %}` as the way to emit the expression literally instead, and says
  how to list the inputs the template does declare.
- Neither names a construct the file does not contain. A failure caused by an
  unclosed `{%` is never reported as an invalid `{{ }}` expression, and no
  instantiation diagnostic mentions comments, which are not syntax here ([§FS-rhei-templates.5](rhei-templates.spec.md#5-instantiation-template-syntax)).
- A `{% raw %}` ... `{% endraw %}` region is literal text and is never blamed:
  an unclosed opener inside one is not a failure and is not reported as one.
- Where no unclosed opener can be identified, the message falls back to the
  position the underlying parser reported, and quotes that parser's own words
  rather than contradicting them.
- An **unsafe input placement** into a YAML block scalar is refused before
  the invalid rendered file is written, including with `--keep-on-error`. This
  applies when interpolating an input's text makes the YAML invalid because a
  carried line break leaves the scalar's indentation, or a carried character
  is forbidden by YAML. It includes U+2028 LINE SEPARATOR, U+2029 PARAGRAPH
  SEPARATOR, U+0085 NEXT LINE, U+000A LINE FEED and U+FFFE in that unsafe
  placement; it is not a blanket ban on those characters or on multiline input.
  The refusal identifies the original input name, the one-based item number
  for a list item (also when emitted through a loop variable), the offending
  `U+` code and its character name where assigned, and the destination template
  file and block-scalar placement. The diagnostic or its help names the source
  values file when supplied by `--values`; for other input sources it identifies
  the supplying argument, file or manifest default. Help directs the reader to
  correct that value for the named placement and retry instantiation, rather
  than suggesting a template syntax error or validation of a rendered file.
  This attribution follows the effective value through the supported input
  resolution paths, not an overridden value's source. Unused and overridden
  values are not refused for characters they never place. Currently successful
  placements retain their bytes: ordinary Unicode text, text/script output,
  valid multiline YAML placements and the input sentinel round trip
  ([§FS-rhei-templates.5.4](rhei-templates.spec.md#54-reserved-code-points)). No quoting filter or value rewriting is implied.

The `<path>` of every message and warning in this section is written in the
platform's own spelling, so the file a Unix reader is sent to as
`scripts/emit.sh:5` is named `scripts\emit.sh:5` on Windows — the one declared
difference here, and the spelling that platform's own shell and editor take
([§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity)).

Rendering a file whose text contains `{#` also emits one **warning** per file on
stderr, naming the file and the line of the first occurrence and saying that the
text is now emitted verbatim ([§FS-rhei-templates.5](rhei-templates.spec.md#5-instantiation-template-syntax)). The warning is not a failure: instantiation
proceeds and the exit code is unchanged, so `--dry-run` is the way to ask which
files a template has that earlier versions silently cut.

### 5.4. Reserved Code Points

Emitting `{#` and `\{{` as written ([§FS-rhei-templates.5](rhei-templates.spec.md#5-instantiation-template-syntax), [§FS-rhei-templates.5.2](rhei-templates.spec.md#52-escaping)) costs a handful of code points:
rendering stands them in for that text while the parser is looking at it and
puts the text back afterwards. They are a C1 control and two private-use
scalars, which no plan, script, or configuration file is authored with. They are
reserved against a template's own **text** only: an input value that carries one
is resolved into the output as the value it is. A template file whose text
carries one is refused before it is rendered, by an error naming that file and
the code point, rather than having the code point quietly rewritten into
something the author did not write.

## 6. CLI Commands

### 6.1. `rhei instantiate`

Create a concrete plan workspace from a template.

```
rhei instantiate [template] [input ...] [options]
rhei instantiate [template] [input ...] --into <rhei>[.<task>] [options]

Arguments:
  [template]                   Template name or path to a template directory
  [input ...]                  Positional input values or key=value assignments

Options:
  --set <key>=<value>          Set an input value (repeatable)
  --set-file <key>=<path>      Set an input value from file contents (repeatable)
  --values <file>              Load input values from a YAML or JSON file (repeatable;
                                 later files, then input args / --set, then --set-file
                                 override earlier values)
  --output <path>              Output directory (default: <project>/<template-name>/
                                 inside a Panta project, else ./<template-name>/, where
                                 <template-name> is the directory basename of the
                                 resolved template — see §6.2)
  --execute                    Instantiate and immediately begin execution
  --dry-run                    Show what would be generated without writing files
  --keep-on-error              Keep output directory on validation failure
  --list-inputs                Print the template's input schema and exit
  --into <target>              Union the template into an existing rhei instead of
                                 laying a new one: `<rhei>` places its tickets at the
                                 rhei's top level, `<rhei>.<task>` under that task.
                                 Mutually exclusive with --output, --execute,
                                 --keep-on-error and --state-machine.
                                 §FS-rhei-library.2
```

#### 6.1.1. Input UX

`rhei instantiate` supports three equivalent ways to provide simple template
inputs:

```bash
rhei instantiate spec-review docs/functional-spec/rhei-run.spec.md
rhei instantiate code-review target=src/auth review_passes=3
rhei instantiate code-review --set target=src/auth --set review_passes=3
```

`--set` remains the explicit, script-safe form. Bare `KEY=VALUE` arguments are
short syntax for `--set KEY=VALUE`. Bare values without `=` are positional input
values.

A template may opt into positional input values by declaring `positional` on
one or more inputs:

```yaml
inputs:
  - name: spec
    description: Path to the specification file to review
    type: path
    positional: 1

  - name: criteria
    description: Additional things to look for during review
    type: string
    required: false
    default: ""
```

With that manifest, these commands are equivalent:

```bash
rhei instantiate spec-review docs/functional-spec/rhei-run.spec.md
rhei instantiate spec-review spec=docs/functional-spec/rhei-run.spec.md
rhei instantiate spec-review --set spec=docs/functional-spec/rhei-run.spec.md
```

For backward-compatible convenience, if a template declares exactly one
required input and no `positional` fields, one bare input value maps to that
required input. Templates with zero required inputs, multiple required inputs,
or multiple bare input values must declare `positional` fields or use explicit
`KEY=VALUE` / `--set` input.

Input arguments are parsed as follows:

- `KEY=VALUE` is an assignment when `KEY` is a valid input identifier. The key
  must name a declared template input.
- A value containing `=` is treated as a positional value when the text before
  the first `=` is not a valid input identifier. This keeps path-like values
  containing `=` usable.
- A positional value is assigned to the input with the matching `positional`
  index. When using the single-required-input fallback, it is assigned to that
  required input.
- Supplying the same input more than once is allowed. Later values from the
  same precedence group override earlier values.
- If both a positional value and an explicit assignment set the same input, the
  explicit assignment wins.
- `--set-file KEY=PATH` remains the file-content form and has higher precedence
  than positional values, `KEY=VALUE`, and `--set`.

Every rule above holds for `--into` as it does for `--output`: the positional
arguments are the template's inputs either way, which is why the destination is
a flag ([§FS-rhei-library.2](rhei-library.spec.md#2---into-placing-a-template-into-a-plan-or-a-project)).

#### 6.1.2. Behavior

1. **Show choices when omitted.** If no template is provided, print the same human-readable discovered-template list as `rhei templates` and exit successfully.
2. **Locate template.** Resolve `<template>` through the per-name discovery
   chain in [§FS-rhei-templates.1.2](rhei-templates.spec.md#12-the-ancestor-walk-checks-both-names-at-each-level) unless it is already a filesystem path. The first matching
   directory wins; named instantiation loads that copy and reports its load or
   validation error rather than falling through to a farther copy. Direct paths
   include absolute paths, relative paths containing `/`, and dot-prefixed
   relative paths such as `./my-template` or `../templates/review`. A direct
   path bypasses discovery. When a named template is not found and a discovered
   template name is sufficiently similar, include that closest name as a
   suggestion in the lookup error.
3. **Load manifest.** Parse `template.yaml`, validate schema.
4. **Collect inputs.** Resolve inputs using this precedence order: manifest defaults < `--values` files from left to right < positional input values < `KEY=VALUE` input arguments and `--set` flags from left to right < `--set-file` flags from left to right. Error on missing required inputs, unknown input names, ambiguous positional values, or duplicate `positional` declarations. Validate types and `validate` patterns. For `array` / `object` inputs, positional values, `KEY=VALUE`, `--set`, and `--set-file` values are parsed as YAML/JSON snippets before validation.
5. **Render templates.** Walk all materialized text files in the template directory and render them through the restricted MiniJinja environment. `template.yaml` is parsed before this step and is never rendered into the output. Error on any unresolved instantiation template reference.
6. **Write staged output.** In normal mode outside a Panta project, copy the resolved tree to `--output` as before. For a prospective project member, render into a uniquely named hidden sibling of `--output` under the same parent. Project discovery ignores this incomplete directory, and same-parent placement permits atomic publication. `--output` must not already exist; instantiation fails rather than merging into or overwriting it. `--dry-run` applies the same existence check: an existing `--output`, whether passed explicitly or taken as the default, refuses the dry run with the error a real write gives ([§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project)) and exit code 1, so a preview never passes a command its real write refuses. Otherwise `--dry-run` materializes into a temporary scratch directory instead of `--output`, validates that scratch output, and reports what would have been written. Preserve directory structure and file permissions; a symbolic link is laid as a copy of what it names, with that file's permissions ([§FS-rhei-templates.6.1.6](rhei-templates.spec.md#616-linked-template-files)). Hidden files and directories (names starting with `.`) and `template.yaml` itself are excluded from copied template input. A root-level `settings.json` in the template is moved to `.agent-grounds/rhei/settings.json` under the output root; all other files preserve their template-relative paths. A template that declares `includes:` has each included template rendered and unioned into this staged tree in list order before it is validated ([§FS-rhei-library.6](rhei-library.spec.md#6-includes-a-template-built-from-templates)).
7. **Validate and publish.** Validate a prospective member through its project under the intended final member id, using the staged files as that member's source. For a composition, construct and serialize the complete lock before final validation, and validate with the lock present in the staged tree. Reconcile template settings with project settings for this validation without exposing a half-applied member or settings merge. Resolve the member's own state machine, callbacks, and every `agent`, `model`, `mcp_servers`, and `skills` reference in that final project context. After validation succeeds, commit the reconciled project settings and atomically rename the hidden sibling to `--output`; that rename publishes the flat workspace, settings, and lock together. A successful command publishes exactly one visible member. Validation, lock serialization/write, or publication failure removes staged output and restores prior project settings unless `--keep-on-error` is passed. With `--keep-on-error`, retain the whole staged set, including any successfully written lock and reconciled settings, at the requested visible path when safe or at the reported hidden staging path otherwise. Because the project loader is strict, invalid retained output makes project-scoped commands fail until it is repaired or removed. Standalone validation continues to use the output's `states.yaml` when present and the built-in default otherwise.
8. **Or union into an existing rhei.** With `--into`, steps 6 and 7 are replaced: the rendered template is unioned into the target's own `states.yaml`, index frontmatter and task files under [§FS-rhei-library.3](rhei-library.spec.md#3-the-union-rules)'s three rules, the whole result is validated in memory, and only then is anything written — under the sibling lock a create takes ([§FS-rhei-new.4](rhei-new.spec.md#4-ids)), keeping the host's bytes and inserting the template's entries at the end of each block. Nothing is staged, so a refusal leaves the target byte-identical and `--keep-on-error` has nothing to keep. The target must have a machine in its own execution root ([§FS-rhei-library.2.1](rhei-library.spec.md#21-the-machine-the-target-must-have)). `settings.json` hoists exactly as [§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project) specifies. `--dry-run` prints the insertion and writes nothing. When the target is a Panta project rather than a rhei, [§FS-rhei-library.2.2](rhei-library.spec.md#22-a-project-target) says what is laid instead.
9. **Print summary.** After successful validation, print a human-readable instantiation summary with the output path, task/state counts, instantiated output tree, rendered task tree, the last few rendered task definitions in source order, and a stop-point explanation. `--dry-run` performs the same serialization and validation in scratch and writes nothing at the requested output. For normal instantiation without `--execute`, the stop point is the next ready task and the reason is that execution has not started. With `--into`, the summary is the insertion instead: what the union added, where, and how many tickets it placed.
9. **Print invocation.** Only after a successful instantiation or dry run, print a shell-safe `rhei instantiate ... --output <path>` command that shows how to instantiate the same template and input values again. The printed command uses the resolved output path, so shell expressions such as `$(date ...)` appear as the concrete path value seen by the CLI. Its label says what the command is. After `--dry-run` it is the real write still to come, and the label is the imperative `Instantiate this template with:`. After a real write, with or without `--execute`, it is a record of what ran, and the label is the past-tense `Instantiated with:`: running it again is refused, because its `--output` now exists. With `--into`, no invocation is printed.
10. **Execute (optional).** When `--execute` is passed, invoke `rhei run <output>` after successful validation. `rhei run` uses the instantiated output's root `states.yaml` by default when present; otherwise it falls back to the built-in default.

Publication must atomically refuse any existing destination, including a path
created after staging began. It never replaces or removes that competing path.
If the platform or filesystem cannot perform a no-replace atomic directory
rename, publication fails without exposing the staged member. Linux/Android,
Apple platforms, Redox, and Windows use their native no-replace operations;
other platforms currently fail closed. On publication failure, prior project
settings are restored. With `--keep-on-error`, if the requested path cannot be
used safely, keep the rendered tree and reconciled settings in hidden staging
and report that location for inspection; otherwise remove staging as usual.

**Dry-run project validation.** For a prospective project member, `--dry-run`
performs step 7 in scratch using the requested destination's enclosing project,
intended final member id, and reconciled project settings. It performs the same
strict project parse and validation as a real write, including existing sibling
plans; a malformed sibling remains an error even when the new member does not
depend on it. Publication alone is omitted. The output-path existence check in step 6
comes first, as in a real write: an existing destination refuses the dry run
before any project validation. Previewing an existing destination never alters it.
On success or refusal, dry run leaves the requested output and all existing
project files and settings unchanged, discards scratch output, and retains
nothing even with `--keep-on-error`.

**Existing sibling refusal.** If an existing sibling's parse blocks project
validation, both modes identify it as an existing sibling blocking project
validation, name the actual sibling file as the source, and preserve its parser
source context. The shell-safe remedy is `rhei validate <target>`, where the
target is the one that reproduces the sibling's parse error: the plan itself for
a standalone sibling plan, the owning workspace for a task fragment of an
authored workspace, and the project for a task file under the project's
`basin/`, which is parsed only as part of the project
([§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis)). Paths must identify the inspectable sibling and target from the
invocation's working directory, never scratch or the new output
([§FS-rhei-errors.4](rhei-errors.spec.md#4-paths-in-errors)). The diagnostic distinguishes the sibling from the
instantiated output. It may say the instantiated output itself validated only
after that validation has actually completed; a sibling parse failure alone
does not establish that claim. A refusal of the instantiated output's own
rendered files names the template files they were rendered from
([§FS-rhei-errors.4.1](rhei-errors.spec.md#41-a-refused-rendering-names-the-template-file)).

For a template that declares `includes:`, step 5 is followed by one union per
entry, in list order, as
[§FS-rhei-library](rhei-library.spec.md#fs-rhei-library-composition-by-graph-union)
requires; the result then rejoins this procedure at ordinary output placement,
validation, summary, reproducible invocation, and optional execution. An
including template is discovered, listed, validated and gated exactly as a flat
one is, keeps its own name, and shows the union of its own inputs and its parts'
([§FS-rhei-library.3.4](rhei-library.spec.md#34-inputs-union)).

#### 6.1.3. Instantiation Summary Output

After successful validation, `rhei instantiate` prints a compact report before
the reproducible invocation. The report is intended to be useful for both
humans and agent-orchestrator logs: it shows what was created, which tasks are
present, the most recent task definitions, and why instantiation stopped.

The summary uses these headings in order:

```text
=== Instantiation Summary ===
Output: <output-path>
Source: template <state-or-roots> · inputs <state-or-roots>
Tasks: <count>
States: <state=count[, ...]>

Files:
  <output-path>/
  ...

Task tree:
  - Task <id>: <title> [<state>]
  ...

Recent task definitions:
--- Task <id>: <title> [<state>] ---
### Task <id>: <title>
**State:** <state>
...

Stopped:
  <stop reason>
  [<gated tasks>]
```

Paths in the report — the `Output:` line, the `Files` root, the `Stopped`
follow-up commands, the placement report, and the reproducible invocation's
`--output` — render relative to the working directory whenever they sit inside
it. The report is read, and its commands pasted, from that directory:
`rhei next panta/product-management` is what a reader actually types, where the
absolute form merely restates where they already are. Paths outside the working
directory stay absolute.

`Source` says whether what the instantiation read was committed, in two groups
([§FS-rhei-templates.6.1.5](rhei-templates.spec.md#615-source-identity)): `template` — the template's own files, its
`includes:` parts and, with `--into`, the placed template — and `inputs` — the
values and `--set-file` files. A group whose every file is `clean` prints
`clean`, a built-in template prints `builtin`, and an `inputs` group that read no
file prints `none`. Otherwise the group prints one entry per **root** holding a
file that is not clean, joined by `, `, as `<root> <state> (<n> file[s])`: a
root is a repository's top level, or the directory of a file outside any
repository, and it renders relative to the working directory like the other
paths here. The line is bounded by the roots, not by the files:

```text
Source: template clean · inputs /tmp/ephor-lay-x1y2 unversioned (1 file)
Source: template templates dirty (1 file) · inputs none
```

It is local output, so it may name paths; the fence and `rhei summary` never do.

`Files` prints the full instantiated output tree, including hidden files that
were generated by instantiation such as `.agent-grounds/rhei/settings.json`. The root line
uses the user-requested `--output` path. In `--dry-run`, this is still the
requested path even though the rendered files live in a temporary scratch
directory and are discarded after validation.

`Task tree` prints every rendered task in source order, preserving hierarchy by
indentation. Each line includes the canonical task kind, task id, title, and
current state.

`Recent task definitions` prints up to the last five rendered task definitions
in source order. Each definition reconstructs the task heading, `**State:**`,
`**Prior:**` when present, `**Assignee:**` when present, and the task body. It
does not inline child task definitions under a parent; child tasks appear as
their own recent definitions when they are among the last five tasks.

`Stopped` explains the current hand-off point:

- In `--dry-run`, the reason says rendering and validation succeeded but no
  files were written to the requested output path.
- If all tasks are terminal, the reason says the plan is already complete.
- If at least one task is ready, the reason names the next ready task and shows
  `rhei run <output>` and `rhei next <output>` follow-up commands:
  ``instantiation stopped before execution; next ready task is <task>. Run
  `rhei run <output>` or claim it with `rhei next <output>`.`` This is the
  stop point of step 9 of [§FS-rhei-templates.6.1.2](rhei-templates.spec.md#612-behavior), and a task in a gating state
  never replaces it. When tasks are also in a gating state, a second line under
  `Stopped:` lists the first three of them, with ` (+<k> more)` for the rest:
  `<n> task waits on a person at a human gate: <tasks>.`, or `<n> tasks wait on
  a person at a human gate: <tasks>.` when `<n>` is more than one.
- If no task is ready and one or more tasks are in a gating state, the reason
  lists the first few human-gated tasks:
  `instantiation stopped at a human gate: <tasks>.` The summary says the
  instantiation stopped at a gate only in this case.
- If no task is ready because prerequisites are incomplete, the reason lists
  the first few blocked tasks.
- If none of the above applies, the reason says validation succeeded but no
  claimable task was found.

#### 6.1.4. Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Any instantiation error, including template lookup failure, missing or invalid inputs, unresolved instantiation variables, output-path conflicts, validation failure, or `--execute` runtime failure surfaced by the CLI |

#### 6.1.5. Source identity

Every instantiation records where its template came from and whether that
source was committed, in the fence line of [§FS-rhei-library.7.1](rhei-library.spec.md#71-the-fence-comment-is-the-whole-of-template-provenance) — the only
place it is written. Nothing is refused on account of it: a dirty template, a
template outside any repository, and a machine with no git all instantiate
exactly as before. It is recorded, not enforced.

1. **Which files.** The files the instantiation actually read, each with its
   symlinks resolved to the file they name. The *template's own* files are its
   tree (`template.yaml` included), every `includes:` part's tree, and, with
   `--into`, the placed template's tree. The *inputs* are every `--values` and
   `--set-file` file.
2. **The state of one file**, asked of the repository that holds it, found from
   the resolved file's own directory:
   - `clean` — tracked and unmodified against that repository's HEAD;
   - `dirty` — modified, staged, untracked or ignored;
   - `unversioned` — no repository holds it;
   - `unknown` — git could not be run, or failed.
   Git runs with `--no-optional-locks`, so asking never writes the index.
3. **The state word** on a fence is the worst of the template's own files, in
   the order `dirty` > `unknown` > `unversioned` > `clean`. A template built
   into rhei has no files to ask about and reads `builtin`. The inputs never
   enter the state word: a values file an orchestrator writes to a temporary
   directory leaves a committed template `clean`, and shows only on the
   `Source:` line of [§FS-rhei-templates.6.1.3](rhei-templates.spec.md#613-instantiation-summary-output).
4. **The commit** is the HEAD of the repository that holds the resolved template
   directory. `git:` spells it `<repo>@<40-hex>`, where `<repo>` is the
   repository's remote reduced as [§FS-rhei-summary.4](rhei-summary.spec.md#4-what-the-summary-never-contains) reduces one — the
   `upstream` remote, else `origin` — and `git:<40-hex>` when neither remote
   reduces. A template in no repository, or a machine with no git, writes no
   `git:` field.
5. **The digests.** `src:sha256:` is the existing digest of the template's
   source tree ([§FS-rhei-library.7.1](rhei-library.spec.md#71-the-fence-comment-is-the-whole-of-template-provenance)), never of rendered output. `inputs:sha256:`
   is the sha256 of the resolved input map, encoded as JSON with keys in sorted
   order and no insignificant whitespace, after every values, `--set` and
   `--set-file` source has been applied.

#### 6.1.6. Linked template files

A template may hold a symbolic link where it would hold a file or a directory,
which is how several templates share one copy of a script. Instantiation reads
a link as what it names, as source identity already does
([§FS-rhei-templates.6.1.5](rhei-templates.spec.md#615-source-identity)). The output holds no link: each one is laid as a
copy of what it names.

1. **A linked file** is rendered or copied like any other file and laid with
   the permissions of the file it names. A link has no permissions of its own
   to preserve, so a `755` script stays `755` and a `644` note stays `644`.
   Neither comes out at the link's own `777`.
2. **A linked directory** is laid as a directory with the permissions of the
   directory it names, and its entries are walked like the template's own.
3. **A link back into the walk is refused.** When a linked directory names a
   directory the walk is already inside, the template directory included, or
   one above it (`lib -> ..`), laying it would never end. Instantiation fails
   before it lays the link. The error names the link and the directory it
   resolves to.
4. **A link that names nothing is refused.** The error names the link and the
   target it cannot reach, and does not report the link as a missing file,
   since the link is right there in the template.

### 6.2. Instantiating inside a Panta project

A template is not a free-floating directory. Dropped next to `index.panta.md`
it becomes a member rhei: it keeps the state machine it declares
([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)), but the project — not the workspace — owns the one
settings root ([§FS-rhei-agents.1.1](rhei-agents.spec.md#11-global-and-project-settings)) that governs it. `rhei instantiate`
therefore resolves the enclosing project before writing, and reconciles with
it.

**Output spelling does not change membership.** From a project root,
`--output new`, `--output ./new`, and an absolute path to that same `new/`
directory all create the member rhei `new`. A bare relative output's empty
immediate parent denotes the working directory. All three spellings receive
the same project-scoped validation, publication, and project settings ownership:
a malformed sibling plan refuses the instantiation before publication, leaving
no requested output or persistent settings change; a successful instantiation
merges bundled settings into the project root, preserving existing values and
leaving no workspace settings copy. Membership still depends only on the
immediate parent containing `index.panta.md`; discovery does not recurse, and
the existing output defaults and flags retain their meanings.

**Default output.** Run inside a project, a template's default output is
`<project>/<template-name>/` — the project is the default home for a new rhei
([§FS-rhei-panta.2](rhei-panta.spec.md#2-default-home-for-new-rheis)), the same place the empty-project message points at.
Defaulting to the working directory instead dropped the workspace where
discovery never looks, so the command reported success and `rhei list` still
said the project had no tickets. Outside a project the default stays
`./<template-name>/`, and a project at or above a ceiling is outside
([§FS-rhei-panta.6.8](rhei-panta.spec.md#68-a-ceiling-stops-every-upward-walk)).

**A taken output directory is a naming problem, and the error says so.** The
default output is the template's own name, and a rhei's id *is* its directory
name ([§AR-rhei-panta.1](../architecture/rhei-panta.spec.md#1-on-disk-layout)), so instantiating the same template a second time in
one project always collides. That second instantiation is not an edge case —
it is reviewing a second spec, auditing a second subject, running a second
release checklist, the most likely next thing anyone does with a template. The
error therefore names the cause, explains that the directory name becomes the
rhei id prefixing every ticket id, and prints a ready command with a free name
filled in:

```text
'panta/spec-review' already exists, so template 'spec-review' has already been
instantiated here under that name. A second copy needs its own directory,
because the directory name becomes the rhei id every one of its ticket ids is
prefixed with. Name it for what it is about:
  rhei instantiate spec-review spec=docs/payments.spec.md --output panta/spec-review-2
```

A bare `output path '…' already exists` left the user to rediscover `--output`
and to guess whether a second copy was supported at all. An explicit
`--output` that is taken keeps the short form — the caller chose that path, so
the only news is that it exists.

**State machines compose; nothing to reconcile.** The state machine is a
property of the rhei, defaulted by the project ([§AR-rhei-panta.4](../architecture/rhei-panta.spec.md#4-state-machine-binding),
[§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)): a template that declares its own machine lands as a member
running under it, its `states.yaml` staying in the workspace root where
per-rhei resolution finds it, and the project manifest is not edited on a
member's behalf. A template that declares nothing inherits the project default.
Ten templates with ten machines coexist in one project — each is a distinct
process, and that is the product's normal shape, not an edge case.

Two earlier mechanisms are deliberately gone. *Refusal* — rejecting a template
whose machine differed from the project's — walled off every template but the
first, contradicting the multi-routine pitch. *Silent adoption* — writing the
machine of a template laid as a member into `index.panta.md` as the project
default — silently re-governed every later plain rhei: a hand-written
`launch.rhei.md` on `pending`/`completed` then validated against the template's
machine and failed. Both existed only to police a uniformity the model no longer
requires. A template whose only job is to lay a project's default is a different
thing, laid outright rather than as a side effect of laying a member
([§FS-rhei-templates.6.4](rhei-templates.spec.md#64-laying-a-panta-project)).

**Settings hoist.** A template's bundled `settings.json` ([§FS-rhei-templates.4](rhei-templates.spec.md#4-template-shipped-settings)) is written to the
*project's* `.agent-grounds/rhei/settings.json` rather than the workspace's, merged
key-by-key into whatever is already there. Values the project already defines
always win — a template must not quietly redefine an agent the operator
configured — and both the added keys and the kept ones are reported. No copy is
left in the workspace, where nothing would read it.

**A project settings file the hoist read from the deprecated home is reported
as superseded, not as material to move.** The merge is written to
`.agent-grounds/rhei/settings.json` and the deprecated file is left on disk
holding its pre-merge content, so the generic move-warning ([§FS-rhei-templates.1.3](rhei-templates.spec.md#13-the-deprecation-warning)) would be
actively wrong here: it names a path rhei has just written itself, and obeying
it drops the template's entries. The hoist therefore says its own piece
instead, naming the deprecated file, stating that the merged file supersedes it
and that it can be deleted. Rhei does not delete it — rhei wrote the workspace
copy it removes above, and it did not write this one.

**A discarded instantiation leaves no hoist behind.** Settings are reconciled
in staging for validation and committed with publication
([§FS-rhei-templates.6.1.2](rhei-templates.spec.md#612-behavior)). Discarding output leaves prior project settings
and directories unchanged; a failed publication restores them. A command that
failed must not change which file the project reads. On a real write,
`--keep-on-error` keeps the hoist with the output. A dry run never commits or
retains the hoist, including with `--keep-on-error`.

**Standalone output inside a git repository.** A standalone workspace — what
`--output` outside any project produces — lands outside any project, so
no init-managed ignore rule covers it: `git status` reports it as untracked
even when the repository gitignores `panta/` on the position that planning
state is working material ([§FS-rhei-init.3](rhei-init.spec.md#3-ignore-rules)). Instantiation does not edit
`.gitignore` itself — a standalone workspace is deliberately also how
committed, versioned workspaces (checked-in examples) are produced, so the
versioning call belongs to the user. Instead, when the standalone output sits
inside a git repository and is not already ignored, the summary states that
the workspace is untracked and names the `.gitignore` entry that would ignore
it. No note is printed for output that is already ignored, outside any
repository, or a member of a project.

**Validation scope.** A member rhei is validated *through its project*, because
that is the only context in which its machine and settings resolve. Validating
the workspace in isolation is what let `rhei instantiate` print
"Validation succeeded" for output that made every project-scoped command fail.
This applies equally to a real write and a dry run, including a plan template
laid by `--into <project>` ([§FS-rhei-templates.6.1.2](rhei-templates.spec.md#612-behavior)). Dry run reconciles bundled
settings in scratch with existing project values winning, just as the real
write does, and never commits the merge.

**Publication is the handoff boundary.** A project member is rendered and
validated in a hidden same-parent staging directory under its intended final
id, so neither a live run nor any other project command can discover partial
output. The atomic rename to the requested member path publishes the complete,
project-valid member exactly once. A live unrestricted `rhei run` may admit it
at its next checkpoint ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)); an explicit
`--rhei` selection remains fixed. A program handing follow-on work to its
enclosing run invokes `rhei instantiate` without `--execute`. The
`--execute` flag retains its separate-run meaning and is not a nested-run
handoff mechanism.

**Output that the project cannot see.** An `--output` path under the project
but not directly next to `index.panta.md` is not a member: discovery never
recurses ([§AR-rhei-panta.1](../architecture/rhei-panta.spec.md#1-on-disk-layout)). That is allowed, but warned about, naming the
member path that would have worked.

### 6.3. `rhei templates`

List available templates, or show one template in detail.

```
rhei templates [template] [options]

Options:
  --json                       Output as JSON
  --source <project|user|all>  Filter by source (default: all)
```

Without a positional, prints a table of discovered templates with name,
version, description, source path, and required input count. Project-local
names are aggregated across every ancestor in [§FS-rhei-templates.1.2](rhei-templates.spec.md#12-the-ancestor-walk-checks-both-names-at-each-level) and appear once each; user
and built-in copies appear only when no project ancestor already contributed
that name. `--source` filters this listing by tier without changing named
lookup precedence.

A project template ([§FS-rhei-templates.2](rhei-templates.spec.md#2-directory-layout)) is listed like any other, never dropped: the listing
is how a caller finds out what `--output` will produce. The JSON entry carries a
`layout` key — `single-file`, `workspace`, or `project` — and the human table
marks a project template as one.

With a template name (or a path to a template directory), prints that
template's detail: source, path, and the same input schema
`rhei instantiate <template> --list-inputs` prints, followed by an
instantiation hint. Naming a template is the natural gesture after reading
the list — it must answer with the template, not an argument error. `--json`
emits the single template as one object in the list's entry shape. For valid
copies, named detail selects the same source, path, and manifest that an
unfiltered listing and named instantiation select.

When discovery encounters an unreadable or invalid template directory,
`rhei templates` skips it and prints the existing warning instead of failing
the entire listing or detail lookup. This skip may expose the next valid copy.
It does not change named instantiation's rule in [§FS-rhei-templates.6.1.2](rhei-templates.spec.md#612-behavior): instantiation stops at
the first matching directory and reports that copy's error. Deprecated-home
warnings remain governed by [§FS-rhei-templates.1.3](rhei-templates.spec.md#13-the-deprecation-warning) and fire only for copies actually read.

#### 6.3.1. The JSON entry carries the whole input schema

`--json` is the surface another program reads a template through, so every
input in the entry carries every key the manifest declared for it — not the
subset the human table prints:

| Key | Value |
| --- | --- |
| `name`, `type`, `required`, `description` | always present |
| `default` | the declared default, or `null` |
| `validate` | the declared pattern, or `null` |
| `format` | the declared format ([§FS-rhei-templates.3.1](rhei-templates.spec.md#31-validation-rules)), or `null` |
| `positional` | the declared 1-based slot, or `null` |
| `items` | for `type: array`, the element schema; `null` otherwise |
| `properties` | for `type: object`, a name → schema map; `null` otherwise |

`items` and `properties` nest the same value schema — `type`, `required`,
`default`, `validate`, `format`, and their own `items` and `properties` — so a
caller can walk an array of execution targets or a record of typed fields
without opening `template.yaml`, which a built-in template has nowhere on disk
to open.

This is what lets a caller build an input form rather than a text box:
`format: execution-target` says a value is an agent selector and not free
text, `items.format` says the same of every element of an array, and
`positional` says which input the template treats as its principal one.

### 6.4. Laying a Panta project

A **project template** carries `index.panta.md` where a plan template carries
its plan ([§FS-rhei-templates.2](rhei-templates.spec.md#2-directory-layout)). It is how a *project* — a lifecycle machine, the scripts and
prompt fragments that machine runs, the settings it needs, and the member rheis
that belong to it — ships as a template rather than as a hand-written script
that renders a machine, copies it over a project's, links its bundle and edits
the manifest.

`rhei instantiate <project-template> --output <dir>` lays a whole project at a
`<dir>` that does not exist yet, after rendering with the collected inputs
exactly as [§FS-rhei-templates.6.1.2](rhei-templates.spec.md#612-behavior) steps 3–5 do:

- **the manifest**: the rendered `index.panta.md` at `<dir>`;
- **the default machine**: the rendered `states.yaml` at `<dir>/states.yaml`,
  ending in its `laid` fence ([§FS-rhei-library.7.1](rhei-library.spec.md#71-the-fence-comment-is-the-whole-of-template-provenance)).
  That file's presence is what makes it the project default
  ([§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution) clause 2), so laying it writes **no `**States:**`
  line** anywhere — the line is refused
  ([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)), so a template's manifest cannot carry one;
- **the bundle**: `prompt_templates/*` and `scripts/*` **copied** beside the
  manifest, never symlinked, so the project is self-contained even when the
  template is a built-in inside the binary and nothing platform-specific enters
  the behaviour ([§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity)), and a project template's `--into` never writes through a link a project
  already has ([§FS-rhei-library.2.2](rhei-library.spec.md#22-a-project-target)). Other bundled files travel as they
  do for a plan template, except `README.md`, which describes the template;
- **the settings**: a bundled `settings.json` hoisted to
  `<dir>/.agent-grounds/rhei/settings.json` as [§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project) specifies;
- **the members**: one member rhei per `includes:` entry, laid at
  `<dir>/<entry-name>/` by the same member-laying path the default `--output`
  inside a project takes ([§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project)) — rendered, staged, validated through the
  project and published the same way. A member is a directory whose name is its
  rhei id ([§AR-rhei-panta.1](../architecture/rhei-panta.spec.md#1-on-disk-layout)). An entry carrying `under:` is refused naming the
  entry ([§FS-rhei-library.6.1](rhei-library.spec.md#61-under)).

The laid project is then validated as a project, and nothing is published
unless it passes: a project template that does not lay a valid project is not a
template that stands alone. A laid project is an ordinary project — `rhei
validate`, `rhei run` and `rhei list` cannot tell it was laid.

`rhei instantiate <project-template> --into <project>` lays the same parts into
a project that already exists: it keeps the project's own manifest, lays the
default machine by replacing the root `states.yaml`, replaces the bundle with
it and names every bundle file that changes, and lays only the members that are
not already there ([§FS-rhei-library.2.2](rhei-library.spec.md#22-a-project-target)). Replacing a default refuses
before writing when it would strand a ticket ([§FS-rhei-library.2.3](rhei-library.spec.md#23-the-default-machine-is-replaced-never-unioned-into)). `--output`
and `--into` are the same renderer and the same writer, told apart by whether
the project is already there, and the same template laid both ways — once into
a scratch directory, once onto a fresh project — produces the same default
machine, the same bundle, the same settings and the same members.

This is not the silent adoption [§FS-rhei-templates.6.2](rhei-templates.spec.md#62-instantiating-inside-a-panta-project) rules out. Naming the project's default is
the whole of what a project template is for, so writing it is the command the
caller ran rather than a side effect of laying something else
([§DA-per-rhei-state-machines](../decisions/architectural/per-rhei-state-machines.md#da-per-rhei-state-machines-the-state-machine-is-a-per-rhei-property-defaulted-by-the-manifest) item 8).

**Example**

**Template: `code-review`**

```
~/.agent-grounds/rhei/templates/code-review/
├── template.yaml
├── states.yaml
├── prompt_templates/
│   └── review.md
├── index.rhei.md
├── tasks/
│   └── 01-review.md
└── workflow.sh
```

**`template.yaml`**

```yaml
name: code-review
version: 1.0.0
description: Multi-pass code review with fix loop

inputs:
  - name: target
    description: File or directory to review
    type: path
    positional: 1

  - name: review_passes
    description: Number of review iterations
    type: number
    default: 2

  - name: model
    description: Model to use for review
    default: claude
```

**`prompt_templates/review.md`**

```markdown
Review pass {visit_count} of {visits} for Task {task_id}: {task_title}.
Focus on `{{target}}`.
Write findings to `{review_notes_path}`.
```

**`index.rhei.md`**

```markdown
# Rhei: Code Review — {{target}}

## Overview
Automated {{review_passes}}-pass review of `{{target}}` using {{model}}.
```

**`tasks/01-review.md`**

```markdown
### Task review: Review {{target}}
**State:** review

Review `{{target}}` for correctness, style, and security issues.
Write findings to `{output.review-notes.path}`.
```

**`states.yaml`**

```yaml
name: code-review
version: 1.0.0

states:
  review:
    description: Review pass
    prompt_template:
      name: review
      values:
        visit_count: "{visit_count}"
        visits: "{visits}"
        task_id: "{task_id}"
        task_title: "{task_title}"
        review_notes_path: "{output.review-notes.path}"
    visits: {{review_passes}}
    outputs:
      - name: review-notes
        path: runtime/reviews/task-{task_id}-review-{visit_count}.md

  fix:
    description: Fix findings from review
    instructions: |
      Fix pass {visit_count} of {visits} for Task {task_id}: {task_title}.
      Read `{input.review-notes.path}` and apply fixes to `{{target}}`.
      Write a summary of changes to `{output.fix-summary.path}`.
    visits: {{review_passes}}
    inputs:
      - name: review-notes
        path: runtime/reviews/task-{task_id}-review-{visit_count}.md
    outputs:
      - name: fix-summary
        path: runtime/fixes/task-{task_id}-fix-{visit_count}.md

  completed:
    description: Review and fixes complete.
    final: true

  cancelled:
    description: Review cancelled.
    final: true

transitions:
  - from: review
    to: fix
    description: Review pass done, apply fixes.
  - from: fix
    to: review
    condition: visitCount < visits
    description: Return for another review pass.
  - from: fix
    to: completed
    condition: visitCount >= visits
    description: All passes complete.
  - from: "*"
    to: cancelled
    description: Cancel from any state.

profiles:
  default:
    initial: review
    allowed: [review, fix, completed, cancelled]

node_policy:
  root: default
  default: default
```

**Instantiation**

```bash
rhei instantiate code-review src/auth/ \
  review_passes=3 \
  --output ./reviews/auth-review/

# Or instantiate and run immediately:
rhei instantiate code-review src/auth/ --execute
```

**Resulting Output (`./reviews/auth-review/`)**

```markdown
# index.rhei.md
# Rhei: Code Review — src/auth/

## Overview
Automated 3-pass review of `src/auth/` using claude.
```

```yaml
# states.yaml (instantiation variables resolved; path text preserved as authored input)
name: code-review
states:
  review:
    instructions: |
      Review pass {visit_count} of {visits} for Task {task_id}: {task_title}.
      Focus on `src/auth/`.
    visits: 3
    ...
```

All `{{...}}` are resolved during instantiation. All `{...}` remain for runtime.

## 7. Interaction with Existing Features

| Feature | Interaction |
|---------|-------------|
| **Runtime variables** (`{task_id}`, etc.) | Pass through instantiation untouched. Resolved later by `rhei next`. |
| **State machines** | A template may bundle its own `states.yaml` at the output root. If present, `rhei instantiate`, `rhei validate`, `rhei run`, `rhei next`, and related commands that operate on the instantiated workspace use that sibling/root `states.yaml` by default when `--state-machine` is not supplied; otherwise they fall back to the built-in default. The bundled file is active whatever its `name:`; a rendered plan carrying a `**States:**` line is refused ([§FS-rhei-plan-language.2.2](rhei-plan-language.spec.md#22-the-retired-states-line)). `--state-machine <path>` overrides the auto-discovered file. If a sibling `prompt_templates/` directory exists next to the active `states.yaml`, its direct `.md` files are loaded with that state machine. Templates that rely on non-default state names should therefore bundle `states.yaml`. |
| **Directory workspaces** | Templates can produce directory workspaces. The `tasks/` directory and `index.rhei.md` are resolved like any other template file. |
| **`rhei validate`** | Runs automatically post-instantiation. Template authors can validate their templates with `rhei instantiate --dry-run`. |
| **Program states** | Program states (`program` field) work in templates. Instantiation variables resolve in `program` strings, `program.command` arrays, `program.env` values, and `program.working_directory`. Runtime variables in those fields pass through to `rhei run`. |
| **Bundled shell scripts and workflow fragments** | A script bundled in a template is rendered like any other text file and arrives with its permissions, executable bit included. Shell parameter expansion is not instantiation syntax and passes through verbatim, `${#ARR[@]}` included ([§FS-rhei-templates.5](rhei-templates.spec.md#5-instantiation-template-syntax)). A GitHub Actions `${{ ... }}` *is* a `{{ ... }}` interpolation and is still read as one, so a workflow fragment that must keep its own expressions wraps them in `{% raw %}` ... `{% endraw %}`; where it does not, the failure names the line and the expression rather than the manifest ([§FS-rhei-templates.5.3](rhei-templates.spec.md#53-render-diagnostics)). |
| **Skills** | The `rhei-plan-worker` skill works on instantiated plans identically to hand-authored plans. No skill changes required. |
| **`install-skills`** | Unchanged. Templates are orthogonal to skill installation. |

## 8. Grammar Extension

The `rhei_document` and `workspace_index` productions are unchanged. Templates
are a pre-processing layer that produces valid Rhei documents — the parser never
sees `{{...}}` or `includes:`.

No changes to the Rhei plan grammar are required **by composition**. `--into`
and `includes:` add none: the union ends in the ordinary flat files the parser
already reads ([§FS-rhei-library.1](rhei-library.spec.md#1-composition-by-graph-union)). Which machine a rhei runs under is a
plan-language question and is owned by
[§FS-rhei-plan-language.1.3](rhei-plan-language.spec.md#13-state-machine-resolution), not by this section.

## 9. Manifest Fields

`template.yaml` is a YAML mapping parsed by field name, not by key order. The following schema is normative:

| Field | Type | Required | Notes |
|-------|------|----------|-------|
| `name` | string | Yes | Must match the enclosing template directory name and the identifier rules described above. |
| `version` | YAML scalar | Yes | Informational metadata only in v1. |
| `description` | string | Yes | Must be non-empty after trimming. |
| `inputs` | sequence of mappings | No | Defaults to an empty list when omitted. |
| `includes` | sequence | No | Templates this one is built from, unioned in list order. An entry is a bare template name, or a mapping with `template:` and an optional `under:` naming a template-relative task to place that template's tickets beneath. [§FS-rhei-library.6](rhei-library.spec.md#6-includes-a-template-built-from-templates) |

Each `inputs[]` entry is a YAML mapping with these fields:

| Field | Type | Required | Notes |
|-------|------|----------|-------|
| `name` | string | Yes | Unique within the manifest; referenced as `{{name}}` in instantiation variables. |
| `description` | string | Yes | Must be non-empty after trimming. |
| `type` | `string` \| `number` \| `boolean` \| `path` \| `array` \| `object` | No | Defaults to `string`. |
| `required` | boolean | No | Defaults to `true` unless a `default` is present. |
| `default` | YAML value | No | Must be compatible with `type`; mutually exclusive with `required: true`. |
| `positional` | positive integer | No | Optional 1-based CLI positional input slot. Values must be unique and contiguous starting at `1`. |
| `validate` | string | No | Rust `regex`-crate pattern, matched against the fully rendered value. |
| `format` | `execution-target` | No | Built-in value check applied at instantiation time. |

## 10. File Extension

Template manifest files use the `.yaml` extension. Template plan entry points are exactly `plan.rhei.md` or `index.rhei.md`. In directory-workspace templates, files under `tasks/` may use `.md` consistent with standard Rhei workspaces.

## 11. Related Specifications

- [Plan Language Specification](rhei-plan-language.spec.md) — Grammar and semantics of the output format
- [States Specification](rhei-states.spec.md) — State machine format (bundled in templates)
- [Program States Specification](rhei-programs.spec.md) — Deterministic program execution (program states work in templates)
- [How Rhei Is Used](rhei-usage.spec.md) — Roles and coordination patterns
