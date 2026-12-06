// What a supervising attempt may not change in its subtree, as text: the
// verdicts and ledger text kept when the attempt spawns, the sections its
// region splits into, the guarded lines of each, the moves the ledgers
// recorded, and which sections differ in what a supervisor may not change.
//
// Its own part because these are facts about one region's text and the
// ledgers beside it, with no knowledge of locks, records or the operator; the
// restore beside it writes each section's text back, and the put-back writes
// the file, the record and the warning.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite

/// What a supervising attempt's check compares against, kept with its region
/// snapshot from spawn for the life of the slot. §FS-rhei-supervisor-rewrite.3
#[derive(Clone, Debug)]
struct SupervisorBaseline {
    /// What stands in front of a file-local id in a qualified one: `ss.` for `ss.1`.
    prefix: String,
    /// The descendants judged untouched when the attempt spawned, by qualified id.
    untouched: BTreeSet<String>,
    /// Each transition ledger and its text at spawn. §FS-rhei-supervisor-rewrite.6
    ledgers: Vec<(PathBuf, String)>,
    /// The machine the descendants' states are named in.
    machine: rhei_validator::StateMachine,
}

/// Judge every descendant of `task` and keep each ledger's text, when an
/// attempt of a supervising state spawns under `rhei run`; `None` for any other
/// worker, and outside `rhei run`, where nothing is checked.
// §FS-rhei-supervisor-rewrite.3 §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervisor-rewrite.14
fn supervisor_spawn_baseline(
    loaded: &LoadedPlan,
    input: &Path,
    machine: &rhei_validator::StateMachine,
    task: &rhei_core::ast::Task,
) -> Option<SupervisorBaseline> {
    if !worker_regions().armed || !task_is_supervising(task, machine) {
        return None;
    }
    let id = task.id.to_string();
    let route = loaded.task_route(&id, input);
    let prefix = id.strip_suffix(route.local_id.as_str())?.to_string();
    let mut untouched = BTreeSet::new();
    let mut pending: Vec<&rhei_core::ast::Task> = task.children.iter().collect();
    while let Some(descendant) = pending.pop() {
        pending.extend(descendant.children.iter());
        let id = descendant.id.to_string();
        // The one reader `rhei remove` asks, so the two cannot disagree; a terminal
        // step is never untouched, so its evidence is not read. §FS-rhei-supervisor-rewrite.3
        let terminal = is_terminal_state(descendant.state.as_str(), machine);
        if !terminal && ticket_untouched(loaded, input, &id, machine) {
            untouched.insert(id);
        }
    }
    let project = execution_workspace_root(input);
    let mut roots = vec![route.execution_root];
    if canonical_or_self(&roots[0]) != canonical_or_self(&project) {
        roots.push(project);
    }
    let ledgers = roots
        .into_iter()
        .map(|root| {
            let ledger = root.join("runtime").join("state-transitions.log");
            let text = fs::read_to_string(&ledger).unwrap_or_default();
            (ledger, text)
        })
        .collect();
    Some(SupervisorBaseline { prefix, untouched, ledgers, machine: machine.clone() })
}

/// One node heading and the lines under it, up to the next node heading at any
/// depth or the end of the text. §FS-rhei-supervisor-rewrite.4
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlanSection<'a> {
    /// The id the heading declares, as the file writes it.
    id: &'a str,
    depth: usize,
    /// Byte offset of the heading line in the text it was split from.
    start: usize,
    text: &'a str,
}

/// Every section of `text`, its node headings found as the region reader finds
/// them: one quoted in a fence or a frontmatter value is none.
// §FS-rhei-supervisor-rewrite.4 §FS-rhei-plan-language.2.1
fn plan_sections(
    text: &str,
    mut in_code: rhei_core::header::DocumentFence,
) -> Vec<PlanSection<'_>> {
    let mut starts: Vec<(usize, usize, &str)> = Vec::new();
    for (offset, line) in region_lines_with_offsets(text) {
        if let Some((depth, id)) = node_heading_outside_code(line, &mut in_code) {
            starts.push((offset, depth, id));
        }
    }
    let ends = starts.iter().skip(1).map(|next| next.0).chain(std::iter::once(text.len()));
    starts
        .iter()
        .zip(ends)
        .map(|(&(start, depth, id), end)| PlanSection { id, depth, start, text: &text[start..end] })
        .collect()
}

