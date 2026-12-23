//! The four budget bounds in the effective roster: a bound a layer sets reports
//! that layer's value beside the provenance that names it. §FS-rhei-budgets.9.1

use std::path::PathBuf;

use serde_json::{json, Value};

use super::roster_support::*;
use super::*;

const PLAN: &str = "# Rhei: Bound roster\n\n## Tasks\n\n### Task 1: Inert\n**State:** completed\n";

/// One project under its own `HOME`, with the machine and project settings a
/// case names, read through both roster views.
struct Bounds {
    root: TestDir,
    home: PathBuf,
    plan: PathBuf,
}

impl Bounds {
    fn new(prefix: &str, machine: Option<&str>, project: Option<&str>) -> Self {
        let root = unique_temp_dir(prefix);
        let home = root.join("home");
        let plan = write_plan(&root, "plan.rhei.md", PLAN);
        if let Some(machine) = machine {
            write_settings(&home, ".config/rhei/settings.json", machine);
        }
        if let Some(project) = project {
            write_settings(&root, CURRENT_SETTINGS, project);
        }
        Bounds { root, home, plan }
    }

    fn json(&self) -> Value {
        roster_json(&run_roster(&self.home, &self.root, Some(&self.plan), true))
    }

    /// The text Defaults section, one trimmed line per default.
    fn text_defaults(&self) -> Vec<String> {
        let result = run_roster(&self.home, &self.root, Some(&self.plan), false);
        assert_success(&result);
        let section = result
            .stdout
            .split_once("Defaults\n")
            .and_then(|(_, rest)| rest.split_once("Agents\n"))
            .map(|(defaults, _)| defaults)
            .unwrap_or_else(|| panic!("no Defaults section:\n{}", result.stdout));
        section.lines().map(|line| line.trim().to_string()).collect()
    }
}

/// `defaults` and its provenance, compactly, for a failure message.
fn shown(payload: &Value) -> String {
    format!("defaults {} provenance {}", payload["defaults"], payload["provenance"]["defaults"])
}

fn assert_count(payload: &Value, key: &str, value: u64, origin: &str) {
    let got = &payload["defaults"][key];
    assert!(
        got.is_u64() && got == &json!(value),
        "defaults.{key} must be the integer {value} the {origin} layer wrote, got {got}; {}",
        shown(payload)
    );
    assert_eq!(payload["provenance"]["defaults"][key], origin, "provenance of {key}");
}

fn assert_spend(payload: &Value, value: f64, origin: &str) {
    let got = &payload["defaults"]["spend_per_day"];
    assert_eq!(
        got.as_f64(),
        Some(value),
        "defaults.spend_per_day must be a number equal to {value} in settings units, got {got}; {}",
        shown(payload)
    );
    assert_eq!(payload["provenance"]["defaults"]["spend_per_day"], origin);
}

fn assert_text_line(lines: &[String], expected: &str) {
    assert!(
        lines.iter().any(|line| line == expected),
        "text Defaults must print {expected:?}, got:\n{}",
        lines.join("\n")
    );
}

/// Every bound a project sets reports the project's value, beside the
/// `project` origin the roster already names. `attempts` is the control.
/// §FS-rhei-budgets.9.1
#[test]
#[ignore = "red until #890: the roster prints null for all four bounds the project sets; \
            implement removes this"]
fn roster_reports_the_value_of_every_bound_a_project_sets() {
    let case = Bounds::new(
        "roster-bounds-project",
        None,
        Some(
            r#"{"defaults":{"attempts":3,"transition_limit":50,"invocations_per_day":120,
                "invocation_lifetime_max":3000,"spend_per_day":25}}"#,
        ),
    );

    let payload = case.json();
    assert_count(&payload, "attempts", 3, "project");
    assert_count(&payload, "transition_limit", 50, "project");
    assert_count(&payload, "invocations_per_day", 120, "project");
    assert_count(&payload, "invocation_lifetime_max", 3000, "project");
    assert_spend(&payload, 25.0, "project");

    let lines = case.text_defaults();
    assert_text_line(&lines, "attempts: 3 [project]");
    assert_text_line(&lines, "transition_limit: 50 [project]");
    assert_text_line(&lines, "invocations_per_day: 120 [project]");
    assert_text_line(&lines, "invocation_lifetime_max: 3000 [project]");
    assert_text_line(&lines, "spend_per_day: 25.00 [project]");
}

/// Bounds only the machine's settings set report the machine's values under
/// `global`, and the bounds it leaves unset stay absent. §FS-rhei-budgets.9.1
#[test]
#[ignore = "red until #890: the roster prints null for the bounds machine settings set; \
            implement removes this"]
