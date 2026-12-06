// The record one applied transition leaves behind: the central
// `runtime/state-transitions.log` line every move appends, and the terminal
// result a `final: true` entry finalizes.
//
// Its own part because recording a move is what happens *after* the rewrite
// next door decided it, and every verb that moves a ticket goes through it.

// §AR-source-file-size.3 §FS-rhei-complete.3 §FS-rhei-viz.4

/// Keep absence available to callers without confusing decoding damage with I/O.
/// Retry, memory/reset and pruning share this classification. §FS-rhei-errors.6
#[derive(Debug)]
enum TransitionLedgerReadError {
    Io(std::io::Error),
    Utf8(std::string::FromUtf8Error),
}

impl std::fmt::Display for TransitionLedgerReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => std::fmt::Display::fmt(err, f),
            Self::Utf8(err) => std::fmt::Display::fmt(err, f),
        }
    }
}

impl TransitionLedgerReadError {
    fn is_not_found(&self) -> bool {
        matches!(self, Self::Io(err) if err.kind() == std::io::ErrorKind::NotFound)
    }

    /// Retain the caller's action and path; only real I/O gets filesystem help.
    /// Decoding damage requires preserved, trusted evidence. §FS-rhei-errors.1.2 §FS-rhei-errors.6
    fn into_report(self, path: &Path, action: &str) -> Report {
        match self {
            Self::Io(err) => file_io_report(path, action, err),
            Self::Utf8(err) => ledger_report(path, err)
                .wrap_err(format!("{action} '{}'", path.display())),
        }
    }
}

/// Read bytes before decoding so every caller can distinguish a missing file,
/// an OS failure, and damaged ledger content. Does not mutate or lock the file;
/// callers retain their access guards and sidecar holds. §FS-rhei-errors.6
fn read_transition_ledger(path: &Path) -> Result<String, TransitionLedgerReadError> {
    let bytes = fs::read(path).map_err(TransitionLedgerReadError::Io)?;
    String::from_utf8(bytes).map_err(TransitionLedgerReadError::Utf8)
}

/// Append a state-transition entry to the central transition ledger and, when a
/// completion message is present, to `runtime/results/<task-id>.md`.
///
/// State history is centralized in `runtime/state-transitions.log`. Result
/// files are task-specific completion artifacts, not the state-history source.
fn append_result_entry(
    workspace_root: &Path,
    task_id: &str,
    from: &str,
    to: &str,
    message: Option<&str>,
) -> MietteResult<()> {
    append_state_transition_log_entry(workspace_root, task_id, from, to)?;

    let Some(msg) = message else {
        return Ok(());
    };

    let results_dir = workspace_root.join("runtime").join("results");
    fs::create_dir_all(&results_dir)
        .map_err(|err| miette!(
            help = runtime_dir_help(),
            "failed to create runtime/results directory: {err}"
        ))?;
    let result_file = results_dir.join(format!("{}.md", task_id));

    use std::fs::OpenOptions;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&result_file)
        .map_err(|err| miette!(
            help = runtime_results_help(),
            "failed to open result file: {err}"
        ))?;

    writeln!(file, "## Result")
        .map_err(|err| miette!(
            help = runtime_results_help(),
            "failed to write result entry: {err}"
        ))?;
    writeln!(file).map_err(|err| miette!(
        help = runtime_results_help(),
        "failed to write result entry: {err}"
    ))?;
    writeln!(file, "{}", msg).map_err(|err| miette!(
        help = runtime_results_help(),
        "failed to write result entry: {err}"
    ))?;
    writeln!(file).map_err(|err| miette!(
        help = runtime_results_help(),
        "failed to write result entry: {err}"
    ))?;

    Ok(())
}

/// Append one timestamp-free `<task-id> <source>@<destination>` transition line.
/// §FS-rhei-viz.4 §FS-rhei-run.3
fn append_state_transition_log_entry(
    workspace_root: &Path,
    task_id: &str,
    from: &str,
    to: &str,
) -> MietteResult<()> {
    let mut ledger = LockedTransitionLedger::open(workspace_root)?;
    ledger.append(task_id, from, to)
}

/// One exclusive hold on the central ledger, as the shared runtime-journal
/// discipline holds any project-level append-only file
/// ([`LockedRuntimeJournal`]). A claim keeps the hold from preflight through
/// either commit or reversal, so truncating its own partial append cannot erase
/// a different writer's successful line. §AR-agent-orchestrator-workflow.3.3.1
/// §FS-rhei-next.3.1 §FS-rhei-viz.4
struct LockedTransitionLedger {
    journal: LockedRuntimeJournal,
}

/// Whether pruning `task_ids` keeps this ledger line. §FS-rhei-reset.2.1
fn ledger_line_is_kept(line: &str, task_ids: &BTreeSet<String>) -> bool {
    !task_ids.contains(line.split_whitespace().next().unwrap_or_default())
}

