// A spent visit's halt as one value. Every place the run halts a visit whose
// attempts are spent, or a poll visit whose kills are, builds one, and both the
// line an operator reads and the `spent_visit_halt` record a program routes on
// are rendered from it, so the two cannot disagree. The run's memory of the
// halts it has reported sits beside it, around the run's sink.
//
// Its own part because the attempt that spends a visit, every spawn site that
// declines one, a reverted edit and the kill halt all reach it, and none of
// them is where the record belongs.

// §AR-source-file-size.3 §FS-rhei-run-json.2.1 §FS-rhei-agents.3.2.3

/// Which invocation's visit a halt is of: the visit, its ticket's move count,
/// and the `{identity}` segment the invocation's log name carries, `None` for
/// an invocation without one. §FS-rhei-agents.8.1 §FS-rhei-agents.8.4
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct InvocationVisit {
    visit: u64,
    identity: Option<String>,
}

impl SpawnPlan {
    /// The invocation visit this plan's spawn belongs to. §FS-rhei-agents.8.4
    fn invocation_visit(&self) -> InvocationVisit {
        InvocationVisit { visit: self.moves, identity: self.identity.clone() }
    }

    /// Tell the run this plan's process is starting, so that a halt of its
    /// visit after this writes a record of its own. Every spawn site calls it
    /// at its launch, agent or program, alone or pooled, and none calls it
    /// where it declines the visit. §FS-rhei-run-json.2.1 §FS-rhei-reset.2.5.3
    fn launching(&self, task_id: &str, sink: &Arc<dyn rhei_tui::EventSink>) {
        let of = self.invocation_visit();
        sink.visit_launched(task_id, of.visit, of.identity.as_deref());
    }
}

/// What holds a spent visit: its completion condition, still unmet, or the
/// destination that refused the edge its met condition selected.
/// §FS-rhei-run-json.2.1 §FS-rhei-errors.1.5.2
#[derive(Debug)]
enum SpentVisitHold {
    /// `label` is how the halt line names the debt; `owed` is the invocation's
    /// own artifacts among it, as the record lists them.
    Unmet { label: String, owed: Vec<String> },
    Refused { refusal: DestinationRefusal, own_last_met: bool },
}

impl SpentVisitHold {
    /// The clause the halt line puts after the spent attempts. §FS-rhei-agents.3.2.1
    fn clause(&self) -> String {
        match self {
            Self::Unmet { label, .. } => spent_visit_unmet(label),
            Self::Refused { refusal, own_last_met } => refusal.spent_visit_hold(*own_last_met),
        }
    }
}

/// Why the visit is spent. §FS-rhei-agents.3.2.3
#[derive(Debug)]
enum SpentVisitCause {
    /// Its `attempts:` and every grant, with what holds it and what its line
    /// offers: a poll's recovery offers no `rhei retry` (§FS-rhei-run.3.7.4).
    Attempts { hold: SpentVisitHold, recovery: HaltRecovery },
    /// A poll visit's kills; `configured` is what one grant allows.
    Kills { configured: u64 },
}

/// One spent visit's halt: the facts both its line and its record read.
/// §FS-rhei-run-json.2.1
#[derive(Debug)]
struct SpentVisit {
    task: String,
    state: String,
    of: InvocationVisit,
    /// The attempts charged, or the kills.
    spent: u64,
    /// The attempts with every grant, the count the attempt line says is spent,
    /// or the kills the visit tolerates. §FS-rhei-retry.2
    allowance: u64,
    cause: SpentVisitCause,
}

/// The command a halt naming `rhei retry` advises, with the qualified id.
/// §FS-rhei-retry.3
fn retry_remedy(task: &str) -> String {
    format!("rhei retry {task}")
}

impl SpentVisit {
    /// The halt line, byte for byte as the run printed it before the record
    /// existed. §FS-rhei-retry.3 §FS-rhei-agents.3.2.1
    fn line(&self) -> String {
        match &self.cause {
            SpentVisitCause::Attempts { hold, recovery } => render_spent_visit_hold(
                &self.task,
                &self.state,
                self.allowance,
                &hold.clause(),
                *recovery,
            ),
            SpentVisitCause::Kills { configured } => {
                kill_halt_line(&self.task, &self.state, self.spent, *configured)
            }
        }
    }

