// The two sub-sections `## Rhei Commands` gains: the map that makes every
// finished task in the project reachable from any other, and the note that says
// what a trail left behind is worth.
//
// Its own part because these render paths and fixed prose rather than memory:
// nothing here reads a result, a ledger, or the plan tree.

// §AR-source-file-size.3 §FS-rhei-memory.3.4

/// Where the per-rhei artifacts are under any execution root.
// §FS-rhei-memory.3.4
const READING_THE_RHEI_ARTIFACTS: &str = "\
- Under each execution root: `runtime/results/<task-id>.md` (results),
  `runtime/exports/<task-id>/<name>.md` (exports), `runtime/supervise/<task-id>[/<state>].md` (briefs),
  `runtime/state-transitions.log` (order of events)
";

/// Which commands are safe to run while looking for any of it.
// §FS-rhei-memory.3.4
const READING_THE_RHEI_COMMANDS: &str = "\
- Read-only commands, always safe: `rhei list [--rhei <id>] [--terminal] [--has-prior <id>] [--parent <id>]`,
  `rhei render <plan> --format json --pretty`
";

/// What the next agent and the human will see, and what this one may edit.
///
/// It describes artifacts and permitted edits and says nothing about when to
/// stop: completion stays with the completion condition. The note bullet prints
/// the whole command with this task's qualified id, the one the task heading
/// carries, because an agent has no `RHEI_TASK_ID` for the verb to default to
/// (§FS-rhei-agents.4, §FS-rhei-note.1).
// §FS-rhei-memory.3.4 §FS-rhei-agents.3.1
fn render_leaving_a_trail(render_context: &RuntimeTemplateContext<'_>) -> String {
    format!(
        "\
### Leaving a trail

What you write is what the next agent and the human see.
- `runtime/results/<task-id>.md`: the first line is the one-line summary every later Plan History shows; detail below it.
{}
{}
- Write progress as plain paragraphs or lists, never Markdown headings: a heading inside a task body declares a child task, so one such as `#### Notes` breaks the plan; the run reverts your task body to what it was before this attempt and spends the attempt.
",
        trail_edit_bullet(render_context),
        trail_note_bullet(render_context)
    )
}

/// The identity this invocation's result fragment is keyed by, when its state
/// fans out: the one rule that names the fragment, so every line that speaks to
/// an arm names the slot that fragment's identity keys. §FS-rhei-note.2
fn trail_arm_identity(render_context: &RuntimeTemplateContext<'_>) -> Option<String> {
    fanout_result_identity(
        render_context.machine.states.get(render_context.state_name),
        render_context.target,
        render_context.model,
    )
}

/// The note bullet, with the whole command an agent runs. A fanned-out arm is
/// told `--arm` with the identity its result fragment is keyed by, from the one
/// rule that names the fragment, and that the slot is its own; every other
/// state's bullet stays byte for byte. §FS-rhei-memory.3.4 §FS-rhei-note.2
fn trail_note_bullet(render_context: &RuntimeTemplateContext<'_>) -> String {
    let task_id = &render_context.task.id;
    let Some(identity) = trail_arm_identity(render_context) else {
        return format!(
            "- You may leave **one** note for later tickets anywhere in this project: `rhei note --task {task_id} \"<fact>\"`, at most 3 lines, for something the next ticket would otherwise rediscover. A second call replaces it: `runtime/notes.md` keeps every record, and a task's last record there is its live one. Spending it on `--restate <id>` or `--strike <id>` in place of the fact leaves you none of your own. Never edit `runtime/notes.md` by hand."
        );
    };
    format!(
        "- You may leave **one** note for later tickets anywhere in this project: `rhei note --task {task_id} --arm {identity} \"<fact>\"`, at most 3 lines, for something the next ticket would otherwise rediscover. This state fans out, so the slot is this arm's own: every other arm of this task has its own, and no other arm's call replaces yours. A second call by this arm replaces it: `runtime/notes.md` keeps every record, and an arm's last record there is its live one. Spending it on `--restate <id>` or `--strike <id>` in place of the fact leaves you none of your own. Never edit `runtime/notes.md` by hand."
    )
}

