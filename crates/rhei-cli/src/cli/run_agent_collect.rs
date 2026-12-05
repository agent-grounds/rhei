// Pass selection for agent mode: which of a pass's ready tickets are agent
// work, program work, or callback-only advances, before anything is claimed.
//
// Its own part because it answers a question the pass driver only consumes —
// what each ready ticket's state resolves to under the run's settings — and
// it is where an unresolved agent slot is explained.

// §AR-source-file-size.3 §FS-rhei-run.3 §FS-rhei-agents.1.4

impl AgentMode {
    /// Sort the pass's ready tickets into the work the pass dispatches.
    /// §FS-rhei-run.3
    fn collect_pass_work(
        &self,
        scene: &RunScene<'_>,
        live: &LiveRunContext,
        loaded: &LoadedPlan,
        ready: &[&rhei_core::ast::Task],
    ) -> MietteResult<AgentPassWork> {
        let (opts, workspace_root) = (scene.opts, &scene.workspace_root);
        let (machines, settings) = (&live.machines, &live.settings);
        let mut work = AgentPassWork::default();
        for task in ready {
            let task_id_str = task.id.to_string();
            // A ticket that already stalled in this pass is out of the running
            // until the next one, whichever scheduler is driving. §FS-rhei-run.3
            if self.stalled_tasks.contains(&task_id_str) {
                continue;
            }
            // The ticket's own machine governs its advance. §DA-per-rhei-state-machines
            let machine = machines.for_task(&task.id);
            let current_state_raw = task.state.as_str().to_string();
            let current_state = normalized_state_name(&current_state_raw, machine);

            if machine.states.get(&current_state).map(|d| d.gating).unwrap_or(false) {
                scene.info(format!(
                    "Task {} is in gating state '{}'. Waiting for human action.",
                    task_id_str, current_state
                ));
                continue;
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
                    work.callback_tasks.push(CallbackCandidate::new(task, machines, false));
                    continue;
                }
                if let Some(resolved) = resolve_program(machine, &current_state, settings, opts)? {
                    work.program_tasks.push((task_id_str, current_state_raw, current_state, resolved));
                }
                continue;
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
                    work.callback_tasks.push(CallbackCandidate::new(task, machines, false));
                    continue;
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
                scene.runtime_dir.clone()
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
                Some((&scene.sink, &machines.reset)),
            );

            if pending.is_empty() {
                work.callback_tasks.push(CallbackCandidate::new(task, machines, true));
                continue;
            }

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
                if resolved_provider_deadline(&loaded.rhei, &machines.set, &resolved, current_unix_secs())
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
        Ok(work)
    }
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
    let project_settings = settings.project_settings_file.relative_path();
    let model_remediation = match &resolved_model {
        Some(id) => format!(
            "models.{id}.default_agent in {}/{}",
            workspace_root.display(),
            project_settings
        ),
        None => "models.<id>.default_agent (in settings.json)".to_string(),
    };
    let header = match &resolved_model {
        Some(id) => format!("no agent configured for model '{id}'."),
        None => "no agent configured.".to_string(),
    };
    miette!(
        help = run_report_help(),
        "{header}\n\nSet one of:\n  \u{2022} defaults.agent in {}/{} or ~/.config/rhei/settings.json\n  \u{2022} the state's `agent:` in states.yaml\n  \u{2022} {model_remediation}\n  \u{2022} --agent <AGENT> on the rhei run command line (e.g. {})\n\nBuilt-in agents: claude-code, codex, gemini, cursor, kilocode, pi",
        workspace_root.display(),
        project_settings,
        help_command_with("run", "--agent claude-code") // §FS-rhei-errors.1.2.1
    )
}
