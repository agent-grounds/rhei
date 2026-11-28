// What a refusal offers for an id typed where a plan or project goes, answered
// once for every subcommand that takes that positional.
//
// Its own part because the answer depends on two things the resolver does not
// hold: which subcommand printed the refusal, read from its clap definition so
// that no flag it lacks can be named, and whether the token is a rhei id of the
// enclosing project.

// §AR-source-file-size.3 §FS-rhei-errors.1.2.1.1

/// [`Cli::try_parse`], keeping the names of the subcommands it matched
/// (`["list"]`, `["budget", "show"]`) so a refusal can ask the definition what
/// that subcommand takes. §FS-rhei-errors.1.2.1.1
fn parse_cli() -> Result<(Cli, Vec<String>), clap::Error> {
    use clap::FromArgMatches;
    let mut matches = cli_command().try_get_matches()?;
    let mut invoked = Vec::new();
    let mut level = matches.subcommand();
    while let Some((name, sub)) = level {
        invoked.push(name.to_string());
        level = sub.subcommand();
    }
    let cli =
        Cli::from_arg_matches_mut(&mut matches).map_err(|err| err.format(&mut cli_command()))?;
    Ok((cli, invoked))
}

/// What the invoked subcommand takes, as its definition declares it.
struct PlanSlotSubcommand {
    /// `rhei <name>…`, as invoked.
    line: String,
    rhei: bool,
    task: bool,
    machine: bool,
}

impl PlanSlotSubcommand {
    /// `None` where the subcommand is unknown, as on a `Cli` built in-process: the
    /// refusal then names the path form only. §FS-rhei-errors.1.2.1.1
    fn of(invoked: &[String]) -> Option<Self> {
        if invoked.is_empty() {
            return None;
        }
        let root = cli_command();
        let mut command = &root;
        for name in invoked {
            command = command.find_subcommand(name)?;
        }
        let takes = |long: &str| command.get_arguments().any(|arg| arg.get_long() == Some(long));
        Some(Self {
            line: format!("rhei {}", invoked.join(" ")),
            rhei: takes("rhei"),
            task: takes("task"),
            machine: takes("state-machine"),
        })
    }

    /// The `--state-machine` the command was given, where this subcommand takes
    /// one after its name. §FS-rhei-errors.1.2.1
    fn machine_argument(&self) -> String {
        if self.machine {
            help_machine_argument()
        } else {
            String::new()
        }
    }
}

/// A rhei of the enclosing project whose id is the token.
struct ProjectRhei {
    /// The rhei's entry: its `.rhei.md` file or its workspace directory.
    entry: PathBuf,
    /// The project, where the omitted target resolves to something narrower (a
    /// member rhei), so `--rhei` must name the project to reach a sibling.
    project_if_narrowed: Option<PathBuf>,
}

/// The rhei of the project the omitted-target walk finds whose id is `id`. Any
/// failure on the way is `None`: the refusal being built is the one that matters.
/// §FS-rhei-errors.1.2.1.1 §FS-rhei-panta.6
fn project_rhei_named(id: &str) -> Option<ProjectRhei> {
    let root = discover_help_target_silently(None)?;
    let (project, narrowed) = match workspace::panta_project_dir(&root) {
        Some(project) => (project, false),
        None => (workspace::panta_member(&root)?.0, true),
    };
    let entry = workspace::discover_rhei_entries(&project)
        .ok()?
        .into_iter()
        .find(|entry| workspace::rhei_id_for_path(entry).ok().as_deref() == Some(id))?;
    Some(ProjectRhei { entry, project_if_narrowed: narrowed.then_some(project) })
}

/// `path` as one shell word that resolves from the directory the command ran in:
/// relative where it can be, absolute for a detached run. §FS-rhei-errors.1.2.1.1
fn spelled_from_cwd(path: &Path) -> String {
    let relative = std::env::current_dir().ok().and_then(|cwd| {
        cwd.ancestors().enumerate().find_map(|(up, ancestor)| {
            let rest = path.strip_prefix(ancestor).ok()?;
            let mut relative: PathBuf = std::iter::repeat_n("..", up).collect();
            if !rest.as_os_str().is_empty() {
                relative.push(rest);
            }
            Some(if relative.as_os_str().is_empty() { PathBuf::from(".") } else { relative })
        })
    });
    let path = relative.as_deref().unwrap_or(path);
    match current_help_target() {
        Some(holder) => holder.spelled(path),
        None => shell_word(path),
    }
}

/// The refusal for an id-shaped token that names no path, offering what this
/// subcommand accepts for what the token is. §FS-rhei-errors.1.2.1.1
fn id_in_plan_slot_refusal(token: &Path) -> Report {
    let id = token.display().to_string();
    let subcommand =
        current_help_target().and_then(|holder| PlanSlotSubcommand::of(&holder.invoked));
    if let Some(rhei) = project_rhei_named(&id) {
        let path = spelled_from_cwd(&rhei.entry);
        return match subcommand {
            Some(sub) if sub.rhei => {
                let project = rhei
                    .project_if_narrowed
                    .map(|project| format!(" {}", spelled_from_cwd(&project)))
                    .unwrap_or_default();
                miette!(
                    help = "this argument takes a plan or project path, not a rhei id.",
                    "'{id}' is not a path; it is the id of a rhei in this project. Select it with \
                     `{}{project} --rhei {id}{}`.",
                    sub.line,
                    sub.machine_argument()
                )
            }
            Some(sub) => miette!(
                help = "this argument takes a plan or project path, not a rhei id.",
                "'{id}' is not a path; it is the id of a rhei in this project. Pass its path: \
                 `{} {path}{}`.",
                sub.line,
                sub.machine_argument()
            ),
            None => miette!(
                help = "this argument takes a plan or project path, not a rhei id.",
                "'{id}' is not a path; it is the id of a rhei in this project. Pass its path \
                 instead: {path}"
            ),
        };
    }
    if let Some(sub) = subcommand.filter(|sub| sub.task) {
        return miette!(
            help = "this argument takes a plan or project path, not a ticket id.",
            "'{id}' is not a path. This argument takes a plan or project; select a ticket with \
             `{} --task {id}{}` and let the plan resolve on its own.",
            sub.line,
            sub.machine_argument()
        );
    }
    miette!(
        help = "pass a `.rhei.md` file or a workspace directory, or omit the argument to use the \
                enclosing project.",
        "'{id}' is not a path. This argument takes a plan or project, not an id."
    )
}
