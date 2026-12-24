    // agent-grounds/rhei#897 in the parts that need no run: the trail line a
    // fanned-out arm is given, the one every other state keeps, and the fold
    // that keeps each arm's entry apart from its siblings' and its task's.

    // §FS-rhei-memory.3.4 §FS-rhei-memory.4.2 §FS-rhei-note.2

    /// The trail line and the whole prompt for Task 1 of a one-task plan in
    /// `review`, under `machine`, as the invocation for `model` is given them.
    fn note_arm_trail(machine: &str, model: Option<&str>) -> (String, String) {
        let rhei = rhei_core::parse(
            "# Rhei: Note arms\n\n## Tasks\n\n### Task 1: Review\n**State:** review\n",
        )
        .expect("plan should parse");
        let machine =
            rhei_validator::StateMachine::from_yaml_str(machine).expect("machine should parse");
        let workspace = tempfile::tempdir().expect("tmpdir");
        let context = RuntimeTemplateContext {
            task_roots: None,
            plan_tasks: None,
            workspace_root: workspace.path(),
            checkout_root: workspace.path(),
            plan_path: workspace.path(),
            state_machine_path: None,
            plan_title: &rhei.title,
            task: &rhei.tasks[0],
            state_name: "review",
            current_state_raw: "review",
            machine: &machine,
            metadata: None,
            target: None,
            model,
            model_provider: None,
            model_name: None,
            agent: Some("codex"),
            agent_mode: None,
            tooling: None,
            memory: None,
        };
        let prompt = compose_agent_prompt(&context).expect("prompt");
        (render_leaving_a_trail(&context), prompt)
    }

    /// The note bullet of a trail, the one line an agent takes its command from.
    fn note_arm_bullet(trail: &str) -> &str {
        trail.lines().find(|line| line.starts_with("- You may leave **one** note")).unwrap_or("")
    }

    /// §FS-rhei-memory.3.4 §FS-rhei-states.3.3: on an `all_models` state the
    /// arm is told `--arm` with the identity its result fragment is keyed by —
    /// the model's slug, which the fragment path in the same prompt shows — and
    /// that the slot is its own.
    #[test]
    fn a_fanned_out_arms_trail_line_names_the_slot_its_fragment_identity_keys() {
        let (trail, prompt) = note_arm_trail(
            r#"
name: note-arms
version: 1
models: [Alpha, Beta]
states:
  review:
    description: review
    instructions: Review it.
    initial: true
    all_models: [Alpha, Beta]
  done:
    description: done
    final: true
transitions:
  - from: review
    to: done
"#,
            Some("Alpha"),
        );
        // One rule keys both: the fragment's file stem is the arm's identity.
        assert!(prompt.contains("`runtime/results/1/review/1/alpha.md`"), "{prompt}");
        assert_eq!(
            note_arm_bullet(&trail),
            "- You may leave **one** note for later tickets anywhere in this project: `rhei note \
             --task 1 --arm alpha \"<fact>\"`, at most 3 lines, for something the next ticket \
             would otherwise rediscover. This state fans out, so the slot is this arm's own: \
             every other arm of this task has its own, and no other arm's call replaces yours. \
             A second call by this arm replaces it: `runtime/notes.md` keeps every record, and \
             an arm's last record there is its live one. Spending it on `--restate <id>` or \
             `--strike <id>` in place of the fact leaves you none of your own. Never edit \
             `runtime/notes.md` by hand."
        );
    }

    /// §FS-rhei-memory.3.4: a state that runs one invocation keeps the bullet it
    /// had before arms existed, byte for byte. A guard on what the fix must not
    /// change, so it passes before the fix as well as after.
    #[test]
    fn a_single_invocations_trail_line_is_unchanged() {
        let (trail, _) = note_arm_trail(
            r#"
name: note-arms
version: 1
states:
  review:
    description: review
    instructions: Review it.
    initial: true
    agent: codex
  done:
    description: done
    final: true
transitions:
  - from: review
    to: done
"#,
            None,
        );
        assert_eq!(
            note_arm_bullet(&trail),
            "- You may leave **one** note for later tickets anywhere in this project: `rhei note \
             --task 1 \"<fact>\"`, at most 3 lines, for something the next ticket would otherwise \
             rediscover. A second call replaces it: `runtime/notes.md` keeps every record, and a \
             task's last record there is its live one. Spending it on `--restate <id>` or \
             `--strike <id>` in place of the fact leaves you none of your own. Never edit \
             `runtime/notes.md` by hand."
        );
    }

    /// §FS-rhei-memory.4.2 §FS-rhei-note.3.2: each arm `T@<identity>` and the
    /// task `T` are three writers. An arm's second record supersedes only its
    /// own first, and a bare `strikes T` takes the task's entry and no arm's. A
    /// guard: the writer token is one word, so today's fold already reads it so,
    /// and a store a newer rhei writes must keep composing in an older one.
    #[test]
    fn the_fold_keeps_each_arms_entry_apart_from_its_siblings_and_its_task() {
        let store = "- [p.1@mock-alpha] alpha's first\n- [p.1@mock-beta] beta's fact\n\
                     - [p.1] the task's own\n- [p.1@mock-alpha] alpha's second\n\
                     - [p.2 strikes p.1]\n";
        let folded: Vec<String> = fold_note_store(store)
            .into_iter()
            .map(|entry| format!("{}|{}", entry.task, entry.text))
            .collect();
        assert_eq!(folded, vec!["p.1@mock-beta|beta's fact", "p.1@mock-alpha|alpha's second"]);
    }

    /// §FS-rhei-memory.4.5: the overflow line states the fold's step 2 per writer
    /// once the store holds a record an arm wrote, and a store no arm wrote to
    /// renders the line it always did, byte for byte.
    #[test]
    fn the_overflow_line_states_the_rule_per_writer_once_an_arm_wrote() {
        let overflow = |store: &str| {
            let block = render_note_store(store, "runtime/notes.md");
            block.lines().find(|line| line.starts_with('\u{2026}')).unwrap_or("").to_string()
        };
        let mut store = String::new();
        for n in 1..=25 {
            store.push_str(&format!("- [plan.{n}] fact number {n}\n"));
        }
        store.push_str("- [plan.26 strikes plan.1@mock-alpha]\n");
        assert_eq!(
            overflow(&store),
            "\u{2026} 1 earlier notes not shown \u{2014} read runtime/notes.md; a task's last \
             record there is its live one",
            "naming an arm's entry is not writing as one"
        );
        store.push_str("- [plan.1@mock-alpha] an arm's fact\n");
        assert_eq!(
            overflow(&store),
            "\u{2026} 2 earlier notes not shown \u{2014} read runtime/notes.md; each writer's \
             last record there is its live one, each fan-out arm a writer apart from its task"
        );
    }

    /// §FS-rhei-memory.4.5 §FS-rhei-memory.3.4: the one gate both of a prompt's
    /// pointers to the store ask. A fanned-out arm reads the rule per writer
    /// whatever the store holds; any other reader does once an arm wrote a
    /// record, and a record that only names an arm's entry is no arm's writing.
    #[test]
    fn the_fold_rule_gate_is_the_reader_or_a_record_an_arm_wrote() {
        let unwritten = parse_note_store("- [p.1] its own\n- [p.2 strikes p.1@mock-alpha]\n");
        let written = parse_note_store("- [p.1] its own\n- [p.1@mock-alpha] an arm's fact\n");
        for (reader_is_arm, records, want) in [
            (false, &[][..], NOTE_FOLD_RULE),
            (false, &unwritten[..], NOTE_FOLD_RULE),
            (false, &written[..], NOTE_FOLD_RULE_PER_WRITER),
            (true, &[][..], NOTE_FOLD_RULE_PER_WRITER),
            (true, &unwritten[..], NOTE_FOLD_RULE_PER_WRITER),
        ] {
            assert_eq!(note_fold_rule(reader_is_arm, records), want, "{reader_is_arm} {records:?}");
        }
    }
