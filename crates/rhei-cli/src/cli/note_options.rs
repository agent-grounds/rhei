// `rhei note`'s flags, beside the command they belong to rather than in the
// declaration file every other verb shares.
//
// Its own part for the reason `new_options.rs` is: the declaration file is at
// its size bound, and a verb's flag set is the one thing about it that reads
// better next to what consumes it.

// §AR-source-file-size.3 §FS-rhei-note.1

/// The three exclusive forms of one slot, plus who is spending it.
///
/// The group is `required` and `multiple(false)`, so "exactly one of the text,
/// `--restate` and `--strike`" is clap's own usage error with clap's own exit
/// code rather than a check inside the command. §FS-rhei-note.1 §FS-rhei-note.5
#[derive(Args, Debug)]
#[command(group(
    clap::ArgGroup::new("note_form").required(true).multiple(false)
        .args(["text", "restate", "strike"])
))]
struct NoteOptions {
    /// The fact to leave for later tickets, at most 3 lines
    #[arg(value_name = "TEXT")]
    text: Option<String>,
    /// Make the named entry the newest, instead of leaving one of your own; an
    /// arm's entry is named `<TASK_ID>@<IDENTITY>`
    #[arg(
        long,
        value_name = "TASK_ID",
        value_parser = note_entry_target,
        add = ArgValueCompleter::new(complete_task_id)
    )]
    restate: Option<String>,
    /// Take the named entry out of composition, instead of leaving one; an arm's
    /// entry is named `<TASK_ID>@<IDENTITY>`
    #[arg(
        long,
        value_name = "TASK_ID",
        value_parser = note_entry_target,
        add = ArgValueCompleter::new(complete_task_id)
    )]
    strike: Option<String>,
    /// Name the writing task; defaults to `RHEI_TASK_ID` where rhei sets it
    #[arg(long, value_name = "ID", add = ArgValueCompleter::new(complete_task_id))]
    task: Option<String>,
    /// Name the fan-out arm writing, so the entry fills that arm's own slot
    #[arg(long, value_name = "IDENTITY", value_parser = note_arm_identity)]
    arm: Option<String>,
}

/// `--arm`'s value, refused unless it is one id-shaped token: non-empty, with no
/// whitespace, `@` or `]`, so `<task-id>@<identity>` stays one word in the
/// record's bracket. Clap's value parser, so a bad one is usage, exit `2`.
// §FS-rhei-note.1 §FS-rhei-note.5.2
fn note_arm_identity(raw: &str) -> Result<String, String> {
    if !note_token_part(raw) || raw.contains('@') {
        return Err("an arm identity is one token, with no whitespace, `@` or `]`".to_string());
    }
    Ok(raw.to_string())
}

/// `--restate` / `--strike`'s value, trimmed as `--task`'s is, then refused
/// unless the record's bracket can carry it back: `<task-id>` or
/// `<task-id>@<identity>`, each part as `--arm`'s rule reads one, which does not
/// trim. A target the plan cannot place still passes and is carried through as
/// written; only one the fold would skip is usage, exit `2`.
// §FS-rhei-note.1 §FS-rhei-note.5.2
fn note_entry_target(raw: &str) -> Result<String, String> {
    let target = raw.trim();
    let (task, identity) = note_writer_parts(target);
    if !std::iter::once(task).chain(identity).all(note_token_part) {
        return Err("an entry is one token, `<task-id>` or `<task-id>@<identity>`, with no \
                    empty part, whitespace or `]`"
            .to_string());
    }
    Ok(target.to_string())
}

/// One part of a writer token as the record's bracket carries it back: something,
/// with no whitespace and no `]`, since `parse_note_item` splits the bracket on
/// the one and ends it at the other. The rule `--arm` and the entry targets
/// share. §FS-rhei-note.3.2
fn note_token_part(part: &str) -> bool {
    !part.is_empty() && !part.contains(|c: char| c.is_whitespace() || c == ']')
}
