// agent-grounds/rhei#897: on a fanned-out state every arm of a ticket is a
// writer of its own, so each keeps its own `rhei note` slot, a later ticket is
// given every arm's fact, and no arm's call reports a sibling's entry as its own.
//
// Its own part beside `note_agent_tests.rs`: that file drives one agent's trail
// line, and these drive every arm's under one `rhei run` that fans the state
// out. Each arm runs the command its own prompt prints, never one written here.

// §FS-rhei-note.2 §FS-rhei-memory.3.4 §FS-rhei-note.5.1 §FS-rhei-memory.4.2

use std::fs;

use super::note_store_support::{isolated_command, without_project_notes};
use super::*;

/// The fact the `alpha` arm leaves first.
const ALPHA: &str = "alpha: section 2 states the profiling overhead with no baseline.";

/// The fact the `beta` arm leaves.
const BETA: &str = "beta: figure 1 motivates with an example never measured.";

/// What the `alpha` arm says when it changes its mind.
const ALPHA_AGAIN: &str = "alpha: on a second look, table 3 omits the warm-up runs it discards.";

/// Task 1 is the fanned-out review; Task 2 is a later ticket, whose prompt is
/// what every later ticket is given. A single-file plan named `p`, so the
/// qualified ids are `p.1` and `p.2`.
const PLAN: &str = "# Rhei: Paper review\n\n## Tasks\n\n### Task 1: Review the motivation\n\
                    **State:** review\n\n### Task 2: Read what the reviewers left\n\
                    **State:** read-notes\n**Prior:** Task 1\n";

/// The stub agent: `agent.py <rhei-binary>`, prompt on stdin.
///
/// Every invocation keeps its prompt under `prompts/<state>-<arm>.md`. In
/// `review` it is one arm (`RHEI_MODEL` says which) and plays its turns of
/// `steps.json`, a list of `[arm, fact]` taken in order across both arms: each
/// turn waits for the one before it, takes the backticked `rhei note` command
/// from its own prompt's trail line, fills in `<fact>`, and runs it with the
/// binary under test. What each turn saw and what the verb said land in
/// `out/step-<n>.json`. Every invocation writes the result its prompt names.
const AGENT: &str = r#"import json
import shlex
import subprocess

rhei = sys.argv[1]
prompt = agent_prompt()
cwd = pathlib.Path.cwd()
state = re.search(r'^## State: (\S+)', prompt, re.M)
state = state.group(1) if state else 'unknown'
arm = env('RHEI_MODEL') if state == 'review' else 'later'
write(cwd / 'prompts' / (state + '-' + arm + '.md'), prompt)

trail = next(
    (line for line in prompt.splitlines() if line.startswith('- You may leave **one** note')),
    None,
)
found = re.search(r'`(rhei note [^`]*)`', trail or '')
steps = json.loads((cwd / 'steps.json').read_text(encoding='utf-8')) if state == 'review' else []
for index, (who, fact) in enumerate(steps):
    if who != arm:
        continue
    if index:
        before = cwd / 'out' / ('step-%d' % (index - 1))
        deadline = time.time() + 30
        while not before.exists() and time.time() < deadline:
            time.sleep(0.05)
    evidence = {
        'arm': arm,
        'trail': trail,
        'command': found.group(1) if found else None,
        'result': env('RHEI_RESULT_PATH'),
    }
    if found:
        words = shlex.split(found.group(1))
        done = subprocess.run(
            [rhei, *[fact if word == '<fact>' else word for word in words[1:]]],
            cwd=cwd,
            text=True,
            capture_output=True,
            stdin=subprocess.DEVNULL,
        )
        evidence.update(code=done.returncode, stdout=done.stdout, stderr=done.stderr)
    write(cwd / 'out' / ('step-%d.json' % index), json.dumps(evidence, indent=2) + '\n')
    write(cwd / 'out' / ('step-%d' % index), '')

result_path = env('RHEI_RESULT_PATH')
if result_path:
    write(result_path, arm + ' did its part of ' + state + '.\n')
"#;