/// A supervisor's region in one text: its own section, every descendant's, and
/// the byte span they cover together. §FS-rhei-supervisor-rewrite.4
struct RegionSections<'a> {
    start: usize,
    end: usize,
    own: PlanSection<'a>,
    descendants: Vec<PlanSection<'a>>,
}

/// The region of the task whose file-local id is `local_id`, found by that id:
/// up to the next node heading at its depth or shallower. Its own section ends
/// at its first child's heading. §FS-rhei-supervisor-rewrite.4 §FS-rhei-run.3.7.1
fn region_sections<'a>(
    text: &'a str,
    in_code: rhei_core::header::DocumentFence,
    local_id: &str,
) -> Option<RegionSections<'a>> {
    let sections = plan_sections(text, in_code);
    let at = sections.iter().position(|section| section.id == local_id)?;
    let own = sections[at];
    let descendants: Vec<PlanSection<'a>> =
        sections[at + 1..].iter().take_while(|section| section.depth > own.depth).copied().collect();
    let last = descendants.last().unwrap_or(&own);
    Some(RegionSections { start: own.start, end: last.start + last.text.len(), own, descendants })
}

/// A guarded line, in the order a warning names them. §FS-rhei-supervisor-rewrite.2
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum GuardedLine {
    Heading,
    State,
    Prior,
    Assignee,
}

impl GuardedLine {
    const FIELDS: [GuardedLine; 3] = [GuardedLine::State, GuardedLine::Prior, GuardedLine::Assignee];

    fn prefix(self) -> &'static str {
        match self {
            GuardedLine::Heading => "",
            GuardedLine::State => "**State:**",
            GuardedLine::Prior => "**Prior:**",
            GuardedLine::Assignee => "**Assignee:**",
        }
    }

    /// How a warning names it. §FS-rhei-supervisor-rewrite.10
    fn name(self) -> &'static str {
        match self {
            GuardedLine::Heading => "heading",
            field => field.prefix(),
        }
    }
}

/// `raw` without its line ending, which a comparison ignores. §REQ-cross-platform.9
fn bare(raw: &str) -> &str {
    raw.trim_end_matches(['\n', '\r'])
}

/// Each line of a section with whether it reads as structure rather than fenced
/// content. A fence cannot span two tasks, so a section is read from its first
/// line. §FS-rhei-plan-language.2.1
fn structure_lines<'a>(lines: &[&'a str]) -> Vec<(&'a str, bool)> {
    let mut fence = rhei_core::header::DocumentFence::body();
    lines.iter().map(|raw| (bare(raw), outside_fence(&mut fence, bare(raw)))).collect()
}

/// Whether the parser reads `line` as `field`: matched once its surrounding
/// whitespace is removed, as it reads every metadata line. §FS-rhei-supervisor-rewrite.2
fn reads_as(line: &str, field: GuardedLine) -> bool {
    line.trim().starts_with(field.prefix())
}

/// The index of every line of a section's `lines` the parser reads as `field`:
/// below the heading and outside a fence, however many. §FS-rhei-supervisor-rewrite.2
fn field_indices<S: AsRef<str>>(lines: &[S], field: GuardedLine) -> Vec<usize> {
    let raw: Vec<&str> = lines.iter().map(AsRef::as_ref).collect();
    let read = structure_lines(&raw);
    (1..read.len()).filter(|&at| read[at].1 && reads_as(read[at].0, field)).collect()
}

/// The lines the parser reads as `field`, as written, without their endings.
fn field_lines<'a>(lines: &[&'a str], field: GuardedLine) -> Vec<&'a str> {
    field_indices(lines, field).into_iter().map(|at| bare(lines[at])).collect()
}

/// What the parser reads of `field` on one of its lines.
fn field_value(line: &str, field: GuardedLine) -> &str {
    line.trim()[field.prefix().len()..].trim()
}

/// The state a section's last State line names, as the parser unescapes it.
fn state_of<'a>(lines: &[&'a str]) -> Option<&'a str> {
    let state = field_value(field_lines(lines, GuardedLine::State).pop()?, GuardedLine::State);
    Some(state.strip_prefix('`').and_then(|inner| inner.strip_suffix('`')).unwrap_or(state))
}

/// A section's guarded fields as the parser reads them, which is how they are
/// compared. §FS-rhei-supervisor-rewrite.2
#[derive(Debug, PartialEq, Eq)]
struct SectionFields<'a> {
    /// Depth, node kind and id.
    heading: Option<(usize, String, &'a str)>,
    state: Option<&'a str>,
    /// The ids every Prior line names together.
    prior: BTreeSet<&'a str>,
    assignee: Option<&'a str>,
}

