# FS-rhei-agent-visit-pairing: Finished Work Across an In-Place Target Edit

An operator may edit an agent state's target between two runs without the
ticket moving: the run that spawned the old target exited, and the next run
reads a plan that names a different identity for the same state. This point
says what the pre-spawn completion check ([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)) does with the
work the old target finished in that visit. It extends the spawn-record trust
rule of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records) and changes neither the record nor its file name.

Work finished in a visit is not undone by an in-place edit of the state's
target, whether or not the new target's file-name slug equals the old one's.
`rhei reset` is the redo.

## 1. Own Names and Orphaned Records

An invocation reads as its own every name its own-record lookup consults, in
the order it tries them — the name its identity spells, and any fallback name
that lookup also trusts for it — not only the name that answered. A spawn record
of the ticket's task and canonical state at the current move count that no
current invocation reads as its own is **orphaned**.

A record on any current invocation's list of own names is never orphaned, so a
current fan-out sibling's record can never answer for another sibling.

## 2. Recordless Invocations

An invocation is **recordless** when it has no spawn record of its own whose
`moves` equals the current move count, whatever that record's ending. An
invocation whose own current-visit record failed, was interrupted, timed out,
was provider-limited, or is still `running` is not recordless: that record
decides for it alone, and no orphan answers for it.

## 3. The Unique Pairing

An orphaned record can stand in for a recordless invocation only when it names
the same `task` and canonical `state` as fields, its `moves` equals the current
move count, and it proves successful work by the test of [§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records).
The pairing is unique: exactly one such orphan and exactly one recordless
invocation. The orphan then answers for that invocation's visit eligibility.

Pairing proves only visit eligibility: the paired invocation's own declared
outputs and required result are still checked under its own identity
([§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition)).

## 4. What a Pairing Prints

`rhei run` says so on standard output, one line per pairing, once at the
pre-spawn decision:

```text
note: task <id> state '<state>': reusing this visit's finished spawn (<record path>) for <target>; to redo it, run `rhei reset <plan> --rhei <rhei>`, which returns every ticket in that rhei to its authored state and deletes their results and logs
```

The command and what it reaches are the text of [§FS-rhei-reset.5.1](rhei-reset.spec.md#51-offering-reset-as-a-remedy), with `<plan>` the
run's own target. The note is about one spawn, and no reset reaches only that.
Re-entering the state is the narrower redo, because it spawns the edited target
and reaches only this ticket, but the note does not name it: re-entry is a new
entry rather than this visit, and it takes a declared edge back or the operator's
forced hop.

## 5. Ambiguity Pairs Nothing

An ambiguous edit — at least one orphan and at least one recordless invocation,
but not exactly one of each, such as two orphans or two recordless invocations —
pairs nothing. The run prints a warning on standard error naming every orphaned
record, and the invocations are spawned.

Spawning does not guarantee that every invocation finishes its body or leaves
application side effects: a sibling's failure may terminate the run and
interrupt it ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)). The current-visit spawn
records distinguish successful work, failure and interruption; the absence of
an application side effect does not prove an invocation was never spawned. Tests
that require a successful sibling before another deliberately fails must
establish that order within their fixture, rather than rely on startup order.

An orphan with no invocation to answer for (a removed fan-out member) or an
invocation with no orphan (an added one) pairs nothing and passes silently.

### 5.1. Ordering Fixture Harness