    /// The record, `None` where the line names no `rhei retry`: a poll whose
    /// reverted attempts spent `poll.max_attempts`. §FS-rhei-run-json.2.1
    fn record(&self) -> Option<rhei_tui::SpentVisitRecord> {
        let mut record = rhei_tui::SpentVisitRecord {
            task: self.task.clone(),
            state: self.state.clone(),
            reason_code: "attempts_spent".to_string(),
            hold: "unmet".to_string(),
            spent: self.spent,
            allowance: self.allowance,
            owed: Vec::new(),
            remedy: retry_remedy(&self.task),
            identity: self.of.identity.clone(),
            unread_checkpoints: None,
            to: None,
            missing_inputs: None,
            visits: None,
            visit: self.of.visit,
        };
        let (hold, checkpoints) = match &self.cause {
            SpentVisitCause::Attempts { recovery: HaltRecovery::Poll, .. } => return None,
            SpentVisitCause::Kills { .. } => {
                record.reason_code = "kills_spent".to_string();
                return Some(record);
            }
            SpentVisitCause::Attempts { hold, recovery: HaltRecovery::Visit { checkpoints, .. } } => {
                (hold, checkpoints)
            }
        };
        record.unread_checkpoints = checkpoints.map(|count| count as u64);
        match hold {
            SpentVisitHold::Unmet { owed, .. } => record.owed = owed.clone(),
            // The repair is the refusal's; the input is never `owed`. §FS-rhei-errors.1.5.2
            SpentVisitHold::Refused { refusal, .. } => {
                record.hold = "destination_refused".to_string();
                record.to = Some(refusal.destination().to_string());
                match refusal {
                    DestinationRefusal::Visits(budget) => record.visits = Some(budget.limit),
                    DestinationRefusal::MissingInputs { entries, .. } => {
                        record.missing_inputs = Some(entries.clone());
                    }
                }
            }
        }
        Some(record)
    }

    /// Print the line and, right after it in one emission so nothing comes
    /// between them, the record. A kill halt is a spawn refusal and prints as
    /// one, at `error`; every other halt at `warn`. §FS-rhei-run-json.2.1
    fn emit(&self, sink: &Arc<dyn rhei_tui::EventSink>) {
        let (level, text) = match self.cause {
            SpentVisitCause::Kills { .. } => (rhei_tui::MessageLevel::Error, format!("  {}", self.line())),
            SpentVisitCause::Attempts { .. } => (rhei_tui::MessageLevel::Warn, self.line()),
        };
        let mut events = vec![rhei_tui::RunEvent::Message { level, text }];
        events.extend(self.record().map(|record| rhei_tui::RunEvent::SpentVisitHalt { record }));
        sink.emit_together(events);
    }
}

/// What makes a record the one a run writes: its ticket, visit, invocation
/// identity and allowance. §FS-rhei-run-json.2.1
type ReportedHalt = (String, u64, Option<String>, u64);

/// The run's memory of the halts it has reported, around the run's sink: one
/// record per ticket, visit, invocation and allowance in a run, whatever prints
/// the line again, until that visit's invocation is spawned again. Every other
/// event, the line included, passes as it is.
/// §FS-rhei-run-json.2.1 §FS-rhei-run.3.6.1 §FS-rhei-inflight-refill.5.2 §FS-rhei-reset.2.5.3
struct SpentVisitsReported {
    inner: Arc<dyn rhei_tui::EventSink>,
    reported: Mutex<HashSet<ReportedHalt>>,
}

impl SpentVisitsReported {
    fn around(inner: Arc<dyn rhei_tui::EventSink>) -> Arc<dyn rhei_tui::EventSink> {
        Arc::new(Self { inner, reported: Mutex::new(HashSet::new()) })
    }

    /// Whether `event` passes: anything but a record this run already wrote.
    fn passes(&self, event: &rhei_tui::RunEvent) -> bool {
        let rhei_tui::RunEvent::SpentVisitHalt { record } = event else { return true };
        let key = (record.task.clone(), record.visit, record.identity.clone(), record.allowance);
        self.reported.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(key)
    }
}

