// Callback-only execution mode (`--no-agent`, `--no-program`, or a machine with
// no autonomous state): the shared run driver with a work hook that spawns
// nothing and moves each pass's first advanceable ticket through its callback.

// §AR-agent-orchestrator-workflow.3.3.2 §AR-source-file-size.3 §FS-rhei-run.3

/// Callback mode's free differences from agent mode. §AR-agent-orchestrator-workflow.3.3.2
const CALLBACK_MODE_ADVANCE: CallbackAdvancePolicy = CallbackAdvancePolicy {
    one_per_pass: true,
    narrate: true,
    // Its first move ends the pass, so the pass's own plan is never stale.
    reload_each: false,
    manual_only_help: nothing_claimable_help,
};

/// The callback-only work hook. It installs no `RunSubprocessGuard`: it spawns
/// nothing supervised, so a guard would own nothing. Anything supervised added
/// here must install one. §FS-rhei-run.3.2
#[derive(Default)]
struct CallbackMode {
    /// The `(ticket, state)` pairs this run already advanced from.
    visited_ready_states: BTreeSet<(String, String)>,
}

impl RunMode for CallbackMode {
    const NAME: &'static str = "callback";
    const SUPERVISES_SUBPROCESSES: bool = false;
    const CADENCE: DeadlineCadence =
        DeadlineCadence { attempt: "poll attempt", once_per_deadline: false, slice: None };
    const CALLBACK_COUNT: &'static str = "transition(s) made";
    const WARNS_ON_INTERRUPT: bool = false;

    /// Only a poll's clock can release a run that spawns nothing. §FS-rhei-run.5.1.1
    fn pending_deadline(
        &self,
        scene: &RunScene<'_>,
        loaded: &LoadedPlan,
        live: &LiveRunContext,
        spawns: &SpawnSiteRoots<'_>,
    ) -> Option<u64> {
        earliest_pending_poll_deadline(&loaded.rhei, &live.machines.set, &scene.rhei_scope, spawns)
    }

    fn pass(
        &mut self,
        scene: &RunScene<'_>,
        tally: &mut RunTally,
        live: &mut LiveRunContext,
        loaded: &LoadedPlan,
        ready: &[&rhei_core::ast::Task],
        _ready_at: u64,
    ) -> MietteResult<PassEnd> {
        let machines = &live.machines;
        let candidates: Vec<CallbackCandidate> =
            ready.iter().map(|task| CallbackCandidate::new(task, machines, false)).collect();
        let advanced_any = advance_callback_only(
            scene,
            tally,
            machines,
            loaded,
            &candidates,
            &CALLBACK_MODE_ADVANCE,
            CallbackAdvanceHooks { visited: Some(&mut self.visited_ready_states), on_withheld: None },
        )?;
        scene.sink.emit(rhei_tui::RunEvent::PassEnded { pass: tally.pass, progressed: advanced_any });
        Ok(if scene.opts.dry_run() || !advanced_any { PassEnd::Stop } else { PassEnd::Continue })
    }
}

/// Callback-only execution mode (legacy behavior, used with --no-agent).
fn run_callback_mode(
    input: &Path,
    live: &mut LiveRunContext,
    opts: &RunOptions,
    max_parallel: usize,
    initial_warnings: &[String],
    identity: &RunIdentity,
) -> MietteResult<()> {
    drive_run(input, live, opts, max_parallel, initial_warnings, identity, CallbackMode::default())
}