/// The machine: `review` fans out over two mock targets, so its arms are keyed
/// `mock-alpha` and `mock-beta` (§FS-rhei-states.3.3); `read-notes` runs one
/// invocation, as most states do.
const MACHINE: &str = r#"name: note-fanout
version: 1
states:
  review:
    initial: true
    description: Two reviewers read the same paper, independently
    all_targets: ["mock:alpha", "mock:beta"]
    instructions: Review it, and leave one note the way Leaving a trail says to.
  read-notes:
    description: A later ticket
    agent: mock
    instructions: Read what the reviewers left.
  completed:
    final: true
    description: Done
transitions:
  - { from: review, to: completed }
  - { from: read-notes, to: completed }
"#;

/// One fanned-out run, read back: the project root, every turn's evidence in
/// `steps.json` order, and the later ticket's prompt.
struct Fanout {
    _dir: TestDir,
    root: PathBuf,
    steps: Vec<serde_json::Value>,
    later: String,
}

/// Lay the plan, the machine, the stub and `steps`, run the plan once, and read
/// back what every turn did and what the later ticket was given.
fn run_fanout(prefix: &str, steps: &[(&str, &str)]) -> Fanout {
    let dir = unique_temp_dir(prefix);
    let root = dir.to_path_buf();
    write_fixture_file(&root, "p.rhei.md", PLAN);
    write_fixture_file(&root, "states.yaml", MACHINE);
    write_fixture_file(
        &root,
        "steps.json",
        &serde_json::to_string(steps).expect("serialize the arms' turns"),
    );
    let agent = write_python_agent(&root, "agent.py", AGENT);
    let command = serde_json::to_string(&vec![
        python_command().to_string(),
        agent.display().to_string(),
        rhei_binary().display().to_string(),
    ])
    .expect("serialize the stub agent's command");
    let settings_dir = root.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings_dir).expect("settings directory");
    fs::write(
        settings_dir.join("settings.json"),
        format!(
            r#"{{
  "defaults": {{ "agent": "mock", "agent_timeout": "60s" }},
  "agents": {{ "mock": {{ "command": {command}, "stdin_prompt": true, "timeout": "60s" }} }}
}}"#
        ),
    )
    .expect("write settings");

    let output = isolated_command(&root)
        .current_dir(&root)
        .env("GIT_CEILING_DIRECTORIES", root.parent().expect("fixture has a temporary parent"))
        .args(["--state-machine", "states.yaml", "run", "p.rhei.md", "--no-tui", "--no-callbacks"])
        .output()
        .expect("rhei run should run");
    let run = CliRun::from(&output);
    assert_success(&run);

    let read = |path: PathBuf| {
        fs::read_to_string(&path).unwrap_or_else(|err| {
            panic!(
                "{} is missing ({err}); the run said:\n{}\n{}",
                path.display(),
                run.stdout,
                run.stderr
            )
        })
    };
    let steps = (0..steps.len())
        .map(|index| {
            let evidence = read(root.join("out").join(format!("step-{index}.json")));
            serde_json::from_str(&evidence).expect("a turn's evidence is JSON")
        })
        .collect();
    let later = read(root.join("prompts").join("read-notes-later.md"));
    Fanout { _dir: dir, root, steps, later }
}

/// A turn's string field, or `""` when the turn never got that far.
fn field<'a>(step: &'a serde_json::Value, name: &str) -> &'a str {
    step[name].as_str().unwrap_or_default()
}

/// The arm identity a turn's result fragment is keyed by: the file stem of
/// `runtime/results/<task-id>/<state>/<visit>/<identity>.md` (§FS-rhei-states.3.3).
fn fragment_identity(step: &serde_json::Value) -> String {
    let result = field(step, "result").replace('\\', "/");
    assert!(
        result.contains("runtime/results/p.1/review/1/"),
        "a fanned-out arm writes a result fragment, not the ticket's result; got {result:?}"
    );
    result.rsplit('/').next().unwrap_or_default().trim_end_matches(".md").to_string()
}

