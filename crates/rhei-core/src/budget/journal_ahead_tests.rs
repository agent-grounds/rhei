//! Classifier boundaries for #798, without depending on future production types.
//! §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.5.4

use super::classify::{classify, Reading, Sides};
use super::journal::replay_chain;
use super::test_support::{audit, Case};
use super::{AppliedEdge, Inspection};
use std::fs;

fn history(case: &Case) -> Vec<u8> {
    let mut journal = case.open();
    journal
        .charge_travel(
            &AppliedEdge {
                ticket: &case.ticket(),
                display_id: "plan.1",
                from: "work",
                to: "review",
                reservation: None,
                transition_limit: 80,
            },
            &audit(),
        )
        .unwrap();
    drop(journal);
    fs::read(case.journal_path()).unwrap()
}

fn shape(case: &Case, journal: Option<&[u8]>, witness: &[u8]) -> String {
    match classify(&Sides {
        root: case.root(),
        uuid: case.account.uuid(),
        witness_path: &case.witness_path(),
        journal,
        witness,
    }) {
        Reading::Absent => "absent".into(),
        Reading::Verified(_) => "verified".into(),
        Reading::Damaged(d, _) => d.damage.as_str().into(),
    }
}

#[test]
#[ignore = "red until #798: every nonempty whole-receipt prefix is journal_ahead; implement removes this"]
fn journal_ahead_every_nonempty_whole_prefix_is_unwitnessed() {
    let case = Case::new();
    let bytes = history(&case);
    let project = format!("panta:{}", case.account.uuid());
    replay_chain(&project, &bytes).expect("journal replays before comparison");
    for end in bytes.iter().enumerate().filter_map(|(n, b)| (*b == b'\n').then_some(n + 1)) {
        replay_chain(&project, &bytes[..end]).expect("whole witness prefix replays");
        let expected = if end == bytes.len() { "verified" } else { "journal_ahead" };
        assert_eq!(
            shape(&case, Some(&bytes), &bytes[..end]),
            expected,
            "valid journal with {}-byte whole prefix must not be chain_broken",
            end
        );
    }
}

#[test]
#[ignore = "red until #798: open and retirement share journal_ahead; implement removes this"]
fn journal_ahead_open_and_retirement_share_the_refusal_without_mutation() {
    let case = Case::new();
    let witness = fs::read(case.witness_path()).unwrap();
    let journal = history(&case);
    fs::write(case.witness_path(), &witness).unwrap();
    let Inspection::Damaged(diagnosis) = case.account.inspect().unwrap() else {
        panic!("damaged");
    };
    assert_eq!(diagnosis.damage.as_str(), "journal_ahead");
    let error = case.account.open(true).expect_err("never automatically adopts an extension");
    assert!(
        error.message.contains("ahead") && error.message.contains("plan.1"),
        "{}",
        error.message
    );
    let super::Retirement::RestoreInstead(retirement) = case.account.retire(&audit()).unwrap()
    else {
        panic!("forget must refuse a present own journal");
    };
    assert_eq!(retirement.damage.as_str(), "journal_ahead");
    assert_eq!(fs::read(case.witness_path()).unwrap(), witness);
    assert_eq!(fs::read(case.journal_path()).unwrap(), journal);
}

/// Existing behavior controls; these are expected to pass before #798.
#[test]
fn journal_ahead_controls_preserve_equality_adoption_absence_truncation_and_errors() {
    let case = Case::new();
    let bytes = history(&case);
    let first = bytes.iter().position(|b| *b == b'\n').unwrap() + 1;
    assert_eq!(shape(&case, Some(&bytes), &bytes), "verified");
    assert_eq!(shape(&case, Some(&bytes), b""), "verified", "missing/empty witness adoption");
    assert_eq!(shape(&case, Some(b""), b""), "absent");
    assert_eq!(shape(&case, None, b""), "absent");
    assert_eq!(shape(&case, None, &bytes), "journal_absent");
    assert_eq!(shape(&case, Some(b""), &bytes), "journal_truncated");
    assert_eq!(shape(&case, Some(&bytes[..first]), &bytes), "journal_truncated");
    assert_eq!(shape(&case, Some(b"invalid\n"), &bytes), "chain_broken");
    assert_eq!(
        shape(&case, Some(&bytes[..bytes.len() - 1]), &bytes[..first]),
        "chain_broken",
        "journal replay validity is necessary"
    );
    assert_eq!(
        shape(&case, Some(&bytes), &bytes[..first - 1]),
        "witness_torn",
        "byte prefix inside a receipt is not journal_ahead"
    );
}
