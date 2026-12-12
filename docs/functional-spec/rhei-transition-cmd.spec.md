# FS-rhei-transition-cmd: `rhei transition`

Atomically advance a task's state using compare-and-swap semantics. `rhei
transition` is the coordination primitive for manual workers and concurrent
agents: only the caller whose expected `--from` matches the task's actual
current state wins the race. Ordinary transitions are validated against the
active state machine before any write; [§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery) defines the one attended operator
exception for a missing edge.

## 1. Usage

```bash
rhei transition <TICKET_ID> --from <STATE> --to <STATE>
rhei transition <TICKET_ID> --from <STATE> --to <STATE> --result <MESSAGE>
rhei transition <RHEI_PLAN> --task <TASK_ID> --from <STATE> --to <STATE>
rhei transition <RHEI_PLAN> --task <TASK_ID> --from <STATE> --to <STATE> \
  --force --reason <WHY>
```

The positional slot is a *ticket or plan*, on the shared rule every
single-ticket command follows ([§FS-rhei-usage.2](rhei-usage.spec.md#2-coordination-through-the-state-machine)): an argument naming an
existing path is the plan, an id-shaped argument naming no path is the ticket.
The ticket must be named one way or the other.

## 2. Options

| Flag             | Required | Default | Description                                                                 |
|------------------|----------|---------|-----------------------------------------------------------------------------|
| `--task <ID>`    | Unless named positionally | | Ticket identifier: project-qualified (`auth.1`) or rhei-local (`1`). See [§FS-rhei-transition-cmd.2.1](rhei-transition-cmd.spec.md#21-ticket-targets). |
| `--from <STATE>` | Yes      |         | Expected current state (compare-and-swap guard)                             |
| `--to <STATE>`   | Yes      |         | Target state                                                                |
| `--result <MSG>` | Only when `--to` is a `final: true` state and the ticket has no result yet | | Result message appended to `runtime/results/<task-id>.md`. See [§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry). |
| `--supervisor <TASK_ID>` | No |  | The move's nearest in-scope supervising ancestor. Suppresses the checkpoint the move would otherwise deliver to it. |
| `--no-callbacks` | No       | false   | Skip execution of `on_leave` / `on_enter` callbacks registered on the edge  |
| `--force`        | No       | false   | Attended operator recovery across an edge the active machine does not declare ([§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)) |
| `--reason <WHY>` | With `--force` | | Fresh non-whitespace explanation recorded in the exceptional audit row |
| `--release-subtree` | When a supervising self-loop has pending checkpoints | false | Explicitly release the subtree and discard the unread checkpoints |

`--release-subtree` is accepted only on an explicit supervising self-loop,
including one with no pending checkpoints, where it adds no requirement or
effect. It is refused on every other edge and with `--force`. This flag does
not guard the engine's own release or withheld-edge handling
([§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits)).

A plain manual supervising self-loop with pending checkpoints is refused
before any mutation: plan bytes, supervision state, result files and the move
ledger remain unchanged. The refusal names the release consequence, the
unread checkpoint count and every checkpoint's task/from/to; it gives both
`rhei retry <ID>` to keep the hold and the explicit
`rhei transition <ID> --from <state> --to <state> --release-subtree` command.
With no pending checkpoints the plain self-loop still succeeds.

`--result` is accepted on any transition, not only terminal ones: a message
passed on a non-terminal hop is appended to the same result file and creates it
if absent, which is one of the two ways the terminal-result obligation can
already be satisfied by the time the ticket reaches a `final: true` state. A
`--result` whose message is empty or whitespace-only is rejected — an empty
result is the exact thing [§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry) refuses, and accepting the flag while ignoring
its value would hide that.

`--supervisor` grants no authority. The hold a supervisor places on its subtree
is a dispatch-and-claim hold
([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)), so the move
lands on a held descendant with or without the flag; its one effect is that the
checkpoint the move would otherwise deliver to the named supervisor is not
recorded ([§FS-rhei-supervision.2.1](rhei-supervision.spec.md#21-checkpoint-events)),
so a supervisor acting on its own held descendant is not woken by its own doing.
The value is an ordinary ticket target ([§FS-rhei-transition-cmd.2.1](rhei-transition-cmd.spec.md#21-ticket-targets)), so a value naming no task is
rejected before anything is applied. Every value that resolves to a real task
must equal the transitioning task's nearest in-scope supervising ancestor under
the scope-first ownership rule
([§FS-rhei-supervision.2.2](rhei-supervision.spec.md#22-nearest-in-scope-supervising-ancestor)).
The owner is selected before its event filter is considered: a nearer
`child-*` ancestor outside the moving task's scope is skipped, while an
in-scope ancestor remains the owner even when this particular move would not
emit a checkpoint.

A different real task is refused non-zero. The diagnostic identifies the
moving task, the supplied supervisor, and the expected ancestor, and tells the
caller to pass the expected id or omit the flag when the move is not that
supervisor's own. When the moving task has no in-scope supervising ancestor,
any resolved explicit value is refused; the diagnostic identifies the moving
task and supplied value, explains that there is no such ancestor, and tells the
caller to omit the flag. Neither refusal changes the plan or creates a result,
ledger entry, checkpoint, or other transition effect. Correct explicit values,
including rhei-local and project-qualified spellings of them, retain the
checkpoint suppression above; an omitted value retains ordinary checkpoint
delivery. The flag confers no authority and does not alter existing
dispatch-and-claim holds or in-flight suppression.

State values passed to `--from` and `--to` follow the state-value rendering rules in the [main spec](rhei-plan-language.spec.md#32-state-validity): bare for names that match `IDENTIFIER`, backtick-wrapped otherwise.

`--reason` without `--force` is refused. `--force` with `--supervisor` is
refused because an operator recovery must deliver its ordinary supervision
checkpoint. `--force --no-callbacks` is refused with `a forced recovery runs no
callbacks; drop --no-callbacks`: the force path has no edge callbacks, so an
accepted no-op flag would conceal rather than select behavior.

### 2.1. Ticket Targets

The ticket target — positional or `--task` — accepts either the
project-qualified ticket id (`auth.1`, numbers or names in either segment) or a
rhei-local shorthand (`1`). A shorthand resolves
only when exactly one rhei in the project contains that ticket; when more than
one does, the error names the qualified candidates. Output, the result file,
and the ledger entry always use the qualified id regardless of how the target
was written ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)).

`rhei transition` takes no `--rhei` flag: the explicit ticket target already
names the scope. The rewrite is routed to the file of the rhei that owns the
ticket, under that rhei's own rhei-local heading ([§FS-rhei-panta.6.1](rhei-panta.spec.md#61-readiness-and-rhei-next)).

## 3. Behavior

Without `--force`, the numbered sequence below is unchanged. With `--force`,
the command performs flag validation, load, task/target existence, profile
legality, and declared-versus-missing edge classification as read-only
preflight before step 3; a stable refusal therefore never prompts. It then
collects the [§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery) confirmation, acquires the run locks and root guards followed
by the step-3 file locks, and resumes at step 4. Under those locks it re-reads
compare-and-swap and every mutable guard before computing any effect.

1. Load the state machine and plan (single-file or directory workspace). Validate.
2. Locate the task by id. Fail if it does not exist. Task lookup and state
   rewriting recognize every parser-accepted node heading, including its
   whitespace variants, under
   [§FS-rhei-plan-language.2.4](rhei-plan-language.spec.md#24-node-headings).
   Preserve the raw headings and neighbouring task content. Terminal
   finalization places the result block in the target's own body under
   [§FS-rhei-plan-language.3.8](rhei-plan-language.spec.md#38-result-block-consistency).
3. Acquire the canonical sibling sidecar for the plan file (single-file plan)
   or task file that contains the task (directory workspace), following the
   shared writer protocol in
   [§AR-agent-orchestrator-workflow.3.3.1](../architecture/agent-orchestrator-workflow.spec.md#331-stable-writer-exclusion).
   The sidecar is the sole writer lock; the replaceable plan destination stays
   unlocked. Hold the sidecar through callbacks, replacement, ledger and result
   writes, terminal finalization, success, or restoration. Where the edge or
   the machine declares a `callback_timeout`, every callback runs under it, so
   the hold is bounded by the callback runs times that bound (plus, for each
   run that expires, the short drain window and, on Linux and macOS, the
   10-second grace) ([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)).
4. Re-read the task's current state from the current destination pathname under
   the sidecar. If it does not equal `--from`, fail with a compare-and-swap
   conflict error and print the actual current state.
5. If `--supervisor` was supplied and resolved, validate under the lock that it
   equals the re-read task's nearest in-scope supervising ancestor as defined
   in [§FS-rhei-transition-cmd.2](rhei-transition-cmd.spec.md#2-options). Refuse a mismatch or the absence of such an ancestor with the [§FS-rhei-transition-cmd.2](rhei-transition-cmd.spec.md#2-options)
   diagnostic. A stale `--from` therefore retains precedence over this check.
   Once compare-and-swap succeeds, supervisor validation precedes target-profile,
   edge and condition evaluation, callbacks and redirects, artifact checks,
   transition-metadata preparation, and every state, result, ledger, or
   checkpoint effect. `--no-callbacks` does not bypass it.
6. Without `--force`, refuse when `--from` is a gate whose brief asks an
   authored required question ([§FS-rhei-transition-cmd.3.5](rhei-transition-cmd.spec.md#35-gates-with-a-brief)).
   Validate that a declared transition exists from `--from` to `--to` in the
   active state machine. Without `--force`, reject if the edge is unlisted.
   With `--force`, classify the edge and route only a genuinely missing edge to
   [§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery); a declared edge never enters the exceptional path. Then evaluate the
   selected edge's `condition:`, if it declares one, and reject when it is
   unmet, naming which transitions from `--from` *are* currently applicable.
   *Selected* means the **first declared exact** edge from `--from` to `--to`,
   and a wildcard-source edge to `--to` only where the pair declares no exact
   edge at all: this command names a state pair and carries no rule identity, so
   where several rules share the pair that one governs and the rest are not
   reached
   ([§FS-rhei-transitions.4.4](rhei-transitions.spec.md#44-transition-definition)).
   Declaration order therefore decides only among the pair's exact edges: an
   applicable wildcard edge declared ahead of the refused exact one is not what
   governed.
   The applicable list is what a move could reach *instead*, so it never repeats
   the target just refused; where another rule for that same pair is applicable,
   the refusal says which edge governs, so the reason and the list cannot read as
   contradicting each other.
7. Apply the descendants-first guard ([§FS-rhei-transition-cmd.3.1](rhei-transition-cmd.spec.md#31-descendants-first-on-terminal-entry)). Reject before any callback runs
   when `--to` is a `final: true` state and the task still has a non-terminal
   descendant. The guard runs after the edge is confirmed declared and
   currently applicable, so a move the machine never offered — unlisted or
   condition-blocked — is reported as such rather than as an open subtree: a
   user is not sent to finish descendants for a move that was never available.
8. After all preceding guards accept the attempt, allocate its transient
   callback firing identity immediately before executing `on_leave`. Execute
   `on_leave` on the source state, if any, unless `--no-callbacks` is set. All
   callbacks for the attempt share the identity and see its central-ledger
   status as pending ([§FS-rhei-transitions.1.2](rhei-transitions.spec.md#12-firing-identity-and-callback-time-visibility)).
   The callback runs under its edge's resolved `callback_timeout`, and one
   that exceeds it rejects the transition ([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)).
9. Verify that every required `outputs:` artifact declared on the source state
   exists (see [Plan Language Specification — State Artifact
   Contracts](rhei-plan-language.spec.md#310-state-artifact-contracts)). Missing
   outputs abort the transition before the state write. This check is skipped
   when the effective target is the `cancelled` state: cancellation abandons the
   work, so the source state's artifact contract is moot. Nothing else on the
   path changes — step 7's descendants-first guard, step 11's target inputs, step
   12's terminal-result obligation, and the callbacks all still apply, so a
   cancel into `cancelled` still needs `--result` or a result on disk.
10. When the effective target is `final: true` and is not the reserved
    `cancelled` state, verify every export declared by the task's
    `**Provides:**` as specified in [§FS-rhei-transition-cmd.3.3](rhei-transition-cmd.spec.md#33-declared-exports-on-terminal-entry). Missing or blank exports abort the
    transition before any target-side or persistence effect.
11. Resolve the target state's `inputs:` artifacts. Missing required inputs abort the transition before the state write; optional inputs are resolved but do not block entry.
12. Apply the terminal-result obligation ([§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry)) against the same effective
    target, before the state write: when the target is `final: true`, either
    `runtime/results/<task-id>.md` already has content or `--result` carried a
    message. Neither, and the transition is refused with the plan untouched.
13. Rewrite the task's `**State:**` line to the new state value (with counted-visit suffix when applicable) and write the file atomically (temp file + rename).
    The file keeps its own permissions ([§FS-rhei-transition-cmd.3.6](rhei-transition-cmd.spec.md#36-a-rewrite-keeps-the-files-permissions)).
    Someone reading the file does not fail the write. Windows refuses to
    replace a file another process has open - an editor, `rhei list`, the
    dashboard, a run reading its plan - where Linux and macOS never do. There
    the rename is retried for a bounded time under the held sidecar, and only a
    refusal that outlasts the bound fails the transition, as an I/O error that
    leaves the file as it was
    ([§AR-agent-orchestrator-workflow.3.3.1.1](../architecture/agent-orchestrator-workflow.spec.md#3311-a-replacement-refused-by-an-open-handle)).
14. Execute the `on_enter` callback on the target state, if any, unless `--no-callbacks` is set. The write comes first so the callback observes the plan already in the state it is entering; the callback still sees the attempt's central-ledger status as pending. A callback that fails rolls the write back to the file's previous contents, and the transition fails. When the rollback itself fails, the error says so — the plan file may then be inconsistent.
    The callback runs under its edge's resolved `callback_timeout`, and one that
    exceeds it is a failure like any other: its process tree is stopped, the
    write is rolled back, and no ledger row is appended
    ([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)).
15. Append one state-transition entry to `runtime/state-transitions.log` as
    `<task-id> <from>@<to>`, creating the `runtime/` directory if needed. The
    file is the central, deterministic audit trail for all task state changes.
    Append `--result`, when given, to `runtime/results/<task-id>.md`; when the
    effective target is `final: true`, also perform the terminal finalization
    of [§FS-rhei-complete.3](rhei-complete.spec.md#3-result-file) — ensure the result file, drop `**Assignee:**`, and
    link the result from the task body. That rewrite replaces the task file the
    way step 13 does, under the same held sidecar.
16. Release the sidecar lock.

Steps 10, 12, and 15 are the same code on every verb that can move a task, so a
`rhei transition --result` into a terminal state leaves a ledger line, a result
file, a `> **Result:**` link, and an absent `**Assignee:**` indistinguishable
from the ones `rhei complete` and `rhei run` leave for the same edge.

Outside a terminal entry, `rhei transition` does not add, remove, or modify
the `**Assignee:**` line, with one exception: the self-loop of a supervising
state ([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)). That edge ends a supervisor's visit, so it
ends the claim on that visit too, and the line is dropped exactly as a
terminal entry drops it. Assignment is otherwise owned by `rhei next`;
unassignment is part of the shared terminal finalization above, which
`rhei complete` also runs.

`rhei transition` deliberately does **not** check `**Prior:**` dependencies.
It is the explicit human-initiated primitive, so it is the escape hatch for
the moves the scheduling commands refuse: leaving a gating state
([§FS-rhei-complete.4](rhei-complete.spec.md#4-behavior)), and advancing a ticket ahead of an unsatisfied prior.
`rhei next`, `rhei run`, and `rhei complete` all enforce readiness; a caller
that reaches for `transition` is stating the out-of-order move is intended.
Because the resulting plan then contradicts its own declared dependencies,
`rhei validate` reports it as a warning ([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)) rather than
letting it pass unremarked.

Counted-visit accounting: if the target state declares a `visits` budget and `--to` is a loop-back re-entry, the runtime increments `metadata.tasks.<id>.stateVisits.<target>` and renders the new visit number in `**State:**` using the `-<n>` suffix. See [Transitions Specification — Counted Loops](rhei-transitions.spec.md#43-counted-loops).

All plan-writing verbs that use this path share that identity, acquisition
order, authoritative-read rule, step 13's replacement, and lifetime, so a
reader holding a plan or task file open fails none of them. Metadata is acquired before a
distinct task sidecar, the ledger last, and release is in reverse order;
canonical identity deduplication makes a single-file plan one acquisition.
Configured recovery first releases this stack and then runs as a separate
ordinary transition. `next --peek` and `release --dry-run` remain read-only and
establish no sidecar. Operators upgrading a shared directory must stop older
writers, upgrade every writer, and then resume; live mixed-version writing is
unsupported, and existing sidecars are retained and reused.

### 3.1. Descendants-First on Terminal Entry

A transition into a `final: true` state is rejected while the task has any
non-terminal descendant — child, grandchild, or deeper. The error names the
target state and every open descendant as `Task <id> (<state>)` — the same
shape `rhei next` ([§FS-rhei-next.3.4](rhei-next.spec.md#34-claiming-a-non-leaf-ticket-with---task)) and the run report ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout))
print, so a user moving between the three verbs reads one format. Its guidance
names the commands that reveal and claim the open work rather than only
restating the rule ([§FS-rhei-errors.2](rhei-errors.spec.md#2-copy-paste-safety)).

This guard lives on the **shared transition path**, beside compare-and-swap,
`outputs:`/`inputs:` enforcement, and callbacks. It therefore applies
identically to every verb that can move a task into a terminal state:
`rhei transition`, `rhei complete` ([§FS-rhei-complete.4](rhei-complete.spec.md#4-behavior)), `rhei run`'s
orchestrator-owned auto-advance ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)), and a callback that redirects
an edge with `nextState` ([§FS-rhei-transitions.3.2](rhei-transitions.spec.md#32-callback-trigger-triggeredby-callback)) — a redirect is re-checked
against the effective target, so it cannot smuggle a terminal entry past the
guard. No command holds a private copy of the rule, and no state machine can
opt out of it: a transition `condition:` can *select* a parent's terminal edge
on its subtree with `openDescendants` ([§FS-rhei-supervision.4.1](rhei-supervision.spec.md#41-the-opendescendants-operand)), but
selection is not permission — a machine author has no way to take a terminal
edge past an open descendant. The engine must guard it.

The guard is deliberately **not** symmetric with `**Prior:**` readiness, which
`rhei transition` skips as the human escape hatch ([§FS-rhei-transition-cmd.3](rhei-transition-cmd.spec.md#3-behavior)). The line between the
two is the one `rhei validate` already draws: a terminal parent with an open
descendant is an **error**, an out-of-order prior is a **warning**
([§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior)). `rhei transition` may deliberately produce a warning; it
must never be able to produce an error. A parent that genuinely must finish
ahead of its subtree is finished by finishing or cancelling the subtree first —
`cancelled` is terminal, so an abandoned child satisfies the guard.

`rhei next` is unaffected by this guard because claiming does not advance state
([§FS-rhei-next.3](rhei-next.spec.md#3-default-behavior-claim-mode)); it applies the eligibility rule instead
([§FS-rhei-plan-language.3](rhei-plan-language.spec.md#3-semantic-constraints)).

### 3.2. Terminal Result on Entry

A transition into a `final: true` state is refused unless the ticket has a
non-empty `runtime/results/<task-id>.md` or the caller carried a message on the
move. A forced entry is stricter: that invocation must carry its own fresh,
non-whitespace `--result`; an old result file does not satisfy it. The
obligation belongs to the state, not to the command: it is specified once in
[§FS-rhei-states.3.3](rhei-states.spec.md#33-terminal-result) and enforced here, on the same shared path as
compare-and-swap, the descendants-first guard ([§FS-rhei-transition-cmd.3.1](rhei-transition-cmd.spec.md#31-descendants-first-on-terminal-entry)), and `inputs:` /
`outputs:` resolution.

Consequently `rhei complete`, `rhei transition --result`, `rhei run`'s
orchestrator-owned auto-advance, `rhei run`'s engine-owned failure routes, and
a callback `nextState` redirect all enforce it identically, and the check runs
against the effective target so a redirect cannot smuggle a terminal entry past
it. No command holds a private copy of the rule.

The refusal names the path that was checked and the flag that carries the
message ([§FS-rhei-errors.2](rhei-errors.spec.md#2-copy-paste-safety)):

```text
Error: Task auth.1 cannot enter terminal state 'completed' without a result.
       Expected a non-empty result file at: runtime/results/auth.1.md
  help: a final state records why the ticket ended there. Pass it on the move:
        rhei transition auth.1 --from review --to completed --result "<what happened>"
        (rhei complete auth.1 --result "<what happened>" for the everyday finish),
        or write runtime/results/auth.1.md before the move.
