// Outside the TUI only `format_iso8601_utc` converts epoch days to a civil date by hand; the
// agent log's `started:`/`ended:` (§FS-rhei-agents.8.2) and the callback context's
// `transition.timestamp` (§FS-rhei-transitions.1) both come from it.

mod utc_instant_format {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    /// The instant `secs` after the Unix epoch, as the shared formatter writes it.
    fn at(secs: u64) -> String {
        format_iso8601_utc(UNIX_EPOCH + Duration::from_secs(secs))
    }

    // Each epoch-second constant below is `date -u -d <instant> +%s`, not the code under test.

    #[test]
    fn format_iso8601_utc_renders_a_leap_day() {
        // date -u -d 2024-02-29T23:59:59Z +%s = 1709251199
        assert_eq!(at(1_709_251_199), "2024-02-29T23:59:59Z");
    }

    #[test]
    fn format_iso8601_utc_renders_the_400_year_leap_day() {
        // date -u -d 2000-02-29T12:00:00Z +%s = 951825600
        assert_eq!(at(951_825_600), "2000-02-29T12:00:00Z");
    }

    #[test]
    fn format_iso8601_utc_has_no_february_29_in_a_plain_century_year() {
        // date -u -d 2100-03-01T00:00:00Z +%s = 4107542400; the second before is still Feb 28.
        assert_eq!(at(4_107_542_400), "2100-03-01T00:00:00Z");
        assert_eq!(at(4_107_542_399), "2100-02-28T23:59:59Z");
    }

    #[test]
    fn format_iso8601_utc_rolls_over_a_year_end() {
        // date -u -d 1999-12-31T23:59:59Z +%s = 946684799
        assert_eq!(at(946_684_799), "1999-12-31T23:59:59Z");
        assert_eq!(at(946_684_800), "2000-01-01T00:00:00Z");
    }

    #[test]
    fn format_iso8601_utc_clamps_an_instant_before_the_epoch_to_the_epoch() {
        let before = UNIX_EPOCH
            .checked_sub(Duration::from_secs(1))
            .expect("the platform represents an instant before the epoch");
        assert_eq!(format_iso8601_utc(before), "1970-01-01T00:00:00Z");
    }

    /// The file holding `format_iso8601_utc`, whose day-to-civil conversion is the one hand-rolled
    /// copy the guard allows outside the TUI.
    const SHARED_FORMATTER: &str = "cli/agent_command.rs";

    /// Hinnant's forward shift, the signature of a day-to-civil conversion: `days + 719_468`,
    /// `719_468 + days`, or his published `z += 719468;`. The inverse, `- 719_468` in a date
    /// parser, is a different job and does not match.
    const FORWARD_SHIFT: &str = r"\+=?\s*719_?468|719_?468\s*\+";

    #[test]
    fn forward_shift_pattern_catches_each_spelling_and_spares_the_inverse() {
        let forward_shift = regex::Regex::new(FORWARD_SHIFT).expect("forward shift pattern");
        for copy in
            ["let z = days + 719_468;", "let z = 719_468 + days;", "z += 719468;", "z += 719_468;"]
        {
            assert!(forward_shift.is_match(copy), "the guard must catch `{copy}`");
        }
        let inverse = "Some(era * 146_097 + doe - 719_468)";
        assert!(!forward_shift.is_match(inverse), "the guard must leave `{inverse}` alone");
    }

    /// Every source file of this crate as (path under `src/`, `/`-separated; full path).
    /// Test fixtures are skipped, and so is the TUI, whose copies are agent-grounds/rhei#805's.
    fn non_tui_sources(
        dir: &std::path::Path,
        under: &str,
        found: &mut Vec<(String, std::path::PathBuf)>,
    ) {
        for entry in std::fs::read_dir(dir).expect("read source dir") {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
            let relative = if under.is_empty() { name.clone() } else { format!("{under}/{name}") };
            if path.is_dir() {
                if name != "rhei_tui" {
                    non_tui_sources(&path, &relative, found);
                }
            } else if name.ends_with(".rs") && !name.starts_with("tests_") {
                found.push((relative, path));
            }
        }
    }

    /// Fails while a file outside the TUI, other than the shared formatter's, carries a
    /// hand-rolled day-to-civil conversion ([`FORWARD_SHIFT`]), naming each one with its lines.
    /// A conversion a date crate does is not a copy and is not looked for. A second copy is how
    /// the agent log and the transition context could come to disagree about one instant
    /// (§FS-rhei-agents.8.2, §FS-rhei-transitions.1).
    #[test]
    fn utc_calendar_conversion_lives_only_in_the_shared_formatter() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut sources = Vec::new();
        non_tui_sources(&src, "", &mut sources);
        assert!(
            sources.len() > 200,
            "the scan found only {} files; has the layout changed?",
            sources.len()
        );

        let forward_shift = regex::Regex::new(FORWARD_SHIFT).expect("forward shift pattern");
        let mut holders = std::collections::BTreeMap::new();
        for (relative, path) in &sources {
            let source = std::fs::read_to_string(path).expect("read source file");
            let lines: Vec<String> = source
                .lines()
                .enumerate()
                .filter(|(_, line)| !line.trim_start().starts_with("//"))
                .filter(|(_, line)| forward_shift.is_match(line))
                .map(|(index, _)| (index + 1).to_string())
                .collect();
            if !lines.is_empty() {
                holders.insert(relative.clone(), lines.join(","));
            }
        }

        let files: Vec<&str> = holders.keys().map(String::as_str).collect();
        let listing: Vec<String> =
            holders.iter().map(|(file, lines)| format!("{file}:{lines}")).collect();
        assert!(
            files == [SHARED_FORMATTER],
            "outside the TUI, the one hand-rolled epoch-day to civil-date conversion belongs in \
             {SHARED_FORMATTER} (`format_iso8601_utc`), so the agent log and the transition \
             context write an instant the same way (§FS-rhei-agents.8.2, \
             §FS-rhei-transitions.1); call it instead of converting by hand. \
             {} file(s) outside the TUI convert:\n  {}",
            files.len(),
            listing.join("\n  ")
        );
    }
}