The failed-own-record scenario establishes that order with fixture reads of
the successful sibling c's current-visit spawn record: d's poll before its
deliberate exit, the startup scheduler's check that c succeeded before d is
dispatched, and the scheduler's snapshot of c's record taken at d's deliberate
exit. Rhei replaces that record by rename, and a reader that overlaps the
replacement may be refused
([§AR-agent-orchestrator-workflow.3.3.1.1](../architecture/agent-orchestrator-workflow.spec.md#3311-a-replacement-refused-by-an-open-handle)).

Startup prerequisites, d's poll for c's success, and the snapshot read use
bounded monotonic waits derived from the e2e binary's one named fixture margin
([§REQ-cross-platform.8](../requirements/cross-platform.md#8-a-margin-outlasts-a-stalled-runner)).
The target-edit machine's agent timeout, the generated settings' default agent
timeout, and every generated agent profile's timeout use that margin too, so
an effective outer timeout does not preempt a healthy delayed startup. The
startup predicates and deliberate one-second ordering delay remain meaningful;
expiry still fails with prerequisite-timeout exit 97 and names the prerequisite.

Each of the three reads retries an access, sharing or lock refusal
(`PermissionError`, or Windows error 5, 32 or 33) within its monotonic bound,
so a transient refusal neither escapes d's process
nor is mistaken for d's deliberate exit: the snapshot is always written after
that exit and holds c's successful record. A refusal that lasts to the bound
ends with the fixture's prerequisite-timeout exit, 97, naming c's record path
and the last refusal; the snapshot read never records a refused read as a
missing record. Unrelated I/O errors propagate without a retry. This binds this
test harness, not the engine's reads.

A deterministic regression injects one recognizable refusal into each of the
three reads of the actual fixtures and still requires the whole scenario above,
and injects a permanent refusal and an unrelated error into each read directly.
Direct expiry coverage uses controlled time rather than waiting a real fixture
margin for each negative case.

Controlled delayed-start coverage stalls d's healthy interpreter for six real
seconds before the scheduler, in both startup orders, without changing clocks
or agent exit policies. Both c and d must actually start and reach their
application side effects; c succeeds before d deliberately exits 1, the exit
snapshot holds c's successful current-visit record, and orphan x stays
successful. On the next invocation only d retries, with a fresh attempt and
log; c's and x's records remain unchanged and no orphan reuse note covers d's
failed own record. A prerequisite timeout or interruption cannot substitute
for d's deliberate failure. Focused coverage checks the generated machine,
default and every profile timeout against the named margin, so fixing the
former five-second wait cannot move the failure to a ten-second outer bound.

## 6. The Legacy First-Visit Branch

The legacy first-visit interpretation of [§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition), which may reuse
pre-populated work without a spawn, applies only while no spawn record of this
task and state, of any identity, exists at the current move count. Such a record
means the state already ran in this visit, so the records decide, by
[§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records) and this point, not the files on disk.

When the actual pre-spawn decision skips an invocation under this first-visit
rule, `rhei run` prints a human-readable note on standard output. It identifies
the qualified task id, canonical state, and the resolved output paths accepted
as that invocation's work, explicitly says that no agent is spawned for it,
and offers `rhei reset` with the runnable command and whole-rhei scope required
by [§FS-rhei-reset.5.1](rhei-reset.spec.md#51-offering-reset-as-a-remedy).
For example, the explanation may say “reusing first-visit outputs (…) for
<target>; no agent spawned; to redo it, run …”. This is an operator explanation,
not a machine-parsed format.

The note is emitted once per skipped invocation in a visit during a run, even
if later passes reconsider it. Readiness predicates, including queries during
a provider wait, emit no note. An invocation that still owes any required
output or terminal result and will spawn must not claim first-visit reuse.
Successful own-record reuse and orphan pairing must not be described as this
recordless first-visit branch; pairing retains its separate note above.

This announcement does not change eligibility: deliberately seeded work,
including a seed written before the first transition into the state, remains
reusable. The same explanation is required when an earlier state on this
ticket or a sibling ticket wrote the shared output. Such a first visit still
skips, including in a run that spawns unrelated work, without rewriting the
accepted files. Re-entry continues to require current-visit proof under
[§FS-rhei-agents.3.2](rhei-agents.spec.md#32-completion-condition).

### 6.1. A Visit Cut Off by a Killed Run

A run killed outright writes no spawn record for the visit it cut off, but its
evidence is that record's stand-in. When the log the invocation's next attempt
is planned under is taken and a start record of a run killed outright names it
(conditions 1 and 2 of [§FS-rhei-evidence.11.1](rhei-evidence.spec.md#111-the-conditions), and the `log_path` half of 4),
the state already ran in this visit, and this branch does not apply, whatever
the killed attempt left at the declared outputs. Those files are that attempt's
partial work, not seeded work. The invocation goes to its spawn site, which
resumes the killed attempt as its next one ([§FS-rhei-agents.8.1.1](rhei-agents.spec.md#811-an-agent-killed-with-its-run)) or refuses
it in the case [§FS-rhei-evidence.11.3](rhei-evidence.spec.md#113-when-the-evidence-does-not-account-for-the-log) names: while anything in the killed
worker's group still runs, the ticket stays and the refusal lists what to stop.
No first-visit note is printed for it.

The evidence is read only while the log is taken, as at the spawn site. When
nothing is at that name, because the log was moved away, or when no such start
record names the taken log, as in a workspace whose spawns predate spawn
records, the branch is as it was. So it is for a killed run no run has finalized yet: until one has,
a reading that writes nothing finds no such start record ([§FS-rhei-evidence.11.1](rhei-evidence.spec.md#111-the-conditions))
and predicts the reuse, while `rhei run` finalizes before it decides
([§FS-rhei-evidence.9.3](rhei-evidence.spec.md#93-a-run-killed-outright)), so the run itself never reuses the killed attempt's
outputs.

## 7. Nothing Persisted

The orphaned record keeps its name, `worker` and `log`, so it still says which
identity did the work, and the pairing writes nothing. This rule adds no
persisted field or format.