```

### 3.3. Declared Exports on Terminal Entry

The shared transition path enforces the producer obligation of
[§FS-rhei-plan-language.3.12.3](rhei-plan-language.spec.md#3123-producer-completion-obligation). After `on_leave` callbacks settle any redirect, an effective terminal target other
than reserved `cancelled` requires every declared export to contain
non-whitespace text. State `outputs:` run first when applicable. Export checks
then precede target `inputs:`, terminal-result recording, the state write,
`on_enter`, ledger append, and result linking.

The refusal names the task, every missing or blank export, and every path
checked. It leaves state, assignee, result, transition metadata, ledger, and
result link untouched. A later retry after writing the exports traverses the
ordinary edge. Because this is the common executor, `transition`, `complete`,
agent and program exits, callback-only advancement, and redirected edges have
one rule. A terminal state merely named `failed` is ordinary and does not gain
the reserved cancellation waiver.

### 3.4. Live Gate Release into a Visits Budget

After a successful manual release from a `gating: true` state into a state
with a `visits` budget, `rhei transition` emits an advisory on stderr when a
relevant run is active. Activity includes a run on the ticket's owning rhei
or its enclosing Panta project, regardless of whether the command addresses
the member or the project. Use live run-lock/identity evidence: a leftover
lock file or run descriptor alone does not establish activity. A run confined
to an unrelated member does not qualify. Shared project/member locks establish
activity, not selection: use the active run's selected-scope evidence before
treating those locks as relevant to the ticket. Detection remains best-effort
and read-only; unavailable evidence cannot refuse a successful release.

The advisory identifies the ticket and budgeted target and explains that the
live scheduler **may still use its held machine and old visits budget**:
successful validation and gate release do not guarantee that an edited
machine has been adopted. Without evidence of an actual difference it must
not claim that a machine was edited or that a mismatch was detected. It must
not promise a machine frozen for the whole run: successful member admission
can adopt newly resolved machines ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)).

Give actionable recovery: recommend `rhei stop <run>` only with a relevant live
descriptor whose target the existing stop resolver can use, on a platform where
`rhei stop` can signal a run. Lock ownership alone does not establish such a
target. If descriptor publication failed, there is no resolvable descriptor, or
the platform has no `rhei stop`, direct the operator to interrupt the
identified foreground run (Ctrl-C in its terminal), or stop a positively
identified process through existing facilities; never give an unverified pid
or unresolvable id as an executable recovery command. Then release the ticket
with `rhei transition` if it is still gated and start a fresh `rhei run` on the
intended scope, with the intended machine and options, to read the edited budget. Name the
relevant run or execution root so the operator can identify what to stop and
restart. Practical recovery after raising `visits` is to stop the live run
before releasing the gate, rather than spending another visit under a possibly
older budget.

The advisory is conservative: it may accompany a qualifying live release even
when the disk machine was not edited. It is absent without an active relevant
run, on a refused transition, on a move from a non-gating state, and on a move
into a state without a visits budget. It leaves the successful exit status,
ordinary success stdout ([§FS-rhei-transition-cmd.5](rhei-transition-cmd.spec.md#5-output)), callbacks, transition effects, visit
accounting, machine adoption, and strict-input guarantees
([§FS-rhei-seal.8.6](rhei-seal.spec.md#86-admission)) unchanged. Run-side output alone does not satisfy this
transition-command diagnostic.

Verification of descriptor-unavailable recovery covers both standalone and
project runs with descriptor publication obstructed. Raising the fixture's
visits budget must preserve the active run through complete machine publication
([§REQ-cross-platform.4.1](../requirements/cross-platform.md#41-a-reader-waits-for-the-content-not-for-the-file));
gate and visit records left by an exited run do not establish that prerequisite.
The successful release must retain its ordinary stdout and exit status, and its
advisory must give foreground interruption and fresh-run recovery. This does not
extend the advisory to inactive runs or relax strict machine validation.

### 3.5. Gates with a Brief

A gate whose brief asks at least one **authored** required question — a static
question, or one from a valid request file ([§FS-rhei-gate-brief.4](rhei-gate-brief.spec.md#4-the-brief)) — is
answered, not transitioned. `rhei transition --from <gate>` without `--force` is
refused under the lock, after compare-and-swap and before the edge is looked
at, and changes nothing. The refusal names the brief and the command that
answers it ([§FS-rhei-errors.2](rhei-errors.spec.md#2-copy-paste-safety)):

```text
Error: Task agora.1 waits at gate 'human-judgment', which asks 2 required questions.
  help: read the brief with: rhei gate show agora.1
        answer it with: rhei gate answer agora.1 --from human-judgment --answers <file|->
