//! The journal format's examples are lines `rhei run` writes. §FS-rhei-run-tui.1.7
//!
//! This is the acceptance of agent-grounds/rhei#802, ported from the reproducer
//! intake left for it (`rhei.147`). The point called columns 1-3 of
//! `runtime/transitions.log` fixed-width and padded its first example, while the
//! journal writer joins the columns with two spaces, pads none, and writes the
//! bare task id. A script written against the example cut the wrong text and got
//! no error. Each example line in the point is therefore held to two things: the
//! writer, given the same event, writes exactly that line; and its task column is
//! the bare id that the log's file name and the invocation id carry.

use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime};

use rhei_cli::rhei_tui::{
    format_rfc3339, parse_rfc3339, DimensionSummary, EventSink, JournalSink, PricingStatus,
    RunEvent, TaskOutcome, UsageCoverage, UsageReport, UsageStatus, UsageSummary,
};

use super::{repo_root, unique_temp_dir};

const SPEC: &str = "docs/functional-spec/rhei-run-tui.spec.md";
const HEADING: &str = "### 1.7. Journal Format";
const RED: &str = "red until #802";

/// Every journal line in the fenced blocks of 1.7, each with the indentation of
/// its fence removed and nothing else, so padding inside a line stays visible.
fn example_lines() -> Vec<String> {
    let text = fs::read_to_string(repo_root().join(SPEC)).expect("the journal format is specified");
    let start = text.find(HEADING).expect("1.7 keeps its heading");
    let body = &text[start + HEADING.len()..];
    let end = body.find("\n### ").unwrap_or(body.len());
    let mut fence: Option<usize> = None;
    let mut lines = Vec::new();
    for line in body[..end].lines() {
        let indent = line.len() - line.trim_start().len();
        if line.trim_start().starts_with("```") {
            fence = if fence.is_some() { None } else { Some(indent) };
        } else if let Some(indent) = fence {
            let line = line.get(indent..).unwrap_or(line);
            if line.starts_with(|c: char| c.is_ascii_digit()) {
                lines.push(line.to_string());
            }
        }
    }
    lines
}

/// The columns of a line, read leniently: padding is dropped, so the writer can
/// be handed the event a padded example means and its line compared with it.
fn columns(line: &str) -> Vec<&str> {
    line.split("  ").map(str::trim).filter(|column| !column.is_empty()).collect()
}

/// The event an example line records, as the run hands it to the journal.
fn event_for(line: &str, workspace: &Path) -> Result<RunEvent, String> {
    let cols = columns(line);
    let [ts, task, event, col4, rest @ ..] = cols.as_slice() else {
        return Err("fewer than four columns".into());
    };
    let wall_clock = parse_rfc3339(ts).ok_or("column 1 is not a timestamp")?;
    let (task, log_path) = (task.to_string(), workspace.join(col4));
    if let Some(state) = event.strip_prefix("start@") {
        if !rest.is_empty() {
            return Err("a start line has no column after its path".into());
        }
        return Ok(RunEvent::SlotAssigned {
            slot: 0,
            task,
            from: state.to_string(),
            to: state.to_string(),
            agent: None,
            template_context: None,
            log_path,
            started_at: Instant::now(),
            wall_clock,
        });
    }
    if let Some(state) = event.strip_prefix("end@") {
        let [meta] = rest else { return Err("an end line has one metadata column".into()) };
        return released(task, state, log_path, wall_clock, meta);
    }
    if *event == "usage" && rest.is_empty() {
        return usage(task, col4);
    }
    Err(format!("the writer writes no `{event}` line of this shape"))
}

