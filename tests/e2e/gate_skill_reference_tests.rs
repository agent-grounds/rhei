//! A state's `gate:` block is learnt from what rhei installs, not from its
//! refusals. agent-grounds/rhei#891 found no shipped skill, help page or schema
//! that named the block: its fields came from planting an unknown one, its
//! placeholders from guessing, and its route order from nothing at all. These
//! tests read what `rhei install-skills` writes, and what `rhei gate --help`
//! prints, for the rules a reader needs to write a block.
//! §FS-rhei-state-machine-writer.3.5 §FS-rhei-state-machine-writer.3.1
//! §FS-rhei-gate-cmd.1.2

use std::collections::BTreeSet;
use std::fs;

use super::gate_skill_support::*;
use super::*;

/// Every target installs `SKILL.md`, and there `gate:` sits in the same
/// paragraph or list as `gating: true`, beside the link to the reference; a
/// target that takes `references/` installs the reference it links.
/// §FS-rhei-state-machine-writer.3.5 §FS-rhei-state-machine-writer.3.1
#[test]
#[ignore = "red until #891: no installed skill file names `gate:` beside `gating: true`; implement removes this"]
fn every_target_names_the_gate_block_beside_gating() {
    let home = install_for_every_target();
    for (agent, path, takes_references) in TARGETS {
        let installed = fs::read_to_string(home.join(path))
            .unwrap_or_else(|err| panic!("{agent}: {path} is installed: {err}"));
        let beside = blocks(&prose(&installed)).into_iter().find(|block| {
            block.contains("`gating: true`")
                && names_gate_key(block)
                && block.contains("references/gate.md")
        });
        assert!(
            beside.is_some(),
            "{agent}: no paragraph or list of {path} names `gate:` and links references/gate.md \
             beside `gating: true`; the ones naming `gating: true` are:\n{}",
            blocks(&prose(&installed))
                .into_iter()
                .filter(|block| block.contains("gating: true"))
                .collect::<Vec<_>>()
                .join("\n---\n")
        );
        if takes_references {
            let reference = home.join(path).with_file_name("references/gate.md");
            assert!(reference.is_file(), "{agent}: {} is installed", reference.display());
        }
    }
}

/// The six fields in one table, a row each; `request` and `questions` name each
/// other; the block only on a gating state. §FS-rhei-state-machine-writer.3.5.1
#[test]
#[ignore = "red until #891: the installed skill has no references/gate.md with the six fields; implement removes this"]
fn the_reference_gives_the_six_fields_one_row_each() {
    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let rows = field_rows(&reference);
        let mut names: Vec<&str> = rows.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        let mut fields = GATE_FIELDS;
        fields.sort_unstable();
        assert_eq!(names, fields, "{agent}: the field table's rows, one per field");

        let row = |field: &str| &rows.iter().find(|(name, _)| name == field).expect("a row").1;
        assert!(row("request").contains("`questions`"), "{agent}: {}", row("request"));
        assert!(row("questions").contains("`request`"), "{agent}: {}", row("questions"));

        let text = prose(&reference);
        assert!(
            items(&text).iter().any(|item| names_gate_key(item) && item.contains("`gating: true`")),
            "{agent}: no statement of references/gate.md says `gate:` goes on a `gating: true` \
             state:\n{text}"
        );
    }
}

/// Each template field's row names exactly the placeholders it takes, and the
/// prose says what else is refused and how a path is bounded.
/// §FS-rhei-state-machine-writer.3.5.2
#[test]
#[ignore = "red until #891: the installed skill gives no placeholder list for any gate field; implement removes this"]
fn the_reference_gives_each_template_field_its_placeholders() {
    let home = install_for_every_target();
    let paths: BTreeSet<String> = PATH_PLACEHOLDERS.iter().map(|p| p.to_string()).collect();
    let mut prose_fields = paths.clone();
    prose_fields.extend(PROSE_PLACEHOLDERS.iter().map(|p| p.to_string()));
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let rows = field_rows(&reference);
        for (field, expected) in [
            ("display", &paths),
            ("request", &paths),
            ("title", &prose_fields),
            ("summary", &prose_fields),
        ] {
            let row = rows
                .iter()
                .find(|(name, _)| name == field)
                .unwrap_or_else(|| panic!("{agent}: the field table has a `{field}` row"));
            assert_eq!(&placeholders(&row.1), expected, "{agent}: `{field}` row:\n{}", row.1);
        }

        let text = prose(&reference);
        let statements: Vec<String> =
            items(&text).into_iter().filter(|item| !item.starts_with('|')).collect();
        assert!(
            statements.iter().any(|item| {
                item.contains("{visit_count}")
                    && item.contains("{model}")
                    && REFUSALS.iter().any(|word| item.to_lowercase().contains(word))
            }),
            "{agent}: no statement outside the table says {{visit_count}} and {{model}} are \
             refused:\n{text}"
        );
        assert!(
            some_item_says(&text, &["..", "absolute"], &[]),
            "{agent}: no statement says a gate path is neither absolute nor climbs out with `..`"
        );
    }
}

