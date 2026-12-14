use super::*;
use squeal_hooks::news::TempRoots;

#[test]
fn a_standalone_uncovered_edit_is_held_with_the_handed_clear_until_accepted() {
    let r = Rig::new();
    let h = Harness::Pi;
    let (p, c) = r.start("a", h, "startup");
    let text = r.header(&p, &c, h, false);
    assert!(!text.contains("Complexity: counting") && !text.contains("Lint: linting"));
    r.sql(StoreKind::Main,r#"INSERT INTO revisions VALUES('@wt',1,10,NULL,0,'watch','[{"path":"other.ts"}]'); INSERT INTO test_file_keys VALUES('@wt','app','x','K',1,NULL)"#);
    fs::write(r.env.root().join("other.ts"), "const n = 1").unwrap();
    let fresh = snapshot_data(
        &r.root,
        vec![squeal_daemon::registration::evidence::File {
            project: "app".into(),
            path: "x".into(),
            key: "K".into(),
            keyed: true,
            ..Default::default()
        }],
    );
    let prepare = |at, probe: bool| {
        let ext = r.inputs(at, true);
        let paths = probe.then(|| ext.existing(&r.scratch, &c, end()).unwrap());
        let req = delivery::Request {
            pin: &c,
            harness: h,
            handed: Some(c.generation()),
            event: context::Event::Tool,
            edited: true,
            existing: paths.as_ref(),
            at,
            at_revision: None,
            display: &display(),
            roots: &TempRoots::new::<&str>(&[]),
            sides: &sides(),
        };
        snapshot(&r.scratch, StoreKind::Main, |tx| {
            delivery::read(tx, &req, &ext, Some(&fresh), Some(&[Some(vec![])]), None)
        })?
        .finish(&r.scratch)
    };
    assert!(prepare(11, false).is_err());
    let mut p = p;
    for (at, yes) in [(12, false), (13, true)] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = prepare(at, true).unwrap().prepared;
        assert!(d.pi.is_none() && d.vote);
        let text = d.text.unwrap();
        assert!(
            text.as_str()
                .unwrap()
                .starts_with("SQUEAL · No result for other.ts:"),
            "{text:?}"
        );
        let id = r.book.offer(lease, d.bundle).unwrap();
        if let Some(ok) = r.book.verdict(&p, &id, yes, at, end()).unwrap() {
            p = ok.pin;
        }
    }
    let d = prepare(14, true).unwrap().prepared;
    assert!(!d.vote && d.text.is_none() && d.pi == Some(PiRegistration::Cleared));
    r.writers.close().unwrap();
}
