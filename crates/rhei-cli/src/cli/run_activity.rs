// What a live run is doing, beside whether it is alive: its activity phase
// and the gates and polls its open tickets wait on.
//
// Its own part because it is a report on the reading the run loops already
// make — the idle-blocker walk and the deliberate-wait judgment — and not a
// scheduler of its own: it reads, publishes into the run descriptor, and
// renders for `rhei runs`, and moves no deadline, attempt or slot.

// §AR-source-file-size.3 §FS-rhei-run-headless.2.1 §FS-rhei-run.5.1

/// Whether a live run is doing work or only waiting. §FS-rhei-run-headless.2.1
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RunPhase {
    Active,
    Waiting,
}

/// What holds a wait row's ticket. §FS-rhei-run-headless.2.2
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WaitKind {
    Poll,
    Gate,
}

/// One ticket a gate or a poll holds directly. §FS-rhei-run-headless.2.2
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WaitRow {
    pub(crate) task_id: String,
    pub(crate) state: String,
    pub(crate) kind: WaitKind,
    #[serde(default)]
    pub(crate) waiting_on: Option<String>,
    #[serde(default)]
    pub(crate) next_attempt_at: Option<String>,
}

impl WaitRow {
    /// `<task> <state>: <reason>`, the listing's line for this row.
    /// §FS-rhei-run-headless.6.3
    fn listing_line(&self) -> String {
        let reason = match (self.kind, &self.waiting_on, &self.next_attempt_at) {
            (WaitKind::Gate, _, _) => "gate; no timed retry".to_string(),
            (WaitKind::Poll, Some(label), at) => {
                format!("waiting on {label}; next attempt {}", at.as_deref().unwrap_or("none"))
            }
            (WaitKind::Poll, None, at) => {
                format!("poll backoff; next attempt {}", at.as_deref().unwrap_or("none"))
            }
        };
        format!("{} {}: {reason}", self.task_id, self.state)
    }
}

/// The three activity fields of a run descriptor, flattened into it. Each one
/// defaults, so a descriptor written before they existed decodes to `null`,
/// `null`, `[]`. §FS-rhei-run-headless.2.1
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct RunActivity {
    #[serde(default)]
    pub(crate) phase: Option<RunPhase>,
    #[serde(default)]
    pub(crate) activity_observed_at: Option<String>,
    #[serde(default)]
    pub(crate) waits: Vec<WaitRow>,
}

impl RunActivity {
    /// The run's next attempt: the earliest poll row's. RFC 3339 UTC at one
    /// precision sorts as it reads. §FS-rhei-run-headless.2.2
    fn next_attempt_at(&self) -> Option<&str> {
        self.waits
            .iter()
            .filter(|row| row.kind == WaitKind::Poll)
            .filter_map(|row| row.next_attempt_at.as_deref())
            .min()
    }

    /// The lines `rhei runs` prints beneath a run's own: the run's next
    /// attempt when any row is a poll, then one line per row.
    /// §FS-rhei-run-headless.6.3
    pub(crate) fn listing_lines(&self) -> Vec<String> {
        let next = self.next_attempt_at().map(|at| format!("next attempt {at}"));
        next.into_iter().chain(self.waits.iter().map(WaitRow::listing_line)).collect()
    }
}

/// Read what the run is doing from the same plan reading that decides whether
/// it sleeps, dispatches, or parks on a gate; `busy` is the caller's own
/// answer that a ticket is ready or executing, which forces `active`.
///
/// The rows are the direct sources the idle-blocker walk reaches, so a ticket
/// that waits on another's gate or poll names no row of its own, and the
/// precedence of §FS-rhei-run.5.1.1 decides what is a gate or a poll at all.
/// `waiting` also needs the deliberate-wait judgment and no provider hold:
/// a provider park is not classified here. §FS-rhei-run-headless.2.1
// §FS-rhei-run-headless.2.2 §FS-rhei-run.5.1
fn observe_run_activity(
    rhei: &rhei_core::ast::Rhei,
    machines: &rhei_validator::MachineSet,
    scope: &RheiScope,
    spawns: &SpawnSiteRoots<'_>,
    busy: bool,
) -> RunActivity {
    let mut scan = IdleBlockerScan::new(rhei, machines, spawns);
    let tasks = scan.tasks.clone();
    let in_scope = |task: &rhei_core::ast::Task| task_in_rhei_scope(scope, &task.id.to_string());
    let open: Vec<&rhei_core::ast::Task> = tasks
        .iter()
        .copied()
        .filter(|task| in_scope(task))
        .filter(|task| !is_terminal_state(task.state.as_str(), machines.for_task(&task.id)))
        .collect();
    // Every open ticket is walked, so every source any of them reaches is recorded.
    let classified: Vec<bool> = open.iter().map(|task| scan.classify(task).is_some()).collect();
    let sources = std::mem::take(&mut scan.sources);
    let provider = sources.values().any(|blocker| {
        matches!(blocker, rhei_tui::IdleBlocker::ProviderLimit | rhei_tui::IdleBlocker::ProviderUnavailable)
    });
    // Plan order; an out-of-scope poll cannot promise this run a retry. §FS-rhei-panta.6.1
    let waits = tasks
        .iter()
        .filter_map(|task| {
            let kind = match sources.get(&task.id)? {
                rhei_tui::IdleBlocker::Gate => WaitKind::Gate,
                rhei_tui::IdleBlocker::Poll if in_scope(task) => WaitKind::Poll,
                _ => return None,
            };
            Some(wait_row(rhei, machines, task, kind))
        })
        .collect();
    let waiting = !open.is_empty()
        && classified.iter().all(|answered| *answered)
        && !provider
        && remaining_work_is_only_gating_or_poll_blocked(rhei, machines, scope, spawns);
    let phase = if busy {
        Some(RunPhase::Active)
    } else if waiting {
        Some(RunPhase::Waiting)
    } else {
        None
    };
    let activity_observed_at = phase.map(|_| epoch_rfc3339(spawns.read_at));
    RunActivity { phase, activity_observed_at, waits }
}

