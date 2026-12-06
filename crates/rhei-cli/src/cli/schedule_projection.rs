// The schedule projection's walk: the plan held in memory, moved forward pass
// by pass under the fixed outcome policy. Each pass is the run's own
// `PassPlan`, carried out by settling every step the way the policy says it
// ends rather than spawning it, and the worker pool is refilled through the
// run's own collectors.
//
// Its own part because the walk is what must stay a consumer of the pass
// decisions and never a copy of them; how a step ends is the part beside it,
// and reading the plan in and printing the result are the command.

// §FS-rhei-schedule.2 §FS-rhei-schedule.3 §AR-agent-orchestrator-workflow.3.3.3
// §AR-source-file-size.3

/// The scheduling decisions a projection stops after: each start and each
/// ending is one. §FS-rhei-schedule.1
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

/// One admission: the tickets ready together and the ones it started.
/// §FS-rhei-schedule.1
struct ProjectedBatch {
    number: usize,
    ready: Vec<String>,
    admitted: Vec<String>,
}

/// One line of the projection, in the order it happened.
enum ProjectedLine {
    Batch(ProjectedBatch),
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

/// What one projected pass came to.
enum PassFlow {
    /// Something started and settled; the next pass reads the plan again.
    Moved,
    /// Nothing could start.
    Idle,
    Ended(ScheduleEnd),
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
    /// `--parallel`, after the run's fallback for a plan in one file.
    max_parallel: usize,
}

impl ScheduleScene<'_> {
    /// Where a ticket's work is read from: the plan's roots, and the disk plus
    /// what the projection's settled steps left. §FS-rhei-schedule.2
    fn sites<'s>(&'s self, artifacts: &'s ProjectedArtifacts) -> TicketWorkSites<'s> {
        let observed = ArtifactObservation::projected(artifacts);
        TicketWorkSites::new(&self.workspace_root, &self.runtime_dir, observed)
    }

    /// The run's spawn-site reading of `loaded`, through the same observation.
    fn spawns<'s>(&'s self, loaded: &'s LoadedPlan, artifacts: &'s ProjectedArtifacts) -> SpawnSiteRoots<'s> {
        let (machines, settings, opts) = (&self.machines, Some(&self.settings), &self.opts);
        SpawnSiteRoots::new(&self.workspace_root, &self.runtime_dir, loaded, machines, settings, opts)
            .observing(ArtifactObservation::projected(artifacts))
    }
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
    /// Starts and endings so far. §FS-rhei-schedule.1
    decisions: usize,
}

impl Projection {
    /// Walk `loaded` forward under the policy to its end. §FS-rhei-schedule.3
    fn walk(&mut self, scene: &ScheduleScene<'_>, loaded: &mut LoadedPlan) -> MietteResult<ScheduleEnd> {
        let mut seen: HashSet<String> = HashSet::new();
        self.gate = held_gate(loaded, scene);
        loop {
            // Nothing runs between passes, so a gate held or reached ends it here.
            if let Some((task, state)) = self.gate.clone() {
                return Ok(ScheduleEnd::Gate { task, state });
            }
            // §FS-rhei-schedule.4: a scheduling state seen before would repeat forever.
            if !seen.insert(self.decision_key(loaded)) {
                return Ok(ScheduleEnd::Repeated(self.open_tickets(loaded, scene)));
            }
            match self.pass(scene, loaded)? {
                PassFlow::Moved => {}
                PassFlow::Idle => return Ok(self.idle_end(scene, loaded)),
                PassFlow::Ended(end) => return Ok(end),
            }
        }
    }

