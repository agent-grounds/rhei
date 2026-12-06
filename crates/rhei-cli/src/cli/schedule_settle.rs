// How a projected step ends: the edge the engine selects for the ending the
// policy fixes, the move applied in memory through the run's own metadata
// update, and what the step leaves for the readings after it. Also how the
// projection ends, and a stall's explanation in the run report's words.
//
// Its own part because the walk beside it decides what starts, through the
// run's pass plan; this part only decides how what started comes out.

// §FS-rhei-schedule.2 §FS-rhei-schedule.4 §AR-agent-orchestrator-workflow.3.3.3
// §AR-source-file-size.3

/// How a projection ended. §FS-rhei-schedule.4
enum ScheduleEnd {
    Complete,
    Gate { task: String, state: String },
    /// Nothing is ready and something is open, with the halt report's lines.
    Stall(Vec<String>),
    Unsupported { task: String, state: String, why: String },
    Repeated(Vec<String>),
    Limit,
}

impl ScheduleEnd {
    /// Whether the projection could be made: complete, or ended at a gate.
    fn succeeded(&self) -> bool {
        matches!(self, Self::Complete | Self::Gate { .. })
    }

    fn describe(&self) -> String {
        match self {
            Self::Complete => "complete; no gate reached".to_string(),
            Self::Gate { task, state } => format!("stopped at gate: {task} [{state}]"),
            Self::Stall(_) => "stalled: nothing is ready and tickets are still open".to_string(),
            Self::Unsupported { task, state, why } => format!("unsupported: {task} [{state}]: {why}"),
            Self::Repeated(open) => format!("repeated decision state: {}", open.join(", ")),
            Self::Limit => format!("stopped after the {SCHEDULE_DECISION_LIMIT}-decision limit"),
        }
    }
}

impl Projection {
    /// End one started ticket the way the policy says it ends, and apply the
    /// edge the engine selects for that ending. §FS-rhei-schedule.2
    fn settle(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &mut LoadedPlan,
        run: ProjectedRun,
    ) -> MietteResult<Option<ScheduleEnd>> {
        if let Some(end) = self.decide() {
            return Ok(Some(end));
        }
        for _ in &run.steps {
            self.in_flight.release(&run.task, &run.state);
        }
        let machine = scene.machines.for_task_str(&run.task);
        let unsupported = |why: &str| {
            Some(ScheduleEnd::Unsupported {
                task: run.task.clone(),
                state: run.state.clone(),
                why: why.to_string(),
            })
        };
        let Some(task) = find_task_by_id_str(&loaded.rhei.tasks, &run.task) else {
            return Ok(unsupported("the ticket left the plan"));
        };
        let metadata = loaded.rhei.metadata.as_ref();
        // §AR-agent-orchestrator-workflow.3.3.3: the engine's own edge selection.
        let to = match run.kind {
            // §FS-rhei-schedule.2: a program exits 0.
            ProjectedKind::Program => {
                find_program_exit_transition(machine, metadata, task, &run.state, 0)?
                    .map(|route| route.to)
            }
            // §FS-rhei-schedule.2: the edge the engine selects on a clean exit.
            ProjectedKind::Agent | ProjectedKind::Callback => {
                find_next_transition_from(task, &loaded.rhei, machine, &run.state)?
            }
        };
        let Some(to) = to else {
            return Ok(unsupported("the engine selects no edge for this ending, and the projection picks none"));
        };
        // §FS-rhei-schedule.2: a poll whose selected edge is a retry is not guessed past.
        let polls = machine.states.get(&run.state).is_some_and(|def| def.poll.is_some());
        if polls && to == run.state {
            return Ok(unsupported("the poll's selected edge is a retry"));
        }
        if run.kind != ProjectedKind::Callback {
            self.leave_artifacts(scene, loaded, &run, &to)?;
        }
        // §FS-rhei-schedule.2: the move counts toward the next visit, as its ledger line would.
        self.artifacts.record_move(&run.task, &run.state, &to);
        let checkpoint = apply_projected_transition(scene, loaded, &run.task, &run.state, &to);
        let releases = to == run.state && execute_on_of(machine, &run.state).is_some();
        for step in &run.steps {
            let step = &mut self.steps[*step];
            step.outcome = Some(if releases { "release".to_string() } else { to.clone() });
            if checkpoint {
                step.notes.insert(0, "checkpoint holds subtree".to_string());
            }
        }
        // §FS-rhei-schedule.2: a gate reached stops admission; admitted work drains.
        if self.gate.is_none() && machine.states.get(&to).is_some_and(|def| def.gating) {
            self.gate = Some((run.task.clone(), to));
        }
        Ok(None)
    }

