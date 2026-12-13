use super::*;
#[test]
fn lost_resume_repeats_on_a_new_pin_but_never_upgrades_a_retained_seed() {
    let r = Rig::new();
    r.sql(StoreKind::Main,"INSERT INTO revisions VALUES('@wt',1,1,NULL,0,'watch','[]'); INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1); INSERT INTO known_states(worktree_id,check_id,outcome,validity,summary) VALUES('@wt',1,'fail','current','old failure')");
    r.sql(
        StoreKind::Code,
        r#"INSERT INTO meta VALUES('pass:@wt','{"revision":1}')"#,
    );
    r.sql(
        StoreKind::Lint,
        "INSERT INTO meta VALUES('lint-failed:@wt','old lint reason')",
    );
    let h = Harness::ClaudeCode;
    let (p, c) = r.start("a", h, "resume");
    r.sql(
        StoreKind::Main,
        "INSERT INTO revisions VALUES('@wt',2,2,NULL,0,'watch','[]'); DELETE FROM known_states",
    );
    r.sql(
        StoreKind::Lint,
        "UPDATE meta SET value='new reason' WHERE key='lint-failed:@wt'",
    );
    let text = r.header(&p, &c, h, false);
    assert!(
        text.contains("registered at revision 1")
            && text.contains("old failure")
            && text.contains("stale")
            && !text.contains("Known failures: 1"),
        "{text}"
    );
    assert!(
        text.contains("my sq code lists them.")
            && text.contains("old lint reason")
            && !text.contains("Squeal runs this repository")
    );
    assert!(r.read(|tx| delivery::debt(tx, &c, h, None)) == delivery::Debt::Repeat);
    r.book.revoke(&p).unwrap();
    r.book.drain().unwrap();
    let (p2, c2) = r.open("a", h, lifecycle::Open::Repeat(&c));
    assert!(c2.generation() != c.generation());
    let text = r.header(&p2, &c2, h, true);
    assert!(
        text.contains("registered at revision 2")
            && text.contains("new reason")
            && !text.contains("old failure")
            && !text.contains("Squeal runs this repository")
    );
    r.read(|tx| {
        assert!(context::owed(tx, &c2)?.is_none() && lifecycle::lines(tx, &c2, "sq").is_err());
        Ok(())
    });
    let (p, c) = r.start("b", h, "startup");
    assert!(
        r.header(&p, &c, h, true)
            .contains("Squeal runs this repository")
    );
    r.writers.close().unwrap();
}

#[test]
fn oversized_retained_line_cannot_be_charged_as_a_complete_header() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    r.sql(
        StoreKind::Lint,
        &format!(
            "INSERT INTO meta VALUES('lint-failed:@wt','{}')",
            "a".repeat(12_000)
        ),
    );
    let (_, c) = r.start("a", h, "startup");
    r.read(|tx| {
        assert!(delivery::registration(tx, &c, h, &display()).is_err());
        assert!(context::owed(tx, &c)?.is_some());
        Ok(())
    });
    r.writers.close().unwrap();
}
