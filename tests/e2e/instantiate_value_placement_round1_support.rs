//! Shared assertions for review round one's placement gaps.
//! §FS-rhei-templates.5.3 §FS-rhei-errors.4.1

use super::instantiate_value_placement_support::*;
use std::fs;

pub fn assert_refusal(
    fixture: &Placement,
    output: &str,
    extra: &[&str],
    required: &[&str],
    file: &str,
) {
    let result = fixture.run(output, extra);
    assert_eq!(result.status.code(), Some(1), "{}", result.stderr);
    let text = result.stderr.replace('\\', "/").split_whitespace().collect::<Vec<_>>().join(" ");
    for part in required {
        assert!(text.contains(part), "missing {part:?}: {text}");
    }
    let help = text.split("help:").nth(1).expect("actionable help");
    for part in ["Correct input", "retry the same rhei instantiate command"] {
        assert!(help.contains(part), "missing {part:?}: {text}");
    }
    assert!(!text.contains("Fix the syntax"), "{text}");
    assert!(!fixture.dir.join(output).join(file).exists(), "invalid file was written: {text}");
}

pub fn scalar_expression(fixture: &Placement, header: &str, expression: &str) {
    let start = MACHINE.find("    instructions:").unwrap();
    let end = MACHINE.find("  completed:").unwrap();
    fixture.template_file(
        "states.yaml",
        &format!(
            "{}    instructions: {header}\n      {expression}\n{}",
            &MACHINE[..start],
            &MACHINE[end..],
        ),
    );
}

pub fn composed_fixture(project: bool, default: bool) -> Placement {
    let fixture = Placement::new("one\u{2028}two");
    let template = fixture.dir.join("conventions-template");
    let child = template.join(".parts/actual-member");
    fs::create_dir_all(child.join("tasks")).unwrap();
    let mut manifest = include_str!("fixtures/instantiate-value-placement/template.yaml")
        .replace("name: conventions-template", "name: actual-member");
    if default {
        manifest.push_str("    default: [safe, \"one\\u2028two\"]\n");
        fs::write(fixture.dir.join("values.yaml"), "{}\n").unwrap();
    }
    fs::write(child.join("template.yaml"), manifest).unwrap();
    fs::write(
        child.join("states.yaml"),
        MACHINE.replace("name: conventions-template", "name: actual-member"),
    )
    .unwrap();
    fs::write(child.join("index.rhei.md"), "# Rhei: Member\n").unwrap();
    fs::write(
        child.join("tasks/001-only.md"),
        "### Task included: Implement\n**State:** pending\n",
    )
    .unwrap();
    fixture.template_file("template.yaml", "name: conventions-template\nversion: 1.0.0\ndescription: wrapper\nincludes:\n  - .parts/actual-member\n");
    fixture.template_file("states.yaml", &MACHINE.replace("{{ c }}", "ordinary text"));
    if project {
        fs::remove_file(template.join("plan.rhei.md")).unwrap();
        fixture.template_file("index.panta.md", "# Panta: Generated\n");
    }
    fixture
}
