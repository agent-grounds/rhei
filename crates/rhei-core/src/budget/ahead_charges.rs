//! Charges at both sides of an unwitnessed extension, from semantic replay.
//! §FS-rhei-budgets.5.4.4 §AR-neural-admission.5

use super::replay::State;
use super::{Counter, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Before and after remain explicit: release or settle can lower exposure,
/// and a transition already recorded cannot be charged twice.
/// §FS-rhei-budgets.5.4.4
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub witness: Counter,
    pub journal: Counter,
}

impl Change {
    fn new(witness: Counter, journal: Counter) -> Self {
        Self { witness, journal }
    }

    /// Units stay in the bound's units; spend is formatted by the caller.
    /// §FS-rhei-budgets.5.4.4
    fn counts(&self) -> String {
        format!(
            "witness {} consumed + {} reserved; journal {} consumed + {} reserved",
            self.witness.consumed,
            self.witness.reserved,
            self.journal.consumed,
            self.journal.reserved
        )
    }
}

/// Invocation windows and spend days are kept separately: spend is always
/// daily even when an adjustment makes invocations lifetime.
/// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.3.4
#[derive(Clone, Debug, Serialize)]
pub struct Charges {
    pub transitions: BTreeMap<String, Change>,
    pub lifetime_invocations: Change,
    pub invocations_by_day: BTreeMap<String, Change>,
    pub spend_micro_by_day: BTreeMap<String, Change>,
    pub currency: Option<String>,
    pub witness_contract: serde_json::Value,
    pub journal_contract: serde_json::Value,
}

impl Charges {
    /// Compare replay counters rather than summing receipt names: reserve,
    /// start, release and idempotent settlement all affect the same balance.
    /// §FS-rhei-budgets.5.4.4 §AR-neural-admission.5
    pub(super) fn read(before: &State, after: &State) -> Result<Self> {
        let mut transitions = BTreeMap::new();
        let days: BTreeSet<_> = before
            .reservations
            .values()
            .chain(after.reservations.values())
            .map(|r| r.window.as_str())
            .collect();
        let mut invocations_by_day = BTreeMap::new();
        let mut spend_micro_by_day = BTreeMap::new();
        for day in days {
            let old = before.snapshot("", day)?;
            let new = after.snapshot("", day)?;
            spend_micro_by_day.insert(day.to_owned(), Change::new(old.spend, new.spend));
            invocations_by_day.insert(
                day.to_owned(),
                Change::new(before.counter(Some(day))?, after.counter(Some(day))?),
            );
        }
        let old = before.snapshot("", "")?;
        let new = after.snapshot("", "")?;
        let tickets: BTreeSet<_> = old.travel.keys().chain(new.travel.keys()).collect();
        for ticket in tickets {
            let witness = old.travel.get(ticket).copied().unwrap_or_default();
            let journal = new.travel.get(ticket).copied().unwrap_or_default();
            if witness != journal {
                let display = after
                    .identities
                    .get(ticket)
                    .and_then(|p| p["display_id"].as_str())
                    .unwrap_or(ticket);
                // Keep identity in the key so equal display ids cannot hide charges.
                transitions.insert(format!("{display} ({ticket})"), Change::new(witness, journal));
            }
        }
        Ok(Self {
            transitions,
            lifetime_invocations: Change::new(old.lifetime_invocations, new.lifetime_invocations),
            invocations_by_day,
            spend_micro_by_day,
            currency: after.currency.clone(),
            witness_contract: old.contract.to_json(),
            journal_contract: new.contract.to_json(),
        })
    }

    /// Both histories' charges in lifetime/day units make capacity returned by
    /// discard visible, including unsettled reservations and lowered exposure.
    /// §FS-rhei-budgets.5.4.4
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            "Unwitnessed charges: accept commits the journal balances; discard returns to the witness balances (and can return capacity):".into(),
            format!("  Invocations, lifetime: {}", self.lifetime_invocations.counts()),
            format!("  Invocation contract: witness {}; journal {}", self.witness_contract, self.journal_contract),
        ];
        for (ticket, change) in &self.transitions {
            lines.push(format!("  Transitions, ticket lifetime, {ticket}: {}", change.counts()));
        }
        for (day, change) in &self.invocations_by_day {
            lines.push(format!("  Invocations, UTC day {day}: {}", change.counts()));
        }
        let currency = self.currency.as_deref().unwrap_or("unfixed currency");
        for (day, change) in &self.spend_micro_by_day {
            lines.push(format!(
                "  Spend, UTC day {day}, {currency}: witness {} consumed + {} reserved; journal {} consumed + {} reserved",
                crate::money::format_bare(change.witness.consumed),
                crate::money::format_bare(change.witness.reserved),
                crate::money::format_bare(change.journal.consumed),
                crate::money::format_bare(change.journal.reserved),
            ));
        }
        if self.spend_micro_by_day.is_empty() {
            lines.push("  Spend per UTC day: 0 (no monetary reservations)".into());
        }
        lines
    }
}
