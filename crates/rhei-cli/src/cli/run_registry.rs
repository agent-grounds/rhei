// The machine-wide registry of runs: `$XDG_STATE_HOME/rhei/runs/<id>.json`.
//
// Entries exist to map a bare id to a workspace; the workspace's own
// descriptor is the authoritative copy. An entry outlives its run, because the
// question `rhei attach <id>` answers after a run ends — "how did it go?" — is
// the one most worth answering.

// §FS-rhei-run-headless.2 §FS-rhei-run-headless.3 §FS-rhei-run-headless.6

/// How many ended runs the registry keeps. Retention is what makes a run id
/// resolvable after the fact; a cap is what keeps that from becoming an
/// unbounded directory on a machine that runs a plan every minute.
// §FS-rhei-run-headless.2
const RETAINED_ENDED_RUNS: usize = 100;

/// The machine-wide registry directory of runs.
/// `$XDG_STATE_HOME/rhei/runs`, falling back to `~/.local/state/rhei/runs`.
// §FS-rhei-run-headless.2
pub(crate) fn run_registry_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
    Some(base.join("rhei").join("runs"))
}

pub(crate) fn run_registry_path(id: &str) -> Option<PathBuf> {
    Some(run_registry_dir()?.join(format!("{id}.json")))
}

/// Make the id of a run the launcher is about to print resolve, by writing
/// the descriptor it just read to the registry itself, before the child's own
/// write may have landed. An entry already there is the child's and is left
/// exactly as it is. One attempt, never a wait. §FS-rhei-run-headless.1.1
///
/// The body goes to a temp name only this process uses — not the child's
/// `<id>.json.tmp`, and not ending in `.json`, which the registry reads as an
/// entry — and is hard-linked into place, which refuses rather than replaces.
/// On failure the error names the state directory tried and why it failed.
pub(crate) fn publish_registry_entry_once(descriptor: &RunDescriptor) -> Result<(), String> {
    publish_registry_entry_with(descriptor, |temp, entry| fs::hard_link(temp, entry), |mut file, body| {
        file.write_all(body)
    })
}

/// [`publish_registry_entry_once`] with the link and the fallback's write
/// passed in, so a test can refuse the link the way a state home without hard
/// links does (vfat, exFAT, a link-less FUSE mount), or fail the write partway
/// the way a full one does.
///
/// An entry the child already wrote is met by `AlreadyExists`, from the link
/// or from the fallback's `create_new`, so it is never an error; the link's
/// only spares an open that would refuse the same way, which is why no test
/// tells the two apart. No other failed step is followed by a look at the
/// entry: an open that finds one refuses with `AlreadyExists` first, and a
/// rename landing after such a look would race it all the same. The launcher
/// never takes a file it wrote for the child's entry, so it fails, and the
/// warning fires, only when it found no entry for this run standing.
/// §FS-rhei-run-headless.1.1
///
/// A link refused for any reason but `AlreadyExists` falls back to writing
/// the body straight to the entry with `create_new`, which also refuses
/// rather than replaces. That write is not atomic: a reader that catches it
/// mid-flight sees an unreadable entry, which the sweep never prunes
/// (§FS-rhei-run-headless.3), and the write either completes or is removed.
/// When it fails, what stands is kept only if it reads as this run — the
/// child's, renamed over the launcher's file; anything else is the launcher's
/// own torn file and is removed. A child rename that lands between that read
/// and the removal is removed with it, and the warning is then true: the
/// child's terminal rewrite only replaces an entry that is still there.
fn publish_registry_entry_with(
    descriptor: &RunDescriptor,
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    write: impl FnOnce(fs::File, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let Some(dir) = run_registry_dir() else {
        return Err("neither XDG_STATE_HOME nor HOME is set".to_owned());
    };
    let failed = |err: &dyn std::fmt::Display| Err(format!("could not write it under {}: {err}", dir.display()));
    let entry = dir.join(format!("{}.json", descriptor.id));
    let body = match serde_json::to_string_pretty(descriptor) {
        Ok(body) => format!("{body}\n"),
        Err(err) => return failed(&err),
    };
    if let Err(err) = fs::create_dir_all(&dir) {
        return failed(&err);
    }
    let temp = dir.join(format!(".{}.launcher-{}.tmp", descriptor.id, std::process::id()));
    let linked = fs::write(&temp, &body).and_then(|()| link(&temp, &entry));
    let _ = fs::remove_file(&temp);
    let refused = match linked {
        Ok(()) => return Ok(()),
        // The child got there first; its entry stands. §FS-rhei-run-headless.1.1
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(err) => err,
    };
    let file = match fs::OpenOptions::new().write(true).create_new(true).open(&entry) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(err) => return failed(&format!("{refused}; then {err}")),
    };
    let Err(err) = write(file, body.as_bytes()) else {
        return Ok(());
    };
    // Only a whole entry for this run resolves; a torn one is ours. §FS-rhei-run-headless.1.1
    if read_descriptor(&entry).is_some_and(|stands| stands.id == descriptor.id) {
        return Ok(());
    }
    let _ = fs::remove_file(&entry);
    failed(&format!("{refused}; then {err}"))
}