    /// What an agent or program step is assumed to leave: every arm's declared
    /// outputs at its visit, the ticket's exports, and on a final edge its
    /// result, at the paths the run's checks read them. §FS-rhei-schedule.2
    fn leave_artifacts(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &LoadedPlan,
        run: &ProjectedRun,
        to: &str,
    ) -> MietteResult<()> {
        let machine = scene.machines.for_task_str(&run.task);
        let (Some(task), Some(state_def)) =
            (find_task_by_id_str(&loaded.rhei.tasks, &run.task), machine.states.get(&run.state))
        else {
            return Ok(());
        };
        let root = loaded.task_root(&run.task, &scene.workspace_root);
        let visit = run.steps.first().map_or(1, |step| self.steps[*step].visit);
        let finishes = is_terminal_state(to, machine);
        let invocations = match run.kind {
            ProjectedKind::Agent => {
                resolve_agent_invocations_for_task(machine, &run.state, &scene.settings, &scene.opts, Some(task))?
            }
            ProjectedKind::Program | ProjectedKind::Callback => Vec::new(),
        };
        for (target, model, provider, model_name, agent, mode) in transition_contexts_for_state(state_def, &invocations) {
            for artifact in &state_def.outputs {
                let (_, path) = resolve_artifact_path(
                    &root, artifact, &run.task, &run.state, Some(visit), target, model, provider, model_name, agent,
                    mode,
                );
                self.artifacts.leave(&path);
            }
            if finishes {
                let identity = fanout_result_identity(Some(state_def), target, model);
                let invocation = ResultInvocation { state: &run.state, visit_count: visit, identity: identity.as_deref() };
                self.artifacts.leave(&invocation_result_file_path(&root, &run.task, invocation));
            }
        }
        if finishes {
            self.artifacts.leave(&result_file_path(&root, &run.task));
        }
        for name in &task.provides {
            let (_, path) = resolve_task_export_path(&root, &run.task, name)?;
            self.artifacts.leave(&path);
        }
        Ok(())
    }

    /// Nothing ready and nothing running: complete, or stalled. §FS-rhei-schedule.4.1
    fn idle_end(&self, scene: &ScheduleScene<'_>, loaded: &LoadedPlan) -> ScheduleEnd {
        if self.open_tickets(loaded, scene).is_empty() {
            return ScheduleEnd::Complete;
        }
        let spawns = scene.spawns(loaded, &self.artifacts);
        // §AR-agent-orchestrator-workflow.3.3.3: the dry run's and the report's classifier.
        let (lines, _) =
            halted_task_report(&loaded.rhei, &scene.machines.set, &scene.scope, scene.input, &spawns);
        ScheduleEnd::Stall(with_unmodelled_briefs(lines, loaded, scene))
    }

    /// Every in-scope ticket not yet terminal.
    fn open_tickets(&self, loaded: &LoadedPlan, scene: &ScheduleScene<'_>) -> Vec<String> {
        let mut all = Vec::new();
        collect_plan_tasks(&loaded.rhei.tasks, &mut all);
        all.into_iter()
            .filter(|task| task_in_rhei_scope(&scene.scope, &task.id.to_string()))
            .filter(|task| !is_terminal_state(&task.state, scene.machines.for_task(&task.id)))
            .map(|task| task.id.to_string())
            .collect()
    }
}