impl LockedTransitionLedger {
    /// Acquire the stable synchronization identity without creating or opening
    /// the replaceable runtime tree. Reset retains this form through cleanup;
    /// appenders open the current data pathname only after this succeeds.
    fn lock(workspace_root: &Path) -> MietteResult<Self> {
        Ok(Self { journal: LockedRuntimeJournal::lock(workspace_root, TRANSITION_LEDGER)? })
    }

    fn open(workspace_root: &Path) -> MietteResult<Self> {
        Ok(Self { journal: LockedRuntimeJournal::open(workspace_root, TRANSITION_LEDGER)? })
    }

    fn path(&self) -> &Path {
        self.journal.path()
    }

    fn append(&mut self, task_id: &str, from: &str, to: &str) -> MietteResult<()> {
        #[cfg(test)]
        if let Some(message) = take_claim_fault(ClaimFaultPoint::LedgerAppend) {
            // Model a write that reached the file only in part. The claim
            // reversal must truncate precisely this writer's bytes while its
            // exclusive ledger hold keeps every other writer outside.
            let path = self.journal.path().to_path_buf();
            let file = self.journal.handle();
            file.write_all(task_id.as_bytes()).map_err(|err| {
                file_io_report(&path, "failed to inject partial transition entry", err)
            })?;
            file.flush().map_err(|err| {
                file_io_report(&path, "failed to flush partial transition entry", err)
            })?;
            return Err(miette!(
                help = transition_log_help(),
                "ledger append injection after partial write: {message}"
            ));
        }
        self.journal.append_line(&format!("{} {}@{}", task_id, from, to))
    }

    /// Remove selected ticket lines while the stable sidecar excludes every
    /// appender. The current data pathname is read only after acquisition.
    fn prune(&mut self, task_ids: &BTreeSet<String>) -> MietteResult<bool> {
        // The sidecar remains the synchronization identity. Close an optional
        // append handle before replacing the data pathname: Windows will not
        // rename over a destination while this process still has it open.
        self.journal.release_handle()?;
        let path = self.journal.path().to_path_buf();
        if !path.is_file() {
            return Ok(false);
        }
        let raw = read_transition_ledger(&path).map_err(|err| {
            err.into_report(&path, "failed to read state transition log")
        })?;
        // §FS-rhei-reset.2.1: validate adjacency before pruning both task-keyed rows.

        // §FS-rhei-errors.6
        rhei_core::transition_history::parse(&raw).map_err(|err| ledger_report(&path, err))?;
        let kept = raw
            .lines()
            .filter(|line| ledger_line_is_kept(line, task_ids))
            .collect::<Vec<_>>();
        if kept.len() == raw.lines().count() {
            return Ok(false);
        }
        if kept.is_empty() {
            fs::remove_file(&path).map_err(|err| {
                file_io_report(&path, "failed to remove state transition log", err)
            })?;
            return Ok(true);
        }
        let mut content = kept.join("\n");
        content.push('\n');
        write_file_atomic(&path, &content)?;
        Ok(true)
    }

    fn restore(&mut self) -> MietteResult<()> {
        self.journal.restore()
    }
}

/// Record one applied transition: history for every move, plus the terminal
/// result finalization when the destination is `final: true`.
///
/// Finalization used to be `rhei complete`'s own epilogue. It is a property of
/// entering a terminal state, so it lives on the shared transition path and is
/// the only implementation: cancellation, failure, timeout, a callback
/// redirect, and a successful completion leave the same artifacts behind, and
/// no caller can apply a transition and skip them.
// §FS-rhei-complete.3: every terminal path writes the result artifacts.
#[allow(clippy::too_many_arguments)]
fn record_transition_result(
    artifact_root: &Path,
    task_file: &Path,
    role: rhei_core::header::DocumentRole,
    local_id: &str,
    machine: &rhei_validator::StateMachine,
    task_id: &str,
    from: &str,
    to: &str,
    message: Option<&str>,
) -> MietteResult<()> {
    append_result_entry(artifact_root, task_id, from, to, message)?;
    // Leaving a measuring state decides a declared metric's next iteration,
    // and every verb that moves a ticket already lands on this shared path.
    // Recording failures warn, never wedge a transition. §FS-rhei-metrics.2
    confirm_metric_iterations(artifact_root, machine, task_id, from);
    if is_terminal_state(to, machine) {
        // A message already created the file; a terminal move satisfied by an
        // existing result must not link a path that does not exist.
        ensure_result_file(artifact_root, task_id)?;
        let result_link = format!("runtime/results/{}.md", task_id);
        rewrite_task_completion(task_file, role, local_id, task_id, &result_link, true)?;
    }
    Ok(())
}

/// Create an empty `runtime/results/<task-id>.md` when the task has none yet.
fn ensure_result_file(workspace_root: &Path, task_id: &str) -> MietteResult<()> {
    let results_dir = workspace_root.join("runtime").join("results");
    fs::create_dir_all(&results_dir)
        .map_err(|err| {
            miette!(help = runtime_results_help(), "failed to create runtime/results directory: {err}")
        })?;
    let result_file = results_dir.join(format!("{}.md", task_id));
    if result_file.exists() {
        return Ok(());
    }
    fs::write(&result_file, "")
        .map_err(|err| file_io_report(&result_file, "failed to create result file", err))
}

