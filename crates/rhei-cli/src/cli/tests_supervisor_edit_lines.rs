// Which lines of a held step are its guarded fields, read the way the plan's
// parser reads them: trimmed and every one, compared by what they say, and
// every one of them removed when the field is put back.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite.2

mod supervisor_edit_lines {
    use super::super::*;
    use super::supervisor_edits::{judge, put_back, CHAIN};

    /// `CHAIN` with `old`, which it holds once, replaced by `new`.
    fn edited(old: &str, new: &str) -> String {
        assert_eq!(CHAIN.matches(old).count(), 1, "{old:?}");
        CHAIN.replace(old, new)
    }

    /// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8: an indented
    /// or repeated line that changes what the parser reads is a change, and its
    /// put-back removes every line the parser reads as that field.
    #[test]
    fn an_indented_or_repeated_field_line_is_put_back_whole() {
        let cases = [
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.2\n  **Assignee:** someone\n", "1.3", "**Assignee:**"),
            ("**State:** fix\n", "**State:** fix\n**State:** cancelled\n", "1.2", "**State:**"),
            ("**State:** fix\n", " **State:** cancelled\n", "1.2", "**State:**"),
            ("**Prior:** Task 1.1\n", "**Prior:** Task 1.1\n**Prior:** Task 1.3\n", "1.2", "**Prior:**"),
            ("**Prior:** Task 1.2\n", " **Prior:** Task 1.1\n", "1.3", "**Prior:**"),
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.1\n   **Prior:** Task 1.2\n", "1.3", "**Prior:**"),
        ];
        for (old, new, id, field) in cases {
            let verdict = judge(&["1.2", "1.3"], Some(&[]), &edited(old, new));
            assert_eq!(verdict.items, [format!("Task ss.{id}'s {field} line")], "{new:?}");
            assert_eq!(put_back(&verdict), CHAIN, "{new:?}");
        }
    }

    /// §FS-rhei-supervisor-rewrite.2: spacing the parser does not read is no
    /// difference, in a field line or in the heading.
    #[test]
    fn spacing_the_parser_does_not_read_is_no_difference() {
        for (old, new) in [
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.2 \n"),
            ("**Prior:** Task 1.2\n", "  **Prior:**  Task 1.2\n"),
            ("**Prior:** Task 1.1\n", "**Prior:** 1.1\n"),
            ("**State:** review\n", "**State:** `review`\n"),
            ("#### Task 1.2: Fix findings", "####  Task 1.2: Fix findings"),
        ] {
            assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &edited(old, new)), RegionVerdict::default(), "{new:?}");
        }
    }

    /// §FS-rhei-supervisor-rewrite.5: on a step with history a repeated State
    /// line is text like any other, so the section is put back whole.
    #[test]
    fn a_repeated_state_line_on_a_step_with_history_is_put_back_whole() {
        let verdict = judge(&["1.3"], Some(&[]), &edited("**State:** fix\n", "**State:** fix\n**State:** fix\n"));
        assert_eq!(verdict.items, ["Task ss.1.2, which has history"]);
        assert_eq!(put_back(&verdict), CHAIN);
    }
}