/// One row: the declared label of a poll, and its persisted
/// `pollNextAttemptAt` — never `now + interval`. §FS-rhei-run-headless.2.2
fn wait_row(
    rhei: &rhei_core::ast::Rhei,
    machines: &rhei_validator::MachineSet,
    task: &rhei_core::ast::Task,
    kind: WaitKind,
) -> WaitRow {
    let machine = machines.for_task(&task.id);
    let state = normalized_state_name(task.state.as_str(), machine);
    let (waiting_on, next_attempt_at) = match kind {
        WaitKind::Gate => (None, None),
        WaitKind::Poll => (
            machine.states.get(&state).and_then(|def| def.waiting_on_person()).map(str::to_string),
            poll_next_attempt_at(rhei.metadata.as_ref(), &task.id, &state).map(epoch_rfc3339),
        ),
    };
    WaitRow { task_id: task.id.to_string(), state, kind, waiting_on, next_attempt_at }
}

/// The activity this process last published, with the run it was published
/// for, so an unchanged reading rewrites nothing.
static PUBLISHED_ACTIVITY: Mutex<Option<(String, RunActivity)>> = Mutex::new(None);

/// Whether two readings say the same thing: the observation instant is not
/// part of the answer, so it alone never forces a rewrite.
fn same_activity(left: &RunActivity, right: &RunActivity) -> bool {
    left.phase == right.phase && left.waits == right.waits
}

/// Observe the run's activity and, when it changed, rewrite both copies of the
/// descriptor this process published. A process that published none — a dry
/// run — has nothing to rewrite. Called before the run sleeps or parks on a
/// gate, and before it dispatches. §FS-rhei-run-headless.2.1 §FS-rhei-run.5.1
fn publish_run_activity(
    sink: &Arc<dyn rhei_tui::EventSink>,
    rhei: &rhei_core::ast::Rhei,
    machines: &rhei_validator::MachineSet,
    scope: &RheiScope,
    spawns: &SpawnSiteRoots<'_>,
    busy: bool,
) {
    let Some(run_id) = current_run_id() else {
        return;
    };
    let activity = observe_run_activity(rhei, machines, scope, spawns, busy);
    let mut published = PUBLISHED_ACTIVITY.lock().unwrap_or_else(|poison| poison.into_inner());
    if published.as_ref().is_some_and(|(id, last)| *id == run_id && same_activity(last, &activity)) {
        return;
    }
    if let Err(warning) = rewrite_published_activity(&activity) {
        emit_run_message(sink, rhei_tui::MessageLevel::Warn, warning);
    }
    *published = Some((run_id, activity));
}

/// Rewrite the activity into `runtime/run.json` and the registry entry, each
/// only while it still names this run, and never over a terminal stamp.
/// Best-effort as publication is: a failed write is the warning returned, and
/// the run goes on. §FS-rhei-run-headless.2.1 §FS-rhei-run-headless.2
fn rewrite_published_activity(activity: &RunActivity) -> Result<(), String> {
    let slot = published_slot().lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(published) = slot.as_ref() else {
        return Ok(());
    };
    let Some(mut descriptor) = read_descriptor(&published.path) else {
        return Ok(());
    };
    if descriptor.id != published.id
        || descriptor.pid != published.pid
        || descriptor.status.is_terminal()
    {
        return Ok(());
    }
    descriptor.activity = activity.clone();
    let failed = |path: &Path, err: std::io::Error| {
        format!("warning: could not publish the run's activity at {}: {err}", path.display())
    };
    write_descriptor(&published.path, &descriptor).map_err(|err| failed(&published.path, err))?;
    let Some(registry) = run_registry_path(&published.id) else {
        return Ok(());
    };
    let Some(existing) = read_descriptor(&registry) else {
        return Ok(());
    };
    if existing.pid != published.pid || existing.workspace != published.workspace {
        return Ok(());
    }
    write_descriptor(&registry, &descriptor).map_err(|err| failed(&registry, err))
}

/// A registry entry's activity, replaced by the workspace descriptor's when
/// that descriptor names the same run: the registry copy may be older, and an
/// older copy must never win. §FS-rhei-run-headless.2.1
fn with_workspace_activity(mut entry: RunDescriptor) -> RunDescriptor {
    if let Some(current) = read_descriptor(&run_descriptor_path(&entry.workspace)) {
        if current.id == entry.id && current.pid == entry.pid {
            entry.activity = current.activity;
        }
    }
    entry
}

/// Print a live run's activity lines beneath its own. §FS-rhei-run-headless.6.3
fn print_run_activity(run: &RunDescriptor) {
    for line in run.activity.listing_lines() {
        println!("      {line}");
    }
}
