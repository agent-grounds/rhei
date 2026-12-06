// What the run does with a supervising attempt's region once the check beside
// it has judged it: the put-back under the stable writer lock, what the
// attempt's spawn record keeps for a retry, what the operator is told, and the
// two places an exit is checked: where it is reaped, and where a held exit
// settles.
//
// Its own part because this writes the plan, the record and the warning, while
// the module beside it only reads text.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite.8 §FS-rhei-supervisor-rewrite.10

/// The put-back an attempt's spawn record keeps, so a retry composed in a later
/// run is told the same thing. §FS-rhei-supervisor-rewrite.10
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct PutBackRecord {
    /// `<file>:<line>`, the file relative to the workspace root.
    location: String,
    /// The warning's items, in its words.
    items: Vec<String>,
    /// The reverted-text file.
    text: PathBuf,
}

impl SpawnRecord {
    /// Whether the run undid this attempt's edit, by a restore or a put-back:
    /// either way the attempt routes nothing. §FS-rhei-run.3.7.4 §FS-rhei-supervisor-rewrite.9
    fn edit_undone(&self) -> bool {
        self.reverted.is_some() || self.put_back.is_some()
    }
}

/// What a put-back tells the operator beyond a restore's fields. §FS-rhei-supervisor-rewrite.10
#[derive(Clone, Debug)]
struct PutBackNotice {
    items: Vec<String>,
    /// The ledger was rewritten, so its State, result and Assignee lines stayed.
    ledger_rewritten: bool,
}

/// Why a put-back's attempt failed, on its slot's release. §FS-rhei-supervisor-rewrite.9
const PUT_BACK_REASON: &str = "its edit changed what a supervisor may not change and was put back";

/// What a budget spent on a put-back attempt is still owed. §FS-rhei-supervisor-rewrite.9
const PUT_BACK_OWED: &str = "the plan, as re-read after the exit, changes what a supervisor may not change";

const PUT_BACK_HELP: &str = "rewrite only the title and body of a step marked (untouched); keep every \
     heading id, **State:**, **Prior:** and **Assignee:** line as it is";

const LEDGER_REWRITTEN: &str =
    "transition ledger no longer starts with what it held when this attempt spawned";

const RUNTIME_LINES_KEPT: &str = "no **State:**, result or **Assignee:** line was put back";

const PUT_BACK_STOP_HELP: &str = "the plan stopped loading when the run put back what the visit \
     may not change; fix it by hand, using what the visit wrote, then re-run";

impl PutBackNotice {
    /// The one warning a put-back prints. §FS-rhei-supervisor-rewrite.10
    fn warning(&self, revert: &WorkerRevert, spent: &str) -> String {
        let ledger = if self.ledger_rewritten {
            format!("\n         The {LEDGER_REWRITTEN}, so {RUNTIME_LINES_KEPT}.")
        } else {
            String::new()
        };
        format!(
            "warning: Task {}'s visit changed what a supervisor may not change at {}:\n         \
             {}.\n         Put those back as they were before this attempt and kept its other \
             edits; {spent}.\n         What it wrote is {}{ledger}\n  help: {PUT_BACK_HELP}",
            revert.task_id,
            revert.location,
            self.items.join("; "),
            revert.reverted_display,
        )
    }
}

/// The warning of a visit whose rewritten ledger left a runtime line changed
/// and nothing else to put back: uncharged, its transition not held back.
/// §FS-rhei-supervisor-rewrite.6.1 §FS-rhei-supervisor-rewrite.10
fn ledger_rewritten_warning(task_id: &str) -> String {
    format!(
        "warning: Task {task_id}'s visit: the {LEDGER_REWRITTEN},\n         so \
         {RUNTIME_LINES_KEPT}; the attempt is not charged."
    )
}

/// The warning of a visit whose sections the plan as loaded did not confirm:
/// nothing checked, uncharged, its transition not held back.
/// §FS-rhei-supervisor-rewrite.8.1 §FS-rhei-supervisor-rewrite.10
fn sections_unconfirmed_warning(task_id: &str) -> String {
    format!(
        "warning: Task {task_id}'s visit: the run could not read its subtree's sections as the \
         parser does,\n         so it checked nothing on this attempt; the attempt is not charged."
    )
}

/// Say that the sections were not confirmed, so nothing was checked: nothing is
/// put back or charged, and the exit routes as it would. §FS-rhei-supervisor-rewrite.8.1
fn sections_unconfirmed(release: &PendingSlotRelease, task_id: &str) -> Option<WorkerRevert> {
    let warning = sections_unconfirmed_warning(task_id);
    emit_run_message(&release.sink, rhei_tui::MessageLevel::Warn, warning);
    None
}

