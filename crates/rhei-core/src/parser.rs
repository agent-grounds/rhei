//! Recursive-descent parser for Markdown plans.
//!
//! Responsibilities:
//! - Extract the rhei title and pre-Tasks content sections.
//! - Parse YAML frontmatter, including the plan-level `structure` block
//!   (`maxLevels`, `nodeKinds`).
//! - Build the recursive task tree from H3..=H6 node headings, using the
//!   configured `nodeKinds` to accept the leading keyword.
//! - Attach child nodes to parents based on id-segment extension and heading
//!   depth.

mod builder;
mod plan;
mod plan_tooling;
mod recovery;
mod task_file_metadata;
mod task_heading_above_tasks;
mod workspace;

pub use recovery::parse_collect;
pub(crate) use task_file_metadata::metadata_task_id;
pub use workspace::{
    parse_basin_ticket_file, parse_basin_ticket_file_collect, parse_panta_manifest,
    parse_workspace_index, parse_workspace_task_file, parse_workspace_task_file_collect,
    parse_workspace_tasks, parse_workspace_tasks_collect,
    parse_workspace_tasks_collect_with_structure, parse_workspace_tasks_with_structure,
    PantaManifest, WorkspaceIndex, WorkspaceTaskFile,
};

use crate::ast::{
    Metadata, Rhei, Structure, DEFAULT_MAX_LEVELS, DEFAULT_NODE_KIND, MAX_ALLOWED_LEVELS,
};
use serde_yaml::Value as YamlValue;

/// Parse a plan, reporting its first error. Collection alone suppresses errors
/// dependent on already-reported headings. §FS-rhei-errors.1.7
pub fn parse(input: &str) -> Result<Rhei> {
    plan::parse_recovering(input, &[])
}

/// Parser error with a message, an optional line number, and — once the error
/// has crossed a file boundary — the file the line belongs to. Remedy-carrying
/// refusals have a kind for recovery and precise help. §FS-rhei-errors.1.2
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParseError {
    pub message: String,
    pub line: Option<usize>,
    /// The file `line` refers to, set when an error from one document is
    /// re-raised while loading another (a rhei inside a project, a task file
    /// inside a workspace). `None` means the line belongs to the document the
    /// caller passed in. Diagnostics need this to render a code frame: a
    /// message alone strands the reader with no line and no source.
    pub file: Option<std::path::PathBuf>,
    /// Which refusal this is, where a reader needs more than the message: the
    /// CLI picks its help from it and recovery its next step.
    pub kind: ParseErrorKind,
}

/// The refusals a caller tells apart without reading their message. §FS-rhei-errors.1.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParseErrorKind {
    /// Any other refusal: the message and the line say all there is.
    #[default]
    Plain,
    /// Delete the error's line from its source document. §FS-rhei-plan-language.2.2
    RetiredStatesLine,
    /// Task metadata under a task heading that sits before `## Tasks`; the
    /// error's line is the heading's. `tasks_section_follows` says whether a
    /// `## Tasks` comes later, which decides the edit: move the task under
    /// it, or add it above the heading. §FS-rhei-errors.1.7
    TaskHeadingAboveTasks { tasks_section_follows: bool },
}

impl ParseErrorKind {
    /// Whether closing guidance has a precise edit instead of generic advice.
    /// §FS-rhei-errors.1.2
    pub fn has_specific_remedy(self) -> bool {
        match self {
            Self::Plain => false,
            Self::RetiredStatesLine | Self::TaskHeadingAboveTasks { .. } => true,
        }
    }
}

impl ParseError {
    pub fn new<M: Into<String>>(msg: M, line: Option<usize>) -> Self {
        Self { message: msg.into(), line, file: None, kind: ParseErrorKind::Plain }
    }

    /// Attach the source file this error's line belongs to.
    pub fn in_file<P: Into<std::path::PathBuf>>(mut self, path: P) -> Self {
        self.file = Some(path.into());
        self
    }
}

pub type Result<T> = std::result::Result<T, ParseError>;

/// Whether a trimmed line is the retired `**States:**` declaration, which a
/// plan, workspace index or project manifest refuses anywhere outside a fence.
/// §FS-rhei-plan-language.2.2
fn is_retired_states_line(line: &str) -> bool {
    line.starts_with("**States:**")
}

/// The refusal of the retired `**States:**` line: its line number, and the one
/// remedy, which is to delete it. §FS-rhei-plan-language.2.2
fn retired_states_line(line_number: usize) -> ParseError {
    ParseError {
        kind: ParseErrorKind::RetiredStatesLine,
        ..ParseError::new(
            "`**States:**` is no longer part of the plan language — delete this line. A rhei runs \
             under the `states.yaml` in its own directory, else the project's `states.yaml`, else \
             the built-in `rhei` machine; `rhei states` shows which one it resolves.",
            Some(line_number),
        )
    }
}

