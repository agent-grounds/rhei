// How a supervisor's section reads once what it may not change is put back: a
// guarded line returned alone, a section with history returned whole, a deleted
// one returned from spawn, and the result links a recorded move wrote.
//
// Its own part because the judging beside it decides what differs and this only
// writes the text that answers it, line ending and placement included.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite.8

/// The line ending `raw` carries, or the one a section's heading does.
fn ending_of(raw: &str) -> &str {
    &raw[bare(raw).len()..]
}

/// Set `field`'s line in `out` to `want`: replaced where it is, removed when
/// `want` is `None`, or returned after the line it followed in `then`, else
/// directly under the heading. §FS-rhei-supervisor-rewrite.8
fn set_field(out: &mut Vec<String>, then: &[&str], field: GuardedLine, want: Option<String>) {
    let eol = ending_of(out.first().map_or("\n", String::as_str)).to_string();
    let eol = if eol.is_empty() { "\n".to_string() } else { eol };
    match (field_index(out, field), want) {
        (Some(at), Some(want)) => {
            let ending = ending_of(&out[at]).to_string();
            out[at] = format!("{want}{ending}");
        }
        (Some(at), None) => {
            out.remove(at);
        }
        (None, Some(want)) => {
            let after = line_it_followed(out, then, field);
            if !out[after].ends_with('\n') {
                out[after].push_str(&eol);
            }
            out.insert(after + 1, format!("{want}{eol}"));
        }
        (None, None) => {}
    }
}

/// Where in `out` the line that preceded `field`'s at spawn is: that guarded
/// line where it is one, the same text otherwise, else the heading.
fn line_it_followed(out: &[String], then: &[&str], field: GuardedLine) -> usize {
    let Some(at) = field_index(then, field).filter(|at| *at > 1) else { return 0 };
    let preceding = bare(then[at - 1]);
    if let Some(guarded) = GuardedLine::FIELDS.iter().find(|f| preceding.starts_with(f.prefix())) {
        return field_index(out, *guarded).unwrap_or(0);
    }
    let found = out.iter().position(|line| !preceding.trim().is_empty() && bare(line) == preceding);
    found.unwrap_or(0)
}

/// An untouched descendant's text with each changed guarded line put back alone.
// §FS-rhei-supervisor-rewrite.8
fn restored_lines(then: &[&str], now: &[&str], changed: &[GuardedLine], allowance: &Allowance) -> String {
    let mut out: Vec<String> = now.iter().map(|line| line.to_string()).collect();
    for &line in changed {
        match line {
            GuardedLine::Heading => {
                let title = &bare(now[0])[heading_key(now[0]).len()..];
                out[0] = format!("{}{title}{}", heading_key(then[0]), ending_of(now[0]));
            }
            GuardedLine::State => {
                set_field(&mut out, then, line, allowance.state_line(field_line(then, line)));
            }
            field => set_field(&mut out, then, field, field_line(then, field).map(str::to_string)),
        }
    }
    out.concat()
}

/// A descendant with history put back whole, keeping what a recorded move, or
/// a rewritten ledger, may have changed of its runtime lines.
// §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervisor-rewrite.8
fn restored_whole(then: &[&str], now: &[&str], allowance: &Allowance) -> String {
    let mut out: Vec<String> = then.iter().map(|line| line.to_string()).collect();
    let (state, claim) = (GuardedLine::State, GuardedLine::Assignee);
    if allowance.rewritten {
        set_field(&mut out, then, state, field_line(now, state).map(str::to_string));
        set_field(&mut out, then, claim, field_line(now, claim).map(str::to_string));
    } else {
        if !allowance.state_holds(field_line(then, state), field_line(then, state)) {
            set_field(&mut out, then, state, allowance.state_line(field_line(then, state)));
        }
        if allowance.terminal() && field_line(now, claim).is_none() {
            set_field(&mut out, then, claim, None);
        }
    }
    if allowance.rewritten || allowance.terminal() {
        replace_result_links(&mut out, &result_links(now));
    }
    out.concat()
}

/// A deleted descendant's text from spawn, its State line naming what the
/// attempt recorded for it, if anything. §FS-rhei-supervisor-rewrite.8
fn restored_deleted(then: &PlanSection, allowance: &Allowance) -> String {
    let lines: Vec<&str> = then.text.split_inclusive('\n').collect();
    let mut out: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    let state = field_line(&lines, GuardedLine::State);
    if !allowance.rewritten && !allowance.state_holds(state, state) {
        set_field(&mut out, &lines, GuardedLine::State, allowance.state_line(state));
    }
    out.concat()
}

/// `out` with its result links, and the blank line above each, replaced by
/// `links` in the form a completion writes them. §FS-rhei-complete.3
fn replace_result_links(out: &mut Vec<String>, links: &[&str]) {
    let raw: Vec<&str> = out.iter().map(String::as_str).collect();
    let drop: Vec<bool> = structure_lines(&raw).iter().map(|(l, s)| *s && is_result_link(l)).collect();
    let mut kept: Vec<String> = Vec::with_capacity(out.len());
    for (line, dropped) in out.drain(..).zip(drop) {
        if dropped {
            if kept.last().is_some_and(|last| last.trim().is_empty()) {
                kept.pop();
            }
            continue;
        }
        kept.push(line);
    }
    if !links.is_empty() {
        let eol = ending_of(kept.first().map_or("\n", String::as_str)).to_string();
        let mut tail = Vec::new();
        while kept.last().is_some_and(|line| line.trim().is_empty()) {
            tail.extend(kept.pop());
        }
        if kept.last().is_some_and(|line| !line.ends_with('\n')) {
            kept.last_mut().expect("checked above").push_str(&eol);
        }
        kept.push(eol.clone());
        kept.extend(links.iter().map(|link| format!("{}{eol}", bare(link))));
        kept.extend(tail.into_iter().rev());
    }
    *out = kept;
}
