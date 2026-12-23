//! The installed reference cannot drift from the parser. Its example is read
//! from the installed skill and loaded by the built binary, and every name the
//! binary's refusals list — the block's fields, a question's, an option's, the
//! kinds, a route's, and each template field's placeholders — is a name the
//! reference gives. agent-grounds/rhei#891 had a reader learn these from the
//! refusals alone; now a refusal and the reference say the same.
//! The example's `display` is also a path a state's `outputs:` can declare, so
//! a ticket that writes it enters the gate.
//! §FS-rhei-state-machine-writer.3.5.5 §FS-rhei-state-machine-writer.3.5.1
//! §FS-rhei-state-machine-writer.3.5.2 §FS-rhei-state-machine-writer.3.5.3

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_yaml::{Mapping, Value};

use super::gate_skill_support::*;
use super::gate_support::GateFixture;
use super::*;

const EXAMPLE_OPEN: &str = "<!-- rhei:gate-example -->";
const EXAMPLE_CLOSE: &str = "<!-- /rhei:gate-example -->";

/// The one fenced `yaml` block between the example's markers.
/// §FS-rhei-state-machine-writer.3.5.5
fn example_block(agent: &str, reference: &str) -> String {
    assert_eq!(
        reference.matches(EXAMPLE_OPEN).count(),
        1,
        "{agent}: references/gate.md opens exactly one example with {EXAMPLE_OPEN}"
    );
    let start = reference.find(EXAMPLE_OPEN).expect("counted above") + EXAMPLE_OPEN.len();
    let end = reference[start..]
        .find(EXAMPLE_CLOSE)
        .unwrap_or_else(|| panic!("{agent}: the example closes with {EXAMPLE_CLOSE}"))
        + start;
    let marked = reference[start..end].trim();
    let body = marked
        .strip_prefix("```yaml\n")
        .and_then(|rest| rest.strip_suffix("```"))
        .unwrap_or_else(|| panic!("{agent}: the marked example is one ```yaml block:\n{marked}"));
    assert!(!body.contains("```"), "{agent}: the marked example is one block:\n{marked}");
    body.to_string()
}

/// What every machine around the example declares besides its states, edges and profile.
const MACHINE_FRAME: &str =
    "{ name: gate-skill-example, version: 1, node_policy: { root: default, default: default } }";

/// A machine whose `states:` holds `example` as it is, with an edge from it to
/// each route's target and every other target a final state.
fn machine_around(agent: &str, example: &str) -> Value {
    let parsed: Mapping = serde_yaml::from_str(example)
        .unwrap_or_else(|err| panic!("{agent}: the example parses as YAML ({err}):\n{example}"));
    assert_eq!(parsed.len(), 1, "{agent}: the example's one top-level key is its state");
    let (name, state) = parsed.iter().next().expect("one entry");
    let name = name.as_str().expect("a state name").to_string();
    assert_eq!(state["gating"], Value::Bool(true), "{agent}: the example state is a gate");
    let gate = &state["gate"];
    for field in ["display", "questions", "routes"] {
        assert!(!gate[field].is_null(), "{agent}: the example's `gate:` uses `{field}`");
    }
    let routes = gate["routes"].as_sequence().expect("routes is a list");
    let last = routes.last().expect("the example has routes");
    assert!(last["when"].is_null(), "{agent}: the example's last route is the fallback");

    let targets: BTreeSet<String> =
        routes.iter().map(|route| route["to"].as_str().expect("a `to`").to_string()).collect();
    let mut states = Mapping::new();
    states.insert(name.clone().into(), state.clone());
    let mut transitions = Vec::new();
    for target in &targets {
        if *target != name {
            let final_state: Value =
                serde_yaml::from_str("{ final: true, description: Reached by a route }")
                    .expect("a final state");
            states.insert(target.clone().into(), final_state);
        }
        transitions.push(
            serde_yaml::from_str::<Value>(&format!(
                "{{ from: {name}, to: {target}, description: A route's edge }}"
            ))
            .expect("an edge"),
        );
    }
    let allowed: Vec<Value> = std::iter::once(name.clone())
        .chain(targets)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(Value::from)
        .collect();
    let mut machine: Mapping = serde_yaml::from_str(MACHINE_FRAME).expect("the machine's frame");
    machine.insert("states".into(), Value::Mapping(states));
    machine.insert("transitions".into(), Value::Sequence(transitions));
    let mut profile = Mapping::new();
    profile.insert("initial".into(), name.into());
    profile.insert("allowed".into(), Value::Sequence(allowed));
    let mut profiles = Mapping::new();
    profiles.insert("default".into(), Value::Mapping(profile));
    machine.insert("profiles".into(), Value::Mapping(profiles));
    Value::Mapping(machine)
}

fn write_machine(dir: &Path, name: &str, machine: &Value) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, serde_yaml::to_string(machine).expect("serialize")).expect("write machine");
    path
}