/// What the launcher tells the operator about an id it printed that will not
/// resolve: that it will not, why, and how to reach the run instead. The
/// child's own warning lands in `runtime/run.log`, which nobody is reading yet.
// §FS-rhei-run-headless.2
pub(crate) fn unregistered_run_warning(descriptor: &RunDescriptor, why: &str) -> String {
    format!(
        "warning: run {} has no registry entry, so its id will not resolve from another \
         directory.\n  {why}\n  reach it by path instead: rhei attach {}",
        descriptor.id,
        shell_quote(&descriptor.workspace.display().to_string())
    )
}

/// A registry entry the sweep could not decide about — an unreadable workspace,
/// a lock it could not probe, an entry a newer `rhei` wrote in a shape this
/// build does not understand.
// §FS-rhei-run-headless.3
pub(crate) struct UndecidedRun {
    pub(crate) path: PathBuf,
    pub(crate) descriptor: Option<RunDescriptor>,
    pub(crate) reason: String,
}

impl UndecidedRun {
    pub(crate) fn summary_line(&self) -> String {
        match &self.descriptor {
            Some(descriptor) => descriptor.summary_line(),
            None => format!("(unreadable entry)  {}", self.path.display()),
        }
    }
}

/// What one pass over the registry found.
#[derive(Default)]
pub(crate) struct RegistrySweep {
    pub(crate) live: Vec<RunDescriptor>,
    /// Runs that are over but whose workspace still names them.
    pub(crate) ended: Vec<RunDescriptor>,
    pub(crate) undecided: Vec<UndecidedRun>,
    /// Retain sorted root access through listing or reference resolution. §FS-rhei-panta.6.6
    root_guards: Vec<rhei_core::root_access::RootAccessGuard>,
    // §FS-rhei-errors.6
    access_error: Option<Box<miette::MietteDiagnostic>>,
}

impl RegistrySweep {
    /// A pending root is a refusal, never an empty or partial listing. §FS-rhei-recover.4
    fn ensure_access(&self) -> MietteResult<()> {
        match &self.access_error {
            // §FS-rhei-errors.6
            Some(error) => Err(Report::new(error.as_ref().clone())),
            None => Ok(()),
        }
    }

    /// Every entry this pass could not call finished: the live runs first, then
    /// the ones whose liveness it could not decide.
    ///
    /// An undecided entry is not an ended entry, and the commands that act on a
    /// run — `attach`, `stop` — must be able to reach it. An entry too damaged
    /// to parse has no descriptor and so cannot be named here at all.
    // §FS-rhei-run-headless.3
    pub(crate) fn not_known_to_have_ended(&self) -> Vec<&RunDescriptor> {
        self.live
            .iter()
            .chain(self.undecided.iter().filter_map(|entry| entry.descriptor.as_ref()))
            .collect()
    }
}

/// Read every registry entry and classify it, pruning only what is provably
/// gone.
///
/// Pruning here rather than in a separate sweep is deliberate: the listing is
/// the only thing that reliably runs. But it is *destructive*, and an entry is
/// removed only when the workspace no longer names it. Anything unreadable is
/// kept and reported, because an unreadable file says nothing about the
/// process it describes.
// §FS-rhei-run-headless.3 §FS-rhei-run-headless.6
pub(crate) fn sweep_run_registry() -> RegistrySweep {
    classify_run_registry(Pruning::Prune, RunReadAccess::Guarded)
}

/// The same classification with nothing removed.
///
/// Shell completion reads the registry on a tab keypress, and a keypress must
/// not unlink a file: the operator did not ask for anything to happen yet, and
/// `rhei runs` — which the operator *did* ask for — prunes the same entries a
/// moment later anyway.
// §FS-rhei-run-headless.3
pub(crate) fn read_run_registry() -> RegistrySweep {
    classify_run_registry(Pruning::Keep, RunReadAccess::Guarded)
}

/// Whether a classification pass is allowed to remove what it finds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pruning {
    Prune,
    Keep,
}

