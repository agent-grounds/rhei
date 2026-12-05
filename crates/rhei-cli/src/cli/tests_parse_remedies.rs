// Combined diagnostics keep each structured edit across source groups, using
// the invocation independently of those sources. §FS-rhei-errors.1.2

mod parse_remedies {
    use super::*;
    use rhei_core::parser::{ParseError, ParseErrorKind};

    /// Exercise the grouped reporter's policy independently of document grammar:
    /// every applicable edit survives every group and both ordering variants.
    /// §FS-rhei-errors.1.7 §FS-rhei-plan-language.2.2
    #[test]
    fn workspace_parse_help_keeps_all_source_edits_and_one_caller_retry() {
        let retry = "rhei validate ./audit --state-machine ./custom.yaml";
        let mut target = HelpTarget::new(Some(PathBuf::from("./audit")), true, None);
        target.retry = Some(retry.into());
        let _scope = enter_help_target(target);
        for tasks_section_follows in [false, true] {
            for reverse in [false, true] {
                let mut errors = vec![
                    ParseError::new("plain refusal", Some(1)),
                    ParseError { kind: ParseErrorKind::RetiredStatesLine,
                        ..ParseError::new("retired line", Some(3)) },
                    ParseError { kind: ParseErrorKind::RetiredStatesLine,
                        ..ParseError::new("retired line", Some(4)) },
                    ParseError { kind: ParseErrorKind::TaskHeadingAboveTasks { tasks_section_follows },
                        ..ParseError::new("misplaced task", Some(2)) },
                ];
                if reverse {
                    errors.reverse();
                }
                let groups: Vec<_> = ["audit/tasks/01.md", "audit/tasks/02.md"].into_iter()
                    .map(|path| ParseErrorGroup { path: path.into(), input: String::new(), errors: errors.clone() })
                    .collect();
                let report = workspace_parse_errors_report(&groups);
                let help = report.help().expect("grouped report has help").to_string();
                for path in ["audit/tasks/01.md", "audit/tasks/02.md"] {
                    for line in [3, 4] {
                        assert!(help.replace('\\', "/").contains(&format!("delete line {line} of {path}")), "{help}");
                    }
                    let edit = if tasks_section_follows {
                        "move the task at line 2 under `## Tasks`"
                    } else {
                        "add a `## Tasks` line above line 2"
                    };
                    assert!(help.replace('\\', "/").contains(&format!("{edit} in {path}")), "{help}");
                }
                assert_eq!(help.matches("re-run:").count(), 1, "{help}");
                assert!(help.ends_with(retry), "{help}");
                assert!(!help.contains("task metadata"), "{help}");
            }
        }
    }
}
