//! 032-1108. Git still lists a file added before its folder became a repo.
use super::*;

fn nested(t: &Scratch, unreadable: bool) {
    fs::create_dir(t.0.join("repo/vendor")).unwrap();
    t.write("vendor/data", "old");
    scratch::git(t, &["add", "vendor/data"]);
    scratch::git(t, &["init", "-q", "vendor"]);
    if unreadable {
        t.write("vendor/data", "not the index blob");
        fs::set_permissions(
            t.0.join("repo/vendor/data"),
            fs::Permissions::from_mode(0o000),
        )
        .unwrap();
    }
}

fn recovery(unreadable: bool) {
    let t = Scratch::new("opaque");
    nested(&t, unreadable);
    let mut e = idle(&t, Arc::default());
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap();
    let before = calls().matches("start pytest").count();
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    let b = result(&mut e, 2000);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].decision, Decision::Accepted);
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    assert!(e.failed_runners().is_empty());
    assert_eq!(calls().matches("start pytest").count(), before + 1);
    assert_eq!(calls().matches("start node-test").count(), 1, "{}", calls());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn nested_file_allows_listing_recovery_without_an_extra_start() {
    recovery(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn unreadable_nested_file_allows_listing_recovery() {
    recovery(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn nested_file_becomes_an_exact_input_after_activation() {
    use squeal_remote::pool_router::WalkCut;
    let t = Scratch::new("revealed");
    nested(&t, true);
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"inputs":["vendor/data"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("a.test.mjs",r#"import test from 'node:test';import fs from 'node:fs';test('reads',()=>{if(fs.readFileSync('vendor/data','utf8')!=='new')throw Error('old')});"#);
    let mut e = on_demand(&t, Seed::default());
    e.admit_remote_wake();
    assert!(matches!(
        e.remote().unwrap().settled_cut(),
        Some(WalkCut::Bound)
    ));
    until(|| {
        pump(&mut e, 0);
        e.status_view().hosts().next().is_some()
    });
    let id = e.ledger().paths().lookup(b"vendor/data").unwrap();
    assert_eq!(
        e.ledger().hash(id),
        squeal_engine::revision::Content::Unknown
    );
    fs::set_permissions(
        t.0.join("repo/vendor/data"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    t.write("vendor/data", "new");
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert_eq!(b.files[0].remote.as_deref(), Some("fake"));
    assert_eq!(b.files[0].states[0].outcome, Outcome::Pass, "{b:?}");
    // The per-run blob proof could also repair a missing declared file. The
    // handoff itself must have retired the guest before it needed that retry.
    assert_eq!(
        fs::read_to_string(t.0.join("starts"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    e.shutdown().unwrap();
}
