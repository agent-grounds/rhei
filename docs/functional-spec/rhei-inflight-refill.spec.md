# FS-rhei-inflight-refill: Refilling a Free Slot While Workers Run

A slot of the `rhei run --parallel` worker pool ([§FS-rhei-run.5](rhei-run.spec.md#5-parallel-execution)) that is free
while another worker is still in flight is filled as soon as work becomes
ready, not at the next exit. In a live pool, work becomes ready without any
worker exiting in five ways:

- a gate released through the run's own dashboard or TUI ([§FS-rhei-viz.5.1.3](rhei-viz.spec.md#513-releasing-a-plain-gate));
- a `rhei transition` or `rhei retry` made from another shell;
- a child cancelled from outside, which leaves its `execute_on: child-terminal`
  supervisor owing a visit;
- a poll or provider-limit deadline falling due ([§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states));
- a refused log name moved away ([§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep)).

Each of them starts in a free slot within about a second, while the workers
already in flight keep running. Runs with every slot busy, and runs with
nothing in flight, behave as [§FS-rhei-run](rhei-run.spec.md#fs-rhei-run-rhei-run) says without this declaration.

## 1. The Slice

While at least one worker is in flight and at least one slot is free, the pool
waits for a worker's exit in slices of 1 s, never without bound. When every slot
is busy there is nothing to fill, and the pool blocks on its workers. A run with
no worker in flight keeps its existing gate and deadline waits unchanged. A
pending provider wait is one instance of this rule rather than a separate one.
Under `--parallel N > 1` every pass runs in the pool, a pass with only one
ready ticket included, so its free slot is watched; `--parallel 1` stays
sequential, never has a slot free beside a running worker, and never slices. An interrupted run refills nothing, in a slice or otherwise
([§FS-rhei-run.3.2](rhei-run.spec.md#32-interruption-and-process-ownership)).

The slice is bounded and reads no change notifications, so it is neither the
directory watcher nor the unbounded idle wait that the admission paragraph of
[§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) rules out.

## 2. The Change Probe

A slice does not reload the plan by default. It first asks whether anything the
run could act on has moved since the last strict reading. The probe has four
inputs, each a file stat or a clock comparison, with no parsing:

1. The length of each execution root's `runtime/state-transitions.log`. Every
   `rhei transition`, dashboard or TUI gate release, and cancel lands there.
2. The length and modification time of every plan file the last strict reading
   loaded and of the directories those files sit in, of the input, and of the
   workspace root, so an edited plan file and a new member are both noticed.
3. The clock against the earliest poll or provider-limit deadline the last
   reading computed. A passed deadline counts as a move.
4. The length and modification time of the `runtime/logs` and `runtime/spawns`
   directories of each stall kept as halted, in the run's runtime and in the
   ticket's own execution root. A log name refused because it was taken
   ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)) and then moved away changes the first; a `rhei retry`,
   which writes no ledger line and no plan file, rewrites the spawn record and
   changes the second. The probe stats the directories, not the exact names, so
   an unrelated write there is a move too, and the refill it causes decides.

When nothing moved, the slice ends there. The probe is not a scheduling reload:
it admits nothing, validates nothing and starts nothing.

## 3. The Refill

When the probe saw a move, the slice runs the ordinary refill: the admission
checkpoint of [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) with its strict reload, the ready-set scan, and a
spawn into each free slot, every one through the bound admission of
[§FS-rhei-run.3.4](rhei-run.spec.md#34-bound-admission). It is the refill an exit makes. The slice only decides that it
runs, and adds no second scheduler. Priority among tickets ready at the same
time is unchanged.

A deadline that falls due is taken up the same way: the probe's third input
sees it, and which tickets the refill finds due is decided by the reading that
refill takes, under the one-reading rule of [§FS-rhei-run.5.1](rhei-run.spec.md#51-polling-states). A poll whose next
attempt falls due while another worker runs therefore starts within a slice of
its deadline.

## 4. A Failed Slice Reload

A slice does not wait. When the reload a slice makes fails validation, whether
the break lies in an in-flight worker's region or anywhere else, an operator's
half-saved file included, the slice starts nothing, stops nothing, restores
nothing and prints nothing. It keeps the probe stamp it failed on and reloads
again only once the probe sees a further move.

Waiting for the culprit there, as the checkpoint after an exit does
([§FS-rhei-run.3.7.5](rhei-run.spec.md#375-the-wait)), would hold every free slot until the long worker exits,
the very delay the slice exists to remove. A break still present at the next
ordinary checkpoint, after a worker's exit or before the stopping decision, is
handled there exactly as [§FS-rhei-run.3](rhei-run.spec.md#3-execution-loop) and [§FS-rhei-run.3.7](rhei-run.spec.md#37-a-workers-edit-that-breaks-the-plan) say.

## 5. What a Slice Releases

A slice is not progress ([§FS-rhei-run.3.6](rhei-run.spec.md#36-stall-release)). A ticket whose worker ended without
moving it is not spawned again because a slice woke, so a stalled ticket is not
re-spawned once a second while another worker runs. A slice releases only what
an observed change releases.

### 5.1. A Held Supervisor Above a Moved Ticket

A line the probe finds new in the transition ledger records a transition, so it
counts as an advance after the hold for every held supervisor above the ticket
it names, and for no other stalled ticket. A child cancelled from another shell
therefore wakes its `execute_on: child-terminal` supervisor in the next slice.

### 5.2. A Spent or Refused Ticket

The releases of [§FS-rhei-run.3.6.1](rhei-run.spec.md#361-a-spent-bound-during-a-deadline-sleep) apply in
the slice as they apply during a deadline sleep. A ticket halted on its spent
attempts, or refused because its log name is taken, stays out of the slices
with its halt or refusal printed once. It comes back in the next slice after
a `rhei retry` gives the visit new attempts, an advance moves it, or a fresh
read finds its log name free, without waiting for the in-flight worker to
exit. A ticket halted at a worker's exit is judged on that exit, the one that
printed its halt line, so a `rhei retry` given at once after the line still
brings it back in the next slice. A refused log name is the case of
[§FS-rhei-run.3.6.2](rhei-run.spec.md#362-a-refused-log-name-during-a-worker-wait), which says what its re-read prints; it is judged halted on the
refusal itself, so a name freed before the next read still comes back.

## 6. What a Slice Prints

A slice that starts nothing prints nothing: no `Pass N:` header, no `Ready:`
line and no repeated deferral. A deferral, of a non-concurrent state or of a
supervisor's drained subtree, is reported once each time the set of deferred
tickets changes, not once a slice. A failed slice reload prints nothing
([§FS-rhei-inflight-refill.4](rhei-inflight-refill.spec.md#4-a-failed-slice-reload)).