/// The note bullet a fanned-out arm is given, with its identity filled in.
/// §FS-rhei-memory.3.4
fn fanned_out_trail(task: &str, identity: &str) -> String {
    format!(
        "- You may leave **one** note for later tickets anywhere in this project: `rhei note \
         --task {task} --arm {identity} \"<fact>\"`, at most 3 lines, for something the next \
         ticket would otherwise rediscover. This state fans out, so the slot is this arm's own: \
         every other arm of this task has its own, and no other arm's call replaces yours. A \
         second call by this arm replaces it: `runtime/notes.md` keeps every record, and an \
         arm's last record there is its live one. Spending it on `--restate <id>` or `--strike \
         <id>` in place of the fact leaves you none of your own. Never edit `runtime/notes.md` \
         by hand."
    )
}

/// The note bullet every state that runs one invocation is given, byte for byte
/// as before arms existed. §FS-rhei-memory.3.4
fn single_trail(task: &str) -> String {
    format!(
        "- You may leave **one** note for later tickets anywhere in this project: `rhei note \
         --task {task} \"<fact>\"`, at most 3 lines, for something the next ticket would \
         otherwise rediscover. A second call replaces it: `runtime/notes.md` keeps every record, \
         and a task's last record there is its live one. Spending it on `--restate <id>` or \
         `--strike <id>` in place of the fact leaves you none of your own. Never edit \
         `runtime/notes.md` by hand."
    )
}

/// What a first record by `writer` prints. §FS-rhei-note.5
fn noted(writer: &str) -> String {
    format!("noted as {writer} \u{2014} 1 line, composed into later prompts from now on\n")
}

/// The later ticket's `### Project Notes` block, or a placeholder naming its absence.
fn project_notes(fanout: &Fanout) -> String {
    without_project_notes(&fanout.later).1.unwrap_or_else(|| "(no Project Notes block)".into())
}

/// §FS-rhei-note.2 §FS-rhei-memory.3.4 §FS-rhei-note.5.1: the ticket's own
/// scenario. Two arms of `p.1` each run the note command their own trail line
/// prints, one after the other; the later ticket must be given both facts,
/// each under its arm's writer token, and the second call must not say it
/// replaced anything. Each arm's trail line names `--arm` with the identity its
/// result fragment is keyed by, and the later, single-invocation ticket's trail
/// line is the one it was given before arms existed.
#[test]
fn each_arm_of_a_fanned_out_state_keeps_its_own_note() {
    let fanout = run_fanout("note-fanout-two-arms", &[("alpha", ALPHA), ("beta", BETA)]);
    let block = project_notes(&fanout);
    let mut gaps = Vec::new();

    for (arm, fact) in [("alpha", ALPHA), ("beta", BETA)] {
        let entry = format!("- [p.1@mock-{arm}] {fact}\n");
        if !block.contains(fact) {
            gaps.push(format!(
                "the later ticket lost the {arm} arm's fact: want {entry:?} in\n{block}"
            ));
        } else if !block.contains(&entry) {
            gaps.push(format!(
                "the {arm} arm's fact is not under its own writer token: want {entry:?}"
            ));
        }
    }
    for step in &fanout.steps {
        let (arm, said) = (field(step, "arm"), field(step, "stdout"));
        if said.contains("replacing") {
            gaps.push(format!(
                "the {arm} arm's call reports replacing an entry it never wrote: {said:?}"
            ));
        }
        let identity = fragment_identity(step);
        if identity != format!("mock-{arm}") {
            gaps.push(format!("the {arm} arm's fragment is keyed {identity:?}, not mock-{arm}"));
        }
        let command = format!("rhei note --task p.1 --arm {identity} \"<fact>\"");
        if field(step, "command") != command {
            gaps.push(format!(
                "the {arm} arm was told {:?}, not {command:?}",
                field(step, "command")
            ));
        }
        if field(step, "trail") != fanned_out_trail("p.1", &identity) {
            gaps.push(format!("the {arm} arm's trail line is {:?}", field(step, "trail")));
        }
        if said != noted(&format!("p.1@{identity}")) || step["code"] != 0 {
            gaps.push(format!(
                "the {arm} arm's call exited {} and said {said:?}; stderr {:?}",
                step["code"],
                field(step, "stderr")
            ));
        }
    }
    let later_trail =
        fanout.later.lines().find(|line| line.starts_with("- You may leave **one** note"));
    if later_trail != Some(single_trail("p.2").as_str()) {
        gaps.push(format!("off fan-out the trail line changed: {later_trail:?}"));
    }
    let store = fs::read_to_string(fanout.root.join("runtime/notes.md")).unwrap_or_default();
    let want = format!("- [p.1@mock-alpha] {ALPHA}\n- [p.1@mock-beta] {BETA}\n");
    if store != want {
        gaps.push(format!("runtime/notes.md is {store:?}, not {want:?}"));
    }

    assert!(gaps.is_empty(), "#897 stands:\n  {}", gaps.join("\n  "));
}

