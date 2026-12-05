//! Seed a project's budget account with one reservation another execution root owns,
//! through the journal API itself, so the receipts are the ones a run appends:
//! `unstarted` is a run between its admission and its spawn, `started` one whose
//! agent is still running. §FS-rhei-budgets.6.2
//!
//! ```text
//! budget-reservation-fixture <project-root> <owner-execution-root> <started|unstarted> <attempt>
//! ```
//!
//! `HOME`, `XDG_STATE_HOME` and `RHEI_BUDGET_NOW` are the test's, the same ones it
//! hands `rhei`, so the account's witness lands where the binary looks for it. The
//! reservation id is printed on stdout.

use std::path::PathBuf;

use rhei_core::budget::{built_in, Account, AdmissionRequest, Arm, Audit, EffectiveBounds};

/// The owner's one ticket; its uuid only has to be well formed.
const OWNER_TICKET: &str = "11111111-1111-4111-8111-111111111111";

fn main() {
    let mut args = std::env::args().skip(1);
    let project = PathBuf::from(args.next().expect("project root"));
    let owner = args.next().expect("owner execution root");
    let started = match args.next().as_deref() {
        Some("started") => true,
        Some("unstarted") => false,
        other => panic!("the third argument is started or unstarted, not {other:?}"),
    };
    let attempt = args.next().expect("attempt identity");
    let audit = Audit {
        actor: "budget-reservation-fixture".into(),
        written_at: std::env::var("RHEI_BUDGET_NOW").expect("RHEI_BUDGET_NOW"),
        reason: "a reservation the owner's live run holds".into(),
        argv: vec!["budget-reservation-fixture".into()],
    };
    let account = match Account::locate(&project).expect("locate the account") {
        Some(account) => account,
        None => Account::establish(&project, &audit).expect("establish the account").0,
    };
    let mut journal = account.open(true).expect("open the account");
    let ticket = account.ticket_identity(OWNER_TICKET);
    let source = PathBuf::from(&owner).join("owner.rhei.md");
    std::fs::write(&source, "# Rhei: Owner\n").expect("write the owner's plan");
    if !journal.identity_installed(&ticket) {
        journal.bind_ticket(&ticket, "owner.1", &source, &audit).expect("bind the ticket");
    }
    let arms = [Arm { attempt_identity: &attempt, descendant_envelope: 0 }];
    let request = AdmissionRequest {
        ticket_identity: &ticket,
        display_id: "owner.1",
        project_label: "owner",
        execution_root: &owner,
        arms: &arms,
        parent_reservation: None,
        travel: false,
        spend_reserve_micro: built_in::SPEND_RESERVE,
        spend_currency: "USD",
    };
    let bounds = EffectiveBounds {
        transition_limit: 80,
        invocations_per_day: 200,
        spend_per_day: built_in::SPEND_PER_DAY,
    };
    let group = journal.reserve(&request, bounds, &audit).expect("reserve");
    if started {
        journal.record_start(&group.reservation_ids[0], true, &audit).expect("record the start");
    }
    println!("{}", group.reservation_ids[0]);
}
