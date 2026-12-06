// One recovery clause across scheduling and completed attempts. §FS-rhei-agents.5.2.1

/// The halt an exhausted budget prints, wherever it is printed from.
///
/// Two moments reach it: the pass that declines to spawn because the budget is
/// gone, and the attempt that spent the last of it, which knows one run earlier
/// that no later pass will run the state again. One value renders both, so the
/// operator reads one sentence rather than two that disagree about what happens
/// next; this is its fixed form for a visit with no grant.
// §FS-rhei-agents.3.2.1 §FS-rhei-agents.3.2.3
#[cfg(test)]
fn budget_spent_halt_line(task_id: &str, state_name: &str, budget: u64, owed: &str) -> String {
    render_spent_visit_halt(
        task_id,
        state_name,
        budget,
        owed,
        HaltRecovery::Visit { configured: budget, checkpoints: None },
    )
}

/// What the run will do about a ticket whose attempt just stalled.
///
/// The stall message predicts engine behaviour, so it has to be conditioned on
/// the thing that decides that behaviour. Conditioning it on the completion
/// condition alone made the run promise a retry it had already ruled out — the
/// same class of untruth as the result stub that said no agent had run.
// §FS-rhei-agents.3.2.1
#[derive(Clone, Debug)]
enum RetryOutlook {
    /// A later pass will spawn this invocation again.
    AttemptsLeft,
    /// The attempt that just finished was the last one this visit gets.
    BudgetSpent { budget: u64, attempt: SpentAttempt },
    /// Effective spent allowance and configured recovery grant. §FS-rhei-retry.3
    BudgetSpentWithRecovery { budget: u64, recovery: HaltRecovery, attempt: SpentAttempt },
}

/// The invocation visit a spent outlook's attempt belongs to, as its halt's
/// record reports it. §FS-rhei-run-json.2.1
#[derive(Clone, Debug)]
struct SpentAttempt {
    of: InvocationVisit,
    /// The visit's charged attempts once this one is.
    charged: u64,
    /// The arm's own completion condition is met, so what its halt line names
    /// is its siblings' debt, none of which is its record's.
    settled: bool,
}

impl SpawnPlan {
    /// Whether the attempt about to run leaves another one behind it.
    ///
    /// Asked *before* the spawn and answered about the state of the visit after
    /// it, because the message that needs it is printed when that spawn has
    /// already finished. An interrupted spawn never reaches that message, so the
    /// charge this predicts is the charge that happens. A poll state's own
    /// exhaustion rule is its only bound, so it always has attempts left here.
    // §FS-rhei-agents.3.2.1 §FS-rhei-agents.3.2.3
    fn retry_outlook(&self, budget: AttemptBudget) -> RetryOutlook {
        let AttemptBudget::Visit(budget) = budget else {
            return RetryOutlook::AttemptsLeft;
        };
        let configured = budget;
        let budget = self.effective_allowance(budget);
        let charged = self.charged.saturating_add(1);
        let attempt = SpentAttempt { of: self.invocation_visit(), charged, settled: false };
        if charged < budget {
            RetryOutlook::AttemptsLeft
        } else if configured == budget {
            RetryOutlook::BudgetSpent { budget, attempt }
        } else {
            RetryOutlook::BudgetSpentWithRecovery {
                budget,
                recovery: HaltRecovery::Visit { configured, checkpoints: None },
                attempt,
            }
        }
    }
}

impl RetryOutlook {
    /// Whether the attempt that just finished was the visit's last.
    /// §FS-rhei-inflight-refill.5.2
    fn is_spent(&self) -> bool {
        !matches!(self, RetryOutlook::AttemptsLeft)
    }

    /// The spent visit this outlook's halt reports, given what the completion
    /// condition is still owed; `None` while attempts are left.
    /// §FS-rhei-agents.3.2.1 §FS-rhei-run-json.2.1
    fn spent_visit(&self, task_id: &str, state_name: &str, missing: &[String]) -> Option<SpentVisit> {
        let (budget, recovery, attempt) = match self {
            RetryOutlook::AttemptsLeft => return None,
            RetryOutlook::BudgetSpent { budget, attempt } => {
                (*budget, HaltRecovery::Visit { configured: *budget, checkpoints: None }, attempt)
            }
            RetryOutlook::BudgetSpentWithRecovery { budget, recovery, attempt } => {
                (*budget, *recovery, attempt)
            }
        };
        let owed = if attempt.settled { Vec::new() } else { missing.to_vec() };
        let hold = SpentVisitHold::Unmet { label: completion_debt_label(missing), owed };
        Some(SpentVisit {
            task: task_id.to_string(),
            state: state_name.to_string(),
            of: attempt.of.clone(),
            spent: attempt.charged,
            allowance: budget,
            cause: SpentVisitCause::Attempts { hold, recovery },
        })
    }

