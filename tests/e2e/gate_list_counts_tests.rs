//! Black-box contract for reading the two counts of `rhei gate list` with no
//! copy of the spec: the text line says in words how many open tickets are under
//! or after each gated ticket, and the help and the list schema say what each
//! count counts, without claiming that the counted tickets are blocked.
//! §FS-rhei-gate-cmd.4.1 §FS-rhei-gate-cmd.4.2 §FS-rhei-gate-cmd.4.3

use serde_json::{json, Value};

use super::gate_support::*;
use super::*;

/// Words every wording of what `required` counts uses. §FS-rhei-gate-cmd.4
const REQUIRED_MEANS: &[&str] = &["question"];

/// Words every wording of what `holds` counts uses: the open tickets under or
/// after the ticket, its open descendants and every open ticket whose Prior chain
/// reaches it or any of its descendants, that some may still be ready, and that a
/// ticket above it is counted only through its own Prior chain.
/// §FS-rhei-gate-cmd.4
const HOLDS_MEANS: &[&str] = &[
    "under or after",
    "descendant",
    "prior",
    "reaches it or any of its descendants",
    "may still be ready",
    "above this one is counted only when its own",
];

/// Words no wording of what `holds` counts uses: some of the tickets it counts
/// can still become ready, so it is not how many the gate blocks, and a ticket
/// above it whose own Prior chain reaches it is counted.
/// §FS-rhei-gate-cmd.4.2 §FS-rhei-gate-cmd.4.3
const HOLDS_NEVER_SAYS: &[&str] =
    &["blocks", "cannot become ready until", "above this one is not counted"];

/// `text` as one lowercase line of words, so neither clap's layout nor a
/// line break decides whether a phrase is there.
fn words_of(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The text line names neither `holds` nor `blocks`. §FS-rhei-gate-cmd.4.1
fn assert_line_says_neither_holds_nor_blocks(stdout: &str) {
    for word in ["holds", "blocks"] {
        assert!(!stdout.contains(word), "a `rhei gate list` line never says {word:?}:\n{stdout}");
    }
}

/// Each line says in words how many open tickets are under or after the gated
/// ticket: the number `holds` carries, one ticket and then none.
/// §FS-rhei-gate-cmd.4.1
#[test]
fn list_text_says_how_many_open_tickets_are_under_or_after_each_gate() {
    let fx = gate_fixture("gate-list-open");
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
        "verdict.1  review  Rule on the draft  required 1  1 open ticket under or after it\n\
         verdict.3  parked  Park me  required 2  0 open tickets under or after it\n"
    );
    assert_line_says_neither_holds_nor_blocks(&text.stdout);
}

/// More than one open ticket under or after it is counted in the plural, with
/// the number `holds` carries. §FS-rhei-gate-cmd.4.1
#[test]
fn list_text_counts_more_than_one_open_ticket_in_the_plural() {
    let fx = gate_fixture("gate-list-open-many");
    fx.write("verdict.rhei.md", HOLDS_PLAN);
    let listed = fx.gate_json(&["list"]);
    assert_eq!(listed["gates"][0]["holds"], 3, "{listed:#}");

    let text = fx.rhei(&["gate", "list"]);
    assert_success(&text);
    assert_eq!(
        text.stdout,
        "verdict.1  parked  Park me  required 2  3 open tickets under or after it\n"
    );
    assert_line_says_neither_holds_nor_blocks(&text.stdout);
}

/// The help says what the two counts on each line count, in the words of the
/// spec, and never that the counted tickets are blocked; clap's layout and line
/// breaks are not part of it. §FS-rhei-gate-cmd.4.2
#[test]
fn list_help_says_what_each_count_on_a_line_counts() {
    let fx = gate_fixture("gate-list-help");
    let help = fx.rhei(&["gate", "list", "--help"]);
    assert_success(&help);
    let words = words_of(&help.stdout);
    for (label, means) in [("required", REQUIRED_MEANS), ("holds", HOLDS_MEANS)] {
        for needle in means {
            assert!(
                words.contains(needle),
                "`rhei gate list --help` says what `{label}` counts ({needle:?} is missing):\n{}",
                help.stdout
            );
        }
    }
    assert!(words.contains("required"), "the help names `required`:\n{}", help.stdout);
    for claim in HOLDS_NEVER_SAYS {
        assert!(
            !words.contains(claim),
            "`rhei gate list --help` never says {claim:?} of the count:\n{}",
            help.stdout
        );
    }
}

/// Both commands that print the list schema give `required` and `holds` a
/// description saying what each counts, never that the tickets `holds` counts
/// are blocked, and change neither one's validation. §FS-rhei-gate-cmd.4.3
#[test]
fn list_schema_describes_what_required_and_holds_count() {
    let fx = gate_fixture("gate-list-schema-descriptions");
    for args in [&["gate", "schema", "list"][..], &["schema", "rhei.gate.list.v1"]] {
        let command = format!("rhei {}", args.join(" "));
        let result = fx.rhei(args);
        assert_success(&result);
        let schema: Value = serde_json::from_str(&result.stdout).expect("the list schema is JSON");
        for (property, means) in [("required", REQUIRED_MEANS), ("holds", HOLDS_MEANS)] {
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
            for claim in HOLDS_NEVER_SAYS.iter().filter(|_| property == "holds") {
                assert!(
                    !words.contains(claim),
                    "`{command}` never says {claim:?} of `holds`: {description}"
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