/// The example in the installed reference loads as it is, and the same machine
/// with an unknown field planted in its `gate:` does not — so it is the gate
/// block's validation that accepted it. §FS-rhei-state-machine-writer.3.5.5
#[test]
fn the_installed_example_is_a_gate_the_binary_accepts() {
    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let example = example_block(agent, &gate_reference(agent, &dir));
        let scratch = unique_temp_dir("gate-skill-example");
        let mut machine = machine_around(agent, &example);

        let accepted = load_machine(&write_machine(&scratch, "states.yaml", &machine));
        assert!(
            accepted.status.success(),
            "{agent}: `rhei states` refuses the installed example:\n{}\n{example}",
            accepted.stderr
        );

        let state = machine["states"]
            .as_mapping_mut()
            .and_then(|states| states.values_mut().find(|state| state["gating"] == true))
            .expect("the gate state");
        state["gate"].as_mapping_mut().expect("a gate").insert("bogus".into(), 1.into());
        let planted = load_machine(&write_machine(&scratch, "planted.yaml", &machine));
        assert!(!planted.status.success(), "{agent}: a planted field is refused");
        assert!(planted.stderr.contains("unknown field `bogus`"), "{}", planted.stderr);
    }
}

/// The state put before the example's gate: a name no route of the example takes.
const PRIOR: &str = "before-gate";

/// The rhei, and the one ticket, of the plan the prior state's ticket sits in.
const RHEI: &str = "example";
const TICKET_LOCAL: &str = "1";

/// [`machine_around`] the example, plus [`PRIOR`]: the state before the gate,
/// which declares the example's `display` verbatim among its `outputs:`, as the
/// text beside the example says to, and has the one edge into the gate.
fn machine_with_prior(agent: &str, example: &str) -> (Value, String, String) {
    let mut machine = machine_around(agent, example);
    let (gate, display) = machine["states"]
        .as_mapping()
        .and_then(|states| states.iter().find(|(_, state)| state["gating"] == true))
        .map(|(name, state)| (name.as_str().expect("a name"), state["gate"]["display"].as_str()))
        .map(|(name, display)| (name.to_string(), display.expect("a `display` path").to_string()))
        .expect("the gate state");
    let prior: Value = serde_yaml::from_str(&format!(
        "{{ description: Writes what the gate shows, outputs: [{{ name: shown, path: '{display}' }}] }}"
    ))
    .expect("the prior state");
    let states = machine["states"].as_mapping_mut().expect("states");
    assert!(states.insert(PRIOR.into(), prior).is_none(), "{agent}: {PRIOR} is a new state");
    let edge = format!("{{ from: {PRIOR}, to: {gate}, description: Into the gate }}");
    let transitions = machine["transitions"].as_sequence_mut().expect("transitions");
    transitions.push(serde_yaml::from_str(&edge).expect("an edge"));
    let profile = &mut machine["profiles"]["default"];
    profile["initial"] = PRIOR.into();
    profile["allowed"].as_sequence_mut().expect("allowed").push(PRIOR.into());
    (machine, gate, display)
}

/// `path` with each placeholder a path field takes set to its value for the
/// plan's one ticket at `gate`. §FS-rhei-gate-brief.1.1
fn resolved_for_ticket(path: &str, gate: &str) -> String {
    path.replace("{task_id}", &format!("{RHEI}.{TICKET_LOCAL}"))
        .replace("{task_id_local}", TICKET_LOCAL)
        .replace("{rhei_id}", RHEI)
        .replace("{state}", gate)
}

/// The sentence after the example that says to declare its `display` among the
/// earlier state's `outputs:`. §FS-rhei-state-machine-writer.3.5.5
fn outputs_advice(agent: &str, reference: &str) -> String {
    let after = reference.split_once(EXAMPLE_CLOSE).expect("the example closes").1;
    items(&prose(after))
        .iter()
        .flat_map(|item| item.split(". "))
        .find(|sentence| sentence.contains("`outputs:`"))
        .unwrap_or_else(|| panic!("{agent}: no sentence after the example names `outputs:`"))
        .to_string()
}

/// Followed as written, the text beside the example makes a machine that
/// works: the state before the gate declares the example's `display` among its
/// `outputs:`, keeping `{task_id}` because `{state}` there names that state and
/// not the gate, a ticket there writes that file, `rhei transition` takes it
/// into the gate, and `rhei gate show` reads the file. agent-grounds/rhei#891's
/// first example used a `display` that an `outputs:` path does not resolve, so
/// the ticket could never leave the state before the gate.
/// §FS-rhei-state-machine-writer.3.5.5
#[test]
fn a_ticket_that_writes_the_example_display_as_an_output_enters_the_gate() {
    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let advice = outputs_advice(agent, &reference);
        for spelling in ["`{task_id}`", "`{state}`"] {
            assert!(
                advice.contains(spelling),
                "{agent}: the `outputs:` advice names {spelling}:\n{advice}"
            );
        }
        let example = example_block(agent, &reference);
        let (machine, gate, display) = machine_with_prior(agent, &example);
        let dir = unique_temp_dir("gate-skill-prior");
        let fx = GateFixture { home: dir.join(".home"), dir };
        fx.write("states.yaml", &serde_yaml::to_string(&machine).expect("serialize"));
        fx.write(
            &format!("{RHEI}.rhei.md"),
            &format!("# Rhei: Example\n\n## Tasks\n\n### Task {TICKET_LOCAL}: Draft it\n**State:** {PRIOR}\n"),
        );
        let shown = resolved_for_ticket(&display, &gate);
        fx.write(&shown, "# What the person reads\n");

        let ticket = format!("{RHEI}.{TICKET_LOCAL}");
        let entered = fx.transition(&ticket, PRIOR, &gate);
        assert!(
            entered.status.success(),
            "{agent}: a ticket that wrote {shown} cannot enter `{gate}` when {PRIOR} declares \
             the example's display `{display}` as an output:\n{}",
            entered.stderr
        );
        let brief = fx.gate_json(&["show", &ticket]);
        assert_eq!(brief["display"]["path"], shown.as_str(), "{agent}: {brief:#}");
        assert_eq!(brief["display"]["readable"], true, "{agent}: {brief:#}");
        assert!(brief["display"]["problem"].is_null(), "{agent}: {brief:#}");
        assert!(!brief["problems"].to_string().contains(&shown), "{agent}: {brief:#}");
    }
}

