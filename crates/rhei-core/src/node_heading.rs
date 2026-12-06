//! Shared line recognition for node headings. §FS-rhei-plan-language.2.4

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
