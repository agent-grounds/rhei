// The provider-refusal grammars and the calendar resolution of the reset each
// one prints, split from the classifier and the durable wait record so the
// sentence rhei recognizes and the instant it names are read in one place.

// §FS-rhei-agents.2.3 §FS-rhei-run.3.3

/// Month abbreviations as both grammars print them: `Jan` is month 1.
/// §FS-rhei-agents.2.3
const PROVIDER_LIMIT_MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// An unpadded day of the month, `1` through `31`, in both grammars.
/// §FS-rhei-agents.2.3
const PROVIDER_LIMIT_DAY: &str = "[1-9]|[12][0-9]|3[01]";

/// The closed period vocabulary with each word's maximum, its window's length
/// in hours. The maximum binds only a dated line. §FS-rhei-agents.2.3
const CLAUDE_LIMIT_PERIODS: [(&str, i64); 2] = [("session", 5), ("weekly", 7 * 24)];

fn provider_limit_month_alternation() -> String {
    PROVIDER_LIMIT_MONTHS.join("|")
}

/// The month a printed abbreviation names, `1` through `12`. §FS-rhei-agents.2.3
fn provider_limit_month(printed: &str) -> Option<u32> {
    let index = PROVIDER_LIMIT_MONTHS.iter().position(|month| *month == printed)?;
    u32::try_from(index + 1).ok()
}

/// The maximum of a period word, in elapsed time. §FS-rhei-agents.2.3
fn claude_limit_period_maximum(period: &str) -> Option<TimeDelta> {
    let (_, hours) = CLAUDE_LIMIT_PERIODS.iter().find(|(word, _)| *word == period)?;
    TimeDelta::try_hours(*hours)
}

/// The time-of-day grammar has a closed period alternation, an optional
/// `<Mon> <d>, ` date, and optional minutes: `resets 6am` is the same sentence
/// as `resets 6:00am`. §FS-rhei-agents.2.3
fn provider_signal_regex() -> &'static Regex {
    static SIGNAL: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    SIGNAL.get_or_init(|| {
        let periods = CLAUDE_LIMIT_PERIODS.map(|(word, _)| word).join("|");
        Regex::new(&format!(
            r"^You've hit your (?<period>{periods}) limit · resets (?:(?<month>{months}) (?<day>{PROVIDER_LIMIT_DAY}), )?(?<hour>[1-9]|1[0-2])(?::(?<minute>[0-5][0-9]))?(?<meridiem>am|pm) \((?<zone>[^()\s]+)\)$",
            months = provider_limit_month_alternation(),
        ))
        .expect("provider-limit signal regex is valid")
    })
}

/// The dated Codex sentence is anchored independently of calendar resolution,
/// so an impossible date still counts against the single-signal rule.
/// §FS-rhei-agents.2.3
fn codex_provider_signal_regex() -> &'static Regex {
    static SIGNAL: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    SIGNAL.get_or_init(|| {
        Regex::new(&format!(
            r"^You've hit your usage limit\. Visit https://chatgpt\.com/codex/settings/usage to purchase more credits or try again at (?<month>{months}) (?<day>{PROVIDER_LIMIT_DAY})(?<ordinal>st|nd|rd|th), (?<year>[0-9]{{4}}) (?<hour>[1-9]|1[0-2]):(?<minute>[0-5][0-9]) (?<meridiem>AM|PM)\.$",
            months = provider_limit_month_alternation(),
        ))
        .expect("Codex provider-limit signal regex is valid")
    })
}

