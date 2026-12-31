use super::*;
use squeal_hooks::stop::Reason;

pub(super) fn lint(rig: &Rig) {
    for id in 1..=6 {
        let tool = if id == 6 { "oxlint" } else { "eslint" };
        rig.sql(
            StoreKind::Lint,
            &format!(
                r#"
        INSERT INTO checks VALUES({id},'file{id}.js','{tool}');
        INSERT INTO states VALUES('@id',{id},'fail','K','fail','F','blob',2,0,NULL,100);
        INSERT INTO transitions VALUES(NULL,'@id',{id},'pass-to-fail','[{{"rule":"a","message":"bad"}}]','[]',2,100);"#
            ),
        );
    }
}

#[test]
fn requested_stop_is_appended_to_news_but_precedes_a_blocks_only_header() {
    let rig = Rig::new();
    rig.sql(
        StoreKind::Lint,
        "INSERT INTO checks VALUES(10,'new.js','oxlint');
        INSERT INTO states VALUES ('@id',10,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,100);",
    );
    rig.inspect(true, |f, s, d| {
        let news = "SQUEAL · news".into();
        let notice = concat!(
            "Squeal: the daemon is stopped by request, so Stop does not hold for the checks it requires: ",
            "at revision 1, 2 test files are not current: a, b; 1 lint check is not linted: new.js (oxlint). ",
            "`'/path to/sq' start` starts a daemon, which runs them."
        );
        let mut r = report(f, true);
        assert_eq!(stop_text::fast(&r, f, s, d, Some(&news)).unwrap(), js![news, "\n", notice]);
        r.reasons.push(Reason::FullSuite);
        let checkpoint = concat!(
            "Squeal policy stop.requireFullSuite is on and no full-suite checkpoint completed at revision 1; ",
            "none completed at any revision. `'/path to/sq' run --all` starts one."
        );
        assert_eq!(stop_text::fast(&r, f, s, d, Some(&news)).unwrap(), js![checkpoint, "\n", notice, "\n\n", news]);
        r.news = false;
        let status = delivery::status(s, d).unwrap();
        assert_eq!(stop_text::fast(&r, f, s, d, None).unwrap(), js![checkpoint, "\n", notice, "\n\n", status]);
    });
    rig.inspect(false, |f, s, d| {
        let fast = stop_text::fast(&report(f, false), f, s, d, None).unwrap();
        let hold = waited(f, 0);
        let slow = stop_text::slow(&hold, f, s, d, &[]).unwrap().finish(None);
        for (text, wait) in [(fast, "1 lint check is"), (slow, "after 1.3 s 1 lint check is still")] {
            let text = text.as_str().unwrap();
            let reason = text.split_once("\n\n").unwrap().0;
            assert!(reason.contains(&format!("the last group at stop and {wait} not linted at revision 1: new.js (oxlint). `'/path to/sq' run last --wait`")));
            assert!(!reason.contains(" start`"));
        }
    });
}

#[test]
fn sixth_lint_failure_remains_required_even_when_stopped_and_others_are_open() {
    let rig = Rig::new();
    lint(&rig);
    rig.inspect(true, |f, s, d| {
        let hold = waited(f, 1);
        let text = stop_text::slow(&hold, f, s, d, &[]).unwrap().finish(None);
        let required = "Squeal policy lint.blocking is on and 1 file went to fail lint since this session started: file6.js. `'/path to/sq' lint --changed` lists them.";
        let findings = "Squeal policy checks puts the last group at stop and the last group ran at revision 1: 1 file has lint findings: file6.js (oxlint).";
        let last = "This is Stop's last hold this turn: no later Stop in it waits for the last group, and `'/path to/sq' run last --wait` runs it and waits for its results.";
        assert_eq!(text, js![findings, "\n", required, "\n", last, "\n\n", delivery::status(s, d).unwrap()]);
        let fast = stop_text::fast(&report(f, false), f, s, d, None).unwrap();
        let mut lines = fast.as_str().unwrap().lines();
        assert_eq!(lines.next(), Some(required));
        assert!(lines.next().unwrap().contains("file1.js, file2.js, file3.js, file4.js, file5.js. `'/path to/sq' lint --changed`"));
        assert!(lines.next().unwrap().contains("stopped by request"));
    });
}

#[test]
fn refinement_only_lists_all_groups_in_policy_order_and_keeps_runner_names() {
    let rig = Rig::new();
    rig.sql(StoreKind::Main, "DELETE FROM main.test_file_keys");
    rig.inspect(false, |f, s, d| {
        let text = stop_text::fast(&report(f, false), f, s, d, None).unwrap();
        let text = text.as_str().unwrap();
        let reasons = text.split_once("\n\n").unwrap().0;
        let mut lines = reasons.lines();
        for group in ["earlier", "later"] {
            let line = lines.next().unwrap();
            assert!(line.starts_with(&format!("Squeal policy checks puts the {group} group at stop and ")));
            assert!(line.contains(&format!("not yet listed the test files of revision 1, so new {group} test files are not counted.")));
            for runner in s.header.runners.iter().flatten() {
                assert!(line.contains(runner.as_str().unwrap()));
            }
        }
        assert!(lines.next().is_none());
    });
}

#[test]
fn no_missing_evidence_substitution_and_no_churn_header_from_a_later_revision() {
    Rig::new().inspect(false, |f, s, d| {
        let mut r = report(f, false);
        for missing in [Reason::Code, Reason::Lint, Reason::CurrentFailures] {
            r.reasons = vec![missing];
            assert!(stop_text::fast(&r, f, s, d, None).is_err());
        }
        r.reasons = vec![Reason::RevisionChangedThrice];
        let churn = "Squeal: the revision changed 3 times while Stop decided, now past revision 1; stop again to decide at the newest.";
        assert_eq!(stop_text::fast(&r, f, s, d, None).unwrap(), js![churn, "\n\n", delivery::status(s, d).unwrap()]);
        r.revision = 2;
        assert!(stop_text::fast(&r, f, s, d, None).is_err());
    });
}

#[test]
fn captured_code_and_non_required_lint_come_after_the_required_block() {
    let rig = Rig::new();
    lint(&rig);
    rig.sql(
        StoreKind::Code,
        r#"
        INSERT INTO meta VALUES('pass:@id','{"revision":2}');
        INSERT INTO checks VALUES(1,'x.ts','fn',0);
        INSERT INTO files VALUES('@id','x.ts','a','typescript',1,128,1,0);
        INSERT INTO counts VALUES('a','typescript',1,'[{"qualifiedName":"fn","occurrence":0,"range":{"startLine":2},"complexity":23}]','[]',1);
        INSERT INTO states VALUES('@id',1,'complexity','fail',23,20,100,'a',2,NULL,NULL);
        INSERT INTO transitions VALUES(NULL,'@id',1,'complexity','pass-to-fail','pass','fail',18,23,20,2,100);"#,
    );
    rig.inspect(false, |f, s, d| {
        let r = report(f, false);
        let text = stop_text::fast(&r, f, s, d, None).unwrap();
        let lines: Vec<_> = text
            .as_str()
            .unwrap()
            .split_once("\n\n")
            .unwrap()
            .0
            .lines()
            .collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[1].contains("the earlier group at stop"));
        assert!(lines[2].contains("fn (x.ts:2). `'/path to/sq' code --changed` lists them."));
        assert!(lines[3].ends_with("`'/path to/sq' lint --changed` lists them."));
    });
}
