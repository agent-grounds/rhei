// What a finished parallel agent's failed exit means for its ticket: a timeout
// or a non-zero code fires the edge the failure selection chose, or the ticket
// stalls where it is.
//
// Its own part because a failed exit is decided from the failure selection
// alone, after every branch of the exit next door that reads a success is
// passed, and it never reads the completion condition.

// §AR-source-file-size.3 §FS-rhei-run.3 §FS-rhei-agents.7.3

/// The failed exit, as the exit next door read it.
struct ParallelAgentFailure<'a> {
    task_id_str: &'a str,
    state_name: &'a str,
    timed_out: bool,
    timeout_secs: Option<u64>,
    code: i32,
    /// The target a timeout computed or the failure selection chose.
    to_state: Option<&'a str>,
    /// The failure selection itself, where one ran; a timeout selects nothing.
    /// §FS-rhei-transitions.4.4
    exit_route: Option<&'a ProgramExitRoute>,
    spawn_record: &'a Path,
    /// The last error text the agent's stream carried. §FS-rhei-run.3.9
    error_text: Option<&'a str>,
}

fn route_parallel_agent_failure(
    failure: ParallelAgentFailure<'_>,
    input: &Path,
    machines: &ExecutionMachines,
    opts: &RunOptions,
    sink: &Arc<dyn rhei_tui::EventSink>,
    release: &mut PendingSlotRelease,
    progress: &mut AgentPassProgress<'_>,
) -> MietteResult<()> {
    use rhei_tui::MessageLevel;
    let ParallelAgentFailure { task_id_str, state_name, code, .. } = failure;
    let fired = if failure.timed_out {
        emit_run_message(
            sink,
            MessageLevel::Warn,
            format!("  agent timed out for task {task_id_str} in '{state_name}'"),
        );
        failure.to_state.map(|to_state| {
            fire_selected_timeout_transition(
                input,
                machines,
                task_id_str,
                state_name,
                to_state,
                failure.timeout_secs,
                opts,
            )
        })
    } else {
        emit_run_message(
            sink,
            MessageLevel::Error,
            // Quote the stream's own error text, if any. §FS-rhei-run.3.9
            format!(
                "  error: agent exited with code {code} for task {task_id_str}{}",
                stream_error_suffix(failure.error_text)
            ),
        );
        failure.exit_route.map(|exit_route| {
            fire_agent_exit_transition(
                input,
                machines,
                task_id_str,
                state_name,
                exit_route,
                code,
                opts.no_callbacks(),
            )
        })
    };
    match fired {
        Some(fired) => {
            leave_refused_exit_unrouted(&fired, release, failure.spawn_record);
            match fired {
                TimeoutTransitionOutcome::Fired => *progress.advanced_any = true,
                // §FS-rhei-run.3: the exit routed nowhere, so the ticket is
                // still ready and would be re-spawned into every slot that
                // frees up this pass.
                TimeoutTransitionOutcome::NoRule
                | TimeoutTransitionOutcome::Failed
                | TimeoutTransitionOutcome::Refused => {
                    progress.stalled_tasks.insert(task_id_str.to_string());
                }
            }
        }
        None if failure.timed_out => {
            emit_run_message(
                sink,
                MessageLevel::Warn,
                format!(
                    "  warning: agent for task {task_id_str} timed out from '{state_name}' but no \
                     timeout transition is declared; task remains in state"
                ),
            );
            // §FS-rhei-run.3: a ticket that timed out with nowhere to go would
            // time out again, once per free slot, for the whole pass.
            progress.stalled_tasks.insert(task_id_str.to_string());
        }
        // The abort says why where the stream did. §FS-rhei-run.3.9
        None if !opts.continue_on_error() => {
            return Err(miette!(
                help = run_report_help(),
                "agent exited with code {code} for Task {task_id_str}{}{}\
                 Use --continue-on-error to skip failures.",
                stream_error_suffix(failure.error_text),
                stream_error_advice_separator(failure.error_text)
            ));
        }
        // `--continue-on-error` skips the failure; it must not turn it into an
        // unbounded respawn loop within the pass. §FS-rhei-run.3
        None => {
            progress.stalled_tasks.insert(task_id_str.to_string());
        }
    }
    Ok(())
}
