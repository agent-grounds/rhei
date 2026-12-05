// Callback-only advancement: moving a ticket whose state has no worker through
// its transition callback, with no subprocess behind the move.
//
// Written once and called by both execution modes. Where the specification
// leaves the two modes free to differ, the difference is a field of
// `CallbackAdvancePolicy` the mode passes in, not a second copy of the loop.

// §AR-agent-orchestrator-workflow.3.3.2 §AR-source-file-size.3 §FS-rhei-run.3

/// One ticket a pass would advance through its callback alone.
struct CallbackCandidate {
    task_id: String,
    /// The state as the plan writes it.
    state_raw: String,
    /// The state as the ticket's machine names it.
    state: String,
    /// Whether this advance fires in agent mode with no invocation left to
    /// run, so the release edge answers to §FS-rhei-supervision.3.6 first.
    judge_release: bool,
}

impl CallbackCandidate {
    fn new(task: &rhei_core::ast::Task, machines: &ExecutionMachines, judge_release: bool) -> Self {
        // The ticket's own machine governs its advance. §DA-per-rhei-state-machines
        let state_raw = task.state.as_str().to_string();
        let state = normalized_state_name(&state_raw, machines.for_task(&task.id));
        Self { task_id: task.id.to_string(), state_raw, state, judge_release }
    }
}

/// The per-mode differences of callback-only advancement that the
/// specification leaves free. §AR-agent-orchestrator-workflow.3.3.2
struct CallbackAdvancePolicy {
    /// End the pass's advancement at its first move (callback mode), or move
    /// every candidate (agent mode). §FS-rhei-run.3
    one_per_pass: bool,
    /// Follow each transition with the ticket's label and a `Result:` line,
    /// and close a pass that moved nothing by naming the tickets with no
    /// forward transition.
    narrate: bool,
    /// Read the plan again before each candidate, because an earlier advance
    /// in the same pass may have moved it. A mode that stops at its first move
    /// reads the pass's own plan instead.
    reload_each: bool,
    /// The help a manual-only initial state's error carries. §FS-rhei-run.4
    manual_only_help: fn() -> String,
}

/// What a mode does with a ticket whose release edge is withheld.
type OnWithheld<'m> = &'m mut dyn FnMut(&str, &LoadedPlan);

/// The mode's own state callback-only advancement reads and writes.
struct CallbackAdvanceHooks<'m> {
    /// The `(ticket, state)` pairs this run already advanced from; a second
    /// visit is refused as "already visited" instead. Callback mode only.
    visited: Option<&'m mut BTreeSet<(String, String)>>,
    /// Called for a ticket whose release edge §FS-rhei-supervision.3.6
    /// withholds, with the plan it was judged on. Agent mode only.
    on_withheld: Option<OnWithheld<'m>>,
}