    /// One of the run's passes, in the order its pass plan gives: every
    /// callback candidate once, the programs, then the agent batch, the pool
    /// refilled as its work ends. §FS-rhei-schedule.3 §AR-agent-orchestrator-workflow.3.3.3
    fn pass(&mut self, scene: &ScheduleScene<'_>, loaded: &mut LoadedPlan) -> MietteResult<PassFlow> {
        let (plan, ready) = self.plan_pass(scene, loaded)?;
        let mut moved = false;
        for candidate in &plan.callbacks {
            // The run reads the plan again before each one; a ticket gone from it is passed over.
            let Some(task) = find_task_by_id_str(&loaded.rhei.tasks, &candidate.task_id) else { continue };
            if self.gate.is_some() {
                break;
            }
            let state = task_state_name(task, &scene.machines);
            let worker = vec!["callback".to_string()];
            if let Some(end) = self.run_one(scene, loaded, ProjectedKind::Callback, &candidate.task_id, &state, worker)? {
                return Ok(PassFlow::Ended(end));
            }
            moved = true;
        }
        let mut batch = None;
        for (task, _, state, resolved) in plan.sequential_programs() {
            if self.gate.is_some() {
                break;
            }
            if let Some(end) = self.admit_to(&mut batch, &ready, task) {
                return Ok(PassFlow::Ended(end));
            }
            let worker = vec![program_worker(resolved)];
            if let Some(end) = self.run_one(scene, loaded, ProjectedKind::Program, task, state, worker)? {
                return Ok(PassFlow::Ended(end));
            }
            moved = true;
        }
        if plan.ends_before_agents() || self.gate.is_some() {
            return Ok(if moved { PassFlow::Moved } else { PassFlow::Idle });
        }
        if plan.runs_agent_sequentially() {
            let (task, _, state, resolved) = &plan.batch[0];
            if let Some(end) = self.admit_to(&mut batch, &ready, task) {
                return Ok(PassFlow::Ended(end));
            }
            let worker = vec![resolved.agent.id().to_string()];
            return Ok(match self.run_one(scene, loaded, ProjectedKind::Agent, task, state, worker)? {
                Some(end) => PassFlow::Ended(end),
                None => PassFlow::Moved,
            });
        }
        let started = self.steps.len();
        if let Some(end) = self.pool(scene, loaded, &plan, &ready)? {
            return Ok(PassFlow::Ended(end));
        }
        Ok(if moved || self.steps.len() > started { PassFlow::Moved } else { PassFlow::Idle })
    }

    /// The run's pass plan for the plan as it now stands, read through the
    /// projection's observation, and the ready tickets with work its
    /// admissions choose from. §AR-agent-orchestrator-workflow.3.3.3
    fn plan_pass(&self, scene: &ScheduleScene<'_>, loaded: &LoadedPlan) -> MietteResult<(PassPlan, Vec<String>)> {
        let spawns = scene.spawns(loaded, &self.artifacts);
        // The run's ready scan, held subtrees and drain included.
        let ready = narrow_to_rhei_scope(
            find_runnable_tasks_with_options(&loaded.rhei, &scene.machines.set, &spawns, &HashSet::new()),
            &scene.scope,
        );
        let (machines, settings, opts) = (&scene.machines, &scene.settings, &scene.opts);
        let sites = scene.sites(&self.artifacts);
        let work = collect_ready_pass_work(&ready, loaded, machines, settings, opts, sites, &HashSet::new(), None)?;
        let with_work: HashSet<&String> =
            work.program_tasks.iter().map(|work| &work.0).chain(work.agent_tasks.iter().map(|work| &work.0)).collect();
        let ids = ready.iter().map(|task| task.id.to_string()).filter(|id| with_work.contains(id)).collect();
        Ok((PassPlan::new(work, machines, scene.max_parallel, &HashSet::new()), ids))
    }

