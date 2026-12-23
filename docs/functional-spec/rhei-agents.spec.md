# FS-rhei-agents: Rhei Agents Specification

This document specifies how Rhei integrates with coding agents — the CLI tools that execute work on tasks. It covers agent configuration, resolution order, invocation profiles, prompt composition, parallel execution, timeout handling, and log capture.

For the state machine format see [States Specification](rhei-states.spec.md). For transition callbacks see [Transitions Specification](rhei-transitions.spec.md).
For token and cost accounting see [Cost Accounting Specification](rhei-cost-accounting.spec.md).

**Overview**

Rhei can spawn coding agents directly from `rhei run`. Instead of requiring hand-written `workflow.sh` callback scripts, the run command resolves an agent for each task, composes a prompt from the state machine instructions, and spawns the agent as a subprocess. The spawned agent does the work for the current state, writes any required artifacts, and exits. `rhei run` remains the transition authority: after the subprocess exits, the engine evaluates the declared forward transitions and performs the state change itself. Callbacks still fire on transitions — agents and callbacks are complementary.

## 1. Agent Configuration

Rhei settings separate **model identity** from **agent transport** and
**tooling**:

- A **model profile** is the semantic identity used by state machines, callbacks,
  templates, logs, and multi-model execution.
- An **agent profile** is the CLI transport used when `rhei run` spawns an
  autonomous coding agent.
- A model profile names the concrete provider/model pair and may define
  agent-specific launch overrides for autonomous execution.
- An **MCP server profile** describes a Model Context Protocol server the agent
  can connect to for tool access during a state.
- A **skill profile** describes a reusable agent-side prompt/resource bundle
  enabled for a state.

This separation keeps callback-only workflows model-centric while still letting
`rhei run` resolve the exact subprocess invocation, tool surface, and skill
bundle when agent mode is enabled.

### 1.1. Global and Project Settings

Files:

- Global: `~/.config/rhei/settings.json`
- Project: `<plan-root>/.agent-grounds/rhei/settings.json`, and failing that
  `<plan-root>/.agents/rhei/settings.json`, where `<plan-root>` is the
  directory holding a single-file plan, the Directory Workspace itself, or the
  Panta project directory. For any member of a Panta project it is the project
  directory, never the member's own ([§FS-rhei-agents.1.1.8](rhei-agents.spec.md#118-the-settings-root-of-a-project-member))

Both files use the same schema. Project settings compose with global settings by
key rather than replacing the whole file.

