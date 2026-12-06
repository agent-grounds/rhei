// A free slot of the `rhei run --parallel` pool, filled while other workers are
// still in flight: the slice the pool waits in, the stat-only probe that says
// whether anything moved since the last strict reading, the reading a slice
// takes without waiting on a culprit, and the stalls a slice may let back in.
//
// Its own part because it answers one question for the pool - is there work
// to start that no exit announced - and the pool and its refill only ask it.

// §AR-source-file-size.3 §FS-rhei-inflight-refill

/// How long the pool waits for an exit at a time while a slot is free.
/// §FS-rhei-inflight-refill.1
const INFLIGHT_SLICE: Duration = Duration::from_secs(1);

/// One path as a stat sees it: its length and modification time, or `None`
/// when it is absent. §FS-rhei-inflight-refill.2
type PathStat = (PathBuf, Option<(u64, Option<std::time::SystemTime>)>);

fn stat_path(path: &Path) -> PathStat {
    let stat = fs::metadata(path).ok().map(|meta| (meta.len(), meta.modified().ok()));
    (path.to_path_buf(), stat)
}

/// What the change probe saw, one field per input. Two equal stamps mean that
/// nothing the run could act on moved between them. §FS-rhei-inflight-refill.2
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ProbeStamp {
    /// Input 1: every execution root's transition ledger, by length.
    ledgers: LedgerMark,
    /// Input 2: the plan files the last strict reading loaded, and the
    /// directories they and the project root sit in, by length and mtime.
    plan_files: Vec<PathStat>,
    /// Input 3: whether the earliest deadline the last reading computed has passed.
    deadline_passed: bool,
    /// Input 4: where a halted stall's evidence lives - the log and spawn
    /// record directories a freed log name or a `rhei retry` changes.
    halt_evidence: Vec<PathStat>,
}

/// The pool's side of §FS-rhei-inflight-refill: what the last strict reading
/// said to watch, the stamp the last probe or reading left, and which stalls
/// have been judged halted or not. One per worker pool.
#[derive(Default)]
struct InflightRefill {
    workspace_root: PathBuf,
    runtime_dir: PathBuf,
    /// Each ticket's execution root, as the last reading gave it.
    task_roots: HashMap<String, PathBuf>,
    plan_files: BTreeSet<PathBuf>,
    /// The earliest poll or provider deadline the last reading computed.
    deadline: Option<u64>,
    /// The stamp the last move was judged against; `None` before the first.
    last: Option<ProbeStamp>,
    /// Stalls already asked whether their spawn is halted.
    judged: HashSet<String>,
    /// Stalls a worker's exit left on spent attempts, its halt line printed, or a
    /// spawn's plan was refused for: halted on that evidence, whatever a later read
    /// finds. §FS-rhei-inflight-refill.5.2
    halted_at_exit: HashSet<String>,
    /// Whether the refill running now was started by a slice rather than an exit.
    slicing: bool,
    /// The deferred sets last reported, programs then agents. §FS-rhei-inflight-refill.6
    deferred: [Vec<String>; 2],
}

impl InflightRefill {
    fn new(input: &Path, workspace_root: &Path, runtime_dir: &Path) -> Self {
        Self {
            workspace_root: workspace_root.to_path_buf(),
            runtime_dir: runtime_dir.to_path_buf(),
            plan_files: [input.to_path_buf(), workspace_root.to_path_buf()].into_iter().collect(),
            ..Self::default()
        }
    }