/// Validate the ordinal and calendar without guessing a zone or rolling the
/// printed absolute date forward. §FS-rhei-agents.2.3 §FS-rhei-run.3.3
fn codex_provider_reset_minute(signal: &str) -> Option<NaiveDateTime> {
    let captures = codex_provider_signal_regex().captures(signal)?;
    let month = provider_limit_month(captures.name("month")?.as_str())?;
    let day = captures.name("day")?.as_str().parse::<u32>().ok()?;
    let ordinal = match (day % 100, day % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    if captures.name("ordinal")?.as_str() != ordinal {
        return None;
    }
    let year = captures.name("year")?.as_str().parse::<i32>().ok()?;
    if year == 0 {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let hour12 = captures.name("hour")?.as_str().parse::<u32>().ok()?;
    let hour = match captures.name("meridiem")?.as_str() {
        "AM" => hour12 % 12,
        "PM" => (hour12 % 12) + 12,
        _ => return None,
    };
    let minute = captures.name("minute")?.as_str().parse::<u32>().ok()?;
    date.and_hms_opt(hour, minute, 0)
}

/// Resolve one local reset minute and its following-minute safe boundary. Both
/// instants must be unique, including when the boundary crosses a DST change.
/// §FS-rhei-run.3.3
fn unique_safe_boundary(
    zone: Tz,
    date: NaiveDate,
    hour: u32,
    minute: u32,
) -> Option<DateTime<Utc>> {
    let reported = NaiveDateTime::new(date, NaiveTime::from_hms_opt(hour, minute, 0)?);
    unique_safe_boundary_with_resolver(reported, &|minute| {
        zone.from_local_datetime(minute).single().map(|value| value.with_timezone(&Utc))
    })
}

/// Require unique resolution of both civil minutes through the same resolver.
/// Missing, ambiguous and unavailable resolution all fail closed. §FS-rhei-run.3.3
fn unique_safe_boundary_with_resolver(
    reported: NaiveDateTime,
    resolve: &impl Fn(&NaiveDateTime) -> Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    let boundary = reported.checked_add_signed(TimeDelta::minutes(1))?;
    resolve(&reported)?;
    resolve(&boundary)
}

/// Resolve a time-of-day line in its printed IANA zone: an undated line on
/// today's or tomorrow's date, a dated one within its period's maximum.
/// Absolute Codex dates never use either policy. §FS-rhei-run.3.3
fn named_provider_deadline(signal: &str, observed_utc: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let captures = provider_signal_regex().captures(signal)?;

    let hour12 = captures.name("hour")?.as_str().parse::<u32>().ok()?;
    // An absent minute group is that hour at `00`, not a failure to match: the
    // group is optional, so it does not participate in `resets 6am`.
    // §FS-rhei-agents.2.3
    let minute = match captures.name("minute") {
        Some(found) => found.as_str().parse::<u32>().ok()?,
        None => 0,
    };
    let hour = match captures.name("meridiem")?.as_str() {
        "am" => hour12 % 12,
        "pm" => (hour12 % 12) + 12,
        _ => return None,
    };
    let zone = captures.name("zone")?.as_str().parse::<Tz>().ok()?;
    if let Some(month) = captures.name("month") {
        let month = provider_limit_month(month.as_str())?;
        let day = captures.name("day")?.as_str().parse::<u32>().ok()?;
        let maximum = claude_limit_period_maximum(captures.name("period")?.as_str())?;
        return dated_provider_deadline(zone, (month, day), (hour, minute), maximum, observed_utc);
    }
    let local_date = observed_utc.with_timezone(&zone).date_naive();
    let mut deadline = unique_safe_boundary(zone, local_date, hour, minute)?;
    if deadline <= observed_utc {
        let next_date = local_date.succ_opt()?;
        deadline = unique_safe_boundary(zone, next_date, hour, minute)?;
        if deadline <= observed_utc {
            return None;
        }
    }

    Some(deadline)
}

/// Resolve a dated, yearless reset: the first of the observation's year and
/// the next in which the date exists and whose boundary is still ahead, held
/// to at most the period's maximum after the observation. §FS-rhei-run.3.3
fn dated_provider_deadline(
    zone: Tz,
    (month, day): (u32, u32),
    (hour, minute): (u32, u32),
    maximum: TimeDelta,
    observed_utc: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    use chrono::Datelike;
    let observed_local = observed_utc.with_timezone(&zone).naive_local();
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;
    // Never a third year, and a year without the date (Feb 29) is skipped.
    // §FS-rhei-run.3.3
    let reported = [observed_local.year(), observed_local.year().checked_add(1)?]
        .into_iter()
        .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
        .map(|date| NaiveDateTime::new(date, time))
        .find(|reported| {
            reported
                .checked_add_signed(TimeDelta::minutes(1))
                .is_some_and(|boundary| boundary > observed_local)
        })?;
    // Both minutes resolve uniquely, and the bound is elapsed time, inclusive.
    // §FS-rhei-run.3.3
    let deadline = unique_safe_boundary(zone, reported.date(), hour, minute)?;
    let reset = zone.from_local_datetime(&reported).single()?.with_timezone(&Utc);
    (deadline > observed_utc && reset - observed_utc <= maximum).then_some(deadline)
}
