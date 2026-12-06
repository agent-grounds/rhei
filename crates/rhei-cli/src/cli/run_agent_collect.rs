// Pass selection for agent mode: which of a pass's ready tickets are agent
// work, program work, or callback-only advances, before anything is claimed.
//
// Its own part because it answers a question the pass driver and the schedule
// projection only consume — what each ready ticket's state resolves to under
// the run's settings — and it is where an unresolved agent slot is explained.

// §AR-source-file-size.3 §FS-rhei-run.3 §FS-rhei-agents.1.4

/// Sort a pass's ready tickets into the work it dispatches, skipping any that
/// already stepped out of the running this pass. One function for `rhei run`'s
/// pass and `rhei schedule`'s walk; `sink` is where a run says what it found.
/// §FS-rhei-run.3 §AR-agent-orchestrator-workflow.3.3.3
#[allow(clippy::too_many_arguments)]
fn collect_ready_pass_work(
    ready: &[&rhei_core::ast::Task],
    loaded: &LoadedPlan,
    machines: &ExecutionMachines,
    settings: &RheiSettings,
    opts: &RunOptions,
    sites: TicketWorkSites<'_>,
    stalled: &HashSet<String>,
    sink: Option<&Arc<dyn rhei_tui::EventSink>>,
) -> MietteResult<AgentPassWork> {
    let mut work = AgentPassWork::default();
    for task in ready {
        let task_id_str = task.id.to_string();
        // A ticket that already stalled in this pass is out of the running
        // until the next one, whichever scheduler is driving. §FS-rhei-run.3
        if stalled.contains(&task_id_str) {
            continue;
        }
        let (current_state_raw, current_state) = (task.state.clone(), task_state_name(task, machines));
        let notes = sink.map(|sink| (sink, &machines.reset));
        match ready_ticket_work(task, loaded, machines, settings, opts, sites, notes)? {
            ReadyTicketWork::Gate => {
                if let Some(sink) = sink {
                    let text = format!(
                        "Task {} is in gating state '{}'. Waiting for human action.",
                        task_id_str, current_state
                    );
                    emit_run_message(sink, rhei_tui::MessageLevel::Info, text);
                }
            }
            ReadyTicketWork::Nothing => {}
            ReadyTicketWork::Callback { judge_release } => {
                work.callback_tasks.push(CallbackCandidate::new(task, machines, judge_release));
            }
            ReadyTicketWork::Program(resolved) => {
                work.program_tasks.push((task_id_str, current_state_raw, current_state, resolved));
            }
            ReadyTicketWork::Agents(pending) => {
                // Orchestrator Completion Authority: every invocation that `rhei
                // run` will actually spawn must resolve to a finite timeout so that
                // a non-returning agent cannot block forever. Admission already
                // refused the plan that offends, per state rather than per pass, so
                // this is the boundary's own guard.

                // §FS-rhei-agents.3.1 §FS-rhei-agents.3.2.2: Require timeout.
                for resolved in &pending {
                    ensure_orchestrator_timeout(resolved, &current_state)?;
                }

                for resolved in pending {
                    // A projection never consults a provider's availability. §FS-rhei-schedule.2
                    if !sites.observed.is_projection()
                        && resolved_provider_deadline(&loaded.rhei, &machines.set, &resolved, current_unix_secs())
                            .is_some()
                    {
                        continue;
                    }
                    work.agent_tasks.push((
                        task_id_str.clone(),
                        current_state_raw.clone(),
                        current_state.clone(),
                        resolved,
                    ));
                }
            }
        }
    }
    Ok(work)
}

