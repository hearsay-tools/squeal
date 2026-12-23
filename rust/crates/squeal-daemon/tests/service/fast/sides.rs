use super::policy::{block, delayed};
use super::*;

impl Case {
    pub(super) fn sql(&self, store: StoreKind, statements: &str) {
        let wt =
            squeal_store::layout::worktree_id_of_real_path(self.f.settings.root.to_str().unwrap());
        let sql = statements.replace("@id", &wt);
        let mut ticket = self
            .f
            .writers
            .as_ref()
            .unwrap()
            .writer(store)
            .submit(Job::new("side", Priority::Edit, move |tx| {
                tx.execute_batch(&sql)
            }))
            .unwrap();
        wait(|| match ticket.poll() {
            None => false,
            Some(writer::Completion::Committed(())) => true,
            Some(
                writer::Completion::RolledBack { error, .. } | writer::Completion::Ambiguous(error),
            ) => panic!("fixture: {error}"),
        });
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn sixth_required_lint_finding_and_delta_count_together_once() {
    // Exercise explicitly historical evidence, never a Fresh fallback.
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    fs::write(c.f.settings.root.join("squeal.config.json"),r#"{"stop":{"maxHolds":2},"lint":{"enabled":true,"blocking":true},
    "checks":[{"name":"early","lint":["eslint"],"at":"manual"},{"name":"last","lint":true,"at":"stop"}]}"#).unwrap();
    // These settings leave no runner, and the daemon records that once. Let it
    // land first: a hook refuses evidence that moves while it reads.
    let id = squeal_store::layout::worktree_id_of_real_path(c.f.settings.root.to_str().unwrap());
    let row = squeal_store::failed_runners::key(&id);
    wait(|| {
        writer::snapshot(&c.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row("SELECT count(*) FROM meta WHERE key=?", [&row], |r| {
                r.get::<_, i64>(0)
            })
        })
        .unwrap()
            == 1
    });
    c.open("main");
    c.act("main", settlement::Action::RecordWait);
    for id in 1..=6 {
        let tool = if id == 6 { "oxlint" } else { "eslint" };
        c.sql(StoreKind::Lint,&format!(r#"INSERT INTO checks VALUES({id},'file{id}.js','{tool}');
 INSERT INTO states VALUES('@id',{id},'fail','K','fail','F','blob',2,0,NULL,100);
 INSERT INTO transitions VALUES(NULL,'@id',{id},'pass-to-fail','[{{"rule":"a","message":"bad"}}]','[]',2,100);"#));
    }
    for accepted in [false, true] {
        let (text, id) = block(c.history(false, false));
        assert!(
            text.contains("sq lint --changed") && text.contains("file6.js"),
            "{text}"
        );
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        assert!(matches!(
            c.f.service.event(
                &c.f.settings.root,
                &c.id,
                &delayed(false),
                end(),
                |ctx, h| hooks::drive::Step::take(ctx, h)?.fast_fixture(ctx, Some(false), None)
            ),
            Err(Refusal::Busy)
        ));
        c.vote("main", id.expect("held lint delta"), accepted);
        assert_eq!(c.turn("main").unwrap().0.holds, i64::from(accepted));
    }
    // Told transition is quiet. Active suppresses the nonrequired block.
    let (_, id) = block(c.history(true, false));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 2);
}

#[test]
#[ignore = "requires paired Node executables"]
fn code_alone_waits_but_new_crossing_blocks_without_spending_a_hold() {
    let c = Case::new(
        Harness::ClaudeCode,
        r#""complexity":{"enabled":true,"blocking":true}"#,
        RED,
    );
    c.wait_code();
    c.sql(StoreKind::Code,r#"
 INSERT INTO checks VALUES(1001,'x.ts','fn',0);
 INSERT INTO files VALUES('@id','x.ts','a','typescript',1,128,1,0);
 INSERT INTO counts VALUES('a','typescript',1,'[{"qualifiedName":"fn","occurrence":0,"range":{"startLine":2},"complexity":23}]','[]',1);
 INSERT INTO states VALUES('@id',1001,'complexity','fail',23,20,10,'a',1,NULL,NULL);
 INSERT INTO transitions VALUES(NULL,'@id',1001,'complexity','pass-to-fail','pass','fail',18,23,20,0,100);"#);
    c.open("main");
    let first = c.main(false);
    assert!(
        matches!(
            first,
            Reply::Answer {
                answer: Answer::Silent,
                report: None,
                ..
            }
        ),
        "{:?}",
        first.encode()
    );
    c.sql(StoreKind::Code,"UPDATE states SET edited_revision=2,edited_at=110 WHERE check_id=1001;
 INSERT INTO transitions VALUES(NULL,'@id',1001,'complexity','pass-to-fail','pass','fail',18,23,20,2,110);");
    assert!(matches!(
        c.main(true),
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        }
    ));
    for _ in 0..2 {
        let (text, id) = block(c.main(false));
        assert!(
            text.contains("sq code --changed") && text.contains("x.ts"),
            "{text}"
        );
        assert!(id.is_none());
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
    }
}