fn roster_reports_the_value_of_bounds_machine_settings_set() {
    let case = Bounds::new(
        "roster-bounds-global",
        Some(r#"{"defaults":{"attempts":4,"invocations_per_day":150,"spend_per_day":30}}"#),
        None,
    );

    let payload = case.json();
    assert_count(&payload, "attempts", 4, "global");
    assert_count(&payload, "invocations_per_day", 150, "global");
    assert_spend(&payload, 30.0, "global");
    for key in ["transition_limit", "invocation_lifetime_max"] {
        assert!(
            payload["defaults"].get(key).is_none(),
            "unset {key} must be absent; {}",
            shown(&payload)
        );
        assert!(payload["provenance"]["defaults"].get(key).is_none(), "unset {key} has no origin");
    }

    let lines = case.text_defaults();
    assert_text_line(&lines, "attempts: 4 [global]");
    assert_text_line(&lines, "invocations_per_day: 150 [global]");
    assert_text_line(&lines, "spend_per_day: 30.00 [global]");
}

/// A spend amount reports the number the key was written as, to the six
/// decimal places it is held to, and never the micro-units it is held in; the
/// text prints the bare decimal `rhei validate` prints. §FS-rhei-budgets.9.1
#[test]
#[ignore = "red until #890: the roster prints null for a fractional spend_per_day; \
            implement removes this"]
fn roster_reports_a_fractional_spend_in_settings_units() {
    for (written, value, text) in
        [("9.5", 9.5, "9.50"), ("12.345678", 12.345678, "12.345678"), ("0.0005", 0.0005, "0.0005")]
    {
        let settings = format!(r#"{{"defaults":{{"spend_per_day":{written}}}}}"#);
        let case = Bounds::new("roster-bounds-spend", None, Some(&settings));

        assert_spend(&case.json(), value, "project");
        assert_text_line(&case.text_defaults(), &format!("spend_per_day: {text} [project]"));
    }
}

/// An explicit `null` stays `null` with the layer that wrote it, and a bound no
/// layer supplies stays absent from both objects. §FS-rhei-budgets.9.1
#[test]
fn roster_keeps_an_explicit_bound_clear_and_omits_an_unset_bound() {
    let case = Bounds::new(
        "roster-bounds-clear",
        None,
        Some(r#"{"defaults":{"transition_limit":null,"spend_per_day":null}}"#),
    );

    let payload = case.json();
    for key in ["transition_limit", "spend_per_day"] {
        assert_eq!(
            payload["defaults"][key],
            Value::Null,
            "explicit clear of {key}; {}",
            shown(&payload)
        );
        assert_eq!(payload["provenance"]["defaults"][key], "project");
    }
    for key in ["invocations_per_day", "invocation_lifetime_max"] {
        assert!(
            payload["defaults"].get(key).is_none(),
            "unset {key} must be absent; {}",
            shown(&payload)
        );
        assert!(payload["provenance"]["defaults"].get(key).is_none(), "unset {key} has no origin");
    }

    let lines = case.text_defaults();
    assert_text_line(&lines, "transition_limit: null [project]");
    assert_text_line(&lines, "spend_per_day: null [project]");
    assert!(
        lines.iter().all(|line| !line.starts_with("invocation")),
        "unset bounds must not be printed:\n{}",
        lines.join("\n")
    );
}

const CLAMP_MACHINE: &str = r#"{"defaults":{"invocations_per_day":100}}"#;
const CLAMP_PROJECT: &str = r#"{"defaults":{"invocations_per_day":150}}"#;

/// A project count above the machine's reports the project's value, not the
/// clamp: the roster performs no second merge. §FS-rhei-budgets.9.1
#[test]
#[ignore = "red until #890: the roster prints null for a project count the machine clamps; \
            implement removes this"]
fn roster_reports_the_merged_project_count_not_the_machine_clamp() {
    let case = Bounds::new("roster-bounds-clamp", Some(CLAMP_MACHINE), Some(CLAMP_PROJECT));

    assert_count(&case.json(), "invocations_per_day", 150, "project");
    assert_text_line(&case.text_defaults(), "invocations_per_day: 150 [project]");
}

/// The same case names the project as the origin, while the bound in force,
/// clamped to the machine's value, is what `rhei validate` reports.
/// §FS-rhei-budgets.9.1 §FS-rhei-budgets.2
#[test]
fn roster_names_the_project_for_a_count_validate_reports_clamped() {
    let case = Bounds::new("roster-bounds-clamp-origin", Some(CLAMP_MACHINE), Some(CLAMP_PROJECT));

    let payload = case.json();
    assert_eq!(payload["provenance"]["defaults"]["invocations_per_day"], "project");

    let validate = CliRun::from(
        &rhei_command(&case.home)
            .current_dir(&*case.root)
            .arg("validate")
            .arg(&case.plan)
            .output()
            .expect("rhei validate should execute"),
    );
    assert_success(&validate);
    let report = format!("{}{}", validate.stdout, validate.stderr);
    assert!(
        report.contains(
            "invocations_per_day: 100 (requested 150 by the project, limited by machine settings)"
        ),
        "rhei validate reports the clamped bound in force:\n{report}"
    );
}
