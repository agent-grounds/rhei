// The tickets a worker pool holds because their spawn's plan was refused, such
// as for a log name no spawn record accounts for, and the fresh read that lets
// one back in once the operator has moved the file away.
//
// Its own part because the pool's loop decides only when to wake; which stalls
// a wake may release, and by what rule, is this question alone.

// §AR-source-file-size.3 §FS-rhei-run.3.6.2

/// The stalled tickets this pool refused a plan for, re-read while workers are
/// in flight instead of waiting for one of them to end. Every other stall keeps
/// the release of §FS-rhei-run.3.6. §FS-rhei-run.3.6.2
struct RefusedPlanHolds {
    tasks: HashSet<String>,
}

impl From<&ParallelScheduleOutcome> for RefusedPlanHolds {
    fn from(outcome: &ParallelScheduleOutcome) -> Self {
        Self { tasks: outcome.plan_refused.iter().cloned().collect() }
    }
}

impl RefusedPlanHolds {
    /// Take up the refused plans a fill or refill reports; they are already in
    /// the pool's stalled set, as every skipped item is.
    fn note(&mut self, outcome: &ParallelScheduleOutcome) {
        self.tasks.extend(outcome.plan_refused.iter().cloned());
    }

    /// Whether any ticket is held for a refused plan, so the pool wakes to re-read it.
    fn any(&self) -> bool {
        !self.tasks.is_empty()
    }

    /// Read every held ticket afresh, through the one question the deadline
    /// sleep asks (§FS-rhei-run.3.6.1), and release from `stalled` each whose
    /// spawn is no longer halted. Returns whether any was released; a read
    /// that releases nothing says nothing. §FS-rhei-run.3.6.2
    #[allow(clippy::too_many_arguments)]
    fn release_freed(
        &mut self,
        stalled: &mut HashSet<String>,
        input: &Path,
        live: &LiveRunContext,
        opts: &RunOptions,
        workspace_root: &Path,
        runtime_dir: &Path,
    ) -> MietteResult<bool> {
        if self.tasks.is_empty() {
            return Ok(false);
        }
        let loaded = load_run_plan(input)?;
        let (machines, settings) = (&live.machines, &live.settings);
        let spawns =
            SpawnSiteRoots::new(workspace_root, runtime_dir, &loaded, machines, Some(settings), opts);
        let freed: Vec<String> = self
            .tasks
            .iter()
            .filter(|id| !spawn_still_halted(&loaded, &spawns, id))
            .cloned()
            .collect();
        for id in &freed {
            self.tasks.remove(id);
            stalled.remove(id);
        }
        Ok(!freed.is_empty())
    }
}