    /// Say what the run does about this stalled attempt: a later pass, or, after
    /// the visit's last attempt, nothing, with the spent visit's record right
    /// after its line. §FS-rhei-agents.3.2.1 §FS-rhei-run-json.2.1
    fn emit_halt(
        &self,
        task_id: &str,
        state_name: &str,
        missing: &[String],
        sink: &Arc<dyn rhei_tui::EventSink>,
    ) {
        match self.spent_visit(task_id, state_name, missing) {
            Some(halt) => halt.emit(sink),
            None => emit_run_message(
                sink,
                rhei_tui::MessageLevel::Warn,
                format!(
                    "  halting Task {task_id} in state '{state_name}': the completion condition \
                     is not met, so no transition fires; a later pass runs the state again."
                ),
            ),
        }
    }

    /// This outlook for an arm whose own completion condition is met, which
    /// owes none of what its line names. §FS-rhei-run-json.2.1
    fn settled(self) -> Self {
        match self {
            Self::BudgetSpent { budget, attempt } => {
                Self::BudgetSpent { budget, attempt: SpentAttempt { settled: true, ..attempt } }
            }
            Self::BudgetSpentWithRecovery { budget, recovery, attempt } => {
                let attempt = SpentAttempt { settled: true, ..attempt };
                Self::BudgetSpentWithRecovery { budget, recovery, attempt }
            }
            left => left,
        }
    }
}

/// The configured refill and supervisor context, independent of effective spend.
/// Poll exhaustion offers no visit grant. §FS-rhei-retry.3
#[derive(Clone, Copy, Debug)]
enum HaltRecovery {
    Visit { configured: u64, checkpoints: Option<usize> },
    Poll,
}

/// Preserve the existing ending verbatim and append the applicable recovery: the
/// spent visit's line, in its fixed form for an unmet condition.
/// §FS-rhei-agents.5.2.1 §FS-rhei-retry.3
#[cfg(test)]
fn render_spent_visit_halt(
    task: &str,
    state: &str,
    spent: u64,
    owed: &str,
    recovery: HaltRecovery,
) -> String {
    render_spent_visit_hold(task, state, spent, &spent_visit_unmet(owed), recovery)
}

/// What holds a spent visit whose completion condition is unmet, as its halt
/// line says it after the spent attempts. §FS-rhei-agents.3.2.1
fn spent_visit_unmet(owed: &str) -> String {
    format!("the completion condition is still unmet: {owed}")
}

/// The halt line around what holds the visit: the prefix scripts match through
/// `attempts spent on this visit`, then `hold`, then the ending and recovery.
/// `hold` is the unmet completion condition, or the destination's refusal of the
/// edge a met one selected. §FS-rhei-agents.3.2.1 §FS-rhei-errors.1.5.2 §FS-rhei-retry.3
fn render_spent_visit_hold(
    task: &str,
    state: &str,
    spent: u64,
    hold: &str,
    recovery: HaltRecovery,
) -> String {
    let mut line = format!("  halting Task {task} in state '{state}': {spent} attempts spent on this visit and {hold}. The ticket stays in '{state}'.");
    let remedy = retry_remedy(task);
    match recovery {
        HaltRecovery::Visit { configured, checkpoints: None } => line.push_str(&format!(" To give this visit {configured} more attempts, run: {remedy}.")),
        HaltRecovery::Visit { configured, checkpoints: Some(count) } => line.push_str(&format!(" Its subtree is still held with {count} unread checkpoint{}. To give this visit {configured} more attempts and keep the hold, run: {remedy} (its self-loop would release the subtree instead).", if count == 1 { "" } else { "s" })),
        HaltRecovery::Poll => {},
    }
    line
}

/// Read supervisor events from the same loaded plan used to schedule the task.
/// §FS-rhei-retry.3 §FS-rhei-supervision.3.5
fn visit_halt_recovery(
    budget: AttemptBudget,
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    task: &rhei_core::ast::Task,
) -> HaltRecovery {
    match budget {
        AttemptBudget::Visit(configured) => HaltRecovery::Visit {
            configured,
            checkpoints: task_is_supervising(task, machine)
                .then(|| supervision_checkpoints(metadata, &task.id).len()),
        },
        AttemptBudget::Poll { .. } => HaltRecovery::Poll,
    }
}

impl RetryOutlook {
    /// Attach context before an attempt leaves the scheduling thread. §FS-rhei-agents.5.2.1
    fn with_recovery(self, recovery: HaltRecovery) -> Self {
        match self {
            Self::BudgetSpent { budget, attempt } | Self::BudgetSpentWithRecovery { budget, attempt, .. } => {
                Self::BudgetSpentWithRecovery { budget, recovery, attempt }
            }
            left => left,
        }
    }
}