/// What a ready ticket's state asks a pass to do with it, under the run's
/// settings and options, before anything is claimed or spawned.
// §FS-rhei-run.3 §AR-agent-orchestrator-workflow.3.3.3
enum ReadyTicketWork {
    /// A `gating: true` state: it waits for a person.
    Gate,
    /// A program state `rhei run` resolves no program for: nothing this pass.
    Nothing,
    /// Advanced through its transition callbacks alone; `judge_release` when
    /// every invocation of the visit already finished. §FS-rhei-supervision.3.6
    Callback { judge_release: bool },
    /// The program the state runs.
    Program(ResolvedProgram),
    /// The agent invocations still to spawn in this visit, never empty.
    Agents(Vec<ResolvedAgent>),
}

/// Where a ticket's work is read from when it is sorted: the plan's roots, and
/// what a reading of them finds. §FS-rhei-schedule.2
#[derive(Clone, Copy)]
struct TicketWorkSites<'a> {
    workspace_root: &'a Path,
    runtime_dir: &'a Path,
    observed: ArtifactObservation<'a>,
}

impl<'a> TicketWorkSites<'a> {
    fn new(workspace_root: &'a Path, runtime_dir: &'a Path, observed: ArtifactObservation<'a>) -> Self {
        Self { workspace_root, runtime_dir, observed }
    }
}

/// Sort one ready ticket into the work a pass dispatches. One function for
/// `rhei run`'s pass and `rhei schedule`'s projection, so the two cannot
/// classify a ticket differently. `notes` is where reused work is said.
/// §FS-rhei-run.3 §AR-agent-orchestrator-workflow.3.3.3
fn ready_ticket_work(
    task: &rhei_core::ast::Task,
    loaded: &LoadedPlan,
    machines: &ExecutionMachines,
    settings: &RheiSettings,
    opts: &RunOptions,
    sites: TicketWorkSites<'_>,
    notes: Option<(&Arc<dyn rhei_tui::EventSink>, &ResetOffer)>,
) -> MietteResult<ReadyTicketWork> {
    let TicketWorkSites { workspace_root, runtime_dir, observed } = sites;
    let task_id_str = task.id.to_string();
    // The ticket's own machine governs its advance. §DA-per-rhei-state-machines
    let machine = machines.for_task(&task.id);
    let current_state = task_state_name(task, machines);

    if machine.states.get(&current_state).map(|d| d.gating).unwrap_or(false) {
        return Ok(ReadyTicketWork::Gate);
    }

    let state_def = machine.states.get(&current_state).ok_or_else(|| {
        miette!(
            help = internal_error_help(),
            "state '{}' missing from loaded machine",
            current_state
        )
    })?;

    if state_def.program.is_some() {
        if opts.no_program() {
            return Ok(ReadyTicketWork::Callback { judge_release: false });
        }
        return Ok(match resolve_program(machine, &current_state, settings, opts)? {
            Some(resolved) => ReadyTicketWork::Program(resolved),
            None => ReadyTicketWork::Nothing,
        });
    }

    let invocations =
        resolve_agent_invocations_for_task(machine, &current_state, settings, opts, Some(task))?;
    if invocations.is_empty() {
        // Unrestricted project runs use this scheduler so a member
        // admitted later can introduce agent work. Keep the existing
        // callback-only behavior for a project whose current task has
        // no agent configured.
        let project_callback_fallback = loaded.is_panta_project() && opts.rhei_scope().is_empty();
        if opts.no_agent() || project_callback_fallback {
            return Ok(ReadyTicketWork::Callback { judge_release: false });
        }
        return Err(no_agent_configured_error(state_def, settings, workspace_root));
    }

    // The whole completion condition decides this, not the declared
    // outputs alone: an invocation that wrote its outputs but not the
    // result has not finished. §FS-rhei-agents.3.2
    let task_root = loaded.task_root(&task_id_str, workspace_root);
    let agent_runtime_dir = if machines.uses_member_local_runtime(&task_id_str) {
        task_root.join("runtime")
    } else {
        runtime_dir.to_path_buf()
    };
    let pending = agent_invocations_to_spawn(
        &loaded.rhei,
        &task_root,
        &agent_runtime_dir,
        task,
        machine,
        &current_state,
        state_def,
        invocations,
        notes,
        observed,
    );
    Ok(if pending.is_empty() {
        ReadyTicketWork::Callback { judge_release: true }
    } else {
        ReadyTicketWork::Agents(pending)
    })
}