/// The question and option formats, the four kinds, the reserved ids and the
/// request file. §FS-rhei-state-machine-writer.3.5.3
#[test]
#[ignore = "red until #891: the installed skill gives no gate question format; implement removes this"]
fn the_reference_gives_the_question_format() {
    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let text = prose(&reference);
        for name in [
            "id",
            "kind",
            "prompt",
            "required",
            "options",
            "help",
            "value",
            "label",
            "description",
            "boolean",
            "choice",
            "multi",
            "text",
        ] {
            assert!(text.contains(&format!("`{name}`")), "{agent}: the prose names `{name}`");
        }
        assert!(
            some_item_says(&text, &["`destination`", "`reason`", "reserved"], &[]),
            "{agent}: no statement says `destination` and `reason` are reserved ids"
        );
        assert!(
            some_item_says(&text, &["`choice`"], &["two", "2"])
                && some_item_says(&text, &["`multi`"], &["one", "1"]),
            "{agent}: the prose says how many options `choice` and `multi` need"
        );
        assert!(
            some_item_says(&text, &["`request`", "rhei gate schema request"], &[]),
            "{agent}: no statement points `request` at `rhei gate schema request`"
        );
    }
}

/// In order, first match wins, the fallback last, no `text` in `when`, `to` an
/// edge, and no routes means the person names the destination.
/// §FS-rhei-state-machine-writer.3.5.4
#[test]
#[ignore = "red until #891: the installed skill says nothing about route order; implement removes this"]
fn the_reference_states_how_routes_decide() {
    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let text = prose(&reference);
        let rules: [(&str, &[&str], &[&str]); 6] = [
            ("the first match wins", &["first", "match", "win"], &[]),
            ("a route with no `when` is the fallback, last", &["fallback", "`when`", "last"], &[]),
            ("a `text` question may not appear in `when`", &["`text`", "`when`"], &REFUSALS),
            ("`to` is the target of a declared edge", &["`to`", "edge"], &[]),
            ("`multi` matches by containment", &["`multi`", "contain"], &[]),
            (
                "a gate without routes asks the destination",
                &["`routes`", "destination"],
                &["without", "no "],
            ),
        ];
        for (rule, all, any) in rules {
            assert!(
                some_item_says(&text, all, any),
                "{agent}: no statement of references/gate.md says {rule}:\n{text}"
            );
        }
    }
}

/// `rhei gate --help` and `rhei gate schema --help` say where the block a gate
/// is declared with is described. §FS-rhei-gate-cmd.1.2
#[test]
#[ignore = "red until #891: `rhei gate --help` covers only reading and answering a gate; implement removes this"]
fn gate_help_names_the_skill_that_describes_the_block() {
    let home = unique_temp_dir("gate-help-home");
    for args in [&["gate", "--help"][..], &["gate", "schema", "--help"]] {
        let mut cmd = rhei_command(&*home);
        cmd.args(args);
        let help = CliRun::from(&cmd.output().expect("rhei help should run"));
        assert_success(&help);
        let command = args.join(" ");
        assert!(names_gate_key(&help.stdout), "`rhei {command}` names `gate:`:\n{}", help.stdout);
        assert!(
            help.stdout.contains("rhei-state-machine-writer"),
            "`rhei {command}` names the skill that describes the block:\n{}",
            help.stdout
        );
    }
    let mut cmd = rhei_command(&*home);
    cmd.args(["gate", "--help"]);
    let help = CliRun::from(&cmd.output().expect("rhei gate --help should run"));
    for term in ["states.yaml", "install-skills"] {
        assert!(help.stdout.contains(term), "`rhei gate --help` names {term}:\n{}", help.stdout);
    }
}
