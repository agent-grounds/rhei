/// Claude's dated reset, `resets <Mon> <d>, <h>[:<mm>]<am|pm> (<zone>)`, at the
/// fixed observation instants of the approved proposal's table. The rows that
/// park are red until #815 recognizes the dated form; the rows that stay
/// ordinary pass before and after it and guard the bound rather than prove it.
/// §FS-rhei-agents.2.3 §FS-rhei-run.3.3
mod provider_limit_dated_reset {
    use super::*;

    fn status(code: i32) -> std::process::ExitStatus {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(code << 8)
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(code as u32)
        }
    }

    fn claude_anthropic() -> ResolvedAgent {
        let settings = RheiSettings { agents: built_in_agents(), ..RheiSettings::default() };
        resolve_target_agent("claude-code:anthropic:alpha", None, &settings)
            .expect("built-in claude-code target")
    }

    /// Classify `lines` as one non-zero, untimed, uninterrupted exit observed
    /// at the given UTC instant.
    fn classify_at(
        (year, month, day): (i32, u32, u32),
        (hour, minute, second): (u32, u32, u32),
        lines: &[&str],
    ) -> Option<ProviderLimit> {
        let observed = Utc.with_ymd_and_hms(year, month, day, hour, minute, second).unwrap();
        let lines = lines.iter().map(|line| line.to_string()).collect::<Vec<_>>();
        classify_provider_limit(&claude_anthropic(), status(1), false, false, &lines, observed.into())
    }

    fn weekly(reset: &str) -> String {
        format!("You've hit your weekly limit · resets {reset} (Europe/Zurich)")
    }

    fn assert_parks_until(limit: Option<ProviderLimit>, line: &str, expected: &str) {
        let limit = limit.unwrap_or_else(|| panic!("`{line}` must park until {expected}"));
        assert_eq!(limit.next_attempt_at, expected, "{line}");
        assert_eq!(limit.signal, line, "the sentence is stored verbatim");
        assert_eq!(limit.identity.provider, "anthropic");
        assert_eq!(limit.kind, ProviderWaitKind::Limit);
    }

    fn assert_ordinary(limit: Option<ProviderLimit>, why: &str) {
        assert!(limit.is_none(), "{why}: {limit:?}");
    }

    /// The report's own refusal (grund.317, 2026-11-26): five days before a
    /// weekly reset, the dated line parks until the minute after it.
    #[test]
    #[ignore = "red until #815: a dated weekly reset within 7 days is not recognized; implement removes this"]
    fn a_dated_weekly_reset_within_seven_days_parks_until_the_minute_after_it() {
        let line = weekly("Dec 1, 1pm");
        let parked = classify_at((2026, 11, 26), (8, 42, 39), &[&line]);
        assert_parks_until(parked, &line, "2026-12-01T12:01:00Z");
        // The optional minutes keep their meaning in the dated form.
        let line = weekly("Dec 1, 1:30pm");
        let parked = classify_at((2026, 11, 26), (8, 42, 39), &[&line]);
        assert_parks_until(parked, &line, "2026-12-01T12:31:00Z");
    }

    /// `resets Jan 2` observed on Dec 30 is next year's Jan 2, not this year's.
    #[test]
    #[ignore = "red until #815: a dated reset across New Year is not recognized; implement removes this"]
    fn a_dated_reset_in_january_observed_in_december_resolves_into_the_next_year() {
        let line = weekly("Jan 2, 1pm");
        let parked = classify_at((2026, 12, 30), (12, 0, 0), &[&line]);
        assert_parks_until(parked, &line, "2027-01-02T12:01:00Z");
    }

    /// The bound is inclusive: a reset exactly 7 days out still parks.
    #[test]
    #[ignore = "red until #815: a dated reset exactly at the weekly maximum is not recognized; implement removes this"]
    fn a_dated_weekly_reset_exactly_seven_days_out_parks() {
        let line = weekly("Dec 1, 1pm");
        let parked = classify_at((2026, 11, 24), (12, 0, 0), &[&line]);
        assert_parks_until(parked, &line, "2026-12-01T12:01:00Z");
    }

    /// One second past 7 days is outside the weekly maximum.
    #[test]
    fn a_dated_weekly_reset_one_second_past_seven_days_is_ordinary() {
        let line = weekly("Dec 1, 1pm");
        let limit = classify_at((2026, 11, 24), (11, 59, 59), &[&line]);
        assert_ordinary(limit, "7 days and 1 second is past the weekly maximum");
    }

    /// Feb 29 exists in 2028, four days after the observation.
    #[test]
    #[ignore = "red until #815: a dated Feb 29 in a leap year is not recognized; implement removes this"]
    fn a_dated_feb_29_in_a_leap_year_parks() {
        let line = weekly("Feb 29, 1pm");
        let parked = classify_at((2028, 2, 25), (12, 0, 0), &[&line]);
        assert_parks_until(parked, &line, "2028-02-29T12:01:00Z");
    }

    /// 2027 has no Feb 29, and 2028's is a year away.
    #[test]
    fn a_dated_feb_29_with_no_leap_day_in_reach_is_ordinary() {
        let limit = classify_at((2027, 2, 25), (12, 0, 0), &[&weekly("Feb 29, 1pm")]);
        assert_ordinary(limit, "the next Feb 29 is in 2028");
    }

    /// The reset resolves with the offset in force on its own date: summer time
    /// starts on 2027-03-28, so 1pm on Mar 29 is 11:00 UTC.
    #[test]
    #[ignore = "red until #815: a dated reset in summer time is not recognized; implement removes this"]
    fn a_dated_reset_after_the_clock_change_uses_the_summer_offset() {
        let line = weekly("Mar 29, 1pm");
        let parked = classify_at((2027, 3, 25), (12, 0, 0), &[&line]);
        assert_parks_until(parked, &line, "2027-03-29T11:01:00Z");
    }

    /// 2:30am on 2027-03-28 does not exist in Europe/Zurich.
    #[test]
    fn a_dated_reset_in_the_spring_forward_gap_is_ordinary() {
        let limit = classify_at((2027, 3, 25), (12, 0, 0), &[&weekly("Mar 28, 2:30am")]);
        assert_ordinary(limit, "a nonexistent local minute names no instant");
    }

    /// 2:30am on 2027-10-31 happens twice in Europe/Zurich.
    #[test]
    fn a_dated_reset_in_the_repeated_autumn_hour_is_ordinary() {
        let limit = classify_at((2027, 10, 28), (12, 0, 0), &[&weekly("Oct 31, 2:30am")]);
        assert_ordinary(limit, "an ambiguous local minute names no instant");
    }

    /// 9am on Nov 26 has passed, and next year's Nov 26 is past the maximum:
    /// the year never wraps to make an expired reset park.
    #[test]
    fn a_dated_reset_already_passed_this_year_is_ordinary() {
        let limit = classify_at((2026, 11, 26), (8, 42, 39), &[&weekly("Nov 26, 9am")]);
        assert_ordinary(limit, "an already-passed reset does not roll a year forward");
    }

    /// `session` is a 5-hour window, so a dated session reset two days out
    /// contradicts its own period.
    #[test]
    fn a_dated_session_reset_past_five_hours_is_ordinary() {
        let line = "You've hit your session limit · resets Dec 7, 1pm (Europe/Zurich)";
        let limit = classify_at((2026, 12, 5), (12, 0, 0), &[line]);
        assert_ordinary(limit, "2 days is past the session maximum");
    }

    /// Feb 30 never exists.
    #[test]
    fn a_dated_feb_30_is_ordinary() {
        let limit = classify_at((2027, 2, 25), (12, 0, 0), &[&weekly("Feb 30, 1pm")]);
        assert_ordinary(limit, "Feb 30 is not a calendar date");
    }

    /// Apr 31 never exists.
    #[test]
    fn a_dated_apr_31_is_ordinary() {
        let limit = classify_at((2027, 4, 27), (12, 0, 0), &[&weekly("Apr 31, 1pm")]);
        assert_ordinary(limit, "Apr 31 is not a calendar date");
    }

    /// A dated line is a signal whether or not it resolves, so beside a line
    /// that prints no date it makes two, and two are an ordinary result.
    #[test]
    #[ignore = "red until #815: a dated line is not counted, so the bare line beside it parks; implement removes this"]
    fn a_dated_line_beside_an_undated_line_is_two_signals_and_ordinary() {
        let dated = weekly("Dec 1, 1pm");
        let bare = weekly("2pm");
        let limit = classify_at((2026, 11, 26), (8, 42, 39), &[&dated, &bare]);
        assert_ordinary(limit, "a dated and an undated line are two signals");
        // A dated line that resolves to no instant still counts.
        let past = weekly("Nov 26, 9am");
        let limit = classify_at((2026, 11, 26), (8, 42, 39), &[&past, &bare]);
        assert_ordinary(limit, "an unresolvable dated line is still a signal");
    }
}
