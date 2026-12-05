//! Shared fixture for the placement-specific refusal and its successful boundary.
//! §FS-rhei-templates.5.3

use std::fs;

use super::templates_tests::run_raw;
use super::*;

pub const MACHINE: &str = include_str!("fixtures/instantiate-value-placement/states.yaml");
pub const FIRST: &str = "Squash-merge every pull request.";

pub struct Placement {
    pub dir: TestDir,
}

impl Placement {
    pub fn new(item: &str) -> Self {
        let dir = unique_temp_dir("rhei-812-value-placement");
        let template = dir.join("conventions-template");
        fs::create_dir_all(&template).expect("create template");
        for (name, text) in [
            ("template.yaml", include_str!("fixtures/instantiate-value-placement/template.yaml")),
            ("plan.rhei.md", include_str!("fixtures/instantiate-value-placement/plan.rhei.md")),
            ("states.yaml", MACHINE),
        ] {
            fs::write(template.join(name), text).expect("write template fixture");
        }
        let this = Self { dir };
        this.values("values.yaml", item);
        this
    }

    pub fn values(&self, file: &str, item: &str) {
        // Escaped double-quoted YAML scalars keep the input valid even for
        // U+FFFE; the failure under test must be the destination placement.
        let mut scalar = serde_json::to_string(item).expect("quote item");
        for (character, escape) in [
            ('\u{2028}', "\\u2028"),
            ('\u{2029}', "\\u2029"),
            ('\u{85}', "\\u0085"),
            ('\u{fffe}', "\\uFFFE"),
            ('\u{91}', "\\u0091"),
        ] {
            scalar = scalar.replace(character, escape);
        }
        let text = format!("conventions:\n  - \"{FIRST}\"\n  - {scalar}\n");
        let parsed: serde_yaml::Value = serde_yaml::from_str(&text).expect("valid values YAML");
        assert_eq!(parsed["conventions"][1].as_str(), Some(item), "input round trip");
        fs::write(self.dir.join(file), text).expect("write values file");
    }

    pub fn template_file(&self, file: &str, text: &str) {
        fs::write(self.dir.join("conventions-template").join(file), text)
            .expect("write template file");
    }

    pub fn run(&self, output: &str, extra: &[&str]) -> CliRun {
        let mut args = vec![
            "instantiate",
            "./conventions-template",
            "--values",
            "values.yaml",
            "--output",
            output,
        ];
        args.extend_from_slice(extra);
        run_raw(&args, &self.dir)
    }

    pub fn rendered(&self, output: &str, file: &str) -> String {
        fs::read_to_string(self.dir.join(output).join(file)).expect("read rendered file")
    }

    pub fn assert_block_scalar(&self, item: &str, output: &str, extra: &[&str]) {
        assert_success(&self.run(output, extra));
        let expected = MACHINE.replace(
            concat!(
                "      {%- if conventions %}\n\n",
                "      ## Project conventions\n\n",
                "      Every step is held to these:\n",
                "      {%- for c in conventions %}\n",
                "        - {{ c }}\n",
                "      {%- endfor %}\n",
                "      {%- endif %}"
            ),
            &format!(
                "\n      ## Project conventions\n\n      Every step is held to these:\n        - {FIRST}\n        - {item}"
            ),
        );
        let rendered = self.rendered(output, "states.yaml");
        // Instantiation appends a source/inputs provenance comment after the
        // rendered body; its digest changes with each value and source tree.
        let body = rendered.split("# --- laid ").next().expect("rendered body");
        assert_eq!(body, expected, "preserve rendered bytes");
    }
}
