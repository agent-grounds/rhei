# FS-rhei-supervisor-rewrite: Rewriting a Step Nothing Has Acted On

A supervisor steers its subtree with a brief, appended children, cancels and
its own terminal edge ([§FS-rhei-supervision.6](rhei-supervision.spec.md#6-interaction-with-other-features)). This point adds the fifth lever
[§DF-subtree-supervision.3](../decisions/functional/subtree-supervision.md#3-decision) records by amendment: under `rhei run`, a supervising
visit may rewrite, in place, the title and body of a descendant that nothing
had acted on when the visit's attempt spawned. The step keeps its id and its
place in the chain, and its title and body tell the truth afterwards, so the
pre-authored chain `rhei list` and the dashboard show stays true
([§DF-subtree-supervision.2](../decisions/functional/subtree-supervision.md#2-context)).

The permission comes with a check. When a supervising attempt exits and the
plan still loads, the run compares the supervisor's subtree with the snapshot
it took at spawn ([§FS-rhei-run.3.7.1](rhei-run.spec.md#371-the-region)), puts back what a supervisor may not
change, keeps everything else the attempt wrote, and charges the attempt. An
edit that was always forbidden — a rewired `**Prior:**`, a hand-moved
`**State:**`, an edit to a step that already ran, a deleted step — stops
surviving merely because the plan still parses ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)).

No verb is added: a plan stays directly editable and everything but creation,
state and removal stays a file edit ([§FS-rhei-new.6](rhei-new.spec.md#6-what-rhei-new-does-not-do)). A brief stays the way to
narrow or direct a step without re-scoping it ([§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)).

## 1. What a Supervising Visit May Rewrite

A **descendant** here is any task below the supervisor in its region
([§FS-rhei-run.3.7.1](rhei-run.spec.md#371-the-region)); while the supervisor runs every one of them is held
([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)). During an attempt of a supervising state under
`rhei run`, the supervisor may:

- rewrite the title and the body of a descendant that was **untouched** when
  the attempt spawned ([§FS-rhei-supervisor-rewrite.3](rhei-supervisor-rewrite.spec.md#3-untouched-judged-at-spawn)) — every line of its
  section but its guarded lines ([§FS-rhei-supervisor-rewrite.2](rhei-supervisor-rewrite.spec.md#2-the-guarded-lines)), a `**Target:**`
  line included;
- append descendants anywhere under its own task, a rewritten step included,
  as it always could;
- move a descendant with `rhei transition`, which is a recorded move rather
  than an edit ([§FS-rhei-supervisor-rewrite.6](rhei-supervisor-rewrite.spec.md#6-recorded-moves));
- edit its own section, which keeps today's rule ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)). Its own
  section ends at its first child's heading ([§FS-rhei-supervisor-rewrite.4](rhei-supervisor-rewrite.spec.md#4-sections)).

It may not change a guarded line of any descendant, change anything in a
descendant that was not untouched at spawn, or delete a descendant or change
its id. Under `rhei run` such a change is put back
([§FS-rhei-supervisor-rewrite.8](rhei-supervisor-rewrite.spec.md#8-the-put-back)).

## 2. The Guarded Lines

On **every** descendant, untouched or not, these lines belong to the runtime
and the plan's structure, not to the supervisor:

1. the **heading** up to its title: the heading's depth, its node kind and its
   id (`#### Task 1.2:`). The title after the colon is not guarded;
2. the `**State:**` line;
3. the `**Prior:**` line, whether it was changed, added or removed;
4. the `**Assignee:**` line, whether it was changed, added or removed. A claim
   makes its ticket in flight ([§FS-rhei-supervision.3.2](rhei-supervision.spec.md#32-readiness)), so a hand-added
   `**Assignee:**` on a held step would leave it undispatched after the release
   and its supervisor never ready again.

Which lines those are is the parser's answer, not a second reading of the
text: every line of the section's metadata block that the parser reads as that
field once its surrounding whitespace is removed, however many there are
([§FS-rhei-plan-language.2](rhei-plan-language.spec.md#2-grammar-ebnf)). Each field is compared by what the parser makes of it:
the heading by its depth, node kind and id, the `**State:**` by the name its
last line gives ([§FS-rhei-supervisor-rewrite.6](rhei-supervisor-rewrite.spec.md#6-recorded-moves)), the `**Prior:**` by the ids its lines
name together, in any order but each as often as it is named, since the parser
keeps every entry, and the `**Assignee:**` by its value. An indented or
repeated line that changes what the parser reads is a change; spacing that
does not, such as a trailing space, is none.

A `> **Result:**` link goes with the `**State:**` line. On a step untouched at
spawn, a result link that no recorded terminal move wrote is put back together
with the `**State:**` line, and named with it. Validation refuses a result link
on a non-terminal step and a terminal step is never untouched, so such a link
comes only beside a `**State:**` line moved to a terminal state by hand, and
putting that line back alone would leave a plan that does not validate. A recorded
terminal move's link stands ([§FS-rhei-supervisor-rewrite.6](rhei-supervisor-rewrite.spec.md#6-recorded-moves)). On a step with history
the link is part of the section, which is compared whole
([§FS-rhei-supervisor-rewrite.5](rhei-supervisor-rewrite.spec.md#5-what-is-compared)).

## 3. Untouched, Judged at Spawn

A descendant is **untouched** when the evidence half of [§FS-rhei-remove.2](rhei-remove.spec.md#2-untouched),
taken literally, finds nothing: every source that list names, read at both
execution roots, by the one reader `rhei remove` uses, so the run and
`rhei remove` cannot give two answers to one question. Children and dependents
block a removal ([§FS-rhei-remove.3.2](rhei-remove.spec.md#32-children-and-node-kinds)) but are not evidence, so a step that
others wait on is still untouched. Evidence that cannot be read counts as
touched, and a step in a terminal state is never untouched.

The run asks once per descendant **when each attempt of the visit spawns**,
beside the region snapshot ([§FS-rhei-run.3.7.1](rhei-run.spec.md#371-the-region)), and holds the verdicts for
the life of the slot as it holds the snapshot. Nothing beneath a supervisor
runs while it does ([§FS-rhei-supervision.3.1](rhei-supervision.spec.md#31-the-rule)), so during the attempt the only
acts on a descendant are the supervisor's own briefs and moves; judged at
spawn, they cannot take back a rewrite the same attempt makes. A retry is a
spawn of its own and asks again.

The definition is literal, and it has one cost. A machine that declares the
brief as a `{task_id}` input makes a step briefed at an earlier visit, or by an
earlier attempt, touched even though it has not run: its brief still steers it
and may be overwritten at any time ([§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)), but its section
can no longer be rewritten.

## 4. Sections

A descendant's **section** is its node heading and the lines under it, up to
the next node heading at any depth or the end of the supervisor's region. A
node heading is every line the parser reads as one ([§FS-rhei-plan-language.2](rhei-plan-language.spec.md#2-grammar-ebnf)): once
its surrounding whitespace is removed, three to six `#`, the node kind and the
id with its colon, separated by any whitespace, so an indented heading or one
with a tab in it starts a section exactly as it starts a node. A copy of a
heading line in a fenced block or a frontmatter value is not one
([§FS-rhei-plan-language.2.1](rhei-plan-language.spec.md#21-fenced-code-blocks)). A child's section is its own, judged on its own.

Sections are matched by **id**, not by position or title. An id in the plan at
exit and not at spawn is an appended descendant, with nothing to compare. Lines
are compared as the region reader reads them, ignoring line endings and a
leading byte-order mark ([§REQ-cross-platform.9](../requirements/cross-platform.md#9-an-authored-file-reads-the-same-whatever-editor-saved-it)). The blank lines at the end of a
section are not compared, and a put-back leaves them as the visit left them:
the blank line in front of a heading belongs to the section above it only by
position, so a descendant appended after a step, the usual blank line before
its heading included, changes nothing of that step.

The supervisor's own section ends at its first child's heading. Text appended
at the end of its task file therefore lands in the last descendant's section
and is judged as that descendant's text: put back when that step was not
untouched at spawn.

## 5. What Is Compared

- On a descendant **untouched** at spawn, only its guarded lines
  ([§FS-rhei-supervisor-rewrite.2](rhei-supervisor-rewrite.spec.md#2-the-guarded-lines)).
- On a descendant **not untouched** at spawn, its whole section.
- On both, a recorded move is not a difference ([§FS-rhei-supervisor-rewrite.6](rhei-supervisor-rewrite.spec.md#6-recorded-moves)).

## 6. Recorded Moves

A transition recorded in the transition ledger during the attempt is not an
edit, with or without `--supervisor`. The baseline is the ledger's **text** as
it stood at spawn, kept beside the snapshot; at exit the rows that follow that
text are the attempt's recorded moves. Under `--parallel` they include other
workers' rows, which name no descendant and are ignored.

A descendant's `**State:**` line is compared against the last state those rows
record for it, or against the snapshot where they record none. States are
compared by name, so a visit-count suffix such as `-2` is not a difference. A
recorded move stands on **any** descendant, untouched or not: its `**State:**`
line, the `> **Result:**` link a terminal move adds, and the `**Assignee:**`
line a terminal move drops ([§FS-rhei-complete.3](rhei-complete.spec.md#3-result-file)) are none of them a
difference. Where a hand edit lands on top of a recorded move, the recorded
move wins and the `**State:**` line is put back to the recorded state.

### 6.1. A Ledger Rewritten During the Visit

The rows after a mark are only the attempt's moves while the ledger still
**starts with** its spawn text. `rhei reset --task` takes the writer locks and
not the run lock, deletes a ticket's rows and rewrites its `**State:**` with no
new row ([§FS-rhei-reset.2.5](rhei-reset.spec.md#25-ticket-scope---task)), so after such a reset a length mark would point
at the wrong rows and the check would undo the operator's reset. When the
ledger no longer starts with its spawn text, the run therefore puts back no
`**State:**` line, no `> **Result:**` link and no `**Assignee:**` line on any
descendant, compares everything else as [§FS-rhei-supervisor-rewrite.5](rhei-supervisor-rewrite.spec.md#5-what-is-compared) says, and
says why ([§FS-rhei-supervisor-rewrite.10](rhei-supervisor-rewrite.spec.md#10-what-the-operator-and-the-retry-read)).

## 7. Which Check Runs

Today's load-failure restore runs first and does not change
([§FS-rhei-run.3.7.2](rhei-run.spec.md#372-which-case-a-failed-reload-is)). The check runs only on a plan that loads at the reload
after the supervising worker exits, so an attempt is put back and charged at
most once: a visit that both breaks the plan's load and changes a guarded line
gets the whole-region restore of [§FS-rhei-run.3.7.3](rhei-run.spec.md#373-the-restore), charged once, and nothing
more.

The check runs whatever ended the attempt. On a timeout the ending keeps its
routing through the state's timeout transition, and an interrupted attempt is
not charged ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)); what differs is put back in both.

## 8. The Put-Back

The put-back takes the plan's stable writer lock, the lock the restore holds
([§FS-rhei-run.3.7.3](rhei-run.spec.md#373-the-restore), [§AR-agent-orchestrator-workflow.3.3.1](../architecture/agent-orchestrator-workflow.spec.md#331-stable-writer-exclusion)). Under it the run
first writes the whole region, as the supervisor left it, to the
reverted-text file ([§FS-rhei-run.3.7.7](rhei-run.spec.md#377-what-the-operator-reads)), and then puts back, one at a time:

- a changed guarded field: every line the parser reads as that field is
  removed, and the line or lines it had at spawn return in place of the first
  of them. An added field is removed; a removed one returns after the line it
  followed at spawn, or directly under the heading when that line is gone. A
  result link put back with the `**State:**` line is removed with the blank
  line above it;
- a changed section of a descendant that was not untouched: that section, whole;
- a deleted section: in front of the first heading that followed it at spawn
  and is still in the file, or at the end of the region when none is. A run of
  deleted sections returns in its order at spawn;
- a changed id: read as a deleted section and an appended descendant. The
  original returns as a deleted section does, and the new id stays as an
  appended step the retry may cancel.

A duplicated id, or a step moved under another parent, already fails to load
([§FS-rhei-plan-language.3.4](rhei-plan-language.spec.md#34-hierarchical-task-consistency)), and today's restore handles it. Everything else
the attempt wrote is kept: its own section, its rewrites, its appended
descendants, its recorded moves and every file outside the plan.

After the put-back the run reloads. A plan that then fails to load, or fails
validation with an error it did not have before the put-back, stops the run,
attributed, as a refused restore does ([§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed)).

### 8.1. Sections the Parser Does Not Confirm

The run puts back only what it has read as the parser reads it. Before
anything is put back, the sections are checked against the plan as loaded: the
descendant ids the snapshot splits into must be the supervisor's descendants in
the plan loaded at spawn, and those the exit text splits into must be its
descendants in the plan loaded at the reload, which the check loads again under
the lock; a plan that no longer loads there confirms none. Where either
differs, the run cannot say which lines belong to which step, so, as for a
rewritten ledger ([§FS-rhei-supervisor-rewrite.6.1](rhei-supervisor-rewrite.spec.md#61-a-ledger-rewritten-during-the-visit)), it says why and holds back:
nothing is put back, nothing is charged, no transition is held back, and the
warning says it checked nothing on this attempt ([§FS-rhei-supervisor-rewrite.10](rhei-supervisor-rewrite.spec.md#10-what-the-operator-and-the-retry-read)).

## 9. The Charge

A put-back is charged as a restore is ([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)). **No transition
fires**, whatever the exit code, because the release edge would act on a plan
the supervisor did not leave. The attempt is charged against the state's
`attempts:` budget, and the outcome is a failed visit
([§FS-rhei-supervision.3.5](rhei-supervision.spec.md#35-failed-visits)): `supervision.phase` stays `held`, the checkpoints
stay, the visit is not spent, and the next attempt is the same visit. A
supervisor that keeps making the change spends its budget and halts with the
`rhei retry` recovery of [§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals). Its halt line names the put-back
as what is still owed, and the `spent_visit_halt` record that follows it owes
no file, as a restore's does ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)). Nothing is refunded
([§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity)).

## 10. What the Operator and the Retry Read

A put-back prints one warning. The location is the file relative to the
workspace root and the 1-based line of the heading of the first descendant, in
plan order, with something put back, as the file stands after the put-back.
Each item names one descendant, in plan order: `Task <id>, which has history`
for a section put back whole, `Task <id>, which was deleted or renumbered` for
a section returned to its place, and `Task <id>'s <lines> line` for its guarded
lines, named in the order heading, `**State:**`, `**Prior:**`, `**Assignee:**`
and ending `lines` when there is more than one:

```text
warning: Task ss.1's visit changed what a supervisor may not change at tasks/01-harden-the-parser.md:11:
         Task ss.1.1, which has history; Task ss.1.3's **Prior:** line.
         Put those back as they were before this attempt and kept its other edits; attempt 1 of 2 spent.
         What it wrote is runtime/logs/task-ss.1-supervising-2.reverted.md
  help: rewrite only the title and body of a step marked (untouched); keep every heading id, **State:**, **Prior:** and **Assignee:** line as it is
```

When the ledger no longer starts with its spawn text
([§FS-rhei-supervisor-rewrite.6.1](rhei-supervisor-rewrite.spec.md#61-a-ledger-rewritten-during-the-visit)), the warning carries one more line before
`help:`:

```text
         The transition ledger no longer starts with what it held when this attempt spawned, so no **State:**, result or **Assignee:** line was put back.
```

Where nothing else differs, nothing is put back, nothing is charged and no
transition is held back, and the run still warns:

```text
warning: Task ss.1's visit: the transition ledger no longer starts with what it held when this attempt spawned,
         so no **State:**, result or **Assignee:** line was put back; the attempt is not charged.
```

Where the sections do not match the plan as loaded
([§FS-rhei-supervisor-rewrite.8.1](rhei-supervisor-rewrite.spec.md#81-sections-the-parser-does-not-confirm)), the run warns in their place:

```text
warning: Task ss.1's visit: the run could not read its subtree's sections as the parser does,
         so it checked nothing on this attempt; the attempt is not charged.
```

The **reverted-text file** takes the name [§FS-rhei-run.3.7.7](rhei-run.spec.md#377-what-the-operator-reads) gives it and holds
the whole region as the supervisor left it. The attempt's spawn record
([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)) carries one optional field, `put_back`, holding the
location, the items in the warning's words and the reverted-text path; a
record without it reads as before. The journal records the attempt's end with
`outcome=failed` and `reverted=<file>:<line>` naming the location
([§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format)), and the `slot_released` event mirrors it
([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)).

The retry paragraph of `## Previous Visits` ([§FS-rhei-memory.4.4](rhei-memory.spec.md#44-previous-visits)) ends, in
place of item 7's sentence, with the items, each field name in backticks. The
reverted-text path is spelled as item 7 spells it, like the transcript path, so
the relative path below is an illustration:

```text
Its edit changed what a supervisor may not change — Task ss.1.1, which has history; Task ss.1.3's `**Prior:**` line — so the run put those back and kept its other edits; what it wrote is in `runtime/logs/task-ss.1-supervising-2.reverted.md`.
```

## 11. A Held Exit Under `--parallel`

A supervising worker's exit can find the plan broken in another worker's
region while that worker still runs; the run then holds the supervisor's
completion until the culprit exits ([§FS-rhei-run.3.7.2](rhei-run.spec.md#372-which-case-a-failed-reload-is), [§FS-rhei-run.3.7.5](rhei-run.spec.md#375-the-wait)).
When that held completion settles on the restored plan, the check runs then,
against the snapshot, verdicts and ledger text taken at the supervisor's
spawn, before its exit is routed. A held completion is never routed unchecked.
A run that stops instead ([§FS-rhei-run.3.7.6](rhei-run.spec.md#376-stopping-attributed)) records the supervisor
interrupted and uncharged, and checks nothing.

## 12. Empty Visits

[§FS-rhei-supervision.3.6](rhei-supervision.spec.md#36-empty-visits) rule 2 counts a visit that "appended or removed" a
descendant as one that moved the subtree. Under `rhei run` the removal half
never holds for a visit that rule judges: a descendant deleted during the
attempt is put back and the attempt charged before any edge is chosen
([§FS-rhei-supervisor-rewrite.8](rhei-supervisor-rewrite.spec.md#8-the-put-back), [§FS-rhei-supervisor-rewrite.9](rhei-supervisor-rewrite.spec.md#9-the-charge)), and
`rhei remove` is refused while the run is live ([§FS-rhei-remove.3.3](rhei-remove.spec.md#33-a-live-run-held-locks-and-guards)). Rule 2
reads "appended one" there. A rewrite is no move either — it changes no
descendant's state and appends none — so a visit that only rewrote releases
under rule 3 or is empty, as any visit that moved nothing.

## 13. The Prompt

Only a supervising state under `rhei run` changes, in three places:

1. **The permission sentence** of `## Rhei Commands` ([§FS-rhei-supervision.5.1](rhei-supervision.spec.md#51-the-supervisors-prompt))
   gains one sentence, after the one that lets the supervisor append
   descendants:

   ```
   You may also rewrite the title and body of a descendant marked `(untouched)` under `## Child Tasks`, in place, keeping its heading id and its `**State:**`, `**Prior:**` and `**Assignee:**` lines as they are; the run puts back any other change to a descendant and spends the attempt.
   ```

2. **The trail bullet** of `### Leaving a trail` ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)) has a
   supervising variant, which says where the supervisor's own body ends:

   ```
   - You may append progress paragraphs to your own task body — files touched, commands run, decisions made — and append child tasks under your own task, and rewrite the title and body of a descendant marked `(untouched)`. Your own body ends at your first child's heading: text added at the end of the file lands in the last descendant's section. Do not edit any heading id, `**State:**`, `**Prior:**` or `**Assignee:**` line, or any other task's body: the run puts back such a change, keeps the rest, and spends the attempt.
   ```

3. **The map** of `## Child Tasks` marks ` (untouched)` after the state of each
   child judged untouched at this attempt's spawn:

   ```text
   - Task ss.1.1: Review parser [completed]
   - Task ss.1.2: Fix findings [fix] (untouched)
   ```

   The marks come from the verdicts the check uses, so the prompt and the check
   cannot disagree. The map lists children only; a deeper descendant untouched
   at spawn may be rewritten as well, on the same verdict.

## 14. What Does Not Change

- A worker that is not supervising: no check, and its trail text stays byte for
  byte ([§FS-rhei-memory.3.4](rhei-memory.spec.md#34--rhei-commands-additions)).
- `rhei next` and a manual supervisor: no permission, no mark and no check,
  because no run snapshots a manual visit.
- An operator's hand edit inside the supervisor's region during the attempt is
  checked like the supervisor's own: the run cannot tell who wrote a line
  ([§FS-rhei-run.3.7.2](rhei-run.spec.md#372-which-case-a-failed-reload-is)).
- A nested supervisor is, to the one above it, a descendant like any other;
  each of its own attempts checks its own subtree.
- `rhei new`, `rhei remove` and the brief keep their contracts
  ([§FS-rhei-new.6](rhei-new.spec.md#6-what-rhei-new-does-not-do), [§FS-rhei-remove.2](rhei-remove.spec.md#2-untouched), [§FS-rhei-supervision.5.2](rhei-supervision.spec.md#52-the-brief)).
