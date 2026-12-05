//! External deliberate recovery preserves originals before replacing history.
//! §FS-rhei-budgets.5.4.4 §REQ-cross-platform.2

use super::Dialect;
use std::path::Path;

/// Refuse kept-name collisions and stop at any failed backup. Writers must be
/// stopped by the operator before running these external commands.
/// §FS-rhei-budgets.5.4.4
pub fn reconciliation_command(
    journal: &Path,
    witness: &Path,
    kept_journal: &Path,
    kept_witness: &Path,
    accept: bool,
) -> String {
    let dialect = Dialect::of_this_platform();
    let guard = |path: &Path| match dialect {
        // Include dangling symlinks in collision refusal, too.
        Dialect::Posix => format!("test ! -e {0} && test ! -L {0}", dialect.path(path)),
        // Not `if exist … (exit /b 1)`: cmd folds every `&& …` after it into the IF's own body.
        Dialect::Cmd => format!(
            "powershell -NoProfile -Command \"if (Test-Path -LiteralPath '{}') {{ exit 1 }}\"",
            path.display().to_string().replace('\'', "''")
        ),
    };
    let copy = |from: &Path, to: &Path| match dialect {
        Dialect::Posix => dialect.copy(from, to),
        Dialect::Cmd => format!("copy /B /Y {} {}", dialect.path(from), dialect.path(to)),
    };
    let (from, to) = if accept { (journal, witness) } else { (witness, journal) };
    [
        guard(kept_journal),
        guard(kept_witness),
        copy(journal, kept_journal),
        copy(witness, kept_witness),
        copy(from, to),
    ]
    .join(" && ")
}