/// What this worker may edit in the plan, in one bullet: a supervising attempt
/// `rhei run` checks has its own, which says where its own body ends; every
/// other worker's stays byte for byte. §FS-rhei-memory.3.4 §FS-rhei-supervisor-rewrite.13
fn trail_edit_bullet(render_context: &RuntimeTemplateContext<'_>) -> &'static str {
    if supervisor_rewrite_checked(render_context) {
        return "- You may append progress paragraphs to your own task body \u{2014} files touched, commands run, decisions made \u{2014} and append child tasks under your own task, and rewrite the title and body of a descendant marked `(untouched)`. Your own body ends at your first child's heading: text added at the end of the file lands in the last descendant's section. Do not edit any heading id, `**State:**`, `**Prior:**` or `**Assignee:**` line, or any other task's body: the run puts back such a change, keeps the rest, and spends the attempt.";
    }
    "- You may append progress paragraphs to your own task body \u{2014} files touched, commands run, decisions made \u{2014} and append child tasks under your own task. Do not edit `**State:**` lines or any other task's body."
}

/// `### Reading the rhei` — the map that makes §FS-rhei-memory.1.1 true across
/// rheis: every execution root in the project, named, so the results of a rhei
/// the prompt does not list are one path away.
// §FS-rhei-memory.1.1 §FS-rhei-memory.3.4
fn render_reading_the_rhei(render_context: &RuntimeTemplateContext<'_>) -> String {
    let Some(memory) = render_context.memory else { return String::new() };
    let task_id = render_context.task.id.to_string();
    let rhei_id = owning_rhei_id(render_context);
    let root = rhei_id
        .as_deref()
        .and_then(|id| memory.rhei_roots.get(id))
        .map(PathBuf::as_path)
        .unwrap_or(render_context.workspace_root);
    // The synthetic basin has no authored index, so naming a plan there would
    // name a file nobody can open. §AR-rhei-panta.1
    let plan = rhei_id.as_deref().and_then(|id| memory.rhei_plans.get(id)).map(PathBuf::as_path);
    let task_file = memory
        .task_sources
        .get(&task_id)
        .map(PathBuf::as_path)
        .or(plan)
        .unwrap_or(render_context.plan_path);
    let plan_clause = plan
        .map(|path| format!(" plan `{}`,", memory_path(render_context, path)))
        .unwrap_or_default();
    let mut out = format!(
        "\n### Reading the rhei\n\n\
         - This rhei: `{}` \u{2014}{plan_clause} this task's file `{}`\n\
         - Every rhei in this project and its execution root:\n",
        memory_path(render_context, root),
        memory_path(render_context, task_file),
    );
    for id in &memory.rhei_ids {
        let Some(other) = memory.rhei_roots.get(id) else { continue };
        out.push_str(&format!("  - `{id}` \u{2014} `{}`\n", memory_path(render_context, other)));
    }
    out.push_str(READING_THE_RHEI_ARTIFACTS);
    // The store is the one project-wide path, named before the verb creates it,
    // with the fold rule its raw records need. §FS-rhei-memory.3.4 §FS-rhei-note.3.1
    // A fanned-out arm, told its slot is its own, is told the rule per writer.
    let fold_rule = match trail_arm_identity(render_context) {
        Some(_) => NOTE_FOLD_RULE_PER_WRITER,
        None => NOTE_FOLD_RULE,
    };
    out.push_str(&format!(
        "- Notes left for later tickets: `{}` \u{2014} append-only; {fold_rule}\n",
        memory_path(render_context, &memory.note_store)
    ));
    // Transcripts are the one artifact that does not live per rhei: a run writes
    // them under the root it was started from, the project and not the member.
    // §FS-rhei-memory.3.4 §FS-rhei-agents.8
    out.push_str(&format!(
        "- Agent transcripts: `{}`\n",
        memory_path(render_context, &memory.runtime_dir.join("logs"))
    ));
    out.push_str(READING_THE_RHEI_COMMANDS);
    out
}

/// Both sub-sections, in the order §FS-rhei-memory.3.4 states, appended after
/// the existing authority text and transition list.
// §FS-rhei-memory.3.4
fn render_rhei_navigation(render_context: &RuntimeTemplateContext<'_>) -> String {
    let reading = render_reading_the_rhei(render_context);
    if reading.is_empty() {
        return String::new();
    }
    format!("{reading}\n{}", render_leaving_a_trail(render_context))
}
