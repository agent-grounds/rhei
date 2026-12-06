// Which lines of one section are its guarded fields, read the way the plan's
// parser reads them, and what it makes of them: the heading's depth, kind and
// id, the State, the Prior ids and the Assignee, and the result links beside.
//
// Its own part because this is the one reading of a section's metadata the
// check and the restore share, kept beside the parser's rule rather than
// beside either of them.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite.2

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
    /// The ids every Prior line names together, sorted: a repeated one is kept,
    /// as the parser keeps it, and their order is none of the comparison.
    prior: Vec<&'a str>,
    assignee: Option<&'a str>,
}

impl<'a> SectionFields<'a> {
    fn read(lines: &[&'a str]) -> Self {
        // §FS-rhei-supervisor-rewrite.2: every entry, as the parser keeps every one.
        let mut prior: Vec<&str> = field_lines(lines, GuardedLine::Prior)
            .into_iter()
            .flat_map(|line| field_value(line, GuardedLine::Prior).split(','))
            .filter_map(|item| item.split_whitespace().last())
            .collect();
        prior.sort_unstable();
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
/// §FS-rhei-supervisor-rewrite.4
fn heading_fields(heading: &str) -> Option<(usize, String, &str)> {
    let heading = rhei_core::node_heading::read_node_heading(heading)?;
    Some((usize::from(heading.level), heading.kind.to_ascii_lowercase(), heading.id))
}

/// The result-link lines of a section, as written. §FS-rhei-complete.3
fn result_links<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let read = structure_lines(lines);
    lines.iter().zip(read).filter(|(_, (line, s))| *s && is_result_link(line)).map(|(raw, _)| *raw).collect()
}
