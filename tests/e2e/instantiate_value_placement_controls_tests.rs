//! Successful placements must retain their bytes; unsafe characters are not
//! globally forbidden inputs. §FS-rhei-templates.5.3 §FS-rhei-templates.5.4

use super::instantiate_value_placement_support::*;
use super::*;

#[test]
fn instantiate_value_placement_ascii_and_unicode_stay_byte_exact() {
    for item in ["line one line two", "Zürich — 日本語 🦀"] {
        Placement::new(item).assert_block_scalar(item, "out", &[]);
    }
}

#[test]
fn instantiate_value_placement_text_and_script_keep_characters() {
    let item = "line one\u{2028}\u{2029}\u{85}\u{fffe}\nline two\u{91}\u{e001}\u{e002}";
    let fixture = Placement::new(item);
    fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", "ordinary text"));
    let template = "{% for c in conventions %}{{ c }}\n{% endfor %}";
    fixture.template_file("notes.txt", template);
    fixture.template_file("emit.sh", template);
    assert_success(&fixture.run("out", &[]));
    for file in ["notes.txt", "emit.sh"] {
        assert_eq!(fixture.rendered("out", file), format!("{FIRST}\n{item}\n"));
    }
}

#[test]
fn instantiate_value_placement_valid_multiline_yaml_keeps_bytes() {
    // LF, NEL and Unicode separators can stay inside the scalar when their
    // continuation has the indentation this placement requires.
    for separator in ["\n", "\u{85}", "\u{2028}", "\u{2029}"] {
        let item = format!("line one{separator}        line two");
        Placement::new(&item).assert_block_scalar(&item, "out", &[]);
    }
}

#[test]
fn instantiate_value_placement_unused_and_overridden_values_are_accepted() {
    let fixture = Placement::new("line one\u{2028}\u{2029}\u{85}\u{fffe}\nline two");
    fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", "ordinary text"));
    assert_success(&fixture.run("unused", &[]));

    fixture.template_file("states.yaml", MACHINE);
    fixture.values("override.yaml", "safe from later values file");
    fixture.assert_block_scalar(
        "safe from later values file",
        "later-file",
        &["--values", "override.yaml"],
    );
    fixture.assert_block_scalar(
        "safe from set",
        "set",
        &["--set", "conventions=[\"Squash-merge every pull request.\",\"safe from set\"]"],
    );
}
