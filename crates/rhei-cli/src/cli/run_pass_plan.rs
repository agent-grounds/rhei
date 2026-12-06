// The plan of one pass: from one ready scan, what the pass does and in what
// order. Every callback-only candidate advances once, at the start; then the
// programs run, one after another at `--parallel 1` and in the worker pool
// above it; then the agent batch `--parallel` admits starts. Work that becomes
// ready while the pool runs is the refill collectors' to take, never a
// callback's.
//
// Its own part because it is the decision `rhei run`'s pass and `rhei
// schedule`'s walk share, so the two cannot order a plan differently; how each
// carries the plan out, spawning or projecting, is its own.

// §FS-rhei-run.3 §FS-rhei-run.5.2 §FS-rhei-run.5.3 §AR-agent-orchestrator-workflow.3.3.3
// §AR-source-file-size.3

/// One piece of work a pass plans: ticket, state as written, state as its
/// machine names it, and what runs there.
type PlannedWork<W> = (String, String, String, W);

/// One agent invocation a pass plans.
type PlannedAgent = PlannedWork<ResolvedAgent>;

/// One program a pass plans.
type PlannedProgram = PlannedWork<ResolvedProgram>;

/// The work one pass collected from its ready set. §FS-rhei-run.3 §FS-rhei-agents.1.4
#[derive(Default)]
struct AgentPassWork {
    agent_tasks: Vec<PlannedAgent>,
    program_tasks: Vec<PlannedProgram>,
    callback_tasks: Vec<CallbackCandidate>,
}

/// What one pass does with its ready scan, in the order it does it.
/// §FS-rhei-run.3 §AR-agent-orchestrator-workflow.3.3.3
struct PassPlan {
    /// Advanced through their callbacks first, every one of them, once.
    callbacks: Vec<CallbackCandidate>,
    /// The programs the pass claims past its non-concurrent claims.
    programs: Vec<PlannedProgram>,
    /// Programs a same-state claimant pushed to a later pass. §FS-rhei-run.5.2
    deferred_programs: BTreeSet<String>,
    /// Whether the pass collected any agent work at all, before its claims.
    collected_agents: bool,
    /// The agent invocations the pass claims, an unpromptable ticket skipped.
    agents: Vec<PlannedAgent>,
    /// Agent tickets a same-state claimant pushed to a later pass.
    deferred_agents: BTreeSet<String>,
    /// The claimed agent invocations `--parallel` admits, fan-out arms kept
    /// with their ticket. §FS-rhei-run.5.3
    batch: Vec<PlannedAgent>,
    /// Programs run in the worker pool beside agents, not one after another.
    pooled: bool,
    /// The tickets `--parallel` lets run at once; `usize::MAX` is unlimited.
    task_limit: usize,
}

impl PassPlan {
    /// Plan the pass `work` was collected for under `--parallel max_parallel`.
    /// `unpromptable` tickets take no agent claim. §FS-rhei-run.3 §FS-rhei-run.5.2
    fn new(
        work: AgentPassWork,
        machines: &ExecutionMachines,
        max_parallel: usize,
        unpromptable: &HashSet<String>,
    ) -> Self {
        let AgentPassWork { agent_tasks, program_tasks, callback_tasks } = work;
        let (programs, deferred_programs) = claim_non_concurrent(machines, program_tasks, |_| false);
        let collected_agents = !agent_tasks.is_empty();
        let (agents, deferred_agents) =
            claim_non_concurrent(machines, agent_tasks, |id| unpromptable.contains(id));
        // `--parallel` counts tickets; a selected ticket's fan-out arms stay together.
        let task_limit = parallel_task_limit(max_parallel);
        let mut admission = TaskAdmission::new(task_limit);
        let batch = agents.iter().filter(|entry| admission.admit(&entry.0)).cloned().collect();
        Self {
            callbacks: callback_tasks,
            programs,
            deferred_programs,
            collected_agents,
            agents,
            deferred_agents,
            batch,
            pooled: max_parallel != 1,
            task_limit,
        }
    }

    /// The programs that run one after another, before any agent starts.
    fn sequential_programs(&self) -> &[PlannedProgram] {
        if self.pooled { &[] } else { &self.programs }
    }

    /// The programs the worker pool's first fill starts beside the batch.
    fn pooled_programs(&self) -> &[PlannedProgram] {
        if self.pooled { &self.programs } else { &[] }
    }

    /// Whether the pass ends once its callbacks and sequential programs ran:
    /// it has no agent work and no program for the pool.
    fn ends_before_agents(&self) -> bool {
        !self.collected_agents && self.pooled_programs().is_empty()
    }

    /// Whether the batch runs on the sequential path rather than the pool. One
    /// ready ticket under `--parallel N > 1` still goes to the pool, whose free
    /// slot takes work that becomes ready while it runs. §FS-rhei-inflight-refill.1
    fn runs_agent_sequentially(&self) -> bool {
        self.batch.len() == 1 && !self.pooled
    }
}

/// A state without `concurrent: true` holds one ticket at a time and the rest
/// wait for a later pass; fan-out invocations of one ticket stay together.
/// Returns the claimed entries and the deferred ticket ids. §FS-rhei-run.5.2
fn claim_non_concurrent<W>(
    machines: &ExecutionMachines,
    entries: Vec<PlannedWork<W>>,
    skip: impl Fn(&str) -> bool,
) -> (Vec<PlannedWork<W>>, BTreeSet<String>) {
    let mut claimed = Vec::new();
    // Claimed per (machine source, state). §FS-rhei-run.5.2.1
    let mut claims = NonConcurrentClaims::default();
    let mut deferred = BTreeSet::new();
    for entry in entries {
        if skip(&entry.0) {
            continue;
        }
        if claims.admit(machines, &entry.0, &entry.2) {
            claimed.push(entry);
        } else {
            deferred.insert(entry.0);
        }
    }
    (claimed, deferred)
}