/// §FS-rhei-note.5.1 §FS-rhei-memory.4.2: an arm that notes twice is one writer
/// acting again. Its second call says `replacing its earlier entry` and
/// replaces that arm's entry alone; the sibling arm's call in between replaced
/// nothing, and the later ticket is given the sibling's fact and the arm's
/// second one, newest first.
#[test]
fn an_arms_second_note_replaces_only_its_own_entry() {
    let fanout = run_fanout(
        "note-fanout-second-call",
        &[("alpha", ALPHA), ("beta", BETA), ("alpha", ALPHA_AGAIN)],
    );
    let block = project_notes(&fanout);
    let mut gaps = Vec::new();

    let beta = format!("- [p.1@mock-beta] {BETA}\n");
    let alpha = format!("- [p.1@mock-alpha] {ALPHA_AGAIN}\n");
    match (block.find(&alpha), block.find(&beta)) {
        (Some(newest), Some(older)) if newest < older => {}
        _ => gaps.push(format!(
            "the later ticket must be given {alpha:?} then {beta:?}, newest first; got\n{block}"
        )),
    }
    if block.contains(ALPHA) {
        gaps.push(format!("the alpha arm's replaced fact is still composed:\n{block}"));
    }
    let said: Vec<&str> = fanout.steps.iter().map(|step| field(step, "stdout")).collect();
    let want = [
        noted("p.1@mock-alpha"),
        noted("p.1@mock-beta"),
        "noted as p.1@mock-alpha \u{2014} 1 line, replacing its earlier entry; composed into \
         later prompts from now on\n"
            .to_string(),
    ];
    if said != want {
        gaps.push(format!("the three calls said {said:#?}\nnot {want:#?}"));
    }

    assert!(gaps.is_empty(), "#897 stands:\n  {}", gaps.join("\n  "));
}

/// The map line naming the raw store in `prompt`, or `""` when it has none.
fn notes_map_line(prompt: &str) -> &str {
    prompt.lines().find(|line| line.starts_with("- Notes left for later tickets:")).unwrap_or("")
}

/// §FS-rhei-memory.3.4: a fanned-out arm, told its slot is its own, is told the
/// fold rule per writer on the map line beside its trail line, in the words the
/// overflow line uses (§FS-rhei-memory.4.5). The later ticket runs one
/// invocation, so its map line is the one it had before arms, byte for byte.
#[test]
fn a_fanned_out_arms_map_line_states_the_rule_per_writer() {
    let fanout = run_fanout("note-fanout-map-line", &[("alpha", ALPHA)]);
    // The path's spelling is the map's business (§FS-rhei-memory.3.4); the rule after it is this test's.
    let map = |prompt: &str| {
        let line = notes_map_line(prompt);
        line.split_once("notes.md` \u{2014} append-only; ").map_or("", |(_, rule)| rule).to_string()
    };

    for arm in ["alpha", "beta"] {
        let path = fanout.root.join("prompts").join(format!("review-{arm}.md"));
        let prompt = fs::read_to_string(&path).expect("each arm keeps its prompt");
        assert_eq!(
            map(&prompt),
            "each writer's last record there is its live one, each fan-out arm a writer apart \
             from its task",
            "the {arm} arm's map line: {:?}",
            notes_map_line(&prompt)
        );
    }
    assert_eq!(
        map(&fanout.later),
        "a task's last record there is its live one",
        "off fan-out the map line changed: {:?}",
        notes_map_line(&fanout.later)
    );
}
