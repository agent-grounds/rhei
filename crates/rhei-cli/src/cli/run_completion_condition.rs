// The completion condition asked of one invocation at a time, and the two
// questions `rhei run` puts to it: *may this invocation be skipped* before a
// pass spawns it, and *has the state finished* once one has exited.
//
// Its own part because those two moments used to hold two different rules. The
// scheduler asked only whether the declared `outputs:` were on disk, so an
// invocation that had failed the condition on one pass — outputs written, the
// ticket's terminal result never written — was read on the next as having
// nothing left to do, and the ticket advanced into a `final: true` state on the
// strength of artifacts that had never answered for it. One rule, one place.

// §AR-source-file-size.3 §FS-rhei-agents.3.2 §FS-rhei-run.3

/// Why existing work is eligible, shared by completion and its skip explanation.
/// §FS-rhei-agents.3.2 §FS-rhei-agent-visit-pairing.6
#[derive(PartialEq, Eq)]
enum VisitWork {
    OwnRecord,
    PairedRecord,
    FirstVisit,
}

/// One state visit, ready to be asked the completion condition about each of
/// its invocations.
///
/// `artifact_root` is the owning rhei's execution root: where declared
/// `outputs:` resolve and where results live. One field, not two same-typed
/// roots, because both resolve against the same place and a run-level root
/// passed here would look in the wrong directory for a Panta project member.
/// §FS-rhei-agents.3.2 condition (2)
/// `runtime_dir` is where this invocation's spawn record and the transition
/// ledger used by its run live. §FS-rhei-agents.8.4
/// `finishes_ticket` is a property of the *edge* the exit would select, not of
/// the state, which is why it is settled once here rather than re-derived per
/// invocation.
/// `invocations` is every invocation the pass resolved for this state, because
/// whether a record is orphaned is a question about all of them at once, and
/// `pairing` is that answer, read on first use. §FS-rhei-agent-visit-pairing.1
// §FS-rhei-agents.3.2 §FS-rhei-states.3.3 §FS-rhei-panta.6.2
struct InvocationCompletion<'a> {
    artifact_root: &'a Path,
    runtime_dir: &'a Path,
    task: &'a rhei_core::ast::Task,
    state_name: &'a str,
    current_state_raw: &'a str,
    machine: &'a rhei_validator::StateMachine,
    metadata: Option<&'a Metadata>,
    state_def: &'a rhei_validator::StateDef,
    finishes_ticket: bool,
    visit_count: u64,
    moves: u64,
    invocations: &'a [ResolvedAgent],
    pairing: std::cell::OnceCell<VisitPairing>,
    /// Where outputs, results and the ledger's moves are read: the disk, or a
    /// projection's reading of it. §FS-rhei-schedule.2
    observed: ArtifactObservation<'a>,
}

