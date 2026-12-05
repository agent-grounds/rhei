// What an admission checkpoint prints for the members it found, by the run's
// `--rhei` scope: the three callers print exactly these lines. §FS-rhei-panta.6.2.1

mod admission_checkpoint_lines_tests {
    use super::super::*;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_string()).collect()
    }

    #[test]
    fn an_unrestricted_run_admits_every_new_member() {
        assert_eq!(
            admission_checkpoint_lines(&ids(&["late", "later"]), &rhei_scope_set(&[])),
            vec!["Admitted 2 new rhei member(s): late, later".to_string()]
        );
    }

    #[test]
    fn a_narrowed_run_admits_only_its_own_and_locks_the_rest() {
        let scope = rhei_scope_set(&ids(&["named", "late"]));
        assert_eq!(
            admission_checkpoint_lines(&ids(&["late", "other", "stray"]), &scope),
            vec![
                "Admitted 1 new rhei member(s): late".to_string(),
                "Locked 2 new rhei member(s) outside the --rhei scope (not scheduled): other, stray"
                    .to_string(),
            ]
        );
    }

    #[test]
    fn a_narrowed_run_with_nothing_out_of_scope_prints_no_locked_line() {
        let scope = rhei_scope_set(&ids(&["named", "late"]));
        assert_eq!(
            admission_checkpoint_lines(&ids(&["late"]), &scope),
            vec!["Admitted 1 new rhei member(s): late".to_string()]
        );
    }

    #[test]
    fn a_narrowed_run_never_calls_an_out_of_scope_member_admitted() {
        let lines = admission_checkpoint_lines(&ids(&["late"]), &rhei_scope_set(&ids(&["named"])));
        assert_eq!(
            lines,
            vec!["Locked 1 new rhei member(s) outside the --rhei scope (not scheduled): late".to_string()]
        );
    }
}
