//! Timestamp preservation at the actual journal and event encoder surfaces.
//! §FS-rhei-run-tui.1.7 §FS-rhei-run-json.2

use std::fs;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rhei_cli::rhei_tui::{
    decode_event, encode_event, format_rfc3339, parse_rfc3339, EventSink, JournalSink,
    PricingStatus, RunEvent, TaskOutcome, UsageCoverage, UsageReport, UsageStatus, UsageSummary,
};

// Expected strings and epoch seconds are fixed data, not derived by either
// production conversion or by the parser whose compatibility we preserve.
const CASES: &[(u64, u32, &str)] = &[
    (0, 0, "1970-01-01T00:00:00Z"),
    (0, 999_999_999, "1970-01-01T00:00:00Z"),
    (86_399, 0, "1970-01-01T23:59:59Z"),
    (86_400, 0, "1970-01-02T00:00:00Z"),
    (946_684_799, 0, "1999-12-31T23:59:59Z"),
    (946_684_800, 0, "2000-01-01T00:00:00Z"),
    (951_782_400, 0, "2000-02-29T00:00:00Z"),
    (951_868_800, 0, "2000-03-01T00:00:00Z"),
    (1_709_251_199, 0, "2024-02-29T23:59:59Z"),
    (1_709_251_200, 0, "2024-03-01T00:00:00Z"),
    (4_107_542_399, 0, "2100-02-28T23:59:59Z"),
    (4_107_542_400, 0, "2100-03-01T00:00:00Z"),
    (13_574_563_200, 0, "2400-02-29T00:00:00Z"),
    (253_402_300_799, 0, "9999-12-31T23:59:59Z"),
];

fn assignment(at: SystemTime) -> RunEvent {
    RunEvent::SlotAssigned {
        slot: 0,
        task: "timestamp.1".into(),
        from: "draft".into(),
        to: "pending".into(),
        agent: None,
        template_context: None,
        log_path: "timestamp.log".into(),
        started_at: Instant::now(),
        wall_clock: at,
    }
}

fn release(at: SystemTime) -> RunEvent {
    RunEvent::SlotReleased {
        slot: 0,
        task: "timestamp.1".into(),
        from: "draft".into(),
        to: "pending".into(),
        log_path: "timestamp.log".into(),
        outcome: TaskOutcome::Completed,
        finished_at: Instant::now(),
        wall_clock: at,
        exit_code: Some(0),
        duration_ms: 0,
        configuration_fallbacks: vec![],
        reverted: None,
    }
}

fn assert_surfaces(at: SystemTime, expected: &str) {
    let dir = super::unique_temp_dir("timestamp-surfaces");
    let sink = JournalSink::open(&dir).unwrap();
    for event in [assignment(at), release(at)] {
        let encoded = encode_event(Some(7), &event, at, None);
        assert_eq!(encoded["ts"], expected, "encoder at {at:?}");
        let replay = decode_event(&encoded.to_string()).expect("decode encoded timestamp");
        assert_eq!(encode_event(replay.seq, &replay.event, replay.ts, None)["ts"], expected);
        sink.emit(event);
    }
    let journal = fs::read_to_string(sink.path()).unwrap();
    let stamps: Vec<_> = journal.lines().map(|line| line.split_once("  ").unwrap().0).collect();
    assert_eq!(stamps, [expected, expected], "assignment and release at {at:?}");
    // Pin the existing public formatter signature as well as its spelling.
    let public_formatter: fn(SystemTime) -> String = format_rfc3339;
    assert_eq!(public_formatter(at), expected);
}

#[test]
fn timestamp_surfaces_preserve_calendar_boundaries_and_precision() {
    for &(seconds, nanos, expected) in CASES {
        if let Some(at) = UNIX_EPOCH.checked_add(Duration::new(seconds, nanos)) {
            assert_surfaces(at, expected);
        } else {
            eprintln!("platform cannot represent timestamp case: {expected}");
        }
    }
    if let Some(before_epoch) = UNIX_EPOCH.checked_sub(Duration::from_secs(1)) {
        assert_surfaces(before_epoch, "1970-01-01T00:00:00Z");
    }
}

fn usage(report: UsageReport) -> RunEvent {
    RunEvent::UsageReported {
        slot: None,
        task: "timestamp.1".into(),
        invocation_id: "timestamp-invocation".into(),
        report,
        usage: UsageSummary {
            invocation_id: "timestamp-invocation".into(),
            state: "pending".into(),
            agent: "codex".into(),
            provider: None,
            model: None,
            total: Default::default(),
            input_total: Default::default(),
            input_cached_read: Default::default(),
            input_cache_write: Default::default(),
            output_total: Default::default(),
            output_cached_read: Default::default(),
            output_cache_write: Default::default(),
            cost_micro: None,
            priced_cost_micro: None,
            currency: None,
            coverage: UsageCoverage::None,
            status: UsageStatus::NoUsageEmitted,
            pricing_status: PricingStatus::NotApplicable,
        },
    }
}

#[test]
fn timestamp_final_usage_uses_the_current_clock_and_streamed_usage_writes_none() {
    let dir = super::unique_temp_dir("timestamp-usage");
    let sink = JournalSink::open(&dir).unwrap();
    sink.emit(usage(UsageReport::Streamed));
    assert!(fs::read_to_string(sink.path()).unwrap().is_empty());
    let before = SystemTime::now();
    sink.emit(usage(UsageReport::Final));
    let after = SystemTime::now();
    let journal = fs::read_to_string(sink.path()).unwrap();
    assert_eq!(journal.lines().count(), 1);
    let (stamp, rest) = journal.trim_end().split_once("  ").unwrap();
    assert!(rest.contains("  usage  invocation=timestamp-invocation"));
    let written = parse_rfc3339(stamp).expect("UTC RFC 3339 usage timestamp");
    // Compare seconds: formatting truncates, and the call may cross midnight.
    let seconds = |at: SystemTime| at.duration_since(UNIX_EPOCH).unwrap().as_secs();
    assert!((seconds(before)..=seconds(after)).contains(&seconds(written)), "{stamp}");
    assert_eq!(format_rfc3339(written), stamp);
}