impl<'a> SectionFields<'a> {
    fn read(lines: &[&'a str]) -> Self {
        let prior = field_lines(lines, GuardedLine::Prior)
            .into_iter()
            .flat_map(|line| field_value(line, GuardedLine::Prior).split(','))
            .filter_map(|item| item.split_whitespace().last())
            .collect();
        let assignee = field_lines(lines, GuardedLine::Assignee).pop();
        SectionFields {
            heading: heading_fields(lines[0]),
            state: state_of(lines),
            prior,
            assignee: assignee.map(|line| field_value(line, GuardedLine::Assignee)),
        }
    }
}

/// The heading up to its title, as written. §FS-rhei-supervisor-rewrite.2
fn heading_key(heading: &str) -> &str {
    let heading = bare(heading);
    heading.find(':').map_or(heading, |colon| &heading[..=colon])
}

/// The heading up to its title as the parser reads it: depth, node kind and id.
fn heading_fields(heading: &str) -> Option<(usize, String, &str)> {
    let (depth, id) = node_heading(bare(heading))?;
    let kind = heading_key(heading)[depth..].split_whitespace().next()?;
    Some((depth, kind.to_ascii_lowercase(), id))
}

/// The result-link lines of a section, as written. §FS-rhei-complete.3
fn result_links<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let read = structure_lines(lines);
    lines.iter().zip(read).filter(|(_, (line, s))| *s && is_result_link(line)).map(|(raw, _)| *raw).collect()
}

/// What the attempt's recorded moves say about one descendant. §FS-rhei-supervisor-rewrite.6
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RecordedMoves {
    /// The state the last row moved it to, as the ledger writes it.
    last: String,
    /// Whether any row moved it to a terminal state.
    terminal: bool,
}

/// The rows a ledger gained after `at_spawn`, by ticket; `None` once it no
/// longer starts with that text, or what follows does not parse.
// §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervisor-rewrite.6.1
fn moves_after(
    at_spawn: &str,
    now: &str,
    machine: &rhei_validator::StateMachine,
    moves: &mut BTreeMap<String, RecordedMoves>,
) -> Option<()> {
    let rows = now.strip_prefix(at_spawn)?;
    for movement in rhei_core::transition_history::parse(rows).ok()? {
        let entry = moves.entry(movement.task_id).or_default();
        entry.terminal |= is_terminal_state(&movement.to, machine);
        entry.last = movement.to;
    }
    Some(())
}

/// The attempt's recorded moves across every ledger kept at spawn; `None` when
/// one was rewritten during the visit. §FS-rhei-supervisor-rewrite.6.1
fn attempt_moves(baseline: &SupervisorBaseline) -> Option<BTreeMap<String, RecordedMoves>> {
    let mut moves = BTreeMap::new();
    for (ledger, at_spawn) in &baseline.ledgers {
        let now = match fs::read_to_string(ledger) {
            Ok(now) => now,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(_) => return None,
        };
        moves_after(at_spawn, &now, &baseline.machine, &mut moves)?;
    }
    Some(moves)
}

/// How one descendant's runtime lines are judged. §FS-rhei-supervisor-rewrite.6
struct Allowance<'a> {
    /// What the attempt recorded for it, if anything.
    recorded: Option<&'a RecordedMoves>,
    /// A ledger was rewritten, so no State, result or Assignee line is put back.
    rewritten: bool,
    machine: &'a rhei_validator::StateMachine,
}

impl Allowance<'_> {
    fn terminal(&self) -> bool {
        self.recorded.is_some_and(|recorded| recorded.terminal)
    }

    /// Whether the state read `now` is what the recorded moves, or else the
    /// snapshot, say; by name, so a visit suffix is no difference.
    fn state_holds(&self, then: Option<&str>, now: Option<&str>) -> bool {
        let expected = self.recorded.map(|recorded| recorded.last.as_str()).or(then);
        let name = |state: &str| normalized_state_name(state, self.machine);
        self.rewritten
            || match (expected, now) {
                (Some(expected), Some(now)) => name(expected) == name(now),
                (None, None) => true,
                _ => false,
            }
    }

    /// The State lines a put-back writes: the recorded state, else the snapshot's.
    fn state_lines(&self, then: &[&str]) -> Vec<String> {
        match self.recorded {
            Some(recorded) => vec![format!("{} {}", GuardedLine::State.prefix(), recorded.last)],
            None => lines_of(then, GuardedLine::State),
        }
    }

    /// The only Assignee difference allowed is the drop a recorded terminal move makes.
    fn assignee_holds(&self, then: Option<&str>, now: Option<&str>) -> bool {
        self.rewritten || then == now || (now.is_none() && self.terminal())
    }
}

