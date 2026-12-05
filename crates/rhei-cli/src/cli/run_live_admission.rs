// Admission of Panta members discovered after an unrestricted run starts.
//
// The graph was always reloaded at scheduling boundaries, but everything that
// makes a task executable was formerly fixed at startup. This context keeps
// graph discovery and executable initialization as one scheduler operation.

// §FS-rhei-panta.6.2 §FS-rhei-run.2.5 §FS-rhei-run.2.6 §FS-rhei-run.3

struct LiveRunContext {
    machines: ExecutionMachines,
    settings: RheiSettings,
    executable_environment: Option<Arc<RunningExecutableEnvironment>>,
    run_locks: Vec<HeldRunLock>,
    locked_roots: BTreeSet<PathBuf>,
    initialized_rheis: BTreeSet<String>,
    state_machine_override: Option<PathBuf>,
}

impl LiveRunContext {
    fn new(
        loaded: &LoadedPlan,
        machines: ExecutionMachines,
        settings: RheiSettings,
        run_locks: Vec<HeldRunLock>,
        workspace_root: &Path,
        state_machine_override: Option<&Path>,
        executable_environment: Option<Arc<RunningExecutableEnvironment>>,
    ) -> Self {
        Self {
            machines,
            settings,
            executable_environment,
            run_locks,
            locked_roots: run_lock_roots(loaded, workspace_root),
            initialized_rheis: loaded.rhei_ids.iter().cloned().collect(),
            state_machine_override: state_machine_override.map(Path::to_path_buf),
        }
    }

    fn executable_environment(&self) -> &Arc<RunningExecutableEnvironment> {
        self.executable_environment
            .as_ref()
            .expect("a non-dry worker run prepared its Rhei executable environment")
    }

    /// Strictly reload and validate the complete project before returning it
    /// to a ready-set scan, even when no new member appeared. Newly visible
    /// members are then completely initialized. Explicit `--rhei` scope is
    /// still applied by the caller after this full-project checkpoint.
    /// §FS-rhei-run.2.5 §FS-rhei-run.3 §FS-rhei-supervision.4.1
    fn checkpoint(
        &mut self,
        input: &Path,
        workspace_root: &Path,
        opts: &RunOptions,
        identity: &RunIdentity,
    ) -> MietteResult<(LoadedPlan, Vec<String>)> {
        self.checkpoint_loaded(load_run_plan(input)?, input, workspace_root, opts, identity)
    }