/// Discover registry identities before reading any execution-root data. §FS-rhei-panta.6.6
fn classify_run_registry(pruning: Pruning, mode: RunReadAccess) -> RegistrySweep {
    let mut sweep = RegistrySweep::default();
    let Some(dir) = run_registry_dir() else {
        return sweep;
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return sweep;
    };
    let mut descriptors = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let descriptor = match read_descriptor_result(&path) {
            DescriptorRead::Loaded(descriptor) => *descriptor,
            // Raced with another sweep's prune; nothing to report.
            DescriptorRead::Missing => continue,
            // An entry a newer `rhei` wrote, or one this process could not
            // read. Deleting it would let an older binary destroy a newer
            // one's registry.
            DescriptorRead::Unreadable(why) => {
                sweep.undecided.push(UndecidedRun {
                    path,
                    descriptor: None,
                    reason: format!("the entry itself could not be read: {why}"),
                });
                continue;
            }
        };
        descriptors.push((path, descriptor));
    }
    classify_registry_roots(descriptors, sweep, pruning, mode)
}

/// Multi-root registry reads retain one sorted guard set, including during pruning. §FS-rhei-recover.4
fn classify_registry_roots(
    descriptors: Vec<(PathBuf, RunDescriptor)>,
    mut sweep: RegistrySweep,
    pruning: Pruning,
    mode: RunReadAccess,
) -> RegistrySweep {
    let access = match registry_root_access(&descriptors, &mut sweep.root_guards, mode) {
        Ok(access) => access,
        Err(error) => {
            sweep.undecided.clear();
            sweep.access_error = Some(error);
            return sweep;
        }
    };
    for ((path, descriptor), access) in descriptors.into_iter().zip(access) {
        // Registry-only unknowns never inspect the workspace or enter pruning. §FS-rhei-run-headless.3
        if let Err(reason) = access {
            sweep.undecided.push(UndecidedRun { path, descriptor: Some(descriptor), reason });
            continue;
        }
        match descriptor.liveness() {
            // The workspace copy's activity is the newer. §FS-rhei-run-headless.2.1
            Liveness::Live => sweep.live.push(with_workspace_activity(descriptor)),
            Liveness::Ended => sweep.ended.push(descriptor),
            Liveness::Gone => {
                if pruning == Pruning::Prune {
                    let _ = fs::remove_file(&path);
                }
            }
            Liveness::Unknown(reason) => {
                sweep.undecided.push(UndecidedRun {
                    path,
                    descriptor: Some(descriptor),
                    reason,
                });
            }
        }
    }
    newest_first(&mut sweep.live);
    newest_first(&mut sweep.ended);
    cap_ended_entries(&mut sweep.ended, pruning);
    sweep
}

fn newest_first(runs: &mut [RunDescriptor]) {
    runs.sort_by(|a, b| b.started_at.cmp(&a.started_at).then_with(|| a.id.cmp(&b.id)));
}

/// Drop the oldest ended entries past the retention cap. Sorted newest first
/// already, so the tail is exactly what goes.
fn cap_ended_entries(ended: &mut Vec<RunDescriptor>, pruning: Pruning) {
    if ended.len() <= RETAINED_ENDED_RUNS {
        return;
    }
    for descriptor in ended.drain(RETAINED_ENDED_RUNS..) {
        let Some(path) = run_registry_path(&descriptor.id) else {
            continue;
        };
        if pruning == Pruning::Keep {
            continue;
        }
        // Re-read before removing: an entry file whose name and contents
        // disagree must not take a different run's pointer down with it.
        if read_descriptor(&path)
            .is_some_and(|entry| entry.id == descriptor.id && entry.pid == descriptor.pid)
        {
            let _ = fs::remove_file(path);
        }
    }
}

/// Resolve a run reference: an exact id, a unique id prefix, a path, or — with
/// no reference at all — the enclosing workspace's run.
///
/// Two tiers, and the split is *not* live-versus-ended: it is **not known to
/// have ended** versus ended. An entry whose liveness could not be decided is
/// resolvable, because the run it names may well be working right now — and a
/// reference that stops resolving the moment a lock file becomes unreadable
/// takes `attach` and `stop` away exactly when they are needed. Within the
/// first tier a decidedly live run still wins an exact tie.
///
/// Ended entries come last because they accumulate: a prefix that resolves
/// today would otherwise start reporting "matches 4 runs" tomorrow, for runs
/// the operator has forgotten.
// §FS-rhei-run-headless.3
pub(crate) fn resolve_run(reference: Option<&str>) -> MietteResult<RunDescriptor> {
    resolve_run_with_access(reference, RunReadAccess::Guarded)
}

