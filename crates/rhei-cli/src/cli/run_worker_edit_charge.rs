// What an exited worker's attempt is charged with once the run has decided
// about its reload: the revert kept on its spawn record, what its release and
// the operator are told, the reload that settles a held completion, and the
// charge of a reverted visit.
//
// Its own part because this is the attempt's account, read and written where
// an exit is routed; the registry beside it decides which attempt that is.

// §AR-source-file-size.3 §FS-rhei-run.3.7.4

impl WorkerRegions {
    /// How the exit held at `record` settles when the run stopped before
    /// routing it: `None` while the run goes on, or once its own completion
    /// settled it; otherwise the restore made on its behalf, which makes it a
    /// reverted attempt that ended on its own, or none, which makes it an
    /// interrupted one. §FS-rhei-run.3.7.4 §FS-rhei-run.3.7.6
    fn held_at_stop(&mut self, record: &Path) -> Option<Option<WorkerRevert>> {
        if !self.stopped {
            return None;
        }
        self.held.remove(record).map(|held| held.revert)
    }
}

impl PendingSlotRelease {
    /// Settle an exit held when the run stopped, as `settled` reads its record:
    /// unrouted however late, failed and announced when its region was
    /// restored, interrupted when not. §FS-rhei-run.3.7.4 §FS-rhei-run.3.7.6
    fn settle_held(&mut self, settled: impl FnOnce(&Path) -> Option<Option<WorkerRevert>>) {
        match self.held.take().as_deref().and_then(settled) {
            Some(Some(revert)) => announce_worker_revert(&revert, self),
            Some(None) => self.interrupted(),
            None => {}
        }
    }
}

/// Keep the revert on the attempt's spawn record, and say what the visit has
/// spent and whether this attempt was charged. §FS-rhei-run.3.7.4
fn record_spawn_revert(record: &Path, edit: &RevertedEdit) -> Option<(u64, bool)> {
    // §FS-rhei-agents.8.4: every record mutation preserves a simultaneous grant.
    let stored = update_spawn_record(record, |stored| {
        let Some(mut stored) = stored else { return Ok(None) };
        stored.reverted = Some(edit.clone());
        Ok(Some(stored))
    }).ok()??;
    Some((stored.charged, stored.attempt_charged))
}

/// Whether the run reverted the edit of the attempt recorded at `record`, read
/// where an exit is routed on another thread than its restore. §FS-rhei-run.3.7.4
fn attempt_was_reverted(record: &Path) -> bool {
    read_spawn_record(record).is_some_and(|stored| stored.reverted.is_some())
}

/// The worker whose exit found a break the run stops on is recorded the way an
/// interruption is: uncharged, its exit unrouted. §FS-rhei-run.3.7.6
fn uncharge_stopped_attempt(record: &Path) {
    // §FS-rhei-agents.8.4: interruption changes charges, not audited allowances.
    let _ = update_spawn_record(record, |stored| {
        let Some(mut stored) = stored else { return Ok(None) };
        if stored.attempt_charged {
            stored.charged = stored.charged.saturating_sub(1);
            stored.attempt_charged = false;
        }
        stored.ending = "interrupted".to_string();
        Ok(Some(stored))
    });
}

/// What a budget spent on a reverted last attempt is still owed, as its halt
/// says it wherever the halt is printed. §FS-rhei-run.3.7.4
const REVERTED_EDIT_OWED: &str = "the plan, as re-read after the exit, does not load with its edit";

impl SpawnPlan {
    /// What the halt of a spent budget names as still owed: the reverted edit
    /// when the last attempt's was reverted, else the completion condition's
    /// debt. §FS-rhei-run.3.7.4 §FS-rhei-agents.3.2.1
    fn spent_budget_owed(&self, owed: &[String]) -> String {
        if self.previous.as_ref().is_some_and(|prev| prev.reverted.is_some()) {
            return REVERTED_EDIT_OWED.to_string();
        }
        completion_debt_label(owed)
    }
}