impl rhei_tui::EventSink for SpentVisitsReported {
    fn emit(&self, event: rhei_tui::RunEvent) {
        if self.passes(&event) {
            self.inner.emit(event);
        }
    }

    fn emit_together(&self, events: Vec<rhei_tui::RunEvent>) {
        self.inner.emit_together(events.into_iter().filter(|event| self.passes(event)).collect());
    }

    /// Forget the visit's record for this invocation, whatever its allowance;
    /// another arm's stays. The spawn token is never part of a key.
    fn visit_launched(&self, task: &str, visit: u64, identity: Option<&str>) {
        let mut reported = self.reported.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        reported.retain(|(t, v, i, _)| !(t == task && *v == visit && i.as_deref() == identity));
        self.inner.visit_launched(task, visit, identity);
    }
}

/// Whether an agent state fans out, so each arm owes its own artifacts.
/// A `program:` state never does. §FS-rhei-programs.2 §FS-rhei-run-json.2.1
fn state_fans_out(state_def: &rhei_validator::StateDef) -> bool {
    state_def.program.is_none()
        && (!state_def.all_targets.is_empty() || !state_def.all_models.is_empty())
}

/// The halt of a spent visit at every spawn site, agent or program, alone or
/// pooled. Its line names what the completion condition still owes, or, when the
/// visit's work met it, the destination that refused the edge it selected, by
/// the rule the run report reads; its record lists what `arm` owes of that.
/// `spent` is the allowance [`SpawnPlan::budget_spent`] found spent.
/// §FS-rhei-agents.3.2.1 §FS-rhei-errors.1.5.2 §FS-rhei-retry.3 §FS-rhei-run-json.2.1
#[allow(clippy::too_many_arguments)]
fn spent_visit_at_spawn_site(
    task_id: &str,
    site: NoAdvanceContext<'_>,
    workers: VisitWorkers<'_>,
    rhei: &rhei_core::ast::Rhei,
    plan: &SpawnPlan,
    spent: u64,
    budget: AttemptBudget,
    arm: Option<&ResolvedAgent>,
) -> SpentVisit {
    let state_def = site.machine.states.get(site.state);
    let selected_to = selected_forward_transition(rhei, site.machine, site.task);
    let owed: Vec<String> = if state_def.is_some_and(|def| def.program.is_some()) {
        missing_previous_program_outputs(
            site.artifact_root, site.machine, site.metadata, site.task, site.state, plan,
        )
        .iter()
        .map(MissingRequiredOutput::warning_entry)
        .collect()
    } else {
        collect_missing_required_outputs(
            site.workspace_root,
            site.artifact_root,
            site.machine,
            site.metadata,
            site.task,
            site.state,
            selected_to.as_deref(),
        )
    };
    let recovery = visit_halt_recovery(budget, site.machine, site.metadata, site.task);
    let refused = owed.is_empty().then(|| site.refused_visit_edge(rhei, workers)).flatten();
    // A reverted last attempt met nothing, and owes no file. §FS-rhei-run.3.7.4
    let reverted = plan.previous.as_ref().is_some_and(|last| last.reverted.is_some());
    let own_last_met = plan.previous.as_ref().is_some_and(|last| {
        last.reverted.is_none() && last.proves_successful_work(&last.task, &last.state, plan.moves)
    });
    let hold = match refused {
        Some(refusal) => SpentVisitHold::Refused { refusal, own_last_met },
        None => SpentVisitHold::Unmet {
            label: plan.spent_budget_owed(&owed),
            // Each arm of a fan-out owes its own, where the line names every arm's.
            owed: match arm.filter(|_| state_def.is_some_and(state_fans_out)) {
                _ if reverted => Vec::new(),
                Some(arm) => collect_missing_required_outputs_for_resolved_invocation(
                    site.artifact_root,
                    site.machine,
                    site.metadata,
                    site.task,
                    site.state,
                    selected_to.as_deref(),
                    arm,
                ),
                None => owed,
            },
        },
    };
    SpentVisit {
        task: task_id.to_string(),
        state: site.state.to_string(),
        of: plan.invocation_visit(),
        spent: plan.charged,
        allowance: spent,
        cause: SpentVisitCause::Attempts { hold, recovery },
    }
}
