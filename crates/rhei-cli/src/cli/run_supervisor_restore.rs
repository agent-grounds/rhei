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

/// The lines the parser reads as `field` in `lines`, as written.
fn lines_of(lines: &[&str], field: GuardedLine) -> Vec<String> {
    field_lines(lines, field).into_iter().map(str::to_string).collect()
}

/// Set `field` in `out` to the lines `want`: every line the parser reads as it
/// is removed and `want` written in place of the first, or, where there was
/// none, after the line it followed in `then`, else directly under the heading.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8
fn set_field(out: &mut Vec<String>, then: &[&str], field: GuardedLine, want: Vec<String>) {
    let eol = ending_of(out.first().map_or("\n", String::as_str)).to_string();
    let eol = if eol.is_empty() { "\n".to_string() } else { eol };
    let present = field_indices(out, field);
    let (at, ending) = match present.first() {
        Some(&first) => (first, ending_of(&out[first]).to_string()),
        None if want.is_empty() => return,
        None => {
            let after = line_it_followed(out, then, field);
            if !out[after].ends_with('\n') {
                out[after].push_str(&eol);
            }
            (after + 1, eol.clone())
        }
    };
    for &index in present.iter().rev() {
        out.remove(index);
    }
    let count = want.len();
    for (offset, line) in want.into_iter().enumerate() {
        // Only a last line of the file may end without one.
        let end = if offset + 1 == count { &ending } else { &eol };
        out.insert(at + offset, format!("{line}{end}"));
    }
}

/// Where in `out` the line that preceded `field`'s first at spawn is: the last
/// line of that guarded field where it is one, the same text otherwise, else
/// the heading.
fn line_it_followed(out: &[String], then: &[&str], field: GuardedLine) -> usize {
    let Some(&at) = field_indices(then, field).first().filter(|at| **at > 1) else { return 0 };
    let preceding = bare(then[at - 1]);
    if let Some(guarded) = GuardedLine::FIELDS.iter().find(|f| reads_as(preceding, **f)) {
        return field_indices(out, *guarded).last().copied().unwrap_or(0);
    }
    let found = out.iter().position(|line| !preceding.trim().is_empty() && bare(line) == preceding);
    found.unwrap_or(0)
}

/// An untouched descendant's text with each changed guarded field put back
/// alone, a result link with the State line. §FS-rhei-supervisor-rewrite.8
fn restored_lines(then: &[&str], now: &[&str], changed: &[GuardedLine], allowance: &Allowance) -> String {
    let mut out: Vec<String> = now.iter().map(|line| line.to_string()).collect();
    for &line in changed {
        match line {
            GuardedLine::Heading => {
                let title = &bare(now[0])[heading_key(now[0]).len()..];
                out[0] = format!("{}{title}{}", heading_key(then[0]), ending_of(now[0]));
            }
            GuardedLine::State => {
                set_field(&mut out, then, line, allowance.state_lines(then));
                // Only a recorded terminal move may have written a result link. §FS-rhei-supervisor-rewrite.2
                if !allowance.rewritten && !allowance.terminal() {
                    replace_result_links(&mut out, &result_links(then));
                }
            }
            field => set_field(&mut out, then, field, lines_of(then, field)),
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
        set_field(&mut out, then, state, lines_of(now, state));
        set_field(&mut out, then, claim, lines_of(now, claim));
    } else {
        if !allowance.state_holds(state_of(then), state_of(then)) {
            set_field(&mut out, then, state, allowance.state_lines(then));
        }
        if allowance.terminal() && field_lines(now, claim).is_empty() {
            set_field(&mut out, then, claim, Vec::new());
        }
    }
    if allowance.rewritten || allowance.terminal() {
        replace_result_links(&mut out, &result_links(now));
    }
    keep_trailing_blanks(&mut out, now);
    out.concat()
}

/// `out` ending in the blank lines `now` ends in, which are not compared, so a
/// put-back leaves them as the visit left them. §FS-rhei-supervisor-rewrite.4
fn keep_trailing_blanks(out: &mut Vec<String>, now: &[&str]) {
    let blank = |line: &str| line.trim().is_empty();
    while out.last().is_some_and(|line| blank(line)) {
        out.pop();
    }
    let kept = now.iter().rev().take_while(|line| blank(line)).count();
    if let Some(last) = out.last_mut().filter(|last| kept > 0 && !last.ends_with('\n')) {
        last.push_str(ending_of(now[0]));
    }
    out.extend(now[now.len() - kept..].iter().map(|line| line.to_string()));
}

/// A deleted descendant's text from spawn, its State line naming what the
/// attempt recorded for it, if anything. §FS-rhei-supervisor-rewrite.8
fn restored_deleted(then: &PlanSection, allowance: &Allowance) -> String {
    let lines: Vec<&str> = then.text.split_inclusive('\n').collect();
    let mut out: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    let state = state_of(&lines);
    if !allowance.rewritten && !allowance.state_holds(state, state) {
        set_field(&mut out, &lines, GuardedLine::State, allowance.state_lines(&lines));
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
