use super::*;
#[test]
fn lost_resume_repeats_on_a_new_pin_but_never_upgrades_a_retained_seed() {
    let r = Rig::new();
    r.sql(StoreKind::Main,"INSERT INTO revisions VALUES('@wt',1,1,NULL,0,'watch','[]'); INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1); INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,summary) VALUES('@wt',1,'fail','current','old failure')");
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
        "INSERT INTO revisions VALUES('@wt',2,2,NULL,0,'watch','[]'); DELETE FROM main.known_states",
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
        assert!(prepare_header(tx, &c, h).is_err());
        assert!(context::owed(tx, &c)?.is_some());
        Ok(())
    });
    r.writers.close().unwrap();
}

#[test]
fn recorded_registration_preserves_the_original_group_action_and_marks() {
    use consumers::Slot;
    let r = Rig::new();
    let h = Harness::Pi;
    fs::write(
        r.env.root().join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "checks":[{"name":"web","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"manual"}]
    }"#,
    )
    .unwrap();
    r.sql(
        StoreKind::Main,
        "INSERT INTO revisions VALUES('@wt',1,1,NULL,0,'watch','[]');
        INSERT INTO main.test_file_keys VALUES('@wt','app','x.test.mjs','K',1,NULL)",
    );
    let (p, c) = r.start("a", h, "resume");
    let mark = || r.read(|tx| Ok(c.read(tx, Slot::Groups)?.stored().cloned()));
    let initial = mark().unwrap();
    assert_eq!(initial.as_str(), Some(r#"[["web","not run"]]"#));
    r.sql(StoreKind::Main, "DELETE FROM main.test_file_keys");
    for accepted in [false, true] {
        let text = r.header(&p, &c, h, accepted);
        assert!(
            text.contains("Recorded at revision 1; workspace not confirmed.")
                && text.contains("0 of 1 test file matched recorded inputs")
                && text.contains("web: 1 test file; 1 not run at revision 1")
                && text.contains("`my sq run web --wait 60000`"),
            "{text}"
        );
        assert_eq!(mark().as_ref(), Some(&initial));
        assert_eq!(r.read(|tx| Ok(context::owed(tx, &c)?.is_some())), !accepted);
    }
    r.writers.close().unwrap();
}

#[test]
fn registration_visibility_uses_the_saved_progress_flag_not_the_wording() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    let (p, c) = r.start("a", h, "resume");
    let set = |progress| {
        r.sql(
        StoreKind::Main,
        &format!(r#"UPDATE meta SET value='[["Complexity: counting finished.",null,false],["Checking files.",null,{progress}]]' WHERE key LIKE 'dev.lifecycle-lines:%'"#),
    )
    };
    set(false);
    let (_, admission) = r.read(|tx| prepare_header(tx, &c, h));
    set(true);
    assert!(!r.read(|tx| admission.revalidate(tx, &display())));
    let text = r.header(&p, &c, h, true);
    assert!(text.contains("Complexity: counting finished."), "{text}");
    assert!(!text.contains("Checking files."), "{text}");
    r.writers.close().unwrap();
}
