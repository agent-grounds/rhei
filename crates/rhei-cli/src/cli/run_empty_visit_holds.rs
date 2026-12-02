// The supervisors a run is holding for an empty visit, and the rule that gives
// one of them another turn: something advanced after it was held.
//
// Its own part because this stall is the one whose release is not the run's
// generic "some earlier pass made progress". The pass driver, the sequential
// completion and the worker pool all hold a supervisor here; the pass driver
// alone releases.

// §AR-source-file-size.3 §FS-rhei-run.3.6

/// How far every transition ledger the run can write to had grown, root by root.
///
/// Every applied transition appends one line to its execution root's
/// `runtime/state-transitions.log`, whoever applied it, while a poll's
/// self-loop only reschedules its attempt in plan metadata and a deadline sleep
/// writes nothing. So a ledger that has not grown since a hold is a world in
/// which nothing advanced (§FS-rhei-run.3.6 items 2 and 3).
// §FS-rhei-run.3.6
type LedgerMark = Vec<(PathBuf, u64)>;

/// Where the run's transition ledgers stand now: the run's own root and every
/// root the loaded plan gives a ticket. §FS-rhei-run.3.6
fn transition_ledger_mark(
    workspace_root: &Path,
    task_roots: &HashMap<String, PathBuf>,
) -> LedgerMark {
    let mut roots: BTreeSet<&Path> = task_roots.values().map(PathBuf::as_path).collect();
    roots.insert(workspace_root);
    roots
        .into_iter()
        .map(|root| {
            let ledger = root.join("runtime").join("state-transitions.log");
            let len = fs::metadata(&ledger).map(|meta| meta.len()).unwrap_or(0);
            (root.to_path_buf(), len)
        })
        .collect()
}

/// Supervisors held for an empty visit (§FS-rhei-supervision.3.6), each with
/// the ledger mark taken when it was held.
///
/// A held ticket also sits in the run's `stalled_tasks`, so every scheduler
/// skips it as it skips any stall. Only the release differs: the generic one
/// fires on any progress since the last release, which for a supervisor
/// always includes the move that woke it.
// §FS-rhei-run.3.6
#[derive(Default)]
struct EmptyVisitHolds {
    held_at: HashMap<String, LedgerMark>,
    /// Stalls a deadline sleep kept because the ticket's spawn site halted it on
    /// a bound that is still spent, or on a log name that still cannot be
    /// allocated. §FS-rhei-run.3.6.1
    spent_in_sleep: HashSet<String>,
}

impl EmptyVisitHolds {
    /// Hold `task_id` as of now. The mark is taken after the visit's exit was
    /// judged, so the move that woke the supervisor, and anything else the
    /// visit already saw, is behind it. §FS-rhei-run.3.6 item 1
    fn hold(
        &mut self,
        task_id: &str,
        workspace_root: &Path,
        task_roots: &HashMap<String, PathBuf>,
    ) {
        self.held_at
            .insert(task_id.to_string(), transition_ledger_mark(workspace_root, task_roots));
    }

    /// Release what the run has earned the right to try again, and say whether
    /// anything was released.
    ///
    /// Every other stall goes, as the generic rule says. A held supervisor goes
    /// only when some ledger grew since its hold, and the hold is forgotten
    /// with it, so the advances between two releases buy one re-spawn: the
    /// next empty visit is held afresh. §FS-rhei-run.3.6
    fn release(
        &mut self,
        stalled_tasks: &mut HashSet<String>,
        workspace_root: &Path,
        task_roots: &HashMap<String, PathBuf>,
    ) -> bool {
        let before = stalled_tasks.len();
        if !self.held_at.is_empty() {
            let now = transition_ledger_mark(workspace_root, task_roots);
            self.held_at.retain(|id, mark| stalled_tasks.contains(id) && *mark == now);
        }
        stalled_tasks.retain(|id| self.held_at.contains_key(id));
        self.spent_in_sleep.clear();
        stalled_tasks.len() < before
    }