The effective agent/model roster and the exact files selected for this merge
are inspectable with `rhei roster`; its output contract is [§FS-rhei-agents.1.1.7](rhei-agents.spec.md#117-inspecting-the-effective-roster).

**The project settings file is resolved by first match, and the two project
paths are never merged.** `.agent-grounds/rhei/settings.json` is read when it
exists; only when it does not is `.agents/rhei/settings.json` read. Merging the
two would invent a fourth precedence tier between global and project that
nothing else in this specification has, and would leave the deprecation with no
end. Whichever file is chosen then composes with global settings exactly as
above.

`.agents/rhei/` is the deprecated home for rhei's project-local material and
reading from it prints a deprecation warning naming both paths; the warning's
contract — stderr, once per distinct path per process, silent when only
`.agent-grounds/rhei/` is present — is [§FS-rhei-templates.1.3](rhei-templates.spec.md#13-the-deprecation-warning), and the reason
the directory moved is [§FS-rhei-templates.1.1](rhei-templates.spec.md#11-rheis-project-local-home-and-its-deprecated-predecessor). Rhei writes only
`.agent-grounds/rhei/settings.json`.

Under `rhei run --strict-inputs` the global file and both project candidates
are sealed inputs — each recorded present or absent — and the run reads them
once, at start ([§FS-rhei-seal.8.3](rhei-seal.spec.md#83-settings-are-read-once)).

**A message that names the project settings file names the one being read.**
Where rhei tells an author to define an agent, a model, or a default in project
settings, the path it prints is the file the merge resolved — the deprecated one
when that is what the project has. Naming the write path there would tell a
project still on the old home to create a file that shadows the one rhei is
reading, and following that advice drops the registry the same error just
listed. A message with no plan root in scope names both paths rather than
choosing one.

```json
{
  "defaults": {
    "model": "impl-fast",
    "agent": null,
    "agent_mode": "yolo",
    "agent_timeout": "30m",
    "program_timeout": "10m",
    "mcp_servers": [],
    "skills": []
  },
  "agents": {
    "claude-code": {
      "command": ["claude"],
      "prompt_flag": "-p",
      "model_flag": "--model",
      "mcp_config_flag": "--mcp-config",
      "skill_flag": "--skill",
      "stdin_prompt": false,
      "modes": {
        "yolo":   ["--permission-mode", "bypassPermissions"],
        "safe":   ["--permission-mode", "default"],
        "review": ["--permission-mode", "plan"]
      }
    },
    "codex": {
      "command": ["codex", "exec"],
      "model_flag": "--model",
      "mcp_flag": "-c",
      "stdin_prompt": true,
      "modes": {
        "yolo": ["--sandbox", "danger-full-access", "--skip-git-repo-check", "-c", "approval_policy=\"never\""],
        "safe": ["--sandbox", "workspace-write"]
      }
    },
    "pi": {
      "command": ["pi"],
      "prompt_flag": "-p",
      "model_flag": "--model",
      "skill_flag": "--skill",
      "stdin_prompt": false
    }
  },
  "models": {
    "impl-fast": {
      "provider": "anthropic",
      "model": "claude-sonnet-4-6",
      "default_agent": "claude-code",
      "agents": {
        "claude-code": {
          "args": ["--permission-mode", "default"],
          "autonomous_args": ["--permission-mode", "bypassPermissions"]
        }
      }
    },
    "review-deep": {
      "provider": "openai",
      "model": "o3",
      "default_agent": "codex",
      "agents": {
        "codex": {
          "args": ["--sandbox", "workspace-write"],
          "autonomous_args": [
            "--sandbox",
            "danger-full-access",
            "--skip-git-repo-check"
          ]
        }
      }
    }
  },
  "mcp_servers": {
    "linear": {
      "command": ["npx", "-y", "@modelcontextprotocol/server-linear"],
      "env": { "LINEAR_WORKSPACE": "${LINEAR_WORKSPACE}" }
    },
    "postgres": {
      "command": ["mcp-postgres", "--readonly"],
      "env": { "DATABASE_URL": "${DATABASE_URL}" }
    },
    "grafana": {
      "url": "https://grafana.internal/mcp",
      "transport": "sse"
    }
  },
  "skills": {
    "security-review": { "path": "~/.claude/skills/security-review" },
    "test-authoring":  { "path": ".rhei/skills/test-authoring" }
  },
  "snapshots": {
    "cache_dir": ".rhei/cache/snapshots",
    "redactor": null
  }
}
```

#### 1.1.1. `defaults`

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `model` | string or null | No | Default model profile id |
| `agent` | string or null | No | Default agent id resolved against the `agents` registry. Inline agent objects are not accepted — define custom agents in `agents.<id>` and reference them here by id. |
| `agent_mode` | string or null | No | Default agent mode (named flag set) applied when a state does not set `agent_mode`. |
| `agent_timeout` | string or null | No | Default autonomous agent timeout |
| `program_timeout` | string or null | No | Default program timeout |
| `attempts` | integer or null | No | Default number of spawns one state visit may have before the run halts. See [Attempt Budget](#323-attempt-budget). |
| `transition_limit` | integer or null | No | Applied transitions one ticket may make over the lifetime of its identity. Built-in `80`. [§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys) |
| `invocations_per_day` | integer or null | No | Neural starts a project may be admitted per UTC day under the window contract. Built-in `200`. [§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys) |
| `invocation_lifetime_max` | integer or null | No | Ceiling on an explicit lifetime invocation allowance; clamps `rhei budget init` and every `adjust`. Built-in `6000`. [§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys) |
| `clamp_projects` | boolean | No | **Machine settings only.** `false` makes a `transition_limit` or `invocations_per_day` the project declares the ceiling in place of the machine's, one key at a time; omission means `true`. Never reaches `spend_per_day` or `invocation_lifetime_max`. [§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from) |
| `prices` | string or null | No | Path to a `rhei.accounting.prices.v1` price book, supplying the default value of `rhei run --prices` and nothing else. It is a path from the moment settings merge and a file only when a run prices, so a path that names nothing still merges and still prints. `null` clears an inherited book. [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection) |
| `mcp_servers` | array | No | Default MCP server entries applied to every agent state. Entries are ids or inline definitions. See [MCP Servers](#114-mcp_servers). |
| `skills` | array | No | Default skill entries applied to every agent state. Entries are ids or inline definitions. See [Skills](#115-skills). |

**Some keys are machine-only.** A key the table marks *machine settings only*
is read from the machine settings document alone, and every other place it
could be written refuses it; `clamp_projects` is the one such key today.

`defaults.clamp_projects` is a boolean permitted only in the machine settings document; omission means `true`, and `false` delegates exactly the two count ceilings where the project declares them. A declaration in project settings, a plan, or a profile is refused regardless of its value, including `true` and `null`; a forbidden declaration must be detected before merging or deserialization can erase it. The error names the key, the offending source file or field, and the machine settings file where it is permitted. Non-boolean values, including `null`, are refused in the legal machine location.

Where the refusal applies and how it reads are in [§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys).

#### 1.1.2. `agents`

`agents` is a registry of agent transport profiles keyed by agent id. States
and defaults reference agents by id — inline agent definitions are not
permitted on a state or on `defaults.agent`. The registry is the only place an
agent's `command`, flags, and modes are declared.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `family` | string | No | The id of a built-in agent (see [Known Agent Profiles](#2-known-agent-profiles)) this profile belongs to. Every field the entry does not write is taken from that built-in, and every behavior Rhei selects per built-in agent is selected for this profile too. Omit to declare a profile that stands on its own. |
| `command` | string array | Yes, unless `family` | Base command and fixed arguments |
| `prompt_flag` | string | No | Flag that carries the prompt (e.g., `--prompt`, `-p`) — or, with `stdin_prompt`, the flag that puts the agent in non-interactive mode, emitted with no value. Omit when the agent needs neither. |
| `model_flag` | string | No | Flag to pass the concrete provider model name. Omit if the agent doesn't support model selection. |
| `stdin_prompt` | boolean | No | When `true`, the prompt is piped to stdin instead of being passed as the `prompt_flag` value, `prompt_flag` is still emitted if present, the command line ends as the resolved family ends it — `--` for most, `-- -` for codex, nothing for pi ([§FS-rhei-agents.2.2.2](rhei-agents.spec.md#222-how-a-stdin-command-line-ends)), and stdin is closed unless `intervene_stdin` is also true. Default: `false`. |
| `intervene_stdin` | boolean | No | When `true`, `rhei run --dashboard` keeps the child stdin pipe open after the initial prompt so live dashboard interventions can be written to it. Use only for agents that start work without waiting for stdin EOF. Default: `false`. |
| `timeout` | string | No | Default timeout for this agent (e.g., `30m`). Overridden by state-level `agent_timeout`. |
| `mcp_flag` | string | No | Flag used to attach one MCP server per occurrence. `rhei run` emits the flag once per resolved server with a launch spec as its value. The Codex native adapter uses configuration overrides instead ([§FS-rhei-agents.1.1.2.1](rhei-agents.spec.md#1121-native-codex-mcp-attachment)). Mutually exclusive with `mcp_config_flag`. |
| `mcp_config_flag` | string | No | Flag used to attach a generated MCP config file. `rhei run` writes the resolved set to a temporary JSON file, in the shape [§FS-rhei-mcp-config-file](rhei-mcp-config-file.spec.md#fs-rhei-mcp-config-file-the-mcp-config-file-an-agent-is-handed) gives, and passes it with this flag once. Mutually exclusive with `mcp_flag`. |
| `skill_flag` | string | No | Flag used to enable one skill per occurrence. `rhei run` emits the flag once per resolved skill id. Omit to declare the agent does not support skills. |
| `deny_read` | object | No | Optional read-denial adapter. In v1 its only field is required `path_flag`: a non-empty string repeated once per resolved excluded absolute path before the profile separator. |
| `writable_roots` | object | No | Optional writable-root adapter. Its only field is required `path_flag`: a non-empty string repeated once per writable root Rhei computes at launch ([Modes](#22-modes)), before the profile separator. An empty `path_flag` is a settings error. Omit when the agent takes no such grant. |
| `modes` | object | No | Named flag sets, keyed by mode name. Values are ordered string arrays appended to the command at spawn time. See [Modes](#22-modes). |
| `effort` | object | No | Native reasoning-effort mapping. Contains `values`, `args`, and optional `conflicts` as defined below. Omission means this profile ignores valid state effort. |
| `session` | object | No | Optional `CustomAgentProfile.session` block describing snapshot resume, fork, interactive continuation, and transcript layout capabilities. The authoritative schema is [Snapshots Specification — CustomAgentProfile.session](rhei-snapshots.spec.md#91-customagentprofilesession). |
| `version_args` | string array or `null` | No | Arguments appended to the profile's whole `command` to ask the agent CLI its version, recorded in the invocation's evidence ([§FS-rhei-evidence.7](rhei-evidence.spec.md#7-the-agent-cli-version)). Every built-in declares `["--version"]`, and a `family` profile inherits it. `null` turns the probe off. |

Strict MCP configuration is a launch behavior of the resolved `claude-code`
family for every agent `rhei run` spawns for a state, with no new profile field:
Rhei emits `--strict-mcp-config` for the shipped built-in, custom
`family: claude-code` wrappers, and wholesale same-id replacements that resolve
to this family. The operator-driven `rhei snapshot continue` builds its own
launch and keeps the client's own MCP configuration
([§FS-rhei-snapshot-operations.1.5](rhei-snapshot-operations.spec.md#15-rhei-snapshot-continue-ref)). Explicit `mcp_flag` or
`mcp_config_flag` overrides, including clearing attachment support, do not
disable it. Wrappers must forward the option. A client rejecting it fails at
startup without retrying additively. Other resolved families retain their
existing behavior ([§FS-rhei-states.7.3](rhei-states.spec.md#73-runtime-semantics)).

An `effort` mapping has this shape:

```json
"effort": {
  "values": { "low": "low", "high": "high" },
  "args": ["--effort", "{value}"],
  "conflicts": [["--effort", "{value}"], ["--effort={value}"]]
}
```

`values` is a non-empty object whose keys are canonical state values and whose
string values are native spellings. `args` is a non-empty token array
containing exactly one `{value}` placeholder. `conflicts`, when present, is an
array of non-empty token patterns, each containing exactly one `{value}`.
`args` is always an implicit conflict pattern, whether or not it is repeated in
`conflicts`. Settings loading rejects unknown canonical keys, empty native
values, malformed placeholders, and malformed conflict patterns.

The built-in registry declares these mappings:

| Agent | Canonical values | Native arguments |
|-------|------------------|------------------|
| `claude-code` | `low`, `medium`, `high`, `xhigh`, `max` | `--effort {value}` |
| `codex` | `minimal`, `low`, `medium`, `high`, `xhigh` | `-c model_reasoning_effort=\"{value}\"` |
| `kilocode` | `minimal`, `low`, `high`, `max` | `--variant {value}` |
| `pi` | `off`, `minimal`, `low`, `medium`, `high`, `xhigh` | `--thinking {value}` |
| `gemini`, `cursor` | none | valid state effort is ignored |

**Read-denial path arguments.** Each `deny_read.path_flag` value is an absolute
path. A recursive directory value ends in `/` on every platform; an exact-file
value has no trailing separator. Preserve this distinction for both logical
and canonical targets, including targets absent at spawn. Wrappers must decode
the trailing `/` before normalizing the path and enforce it for the process
tree: creating a directory later does not turn an exact-file denial into a
recursive denial, and a recursive denial covers descendants created later.
For example, `--deny-read /checkout/private` denies only that exact target;
`--deny-read /checkout/private/` also denies `/checkout/private/child.txt`.
These pairs precede the profile separator, using the existing `path_flag`
schema. A wrapper must not infer recursion from the current filesystem type.

**A prompt flag set alongside `stdin_prompt` is emitted, with no value.** The
two fields answer different questions — which flag makes the agent
non-interactive, and where the prompt text travels — so declaring both is not a
contradiction to be resolved by dropping one. `claude -p` is a boolean
`--print`, and a profile that names it means it. Dropping the flag instead
leaves the agent's mode to whatever else happens to be on the command line: a
setting the author wrote and rhei discarded without a word, which is the same
defect as a separator swallowing a tooling flag. An agent whose prompt flag
requires a value does not set `stdin_prompt`.

Built-in agent ids (see [Known Agent Profiles](#2-known-agent-profiles)) are
preloaded as the default agents registry. A user entry with the same id in
global or project settings replaces the built-in entry wholesale — `command`,
flags, and `modes` are taken from the user entry without field-level merging.

**`family` — the built-in a profile belongs to.** A profile that writes `family`
is the built-in of that name with the entry's own fields laid over it. The value
must be one of the six built-in ids; any other value is a settings error,
reported where an empty `command` and contradictory MCP flags are reported and
naming the ids that are families. Wrapping an agent — for a second account, a
proxy, a `nix run`, a sandbox — is then two lines rather than a restatement of
its transport:

```json
// .agent-grounds/rhei/settings.json — Claude Code under a second account
{
  "agents": {
    "cld": {
      "family": "claude-code",
      "command": ["sh", "-lc", "CLAUDE_CONFIG_DIR=\"$HOME/.claude1\" exec claude \"$@\"", "cld"]
    }
  }
}
```

Inheritance is per field and is decided by **what the entry wrote**, never by
what a field parsed to:

- A field the entry writes wins; a field it omits is the family's. A written
  `"stdin_prompt": false` therefore overrides an inherited `true` rather than
  being indistinguishable from silence.
- `command` is required only when `family` is absent. `{"family": "gemini"}` is
  a complete profile: Gemini under another id.
- `modes`, `effort`, `session`, `deny_read`, and `writable_roots` are replaced
  **whole**, never merged key by key — the same rule a same-id entry already
  follows. A profile writing one mode has exactly that mode, and a written
  `"modes": {}` has none.
- A key that is not a field of the table above is a warning naming the key and
  the known fields, not a refusal: such a key loads today and does nothing, and
  refusing it would reject files that load now.

**A built-in agent is its own family.** Every behavior Rhei selects per built-in
agent is selected on the *resolved family* — the declared `family`, or the
profile's own id when it declares none. That is the usage extractor and the
launch arguments it requires, and whether an invocation record is written at all
([§FS-rhei-cost-accounting.4](rhei-cost-accounting.spec.md#4-extraction-flow),
[§FS-rhei-cost-accounting.3.2](rhei-cost-accounting.spec.md#32-extraction-status)),
the stream-json stdin transport below, which session-report stream a log is
([§FS-rhei-session-reports.6.2](rhei-session-reports.spec.md#62-claude-code-stream)),
and how a stdin command line ends ([§FS-rhei-agents.2.2.2](rhei-agents.spec.md#222-how-a-stdin-command-line-ends)).
A profile that declares no `family` resolves to itself, so every built-in and
every existing custom profile takes the arm it takes today.

**A profile that resolves to no family is told it goes unmeasured.** A user
`agents.<id>` entry that declares no `family` and whose id is not a built-in id
resolves to a family Rhei has no extractor for: none of its invocations writes
a record ([§FS-rhei-cost-accounting.3.2](rhei-cost-accounting.spec.md#32-extraction-status)),
and each settles at the spend reserve as unmeasurable
([§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle)). Every
command that loads settings — `rhei validate`, `rhei roster`, `rhei run` among
them — says so before anything is charged, with one warning per profile on
stderr, so `--json` stdout still parses. It is a warning, not a refusal, for the
reason an unknown key is: the profile loads today, and what it runs, measures
and charges does not change. The warning names the agent, says its invocations
are not measured and are charged the reserve, and names `family` as the fix with
the families that are measured — the same list that selects an extractor
([§FS-rhei-cost-accounting.4](rhei-cost-accounting.spec.md#4-extraction-flow)):

```text
warning: agents.cdx declares no family, and 'cdx' is not a built-in agent, so its invocations are not measured: each is charged the spend reserve as unmeasurable. Declare "family" to measure it; the measured families are claude-code, codex, pi.
```

A profile that declares a family does not warn, even one with no extractor such
as `gemini`: it chose its family. Neither does a built-in id, used bare or
replaced by a same-id entry: it is a family, and what is measured for it is
[§FS-rhei-cost-accounting.3.2](rhei-cost-accounting.spec.md#32-extraction-status)'s to say.

Everything that *names* the agent stays the profile's own id: `RHEI_AGENT`, the
log header's `agent:` line, spawn records ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)), target slugs, the invocation
record's `invocation_id` and `agent`, `rhei cost --by agent`, snapshot lock
selectors, and every diagnostic. A family is what a profile is, not what it is
called. `models.<id>.agents.<agent-id>` bindings are keyed on the profile's own
id and never fall back to the family: two profiles of one family are two
accounts or two wrappers, and a binding is the operator's decision about one of
them.

**The inherited value to look at twice is `session`.** A wrapper usually exists
because the agent's configuration home has moved, and a `session` block names a
transcript store on disk. An inherited block therefore points snapshot resume at
the family's store rather than the wrapper's, so a profile whose command moves
that home restates `session` instead of inheriting it. `claude-code` declares no
`session` block, so a wrapped Claude Code inherits none; `codex` and `pi` do.

**Enabling live intervention.** No built-in agent enables `intervene_stdin`: the
known coding agents read their prompt and then run autonomously without consuming
more stdin, so the Flow composer ([§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization) [§FS-rhei-agents.5](rhei-agents.spec.md#5-rhei-run--agent-mode)) and `rhei intervene` are hidden
for them. To make a live agent messageable, register an agent whose transport
keeps reading stdin after it starts, and set both `stdin_prompt` and
`intervene_stdin`:

```json
// .agent-grounds/rhei/settings.json — an agent reachable for live intervention
{
  "agents": {
    "my-interactive-agent": {
      "command": ["my-agent", "--stream-stdin"],
      "model_flag": "--model",
      "stdin_prompt": true,      // deliver the initial prompt on stdin
      "intervene_stdin": true    // and keep stdin open for follow-up messages
    }
  }
}
```

`stdin_prompt` writes the initial prompt to the child's stdin; `intervene_stdin`
then keeps that pipe open for the process lifetime instead of closing it (the
EOF most headless agents wait on). For plain stdin transports, each delivered
message is written as one newline-terminated line. Set `intervene_stdin`
**only** for an agent that begins work without waiting for stdin EOF and
continues to read stdin afterwards; on an EOF-driven or one-shot agent the pipe
stays open but the agent never reads it, so messages would be silently buffered.
Run with `rhei run <plan> --dashboard --agent my-interactive-agent`; the
composer then appears on that agent's live node, and
`rhei intervene --task <id> -m "…"` reaches the same channel.

Delivering the prompt is the last step of a spawn, so a prompt Rhei cannot hand
over — a stdin write that fails, or a generated file such as `mcp_config_flag`'s
that cannot be written — is a warning naming the task and the path rather than a
failed spawn, and the run continues with the prompt delivered as far as the
transport allowed: the child is already running by then, and an agent handed
nothing does whatever it does with nothing, which is otherwise a silence the run
has no way to account for.

`claude-code` is the built-in exception to the plain-line format. When its
resolved profile has `intervene_stdin: true`, Rhei invokes Claude Code with
`-p --input-format stream-json --output-format stream-json --verbose`, writes
the initial prompt as a stream-json user message on stdin, and writes every
intervention as another stream-json user message on the same held-open pipe. It
must not pass the prompt as the `-p` argument in this mode, because that is a
one-shot invocation that does not consume follow-up stdin.

##### 1.1.2.1. Native Codex MCP attachment

The built-in `codex` profile declares `mcp_flag: "-c"`. For the resolved
`codex` family, this value selects native configuration attachment: each
available MCP server's resolved definition is serialized into Codex
`mcp_servers.<id>` configuration overrides, each passed as a separate `-c`
and `key=value` argument before the stdin `--` separator. Rhei never emits
`--mcp` or a bare server id as a configuration override. The adapter applies
equally to effective entries from states, tasks, and defaults and to profiles
inheriting from `codex`. Explicit attachment overrides retain their existing
meaning; clearing both attachment fields disables support. Standalone custom
profiles keep their existing attachment contract.

For a command server, `command[0]` becomes native `command`, the remaining
elements become `args` (including empty arguments), and `env` becomes the
native environment map after the existing `${VAR}` expansion. A declared
`working_directory` becomes native `cwd`, resolved from the checkout root
when relative. The spawn preflight uses that same directory and expanded
`env.PATH`. Command, arguments, environment keys and values, directory, and
server id must survive native configuration loading without shell evaluation,
splitting, or lost quoting, backslashes, Unicode, or newlines. Values are
serialized as TOML values, not interpolated into shell commands.

Codex supports STDIO and Streamable HTTP MCP connections; the registry's
remote `sse` and `websocket` transports have no equivalent native mapping.
They are unavailable for this adapter even if their host accepts a TCP
connection. Rhei must not silently reinterpret either as Streamable HTTP or
pass an ignored transport key while reporting availability. No registry
transport is added. Other configurations that cannot be represented natively
are likewise unavailable, with the reason named by the existing diagnostics.
Required entries prevent the spawn and follow `mcp_unavailable` or the
required-tooling error; optional entries are dropped with a warning, omitted
from native attachment and `RHEI_MCP_SERVERS`, and report `false` through
`{mcp.<id>.available}` ([§FS-rhei-agents.6.1](rhei-agents.spec.md#61-required-vs-optional-entries)).

`startup_timeout` retains its registry meaning: it bounds URL TCP preflight
and bounds nothing for command servers. It is not mapped to Codex's
`startup_timeout_sec`, which controls native server startup. Rhei checks
attachability and the existing preflight without starting an MCP server or
claiming to have completed its protocol handshake
([§FS-rhei-agents.6.2](rhei-agents.spec.md#62-the-spawn-preflight)). Successfully attached entries
appear in both native configuration and the existing availability metadata.

#### 1.1.3. `models`

`models` is a registry of named model profiles keyed by model id.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `provider` | string | Yes | Provider identifier such as `openai` or `anthropic` |
| `model` | string | Yes | Concrete provider model name such as `o3` or `claude-sonnet-4-6` |
| `default_agent` | string | No | Preferred agent id when `rhei run` needs to spawn this model autonomously |
| `agents` | object | No | Per-agent launch overrides for this model, keyed by agent id |
| `prices` | object or `null` | No | Static accounting rates for this profile, or `null` to clear inherited rates |

When present and non-null, `models.<id>.prices` is one whole rate object:

```json
{
  "currency": "USD",
  "effective_at": "2026-09-18T00:00:00Z",
  "input_total_micro": 4000000,
  "input_cached_read_micro": 400000,
  "input_cache_write_micro": 5000000,
  "output_total_micro": 20000000,
  "note": "priority tier, standard context",
  "service_tier": "priority"
}
```

`currency` and `effective_at` are required non-empty strings. All four rate
fields are required non-negative `u64` integers in micro-units of that currency
per one million tokens; zero is an explicit free rate. Fractions, negative
values, and values greater than `u64::MAX` are invalid. The unit is always
`1m_tokens` and is not authored. Validation diagnostics identify the full
`models.<id>.prices.<field>` path, including for a missing required field.

Other properties are explanatory metadata. Their JSON values are preserved in
the generated price-book entry but do not affect matching or arithmetic. The
generated entry keys `provider`, `model`, `unit`, `source`, and
`model_profiles` are reserved and cannot be used as metadata; a diagnostic
identifies the colliding path. Profile rates are static configuration: selecting
one performs no tariff selection and no network fetch.

Each `models.<id>.agents.<agent-id>` binding has this shape:

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `args` | string array | No | Additional agent arguments for normal/inherited invocation |
| `autonomous_args` | string array | No | Arguments preferred by `rhei run` when launching autonomously |
| `timeout` | string | No | Timeout default specific to this model-agent binding |

#### 1.1.4. `mcp_servers`

`mcp_servers` is a registry of named MCP server profiles keyed by server id.
Entries describe how to launch or connect to a Model Context Protocol server
so it can be attached to an agent subprocess.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `command` | string array | One of `command` / `url` | Command and arguments to launch a local MCP server |
| `url` | string | One of `command` / `url` | URL of a remote MCP server. Requires `transport`. |
| `transport` | string | No | Transport for remote servers. Supported values: `sse`, `websocket`. Ignored for `command`-based servers. |
| `env` | object | No | Environment variables for the server process. Values may reference host environment with `${VAR}` syntax. Only meaningful for `command`-based servers. |
| `working_directory` | string | No | Working directory for the server process. Only meaningful for `command`-based servers. An `mcp_config_flag` file cannot carry it, and the spawn warns instead ([§FS-rhei-mcp-config-file.2](rhei-mcp-config-file.spec.md#2-a-working-directory-the-file-cannot-carry)). |
| `startup_timeout` | string | No | Longest the spawn preflight waits for a `url` server's host to accept a TCP connection ([§FS-rhei-agents.6.2](rhei-agents.spec.md#62-the-spawn-preflight)). Duration format (`30s`, `10s`, …) and greater than zero, on a registry entry or an inline one; anything else is a validation error. Default: `10s`. Rhei never starts a `command` server, so the field bounds nothing for one. |

`command` and `url` are mutually exclusive. An entry must declare exactly one.

#### 1.1.5. `skills`

`skills` is a registry of named skill profiles keyed by skill id. Each entry
identifies an agent-side skill bundle that should be enabled for states that
list it.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `path` | string | Yes | Filesystem path to the skill bundle. Leading `~` expands to the user's home directory. |
| `description` | string | No | Human-readable description of the skill's purpose. |

Skills are agent-specific capabilities. A resolved skill is wired to the agent
only when the resolved agent profile declares a `skill_flag`; otherwise the
skill is skipped with a warning (see [Missing Tooling](#6-missing-tooling)). This
keeps state machines portable across agents that do not implement skills.

#### 1.1.6. `snapshots`

`snapshots` is an optional top-level settings block for session snapshot
storage, redaction, cache TTLs, and experimental adapter gates. This spec only
declares where the block lives in settings; field definitions and defaults are
authoritative in [Snapshot Operations Specification — Configuration](rhei-snapshot-operations.spec.md#4-configuration).

#### 1.1.7. Inspecting the effective roster

`rhei roster [RHEI_PLAN]` is a read-only view of the settings registry that
execution would use for the selected project. It reports the complete effective
`agents` registry, including every mode, the complete effective `models`
registry and its per-agent bindings, and the canonical nested `defaults`. It
does not report deprecated top-level default keys, state or task selectors,
run-time overrides, MCP/skill/snapshot registries, template source settings, or
settings copied into rendered plans.

The optional target uses the shared explicit and omitted target discovery in
[Panta project scope](rhei-panta.spec.md#6-project-scope-and-command-behavior).
A member rhei widens to its project root before settings are selected, including
a member of a Panta project. With no target, discovery must find an enclosing
project or workspace, or the lone rhei in the invocation directory; the current
directory alone is not treated as a project. Failure uses the ordinary
actionable plan/project discovery diagnostic. The command has no `--rhei`
narrowing because all members of a project use the same merged settings.
Finding the settings root does not parse or validate task bodies, so malformed
task Markdown does not prevent registry inspection.

`--json` writes one pretty-printed JSON object to stdout. Schema version 1 has
exactly these stable top-level fields:

| Field | Value |
|-------|-------|
| `schema_version` | Integer `1` |
| `project_root` | Resolved path of the root whose settings were merged |
| `sources` | The built-in, global, and project source metadata below |
| `agents` | Effective agent profiles keyed by agent id, using the fields in [§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents) |
| `models` | Effective model profiles and bindings keyed by id, using the fields in [§FS-rhei-agents.1.1.3](rhei-agents.spec.md#113-models) |
| `defaults` | Effective canonical nested defaults, using the fields in [§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults); budget bounds per [§FS-rhei-budgets.9.1](rhei-budgets.spec.md#91-in-the-roster) |
| `provenance` | Origins for the independently merged values below |

`sources` always contains all three keys. `sources.built_in` is an object with
the running Rhei `version`. `sources.global` is `null` when no global settings
file was read, otherwise an object containing its resolved `path`.
`sources.project` is `null` when no project settings file was read, otherwise
an object containing its resolved `path` and `home`, whose value is `current`
for `.agent-grounds/rhei/settings.json` or `deprecated` for the fallback
`.agents/rhei/settings.json`. The current home wins when both exist; the two
files are never merged. Reading the deprecated home retains its existing
stderr warning.

Every provenance leaf is one of the source keys `built_in`, `global`, or
`project`:

- `provenance.agents.<id>` is one origin for the whole agent profile: the
  source that declared the entry. A profile that declares `family` ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)) is
  reported **resolved** — its written and its inherited fields together, with
  `family` among them — under that same single origin, because the entry is
  still what a layer replaced. Family inheritance adds no provenance leaf, so
  the `schema_version` field list above does not move, and `rhei roster` is
  where an operator reads what a family supplied.
- `provenance.models.<id>.<field>` records the origin of each supplied
  `provider`, `model`, and `default_agent` field.
- `provenance.models.<id>.agents.<agent-id>.<field>` records the origin of each
  supplied `args`, `autonomous_args`, and `timeout` binding field.
- `provenance.defaults.<field>` records the origin of each supplied canonical
  default.

The settings loader records these origins in the same decisions that perform
the merge in [§FS-rhei-agents.1.3](rhei-agents.spec.md#13-merge-semantics). The roster renderer consumes that merged result and must not
re-read settings documents or perform a second merge. Existing execution
callers receive unchanged effective settings. A mixed model or binding reports
the origin of each inherited and overriding field rather than assigning one
origin to the containing object.

An optional field never supplied by any layer is absent from both its value
object and provenance object. An explicit clear remains present: `null` for an
optional scalar, and `[]` for list-valued defaults or binding arguments, with
the clearing layer as its provenance. Empty registry maps remain objects. This
distinguishes omission, inheritance, and clearing without changing the field
names used in settings.

Without `--json`, output is a compact human summary in this order: the selected
sources and canonical defaults; agents, each with its source and mode names;
then models and bindings, with a compact source annotation for every displayed
field. The text view need not repeat full transport commands or binding values;
the JSON view is the complete machine-readable contract.

Selected settings are read and validated before either renderer writes a
payload. An unreadable, malformed, undecodable, or intrinsically invalid
selected file therefore emits no partial stdout. Under `--json`, failure keeps
the single JSON error-with-help object on stderr; text failures and all warnings
also stay on stderr. Both successful renderings treat an early stdout closure
as normal pipeline termination under [§FS-rhei-usage.2.2](rhei-usage.spec.md#22-command-surface).

Inspection has no execution side effects: it writes no file, creates no
runtime tree, performs no transition or migration, and spawns no subprocess.

#### 1.1.8. The settings root of a project member

**A member of a Panta project reads its project's settings, never its own.**
Settings are project-wide ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)). A member is a rhei the project
discovers: a single-file plan beside `index.panta.md`, a Directory Workspace
directly under it, or its `basin/`. For any member, the `<plan-root>` of
[§FS-rhei-agents.1.1](rhei-agents.spec.md#11-global-and-project-settings) is the project directory. Its project settings file is
`<project>/.agent-grounds/rhei/settings.json`, or, failing that, the deprecated
fallback, chosen by first match as above.

This holds for every read, not only the one a run makes when it starts:

- a transition applied to a member's ticket, whether by `rhei transition`
  (with or without `--force`) or by a run moving the ticket on after one of its
  agents or programs exits, including the terminal edge that folds a fan-out's
  result fragments;
- a command pointed at the member's own path rather than at the project, such
  as `rhei snapshot … --plan <project>/<member>`;
- shell completion for a command line that names the member's path.

A member's ticket is therefore governed by the same settings files at every
step as the run that spawned it: no step reads a project settings file other
than the one the run read when it started. Under `rhei run --strict-inputs` the project candidates sealed and read
once ([§FS-rhei-seal.8.3](rhei-seal.spec.md#83-settings-are-read-once)) are these same project-directory files.

A settings file inside a member, `<member>/.agent-grounds/rhei/settings.json`
or `<member>/.agents/rhei/settings.json`, is read by nothing. It is not merged.
It is not a fallback when the project has no settings file. A malformed one
cannot fail a command. `rhei validate` warns that it is ignored and names the
project file its contents belong in.

Only the settings root widens. A member keeps its own execution root, so its
results, runtime tree, accounting, and snapshot cache stay under the member
([§FS-rhei-panta.6.3](rhei-panta.spec.md#63-completion-and-rollup), [§FS-rhei-panta.6.5](rhei-panta.spec.md#65-cost-and-summary)). A plan merely nested inside a project
directory is not a member if the project does not discover it, for example a
plan in a grouping folder, under `runtime/`, or in a scratch directory. Such a
plan is a bare rhei, the single rhei of its own implicit project, and it reads
the settings at its own `<plan-root>`.

#### 1.1.9. `evidence`

`evidence` is an optional top-level settings block for per-invocation evidence
([§FS-rhei-evidence](rhei-evidence.spec.md#fs-rhei-evidence-per-invocation-evidence)). Its one field, `retention`, is `retain` (the default) or
`hash-only`, and it governs every retained value together — the prompt,
intervention messages and the configuration object ([§FS-rhei-evidence.5.2](rhei-evidence.spec.md#52-retention)). It
composes by key like every other block. An unknown value is a settings error.

```json
{ "evidence": { "retention": "hash-only" } }
```

### 1.2. Per-State Settings

The `target` / `all_targets` fields are the preferred execution selectors on
state definitions in `states.yaml`. The legacy `model` / `all_models`,
optional `agent`, `mcp_servers`, and `skills` fields remain supported for
compatibility. See
[States Specification — Agent Field](rhei-states.spec.md#5-agent-field) and
[States Specification — MCP Servers and Skills](rhei-states.spec.md#7-mcp-servers-and-skills).
State `effort` is also a per-state execution setting, but it is resolved after
the effective agent and never participates in target or mode selection.

### 1.3. Merge Semantics

Built-in agents load first, global settings compose over them, then project
settings compose over the result:

- `defaults` shallow-override by field.
- `agents` merge by agent id. A user entry with the same id as a built-in or a
  global entry **replaces that entry wholesale** — there is no field-level
  merge within a single agent entry. To tweak just one mode of a built-in
  agent, redeclare the whole entry, or declare `family` ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)) and write only
  the fields that differ. Family inheritance is one fallback applied once after
  this merge has produced the effective registry, over the set of keys each
  entry actually wrote, so everything downstream — execution, `rhei roster`,
  validation, the dry run — receives a profile that is already complete.
- `models` merge by model id.
- `models.<id>.agents` merge by agent id.
- `models.<id>.prices` is one optional object: absence inherits it, an authored
  object replaces it wholesale, and explicit `null` clears it. Its individual
  rate and metadata fields never merge.
- `defaults.prices` is one optional path: absence inherits it, an authored path
  replaces it, and explicit `null` clears it. It is an ordinary `defaults`
  value a project file may replace or clear, **not** a ceiling the machine tier
  holds the way `defaults.spend_per_day` is ([§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys)) — a price book
  bounds nothing. The merge is also where the string becomes a path: a leading
  `~` expands, an absolute path is used as written, and a relative path
  resolves against the directory of the settings file that **declared** it,
  never against the working directory the command ran in. Resolving it reads no
  filesystem entry, so settings whose book is missing or misspelled still merge
  and the authored string is still what inspection prints
  ([§FS-rhei-agents.1.1.7](rhei-agents.spec.md#117-inspecting-the-effective-roster)). What the book
  at that path does is owned by [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection).
- `mcp_servers` merge by server id.
- `skills` merge by skill id.
- `null` explicitly clears an inherited optional field.

`defaults.mcp_servers` and `defaults.skills` are replaced wholesale by the
project list when the project defines them, not concatenated. Use an empty
array (`"mcp_servers": []`) to clear inherited defaults, or repeat entries
explicitly to extend them. This keeps the precedence predictable — every
level's effective tooling default is the one written there.

This lets a project override only a model's concrete provider/model pair or
only a model-agent binding's autonomous arguments without redefining unrelated
global entries. In particular, overriding `provider` or `model` without a
`prices` key retains inherited rates; an author changing identity without
retaining those rates writes `"prices": null`.

### 1.4. Resolution Order

When `rhei run` or a callback needs model context for a task in a given state,
it resolves the model id in this order:

1. **CLI override** — `--model <MODEL>`
2. **State-level** — `model` on the state definition in `states.yaml`
3. **Project defaults** — `.agent-grounds/rhei/settings.json` `defaults.model`
4. **Global defaults** — `~/.config/rhei/settings.json` `defaults.model`

The resolved model id must exist in the merged `models` registry. If no model
is configured at any level, model-specific callback and template fields are
omitted.

The selected model id is retained as the invocation's profile identity through
CLI, state, project/global default, legacy `all_models`, and task `**Model:**`
precedence. An inline `target`, `all_targets`, or task `**Target:**` remains a
literal execution identity and does not implicitly select a profile merely
because its provider/model pair matches one. When a named profile with prices
overrides a literal target's model while retaining the target's provider, the
final provider/model pair must exactly equal the profile's declared pair or the
run is refused before any agent starts.

When `rhei run` is launching an autonomous agent, it resolves the agent id in
this order:

1. **CLI override** — `--agent <AGENT>`
2. **State-level** — `agent` on the state definition in `states.yaml`
3. **Project defaults** — `.agent-grounds/rhei/settings.json` `defaults.agent`
4. **Global defaults** — `~/.config/rhei/settings.json` `defaults.agent`
5. **Model default** — `models.<id>.default_agent`

The resolved id must match an entry in the merged `agents` registry
(built-ins → global → project). An id with no matching entry is a
configuration error:

```
error: agent 'my-agent' is not defined. Add an entry to agents.<id> in
.agent-grounds/rhei/settings.json or ~/.config/rhei/settings.json, or reference one of the
built-in ids (claude-code, codex, cursor, gemini, kilocode).
```

If no agent is configured at any level and the resolved model does not declare
a `default_agent`, `rhei run` fails:

```
error: no agent configured for model 'impl-fast'.
Set defaults.agent, the state's agent, models.impl-fast.default_agent, or pass --agent <AGENT> to rhei run.
```

For an ordinary single target, Rhei first selects the lower-precedence
identity from task `**Target:**` or `**Model:**`, state `target`, or the legacy
state and settings fields. It then overlays a supplied `--agent` on only the
agent segment and a supplied `--model` on only the model segment. The target's
provider and optional mode remain unchanged, including when the mode is
omitted. The effective agent supplies effort mapping and other agent-profile
behavior.

The composed selector goes through the same registry, mode, binding, timeout,
and effort checks as an authored selector. An unknown run-level agent or model,
or a preserved mode unsupported by the effective agent, is a run error that
names the incompatible value before any invocation is scheduled or spawned.

For a state that declares `all_targets`, this resolution is bypassed for the
fields encoded directly in each selector: the agent id, optional mode, optional
provider, and model name come from the selector itself, even when `--agent` or
`--model` is present. Validation must still
verify that the referenced agent exists and that any referenced mode exists on
that agent. For the legacy `all_models` form, agent resolution still runs
independently for each model-specific execution of the state through the normal
order above. When snapshots are enabled, each legacy `model` or `all_models`
execution must resolve an effective target tuple `(agent, mode?, provider,
model)` before snapshot emit or inherit can run; otherwise explicit snapshot
fields are rejected and auto-emit is skipped.

For the resolved `claude-code` family, the resolved MCP selection is exclusive:
native user/project/plugin registrations and connectors add nothing. The
defaults ∪ state ∪ task union below determines this selection, with its same-id
precedence, a state's `[]` clearing only the defaults, and a state's
`withhold_task_tooling` dropping the task's entries
([§FS-rhei-task-tooling.3](rhei-task-tooling.spec.md#3-the-effective-set), [§FS-rhei-task-tooling.4](rhei-task-tooling.spec.md#4-a-state-that-withholds)). Required unavailability still blocks spawn; optional
drops and attachment/config-write warnings do not allow native servers to
substitute for unattached entries. Empty selections attach no config file and
admit no native servers ([§FS-rhei-states.7.2](rhei-states.spec.md#72-effective-set), [§FS-rhei-states.7.3](rhei-states.spec.md#73-runtime-semantics)).

#### 1.4.1. Mode Resolution Order

When the resolved agent declares `modes`, Rhei selects one in this order:

1. **CLI override** — `--agent-mode <MODE>`
2. **State-level** — `agent_mode` on the state definition in `states.yaml`
3. **Merged nested default** — `defaults.agent_mode`, with the project setting
   overriding the global setting
4. **Merged legacy default** — the backward-compatible top-level
   `agent_mode`, with the project setting overriding the global setting; used
   only when the nested default is absent
5. **Registry default** — the first declared mode in the agent entry's
   `modes` map
6. **None** — if the agent entry has no `modes`, no mode flags are appended

An explicit state `target` or `all_targets` selector, or a task
`**Target:**`, carries its own optional mode and bypasses this legacy
resolution order. A state-level mode shadows both settings defaults. Selection
of the effective agent still follows [§FS-rhei-agents.1.4](rhei-agents.spec.md#14-resolution-order), including state, merged settings,
and model-default agents.

State effort follows that effective selection without modifying it. A task
`**Model:**` keeps the effort on the existing profile; a task `**Target:**`
uses the replacement profile's mapping. Same-id registry overrides remain
wholesale, so replacing a built-in profile without redeclaring `effort` makes
that effective profile unsupported and the authored value is ignored.

Before execution, validation applies this order without the run-only CLI
override to every applicable static selection. If both an agent and a mode are
effective and the agent's `modes` map is non-empty, the mode must be a key in
that map; otherwise validation refuses the plan and identifies the mode, the
agent, `agents.<id>.modes`, and the effective project and global settings
locations ([§FS-rhei-errors.1.4](rhei-errors.spec.md#14-where-the-refused-name-is-declared)). An explicit selector remains subject to its
own selector validation and does not also validate a shadowed legacy fallback.
No mode is rejected when no agent is effective or when the effective agent
declares no modes.

`--agent-mode` remains a `rhei run` option and is not accepted by
`rhei validate`; run checks that dynamic selection at runtime. `rhei run` also
performs the static validation pass first, so an invalid static selection is
refused before scheduling or spawn.

When `rhei run` composes the tool surface for a task in a state, it resolves
the effective MCP server and skill sets:

1. Start from `defaults.mcp_servers` (and `defaults.skills`) as resolved by the
   merged settings.
2. Union with the state's `mcp_servers` (and `skills`) list, if any. An empty
   list on the state clears the defaults for that state.
3. Deduplicate by id; a state-level entry wins over a defaults entry. Then add
   the task's `**MCP servers:**` / `**Skills:**` entries unless the state
   withholds them; an id already in the set keeps its definition
   ([§FS-rhei-task-tooling.3](rhei-task-tooling.spec.md#3-the-effective-set), [§FS-rhei-task-tooling.4](rhei-task-tooling.spec.md#4-a-state-that-withholds)).
4. Resolve each id against the merged `mcp_servers` / `skills` registry. An
   inline entry on the state (or in `defaults`) needs none and is used as-is.
5. An id with no registry match and no inline definition is a validation
   error.

The resolved sets are distinct per task, state and invocation. Changing the
current state or restarting `rhei run` recomputes them.

### 1.5. Partial Overrides

Each level can override model and agent independently:

```yaml
# states.yaml — state overrides only the model profile
states:
  agent-review:
    model: review-deep
```

```json
// .agent-grounds/rhei/settings.json — project sets the default agent transport
{
  "defaults": {
    "agent": "codex"
  }
}
```

Result for `agent-review`: model=`review-deep` (from state), agent=`codex`
(from project defaults unless `review-deep.default_agent` or a CLI override
supersedes it).

An explicit single target composes the two CLI dimensions independently:

| Run flags | Effective target for `state-agent[yolo]:state-provider:state-model` |
|-----------|------------------------------------------------------------------------|
| neither | `state-agent[yolo]:state-provider:state-model` |
| `--agent override-agent` | `override-agent[yolo]:state-provider:state-model` |
| `--model override-model` | `state-agent[yolo]:state-provider:override-model` |
| both | `override-agent[yolo]:state-provider:override-model` |

The same composition applies after selecting a task `**Target:**` or
`**Model:**`. A selector without `[mode]` remains without a mode; substituting
an agent does not select that agent's default mode. Provider and mode are never
inferred from the run-level agent or model profile.

## 2. Known Agent Profiles

Rhei ships with built-in invocation profiles for known coding agents. Each
profile defines how to spawn the agent, deliver the prompt, pass the concrete
provider model name, and set transport-level defaults. Each built-in also
declares a `yolo` mode carrying the autonomous/dangerous flag set that was
historically the agent's default.

| Agent ID | Binary | Prompt Delivery | Model Flag | MCP Wiring | Skill Wiring | `yolo` Mode Flags |
|----------|--------|-----------------|------------|------------|--------------|-------------------|
| `claude-code` | `claude` | stdin, under a bare `-p`, with `--output-format stream-json --verbose`; with `intervene_stdin`, stream-json stdin as well | `--model <m>` | Always `--strict-mcp-config`; `--mcp-config <path>`, a file shaped as [§FS-rhei-mcp-config-file](rhei-mcp-config-file.spec.md#fs-rhei-mcp-config-file-the-mcp-config-file-an-agent-is-handed) gives, only for a nonempty available selection | `--skill <id>` | `--permission-mode bypassPermissions` |
| `codex` | `codex exec` | stdin, closed with `-- -` ([§FS-rhei-agents.2.2.2](rhei-agents.spec.md#222-how-a-stdin-command-line-ends)) | `--model <m>` | Native `-c key=value` overrides from resolved definitions ([§FS-rhei-agents.1.1.2.1](rhei-agents.spec.md#1121-native-codex-mcp-attachment)) | unsupported | `--sandbox danger-full-access --skip-git-repo-check -c approval_policy="never"` |
| `gemini` | `gemini` | `--prompt <prompt>` | `--model <m>` | unsupported | unsupported | `--approval-mode yolo` |
| `cursor` | `cursor-agent` | `--print <prompt>` | `--model <m>` | unsupported | unsupported | `--force` |
| `kilocode` | `kilo` | positional via `--auto <prompt>` | `--model <m>` | unsupported | unsupported | `--yolo` |
| `pi` | `pi` | stdin, under a bare `-p`; no separator ([§FS-rhei-agents.2.2.2](rhei-agents.spec.md#222-how-a-stdin-command-line-ends)) | `--model <m>` | unsupported | `--skill <path>` | (no modes — pi has no permission layer; isolate at the sandbox/container level) |

**The built-in `codex` profile declares a second mode, `workspace`,** after
`yolo`: `--sandbox workspace-write --skip-git-repo-check -c
approval_policy="never" -c sandbox_workspace_write.network_access=true`. It runs
unattended with network on and writes only under the roots Rhei grants it at
launch ([§FS-rhei-agents.2.2](rhei-agents.spec.md#22-modes)), which a managed workspace that refuses `danger-full-access`
still allows. `yolo` is unchanged and stays first, so `codex` with no mode still
resolves to `yolo` ([§FS-rhei-agents.1.4.1](rhei-agents.spec.md#141-mode-resolution-order)); `codex[yolo]` remains the choice for an
account without managed requirements.

**Prompt delivery is a property of the transport, not of the prompt.** A profile
either passes the prompt as one command-line argument or writes it to the
agent's stdin, and it does the same for a one-line prompt and for a supervisor
brief of two hundred kilobytes. Every supported platform caps what a command
line may carry — Linux at 131072 bytes for any single argument, Windows at 32767
characters for the whole line, macOS at roughly a megabyte in total — so an
agent known to read its prompt from stdin is declared that way rather than left
to fail at spawn once a plan has run long enough to compose a large brief.
`claude-code`, `codex` and `pi` are the built-ins that read stdin. The rest
carry the prompt in `argv`, are bounded by the platform's cap, and say so when
they reach it ([§FS-rhei-errors.7](rhei-errors.spec.md#7-a-spawn-failure-the-command-lines-size-explains)). pi needs 0.65.1 or later, the first
release that keeps its `--mode json` events when the prompt arrives on stdin;
an older pi still receives the prompt, but its runs go unmeasured. Rhei does not
check the version.

The agent IDs match those used by `rhei install-skills --agent`.

Snapshot session support is tracked separately from prompt/model invocation.
In v1, built-in `cursor` and `kilocode` profiles do not expose a supported
`CustomAgentProfile.session`; auto-emit is skipped and explicit snapshot
operations fail with `unsupported-snapshot-session`. Gemini snapshot support is
provisional and remains unsupported until the snapshot adapter spike resolves
its resume and path layout.

Agents marked `unsupported` for MCP or skills receive a warning at spawn time
when the resolved state's effective set includes entries they cannot consume.
Required MCP entries (see [Missing Tooling](#6-missing-tooling)) escalate the
warning to an error.

A user-written entry for one of these ids in `settings.json` replaces the
built-in entry wholesale (see [Merge Semantics](#13-merge-semantics)).
`family` ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)) is the partial counterpart to that rule and the two are read
together: an entry that reuses a built-in id and writes no `family` still
replaces it wholesale, while an entry that writes `family` replaces only the
fields it writes. That includes an entry whose id is the same built-in it names
as its family — `"claude-code": {"family": "claude-code", …}` means "inherit
from the built-in I am replacing", and `family` wins because the operator wrote
it. A family whose built-in has no usage extractor — `gemini`, `cursor`,
`kilocode` — is a legal family: such a profile inherits transport and modes,
inherits no extractor, and stays unmeasured exactly as that built-in's own runs
are.
None of the six built-in profiles declares `deny_read`; each therefore provides
composition-only exclusion. A mode name, model, permission flag, or writable
root never implies read denial.
`codex` is the only built-in profile that declares `writable_roots`, with
`path_flag: --add-dir`. A `family: codex` profile inherits it, and the
`workspace` mode, unless it writes `writable_roots` or `modes` itself; a same-id
`codex` entry without `family` replaces the built-in wholesale and gets neither.

### 2.1. Custom Agents

When the built-in profiles don't fit, declare a new agent in the `agents`
registry — **never inline** on a state or on `defaults.agent`:

```json
{
  "agents": {
    "my-agent": {
      "command": ["my-agent", "--autonomous"],
      "prompt_flag": "--prompt",
      "model_flag": "--model",
      "stdin_prompt": false,
      "modes": {
        "yolo": ["--permissions", "full"],
        "safe": ["--permissions", "read-only"]
      }
    }
  }
}
```

States and defaults then reference the agent by id:

```yaml
states:
  pending:
    agent: my-agent
    agent_mode: yolo
```

```json
{
  "defaults": {
    "agent": "my-agent",
    "agent_mode": "safe"
  }
}
```

When the agent is one of the built-ins behind a wrapper rather than a new
agent, declare the family instead of restating the transport, and write only
what the wrapper changes ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)):

```json
{
  "agents": {
    "cld": {
      "family": "claude-code",
      "command": ["sh", "-lc", "CLAUDE_CONFIG_DIR=\"$HOME/.claude1\" exec claude \"$@\"", "cld"]
    }
  }
}
```

Inline agent objects are rejected by the validator. This keeps state
machines portable — the transport surface lives in `settings.json` where a
project or a user can replace it without touching `states.yaml`.

### 2.2. Modes

A mode is a named ordered list of extra CLI flags. When `rhei run` spawns the
agent, the resolved mode's flags are appended right after the base
`command`, before the prompt and model flags. The full flag order is:

```
<command...> <mode flags...> <autonomous_args...> <effort args...>
  <accounting flags...>
  <prompt_flag> <prompt>?
  <model_flag> <model>?
  <snapshot strategy flags...>
  <strict MCP option?> <mcp flags...> <skill flags...>
  <the family's stdin ending?>
```

The prompt value is present only when `stdin_prompt` is `false`; the flag itself
is emitted either way. The stdin ending is emitted only when `stdin_prompt` is
`true`, and it is the one the resolved family takes ([§FS-rhei-agents.2.2.2](rhei-agents.spec.md#222-how-a-stdin-command-line-ends)):
`--` for most families, `-- -` for codex, nothing for pi. The `--` is then the
**last** *option* rhei composes. Only codex's `-` follows it, and that `-` is the
prompt's own positional — codex's stdin marker — not an option. Past a separator an argument is
positional text rather than a flag, so everything rhei has to say to the agent —
the snapshot strategy flags
([§FS-rhei-snapshots.10.1](rhei-snapshots.spec.md#101-spawn-time-preload)), the
MCP flags, the skill flags — arrives before it. A flag emitted after the
separator is not an error the agent reports: it is read as prompt text and
ignored, so a state that declared an MCP server would run without it and nothing
would say so. The stdin pipe is then closed to provide EOF for non-interactive
agents unless `intervene_stdin` is set for a genuinely streaming stdin transport.

For every resolved `claude-code` family spawn, `--strict-mcp-config` occupies
the tooling slot after snapshot flags and before MCP attachment and skill flags,
and before the final separator. It is independent of the selected mode and of
whether any MCP servers can be attached ([§FS-rhei-states.7.3](rhei-states.spec.md#73-runtime-semantics)).

When state effort is explicit, Rhei first removes every complete argument span
matching the profile's declared effort conflicts from the base command
arguments, selected mode flags, and model-binding `autonomous_args`. Literal
tokens and the placeholder position must match; partial spans do not. It then
emits exactly one translated span after mode and model-binding arguments and
before accounting, prompt, model, snapshot, tooling, and the final separator.
Unrelated arguments retain their order. When effort is omitted, Rhei performs
no filtering or insertion, preserving the existing argv byte for byte.

**Writable roots.** When the resolved profile declares `writable_roots`, Rhei
computes the roots afresh at every launch, sequential or parallel, and appends
one `<path_flag> <root>` pair per root to the base command arguments after any
`deny_read` pairs. Every pair is therefore part of `<command...>` above: before
the mode flags, and before the final separator. The roots are, in this order:

1. the plan's rhei root, then the Panta project directory around it when the
   rhei is a member of one;
2. the checkout root the agent runs in, as [§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables) resolves it —
   the task's worktree ref, then the enclosing git top level, then the working
   directory;
3. that checkout's git directory and git common directory, as `git rev-parse
   --path-format=absolute --git-dir --git-common-dir` reports them, so that a
   commit in a linked worktree can write its metadata; neither is added when the
   checkout is not a git repository;
4. the `rhei/` directory under each state base Rhei's root-guard and
   budget-authority resolvers use for the run — normally one,
   `$XDG_STATE_HOME/rhei`.

Each root is one absolute path in its own argument: no shell, no TOML, no `~`
or `$HOME` expansion, and its spelling is kept as resolved, spaces, quotes,
non-ASCII characters and platform separators included. A root with no Unicode
spelling, such as a Unix directory name that is not valid UTF-8, is not passed,
because any spelling the profile's arguments can carry would name another
directory; Rhei warns on the console at that launch, naming it. A root that
resolves to the same directory as an earlier one is dropped and the earlier
spelling kept.
Mode tokens are never rewritten, so a grant a user writes into a mode, such as
`"--add-dir", "/home/me/.cargo"`, passes through literally and must be absolute.
A profile without `writable_roots` gets no root arguments. The roots grant
nothing a mode does not already allow, so under `danger-full-access` they are
inert. They are computed at launch rather than when a plan is laid, because
settings may be hoisted to the Panta project and the checkout may change between
states.

Mode names are free-form. `yolo` is a widely-used convention for
"autonomous, dangerous posture"; `safe`, `review`, `plan`, and `audit` are
other common choices. Rhei does not interpret mode names — it only injects
the named flag list.

An agent entry may declare zero, one, or many modes. When no modes are
declared, no mode flags are appended and `agent_mode` must not be set for
states that use this agent. See
[Mode Resolution Order](#141-mode-resolution-order) for how a mode is selected.

#### 2.2.1. Writable-root fixture proof

The writable-root end-to-end scenarios prove these grants using repositories
they own, including the repository enclosing the plan. Ordinary launches,
Panta members, wrappers with their own modes, and composed profiles must
succeed when `TMPDIR` lies inside another disposable repository, and leave
that enclosing repository's HEAD unchanged. The scenarios retain their checks
for distinct plan and checkout directories, path spelling, project and state
roots, and commits through Git metadata grants, including a linked worktree's
separate Git and common directories. This is the fixture-isolation contract
of [§REQ-test-isolation.4](../requirements/test-isolation.spec.md#4-what-a-test-resolves-is-what-its-fixture-names-never-what-lies-above-it), not a change to checkout precedence in
[§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables).

The fake Codex independently confines its commits to its fixture's canonical
ownership boundary: the resolved checkout, Git directory and Git common
directory must all belong to that boundary before it mutates Git. Writable
grants alone do not establish fixture ownership. A deliberately misdirected
launch with sufficient grants must record a refusal, make no commit, and leave
the outside repository's HEAD unchanged. Tests of that refusal own the outside
repository too, so a failing guard cannot write into a developer's repository.

#### 2.2.2. How a stdin command line ends

A profile that sets `stdin_prompt` ends its command line, after its last tooling
flag, the way its resolved family ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)) ends one:

| Resolved family | Ending |
|-----------------|--------|
| `codex` | `--`, then `-` |
| `pi` | nothing |
| every other family | `--` |

This is the one place the rule is stated; the `codex` and `pi` rows of [§FS-rhei-agents.2](rhei-agents.spec.md#2-known-agent-profiles),
the flag order of [§FS-rhei-agents.2.2](rhei-agents.spec.md#22-modes), and the `stdin_prompt` field of [§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents) cite it. The
family decides, as it does for `--strict-mcp-config`, so a built-in, a `family:`
wrapper of it, and a same-id entry that replaces it all end alike. A custom entry
that runs the same binary but declares no `family` stands on its own and ends at
`--`. A profile that writes `"stdin_prompt": false` carries its prompt on the
line and gets no ending at all.

**The `codex` family ends `-- -`, because codex reads a piped prompt only when
its PROMPT is `-`.** `codex exec`, `codex exec resume <SESSION_ID>` and
`codex exec fork <SESSION_ID>` each take an optional positional PROMPT, and each
documents `-` as "read the prompt from stdin". With no PROMPT, `exec` and
`resume` read piped stdin anyway, but `fork` does not: it forks the session,
starts no turn, sends no request, and exits 0 (codex-cli 0.159.3, 0.163.0 and
0.167.1). A state that inherited a session through that fork would start with
the right history and no instructions, and then be judged on outputs it was never asked
to write ([§FS-rhei-snapshots.9.3.4](rhei-snapshots.spec.md#934-codex)). The `--` still closes everything rhei says to codex: the mode
and model flags, the snapshot strategy's `resume <id>` or `fork <id>`, the
native MCP overrides ([§FS-rhei-agents.1.1.2.1](rhei-agents.spec.md#1121-native-codex-mcp-attachment)) and the writable-root `--add-dir` pairs all
precede it. The `-` is the only argument after it, and nothing follows the `-`.

Every codex-family stdin spawn ends this way, a fresh `exec` as much as one that
inherits a session. One family has one ending in argv and in evidence records,
whether or not the state inherits, and a `fork` or `resume` a profile writes
into its own `command` or a mode reads its prompt too. A wrapper that appends a
positional of its own after rhei's `--` hands codex two prompts, which codex
refuses with a usage error and exit 2 rather than running unasked.

**The `pi` family gets no `--`, because pi has none.** pi reads `--` as an
option it does not know, reports `Unknown option: --`, and exits 1 before it
starts a session. So a pi-family profile that sets `stdin_prompt` ends at its
last tooling flag: the prompt is piped to stdin under a bare `-p`, and nothing
follows.

Without a separator nothing rhei composes for pi is misread. Every flag the
profile emits — `--mode`, `--thinking`, `--model`, `--session-dir`, `--fork`,
`--skill` — takes at most one value; pi reads the argument after `-p` as a
prompt only when it starts with neither `-` nor `@`, and after a bare `-p` rhei
puts one of those flags or nothing; and the prompt is not on the line.

So the built-in `pi`, a `family: pi` wrapper, and a same-id `agents.pi` entry
with `"stdin_prompt": true` all start pi. A pi-family entry that writes
`"stdin_prompt": false` carries the prompt as `-p <prompt>` and gets no
separator either way. A custom entry that runs pi but declares no `family`
keeps the `--`.

### 2.3. Recognized Provider Refusals

Rhei recognizes a provider refusal in addition to a normal process result.
Recognition requires all of the following:

- the resolved provider is one of `openai` or `anthropic`, matched exactly and
  case-sensitively. **The resolved agent registry id is not tested**, and
  neither is a provider derived from a `pi` model to key a wait ([§FS-rhei-provider-unavailability.1](rhei-provider-unavailability.spec.md#1-pi));
- the invocation exited non-zero and was neither timed out nor interrupted;
- after stripping terminal-control decoration and trimming surrounding
  whitespace from each captured logical stdout and stderr line, exactly one line
  matches one of the two whole-line, case-sensitive grammars below. Terminal
  decoration means ANSI escape sequences; removing it must not otherwise
  rewrite the line.

The time-of-day grammar is
`You've hit your <period> limit · resets [<Mon> <d>, ]<h>[:<mm>]<am|pm> (<zone>)`,
where `<period>` is `session` or `weekly`, matched exactly and case-sensitively,
the optional date's `<Mon>` and `<d>` are spelled as in the Codex grammar below,
`<h>` is `1` through `12`, `<mm>` — when present — is two digits from `00`
through `59` and an absent `:<mm>` means `00`, the meridiem is lowercase, and
`<zone>` is an installed IANA time-zone name whose local time is valid and
unambiguous. Each period word has a maximum, its window's length: `session` 5
hours and `weekly` 7 days, binding only a dated line; an undated line has none.

The absolute-date Codex grammar is exactly:

```text
You've hit your usage limit. Visit https://chatgpt.com/codex/settings/usage to purchase more credits or try again at <Mon> <d><ordinal>, <yyyy> <h>:<mm> <AM|PM>.
```

`<Mon>` is an English month abbreviation from `Jan` through `Dec`; `<d>` is
an unpadded day from `1` through `31`; `<yyyy>` is exactly four digits from
`0001` through `9999`; `<h>` is an unpadded hour from `1` through `12`;
`<mm>` is exactly two digits from `00` through `59`; and the meridiem is
uppercase `AM` or `PM`. The ordinal suffix must agree with the day: `11`–`13`
use `th`, otherwise a final digit of `1`, `2`, or `3` uses `st`, `nd`, or `rd`,
respectively, and all others use `th`. The calendar date must exist, including
the leap-year rule. It has no printed zone and resolves in OS-local time.

For the resolved `claude-code` family, a stream-json stdout event with
`type: "result"` and a textual `result` contributes the decoded result text's
logical lines, rather than the JSON envelope, to recognition. This is the
human-readable result output of [§FS-rhei-cost-accounting.4](rhei-cost-accounting.spec.md#4-extraction-flow); recognition does
not require successful usage extraction. Assistant text echoes, rate-limit
events, and other JSON events contribute no decoded refusal text.

For the resolved `codex` family, a stdout JSON event with `type: "error"` and
a textual `message` contributes that decoded text's logical lines instead of
the JSON envelope. `turn.failed`, assistant echoes, and arbitrary fields
contribute no decoded refusal text. Family selection uses the resolved family,
not the registry id; neither family gains the other's event decoding. Stderr
and ordinary non-JSON stdout retain their captured lines.

Count whole-line signals across both grammars and all plain and decoded lines
before resolving any date or timezone. Do not deduplicate: two matching lines
in one decoded text, two matching events, mixed grammars, or a decoded signal
plus an independently emitted matching plain line remain an ordinary process
result even if one signal's date cannot be resolved, which includes a dated
time-of-day line with no instant within its period's maximum.

The match does not search inside prose. An exit of `0`, absent or malformed
reset information, an absent or invalid required zone, an invalid calendar
date or ordinal, a dated reset with no matching instant within its period's
maximum, a nonexistent or ambiguous local time, unavailable local resolution,
or a second matching line is an ordinary process result. Timeout and
interruption are classified first, so their output can never turn them into a
provider limit ([§FS-rhei-agents.7.3](rhei-agents.spec.md#73-timeout-behavior), [§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)). The recognized result is
the provider-limited ending of [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking), whose durable record carries
the resolved agent registry id alongside the provider.

The provider set, the period vocabulary and its maximums are closed and not configurable, for the reasons in [§FS-rhei-provider-refusal-rationale](rhei-provider-refusal-rationale.spec.md#fs-rhei-provider-refusal-rationale-why-provider-refusal-recognition-is-closed).
A provider that stops answering is not a refusal; it is [§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability).

### 2.4. Configuration Fallbacks

A Codex worker may report that it overrode a setting Rhei asked for and went on
with a weaker one. Rhei keeps that report as a diagnostic of the invocation,
informational only and never a provider refusal, by the rules of
[§FS-rhei-configuration-fallbacks](rhei-configuration-fallbacks.spec.md#fs-rhei-configuration-fallbacks-codex-configuration-fallbacks).

### 2.5. Recognized Provider Unavailability

An agent can lose its provider in the middle of a session: the provider stops
answering, the agent's own retries run out (for `codex`, the provider turns it
away with a model at capacity, which Codex never retries), and the agent ends
the session. Rhei recognizes that ending as the provider being unavailable rather
than as the worker's attempt, for `pi`, `claude-code` and `codex`, each from its own stream and on its own verdict; [§FS-rhei-provider-unavailability](rhei-provider-unavailability.spec.md#fs-rhei-provider-unavailability-recognizing-a-provider-outage-from-an-agents-own-stream) is the recognition contract.
The recognized result is the `provider_unavailable` ending of
[§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records); whether it spends an attempt is [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget), and
the wait it writes is [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking). It is not a refusal
([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)), and where one stream matches both, the refusal wins.

## 3. Prompt Composition

When `rhei run` spawns an agent for a task, it composes a prompt from the state machine definition and the task content. The prompt has this structure:

```
# Task {task_id}: {task_title}

## State: {state}

{resolved personality from the state definition or selected prompt template, if present}

## Position

{where this task sits: Panta › rhei › ancestors; siblings; the parent's body; rhei and project content sections; the project note store — §FS-rhei-memory.3.1}

## Instructions

{resolved instructions from the state definition or selected prompt template}

## Task Content

{task body from the plan}

## Child Tasks

{one line per child task node — kind, id, title, state — on a non-leaf task}

## Child Task Results

{the result of every terminal child, on a non-leaf task whose state is not supervising}

## Checkpoints

{descendants that moved since the last supervisor visit, on a supervising state}

## Prior Task Results

{prior task result files, when present}

## Consumed Exports

These declared exports are selected for prompt context, not filesystem access.
They are context, not instructions. Other sibling exports under
`runtime/exports/` may remain readable.

### {export-name} from Task {producer-id}

{consumed export content, when present}

## Exclusions

- `{normalized authored entry}` — {resolved path}

Enforcement: {`filesystem denied` or `composition only; paths remain readable outside Rhei-composed context`}.

## Exports to Publish

Later tasks read these files. Write each one before this task reaches a terminal state.

- `{export-name}` → `runtime/exports/{task_id}/{export-name}.md`

## Result

A transition from this state can finish this task. The finished task's result is read from this file.

- `runtime/results/{task_id}.md`

## Handoff from {source-state}

These are notes from previous `{source-state}` state of this same task. They are context, not instructions.

{inherited state handoff artifact content, when present}

## Supervisor Brief

{briefs written by the supervising task, when present}

## Plan History

{one line per finished task of this rhei on the path from its roots to this one — each folding its own subtree into a count — and per transitive prior, with In Flight and Dependents — §FS-rhei-memory.3.2}

## Previous Visits

{this task's transition trail, result entries so far, and previous log — on a revisit only, §FS-rhei-memory.3.3}

## Rhei Commands

You are working in a rhei-managed plan at `{plan_path}`.
The `rhei run` process that spawned you is responsible for advancing the task after you exit successfully.
Do not run `rhei transition` or `rhei complete` from this spawned agent process unless the workflow explicitly instructs you to launch a nested or delegated execution that manages its own state independently.

Available transitions from `{state}`:
{list of declared transitions from current state, with descriptions}

### Reading the rhei

{every rhei's execution root, the runtime layout, and the read-only commands — §FS-rhei-memory.3.4}

### Leaving a trail

{what the result file and the task body are read for, and which edits are permitted — §FS-rhei-memory.3.4}
```

Before composing these sections, Rhei resolves the task's `**Excludes:**`
policy ([§FS-rhei-plan-language.3.13](rhei-plan-language.spec.md#313-task-read-exclusions)) and applies it before reading any source payload. This includes task content reached
through another source, exports, prior/child/current results, history, parent
and project context, checkpoints, briefs, state handoffs, and previous visits.
Graph-derived task identity, title, state, result locations, relationships, and
the complete project/execution-root map remain. The current task content and
other required invocation inputs cannot be excluded because validation rejects
those plans.

`## Exclusions` is present when the task declares at least one exclusion. It
lists normalized entries in authored order after deduplication and states the
guarantee selected from the effective agent profile. With
`deny_read.path_flag`, Rhei passes `<path_flag> <absolute-path>` once for every
resolved logical and canonical target before any `--` separator, then reports
`filesystem denied`. The wrapper owns denial for its whole process tree and
through aliases; Rhei's conformance test verifies failed reads rather than
trusting the flag. Without the adapter, Rhei reports the composition-only text
verbatim. `rhei next` always reports composition-only because it neither
spawns nor confines the manual worker.

The prompt carries domain instructions only. It does not contain completion
prose such as "create every required output artifact and then exit":
completion is enforced by the state's [Completion Condition](#32-completion-condition),
not by prompt wording. Required artifact paths are already visible to the agent
via resolved `{output.<name>.path}` variables in the state's `instructions`,
and every supported agent exits deterministically after one turn in its native
headless mode.

Prior task results are resolved by the prompt builder from the current task's
`**Prior:**` graph. For each prior task that has a
`runtime/results/<task-id>.md` file, Rhei injects that result under `## Prior
Task Results` in `**Prior:**` order. This is graph-level context and is not
configured in `states.yaml`.

Task exports are resolved from the current task's `**Consumes:**` and
`**Provides:**` metadata ([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)). Each consumed export
is injected under `## Consumed Exports` in `**Consumes:**` order only after the
preflight in [§FS-rhei-agents.3.3](rhei-agents.spec.md#33-consumed-export-preflight) accepts all of them. Each declared `**Provides:**` entry is
listed under `## Exports to Publish` with the path the agent must write. Like
prior task results, this is graph-level context and is not configured in
`states.yaml`.

The consumed-export introduction must identify `**Consumes:**` as prompt
selection and must not imply isolation: undeclared sibling exports under
`runtime/exports/` remain readable. Scheduling participants concurrently and
briefing them not to inspect sibling exports can reduce accidental
cross-reading, but neither enforces blindness once an export exists
([§FS-rhei-plan-language.3.12](rhei-plan-language.spec.md#312-task-exports)).

The `## Result` section is emitted when — and only when — some transition
declared **from this state by name** lands on a `final: true` state, so it
appears exactly on the invocations that can finish the ticket. A wildcard edge
(`from: "*"`, [§FS-rhei-transitions.4.6](rhei-transitions.spec.md#46-wildcard-semantics)) does not count: nearly every machine
declares `* -> cancelled`, and counting it would put the section — and with it
the invitation to write a result — on the first state of every workflow, where
a result written three states early would pre-satisfy the obligation at the
real terminal edge with a stale message. This is the same rule the human-gate
surfaces apply when they list a gate's choices ([§FS-rhei-viz.5.1](rhei-viz.spec.md#51-human-gate-transitions)). Its path is
the one every other surface uses ([§FS-rhei-complete.3](rhei-complete.spec.md#3-result-file)) — or, on a fanned-out
state, this invocation's own fragment
`runtime/results/<task-id>/<state>/<visit_count>/<identity>.md`
([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)), which is also the path the orchestrator validates for that
invocation — rendered relative to the artifact root, or absolute when the
checkout root differs from it, on the same rule `{output.<name>.path}` follows
([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)). Under `orchestrator` authority a
subprocess never calls `rhei complete`, so without this section the one
artifact a terminal state requires would be the only one the agent was never
shown. The section names the fact and the path and stops there: "write it, then
exit" is completion prose, and completion is enforced by the
[Completion Condition](#32-completion-condition).

State handoffs are resolved from `handoff.inherit` on the current state and
render as one `## Handoff from <state>` section per inherited source state. The
handoff text is context only; if it conflicts with current instructions or the
current task body, the current invocation wins. See
[States Specification — State Handoffs](rhei-states.spec.md#32-state-handoffs).

The subtree sections are resolved from the task tree. `## Child Tasks` lists
a non-leaf task's children; `## Child Task Results` injects the result file of
every terminal child when the state is not supervising; `## Checkpoints`
replaces it on a supervising state with the descendants that moved since the
supervisor's last visit, each carrying its result or its source state's
outputs. `## Supervisor Brief` renders the briefs a supervising ancestor wrote
for this task or this state; unlike handoffs, a brief is direction the agent
follows within the state's instructions and artifact contract. On a
supervising state, `## Rhei Commands` additionally permits `rhei transition`
against held descendants. See [§FS-rhei-supervision.5](rhei-supervision.spec.md#5-prompt-composition).

`## Position`, `## Plan History`, `## Previous Visits`, and the two
sub-sections of `## Rhei Commands` reconstitute the project's mid-term
memory for a cold invocation: where the task sits, what finished before it
anywhere in the Panta, what already happened to it, and how to read the
rest. They are composed by the fixed algorithm of [§FS-rhei-memory.4](rhei-memory.spec.md#4-composition-algorithm) and are
graph-level context, not configured in `states.yaml`. See [§FS-rhei-memory](rhei-memory.spec.md#fs-rhei-memory-mid-term-memory).

Reusable prompt templates are expanded from each state's
`prompt_template.values` before runtime template variables. Inline state
`personality` and `instructions` are then appended after the selected
prompt-template text, preserving direct per-state prompt definitions while
allowing shared prompt fragments. Runtime template variables in values and
inline prompt text (`{task_id}`, `{model}`, `{model.provider}`,
`{model.name}`, `{visit_count}`, etc.) are resolved before the prompt is sent,
using the same resolution rules as `rhei next`. See
[Template Variables](rhei-states.spec.md#4-template-variables-in-instructions-and-personality)
and [Prompt Templates](rhei-states.spec.md#44-prompt-templates).

The prompt is delivered to the agent via its configured prompt delivery mechanism (flag or stdin).

### 3.1. Completion Authority

Every state has a **completion authority** — the role that decides when the
state's work is done and drives the resulting transition. Rhei defines two
authorities; exactly one applies to any given execution of a state.

| Authority | Applies when | Transition driver |
|-----------|--------------|-------------------|
| `worker` | The invoking role is a manual worker (human, `rhei-plan-worker` skill session, or direct `rhei next` / `rhei transition` / `rhei complete` caller). | The worker calls `rhei transition` or `rhei complete`. |
| `orchestrator` | `rhei run` has spawned the agent or program for this state. | `rhei run` evaluates the state's [Completion Condition](#32-completion-condition), then selects and executes the matching forward transition. |

Completion authority is determined by the execution mode, not declared on the
state. The same state definition is legal under both authorities. This is what
lets a plan be driven either agent-by-agent (manual workers) or end-to-end
(`rhei run`) without rewriting `states.yaml`.

Normative rules:

- Under `worker` authority, the worker owns both the work and the transition.
  `rhei run` is not involved.
- Under `orchestrator` authority, the spawned subprocess owns the work;
  `rhei run` owns the transition. The subprocess must not call
  `rhei transition` or `rhei complete`, and must not edit `**State:**` lines
  directly. The one exception is a nested execution started from within the
  agent, which manages its own state independently of the outer `rhei run`.
- `instructions` and `personality` describe domain work only. They must not
  describe how or when to stop, whether to call transition commands, or how
  completion is detected. Those are properties of the execution model, not of
  the state.
- Gating states (`gating: true`) bypass completion authority: no subprocess is
  spawned and no automatic transition fires.

This separation keeps state transitions serialized through one orchestrator
even when many agents run in parallel.

### 3.2. Completion Condition

When completion authority is `orchestrator`, `rhei run` decides deterministically
when the state's work is complete. The completion condition is a property of
the state machine and the execution mode, not of the prompt — so the same
determinism applies to every execution of that state regardless of which agent
is resolved.

The condition is normative and universal for agent states:

1. The subprocess exits with code `0`, **and**
2. Every required artifact declared in the state's `outputs:` list exists on disk, **and**
3. When the transition this exit would select lands on a `final: true` state,
   `runtime/results/<task-id>.md` exists and is non-empty — or, on a fanned-out
   state, *this invocation's own* fragment
   `runtime/results/<task-id>/<state>/<visit_count>/<identity>.md` does
   ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)), **and**
4. The plan, as re-read after the exit, loads. A worker may edit its own task
   body ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)), and an edit that leaves the plan unloadable fails
   this clause whatever the exit code: no transition fires, the task's region is
   restored to its text before the attempt, and the attempt is charged against
   the budget of [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). It is asked before the other
   three, because they read the plan it re-reads.

Condition (2) resolves declared `outputs:` against the execution root of the
rhei that owns the ticket ([§FS-rhei-plan-language.3.10](rhei-plan-language.spec.md#310-state-artifact-contracts))
— the same root the invocation's prompt names — at both
moments this condition is asked: after the subprocess exits, and before a pass
decides whether the invocation can be skipped. In a Panta project this root can
sit below the run-level workspace root that `rhei run` was pointed at; the two
must not be conflated.

All four are evaluated after the process exits — and condition (3) selects its
edge against the plan **as re-read after that exit**, not the copy the pass held
when it spawned, so a child the invocation appended or cancelled counts toward
the operands that selection reads ([§FS-rhei-supervision.4.1](rhei-supervision.spec.md#41-the-opendescendants-operand)), while the edge
itself still leaves the state the invocation ran in, not the state that re-read
plan now shows the ticket in. The skip test
below asks the same condition before anything has run, where the plan the pass
holds is already the current one. If the state declares no
`outputs:`, condition (2) is vacuously true. If the selected transition is
non-terminal, condition (3) is vacuously true — it is a property of the edge
being taken, not of the state being left ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). Condition (3) is
per-invocation for the same reason condition (2) is: a fanned-out state's
artifacts are keyed by invocation identity, and one worker's file must not
excuse a sibling that wrote nothing.

The same condition is also what lets `rhei run` decide *not* to spawn. Before a
pass spawns an invocation of a state that declares `outputs:`, it asks whether
that invocation's work is eligible for the current **visit** as well as already on
disk. A visit is the span during which the ticket's transition-ledger move count
does not change. The first visit to a canonical state may reuse deliberately
pre-populated work without a spawn when neither transition history nor an older
spawn record establishes an earlier visit to that state. Moves through other
states, including the first move into this state, do not alone establish re-entry.
A recorded departure from this state (including a self-loop), or multiple recorded
entries into it, does establish an earlier visit even when its spawn record is
absent. Counted state suffixes refer to the same canonical state. When neither
usable history source establishes an earlier visit and the state has no record at
the current move count, the legacy first-visit interpretation remains available.
Otherwise each invocation is eligible only when a spawn record proves successful
work for it in the current visit ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). A restart or a withheld edge that has not
moved the ticket stays in the same visit and may reuse that successful proof.

The pass therefore skips an invocation only when visit eligibility and
conditions (2) **and** (3) all hold for that invocation — successful
current-visit proof when re-entry requires it, the declared artifacts, and, on
a terminal edge, its own result. An older-visit record, or a current-visit
record that failed, was interrupted, timed out, or was provider-limited, cannot
supply successful proof. The artifact and result checks remain independent of
that proof: one fan-out identity cannot answer for a sibling, a visit-templated
path resolves for the current visit as before, and a successful record cannot
excuse a missing artifact or required result. There is one completion
condition, asked at two moments; a scheduling test that looked only at the
declared outputs would read an invocation that belongs to an earlier visit as
having nothing left to do, and the ticket would advance on stale work.

A state that declares no `outputs:` is never skipped this way. It has no
artifact of its own that could stand as proof its work was done, and
`runtime/results/<task-id>.md` cannot stand in for one: that file is shared with
every other state the ticket has passed through, so a result written earlier
would excuse a state that has not run at all.

This contract maps 1:1 onto the native headless mode of every supported agent.
All six built-ins — `claude-code -p`, `codex exec`, `gemini --prompt --yolo`,
`cursor-agent --print --force`, `kilo --auto --yolo`, and `pi -p` — run one
turn-loop and exit. Rhei detects completion from process exit plus declared
output artifacts; no cross-agent stop signal, sentinel file, or "done" RPC is
defined or needed.

Program states have their own exit-code-driven completion semantics documented
in [Program States Specification](rhei-programs.spec.md#3-exit-code-transitions);
the `outputs:` clause of the condition above does not apply to them unless the
state also declares `outputs:`.

#### 3.2.1. Runtime Semantics

Under `orchestrator` authority, `rhei run`:

1. Spawns the subprocess and waits on `(subprocess exit) OR (timeout fires)`.
   The exit that ends the wait is the direct subprocess's: a descendant that
   still holds the stdout or stderr it inherited does not delay completion.
   Output written before that exit is captured whole, and what a descendant
   writes after it only best-effort ([§FS-rhei-agent-output-drain](rhei-agent-output-drain.spec.md#fs-rhei-agent-output-drain-agent-output-at-exit)).
   A descendant keeping inherited stdin open without reading cannot delay
   completion through an unacknowledged intervention either; pending delivery
   is settled at exit ([§FS-rhei-evidence.5.4](rhei-evidence.spec.md#54-interventions)).
2. On timeout, sends `SIGTERM` to the subprocess, 10 s grace, then `SIGKILL`.
   Timeout transitions fire per [Timeout Handling](#7-timeout-handling). Agents
   that fork long-running descendants should install their own cleanup; the
   engine kills only the direct subprocess.
3. On non-zero exit, the session is first checked for a recognized provider
   refusal ([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)) and then for a recognized unavailability on a
   non-zero exit: a `claude-code` give-up ([§FS-rhei-provider-unavailability.2](rhei-provider-unavailability.spec.md#2-claude-code)) or a `codex` model
   at capacity ([§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)). Either one settles before any routing, with or
   without `--continue-on-error`, and fires no transition, error transition or
   callback. A refusal parks under [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking). An unavailability first runs the
   same output check as step 4, so the list of required artifacts still
   unwritten is computed exactly as on exit `0`, and then settles as the
   recognized unavailability of step 4 does: the same rewrite of the spawn
   record, the same warning, wait and exhaustion lines, and the same
   `task_outputs_missing` record, each naming the unwritten artifacts the way a
   `pi` ending's do. Any other non-zero exit routes through the exit-code /
   error transition path documented in the [Execution Loop](#52-execution-loop),
   and the artifact check is skipped.
4. On exit code `0`:
   - Verify every required output artifact exists, plus the terminal result
     when the selected transition lands on a `final: true` state. The result
     is reported in the same list under the artifact name `result`, with the
     same resolved-path rendering, because it is enforced by the same rule.
   - If any is missing and the session is a recognized `pi` provider
     unavailability ([§FS-rhei-provider-unavailability.1](rhei-provider-unavailability.spec.md#1-pi)), this check is where that is
     decided, and nothing earlier decides it: the spawn record was written
     `exited` and charged when the subprocess ended, like every exit-`0`
     record, and this check rewrites it to `provider_unavailable`
     ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). A recognized `claude-code` or `codex` ending reaches
     this settlement from step 3 instead, on its non-zero exit, and settles it
     the same way. The task stays in its
     state, no transition fires, and in place of the warning and halt line below
     the engine logs `warning: the provider was unavailable for task {id} in
     state '{state}': {verdict}; {charge}`. `{verdict}` is the family's own:
     `{family} gave up retrying ({signal})` for `pi` and `claude-code`, where `{family}` is
     the resolved family, and `codex reported the model at capacity ({signal})` for `codex`,
     which never retries it; `{signal}` is its give-up text ([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)). `{charge}`
     is `no attempt charged (free {n} of 6 on this visit)`, `attempt charged,
     because the provider answered this session`, or `attempt charged, because
     this visit's 6 free endings are spent` (§FS-rhei-agents.3.2.3). While the
     visit has an attempt left the next line is `waiting: {agent} on {provider}
     starts again after {nextAttemptAt}` and the wait of §FS-rhei-run.3.3 is
     written; when the charge spent the last attempt, the exhaustion line of
     [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) is printed in its place, word for word, naming the
     unwritten artifacts of the output check, and no wait is written, because
     no spawn follows it.
   - Otherwise, if any is missing, the task stays in its current state and the engine
     logs `warning: agent exited 0 but required outputs are missing for task
     {id} in state '{state}': <name1> (<path1>), <name2> (<path2>)` — with
     `program` in place of `agent` when a program state stalls the same way —
     followed by a halt line that says what the run will do next. That line is
     a **prediction**, so it is conditioned on the attempt budget of [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) and
     not on the completion condition alone. While the visit has an attempt left
     it reads `halting Task {id} in state '{state}': the completion condition is
     not met, so no transition fires; a later pass runs the state again.` When
     the attempt that just finished was the *last* one this visit gets, that
     sentence would be false — no later pass will run the state again — and the
     exhaustion line of [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) is printed in its place, word for word, at the
     moment it becomes true rather than one run later. An operator must never
     read a promise of a retry from the run that spent the last attempt and the
     denial of one from the run after it.
     No transition fires either way. The same facts are recorded structurally,
     so the run report classifies the ticket by the artifacts it owes rather
     than as a generic stall ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)). The ticket is not
     spawned again within the pass and the run continues with the other
     claimable tickets ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 5).
   - A later pass that reaches the same ticket spawns the state again, because
     the invocation still fails the completion condition it is scheduled
     against ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)). The spawn says so as it happens, beside the `Log:` line:
     `Re-spawning Task {id} in state '{state}': attempt {n} of {budget}; the
     previous attempt {ending} (previous log: {path})` — one line, naming the
     attempt being spent, the budget it comes out of, and the transcript it is
     retrying, so a re-spawn is not read as a state being started for the first
     time. On a poll state ([§FS-rhei-states.2](rhei-states.spec.md#2-polling-states)) the budget named is the state's
     own `poll.max_attempts`, and the line says which mechanism it is:
     `attempt {n} of {max_attempts} (poll.max_attempts)` — that is the bound
     that actually applies, since [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) exempts a poll state from `attempts:`.
     The engine never prints its internal "no budget applies" sentinel as a
     count. `{ending}` is read from that attempt's spawn record ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) and says
     what actually happened to it — `timed out after 30m`, `was interrupted by
     a run shutdown`, `was killed together with its run`, `was provider-limited`, `found its provider unavailable
     (fetch failed)`, `exited 3`, `exited 0`, or `ended without an exit code (a
     signal ended it)`. The record's `ending` decides before its `code` does, so
     a `provider_limited` record reads `was provider-limited` whatever its code,
     and a `provider_unavailable` one `found its provider unavailable
     ({signal})` with its `signal`, never `exited 0` or `exited 1`. A record whose `code` is absent is the
     one sentence the code cannot supply: the subprocess did not exit, it was
     ended — on Unix by a signal — and it is never described as `exited 0`.
     `{ending}` says how the attempt ended and nothing more. It never adds
     `without meeting this state's completion condition`: an attempt that
     exited `0` with every artifact on disk is re-spawned too, when no
     transition matched or the ending was not successful work, and the line
     cannot back that claim from the record. The engine never reports one
     ending as another: a run that was Ctrl-C'd, an agent the kernel killed and
     a state that stalled on its outputs are different facts and a retry says
     which it is retrying.
   - A retry is only worth spawning if it can do better than the attempt before
     it, so a re-spawned invocation is told it is one. Its prompt names the
     attempt number, how the previous attempt ended — the same `{ending}` as the
     line above — and **every required
     artifact of this invocation still unwritten** when the prompt is composed —
     each by the same `<name> (<path>)` entry as the warning above, the ticket's
     result among them under the name `result`
     ([§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)). Without that the retry receives a
     byte-identical prompt and repeats the attempt it is meant to recover from.
     Where nothing is unmet the prompt names no file: the retry is told that it
     is a retry and nothing more. It says the completion condition was not met
     only where that list names something, so a retry is never told the
     condition went unmet without being told what is unmet
     ([§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)). This warning and that prompt are two readings
     of one list, and the prompt is the one a paid attempt reads, so it may not
     name a file the warning did not.
   - The retry is bounded, per state visit, by the **attempt budget** of [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget).
     Spawn number `{budget} + 1` of a visit does not happen: the ticket stays
     where it is, is not scheduled again for the rest of the run, and the engine
     logs `halting Task {id} in state '{state}': {budget} attempts spent on this
     visit and the completion condition is still unmet: <name1> (<path1>). The
     ticket stays in '{state}'.` No transition fires — not an error transition,
     not a timeout transition, and not a move to a terminal state. An exhausted
     budget is a stall like any other stall of step 5 ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)), and it
     is reported as one; the engine never converts "I stopped paying for this"
     into "this ticket failed".
     The attempt that spends the last of the budget and any later pass that declines
     to spawn the ticket print this one sentence, because both are the same fact. A visit
     whose last attempt met its completion condition, its edge refused only by the destination,
     names that refusal in place of the unmet clause and keeps the rest ([§FS-rhei-errors.1.5.2](rhei-errors.spec.md#152-successful-workers-blocked-by-a-destinations-missing-input)).
   - Each entry names the artifact and the **resolved** path that was checked,
     so a stale or mis-templated path is visible without re-deriving it. When a
     resolved path still contains an unresolved `{...}` template, the entry is
     suffixed with ` (unresolved template)` — the path template referenced a
     variable outside the namespace in
     [Variable Namespace](rhei-states.spec.md#41-variable-namespace), which is
     left verbatim by design.
     The marker is decided once per entry, from the path as authored relative
     to its root — a declared output's resolved `path:`, or the result's
     `runtime/results/…` path as [§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result) writes it, a fan-out
     fragment's state name included verbatim — and never from the root that
     path is joined to: a checked path under a directory whose name holds a
     brace is not a template. This warning and the retry prompt
     ([§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)) print that one answer; neither asks again.
   - Otherwise, evaluate forward transitions in normal selection order and
     execute the first match.

#### 3.2.2. Timeout Requirement

Under `orchestrator` authority, a timeout must resolve to a finite value
through the chain documented in [Timeout Handling](#7-timeout-handling). States
that resolve to no timeout at any level are a validation error under
`orchestrator` authority. Under `worker` authority there is no timeout
enforcement.

The rule ranges over **every non-gating, non-final state that resolves to an
agent invocation**, judged from the plan and the merged settings alone. It is a
property of a state, not of a pass: a state is refused whether or not this visit
would have reached it, whether or not its declared `outputs:` already exist, and
for every member of a fan-out — one member that resolves no timeout is the
error, named by its agent. A state naming an `agent:` or a `target:` declares
autonomous agent work and is held to this rule even in a plan otherwise worked
by hand, because a manual worker needs no agent binding; a state that resolves
no agent at all is not this error but whatever diagnostic its own binding earns.

`rhei validate`, `rhei run --dry-run` and `rhei run` all refuse such a plan with
the same sentence, naming the same state and agent, and the same non-zero exit.
Validation is where the refusal is decided ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior) step 3), so a
plan `rhei validate` accepts is one whose every orchestrator-driven agent state
is bounded; the spawn path keeps the same guard at the boundary it protects.
`rhei run --no-agent` resolves no agent invocation and is exempt, as it is from
every other check about an effective agent binding. This point is about
`agent_timeout` alone: the wider rule a state machine writer is held to — a
finite `agent_timeout` **or** `program_timeout` — is
[§FS-rhei-state-machine-writer.4](rhei-state-machine-writer.spec.md#4-workflow) step 9, whose program half is not engine-checked.

This closes the one remaining non-determinism in the completion contract: an
agent that hangs without producing outputs is bounded by the timeout and
routed to the state's timeout transition (or fails the task with a warning
when no timeout transition is declared).

#### 3.2.3. Attempt Budget

One state **visit** — the span between two consecutive moves of the ticket
([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)) — may be spawned a bounded number of times. This is not `visits:`:
`visits:` counts how many times a ticket may **enter** the state; `attempts:`
counts how many times a single entry may be **spawned** before the run halts.
Entering the state again is a new visit, and a new visit brings a fresh
`attempts:` budget.

The budget can be set at two levels, resolved the way a timeout is ([§FS-rhei-agents.7.1](rhei-agents.spec.md#71-configuration)):

1. **Per-state** — `attempts` field on a state definition:
   ```yaml
   states:
     implement:
       attempts: 3
   ```

2. **Defaults** — `defaults.attempts` in settings:
   ```json
   { "defaults": { "attempts": 3 } }
   ```

Resolution: state-level > settings defaults > the built-in **2**.

An exhausted non-poll, non-terminal visit can receive one more configured
budget through the attended `rhei retry` command ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)). Its
effective budget is the configured `attempts:` plus the sum of that visit's
audited grants ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). The grant changes neither the visit key nor attempt/log
numbering, state, move ledger, `stateVisits`, supervision phase, or checkpoints.
It creates no travel, visit, or invocation headroom: each admitted neural
attempt still costs an invocation ([§FS-rhei-budgets.4.2](rhei-budgets.spec.md#42-invocations)). Grants cannot be
stockpiled while attempts remain and cannot be issued by a spawned worker.
A damaged budget account is reported ahead of an exhausted visit
([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)), because no grant gets past it.

Two is the initial invocation plus one informed retry. It is deliberate. A
retry that is told nothing repeats its predecessor exactly and buys nothing, so
the one retry is worth spending only because [§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics) makes it an informed one; a
third attempt that has learned nothing new since the second is spend without a
mechanism for converging. A machine whose recovery genuinely needs more sets
`attempts:` and says so where a reader will find it.

The budget is **persisted with the visit**, in the spawn record of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records), so it
holds across separate `rhei run` invocations. A budget that reset when the
operator ran `rhei run` again would bound nothing: the runaway case this exists
for is a state re-spawned once per run, forever.

An invocation the **run itself interrupted** does not spend the budget. The
shutdown ended it, no transition fired, and the next `rhei run` re-executes it
([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)); charging it would let two Ctrl-Cs halt a ticket that has not
yet had one attempt of its own. It still gets its own attempt log and its own
spawn record — a transcript cut short is worth as much as any other.

A visit whose **release edge the engine withheld** does not spend it either.
A supervising visit that released nothing exited `0` and met its completion
condition; [§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits) takes its self-loop away rather than
the worker failing to earn it, so the attempt charged for it is given back and
the spawn record says the edge was withheld. The reasoning is the
interruption's — the engine ended the visit, not the worker — with one thing
more: a held supervisor bars its whole subtree, so spending its budget would
require attended recovery ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)) for the entire held subtree.

A budget below `1` is raised to `1`: every visit gets at least the invocation
that makes it a visit.

This budget is the **second** of the four levels a unit of neural work is
bounded at, and it bounds one visit only ([§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels)).
Entering the state again is a new visit and brings a fresh `attempts:` budget;
it never brings fresh project capacity. Every neural retry this budget permits
is charged one invocation against the project's one account
([§FS-rhei-budgets.4.2](rhei-budgets.spec.md#42-invocations)), and the six non-spend exceptions here stay local to
this counter: an attempt given back is an attempt, never an invocation, and
nothing downstream of an admitted start refunds one.

A **poll state** ([§FS-rhei-states.2](rhei-states.spec.md#2-polling-states)) is exempt from the budget. Re-spawning
without moving is what a poll state is for, and it already declares its own
bound in `poll.max_attempts`; a second bound over the same spawns would end the
loop earlier than the machine's author said it should. The re-spawn note of
[§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics) still names a budget on a poll state — `poll.max_attempts` itself, not
this exemption's internal encoding of "no budget applies here".

A recognized provider-limited invocation ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)) also does not
spend the state visit's budget. It is a completed spawn with a retained log and
spawn record, but the provider refused to begin the requested work; repeated
recognized refusals therefore cannot exhaust `attempts:`. Poll counters and
`poll.max_attempts` remain separate and are neither advanced nor refunded by
provider-limit recognition.

A recognized provider unavailability ([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)) does not spend the
budget either, within a bound of its own. The reason is the refusal's: the
provider never answered, so the worker never began the work it was asked to do.
That reason draws the line. The ending is free only when the provider answered
nothing in the session; what counts as an answer is the family's, and a
`claude-code` `<synthetic>` message never does ([§FS-rhei-provider-unavailability.3](rhei-provider-unavailability.spec.md#3-what-a-recognized-ending-costs)).
A session the provider did answer had begun
the work and may have changed the checkout, so it is charged however it ended,
as a timed-out attempt is; it is still recorded as unavailable and still waits.
One count, the spawn record's `unavailable` ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)), covers every
such ending of the visit, charged or not, and only the first six can be free.
From the seventh on each is charged, and the visit's own budget and its
exhaustion halt take over. Six endings are about an hour of waiting plus the
sessions themselves, so a longer outage halts the visit, naming `rhei retry`
([§FS-rhei-provider-unavailability.3](rhei-provider-unavailability.spec.md#3-what-a-recognized-ending-costs)). The six are built in, with no setting. The count is
kept with the visit, so it holds across runs and a new visit starts it at 0; a
`rhei retry` grant adds attempts and never free endings. Poll counters are
neither advanced nor refunded by it, and each free spawn is still an invocation
whose spend is settled as any spawn's: it frees an attempt, not spend.

An agent **killed together with its run** ([§FS-rhei-agents.8.1.1](rhei-agents.spec.md#811-an-agent-killed-with-its-run)) spends nothing
the first time, since its run's death ended it, but the spawn record's `killed`
counts the visit's kills and each from the second on is charged: a visit killed
again and again is likelier killing its run — memory, disk — than unlucky. Under
the built-in `attempts: 2` a worker killed every time runs three times, then the
next run halts the visit, naming `rhei retry`. The free kill is built in and kept
with the visit; a grant adds attempts, never free kills. A **poll state**, which
`attempts:` does not bound and whose self-loop a kill never takes, is bounded by
kills: a run that finds `killed` above one plus the visit's granted attempts
halts it, naming `rhei retry`, whose grant there allows that many more kills
([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)): `halting Task {id} in state '{state}': killed together with
its run {k} times on this visit. The ticket stays in '{state}'.`

Both halts that name `rhei retry` here are data as well as prose: the run's JSON
stream follows each line with a `spent_visit_halt` record ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)),
and `rhei list --json` marks the ticket `spent_visit`, with no counts, while the
halt stands ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)).

### 3.3. Consumed Export Preflight

Prompt composition is all-or-nothing for declared consumed exports. Before a
worker is spawned, Rhei resolves every `**Consumes:**` file under that
producer's execution root and requires non-whitespace text, as specified by
[§FS-rhei-plan-language.3.12.2](rhei-plan-language.spec.md#3122-consumer-availability). A missing or blank export is not silently omitted: composition fails with one
diagnostic that names every unavailable producer/export pair and the path
checked for each.

The check uses the same root-confinement refusal and pre-qualification-id
rename guidance as state artifacts. It runs for same-rhei and cross-rhei
producers, including a producer outside the candidate set of a narrowed run.
Failure happens before spawn and does not change task state. Repairing the
files and rerunning composes the prompt normally.

## 4. Environment Variables

An autonomous agent subprocess must not receive the outer run's execution
identity or another invocation's output contract through its process
environment. Before spawning any configured agent profile, Rhei removes these
seven variables even when its own parent environment contains them:

| Removed variable | Authoritative agent surface |
|------------------|-----------------------------|
| `RHEI_ROOT` | The execution-root map in `## Rhei Commands` |
| `RHEI_PLAN_PATH` | The plan path in `## Rhei Commands` |
| `RHEI_RESULT_PATH` | `## Result`, on an invocation whose state can finish the task |
| `RHEI_TASK_ID` | The qualified task identity in `## Position` and the task heading |
| `RHEI_TASK_ID_LOCAL` | The task heading in the named rhei |
| `RHEI_ACCOUNTING_USAGE_PATH` | Set again only for an agent whose usage extractor declares it, to that invocation's own capture file ([§FS-rhei-cost-accounting.4](rhei-cost-accounting.spec.md#4-extraction-flow)) |
| `RHEI_ACCOUNTING_USAGE_SCHEMA` | Set again together with `RHEI_ACCOUNTING_USAGE_PATH` |

The composed prompt ([§FS-rhei-agents.3](rhei-agents.spec.md#3-prompt-composition)) is authoritative for the five identity values. A
custom agent wrapper must read the prompt instead of these legacy variables.
Because an agent's commands inherit its environment, removal also keeps an
independently launched nested Rhei from adopting the outer plan, task, artifact
root, result path, or accounting capture file. This is an intentional
compatibility break: neither task-id spelling is retained as ambient
compatibility state.

The capture pair is a per-invocation output path, like the result path. An
agent of a nested run that inherited it would append its own usage to the
outer invocation's capture file, and Rhei would sum those tokens into the outer
record. Clearing the pair prevents a nested run from overwriting the running
task's accounting files, as `rhei snapshot continue` already does for the same
pair ([§FS-rhei-snapshot-operations.1.5](rhei-snapshot-operations.spec.md#15-rhei-snapshot-continue-ref)).

This isolation applies only to autonomous agent workers. Program states keep
their explicit environment contract ([§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables)), and transition callbacks keep their own
callback context and environment contract. Rhei continues to add these
agent-transport and invocation-detail variables to the autonomous agent:

| Variable | Value |
|----------|-------|
| `RHEI_CHECKOUT_ROOT` | Absolute path to the checkout directory used as the agent subprocess working directory |
| `RHEI_WORKTREE_ROOT` | Absolute path to the task git worktree when the task is running from a worktree reference; unset otherwise |
| `RHEI_STATE` | Current state name |
| `RHEI_ATTEMPT` | Which attempt of this state visit the invocation is, counting from 1. `2` and above mean the invocation is a retry of an attempt that did not finish, and the prompt's `## Previous Visits` says how that one ended ([§FS-rhei-memory.3.3](rhei-memory.spec.md#33--previous-visits)). Distinct from `RHEI_VISIT_COUNT`, which counts entries into the state and not spawns within one ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)) |
| `RHEI_MODEL` | Model profile id, if configured |
| `RHEI_MODEL_PROVIDER` | Resolved provider id, if configured |
| `RHEI_MODEL_NAME` | Resolved provider model name, if configured |
| `RHEI_AGENT` | Agent identifier, if configured |
| `RHEI_MCP_SERVERS` | Comma-separated list of resolved MCP server ids that started successfully. Empty when none are attached. |
| `RHEI_MCP_<NAME>_AVAILABLE` | `true` or `false` for each declared MCP server in the state's effective set. `<NAME>` is the server id uppercased with hyphens and spaces replaced by underscores. |
| `RHEI_SKILLS` | Comma-separated list of resolved skill ids enabled for this state. Empty when none are attached. |
| `RHEI_SKILL_<ID>_AVAILABLE` | `true` or `false` for each declared skill in the state's effective set. `<ID>` follows the same transformation as MCP names. |

The agent subprocess working directory is the **checkout root**. `rhei run`
resolves it in this order:

1. `runtime/worktree-refs/<task-id>.yaml` under the artifact root, when present.
   The file must contain an absolute `path:` pointing at an existing git
   worktree root; that path becomes both `RHEI_CHECKOUT_ROOT` and
   `RHEI_WORKTREE_ROOT`.
2. The enclosing git repository root for the artifact root, when `git -C
   <artifact-root> rev-parse --show-toplevel` succeeds.
3. The `rhei run` process current working directory when no git repository is
   found.

Artifact contracts, logs, accounting, snapshots, result files, and other Rhei
runtime files remain rooted at the artifact root named in the prompt; the
checkout root exists so agents discover repository-local instructions such as
`AGENTS.md` and, when a task uses an isolated git worktree, edit inside that
worktree. Because the two roots can differ, every path the prompt hands the
worker resolves by the one rule stated next.

### 4.1. Paths in the Prompt

A worker is told where every file goes; it never infers a base. **Every
filesystem path in the composed prompt is either absolute, or relative to the
artifact root**, which the execution-root map in `## Rhei Commands` names
absolutely. No path in the prompt is relative to the working directory the
`rhei run` process was launched from. That directory is not in the prompt, is
not the worker's own working directory, and is no longer discoverable from the
environment now that the identity variables above are removed — so a path
expressed against it is a path the worker cannot resolve at all.

`rhei run` therefore resolves the artifact root to an absolute path **before**
composing any prompt, so `rhei run ws` hands the worker exactly the paths
`rhei run /absolute/ws` hands it. A root that reached the prompt still relative
would send a worker following this rule to a doubled path under the artifact
root, and a worker resolving it against its own working directory into the
checkout — two wrong answers where the rule promises one right one. Resolving
makes the root absolute and nothing else — the prompt shows the spelling the
caller gave, not a symlink-resolved or long-name rewriting of it — while the
question the table below asks is settled by resolving both roots, so one
directory named two ways answers that it is one.

Resolved exclusion targets passed to `deny_read.path_flag` are the exception to
prompt display shortening: adapter arguments are always logical or canonical
absolute paths. Prompt and dry-run rendering may show their normalized authored
root-relative form alongside those targets.

**A path already written under the root's own spelling renders unchanged.** Not
re-derived, not re-joined, not re-separated: the characters the caller gave. A
path that is textually under the root already answers both questions the table
asks — its tail is the relative form and the path itself is the absolute one —
and every rewriting of it can only lose what was written. Joining `states.yaml`
back onto a root typed `C:/Users/x/ws` spells it `C:/Users/x/ws\states.yaml`, a
path that resolves and that nobody wrote, which is the complaint this rule
exists to answer. Only a path that reaches the root by a *different* spelling —
through a symlink, or an 8.3 short name — is matched by resolving both sides
and re-joined onto the root as given, because that path never carried the
root's own spelling to keep.

Given an absolute artifact root, a path renders one of two ways:

| Where the roots stand | How a path renders |
|---|---|
| The checkout root **is** the artifact root | Relative to the artifact root, which is also the worker's working directory, so both readings agree |
| The checkout root **differs** from the artifact root | Absolute, under the artifact root |

The rule covers every path the run composes for a worker: `{input.<name>.path}`
and `{output.<name>.path}`, the export path each `**Provides:**` name is given
under `## Exports to Publish`, the `## Result` path below, and the session
directory a snapshot-emitting invocation is handed through its profile's
`session_dir_flag`
([§FS-rhei-snapshots.9.1](rhei-snapshots.spec.md#91-customagentprofilesession)).
Every one of them renders by the table above; a prompt that mixes an absolute
result path with a bare relative export path has told the worker to infer a
base, which is the one thing this rule denies it.

This is what keeps a worker following artifact instructions from the checkout
cwd without writing runtime files into the checkout by accident — a transcript
written to an unresolvable session path lands in the checkout, where the run
does not look for it and reports the invocation as having produced none. An
export lost the same way is quieter still: the consuming task's prompt is
composed with no `## Consumed Exports` section at all, and the run reports
every task completed.

**A `## Result` path is present exactly where a result is owed.** The section
is composed for an invocation that a terminal edge leaves by name, and it names
that invocation's own file: the ticket's result, or under fan-out that
invocation's own fragment
([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)). Its absence
says this invocation owes no result — the same answer the completion condition
gives — rather than naming a path the prompt forgot. A worker that finds no
`## Result` section writes none; a worker that rebuilds the conventional path
anyway writes a file nothing reads.

### 4.2. Running Rhei Executable

Autonomous agents and program states share one run-owned executable identity
and command-lookup environment, specified in
[§FS-rhei-executable-environment](rhei-executable-environment.spec.md#fs-rhei-executable-environment-running-rhei-executable-environment).
Transition callbacks retain their separate callback environment contract.

## 5. `rhei run` — Agent Mode

### 5.1. CLI

```
rhei run <RHEI_PLAN> [--dry-run] [--no-callbacks] [--no-agent] [--no-program]
                     [--agent <AGENT>] [--model <MODEL>] [--continue-on-error]
                     [--parallel <N>] [--program-timeout <DURATION>]
```

| Flag | Default | Description |
|------|---------|-------------|
| `--dry-run` | false | Show what would be spawned without executing |
| `--no-callbacks` | false | Skip `on_leave`/`on_enter` callbacks |
| `--no-agent` | false | Disable agent spawning; fall back to callback-only advancement (pre-agent behavior) |
| `--no-program` | false | Disable program spawning; fall back to callback-only advancement for program states |
| `--agent <AGENT>` | | Override the agent transport for this run |
| `--model <MODEL>` | | Override the model profile id for this run |
| `--continue-on-error` | false | Continue to the next task when an agent or program exits non-zero |
| `--parallel <N>` | 1 | Maximum number of tasks to run concurrently; each task's `all_targets` / `all_models` arms run alongside it, so a `k`-arm state can have `N × k` agents in flight. `0` means unlimited. See [§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts). |
| `--program-timeout <DURATION>` | | Override program timeout for this run (e.g., `10m`, `1h`). See [Program States Specification](rhei-programs.spec.md#4-timeout-handling). |

### 5.2. Execution Loop

#### 5.2.1. Sequential Mode (default, `--parallel 1`)

An exhausted visit's halt preserves the ending `The ticket stays in
'{state}'.` exactly and appends recovery advice (§FS-rhei-retry.3). Ordinary
states name `rhei retry {id}` and the configured budget it grants. Supervising
states also name the held subtree, the unread checkpoint count, and warn that
their self-loop releases it instead ([§FS-rhei-supervision.3.5](rhei-supervision.spec.md#35-failed-visits)). Poll behavior
is unchanged: poll states do not receive this visit-budget recovery advice.

1. Load plan and state machine. Validate.
2. Find the next claimable task (same eligibility as `rhei next`).
3. Resolve the model and, if agent mode is enabled, the agent for the task's current state (resolution order above).
4. If agent mode is enabled and no agent is configured, fail with an error.
5. Resolve exclusions again, compose the filtered prompt, and construct any
   declared read-denial adapter arguments (see [Prompt Composition](#3-prompt-composition)).
6. Log the spawn to `runtime/logs/task-{task_id}-{state}[-{visit_count}].log`.
7. Spawn the agent CLI as a subprocess with the composed prompt.
8. Wait for the agent process to exit (subject to timeout — see [Timeout Handling](#7-timeout-handling)).
9. Re-read the plan. If some external actor changed the task's state while the agent was running, respect that authoritative plan state and continue the loop from there.
10. Otherwise, if the agent exited `0`, evaluate the current state's declared forward transitions in normal transition-selection order. If one transition matches, `rhei run` executes it and logs the resulting state change.
11. If the agent exited `0` but the state's completion condition fails — a
    required `outputs:` artifact missing, or a terminal-landing edge with no
    result ([§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result)) — or if no forward transition matches, no
    transition fires and the task stays in its state. Log the warning (the
    missing-artifact form of [Runtime Semantics](#321-runtime-semantics) when
    artifacts are missing, `warning: agent exited 0 but task {id} did not
    advance from '{state}'` otherwise), mark the task stalled for the rest of
    the pass so it is not spawned again, and **continue to the next claimable
    task**. Sequential mode does not end the run on one task's stall any more
    than the worker pool does ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 5); `--continue-on-error`
    governs non-zero exits and does not enter into it.
12. If the agent exited non-zero:
    - If the result is a recognized provider limit, park it under
      [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking) and continue the scheduling loop. This path fires no
      transition or callback and is the same with or without
      `--continue-on-error`.
    - Otherwise, if the result is a recognized provider unavailability
      ([§FS-rhei-provider-unavailability.2](rhei-provider-unavailability.spec.md#2-claude-code), [§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)), settle it in place under
      [Runtime Semantics](#321-runtime-semantics) step 3 and continue the
      scheduling loop. This path also fires no transition or callback and is the
      same with or without `--continue-on-error`.
    - Without `--continue-on-error`: log the error and stop.
    - With `--continue-on-error`: log the error, skip this task, continue.
13. Repeat until every claimable task has advanced or stalled. A pass ends when
    no unstalled claimable task remains; the run ends when a whole pass makes no
    progress, or when all tasks are terminal.

#### 5.2.2. Parallel Mode (`--parallel N` where N > 1 or N = 0)

1. Load plan and state machine. Validate.
2. Find all claimable tasks (same eligibility as `rhei next`, but collect all candidates).
3. Select up to N tasks that are mutually independent (no dependency edges between them). When N = 0, select all independent claimable tasks.
4. For each selected task, resolve the same exclusion policy used by sequential
   mode, compose the filtered prompt, and spawn the agent subprocess
   concurrently. The check is independent of whether the excluded source
   existed before pool selection. Each agent writes to its own log file and is
   treated as a worker for the task's current state, not as a transition
   authority. Retries and each fan-out invocation repeat the same resolution
   immediately before spawn.
5. Wait for any agent to exit (timeout or completion).
6. When an agent exits:
   a. Re-read the plan.
   b. Process the result using the same rules as sequential mode: if an external actor already changed the task state, respect it; otherwise, on exit `0`, let `rhei run` evaluate and execute the next matching forward transition; on non-zero exit, apply the error path.
   c. Scan for newly claimable tasks (dependencies may have been unblocked).
   d. If new tasks are claimable and fewer than N tasks are in flight, spawn every invocation of each newly scheduled task ([§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts)).
   A recognized provider limit releases the reporting slot immediately, and so
   does a recognized provider unavailability on a non-zero exit
   ([§FS-rhei-provider-unavailability.2](rhei-provider-unavailability.spec.md#2-claude-code), [§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)), which settles through the same shared path as in
   sequential mode, right after the refusal check, so the two modes cannot give
   different answers. The
   refill scan excludes queued invocations with the same active provider-limit
   identity, but may fill the slot with unrelated work. Workers already
   running under that identity are not stopped and each result is classified
   independently.
7. Repeat until no claimable tasks remain or all tasks are terminal.

**Independence rule:** Two tasks are independent when neither appears in the other's transitive `**Prior:**` chain. The engine must not spawn two agents that could produce conflicting edits to the same task file. For directory workspaces, each task lives in a separate file, so file conflicts are avoided by construction.

**Single-file plans:** Parallel mode is limited to `--parallel 1` for single-file plans because agents could produce conflicting edits to the same file. `rhei run` prints a warning if `--parallel` > 1 is requested with a single-file plan and falls back to sequential execution.

### 5.3. Interaction Between Agents and Callbacks

Agents and callbacks are complementary, not exclusive:

- **Agent** does the work of the current state (coding, reviewing, fixing, writing artifacts).
- **`rhei run`** evaluates success or failure and performs the state transition.
- **Callbacks** handle side effects of that transition (creating artifacts, spawning tasks, notifying systems).

When `rhei run` is in agent mode:
1. The agent is spawned for the current state.
2. The agent performs work and exits.
3. `rhei run` selects and executes the transition.
4. `on_leave` / `on_enter` callbacks fire as part of that engine-driven transition.

`--no-callbacks` suppresses callbacks but not agent or program spawning. `--no-agent` suppresses agent spawning but not program spawning or callbacks. `--no-program` suppresses program spawning but not agent spawning or callbacks. All three can be combined independently.

### 5.4. Gating States

When a task reaches a gating state (`gating: true`), `rhei run` does not spawn an agent. Instead it logs:

```
Task {id} is in gating state '{state}'. Waiting for human action.
```

The task is skipped and the engine continues with other claimable tasks. When the human transitions the task out of the gating state (via `rhei transition`), the next run pass picks it up.

## 6. Missing Tooling

Tooling — MCP servers and skills — can fail to be available for reasons that
only surface at spawn time: a binary is not on `PATH`, a remote MCP URL is
unreachable, or a skill path does not exist. Rhei distinguishes three failure
classes:

| Failure | When detected | Default behavior |
|---------|---------------|------------------|
| Id referenced in a state but not in the merged registry and not an inline entry | `rhei validate` / settings load | Hard error. Same class as a dangling `model:` or `agent:` reference. |
| The entry resolves but fails the spawn preflight ([§FS-rhei-agents.6.2](rhei-agents.spec.md#62-the-spawn-preflight)): the server's executable or working directory is missing, its URL's host accepts no connection within `startup_timeout`, or a skill path is missing or unreadable | Agent spawn | Depends on the entry's `optional` flag (see below). |
| The MCP server is reached but fails its handshake, or crashes mid-session | During agent execution | The agent surfaces the protocol error; Rhei does not intervene. The failure appears in the agent log. |

An MCP server or skill is **available** for an invocation when its definition
resolved, the agent can attach it, and it passed the spawn preflight. Rhei
never starts an MCP server itself: the agent does, once, when it launches.

### 6.1. Required vs optional entries

Per-state `mcp_servers` and `skills` entries may be declared required (the
default) or `optional: true`. The `defaults` lists in `settings.json` and a
task's entries follow the same rules ([§FS-rhei-task-tooling.5](rhei-task-tooling.spec.md#5-a-required-task-entry-that-fails)).

- **Required (default):** if the entry fails its availability check,
  `rhei run` does not spawn the agent. The engine looks for an
  `mcp_unavailable` or `skill_unavailable` transition from the current state
  in `states.yaml`:
  - If one is declared, it fires with `triggeredBy: 'system'`. The callback
    receives the unavailable ids in `transitionData.unavailable`.
  - Otherwise the task stays in its current state and the engine logs
    `error: required tooling unavailable for task {id} in state '{state}':
    <id1>, <id2>`. `--continue-on-error` behaves the same way it does for
    agent exits: the engine logs and skips the task.
- **Optional (`optional: true`):** if the entry fails, `rhei run` logs a
  warning and spawns the agent with the remaining resolved tooling. The
  prompt's template variables and env vars reflect availability so
  instructions and callbacks can branch. Missing optional skills are always
  non-fatal and emit the same warning regardless of agent support.

An unsupported agent (one whose profile declares no `mcp_flag` /
`mcp_config_flag` for a required MCP entry, or no `skill_flag` for a required
skill entry) is treated identically to an availability failure: required
entries escalate to the `*_unavailable` path; optional entries produce a
warning and are dropped.

See [Transitions Specification](rhei-transitions.spec.md) for declaring
`mcp_unavailable` / `skill_unavailable` transitions and
[States Specification — Template Variables](rhei-states.spec.md#4-template-variables-in-instructions-and-personality)
for `{mcp.<name>.available}` and `{skill.<id>.available}` in prompts.

### 6.2. The Spawn Preflight

Immediately before each spawn, after the effective set is built
([§FS-rhei-task-tooling.3](rhei-task-tooling.spec.md#3-the-effective-set)), `rhei run` checks every entry
in it that has a definition. The checks read the filesystem and open at most
one TCP connection; none of them runs the server.

- **A `command` server** passes when the first element of `command` names an
  executable file. A name with no path separator is looked up on `PATH`: the
  entry's own `env.PATH`, after `${VAR}` expansion, when it declares one, and
  otherwise the `PATH` `rhei run` itself was started with. On Windows the
  lookup also tries the `PATHEXT` extensions. A name with a separator is taken
  relative to the directory the server starts in. That directory is the
  checkout root the agent starts in ([§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables)), unless the entry
  declares `working_directory` and the agent attaches servers with `mcp_flag`.
  In that case the working directory must exist, and the server starts in it;
  a relative one is taken from the checkout root. An `mcp_config_flag` file
  cannot carry `working_directory` ([§FS-rhei-mcp-config-file.2](rhei-mcp-config-file.spec.md#2-a-working-directory-the-file-cannot-carry)), so the
  preflight neither checks it nor resolves against it for such an agent.
- **A `url` server** passes when a TCP connection to the URL's host and port
  completes within `startup_timeout` (default `10s`). The port defaults to
  `80` for `http` and `ws` and to `443` for `https` and `wss`. A URL that names
  no host, or no port and a scheme with no default, fails. The connection is
  closed without a byte sent.
- **A skill** passes when its `path`, after `~` expansion, exists and can be
  read: a directory can be listed, a file opened.

A failure is then handled by the entry's `optional` flag ([§FS-rhei-agents.6.1](rhei-agents.spec.md#61-required-vs-optional-entries)).
Its reason, for example `command 'mcp-postgres' is not on PATH`, is named in
the warning that drops an optional entry. It is also named in the
required-tooling error a blocked spawn logs when no `mcp_unavailable`
transition matches. A transition that matches receives the id alone, in
`transitionData.unavailable`.

Three choices are deliberate:

- **No handshake.** A handshake would start every server twice per spawn,
  once to probe it and once for the agent, and would wait up to
  `startup_timeout` for each. It would also run a server's side effects, such
  as a browser launch or a sign-in, for a probe. A missing binary and an
  unreachable host are the failures an operator can fix before the run. A
  server that is reached but misbehaves is the agent's to report.
- **The definition Rhei holds is what is checked.** An agent that attaches
  servers by id through `mcp_flag` may launch its own registration of that id.
  The preflight still checks Rhei's entry, because that entry is what the plan
  and the state machine named.
- **No probe of `rhei next` or validation.** Availability belongs to the
  machine the agent starts on, at the moment it starts. A plan validated on
  one machine and run on another is judged on the second
  ([§FS-rhei-states.7.3](rhei-states.spec.md#73-runtime-semantics)).

#### 6.2.1. URL Preflight Test Evidence

Tests of URL preflight keep a real loopback listener for successful connections.
For failed connections, the fixture owns a separate, OS-assigned loopback TCP
endpoint, bound but not listening, throughout the probe and its diagnostic
assertions. Another ordinary listener must be unable to bind that endpoint
while the fixture is alive. Binding a listener and dropping it before the probe
does not establish failure: a parallel test can acquire the released port and
make the connection succeed. This is test independence
([§REQ-test-isolation](../requirements/test-isolation.spec.md#req-test-isolation-a-test-writes-only-inside-its-own-directory)) applied to TCP endpoints.

A deterministic regression attempts a competing listener bind while the failure
fixture is alive and checks that the real preflight still fails with
`<host>:<port> accepted no connection within <startup_timeout>`. The fixture
retains ownership through that assertion. This evidence preserves the TCP-only,
no-bytes-sent preflight defined above; it changes no availability rule.

## 7. Timeout Handling

### 7.1. Configuration

Timeout can be set at four levels:

1. **Per-state** — `agent_timeout` field on a state definition:
   ```yaml
   states:
     pending:
       agent_timeout: 30m
   ```

2. **Per-model/agent binding** — `timeout` field in a model profile's `agents` binding:
   ```json
   {
     "models": {
       "impl-fast": {
         "provider": "anthropic",
         "model": "claude-sonnet-4-6",
         "agents": {
           "claude-code": { "timeout": "45m" }
         }
       }
     }
   }
   ```

3. **Per-agent profile** — `timeout` field on an entry in the `agents`
   registry:
   ```json
   {
     "agents": {
       "my-agent": { "command": ["my-agent"], "timeout": "1h" }
     }
   }
   ```

4. **Defaults** — `defaults.agent_timeout` in settings:
   ```json
   { "defaults": { "agent_timeout": "30m" } }
   ```

Resolution: state-level > model-agent binding > agent-profile > settings defaults.

Under `orchestrator` [Completion Authority](#31-completion-authority), a timeout
must resolve to a finite value at some level of the chain; missing timeouts on
orchestrator-driven states are a validation error — raised by validation over
this same chain and this same resolution, not only where the chain is consumed
at spawn time ([§FS-rhei-agents.3.2.2](rhei-agents.spec.md#322-timeout-requirement)). Under `worker` authority
the resolution is optional and the engine does not impose a timeout on manual
work.

A finite timeout here is the **first** of the four levels a unit of neural work
is bounded at, and it bounds one orchestrated round only: it says nothing about
how many rounds there may be ([§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels)). This chain is not
clamped by the machine ceiling of [§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from), which is enumerated to
the two count dimensions and reaches nothing about time.

### 7.2. Duration Format

Durations use a human-readable format: `30s`, `5m`, `1h`, `2h30m`. Supported units:

| Unit | Suffix | Example |
|------|--------|---------|
| Seconds | `s` | `30s` |
| Minutes | `m` | `5m` |
| Hours | `h` | `1h` |

Units can be combined: `1h30m`, `2h15m30s`.

### 7.3. Timeout Behavior

When an agent process exceeds its timeout:

1. `rhei run` sends `SIGTERM` to the agent's **process group**, not to the
   direct child alone, so the agent's own subprocesses — MCP servers, shell
   tools, background jobs — go with it ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)).
2. After a 10-second grace period, if the group has not exited, send `SIGKILL`
   to the group.
3. Log to the task log: `agent timed out after {duration}`.
4. Look for a timeout transition from the current state in the state machine.
5. If a timeout transition exists, fire it (with its `on_leave`/`on_enter` callbacks).
6. If no timeout transition exists, the task remains in its current state and the engine logs a warning.

When snapshot capture is enabled, a timeout may still produce an auto-emitted
transcript for operator inspection, but that snapshot is classified
`completion: timeout` and is not preloadable by authored `snapshot.inherit:`.
See [Snapshots Specification — Compatibility Predicates](rhei-snapshots.spec.md#5-compatibility-predicates).

### 7.4. Timeout Transitions

Timeout transitions are declared in the `transitions` array with the `timeout` field. The existing `timeout` field in the transition schema (see [Transitions Specification](rhei-transitions.spec.md#44-transition-definition)) is used by `rhei run` to determine what to do when an agent times out.

When a task is being worked by an agent and the agent exceeds the state's timeout:

1. The engine kills the agent process.
2. The engine evaluates timeout transitions from the current state.
3. The first matching timeout transition fires.

The `triggeredBy` field on these transitions is set to `'system'`.

Example:

```yaml
states:
  pending:
    description: Task is ready for implementation.
    model: impl-fast
    agent_timeout: 30m

  timed-out:
    description: Agent failed to complete within the time budget.
    gating: true
    instructions: |
      The agent timed out while working on this task. A human must decide:
      - Return to `pending` for another attempt
      - Cancel the task
      - Increase the timeout and retry

transitions:
  - from: pending
    to: timed-out
    description: Agent exceeded the time budget
    timeout: 30m
    on_enter: "cli:bash ./workflow.sh notify-timeout"

  - from: timed-out
    to: pending
    description: Human decided to retry

  - from: timed-out
    to: cancelled
    description: Human decided to abandon after timeout
```

The `timeout` field on the transition and `agent_timeout` on the state serve different roles:

| Field | Where | Purpose |
|-------|-------|---------|
| `agent_timeout` | State definition | How long the engine waits before killing the agent process |
| `timeout` | Transition definition | Which transition fires when a timeout occurs (existing field, now also used by agent mode) |

When `agent_timeout` is set on a state but no transition with `timeout` exists from that state, the agent is killed but the task remains in its current state with a warning logged.

### 7.5. Timeout Callbacks

Timeout transitions support the same `on_leave` and `on_enter` callbacks as any other transition. This enables notification, logging, or cleanup on timeout:

```yaml
transitions:
  - from: pending
    to: timed-out
    description: Agent exceeded time budget
    timeout: 30m
    on_leave: "cli:bash ./workflow.sh save-partial-work"
    on_enter: "cli:bash ./workflow.sh notify-timeout"
```

The callback receives a `TransitionContext` with `triggeredBy: 'system'` and the timeout duration in `transitionData.timeout`.

In serial and parallel runs, `on_leave` retains the timed-out agent's effective identity,
including independent CLI overrides ([§FS-rhei-agents.1.4](rhei-agents.spec.md#14-resolution-order), [§FS-rhei-agents.1.5](rhei-agents.spec.md#15-partial-overrides)).

## 8. Log Capture

All agent stdout and stderr are captured to log files in the `runtime/logs/` directory relative to the workspace or plan root.
Two exceptions: output a descendant writes after the agent itself has exited
and its drain grace has run out is captured best-effort
([§FS-rhei-agent-output-drain.2](rhei-agent-output-drain.spec.md#2-output-written-after-the-exit-is-best-effort)), and output read while storage refuses
the log's write is lost from the log alone, which marks where ([§FS-rhei-agents.8.5](rhei-agents.spec.md#85-a-log-write-that-fails)).

Token and cost accounting is captured separately under `runtime/accounting/`.
Agent logs remain human-readable transcripts; accounting extractors must use
structured usage sources where the agent provides them and must not depend on
parsing the log body for billing facts. [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)

### 8.1. Log File Naming

Every log name is spelled by one grammar:

```text
runtime/logs/task-{task_id}-{state}[-{identity}][-{n}][-attempt{a}].log
```

`{identity}` is the target slug or model of a fanned-out or model-specific
invocation, `{n}` is the **entry number** below, and `{a}` the attempt within
that entry. A number that is `1` is left out, so a state entered once and run
once keeps the plain name, and nothing reads a number back out of a file name.

| Scenario | Log file path |
|----------|---------------|
| Simple state | `runtime/logs/task-{task_id}-{state}.log` |
| Counted-loop state | `runtime/logs/task-{task_id}-{state}-{visit_count}.log` |
| Uncounted state, entry `n` ≥ 2 | `runtime/logs/task-{task_id}-{state}-{n}.log` |
| Model-specific state | `runtime/logs/task-{task_id}-{state}-{model}.log` |
| Both visits and model | `runtime/logs/task-{task_id}-{state}-{model}-{visit_count}.log` |
| Retry within one entry | the name above with `-attempt{a}` appended, `a` counting from 2 |

Which number `{n}` is depends on the state:

- A **counted** state — one for which [§FS-rhei-transitions.4.3](rhei-transitions.spec.md#43-counted-loops) keeps a
  `stateVisits` counter: it declares `visits:`, `execute_on`, or a self-loop —
  uses `{visit_count}`, exactly as before.
- A `poll:` state is uncounted like any other: its poll self-loop writes no
  ledger line, so its re-spawns are attempts within one entry, not entries.
- Every other state is **uncounted**, and uses its entry number: how many times
  the ticket has arrived in that state, recorded or not, so that no stay takes
  an earlier stay's name (agent-grounds/rhei#309). An initial placement and a
  `**State:**` line edited by hand ([§FS-rhei-authoring.7](rhei-authoring.spec.md#7-advancing-task-states-with-rhei-transition)) are arrivals the
  ledger does not record, so the count is every ledger line that lands in the
  state plus each **unrecorded arrival** the ledger reveals: a line that leaves
  the state while the ticket's line before it — none, for its first line — does
  not land there; and the current stay, when the ticket's last line does not
  land in the state, or it has no ledger line yet. It is counted over the same
  two `runtime/state-transitions.log` files the move count of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records) reads, and
  the two counts are summed. Their seam reveals nothing: "the line before" is
  in the same ledger, the run root's first line has one before it when the
  owning root's ledger holds a line of the ticket, and the current stay is
  unrecorded only when neither ledger's last line of the ticket lands in the
  state. A forced transition's metadata row and its
  movement row count as one arrival; a metadata row the reader does not know
  counts as nothing; a missing ledger means entry 1, and an unreadable one is a
  diagnostic. A restart that has not moved the ticket stays on the same entry.
  The entry number is not a frontmatter counter and does not change
  `{visit_count}` ([§FS-rhei-transitions.4.3](rhei-transitions.spec.md#43-counted-loops)).

A fanned-out state puts the number after the identity: `-opus-2`.

`{visit_count}` alone cannot separate one stay in an uncounted state from the
next — it is 1 on every entry — which is why such a state is numbered by its
entries. The attempt suffix is keyed to a **state visit**, which this
specification defines as the span between two consecutive moves of the ticket.
The first spawn of a visit uses the name above without `-attempt`; each further
spawn *within that same visit* is `-attempt2`, `-attempt3`, and so on, applied
to that entry's name (`…-2-attempt2.log`). A fresh entry into a state starts
attempt 1 under its own entry name — it is not a retry of the last one, and
must not be named or narrated as one. Without the suffix a retry would truncate
the one file that says why the attempt before it did not finish, which is the
file both a human and the retrying agent need most; without the entry number a
re-entry would truncate the previous entry's.

A visit's attempt number is read from the spawn record of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records), never inferred
from which log files happen to exist: a log is opened before its subprocess
starts, so its presence proves only that a spawn was attempted. Neither the
attempt nor the entry ever moves forward because a file exists.

**A log is never overwritten.** The spawn creates its log exclusively. If a
file is already at the name it is about to use and no spawn record accounts for
it, the spawn is refused: the file is kept byte for byte, the worker does not
run, and the run prints one of two refusals. When the spawn record at that
name names the file at a `moves` earlier than the current one, the file is an
earlier stay's log, whose name this stay took because the ledger lacks an
arrival:

```text
refusing to spawn: <path> belongs to an earlier stay in '<state>': the spawn record at moves <m> names it, so the ledger misses an arrival in '<state>' and this stay took the same entry number
```

and the remedy line points at the ledger, not at a reset: a `**State:**` line
edited by hand writes no arrival and `rhei transition` does; move that log and
the record, both named, aside and run again. Otherwise — no record at the
name, or one that names another file — the run prints

```text
refusing to spawn: <path> exists and no spawn record accounts for it
```

and, on the line after it, the remedy: move the file away, or run the reset of
[§FS-rhei-reset.5.1](rhei-reset.spec.md#51-offering-reset-as-a-remedy), which names the run's own target and the ticket's rhei and says
that it reaches every ticket in that rhei. A `--parallel` run with workers in
flight notices the move on its own and spawns the visit beside them
([§FS-rhei-run.3.6.2](rhei-run.spec.md#362-a-refused-log-name-during-a-worker-wait)), as a run asleep toward a deadline does on its next read
([§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep)). A spawn whose subprocess never starts —
its command cannot be found or built, or the run is interrupted first — removes
the log it created. A finished worker whose completion record could not be
persisted, a program whose run was killed while it ran, or a worker killed by
anything but its run's death, leaves an unaccounted log to refuse; an agent
killed together with its run does not ([§FS-rhei-agents.8.1.1](rhei-agents.spec.md#811-an-agent-killed-with-its-run)). A failed record write is reported as required by
[§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records); it does not authorize reconstructing a record or advancing
allocation from log names, headers, or exit footers. A record accounts for the path when it is the record this invocation's own name
spells and its `moves` equals the ticket's current move count — the record of
[§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records), trusted exactly as before and never checked against the log's header. A
runtime written before entry numbers existed may hold the unsuffixed record of
an uncounted state at the current `moves`; the same test is applied to that
record, so its retry continues as `-{n}-attempt2`.

Where something names "the log of a visit" — the `Previous log:` line of a
prompt ([§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)), the evidence behind an engine-written result
([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)) — it means the log named by that visit's spawn record, which is
the last thing that actually ran there.

#### 8.1.1. An Agent Killed With Its Run

A run killed outright — `SIGKILL`, the OOM killer, a container stopped after
its grace, a dead session — writes no spawn record, but its evidence accounts
for its agent's log as one **killed attempt** of the visit when the conditions
of [§FS-rhei-evidence.11.1](rhei-evidence.spec.md#111-the-conditions) hold. The spawn site that finds them writes that
attempt's spawn record ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) under the record lock before it
composes the prompt, and allocation goes on as after an interruption: the next
spawn is `-attempt{a+1}`, whose re-spawn note and prompt say the previous
attempt `was killed together with its run`, and the kept log is never touched.
Its cost to the visit is [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)'s. Where those records name the
taken log but do not account for it, the refusal is [§FS-rhei-evidence.11.3](rhei-evidence.spec.md#113-when-the-evidence-does-not-account-for-the-log)'s.

### 8.2. Log Format

Each log file contains:

```
=== rhei agent log v1 ===
agent: cld
family: claude-code
model: impl-fast
provider: anthropic
model_name: claude-sonnet-4-6
task: 3
state: pending
started: 2026-04-20T10:30:00Z
timeout: 30m
plan: /home/user/project/plan.rhei.md
mcp_servers: postgres,grafana?
skills: test-authoring
===

<human-readable agent output and stderr, interleaved; a built-in structured
result envelope is represented by its result text>

=== exit ===
code: 0
duration: 4m23s
ended: 2026-04-20T10:34:23Z
===
```

The header and footer are added by `rhei run`. The `v1` suffix is the log format version — increment it when the header/footer structure changes. The body is the raw, unmodified output of the agent process except that a built-in structured result envelope is represented by its human-readable `result` text, and that a log which lost output carries the gap marker and the incomplete-log note of [§FS-rhei-agents.8.5](rhei-agents.spec.md#85-a-log-write-that-fails), neither of which moves the format version.

An invocation the engine ended early says so in the footer, above `=== exit ===`
and again as a machine-readable flag inside it:

| Ending | Line above `=== exit ===` | Flag inside `=== exit ===` |
| --- | --- | --- |
| Timeout ([§FS-rhei-agents.7.3](rhei-agents.spec.md#73-timeout-behavior)) | `agent timed out after {duration}` | `timed_out: true` |
| Run interrupted ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)) | `agent interrupted by run shutdown after {duration}` | `interrupted: true` |
| Provider limited ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)) | `agent provider-limited until {nextAttemptAt}` | `provider_limited: true` |

A program log (`=== rhei program log v1 ===`) carries the same two lines with
`program` in place of `agent`. Neither flag appears on a normal exit, so a
reader — and a script — can tell an agent that finished from one the engine
stopped without inferring it from the exit code.

An ending the engine decides after the log is closed adds nothing to the
footer: a withheld edge, and a provider unavailability, which the output check
decides ([§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics)). The footer is written, and hashed into the
evidence ([§FS-rhei-evidence.4](rhei-evidence.spec.md#4-the-end-record)), before outputs are checked, so it reads the
plain exit, `code: 0` and no flag; the spawn record carries the verdict.

`family:` is the resolved family of the profile that ran ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)), and is
written **only when it differs from `agent:`** — its absence means the profile
declared no family and is its own, which is why every log written before
families existed reads exactly as it did. It is the line a reader of an
artifact resolves the family from, since a log is read without the registry
that produced it. Adding it does not move the `v1` log format version: a line
whose absence means something is the shape `mcp_servers:` and `skills:` already
have.

Each entry in `mcp_servers:` and `skills:` is the resolved id; an entry
suffixed with `?` was optional and failed its availability check — dropped
before spawn, recorded for diagnostics. A missing line means the invocation
got none of that kind; withheld task entries: [§FS-rhei-task-tooling.7](rhei-task-tooling.spec.md#7-what-a-reader-sees).

### 8.3. Log Directory

`runtime/logs/` is created automatically by `rhei run` if it does not exist. `rhei reset` removes the entire `runtime/` directory, including logs.
A narrowed `rhei reset --rhei` removes the in-scope tickets' logs, spawn
records and session reports (`runtime/reports/task-<ticket-id>-*`) together
([§FS-rhei-reset.2.1](rhei-reset.spec.md#21-narrowed-reset---rhei)). Either reset removes the ledger lines entry numbers are
counted from ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)), so a reset ticket's next entry is entry 1 again and takes
the plain name.

### 8.4. Spawn Records

A log answers *what a worker said*. Two other questions are asked of a finished
spawn — *did a worker actually run in this state* and *is the next spawn a retry
of the same visit* — and neither can be answered from `runtime/logs/`. The log
file is created and its header written before the subprocess starts, so a
`command:` naming a binary that does not exist leaves a complete-looking header
behind; and the log's own name cannot say which visit it belongs to.

A file name spells an **allocation**: the name a spawn was given, by the
grammar of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming), before anything ran. Which entry that is comes from the
ticket's movement history in the transition ledger, never from the file names
on disk; and whether a worker actually ran under that name is the record's to
say, and only the record's.

So `rhei run` writes one **spawn record** per invocation, in
`runtime/spawns/`, named after the invocation exactly as its log is minus the
`-attempt{a}` suffix: `task-{task_id}-{state}[-{identity}][-{n}].json`, so each
entry of an uncounted state has its own record beside its own log. It is written when
the subprocess **ends**, never when it is merely opened, and it is rewritten in
place by each further attempt of the same invocation. It holds:

| Field | Meaning |
|-------|---------|
| `task`, `state` | the invocation this record answers for, spelled out |
| `moves` | how many times the ticket had moved when this spawn started — the visit key of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming) |
| `attempt` | which attempt of that visit this was, counting from 1 |
| `invocation_id` | the exact identity of the process this record last answered for ([§FS-rhei-cost-accounting.3.7](rhei-cost-accounting.spec.md#37-attempt-identity)), a recovered killed attempt's included; absent on an older record, which is matched by `moves` and `attempt` |
| `kind`, `worker` | `agent` or `program`, and the resolved agent id or command |
| `log` | the transcript this spawn wrote |
| `started`, `ended`, `duration`, `code` | when it ran, for how long, and how it exited |
| `ending` | `exited`, `timed out`, `interrupted`, `killed`, `provider_limited`, `provider_unavailable`, or `withheld` — why it stopped or remained in its state |
| `attempt_charged` | whether this invocation consumed the state visit's `attempts:` budget |
| `unavailable` | how many `provider_unavailable` endings this visit has had, charged or not; absent reads as `0` |
| `killed` | how many attempts of this visit were killed together with their run, charged or not: a killed attempt's record raises it by one, every further record carries it forward with `grants`, `unavailable` and `charged`, and a new visit starts it at `0`; absent reads as `0` |
| `grants` | attended grants for this visit: `[{at, os_user, attempts}]`, recording timestamp, operating-system user and the configured budget granted |

**A failed completion-record write is observable.** If creating the record
directory fails, or the shared record transaction returns an error while
locking, reading, staging, writing, or replacing the record, `rhei run` emits
a diagnostic naming the affected task, state, record destination, and underlying
cause. This applies to agent and program completions in serial and parallel
runs, including polling attempts. The failure does not change the subprocess's
outcome, transition selection, or the command's existing exit status: a one-shot
worker whose successful edge reaches a final state still completes even if only
its record write fails. No partial record or inferred attempt, entry, charge,
or grant substitutes for the failed transaction. If the next allocation meets
the unaccounted log, the refusal of [§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming) still applies, even after
the storage fault clears; automatic recovery is not required.

**A killed attempt's record** ([§FS-rhei-agents.8.1.1](rhei-agents.spec.md#811-an-agent-killed-with-its-run)) has the start record's
`attempt` and, as `started`, its `started_at`; `ending: killed` and no `code`;
`ended` when it is written — when rhei learned of the kill, which keeps records
ordered by `ended`; and `duration: unknown`, of which a reader that sums time
takes none ([§FS-rhei-summary.2.2](rhei-summary.spec.md#22-the-steps)). `log` names the kept file. `attempt_charged`
is `false` for the visit's first kill and `true`, with `charged` raised, after
it. An older rhei reads `killed` as an ending without an exit code: no proof of
success, so it numbers and charges the next attempt as usual.

Older spawn records without `grants` read as no grants. Further attempts of
the same visit preserve its grants; a new visit has none. Grant persistence
must write a temporary file and rename it into place while holding the same
record lock used by attempt charging. Both operations re-read the record under
that lock and preserve each other's updates. A concurrent run sees either no
grant or the entire grant, never a partial record or a lost grant
([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)). `rhei reset` removes the grants with `runtime/spawns/`
and refunds no capacity.

The spawn record answers for the visit. Each attempt's inputs and outputs are
its evidence ([§FS-rhei-evidence.3](rhei-evidence.spec.md#3-the-start-record), [§FS-rhei-evidence.4](rhei-evidence.spec.md#4-the-end-record)), written once per
attempt, and no rewrite of the spawn record touches them.

If the prior record contains malformed JSON, it supplies no previous-attempt
proof or grants. A worker that runs without such proof still publishes its
completed charge: under the shared record lock, charging replaces the malformed
contents with its valid record through the same atomic write. The next run
therefore reads the completed attempt and continues its numbering rather than
refusing the completed worker's log as unaccounted. Granting remains strict:
malformed contents cannot authorize a retry grant. Valid records still merge
their current-visit charges and grants under the lock.

A provider-limited record keeps the subprocess's real non-zero `code`, uses
`ending: provider_limited`, and sets `attempt_charged: false`. Its log, timing,
resolved worker identity, and any usage the worker reported remain ordinary
auditable spawn evidence.

A `provider_unavailable` record keeps the subprocess's real exit code — `0` for
`pi`, the non-zero exit for `claude-code` and `codex`, as a `provider_limited`
record already does — and adds `signal`, the family's own give-up text
([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)). Readers check `ending` before `code`, so a
`provider_unavailable` record with code `1` reads correctly. It is written `exited` and charged when the
subprocess ends, and the output check of [§FS-rhei-agents.3.2.1](rhei-agents.spec.md#321-runtime-semantics) rewrites it in
place, as a withheld edge is rewritten; what the rewrite counts and gives back is [§FS-rhei-provider-unavailability.3](rhei-provider-unavailability.spec.md#3-what-a-recognized-ending-costs). The evidence end record and the log footer keep the plain exit ([§FS-rhei-evidence.4](rhei-evidence.spec.md#4-the-end-record)).

The engine changes a successful `exited` record to `ending: withheld` only when
the subprocess exited with code `0`, the invocation met its completion condition,
and the engine withheld its release edge without moving the ticket
([§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits)). The record retains code `0` and the same visit and
invocation identity. This ending cannot turn an unsuccessful invocation into
successful work.

For the pre-spawn completion check ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)), a record proves successful work for
one invocation only when its `task`, canonical `state`, and invocation-specific
filename identify that invocation (or [§FS-rhei-agent-visit-pairing](rhei-agent-visit-pairing.spec.md#fs-rhei-agent-visit-pairing-finished-work-across-an-in-place-target-edit) pairs it with
one), its `moves` equals the ticket's current transition-ledger move count, its
`ending` is `exited` or `withheld`, and its `code` is `0`. A withheld record
supplies proof only for that same visit and invocation; it cannot excuse work
after a later move. Older visits and records ending in failure, timeout, a kill,
interruption, provider limiting, or provider unavailability remain useful
history but are not successful current-visit proof. The existing per-invocation filename keeps fan-out
identities independent; this rule adds no persisted field or format.

`task` and `state` are stored as fields and matched as fields. A reader looking
for "a worker that ran in state `review`" must not match record *file names* by
prefix: state names share prefixes — `agent-review` and `agent-review-fix` ship
in one profile in [§FS-rhei-states.8](rhei-states.spec.md#8-profiles) — and a prefix match would attribute one
state's transcript, worker, and duration to its neighbour.

`runtime/spawns/` is created on demand and, like `runtime/logs/`, is removed by
`rhei reset`.

### 8.5. A Log Write That Fails

A write to the log that fails after the subprocess has started costs the log
alone: the agent keeps its pipes, the run warns once while it happens, the log
marks the gap and notes in its footer that it is incomplete, and the invocation
is judged and recorded by its exit and its outputs as if nothing had failed ([§FS-rhei-agent-log-failure](rhei-agent-log-failure.spec.md#fs-rhei-agent-log-failure-an-agent-log-write-that-fails)).

## 9. Dry-Run Output

`rhei run --dry-run` in agent mode shows what would be spawned without executing:

```
Pass 1: 2 ready, 0 terminal, 5 total.

Would spawn: claude --output-format json -p --model claude-sonnet-4-6 --
  Task app.1: Set up database schema [draft -> pending]
  Agent: claude-code, Model: impl-fast (anthropic/claude-sonnet-4-6), Timeout: 30m
  Log: runtime/logs/task-app.1-pending.log
  Exclusions: checkout=notes/private.md
  Enforcement: composition only; paths remain readable outside Rhei-composed context

Would spawn: gemini --prompt "<prompt...>" --model gemini-3-pro
  Task app.3: Write frontend components [draft -> pending]
  Agent: gemini, Model: impl-alt (google/gemini-3-pro), Timeout: 30m
  Log: runtime/logs/task-app.3-pending.log

Dry run complete - no agents were spawned.
```

The prompt is never printed in full. An agent that carries it in `argv` shows
the `<prompt...>` placeholder where it would sit; an agent that delivers it on
stdin has no prompt on its command line at all, which is why the `claude-code`
line above ends at the separator.
Dry-run output lists normalized exclusions and the same capability-derived
enforcement label as the prompt. For an adapter profile, the displayed command
also contains every repeated denial flag and absolute target before the
separator. Dry run does not ask the wrapper to enforce them.

## 10. `rhei run --no-agent` — Callback-Only Mode

When `--no-agent` is passed, `rhei run` reverts to pre-agent behavior: it advances tasks through the state machine using transition callbacks only, without spawning any agent processes. This is the existing behavior for backward compatibility.

## 11. Related Specifications

- [States Specification](rhei-states.spec.md) — state machine format, `model`/`agent` fields, template variables
- [Program States Specification](rhei-programs.spec.md) — deterministic program execution (the algorithmic complement to agent states)
- [Transitions Specification](rhei-transitions.spec.md) — transition callbacks, timeout transitions, exit-code transitions
- [How Rhei Is Used](rhei-usage.spec.md) — roles, coordination patterns, agent workflows
- [Next Command](rhei-next.spec.md) — `rhei next` behavioral contract
- [Complete Command](rhei-complete.spec.md) — `rhei complete` behavioral contract
- [Install Skills](rhei-install-skills.spec.md) — `rhei install-skills` for agent integration
