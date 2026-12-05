//! Unwitnessed receipt facts shared by inspection, refusal and retirement.
//! §FS-rhei-budgets.5.4.4 §AR-neural-admission.4

use super::ahead_charges::Charges;
use super::journal::{replay_chain, Replayed};
use super::{Damage, Diagnosis, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Recovery offers stay on one physical line in diagnostic renderers.
/// §FS-rhei-budgets.5.4.4 §FS-rhei-errors.2.1
pub const ACCEPT_LEAD_IN: &str = "accept the unwitnessed receipts with: ";
pub const DISCARD_LEAD_IN: &str = "discard the unwitnessed receipts with: ";

/// Display metadata belongs to the receipt itself, with identity/null fallback.
/// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10
#[derive(Clone, Debug, Serialize)]
pub struct UnwitnessedReceipt {
    pub sequence: u64,
    pub kind: String,
    pub ticket: Option<String>,
}

/// A replayed extension is evidence for an operator decision, not authority.
/// §FS-rhei-budgets.5.4.4
#[derive(Clone, Debug)]
pub struct Unwitnessed {
    pub receipts: Vec<UnwitnessedReceipt>,
    pub charges: Charges,
    pub headroom: Vec<serde_json::Value>,
    pub foreign_identities: Vec<serde_json::Value>,
    /// Include tickets named indirectly through reservation arms or ids, too.
    /// §FS-rhei-budgets.5.4.4
    tickets: BTreeSet<String>,
}

impl Unwitnessed {
    /// Derive charges from the same semantic replay used for admission, so
    /// duplicate transitions/settles and released reservations are not counted twice.
    /// §FS-rhei-budgets.5.4.4 §AR-neural-admission.5
    pub(crate) fn read(sides: &super::classify::Sides<'_>, journal: &Replayed) -> Result<Self> {
        let prefix = replay_chain(&format!("panta:{}", sides.uuid), sides.witness)?;
        let tail = &journal.receipts[prefix.receipts.len()..];
        let receipts: Vec<_> = tail
            .iter()
            .map(|r| UnwitnessedReceipt {
                sequence: r.sequence,
                kind: r.kind.clone(),
                ticket: r.payload["display_id"]
                    .as_str()
                    .or_else(|| r.payload["ticket_identity"].as_str())
                    .map(str::to_owned),
            })
            .collect();
        let mut headroom = Vec::new();
        let mut foreign_identities = Vec::new();
        let mut tickets: BTreeSet<_> = receipts.iter().filter_map(|r| r.ticket.clone()).collect();
        let display = |identity: &str| {
            journal
                .state
                .identities
                .get(identity)
                .and_then(|p| p["display_id"].as_str())
                .unwrap_or(identity)
                .to_owned()
        };
        for r in tail {
            if let Some(arms) = r.payload["reservations"].as_array() {
                for arm in arms {
                    if let Some(identity) = arm["ticket_identity"].as_str() {
                        tickets.insert(display(identity));
                    }
                }
            }
            if let Some(reservation) = r.payload["reservation_id"]
                .as_str()
                .and_then(|id| journal.state.reservations.get(id))
            {
                tickets.insert(display(&reservation.ticket));
            }
            if matches!(r.kind.as_str(), "adjust" | "release") {
                headroom.push(serde_json::json!({
                    "sequence": r.sequence, "kind": r.kind, "payload": r.payload
                }));
            }
            if r.kind == "identity" {
                if let Some(source) = r.payload["source_path"].as_str() {
                    let source = crate::platform::plain_path(PathBuf::from(source));
                    if !source.starts_with(sides.root) {
                        foreign_identities.push(serde_json::json!({
                            "sequence": r.sequence, "ticket": r.payload["display_id"],
                            "source_path": source
                        }));
                    }
                }
            }
        }
        Ok(Self {
            receipts,
            charges: Charges::read(&prefix.state, &journal.state)?,
            headroom,
            foreign_identities,
            tickets,
        })
    }

    /// Inclusive sequence range, equally useful for short and long tails.
    /// §FS-rhei-budgets.5.4.4
    pub fn range(&self) -> String {
        let first = self.receipts.first().expect("an extension has receipts").sequence;
        let last = self.receipts.last().expect("an extension has receipts").sequence;
        if first == last {
            first.to_string()
        } else {
            format!("{first}–{last}")
        }
    }

    /// One entry per kind and ticket, never per receipt, for work refusals.
    /// §FS-rhei-budgets.5.4.4
    fn summary(&self) -> String {
        let mut kinds = BTreeMap::<&str, usize>::new();
        for receipt in &self.receipts {
            *kinds.entry(&receipt.kind).or_default() += 1;
        }
        let kinds = kinds
            .iter()
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect::<Vec<_>>()
            .join(", ");
        let tickets = self.tickets.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
        format!("unwitnessed receipts {} ({kinds}; tickets: {tickets})", self.range())
    }
}

impl Diagnosis {
    /// Both counts, concise tail metadata and exact loss warning. Full details
    /// and commands belong to show and refused forget. §FS-rhei-budgets.5.4.4
    pub fn ahead_summary(&self) -> String {
        let tail = self.unwitnessed.as_ref().expect("journal_ahead has a tail");
        format!(
            "the journal verifies but runs ahead of the witness: journal {} receipts, witness {} \
             receipts; {}; copying the witness back would discard receipts {} without undoing task state",
            self.journal_receipts.unwrap_or_default(), self.history.receipts,
            tail.summary(), tail.range()
        )
    }

    /// The two originals live beside the witness, outside account cleanup;
    /// authority retirement preserves this entire directory. §FS-rhei-budgets.5.4.4
    pub fn reconciliation_kept(&self) -> (PathBuf, PathBuf) {
        (self.kept("unwitnessed-journal"), self.kept("unwitnessed-witness"))
    }

    /// Accept has the opposite direction from restore, so it has its own member.
    /// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10
    pub fn accept_command(&self) -> Option<String> {
        (self.damage == Damage::JournalAhead).then(|| self.reconciliation_command(true))
    }

    /// Offered only: never mutate either history while diagnosing it.
    /// §FS-rhei-budgets.5.4.4
    pub(super) fn reconciliation_command(&self, accept: bool) -> String {
        let (journal_kept, witness_kept) = self.reconciliation_kept();
        crate::platform::reconciliation_command(
            &self.journal,
            &self.witness,
            &journal_kept,
            &witness_kept,
            accept,
        )
    }
}