/// The stall's lines, each one that stopped at a supervisor's brief followed
/// by why: the projection writes no brief. §FS-rhei-schedule.2
fn with_unmodelled_briefs(lines: Vec<String>, loaded: &LoadedPlan, scene: &ScheduleScene<'_>) -> Vec<String> {
    let mut all = Vec::new();
    collect_plan_tasks(&loaded.rhei.tasks, &mut all);
    let mut explained = Vec::new();
    for line in lines {
        let brief = all.iter().find_map(|task| {
            let state = normalized_state_name(task.state.as_str(), scene.machines.for_task(&task.id));
            let about = line.starts_with(&format!("Task {} ({state}): ", task.id));
            let briefs = supervisor_brief_paths(Path::new(""), &task.id, &state);
            (about && briefs.iter().any(|path| line.contains(&path.display().to_string()))).then(|| {
                format!(
                    "Task {} ({state}): the supervisor's brief is not modelled by the projection, \
                     so the brief this state requires stays missing",
                    task.id
                )
            })
        });
        explained.push(line);
        explained.extend(brief);
    }
    explained
}

/// The first in-scope ticket already at a gate, which ends the projection
/// before anything starts. §FS-rhei-schedule.2
fn held_gate(loaded: &LoadedPlan, scene: &ScheduleScene<'_>) -> Option<(String, String)> {
    let mut all = Vec::new();
    collect_plan_tasks(&loaded.rhei.tasks, &mut all);
    all.into_iter().filter(|task| task_in_rhei_scope(&scene.scope, &task.id.to_string())).find_map(
        |task| {
            let state = task_state_name(task, &scene.machines);
            let machine = scene.machines.for_task(&task.id);
            machine
                .states
                .get(&state)
                .is_some_and(|def| def.gating)
                .then(|| (task.id.to_string(), state))
        },
    )
}

/// Move one ticket in memory as the engine's transition path would record the
/// move, through the same metadata update; nothing is written. Returns whether
/// the move delivered a supervisor a checkpoint. §FS-rhei-schedule.5
fn apply_projected_transition(
    scene: &ScheduleScene<'_>,
    loaded: &mut LoadedPlan,
    task_id: &str,
    from: &str,
    to: &str,
) -> bool {
    let machine = scene.machines.for_task_str(task_id);
    let Some(task) = find_task_by_id_str(&loaded.rhei.tasks, task_id).cloned() else {
        return false;
    };
    let ancestors: Vec<rhei_core::ast::Task> =
        ancestor_chain(&loaded.rhei.tasks, &task.id).into_iter().cloned().collect();
    let owner = nearest_in_scope_supervising_owner(machine, &ancestors);
    let metadata = loaded.rhei.metadata.as_ref();
    let normalized = ensure_current_state_visit_count(metadata, &task.id, from, &task.state, machine);
    // §AR-agent-orchestrator-workflow.3.3.3: one metadata update for a projected and a real move.
    let moved = metadata_after_transition(
        normalized.as_ref().or(metadata),
        normalized.as_ref(),
        machine,
        &task,
        AppliedTransition { metadata_key: &task.id, metadata_prefix: "", local_id: task_id, from, to },
        owner,
        None,
    );
    let checkpoint = moved.checkpoint_for.is_some();
    if let Some(next) = moved.metadata {
        loaded.rhei.metadata = Some(next);
    }
    if let Some(task) = find_task_by_id_mut(&mut loaded.rhei.tasks, &task.id) {
        task.state = to.to_string();
    }
    checkpoint
}

/// The task with `id`, to move it in memory.
fn find_task_by_id_mut<'a>(
    tasks: &'a mut [rhei_core::ast::Task],
    id: &TaskId,
) -> Option<&'a mut rhei_core::ast::Task> {
    for task in tasks {
        if &task.id == id {
            return Some(task);
        }
        if let Some(found) = find_task_by_id_mut(&mut task.children, id) {
            return Some(found);
        }
    }
    None
}

/// The name a program step prints: its command's executable, without its path.
fn program_worker(resolved: &ResolvedProgram) -> String {
    let command = match &resolved.program.command {
        ProgramCommand::Shell(line) => line.split_whitespace().next().unwrap_or("").to_string(),
        ProgramCommand::Exec(argv) => argv.first().cloned().unwrap_or_default(),
    };
    let name = Path::new(&command).file_name().map(|name| name.to_string_lossy().into_owned());
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| "program".to_string())
}