impl InvocationCompletion<'_> {
    /// Why an existing artifact belongs to work eligible for this visit, if it does.
    ///
    /// The invocation's own current-visit record answers first, whatever its
    /// ending. With none, the visit's one orphaned record may answer for it,
    /// when the pairing is unique. Only when the state has no record at all at the current move
    /// count, and no own record of any visit establishes an earlier one, does an
    /// upgraded workspace retain the legacy first-visit interpretation; moves
    /// through other states do not establish re-entry. A killed run's evidence
    /// for this visit stands in for the record that run never wrote.
    // §FS-rhei-agents.3.2 §FS-rhei-transitions.4.3 §FS-rhei-agent-visit-pairing.6.1
    // §FS-rhei-agent-visit-pairing.2 §FS-rhei-agent-visit-pairing.3 §FS-rhei-agent-visit-pairing.6
    fn work_eligibility(&self, resolved: &ResolvedAgent) -> Option<VisitWork> {
        let task_id = self.task.id.to_string();
        // An unreadable ledger is not eligible: the spawn it leads to refuses
        // on it by name. §FS-rhei-agents.8.1
        let own_names = self.own_names(resolved)?;
        let own = own_spawn_record(&own_names, &task_id, self.state_name, self.moves);
        if own
            .as_ref()
            .is_some_and(|record| record.proves_successful_work(&task_id, self.state_name, self.moves))
        {
            return Some(VisitWork::OwnRecord);
        }
        // Its own failed or still-running record of this visit decides; no orphan answers for it.
        if self.ran_under(&own_names) {
            return None;
        }
        if self.paired_with(&own_names) {
            return Some(VisitWork::PairedRecord);
        }
        (own.is_none()
            && !self.visit_pairing().ran_this_visit
            && !self.has_prior_state_visit()
            && !self.cut_off_by_killed_run(resolved))
            .then_some(VisitWork::FirstVisit)
    }

    /// Whether a run killed outright cut this invocation's visit off: the log
    /// its next attempt is planned under is taken, and that run's records name
    /// it. Its spawn site resumes or refuses it; its outputs are not reused.
    // §FS-rhei-agent-visit-pairing.6.1 §FS-rhei-agents.8.1.1
    fn cut_off_by_killed_run(&self, resolved: &ResolvedAgent) -> bool {
        let Some(number) = self.log_number() else { return false };
        let identity = resolved_agent_log_identity(resolved);
        let task_id = self.task.id.to_string();
        let plan = plan_spawn_attempt(
            self.runtime_dir,
            self.artifact_root,
            &task_id,
            self.state_name,
            identity.as_deref(),
            number,
        );
        // A projected visit is one no run has reached, so none was cut off. §FS-rhei-schedule.2
        plan.moves == self.moves && killed_run_names_log(&plan, self.artifact_root)
    }

    /// A departure proves a prior visit, including a visit that began before
    /// the ledger. Two arrivals also prove re-entry in a partial history.
    /// A lone arrival can be the first visit, even after other task moves.
    // §FS-rhei-agents.3.2
    fn has_prior_state_visit(&self) -> bool {
        let owning = self.artifact_root.join("runtime/state-transitions.log");
        let running = self.runtime_dir.join("state-transitions.log");
        let task_id = self.task.id.to_string();
        let mut moves = Vec::new();
        for path in std::iter::once(&owning).chain((running != owning).then_some(&running)) {
            let Ok(raw) = fs::read_to_string(path) else { continue };
            moves.extend(parse_ledger(&raw).into_iter().filter(|(id, _, _)| *id == task_id).map(|(_, from, to)| (from, to)));
        }
        // §FS-rhei-schedule.2: a projection's moves count as the ledger lines a run writes.
        moves.extend(self.observed.moves_of(&task_id).iter().cloned());
        let mut entries = 0;
        for (from, to) in moves {
            if normalized_state_name(&from, self.machine) == self.state_name {
                return true;
            }
            if normalized_state_name(&to, self.machine) == self.state_name {
                entries += 1;
                if entries > 1 {
                    return true;
                }
            }
        }
        false
    }

    /// Whether this invocation still owes the ticket something: successful
    /// work eligible for this visit, a declared `outputs:` artifact of *its*
    /// identity, or — when the edge this exit would select finishes the ticket
    /// — its own result.
    ///
    /// The current caller's exit is still held by its post-exit path. Reading a
    /// persisted exit here answers only whether on-disk work can be reused
    /// rather than spawned again, at both moments this condition is asked.
    // §FS-rhei-agents.3.2 §FS-rhei-states.3.3
    fn invocation_is_pending(&self, resolved: &ResolvedAgent) -> bool {
        if !self.state_def.outputs.is_empty() && self.work_eligibility(resolved).is_none() {
            return true;
        }
        if !state_outputs_exist_for_resolved_invocation(
            self.artifact_root,
            self.task,
            self.state_name,
            self.current_state_raw,
            self.machine,
            self.metadata,
            self.state_def,
            resolved,
            self.observed,
        ) {
            return true;
        }
        if !self.finishes_ticket {
            return false;
        }
        let identity = fanout_result_identity(
            Some(self.state_def),
            resolved.target.as_ref(),
            resolved.model.as_deref(),
        );
        let path = invocation_result_file_path(
            self.artifact_root,
            &self.task.id.to_string(),
            ResultInvocation {
                state: self.state_name,
                visit_count: self.visit_count,
                identity: identity.as_deref(),
            },
        );
        !self.observed.has_content(&path)
    }
}

/// Whether any invocation of this state still owes the ticket something.
///
/// One invocation exiting is not the state finishing: the run must not select a
/// transition while a sibling is still to write. Gating on declared outputs
/// alone let a fan-out state with none advance on the first exit, with the merge
/// then running once per invocation and, on a terminal edge, once per invocation
/// that arrived after the ticket had left.
// §FS-rhei-agents.3.2 §FS-rhei-states.3.3 §FS-rhei-panta.6.2
#[allow(clippy::too_many_arguments)]
fn task_has_pending_agent_invocations(
    artifact_root: &Path,
    runtime_dir: &Path,
    task: &rhei_core::ast::Task,
    state_name: &str,
    current_state_raw: &str,
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    state_def: &rhei_validator::StateDef,
    settings: &RheiSettings,
    opts: &RunOptions,
    selected_to: Option<&str>,
) -> MietteResult<bool> {
    let invocations = resolve_agent_invocations_for_task(
        machine,
        state_name,
        settings,
        opts,
        Some(task),
    )?;
    let completion = InvocationCompletion {
        artifact_root,
        runtime_dir,
        task,
        state_name,
        current_state_raw,
        machine,
        metadata,
        state_def,
        finishes_ticket: selected_to.is_some_and(|to| is_terminal_state(to, machine)),
        visit_count: render_visit_count(
            metadata,
            &task.id,
            state_name,
            current_state_raw,
            machine,
        ),
        moves: ticket_move_count(artifact_root, runtime_dir, &task.id.to_string()),
        invocations: &invocations,
        pairing: std::cell::OnceCell::new(),
        // Asked after a real exit, so of what it left on disk.
        observed: ArtifactObservation::DISK,
    };
    Ok(invocations.iter().any(|resolved| completion.invocation_is_pending(resolved)))
}

