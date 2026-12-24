# CLI examples

An attended operator can correct a missing edge. A live run blocks this even
when it schedules another rhei: the lock excludes the whole project. Existing
contention refuses before typing; a run starting during typing can still refuse
after confirmation. Follow the refusal's verified stop instruction (on Unix),
or wait for the run to finish, then retry in the printed invocation directory
([§FS-rhei-transition-cmd.6](functional-spec/rhei-transition-cmd.spec.md#6-operator-forced-missing-edge-recovery)):

```bash
rhei stop fd5f02 --wait
rhei transition profile.deliver --from start-gates --to polish --force --reason "gates started by hand"
```

When asked, type exactly:

```text
force profile.deliver start-gates -> polish
```

Use the run identity and hop from your own refusal. On platforms without
`rhei stop` support, follow its original-launcher/process-control guidance.
Agents pass the handoff to a human; they must not perform this ceremony.

When a visit has exhausted its attempts, grant it another configured budget
without moving it. A supervisor keeps its held subtree and unread checkpoints
([§FS-rhei-retry.2](functional-spec/rhei-retry.spec.md#2-grant-and-refusals)); the grant takes effect on the next run. A script finds
such a ticket without parsing the halt line. On the run's stream, a
`spent_visit_halt` record comes right after that line, here without its `seq`
and `ts` ([§FS-rhei-run-json.2.1](functional-spec/rhei-run-json.spec.md#21-records)):

```json
{"event":"spent_visit_halt","task":"plan.1","state":"work","reason_code":"attempts_spent","hold":"unmet","spent":1,"allowance":1,"owed":["delivery (runtime/exports/plan.1/delivery.md)"],"remedy":"rhei retry plan.1","identity":null}
```

Between runs, `rhei list --json` marks the same row with `spent_visit`, the
command that releases it and no counts ([§FS-rhei-list.4.2](functional-spec/rhei-list.spec.md#42-json---json)):

```bash
rhei list plan.rhei.md --json | jq -r '.[] | .spent_visit // empty'   # rhei retry plan.1
rhei retry plan.1
rhei run plan.rhei.md
```

See a plan's whole schedule before running it: which ticket runs when,
alongside what, at which visit, and where the plan stops. Nothing is started,
locked or written, and every line is marked assumed under the printed policy
([§FS-rhei-schedule](functional-spec/rhei-schedule.spec.md#fs-rhei-schedule-rhei-schedule)). `rhei run --dry-run` stays the one pass it is:

```console
$ rhei schedule examples/subtree-supervision
Assumed policy: supervisors release without steering; an agent's ticket takes
...
batch 1 (assumed): ready subtree-supervision.1; admitted subtree-supervision.1
1 (assumed) agent mock subtree-supervision.1 supervising visit 1 -> release
batch 2 (assumed): ready subtree-supervision.1.1; admitted subtree-supervision.1.1
2 (assumed) agent mock subtree-supervision.1.1 review visit 1 -> completed; checkpoint holds subtree
...
(assumed) 9 invocations; complete; no gate reached; 5 supervisor visits assumed to append and cancel nothing
```

`--parallel N` projects the admissions `rhei run --parallel N` would make, and
`--rhei ID` narrows the projection as it narrows a run. It exits 0 when the
projection completes or reaches a gate, and 1 when it stalls, meets a state
whose edge it would have to guess, or repeats itself.

Strict inputs: seal what a laid plan executes — its machine, the `scripts/`
and `prompt_templates/` beside it, the settings files and the price book — and
refuse to start work in a rhei after one of them changed
([§FS-rhei-run.3.8](functional-spec/rhei-run.spec.md#38-strict-inputs)). Seal right after laying, so an edit made
before the first run is caught too:

```bash
rhei seal drift                      # Sealed rhei `drift`: generation 1, 3 files
rhei run drift --strict-inputs       # refuses a ticket once scripts/step.py changes
```

```text
error: drift.2 was not started: a file sealed for rhei `drift` has changed
  modified  scripts/step.py   (sealed in generation 1)
  The ticket stays in 'step'. Nothing was charged.
  help: restore the file, or accept the change with `rhei seal drift`; then run again
```

Nothing was charged, so accepting the edit and running again starts the ticket
as its first attempt. Earlier generations are kept byte for byte
([§FS-rhei-seal.5](functional-spec/rhei-seal.spec.md#5-rhei-seal)):

```bash
rhei seal drift                      # Sealed rhei `drift`: generation 2 (generation 1 kept)
rhei run drift --strict-inputs
```

Validate a plan with the built-in default states definition:

```bash
cargo run -p rhei-cli -- validate examples/release-automation.rhei.md
```

A plan named under a directory that does not exist is refused with the command
that creates it. The command stays whole on one line however long the path, so
pasting that line makes the directory
([§FS-rhei-errors.2.1](functional-spec/rhei-errors.spec.md#21-a-command-offered-as-the-next-action)):

```console
$ rhei validate plans/2026/q4/release-automation/x.rhei.md
  × no plan or project at 'plans/2026/q4/release-automation/x.rhei.md'. Pass a `.rhei.md` file, a workspace directory, or omit the argument to use the enclosing project.
  help: nothing exists at that path, and neither does its directory. Create it with: mkdir -p plans/2026/q4/release-automation
```

Validate using a specific states file:

```bash
cargo run -p rhei-cli -- --state-machine docs/functional-spec/states.yaml validate examples/release-automation.rhei.md
```

Watch a plan and states file for changes:

```bash
cargo run -p rhei-cli -- validate --watch examples/release-automation.rhei.md
```

Repair missing export-prior edges with `rhei migrate export-priors --dry-run
PATH`, then `rhei migrate export-priors PATH`; see [§FS-rhei-migrate](functional-spec/rhei-migrate.spec.md#fs-rhei-migrate-rhei-migrate).

Render a plan as pretty JSON:

```bash
cargo run -p rhei-cli -- render examples/release-automation.rhei.md --format json --pretty
```

Inspect the effective agents, models, and defaults for a plan:

```bash
cargo run -p rhei-cli -- roster examples/release-automation.rhei.md
```

Emit the complete merged roster and its provenance as JSON:

```bash
cargo run -p rhei-cli -- roster examples/release-automation.rhei.md --json
```

Both views use the execution settings merge; see
[Agents and models](functional-spec/rhei-agents.spec.md#11-global-and-project-settings).

Read one ticket's body, whatever state it is in:

```bash
cargo run -p rhei-cli -- show examples/release-automation.rhei.md --task 1
```

The same body for a script, as one object with `id`, `title`, and `content`:

```bash
cargo run -p rhei-cli -- show examples/release-automation.rhei.md --task 1 --json
```

Both name the plan because this page is run from the repository root. The
everyday shape is shorter: from inside a project the positional may be the bare
ticket id, as `rhei show <ticket-id>`, which prints the same body. Beside several
loose plans and no `index.panta.md`, a qualified id such as `italy.1` picks its
plan, `italy.rhei.md`, without naming it
([§FS-rhei-panta.6.7](functional-spec/rhei-panta.spec.md#67-a-ticket-picks-its-rhei-among-loose-plans)). See
[§FS-rhei-show](functional-spec/rhei-show.spec.md#fs-rhei-show-rhei-show).

Leave one fact for whoever works next. `note` takes no plan positional: the
store belongs to the project rather than to a plan, so it is found from the
working directory, and these are run from inside the project:

```bash
rhei note "Three concurrent cargo builds under /tmp fill the root disk; build under ~/ag/tmp with --target-dir."
rhei note --restate auth.2
rhei note --strike auth.1
```

A task holds one slot, and on a fanned-out state each arm holds its own, named
by the `--arm <identity>` its trail line prints; the restate and the strike each
spend the writer's own, and name an entry as `auth.2` or one arm's
`auth.2@<identity>`. These run where `RHEI_TASK_ID` names the writing task: a program state, a
`cli:` callback, or `rhei snapshot continue`. An agent `rhei run` spawns has no
such variable, and neither does a manual worker, so either passes the writing
task as `--task <ticket-id>`, the qualified id in its prompt's task heading.
The agent's prompt prints that command with the id already in it. Both refusals
happen before anything is appended, and neither leaves a file behind:

```console
$ rhei note "$(printf 'one\ntwo\nthree\nfour')"
  × an entry is bounded at 3 lines and this one has 4; nothing was written
  help: shorten it, or leave the detail in your result file and note where it
        is.

$ rhei note "Three concurrent cargo builds under /tmp fill the root disk; build under ~/ag/tmp with --target-dir."
  × auth.1 already left that entry; nothing was written
  help: endorse it instead, which costs you the same slot: rhei note --restate
        <task-id>.
```

Every ordinary prompt composed afterwards, anywhere in the project and in any
rhei, carries the live entries under `### Project Notes` inside `## Position`.
See [§FS-rhei-note](functional-spec/rhei-note.spec.md#fs-rhei-note-rhei-note).

Take back a ticket filed by mistake, before anything has acted on it. Run from
inside the project; `--dry-run` checks and previews without changing a byte:

```console
$ rhei remove auth.2 --dry-run
Would remove auth.2; would retire auth.2
  would rewrite index.panta.md
  would rewrite auth.rhei.md
  would delete runtime/exports/auth.2

Dry run — nothing was changed.

$ rhei remove auth.2
removed auth.2; id retired
  deleted runtime/exports/auth.2
```

The id is retired rather than freed, so the next `rhei new --under auth` creates
`auth.3`. A ticket something names, or one that has history — a transition, a
claim, a result, a log — is refused with the whole list and changes nothing;
move it to its machine's cancellation state instead:

```console
$ rhei remove auth.1
  × auth.1 cannot be removed: auth.2 names it in **Prior:**
  help: change or remove what names it first, then remove it.
```

See [§FS-rhei-remove](functional-spec/rhei-remove.spec.md#fs-rhei-remove-rhei-remove).

Render a plan as GitHub-style markdown without metadata or subtask body text:

```bash
cargo run -p rhei-cli -- render examples/release-automation.rhei.md --format github --no-metadata --no-content
```

Render a terminal progress report without ANSI color:

```bash
cargo run -p rhei-cli -- render examples/release-automation.rhei.md --format progress --no-color
```

Reprice one completed run from its recorded measurements with a later book:

```bash
rhei cost WORKSPACE --by run
rhei summary WORKSPACE --run RUN_ID --prices later-prices.json
```

This summary is read-only: ordinary accounting keeps its stored prices. The
positional workspace and any repeatable `--rhei` flags bound which run records
and immutable completion report may be selected.

Count one run's agent invocations and total its priced cost from the journal.
`runtime/transitions.log` holds one `usage` line per invocation, written on its
final report, so keep the lines whose `invocation=` names the run and sum only
the numeric `cost=` values — `cost=unpriced` is not a zero:

```bash
awk -v run="::run-RUN_ID::" '$3 == "usage" && index($4, run) {
  n++; cost = substr($6, 6); if (cost != "unpriced") sum += cost
} END { printf "%d invocations, %.6f priced\n", n, sum }' WORKSPACE/runtime/transitions.log
```

The two figures are the run's own: they agree with the `invocation_count` and
`priced_cost_micro` (in millionths) of `rhei cost WORKSPACE --run RUN_ID --json`
and with `runtime/run-report.md`. `runtime/accounting/summary.json` holds the
workspace's lifetime total instead, which they match only while the workspace
has held one run ([§FS-rhei-cost-accounting.6](functional-spec/rhei-cost-accounting.spec.md#6-rollups)). The journal carries no
running totals; to watch spend rise while an agent works, read the live views,
`rhei run --json` or `runtime/events.jsonl`.
See [§FS-rhei-run-tui.1.7](functional-spec/rhei-run-tui.spec.md#17-journal-format) and [§FS-rhei-cost-accounting.7.1](functional-spec/rhei-cost-accounting.spec.md#71-line-oriented-frontends).

Provenance for a pull request: a `describe` step freezes the summary it
prints, and a later `ship` step prints exactly that block again, however many
records were written in between:

```bash
rhei summary WORKSPACE --print-checkpoint > checkpoint.json   # in describe
rhei summary WORKSPACE --details                              # the PR body
rhei summary WORKSPACE --details --checkpoint checkpoint.json # in ship: the same bytes
```

Every summary ends with the line that says which build ran, which commit the
checkout started on, which template the plan was laid from, and which set of
records it covers:

```text
Provenance: rhei 0.6.4-dev @ d0446a7 · checkout HEAD at start agent-grounds/rhei@a1b2c3d · template `supervised-ticket-fix` 1.0.0 @ agent-grounds/agent-grounds@d292a9b (clean) · checkpoint 3f9a2c41d0b7: run 55177a, 7 invocations
```

The checkpoint names no path, so it may be stored beside the pull request. A
record or spawn it names that has since been reset away is refused by name. See
[§FS-rhei-summary.6](functional-spec/rhei-summary.spec.md#6-the-checkpoint-document) and [§FS-rhei-summary.2.4](functional-spec/rhei-summary.spec.md#24-the-provenance-line).

Check what a run recorded. Every `rhei run` writes a start and an end record
for each agent, program, and callback it starts under `runtime/evidence/`, and
a manifest when it ends; `run.json` and the `run_finished` record name that
manifest's digest. `rhei verify` re-hashes every file a manifest names, oldest
run first, or only the run whose manifest has the digest given:

```bash
rhei verify WORKSPACE
rhei verify WORKSPACE --digest "$(jq -r .evidence_manifest.sha256 WORKSPACE/runtime/run.json)"
rhei verify WORKSPACE --json
```

It exits `0` when everything named still matches, `1` on any mismatch,
missing or unlisted file, and `2` on a usage error such as a short digest. A
path a narrowed `rhei reset --rhei` or `rhei reset --task` removed is reported
as pruned, not missing.
See [§FS-rhei-verify](functional-spec/rhei-verify.spec.md#fs-rhei-verify-rhei-verify) and [§FS-rhei-evidence](functional-spec/rhei-evidence.spec.md#fs-rhei-evidence-per-invocation-evidence).

A supervisor can reopen a child the live run has already finished, during its
own visit, so that the same run works the child again:

```bash
cd WORKSPACE
rhei reset . --task plan.1.1 --yes
rhei verify . --json
```

The run spawns the child again under an `invocation_id` of its own, and the
first spawn's start record stays as it was written. The child's log path is
used a second time in that run, so the reset event names the first spawn as the
owner of the log it removed. Once the run has ended, `rhei verify` reports the
first spawn's reference as pruned and checks the replacement's bytes, so an
edit to the replacement is a mismatch; `rhei archive` packs that path once,
with the replacement.
See [§FS-rhei-reset.2.5.3](functional-spec/rhei-reset.spec.md#253-the-held-supervisor) and [§FS-rhei-evidence.10.1](functional-spec/rhei-evidence.spec.md#101-the-reset-event).

Keep a run's evidence after its workspace is gone, or hand it to someone who
has neither the workspace nor its snapshot cache. `rhei archive` packs one
finished run into one uncompressed tar, checking it in place first and each
member again as it is written, and `rhei verify` checks the file anywhere with
the same output, `--digest` and exit status as in place:

```bash
rhei archive WORKSPACE --run 55177a --output ~/evidence/55177a.tar
rhei verify ~/evidence/55177a.tar --digest "$(jq -r .evidence_manifest.sha256 WORKSPACE/runtime/run.json)"
tar xOf ~/evidence/55177a.tar runtime/evidence/runs/55177a/manifest.json | sha256sum
```

Rhei writes only `--output`, never over an existing file, and keeps no copy:
where the archive lives and how long is yours to decide. It is meant to leave
the machine, so know what it carries in clear. `hash-only` and the redactor
reach only retained values; logs are never redacted, and they often repeat the
prompt. Start records carry `argv` unredacted and the absolute `cwd`, and seal
generations name the user settings path. A transcript is redacted only if the
redactor ran when its generation was emitted, and "no absolute path enters the
archive" is true of member names only. See [§FS-rhei-archive](functional-spec/rhei-archive.spec.md#fs-rhei-archive-rhei-archive) and
[§FS-rhei-archive.6](functional-spec/rhei-archive.spec.md#6-what-it-carries-in-clear).

Name one price book for every run on this machine, instead of threading
`--prices` through each entry point that might start one:

```json
{ "defaults": { "prices": "~/.config/rhei/prices.json" } }
```

```bash
rhei roster            # prices: "~/.config/rhei/prices.json" [global]
rhei run WORKSPACE     # prices from that book; no flag needed
```

Write it in `~/.config/rhei/settings.json` for the machine or
`.agent-grounds/rhei/settings.json` for one project, where it replaces the
machine's. `rhei run --prices <PATH>` still wins over both. A selected book is
the run's whole rate table, so an entry the book omits is unpriced rather than
falling back to the built-in one. See
[§FS-rhei-cost-accounting.5.1](functional-spec/rhei-cost-accounting.spec.md#51-price-book-selection).

A book written before the models a machine now targets prices none of them, and
every invocation is charged the $20.00 spend reserve instead. `rhei validate`,
and `rhei run` before its first reserve, name the pairs the book has no exact
entry for, once per book
([§FS-rhei-validate.4.6](functional-spec/rhei-validate.spec.md#46-a-targeted-model-the-price-book-cannot-price)):

```text
warning: price book foundation-site-2026-09-02 (/work/prices.json) has no entry for anthropic/claude-opus-5-5, anthropic/claude-sonnet-5-5: their invocations will be measured but unpriced, and each is charged the spend reserve. Add an entry for each pair to price them.
```

A day spent that way halts with the same names beneath `estimated:`, and
`rhei budget show` repeats them from the journal
([§FS-rhei-budgets.8.1](functional-spec/rhei-budgets.spec.md#81-naming-what-was-unpriced)):

```text
project spend: $400.00 consumed + $0.00 outstanding / $400.00; $0.00 remaining (window (2026-10-26Z))
  estimated:   20 unpriced (charged at $20.00 each)
               anthropic/claude-opus-5-5 (10), anthropic/claude-sonnet-5-5 (10) have no entry in price book foundation-site-2026-09-02 (/work/prices.json)
```

Add an entry for each named pair to that book. It prices the invocations that
settle after it changes; charges already settled stay as they are, and the
window renews the day.

A Codex worker that a managed workspace's requirements moved to a weaker setting
exits `0` and writes nothing. The run names the setting where the missing
outputs are named: a warning on the console when the worker's slot is released,
and a clause after the missing outputs in the ticket's Attention row
([§FS-rhei-configuration-fallbacks](functional-spec/rhei-configuration-fallbacks.spec.md#fs-rhei-configuration-fallbacks-codex-configuration-fallbacks)):

```text
  warning: Codex configuration fallback for task plan.1 in state 'review': Configured value for `permission_profile` is disallowed by requirements; falling back …
| plan.1 | review | worker exited 0 without overview (runtime/overview.md); Codex configuration fallback: Configured value for `permission_profile` is disallowed by requirements; falling back … | write the file(s) above and rerun, or record the outcome with `rhei transition …` |
```

Rerunning as is falls back again. Select a mode the account allows, such as
`codex[workspace]`, which writes under the roots Rhei grants at launch
([§FS-rhei-agents.2.2](functional-spec/rhei-agents.spec.md#22-modes)).

Render a self-contained HTML Flow visualization and open it in the browser:

```bash
cargo run -p rhei-cli -- viz examples/release-automation.rhei.md --open
```

`rhei viz <plan|workspace>` writes a single offline HTML page — the plan, every
task and subtask with its state, the resolved state machine, and the surroundings
inspector — under the workspace's `runtime/` directory (`runtime/<input>.html`,
or `runtime/rhei-viz.html` for a workspace directory), the same place a live run
freezes its final dashboard, or to `--output <FILE>`. Writing under `runtime/`
keeps generated HTML out of the source tree. It is the same Flow surface
`rhei run` serves live, frozen to a file; the live agent terminal and intervene
composer are inert in the static page. See
[`docs/functional-spec/rhei-viz.spec.md`](functional-spec/rhei-viz.spec.md).

Message a running agent during a live run (the headless sibling of the Flow
dashboard's intervene composer):

```bash
cargo run -p rhei-cli -- intervene --plan examples/release-automation.rhei.md \
  --task 3 -m "focus the review on error handling"
```

`rhei intervene` discovers the live run's dashboard from `runtime/dashboard.json`
and writes the message to the target agent's stdin — the same `/intervene`
channel the dashboard composer uses, never a plan transition. It only reaches
agents whose profile keeps stdin open (`intervene_stdin`); see [Enabling live
intervention](functional-spec/rhei-agents.spec.md#112-agents). Every
delivery is recorded to `runtime/interventions.log`.

See which live runs are working and which are only waiting. A run whose every
open ticket sleeps between poll attempts or stands at a gate is listed as
`waiting`, with its next attempt and one line per gate or poll that holds a
ticket ([§FS-rhei-run-headless.6.3](functional-spec/rhei-run-headless.spec.md#63-a-waiting-run)):

```bash
rhei runs
```

```text
1 live run:
  67d8b4  waiting   headless   pid 3642752 parallel 1  /work/plan.rhei.md
      started 2026-11-28T13:28:27Z  /work
      control   http://127.0.0.1:35835
      next attempt 2026-11-28T13:58:27Z
      plan.1 holding: waiting on a release tag; next attempt 2026-11-28T13:58:27Z
```

`rhei runs --json` keeps `status: "running"` and carries the same answer as
`phase`, `activity_observed_at` and `waits`
([§FS-rhei-run-headless.2.1](functional-spec/rhei-run-headless.spec.md#21-run-activity)), so a script reads the lifecycle from
`status` and the wait from `phase`.

Claim the next ready task and inspect its instructions:

```bash
cargo run -p rhei-cli -- next examples/release-automation.rhei.md
```

Complete a task and record the result:

```bash
cargo run -p rhei-cli -- complete examples/release-automation.rhei.md --task 1 --result "Brief approved"
```

For a multiline or Markdown-heavy result, read a named file or standard input
instead of placing its contents in a shell-expanded argument:

```bash
cargo run -p rhei-cli -- complete examples/release-automation.rhei.md --task 1 \
  --result-file result.md

cargo run -p rhei-cli -- complete examples/release-automation.rhei.md --task 1 \
  --result-file - <<'EOF'
Replayed onto `origin/main`.
Kept the result text verbatim.
EOF
```

Print crate versions surfaced by the CLI:

```bash
cargo run -p rhei-cli -- version
```

Reset a plan back to the initial state declared in its state machine:

```bash
cargo run -p rhei-cli -- --state-machine docs/functional-spec/states.yaml reset examples/release-automation.rhei.md
```
