# FS-rhei-schedule: `rhei schedule`

Project a plan's whole schedule, read-only, under a fixed and written outcome
policy. `rhei run --dry-run` shows the **next pass** and predicts the real run
([§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)); everything after that pass rests on results that have not
happened yet, so the dry run stops there on purpose. `rhei schedule` is the
other question: *if every step went the way the policy says, in what order would
the scheduler run this plan?* Every line it prints is marked `assumed`, and its
exit status says only whether the projection could be made, never whether a run
would succeed. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

Its audience is the author of a plan or template: checking that a supervised
template runs in the order meant, and catching a wrong `**Prior:**` or a
misplaced gate, before any agent is paid for. The `rhei-template-writer` skill
names it where it says to validate and dry-run a laid project.

## 1. Usage and Output

```bash
rhei schedule [<RHEI_PLAN_OR_WORKSPACE>] [--rhei <RHEI_ID>]... [--parallel <N>]
```

The target resolves as for every plan command, walking up from the current
directory when omitted ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)). The global `--state-machine` applies.

| Flag | Default | Description |
|------|---------|-------------|
| `--rhei <RHEI_ID>` | all | Narrow the projection to the named rheis (repeatable), with the same selection as [§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei): the merged graph still decides every prerequisite, and an excluded prior is never projected. |
| `--parallel <N>` | 1 | The concurrency the projection schedules under, counted as [§FS-rhei-run.5.3](rhei-run.spec.md#53-what---parallel-counts) counts it; `0` is unlimited. |

There is no step limit flag. The projection stops after 10,000 scheduling
decisions — each start of an invocation and each ending is one — and says so
([§FS-rhei-schedule.4](rhei-schedule.spec.md#4-stops-and-exit-status)).

The output is plain text on stdout, in this order:

1. **The policy header**, one paragraph beginning `Assumed policy:` that states
   the policy of [§FS-rhei-schedule.2](rhei-schedule.spec.md#2-the-outcome-policy) in words, including which edge an agent
   takes.
2. **Admissions.** Each time the scheduler admits work, one line
   `batch <n> (assumed): ready <ids>; admitted <ids>` names the tickets ready
   together and the ones admitted under `--parallel`, before the steps it
   started. A callback-only advance is not an admission and has no line.
3. **Steps.** One line per invocation, in start order:

   ```text
   <n> (assumed) <kind> <worker> <task-id> <state> visit <v> -> <outcome>[; <notes>]
   ```

   `<kind>` is `agent`, `program` or `callback` (a ticket advanced through its
   transition callback alone). `<worker>` is the agent's name or the program's
   command name. `<outcome>` is the state the ticket's edge leads to, or
   `release` for a supervisor's release edge. The notes say
   `checkpoint holds subtree` where the step's ending wakes a supervisor and
   holds its subtree ([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)), and
   `alongside <ids>` where other invocations are still running when it starts.
4. **The closing line**, beginning `(assumed)`: the number of invocations
   projected, how the projection ended ([§FS-rhei-schedule.4](rhei-schedule.spec.md#4-stops-and-exit-status)), and, when any
   supervisor visit was projected, how many such visits are assumed to append
   and cancel nothing.

For `examples/subtree-supervision` at `--parallel 4` (warnings trimmed):

```text
Assumed policy: supervisors release without steering; an agent's ticket takes
the edge the engine selects on a clean exit; agents and programs leave their
declared outputs and results; programs exit 0; callbacks succeed without
effects; polls succeed on the first attempt; a gate ends the projection.
Completion order is assumed.
batch 1 (assumed): ready ss.1; admitted ss.1
1 (assumed) agent mock ss.1   supervising visit 1 -> release
batch 2 (assumed): ready ss.1.1; admitted ss.1.1
2 (assumed) agent mock ss.1.1 review      visit 1 -> completed; checkpoint holds subtree
batch 3 (assumed): ready ss.1; admitted ss.1
3 (assumed) agent mock ss.1   supervising visit 2 -> release
...
9 (assumed) agent mock ss.1   supervising visit 5 -> completed
(assumed) 9 invocations; complete; no gate reached; 5 supervisor visits assumed to append and cancel nothing
```

## 2. The Outcome Policy

The projection shows **the plan as written, not what a supervisor will make of
it**. Each step's ending is fixed by this policy and by nothing else:

1. **Agents.** An agent makes no `rhei transition` of its own here, so its
   ticket takes the edge the engine selects on a clean exit — the same
   selection `rhei run` makes after an agent exits `0` without moving its ticket.
   Where that selection finds no edge, the projection does not pick one: it
   stops as unsupported and names the ticket and the state.
2. **Supervisors** release and steer nothing: a visit appends no child, cancels
   none and writes no brief that changes the graph. A template whose supervisor
   writes its children at visit 1 therefore projects as one visit and
   completion; the closing line's count of unmodelled supervisor visits is how
   the output says so. The projection writes no supervisor brief
   ([§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)) either: a descendant state that requires one
   as an input stalls, and the stall's explanation says the supervisor's brief
   is not modelled by the projection.
3. **Programs** exit `0`, and the ticket takes the edge the program-exit
   selection chooses for exit `0` ([§FS-rhei-programs.3.2](rhei-programs.spec.md#32-evaluation-order)).
4. **Outputs, exports and results.** Every agent and program is assumed to
   leave its declared outputs, its exports and, where the target is a final
   state, its result. These exist only in the projection, where the run's own
   readiness and completion checks read them beside the files on disk, at the
   paths and visits a run would write them; a state entered again owes its work
   again, as in a run. A required input that nothing in the plan produces stays
   missing and blocks as it would in a run.
5. **Callbacks** succeed and have no effect.
6. **Polls** succeed on their first attempt; no interval is waited. A poll
   whose selected edge is a retry, or whose outcome depends on content the
   policy does not fix, is unsupported rather than guessed.
7. **Gates** end the projection: a ticket already at a gate, or one reaching a
   gate, stops further admission ([§FS-rhei-schedule.4](rhei-schedule.spec.md#4-stops-and-exit-status)).

The projection starts from the plan as it stands: current states, visit and
poll counters, held subtrees and pending checkpoints, claims (which keep
blocking), and the work of a current visit that a run would reuse.

Outside this projection's assurance, and never consulted: admission balances
and budgets, provider availability, log collisions, snapshot viability, and how
long anything takes.

## 3. Shared Scheduling

The projection makes **no scheduling decision of its own**: the ready set, the
`--rhei` scope, the supervision hold and release, non-concurrent claims, the
`--parallel` admission and refill, edge selection and the stall classifier are
the functions `rhei run` calls ([§AR-agent-orchestrator-workflow.3.3.3](../architecture/agent-orchestrator-workflow.spec.md#333-a-schedule-projection-shares-the-pass-decisions)). A
plan the projection orders one way and the run another is a defect in the
sharing, not a difference in policy.

Within that:

1. The projection walks the run's passes ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)). Each pass reads the
   ready set once and, in the run's order, advances every callback-only ticket
   once, runs the ready programs — one after another at `--parallel 1`, in the
   worker pool above it — and admits agent tickets in the scheduler's order, up
   to `--parallel`. Every `all_targets` / `all_models` arm of an admitted ticket
   starts with it and holds its slot until every arm ends. `concurrent: false`
   is honoured by machine source and state, as in a run, and so is the fallback
   to one ticket at a time when every ticket lives in one plan file
   ([§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei)).
2. Simulated endings settle in start order, then declared arm order. In the
   worker pool, after each ending the ready set is recomputed and free slots
   are refilled with programs and agents, so what a real run would start beside
   running work is started beside it here; a callback-only ticket waits for the
   next pass, as it does in a run. Each pass reads the plan as the one before
   it left it.
3. A supervision checkpoint stops new descendants from starting while those
   already running drain; only then does the supervisor's visit start. The
   supervisor's finishing edge applies once its descendants close: completion
   is selected, never synthesized.

## 4. Stops and Exit Status

The projection ends at the first of:

| End | Closing line says | Exit |
|-----|-------------------|------|
| every ticket in scope is terminal | `complete; no gate reached` | `0` |
| a gate is held or reached; admitted work drains first | `stopped at gate: <task-id> [<state>]` | `0` |
| nothing is ready and something is open | the stall, explained ([§FS-rhei-schedule.4.1](rhei-schedule.spec.md#41-stalls)) | `1` |
| an outcome the policy cannot fix ([§FS-rhei-schedule.2](rhei-schedule.spec.md#2-the-outcome-policy)) | `unsupported: <task-id> [<state>]` and why | `1` |
| a scheduling state repeats | `repeated decision state` and the tickets in it | `1` |
| 10,000 scheduling decisions | `stopped after the 10000-decision limit` | `1` |

An unreadable or invalid plan or machine fails as `rhei validate` would, exit
`1`; a usage error is exit `2`. A gate end is a successful projection: it says
where the plan next waits on a person.

### 4.1. Stalls

A stall is explained in the words the dry run and the run report already use
for a halted ticket ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)) — a cancelled prior, a
prerequisite that cannot finish, a spent attempt budget with its `rhei retry`
remedy — never in wording of its own.

## 5. Read-Only

`rhei schedule` starts no agent, program, poll or callback subprocess, takes no
run lock and publishes no run, and writes nothing: no plan markdown, no
`runtime/` artifact, no settings, accounting or budget file. It reserves and
debits nothing ([§FS-rhei-budgets.6.3](rhei-budgets.spec.md#63-what-never-debits)). Two projections of an
unchanged plan print the same text.

## 6. Related Specifications

- [§FS-rhei-run.4](rhei-run.spec.md#4-dry-run) — the one-pass dry run this complements and does not change
- [§FS-rhei-supervision](rhei-supervision.spec.md#fs-rhei-supervision-subtree-supervision-specification) — the barrier the projection walks through
- [§FS-rhei-completions.7](rhei-completions.spec.md#7-command-coverage) — completion of this command's arguments