/// Which of the invocations a pass resolved for `task` it must actually spawn.
///
/// A pass skips an invocation only when the whole completion condition already
/// holds for it — the declared artifacts *and*, on a terminal edge, its own
/// result. Skipping on the declared outputs alone is what let a stalled ticket
/// be reclassified as finished a pass later; the recovery the execution loop
/// prescribes is to run the state again, and this is where that happens.
///
/// A state that declares no `outputs:` is never skipped. It has no artifact of
/// its own that could stand as proof its work was done, and the ticket's result
/// file cannot stand in for one: it is shared with every state the ticket has
/// passed through, so a result written earlier would excuse a state that has not
/// run at all.
///
/// A target edited in place keeps the visit's finished work: the note naming
/// the record that answers for it, or the warning for an edit too ambiguous to
/// pair, is printed on the sink `pairing_notes` names. First-visit output reuse
/// is explained there too. §FS-rhei-agent-visit-pairing.6
/// A reader that only asks passes `None`: the ready filter asks on every slice of a provider wait, and
/// would otherwise repeat the note each time. §FS-rhei-run.5.1
///
/// `artifact_root` is the ticket's own root, where its outputs and results sit:
/// its owning rhei's execution root in a Panta project. §AR-rhei-panta.5
// §FS-rhei-agents.3.2 §FS-rhei-agent-visit-pairing.4 §FS-rhei-agent-visit-pairing.5 §FS-rhei-run.3
#[allow(clippy::too_many_arguments)]
fn agent_invocations_to_spawn(
    rhei: &rhei_core::ast::Rhei,
    artifact_root: &Path,
    runtime_dir: &Path,
    task: &rhei_core::ast::Task,
    machine: &rhei_validator::StateMachine,
    state_name: &str,
    state_def: &rhei_validator::StateDef,
    invocations: Vec<ResolvedAgent>,
    // Where the note is said, and what it offers to redo reused work. §FS-rhei-reset.5.1
    pairing_notes: Option<(&Arc<dyn rhei_tui::EventSink>, &ResetOffer)>,
    // The disk for a run; a projection's reading for `rhei schedule`. §FS-rhei-schedule.2
    observed: ArtifactObservation<'_>,
) -> Vec<ResolvedAgent> {
    if state_def.outputs.is_empty() {
        return invocations;
    }
    let current_state_raw = task.state.as_str();
    let metadata = rhei.metadata.as_ref();
    let completion = InvocationCompletion {
        artifact_root,
        runtime_dir,
        task,
        state_name,
        current_state_raw,
        machine,
        metadata,
        state_def,
        finishes_ticket: selected_forward_transition(rhei, machine, task)
            .is_some_and(|to| is_terminal_state(&to, machine)),
        visit_count: render_visit_count(
            metadata,
            &task.id,
            state_name,
            current_state_raw,
            machine,
        ),
        // A projection's moves are this visit's too, so a re-entered state's new
        // visit never reads as already done. §FS-rhei-schedule.2
        moves: ticket_move_count(artifact_root, runtime_dir, &task.id.to_string())
            + observed.moves_of(&task.id.to_string()).len() as u64,
        invocations: &invocations,
        pairing: std::cell::OnceCell::new(),
        observed,
    };
    let mut pending = Vec::new();
    for resolved in &invocations {
        if completion.invocation_is_pending(resolved) {
            pending.push(resolved.clone());
        } else if let Some((sink, reset)) = pairing_notes {
            // Only actual skips speak; readiness probes pass no sink. §FS-rhei-agent-visit-pairing.6
            completion.announce_first_visit_reuse(sink, resolved, reset);
        }
    }
    // Said here, where the pass decides, not in the predicate, which is asked
    // again after every exit. §FS-rhei-agent-visit-pairing.4
    if let Some((sink, reset)) = pairing_notes {
        completion.announce_visit_pairing(sink, &pending, reset);
    }
    pending
}