    /// A deadline sleep releases every other stall but no held supervisor: the
    /// sleep advanced nothing, and the attempt it made due releases one only by
    /// advancing something. §FS-rhei-run.3.6 item 3
    ///
    /// Nor a ticket `still_spent` reads as still halted, on a spent bound or a
    /// log name it cannot allocate: the sleep cannot change that either, so it
    /// stays out and opens no pass until [`Self::release_unspent`] finds it
    /// retried, advanced or its name freed.
    /// §FS-rhei-run.3.6.1
    fn keep_held(&mut self, stalled_tasks: &mut HashSet<String>, still_spent: impl Fn(&str) -> bool) {
        let held_at = &self.held_at;
        let spent_in_sleep = &mut self.spent_in_sleep;
        stalled_tasks.retain(|id| {
            if held_at.contains_key(id) {
                return true;
            }
            let spent = still_spent(id);
            if spent {
                spent_in_sleep.insert(id.clone());
            }
            spent
        });
    }

    /// Let back in every ticket a deadline sleep kept whose halt a `rhei retry`,
    /// an advance or a freed log name has since lifted, on a fresh read each slice.
    /// What is left is what the sleeping run's ready set leaves out.
    /// §FS-rhei-run.3.6.1
    fn release_unspent(
        &mut self,
        stalled_tasks: &mut HashSet<String>,
        still_spent: impl Fn(&str) -> bool,
    ) -> &HashSet<String> {
        self.spent_in_sleep.retain(|id| {
            let spent = stalled_tasks.contains(id) && still_spent(id);
            if !spent {
                stalled_tasks.remove(id);
            }
            spent
        });
        &self.spent_in_sleep
    }

    /// Whether `task_id` is a supervisor held for an empty visit.
    fn is_held(&self, task_id: &str) -> bool {
        self.held_at.contains_key(task_id)
    }

    /// Keep a stall a worker pool found halted on a spent bound or a refused
    /// log name, so a slice lets it back in through [`Self::release_unspent`]
    /// and nothing else. §FS-rhei-inflight-refill.5.2
    fn keep_halted(&mut self, task_id: &str) {
        self.spent_in_sleep.insert(task_id.to_string());
    }

    /// The stalls kept as halted, whose evidence the change probe watches.
    /// §FS-rhei-inflight-refill.2
    fn kept_halted(&self) -> &HashSet<String> {
        &self.spent_in_sleep
    }

    /// Release every held supervisor above a ticket some ledger line written
    /// since its hold names, and say whether any was. That line is the advance
    /// after the hold; no other stall is released. §FS-rhei-inflight-refill.5.1
    fn release_moved_below(&mut self, stalled_tasks: &mut HashSet<String>) -> bool {
        let mut released = Vec::new();
        for (held, mark) in &self.held_at {
            let named = ledger_tickets_since(mark);
            if stalled_tasks.contains(held) && named.iter().any(|named| ticket_is_below(held, named)) {
                released.push(held.clone());
            }
        }
        for held in &released {
            self.held_at.remove(held);
            stalled_tasks.remove(held);
        }
        !released.is_empty()
    }
}

/// The tickets the ledger lines appended since `mark` name, root by root. A
/// ledger that shrank or cannot be read names nothing. §FS-rhei-inflight-refill.5.1
fn ledger_tickets_since(mark: &LedgerMark) -> Vec<String> {
    use std::io::{Read as _, Seek as _};
    let mut named = Vec::new();
    for (root, from) in mark {
        let ledger = root.join("runtime").join("state-transitions.log");
        let Ok(mut file) = fs::File::open(&ledger) else { continue };
        let mut tail = String::new();
        if file.seek(std::io::SeekFrom::Start(*from)).is_err() || file.read_to_string(&mut tail).is_err() {
            continue;
        }
        let movements = rhei_core::transition_history::parse(&tail).unwrap_or_default();
        named.extend(movements.into_iter().map(|movement| movement.task_id));
    }
    named
}

/// Whether `named` is a descendant of `held`. The ledger may spell a ticket
/// project-qualified or by its local id, so both spellings of `held` count.
/// §FS-rhei-inflight-refill.5.1
fn ticket_is_below(held: &str, named: &str) -> bool {
    let below = |prefix: &str| named.len() > prefix.len() + 1 && named.starts_with(prefix)
        && named.as_bytes()[prefix.len()] == b'.';
    below(held) || held.split_once('.').is_some_and(|(_, local)| below(local))
}
