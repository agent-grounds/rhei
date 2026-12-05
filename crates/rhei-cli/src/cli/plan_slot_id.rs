// What a refusal offers for an id typed where a plan or project goes, answered
// once for every subcommand that takes that positional.
//
// Its own part because the answer depends on two things the resolver does not
// hold: which subcommand printed the refusal, read from its clap definition so
// that no flag it lacks can be named, and whether the token is a rhei id of the
// enclosing project.

// §AR-source-file-size.3 §FS-rhei-errors.1.2.1.1

/// [`Cli::try_parse`], keeping each subcommand it matched (`list`, `budget init`)
/// with the arguments it was given there, so a refusal can ask the definition what
/// that subcommand takes and repeat what the user typed. §FS-rhei-errors.1.2.1.1
fn parse_cli() -> Result<(Cli, Invocation), clap::Error> {
    use clap::FromArgMatches;
    let root = cli_command();
    let mut matches = root.clone().try_get_matches()?;
    let mut invoked = Invocation { before: given_arguments(&root, &matches), ..Invocation::default() };
    let (mut command, mut level) = (&root, matches.subcommand());
    while let Some((name, sub)) = level {
        let Some(found) = command.find_subcommand(name) else { break };
        command = found;
        invoked.levels.push(InvokedLevel { name: name.to_string(), given: given_arguments(command, sub) });
        level = sub.subcommand();
    }
    let cli =
        Cli::from_arg_matches_mut(&mut matches).map_err(|err| err.format(&mut cli_command()))?;
    Ok((cli, invoked))
}

/// Parsed invocation metadata, including arguments before the first subcommand.
/// §FS-rhei-errors.1.2
#[derive(Default)]
struct Invocation {
    before: Vec<GivenArgument>,
    levels: Vec<InvokedLevel>,
}

/// One subcommand of the invocation, with what the command line gave it.
struct InvokedLevel {
    name: String,
    given: Vec<GivenArgument>,
}

/// One argument given on the command line, already spelled as shell words.
struct GivenArgument {
    /// The clap slot, independent of its value or spelling.
    id: String,
    /// Its `--long` name, so a refusal can leave out what it replaces.
    long: Option<String>,
    /// The raw value of a positional, so the token itself can be left out.
    positional: Option<String>,
    /// The raw single value, for context-dependent path spelling.
    value: Option<String>,
    words: Vec<String>,
    /// The parser's order within this command, including repeated occurrences.
    order: usize,
}

/// What `matches` holds from the command line for `command`'s own arguments, in
/// invocation order: a default or an environment value was not typed, and is
/// not repeated. §FS-rhei-errors.1.2.1.1
fn given_arguments(command: &clap::Command, matches: &clap::ArgMatches) -> Vec<GivenArgument> {
    use clap::ArgAction;
    use clap::parser::ValueSource;
    let mut given = Vec::new();
    for arg in command.get_arguments() {
        let id = arg.get_id().as_str();
        if matches.value_source(id) != Some(ValueSource::CommandLine) {
            continue;
        }
        let long = arg.get_long().map(str::to_string);
        let flag = match (arg.get_long(), arg.get_short()) {
            (Some(long), _) => format!("--{long}"),
            (None, Some(short)) => format!("-{short}"),
            (None, None) => String::new(),
        };
        let occurrences: Vec<Vec<String>> = matches
            .get_raw_occurrences(id)
            .map(|occurrences| {
                occurrences
                    .map(|values| values.map(|v| v.to_string_lossy().into_owned()).collect())
                    .collect()
            })
            .unwrap_or_default();
        let mut indices = matches.indices_of(id).into_iter().flatten();
        if arg.is_positional() {
            for value in occurrences.into_iter().flatten() {
                let words = vec![shell_quote(&value)];
                given.push(GivenArgument { id: id.into(), long: None, value: Some(value.clone()), positional: Some(value), words,
                    order: indices.next().unwrap_or(usize::MAX) });
            }
            continue;
        }
        match arg.get_action() {
            action if !action.takes_values() => {
                let count = if matches!(action, ArgAction::Count) { usize::from(matches.get_count(id)) } else { 1 };
                for _ in 0..count {
                    given.push(GivenArgument { id: id.into(), long: long.clone(), positional: None, value: None,
                        words: vec![flag.clone()], order: indices.next().unwrap_or(usize::MAX) });
                }
            }
            _ => {
                for values in &occurrences {
                    let order = indices.next().unwrap_or(usize::MAX);
                    for _ in 1..values.len() { indices.next(); }
                    // A value that reads as a flag is only taken attached to its own.
                    let attached = values.first().is_some_and(|v| v.starts_with('-'));
                    let words = match (attached, values.as_slice()) {
                        (true, [value]) => vec![format!("{flag}={}", shell_quote(value))],
                        _ => std::iter::once(flag.clone())
                            .chain(values.iter().map(|v| shell_quote(v)))
                            .collect(),
                    };
                    given.push(GivenArgument { id: id.into(), long: long.clone(), positional: None,
                        value: values.first().cloned(), words, order });
                }
            }
        }
    }
    given.sort_by_key(|argument| argument.order);
    given
}

