#[derive(Debug, Clone)]
struct AgentCheckoutRoot {
    path: PathBuf,
    worktree_root: Option<PathBuf>,
}

#[derive(Debug, serde::Deserialize)]
struct TaskWorktreeRef {
    path: PathBuf,
}

fn resolve_agent_checkout_root(
    rhei_root: &Path,
    task_id: &str,
) -> MietteResult<AgentCheckoutRoot> {
    // §FS-rhei-agents.4: agent cwd prefers task worktree, then repo root, then invocation cwd.
    if let Some(worktree_root) = read_task_worktree_root(rhei_root, task_id)? {
        return Ok(AgentCheckoutRoot { path: worktree_root.clone(), worktree_root: Some(worktree_root) });
    }

    if let Some(git_root) = git_toplevel(rhei_root) {
        return Ok(AgentCheckoutRoot { path: git_root, worktree_root: None });
    }

    let cwd = std::env::current_dir()
        .map_err(|err| miette!(
            help = cwd_help(),
            "failed to determine current working directory: {err}"
        ))?;
    Ok(AgentCheckoutRoot { path: cwd, worktree_root: None })
}

/// Whether the checkout root and the artifact root are one directory — the
/// question §FS-rhei-agents.4.1's table asks before it decides whether a path
/// renders relative or absolute.
///
/// It has to be asked of the directories, not of their spellings, because the
/// two arrive spelled differently by construction: the checkout root comes
/// back from `git rev-parse` already resolved, while the artifact root keeps
/// whatever the caller typed. On macOS `/var/…` and `/private/var/…` are one
/// directory; on Windows a short name and its long form are; and answering
/// "different" for either renders every path in the prompt the long way for a
/// worker whose working directory is that very root.
// §FS-rhei-agents.4.1
fn roots_are_one_directory(checkout_root: &Path, artifact_root: &Path) -> bool {
    checkout_root == artifact_root
        || canonical_spelling(checkout_root)
            .zip(canonical_spelling(artifact_root))
            .is_some_and(|(checkout, artifact)| checkout == artifact)
}

fn task_worktree_ref_path(rhei_root: &Path, task_id: &str) -> PathBuf {
    rhei_root.join("runtime").join("worktree-refs").join(format!("{task_id}.yaml"))
}

fn read_task_worktree_root(rhei_root: &Path, task_id: &str) -> MietteResult<Option<PathBuf>> {
    let ref_path = task_worktree_ref_path(rhei_root, task_id);
    if !ref_path.exists() {
        return Ok(None);
    }

    let raw = fs::read_to_string(&ref_path).map_err(|err| {
        file_io_report(&ref_path, "failed to read task worktree reference", err)
    })?;
    let parsed: TaskWorktreeRef = serde_yaml::from_str(&raw)
        .map_err(|err| miette!(
            help = worktree_ref_help(),
            "failed to parse task worktree reference '{}': {err}", ref_path.display()
        ))?;

    // §FS-rhei-agents.4: worktree refs must point at absolute git worktree roots.
    if !parsed.path.is_absolute() {
        return Err(miette!(
            help = worktree_ref_help(),
            "task worktree reference '{}' must contain an absolute path",
            ref_path.display()
        ));
    }
    let worktree_root = rhei_core::platform::canonical_path(&parsed.path).map_err(|err| {
        file_io_report(&parsed.path, "failed to resolve task worktree root", err)
    })?;
    if !worktree_root.is_dir() {
        return Err(miette!(
            help = worktree_ref_help(),
            "task worktree reference '{}' points to a non-directory path '{}'",
            ref_path.display(),
            worktree_root.display()
        ));
    }

    let git_root = git_toplevel_required(&worktree_root)?;
    if git_root != worktree_root {
        return Err(miette!(
            help = worktree_ref_help(),
            "task worktree reference '{}' points to '{}', but that path's git root is '{}'",
            ref_path.display(),
            worktree_root.display(),
            git_root.display()
        ));
    }
    Ok(Some(worktree_root))
}

fn git_toplevel(path: &Path) -> Option<PathBuf> {
    git_toplevel_output(path).ok()
}

fn git_toplevel_required(path: &Path) -> MietteResult<PathBuf> {
    git_toplevel_output(path).map_err(|message| {
        miette!(
            help = worktree_ref_help(),
            "task worktree root '{}' is not a valid git worktree: {message}",
            path.display()
        )
    })
}

fn git_toplevel_output(path: &Path) -> Result<PathBuf, String> {
    // §FS-rhei-panta.6.8: git finds no repository above a ceiling either.
    let output = rhei_core::ceiling::bound_git(&mut std::process::Command::new("git"))
        .arg("-C")
        .arg(path)
        .arg("rev-parse")
        .arg("--show-toplevel")
        .output()
        .map_err(|err| err.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("git rev-parse exited with {}", output.status)
        } else {
            stderr
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let root = stdout.trim();
    if root.is_empty() {
        return Err("git rev-parse returned an empty toplevel".to_string());
    }
    rhei_core::platform::canonical_path(Path::new(root)).map_err(|err| err.to_string())
}