    /// The run's worker pool: its first fill, then a refill after every
    /// ending, until nothing runs. §FS-rhei-schedule.3 §FS-rhei-inflight-refill.1
    fn pool(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &mut LoadedPlan,
        plan: &PassPlan,
        ready: &[String],
    ) -> MietteResult<Option<ScheduleEnd>> {
        let mut batch = None;
        // The pass's programs under `--parallel`, then its batch in what they leave.
        let mut admission = TaskAdmission::new(plan.task_limit);
        for (task, _, state, resolved) in plan.pooled_programs() {
            if admission.admit(task) {
                if let Some(end) = self.admit_to(&mut batch, ready, task) {
                    return Ok(Some(end));
                }
                let worker = vec![program_worker(resolved)];
                if let Some(end) = self.start_in_pool(scene, loaded, ProjectedKind::Program, task, state, worker) {
                    return Ok(Some(end));
                }
            }
        }
        let mut admission = TaskAdmission::new(free_task_capacity(plan.task_limit, self.running.len()));
        for (task, state, workers) in ticket_arms(plan.batch.iter().map(|(task, _, state, agent)| (task, state, agent))) {
            if admission.admit(&task) {
                if let Some(end) = self.admit_to(&mut batch, ready, &task) {
                    return Ok(Some(end));
                }
                if let Some(end) = self.start_in_pool(scene, loaded, ProjectedKind::Agent, &task, &state, workers) {
                    return Ok(Some(end));
                }
            }
        }
        // §FS-rhei-schedule.3: endings settle in start order, then arm order.
        while !self.running.is_empty() {
            let run = self.running.remove(0);
            if let Some(end) = self.settle(scene, loaded, run)? {
                return Ok(Some(end));
            }
            if self.gate.is_none() {
                if let Some(end) = self.refill(scene, loaded, plan.task_limit)? {
                    return Ok(Some(end));
                }
            }
        }
        Ok(None)
    }

    /// Refill the pool's free capacity as the run does after an ending, through
    /// its own collectors: programs first, then agents in what they leave, and
    /// never a callback advance. §FS-rhei-schedule.3 §FS-rhei-inflight-refill.3
    fn refill(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &LoadedPlan,
        task_limit: usize,
    ) -> MietteResult<Option<ScheduleEnd>> {
        let capacity = free_task_capacity(task_limit, self.running.len());
        if capacity == 0 {
            return Ok(None);
        }
        let (machines, settings, opts) = (&scene.machines, &scene.settings, &scene.opts);
        let (none, mut batch) = (HashSet::new(), None);
        let (programs, deferred) = collect_ready_program_work_items(
            loaded, machines, settings, opts, scene.sites(&self.artifacts), &self.running_ids(), &none, &self.in_flight,
        )?;
        let ready: Vec<String> = programs.iter().map(|item| item.task_id_str.clone()).chain(deferred).collect();
        let mut admission = TaskAdmission::new(capacity);
        for item in &programs {
            if admission.admit(&item.task_id_str) {
                if let Some(end) = self.admit_to(&mut batch, &ready, &item.task_id_str) {
                    return Ok(Some(end));
                }
                let (task, state, worker) = (&item.task_id_str, &item.current_state, program_worker(&item.resolved));
                if let Some(end) = self.start_in_pool(scene, loaded, ProjectedKind::Program, task, state, vec![worker]) {
                    return Ok(Some(end));
                }
            }
        }
        let capacity = free_task_capacity(task_limit, self.running.len());
        if capacity == 0 {
            return Ok(None);
        }
        let (agents, deferred) = collect_ready_agent_work_items(
            loaded, machines, settings, opts, scene.sites(&self.artifacts), &self.running_ids(), &none, &self.in_flight,
            None,
        )?;
        let tickets = ticket_arms(agents.iter().map(|item| (&item.task_id_str, &item.current_state, &item.resolved)));
        let ready: Vec<String> = tickets.iter().map(|(task, _, _)| task.clone()).chain(deferred).collect();
        let mut admission = TaskAdmission::new(capacity);
        for (task, state, workers) in tickets {
            if admission.admit(&task) {
                if let Some(end) = self.admit_to(&mut batch, &ready, &task) {
                    return Ok(Some(end));
                }
                if let Some(end) = self.start_in_pool(scene, loaded, ProjectedKind::Agent, &task, &state, workers) {
                    return Ok(Some(end));
                }
            }
        }
        Ok(None)
    }

    /// Start every arm of one ticket and settle it before anything else
    /// starts: a callback, a program one after another, or the lone agent.
    fn run_one(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &mut LoadedPlan,
        kind: ProjectedKind,
        task: &str,
        state: &str,
        workers: Vec<String>,
    ) -> MietteResult<Option<ScheduleEnd>> {
        if let Some(end) = self.start_in_pool(scene, loaded, kind, task, state, workers) {
            return Ok(Some(end));
        }
        match self.running.pop() {
            Some(run) => self.settle(scene, loaded, run),
            None => Ok(None),
        }
    }

