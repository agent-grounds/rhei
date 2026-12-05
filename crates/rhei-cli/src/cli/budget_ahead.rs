// Full unwitnessed-history inspection, shared by show and refused forget.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10 §AR-source-file-size.3

/// Full list and deliberate choices; work refusals use only the core summary.
/// Both commands keep the same originals and neither is a default.
/// §FS-rhei-budgets.5.4.4
fn budget_ahead_lines(diagnosis: &Diagnosis) -> Vec<String> {
    let tail = diagnosis.unwitnessed.as_ref().expect("journal_ahead has a tail");
    let mut lines = vec!["Unwitnessed receipts (not committed by the witness):".into()];
    for receipt in &tail.receipts {
        lines.push(format!(
            "  #{} {} ({})", receipt.sequence, receipt.kind,
            receipt.ticket.as_deref().unwrap_or("no ticket")
        ));
    }
    lines.extend(tail.charges.lines());
    for receipt in &tail.headroom {
        lines.push(format!(
            "  Headroom-changing {} #{}: {}", receipt["kind"].as_str().unwrap_or_default(),
            receipt["sequence"], receipt["payload"]
        ));
    }
    for receipt in &tail.foreign_identities {
        lines.push(format!(
            "  Foreign identity #{} ({}), source_path outside this root: {}",
            receipt["sequence"], receipt["ticket"].as_str().unwrap_or("no ticket"),
            receipt["source_path"].as_str().unwrap_or_default()
        ));
    }
    let (journal_kept, witness_kept) = diagnosis.reconciliation_kept();
    lines.extend([
        format!("Copying the witness back would discard receipts {}. Discard does not undo task state.", tail.range()),
        "Stop all account writers, inspect the tail, then deliberately choose accept or discard; neither is a default.".into(),
        format!("Both choices first keep the original journal at {} and original witness at {}.",
            journal_kept.display(), witness_kept.display()),
        "Accept commits everything in the tail, including changes beyond charges:".into(),
        format!("  {ACCEPT_LEAD_IN}{}", diagnosis.accept_command().unwrap_or_default()),
        "Discard returns to the witnessed balances while task files remain as they are:".into(),
        format!("  {DISCARD_LEAD_IN}{}", diagnosis.restore_command().unwrap_or_default()),
        format!("Then rerun {}.", help_subcommand_or_bare("budget show", "", "")),
    ]);
    lines
}
