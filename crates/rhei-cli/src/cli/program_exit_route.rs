// Which edge a worker's exit selects, and how it matched. A question about the
// machine and the plan's counts rather than about a process, so it sits apart
// from the spawn and wait next door, and an agent's exit asks it as well.

// §AR-source-file-size.3 §FS-rhei-programs.3.2 §FS-rhei-programs.3.2.1 §FS-rhei-run.5.1

// Mirrors rhei-core's ExitCodeSet::of (validator/exit_code_overlap.rs); change both together.
fn transition_matches_exit_code(rule: &rhei_core::ast::TransitionRule, exit_code: i32) -> bool {
    match rule.exit_code.as_ref() {
        Some(YamlValue::Number(number)) => number.as_i64() == Some(i64::from(exit_code)),
        Some(YamlValue::Sequence(values)) => {
            values.iter().filter_map(YamlValue::as_i64).any(|value| value == i64::from(exit_code))
        }
        Some(YamlValue::String(value)) if value == "nonzero" => exit_code != 0,
        _ => false,
    }
}

fn transition_has_exact_exit_code(rule: &rhei_core::ast::TransitionRule) -> bool {
    matches!(rule.exit_code, Some(YamlValue::Number(_)) | Some(YamlValue::Sequence(_)))
}

fn transition_is_nonzero_exit_code(rule: &rhei_core::ast::TransitionRule) -> bool {
    matches!(rule.exit_code, Some(YamlValue::String(ref value)) if value == "nonzero")
}

// §FS-rhei-errors.1.5.1: diagnostic and live routes evaluate the same guards.
fn program_transition_is_applicable(
    rule: &rhei_core::ast::TransitionRule,
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    task: &rhei_core::ast::Task,
    current_state: &str,
    budget_check: EntryBudgetCheck,
) -> bool {
    transition_rule_is_applicable_with_budget(
        rule,
        machine,
        metadata,
        &task.id,
        Some(task),
        current_state,
        task.state.as_str(),
        budget_check,
    )
    .unwrap_or(false)
}

// Keyed strictly to `poll:` states, mutually exclusive with `visits`, so an
// exhausted supervising `visits` budget never widens into this carve-out
// (agent-grounds/rhei#122). §FS-rhei-run.5.1
fn spent_poll_budget(
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    task: &rhei_core::ast::Task,
    current_state: &str,
) -> Option<SpentLoopBudget> {
    machine.states.get(current_state)?.poll.as_ref()?;
    // The state is its own destination: what is weighed is the self-loop the
    // spent attempts refuse, whichever edge then leaves it. §FS-rhei-errors.1.5
    spent_loop_budget(
        machine,
        metadata,
        &task.id,
        current_state,
        task.state.as_str(),
        current_state,
    )
}

/// How the edge a program's exit selected matched that exit.
///
/// A step-2 exact match is the program naming the route it wants, so the engine
/// records no subprocess-failure entry for it; a `"nonzero"` catch-all is the
/// program merely failing, and an edge carrying no `exit_code` at all — the
/// exit-`0` fall-through — is neither. A spent poll budget is its own answer
/// for a non-zero exit: the budget, not the exit, ended the state, so the
/// engine still owes the account whichever edge the exit then took, its own
/// exact one included. §FS-rhei-programs.3.2 §FS-rhei-programs.3.2.1
#[derive(Debug, Clone)]
enum ExitCodeMatch {
    /// An integer or integer-array `exit_code:` condition: a **declared route**.
    Exact,
    /// A `"nonzero"` catch-all condition.
    Nonzero,
    /// The selected rule declares no `exit_code:` at all.
    None,
    /// The state's poll attempt budget was spent on a non-zero exit, so the
    /// budget, not the exit, ended the state, whichever edge then took it: the
    /// exhaustion edge, or the exit's own exact edge that outranks it. It
    /// carries the budget as the selection measured it, so the account of the
    /// spent budget cannot exist without its figure. A zero last exit is never
    /// classed so: through its own edge it is a declared route.
    /// §FS-rhei-programs.3.2.1 §FS-rhei-run.5.1
    PollExhausted(SpentLoopBudget),
}

impl ExitCodeMatch {
    fn of(rule: &rhei_core::ast::TransitionRule) -> Self {
        if transition_has_exact_exit_code(rule) {
            Self::Exact
        } else if transition_is_nonzero_exit_code(rule) {
            Self::Nonzero
        } else {
            Self::None
        }
    }

    /// Whether this exit chose its own edge, and so owns the account of the
    /// outcome the engine would otherwise write. §FS-rhei-programs.3.2
    fn is_declared_route(&self) -> bool {
        matches!(self, Self::Exact)
    }
}

/// The edge a program's exit selects, and how it matched.
///
/// The two travel together because only the selection can answer the second
/// question: it is the one place a rule's `condition:` is evaluated, so an
/// exact edge its condition disqualified is a rule the machine still declares
/// and the exit still did not take. Asking the machine again afterwards would
/// read that exit as a declared route and drop the engine's account of a
/// genuine failure. §FS-rhei-programs.3.2
#[derive(Debug, Clone)]
struct ProgramExitRoute {
    to: String,
    matched: ExitCodeMatch,
    /// Which rule of `machine.transitions()` was chosen, by index.
    ///
    /// The `(from, to)` pair does not identify a rule: several rules may
    /// declare the same pair and differ only in their `exit_code:`, their
    /// `condition:`, or their callbacks. So the pair cannot be re-resolved
    /// afterwards to recover what fired — the selection has to say.
    ///
    /// It indexes the `transitions()` of the machine the selection was run
    /// against, so it means nothing apart from that machine: the caller hands
    /// the two to the apply step in one call, and the apply step accepts the
    /// index only for a rule that still declares the pair it is moving along.
    /// §FS-rhei-programs.3.2 §FS-rhei-transitions.4.4
    selected_rule: usize,
}

