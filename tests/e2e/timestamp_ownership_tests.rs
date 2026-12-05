//! Shared timestamp ownership, even when independent copies print equal text.
//! §FS-rhei-run-tui.1.7 §FS-rhei-run-json.2

use super::timestamp_ownership_support::Graph;
use std::path::Path;

#[test]
#[ignore = "red until #805: journal and event JSON share timestamp formatting; implement removes this"]
fn timestamp_surfaces_share_one_formatter() {
    let mut graph = Graph::default();
    graph.load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/rhei-cli/src/rhei_tui/mod.rs"),
        "crate::rhei_tui",
    );
    graph.sharing().unwrap_or_else(|reason| panic!("{reason}"));
}

// Controls pin the assertion's meaning; identical strings cannot masquerade as
// shared ownership, and renaming/reexports/delegation need no changed assertion.
fn fixture(journal: &str, json: &str) -> Graph {
    let mut graph = Graph::default();
    graph.source("crate::rhei_tui::journal", journal);
    graph.source("crate::rhei_tui::event_json", json);
    graph.source("crate::rhei_tui::clock", "fn stamp(at: SystemTime) -> String { String::new() }");
    graph
}

#[test]
fn timestamp_ownership_rejects_equal_output_copies() {
    let graph = fixture(
        "fn emit() { a(now); } fn a(at: SystemTime) -> String { String::new() }",
        "fn encode() { json!(b(now)); } fn b(at: SystemTime) -> String { String::new() }",
    );
    assert!(graph.sharing().unwrap_err().starts_with("timestamp paths have no common"));
}

#[test]
fn timestamp_ownership_follows_aliases_and_reexports() {
    let mut graph = fixture(
        "use super::bridge::public as journal_stamp; fn emit() { journal_stamp(now); }",
        "pub use super::clock::{stamp as json_stamp}; fn encode() { json!(json_stamp(now)); }",
    );
    graph.source("crate::rhei_tui::bridge", "pub use crate::rhei_tui::clock::stamp as public;");
    assert!(graph.sharing().unwrap().contains("crate::rhei_tui::clock::stamp"));
}

#[test]
fn timestamp_ownership_follows_forwarding_wrappers() {
    let graph = fixture(
        "fn emit() { a(now); } fn a(at: SystemTime) -> String { super::clock::stamp(at) }",
        "fn encode() { json!(b(now)); } fn b(at: SystemTime) -> String { super::clock::stamp(at) }",
    );
    assert!(graph.sharing().unwrap().contains("crate::rhei_tui::clock::stamp"));
}
