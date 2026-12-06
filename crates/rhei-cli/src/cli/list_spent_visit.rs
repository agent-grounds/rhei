// The one field `rhei list --json` reads from the runtime rather than the plan:
// the `spent_visit` mark on a row whose current visit waits on `rhei retry`.
//
// Its own part because the listing is otherwise the plan's fields alone, and
// this is the one place it asks the spawn site anything.

// §AR-source-file-size.3 §FS-rhei-list.4.2

/// The `spent_visit` mark of each of `rows` whose current visit waits on
/// `rhei retry`, by id. The spawn records are read as a run of the plan started
/// now with default options would read them, under settings loaded once; settings
/// or machines that do not load mark nothing, and nothing is created or locked.
/// §FS-rhei-list.4.2 §FS-rhei-list.3.1
fn spent_visit_marks<'t>(
    input: &Path,
    loaded: &LoadedPlan,
    resolved: &ResolvedMachineSet,
    rows: impl IntoIterator<Item = &'t rhei_core::ast::Task>,
) -> HashMap<TaskId, String> {
    let workspace_root = execution_workspace_root(input);
    let runtime_dir = workspace_root.join("runtime");
    let execution = ExecutionMachines::build(resolved, input, loaded);
    let (Ok(execution), Ok(settings)) = (execution, load_merged_settings(&workspace_root)) else {
        return HashMap::new();
    };
    let opts = no_run_options();
    let spawns =
        SpawnSiteRoots::new(&workspace_root, &runtime_dir, loaded, &execution, Some(&settings), opts);
    spent_visit_marks_in(&loaded.rhei, &spawns, rows)
}

/// [`spent_visit_marks`] under a reading already taken, asked of `rows` and of
/// no other ticket. A terminal row, a state no machine declares and a gating
/// state carry no mark; the rest carry it where the spawn site's own reading
/// finds every pending spawn halted naming `rhei retry`. §FS-rhei-list.4.2
fn spent_visit_marks_in<'t>(
    rhei: &rhei_core::ast::Rhei,
    spawns: &SpawnSiteRoots<'_>,
    rows: impl IntoIterator<Item = &'t rhei_core::ast::Task>,
) -> HashMap<TaskId, String> {
    let marked = |task: &rhei_core::ast::Task| -> Option<String> {
        let machine = spawns.machines.for_task(&task.id);
        if is_terminal_state(task.state.as_str(), machine) {
            return None;
        }
        let state = normalized_state_name(task.state.as_str(), machine);
        if machine.states.get(&state)?.gating {
            return None;
        }
        let plans = spawns.next_spawn_plans(rhei, machine, task, &state)?;
        plans.waits_on_retry().then(|| retry_remedy(&task.id.to_string()))
    };
    rows.into_iter().filter_map(|task| Some((task.id.clone(), marked(task)?))).collect()
}
