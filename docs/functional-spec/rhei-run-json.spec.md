# FS-rhei-run-json: `rhei run --json`

The machine-readable form of a run. `--json` selects a third `rhei run`
frontend beside the TUI and plain stdout ([§FS-rhei-run-tui.1.4](rhei-run-tui.spec.md#14-frontend-selection)): every engine
event is written to stdout as one JSON object per line, in the order the engine
emitted it, and **nothing else is ever written to stdout**. A tool that reads
`rhei run --json` needs no screen-scraping and no knowledge of the terminal
surface. [§GOAL-rhei-outcomes](../goals.md#goal-rhei-outcomes-goals)

The same records are what `rhei run` writes durably to `runtime/events.jsonl`
([§FS-rhei-run-json.3](rhei-run-json.spec.md#3-durable-event-log)) and what `rhei attach --json` replays from a detached run
([§FS-rhei-run-headless.5.3](rhei-run-headless.spec.md#53---json)), so one contract covers live output, the durable log,
and attachment.

## 1. Selecting the Format

| Flag | Effect |
|------|--------|
| `--json` | JSONL event stream on stdout; implies `--no-tui` |

`--json` conflicts with `--tui`: a run cannot both own the terminal and be a
clean byte stream. `--json --dry-run` emits the dry-run preview as JSON
([§FS-rhei-run-json.4](rhei-run-json.spec.md#4-dry-runs)). Human-oriented engine prose that the plain frontend prints is carried in
`message` records rather than dropped, so a JSON consumer sees the same
diagnostics an operator does. That includes every warning from the initial
validation report: each follows `run_started`, precedes scheduling, and appears
once as a `message` record with `level: "warn"`, while stderr remains reserved
for failures that do not enter the stream ([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop)).

**Errors do not enter the stream.** A run that fails before or during
execution writes the `{ "error": { "message", "help" } }` envelope of
[§FS-rhei-errors.5](rhei-errors.spec.md#5-machine-readable-errors) to **stderr** and exits non-zero. Stdout stays a pure
sequence of event records to its last byte, so a consumer may parse it
line-by-line without a mode switch.

## 2. Record Envelope

Every line is a JSON object carrying at least:

| Field | Type | Description |
|-------|------|-------------|
| `seq` | integer | 1-based, gap-free, monotonically increasing within one run. **Structural records only** |
| `ts` | string | UTC RFC 3339, second precision, when the engine emitted the record |
| `event` | string | The record kind ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)) |

The encoder uses the same maintained timestamp formatter and forward civil-date
conversion as the transition journal, with the precision and epoch fallback
specified in [§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format).
This sharing changes neither the schema nor the reader's accepted timestamp input.

`seq` is the cursor: `rhei attach --json --since <seq>` resumes exactly after
it, and a consumer that reconnects never has to deduplicate by content. It
restarts at `1` for every run, because `runtime/events.jsonl` is truncated at
run start — one file is one run.

**`agent_output` carries no `seq`** ([§FS-rhei-run-json.2.3](rhei-run-json.spec.md#23-agent-output)). It is not a cursor point: it never
reaches `runtime/events.jsonl`, so numbering it would give the stdout stream and
the durable log two different sequences for the same run, and `--since` on one
would silently skip records of the other. Leaving it out is what keeps the
structural numbering identical and gap-free in both. `agent_output` is ordered
by its position in the stream alone — `ts` is second-precision and is not a
usable tiebreaker.

A record's `ts` is the instant the *run* emitted it. A replay
(`rhei attach --json`) re-emits it unchanged; it is not restamped with the
replay instant.

Unknown fields may be **added** to any record in a future version. A consumer
must ignore fields it does not know and must not assume field order. Removing
or repurposing a field named here is a breaking change and moves `schema`
([§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version)).

### 2.1. Records

| `event` | Emitted when | Payload beyond the envelope |
|---------|--------------|------------------------------|
| `run_started` | Once, at the head of the stream | `schema`, `run_id`, `workspace`, `parallel`, `total_tasks`, `rhei_build`, `checkout_head_at_start` |
| `pass_started` | Each scheduler pass begins | `pass`, `ready` (task ids in source order) |
| `slot_assigned` | A worker is spawned | `slot`, `task`, `from`, `to`, `agent` (null for programs), `log_path` |
| `slot_released` | That worker exits | `slot`, `task`, `from`, `to`, `log_path`, `outcome`, `exit_code`, `duration_ms`; a provider-limited or provider-unavailable release also has `provider` and `next_attempt_at`, a release whose task region was restored has `reverted`, and a release whose output carried a Codex configuration fallback has `configuration_fallbacks` |
| `pass_ended` | Each scheduler pass ends | `pass`, `progressed` |
| `tasks_deferred` | Ready tasks yielded a same-state slot | `pass`, `tasks` |
| `task_outputs_missing` | A worker exited `0` without its required artifacts | `task`, `state`, `entries` |
| `usage_reported` | A turn was measured, and again once the accounting record was durably written | `task`, `invocation_id`, `slot`, `report` (`streamed`/`final`), `usage` |
| `message` | Engine diagnostics | `level` (`info`/`warn`/`error`), `text` |
| `link` | The run produced a URL or file link | `label`, `url` |
| `agent_output` | A live agent output line ([§FS-rhei-run-json.2.3](rhei-run-json.spec.md#23-agent-output)) | `slot`, `task`, `stream`, `line` |
| `budget_snapshot` | Once before scheduling, and again after each receipt is durable | `bounds` (one entry per dimension: `dimension`, `effective`, `value_source`, `limiting_source`, `consumed`, `outstanding`, `remaining`, `mode`, `window`, `currency` on the spend entry, `unpriced`, `unmeasurable`, `unsettled` and `unpriced_details` — `null` on a count entry — and `ceiling` on a delegated entry), and `ceiling_policy` where any ceiling was delegated |
| `budget_halt` | An admission was refused | `task`, `state`, `dimension`, `effective`, `value_source`, `limiting_source`, `consumed`, `outstanding`, `remaining`, `mode`, `window`, `renews_at`, `remedy`, `reason_code`, `ceiling` and `ceiling_policy` where the dimension's ceiling was delegated, and on a spend halt `currency`, `unpriced`, `unmeasurable`, `unsettled`, `unpriced_details` |
| `seal_halt` | A strict run refused a start because a sealed input changed ([§FS-rhei-seal.8.4](rhei-seal.spec.md#84-the-refusal)) | `task`, `rhei`, `reason_code`, `generation`, `changes` |
| `spent_visit_halt` | The run halted a visit whose attempts are spent, or a poll visit whose kills are, naming `rhei retry` ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)) | `task`, `state`, `reason_code`, `hold`, `spent`, `allowance`, `owed`, `remedy`, `identity`; `unread_checkpoints` on a supervising visit; `to` and one of `missing_inputs` or `visits` where `hold` is `destination_refused` |
| `run_finished` | Once, when the run loop ends ([§FS-rhei-run-json.2.4](rhei-run-json.spec.md#24-where-run_finished-sits)) | `summary`, `evidence_manifest` |

`run_started.rhei_build` and `run_started.checkout_head_at_start` are the run
descriptor's fields of the same names, with the same values and the same
`null`s ([§FS-rhei-run-headless.2](rhei-run-headless.spec.md#2-the-run-descriptor)): always present, so a consumer reading the
head of the stream knows which build ran and what the checkout started on. They
are additions under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` stays `1`.

`outcome` is one of `completed`, `failed`, `waiting`, `provider_limited`,
`provider_unavailable`, `cancelled`, `timeout`, `interrupted`, matching the journal vocabulary of [§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format).
`waiting` is emitted when the released invocation selected a poll state's
self-loop, whatever its exit code — a handled wait, not a failure and not a
finished state ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)). Paths
are workspace-relative when inside the workspace and absolute otherwise, as in
the journal.

`value_source` is `"built_in"`, `"machine"`, `"project"`, `"plan"` or
`"account"`. On lifetime invocation snapshots and halts, `"account"` names
the stored audited allowance, `limiting_source` is null, and `ceiling` is
absent; daily settings and a prior grant-time clamp supply none of these
fields ([§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued)).
This additive value retains schema `1` and follows the unfamiliar-value
carry-through rule of [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version).
Historical journals and reports require no migration.

`limiting_source` is `"machine"`, `"project"` or null: `"project"` only where
the machine delegated that dimension's ceiling (`defaults.clamp_projects:
false`) and the project's value clamped the request. A delegated entry's
`ceiling` is `{ "value", "source": "project", "path" }`, naming the project
settings file read, and `ceiling_policy` is `{ "delegated": [<keys>], "setting":
"defaults.clamp_projects", "path": <machine settings file> }`, listing only the
keys actually delegated ([§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued)). Both are absent where nothing was delegated, so a
machine that never set the switch emits the records it always did; they are
additions under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` does not move. `remedy` is the same shared choice as stderr:
a settings remedy names its file by path, an audited adjustment names its
target-specific command (preceded by the ceiling-setting step when required),
and a renewal wait names its instant
([§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion)).

`reverted` is the journal's key of the same name ([§FS-rhei-run-tui.1.7](rhei-run-tui.spec.md#17-journal-format)): the
string `<file>:<line>` at which the worker's edit broke the plan, present only on
the release whose region the run restored ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)). That release's
`outcome` is `failed`, or the `timeout` or `interrupted` that ended it. It is an
addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` does not move.

`configuration_fallbacks` is an array of the distinct Codex configuration
fallback messages the released invocation's own output carried, in the order
first seen ([§FS-rhei-configuration-fallbacks](rhei-configuration-fallbacks.spec.md#fs-rhei-configuration-fallbacks-codex-configuration-fallbacks)), and it is present only when that array would not be
empty. It never carries an earlier invocation's messages, and its presence
changes neither `outcome` nor `exit_code`. It is an addition under
[§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` does not move.

`provider_limited` is emitted for the recognized parked result of
[§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking). The record's `task` identifies the reporter, `provider` is
`openai`, and `next_attempt_at` is its RFC 3339 UTC safe deadline. It is not a
`failed` outcome. The stream remains open while the ordinary run loop waits;
`run_finished` is emitted only when that loop later finishes or halts.

`provider_unavailable` is emitted for the recognized ending of
[§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability). When the ending wrote a wait it is emitted in place of
the outcome the exit alone would have had — `task_outputs_missing` for a `pi`
session's exit `0`, the `failed` outcome for a `claude-code` or `codex`
session's non-zero exit ([§FS-rhei-provider-unavailability.2](rhei-provider-unavailability.spec.md#2-claude-code), [§FS-rhei-provider-unavailability.4](rhei-provider-unavailability.spec.md#4-codex)) — `provider` is the provider that keys the wait
([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)), and
`next_attempt_at` is the backoff deadline of [§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking). When the charge
spent the visit's last attempt no wait is written and both fields are absent,
and `task_outputs_missing` precedes it as on any exhausted visit, so the report
names the artifacts the visit left unwritten ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)). It is
not a `failed` outcome. It is an addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so
`schema` does not move.

`run_finished.evidence_manifest` is `{path, sha256}`: the run's evidence
manifest and its full digest ([§FS-rhei-evidence.9.2](rhei-evidence.spec.md#92-where-it-is-announced)), the same value
`runtime/run.json` ends with. It is an addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version).

`run_finished.summary` gains one object, **`stop`**, present exactly when
`--until-idle` ([§FS-rhei-run.2.1](rhei-run.spec.md#21-standalone)) is selected — an unselected run's stream stays
byte-identical — and within it every field is present, with null where it does
not apply:

```json
{"event":"run_finished","summary":{"…":"…","stop":{
   "reason":"idle","idle_blocker":"poll",
   "next_attempt_at":"2026-09-24T14:30:00Z","exit_code":3}}}
```

`reason` is the closed set `complete | idle | attention | failed |
interrupted`. `idle_blocker` is the closed set `gate | poll | provider_limit |
provider_unavailable | mixed`, present and null when `reason` is not `idle`. `next_attempt_at` is an
RFC 3339 UTC instant, the same spelling and format as the `next_attempt_at` on
`slot_released`, and is present and null when no task contributes one
([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)) — never omitted and never a synthesized placeholder.
`exit_code` is the integer the process exits with ([§FS-rhei-run-json.5](rhei-run-json.spec.md#5-exit-codes)). The values are
snake_case because the stream's sibling enumeration, `outcome`, already is, and
they are one object rather than four loose keys because `summary` is a counts
rollup and four more keys would read as more counts. This is an addition under
[§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` does not move, and no new record kind is introduced —
including for the informational stderr notice a line frontend may print when
the option suppresses a TUI that detection would have chosen, which never
reaches this stream.

`idle_blocker` uses the effective wait on the invocations still to be spawned
([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states)), matching the console and durable report
classification ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)). A lone polling fan-out with a free
pending invocation and only a future poll holding it therefore reports `poll`
and that poll's `next_attempt_at`, even when another arm has a provider record.

`budget_snapshot` carries the bounds in force before any capacity is spent, so
a reader that sees only the head of the stream still knows what the run is
bounded by ([§FS-rhei-budgets.9](rhei-budgets.spec.md#9-visibility)). "Each receipt" means each `start` and `spend`
receipt the run appends ([§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal)), so the stream's last
`budget_snapshot` follows the run's last settle and carries the account that
settle left: a reader of the tail sees what the run spent, not what it had
reserved when it admitted its last spawn. There is one entry per dimension, spend
among them; on that entry the amounts are integer micro-units of `currency`
rather than counts, so a reader never has to parse a rendered `$`
([§FS-rhei-budgets.5.5](rhei-budgets.spec.md#55-one-currency-per-account)). `budget_halt.remedy` is the single remedy that raises
the limiter that actually stopped the work, and `budget_halt.renews_at` is
present exactly when the window contract limited — which, for a spend halt, is
always ([§FS-rhei-budgets.3.4](rhei-budgets.spec.md#34-the-spend-window)). The three mark counts are present on a spend
halt and are `0` where nothing was charged at the fallback, because a reader
distinguishing "none" from "not reported" should not have to infer it from an
absent key ([§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle)).
`budget_halt.state` is the normalized name of the state the refused spawn was
for, which is what a reader compares to tell whether the bound still holds the
ticket ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)). A record written before the field existed
has none. It is an addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` stays `1`.
`unpriced_details` names what the `unpriced` count holds, in the shape and order
`rhei budget show --format json` gives it ([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)): one entry per
distinct receipt pricing context, its six members `null` where unknown, plus
`count`, the counts summing to `unpriced` ([§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced)). It is present
on a spend halt and on the spend entry of `budget_snapshot.bounds`, an empty
array where nothing was unpriced, and `null` on every count entry, as
`unpriced`, `unmeasurable` and `unsettled` already are there. A record written
before the member existed reads as if every unpriced receipt had no context.
`reason_code` is stable and machine-readable; the human text of the same halt is
a `message` record at `error` level. Adding these records does not move the
schema version ([§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version)): a reader that does not know them skips
them like any other unrecognized `event`.

`seal_halt.reason_code` is `sealed_input_changed`, stable and machine-readable,
so a consumer never parses the prose of the same refusal, which is a `message`
record at `error` level. `rhei` is the rhei whose seal was checked, `task` the
ticket whose start was refused, `generation` the latest generation it was
compared with, and `changes` one `{ "path", "kind" }` per changed path, sorted
by `path`, with the path spelled as the seal spells it and `kind` one of
`modified`, `added`, `deleted`, `mode`, `link` ([§FS-rhei-seal.4](rhei-seal.spec.md#4-changes)). The record is an
addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so `schema` does not move.

`spent_visit_halt` is the halt of a spent visit as data, so a reader tells a
ticket that waits on `rhei retry` from one being worked on without parsing the
halt line, the `message` record that precedes it. That line keeps its level and
its text, byte for byte ([§FS-rhei-retry.3](rhei-retry.spec.md#3-output-and-halt-advice)), and the record comes right after it, wherever the
run prints a halt whose advice is `rhei retry` and nowhere else. There are two
such places. One is the attempt that spent the last of the allowance, by exiting
without its outputs, by an edit the run reverted ([§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan)), or by a
charged provider unavailability ([§FS-rhei-agents.2.5](rhei-agents.spec.md#25-recognized-provider-unavailability)). The other is the spawn
site of a later pass or run that declines the visit, agent or program,
sequential or pooled, which is also where a poll visit is halted by its kills.
A dry run writes none, and the callback mode, which has no attempt budget, never
does.

- `task` is the qualified id and `state` the normalized state, as on
  `budget_halt`.
- `reason_code` is the closed set `attempts_spent | kills_spent`.
  `attempts_spent` is a visit that has used its `attempts:` and every grant;
  `kills_spent` is a poll visit killed together with its run more often than it
  allows ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)). It is an enumerated field under the
  carry-through rule of [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version).
- `spent` and `allowance` are read from the visit's spawn record
  ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). For `attempts_spent`, `spent` is the attempts charged
  and `allowance` the configured `attempts:` plus every grant
  ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)). For `kills_spent`, `spent` is the visit's kills and
  `allowance` the kills it tolerates, one free plus one per granted attempt, so
  `spent` exceeds `allowance`.
- `hold` is what holds the visit, the closed set `unmet | destination_refused`,
  under the same carry-through rule. `unmet` is a completion condition still
  unmet, and every kill halt. `destination_refused` is a last attempt that met
  its completion condition while the destination refused the edge it selected
  ([§FS-rhei-errors.1.5.2](rhei-errors.spec.md#152-successful-workers-blocked-by-a-destinations-missing-input)). Then `to` names the destination, and exactly one of
  two fields names the refusal: `missing_inputs`, each required input the
  destination lacks, as an array in the `name (path)` spelling its halt line
  uses, or `visits`, the destination's `visits:` budget, spent
  ([§FS-rhei-errors.1.5.1](rhei-errors.spec.md#151-successful-workers-blocked-by-counted-entries)). All three are absent under `unmet`. Here the repair
  comes before the retry, as the run report's Attention next action already
  says ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)): write the input or raise `visits:`, then
  `rhei retry`, because a grant alone spawns a worker whose edge is refused
  again.
- `owed` is the array of artifacts the invocation's own work still owes, as the
  halt line names them and as `task_outputs_missing.entries` spells them
  (`name (path)`). Each arm of a fanned-out state has its own: its record lists
  that arm's artifacts alone, where its halt line names those of every arm. It
  is empty when the work owes no file: a completion condition that is an exit
  code or a transition condition, a last attempt whose edit was reverted, every
  `destination_refused` hold, and every kill halt. A destination's missing input
  is in `missing_inputs` and never here.
- `remedy` is `rhei retry <qualified id>`, the command the halt advice prints
  ([§FS-rhei-retry.3](rhei-retry.spec.md#3-output-and-halt-advice)), with the project-qualified id and never a `--rhei` flag.
  It is the retry in a `destination_refused` hold too, and the same string
  `rhei list --json` carries as `spent_visit` ([§FS-rhei-list.4.2](rhei-list.spec.md#42-json---json)).
- `identity` names the invocation by the `{identity}` segment its log and spawn
  record names carry ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)), the target slug or model of a
  fanned-out or model-specific state, and is `null` for an invocation without
  one.
- `unread_checkpoints` is present only on a supervising visit, `0` included,
  and is the count its halt line names ([§FS-rhei-supervision.3.5](rhei-supervision.spec.md#35-failed-visits)). Its presence
  is what declares a supervising visit.

The record is written once per ticket, visit, invocation and allowance in a run:
the run remembers each it has reported, and the prose line keeps its own rules.
So each spent arm of a fan-out writes its own record, naming its `identity`,
even when the arms share an allowance. The end of a deadline wait that lets the
stall back in ([§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep)) writes no second one. A `rhei retry` given
while the run is live ([§FS-rhei-inflight-refill.5.2](rhei-inflight-refill.spec.md#52-a-spent-or-refused-ticket)) whose attempts are spent as
well writes a second record with the larger allowance.

A spawn of the visit's invocation makes the run forget that one record. The run
spawns only a visit its allowance has not spent, so a halt after the spawn is a
new spending, not the old one printed again. A visit that a `--task` reset
reopens inside the run ([§FS-rhei-reset.2.5.3](rhei-reset.spec.md#253-the-held-supervisor)) is spent anew in this way, and
writes its own record when it halts again, even though its ticket, visit,
invocation and allowance are the first record's. Nothing else makes the run
forget a record. A spawn site that declines the visit, and the end of a deadline
wait, spawn nothing, and a spawn of another arm of the visit forgets only that
arm's record.

A poll whose reverted attempts have spent `poll.max_attempts`
([§FS-rhei-run.3.7.4](rhei-run.spec.md#374-the-charge)) is halted at its spawn site too, but `rhei retry` refuses
it ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)) and its halt names no retry. It gets neither the record
nor the listing's `spent_visit`, so a missing record is not a reading of "not
halted".

The record is not a `budget_halt` dimension: it reports one visit, the second
level of [§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels), and `budget_halt` the levels above it. It
adds no `idle_blocker` value and changes no `run_finished.summary` field: a run
whose remaining work it holds still ends with `reason: attention`
([§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) step 9). It is an addition under [§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version), so
`schema` does not move.

`usage_reported.report` is `streamed` for a running total observed
mid-invocation and `final` for the one report that follows the durable record;
exactly one `final` record exists per invocation that reaches a record
[§FS-rhei-cost-accounting.7.1](rhei-cost-accounting.spec.md#71-line-oriented-frontends). Adding the field does not move the schema version
([§FS-rhei-run-json.2.2](rhei-run-json.spec.md#22-schema-version)), and a record written before it decodes as `final`.

A stream that ends without `run_finished` says the run did not reach its own
end: it was interrupted, it failed, or the process died. That is information,
not corruption — the exit code and the stderr envelope say which. Which is why a
*reader* that stops early says so the same way: `rhei attach --json` giving up on
a run whose liveness it cannot check ([§FS-rhei-run-headless.3](rhei-run-headless.spec.md#3-run-identity-and-liveness)) exits non-zero
with the envelope on stderr, rather than ending a partial stream at `0` and
letting it read as a run that was interrupted.

### 2.2. Schema Version

`run_started.schema` is an integer, currently `1`. It increases only when a
field named in [§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records) is removed or changes meaning. Adding a record kind or a
field does not move it, so a consumer pinned to `schema: 1` keeps working
across additive releases. A consumer that does not recognize the value should
say so and stop rather than guess.

Adding a **value** to an enumerated field of [§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records) does not move `schema` either
— and here the reading rule is deliberately the opposite of the one above. A
consumer that meets an `outcome` it does not know **carries it through**: prints
it, stores it, passes it on, and keeps reading. The two unknowns are not the same
kind of unknown. An unrecognized `schema` says the stream as a whole may not mean
what the reader thinks it means, so stopping is the only safe answer; an
unrecognized `outcome` is one field of one record whose every other field still
means exactly what it says, and a reader that halts on it turns an additive
release into an outage. `waiting` ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)) arrived this way,
under `schema: 1`. `spent_visit_halt.reason_code` and `spent_visit_halt.hold`
are enumerated fields in this sense: a value added to either is carried through.

### 2.3. Agent Output

`agent_output` is a firehose and is **excluded by default** from both the
stdout stream and `runtime/events.jsonl`. `slot_assigned.log_path` names the
per-task log, which is the durable transcript ([§FS-rhei-run-tui.1.2](rhei-run-tui.spec.md#12-live-agent-traffic)), complete
unless storage refused a write to it: then the log marks the gap, and one
`message` record of level `warn` says so ([§FS-rhei-agent-log-failure.3](rhei-agent-log-failure.spec.md#3-one-warning-when-it-fails));
a consumer that wants the traffic reads that file. `--json-agent-output` opts
into inline delivery for callers that would rather have one stream than one
stream plus N files.

This keeps the event log bounded: a long run's structural history stays small
enough to replay in full, which is what makes attachment cheap
([§FS-rhei-run-headless.5](rhei-run-headless.spec.md#5-rhei-attach)).

### 2.4. Where `run_finished` Sits

`run_finished` marks the end of the **run loop**, and a consumer may treat it
as the terminator. It is not always the literal last line: the run still writes
a closing diagnostic or two after its loop ends — the frozen dashboard's path,
for one — and those arrive as `message` records after it. No `slot_*`,
`pass_*`, or `usage_reported` record ever follows it, so a consumer that stops
reading at `run_finished` has the whole run; one that reads on gets the closing
notes as well. `rhei attach` forwards them and then ends.

## 3. Durable Event Log

Every non-dry run writes `runtime/events.jsonl` with the same records the
`--json` frontend would emit, whichever frontend is actually selected. The file
is truncated at run start, appended one line at a time, and flushed after each
line so another process can follow it while the run is live.

It is the durable, replayable form of the run's event stream and is what
`rhei attach` reads ([§FS-rhei-run-headless.5](rhei-run-headless.spec.md#5-rhei-attach)). Like the journal
([§FS-rhei-run-tui.1.3](rhei-run-tui.spec.md#13-sink-implementations)), a write failure is a warning on stderr, never an
aborted run.

`runtime/transitions.log` is unchanged and remains the two-space-separated,
tail-friendly text journal. The two coexist deliberately: one is for a human
with `tail -f`, the other for a program with a JSON parser.

## 4. Dry Runs

`--json --dry-run` emits `message` records carrying the `would transition:`,
`manual-only:`, and no-work classification lines of [§FS-rhei-run.4](rhei-run.spec.md#4-dry-run), bracketed
by `run_started` and `run_finished`, and exits with the status [§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)
defines. A dry run writes no `runtime/events.jsonl` and publishes no run
descriptor, because it is side-effect-free — but the frontend the caller asked
for is still the frontend it gets, so [§FS-rhei-run-json.1](rhei-run-json.spec.md#1-selecting-the-format)'s "nothing else is ever written to
stdout" holds for a preview exactly as it does for a run. Initial validation
warnings use the same `message` records and startup ordering as a real run.

## 5. Exit Codes

`--json` does not change them. `rhei run --json` exits exactly as `rhei run`
does:

| Code | When |
|------|------|
| `0` | Every in-scope task is terminal — **or** the run halted with work remaining that is only deliberately waiting ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)), which without `--until-idle` is the same `0` |
| `1` | Work remains that needs a person or a repair, or the run itself errored |
| `2` | A usage refusal, including `--until-idle` alongside `--tui` or `--headless` ([§FS-rhei-run-tui.1.4](rhei-run-tui.spec.md#14-frontend-selection)) |
| `3` | **Idle** — produced only when `--until-idle` is selected ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)) |
| `101` | A panic |
| `128 + n` | A signal ended it ([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)) |

`3` is allocated once, identically on every supported platform, and nothing
else in `3..=99` is allocated anywhere in the CLI. It is the one thing about
this option that cannot be changed after release without breaking every caller
keyed on it.

The first row is the correction this table exists to make. "Non-zero when
progress halts" was never true of a run that halted with only gate-blocked work
left: such a run exits `0`, the same code as a finished plan, because a gate is
the plan working as authored. Without the option that collapse stands
unchanged; the option splits it for the caller who asked for the split, and
reclassifies nothing for anyone else.

The stream and the exit code are two answers to different questions and a
consumer should read both — with one caution for a new caller: a script that
passes `--until-idle` and reads "non-zero means trouble" will misread `3`.

## 6. Related Specifications

- [Run Command](rhei-run.spec.md) — the execution loop, flags, and exit codes
- [Run TUI Specification](rhei-run-tui.spec.md) — the event surface and frontend selection
- [Detached Runs](rhei-run-headless.spec.md) — `--headless`, `attach`, `stop`, `runs`
- [Errors Specification](rhei-errors.spec.md) — the JSON error envelope
- [Cost Accounting](rhei-cost-accounting.spec.md) — the `usage` payload
