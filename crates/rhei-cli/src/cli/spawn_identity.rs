// One prepared process's identity, for an agent and a program alike: the one
// spelling of its `invocation_id`, and the spawn token that keeps two processes
// of one run apart where a `--task` reset rewound the visit and move counts the
// rest of the id is read from.
//
// Its own part because both schedulers and both kinds of worker reach it, and
// the builders that used to spell it separately are what let a program and an
// agent drift apart. Planning reads the counts and mints nothing; only a spawn
// site about to start a process gives it an identity.

// §AR-source-file-size.3 §FS-rhei-cost-accounting.3.7 §FS-rhei-evidence.2.1

/// `<task>::<state>::<target>::visit-<visit>`, the readable prefix every
/// invocation id keeps, each component encoded. §FS-rhei-cost-accounting.3.7
fn invocation_visit_prefix(task_id: &str, state: &str, target: &str, visit: u64) -> String {
    format!(
        "{}::{}::{}::visit-{visit}",
        safe_accounting_file_segment(task_id),
        safe_accounting_file_segment(state),
        safe_accounting_file_segment(target),
    )
}

/// The one spelling of a process's `invocation_id`: its visit prefix, then
/// `spawn-<token>::run-<run-id>::move-<moves>::attempt-<attempt>`. The token is
/// what two spawns of one ticket cannot share when a reset inside the run made
/// everything else repeat. §FS-rhei-cost-accounting.3.7 §FS-rhei-evidence.2.1
fn attempt_invocation_id(
    prefix: &str,
    token: &str,
    run_id: &str,
    moves: u64,
    attempt: u64,
) -> String {
    format!(
        "{prefix}::spawn-{}::run-{}::move-{moves}::attempt-{attempt}",
        safe_accounting_file_segment(token),
        safe_accounting_file_segment(run_id),
    )
}

impl SpawnPlan {
    /// Give this prepared process its identity, once, after admission and
    /// before anything is published for it. `admitted` is the UUID neural
    /// admission already minted for this spawn's arm, which becomes its token
    /// rather than a second one beside it; a spawn no admission covers — a
    /// program, or an agent no project account admits — mints its own here.
    /// The token confers no capacity and counts nothing. §FS-rhei-cost-accounting.3.7
    fn attach_identity(&mut self, prefix: String, admitted: Option<String>, run_id: &str) {
        let token = admitted.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        self.invocation = Some(AccountingAttemptIdentity {
            invocation_id: attempt_invocation_id(&prefix, &token, run_id, self.moves, self.attempt),
            // The caller's run identity survives descriptor publication failure.
            run_id: Some(run_id.to_string()),
        });
    }
}

/// Give an agent process's plan its identity, which is also the identity its
/// accounting record, usage reports and evidence carry. `admitted` is the
/// admission's token, `None` where no project account admitted the spawn.
/// §FS-rhei-cost-accounting.3.7
fn attach_agent_accounting(
    plan: &mut SpawnPlan,
    task_id: &str,
    state_name: &str,
    resolved: &ResolvedAgent,
    visit: u64,
    run_id: &str,
    admitted: Option<String>,
) {
    let prefix = accounting_invocation_id(task_id, state_name, resolved, visit);
    plan.attach_identity(prefix, admitted, run_id);
}

/// Give a program process's plan its identity: an agent's spelling with
/// `program` as its target segment, and a token of its own, since nothing
/// admits a program. A program still writes no accounting record.
/// §FS-rhei-evidence.2.1 §FS-rhei-cost-accounting.3.7
fn attach_program_identity(
    plan: &mut SpawnPlan,
    task_id: &str,
    state_name: &str,
    visit: u64,
    run_id: &str,
) {
    let prefix = invocation_visit_prefix(task_id, state_name, "program", visit);
    plan.attach_identity(prefix, None, run_id);
}