```

The answer takes the same edge through this same path, so nothing a transition
checks is skipped; what the refusal prevents is leaving the gate without the
questions answered and recorded ([§FS-rhei-gate-brief.7](rhei-gate-brief.spec.md#7-recording)).

A gate with no `gate:` block, or whose brief asks only the questions rhei
synthesizes — including the degraded brief of a missing or invalid request
([§FS-rhei-gate-brief.4.2](rhei-gate-brief.spec.md#42-degraded-brief)) — transitions exactly as any other state. `--force`
is unchanged: a declared edge out of the gate still refuses it, and a missing
edge still takes the operator recovery of [§FS-rhei-transition-cmd.6](rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery). The
other verbs are unchanged too: `rhei next`, `rhei complete` and `rhei run` never
leave a gating state, and a `rhei complete` refused at such a gate names the
same two commands ([§FS-rhei-complete.4](rhei-complete.spec.md#4-behavior)). The live dashboard's gate release is a
human transition, so it takes this refusal as well ([§FS-rhei-viz.5.1](rhei-viz.spec.md#51-human-gate-transitions)).

### 3.6. A Rewrite Keeps the File's Permissions

The file a transition writes is the same plan or task file that was there
before it, so it keeps that file's own permissions. A fresh temp file is
private to its owner; the replacement of step 13 takes the permissions of the
file it replaces before the rename. A plan at `644` stays at `644`, a
group-writable `664` stays group-writable, and an executable bit stays set.
The terminal finalization of step 15 replaces the file the same way, and so
does every other plan-writing verb that shares step 13's replacement:
`rhei complete`, the `**Assignee:**` a `rhei next` claim writes, a gate
answer, a release, and the rest.

This matters because nothing else would show the loss. Git does not record a
`644` that became `600`, so `git status` stays clean, and the next reader of a
shared checkout, a service account or a dashboard just gets `Permission
denied`.

Keeping them is best effort, as it is when `rhei new` replaces a plan
([§FS-rhei-new.5.1](rhei-new.spec.md#51-a-create-is-verified-not-assumed)). Where the filesystem refuses to set them, the rewrite still
goes ahead and the file takes what the platform gives it.

## 4. Compare-and-Swap Conflicts

Two agents that race on the same task both specify the same `--from`. The first call to acquire the lock rewrites the state. The second call re-reads under the lock, sees the actual state no longer matches `--from`, and fails non-zero with:

```text
Error: Task <ID> is in state '<actual>', not '<from>'.
       Another transition may have preceded this call.