/// What was put back of one descendant, as a warning item says it. §FS-rhei-supervisor-rewrite.10
#[derive(Clone, Debug, PartialEq, Eq)]
enum PutBackKind {
    History,
    Deleted,
    Lines(Vec<GuardedLine>),
}

impl PutBackKind {
    fn item(&self, task: &str) -> String {
        match self {
            PutBackKind::History => format!("Task {task}, which has history"),
            PutBackKind::Deleted => format!("Task {task}, which was deleted or renumbered"),
            PutBackKind::Lines(lines) => {
                let names: Vec<&str> = lines.iter().map(|line| line.name()).collect();
                let listed = match names.split_last() {
                    Some((last, [])) => last.to_string(),
                    Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                    None => String::new(),
                };
                let plural = if names.len() > 1 { "s" } else { "" };
                format!("Task {task}'s {listed} line{plural}")
            }
        }
    }
}

/// What the check decided about a region. §FS-rhei-supervisor-rewrite.8
#[derive(Debug, Default, PartialEq, Eq)]
struct RegionVerdict {
    /// The region's text with what differs put back; `None` when nothing does.
    put_back: Option<String>,
    /// One item per descendant with something put back, in plan order.
    items: Vec<String>,
    /// Byte offset, in `put_back`, of the first such descendant's heading.
    first: usize,
    /// A ledger was rewritten and a State, result or Assignee line differs from
    /// spawn, which was therefore left as it is. §FS-rhei-supervisor-rewrite.6.1
    ledger_rewritten: bool,
}

/// The verdict on a region and where the region lies in the text judged.
struct RegionJudgement {
    start: usize,
    end: usize,
    verdict: RegionVerdict,
}

/// Compare the region `current` holds now with `snapshot`, its text at spawn,
/// descendant by descendant, matched by id; `moves` is `None` when a ledger was
/// rewritten. `None` when the region cannot be found in either.
// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.5 §FS-rhei-supervisor-rewrite.8
fn judge_region(
    baseline: &SupervisorBaseline,
    moves: Option<&BTreeMap<String, RecordedMoves>>,
    snapshot: &RegionSnapshot,
    local_id: &str,
    current: &str,
) -> Option<RegionJudgement> {
    use rhei_core::header::DocumentFence;
    // A region holds no frontmatter: it starts at a node heading.
    let then = region_sections(&snapshot.text, DocumentFence::body(), local_id)?;
    let now = region_sections(current, DocumentFence::of_role(snapshot.role, current), local_id)?;
    let present: BTreeSet<&str> = now.descendants.iter().map(|section| section.id).collect();
    let at_spawn: BTreeMap<&str, &PlanSection> =
        then.descendants.iter().map(|section| (section.id, section)).collect();
    let allowance = |id: &str| Allowance {
        recorded: moves.and_then(|moves| moves.get(&format!("{}{id}", baseline.prefix))),
        rewritten: moves.is_none(),
        machine: &baseline.machine,
    };
    // A deleted section returns in front of the first heading that followed it
    // at spawn and is still here, else at the region's end. §FS-rhei-supervisor-rewrite.8
    let mut returning: BTreeMap<&str, Vec<&PlanSection>> = BTreeMap::new();
    let mut at_end = Vec::new();
    for (at, section) in then.descendants.iter().enumerate().filter(|(_, s)| !present.contains(s.id)) {
        match then.descendants[at + 1..].iter().find(|next| present.contains(next.id)) {
            Some(next) => returning.entry(next.id).or_default().push(section),
            None => at_end.push(section),
        }
    }
    let deleted = |section: &PlanSection| -> (String, Option<PutBackKind>) {
        (restored_deleted(section, &allowance(section.id)), Some(PutBackKind::Deleted))
    };
    let mut pieces: Vec<(&str, String, Option<PutBackKind>)> = vec![(now.own.id, now.own.text.into(), None)];
    let mut ledger_rewritten = false;
    for section in &now.descendants {
        for gone in returning.get(section.id).into_iter().flatten() {
            let (text, kind) = deleted(gone);
            pieces.push((gone.id, text, kind));
        }
        let Some(then) = at_spawn.get(section.id) else {
            // Appended during the attempt: nothing to compare. §FS-rhei-supervisor-rewrite.4
            pieces.push((section.id, section.text.into(), None));
            continue;
        };
        let untouched = baseline.untouched.contains(&format!("{}{}", baseline.prefix, section.id));
        let judged = judge_descendant(then, section, untouched, &allowance(section.id));
        ledger_rewritten |= judged.2;
        pieces.push((section.id, judged.0, judged.1));
    }
    for gone in at_end {
        let (text, kind) = deleted(gone);
        pieces.push((gone.id, text, kind));
    }
    let mut verdict = RegionVerdict { ledger_rewritten, ..RegionVerdict::default() };
    if pieces.iter().any(|(_, _, kind)| kind.is_some()) {
        let mut region = String::new();
        for (id, text, kind) in pieces {
            if !region.is_empty() && !region.ends_with('\n') {
                region.push('\n');
            }
            if let Some(kind) = kind {
                if verdict.items.is_empty() {
                    verdict.first = region.len();
                }
                verdict.items.push(kind.item(&format!("{}{id}", baseline.prefix)));
            }
            region.push_str(&text);
        }
        verdict.put_back = Some(region);
    }
    Some(RegionJudgement { start: now.start, end: now.end, verdict })
}