fn released(
    task: String,
    state: &str,
    log_path: std::path::PathBuf,
    wall_clock: SystemTime,
    meta: &str,
) -> Result<RunEvent, String> {
    let (mut exit_code, mut duration_ms, mut outcome) = (None, None, None);
    let (mut provider, mut next_attempt_at, mut reverted) = (None, None, None);
    for pair in meta.split(',') {
        let (key, value) = pair.split_once('=').ok_or(format!("`{pair}` is not key=value"))?;
        let value = value.to_string();
        match key {
            "exit" => exit_code = Some(value.parse::<i32>().map_err(|e| e.to_string())?),
            "duration" => duration_ms = Some(duration(&value)?),
            "outcome" => outcome = Some(value),
            "provider" => provider = Some(value),
            "next_attempt_at" => next_attempt_at = Some(value),
            "reverted" => reverted = Some(value),
            _ => return Err(format!("the writer writes no `{key}=`")),
        }
    }
    let outcome = match outcome.ok_or("no outcome=")?.as_str() {
        "completed" => TaskOutcome::Completed,
        "failed" => TaskOutcome::Failed(String::new()),
        "waiting" => TaskOutcome::Waiting,
        "provider_limited" => TaskOutcome::ProviderLimited {
            provider: provider.ok_or("a provider-limited release names its provider")?,
            next_attempt_at: next_attempt_at.ok_or("and its next_attempt_at")?,
        },
        "provider_unavailable" => TaskOutcome::ProviderUnavailable { provider, next_attempt_at },
        "cancelled" => TaskOutcome::Cancelled,
        "timeout" => TaskOutcome::TimedOut,
        "interrupted" => TaskOutcome::Interrupted,
        other => return Err(format!("`{other}` is not in the outcome vocabulary")),
    };
    Ok(RunEvent::SlotReleased {
        slot: 0,
        task,
        from: state.to_string(),
        to: state.to_string(),
        log_path,
        outcome,
        finished_at: Instant::now(),
        wall_clock,
        exit_code,
        duration_ms: duration_ms.ok_or("no duration=")?,
        configuration_fallbacks: Vec::new(),
        reverted,
    })
}

/// Milliseconds of a `duration=` value, in the units the writer spells.
fn duration(text: &str) -> Result<u64, String> {
    let number = |s: &str| s.parse::<u64>().map_err(|_| format!("`{text}` is not a duration"));
    if let Some(ms) = text.strip_suffix("ms") {
        return number(ms);
    }
    let secs = text.strip_suffix('s').ok_or(format!("`{text}` is not a duration"))?;
    if let Some((minutes, secs)) = secs.split_once('m') {
        return Ok(number(minutes)? * 60_000 + number(secs)? * 1000);
    }
    let (whole, tenths) = secs.split_once('.').unwrap_or((secs, "0"));
    Ok(number(whole)? * 1000 + number(tenths)? * 100)
}

/// The final usage report a `usage` line records.
fn usage(task: String, col4: &str) -> Result<RunEvent, String> {
    let mut fields = col4.split(' ').map(|f| f.split_once('=').unwrap_or((f, "")));
    let mut next = |key: &str| match fields.next() {
        Some((k, v)) if k == key => Ok(v.to_string()),
        _ => Err(format!("a usage line's column 4 has `{key}=` next")),
    };
    let (invocation_id, agent, cost) = (next("invocation")?, next("agent")?, next("cost")?);
    let coverage = match next("coverage")?.as_str() {
        "Complete" => UsageCoverage::Complete,
        "Partial" => UsageCoverage::Partial,
        "Unpriced" => UsageCoverage::Unpriced,
        "None" => UsageCoverage::None,
        other => return Err(format!("`{other}` is not a coverage")),
    };
    let cost_micro = match cost.as_str() {
        "unpriced" => None,
        cost => {
            let (whole, frac) = cost.split_once('.').unwrap_or((cost, "0"));
            let micro = |s: &str| s.parse::<u64>().map_err(|_| format!("`{cost}` is not a cost"));
            Some(micro(whole)? * 1_000_000 + micro(&format!("{frac:0<6}"))?)
        }
    };
    let usage = UsageSummary {
        invocation_id: invocation_id.clone(),
        state: String::new(),
        agent,
        provider: None,
        model: None,
        total: DimensionSummary::default(),
        input_total: DimensionSummary::default(),
        input_cached_read: DimensionSummary::default(),
        input_cache_write: DimensionSummary::default(),
        output_total: DimensionSummary::default(),
        output_cached_read: DimensionSummary::default(),
        output_cache_write: DimensionSummary::default(),
        cost_micro,
        priced_cost_micro: cost_micro,
        currency: None,
        coverage,
        status: UsageStatus::Measured,
        pricing_status: PricingStatus::Priced,
    };
    Ok(RunEvent::UsageReported {
        slot: None,
        task,
        invocation_id,
        report: UsageReport::Final,
        usage,
    })
}

