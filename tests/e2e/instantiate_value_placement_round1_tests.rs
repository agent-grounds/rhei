//! Expression provenance and intended block-scalar discovery regressions.
//! §FS-rhei-templates.5.3 §FS-rhei-errors.4.1

use super::instantiate_value_placement_round1_support::*;
use super::instantiate_value_placement_support::*;
use super::*;
use std::fs;

#[test]
fn instantiate_value_placement_concatenation_keeps_operand_origin() {
    for expression in [
        "{{ c ~ \"\" }}",
        "{{ (\"prefix\" ~ c) ~ \"suffix\" }}",
        "{{ \"prefix\" ~ (c ~ \"suffix\") }}",
        "{{ c + \"\" }}",
        "{{ 2 * c }}",
    ] {
        let fixture = Placement::new("one\u{2028}two");
        fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", expression));
        for (out, args) in [("normal", vec![]), ("kept", vec!["--keep-on-error"])] {
            assert_refusal(
                &fixture,
                out,
                &args,
                &["input 'conventions' item 2", "U+2028 LINE SEPARATOR", "values.yaml"],
                "states.yaml",
            );
        }
        fixture.values("ascii.yaml", "ordinary text");
        assert_success(&fixture.run("ascii", &["--values", "ascii.yaml"]));
    }
}

#[test]
fn instantiate_value_placement_mixed_equal_operands_keep_original_item_and_source() {
    let fixture = Placement::new("one\u{2028}two");
    let manifest = include_str!("fixtures/instantiate-value-placement/template.yaml");
    fixture.template_file(
        "template.yaml",
        &format!("{manifest}  - name: another\n    description: Other input\n    type: string\n"),
    );
    fs::write(
        fixture.dir.join("values.yaml"),
        "conventions: [\"one\\u2028two\", \"one\\u2028two\"]\nanother: \"one\\u2028two\"\n",
    )
    .unwrap();
    // Operand one contains a safe, indented LF. Operand two carries the
    // offending U+2028; an equal unused string and equal item 1 cannot own it.
    for expression in ["{{ another ~ conventions[1] }}", "{{ conventions[1] ~ another }}"] {
        scalar_expression(&fixture, "|", expression);
        let (out, expected, args) = if expression.starts_with("{{ another") {
            (
                "conventions",
                "input 'conventions' item 2 from --values 'values.yaml'",
                vec!["--keep-on-error", "--set", "another=safe\n      text"],
            )
        } else {
            (
                "another",
                "input 'another' from --set 'another=…'",
                vec![
                    "--keep-on-error",
                    "--set",
                    "conventions=[safe, ordinary]",
                    "--set",
                    "another=one\u{2028}two",
                ],
            )
        };
        assert_refusal(&fixture, out, &args, &[expected, "U+2028"], "states.yaml");
    }
}

#[test]
fn instantiate_value_placement_leading_first_content_and_multiple_items() {
    for header in ["|", ">", "|2", ">2"] {
        for (item, code) in [("\u{fffe}line two", "U+FFFE"), ("\u{2028}line two", "U+2028")] {
            let fixture = Placement::new(item);
            scalar_expression(&fixture, header, "{{ conventions[1] }}");
            assert_refusal(
                &fixture,
                "kept",
                &["--keep-on-error"],
                &["input 'conventions' item 2", code, "values.yaml", "block scalar"],
                "states.yaml",
            );
            fixture.values("ascii.yaml", "line two");
            assert_success(&fixture.run("ascii", &["--values", "ascii.yaml"]));
        }
    }
    let fixture = Placement::new("three\u{2028}four");
    fs::write(
        fixture.dir.join("values.yaml"),
        "conventions: [\"one\\u2028two\", \"three\\u2028four\"]\n",
    )
    .unwrap();
    assert_refusal(
        &fixture,
        "kept",
        &["--keep-on-error"],
        &["input 'conventions' item 1", "U+2028", "values.yaml"],
        "states.yaml",
    );
}

#[test]
fn instantiate_value_placement_independent_template_error_stays_generic() {
    let fixture = Placement::new("one\u{2028}two");
    fixture.template_file("states.yaml", &format!("{MACHINE}\nbroken: [\n"));
    let result = fixture.run("kept", &["--keep-on-error"]);
    assert_eq!(result.status.code(), Some(1), "{}", result.stderr);
    assert!(result.stderr.contains("Fix the syntax"), "{}", result.stderr);
    assert!(!result.stderr.contains("Correct input"), "{}", result.stderr);
    assert!(fixture.dir.join("kept/states.yaml").exists());
}

#[test]
fn instantiate_value_placement_derived_text_keeps_bytes_and_expression_semantics() {
    let item = "one\u{2028}two\u{91}\u{e001}\u{e002}";
    let fixture = Placement::new(item);
    fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", "ordinary text"));
    fixture.template_file(
        "proof.txt",
        concat!(
            "{% if (\"a\" ~ \"b\") == \"ab\" %}",
            "{{ (conventions[1] ~ \"\") + (\"\" * 2) }}{% endif %}\n",
            "{{ (1 + 2) * 3 }}\n",
            "{% for c in [conventions[1] ~ \"\"] %}{{ c }}{% endfor %}\n",
            "{% raw %}{{ c ~ \"\" }}{% endraw %}\n",
            "{{ \"~ + *\" }}\n",
        ),
    );
    assert_success(&fixture.run("out", &[]));
    assert_eq!(
        fixture.rendered("out", "proof.txt"),
        format!("{item}\n9\n{item}\n{{{{ c ~ \"\" }}}}\n~ + *\n",)
    );
}

#[test]
fn instantiate_value_placement_expression_failure_keeps_original_source_span() {
    let fixture = Placement::new("ordinary text");
    fixture.template_file("proof.txt", "{{ \"a\" ~ \"b\" }}\n{{ missing }}\n");
    let result = fixture.run("out", &[]);
    assert_eq!(result.status.code(), Some(1), "{}", result.stderr);
    let text = result.stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in ["proof.txt:2", "in `missing`", "`missing` is not an input this template declares"]
    {
        assert!(text.contains(part), "missing {part:?}: {text}");
    }
    assert!(!text.contains("__rhei_"), "{text}");
}
