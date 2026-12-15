use squeal_lint::core::*;

fn finding(rule: Option<&str>, message: &str, line: Option<u32>) -> LintFinding {
    eslint_findings(
        &[EslintMessage {
            rule_id: rule.map(str::to_owned),
            message: message.into(),
            severity: 2,
            line,
            column: None,
        }],
        "report(1);\n  report( 2 );\r\n",
    )
    .remove(0)
}

#[test]
fn legacy_fingerprint_and_location() {
    let a = finding(
        Some("no-unused-vars"),
        "'count' is assigned a value but never used.",
        Some(2),
    );
    let b = finding(Some("no-undef"), "'report' is not defined.", Some(1));
    let c = finding(
        None,
        "Unused eslint-disable directive (no problems were reported from 'no-console').",
        None,
    );
    assert_eq!(a.line_hash, line_hash("report(2);"));
    assert_eq!(
        (c.line, c.column, c.line_hash.clone()),
        (0, 0, line_hash(""))
    );
    assert_eq!(
        lint_fingerprint(&[a, b, c]).as_deref(),
        Some("df70b396f31887cf")
    );
}

#[test]
fn exact_first_then_changed_line_pairs_by_occurrence() {
    let deps = |line, n| {
        finding(
            Some("react-hooks/exhaustive-deps"),
            &format!("a Hook (at line {n}) change on every render"),
            Some(line),
        )
    };
    let (first, second, moved) = (deps(1, 40), deps(2, 60), deps(2, 20));
    let delta = match_findings(
        &[first.clone(), second.clone()],
        std::slice::from_ref(&moved),
    );
    assert_eq!(delta.removed, std::slice::from_ref(&first));
    assert!(delta.added.is_empty());
    assert_eq!(
        match_findings(
            &[first.clone(), first.clone()],
            std::slice::from_ref(&second)
        )
        .removed,
        std::slice::from_ref(&first)
    );
    assert_eq!(
        match_findings(std::slice::from_ref(&first), &[second, moved.clone()]).added,
        std::slice::from_ref(&moved)
    );
    assert_eq!(
        lint_transition(Some(&[first]), Some(&[moved]), LintCause::Edit),
        None
    );
}

#[test]
fn transition_table() {
    use LintChangeKind::*;
    let a = [finding(None, "line 1", None)];
    let b = [finding(None, "line 2", None)];
    let pass = Some(&[][..]);
    let fail = Some(&a[..]);
    for (before, after, kind) in [
        (None, pass, None),
        (None, fail, Some(FirstSeenFail)),
        (pass, fail, Some(PassToFail)),
        (fail, None, Some(Removed)),
        (fail, pass, Some(FailToPass)),
        (fail, Some(&b[..]), Some(FailChanged)),
        (fail, fail, None),
        (pass, None, None),
    ] {
        assert_eq!(
            lint_transition(before, after, LintCause::Edit).map(|c| c.kind),
            kind
        );
        assert_eq!(lint_transition(before, after, LintCause::Config), None);
    }
}
