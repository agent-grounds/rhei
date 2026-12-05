# AR-neural-admission: One serialized account beneath every neural start

The scheduler does not construct a neural subprocess directly. It submits a
resolved launch to the neural-admission component, which either returns an owned
reservation or a typed refusal. That one boundary sits beneath every scheduler,
embedded runtime, retry, poll attempt, fanout arm, and nested run, which is what
makes the counts of [§FS-rhei-budgets](../functional-spec/rhei-budgets.spec.md#fs-rhei-budgets-bounded-ticket-travel-project-invocations-and-a-days-spend) true of *every* start rather than of the
ones someone remembered to route through it. It realizes [§REQ-bounded-neural-work](../requirements/bounded-neural-work.spec.md#req-bounded-neural-work-every-unit-of-neural-work-is-bounded-before-it-starts).

This component counts, and it reads one amount it did not produce. It still
does not price, broker, confine, or qualify anything: pricing belongs to cost
accounting [§FS-rhei-cost-accounting](../functional-spec/rhei-cost-accounting.spec.md#fs-rhei-cost-accounting-rhei-cost-accounting), and brokering, confinement and qualification
belong to the provider-spend obligation on `agent-grounds/rhei#460`. The reason
is unchanged for the counts — importing that evidence here would make a count
depend on evidence a count does not need — and it is why the spend dimension of
[§FS-rhei-budgets.1](../functional-spec/rhei-budgets.spec.md#1-the-two-counts-and-the-days-spend) consumes a record written elsewhere rather than measuring
anything of its own.

## 1. The boundary

```text
Admitted { reservation }
Refused  { reason_code, bound_snapshot }
```

The request carries the project identity, the ticket identity, the attempt
identity, the resolved launch tuple, the fanout group, the worst case each arm
may spend, and the ancestry token where the run is nested. `travel_units` is
`1` for the first arm of a group and `0` for every later one, which is the
fanout rule of [§FS-rhei-budgets.4.1](../functional-spec/rhei-budgets.spec.md#41-travel) expressed as arithmetic rather than as a
special case. A returned reservation names the amount it reserved as well as
its units, because the settle that later revises that amount has to have
something to name [§FS-rhei-budgets.6.2](../functional-spec/rhei-budgets.spec.md#62-reserve-then-settle).

A source-level dependency rule keeps subprocess creation below this module, so
that adding a new spawn path cannot accidentally omit admission.
[§AR-agent-orchestrator-workflow.3.3](agent-orchestrator-workflow.spec.md#33-orchestrator-engine)

## 2. Components

| Part | Owns |
|---|---|
| `budget::types` | the identities, the bound snapshot with its two-valued provenance, and the refusal codes |
| `budget::account` | resolving a project to its account directory and uuid, and establishing an absent one |
| `budget::authority` | the external witness: open, verify byte-identical, adopt, append |
| `budget::journal` | the hash-chained receipt log, its lock, append-and-sync, and `adjust`'s floor |
| `budget::window` | the day key, the highest-day-key guard, and the renewal instant a halt quotes |
| `budget::replay` | deriving consumed and outstanding for the active contract from the chain |
| `budget::admission` | `preview`, `reserve`, `record_start`, `release_unstarted`, `release_travel`, and `authenticate_ancestor` |
| `budget::events` | the typed events the run's surfaces encode |

Settings resolution and the ceiling clamp stay where every other setting
resolves, in `rhei-cli::cli::settings_*`: the clamp is a step layered over that
unchanged chain rather than a second precedence system. The commands of
[§FS-rhei-budgets.10](../functional-spec/rhei-budgets.spec.md#10-rhei-budget) are a thin layer over `journal` and `replay`; validation and
dry run use a read-only transaction that shares resolution and replay code but
cannot append.

## 3. Lock order

The order [§FS-rhei-reset.2](../functional-spec/rhei-reset.spec.md#2-behavior) already fixes, with the two new locks appended so
that nothing deadlocks against reset or complete:

```text
metadata sidecars (sorted)
  -> task paths (sorted)
    -> execution-root locks (sorted)
      -> budget authority
        -> budget journal
```

An ordinary admission needs only the last two. Assigning a ticket identity that
does not exist yet additionally takes that ticket's metadata lock, which is why
metadata sits above rather than below.

Releasing an unstarted reservation ([§FS-rhei-budgets.6.2](../functional-spec/rhei-budgets.spec.md#62-reserve-then-settle)) is the one step that
reaches *back up* this order: it acquires the dead run's execution-root lock
while holding the authority and the journal. That is permitted, and it is
permitted for one reason only — the proof of non-start is a **non-blocking
try-acquisition**. It either succeeds at once or reports that something holds the
lock, so it can close no cycle, and the ordinary direction (a live run holding
its own execution-root lock and then blocking on the journal) stays exactly as
declared. The alternative would be scanning reservations without holding the
account, which races a concurrent reserve — a worse trade for a tidier order. A
release step that ever *waited* on a lock below it would be the violation.

One fanout group is one journal transaction: every arm is validated, every unit
is reserved, the receipts are synced once, and only then do the launches
proceed. If any arm refuses, nothing is appended.

## 4. The chain and the witness

The shared `budget::classify` diagnosis is used by ordinary opening,
missing-directory opening and retirement, and carried to refusal and inspection
renderers. After held-elsewhere, foreign-tail and torn-witness precedence, a
replay-valid journal strictly extending a nonempty whole-receipt witness is
`journal_ahead` ([§FS-rhei-budgets.5.4.4](../functional-spec/rhei-budgets.spec.md#544-a-journal-ahead-of-its-witness)), never automatic adoption or rollback.
The diagnosis carries both counts and ordered unwitnessed receipt metadata,
charge/headroom context and both deliberate recovery commands. A true
divergence retains `chain_broken`, carrying both counts and the first unequal
sequence. Invalid chains retain verification errors. All account consumers,
including forget, share the refusal; no append or lock order changes. Kept
original histories live beside the witness and move with authority retirement.

Each append writes the same bytes twice — to the witness first, then to the
project journal — and syncs both. A crash between the two leaves the witness
ahead, which is the **damaged** state of [§FS-rhei-budgets.5.4](../functional-spec/rhei-budgets.spec.md#54-absent-damaged-adopted) and refuses new
work naming both paths.

The account's first receipt creates the journal, or takes over one that is
there and empty, which is still the **absent** state ([§FS-rhei-budgets.5.4](../functional-spec/rhei-budgets.spec.md#54-absent-damaged-adopted)):
the open read it under the authority and journal locks, so nothing can have
reached it since. A first receipt is never written behind bytes the open did
not replay. A journal that is not empty when the first receipt opens it fails
the append before anything is written to it, and the witness is cut back as
for any failed journal append below.

Ahead by **whole receipts**, and an append that fails is what keeps it so. A
write cut short — a full disk, a file-size limit, a quota — reaches the file
before its error comes back, so whatever fails after a file is opened (the
write, its sync, the directory's sync) leaves both files as they were before
the edge, and the append returns its own error:

- the witness's write fails: the witness is cut back to the length it had
  before the append, and the journal was never opened;
- the witness's write succeeds and the journal's append fails: the journal is
  cut back to its length before the append, and then the witness is. A journal
  the append never opened, or one still at its old length, holds nothing of it
  and needs no cut;
- where the edge wrote the account's **first** receipt into a journal the
  append created, its length before the append is none: that journal is
  removed, and so is the witness, which leaves the lawful **absent** state the
  next charge establishes. Where the first receipt took over a journal that was
  already there and empty, its length before the append is zero bytes: that
  journal is cut back to zero bytes and left in place, not removed, and the
  witness, which held nothing before it either, is removed as before. That is
  the same absent state, and both files are what they were before the edge.

A cut is a length change through a handle opened for writing, followed by a
sync, and the authority's in-memory copy of the witness follows the file. A
cut that itself fails leaves the files as they are, and the append's error is
still the one returned. On the journal's side the witness is then ahead by
whole receipts, which the copy restores; on the witness's side the fragment
stays. That, and a process killed or a machine that loses power mid-write, are
the only ways a fragment reaches the disk, and [§FS-rhei-budgets.5.4.3](../functional-spec/rhei-budgets.spec.md#543-a-witness-that-ends-mid-receipt) is
that state and its remedy.

Opening verifies the whole chain: contiguous sequence, each line's
`previous_hash` equal to the SHA-256 of the exact preceding line's bytes, and
one project identity throughout. A journal that verifies but has no local
witness is **adopted** — the witness is written from the journal's own bytes.
That is the one place this design is deliberately looser than the money path it
was carved from, and the reason is that refusing every fresh clone would refuse
work that runs today.

The witness records every canonical root it has seen under its uuid, so a
project directory that is deleted and recreated is still recognized as the same
account. That is right where it is the same project and wrong where the path was
reused by a different one, and the two leave identical state — so the recreated
project is reported as **damaged** and an operator resolves which it was, rather
than the recognition being assumed. `rhei budget forget` is the retraction that
answers the second reading ([§FS-rhei-budgets.5.3](../functional-spec/rhei-budgets.spec.md#53-the-witness)), and it is refused on an
account whose journal verifies, so the recognition can be given up but a balance
cannot.

The record is also checked, not only read. Resolving a project to its account
compares the root presenting a uuid with the root the index binds it to, under
that uuid's authority lock and **before the journal is opened** — the place the
absent-directory lookup already sits in [§AR-neural-admission.3](neural-admission.spec.md#3-lock-order)'s order — so a
copied project is refused before any byte reaches the holder's history, and a
moved one is rebound there. On one machine a uuid has at most one live root:
one root holds an account and one root writes its witness
([§FS-rhei-budgets.5.4.1](../functional-spec/rhei-budgets.spec.md#541-a-second-root-presenting-the-account)).

## 5. Replay, not balance

No balance is stored. `consumed` and `outstanding` are derived by replaying the
chain under the active contract: for the lifetime contract, over every
reservation; for the window contract, over the reservations stamped with the
current day key. The day's spend is derived in the same pass and from the same
receipts — a reservation's `spend` receipt where it has one, its reserved worst
case where it has none — so an amount is no more stored here than a count is,
and lowering `spend_per_day` rewrites nothing for the reason lowering a count
ceiling does not [§FS-rhei-budgets.3.4](../functional-spec/rhei-budgets.spec.md#34-the-spend-window).

This is why a window needs no renewal event, and therefore has nothing to forge,
replay twice, or lose ([§FS-rhei-budgets.3.3](../functional-spec/rhei-budgets.spec.md#33-the-window-is-a-key-not-a-refill)). It is also why lowering a ceiling
rewrites nothing: the ceiling is applied to the derived numbers at read time,
not baked into them at write time.

The day key comes from `budget::window`, which reads the clock through one
injectable seam ([§FS-rhei-budgets.3.3.1](../functional-spec/rhei-budgets.spec.md#331-reading-the-clock-from-the-environment)) and then takes the maximum of that day
and the highest day key the chain records. Every caller reads the clock through
that seam; a second direct read anywhere in the module is the bug this
centralization exists to prevent.

## 6. Ancestry

A nested run receives a non-secret descriptor naming the project, the parent
reservation, and the maximum descendant envelope in invocation units. It carries
no credential, because there is nothing to credential: the descendant charges
the same account through the same locks.

Admission asks two questions in this order, and the order is the whole of it:
whose descriptor this is, and then what the journal holds. A descriptor whose
minting account is not this journal's own names **no ancestor here** — the caller
is admitted unparented and its receipt records `parent_reservation: null`, which
is what keeps replay ([§AR-neural-admission.5](neural-admission.spec.md#5-replay-not-balance)) from later reading a receipt that
names an ancestor this journal does not hold and calling the chain corrupt. A
descriptor that names **no** minting account is taken as this project's, so a
caller too old to say whose it is loses nothing.

For a descriptor of **this** project, admission then finds that reservation in
this project's own journal. It must exist, have a recorded start, not be
released, carry a descendant envelope above zero, and carry a deadline the
descendant does not exceed. Anything else is `ancestor_unavailable`; a descendant
that would take the ancestor's descendants past its envelope is
`ancestor_envelope_exhausted`. Both refuse before spawn, and replay re-derives
every ancestry claim from the chain rather than trusting a cached number.

Where the descriptor came *from* is data this layer carries and never learns: a
caller supplies a phrase naming its own source, admission interpolates it into
the refusal, and nothing here knows that any caller reads an environment at all.

## 7. Where it sits

The account is per **project** and lives outside `runtime/`, which is the one
place this design strains [§AR-rhei-panta.5](rhei-panta.spec.md#5-execution-root-and-per-rhei-runtime)'s per-rhei execution root: every
other durable thing Rhei writes belongs to one rhei's runtime tree. It is
deliberate. A count that lived under an execution root would be reset with it,
and a count that lived per rhei would let a project add a rhei to buy capacity.

There is exactly one call site in the run loop, at the existing pre-spawn point,
and one in the shared transition path where travel is charged. Adding a third is
how this boundary stops being one.