/// Rewrite a task's markdown after completion: remove `**Assignee:**` and,
/// Drop blank lines from the end of `lines` so the caller controls the exact
/// separation it wants.
fn trim_trailing_blank_lines(lines: &mut Vec<String>) {
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
}

/// when `insert_link` is true, append a `> **Result:** [link_text](link_path)`
/// line to the task body.
///
/// Operates on raw text lines so the parser does not need to know about
/// assignee or result fields.
/// §FS-rhei-complete.4.2 §FS-rhei-complete.4.3: write only the real task's result and assignee.
/// §FS-rhei-plan-language.3.8: the next recognized node bounds the target's result insertion.
fn rewrite_task_completion(
    task_file: &Path,
    role: rhei_core::header::DocumentRole,
    task_id: &str,
    link_text: &str,
    link_path: &str,
    insert_link: bool,
) -> MietteResult<()> {
    let marked = fs::read_to_string(task_file)
        .map_err(|err| file_io_report(task_file, "failed to read plan file", err))?;
    // The task heading is found after the mark, which is written back. §REQ-cross-platform.9
    let raw = rhei_core::source::without_byte_order_mark(&marked);
    let mark = &marked[..marked.len() - raw.len()];

    let all_lines: Vec<&str> = raw.lines().collect();
    // §FS-rhei-complete.3.3: a fence the task's text ends inside is below the link, unread.
    let (lines, final_fence) =
        split_at_a_tasks_final_fence(&all_lines, role, task_id);
    let mut result_lines: Vec<String> = Vec::with_capacity(all_lines.len() + 2);

    let mut in_target_task = false;
    let mut target_found = false;
    let mut link_inserted = !insert_link; // skip insertion when not requested
    let result_line = format!("> **Result:** [{}]({})", link_text, link_path);
    let mut in_code_block = rhei_core::header::DocumentFence::of_role(role, raw);

    for line in lines {
        let heading = node_heading_outside_code(line, &mut in_code_block);
        if in_target_task && !link_inserted && heading.is_some() {
            // Exactly one blank line on each side: the task body already ends
            // with the blank that separates it from the next heading, so
            // pushing another produced a double blank above the result block
            // and left the following heading butted against it.
            trim_trailing_blank_lines(&mut result_lines);
            result_lines.push(String::new());
            result_lines.push(result_line.clone());
            result_lines.push(String::new());
            link_inserted = true;
        }

        if let Some((_, id)) = heading {
            in_target_task = id == task_id;
            target_found |= in_target_task;
        }

        // Strip the assignee line from the target task.
        if !in_code_block.is_open() && in_target_task && line.starts_with("**Assignee:**") {
            continue;
        }
        if !in_code_block.is_open() && in_target_task && line.starts_with("> **Result:**") {
            // §FS-rhei-panta.6.3: completion owns this ticket's result link.
            // An existing (possibly legacy rhei-local) link is refreshed to
            // the file this completion actually wrote.
            if !link_inserted {
                result_lines.push(result_line.clone());
                link_inserted = true;
                continue;
            }
            link_inserted = true;
        }

        result_lines.push(line.to_string());
    }

    // If the target task is the last element in the file, append here. No
    // trailing blank: the final newline is restored from the source below.
    if in_target_task && !link_inserted {
        append_result_link(&mut result_lines, result_line, !final_fence.is_empty());
    }
    result_lines.extend(final_fence.iter().map(ToString::to_string));
    if !target_found {
        return Err(miette!(
            help = task_id_help(),
            "task '{}' not found in {}", task_id, task_file.display()
        ));
    }

    let mut output = format!("{mark}{}", result_lines.join("\n"));
    if raw.ends_with('\n') {
        output.push('\n');
    }

    // Atomic write, made as step 13 makes its own: the transition still holds
    // the task's sidecar here. §FS-rhei-transition-cmd.3 §AR-agent-orchestrator-workflow.3.3.1.1
    let parent = task_file.parent().unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|err| miette!(
            help = temp_write_help(),
            "failed to create temp file: {err}"
        ))?;
    tmp.write_all(output.as_bytes()).map_err(|err| miette!(
        help = temp_write_help(),
        "failed to write temp file: {err}"
    ))?;
    persist_locked(tmp, task_file).map_err(|err| miette!(
        help = temp_write_help(),
        "failed to persist temp file: {err}"
    ))?;

    Ok(())
}

/// Get the effective instructions text for a state from reusable and inline prompts.
// §FS-rhei-states.4.4: Template prompt text is emitted before inline state text.
fn state_instructions(machine: &rhei_validator::StateMachine, state: &str) -> String {
    machine
        .states
        .get(state)
        .and_then(|def| machine.effective_instructions(def))
        .unwrap_or_default()
}

/// Get the effective personality text for a state.
fn state_personality(machine: &rhei_validator::StateMachine, state: &str) -> Option<String> {
    machine.effective_personality(machine.states.get(state)?)
}
