//! Shared line recognition for node headings: the parser, the tokenizer, the
//! writers and the supervisor check all split a plan at the lines this reads.
//! §FS-rhei-plan-language.2.4 §FS-rhei-supervisor-rewrite.4

use regex::Regex;
use std::sync::OnceLock;

/// The borrowed parts of a node heading, without changing its authored spelling.
/// Document roles, frontmatter, fences and structure constraints are checked by
/// the caller. §FS-rhei-plan-language.2.4
#[derive(Debug, Clone, Copy)]
pub struct NodeHeading<'a> {
    /// The number of hashes (H3 through H6).
    pub level: u8,
    /// The authored kind, before structure validation or case folding.
    pub kind: &'a str,
    /// The dotted path of numeric or identifier segments.
    pub id: &'a str,
    /// The title after the colon's whitespace separator.
    pub title: &'a str,
}

/// Read a physical line using the parser's node-heading grammar: trim surrounding
/// Unicode whitespace and accept Unicode whitespace separators, retaining the
/// kind, id, title and depth rules. Context is the caller's responsibility.
/// §FS-rhei-plan-language.2.4
pub fn read_node_heading(line: &str) -> Option<NodeHeading<'_>> {
    static HEADING: OnceLock<Regex> = OnceLock::new();
    let heading = HEADING.get_or_init(|| {
        let segment = r#"(?:[A-Za-z][A-Za-z0-9_-]*|0|[1-9][0-9]*)"#;
        let id = format!(r#"{segment}(?:\.{segment})*"#);
        Regex::new(&format!(r#"^(#{{3,6}})\s+([A-Za-z][A-Za-z0-9_-]*)\s+({id}):\s+(.*)$"#))
            .expect("node heading regex compiles")
    });
    let captures = heading.captures(line.trim())?;
    Some(NodeHeading {
        level: captures.get(1)?.as_str().len() as u8,
        kind: captures.get(2)?.as_str(),
        id: captures.get(3)?.as_str(),
        title: captures.get(4)?.as_str(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(line: &str) -> Option<(u8, &str, &str, &str)> {
        read_node_heading(line)
            .map(|heading| (heading.level, heading.kind, heading.id, heading.title))
    }

    #[test]
    fn a_heading_is_read_whatever_whitespace_surrounds_or_separates_it() {
        for line in [
            "#### Task 1.3: Re-review",
            "  #### Task 1.3: Re-review",
            "####\tTask 1.3: Re-review",
            "#### Task\t1.3: Re-review",
            "####  Task  1.3:  Re-review\r",
        ] {
            assert_eq!(parts(line), Some((4, "Task", "1.3", "Re-review")), "{line:?}");
        }
    }

    #[test]
    fn a_line_that_is_no_node_heading_is_none() {
        for line in [
            "## Tasks",
            "####### Task 1: Too deep",
            "#### Task 1.3:",
            "#### Task 01: Leading zero",
            "#### Task 1 extra: Two words",
            "####Task 1: No space",
            "Text #### Task 1: inline",
        ] {
            assert_eq!(parts(line), None, "{line:?}");
        }
    }
}