impl WorkerRevert {
    /// The one warning a restore prints. §FS-rhei-run.3.7.7
    fn warning(&self) -> String {
        let task = &self.task_id;
        let spent = match (self.attempt_charged, self.budget) {
            (false, _) => "the attempt is not charged".to_string(),
            (true, AttemptBudget::Visit(budget)) => {
                format!("attempt {} of {budget} spent", self.charged)
            }
            (true, AttemptBudget::Poll { max_attempts }) => {
                format!("attempt {} of {max_attempts} (poll.max_attempts) spent", self.charged)
            }
        };
        format!(
            "warning: Task {task}'s edit to its own task body broke the plan at {}\n         \
             ({}).\n         Reverted Task {task} to its text before this attempt; {spent}.\n         \
             The reverted text is {}\n  help: {}",
            self.location,
            self.message,
            self.reverted_display,
            worker_edit_help()
        )
    }
}

/// Put a restore's key on the attempt's release and tell the operator, with the
/// halt when it spent the last attempt. §FS-rhei-run.3.7.4 §FS-rhei-run.3.7.7
fn announce_worker_revert(revert: &WorkerRevert, release: &mut PendingSlotRelease) {
    let sink = &release.sink.clone();
    release.reverted(&revert.location);
    emit_run_message(sink, rhei_tui::MessageLevel::Warn, revert.warning());
    // A restore is a revert, so its attempt is the visit's last reverted one.
    let spent = revert.budget.spent(revert.charged, true).filter(|_| revert.attempt_charged);
    if let Some(budget) = spent {
        revert.spent_visit(budget).emit(sink);
    }
}

impl WorkerRevert {
    /// The visit its reverted attempt spent, `allowance` being the budget it
    /// spent: it owes no file, and a poll's names no retry, so has no record.
    /// §FS-rhei-run.3.7.4 §FS-rhei-run-json.2.1
    fn spent_visit(&self, allowance: u64) -> SpentVisit {
        let hold = SpentVisitHold::Unmet { label: REVERTED_EDIT_OWED.to_string(), owed: Vec::new() };
        SpentVisit {
            task: self.task_id.clone(),
            state: self.state.clone(),
            of: self.of.clone(),
            spent: self.charged,
            allowance,
            cause: SpentVisitCause::Attempts { hold, recovery: self.recovery },
        }
    }
}

/// The reload after a worker's exit. A restore made on this completion's behalf
/// while it was held is told to its release here; when the reload stops the
/// run, the worker is recorded interrupted and uncharged rather than
/// half-recorded. §FS-rhei-run.3.7.5 §FS-rhei-run.3.7.6
fn reload_after_worker_exit(
    input: &Path,
    release: &mut PendingSlotRelease,
    spawn_record: &Path,
) -> MietteResult<LoadedPlan> {
    let reloaded = load_run_plan(input);
    let held = worker_regions().held.remove(spawn_record);
    if let Some(revert) = held.and_then(|held| held.revert) {
        announce_worker_revert(&revert, release);
    }
    reloaded.inspect_err(|_| {
        release.interrupted();
        uncharge_stopped_attempt(spawn_record);
    })
}

/// The reverted visit's charge: a failed attempt and no transition; on a poll
/// state the attempt counts against `poll.max_attempts` as a self-loop's does,
/// with no exhaustion edge fired here. A poll whose bound this attempt spent is
/// stalled rather than scheduled: no attempt follows it, so none is waited for,
/// as none is for a stalled ticket on any other state. §FS-rhei-run.3.7.4
fn charge_reverted_attempt(
    release: &mut PendingSlotRelease,
    reloaded: &LoadedPlan,
    input: &Path,
    machine: &rhei_validator::StateMachine,
    task_id: &str,
    state: &str,
    spawn_record: &Path,
) -> MietteResult<()> {
    release.failed("its edit broke the plan and was reverted");
    let Some(task) = find_task_by_id(&reloaded.rhei.tasks, &parse_task_id(task_id)) else {
        return Ok(());
    };
    let bound = machine.states.get(state).and_then(|def| def.poll.as_ref());
    let spent = bound.zip(read_spawn_record(spawn_record)).is_some_and(|(poll, stored)| {
        let budget = AttemptBudget::Poll { max_attempts: u64::from(poll.max_attempts) };
        budget.spent(stored.charged, stored.reverted.is_some()).is_some()
    });
    record_poll_self_loop(reloaded, input, machine, task, state, state, spent.then_some(0))
        .map(|_| ())
}