    /// [`Self::checkpoint`] on a plan its caller read: a slice reads it without
    /// waiting on a worker that broke it. §FS-rhei-inflight-refill.4
    fn checkpoint_loaded(
        &mut self,
        loaded: LoadedPlan,
        input: &Path,
        workspace_root: &Path,
        opts: &RunOptions,
        identity: &RunIdentity,
    ) -> MietteResult<(LoadedPlan, Vec<String>)> {
        let current: BTreeSet<String> = loaded.rhei_ids.iter().cloned().collect();
        let admitted: Vec<String> = current.difference(&self.initialized_rheis).cloned().collect();

        // Resolve and validate the entire prospective graph before any of its
        // tasks can enter a ready set, regardless of whether membership
        // changed. §AR-rhei-panta.2 §AR-rhei-panta.4 §FS-rhei-run.3
        let resolved = resolve_state_machines_for_loaded_plan(
            input,
            &loaded,
            self.state_machine_override.as_deref(),
        )?;
        let machines = ExecutionMachines::build(&resolved, input, &loaded)?
            .with_state_machine_override(self.state_machine_override.as_deref());
        let settings = load_merged_settings(workspace_root)?;
        let mut report = rhei_validator::validate_with_machine_set(&loaded.rhei, &machines.set);
        report
            .errors
            .extend(validate_plan_settings_references(&loaded.rhei, &machines.set, &settings));
        // A rhei admitted mid-run is held to the same bound. §FS-rhei-run.4
        report.errors.extend(validate_orchestrator_timeouts(
            &loaded.rhei,
            &machines.set,
            &settings,
            opts,
        ));
        report.errors.extend(validate_snapshot_plan_context(&loaded, &resolved));
        if report.has_errors() {
            return Err(validation_report(
                input,
                &resolved.validation_sources(&loaded.rhei_ids),
                &report.errors,
                &report.help,
            ));
        }

        // Validation belongs to every scheduling checkpoint; member setup and
        // warning presentation belong only to admission. §FS-rhei-run.3
        if admitted.is_empty() {
            return Ok((loaded, admitted));
        }

        report.warnings.dedup();
        for warning in &report.warnings {
            eprintln!("warning: {warning}");
        }

        // A project run already owns the project root, so adding the sorted
        // root delta cannot deadlock with a project-aware direct run. Every
        // root is held before the member becomes schedulable. §FS-rhei-run.2.6
        if !opts.dry_run() {
            let new_roots: BTreeSet<PathBuf> = run_lock_roots(&loaded, workspace_root)
                .difference(&self.locked_roots)
                .cloned()
                .collect();
            let mut new_locks = acquire_run_locks_for_roots(new_roots.iter(), opts)?;
            // A published identity cannot change when another root joins. §FS-rhei-run.2.7
            validate_admitted_run_identity(&new_roots, identity)?;
            record_run_lock_ownership(&mut new_locks, identity)?;

            let scope = rhei_scope_set(opts.rhei_scope());
            validate_accounting_identity(
                &accounting_roots(&loaded, workspace_root, &scope),
                &scope,
                workspace_root,
            )?;
            let roots = run_accounting_roots(&loaded, workspace_root, &scope);
            for root in &roots {
                validate_price_book_currency(&root.join("runtime/accounting"), opts.price_book())?;
            }
            if opts.prices_path().is_some() {
                for root in roots {
                    write_price_book(&root.join("runtime/accounting"), opts.price_book())?;
                }
            }

            self.locked_roots.extend(new_roots);
            self.run_locks.append(&mut new_locks);
        }

        // §FS-rhei-seal.8.6: a drifted member keeps what it held; an admitted one is sealed.
        let drifted = strict_admission(&admitted, &loaded, &resolved)?;
        let held = std::mem::replace(&mut self.machines, machines);
        keep_held_machines(&held, &mut self.machines, &drifted);
        self.machines.member_local_runtimes.extend(admitted.iter().cloned());
        self.settings = settings;
        self.initialized_rheis = current;
        Ok((loaded, admitted))
    }
}

/// The journal lines an admission checkpoint prints for the members it found.
/// An in-scope member is admitted; one a `--rhei` narrowing keeps out is only
/// locked and never scheduled, so it is never called admitted. Every caller
/// prints through this, each on its own sink. §FS-rhei-panta.6.2.1
fn admission_checkpoint_lines(admitted: &[String], scope: &RheiScope) -> Vec<String> {
    let (in_scope, out_of_scope): (Vec<&str>, Vec<&str>) = admitted
        .iter()
        .map(String::as_str)
        .partition(|id| scope.as_ref().is_none_or(|scope| scope.contains(*id)));
    let mut lines = Vec::new();
    if !in_scope.is_empty() {
        lines.push(format!("Admitted {} new rhei member(s): {}", in_scope.len(), in_scope.join(", ")));
    }
    if !out_of_scope.is_empty() {
        lines.push(format!(
            "Locked {} new rhei member(s) outside the --rhei scope (not scheduled): {}",
            out_of_scope.len(),
            out_of_scope.join(", ")
        ));
    }
    lines
}

/// Acquire a sorted root delta with the same foreground wait and detached-child
/// refusal as startup acquisition. §FS-rhei-run.2.6
fn acquire_run_locks_for_roots<'a>(
    roots: impl IntoIterator<Item = &'a PathBuf>,
    opts: &RunOptions,
) -> MietteResult<Vec<HeldRunLock>> {
    let mut locks = Vec::new();
    for root in roots {
        match try_acquire_run_lock(root)? {
            Some(lock) => locks.push(lock),
            None if is_headless_child() => return Err(run_lock_conflict(root)),
            None => {
                announce_run_lock_wait(root, opts.json());
                locks.push(wait_for_run_lock(root)?);
            }
        }
    }
    Ok(locks)
}