    /// Wait for a worker's message: in slices while a slot is free, without a
    /// bound when every slot is busy and there is nothing to fill.
    /// §FS-rhei-inflight-refill.1
    fn wait<T>(
        rx: &std::sync::mpsc::Receiver<T>,
        slot_free: bool,
    ) -> Result<T, std::sync::mpsc::RecvTimeoutError> {
        if slot_free {
            rx.recv_timeout(INFLIGHT_SLICE)
        } else {
            rx.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected)
        }
    }

    /// The four inputs, read now: stats and a clock comparison, no parsing.
    /// §FS-rhei-inflight-refill.2
    fn stamp(&self, holds: &EmptyVisitHolds, now: u64) -> ProbeStamp {
        let mut evidence = BTreeSet::new();
        for task_id in holds.kept_halted() {
            let mut runtimes = vec![self.runtime_dir.clone()];
            runtimes.extend(self.task_roots.get(task_id).map(|root| root.join("runtime")));
            for runtime in runtimes {
                evidence.insert(runtime.join("logs"));
                evidence.insert(spawn_records_dir(&runtime));
            }
        }
        ProbeStamp {
            ledgers: transition_ledger_mark(&self.workspace_root, &self.task_roots),
            plan_files: self.plan_files.iter().map(|path| stat_path(path)).collect(),
            deadline_passed: self.deadline.is_some_and(|deadline| now >= deadline),
            halt_evidence: evidence.iter().map(|path| stat_path(path)).collect(),
        }
    }

    /// Whether anything moved since the last stamp. The stamp taken here
    /// becomes the last either way, so a slice whose reload then fails keeps
    /// the stamp it failed on and reloads again only on a further move.
    /// §FS-rhei-inflight-refill.2 §FS-rhei-inflight-refill.4
    fn moved(&mut self, holds: &EmptyVisitHolds, now: u64) -> bool {
        let stamp = self.stamp(holds, now);
        if self.last.as_ref() == Some(&stamp) {
            return false;
        }
        self.last = Some(stamp);
        true
    }

    /// Take in a strict reading a refill made: what to watch from now on, the
    /// earliest deadline it computed, and whether each stall it has not judged
    /// yet is halted. A refused allocation and a spent exit are their own
    /// evidence, so a name freed or a retry given before this read cannot hide
    /// it. `before` is the stamp taken before that reading, so a change that
    /// landed while it ran is still a move; a stall whose evidence this read
    /// already finds lifted makes the next slice a move outright.
    /// §FS-rhei-inflight-refill.2 §FS-rhei-inflight-refill.5.2
    #[allow(clippy::too_many_arguments)]
    fn note_reading(
        &mut self,
        loaded: &LoadedPlan,
        before: ProbeStamp,
        input: &Path,
        live: &LiveRunContext,
        opts: &RunOptions,
        stalled_tasks: &HashSet<String>,
        spawn_refusals: &SpawnRefusals,
        holds: &mut EmptyVisitHolds,
    ) {
        let (machines, settings) = (&live.machines, &live.settings);
        let spawns = SpawnSiteRoots::new(
            &self.workspace_root, &self.runtime_dir, loaded, machines, Some(settings), opts,
        );
        let scope = rhei_scope_set(opts.rhei_scope());
        self.deadline =
            earliest_pending_agent_deadline(&loaded.rhei, &machines.set, settings, &scope, &spawns);
        let mut files: BTreeSet<PathBuf> =
            [input.to_path_buf(), self.workspace_root.clone()].into_iter().collect();
        for file in loaded.task_sources.values().chain(loaded.rhei_plans.values()) {
            files.insert(file.clone());
            files.extend(file.parent().map(Path::to_path_buf));
        }
        self.plan_files = files;
        self.task_roots = loaded.task_roots.clone();
        self.judged.retain(|task_id| stalled_tasks.contains(task_id));
        self.halted_at_exit.retain(|task_id| stalled_tasks.contains(task_id));
        let mut lifted = false;
        for task_id in stalled_tasks {
            if holds.is_held(task_id) || !self.judged.insert(task_id.clone()) {
                continue;
            }
            let evidence =
                self.halted_at_exit.remove(task_id) || spawn_refusals.refused_allocation(task_id);
            let halted = spawn_still_halted(loaded, &spawns, task_id);
            if evidence || halted {
                holds.keep_halted(task_id);
            }
            // Halted on its evidence but already lifted, by a retry or a freed name that
            // landed first: the next slice must re-read it. §FS-rhei-inflight-refill.5.2
            lifted |= evidence && !halted;
        }
        self.last = if lifted { None } else { Some(before) };
    }

    /// Take in that a worker's exit left `task_id` stalled on attempts it has
    /// spent, so the next reading keeps it halted on this exit's evidence even
    /// when a `rhei retry` lands before it. §FS-rhei-inflight-refill.5.2
    fn note_spent_exit(&mut self, task_id: &str) {
        self.judged.remove(task_id);
        self.halted_at_exit.insert(task_id.to_string());
    }

    /// Take in the spawns a fill or refill refused a plan for, as for a taken log
    /// name: halted on that refusal, whatever a later read finds, as a spent exit
    /// is. §FS-rhei-run.3.6.2 §FS-rhei-inflight-refill.5.2
    fn note_refused_plans(&mut self, outcome: &ParallelScheduleOutcome) {
        for task_id in &outcome.plan_refused {
            self.note_spent_exit(task_id);
        }
    }

    /// What a moved slice lets back in before it refills: a held supervisor
    /// above a ticket a new ledger line names, and a halted stall that a
    /// retry, an advance or a freed log name has since lifted. Nothing else.
    /// `false` when the reading this needs fails, which the slice takes as a
    /// failed slice reload. §FS-rhei-inflight-refill.5
    fn release(
        &mut self,
        input: &Path,
        live: &LiveRunContext,
        opts: &RunOptions,
        stalled_tasks: &mut HashSet<String>,
        holds: &mut EmptyVisitHolds,
    ) -> bool {
        holds.release_moved_below(stalled_tasks);
        if holds.kept_halted().is_empty() {
            return true;
        }
        let Ok(loaded) = load_slice_plan(input) else { return false };
        let spawns = SpawnSiteRoots::new(
            &self.workspace_root, &self.runtime_dir, &loaded, &live.machines, Some(&live.settings), opts,
        );
        holds.release_unspent(stalled_tasks, |task_id| spawn_still_halted(&loaded, &spawns, task_id));
        true
    }

    /// Report the tickets a refill deferred: an exit's refill whenever there
    /// are some, a slice's only when the set differs from the last one
    /// reported. §FS-rhei-inflight-refill.6
    fn report_deferred(
        &mut self,
        programs: bool,
        deferred: Vec<String>,
        pass: u32,
        sink: &Arc<dyn rhei_tui::EventSink>,
    ) {
        let last = &mut self.deferred[usize::from(!programs)];
        let quiet = self.slicing && *last == deferred;
        *last = deferred.clone();
        if quiet || deferred.is_empty() {
            return;
        }
        emit_run_message(
            sink,
            rhei_tui::MessageLevel::Info,
            format!(
                "Deferred {} task(s) in non-concurrent states to a later pass: {}",
                deferred.len(),
                deferred.join(", ")
            ),
        );
        sink.emit(rhei_tui::RunEvent::TasksDeferred { pass, tasks: deferred });
    }

    /// The strict reading a refill takes: an exit's waits on a worker whose
    /// edit broke the plan (§FS-rhei-run.3.7.5), a slice's never does.
    fn load(&self, input: &Path) -> MietteResult<LoadedPlan> {
        if self.slicing {
            load_slice_plan(input)
        } else {
            load_run_plan(input)
        }
    }
}

/// A slice's strict reading: the plan as it is on disk, without waiting on the
/// worker whose edit broke it, restoring anything, or stopping the run. A break
/// is left for the next ordinary checkpoint. §FS-rhei-inflight-refill.4
fn load_slice_plan(input: &Path) -> MietteResult<LoadedPlan> {
    load_plan(input).and_then(kept_as_last_loaded)
}