    /// Start every arm of one ticket, which holds its slot until all of them
    /// end. Returns the end when the decision limit comes first.
    fn start_in_pool(
        &mut self,
        scene: &ScheduleScene<'_>,
        loaded: &LoadedPlan,
        kind: ProjectedKind,
        task: &str,
        state: &str,
        workers: Vec<String>,
    ) -> Option<ScheduleEnd> {
        let mut steps = Vec::new();
        for worker in workers {
            if let Some(end) = self.decide() {
                return Some(end);
            }
            steps.push(self.start(scene, loaded, task, state, kind, worker));
        }
        self.running.push(ProjectedRun { task: task.to_string(), state: state.to_string(), kind, steps });
        None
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
        self.in_flight.hold(&scene.machines, task_id, state);
        let (task, state) = (task_id.to_string(), state.to_string());
        self.steps.push(ProjectedStep { kind, worker, task, state, visit, outcome: None, notes });
        self.lines.push(ProjectedLine::Step(self.steps.len() - 1));
        self.steps.len() - 1
    }

    /// Count one decision, or end at the limit. §FS-rhei-schedule.4
    fn decide(&mut self) -> Option<ScheduleEnd> {
        if self.decisions >= SCHEDULE_DECISION_LIMIT {
            return Some(ScheduleEnd::Limit);
        }
        self.decisions += 1;
        None
    }

    /// Name `task` admitted by the admission whose line is `batch`, opening the
    /// line before its first step; `ready` joins what the admission chose from.
    /// Nothing more is admitted once the decision limit is reached. §FS-rhei-schedule.4
    fn admit_to(&mut self, batch: &mut Option<usize>, ready: &[String], task: &str) -> Option<ScheduleEnd> {
        if self.decisions >= SCHEDULE_DECISION_LIMIT {
            return Some(ScheduleEnd::Limit);
        }
        let at = *batch.get_or_insert_with(|| {
            self.batches += 1;
            let line = ProjectedBatch { number: self.batches, ready: Vec::new(), admitted: Vec::new() };
            self.lines.push(ProjectedLine::Batch(line));
            self.lines.len() - 1
        });
        if let ProjectedLine::Batch(line) = &mut self.lines[at] {
            for id in ready {
                if !line.ready.contains(id) {
                    line.ready.push(id.clone());
                }
            }
            line.admitted.push(task.to_string());
        }
        None
    }

    fn running_ids(&self) -> HashSet<String> {
        self.running.iter().map(|run| run.task.clone()).collect()
    }

    /// What one pass is planned from: the states, the metadata, what the
    /// settled steps left, and whether admission stopped.
    fn decision_key(&self, loaded: &LoadedPlan) -> String {
        let mut all = Vec::new();
        collect_plan_tasks(&loaded.rhei.tasks, &mut all);
        let states: Vec<(String, &str)> =
            all.iter().map(|task| (task.id.to_string(), task.state.as_str())).collect();
        let left = self.artifacts.files.len();
        format!("{states:?}|{:?}|{left}|{:?}", loaded.rhei.metadata, self.gate)
    }
}

/// Work items grouped into tickets in the order they first appear, each with
/// the worker of every arm: a ticket's fan-out arms start together.
fn ticket_arms<'w>(
    items: impl Iterator<Item = (&'w String, &'w String, &'w ResolvedAgent)>,
) -> Vec<(String, String, Vec<String>)> {
    let mut tickets: Vec<(String, String, Vec<String>)> = Vec::new();
    for (task, state, resolved) in items {
        let worker = resolved.agent.id().to_string();
        match tickets.iter_mut().find(|(id, _, _)| id == task) {
            Some((_, _, workers)) => workers.push(worker),
            None => tickets.push((task.clone(), state.clone(), vec![worker])),
        }
    }
    tickets
}
