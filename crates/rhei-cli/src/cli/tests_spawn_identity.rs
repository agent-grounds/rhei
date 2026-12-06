// One process, one identity: an admitted agent's spawn token is the UUID its
// admission reserved under, a spawn nothing admits mints its own, two spawns a
// reset left with one visit, move and attempt still differ, and planning mints
// nothing.

// §FS-rhei-cost-accounting.3.7 §FS-rhei-evidence.2.1

mod spawn_identity {
    use super::super::*;

    const MACHINE: &str = "name: token
version: 1
states:
  review: {initial: true, description: Review}
  completed: {description: Done, final: true}
transitions:
  - {from: review, to: completed}
";

    fn agent() -> ResolvedAgent {
        ResolvedAgent {
            agent: AgentConfig::from("claude-code"),
            profile: built_in_agents().remove("claude-code").expect("claude-code"),
            mode: None,
            target: None,
            model: None,
            model_provider: None,
            model_name: None,
            timeout_secs: None,
            autonomous_args: Vec::new(),
        }
    }

    /// The plan a spawn site starts from: the first attempt of the first visit.
    fn planned(root: &Path) -> SpawnPlan {
        let runtime = root.join("runtime");
        plan_spawn_attempt(&runtime, root, "plan.1", "review", None, LogNumber::Entry(1))
    }

    /// An agent plan given its identity, as both schedulers give it.
    fn agent_id(root: &Path, admitted: Option<String>) -> String {
        let mut plan = planned(root);
        attach_agent_accounting(&mut plan, "plan.1", "review", &agent(), 1, "run-a", admitted);
        plan.invocation.expect("a spawn site gives an identity").invocation_id
    }

    /// A program plan given its identity.
    fn program_id(root: &Path) -> String {
        let mut plan = planned(root);
        attach_program_identity(&mut plan, "plan.1", "review", 1, "run-a");
        plan.invocation.expect("a spawn site gives an identity").invocation_id
    }

    /// The token of an id, and the id with it taken out.
    fn split_token(id: &str) -> (String, String) {
        let (prefix, rest) = id.split_once("::spawn-").expect("a spawn token");
        let (token, suffix) = rest.split_once("::").expect("the run after the token");
        (token.to_string(), format!("{prefix}::{suffix}"))
    }

    /// Reading a plan — a spawn site's planning, a dry run, an inspection —
    /// mints no identity; only the spawn site that starts the process does.
    #[test]
    fn planning_a_spawn_mints_no_identity() {
        let dir = tempfile::tempdir().expect("tmpdir");
        assert!(planned(dir.path()).invocation.is_none());
    }

    /// An admitted agent's token is the UUID admission handed it, spelled
    /// between the visit and the run.
    #[test]
    fn an_admitted_agent_takes_its_admission_uuid_as_its_token() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let token = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            agent_id(dir.path(), Some(token.clone())),
            format!(
                "plan.1::review::claude-code::visit-1::spawn-{token}::run-run-a::move-0::attempt-1"
            )
        );
    }

    /// The UUID admission hands the spawn is the one its reservation's
    /// `attempt:<uuid>` names in the journal: one mint, not a second beside it.
    #[test]
    fn admission_hands_the_spawn_the_uuid_it_reserved_the_attempt_under() {
        let _home = super::TempHome::new();
        let dir = tempfile::tempdir().expect("tmpdir");
        // The claim map is process-global, so this case keys a ticket of its own.
        let input = dir.path().join("spawntoken.rhei.md");
        let plan = "# Rhei: Token\n\n## Tasks\n\n### Task 1: Review\n**State:** review\n";
        fs::write(&input, plan).expect("plan");
        let machine = rhei_validator::StateMachine::from_yaml_str(MACHINE).expect("machine");
        let loaded = load_plan(&input).expect("load");
        let task_id = loaded.rhei.tasks[0].id.to_string();
        let task = find_task_by_id(&loaded.rhei.tasks, &parse_task_id(&task_id)).expect("task");
        let settings = RheiSettings::default();
        let admitted = budget_admit_spawn(
            &input, &loaded, dir.path(), &machine, &settings, task, &task_id, "review", "USD",
            &begin_budget_run(),
        )
        .expect("admission");
        let BudgetAdmission::Admitted { token, arm, .. } = admitted else {
            panic!("a fresh account admits the spawn");
        };
        let sink: Arc<dyn rhei_tui::EventSink> = Arc::new(rhei_tui::NullSink);
        budget_settle_visit(dir.path(), &task_id, arm.as_deref(), &sink);
        let account = Account::locate(dir.path()).expect("locate").expect("an account");
        let journal = account.open(false).expect("open");
        let journal = fs::read_to_string(journal.path()).expect("read the journal");
        assert!(journal.contains(&format!("\"attempt:{token}\"")), "{journal}");
        assert_eq!(journal.matches(token.as_str()).count(), 1, "minted once: {journal}");
    }

    /// An agent no project account admits, and a program, which nothing
    /// admits, each mint a UUID of their own.
    #[test]
    fn a_spawn_no_admission_covers_mints_a_token_of_its_own() {
        let dir = tempfile::tempdir().expect("tmpdir");
        for id in [agent_id(dir.path(), None), program_id(dir.path())] {
            let (token, _) = split_token(&id);
            assert!(uuid::Uuid::parse_str(&token).is_ok(), "a minted uuid: {id}");
        }
    }

    /// After a reset inside one run, the next spawn of a ticket repeats its
    /// visit, move and attempt under the same run id. The ids still differ,
    /// and so do the evidence keys they hash to; only the token differs.
    #[test]
    fn two_spawns_with_one_visit_move_and_attempt_get_distinct_ids() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let pairs = [
            (agent_id(dir.path(), None), agent_id(dir.path(), None)),
            (program_id(dir.path()), program_id(dir.path())),
        ];
        for (first, second) in pairs {
            assert_ne!(first, second);
            assert_ne!(evidence_key(&first), evidence_key(&second));
            assert_eq!(split_token(&first).1, split_token(&second).1, "only the token differs");
        }
    }
}