/// What the invoked subcommand takes, as its definition declares it.
struct PlanSlotSubcommand {
    /// `rhei <name>…` with every other argument the user gave it, as invoked.
    line: String,
    rhei: bool,
    task: bool,
    machine: bool,
    /// Whether an omitted target is discovered. `reset` never infers one, so its
    /// offer names the project. §FS-rhei-panta.6
    infers_target: bool,
}

impl PlanSlotSubcommand {
    /// `None` where the subcommand is unknown, as on a `Cli` built in-process: the
    /// refusal then names the path form only. §FS-rhei-errors.1.2.1.1
    fn of(invoked: &[InvokedLevel], token: &str) -> Option<Self> {
        if invoked.is_empty() {
            return None;
        }
        let root = cli_command();
        let mut command = &root;
        for level in invoked {
            command = command.find_subcommand(&level.name)?;
        }
        let takes = |long: &str| command.get_arguments().any(|arg| arg.get_long() == Some(long));
        let (rhei, task) = (takes("rhei"), takes("task"));
        Some(Self {
            line: invocation_line(invoked, token),
            rhei,
            task,
            machine: takes("state-machine"),
            // By name, mirroring reset's own no-target refusal in `cli_dispatch.rs`
            // (`Commands::Reset`): the one command §FS-rhei-panta.6 keeps from inferring.
            infers_target: invoked.last().is_none_or(|level| level.name != "reset"),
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

/// The command as invoked, less the token itself and the `--state-machine` the
/// offer passes on last. The user's own `--rhei` and `--task` stay: both repeat,
/// so the one the offer adds composes with them rather than widening past them.
/// What clap required is still there, so the offer runs as printed.
/// §FS-rhei-errors.1.2.1.1
fn invocation_line(invoked: &[InvokedLevel], token: &str) -> String {
    let replaced = |long: &str| long == "state-machine";
    let mut line = String::from("rhei");
    let mut token_left = true;
    for level in invoked {
        line.push(' ');
        line.push_str(&level.name);
        for argument in &level.given {
            if token_left && argument.positional.as_deref() == Some(token) {
                token_left = false;
                continue;
            }
            if argument.long.as_deref().is_some_and(replaced) {
                continue;
            }
            for word in &argument.words {
                line.push(' ');
                line.push_str(word);
            }
        }
    }
    line
}

/// A rhei of the enclosing project whose id is the token.
struct ProjectRhei {
    /// The rhei's entry: its `.rhei.md` file or its workspace directory.
    entry: PathBuf,
    project: EnclosingProject,
}

/// The project the omitted-target walk finds. §FS-rhei-panta.6
struct EnclosingProject {
    dir: PathBuf,
    /// Whether the omitted target resolves to something narrower (a member rhei),
    /// so `--rhei` must name the project to reach a sibling.
    narrowed: bool,
}

impl EnclosingProject {
    fn find() -> Option<Self> {
        let root = discover_help_target_silently(None)?;
        Some(match workspace::panta_project_dir(&root) {
            Some(dir) => Self { dir, narrowed: false },
            None => Self { dir: workspace::panta_member(&root)?.0, narrowed: true },
        })
    }

    /// The project as a leading argument, where `sub` would not reach it on its
    /// own: from inside a member, or on a subcommand that never infers a target.
    fn argument_for(&self, sub: &PlanSlotSubcommand) -> String {
        if self.narrowed || !sub.infers_target {
            format!(" {}", spelled_from_cwd(&self.dir))
        } else {
            String::new()
        }
    }
}

/// The rhei of the project the omitted-target walk finds whose id is `id`. Any
/// failure on the way is `None`: the refusal being built is the one that matters.
/// §FS-rhei-errors.1.2.1.1 §FS-rhei-panta.6
fn project_rhei_named(id: &str) -> Option<ProjectRhei> {
    let project = EnclosingProject::find()?;
    let entry = workspace::discover_rhei_entries(&project.dir)
        .ok()?
        .into_iter()
        .find(|entry| workspace::rhei_id_for_path(entry).ok().as_deref() == Some(id))?;
    Some(ProjectRhei { entry, project })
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
        current_help_target().and_then(|holder| PlanSlotSubcommand::of(&holder.invoked.levels, &id));
    if let Some(rhei) = project_rhei_named(&id) {
        let path = spelled_from_cwd(&rhei.entry);
        return match subcommand {
            Some(sub) if sub.rhei => {
                let project = rhei.project.argument_for(&sub);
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
    // A ticket id resolves through the project the command discovers; only `reset`,
    // which discovers none, is handed that project. §FS-rhei-panta.6
    let ticket_project = |sub: &PlanSlotSubcommand| {
        if sub.infers_target {
            return Some((String::new(), " and let the plan resolve on its own"));
        }
        let project = EnclosingProject::find()?;
        Some((format!(" {}", spelled_from_cwd(&project.dir)), ""))
    };
    if let Some((sub, (project, resolve))) =
        subcommand.filter(|sub| sub.task).and_then(|sub| ticket_project(&sub).map(|p| (sub, p)))
    {
        return miette!(
            help = "this argument takes a plan or project path, not a ticket id.",
            "'{id}' is not a path. This argument takes a plan or project; select a ticket with \
             `{}{project} --task {id}{}`{resolve}.",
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