/// Advance `candidates` through their transition callbacks, counting each move
/// in `tally`; returns whether anything moved. §FS-rhei-run.3
// §AR-agent-orchestrator-workflow.3.3.2
fn advance_callback_only(
    scene: &RunScene<'_>,
    tally: &mut RunTally,
    machines: &ExecutionMachines,
    pass_plan: &LoadedPlan,
    candidates: &[CallbackCandidate],
    policy: &CallbackAdvancePolicy,
    mut hooks: CallbackAdvanceHooks<'_>,
) -> MietteResult<bool> {
    let (input, opts) = (scene.input, scene.opts);
    let mut advanced_any = false;
    let mut stalled = Vec::new();
    for candidate in candidates {
        let (task_id_str, current_state_raw, current_state) =
            (&candidate.task_id, &candidate.state_raw, &candidate.state);
        let reloaded;
        let loaded = if policy.reload_each {
            reloaded = load_run_plan(input)?;
            &reloaded
        } else {
            pass_plan
        };
        let target_id = parse_task_id(task_id_str);
        let Some(task) = find_task_by_id(&loaded.rhei.tasks, &target_id) else { continue };
        let machine = machines.for_task_str(task_id_str);
        let visit_key = (task_id_str.clone(), current_state_raw.clone());
        if hooks.visited.as_ref().is_some_and(|visited| visited.contains(&visit_key)) {
            stalled.push(format!(
                "{} (already visited '{}')",
                format_task_label(task),
                current_state_raw
            ));
            continue;
        }
        if let Some(to_state) = manual_initial_terminal_transition(task, &loaded.rhei, machine)? {
            // A dry run reports and keeps scanning; only a real run must stop
            // before touching the task. §FS-rhei-run.4
            if opts.dry_run() {
                let line = format_dry_run_manual_only(task_id_str, current_state, &to_state);
                scene.info(line.clone());
                tally.manual_only_dry_run.push(line);
                continue;
            }
            return Err(miette!(
                help = (policy.manual_only_help)(),
                "Task {} is in manual-only initial state '{}' with terminal transition to '{}'; \
                 use `rhei next`, do the task, then `rhei complete` instead of `rhei run`.",
                task_id_str,
                current_state,
                to_state
            ));
        }
        let Some(to_state) = find_next_transition(task, &loaded.rhei, machine)? else {
            stalled.push(format_task_label(task));
            continue;
        };

        // This advance fires the release edge with no visit behind it — the
        // outputs a held visit left routed it here — so it answers the same
        // test, in a dry run too. §FS-rhei-supervision.3.6
        let withheld = withhold_empty_supervising_advance(
            candidate.judge_release,
            &scene.workspace_root,
            loaded,
            &machines.set,
            &target_id,
            current_state,
        );
        if opts.dry_run() {
            scene.info(format_dry_run_advance(
                withheld.is_some(),
                task_id_str,
                current_state_raw,
                current_state,
                &to_state,
                machine,
            ));
            continue;
        }
        if let Some(warning) = withheld {
            scene.warn(warning);
            // Did not move; the rest of the pass must look elsewhere, and the
            // run's own stall bound ends it. §FS-rhei-run.3
            if let Some(on_withheld) = hooks.on_withheld.as_mut() {
                on_withheld(task_id_str, loaded);
            }
            continue;
        }

        if let Some(visited) = hooks.visited.as_mut() {
            visited.insert(visit_key);
        }
        if record_poll_self_loop_if_needed(loaded, input, machine, task, current_state, &to_state)? {
            scene.info(format!(
                "Task {} poll self-loop scheduled next attempt from '{}'",
                task_id_str, current_state_raw
            ));
            advanced_any = true;
            tally.callback_transitions += 1;
            if policy.one_per_pass {
                break;
            }
            continue;
        }

        let task_ids_before: BTreeSet<String> =
            loaded.rhei.tasks.iter().map(|existing| existing.id.to_string()).collect();
        let route = loaded.task_route(task_id_str, input);
        // No subprocess ran here, so a terminal edge records the engine's own
        // account unless a callback already wrote a result, which wins. §FS-rhei-run.3
        match execute_callback_only_transition(
            TransitionFiles {
                task_file: &route.task_file,
                role: loaded.document_role(&route.task_file),
                metadata_file: &route.metadata_file,
                metadata_id: &route.metadata_id,
                artifact_root: &route.execution_root,
                artifact_id: task_id_str,
            },
            machines.callbacks_for_str(task_id_str),
            machine,
            &route.local_id,
            current_state,
            &to_state,
            opts.no_callbacks(),
            &scene.runtime_dir,
        ) {
            Ok(effective_to) => {
                scene.info(format!(
                    "Task {} transitioned: '{}' \u{2192} '{}'",
                    task_id_str, current_state_raw, effective_to
                ));
                if policy.narrate {
                    scene.info(format!("  {}", format_task_label(task)));
                    if is_terminal_state(&effective_to, machine) {
                        scene.info(format!("  Result: reached terminal state '{}'.", effective_to));
                    } else {
                        scene.info(format!("  Result: now in '{}'.", effective_to));
                    }
                }
                let reloaded = load_run_plan(input)?;
                let discovered = newly_discovered_tasks(&task_ids_before, &reloaded.rhei.tasks);
                if !discovered.is_empty() {
                    scene.info(format!(
                        "  Workspace expanded: discovered {} new task(s): {}",
                        discovered.len(),
                        discovered.join(", ")
                    ));
                }
                advanced_any = true;
                tally.callback_transitions += 1;
                if policy.one_per_pass {
                    break;
                }
            }
            Err(err) => {
                scene.warn(format!("warning: failed to advance Task {}: {}", task_id_str, err));
            }
        }
    }
    if policy.narrate && !stalled.is_empty() && !advanced_any {
        scene.info(format!(
            "No forward transition available for ready task(s): {}",
            stalled.join(", ")
        ));
    }
    Ok(advanced_any)
}