fn parse_structure(metadata: Option<&Metadata>, start_line: usize) -> Result<Structure> {
    let Some(metadata) = metadata else {
        return Ok(Structure::default());
    };
    let structure_key = YamlValue::String("structure".to_string());
    let Some(block) = metadata.get(&structure_key) else {
        return Ok(Structure::default());
    };
    let mapping = block.as_mapping().ok_or_else(|| {
        ParseError::new("plan frontmatter `structure` must be a mapping", Some(start_line))
    })?;

    let mut max_levels: u8 = DEFAULT_MAX_LEVELS;
    if let Some(v) = mapping.get(YamlValue::String("maxLevels".to_string())) {
        let n = v.as_u64().ok_or_else(|| {
            ParseError::new(
                "plan frontmatter `structure.maxLevels` must be a positive integer",
                Some(start_line),
            )
        })?;
        if n == 0 || n > MAX_ALLOWED_LEVELS as u64 {
            return Err(ParseError::new(
                format!(
                    "plan frontmatter `structure.maxLevels` must be in 1..={}",
                    MAX_ALLOWED_LEVELS
                ),
                Some(start_line),
            ));
        }
        max_levels = n as u8;
    }

    let mut node_kinds: Vec<String> = vec![DEFAULT_NODE_KIND.to_string()];
    if let Some(v) = mapping.get(YamlValue::String("nodeKinds".to_string())) {
        let seq = v.as_sequence().ok_or_else(|| {
            ParseError::new(
                "plan frontmatter `structure.nodeKinds` must be a sequence of strings",
                Some(start_line),
            )
        })?;
        if seq.is_empty() {
            return Err(ParseError::new(
                "plan frontmatter `structure.nodeKinds` must not be empty",
                Some(start_line),
            ));
        }
        let mut out = Vec::with_capacity(seq.len());
        for entry in seq {
            let name = entry.as_str().ok_or_else(|| {
                ParseError::new(
                    "plan frontmatter `structure.nodeKinds` entries must be strings",
                    Some(start_line),
                )
            })?;
            let canonical = name.trim().to_ascii_lowercase();
            if canonical.is_empty() {
                return Err(ParseError::new(
                    "plan frontmatter `structure.nodeKinds` entries must be non-empty",
                    Some(start_line),
                ));
            }
            if canonical == "panta" || canonical == "rhei" {
                return Err(ParseError::new(
                    format!(
                        "`{canonical}` is a reserved node kind and must not appear in `structure.nodeKinds`"
                    ),
                    Some(start_line),
                ));
            }
            if out.iter().any(|k: &String| k == &canonical) {
                return Err(ParseError::new(
                    format!(
                        "plan frontmatter `structure.nodeKinds` contains duplicate entry `{canonical}`"
                    ),
                    Some(start_line),
                ));
            }
            out.push(canonical);
        }
        node_kinds = out;
    }

    Ok(Structure { max_levels, node_kinds })
}

fn parse_frontmatter(lines: &[String], start_line: usize, kind: &str) -> Result<Metadata> {
    if lines.is_empty() || lines.iter().all(|line| line.trim().is_empty()) {
        return Ok(Metadata::new());
    }

    let yaml = lines.join("\n");
    let value: YamlValue = serde_yaml::from_str(&yaml).map_err(|err| {
        ParseError::new(format!("failed to parse {kind} YAML frontmatter: {err}"), Some(start_line))
    })?;

    match value {
        YamlValue::Mapping(mapping) => Ok(mapping),
        _ => Err(ParseError::new(
            format!("{kind} YAML frontmatter must be a mapping"),
            Some(start_line),
        )),
    }
}

fn unescape_state(input: &str) -> String {
    if input.starts_with('`') && input.ends_with('`') && input.len() >= 2 {
        return input[1..input.len() - 1].to_string();
    }
    input.to_string()
}

#[cfg(test)]
mod byte_order_mark_tests;
#[cfg(test)]
mod fence_tests;
#[cfg(test)]
mod manifest_task_metadata_tests;
#[cfg(test)]
mod plan_pre_tasks_metadata_tests;
#[cfg(test)]
mod plan_snapshot_prior_tests;
#[cfg(test)]
mod plan_task_metadata_tests;
#[cfg(test)]
mod plan_task_tooling_ast_tests;
#[cfg(test)]
mod plan_task_tooling_tests;
#[cfg(test)]
mod plan_tasks_section_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod states_line_tests;
#[cfg(test)]
mod workspace_tests;
