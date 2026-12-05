//! A valid values file must be blamed by input/item/source when its text
//! cannot be placed in a YAML block scalar. §FS-rhei-templates.5.3

use super::instantiate_value_placement_support::*;

fn assert_named_refusal(character: char, code: &str, name: Option<&str>) {
    let item = format!("line one{character}line two");
    let fixture = Placement::new(&item);
    // The exact same template must work with ordinary text.
    fixture.values("ascii.yaml", "line one line two");
    fixture.assert_block_scalar("line one line two", "ascii", &["--values", "ascii.yaml"]);

    let mut failures = Vec::new();
    for (output, args) in [("out", vec![]), ("kept", vec!["--keep-on-error"])] {
        let result = fixture.run(output, &args);
        let text = result.stderr.split_whitespace().collect::<Vec<_>>().join(" ");
        // The template's path also contains "conventions". It cannot stand
        // in for identifying the input itself in the refusal and remedy.
        let attribution = text.replace("conventions-template", "template");
        let mut required = vec![
            "item 2",
            code,
            "values.yaml",
            "block scalar",
            "conventions-template",
            "states.yaml",
            "help:",
            "rhei instantiate",
        ];
        required.extend(name);
        let missing: Vec<_> = required.into_iter().filter(|part| !text.contains(part)).collect();
        let help = attribution.split("help:").nth(1).unwrap_or_default().to_lowercase();
        let bad_help = help.contains("fix the syntax")
            || help.contains("rhei validate")
            || help.contains("rhei states --state-machine")
            || !help.contains("conventions")
            || !help.contains("values.yaml");
        let materialized = fixture.dir.join(output).join("states.yaml").exists();
        if result.status.code() != Some(1) || !missing.is_empty() || bad_help || materialized {
            failures.push(format!(
                "{output}: missing named refusal fields {missing:?}; exit={:?}; \
                 template-syntax/validate help={bad_help}; invalid states.yaml exists={materialized}\n{}",
                result.status.code(), result.stderr
            ));
        }
    }
    assert!(failures.is_empty(), "{code}: {}", failures.join("\n"));
}

#[test]
#[ignore = "red until #812: name unsafe U+2028 input placement before writing; implement removes this"]
fn instantiate_value_placement_line_separator_names_input() {
    assert_named_refusal('\u{2028}', "U+2028", Some("LINE SEPARATOR"));
}

#[test]
#[ignore = "red until #812: name unsafe U+2029 input placement before writing; implement removes this"]
fn instantiate_value_placement_paragraph_separator_names_input() {
    assert_named_refusal('\u{2029}', "U+2029", Some("PARAGRAPH SEPARATOR"));
}

#[test]
#[ignore = "red until #812: name unsafe U+FFFE input placement before writing; implement removes this"]
fn instantiate_value_placement_noncharacter_names_input() {
    assert_named_refusal('\u{fffe}', "U+FFFE", None);
}

#[test]
#[ignore = "red until #812: name unsafe NEL input placement before writing; implement removes this"]
fn instantiate_value_placement_next_line_names_input() {
    assert_named_refusal('\u{85}', "U+0085", Some("NEXT LINE"));
}

#[test]
#[ignore = "red until #812: name unsafe LF input placement before writing; implement removes this"]
fn instantiate_value_placement_line_feed_names_input() {
    assert_named_refusal('\n', "U+000A", Some("LINE FEED"));
}
