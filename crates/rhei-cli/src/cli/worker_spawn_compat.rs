// Test and non-run callers keep their historical spawn boundary. The run
// paths call the configured functions directly with their run-owned
// executable environment.

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn spawn_and_wait_agent(
    resolved: &ResolvedAgent,
    price_book: &PriceBook,
    prompt: &str,
    rhei_root: &Path,
    checkout_root: &Path,
    worktree_root: Option<&Path>,
    plan_path: &Path,
    state_machine_path: Option<&Path>,
    task_id: &str,
    state_name: &str,
    visit_count: u64,
    tooling: &ResolvedTooling,
    log_path: &Path,
    runtime_dir: &Path,
    snapshot_preload: Option<&SnapshotPreload>,
    slot: rhei_tui::Slot,
    sink: Arc<dyn rhei_tui::EventSink>,
    intervene: Option<&Arc<RunInterveneSink>>,
    plan: &SpawnPlan,
    result_identity: Option<&str>,
) -> MietteResult<AgentSpawnOutcome> {
    spawn_and_wait_agent_with_environment(
        resolved,
        price_book,
        prompt,
        rhei_root,
        checkout_root,
        worktree_root,
        plan_path,
        state_machine_path,
        task_id,
        state_name,
        visit_count,
        tooling,
        log_path,
        runtime_dir,
        snapshot_preload,
        slot,
        sink,
        intervene,
        plan,
        result_identity,
        None,
    )
}