/// The sentence a retry's `## Previous Visits` paragraph ends with after a
/// put-back, each field name in backticks; `text` is the reverted-text file as
/// the prompt spells it. §FS-rhei-supervisor-rewrite.10 §FS-rhei-memory.4.4
fn put_back_retry_sentence(put_back: &PutBackRecord, text: &str) -> String {
    let items: Vec<String> = put_back
        .items
        .iter()
        .map(|item| {
            GuardedLine::FIELDS
                .iter()
                .fold(item.clone(), |item, field| item.replace(field.prefix(), &format!("`{}`", field.prefix())))
        })
        .collect();
    format!(
        " Its edit changed what a supervisor may not change \u{2014} {} \u{2014} so the run put \
         those back and kept its other edits; what it wrote is in `{text}`.",
        items.join("; ")
    )
}

/// Keep the put-back on the attempt's spawn record, and say what the visit has
/// spent and whether this attempt was charged. §FS-rhei-supervisor-rewrite.9
fn record_spawn_put_back(record: &Path, put_back: &PutBackRecord) -> Option<(u64, bool)> {
    // §FS-rhei-agents.8.4: every record mutation preserves a simultaneous grant.
    let stored = update_spawn_record(record, |stored| {
        let Some(mut stored) = stored else { return Ok(None) };
        stored.put_back = Some(put_back.clone());
        Ok(Some(stored))
    })
    .ok()??;
    Some((stored.charged, stored.attempt_charged))
}

/// Check a supervising attempt's exit on a plan that loads: put back, under the
/// stable writer lock, what a supervisor may not change in its region, keeping
/// the region it left beside the attempt's log and every other edit, and charge
/// the attempt; or warn, uncharged, that a rewritten ledger left a runtime line
/// as it is, or that the sections did not match the plan and nothing was
/// checked. A run that has stopped checks nothing.
// §FS-rhei-supervisor-rewrite.7 §FS-rhei-supervisor-rewrite.8 §FS-rhei-supervisor-rewrite.9
fn check_supervisor_edits(
    regions: &mut WorkerRegions,
    input: &Path,
    held: &HeldExit,
    record: &Path,
    release: &PendingSlotRelease,
) -> Option<WorkerRevert> {
    let region = &held.region;
    let baseline = region.supervision.as_ref().filter(|_| !regions.stopped)?;
    let local_id = rhei_core::node_heading::read_node_heading(&region.snapshot.heading)?.id;
    let lock = LockedPlanFile::open(&region.file).ok()?;
    let raw = lock.read_to_string("failed to read task file").ok()?;
    // Judged after the mark an editor may have saved, which is written back. §REQ-cross-platform.9
    let text = rhei_core::source::without_byte_order_mark(&raw);
    let mark = &raw[..raw.len() - text.len()];
    let moves = attempt_moves(baseline);
    // The plan the visit left, loaded under the lock; one that no longer loads confirms no section.
    let Ok(loaded) = load_plan(input) else { return sections_unconfirmed(release, &held.task_id) };
    let supervisor = find_task_by_id_str(&loaded.rhei.tasks, &held.task_id);
    let reloaded = supervisor.map(descendant_ids).unwrap_or_default();
    let judged = judge_region(baseline, moves.as_ref(), &region.snapshot, local_id, text, &reloaded)?;
    if judged.verdict.unconfirmed {
        return sections_unconfirmed(release, &held.task_id);
    }
    let Some(put_back) = judged.verdict.put_back else {
        if judged.verdict.ledger_rewritten {
            let warning = ledger_rewritten_warning(&held.task_id);
            emit_run_message(&release.sink, rhei_tui::MessageLevel::Warn, warning);
        }
        return None;
    };
    // A put-back is judged by what it adds to the faults of the plan the visit left.
    let left_faults = validation_errors(&loaded, &baseline.machine);
    drop(loaded);
    let (before, left, after) =
        (&text[..judged.start], &text[judged.start..judged.end], &text[judged.end..]);
    let reverted = reverted_text_path(&held.log);
    // The supervisor's text is kept before its region is overwritten, or not overwritten at all.
    let restored = format!("{mark}{before}{put_back}{after}");
    if fs::write(&reverted, left).is_err()
        || write_file_atomic_locked(&region.file, &restored, Some(&lock)).is_err()
    {
        return None;
    }
    drop(lock);
    let line = 1 + before.matches('\n').count() + put_back[..judged.verdict.first].matches('\n').count();
    let root = regions.root.clone();
    let entry = PutBackRecord {
        location: format!("{}:{line}", display_in_workspace(root.as_deref(), &region.file)),
        items: judged.verdict.items,
        text: reverted.clone(),
    };
    let charged = record_spawn_put_back(record, &entry);
    // §FS-rhei-supervisor-rewrite.8: a put-back the plan cannot load, or validate as it did, after stops the run.
    let added = plan_faults(input, &baseline.machine).map(|now| &now - &left_faults);
    if added.as_ref().map_or(true, |added| !added.is_empty()) {
        regions.stop_on_put_back(input, &held.task_id, &entry, added);
    }
    Some(WorkerRevert {
        task_id: held.task_id.clone(),
        state: held.state.clone(),
        location: entry.location,
        message: String::new(),
        reverted_display: display_in_workspace(root.as_deref(), &reverted),
        charged: charged.map_or(held.charged + 1, |(charged, _)| charged),
        attempt_charged: charged.is_none_or(|(_, this)| this),
        budget: held.budget,
        recovery: held.recovery,
        of: held.of.clone(),
        put_back: Some(PutBackNotice {
            items: entry.items,
            ledger_rewritten: judged.verdict.ledger_rewritten,
        }),
    })
}

