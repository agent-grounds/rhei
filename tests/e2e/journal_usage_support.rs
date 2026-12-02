//! Reading the `usage` lines of `runtime/transitions.log` the way a reader of
//! the journal does: by splitting columns, never by knowing what the run did.
//! §FS-rhei-run-tui.1.7

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// One `usage` line of the journal, split into the fields
/// §FS-rhei-run-tui.1.7 names, with the whole line kept for messages.
#[derive(Debug, Clone)]
pub struct JournalUsageLine {
    pub line: String,
    pub task: String,
    pub invocation: String,
    pub agent: String,
    pub cost: String,
    pub coverage: String,
}

impl JournalUsageLine {
    /// The numeric `cost=` in integer micro-units, or `None` for `unpriced`,
    /// which is never a zero. A figure without exactly six decimals is not the
    /// journal's format, and fails the test rather than being read loosely.
    pub fn cost_micro(&self) -> Option<u64> {
        if self.cost == "unpriced" {
            return None;
        }
        let (whole, fraction) = self
            .cost
            .split_once('.')
            .unwrap_or_else(|| panic!("cost= has no decimals: {:?}", self.line));
        assert!(
            fraction.len() == 6 && fraction.bytes().all(|b| b.is_ascii_digit()),
            "cost= carries six decimals: {:?}",
            self.line
        );
        let whole: u64 =
            whole.parse().unwrap_or_else(|_| panic!("cost= is a number: {:?}", self.line));
        let fraction: u64 = fraction.parse().expect("six digits parse");
        Some(whole * 1_000_000 + fraction)
    }
}

/// Every `usage` line the workspace's journal holds, in the order written.
///
/// Columns 1–3 are separated by two spaces and the event column reads `usage`;
/// column 4 is `invocation=`, `agent=`, `cost=` and `coverage=` joined by
/// single spaces, in that order. A line that is not shaped so fails here.
pub fn journal_usage_lines(root: &Path) -> Vec<JournalUsageLine> {
    let path = root.join("runtime/transitions.log");
    let text =
        fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    text.lines()
        .filter(|line| line.split("  ").nth(2) == Some("usage"))
        .map(|line| {
            let columns: Vec<&str> = line.split("  ").collect();
            assert_eq!(columns.len(), 4, "a usage line has four columns: {line:?}");
            let fields: Vec<(&str, &str)> = columns[3]
                .split(' ')
                .map(|field| {
                    field.split_once('=').unwrap_or_else(|| panic!("{field:?} in {line:?}"))
                })
                .collect();
            let keys: Vec<&str> = fields.iter().map(|(key, _)| *key).collect();
            assert_eq!(
                keys,
                ["invocation", "agent", "cost", "coverage"],
                "column 4 of a usage line: {line:?}"
            );
            JournalUsageLine {
                line: line.to_string(),
                task: columns[1].to_string(),
                invocation: fields[0].1.to_string(),
                agent: fields[1].1.to_string(),
                cost: fields[2].1.to_string(),
                coverage: fields[3].1.to_string(),
            }
        })
        .collect()
}

/// The invocations that have more than one `usage` line, with how many each
/// has — empty when the journal counts every invocation once.
pub fn repeated_invocations(lines: &[JournalUsageLine]) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for line in lines {
        *counts.entry(line.invocation.clone()).or_default() += 1;
    }
    counts.retain(|_, count| *count > 1);
    counts
}