/// Keep registry-first access, id/path precedence and descriptor routing identical
/// for stop and its non-mutating advice. §FS-rhei-errors.1.2 §FS-rhei-transition-cmd.3.4
fn resolve_run_with_access(reference: Option<&str>, mode: RunReadAccess) -> MietteResult<RunDescriptor> {
    let Some(reference) = reference else {
        return descriptor_for_path_with_access(Path::new("."), mode);
    };

    let pruning = if mode == RunReadAccess::Guarded { Pruning::Prune } else { Pruning::Keep };
    let sweep = classify_run_registry(pruning, mode);
    sweep.ensure_access()?;
    let current = sweep.not_known_to_have_ended();
    if let Some(exact) = current.iter().find(|run| run.id == reference) {
        return Ok((*exact).clone());
    }

    // A path is checked before a prefix so a directory named like an id — or an
    // id-shaped plan stem — resolves to the thing the operator can see.
    let as_path = Path::new(reference);
    if as_path.exists() {
        return descriptor_for_path_with_access(as_path, mode);
    }

    match prefix_matches(&current, reference).as_slice() {
        [] => {}
        [only] => return Ok((*only).clone()),
        ambiguous => return Err(ambiguous_reference(reference, ambiguous, "runs")),
    }

    let ended = sweep.ended.iter().collect::<Vec<_>>();
    if let Some(exact) = ended.iter().find(|run| run.id == reference) {
        return Ok((*exact).clone());
    }
    match prefix_matches(&ended, reference).as_slice() {
        [] => {}
        [only] => return Ok((*only).clone()),
        ambiguous => return Err(ambiguous_reference(reference, ambiguous, "runs that have ended")),
    }

    // Not "no *live* run": an ended run resolves too, so pointing only at the
    // live listing points away from the answer. §FS-rhei-run-headless.2
    Err(miette!(
        help = "`rhei runs` lists what is live; a run that has ended resolves by its own id \
                until it falls out of the 100 the registry keeps",
        "no run matches '{reference}'"
    ))
}

fn prefix_matches<'a>(runs: &[&'a RunDescriptor], reference: &str) -> Vec<&'a RunDescriptor> {
    runs.iter().copied().filter(|run| run.id.starts_with(reference)).collect()
}

/// How many candidates an ambiguous reference lists before it summarizes.
/// A hundred retained entries share prefixes freely, and 203 lines of
/// miette-wrapped output is not an answer to "which one did you mean?".
// §FS-rhei-run-headless.3
const LISTED_AMBIGUOUS_MATCHES: usize = 10;

fn ambiguous_reference(
    reference: &str,
    matches: &[&RunDescriptor],
    what: &str,
) -> miette::Report {
    let mut listed = matches
        .iter()
        .take(LISTED_AMBIGUOUS_MATCHES)
        .map(|run| run.summary_line())
        .collect::<Vec<_>>();
    if let Some(rest) = matches.len().checked_sub(LISTED_AMBIGUOUS_MATCHES).filter(|n| *n > 0) {
        listed.push(format!("... and {rest} more"));
    }
    miette!(
        help = "name one of these runs in full",
        "'{reference}' matches {} {what}:\n  {}",
        matches.len(),
        listed.join("\n  ")
    )
}

/// The descriptor a plan path or workspace directory points at. A Panta member
/// names its project's run, just as it does when starting one. §FS-rhei-run-headless.3
fn descriptor_for_path_with_access(path: &Path, mode: RunReadAccess) -> MietteResult<RunDescriptor> {
    let workspace = run_workspace_for_path(path);
    // Retain exclusion while resolving the authoritative descriptor. §FS-rhei-recover.4

    // §FS-rhei-errors.6
    let _root_guards = mode.for_input(&workspace).map_err(|err| root_access_report(&workspace, err))?;
    let descriptor_path = run_descriptor_path(&workspace);
    read_descriptor(&descriptor_path).ok_or_else(|| {
        miette!(
            help = format!(
                "start one with `rhei run --headless {}`, or list live runs with `rhei runs`",
                shell_quote(&path.display().to_string())
            ),
            "no run has been recorded for {} (looked for {})",
            workspace.display(),
            descriptor_path.display()
        )
    })
}

/// The workspace a stop/attach path resolves to, also used by read-only stop advice.
/// §FS-rhei-run-headless.3 §FS-rhei-transition-cmd.3.4
fn run_workspace_for_path(path: &Path) -> PathBuf {
    workspace::panta_member(path)
        .map(|(project, _)| project)
        .unwrap_or_else(|| execution_workspace_root(&normalize_workspace_input(path)))
}
