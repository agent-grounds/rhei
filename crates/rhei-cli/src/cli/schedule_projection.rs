// The schedule projection's walk: the plan held in memory, moved forward one
// scheduling decision at a time under the fixed outcome policy, with every
// decision taken by the function `rhei run` takes it with.
//
// Its own part because the walk is what must stay a consumer of the pass
// decisions and never a copy of them; reading the plan in and printing the
// result are the command beside it.

// §FS-rhei-schedule.2 §FS-rhei-schedule.3 §AR-agent-orchestrator-workflow.3.3.3
// §AR-source-file-size.3

/// The scheduling decisions a projection stops after. §FS-rhei-schedule.4
const SCHEDULE_DECISION_LIMIT: usize = 10_000;

/// How a projected invocation was started.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectedKind {
    Agent,
    Program,
    /// Advanced through its transition callbacks alone.
    Callback,
}

impl ProjectedKind {
    fn label(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Program => "program",
            Self::Callback => "callback",
        }
    }
}

/// One projected invocation, as its step line prints it. §FS-rhei-schedule.1
struct ProjectedStep {
    kind: ProjectedKind,
    worker: String,
    task: String,
    state: String,
    visit: u64,
    /// The state the ticket's edge led to, or `release`; `None` while unsettled.
    outcome: Option<String>,
    notes: Vec<String>,
}

/// One line of the projection, in the order it happened.
enum ProjectedLine {
    Batch(String),
    Step(usize),
}

/// A ticket the projection has started and not yet settled: every arm of it.
struct ProjectedRun {
    task: String,
    state: String,
    kind: ProjectedKind,
    /// The step of each arm, in declared arm order.
    steps: Vec<usize>,
}

/// What one admission decision did.
enum Admitted {
    Moved,
    Nothing,
    /// A callback-only advance ended the projection.
    Ended(ScheduleEnd),
}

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

/// What a projection reads and never changes: the run's own inputs.
struct ScheduleScene<'a> {
    input: &'a Path,
    workspace_root: PathBuf,
    runtime_dir: PathBuf,
    machines: ExecutionMachines,
    settings: RheiSettings,
    opts: RunOptions,
    scope: RheiScope,
    task_limit: usize,
}

/// The projection's walk and everything it has projected so far.
#[derive(Default)]
struct Projection {
    lines: Vec<ProjectedLine>,
    steps: Vec<ProjectedStep>,
    /// Started and unsettled, in start order.
    running: Vec<ProjectedRun>,
    in_flight: NonConcurrentInFlight,
    batches: usize,
    supervisor_visits: usize,
    /// A gate held or reached: admission has stopped. §FS-rhei-schedule.2
    gate: Option<(String, String)>,
    /// What the settled steps left, read beside the disk. §FS-rhei-schedule.2
    artifacts: ProjectedArtifacts,
}

impl Projection {
    /// Walk `loaded` forward under the policy to its end. §FS-rhei-schedule.3
    fn walk(&mut self, scene: &ScheduleScene<'_>, loaded: &mut LoadedPlan) -> MietteResult<ScheduleEnd> {
        let mut seen: HashSet<String> = HashSet::new();
        self.gate = held_gate(loaded, scene);
        for _ in 0..SCHEDULE_DECISION_LIMIT {
            // §FS-rhei-schedule.4: a scheduling state seen before would repeat forever.
            if !seen.insert(self.decision_key(loaded)) {
                return Ok(ScheduleEnd::Repeated(self.open_tickets(loaded, scene)));
            }
            if self.running.is_empty() {
                if let Some((task, state)) = self.gate.clone() {
                    return Ok(ScheduleEnd::Gate { task, state });
                }
            }
            if self.gate.is_none() {
                match self.admit(scene, loaded)? {
                    Admitted::Moved => continue,
                    Admitted::Ended(end) => return Ok(end),
                    Admitted::Nothing => {}
                }
            }
            if self.running.is_empty() {
                return Ok(self.idle_end(scene, loaded));
            }
            // §FS-rhei-schedule.3: endings settle in start order, then arm order.
            let run = self.running.remove(0);
            if let Some(end) = self.settle(scene, loaded, run)? {
                return Ok(end);
            }
        }
        Ok(ScheduleEnd::Limit)
    }