/// One descendant still in the plan: its text as it should stand, what was put
/// back, and whether a rewritten ledger left one of its runtime lines changed.
// §FS-rhei-supervisor-rewrite.5 §FS-rhei-supervisor-rewrite.6
fn judge_descendant(
    then: &PlanSection,
    now: &PlanSection,
    untouched: bool,
    allowance: &Allowance,
) -> (String, Option<PutBackKind>, bool) {
    let before: Vec<&str> = then.text.split_inclusive('\n').collect();
    let after: Vec<&str> = now.text.split_inclusive('\n').collect();
    let (spawned, left) = (SectionFields::read(&before), SectionFields::read(&after));
    let runtime_changed = spawned.state != left.state
        || spawned.assignee != left.assignee
        || result_links(&before) != result_links(&after);
    let unput = allowance.rewritten && runtime_changed;
    if untouched {
        let mut changed = Vec::new();
        if spawned.heading != left.heading {
            changed.push(GuardedLine::Heading);
        }
        if !allowance.state_holds(spawned.state, left.state) {
            changed.push(GuardedLine::State);
        }
        if spawned.prior != left.prior {
            changed.push(GuardedLine::Prior);
        }
        if !allowance.assignee_holds(spawned.assignee, left.assignee) {
            changed.push(GuardedLine::Assignee);
        }
        if changed.is_empty() {
            return (now.text.into(), None, unput);
        }
        let restored = restored_lines(&before, &after, &changed, allowance);
        return (restored, Some(PutBackKind::Lines(changed)), unput);
    }
    let results = allowance.rewritten || allowance.terminal();
    let dropped = allowance.rewritten || (allowance.terminal() && left.assignee.is_none());
    let differs = !allowance.state_holds(spawned.state, left.state)
        || comparable(&before, results, dropped) != comparable(&after, results, dropped);
    if !differs {
        return (now.text.into(), None, unput);
    }
    (restored_whole(&before, &after, allowance), Some(PutBackKind::History), unput)
}

/// A section's lines as a whole-section comparison reads them: without line
/// endings or the values of its State lines, which are judged by name, and,
/// where a recorded move or a rewritten ledger allows them to differ, without
/// its result links or its claim, blank runs read as one.
// §FS-rhei-supervisor-rewrite.5 §FS-rhei-supervisor-rewrite.6
fn comparable<'a>(lines: &[&'a str], results: bool, claim: bool) -> Vec<&'a str> {
    let mut kept: Vec<&str> = Vec::new();
    for (at, (line, structure)) in structure_lines(lines).into_iter().enumerate() {
        let field = |field: GuardedLine| at > 0 && structure && reads_as(line, field);
        if field(GuardedLine::State) {
            // Where a State line stands and how many there are is still text.
            let prefix = GuardedLine::State.prefix();
            kept.push(&line[..line.find(prefix).map_or(0, |at| at + prefix.len())]);
            continue;
        }
        let blank_run = line.trim().is_empty() && kept.last().is_some_and(|l| l.trim().is_empty());
        if (results && structure && is_result_link(line))
            || (claim && field(GuardedLine::Assignee))
            || ((results || claim) && blank_run)
        {
            continue;
        }
        kept.push(line);
    }
    while (results || claim) && kept.last().is_some_and(|line| line.trim().is_empty()) {
        kept.pop();
    }
    kept
}
