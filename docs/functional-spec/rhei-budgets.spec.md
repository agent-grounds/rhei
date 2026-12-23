# FS-rhei-budgets: Bounded ticket travel, project invocations, and a day's spend

Every ticket may make a finite number of moves, every project may be admitted a
finite number of neural starts, and every project may be charged a finite
amount of measured spend in a day. All three bounds are in force on every plan
and every machine without anyone declaring anything, all three are visible with
their value and their source before the first agent starts, and all three stop
the work they bound where it stands rather than inventing an outcome for it.
This is the user-visible realization of [§REQ-bounded-neural-work](../requirements/bounded-neural-work.spec.md#req-bounded-neural-work-every-unit-of-neural-work-is-bounded-before-it-starts); [§AR-neural-admission](../architecture/neural-admission.spec.md#ar-neural-admission-one-serialized-account-beneath-every-neural-start)
owns the runtime boundary beneath it.

The spend bounded here is **measured** spend, read from the cost accounting
record a completed invocation already produces [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting).
Nothing in this specification qualifies a transport, brokers a request,
confines a process, or settles money: spend as a provider bills it is the
stricter grade and remains an obligation on `agent-grounds/rhei#460`. What is
added here is a ceiling over what this engine's own records say was spent
[§REQ-bounded-neural-work.6](../requirements/bounded-neural-work.spec.md#6-the-residual-gap).

## 1. The two counts and the day's spend

**Travel** is the number of applied transitions one ticket may make over the
lifetime of its identity. It is a property of the ticket, it is persisted with
the ticket, and it survives `rhei reset`, a copy of its document, and a
relocation of its document. A ticket's identity follows its **id**, not its
bytes: the account binds the pair (full rhei-qualified display id, metadata
file) to a ticket uuid, so a ticket placed or re-parented under a pair the
account has never bound is a genuinely new ticket identity with a travel bound
of its own ([§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity)), and a pair the account has already
bound keeps its history whatever placed it, including a ticket deleted and
re-placed at the same id ([§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal)). A ticket's document never
asserts an identity the account has not settled; `rhei instantiate` refuses a
template that declares one ([§FS-rhei-library.5](rhei-library.spec.md#5-placement-and-ticket-identity)).

**Invocations** are the neural starts a project may be admitted. They are a
property of the **project** — one durable account shared by every rhei of the
project, every member added later, every concurrent `rhei run`, and every nested
runtime of the project. A bare rhei is the single rhei of its implicit project ([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)).

**Spend** is the measured cost a project may be charged during one UTC day.
Like invocations it is a property of the **project**, and the same one durable
account holds it. Unlike either count it is an amount of money: admission
tallies no unit of it, and its value comes from the accounting record the
invocation produced [§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting).

Because travel is per identity, how many travel bounds a pipeline holds is
decided by its shape rather than by this page: one task with six states holds
one, and the same pipeline with three phases promoted to tasks holds three
([§FS-rhei-shape.5](rhei-shape.spec.md#5-what-promoting-a-phase-costs)).

Travel and invocations are integer counts. Neither is a duration and neither is
an amount of money. Neither is `visits:`, `attempts:`, or a poll counter: those
bound a state entry, and they may refresh or increment without touching either
count ([§REQ-bounded-neural-work.1](../requirements/bounded-neural-work.spec.md#1-the-five-levels)). Spend is the amount, held in integer
micro-units of the account's currency so that the arithmetic below stays exact
and no rounding accumulates [§FS-rhei-cost-accounting.5](rhei-cost-accounting.spec.md#5-pricing).

At every durable boundary, for each of the three:

```text
consumed + outstanding <= effective bound
```

## 2. Where a bound comes from

A requested value resolves **most specific first**, exactly as every other
setting resolves ([§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults)):

```text
plan or profile  >  project settings  >  machine-global settings  >  built-in
```

The resolved value is then clamped to the **active ceiling**, which is the
machine's value unless the machine has delegated that dimension to the project:

```text
active ceiling  = the project's value      if the machine sets clamp_projects: false,
                                              the key is transition_limit or invocations_per_day,
                                              and the project declares it
                = machine value or built-in, otherwise
effective bound = min(resolved value, active ceiling)
```

Where machine-global settings configure no value for a dimension, the built-in
default **is** the machine value and therefore the ceiling. There is no
unconfigured state in which any of the three dimensions is unbounded
([§REQ-bounded-neural-work.2](../requirements/bounded-neural-work.spec.md#2-bounded-by-default-refusing-nothing-that-runs-today)).

Requesting more than the machine allows is **never a validation refusal**. The
plan is valid, the effective bound is the machine's, and every surface that
reports the bound says so. Refusing it would make a template invalid on the
machine that did not write it; honoring it would let a template raise the cap of
the machine that pays for it.

Only the paying machine may hand the ceiling to the project, by setting
`defaults.clamp_projects: false` in its own settings file, and only for
`transition_limit` and `invocations_per_day`
([§REQ-bounded-neural-work.2](../requirements/bounded-neural-work.spec.md#2-bounded-by-default-refusing-nothing-that-runs-today), [§DF-delegated-count-ceiling](../decisions/functional/delegated-count-ceiling.md#df-delegated-count-ceiling-a-paying-machine-may-hand-the-two-count-ceilings-to-the-project)). Each key is decided on its own: where
the project declares the key, its value replaces the machine's as the ceiling,
whether it is higher or lower; where it does not, the machine's value or the
built-in stays the ceiling, exactly as on a machine that never set the switch.
The resolution order does not change. Under delegation the project's value is
the ceiling **and** the most specific settings value, so a plan or profile may
lower it but never raise it:

```text
machine 80, project 40, profile 60   ->  40 (requested 60 by the plan, limited by project settings)
machine 80, project 1000, no profile ->  1000 (project)
machine 80, project 1000, profile 300 -> 300 (plan)
```

On a machine that does not delegate, the first of those resolves to 60, as it
always has. `spend_per_day` and `invocation_lifetime_max` are never delegated:
whatever the switch says, the machine stays their ceiling.

The clamp is enumerated to exactly the two count dimensions and the spend
dimension. `agent_timeout`, `attempts:`, `visits:`, `poll.max_attempts`, and
every other setting keep their existing resolution and are not clamped by
anything here.

The first term of the chain above is not open to every dimension:
`spend_per_day` resolves on the **machine and project tiers only**
[§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys).

### 2.1. The settings keys

Four keys in the `defaults` block of global or project settings, and one that
only the machine's settings may carry
([§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults)):

| Key | Type | Built-in | Bounds |
|---|---|---|---|
| `transition_limit` | positive integer | `80` | applied transitions per ticket identity |
| `invocations_per_day` | positive integer | `200` | admitted neural starts per project per UTC day, in the window contract |
| `invocation_lifetime_max` | positive integer | `6000` | the ceiling on an explicit lifetime allowance |
| `spend_per_day` | positive number | `400.00` | measured spend per project per UTC day |
| `clamp_projects` | boolean, machine settings only | `true` | `false` makes a declared project `transition_limit` or `invocations_per_day` the ceiling in place of the machine's |

`clamp_projects` is not a bound but the machine's choice of whose value the two
count bounds are clamped to ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)). It does not reach
`invocation_lifetime_max` or `spend_per_day`, and it is refused by its presence,
whatever its value, anywhere but the machine settings file
([§FS-rhei-agents.1.1.1](rhei-agents.spec.md#111-defaults)).
Those places are either project settings home (`.agent-grounds/rhei/settings.json`
and the deprecated `.agents/rhei/settings.json`) and a state machine — at its
root, in its root `defaults`, or on or under any profile. In a state machine
`found in:` names the file and the field, such as
`states.yaml (profiles.reviewed.defaults.clamp_projects)`:

```text
error: `defaults.clamp_projects` may only be set in the machine settings file
       found in:  /work/forge/.agent-grounds/rhei/settings.json
       set it in: /home/me/.config/rhei/settings.json
```

The four built-in values are measured rather than chosen, and the measurement —
the definition of a healthy history, the observed maxima, the multiplier, and
what the evidence could not see — is recorded in [§REQ-bounded-neural-work.7](../requirements/bounded-neural-work.spec.md#7-the-defaults-are-measured-not-chosen) so
that a re-measurement can supersede them honestly. The spend number was
measured over a different corpus under a restated definition of healthy, which
[§REQ-bounded-neural-work.7.5](../requirements/bounded-neural-work.spec.md#75-the-spend-default-and-the-four-things-it-could-not-see) states separately for exactly that reason.

`invocation_lifetime_max` is a ceiling, not an allowance: nothing consumes it
and no project receives it. It clamps `rhei budget init` and every `adjust`.

`spend_per_day` is a **bare number** carrying no symbol and no currency code:
`400`, `25.00` and `9.5` are all accepted, to at most six decimal places, which
is the micro-unit the amount is held in. The currency is the account's own and
is fixed by [§FS-rhei-budgets.5.5](rhei-budgets.spec.md#55-one-currency-per-account), not by this key, because a machine setting
that named a currency could disagree with the records it is charged from and
nothing would say which of the two was wrong.

`spend_per_day` is the one key of the four a plan or a profile may **not**
declare; it resolves on the machine and project tiers only. A plan that could
raise a day's spend would be raising the cap of whichever machine paid for it,
which is the same reason `invocations_per_day` is not plan-declarable.

For the three counts, a value that is zero, negative, fractional, or the word
`unlimited` is a settings error naming the key. For `spend_per_day` a
fractional value is the point of the key, so the error is the narrower one:
zero, a negative, the word `unlimited`, or more than six decimal places.

### 2.2. `transition_limit` on a profile

A `profiles.<name>` entry may declare `transition_limit` alongside `initial` and
`allowed` ([§FS-rhei-states.8](rhei-states.spec.md#8-profiles)):

```yaml
profiles:
  reviewed:
    initial: draft
    allowed: [draft, agent-review, completed, cancelled]
    transition_limit: 40
```

The field is **optional**. A profile that declares none resolves the settings
chain above, so a machine that has never been configured still bounds every node
of every profile. A declared value is an inner value like any other: honored
when it is at or below the active ceiling, clamped and reported when it is
above. The active ceiling is the machine's, or the project's where the machine
delegated `transition_limit` to it ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)), so under delegation a
profile asking above the project's value gets the project's value.

Every node resolves a profile and therefore a travel bound, including the
virtual project root.

### 2.3. Provenance is two-valued

A reported bound carries two facts, because they answer different questions: the
**value source** is whoever set the requested value, and the **limiting source**
is whoever holds the active ceiling — the machine, or the project where the
machine delegated the ceiling to it — named only when that ceiling clamped it.

```text
transition_limit: 80 (built_in)
transition_limit: 40 (plan)
transition_limit: 100 (requested 500 by the plan, limited by machine settings)
transition_limit: 40 (requested 60 by the plan, limited by project settings)
```

The value sources are `built_in`, `machine`, `project`, `plan`, and `account` — `plan`
covering anything the plan's own state machine declares, such as a
`profiles.<name>.transition_limit`, because from the operator's side the plan is
what asked. `machine` is both a value source and, where it clamps, the limiting
source; a report never collapses the two, because "the machine set this" and
"the machine lowered this" send a reader to different files.

`account` identifies the stored lifetime invocation allowance established by
audited `rhei budget init` or `rhei budget adjust`, rather than a settings
value. It renders as `<allowance> (account)`. Its limiting source is null and
it carries no delegated ceiling. A daily setting supplies none of this
provenance, even with `clamp_projects: false`. A historical grant-time clamp
does not become a present limiter of the stored allowance.

The clamped form names the requester and the limiter in one line, and is the
same sentence on every surface that reports a bound:

```text
<key>: <effective> (requested <N> by the <value source>, limited by machine settings)
<key>: <effective> (requested <N> by the <value source>, limited by project settings)
```

Where the machine delegated, the view also says whose ceiling is in force, with
one ceiling row per delegated key and one policy row naming the delegated keys
and the machine file that delegated them. `<P>` and `<M>` stand for the project
and machine settings files actually read:

```text
transition_limit: 20 (plan)
transition_limit ceiling: 40 (project, <P>)
invocations_per_day ceiling: 500 (project, <P>)
count ceiling policy: delegated transition_limit, invocations_per_day by defaults.clamp_projects=false in <M>
```

The policy row lists only the keys actually delegated: a project that declares
`transition_limit` alone gets one ceiling row, and the policy row names
`transition_limit` alone. A key the project does not declare keeps the machine's
ceiling and gets no row. A machine that does not delegate gets neither row, so
its views read exactly as before.

## 3. The invocation contracts

A project's account holds exactly one contract at a time. They bound different
quantities and no surface describes one as the other.

### 3.1. The window contract

The default, and what a project has until it is explicitly initialized. It
bounds the invocations admitted **during the current window**, which is one UTC
calendar day beginning at `00:00:00Z`. It makes no claim about the project's
lifetime total.

The bound is `defaults.invocations_per_day`, resolved and clamped by [§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from).

### 3.2. The lifetime contract

What `rhei budget init` establishes. It bounds the invocations **ever admitted**
by the project, is persistent, and is never renewed by the passage of time. Its
capacity changes only through an audited `adjust` ([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)).

An explicit allowance is clamped by `defaults.invocation_lifetime_max` at `init`
and at every `adjust`.

The stored allowance supplies the invocation bound and its `account` value
source on stderr, invocation snapshots and halt events, and the run report's
Bounds table and halt lines. Reporting neither reclamps that allowance nor
changes admission, consumption or grant policy. Editing a daily setting cannot
raise it or change its provenance. Spend retains its daily contract.

The two contracts are mutually exclusive, and an explicitly initialized account
does not revert to the window contract. Reversion is **not offered**: the two
bound different quantities, so any mapping from a lifetime consumption to a
window consumption either strands the history or charges today for work done
months ago. If it is ever wanted its shape is fixed now — an audited `revert`
receipt that keeps the whole lifetime history and opens the current day already
fully consumed, so that reversion costs the rest of the day and can never mint.

### 3.3. The window is a key, not a refill

A day's capacity is never written, granted, or reset. Every reservation is
stamped with the UTC calendar day it was admitted in, and the remainder is
derived by replay:

```text
remaining = limit - consumed(today) - outstanding(today)
```

There is no renewal event, so there is nothing to forge, replay twice, or lose.
A reservation stamped `2026-09-24` stays stamped: midnight neither enlarges it,
revives it, nor moves its deadline. The new day simply has its own key.

The boundary is `00:00:00Z` and not local midnight, because daylight saving
makes a local day 23 or 25 hours long and the answer would differ per machine,
which [§REQ-cross-platform.2](../requirements/cross-platform.md#2-parity) forbids. It is a calendar day and not a rolling
24-hour window, because a rolling window would have to retain every timestamp
forever and could not answer "when does this renew?" in a halt message.

The clock is the system clock, **guarded by the highest day key the journal has
ever recorded**. A clock moved backwards keeps drawing on the recorded day and
mints nothing. A clock moved forwards does open a new day; that is the honest
residual, and an operator who can set the machine's clock can already set the
machine's settings key.

#### 3.3.1. Reading the clock from the environment

`RHEI_BUDGET_NOW`, when set, supplies the instant admission uses in place of the
system clock. Its value is an RFC 3339 timestamp with an explicit offset; a
value that does not parse is an error naming the variable, never a silent
fallback to the system clock.

It exists because the window is otherwise not testable on a portable fixture
without waiting for midnight ([§REQ-cross-platform.4](../requirements/cross-platform.md#4-portable-fixtures)), and it is given **exactly
the authority the system clock has and no more**: the highest-day-key guard of
[§FS-rhei-budgets.3.3](rhei-budgets.spec.md#33-the-window-is-a-key-not-a-refill) applies to it unchanged, so it can open a new day and can never un-spend a
recorded one.

### 3.4. The spend window

Spend is bounded per **UTC calendar day**, always. It is not a third invocation
contract and it does not follow the one the account holds: an account moved to
the lifetime contract by `rhei budget init` still has its spend bounded by the
day, because [§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget) grants no spend allowance for a lifetime
contract to bound.

The day key is the one [§FS-rhei-budgets.3.3](rhei-budgets.spec.md#33-the-window-is-a-key-not-a-refill) already defines, read through the one
clock seam of [§FS-rhei-budgets.3.3.1](rhei-budgets.spec.md#331-reading-the-clock-from-the-environment), and it is a key rather than a refill for
the same reasons. A day's spend capacity is never written, granted, or reset;
every amount is stamped with the UTC day it was charged in, and the remainder
is derived by replay:

```text
remaining = spend_per_day - consumed(today) - outstanding(today)
```

The highest-day-key guard of [§FS-rhei-budgets.3.3](rhei-budgets.spec.md#33-the-window-is-a-key-not-a-refill) applies unchanged, so a clock
moved backwards keeps charging the day already recorded and mints no money.

## 4. What spends a count

### 4.1. Travel

One unit per **applied edge** of the ticket, whoever selected it: an agent
outcome, a program's declared route, a callback redirect, an ordinary self-loop,
or a person running `rhei transition`. The transition ledger is authority-
agnostic ([§FS-rhei-transition-cmd.3](rhei-transition-cmd.spec.md#3-behavior)), and so is this charge — a manual path that
moved for free would be the bypass.

A fanout consumes **one** travel unit for the ticket's one applied edge,
however many arms it starts.

These spend no travel: a ticket's initial placement, a poll self-loop that is a
wait ([§FS-rhei-states.2.2](rhei-states.spec.md#22-semantics)), a completion that selects no edge, a stall, and a
refused admission.

### 4.2. Invocations

One unit per **admitted neural start**: every first spawn, every retry, every
neural poll attempt, and every arm of a fanout.

**Residual: the run loop admits a fanout's arms individually.** The account
supports the grouped, all-or-none form — either every arm reserves its unit and
the ticket reserves its travel unit, or no arm starts — and that is what an
account-level reservation of several arms does. The run loop does not yet use
it: it admits one resolved invocation at a time, so a fanout that cannot afford
every arm **starts the arms it can afford and refuses the rest**. The ticket
then waits on its own state for the arms that did not start. Nothing is leaked
and the visit is resumable: the first arm reserves the ticket's one travel unit,
later arms take an invocation unit alone, an edge that was never applied
releases the travel unit, and the next run that has capacity starts only the
missing arms before the ticket advances.

A retry costs **zero travel and one invocation**. A fresh visit refreshes
`attempts:` and never the project account.

An attended `rhei retry` grant ([§FS-rhei-retry.2](rhei-retry.spec.md#2-grant-and-refusals)) creates no travel, visit or
invocation headroom; every admitted granted attempt costs one invocation like
any other retry, and is refused when that account is exhausted.

The five non-spend exceptions of [§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget) — run interruption, a
withheld supervisor release edge, the poll-state exemption, a recognized
provider-limited invocation, and a recognized provider unavailability within
its cap of six — are exceptions to the **inner** attempt counter
and do not propagate outward. An attempt given back is an attempt, never an
invocation.

### 4.3. What spends neither

A program or a callback that Rhei starts is not a neural start and is not
charged an invocation; its applied edge still spends the ticket's travel unit
like any other. A program that calls a provider directly is the residual gap of
[§REQ-bounded-neural-work.6](../requirements/bounded-neural-work.spec.md#6-the-residual-gap).

`rhei run --no-agent` and `--no-program` start nothing and charge no invocation;
edges taken by callbacks still spend travel.

## 5. The project account

### 5.1. Where it lives

```text
<project-root>/.agent-grounds/rhei/budgets/<uuid>/
  journal.jsonl
  journal.jsonl.lock
```

`<project-root>` is the Panta project that discovers the plan as a member
([§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior)): a
`*.rhei.md` or a Directory Workspace among its immediate children, or its
`basin/`. For a bare rhei it is the execution root. Membership is read as the
loader reads it, never from where the plan's directory sits: a plan below a
project directory that the project does not discover — under its `runtime/`, in
a grouping folder or a reproducer's scratch directory — is a bare rhei with an
account of its own, and nothing it does is charged to, or appended to the
journal of, the enclosing project. Run from inside one of that project's agents,
it is the case of [§FS-rhei-budgets.7.2](rhei-budgets.spec.md#72-a-descriptor-minted-for-another-project): admitted unparented and noted once.

The directory is deliberately **outside `runtime/`**, so that [§FS-rhei-reset.2](rhei-reset.spec.md#2-behavior)'s wholesale
deletion of `runtime/` cannot reach it. It is machine state rather than authored
content, and `rhei init` seeds `budgets/` into the project's own `.gitignore`
([§FS-rhei-init.3](rhei-init.spec.md#3-ignore-rules)).

### 5.2. The journal

Every line is one UTF-8 JSON object with schema `rhei.budget.receipt.v1`,
carrying the project identity, a contiguous `sequence` starting at one, a
path-independent `receipt_id`, the SHA-256 of the exact preceding line's bytes,
the UTC instant, the actor, the receipt `kind`, the `window` day key where one
applies, and the kind's payload.

The `kind` vocabulary is closed: `initialize`, `identity`, `reserve`, `start`,
`release`, `transition`, `adjust`, and `spend`. Replaying a receipt id with
identical content is idempotent; replaying it with different content is
corruption. An unknown kind is retained and makes this build read-only until it
understands it.

A `reserve` receipt for a neural start additionally carries the worst case
reserved against the day, `spend_reserve_micro`, and the account's
`spend_currency`. They ride the existing kind because one transaction decides
them at one instant, and a build that predates them ignores payload keys it
does not know, so an account that has only ever reserved still reads on an
older build.

A `spend` receipt is the settle, and it has to be a kind of its own because
every other kind is appended *before* a measured cost can exist. It names the
`reservation_id` it settles, the `amount_micro` charged, the `currency`, and a
`basis` of `measured`, `unpriced`, or `unmeasurable` [§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle). At
most one `spend` receipt may name a reservation: a second naming the same
reservation with different content is corruption, and one naming a reservation
the chain does not hold is corruption. A build that does not know the kind
reads the account **read-only** rather than refusing it, which is what the
closed-vocabulary rule above already promises and what a downgrade across this
version is owed.

A `spend` receipt whose `basis` is `unpriced` additionally carries a
`pricing_context` naming what could not be priced and by which book, so the
journal alone says what the mark wants [§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced):

```json
"pricing_context": {
  "provider": "anthropic",
  "model": "claude-opus-5-5",
  "price_book_id": "foundation-site-2026-09-02",
  "price_book_path": "/work/prices.json",
  "price_book_source": "file",
  "missing_entry": true
}
```

Every member is present and may be `null` where it is unknown. `provider` and
`model` are the invocation's final pair as its accounting record names it.
`price_book_id` is the selected book's id [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection).
`price_book_source` is `file` for a caller-owned book named by `--prices` or
`defaults.prices`, `builtin` for the built-in book, `profiles` for a book
composed from profile prices, and `none` where no book was selected.
`price_book_path` is the path the caller-owned book was read from — never the
run's `runtime/accounting/prices.json` copy — and `null` for the other three.
`missing_entry` is `true` only where a known pair was checked against the book
and found no exact entry, `false` where the book has the entry but the usage
could not be priced by it (`not-applicable`, nothing measured), and `null`
where that cannot be established. No digest of the book is recorded: the id,
the path and the source are what a reader is told, and a group split on a value
the text never prints would read as two identical lines.

The context rides the existing kind for the same reason the reserve's fields
do: a build that predates it ignores payload keys it does not know. A `spend`
receipt written before it, or one whose basis is not `unpriced`, carries none,
and every surface reads such an unpriced receipt as the explicit unknown group
of [§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced). No receipt is rewritten to add one.

A ticket's identity is bound by **source path and content hash**, so several
live sources are tolerated only while their bytes agree. That is what makes a
*moved* ticket keep its travel, and only a moved one: agreeing bytes are what
distinguishes a relocated document from a conflicting one, and say nothing about
whether one identity has two live claimants, so a *copy* does not take the
travel of the ticket it was copied from [§FS-rhei-budgets.5.2.1](rhei-budgets.spec.md#521-one-identity-one-live-ticket). Two documents
claiming one identity with different content are a conflict rather than a fork.

The binding is also what a ticket carrying no identity is resolved *from*. A
ticket whose document names no identity is not therefore a new ticket: the
ledger is asked for a binding on this source path and display id first, and one
is minted only where there is none. That closes the one door left open by the
fact that a receipt and the document naming it are two writes rather than one —
a document whose write was lost after its receipts were durable would otherwise
be handed a second identity, and with it a second travel bound. Deleting
`budgetTicketId` by hand is the same case and gets the same answer: the history
comes back. The key is rhei's own and registered as one
([§FS-rhei-transitions.2.5](rhei-transitions.spec.md#25-keys-rhei-writes)), which
is also what keeps it out of the author metadata a query publishes. The display id is part of the key, because one document holds every
ticket of a rhei and a binding matched on the path alone would hand one ticket's
travel to its sibling — and the key may only move to a display id the document
no longer claims the identity under [§FS-rhei-budgets.5.2.1](rhei-budgets.spec.md#521-one-identity-one-live-ticket).

`rhei remove` leaves the journal exactly as it is: no receipt is appended,
rewritten or dropped, and no binding is released. A ticket with any receipt is
not untouched and cannot be removed at all ([§FS-rhei-remove.2](rhei-remove.spec.md#2-untouched)); one with a
binding alone keeps it, its `budgetTicketId` moving unchanged into the
retirement record ([§FS-rhei-remove.5.1](rhei-remove.spec.md#51-where-it-is-recorded)).

#### 5.2.1. One identity, one live ticket

A binding counts one uuid's travel against one display id, and that display id
may move: a renumbered task and a renamed plan file both carry their travel with
them. What it may not do is move while the display id it is counted against is
still claiming the uuid. A bound uuid is **refused** admission under a second
display id while more than one live ticket claims it.

One travel bound covers one ticket, so two tickets drawing on one binding is one
bound covering two — capacity created out of a copied task definition, for which
[§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity) allows no source: fresh travel comes from a
genuinely new ticket identity and from nothing else. The ticket that earned the
history is also the one that would lose it, because the display id the account
counts against would name the copy instead.

The edit itself cannot be read. One metadata file holds every ticket of a rhei,
so a definition copied onto a sibling and a definition renumbered in place are
the same bytes at the same path. What tells them apart is what the live sources
still claim, and that is the one fact this rule turns on — how many live tickets
name the uuid.

**More than one — refused.** The admission is refused under
[§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion)'s contract rather than as a halt: no arm is started, no edge
is applied, no task result is written, and the ticket stays in the state it is
in. No bound is what stopped it, so it carries the plain `error:` shape rather
than the six-row report of an exhausted bound:

```text
error: ticket 'plan.2' claims a budget identity the account holds for 'plan.1'
       identity:    7f3c1a90-5e21-4d8b-9a6c-bc5de10f12e7
       claimed by:  plan.1 and plan.2, both live in plan.rhei.md
       why:         one travel bound covers one ticket, and these two would
                    draw on one
       to fix it:   give whichever of these did not earn this history a fresh
                    `budgetTicketId` in its file; the account counts it
                    against 'plan.1'
```

It names both display ids, the uuid, and the file they are both live in, because
those are what a person needs in order to find the key they duplicated. It does
not name one of them as the copy: the refused ticket is usually the copy and
sometimes the ticket that earned the history, and which it is, is not in the
document. A whole-file copy puts them in two files rather than one — `plan.1`
and `work.1` claiming one uuid in two live documents whose bytes agree — and the
line then names both paths instead of one file name, because a bare name would
not locate either of them:
`claimed by:  plan.1 and work.1, live in <path> and <path>`. Its **one** remedy
— [§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion) requires exactly one — is a fresh `budgetTicketId` for
whichever of the two did not earn the history, in its file. Deleting a key is not
offered, because whether it resolves anything depends on which of the two takes
the next edge: in an account whose binding has already moved, a keyless ticket
resolves to the binding that moved and adopts it again. Writing a fresh key
resolves it whichever of them moves first, which is why that is the remedy
named.

**Exactly one, or none — permitted, and reported.** The display id the uuid was
counted against is gone from every live source, which is a move. The key follows
the ticket as it does today and the travel comes with it. What changes is that
the move is no longer silent: it is reported on the warning channel, beside the
edge that caused it.

```text
warning: travel for 7f3c1a90-5e21-4d8b-9a6c-bc5de10f12e7 now counts against 'plan.3'; it was
         counted against 'plan.1', which this plan no longer has
```

A move is the case the refusal cannot reach — delete the original's key and then
write it onto a second ticket, and the document says exactly one ticket owns the
identity — so without that line, travel following a heading edit in silence is
what would be left standing. The line is owed to what the journal did rather
than to what the edge did: the binding has moved durably by the time anything
else about that edge can refuse it, so a move whose edge then meets an exhausted
bound is reported all the same.

A ticket carrying no identity never reaches this rule. It resolves through the
binding on its own display id and source path, so the display id it then binds
is the one already recorded and the binding does not move: the lost-write case
of [§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal) keeps its answer.

That resolution is where the rule reaches its limit, and this point says so
rather than claiming otherwise. A renumber leaves the binding naming the id it
freed until the renumbered ticket takes its next edge, so a brand-new ticket
authored at that id before then resolves to the history that id had — and the
ticket that earned it is the second claimant from that moment on, and the one
refused. Declining the adoption is not the way out: that document is the same
bytes as the one a deleted key leaves beside a copy that still holds it, where
declining mints the ticket a second bound to spend beside the one it already
spent against and lets the copy move into the first — eight edges against a
bound of six, the capacity this point exists to deny. Between two documents that
cannot be told apart, the bound is what is kept. That is why the refusal names
both claimants and the display id the account counts the history against, and
leaves **which of the two earned it** to the person, who can tell.

A **retired** identity has no live claimant, and that does not free it: the
display id it was bound to is retired ([§FS-rhei-remove.5.2](rhei-remove.spec.md#52-what-a-retired-id-forbids)), and a live ticket
presenting the identity under any other display id is refused with the shape
above, naming the retirement record as the holder. Retirement is the end of an
identity, never a way to hand its bound to a new ticket.

### 5.3. The witness

A byte-identical copy of the committed receipts lives at
`$XDG_STATE_HOME/rhei/budget-authority/<uuid>/history.jsonl`, falling back to
`$HOME/.local/state` (or `%USERPROFILE%\.local\state`). It is keyed by the
project uuid, and beside the histories an index binds each uuid to the
canonical root that **holds** it — whose own `budgets/` contains that uuid — so
an absent project directory is still recognized.

Every charge compares the root presenting a uuid with that binding, before the
journal is opened and before anything is appended. A root is recorded when it
mints an account, when it adopts one, and when an account moves to it; a move
drops the roots that no longer hold the uuid. A second root is **refused** while
the bound one still holds it
([§FS-rhei-budgets.5.4.1](rhei-budgets.spec.md#541-a-second-root-presenting-the-account)),
so on one machine a uuid has at most one live root and one root writes its
history.

Where that directory is, is the operator's, but once it is set through
`XDG_STATE_HOME` it must be the same for every call on the project: that
variable also places the root guards
([§FS-rhei-recover.4.1](rhei-recover.spec.md#41-when-the-account-cannot-hold-a-lock)), and a call that moves it alone finds
no witness and adopts the journal. The one place the witness may **not**
be is inside the account it witnesses — a chain verifying against itself
verifies nothing — and that is what Rhei refuses. It does not require the state
directory to be outside the project.

The witness is not a second spendable balance. It exists so that an accidentally
lost tail is distinguishable from a fresh project: deleting the journal cannot
recreate capacity **while the journal that is left verifies**. Deleting the
journal **and** the witness is the stated residual of this design. Where an
operator's state directory happens to sit under a project root, that residual
narrows to one key: both copies are in the one tree, so removing the tree
removes both.

The condition is the whole of what `rhei budget forget` is
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)). It puts an audited
door where that residual already is rather than opening a second one: it
**refuses** every account whose journal is still there and is this root's own,
verifying or damaged, so no working balance is ever reset by it and no journal
that is this project's own is given up instead of reconciled. A journal ahead
of its witness requires the deliberate choice of [§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness), never silent adoption or rollback. The one present
journal it retires is a copy's claim on an account another root still holds,
and that retirement touches neither the witness nor the index, which are the
holder's ([§FS-rhei-budgets.5.4.1](rhei-budgets.spec.md#541-a-second-root-presenting-the-account)). It keeps the receipts rather than unlinking
them; it records who
retired the root, when, why and with what argv; and it retracts the root's
entry from the witness index, which the bare `rm -rf` leaves behind. Measured
against the residual it replaces, the bound is better guarded after the command
exists than before.

Retiring a root is not repairing an account and does not recreate the old one's
capacity: the receipts stay readable under a retired name, the path stops
resolving to any account, and the next admission establishes a new one at zero
consumed under the lawful **absent** path
([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)). Nothing
carries over, in either direction.

### 5.4. Absent, damaged, adopted

Three states, and the specification distinguishes them by name because they are
answered differently:

**Absent** — no `budgets/` directory and no witness claiming this canonical
root. It stays absent where the witness index still names the root or an empty
account directory is left, once the journal and the witness history are both
gone (the stated residual of [§FS-rhei-budgets.5.3](rhei-budgets.spec.md#53-the-witness)).
This is **lawful and silent**. The first thing the project is **charged**
for establishes it: an admission ([§FS-rhei-budgets.6.1](rhei-budgets.spec.md#61-the-transaction))
or an applied edge ([§FS-rhei-budgets.4.1](rhei-budgets.spec.md#41-travel)),
whichever comes first. That charge mints the uuid, creates the directory and the
witness, and writes the `initialize` receipt recording the resolved defaults,
all inside the one transaction it was already holding. No command is required,
no prompt is shown, nothing is printed, and establishment mints nothing.

A journal that is there but holds no receipt — zero bytes long, emptied or
recreated empty from outside rhei — records no history either: with no witness
history for its uuid, the account is absent too. An account directory that
holds only the incidental `journal.jsonl.lock` is an empty one in the sense
above. The first charge takes an empty journal as the account's own, under the
uuid its directory already names, rather than refusing it for being there. And
`rhei budget show` reports either state as an account not yet established, as
it reports any absent account ([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)).

**Damaged** — a witness exists for this root but the journal is absent,
truncated, or its hash chain does not verify; or the account this root presents
is held by another root; or the witness's tail was written from another root;
or the witness ends mid-receipt; or a valid journal strictly extends its
nonempty, whole-receipt witness ([§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness)).
New work is **refused**, naming both paths. This includes program states in
both sequential execution and the worker pool: account trust is verified before
creating the subprocess or recording an attempt start. It also comes before a
spent visit is reported ([§FS-rhei-agents.3.2.3](rhei-agents.spec.md#323-attempt-budget)), on agent states as on program
states and in sequential execution and the worker pool alike: where the visit
has no attempt left and the account is damaged, the run reports the account
refusal and not the spent-visit halt or its `rhei retry` advice, because no
`rhei retry` gets past a damaged account. Once the account is repaired, the
next run reports the spent visit. On refusal, task state,
poll counters, retry deadlines and attempt records stay as they were before the
run; repeated refused runs perform no program side effects. Verification spends
no invocation, reserves no neural capacity and does not establish an absent
account; programs retain the charging rules of
[§FS-rhei-budgets.4.3](rhei-budgets.spec.md#43-what-spends-neither).
This is a check before starting work, not a lock held for the subprocess's
lifetime or a guarantee against damage occurring after verification.

A damaged account is never repaired
automatically; what a refusal offers depends on which of seven sub-cases it is,
because they are not the same accident:

| sub-case | what is true | what the refusal offers |
|---|---|---|
| `journal_absent` | the journal file is not there at all | both readings, and one runnable command for each |
| `journal_truncated` | a journal exists but holds fewer receipts than the witness | restore it by copying the witness back |
| `chain_broken` | a journal's identity, sequence or hash chain does not verify, or two replay-valid histories diverge | restore it by copying the witness back |
| `held_elsewhere` | the uuid this root presents is bound to another root that still holds it | both roots, and `rhei budget forget` for this one ([§FS-rhei-budgets.5.4.1](rhei-budgets.spec.md#541-a-second-root-presenting-the-account)) |
| `foreign_tail` | the witness runs past the journal and that tail names another root | the other root, and setting the witness aside; never the copy ([§FS-rhei-budgets.5.4.2](rhei-budgets.spec.md#542-a-tail-written-from-another-root)) |
| `witness_torn` | the witness ends in bytes after its last newline, the fragment of an append cut short | keeping the witness and trimming it to its last whole receipt; never the copy ([§FS-rhei-budgets.5.4.3](rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt)) |
| `journal_ahead` | a replay-valid journal strictly extends a nonempty whole-receipt byte-prefix witness | inspect the unwitnessed tail, then deliberately accept or discard it; neither is a default ([§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness)) |

The copy is offered only where the witness ends in a whole receipt. A witness
that ends in a fragment carries it into whatever it is copied over, and the
account copied into is refused again with the same copy offered.

When a witness survives for this root, a wholly absent journal is
`journal_absent` — `witness_torn` where that witness ends mid-receipt — even if
its entire account directory, including the incidental `journal.jsonl.lock`, is
gone. A non-creating account open must give the same
missing-journal refusal and committed witness path and receipt context as when
only the journal file is missing; it must not blame the missing lock file.
This applies to `budget adjust` and to the unreadable-budget blocker reported by
`remove --dry-run` ([§FS-rhei-remove.2](rhei-remove.spec.md#2-untouched)). Both
continue to refuse the requested change, leave the account directory absent and
the witness bytes unchanged, and removal leaves the plan unchanged. Inspection
with `budget show` continues to report the same damaged sub-case and remedies
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)).

The names are the vocabulary a machine reader gets
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)) and the reason the
split exists. Where a journal is present **and its uuid is bound to this root,
or to no root that still holds it**, it **is** this project's journal. Only
when it is truncated or its chain is broken is restoration the remedy. A valid
extension is unwitnessed history requiring a choice, not evidence of a lost
journal tail. Two replay-valid histories diverge when neither is a byte prefix
of the other: `chain_broken` retains copy-back recovery, but text, account-open
refusals and JSON report both receipt counts and `diverges_at`, the sequence of
the first unequal receipt. Invalid chains retain their verification errors.
Where either ownership half fails, the journal or the tail
belongs to someone else, and the copy would import it.

Where the journal is **wholly absent**, that inference does not hold, because
two different things produce byte-identical state: this project's journal was
lost, or the path was previously held by a different project and this one is new
at it. Rhei cannot tell them apart — the distinguishing fact is the operator's
intent, and nothing on disk carries it — so it **does not choose**. The refusal
states both readings and names the command that answers each: copying the
witness back where the journal was this project's, and `rhei budget forget`
where the path was reused. It may **not** instruct the copy as the remedy: on a
reused path that instruction succeeds and silently charges a brand-new project
for the whole spend of the one that used the path before it, with no signal that
anything happened.

The three states stay three. Path reuse is not a fourth, because it is not
distinguishable from a rolled-back journal — which is the case this check exists
to catch — and a state the tool cannot detect is not a state it can answer. A
copy is not a fourth either: it **is** detectable, because the root it was
copied from still holds the uuid, and by the same reasoning that is what admits
it to the vocabulary — as a sub-case of **damaged**, not a state of its own.

**Adopted** — the journal is present and internally valid but this machine has
no witness: a project cloned from git, or the same project on a new machine. The
witness is written from the journal's own bytes, the root is recorded in the
index — so a later copy of it is detectable — and the run proceeds. This mints
nothing, because the consumed counts travelled with the journal. It is a
deliberate loosening: refusing every fresh clone would refuse work that runs
today, which [§REQ-bounded-neural-work.2](../requirements/bounded-neural-work.spec.md#2-bounded-by-default-refusing-nothing-that-runs-today) forbids. **The witness catches an
accidentally lost tail, not a hand-edited ledger**, and that is the whole of
what it claims.

#### 5.4.1. A second root presenting the account

A project copied with its `budgets/` directory — `cp -r` for a fixture, a backup
or an experiment — presents the original's uuid from a root the index does not
bind to it. What the index says about that uuid decides the answer, and one fact
on disk tells a copy from a move: whether the bound root's own `budgets/` still
**holds** the uuid.

| the index binds the uuid to | reading | answer |
|---|---|---|
| this root | its home | proceed |
| no root | **adopted** ([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)) | proceed, and record this root |
| another root that still holds it | **copy** — `held_elsewhere` | refused before anything is appended |
| only roots that no longer hold it — gone, holding another uuid, or holding no account | **move** | rebind to this root, drop the stale roots, warn once, proceed |

A copy is refused rather than given a fresh account, because either silent
answer creates something no one asked for. Proceeding writes the copy's
receipts into the original's history and locks the original out; minting would
make `cp -r` a way to restart a project at zero consumed, and
[§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity) names a copy of a plan among the things that
create no capacity. This is [§FS-rhei-budgets.5.2.1](rhei-budgets.spec.md#521-one-identity-one-live-ticket)'s argument one level up: a
copied ticket does not take the original's travel, and a copied project does not
take the original's account.

The refusal names the account, **this root**, and the **holding root**, says
that the charge would be written into the holder's history, and offers two
answers: `rhei budget forget <target> --reason <TEXT>` where this is a copy, and
moving or deleting the holder first where this root is meant to replace it. The
`<target>` is what the refused command was given, not this root ([§FS-rhei-budgets.10.1](rhei-budgets.spec.md#101-a-target-is-recognized-before-anything-is-read)).
The holder is untouched — its next charge proceeds as if the copy
had never been made. `rhei budget forget` in the copy retires the copy's claim
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)), and its next charge opens a fresh account at zero
consumed; the two projects then run side by side.

A **moved** project keeps its account and its history. Its first charge at the
new root prints one line on stderr and proceeds:

```text
warning: budget account panta:<uuid> moved to <this root>; it was held at <old root>, which no longer holds it
```

After a move the old path is free: a new project laid there gets a fresh account
rather than the moved one's, which lives on at its new root.

Deleting a copy's `budgets/` by hand still gives it a fresh account, as it gives
any root one. That is the residual [§FS-rhei-budgets.5.3](rhei-budgets.spec.md#53-the-witness) already states, and this
rule neither widens nor narrows it.

#### 5.4.2. A tail written from another root

A witness written to by a copy before [§FS-rhei-budgets.5.4.1](rhei-budgets.spec.md#541-a-second-root-presenting-the-account) refused it runs
past the original's journal, and the original reads as truncated. Where that
extra tail holds an `identity` receipt whose `source_path` lies outside this
root, the tail is not this project's lost history, and the account is reported
as `foreign_tail` instead of `journal_truncated`.

The refusal and `rhei budget show` name the other root and how many receipts in
the tail came from it, and **never** offer copying the witness over the journal:
that copy would write transitions this project never took and spend it never
made into its history. They offer one runnable command that moves the witness
aside under a kept name, keeping every byte; the next charge then adopts the
journal that is this project's own ([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)).

A tail that carries no `identity` receipt cannot be told apart from a tail this
project lost, so it stays `journal_truncated`, with the restore.

A tail that ends in a fragment ([§FS-rhei-budgets.5.4.3](rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt)) is still `foreign_tail`
when its whole receipts name another root: the set-aside moves the fragment
away with everything else. The fragment is not a receipt, so it is not counted
among the receipts the tail holds, and an `identity` in it is not read.

#### 5.4.3. A witness that ends mid-receipt

A witness **ends mid-receipt** when bytes follow its last newline: the
fragment of an append that was cut short. Whether those bytes parse does not
matter — a complete JSON object without its newline is an append that did not
finish, and replay refuses it for the same reason.

A charge whose append **fails** — a full disk, a file-size limit, a quota, on
the witness's side or the journal's — leaves no fragment: the command reports
its error, both files are as they were before the edge, and the same edge goes
through once the cause is gone, with nothing to repair ([§AR-neural-admission.4](../architecture/neural-admission.spec.md#4-the-chain-and-the-witness)
says how). What leaves a fragment is a process killed or a machine that loses
power mid-write, or a write made before that rule existed.

It is the sub-case `witness_torn`, decided after `held_elsewhere`, which is
settled before the journal is opened, and after `foreign_tail`, whose set-aside
already removes the fragment; and before `journal_absent`, `journal_truncated`
and `chain_broken`, which all offer the copy. A fragment is not a receipt:
what the recorded history holds — its receipts, first, last and invocations —
is read from the witness's whole receipts alone.

The refusal and `rhei budget show` name the witness and how many bytes follow
its last whole receipt, and offer one runnable command, the **trim**. It keeps
every byte of the witness under a name beside it,
`history-torn-<stamp>.jsonl`, stamped with the last whole receipt the way the
set-aside of [§FS-rhei-budgets.5.4.2](rhei-budgets.spec.md#542-a-tail-written-from-another-root) is, and then cuts the witness back to the
end of its last whole receipt — never to the journal's length. Where a
cut-short append made the tear the two are the same; where whole receipts sit
between the journal and the fragment, cutting to the journal would discard
receipts the witness exists to keep, and with them capacity already spent
([§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity)).

The cut shortens the file in place and never empties it first: an empty
witness reads as no witness, and a charge that landed in that window would
adopt the journal over the receipts past it. So the trim is spelled, in the
operator's own shell and with its paths quoted as every printed command is
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)):

```text
cp '<witness>' '<kept>' && dd if=/dev/null of='<witness>' bs=1 seek=<n>
copy "<witness>" "<kept>" && powershell -NoProfile -Command "$f=[IO.File]::Open('<witness>','Open','Write');$f.SetLength(<n>);$f.Close()"
```

The first under a POSIX shell, where `dd` with `seek` cuts the file with one
`ftruncate` and never opens it with `O_TRUNC`, and never through a `>`
redirection, which empties the file before writing it back. The second under
`cmd`, which has no command that shortens a file, as a single `SetLength`, with
a `'` in the path doubled for PowerShell. If the copy fails, `&&` stops the
command and nothing is cut.

The copy is **never** offered here, whatever the journal holds: copying a
witness that ends in a fragment writes the fragment into the journal, the
account is refused again as `chain_broken`, and the same copy is offered, now
changing nothing. Nor is the trim run for the operator: the next charge would
write to an account just found damaged before anyone looked at it, and the
fragment is the one record that a disk filled or a machine died mid-write.

After the trim the account is read again and answered as whatever it then is:
verified where the journal was the witness less the fragment, and otherwise
the sub-case the whole receipts make — `journal_ahead` with both deliberate
choices ([§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness)), `journal_truncated` or `chain_broken`
with the copy, which is then safe, or `journal_absent` with both readings. The
report says so. Where the journal is wholly absent, `rhei budget forget` is
offered beside the trim, because retiring keeps every byte, fragment included
([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)).

#### 5.4.4. A journal ahead of its witness

`journal_ahead` means the journal replays successfully and strictly extends a
**nonempty**, whole-receipt byte-prefix witness. Its extra receipts are
**unwitnessed**: a valid chain alone does not authorize committing them.
`held_elsewhere` wins before reading the journal, followed by `foreign_tail`
and `witness_torn`, before this comparison. A whole-receipt witness prefix
followed by a fragment is therefore `witness_torn`, offering only trim, and
becomes `journal_ahead` after trimming. A witness equal to the journal plus a
fragment trims to verified. Equal histories, missing/empty-witness adoption,
absent accounts, journal truncation and invalid chains keep their existing rules.
Unknown receipt kinds keep their existing read-only handling.

`budget show` in text and JSON reports both counts and the full ordered tail,
each receipt's sequence, kind and ticket. A ticket is its recorded display id,
otherwise its ticket identity, otherwise null (shown as no ticket in text).
The report warns precisely which range copying the witness back would discard,
and that discarding does **not undo task state**. It describes the tail's
charges: applied transitions per ticket, invocations and spend, in the units
and applicable lifetime/day windows of their bounds. Discard returns that
capacity; accepting commits those charges. Explicitly name tail `adjust` and
`release` receipts that raise headroom, and `identity` receipts whose recorded
`source_path` lies outside the resolved root, using the same containment test
as [§FS-rhei-budgets.5.4.2](rhei-budgets.spec.md#542-a-tail-written-from-another-root).

Run/account-opening refusals stay concise: both counts, the unwitnessed range,
counts by kind and the tickets involved, a receipt-loss warning, and a pointer
to `rhei budget show` for the full list. Do not enumerate each receipt in that
refusal; repeated receipts for a ticket must not grow it linearly. The full
details and both external recovery choices belong in inspection and refused
`forget`. Neither inspection nor refusal writes history, index or task bytes.
All classifier consumers share this decision: opening, retirement/forget,
init, adjust, manual transitions, removal's account check, and sequential/pool
agent or program admission. Bounds, settings, reset, retry and selection offer
no bypass; neither work nor forget silently accepts or resets this history.

Tell the operator to stop account writers, inspect the tail, choose **accept**
(journal over witness) or **discard** (`restore`, witness over journal), and
rerun `budget show`. Neither choice is a default or automatic repair. Each
offered remedy is one complete platform-quoted command, preserving **both**
original histories under distinct stamped kept names beside the witness,
through the existing kept-file mechanism, before replacing either live file.
Print those kept locations. Join every backup and replacement with `&&` so a
failed backup stops replacement. Existing kept originals must not be clobbered:
a collision must preserve them, by another kept name or refusal. Kept files
are outside `budgets/<uuid>/`; losing the journal and subsequently forgetting
the account must keep them through authority retirement.

The command shapes below use resolved paths and the platform's own quoting;
`<kept-journal>` and `<kept-witness>` are distinct stamped names beside
`<witness>`, never a journal-local recovery directory:

```text
test ! -e '<kept-journal>' && test ! -e '<kept-witness>' && cp '<journal>' '<kept-journal>' && cp '<witness>' '<kept-witness>' && cp '<journal>' '<witness>'
test ! -e '<kept-journal>' && test ! -e '<kept-witness>' && cp '<journal>' '<kept-journal>' && cp '<witness>' '<kept-witness>' && cp '<witness>' '<journal>'
if exist "<kept-journal>" (exit /b 1)
if exist "<kept-witness>" (exit /b 1)
copy /B /Y "<journal>" "<kept-journal>" && copy /B /Y "<witness>" "<kept-witness>" && copy /B /Y "<journal>" "<witness>"
copy /B /Y "<journal>" "<kept-journal>" && copy /B /Y "<witness>" "<kept-witness>" && copy /B /Y "<witness>" "<journal>"
```

The two Windows collision guards precede either Windows copy chain on the same
offered command line, joined with `&&`; a renderer may instead select fresh kept
names while preserving the same collision guarantee. These are external,
deliberate copies, not transactional repairs. Accepting
commits everything in the tail, including changes beyond charges; discarding
can remove real charges while transitioned task files remain as they are.
Retaining both originals permits a later reconciliation. No repair subcommand,
receipt format or automatic adoption is added.

### 5.5. One currency per account

A project account is denominated in exactly **one** currency, fixed by the
first receipt it holds that carries an amount. That is a `reserve`, so the
currency comes from the composed price book, which is validated before any
agent starts. An account that has never carried an amount has no currency yet
and takes the next one it is shown.

A run whose composed price book names a currency other than the one the account
already holds is **refused before any agent starts**, naming both currencies
and the account. Nothing is converted: an exchange rate is a fact about a day
that this ledger does not hold, and adding two currencies would make every
number above this line wrong without saying so.

This is the same answer [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection) already gives for a second
currency arriving in one accounting root, taken at a different boundary and for
a different reason — that check protects a rollup, this one protects a bound —
which is why the rule is stated here, where the account that holds the currency
is specified, rather than in the accounting specification.

## 6. Admission

### 6.1. The transaction

Immediately before every neural spawn, one boundary performs one ordered,
serialized transaction:

1. resolve the project, the ancestor reservation where there is one, and every
   bound in force with its provenance ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)), and **read** the ticket's
   identity from its document — reporting its absence rather than inventing one,
   because nothing may be minted before the ledger has been asked;
2. lock and verify the account, replay it, derive the current consumed and
   outstanding amounts for the active contract ([§FS-rhei-budgets.3](rhei-budgets.spec.md#3-the-invocation-contracts)), and
   **settle** the ticket identity against what was replayed: the document's own,
   else the binding the ledger already holds for it ([§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal)), else a
   fresh one;
3. check one travel unit for the ticket, one invocation unit per arm, and the
   worst case each arm may spend ([§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle)) against the effective
   bounds and against every ancestor envelope — in that order, so that a spawn
   standing at two bounds at once is refused on the count and reports the text
   it already reported ([§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion));
4. append and durably sync one reservation carrying every unit and every
   reserved amount, or refuse and append nothing;
5. only then create the subprocess.

One account held exclusively is what serializes competing processes, parallel
arms, and nested runtimes. Two racing `rhei run` processes cannot both take the
last unit.

A settled identity is written into the document only by step 4 succeeding, under
the document lock step 1 took and has held since. So the identity follows
**spending**: an admission that refused leaves the authored document
byte-identical, and a lost write is a recoverable state rather than a fresh
history, because step 2 will find the binding again.

### 6.2. Reserve, then settle

**For the two counts, the settle is monotone.** A reservation becomes
**consumed** once a start is recorded, confirmed or ambiguous, and is never
settled downward. `record_start` is appended immediately before the spawn call
and refined after it returns.

There is exactly **one lawful release** of a reserved invocation unit: engine-
side proof that no process could have started. That proof is the **absence of a
start record** for a reservation whose owning run is gone — established by
acquiring that run's execution-root lock. A reservation found outstanding with
no start record and a free execution-root lock is released by the next admission
on the same account, with `proof: "no_start_record"`. An execution-root lock that
exists but cannot be opened, or whose try-acquisition fails for any reason other
than another holder, was **not acquired and proves nothing**: the reservation
stays outstanding, and its spend reserve is not marked `unsettled` (below). A
reservation with a start record is settled consumed, ambiguous or not, forever.

Recovery therefore needs no command and no new lock: it is one step inside an
admission that already holds the account exclusively.

No event downstream of an admitted start, and no accounting or observational
record, can authorize, refund, or reverse a consumed invocation unit or an
applied travel unit ([§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)).

**For spend, the settle revises.** Money is not a count
([§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity)), and the monotone rule above is scoped to the two
counts in writing because a spend amount is *expected* to change exactly once.
What is reserved before a request is a worst case; what the day carries
afterwards is what the request cost. A settle that lowers it is an estimate
being corrected, not capacity being created, and it is the only write that may
lower an amount.

The worst case reserved for every neural start is a flat **20.00** in the
account's currency. It is not derived per model, because no agent profile
declares a token or a context limit to derive one from; it is the largest
single invocation this workspace has recorded, rounded up, and it carries no
margin of its own [§REQ-bounded-neural-work.7.5](../requirements/bounded-neural-work.spec.md#75-the-spend-default-and-the-four-things-it-could-not-see). Its size bounds the *in-flight*
exposure rather than the day's total, because a settled reservation gives it
back.

A settle has four outcomes, and only the first revises:

| what the invocation produced | what the day carries | mark |
|---|---|---|
| an accounting record priced with an amount | the measured amount | — |
| a record whose pricing is `unpriced` or `not-applicable` | the reserve | `unpriced` |
| no accounting record at all | the reserve | `unmeasurable` |
| a settle that could not be written | the reserve, left outstanding | `unsettled` |

The third row decides where the fallback has to be charged. Usage extraction is
not supported for every agent [§FS-rhei-cost-accounting.3.2](rhei-cost-accounting.spec.md#32-extraction-status), so for that class
no record is ever written and a settle never runs at all. The worst case is
therefore charged at the **reserve**, which always runs because admission
always runs. **No invocation is ever charged nothing.** A dimension that read
zero for every transport it cannot price would be silently absent for exactly
the transports no other bound watches.

The fourth row is best-effort preserved and never fails the run. An unsettled
amount is not stored as a mark but *derived*: a reservation carrying a spend
reserve, with no `spend` receipt, whose owning run is gone — the same test the
release step above already performs, on the same account under the same lock.
It stays outstanding, so a wrong day reads high rather than silently low, and
every surface of [§FS-rhei-budgets.9](rhei-budgets.spec.md#9-visibility) says how many there are.

A settle keeps what it knows about an unpriced invocation: the `unpriced`
receipt carries the pricing context of [§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal), taken from the
invocation's accounting record and the book the run selected. Carrying it
changes neither the amount charged nor the mark — the charge is still the
reserve, and an entry added to the book afterwards changes no charge already
settled [§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced).

A `spend` receipt settles money and nothing else. It releases no travel unit
and no invocation unit and changes neither count in either direction, so every
paragraph above this one is as true after a settle as before it.

#### 6.2.1. A fanout settles arm by arm

A fanout's arms are separate invocations, each admitted on a reservation of its
own [§FS-rhei-budgets.4.2](rhei-budgets.spec.md#42-invocations), so the table above is read once per arm. Each arm
settles **at its own exit, from its own accounting record, against its own
reservation**. The arm that finishes first is charged what its record says, and
nothing else is settled then: a sibling still running is charged neither the
reserve as `unmeasurable` nor the first arm's amount, which is another
invocation's cost. An arm that ends with no record is still charged the reserve
as `unmeasurable` at its own exit, as the third row says.

An arm that fails ends there, and that is its exit. An arm whose spawn fails,
or whose worker panics, has a start and no record, so it is charged the reserve
as `unmeasurable` there. An arm stopped after admission and before its start,
such as one whose required tooling is unavailable, has no start record, so its
reservation goes back there. None of them is left outstanding for a run that
has gone, where nothing would settle it.

What an admission records about one arm is that arm's too. A start is recorded
for the arm whose process is being created, and confirmed once *that* process
returns, not when a sibling's does. The descriptor of [§FS-rhei-budgets.7.1](rhei-budgets.spec.md#71-how-the-descriptor-reaches-a-nested-run) that an
arm hands its descendants names that arm's reservation, not the first arm's.

The visit's one travel unit [§FS-rhei-budgets.4.1](rhei-budgets.spec.md#41-travel) is the only thing its arms share. It is
held on the first arm's reservation for as long as any arm of the visit is still
running. The edge the last arm applies converts that unit, and the unit goes back
only where no edge was applied, once no arm of the visit is still running. An arm
that finishes first therefore gives back nothing a sibling still needs, and the
applied edge is never charged a fresh unit in place of the one admission held.

### 6.3. What never debits

`rhei validate` and `rhei run --dry-run` ([§FS-rhei-run.4](rhei-run.spec.md#4-dry-run)) resolve and report
every bound and preview what a pass would cost. They take no lock that mutates,
append no receipt, and debit nothing.

`rhei schedule` ([§FS-rhei-schedule.5](rhei-schedule.spec.md#5-read-only)) does less still: it projects invocations
under an assumed policy and consults no bound, balance or reservation at all, so
a projected schedule says nothing about whether the run it describes would be
admitted.

## 7. Nested runs

A nested `rhei run` **of the same project** inherits that project and its one
account through an authenticated ancestry path, and **opens no balance of its
own**. Every descendant admission charges the shared account and must
additionally fit its ancestor's reservation envelope and deadline.

An absent, finished, envelope-less, or exhausted ancestor is a typed refusal
before spawn, naming which of the four it is. Each nested neural start is
charged exactly once. A window renewal makes capacity available to new
admissions only: it never enlarges, revives, or extends the deadline of a
reservation an ancestor already holds.

Ancestry is the one door through which anything a program does is counted
([§REQ-bounded-neural-work.6](../requirements/bounded-neural-work.spec.md#6-the-residual-gap)).

An envelope bounds **the account that minted it**, and that is what decides the
one nested run which is no descendant at all. A `rhei run` whose own account is
not the one holding the ancestor was never inside that envelope, so opening a
balance in its own ledger is the *absence* of an envelope to escape rather than
an escape from one. Such a run is still counted — on its own project's bounds,
[§FS-rhei-budgets.7.2](rhei-budgets.spec.md#72-a-descriptor-minted-for-another-project) — and what [§REQ-bounded-neural-work.6](../requirements/bounded-neural-work.spec.md#6-the-residual-gap) forbids is work
counted **nowhere**. Reading that fallback as an escape hatch from the
requirement has it backwards: the hatch would be to charge an account this run
has no claim on.

### 7.1. How the descriptor reaches a nested run

Two variables are set **together** in the environment of every agent Rhei
starts, and they are one descriptor rather than two facts:
`RHEI_BUDGET_PARENT_RESERVATION` names the reservation that invocation was
admitted on, and `RHEI_BUDGET_PARENT_ACCOUNT` names the account that minted it.
A `rhei run` started inside that agent reads both, and asks whose the descriptor
is before asking what the ledger holds — identity first, then the journal
([§AR-neural-admission.6](../architecture/neural-admission.spec.md#6-ancestry)).
The three answers differ in kind:

- **The accounts match.** The reservation is an ancestor of this run, and the
  run places its own admissions under it. The descriptor carries no credential,
  because there is nothing to credential: a descendant charges the same account
  through the same locks, and the ledger is what decides whether the name it was
  given buys anything. A value naming a reservation this project's journal does
  not hold, or one that is not outstanding, is `ancestor_unavailable` before any
  spawn — which is why forging it buys nothing rather than buying a fresh
  balance.
- **The accounts differ.** The descriptor was minted for another project and
  names no ancestor of this run. This is not `ancestor_unavailable`, because
  nothing was unavailable: there was no ancestry to authenticate. The run is
  admitted unparented against its own account and says so once
  ([§FS-rhei-budgets.7.2](rhei-budgets.spec.md#72-a-descriptor-minted-for-another-project)).
- **`RHEI_BUDGET_PARENT_ACCOUNT` is absent.** The reservation is taken as an
  ancestor exactly as it is when the accounts match, refusal included. A parent
  too old to name its account is the only thing that produces this case, and it
  must lose nothing by it: the reservation variable's meaning and format are
  unchanged, so anything that worked before the account variable existed works
  after it.

A refusal on this path names **where the value came from** as well as which
value it was. `no such reservation` alone reads as damaged budget state and
sends a reader to the account directory rather than to the environment, which is
the wrong half of the machine.

### 7.2. A descriptor minted for another project

A run whose account is not the one holding the ancestor is admitted
**unparented**: it draws nothing against the exporter's envelope, it is not held
to the exporter's deadline, and the receipt it writes names no parent. It is not
thereby unbounded. It is held to its own project's three bounds of
[§FS-rhei-budgets.1](rhei-budgets.spec.md#1-the-two-counts-and-the-days-spend), resolved from that project's settings and clamped by the
machine ceiling ([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)), exactly as an unparented run always has
been.

The run says so **once**, as a note rather than a warning: nothing is wrong, and
a warning invites someone to fix what is working. Once per `rhei run` — not once
per admission and not once per pair of accounts — because the fact is a property
of the run's environment and does not change while the run lasts, so a plan of
thirty tickets repeats it no more than a plan of one. The note names the
reservation, the project the descriptor was minted for, and the account this run
charges instead, each by the directory a reader would recognize where that is
known and by uuid where it is not ([§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion)).

The entitlement to that note belongs to the run. Independent runs in the same
process each owe their own first note: starting, completing, or failing one run
must neither re-arm nor consume another run's entitlement. All admissions of
one run share its entitlement, in sequential and parallel execution and across
project roots; later admissions repeat nothing. Only a successful admission
whose ancestry was declined as foreign consumes the entitlement. An admission
that claims no ancestor or is placed under one consumes none.

This is the case that lets Rhei's own suite, and any `rhei run` of a plan
outside the ancestor's project, run from inside an agent at all: each resolves a
state root of its own, so each is a child of an account the descriptor was never
minted for.

## 8. Exhaustion

A refused admission starts no arm, applies no edge, writes no task result, and
leaves the ticket in the state it is in with its artifacts intact. This is the
existing stall contract of [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) and not a new one: `rhei run`
continues with the other claimable tickets, and the run exits non-zero once a
pass makes no progress, naming every halted ticket.

The halt names, in one place:

- the **dimension** — ticket travel, project invocations, or project spend;
- the **effective bound** and its **value source**, plus the **limiting
  source** when the value was clamped — the machine, or the project where the
  machine delegated the ceiling to it ([§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued));
- where the machine delegated the dimension's ceiling, a **ceiling** row naming
  the project file that holds it and the machine file that delegated it;
- **consumed**, **outstanding**, and **remaining**;
- the **accounting mode** — window, with its day key, or lifetime;
- exactly **one remedy**, the one that raises the limiter that actually stopped
  the work: the settings key in the file that holds the active ceiling when the
  ceiling limits, named by its path, the audited
  `rhei budget adjust` when an explicit lifetime allowance limits, and the
  **renewal instant** when the window limits.

It never offers an inner value the ceiling would clamp: telling an operator to
raise a plan field that cannot take effect sends them to the wrong file.

For a settings remedy, an effective bound **equal to its active ceiling**
already requires raising the ceiling holder: the machine settings file, or the
project settings file where the machine delegated that dimension. This holds
even when the project or profile requested exactly that value and no numerical
clamp occurred. Equality preserves the requester's value source and leaves the
clamped-request value absent, as specified in
[§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued);
the human halt and JSON `budget_halt` remedy both name the ceiling holder's
actual settings path. Raising only the inner request above that ceiling leaves
the effective bound unchanged. A request **strictly below** the active ceiling
keeps its own remedy — the project settings path or the node's profile — since
raising that request can still increase the effective bound up to the ceiling.

One shared `Remedy` choice supplies stderr's `to raise it:` row and
`budget_halt.remedy`; the report's Bounds halt lines read that recorded remedy.
Travel uses the active bound's settings/profile remedy. Window invocations
wait for their renewal instant when known, and otherwise use the active daily
bound's remedy. Spend waits for its daily renewal instant under either
invocation contract (falling back to its settings remedy if no instant can be
derived). Ordinary window, travel and delegated-ceiling behavior is unchanged.

Lifetime invocation halts never pass an `account` bound to `Bound::remedy()`.
When the stored allowance is below `bounds.lifetime_max.effective`, the remedy
is the existing target-specific audited command:
`run ` followed by the backtick-quoted
`rhei budget adjust <TARGET> --invocations <N> --reason <TEXT>`.
When the allowance equals or exceeds that ceiling, take the key and file from
`lifetime_max`'s own remedy: the machine file, or the project file where the
project lowered the ceiling. For one required ceiling edit, the single ordered
remedy sentence is:

```text
set `defaults.invocation_lifetime_max` in <file> above <allowance>, then run `rhei budget adjust …`
```

If more than one current lifetime-maximum setting prevents a grant above the
stored allowance, keep that own-remedy edit first and supplement it with every
other required edit before the one audited adjustment. The machine's maximum
(including its built-in fallback) and any declared project maximum are
independent constraints: each at or below the allowance must be raised, even
when the allowance exceeds both unequal maxima. Name only required edits, with
no duplicate file paths; after the primary edit, order additional edits machine
then project. For equal project and machine maxima, both equal to the allowance,
the one sentence is:

```text
set `defaults.invocation_lifetime_max` in <machine file> above <allowance>, set `defaults.invocation_lifetime_max` in <project file> above <allowance>, then run `rhei budget adjust …`
```

The adjustment command retains the effective run target and its shell quoting
on both paths. Raising the setting alone grants no lifetime capacity: only the
subsequent audited adjustment raises the allowance
([§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity)).

Every settings remedy names the file by the path rhei actually read, on every
machine: the machine settings file as the loader opens it, expanded
(`~/.config/rhei/settings.json`), or the project settings file the loader chose —
the deprecated `.agents/rhei/settings.json` where that is the one it read, not
the current home. A remedy that named a file by its role would leave the reader
to work out which of two project homes is meant, and that is the question the
remedy exists to answer.

The labels are fixed, so that one halt reads the same on every surface:

```text
error: ticket 'plan.1' has spent its travel bound
       dimension:   ticket travel
       bound:       4 (machine)
       consumed:    4  outstanding: 0  remaining: 0
       mode:        per ticket identity
       to raise it: set `defaults.transition_limit` in /home/me/.config/rhei/settings.json
```

A clamped bound carries the requester as well, in the one line of
[§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued), and the remedy still names the limiter rather than the
requester:

```text
       bound:       100 (requested 500 by the plan, limited by machine settings)
       to raise it: set `defaults.transition_limit` in /home/me/.config/rhei/settings.json
```

Where the machine delegated the dimension's ceiling to the project
([§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from)), the halt gains one row, `ceiling:`, directly after
`bound:`, and the remedy names the project's file. `<P>` and `<M>` stand for
the project and machine settings files actually read:

```text
       bound:       20 (plan)
       ceiling:     40 (project, <P>; delegated by defaults.clamp_projects=false in <M>)
       consumed:    20  outstanding: 0  remaining: 0
```

```text
error: ticket 'forge.3' has spent its travel bound
       dimension:   ticket travel
       bound:       1000 (project)
       ceiling:     1000 (project, /work/forge/.agent-grounds/rhei/settings.json; delegated by defaults.clamp_projects=false in /home/me/.config/rhei/settings.json)
       consumed:    1000  outstanding: 0  remaining: 0
       mode:        per ticket identity
       to raise it: set `defaults.transition_limit` in /work/forge/.agent-grounds/rhei/settings.json
```

A dimension the machine did not delegate has no `ceiling:` row, so a halt on a
machine that never set `clamp_projects` has exactly the rows above.

A window-limited halt replaces the remedy with the instant the window renews,
because nothing an operator does is needed and saying otherwise would send them
to a settings file for a wait:

```text
error: project 'panta' has spent today's invocation capacity
       dimension:   project invocations
       bound:       200 (built_in)
       consumed:    200  outstanding: 0  remaining: 0
       mode:        window (2026-09-24Z)
       renews at:   2026-09-25T00:00:00Z
```

A spend halt has the same six rows and the same labels. Its remedy is the
renewal instant, because spend is bounded by a window [§FS-rhei-budgets.3.4](rhei-budgets.spec.md#34-the-spend-window) and
the rule above does not change for being about money — which costs the halt the
chance to mention `defaults.spend_per_day`, and is the accepted price of one
halt reading the same on every surface:

```text
error: project 'panta' has spent today's measured budget
       dimension:   project spend
       bound:       $25.00 (machine)
       consumed:    $6.22  outstanding: $20.00  remaining: $0.00
       mode:        window (2026-09-26Z)
       renews at:   2026-09-27T00:00:00Z
```

Two things in that shape are particular to spend. `outstanding:` carries the
worst case of the request that was just refused, added to whatever the day
already held outstanding, because consumed alone never reaches a spend
ceiling — what reaches it is consumed plus the next reserve, and a halt whose
arithmetic the reader cannot do has not said what stopped the work. And every
amount is written in the account's currency [§FS-rhei-budgets.5.5](rhei-budgets.spec.md#55-one-currency-per-account): `$` before
the number for USD, the code after it otherwise, as in `25.00 EUR`.

A spend halt carries **one optional row**, present only where some part of the
day was charged at the fallback rather than measured, so a fully measured halt
has exactly the six rows above:

```text
       estimated:   2 unpriced, 1 unmeasurable, 1 unsettled (charged at $20.00 each)
```

It sits between `consumed:` and `mode:`, because it qualifies the numbers above
it. A mark with no members is left out of the list rather than printed as a
zero.

### 8.1. Naming what was unpriced

An `unpriced` mark wants a price-book entry [§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle), and a count
alone does not say which. Price entries match provider and model exactly
[§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection), so naming the pair and the book that lacked it
names the fix. Wherever the `estimated:` row counts `unpriced` invocations, it
therefore also names them, from the `pricing_context` their `spend` receipts
carry [§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal) — the journal alone answers it, so the naming
survives an accounting directory that was deleted or reset.

The row's first line is unchanged. Beneath it come **continuation lines**,
aligned under the value column, one per **book group**: the window day's
unpriced receipts grouped by `price_book_source`, `price_book_id`,
`price_book_path` and `missing_entry`. A halt where two models were unpriced by
one book reads:

```text
error: project 'panta' has spent today's measured budget
       dimension:   project spend
       bound:       $400.00 (built_in)
       consumed:    $400.00  outstanding: $20.00  remaining: $0.00
       estimated:   20 unpriced (charged at $20.00 each)
                    anthropic/claude-opus-5-5 (10), anthropic/claude-sonnet-5-5 (10) have no entry in price book foundation-site-2026-09-02 (/work/prices.json)
       mode:        window (2026-10-26Z)
       renews at:   2026-10-27T00:00:00Z
```

A continuation line is never wrapped, so a reader can match one with a single
`grep`. Its parts are fixed:

- **A pair** is `<provider>/<model> (<count>)`; a receipt whose context names
  no provider or no model is `an unknown model (<count>)`. Pairs are listed
  ascending by provider then model, an unknown model first, joined by `, `.
- **A book** is `price book <price_book_id> (<where>)`, where `<where>` is the
  path the book was read from for `file`, `built-in` for `builtin`, and
  `composed from profile prices` for `profiles` [§FS-rhei-cost-accounting.5.1](rhei-cost-accounting.spec.md#51-price-book-selection).
- **The clause** follows `missing_entry`:

  | context | continuation line |
  |---|---|
  | `missing_entry: true` | `<pairs> has no entry in <book>` for one pair, `have` for more |
  | `missing_entry: false` | `<pairs>: <book> has an entry, but no measured usage could be priced` |
  | `missing_entry: null`, a known book | `<pairs>: could not be checked against <book>` |
  | `price_book_source: "none"` | `<pairs>: no price book was selected` |
  | no `pricing_context`, or a `price_book_source` of `null` | `<count> with no pricing context (settled before rhei recorded one)` |

  The last row is a receipt written before receipts carried a context. Rhei
  never reconstructs one from today's targets or books: what was not recorded
  stays unknown, and is said to be.
- Book groups are ordered by `price_book_source`, `price_book_id`,
  `price_book_path` and then `missing_entry`, each ascending with a missing
  value first, so the receipts without a context come first.

Only `unpriced` is named. `unmeasurable` and `unsettled` keep their counts in
the first line and gain no continuation: neither has a price-book entry that
could fix it. A row with no `unpriced` member has no continuation line, so a
day of only `unmeasurable` or `unsettled` charges reads exactly as before.

The halt still names exactly one remedy, the renewal instant. The continuation
lines are not a second remedy and no `pricing:` or `to price it:` row is added
[§REQ-bounded-neural-work.5](../requirements/bounded-neural-work.spec.md#5-exhaustion-is-a-halt-where-the-ticket-stands): they qualify `estimated:`, the way `estimated:`
qualifies `consumed:`. **Adding the missing entries does not change charges
already settled.** A receipt is never rewritten and no reserve is refunded
[§REQ-bounded-neural-work.4](../requirements/bounded-neural-work.spec.md#4-nothing-creates-capacity); the book is consulted by invocations that settle
after it changes, so the entry prices tomorrow's work and the window renews
today's.

## 9. Visibility

Lifetime invocation snapshots and halts agree on the stored allowance,
`value_source: account`, null limiting source, and absence of a daily delegated
ceiling. Stderr and the report's Bounds table and halt lines render these same
facts; the halt lines use the event's remedy from
[§FS-rhei-budgets.8](rhei-budgets.spec.md#8-exhaustion). Existing historical
journals and reports are preserved without migration or rewriting.

Every bound in force is visible with its value and its source **before** capacity
is spent, on every surface that already shows autonomous work:

- **`rhei validate`** reports each bound in force with its value and provenance,
  on the warning channel and in the report order of [§FS-rhei-validate.4](rhei-validate.spec.md#4-behavior). It
  never fails a plan for asking above the ceiling.

Wherever a view lists the bounds — `rhei validate`, `rhei budget show`, the run's
text summary and the run report — it follows them, where the machine delegated a
ceiling, with the ceiling and policy rows of [§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued), once per view
and never per spawn. The run's JSON and TUI records carry the same facts as
fields ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)).
- **`rhei run`** text and TUI show each bound with consumed, outstanding, and
  remaining amounts, updating as receipts are written rather than only at
  exhaustion ([§FS-rhei-run-tui.1.1](rhei-run-tui.spec.md#11-event-surface)).
- **`rhei run --json`** carries the same facts as records with stable reason
  codes ([§FS-rhei-run-json.2.1](rhei-run-json.spec.md#21-records)).
- **the run report** records the starting and ending snapshot of all three
  dimensions, every reservation the run made, and the exact halt reason
  ([§FS-rhei-run-report.3.1](rhei-run-report.spec.md#31-layout)).

An account-verification refusal before a program start is a failed run, with
the existing account diagnosis, paths and recovery guidance in its durable run
report. The report must name that refusal as the halt reason rather than report
normal completion or classify the refused task as waiting on its external poll
dependency. It must not record a spawn, exit or transition that did not happen.

Every surface that carries the spend dimension carries the account's currency
with it, and says how much of the day was charged at the fallback rather than
measured, by the three marks of [§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle).

Every surface that counts `unpriced` invocations also names them, by the book
groups of [§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced) read from the journal: the halt and `rhei budget
show` as continuation lines, the run report in one line, and the run's JSON as
`unpriced_details`. The TUI's bound line, which shows no mark today, gains
none.

Where cost accounting also exists for a run, the two are still reported side by
side and neither is described as the other. Accounting only measures, prices
and rolls up: it resolves no ceiling and refuses no spawn, and **where its
extraction fails the counts are unaffected**. That sentence is the whole of the
distinction and it is unchanged. What is new is that one dimension of the
budget is now *charged* from those records rather than only displayed beside
them, and it is the dimension whose unit is money rather than a count. Where
extraction fails, that dimension is charged the worst case rather than nothing
[§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle) — which is a fact about the bound, not a change to what
accounting measured.

### 9.1. In the roster

`rhei roster` ([§FS-rhei-agents.1.1.7](rhei-agents.spec.md#117-inspecting-the-effective-roster)) shows each of the four keys of
[§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys) that a layer supplies with the value that layer wrote: the
layer its `provenance.defaults.<key>` names, global or project alike, under
`defaults` in `--json` and beside the same `[origin]` in the text Defaults.

- The three counts are JSON integers. `spend_per_day` is a JSON number in the
  key's own unit, equal to 25 for settings `25` and to 9.5 for `9.5`, never the
  micro-units it is held in; the text prints it as `rhei validate` does, `25.00`.
- An explicit `null` stays `null` with the layer that wrote it, and a key no
  layer supplies stays absent from both objects.
- It reports the merge, not the clamp of [§FS-rhei-budgets.2](rhei-budgets.spec.md#2-where-a-bound-comes-from): a project
  `invocations_per_day: 150` under a machine `100` reports `150` from `project`,
  since the roster performs no second merge. The bound in force is what
  `rhei validate` and `rhei budget show` report.

## 10. `rhei budget`

```text
rhei budget init <TARGET> --invocations <N> --reason <TEXT>
rhei budget show <TARGET> [--rhei <ID>] [--format text|json]
rhei budget adjust <TARGET> --invocations <N> --reason <TEXT>
rhei budget forget <TARGET> --reason <TEXT>
```

All four resolve the whole project and its single account even when the target
is one member rhei, and `--rhei` narrows display only.

`init` moves the project from the window contract to the lifetime contract with
the given allowance, clamped by `defaults.invocation_lifetime_max`. It is
optional: a project that never runs it is bounded by the window contract and is
never refused for not having run it.

`show` is read-only and reports, for each of the three dimensions, the
effective bound, its value source and limiting source, consumed, outstanding,
remaining, the contract in force, the window day key where one applies, the
account's health, and the project identity. For spend it reports the amounts in
the account's currency and additionally how much of the day was charged at the
fallback rather than measured, by the three marks of [§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle).
Where the machine delegated a ceiling, the text report follows its bound lines
with the ceiling and policy rows of [§FS-rhei-budgets.2.3](rhei-budgets.spec.md#23-provenance-is-two-valued).

Under `--format json` each entry of `bounds` carries `effective`, `source`,
`requested`, and `limited_by`, which is `"machine"` or `"project"` — whoever
holds the ceiling that clamped it — and `null` where nothing clamped. A delegated
key's entry also carries `ceiling`, `{ "value", "source": "project", "path" }`,
and the report carries `ceiling_policy`, `{ "delegated": [<keys>], "setting":
"defaults.clamp_projects", "path": <M> }`. Both are absent where the machine
delegated nothing, so a machine that never set the switch reads the same report
as before.

The marks go on their own line beneath the spend line, in the words the halt
uses, and the line is absent where the whole day was measured:

```text
project spend: $20.00 consumed + $0.00 outstanding / $400.00; $380.00 remaining (window (2026-09-26Z))
  estimated:   1 unpriced (charged at $20.00 each)
               anthropic/claude-opus-9 (1) has no entry in price book builtin-2026-05-20 (built-in)
```

The continuation lines are the halt's [§FS-rhei-budgets.8.1](rhei-budgets.spec.md#81-naming-what-was-unpriced), word for word, and
aligned under this line's value column rather than the halt's.

Under `--format json` the `spend` object carries them as `unpriced_details`, an
array with one entry per distinct pricing context — the six members of the
receipt's `pricing_context` [§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal), `null` where unknown, plus
the integer `count` of receipts that share it:

```json
"unpriced": 20,
"unpriced_details": [
  { "provider": "anthropic", "model": "claude-opus-5-5",
    "price_book_id": "foundation-site-2026-09-02", "price_book_path": "/work/prices.json",
    "price_book_source": "file", "missing_entry": true, "count": 10 },
  { "provider": "anthropic", "model": "claude-sonnet-5-5",
    "price_book_id": "foundation-site-2026-09-02", "price_book_path": "/work/prices.json",
    "price_book_source": "file", "missing_entry": true, "count": 10 }
]
```

Entries are ordered by `price_book_source`, `price_book_id`, `price_book_path`,
`provider`, `model` and `missing_entry`, each ascending with `null` first. The
counts sum to `unpriced`, and the array is empty, never absent, where nothing
was unpriced. A receipt without a context is one entry whose six members are
all `null`. Every existing member of the object is unchanged.

`init` and `adjust` take no spend argument and gain none. There is no spend
allowance to grant: spend is bounded by a window always [§FS-rhei-budgets.3.4](rhei-budgets.spec.md#34-the-spend-window),
and a window is renewed by the passage of time rather than by an audited grant.

`adjust` changes the allowance and never consumption. Every adjustment is
audited: it records the actor, the UTC instant, the old and new values, the
reason, and the exact argv. A request **above** the ceiling is clamped and
reported, never refused for being high. A request **below** `consumed +
outstanding` is refused, because it would put a project in deficit for work
already done.

Lowering the machine's ceiling is always lawful and is not an `adjust`: it
erases no recorded consumption and rewrites no receipt. It removes headroom
until the effective bound again exceeds consumption — by a raise, or, in window
mode, by the next window under the new ceiling.

A command that cannot verify the account reports it as damaged ([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)) and
performs no mutation. `show` is the command that has to satisfy that in every
sub-case, because it is the one a refusal sends an operator to: it may not fail
to open an account it was asked to describe. On an account it cannot verify it
**reports** — naming the journal path, the witness path, what the recorded
history holds, and one runnable command per available remedy — writes nothing,
creates no account, directory, journal or receipt, and exits non-zero. An account whose journal is wholly absent
is the case where there is nothing to open at all, and it is reported like any
other rather than refused for the missing file. **Runnable** is literal: in that
sub-case the directory the journal belongs in is missing too, so the restore is
offered as the one command that creates it and copies — a remedy that fails with
`No such file or directory` is the ticket's own complaint in miniature.

An **absent** account is not damaged, and `show` does not describe it as an
account it failed to read. It says the project has no budget account yet, names
the charges that establish one and `rhei budget init`, writes nothing, and exits
non-zero — whether the account directory is gone, holds only its lock file, or
holds a journal with no receipt in it ([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)). And since `show`
is where a refusal sends the operator, no refusal `show` raises sends them back
to it: its help is one of the next actions [§FS-rhei-errors.1.2](rhei-errors.spec.md#12-help) allows, and never
`rhei budget show`, the command they have just run.

Literal on the operator's own platform, too, because a command line is for the
shell they are holding. The restore is spelled in that shell — `mkdir -p … && cp
…` under a POSIX shell, `mkdir … && copy …` under `cmd`, where neither `cp` nor
`mkdir -p` exists — and so is the trim, `cp … && dd if=/dev/null of=… bs=1
seek=<n>` under a POSIX shell and `copy … && powershell … SetLength(<n>)` under
`cmd` ([§FS-rhei-budgets.5.4.3](rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt)); every path any printed command interpolates is quoted in
that shell's own form. The quoting is not cosmetic: unquoted, a project path
holding a space makes `mkdir -p` read two words and create a directory tree
relative to wherever the operator happened to be standing, so the offered remedy
fails *and* writes outside the path it named.

The account's `health` is a closed vocabulary of two values, `verified` and
`damaged`. Where it is `damaged` the report additionally carries the `damage`
sub-case — one of `journal_absent`, `journal_truncated`, `chain_broken`,
`held_elsewhere`, `foreign_tail`, `witness_torn`, `journal_ahead`, the seven of [§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted) — and where it is `verified` there is no `damage`
to carry. A reader may depend on both: neither gains a value without this
section gaining it too.

Under `--format json` a `show` that cannot verify the account emits the
machine-readable error object of
[§FS-rhei-errors.5](rhei-errors.spec.md#5-machine-readable-errors) on stderr and
nothing on stdout, carrying the same facts the text report states as named
members beside `message` and `help`: `health`, `damage`, `project_id`,
`project_root`, `account`, `journal`, `witness`, `receipts`, `invocations`,
`restore`, and `forget` where the sub-case admits one; `held_by`, the holding
root, under `held_elsewhere`; `foreign_root`, the root the tail came from,
under `foreign_tail`; and `trim`, the command of [§FS-rhei-budgets.5.4.3](rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt), under
`witness_torn` and nowhere else. `witness_torn` carries no `restore`, and
carries `forget` only where the journal is wholly absent. `trim` is a member of
its own because `restore` means copying the witness over the journal to every
reader, and a cut of the witness under the same name would give one member two
opposite meanings. `receipts` counts whole receipts: a fragment is not one, and
neither `receipts` nor `invocations` reads it. A harness reading a
damaged account gets one shape whichever state it finds, rather than prose it
cannot parse — and `project_id` and `account` mean there exactly what they mean
in a verified report, the identity and the account **directory**, whether or not
that directory is there.

For `journal_ahead`, `receipts` remains the witness's whole-receipt count;
`journal_receipts` is the journal count and `unwitnessed_receipts` is the full
ordered array of `{sequence, kind, ticket}` described in
[§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness).
`accept` carries the complete journal-over-witness command; `restore` keeps its
witness-over-journal meaning and includes the backups, with the receipt-loss
warning in message/help. There is no `forget` or `trim` in this sub-case.
True divergence adds `journal_receipts` and `diverges_at` while retaining
`chain_broken` and `restore`. Existing members never change meaning. Text and
JSON carry the same charge/headroom/foreign-identity facts, without prescribing
additional JSON member names. Output routing, nonzero exit, read-only
inspection and `show --rhei` narrowing display only remain unchanged.

So does `project_root`, and its spelling is fixed for both health states: it is
the target as the operator spelled it, which is what the text report's
`Project:` line prints beside the identity. Everything that names where bytes are
or which identity owns them is spelled **resolved** instead — `account`,
`journal`, `witness`, and the restore, set-aside and trim the report offers,
because each of those commands is a filesystem operation on those bytes.

The `forget` the report offers, in text and as the JSON `forget` member, is a `rhei budget`
command line and names the command's target ([§FS-rhei-budgets.10.1](rhei-budgets.spec.md#101-a-target-is-recognized-before-anything-is-read)). The typed target resolves
to the same root the witness index is keyed by, and it is that key a retirement retracts.

`forget` retires a **root** rather than repairing an account: it is how an
operator says that the path was reused, or the root is a copy, and the recorded
account was not this project's. Nine cases, and three act:

| the account at this path | `forget` |
|---|---|
| journal present and verifying | **refuses**, exits non-zero, writes nothing, and names `adjust` as what changes an allowance |
| journal present and damaged (`journal_truncated`, `chain_broken`) | **refuses**, exits non-zero, writes nothing, and names the restore of [§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted) |
| journal present and ahead of its witness (`journal_ahead`) | **refuses**, exits non-zero, writes nothing, and offers inspection and both deliberate choices of [§FS-rhei-budgets.5.4.4](rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness) |
| journal present and its tail from another root (`foreign_tail`) | **refuses**, exits non-zero, writes nothing, and names setting the witness aside ([§FS-rhei-budgets.5.4.2](rhei-budgets.spec.md#542-a-tail-written-from-another-root)) |
| journal present and the witness ends mid-receipt (`witness_torn`) | **refuses**, exits non-zero, writes nothing, and names the trim ([§FS-rhei-budgets.5.4.3](rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt)) |
| no witness claims this root | **refuses**, exits non-zero, naming the path — the lawful **absent** state has nothing to retire, and a path with no record is far more often a typo |
| damaged with the journal wholly absent (`journal_absent`) | retires it |
| the journal wholly absent and the witness ends mid-receipt (`witness_torn`) | retires it, as for `journal_absent`: the witness moves whole, fragment included |
| the account is held by another root (`held_elsewhere`) | retires **this root's claim**: moves `budgets/<uuid>/` to `budgets/retired/<uuid>-<stamp>/` with the audit receipt beside it, and touches neither the witness nor the index |

The refusal on a sound account is the guarantee of
[§FS-rhei-budgets.5.3](rhei-budgets.spec.md#53-the-witness) and not a convenience: without it this command would be a
way to reset a working balance, and the bound would hold only until someone ran
it.

The refusal where a journal is **present** follows from
[§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted) rather than adding to it: a journal that is there and bound
to this root **is** this project's, so the remedy is to reconcile its history, and retiring the root
would discard a real account while leaving that journal exactly as unverifiable
as it was — an operator left worse off than before they ran the command. Nothing
is lost by narrowing, because a witness and a journal both present always have
restoration, a deliberate accept/discard choice, or the trim first where the witness ends mid-receipt. A
damaged report never offers `forget` in those
sub-cases either; this says what happens when it is asked for anyway. A copy's
journal is the one present journal that is not this root's: the account is the
holder's, so retiring the copy's claim gives up nothing of this project's and
leaves the holder's history exactly as it was ([§FS-rhei-budgets.5.4.1](rhei-budgets.spec.md#541-a-second-root-presenting-the-account)).

Retiring is one audited move, and nothing is destroyed by it. The witness
directory is moved under a `retired/` name beside the live ones, keeping
`history.jsonl` byte for byte; a receipt is written beside it recording the
actor, the UTC instant, the reason and the exact argv — the audit shape
`adjust` already carries — together with the root, the uuid and the counts the
history held; and the root's entry is retracted from the witness index, so the
path resolves to no account. That last part is not optional: an entry left
behind would hand the next project at the path the retired project's identity,
and a retirement that leaves the identity in place has not retired the root.

Because the uuid is gone, anything keyed to it starts fresh — a ticket's budget
identity is `ticket:<project-uuid>:<…>` ([§FS-rhei-budgets.5.2](rhei-budgets.spec.md#52-the-journal)), so travel
recorded against the retired account is not in the new one. On a reused path
there is no such key to lose, the plan files being a fresh copy. Anywhere else
that is a reason to restore rather than to forget, which is why `forget` refuses
a sound account and why a damaged report offers the recovery its shape admits.

### 10.1. A target is recognized before anything is read

All four verbs take what a command's plan argument takes: [§FS-rhei-errors.3.2](rhei-errors.spec.md#32-unrecognized-plan-directories) for a directory
holding neither manifest, [§AR-rhei-panta.3](../architecture/rhei-panta.spec.md#3-identity-and-id-namespacing) for a file or workspace whose own name gives no rhei id,
a project's member too, and [§FS-rhei-panta.6](rhei-panta.spec.md#6-project-scope-and-command-behavior) for how a recognized or omitted target resolves. Particular to `rhei budget`:

- **The refusal comes first**, before settings are read or the account is looked for, so
  a plain directory whose settings do not parse, or that holds an account, is refused alike.
- **A refusal writes nothing**: no account, directory or lock, and an account already there
  keeps its journal, witness and index entry byte for byte. It is unreachable, not altered:
  restore the manifest the directory lost, or name a plan in it that resolves to the same root.
- **No task body is parsed**, because `show` is where a refusal sends an operator and a plan
  that does not parse may be why they are there. So a non-plan file is refused for its name
  whatever it holds, where `rhei list`, which parses first, reports the parse error.
- **An account root is not a target.** A lone plan's root is its plain parent directory, so a
  budget command line rhei prints names the plan or project the command was given, by
  [§FS-rhei-errors.1.2.1](rhei-errors.spec.md#121-the-target-a-help-names), and never the root.

## 11. What does not change

| Seam | What happens |
|---|---|
| a plan with no budget fields | validates and runs exactly as today, under the three built-in defaults, which `rhei validate` and the run print with source `built_in` |
| `agent_timeout`, `attempts:`, `visits:`, `poll.max_attempts` | untouched, and not clamped |
| `rhei reset` | still deletes `runtime/` and restores authored state; the account is not under `runtime/` and survives, and so does the ticket's budget identity ([§FS-rhei-reset.2](rhei-reset.spec.md#2-behavior)) |
| `rhei reset --rhei`, `rhei reset --task` | removes what is keyed by an in-scope ticket id and **no receipts**: a narrowed reset that dropped a ticket's travel would make `--rhei` or `--task` the faucet ([§FS-rhei-reset.2.1](rhei-reset.spec.md#21-narrowed-reset---rhei), [§FS-rhei-reset.2.5](rhei-reset.spec.md#25-ticket-scope---task)) |
| `rhei remove` | deletes an untouched ticket's definition and residue and retires its id; it appends, rewrites and refunds nothing in the account, and a retired identity is never rebound ([§FS-rhei-remove.5.2](rhei-remove.spec.md#52-what-a-retired-id-forbids)) |
| `rhei run --rhei` | narrows candidates only. One account, one balance, whatever the selection ([§FS-rhei-run.2.5](rhei-run.spec.md#25-project-scope---rhei)) |
| `rhei run --dry-run` | reports the bounds and what the pass would cost, and spends nothing |
| detached and concurrent runs | the same account, serialized by the same lock ([§FS-rhei-run-headless](rhei-run-headless.spec.md#fs-rhei-run-headless-detached-runs)) |
| snapshots, appended work, live member admission | a new member joins the run and the one account; joining creates no capacity |
| cost accounting | unchanged in how it measures, prices and rolls up. What is new is that one record it already wrote is now read by the spend dimension ([§FS-rhei-cost-accounting](rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting)) |
| a plan with no spend field | there is no spend field to omit: `spend_per_day` is not plan-declarable, and every plan runs under the machine's value or the built-in ([§FS-rhei-budgets.2.1](rhei-budgets.spec.md#21-the-settings-keys)) |
| `rhei budget init` / `adjust` | neither gains a spend argument, because there is no spend allowance to grant ([§FS-rhei-budgets.10](rhei-budgets.spec.md#10-rhei-budget)) |
| git | the account is machine state and is gitignored; a project that commits it anyway is *adopted* on the next machine ([§FS-rhei-budgets.5.4](rhei-budgets.spec.md#54-absent-damaged-adopted)). The rule is seeded by `rhei init` ([§FS-rhei-budgets.5.1](rhei-budgets.spec.md#51-where-it-lives)), so a directory holding a hand-driven plan that `rhei init` never created owns the ignore rule itself |

Six things do change for someone, and they are the point rather than a side
effect:

1. A project that starts more than 200 agent processes in a UTC day now stops.
   In this workspace's whole history the busiest day was 58.
2. A ticket that makes more than 80 moves now stops. The largest ever seen is 20.
3. `rhei transition` by hand now spends one travel unit. Silence becomes a count.
4. A **damaged** account is an error where there was previously no account at
   all. A **missing** one is not: absence is lawful and silent.
5. A project charged more than $400.00 of measured spend in a UTC day now
   stops, and an invocation Rhei cannot price or cannot measure is charged
   20.00 rather than nothing. The busiest project-day in this workspace's whole
   archive was $96.37, so the ceiling is not what a working project meets — but
   more than twenty unmeasurable invocations in one day is, and that is the
   sharpest edge in the bound rather than an oversight [§FS-rhei-budgets.6.2](rhei-budgets.spec.md#62-reserve-then-settle).
6. A project whose price book names a currency the account does not hold is
   refused before any agent starts, where it ran before [§FS-rhei-budgets.5.5](rhei-budgets.spec.md#55-one-currency-per-account).

And one thing stops being true: `rhei reset` no longer returns a ticket to a
state from which it can consume without limit.

## 12. Related Specifications

- [Requirements — Bounded Neural Work](../requirements/bounded-neural-work.spec.md) — why the bounds exist and where the defaults came from
- [Neural Admission Architecture](../architecture/neural-admission.spec.md) — the boundary, the lock order, and the receipt chain
- [Run Specification](rhei-run.spec.md) — the execution loop the admission checkpoint sits in
- [Agents Specification](rhei-agents.spec.md) — the inner timeout and attempt budgets
