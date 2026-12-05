//! Included defaults, source paths and project retention help survive composition.
//! §FS-rhei-templates.5.3 §FS-rhei-errors.4.1

use super::instantiate_value_placement_round1_support::*;
use super::instantiate_value_placement_support::MACHINE;
use super::*;

#[test]
fn instantiate_value_placement_composition_names_declaring_default_and_real_file() {
    for project in [false, true] {
        for default in [false, true] {
            let fixture = composed_fixture(project, default);
            let source = if default {
                "manifest default for 'conventions' in template './conventions-template/.parts/actual-member'"
            } else {
                "--values 'values.yaml'"
            };
            let file = if project { "actual-member/states.yaml" } else { "states.yaml" };
            for (out, args) in
                [("normal", vec![]), ("kept", vec!["--keep-on-error"]), ("dry", vec!["--dry-run"])]
            {
                assert_refusal(
                    &fixture,
                    out,
                    &args,
                    &[
                        "input 'conventions' item 2",
                        "U+2028 LINE SEPARATOR",
                        source,
                        "./conventions-template/.parts/actual-member/states.yaml",
                    ],
                    file,
                );
                if project && out == "kept" {
                    let result = fixture.run("retained", &["--keep-on-error"]);
                    let text = result.stderr.split_whitespace().collect::<Vec<_>>().join(" ");
                    assert!(text.contains("laid project is retained"), "{text}");
                    assert!(text.contains("`includes:` entry '.parts/actual-member'"), "{text}");
                    let root = fixture.rendered("retained", "states.yaml");
                    serde_yaml::from_str::<serde_yaml::Value>(&root)
                        .expect("retained parent is valid");
                    assert!(!fixture.dir.join("retained/actual-member/states.yaml").exists());
                }
            }
            if default {
                // Overrides retain precedence over a composed declaration.
                // The successful union needs matching operative definitions.
                fixture.template_file("states.yaml", MACHINE);
                fixture.values("ascii.yaml", "ordinary text");
                assert_success(&fixture.run("override", &["--values", "ascii.yaml"]));
            }
        }
    }
}