/// A held exit settles: when nothing was restored on its behalf and the plan
/// now loads, a supervising one is checked against what its spawn kept, before
/// its exit is routed, and the run reloads after a put-back.
// §FS-rhei-supervisor-rewrite.11 §FS-rhei-supervisor-rewrite.8
fn check_settled_exit(
    input: &Path,
    held: Option<HeldExit>,
    record: &Path,
    release: &PendingSlotRelease,
    reloaded: MietteResult<LoadedPlan>,
) -> (Option<HeldExit>, MietteResult<LoadedPlan>) {
    let Some(mut held) = held else { return (None, reloaded) };
    if held.revert.is_some() || reloaded.is_err() {
        return (Some(held), reloaded);
    }
    held.revert = check_supervisor_edits(&mut worker_regions(), input, &held, record, release);
    match held.revert {
        Some(_) => (Some(held), load_run_plan(input)),
        None => (Some(held), reloaded),
    }
}

/// What `input` fails on: the loader's report, or the validation errors it has
/// under the supervisor's machine. §FS-rhei-supervisor-rewrite.8
fn plan_faults(input: &Path, machine: &rhei_validator::StateMachine) -> MietteResult<BTreeSet<String>> {
    Ok(validation_errors(&load_plan(input)?, machine))
}

/// The validation errors a loaded plan has under the supervisor's machine.
fn validation_errors(loaded: &LoadedPlan, machine: &rhei_validator::StateMachine) -> BTreeSet<String> {
    rhei_validator::validate_with_machine(&loaded.rhei, machine).errors.into_iter().collect()
}

impl WorkerRegions {
    /// Stop the run on a put-back after which the plan does not load, naming the
    /// supervising task, what was put back, and where the plan breaks, else
    /// where the put-back was; `fault` is the loader's report or the validation
    /// errors the put-back added. §FS-rhei-supervisor-rewrite.8 §FS-rhei-run.3.7.6
    fn stop_on_put_back(
        &mut self,
        input: &Path,
        task: &str,
        put_back: &PutBackRecord,
        fault: MietteResult<BTreeSet<String>>,
    ) {
        let root = self.root.clone();
        let at = fault.is_err().then(|| locate_plan_break(input)).flatten();
        let (place, inline) = match &at {
            Some(at) => {
                let file = display_in_workspace(root.as_deref(), &at.file);
                (format!("{file}:{}", at.line), format!(" ({})", at.message))
            }
            None => (put_back.location.clone(), String::new()),
        };
        let detail = match (&at, fault) {
            (Some(_), _) => String::new(),
            (None, Err(err)) => format!("\n\n{err}"),
            (None, Ok(added)) => {
                let errors: Vec<String> = added.iter().map(|error| format!("  - {error}")).collect();
                format!("\n\nThe plan no longer validates:\n{}", errors.join("\n"))
            }
        };
        let text = display_in_workspace(root.as_deref(), &put_back.text);
        self.stop();
        self.put_back_stop = Some(format!(
            "Task {task}'s put-back broke the plan at {place}{inline}: the run put back {} from \
             its visit, and what the visit wrote is {text}.{detail}",
            put_back.items.join("; ")
        ));
    }

    /// The stop a put-back made, which every reload after it reports. §FS-rhei-supervisor-rewrite.8
    fn put_back_report(&self) -> Option<Report> {
        self.put_back_stop.as_ref().map(|stop| miette!(help = PUT_BACK_STOP_HELP, "{stop}"))
    }

    /// What a reload of a stopped run reports: the put-back that stopped it,
    /// else the break, attributed. §FS-rhei-supervisor-rewrite.8 §FS-rhei-run.3.7.6
    fn stopped_report(&self, at: Option<PlanBreak>, err: Report) -> Report {
        match (self.put_back_report(), at) {
            (Some(stop), _) => stop,
            (None, Some(at)) => self.attributed_stop(&at, Some(&err)),
            (None, None) => err,
        }
    }
}
