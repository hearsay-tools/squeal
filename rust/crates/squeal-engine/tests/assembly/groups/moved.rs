//! A named wait's source readers only reorder fast work already queued
//! (spec 032 D15, 011 C15, 019 D6): the pinned revision and key must still
//! hold, and a manual group's file is never started or opened by it.
use super::*;
use squeal_store::repos::TestFileRef;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn move_up_pins_revision_and_key_and_grants_no_group_authority() {
    let t = Scratch::new("move-up");
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},
        "checks":[{"name":"suite","runner":"nodeTest","tests":["**/m.test.mjs"],"at":"manual"}]
    }"#,
    );
    t.write(
        "m.test.mjs",
        "import test from 'node:test'; test('m',()=>{});",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // Before the listing nobody can say.
    let early = TestFileRef::new("app", "a.test.mjs");
    assert_eq!(
        e.holding(e.control().revision, &[(early, "k".into())]),
        None
    );
    // Nothing starts until the hold ends: the fast reader stays queued.
    e.hold_until(Some(1_000_000));
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    let keyed = |e: &WorktreeEngine, path: &str| {
        let f = e.status().files.into_iter().find(|f| f.file.path == path);
        let f = f.unwrap();
        (f.file, f.key, f.phase)
    };
    let awaits = |e: &WorktreeEngine, path: &str| {
        e.status_view()
            .files()
            .find(|f| f.path == path)
            .unwrap()
            .awaits_moment
    };
    let (a, a_key, a_phase) = keyed(&e, "a.test.mjs");
    let (m, m_key, m_phase) = keyed(&e, "m.test.mjs");
    assert_eq!(
        (a_phase, m_phase),
        (Some(Phase::Queued), Some(Phase::Queued))
    );
    assert!(awaits(&e, "m.test.mjs") && !awaits(&e, "a.test.mjs"));
    let r = e.control().revision;
    let unseen = TestFileRef::new("app", "nope.test.mjs");
    // A moved revision, a changed key or an unlisted file moves nothing.
    assert_eq!(
        e.move_up(r + 1, &[(a.clone(), a_key.clone())], true)
            .unwrap(),
        0
    );
    assert_eq!(
        e.move_up(r, &[(a.clone(), "old".into())], false).unwrap(),
        0
    );
    assert_eq!(
        e.move_up(r, &[(unseen.clone(), "k".into())], false)
            .unwrap(),
        0
    );
    // A manual group's reader is neither moved nor opened, even with a release.
    assert_eq!(
        e.move_up(r, &[(m.clone(), m_key.clone())], true).unwrap(),
        0
    );
    assert!(awaits(&e, "m.test.mjs"));
    assert_eq!(
        e.move_up(r, &[(m.clone(), m_key), (a.clone(), a_key)], true)
            .unwrap(),
        1
    );
    let (m, m_key, _) = keyed(&e, "m.test.mjs");
    let (_, a_key, _) = keyed(&e, "a.test.mjs");
    let a_row = (a.clone(), a_key);
    // Queued, but on hold: a wait has to hear of the hold.
    assert_eq!(e.holding(r, std::slice::from_ref(&a_row)), Some(false));
    e.hold_until(None);
    assert_eq!(e.holding(r, std::slice::from_ref(&a_row)), Some(true));
    assert_eq!(
        e.holding(r, &[(m.clone(), m_key.clone()), a_row.clone()]),
        Some(true)
    );
    for no in [
        (r + 1, a_row.clone()),
        (r, (a.clone(), "old".into())),
        (r, (unseen.clone(), a_row.1.clone())),
        (r, (m, m_key)),
    ] {
        assert_eq!(
            e.holding(no.0, std::slice::from_ref(&no.1)),
            Some(false),
            "{no:?}"
        );
    }
    until(|| {
        pump(&mut e, 0);
        e.active_tier().is_some()
    });
    // A batch this small may start as an unleased edit tier: either way, alone.
    assert_eq!(e.active_tier().unwrap().files.len(), 1);
    assert_eq!(e.holding(r, std::slice::from_ref(&a_row)), Some(true));
    assert_eq!(result(&mut e, 0).files[0].file, a);
    for now in 1..20 {
        pump(&mut e, now * 1_000);
        assert!(e.active_tier().is_none(), "{:?}", e.active_tier());
    }
    assert_eq!(e.holding(r, &[a_row]), Some(false));
    assert!(awaits(&e, "m.test.mjs"));
    assert_eq!(keyed(&e, "m.test.mjs").2, Some(Phase::Queued));
    assert!(!e.status().files.iter().any(|f| f.file == unseen));
    e.shutdown().unwrap();
}
