//! Black-box contract for reading the two counts of `rhei gate list` with no
//! copy of the spec: the text line says in words how many tickets each gate
//! blocks, and the help and the list schema say what each count counts.
//! §FS-rhei-gate-cmd.4.1 §FS-rhei-gate-cmd.4.2 §FS-rhei-gate-cmd.4.3

use serde_json::{json, Value};

use super::gate_support::*;
use super::*;

/// Words every wording of what `required` counts uses. §FS-rhei-gate-cmd.4
const REQUIRED_MEANS: &[&str] = &["question"];

/// Words every wording of what `holds` counts uses, in the text `blocks`: the
/// non-terminal tickets that cannot become ready until the ticket leaves the
/// gate, its open descendants and the tickets whose Prior chain reaches it.
/// §FS-rhei-gate-cmd.4
const BLOCKED_MEANS: &[&str] =
    &["cannot become ready until", "leaves the gate", "descendant", "prior"];

/// `text` as one lowercase line of words, so neither clap's layout nor a
/// line break decides whether a phrase is there.
fn words_of(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Each line says in words how many tickets the gate blocks: the number
/// `holds` carries, one ticket and then none. §FS-rhei-gate-cmd.4.1
#[test]
#[ignore = "red until #893: the line ends in `holds 1`, not `blocks 1 ticket`; implement removes this"]
fn list_text_says_how_many_tickets_each_gate_blocks() {
    let fx = gate_fixture("gate-list-blocks");
    fx.prepare_review("verdict.1", GOOD_REQUEST);
    fx.enter("verdict.1", "review");
    fx.enter("verdict.3", "parked");
    let listed = fx.gate_json(&["list"]);
    assert_eq!(listed["gates"][0]["holds"], 1, "verdict.4 follows verdict.1: {listed:#}");
    assert_eq!(listed["gates"][1]["holds"], 0, "{listed:#}");

    let text = fx.rhei(&["gate", "list"]);
    assert_success(&text);
    assert_eq!(
        text.stdout,
        "verdict.1  review  Rule on the draft  required 1  blocks 1 ticket\n\
         verdict.3  parked  Park me  required 2  blocks 0 tickets\n"
    );
}

/// More than one blocked ticket is counted in the plural, with the number
/// `holds` carries. §FS-rhei-gate-cmd.4.1
#[test]
#[ignore = "red until #893: the line ends in `holds 3`, not `blocks 3 tickets`; implement removes this"]
fn list_text_counts_more_than_one_blocked_ticket_in_the_plural() {
    let fx = gate_fixture("gate-list-blocks-many");
    fx.write("verdict.rhei.md", BLOCKING_PLAN);
    let listed = fx.gate_json(&["list"]);
    assert_eq!(listed["gates"][0]["holds"], 3, "{listed:#}");

    let text = fx.rhei(&["gate", "list"]);
    assert_success(&text);
    assert_eq!(text.stdout, "verdict.1  parked  Park me  required 2  blocks 3 tickets\n");
}

/// The help says what `required` and `blocks` on each line count, in the words
/// of the spec; clap's layout and line breaks are not part of it.
/// §FS-rhei-gate-cmd.4.2
#[test]
#[ignore = "red until #893: `rhei gate list --help` says what neither count counts; implement removes this"]
fn list_help_says_what_each_count_on_a_line_counts() {
    let fx = gate_fixture("gate-list-help");
    let help = fx.rhei(&["gate", "list", "--help"]);
    assert_success(&help);
    let words = words_of(&help.stdout);
    for (label, means) in [("required", REQUIRED_MEANS), ("blocks", BLOCKED_MEANS)] {
        for needle in std::iter::once(&label).chain(means) {
            assert!(
                words.contains(needle),
                "`rhei gate list --help` says what `{label}` counts ({needle:?} is missing):\n{}",
                help.stdout
            );
        }
    }
}

/// Both commands that print the list schema give `required` and `holds` a
/// description saying what each counts, and change neither one's validation.
/// §FS-rhei-gate-cmd.4.3
#[test]
#[ignore = "red until #893: `holds` and `required` in the list schema have no description; implement removes this"]
fn list_schema_describes_what_required_and_holds_count() {
    let fx = gate_fixture("gate-list-schema-descriptions");
    for args in [&["gate", "schema", "list"][..], &["schema", "rhei.gate.list.v1"]] {
        let command = format!("rhei {}", args.join(" "));
        let result = fx.rhei(args);
        assert_success(&result);
        let schema: Value = serde_json::from_str(&result.stdout).expect("the list schema is JSON");
        for (property, means) in [("required", REQUIRED_MEANS), ("holds", BLOCKED_MEANS)] {
            let declared = &schema["$defs"]["gate"]["properties"][property];
            let description = declared["description"].as_str().unwrap_or_default();
            assert!(
                !description.trim().is_empty(),
                "`{command}` gives `{property}` a description: {declared}"
            );
            let words = words_of(description);
            for needle in means {
                assert!(
                    words.contains(needle),
                    "`{command}` says what `{property}` counts ({needle:?} is missing): {description}"
                );
            }
            let mut validation = declared.clone();
            validation.as_object_mut().expect("a property is an object").remove("description");
            assert_eq!(
                validation,
                json!({ "type": "integer", "minimum": 0 }),
                "`{command}`: a description validates nothing, so `{property}` keeps its keywords"
            );
        }
    }
}
