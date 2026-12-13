use super::super::history::{prior, stopped};
use super::*;
use crate::socket::native::{Operation, Prior, Route};

#[test]
#[ignore = "requires paired Node executables"]
fn lost_history_answer_keeps_the_original_failure_and_side_counts_paid() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    c.fail();
    let f = &c.f;
    f.service
        .unregister(&f.settings.root, &c.id, end())
        .unwrap();
    stopped(f);
    fs::write(f.settings.root.join("x.test.mjs"), "").unwrap();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false},"lint":{"enabled":true}}"#,
    )
    .unwrap();
    c.sql(
        StoreKind::Code,
        r#"INSERT INTO meta VALUES('pass:@id','{"revision":1}');"#,
    );
    c.sql(
        StoreKind::Lint,
        r#"INSERT INTO meta VALUES('lint-cursor:@id','{"revision":1,"environment":"env"}');
        INSERT INTO checks VALUES(1,'x.js','eslint');
        INSERT INTO states VALUES('@id',1,'fail','K','fail','F','blob',1,0,NULL,10);
        INSERT INTO transitions VALUES(NULL,'@id',1,'pass-to-fail','[]','[]',1,10);"#,
    );
    let mut h = policy::delayed(false);
    h.harness = c.who;
    let admit = |prior| {
        native_hook(
            f,
            &h,
            Operation::Admit {
                engine: None,
                prior,
            },
        )
    };
    let (
        Route::History(epoch),
        Reply::Answer {
            report: None,
            generation: Some(g),
            answer: Answer::Block(text),
        },
    ) = admit(Prior::Missing).unwrap()
    else {
        panic!("expected a recorded first answer")
    };
    let text = text.as_str().unwrap();
    for line in [
        "workspace not confirmed",
        "red",
        "sq why",
        "sq code",
        "Lint: 1 file with findings",
        "sq lint",
    ] {
        assert!(text.contains(line), "missing {line}: {text}");
    }
    // Lose the answer without a vote. A missing prior cannot open again.
    let sides = || [1, 2].map(|i| f.service.writers[i].stats().submitted);
    let paid = sides();
    assert_eq!(admit(Prior::Missing).err(), Some(Refusal::Conflict));
    let (route, next) = admit(prior(f, &h)).unwrap();
    assert!(route == Route::History(epoch));
    assert!(
        matches!(next, Reply::Answer { report: None, generation: Some(same), answer: Answer::Silent } if same == g)
    );
    assert_eq!(sides(), paid);
    writer::snapshot(&f.service.scratch, StoreKind::Lint, |tx| {
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM views WHERE fingerprint='F' AND told='count'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(count, 1);
        Ok(())
    })
    .unwrap();
}
