// A narrowed reset keeps the evidence store and records what it removed, so
// verify can tell a reset's removal from a loss. §FS-rhei-evidence.10.1

const EVIDENCE_EVENT_SCHEMA: &str = "rhei.evidence.event.v1";

/// The run ids with a directory under `runs/` now, sorted.
fn evidence_run_ids(root: &Path) -> Vec<String> {
    let mut runs: Vec<String> = fs::read_dir(evidence_dir(root).join("runs"))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    runs.sort();
    runs
}

/// Every log path the store's records name, with the keys of the processes
/// whose records name it: a start record's `log_path`, an end record's `log`.
/// A narrowed reset reads it under the writer locks it holds and before it
/// removes anything; a live run's finished records are written once, so no run
/// lock is taken. §FS-rhei-evidence.10.1 §FS-rhei-reset.2.5.5
fn evidence_log_owners(input: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let root = evidence_root_for(input);
    let mut owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for run in evidence_run_ids(&root) {
        let Ok(entries) = fs::read_dir(evidence_dir(&root).join("runs").join(run)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(key) =
                name.strip_suffix(".start.json").or_else(|| name.strip_suffix(".end.json"))
            else {
                continue;
            };
            let Some(record) = fs::read(entry.path())
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            else {
                continue;
            };
            if let Some(log) = record["log_path"].as_str().or_else(|| record["log"]["path"].as_str()) {
                owners.entry(log.to_string()).or_default().insert(key.to_string());
            }
        }
    }
    owners
}

/// The reset event document. Ordering comes from `runs`, never from `at`.
/// §FS-rhei-evidence.10.1
fn reset_event_value(
    event_id: &str,
    rheis: Vec<String>,
    tickets: Vec<String>,
    runs: Vec<String>,
    removed: Vec<String>,
) -> serde_json::Value {
    serde_json::json!({
        "schema": EVIDENCE_EVENT_SCHEMA,
        "event_id": event_id,
        "kind": "reset",
        "at": rhei_tui::format_rfc3339(std::time::SystemTime::now()),
        "rheis": rheis,
        "tickets": tickets,
        "runs": runs,
        "removed": removed,
    })
}

/// Write one reset event into the run root's store, when there is a store to
/// keep; returns its id. `log_owners` is what [`evidence_log_owners`] read
/// before the reset removed anything. §FS-rhei-evidence.10.1
fn write_reset_event(
    loaded: &LoadedPlan,
    input: &Path,
    scope: ResetScope<'_>,
    removed: &[PathBuf],
    log_owners: &BTreeMap<String, BTreeSet<String>>,
) -> Option<String> {
    let root = evidence_root_for(input);
    if !evidence_dir(&root).is_dir() {
        return None;
    }
    // §FS-rhei-evidence.10.1: under `--task`, the tickets it reached and their rheis.
    let mut tickets: Vec<String> =
        loaded.task_roots.keys().filter(|id| scope.contains(id)).cloned().collect();
    tickets.sort();
    let rheis: Vec<String> = scope.rheis().into_iter().flatten().collect();
    // Cleanup paths are cwd-relative, not record keys; resolve their existing
    // ancestor because reset has already removed the leaf. §FS-rhei-evidence.10.1
    let removed: BTreeSet<String> = removed
        .iter()
        .filter_map(|path| std::path::absolute(path).ok().and_then(|path| canonical_spelling(&path)))
        .map(|path| evidence_relative(&root, &path))
        .filter(|path| !Path::new(path).is_absolute())
        .collect();
    // `{path, owner}` for each removed log and each process whose records
    // named it, an optional v1 field. §FS-rhei-evidence.10.1 §FS-rhei-evidence.9.1
    let owners: Vec<serde_json::Value> = removed
        .iter()
        .filter_map(|path| Some((path, log_owners.get(path)?)))
        .flat_map(|(path, keys)| {
            keys.iter().map(move |owner| serde_json::json!({ "path": path, "owner": owner }))
        })
        .collect();
    let event_id = uuid::Uuid::new_v4().to_string();
    let mut event = reset_event_value(
        &event_id,
        rheis,
        tickets,
        evidence_run_ids(&root),
        removed.into_iter().collect(),
    );
    event["owners"] = serde_json::json!(owners);
    let path = evidence_dir(&root).join("events").join(format!("{event_id}.json"));
    match write_evidence_exclusively(&path, &event) {
        Ok(()) => Some(event_id),
        Err(err) => {
            eprintln!("warning: could not write the reset event {}: {err}", path.display());
            None
        }
    }
}
