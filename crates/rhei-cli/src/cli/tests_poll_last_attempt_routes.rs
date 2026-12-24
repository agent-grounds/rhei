    // Which edge the attempt that spends a poll's budget selects, in both
    // declaration orders of the condition-only exhaustion edge: the exit's own
    // exact edge first, and the exhaustion edge for the rest. §FS-rhei-programs.3.2.1

    /// agent-grounds/rhei#896's machine: a self-loop on 75, an exact edge for
    /// the answer, an `exit_code: 0` edge for a finished check, and the
    /// recommended condition-only exhaustion edge, joined in the order given.
    fn last_attempt_machine(edges: &[&str]) -> rhei_validator::StateMachine {
        last_attempt_machine_where_decide_declares("", edges)
    }

    /// The same machine with `decide_keys` (indented YAML lines) added to `decide`.
    fn last_attempt_machine_where_decide_declares(
        decide_keys: &str,
        edges: &[&str],
    ) -> rhei_validator::StateMachine {
        preflight_machine(POLLS, decide_keys, edges)
    }

    /// `preflight`'s poll budget: three attempts.
    const POLLS: &str = "    poll:\n      interval: 0s\n      max_attempts: 3\n";

    /// The machine with `preflight_keys` added to `preflight`, which polls only
    /// when they declare `poll:`, and `decide_keys` added to `decide`.
    fn preflight_machine(
        preflight_keys: &str,
        decide_keys: &str,
        edges: &[&str],
    ) -> rhei_validator::StateMachine {
        rhei_validator::StateMachine::from_yaml_str(&format!(
            r#"name: poll-last-answers
version: 1
states:
  preflight:
    description: Poll until the hand-off answers
    program:
      command: ["true"]
{}  decide:
    description: The last attempt answered
    final: true
{}  done:
    description: The check finished
    final: true
  blocked:
    description: Polling gave up
    final: true
  failed:
    description: The attempt died
    final: true
transitions:
{}"#,
            preflight_keys,
            decide_keys,
            edges.concat()
        ))
        .expect("valid last-attempt machine")
    }

    const GIVE_UP: &str =
        "  - from: preflight\n    to: blocked\n    condition: pollAttempts >= pollMaxAttempts\n";
    const ANSWERED: &str = "  - from: preflight\n    to: decide\n    exit_code: 22\n";
    const FINISHED: &str = "  - from: preflight\n    to: done\n    exit_code: 0\n";
    const ASK_AGAIN: &str = "  - from: preflight\n    to: preflight\n    exit_code: 75\n";
    const DIED: &str = "  - from: preflight\n    to: failed\n    exit_code: nonzero\n";

    /// The ticket's order: the exhaustion edge before the exact edges.
    const GIVE_UP_FIRST: [&str; 4] = [GIVE_UP, ANSWERED, FINISHED, ASK_AGAIN];
    /// The control order: the exhaustion edge after them.
    const GIVE_UP_LAST: [&str; 4] = [ANSWERED, FINISHED, ASK_AGAIN, GIVE_UP];

    /// One leaf ticket sitting in `preflight`, on its `attempt`th attempt.
    fn preflight_task(attempt: u64) -> (rhei_core::ast::Task, Metadata) {
        preflight_task_having_entered(attempt, &[])
    }

    /// The same ticket, having already entered each `(state, times)` given.
    fn preflight_task_having_entered(
        attempt: u64,
        entered: &[(&str, u64)],
    ) -> (rhei_core::ast::Task, Metadata) {
        let rhei = rhei_core::parse(
            "# Rhei: Hand-off\n\n## Tasks\n\n### Task 1: Wait\n**State:** preflight\n",
        )
        .expect("parse hand-off plan");
        let task = rhei.tasks.into_iter().next().expect("one task");
        // A bare numeric id is keyed numerically, as in `polling_task`.
        let mut visits = format!("        preflight: {attempt}\n");
        for (state, times) in entered {
            visits.push_str(&format!("        {state}: {times}\n"));
        }
        let metadata = serde_yaml::from_str(&format!(
            "metadata:\n  tasks:\n    {}:\n      stateVisits:\n{visits}",
            task.id
        ))
        .expect("visit metadata parses");
        (task, metadata)
    }

    /// The route a ticket in `preflight` on its `attempt`th attempt takes for
    /// `exit_code`.
    fn last_attempt_route(
        edges: &[&str],
        attempt: u64,
        exit_code: i32,
    ) -> Option<ProgramExitRoute> {
        let machine = last_attempt_machine(edges);
        let (task, metadata) = preflight_task(attempt);
        find_program_exit_transition(&machine, Some(&metadata), &task, "preflight", exit_code)
            .expect("selection should not error")
    }

    /// The `(to, selected_rule)` the spent budget's attempt selects.
    fn on_the_last_attempt(edges: &[&str], exit_code: i32) -> (String, usize) {
        let route = last_attempt_route(edges, 3, exit_code)
            .unwrap_or_else(|| panic!("exit {exit_code} on the last attempt selects an edge"));
        (route.to, route.selected_rule)
    }

    /// Where `rule` sits in `edges`, which is how `selected_rule` counts.
    fn index_of(edges: &[&str], rule: &str) -> usize {
        edges.iter().position(|edge| *edge == rule).expect("the rule is declared")
    }

    /// The ticket: the last attempt answers 22, which has an exact edge of its
    /// own, and the exhaustion edge declared first took the ticket anyway.
    /// §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_with_an_exact_edge_takes_it_ahead_of_an_exhaustion_edge_declared_first() {
        assert_eq!(
            on_the_last_attempt(&GIVE_UP_FIRST, 22),
            ("decide".to_string(), index_of(&GIVE_UP_FIRST, ANSWERED)),
            "exit 22 has an exact non-self-loop edge, so the exhaustion edge does not take it"
        );
        // The spent budget still ended the state, so the engine still owes the
        // entry that names it: routing moved, the classification did not.
        // §FS-rhei-run.5.1
        let route = last_attempt_route(&GIVE_UP_FIRST, 3, 22).expect("an edge is selected");
        assert!(!route.matched.is_declared_route());
    }

    /// The control order of the same machine, which routes the answer today.
    /// It guards the change: a fix must not lose the order that already works.
    /// §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_with_an_exact_edge_takes_it_ahead_of_an_exhaustion_edge_declared_last() {
        assert_eq!(
            on_the_last_attempt(&GIVE_UP_LAST, 22),
            ("decide".to_string(), index_of(&GIVE_UP_LAST, ANSWERED))
        );
        let route = last_attempt_route(&GIVE_UP_LAST, 3, 22).expect("an edge is selected");
        assert!(!route.matched.is_declared_route());
    }

    /// Exit 0 is the other half of the precedence: an `exit_code: 0` edge is
    /// the exit's own route on the last attempt as on any other. §FS-rhei-programs.3.2.1
    #[test]
    fn a_zero_last_attempt_takes_its_exit_code_0_edge_ahead_of_an_exhaustion_edge_declared_first()
    {
        assert_eq!(
            on_the_last_attempt(&GIVE_UP_FIRST, 0),
            ("done".to_string(), index_of(&GIVE_UP_FIRST, FINISHED)),
            "exit 0 has an exact non-self-loop edge, so the exhaustion edge does not take it"
        );
        // A zero exit through its own edge is a declared route, which leaves
        // the result to the program. §FS-rhei-programs.3.2.1 §FS-rhei-programs.3.2
        let route = last_attempt_route(&GIVE_UP_FIRST, 3, 0).expect("an edge is selected");
        assert!(route.matched.is_declared_route());
    }

    /// The control order for exit 0. It guards the change. §FS-rhei-programs.3.2.1
    #[test]
    fn a_zero_last_attempt_takes_its_exit_code_0_edge_ahead_of_an_exhaustion_edge_declared_last() {
        assert_eq!(
            on_the_last_attempt(&GIVE_UP_LAST, 0),
            ("done".to_string(), index_of(&GIVE_UP_LAST, FINISHED))
        );
        let route = last_attempt_route(&GIVE_UP_LAST, 3, 0).expect("an edge is selected");
        assert!(route.matched.is_declared_route());
    }

    /// 75's only exact match is the self-loop, which the spent budget refuses,
    /// so the exhaustion edge takes it in both orders. A fix that dropped the
    /// exhaustion edge whenever *any* exact rule matched, the self-loop
    /// included, would halt this ticket with no route. It guards the change.
    /// §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_whose_only_exact_edge_is_the_self_loop_takes_the_exhaustion_edge() {
        for edges in [GIVE_UP_FIRST, GIVE_UP_LAST] {
            assert_eq!(
                on_the_last_attempt(&edges, 75),
                ("blocked".to_string(), index_of(&edges, GIVE_UP)),
                "declared {edges:?}"
            );
        }
    }

    /// An exit no rule names has no route of its own, in either order. It
    /// guards the change. §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_with_no_exact_edge_takes_the_exhaustion_edge() {
        for edges in [GIVE_UP_FIRST, GIVE_UP_LAST] {
            assert_eq!(
                on_the_last_attempt(&edges, 9),
                ("blocked".to_string(), index_of(&edges, GIVE_UP)),
                "declared {edges:?}"
            );
        }
    }

    /// An exact edge its own `condition:` disqualifies cannot fire, so it
    /// outranks nothing: the exhaustion edge takes the exit in either order.
    /// It guards the change. §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_whose_exact_edge_is_disqualified_takes_the_exhaustion_edge() {
        let answered_early = "  - from: preflight\n    to: decide\n    exit_code: 22\n    \
                              condition: pollAttempts < 2\n";
        for edges in [
            [GIVE_UP, answered_early, FINISHED, ASK_AGAIN],
            [answered_early, FINISHED, ASK_AGAIN, GIVE_UP],
        ] {
            assert_eq!(
                on_the_last_attempt(&edges, 22),
                ("blocked".to_string(), index_of(&edges, GIVE_UP)),
                "declared {edges:?}"
            );
        }
    }

    /// An exact edge into a destination whose `visits:` budget is spent cannot
    /// fire either, so it outranks nothing: the exhaustion edge takes the exit in
    /// either order. With the budget unspent the same edge takes it, so the spent
    /// budget is what disqualifies it. It guards the precedence's applicability
    /// against drifting from the selection's. §FS-rhei-programs.3.2.1
    #[test]
    fn a_last_attempt_whose_exact_edge_enters_a_spent_destination_takes_the_exhaustion_edge() {
        for edges in [GIVE_UP_FIRST, GIVE_UP_LAST] {
            let machine = last_attempt_machine_where_decide_declares("    visits: 1\n", &edges);
            let route_having_entered = |entered: &[(&str, u64)]| {
                let (task, metadata) = preflight_task_having_entered(3, entered);
                let route = find_program_exit_transition(
                    &machine,
                    Some(&metadata),
                    &task,
                    "preflight",
                    22,
                )
                .expect("selection should not error")
                .expect("exit 22 on the last attempt selects an edge");
                (route.to, route.selected_rule)
            };
            assert_eq!(
                route_having_entered(&[("decide", 1)]),
                ("blocked".to_string(), index_of(&edges, GIVE_UP)),
                "decide's budget is spent, declared {edges:?}"
            );
            assert_eq!(
                route_having_entered(&[]),
                ("decide".to_string(), index_of(&edges, ANSWERED)),
                "decide's budget is unspent, declared {edges:?}"
            );
        }
    }

    /// The exhaustion edge and the exact edge share `(preflight, decide)`, so
    /// only `selected_rule` says which of them fired, and with it whose
    /// `on_leave` / `on_enter` run: the exact rule's, declared second.
    /// §FS-rhei-programs.3.2.1 §FS-rhei-programs.3.2 §FS-rhei-transitions.4.4
    #[test]
    fn the_exact_rule_fires_where_the_exhaustion_edge_shares_its_pair_and_is_declared_first() {
        let give_up_to_decide =
            "  - from: preflight\n    to: decide\n    condition: pollAttempts >= pollMaxAttempts\n";
        let edges = [give_up_to_decide, ANSWERED, ASK_AGAIN];
        assert_eq!(
            on_the_last_attempt(&edges, 22),
            ("decide".to_string(), index_of(&edges, ANSWERED)),
            "the pair names both rules; the exit chose the exact one"
        );
    }

    /// The same pair with the exhaustion edge declared last. It guards the
    /// change. §FS-rhei-programs.3.2.1 §FS-rhei-transitions.4.4
    #[test]
    fn the_exact_rule_fires_where_the_exhaustion_edge_shares_its_pair_and_is_declared_last() {
        let give_up_to_decide =
            "  - from: preflight\n    to: decide\n    condition: pollAttempts >= pollMaxAttempts\n";
        let edges = [ANSWERED, ASK_AGAIN, give_up_to_decide];
        assert_eq!(
            on_the_last_attempt(&edges, 22),
            ("decide".to_string(), index_of(&edges, ANSWERED))
        );
    }

    /// The precedence orders an exact match ahead of a rule with no
    /// `exit_code:`. It does not order a `"nonzero"` catch-all against one: for
    /// an exit with no exact route, the first declared of the two still wins.
    /// It guards the change against a fix that ranks them. §FS-rhei-programs.3.2.1
    #[test]
    fn a_catch_all_and_an_exhaustion_edge_are_still_taken_in_declaration_order() {
        let catch_all_first = [DIED, GIVE_UP, ANSWERED, ASK_AGAIN];
        assert_eq!(
            on_the_last_attempt(&catch_all_first, 9),
            ("failed".to_string(), index_of(&catch_all_first, DIED))
        );
        let give_up_first = [GIVE_UP, DIED, ANSWERED, ASK_AGAIN];
        assert_eq!(
            on_the_last_attempt(&give_up_first, 9),
            ("blocked".to_string(), index_of(&give_up_first, GIVE_UP))
        );
    }

    /// While attempts remain the precedence does not apply, and the ticket's
    /// machine routes as it always has: the answer takes its edge, and 75
    /// retries. It guards the change. §FS-rhei-programs.3.2.1 §FS-rhei-run.5.1
    #[test]
    fn a_poll_with_attempts_left_routes_its_exits_as_before_in_either_order() {
        for edges in [GIVE_UP_FIRST, GIVE_UP_LAST] {
            for (exit_code, to, rule) in
                [(22, "decide", ANSWERED), (0, "done", FINISHED), (75, "preflight", ASK_AGAIN)]
            {
                let route = last_attempt_route(&edges, 1, exit_code)
                    .unwrap_or_else(|| panic!("exit {exit_code} selects an edge"));
                assert_eq!(
                    (route.to.as_str(), route.selected_rule),
                    (to, index_of(&edges, rule)),
                    "exit {exit_code}, declared {edges:?}"
                );
            }
        }
    }

    /// A plain edge: no `exit_code:` and no `condition:`.
    const MOVE_ON: &str = "  - from: preflight\n    to: decide\n";

    /// Pins the precedence's scope, the spent budget alone
    /// (§FS-rhei-programs.3.2.1): on a poll's first attempt, and on a state
    /// with no `poll:`, exit 0 takes a plain edge declared before its
    /// `exit_code: 0` edge, as it always has. That exit 0 offers a rule with no
    /// `exit_code:` at all is long-standing behaviour §FS-rhei-programs.3.3 does
    /// not describe; whether it should is a separate open question, and this
    /// test changes with its answer.
    #[test]
    fn exit_0_with_budget_left_or_no_poll_takes_a_plain_edge_declared_before_its_exit_code_0_edge() {
        let edges = [MOVE_ON, FINISHED, ASK_AGAIN];
        for (preflight_keys, what) in [(POLLS, "attempt 1 of 3"), ("", "no `poll:`")] {
            let machine = preflight_machine(preflight_keys, "", &edges);
            let (task, metadata) = preflight_task(1);
            let route =
                find_program_exit_transition(&machine, Some(&metadata), &task, "preflight", 0)
                    .expect("selection should not error")
                    .unwrap_or_else(|| panic!("exit 0 selects an edge, {what}"));
            assert_eq!(
                (route.to.as_str(), route.selected_rule),
                ("decide", index_of(&edges, MOVE_ON)),
                "{what}"
            );
        }
    }