/// A gate with an edge to each of two targets; `BODY` is its `gate:` block.
const PROBE_MACHINE: &str = "name: gate-skill-probe
version: 1
states:
  human-review:
    gating: true
    description: A person rules
    gate:
BODY
  completed: { final: true, description: Done }
  drafting: { final: true, description: Back }
transitions:
  - { from: human-review, to: completed, description: a }
  - { from: human-review, to: drafting, description: b }
profiles:
  default: { initial: human-review, allowed: [human-review, completed, drafting] }
node_policy: { root: default, default: default }
";

/// [`PROBE_MACHINE`] with `body`, indented under its `gate:`.
fn probe_machine(body: &str) -> String {
    let body: Vec<String> = body.lines().map(|line| ["      ", line].concat()).collect();
    PROBE_MACHINE.replace("BODY", &body.join("\n"))
}

/// What the binary says when it refuses `body` as a `gate:` block.
fn refusal(body: &str) -> String {
    let scratch = unique_temp_dir("gate-skill-probe");
    let path = scratch.join("states.yaml");
    fs::write(&path, probe_machine(body)).expect("write probe machine");
    let refused = load_machine(&path);
    assert!(!refused.status.success(), "the binary refuses:\n{body}");
    refused.stderr
}

/// The placeholders a refusal of an unknown one lists after `it may use`.
fn allowed_placeholders(stderr: &str) -> BTreeSet<String> {
    let listed = stderr
        .split_once("it may use ")
        .unwrap_or_else(|| panic!("the refusal lists what the field may use:\n{stderr}"))
        .1;
    placeholders(listed.lines().next().unwrap_or(listed))
}

/// The names the binary refuses an unknown one with are the names the
/// reference gives; each template field's placeholders are its row's.
/// §FS-rhei-state-machine-writer.3.5.1 §FS-rhei-state-machine-writer.3.5.2
/// §FS-rhei-state-machine-writer.3.5.3
#[test]
fn the_reference_names_what_the_binary_refuses_with() {
    let fields = expected_names(&refusal("bogus: 1"));
    let question =
        expected_names(&refusal("questions:\n  - { id: a, kind: text, prompt: x, bogus: 1 }"));
    let option = expected_names(&refusal(
        "questions:\n  - { id: a, kind: choice, prompt: x, options: [{ value: a, bogus: 1 }, { value: b }] }",
    ));
    let kinds = expected_names(&refusal("questions:\n  - { id: a, kind: bogus, prompt: x }"));
    let route = expected_names(&refusal("routes:\n  - { to: completed, bogus: 1 }"));
    let allowed: Vec<(&str, BTreeSet<String>)> = [
        ("display", "display: runtime/{ticket}.md"),
        ("request", "request: runtime/{ticket}.json"),
        ("title", "title: \"On {ticket}\""),
        ("summary", "summary: \"On {ticket}\""),
    ]
    .into_iter()
    .map(|(field, body)| (field, allowed_placeholders(&refusal(body))))
    .collect();

    let home = install_for_every_target();
    for (agent, dir) in skill_dirs(&home) {
        let reference = gate_reference(agent, &dir);
        let rows = field_rows(&reference);
        let mut names: Vec<&String> = rows.iter().map(|(name, _)| name).collect();
        names.sort_unstable();
        let mut parsed: Vec<&String> = fields.iter().collect();
        parsed.sort_unstable();
        assert_eq!(names, parsed, "{agent}: field table vs parser, one row per field");

        let text = prose(&reference);
        for name in question.iter().chain(&option).chain(&kinds).chain(&route) {
            assert!(text.contains(&format!("`{name}`")), "{agent}: the prose names `{name}`");
        }
        for (field, expected) in &allowed {
            let row = &rows.iter().find(|(name, _)| name == field).expect("a row").1;
            assert_eq!(&placeholders(row), expected, "{agent}: `{field}` row vs refusal:\n{row}");
        }
    }
}