/// The examples cover every kind of line 1.7 describes, so neither test below
/// passes for want of a line to check.
fn examples() -> Vec<String> {
    let lines = example_lines();
    for kind in ["  start@", "  end@", "  usage  ", ",reverted="] {
        assert!(lines.iter().any(|l| l.contains(kind)), "1.7 shows no `{kind}` line: {lines:#?}");
    }
    lines
}

/// Each example is the line the writer writes for its event, byte for byte after
/// the timestamp, which is a second-precision UTC RFC 3339 instant: two spaces
/// between columns, none padded. §FS-rhei-run-tui.1.7
#[test]
#[ignore = "red until #802: 1.7's examples are padded and prefix the task column with task-; implement removes this"]
fn every_journal_example_is_the_line_the_writer_writes() {
    let workspace = unique_temp_dir("journal-format-example");
    let sink = JournalSink::open(&workspace).expect("the journal opens");
    let mut wrong = Vec::new();
    for example in examples() {
        let (ts, tail) = example.split_once("  ").unwrap_or((&example, ""));
        if parse_rfc3339(ts).map(format_rfc3339).as_deref() != Some(ts) {
            wrong.push(format!("column 1 `{ts}` is not RFC 3339 at second precision\n  {example}"));
        }
        let event = match event_for(&example, &workspace) {
            Ok(event) => event,
            Err(why) => {
                wrong.push(format!("{why}\n  {example}"));
                continue;
            }
        };
        let before = fs::read_to_string(sink.path()).unwrap_or_default().lines().count();
        sink.emit(event);
        let journal = fs::read_to_string(sink.path()).expect("the journal is readable");
        let written: Vec<&str> = journal.lines().skip(before).collect();
        let [written] = written.as_slice() else {
            wrong.push(format!("the writer wrote {written:?} for one event\n  {example}"));
            continue;
        };
        let (_, written_tail) = written.split_once("  ").unwrap_or((written, ""));
        if written_tail != tail {
            wrong.push(format!(
                "the writer writes another line\n  1.7:    {example}\n  writer: {written}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{RED}: 1.7 shows lines rhei run does not write:\n{}",
        wrong.join("\n")
    );
}

/// The task column is the bare task id: the log's file name wraps it as
/// `task-<task>-<state>`, and a `usage` line's invocation id starts with it.
/// §FS-rhei-run-tui.1.7
#[test]
#[ignore = "red until #802: 1.7's examples are padded and prefix the task column with task-; implement removes this"]
fn every_journal_example_names_the_bare_task_id() {
    let mut wrong = Vec::new();
    for example in examples() {
        let cols = columns(&example);
        let [_, task, event, col4, ..] = cols.as_slice() else { continue };
        if task.starts_with("task-") {
            wrong.push(format!(
                "task `{task}` carries the log file name's `task-` prefix\n  {example}"
            ));
        }
        let (expected, agrees) = match event.split_once('@') {
            Some((_, state)) => {
                let log = format!("runtime/logs/task-{task}-{state}");
                let rest = col4.strip_prefix(&log);
                (
                    format!("{log}….log"),
                    rest.is_some_and(|r| r.ends_with(".log") && r.starts_with(['.', '-'])),
                )
            }
            None => {
                let invocation = format!("invocation={task}::");
                (format!("{invocation}…"), col4.starts_with(&invocation))
            }
        };
        if !agrees {
            wrong.push(format!(
                "column 4 is not `{expected}`, so it names another task than `{task}`\n  {example}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{RED}: 1.7's task column is not the bare id:\n{}", wrong.join("\n"));
}
