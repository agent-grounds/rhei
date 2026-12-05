# Functional spec

Rhei user-visible behavior and requirements live here as grund declarations.
Each textual spec file keeps the repo's `.spec.md` suffix convention and declares
one `FS-<slug>` ID at its H1.

| ID | Subject |
|---|---|
| [§FS-rhei-language-reference](rhei-language-reference.spec.md#fs-rhei-language-reference-rhei-language-reference) | Entry point for the complete user-authored Rhei language surface |
| [§FS-rhei-panta](rhei-panta.spec.md#fs-rhei-panta-panta-the-project-root-above-all-rheis) | Panta, the invisible project root above all rheis and tickets |
| [§FS-rhei-plan-language](rhei-plan-language.spec.md#fs-rhei-plan-language-rhei-plan-language-specification) | Rhei plan language grammar and semantics |
| [§FS-rhei-usage](rhei-usage.spec.md#fs-rhei-usage-how-rhei-is-used) | Roles, coordination patterns, and agent workflows |
| [§FS-rhei-authoring](rhei-authoring.spec.md#fs-rhei-authoring-rhei-plan-language-usage-guide) | Practical plan authoring guide |
| [§FS-rhei-shape](rhei-shape.spec.md#fs-rhei-shape-state-task-subtask-rhei-or-prose) | Which construct a unit of work becomes: state, task, subtask, rhei, or body prose |
| [§FS-rhei-states](rhei-states.spec.md#fs-rhei-states-rhei-states-specification) | State machine format and default states |
| [§FS-rhei-transitions](rhei-transitions.spec.md#fs-rhei-transitions-rhei-transitions-specification) | Transition system, callbacks, and YAML schema |
| [§FS-rhei-callbacks](rhei-callbacks.spec.md#fs-rhei-callbacks-transition-callback-examples) | Transition callback examples |
| [§FS-rhei-agents](rhei-agents.spec.md#fs-rhei-agents-rhei-agents-specification) | Agent configuration, execution, and timeout behavior |
| [§FS-rhei-executable-environment](rhei-executable-environment.spec.md#fs-rhei-executable-environment-running-rhei-executable-environment) | The running Rhei executable identity and command lookup inherited by agents and programs |
| [§FS-rhei-provider-refusal-rationale](rhei-provider-refusal-rationale.spec.md#fs-rhei-provider-refusal-rationale-why-provider-refusal-recognition-is-closed) | Explanation and examples for closed provider-refusal recognition |
| [§FS-rhei-provider-unavailability](rhei-provider-unavailability.spec.md#fs-rhei-provider-unavailability-recognizing-a-provider-outage-from-an-agents-own-stream) | How a `pi` or Claude Code session giving up on an unreachable provider, or a Codex session turned away by a model at capacity, is recognized from its own stream, and what that ending costs |
| [§FS-rhei-configuration-fallbacks](rhei-configuration-fallbacks.spec.md#fs-rhei-configuration-fallbacks-codex-configuration-fallbacks) | When a Codex worker's output reports a configuration fallback, and where Rhei shows it |
| [§FS-rhei-agent-visit-pairing](rhei-agent-visit-pairing.spec.md#fs-rhei-agent-visit-pairing-finished-work-across-an-in-place-target-edit) | Finished agent work kept across an in-place target edit: orphaned spawn records and their pairing |
| [§FS-rhei-agent-output-drain](rhei-agent-output-drain.spec.md#fs-rhei-agent-output-drain-agent-output-at-exit) | How much of an agent's output is read at its exit: all of it written before, a descendant's later output best-effort |
| [§FS-rhei-agent-log-failure](rhei-agent-log-failure.spec.md#fs-rhei-agent-log-failure-an-agent-log-write-that-fails) | A write to an agent's log that fails after the spawn: the pipes stay open, one warning, a gap marker and an incomplete-log note, and the outcome judged as usual |
| [§FS-rhei-mcp-config-file](rhei-mcp-config-file.spec.md#fs-rhei-mcp-config-file-the-mcp-config-file-an-agent-is-handed) | The MCP config file an `mcp_config_flag` agent is handed: each registry entry in the agent's schema |
| [§FS-rhei-task-tooling](rhei-task-tooling.spec.md#fs-rhei-task-tooling-tooling-one-task-needs) | MCP servers and skills one task names for its own invocations, and a state that withholds them |
| [§FS-rhei-programs](rhei-programs.spec.md#fs-rhei-programs-rhei-program-states-specification) | Deterministic program states |
| [§FS-rhei-supervision](rhei-supervision.spec.md#fs-rhei-supervision-subtree-supervision-specification) | Subtree supervision: a parent woken at task or state checkpoints of its descendants |
| [§FS-rhei-supervisor-rewrite](rhei-supervisor-rewrite.spec.md#fs-rhei-supervisor-rewrite-rewriting-a-step-nothing-has-acted-on) | A supervising visit rewriting a held step nothing has acted on, and the run putting back what a supervisor may not change |
| [§FS-rhei-memory](rhei-memory.spec.md#fs-rhei-memory-mid-term-memory) | Mid-term memory: how an invocation reads what the project did before it, by a fixed algorithm |
| [§FS-rhei-errors](rhei-errors.spec.md#fs-rhei-errors-cli-errors-and-guidance) | CLI error anatomy, help lines, and copy-paste safety |
| [§FS-rhei-validate](rhei-validate.spec.md#fs-rhei-validate-rhei-validate) | `rhei validate` command behavior |
| [§FS-rhei-migrate](rhei-migrate.spec.md#fs-rhei-migrate-rhei-migrate) | Explicit compatibility migrations for authored plans |
| [§FS-rhei-render](rhei-render.spec.md#fs-rhei-render-rhei-render) | `rhei render` command behavior |
| [§FS-rhei-schedule](rhei-schedule.spec.md#fs-rhei-schedule-rhei-schedule) | `rhei schedule`: the whole schedule a plan would run, projected read-only under an assumed outcome policy |
| [§FS-rhei-states-cmd](rhei-states-cmd.spec.md#fs-rhei-states-cmd-rhei-states) | `rhei states` command behavior |
| [§FS-rhei-run](rhei-run.spec.md#fs-rhei-run-rhei-run) | `rhei run` command behavior |
| [§FS-rhei-inflight-refill](rhei-inflight-refill.spec.md#fs-rhei-inflight-refill-refilling-a-free-slot-while-workers-run) | How a free `--parallel` slot takes work made ready while other workers run |
| [§FS-rhei-run-report](rhei-run-report.spec.md#fs-rhei-run-report-per-run-report) | Durable per-run Markdown report and dashboard affordance |
| [§FS-rhei-session-reports](rhei-session-reports.spec.md#fs-rhei-session-reports-per-session-reports) | Readable Markdown report rendered from each agent session log |
| [§FS-rhei-metrics](rhei-metrics.spec.md#fs-rhei-metrics-declared-metrics) | Declared metrics: iteration-bound measurement records and their presentation |
| [§FS-rhei-run-tui](rhei-run-tui.spec.md#fs-rhei-run-tui-rhei-run-tui-and-run-event-journal) | `rhei run` TUI and transition journal |
| [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting) | Agent token/cost accounting and visualization |
| [§FS-rhei-budgets](rhei-budgets.spec.md#fs-rhei-budgets-bounded-ticket-travel-project-invocations-and-a-days-spend) | Bounded ticket travel and project invocations: resolution, the machine ceiling, the account, and the halt |
| [§FS-rhei-summary](rhei-summary.spec.md#fs-rhei-summary-rhei-summary) | `rhei summary`: a pull-request-ready Markdown account of a run |
| [§FS-rhei-evidence](rhei-evidence.spec.md#fs-rhei-evidence-per-invocation-evidence) | Per-invocation evidence: what each process a run started was given and produced, and the run manifest over it |
| [§FS-rhei-verify](rhei-verify.spec.md#fs-rhei-verify-rhei-verify) | `rhei verify`: check a workspace or an archive against its run manifests |
| [§FS-rhei-archive](rhei-archive.spec.md#fs-rhei-archive-rhei-archive) | `rhei archive`: pack one run's evidence into a file verified away from its workspace |
| [§FS-rhei-next](rhei-next.spec.md#fs-rhei-next-rhei-next) | `rhei next` command behavior |
| [§FS-rhei-transition-cmd](rhei-transition-cmd.spec.md#fs-rhei-transition-cmd-rhei-transition) | `rhei transition` command behavior |
| [§FS-rhei-gate-brief](rhei-gate-brief.spec.md#fs-rhei-gate-brief-gate-briefs) | Gate briefs: what a gating state shows and asks, the request and answer files, and routes |
| [§FS-rhei-gate-cmd](rhei-gate-cmd.spec.md#fs-rhei-gate-cmd-rhei-gate) | `rhei gate` command behavior: show, answer, list, and schema |
| [§FS-rhei-recover](rhei-recover.spec.md#fs-rhei-recover-rhei-recover) | Explicit recovery of an interrupted operator-forced transition |
| [§FS-rhei-retry](rhei-retry.spec.md#fs-rhei-retry-rhei-retry) | Grant an exhausted current visit another attempt budget without moving it |
| [§FS-rhei-complete](rhei-complete.spec.md#fs-rhei-complete-rhei-complete) | `rhei complete` command behavior |
| [§FS-rhei-release](rhei-release.spec.md#fs-rhei-release-rhei-release) | `rhei release` command behavior |
| [§FS-rhei-remove](rhei-remove.spec.md#fs-rhei-remove-rhei-remove) | `rhei remove` command behavior: taking back an untouched ticket and retiring its id |
| [§FS-rhei-reset](rhei-reset.spec.md#fs-rhei-reset-rhei-reset) | `rhei reset` command behavior |
| [§FS-rhei-seal](rhei-seal.spec.md#fs-rhei-seal-rhei-seal-and-the-run-input-seal) | `rhei seal` and the run-input seal a `--strict-inputs` run checks |
| [§FS-rhei-list](rhei-list.spec.md#fs-rhei-list-rhei-list) | `rhei list` command behavior |
| [§FS-rhei-show](rhei-show.spec.md#fs-rhei-show-rhei-show) | `rhei show` command behavior |
| [§FS-rhei-note](rhei-note.spec.md#fs-rhei-note-rhei-note) | `rhei note`: one fact left for whoever works next in this project |
| [§FS-rhei-viz](rhei-viz.spec.md#fs-rhei-viz-flow-visualization) | Flow visualization: the primary plan/machine visualization surface |
| [§FS-rhei-templates](rhei-templates.spec.md#fs-rhei-templates-rhei-templates-specification) | Rhei template format and instantiation behavior |
| [§FS-rhei-library](rhei-library.spec.md#fs-rhei-library-composition-by-graph-union) | Composing two rheis by graph union: `--into`, `includes:`, the union rules, and placement |
| [§FS-rhei-snapshots](rhei-snapshots.spec.md#fs-rhei-snapshots-rhei-session-snapshots-specification) | Session snapshot/inheritance model, storage, runtime, and per-agent integration |
| [§FS-rhei-snapshot-operations](rhei-snapshot-operations.spec.md#fs-rhei-snapshot-operations-rhei-snapshot-operations-specification) | Snapshot CLI, run override, settings, redaction, and rollout |
| [§FS-rhei-completions](rhei-completions.spec.md#fs-rhei-completions-rhei-completion-ux-specification) | Shell completion UX |
| [§FS-rhei-install-skills](rhei-install-skills.spec.md#fs-rhei-install-skills-rhei-install-skills) | `rhei install-skills` command behavior |
| [§FS-rhei-version](rhei-version.spec.md#fs-rhei-version-rhei-version) | `rhei version` command behavior |
| [§FS-rhei-distribution](rhei-distribution.spec.md#fs-rhei-distribution-rhei-distribution-and-release-process) | Distribution targets and release process |
| [§FS-rhei-state-machine-writer](rhei-state-machine-writer.spec.md#fs-rhei-state-machine-writer-rhei-state-machine-writer) | State machine writer guidance |
| [§FS-rhei-init](rhei-init.spec.md#fs-rhei-init-rhei-init) | `rhei init` |
| [§FS-rhei-new](rhei-new.spec.md#fs-rhei-new-rhei-new) | `rhei new` |
| [§FS-rhei-run-headless](rhei-run-headless.spec.md#fs-rhei-run-headless-detached-runs) | Detached Runs |
| [§FS-rhei-run-json](rhei-run-json.spec.md#fs-rhei-run-json-rhei-run---json) | `rhei run --json` |
| [§FS-rhei-viz-ux](rhei-viz-ux.spec.md#fs-rhei-viz-ux-console-first-visualization-ux) | Console-First Visualization UX |

This index is navigational. Normative citations should target the specific
declaration ID rather than this file.

Supporting product documents:

- [Project purpose](../grund.md) [§GND-rhei-purpose](../grund.md#gnd-rhei-purpose-governed-agent-work)
- [Goals](../goals.md)
- [Requirements](../requirements/README.md) [§REQ-cross-platform](../requirements/cross-platform.md#req-cross-platform-one-tool-on-linux-macos-and-windows)
- [Roadmap](../roadmap.md) [§RM-rhei-roadmap](../roadmap.md#rm-rhei-roadmap-roadmap)
- [Comparison](comparison.md)
- [Rhei vs. beads](rhei-vs-beads.md)
- [Tab completions setup](tab-completions.md)
- [PM review notes](pm-review-2026-04-22.md)