```

Losers are expected to re-read the plan and either re-select with `rhei next` or retry against the new state.

## 5. Output

An explicitly requested supervising release preserves the existing release
semantics ([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)) and adds this line, with the actual count
and singular/plural spelling:

```text
released the subtree of Task <ID>; dropped <N> unread checkpoint(s)
```

On success:

```text
Task <ID> transitioned: '<from>' -> '<to>'
```

With `--no-callbacks`:

```text
Task <ID> transitioned: '<from>' -> '<to>' (callbacks skipped)
```

When a callback exceeds its `callback_timeout`, the command exits non-zero with
the plan file as it was, no ledger row, and the sidecar released, and the error
names the callback and the bound as authored
([§FS-rhei-transitions.4.10](rhei-transitions.spec.md#410-callback-time-bound)):

```text
Error: on_enter callback '<callback>' failed: exceeded callback_timeout <bound>; its process tree was stopped
Error: on_leave callback '<callback>' rejected the transition: exceeded callback_timeout <bound>; its process tree was stopped
```

## 6. Operator-forced missing-edge recovery

`--force` is available only on an explicit `rhei transition` invocation by a
human operator. It is not expressible in YAML, a callback, `rhei run`, an
environment variable, configuration, persistent grant, or `--yes`; agents are
forbidden to invoke it. Stdin must be a terminal. After every stable preflight
passes, the command prints the exact qualified task id and canonical base-state
hop and requires the operator to type back
`force <task-id> <from> -> <to>`. The prompt is one line,
`Operator <account>: type <hop>`, and it reaches the terminal whole, in a single
write ending in its newline: neither a person nor a driver reading the terminal
can observe the prompt without its hop (agent-grounds/rhei#761). Mismatch, EOF,
or a non-terminal caller refuses. The confirmation is valid for that invocation only; a refusal, race,
or retry requires another invocation and confirmation.

This ceremony is an explicitness and account-attribution boundary, not proof
that a human read it: a same-account agent can drive a pseudo-terminal. Sites
MAY add a separate-principal verifier before the prompt, but none ships and one
is never required. Approval of this command does not authorize an agent to use
it, including to leave a `human-review` or other gating state.

An edge is **declared** when the valid, resolved active machine contains either
an exact rule or an ordinarily matching wildcard for the canonical base source
state. Exact rules take precedence. A condition, exit-code route, visit budget,
or other safeguard can make a declared edge unavailable but cannot make it
missing. A declared and available edge refuses `--force` and tells the operator
to drop it. A declared but blocked edge gives its ordinary diagnostic followed
by `--force does not bypass safeguards on declared edges`. An unknown target,
a target excluded by the resolved profile, or an invalid machine is never
forceable. Exact rules from final source states are invalid under
[§FS-rhei-states.1.3](rhei-states.spec.md#13-validation-rules), so every exit from a final state in a valid machine is a
missing edge and requires this path.

For a genuinely missing edge, every task- or state-owned rule on the ordinary
shared path remains in force: compare-and-swap, source `outputs:` with the
existing cancellation waiver, target `inputs:`, descendants-first final entry,
fresh forced-final result ([§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry)), target/profile legality, the task and
ancestor claim checks below, visit-budget refusal and ordinary visit suffix and
counter update, ordinary `**Prior:**` omission, terminal finalization, and
supervision checkpoint delivery. A forced move from a gating state is allowed.
When a target is terminal, descendants close first. When a source is terminal,
every terminal ancestor must already have been reopened, so the hop cannot
leave a non-terminal descendant beneath a terminal ancestor.

The absent edge carries no `condition:`, callback, redirect, retry policy, or
firing identity. The force path runs no `on_leave` or `on_enter`, allocates no
callback firing id, and its effective destination is literally `--to`.
`--result` on a non-final hop keeps its ordinary append meaning but never
substitutes for the mandatory fresh `--reason`. Leaving a terminal state
removes the task body's result link and preserves the append-only result file;
re-entering a final state appends the required fresh result and restores one
link.

For a basin task, affected owners include its execution root and the immediate
parent project whose `index.panta.md` owns qualified visit/checkpoint metadata.
Derive the same owner set for preparation and replay under [§FS-rhei-recover.2](rhei-recover.spec.md#2-marker-format)
and [§FS-rhei-recover.3](rhei-recover.spec.md#3-recovery-decision), without moving or omitting that metadata.

After stable validation and before asking for confirmation, the command observes
the existing run locks of that same canonical, sorted owner set, including any
basin-parent owner. Observation opens only existing files, creates nothing,
rewrites no ownership, and holds no exclusion while the operator types. Only
observed contention refuses before the prompt; missing locks or uncertain
evidence add no eligibility gate. Actual non-blocking acquisition and locked
revalidation remain after fresh confirmation, so a run starting during typing
can still refuse the move. Project-wide exclusion applies even when the ticket
is outside the run's scheduling scope ([§FS-rhei-run.2.6](rhei-run.spec.md#26-run-lock)).

Both contention refusals identify a verified live run, its known scheduling
scope and the ticket's membership, explain project-wide locking, and give a safe
remedy followed by the complete quoted retry in its invocation context
([§FS-rhei-errors.1.2](rhei-errors.spec.md#12-help)). Scope comes only from that
run's verified complete startup journal prefix: whole project or the resolved
union of repeated `--rhei` selections, using the same evidence and safe stop
rules as [§FS-rhei-transition-cmd.3.4](rhei-transition-cmd.spec.md#34-live-gate-release-into-a-visits-budget).
Incomplete, torn, stale, absent or unreadable scope evidence stays unknown.
Malformed, unsupported, stale or mismatched ownership supplies no invented run
identity, scope, pid or stop action. Another operator holder is identified as
such. Registry observation is read-only and never prunes entries. No owner,
descriptor, registry, journal or recovery-marker format changes are required.

After confirmation, the command acquires each affected owner's run lock
non-blocking with the same contention guidance. It then takes
the exclusive root-access guards of [§FS-rhei-recover.4](rhei-recover.spec.md#4-pending-root-interlock) and the stable metadata,
task, and ledger locks. It refuses while a claim exists on the task, any
descendant, or the nearest in-scope supervising ancestor; claim release is a
separate operator action. Under the locks it re-reads `--from` and revalidates
every mutable guard. A stale source gets the ordinary compare-and-swap error.
Every refusal is non-zero and precedes all effects: plan and metadata bytes,
result, both ledgers, visits, checkpoints, result link, and assignee remain
unchanged.

### 6.1. Durable transaction and audit pair

Once the locked revalidation accepts, the command computes complete before and
after images for the task/metadata/checkpoint/result files and the exact audit
pair, publishes the versioned marker of [§FS-rhei-recover.2](rhei-recover.spec.md#2-marker-format) durably, then
installs after-images. The marker records absence distinctly and covers the
state and assignee rewrite, visits and suffix, supervision checkpoint, result
append, and result-link addition or removal. It also records the original
ledger byte offset and prefix digest. No effect precedes durable marker
publication. Basin transactions use version 2's typed project-metadata image,
including the complete manifest before/after bytes; the single marker and sole
ledger commit witness remain under the basin execution root. Version 1 remains
compatible for root-contained transactions. [§FS-rhei-recover.2](rhei-recover.spec.md#2-marker-format)

Under the central ledger lock, the command appends these two adjacent lines as
one logical record:

```text
<task-id> !force-v1 <base64url(canonical-json)>
<task-id> <from>@<to>
```

The second line is byte-identical to an ordinary movement row. The unpadded
base64url payload is canonical UTF-8 JSON with lexicographically sorted keys,
no insignificant whitespace, decimal integers, and these fields:
`confirmation` (`typed-hop-v1`), `from`, `os_user`, `reason`, `recovery_id`,
`schema_version` (`1`), `task_id`, `timestamp` (RFC 3339 UTC), and `to`.
Forced final entry also has `result_sha256`, the lower-case hexadecimal SHA-256
of the exact UTF-8 `--result` argument before result-file formatting. No
credential, terminal bytes, or permit is recorded.

The command syncs the adjacent pair as one append. That durable, exact pair is
the commit point. It then ensures every after-image is durable and durably
removes the marker. An interruption at any boundary leaves the marker for the
operator-only `rhei recover` path; no ordinary loader resolves it. Recovery
uses the recovery id to make replay idempotent, so there is exactly one pair,
result entry, checkpoint, and visit update. [§FS-rhei-recover](rhei-recover.spec.md#fs-rhei-recover-rhei-recover)

Pair-aware readers validate duplicated task/from/to values and adjacency, skip
unknown `!` metadata rows safely, and expose one movement per valid pair.
Narrowed reset removes both task-keyed lines together and authored-state
reconstruction reads movement rows only. A metadata row without its exact next
movement, or a movement that contradicts its metadata, is corrupt history and
is never presented as a forced hop. `runtime/transitions.log` receives no row:
a manual recovery owns no run slot. [§FS-rhei-complete.3.1](rhei-complete.spec.md#31-state-transition-ledger)

## 7. Relationship to Other Commands

| Command            | What it does                                                                    |
|--------------------|---------------------------------------------------------------------------------|
| `rhei next`        | Claims the next ready task (assigns without transitioning), prints instructions |
| `rhei next --peek` | Read-only: prints the next claimable task without claiming it                   |
| `rhei transition`  | Atomically changes a task's state; `--result` appends to the result file, and carries the message a terminal entry requires ([§FS-rhei-transition-cmd.3.2](rhei-transition-cmd.spec.md#32-terminal-result-on-entry)) |
| `rhei complete`    | Infers the one-hop terminal target and runs the same transition with `--result` |
| `rhei reset`       | Returns each task to the state it was authored in ([§FS-rhei-reset.2.2](rhei-reset.spec.md#22-authored-state)), removes `runtime/`; narrowed with `--rhei <id>` it removes only the in-scope tickets' keyed output ([§FS-rhei-reset.2.1](rhei-reset.spec.md#21-narrowed-reset---rhei)) |

The typical agent loop is: `next` (claim) → work → `transition` (advance as needed) → `complete` (finish, record result, release).

## 8. Related Specifications

- [Plan Language Specification](rhei-plan-language.spec.md) — state-value grammar and validation rules
- [States Specification](rhei-states.spec.md) — state machine format
- [Transitions Specification](rhei-transitions.spec.md) — transition YAML schema, callbacks, and counted-loop accounting
- [Callbacks Specification](rhei-callbacks.spec.md) — `on_leave` / `on_enter` callback examples
- [Next Command](rhei-next.spec.md) — `rhei next` behavioral contract
- [Complete Command](rhei-complete.spec.md) — `rhei complete` behavioral contract
