// Re-parenting a `**Prior:**` written with its kind keyword: the same reference
// as the bare id, so it moves the same way and keeps its keyword. §FS-rhei-library.4.3
mod templates_union_keyword_prior_tests {
    use super::super::*;
    use super::templates_union_tests::ticket_file;

    /// The `**Prior:**` line of a re-parented body, whole, so a failure quotes
    /// what placement actually wrote.
    fn prior_lines(body: &str) -> Vec<&str> {
        body.lines().filter(|line| line.starts_with("**Prior:**")).collect()
    }

    /// The report's own template: two `Review` tickets, the second naming the
    /// first with the kind keyword rhei's writers emit, placed under ticket `2`.
    /// The keyword stays and only the id moves, exactly as the bare form does.
    /// §FS-rhei-library.4.3
    #[test]
    #[ignore = "red until #889: a keyworded Prior keeps its template-local id; implement removes this"]
    fn a_keyworded_prior_naming_a_template_task_moves_and_keeps_its_keyword() {
        let body = "### Review 1: Review checkout authentication\n**State:** inspect\n\n\
                    ### Review 2: Review checkout storage\n**State:** inspect\n**Prior:** Review 1\n";
        let mut files = vec![ticket_file("security-review", body)];
        reparent(&mut files, Some("2"));
        assert_eq!(
            prior_lines(&files[0].body),
            vec!["**Prior:** Review 2.1"],
            "`Review 1` names the template's own ticket, so it must become the placed `2.1` \
             with its keyword kept; got:\n{}",
            files[0].body
        );
    }

    /// In one list only the references naming a template task move. A host or
    /// cross-rhei reference, keyworded or bare, and a keyworded id no template
    /// ticket declares are left exactly as written. §FS-rhei-library.4.3
    #[test]
    #[ignore = "red until #889: a keyworded Prior in a list keeps its template-local id; implement removes this"]
    fn a_mixed_prior_list_moves_only_the_template_ids() {
        let body = "### Step coordinate: Coordinate\n**State:** review\n\n\
                    ### Step record: Record\n**State:** review\n\n\
                    ### Step publish: Publish\n**State:** review\n\
                    **Prior:** Step coordinate, other-rhei.gate, Task other-rhei.x, record, Step unknown\n";
        let mut files = vec![ticket_file("review", body)];
        reparent(&mut files, Some("ticket"));
        assert_eq!(
            prior_lines(&files[0].body),
            vec![
                "**Prior:** Step ticket.coordinate, other-rhei.gate, Task other-rhei.x, \
                 ticket.record, Step unknown"
            ],
            "only `Step coordinate` and `record` name template tasks; got:\n{}",
            files[0].body
        );
    }

    /// `under:` inside a template and `--into <rhei>.<task>` outside it are one
    /// re-parenting applied twice, so a keyworded reference composes as the bare
    /// one does: the id moves twice and the keyword stays. §FS-rhei-library.4.3
    #[test]
    #[ignore = "red until #889: a keyworded Prior survives two re-parentings unmoved; implement removes this"]
    fn two_reparentings_compose_on_a_keyworded_prior() {
        let body = "### Step coordinate: Coordinate\n**State:** review\n\n\
                    ### Step record: Record\n**State:** review\n**Prior:** Step coordinate\n";
        let mut files = vec![ticket_file("review", body)];
        reparent(&mut files, Some("ticket"));
        reparent(&mut files, Some("release"));
        assert_eq!(
            prior_lines(&files[0].body),
            vec!["**Prior:** Step release.ticket.coordinate"],
            "got:\n{}",
            files[0].body
        );
    }

    /// A keyworded `**Prior:**` quoted inside a fence is prose, not a reference,
    /// and stays as written while the live one beside it moves.
    /// §FS-rhei-library.4.3 §FS-rhei-plan-language.2.1
    #[test]
    #[ignore = "red until #889: the live keyworded Prior beside a fence keeps its template-local id; implement removes this"]
    fn a_fenced_keyworded_prior_stays_while_the_live_one_moves() {
        let body = "### Step coordinate: Coordinate\n**State:** review\n\n\
                    ### Step record: Record\n**State:** review\n**Prior:** Step coordinate\n\n\
                    Write it like this:\n\n```markdown\n**Prior:** Step coordinate\n```\n";
        let mut files = vec![ticket_file("review", body)];
        reparent(&mut files, Some("ticket"));
        assert_eq!(
            prior_lines(&files[0].body),
            vec!["**Prior:** Step ticket.coordinate", "**Prior:** Step coordinate"],
            "the live reference moves and the fenced one is quoted verbatim; got:\n{}",
            files[0].body
        );
    }
}