/// Real program selection retains all budget checks. §FS-rhei-errors.1.5.1
fn find_program_exit_transition(
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    task: &rhei_core::ast::Task,
    current_state: &str,
    exit_code: i32,
) -> MietteResult<Option<ProgramExitRoute>> {
    find_program_exit_transition_with_budget(
        machine, metadata, task, current_state, exit_code, EntryBudgetCheck::Enforce,
    )
}

/// Keep exit matching and poll precedence identical when diagnosing an entry
/// refused solely by visits. §FS-rhei-errors.1.5.1
fn find_program_exit_transition_with_budget(
    machine: &rhei_validator::StateMachine,
    metadata: Option<&Metadata>,
    task: &rhei_core::ast::Task,
    current_state: &str,
    exit_code: i32,
    budget_check: EntryBudgetCheck,
) -> MietteResult<Option<ProgramExitRoute>> {
    // The exit's exact matches that can fire, under the same guards as the selection.
    let applicable_exact_matches: Vec<&rhei_core::ast::TransitionRule> = machine
        .transitions()
        .iter()
        .filter(|rule| rule.from.0 == current_state)
        .filter(|rule| transition_has_exact_exit_code(rule))
        .filter(|rule| transition_matches_exit_code(rule, exit_code))
        .filter(|rule| {
            program_transition_is_applicable(rule, machine, metadata, task, current_state, budget_check)
        })
        .collect();
    let applicable_exact_match_exists = exit_code != 0 && !applicable_exact_matches.is_empty();

    // Measured for every exit, since the last attempt's precedence holds for exit 0
    // too; only a non-zero exit is classed by it. §FS-rhei-programs.3.2.1 §FS-rhei-run.5.1
    let spent_poll = spent_poll_budget(machine, metadata, task, current_state);
    let poll_budget_spent = spent_poll.is_some();
    let spent_budget = spent_poll.filter(|_| exit_code != 0);

    // On the spending attempt an applicable exact non-self-loop edge outranks every rule
    // declaring no `exit_code:`, in any order; the refused self-loop outranks nothing.
    // §FS-rhei-programs.3.2.1
    let own_exact_route_exists = poll_budget_spent
        && applicable_exact_matches.iter().any(|rule| rule.to.0 != current_state);

    // A non-zero exit selects only an exit_code-declaring rule — except, once a poll's
    // attempts are spent, a non-self-loop declaring none, ranked below the exit's own exact
    // edge. §FS-rhei-programs.3.2 §FS-rhei-programs.3.2.1 §FS-rhei-programs.3.3 §FS-rhei-run.5.1
    let ordered_match = machine
        .transitions()
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule.from.0 == current_state)
        .filter(|(_, rule)| {
            if exit_code == 0 {
                rule.exit_code.is_none() || transition_matches_exit_code(rule, exit_code)
            } else if rule.exit_code.is_none() {
                spent_budget.is_some() && rule.to.0 != current_state
            } else {
                transition_matches_exit_code(rule, exit_code)
            }
        });

    let mut applicable = ordered_match
        .filter(|(_, rule)| {
            !(applicable_exact_match_exists && transition_is_nonzero_exit_code(rule))
        })
        .filter(|(_, rule)| !(own_exact_route_exists && rule.exit_code.is_none()))
        .filter(|(_, rule)| {
            program_transition_is_applicable(
                rule, machine, metadata, task, current_state, budget_check,
            )
        });
    let Some((first_index, first_rule)) = applicable.next() else {
        return Ok(None);
    };

    // While a poll budget lasts, a self-loop of the same specificity beats the exhaustion
    // edge whatever the declaration order. §FS-rhei-run.5.1 §FS-rhei-programs.8.2
    let polling_with_budget = !poll_budget_spent
        && machine.states.get(current_state).is_some_and(|state| state.poll.is_some());
    let (selected_rule, rule) = if polling_with_budget
        && first_rule.exit_code.is_some()
        && first_rule.to.0 != current_state
    {
        let specificity = transition_is_nonzero_exit_code(first_rule);
        applicable
            .find(|(_, rule)| {
                rule.to.0 == current_state
                    && rule.exit_code.is_some()
                    && transition_is_nonzero_exit_code(rule) == specificity
            })
            .unwrap_or((first_index, first_rule))
    } else {
        (first_index, first_rule)
    };

    // Classified here, where the condition fired, not re-derived later. A budget spent
    // on a non-zero exit ended the state whichever edge the exit took, so the engine
    // still owes the account. §FS-rhei-programs.3.2 §FS-rhei-programs.3.2.1
    let matched = match spent_budget {
        Some(budget) => ExitCodeMatch::PollExhausted(budget),
        None => ExitCodeMatch::of(rule),
    };
    Ok(Some(ProgramExitRoute {
        to: rule.to.0.clone(),
        matched,
        selected_rule,
    }))
}