/// A ticket's state as its own machine names it.
fn task_state_name(task: &rhei_core::ast::Task, machines: &ExecutionMachines) -> String {
    normalized_state_name(task.state.as_str(), machines.for_task(&task.id))
}

/// The error a ticket whose state resolves no agent ends the run with,
/// surfacing every remediation slot from the resolution order:
/// `defaults.agent`, the state's `agent`, `models.<id>.default_agent`, and
/// `--agent`. The resolved model id is named when one is set, so an operator
/// can locate `models.<id>.default_agent`. §FS-rhei-agents.1.4
fn no_agent_configured_error(
    state_def: &rhei_validator::StateDef,
    settings: &RheiSettings,
    workspace_root: &Path,
) -> miette::Report {
    let resolved_model = state_def
        .model
        .clone()
        .or_else(|| settings.defaults.model.clone())
        .or_else(|| settings.model.clone());
    // The settings file the project resolves, so an operator on the deprecated
    // home is not sent to a path that would shadow it. §FS-rhei-agents.1.1
    let settings_file =
        format!("{}/{}", workspace_root.display(), settings.project_settings_file.relative_path());
    let model_remediation = match &resolved_model {
        Some(id) => format!("models.{id}.default_agent in {settings_file}"),
        None => "models.<id>.default_agent (in settings.json)".to_string(),
    };
    let header = match &resolved_model {
        Some(id) => format!("no agent configured for model '{id}'."),
        None => "no agent configured.".to_string(),
    };
    // Rendered now, while the command's typed target is known. §FS-rhei-errors.1.2.1
    let run_example = help_command_with("run", "--agent claude-code");
    let run_help = run_report_help();
    miette::Report::new(NoAgentConfigured {
        header,
        settings_file,
        model_remediation,
        run_example,
        run_help,
    })
}

/// A ticket's state resolves no agent, with the remediations that would set
/// one. Typed so `rhei schedule` can say it in its own words. §FS-rhei-agents.1.4
#[derive(Debug)]
struct NoAgentConfigured {
    header: String,
    settings_file: String,
    model_remediation: String,
    run_example: String,
    run_help: String,
}

impl NoAgentConfigured {
    /// The remediations every command shares, before a command's own.
    fn settings_remediations(&self) -> String {
        format!(
            "{}\n\nSet one of:\n  \u{2022} defaults.agent in {} or ~/.config/rhei/settings.json\n  \u{2022} the state's `agent:` in states.yaml\n  \u{2022} {}",
            self.header, self.settings_file, self.model_remediation
        )
    }

    /// The refusal as `rhei schedule` gives it: it takes no `--agent` and
    /// prints no run report, so it names only the settings and the state.
    /// §FS-rhei-schedule.1
    fn for_schedule(&self) -> miette::Report {
        miette!(
            help = format!("set an agent, then project the plan again: {}", help_command("schedule")),
            "{}\n\nBuilt-in agents: {BUILT_IN_AGENT_NAMES}",
            self.settings_remediations()
        )
    }
}

/// The agents a refusal lists as built in.
const BUILT_IN_AGENT_NAMES: &str = "claude-code, codex, gemini, cursor, kilocode, pi";

impl std::fmt::Display for NoAgentConfigured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}\n  \u{2022} --agent <AGENT> on the rhei run command line (e.g. {})\n\nBuilt-in agents: {BUILT_IN_AGENT_NAMES}",
            self.settings_remediations(),
            self.run_example
        )
    }
}

impl std::error::Error for NoAgentConfigured {}

impl miette::Diagnostic for NoAgentConfigured {
    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        Some(Box::new(&self.run_help))
    }
}
