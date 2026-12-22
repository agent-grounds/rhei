//! `rhei instantiate <template> --into <rhei>.<task>` with a `**Prior:**`
//! between the template's own tickets written with its kind keyword, the form
//! rhei's writers emit: it is re-parented like the bare id, keyword kept, and
//! never resolved against the host's ticket of the same number (#889).
//! §FS-rhei-library.4.3 §FS-rhei-library.4
//!
//! The host's tickets are numbered 1 to 3 and the template's 1 and 2, so a
//! reference left with its template-local id names a real host ticket. That is
//! what turns the miss into a refusal (case A) or a silent mis-wiring (case B).

use std::path::{Path, PathBuf};

use super::into_support::*;
use super::*;

/// A Panta project whose member `release` has its own machine and the
/// numbered tickets `1`, `2` and `3`. Returns (temp dir, the rhei root).
fn numbered_host(prefix: &str) -> (TestDir, PathBuf) {
    let dir = unique_temp_dir(prefix);
    make_project(&dir);
    let root = dir.join("release");
    std::fs::create_dir_all(root.join("tasks")).expect("create host workspace");
    write_fixture_file(&root, "index.rhei.md", HOST_INDEX);
    write_fixture_file(&root, "states.yaml", HOST_MACHINE);
    for n in 1..=3 {
        write_fixture_file(
            &root.join("tasks"),
            &format!("00{n}-step-{n}.md"),
            &format!("### Task {n}: Release step {n}\n**State:** pending\n\nThe host's own ticket {n}.\n"),
        );
    }
    (dir, root)
}

/// Case A's machine: the template's tickets have a kind of their own, `review`,
/// routed by `by_type` — the setup a template placed with `--into` needs.
const REVIEW_KIND_MACHINE: &str = r#"name: security-review
version: 1
states:
  inspect:
    description: Inspect the component
    instructions: |
      Inspect {{component}} and write what you found.
  completed:
    final: true
    description: Done
  cancelled:
    final: true
    description: Abandoned
transitions:
  - from: inspect
    to: completed
  - from: "*"
    to: cancelled
profiles:
  security:
    initial: inspect
    allowed: [inspect, completed, cancelled]
node_policy:
  root: security
  default: security
  by_type:
    review: security
"#;

/// Lay the `security-review` template: two tickets of `kind` in `state`, the
/// second naming the first as `**Prior:** <Kind> 1`.
fn write_security_review(dir: &Path, machine: &str, kind: &str, state: &str) {
    let template = dir.join(".agent-grounds/rhei/templates/security-review");
    std::fs::create_dir_all(template.join("tasks")).expect("create template");
    write_fixture_file(
        &template,
        "template.yaml",
        "name: security-review\nversion: 1.0.0\ndescription: Review a component, one review after the other\ninputs:\n  - name: component\n    description: The component to review\n    type: string\n",
    );
    write_fixture_file(&template, "states.yaml", machine);
    write_fixture_file(
        &template,
        "index.rhei.md",
        &format!("# Rhei: Security review of {{{{component}}}}\n\n---\nstructure:\n  maxLevels: 2\n  nodeKinds:\n  - {kind}\n---\n\n## Overview\n\nTwo reviews, the second after the first.\n"),
    );
    let keyword = format!("{}{}", kind[..1].to_uppercase(), &kind[1..]);
    write_fixture_file(
        &template,
        "tasks/001-auth.md",
        &format!("### {keyword} 1: Review {{{{component}}}} authentication\n**State:** {state}\n\nReview how it authenticates.\n"),
    );
    write_fixture_file(
        &template,
        "tasks/002-storage.md",
        &format!("### {keyword} 2: Review {{{{component}}}} storage\n**State:** {state}\n**Prior:** {keyword} 1\n\nReview how it stores secrets.\n"),
    );
}

/// The ids `rhei list . --has-prior <id>` lists, in order.
fn dependents_of(dir: &Path, id: &str) -> Vec<String> {
    let listed = run_into(&["list", ".", "--has-prior", id], dir);
    assert_success(&listed);
    listed
        .stdout
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1)?.strip_suffix(':').map(str::to_owned))
        .collect()
}

/// The placed ticket waits on its own sibling, `release.2.1`, and not on the
/// host's `release.1` that its template-local id happens to share. The host
/// edge is checked first, so a mis-wiring is quoted by the ids it lists.
fn assert_waits_on_its_sibling(dir: &Path) {
    assert_eq!(
        dependents_of(dir, "release.1"),
        Vec::<String>::new(),
        "no placed ticket may depend on the host's own release.1"
    );
    assert_eq!(
        dependents_of(dir, "release.2.1"),
        vec!["release.2.2"],
        "the placed second review must depend on its sibling release.2.1"
    );
}

/// Case A, the report's: the template's tickets are `Review`s routed by
/// `by_type` and the second says `**Prior:** Review 1`. Placed under ticket 2
/// it is written `**Prior:** Review 2.1` and the plan validates — rather than
/// being refused because `Review 1` was resolved against the host's `Task 1`.
/// §FS-rhei-library.4.3
#[test]
#[ignore = "red until #889: placement is refused, `Review 1` resolved against the host's Task release.1; implement removes this"]
fn into_a_task_rewrites_a_prior_spelled_with_the_templates_own_kind() {
    let (dir, root) = numbered_host("into-keyword-prior-own-kind");
    write_security_review(&dir, REVIEW_KIND_MACHINE, "review", "inspect");

    let placed = run_into(
        &["instantiate", "security-review", "component=checkout", "--into", "release.2"],
        &dir,
    );
    assert_success(&placed);

    let parent = read(&root.join("tasks/002-step-2.md"));
    assert!(
        parent.contains(
            "#### Review 2.2: Review checkout storage\n**State:** inspect\n**Prior:** Review 2.1\n"
        ),
        "`**Prior:** Review 1` names the template's own ticket, so it is written \
         `**Prior:** Review 2.1`; got:\n{parent}"
    );
    assert_success(&run_into(&["validate", "release"], &dir));
    assert_waits_on_its_sibling(&dir);
}

/// Case B, the silent one: the template's tickets are `Task`s on a machine
/// identical to the host's, and the second says `**Prior:** Task 1`. Nothing
/// refuses a keyword that matches the host's `Task 1`, so the test pins the
/// dependency edge itself: today placement exits 0 and the plan validates while
/// the placed ticket waits on the host's step 1 instead of its sibling.
/// §FS-rhei-library.4.3
#[test]
#[ignore = "red until #889: placed release.2.2 depends on the host's release.1, not release.2.1; implement removes this"]
fn into_a_task_never_wires_a_keyworded_prior_to_the_hosts_ticket() {
    let (dir, root) = numbered_host("into-keyword-prior-host-kind");
    let machine = HOST_MACHINE.replacen("name: host", "name: security-review", 1);
    write_security_review(&dir, &machine, "task", "pending");

    let placed = run_into(
        &["instantiate", "security-review", "component=checkout", "--into", "release.2"],
        &dir,
    );
    assert_success(&placed);
    assert_success(&run_into(&["validate", "release"], &dir));

    assert_waits_on_its_sibling(&dir);
    let parent = read(&root.join("tasks/002-step-2.md"));
    assert!(
        parent.contains(
            "#### Task 2.2: Review checkout storage\n**State:** pending\n**Prior:** Task 2.1\n"
        ),
        "`**Prior:** Task 1` names the template's own ticket, so it is written \
         `**Prior:** Task 2.1`; got:\n{parent}"
    );
}
