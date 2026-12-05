//! Compact operator boundaries preserve expression semantics and input identity.
//! §FS-rhei-templates.5 §FS-rhei-templates.5.3 §FS-rhei-errors.4.1

use super::instantiate_value_placement_round1_support::assert_refusal;
use super::instantiate_value_placement_support::*;
use super::*;
use std::fmt::Write;

fn assert_expression_pairs(item: &str, cases: &[(&str, &str, &str)]) {
    let fixture = Placement::new(item);
    fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", "ordinary text"));
    let mut source = String::new();
    let mut expected = String::new();
    for (compact, spaced, text) in cases {
        writeln!(source, "{{{{ {compact} }}}}\n{{{{ {spaced} }}}}").unwrap();
        writeln!(expected, "{text}\n{text}").unwrap();
    }
    fixture.template_file("proof.txt", &source);
    assert_success(&fixture.run("out", &[]));
    assert_eq!(fixture.rendered("out", "proof.txt"), expected, "source: {source}");
}

#[test]
fn instantiate_value_placement_round2_compact_ascii_expressions_match_spaced_bytes() {
    assert_expression_pairs(
        "abc",
        &[
            ("1+2+3", "1 + 2 + 3", "6"),
            ("1*2*3", "1 * 2 * 3", "6"),
            ("1*2+3", "1 * 2 + 3", "5"),
            ("1+2*3", "1 + 2 * 3", "7"),
            ("1+2*3+4", "1 + 2 * 3 + 4", "11"),
            ("1+2-3", "1 + 2 - 3", "0"),
            ("1+2+3==6", "1 + 2 + 3 == 6", "true"),
            ("(1+2)*3", "(1 + 2) * 3", "9"),
            ("1+(2+3)", "1 + (2 + 3)", "6"),
            ("(1+2)+(3+4)", "(1 + 2) + (3 + 4)", "10"),
            ("((1+2)*3)+4", "((1 + 2) * 3) + 4", "13"),
            ("1*(2*(3+4))+5", "1 * (2 * (3 + 4)) + 5", "19"),
            (r#""a"~"b"~"c""#, r#""a" ~ "b" ~ "c""#, "abc"),
            (r#""a"+"b"+"c""#, r#""a" + "b" + "c""#, "abc"),
            (r#""a"~"b"~conventions[1]"#, r#""a" ~ "b" ~ conventions[1]"#, "ababc"),
            (r#"conventions[1]~"a"~"b""#, r#"conventions[1] ~ "a" ~ "b""#, "abcab"),
            ("2*conventions[1]*2", "2 * conventions[1] * 2", "abcabcabcabc"),
            (r#"conventions[1]*2~"a"~"b""#, r#"conventions[1] * 2 ~ "a" ~ "b""#, "abcabcab"),
            (
                r#"(conventions[1]~"a")~("b"~"c")"#,
                r#"(conventions[1] ~ "a") ~ ("b" ~ "c")"#,
                "abcabc",
            ),
            (
                r#""a"~(conventions[1]~("b"~"c"))"#,
                r#""a" ~ (conventions[1] ~ ("b" ~ "c"))"#,
                "aabcbc",
            ),
        ],
    );
}

#[test]
fn instantiate_value_placement_round2_compact_derived_text_keeps_unicode_and_sentinels() {
    let item = "one\u{2028}two\u{91}\u{e001}\u{e002}";
    assert_expression_pairs(
        item,
        &[
            (r#"conventions[1]~""~"""#, r#"conventions[1] ~ "" ~ """#, item),
            (r#"""~""~conventions[1]"#, r#""" ~ "" ~ conventions[1]"#, item),
            (r#"conventions[1]+""+"""#, r#"conventions[1] + "" + """#, item),
            ("2*conventions[1]*2", "2 * conventions[1] * 2", &item.repeat(4)),
            (
                r#"(conventions[1]~"a")~("b"~"c")"#,
                r#"(conventions[1] ~ "a") ~ ("b" ~ "c")"#,
                &format!("{item}abc"),
            ),
            (
                r#""a"~(conventions[1]~("b"~"c"))"#,
                r#""a" ~ (conventions[1] ~ ("b" ~ "c"))"#,
                &format!("a{item}bc"),
            ),
        ],
    );
}

#[test]
fn instantiate_value_placement_round2_compact_loop_refuses_original_item_before_write() {
    for expression in [
        r#"{{ c~""~"" }}"#,
        r#"{{ c ~ "" ~ "" }}"#,
        r#"{{ ""~""~c }}"#,
        r#"{{ "" ~ "" ~ c }}"#,
        r#"{{ c+""+"" }}"#,
        r#"{{ c + "" + "" }}"#,
        r#"{{ (c~"")~(""~"") }}"#,
        r#"{{ (c ~ "") ~ ("" ~ "") }}"#,
        r#"{{ ""~(c~(""~"")) }}"#,
        r#"{{ "" ~ (c ~ ("" ~ "")) }}"#,
    ] {
        let fixture = Placement::new("one\u{2028}two");
        fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", expression));
        fixture.values("ascii.yaml", "ordinary text");
        fixture.assert_block_scalar("ordinary text", "ascii", &["--values", "ascii.yaml"]);
        assert_refusal(
            &fixture,
            "kept",
            &["--keep-on-error"],
            &[
                "input 'conventions' item 2 from --values 'values.yaml'",
                "U+2028 LINE SEPARATOR",
                "conventions-template/states.yaml",
                "block scalar",
            ],
            "states.yaml",
        );
    }
}