    /// Start what the run's ready scan and admission would start now.
    /// §FS-rhei-schedule.3
    fn admit(&mut self, scene: &ScheduleScene<'_>, loaded: &mut LoadedPlan) -> MietteResult<Admitted> {
        let (callback, programs, agents, ready_ids) = {
            let observed = ArtifactObservation::projected(&self.artifacts);
            let spawns = SpawnSiteRoots::new(
                &scene.workspace_root,
                &scene.runtime_dir,
                loaded,
                &scene.machines,
                Some(&scene.settings),
                &scene.opts,
            )
            .observing(observed);
            let running: HashSet<String> = self.running.iter().map(|run| run.task.clone()).collect();
            // §AR-agent-orchestrator-workflow.3.3.3: the run's ready scan, held subtrees and drain included.
            let ready = narrow_to_rhei_scope(
                find_runnable_tasks_with_options(&loaded.rhei, &scene.machines.set, &spawns, &running),
                &scene.scope,
            );
            let mut callback = None;
            let (mut programs, mut agents, mut ready_ids) = (Vec::new(), Vec::new(), Vec::new());
            for task in ready.into_iter().filter(|task| !running.contains(&task.id.to_string())) {
                let id = task.id.to_string();
                let state = task_state_name(task, &scene.machines);
                let work = ready_ticket_work(
                    task,
                    loaded,
                    &scene.machines,
                    &scene.settings,
                    &scene.opts,
                    TicketWorkSites::new(&scene.workspace_root, &scene.runtime_dir, observed),
                    None,
                )?;
                match work {
                    ReadyTicketWork::Gate | ReadyTicketWork::Nothing => continue,
                    ReadyTicketWork::Callback { .. } => {
                        callback.get_or_insert((id.clone(), state));
                    }
                    ReadyTicketWork::Program(resolved) => {
                        programs.push((id.clone(), state, vec![program_worker(&resolved)]));
                    }
                    ReadyTicketWork::Agents(pending) => {
                        let workers = pending.iter().map(|arm| arm.agent.id().to_string()).collect();
                        agents.push((id.clone(), state, workers));
                    }
                }
                ready_ids.push(id);
            }
            (callback, programs, agents, ready_ids)
        };
        // Callback-only advances go first, as a pass takes them. §FS-rhei-run.3
        if let Some((task, state)) = callback {
            let step = self.start(scene, loaded, &task, &state, ProjectedKind::Callback, "callback".into());
            let run = ProjectedRun { task, state, kind: ProjectedKind::Callback, steps: vec![step] };
            self.lines.push(ProjectedLine::Step(step));
            return Ok(match self.settle(scene, loaded, run)? {
                Some(end) => Admitted::Ended(end),
                None => Admitted::Moved,
            });
        }
        // §AR-agent-orchestrator-workflow.3.3.3: the pool's admission — non-concurrent
        // claims behind the work in flight, then the ticket capacity, programs first.
        let mut admission =
            TaskAdmission::new(free_task_capacity(scene.task_limit, self.running.len()));
        let mut admitted = Vec::new();
        for (kind, entries) in [(ProjectedKind::Program, programs), (ProjectedKind::Agent, agents)] {
            let mut claims = NonConcurrentClaims::behind(&self.in_flight);
            let claimed: Vec<_> = entries
                .into_iter()
                .filter(|(id, state, _)| claims.admit(&scene.machines, id, state))
                .collect();
            for (id, state, workers) in claimed {
                if admission.admit(&id) {
                    admitted.push((kind, id, state, workers));
                }
            }
        }
        if admitted.is_empty() {
            return Ok(Admitted::Nothing);
        }
        self.batches += 1;
        let names: Vec<&str> = admitted.iter().map(|(_, id, _, _)| id.as_str()).collect();
        self.lines.push(ProjectedLine::Batch(format!(
            "batch {} (assumed): ready {}; admitted {}",
            self.batches,
            ready_ids.join(", "),
            names.join(", ")
        )));
        for (kind, task, state, workers) in admitted {
            let steps: Vec<usize> = workers
                .into_iter()
                .map(|worker| {
                    let step = self.start(scene, loaded, &task, &state, kind, worker);
                    self.in_flight.hold(&scene.machines, &task, &state);
                    self.lines.push(ProjectedLine::Step(step));
                    step
                })
                .collect();
            self.running.push(ProjectedRun { task, state, kind, steps });
        }
        Ok(Admitted::Moved)
    }

    /// Record one invocation starting, beside whatever still runs.
    fn start(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &LoadedPlan,
        task_id: &str,
        state: &str,
        kind: ProjectedKind,
        worker: String,
    ) -> usize {
        let machine = scene.machines.for_task_str(task_id);
        let visit = find_task_by_id_str(&loaded.rhei.tasks, task_id).map_or(1, |task| {
            render_visit_count(loaded.rhei.metadata.as_ref(), &task.id, state, &task.state, machine)
        });
        if execute_on_of(machine, state).is_some() {
            self.supervisor_visits += 1;
        }
        let mut alongside: Vec<&str> = self.running.iter().map(|run| run.task.as_str()).collect();
        alongside.retain(|id| *id != task_id);
        alongside.dedup();
        let notes =
            if alongside.is_empty() { Vec::new() } else { vec![format!("alongside {}", alongside.join(", "))] };
        self.steps.push(ProjectedStep {
            kind,
            worker,
            task: task_id.to_string(),
            state: state.to_string(),
            visit,
            outcome: None,
            notes,
        });
        self.steps.len() - 1
    }

    /// End one started ticket the way the policy says it ends, and apply the
    /// edge the engine selects for that ending. §FS-rhei-schedule.2
    fn settle(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &mut LoadedPlan,
        run: ProjectedRun,
    ) -> MietteResult<Option<ScheduleEnd>> {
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

    /// Nothing ready and nothing running: complete, or stalled. §FS-rhei-schedule.4.1
    fn idle_end(&self, scene: &ScheduleScene<'_>, loaded: &LoadedPlan) -> ScheduleEnd {
        if self.open_tickets(loaded, scene).is_empty() {
            return ScheduleEnd::Complete;
        }
        let spawns = SpawnSiteRoots::new(
            &scene.workspace_root,
            &scene.runtime_dir,
            loaded,
            &scene.machines,
            Some(&scene.settings),
            &scene.opts,
        );
        // §AR-agent-orchestrator-workflow.3.3.3: the dry run's and the report's classifier.
        let (lines, _) =
            halted_task_report(&loaded.rhei, &scene.machines.set, &scene.scope, scene.input, &spawns);
        ScheduleEnd::Stall(lines)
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

    /// What one scheduling decision is taken from: the states, the metadata,
    /// what runs and whether admission stopped.
    fn decision_key(&self, loaded: &LoadedPlan) -> String {
        let mut all = Vec::new();
        collect_plan_tasks(&loaded.rhei.tasks, &mut all);
        let states: Vec<(String, &str)> =
            all.iter().map(|task| (task.id.to_string(), task.state.as_str())).collect();
        let running: Vec<&str> = self.running.iter().map(|run| run.task.as_str()).collect();
        format!("{states:?}|{:?}|{running:?}|{:?}", loaded.rhei.metadata, self.gate)
    }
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
