//! 032-1186. Other worktrees report reads without an edit here. Such a
//! report cannot start an idle baseline miss or forgive a run's refusals.
use super::super::scratch;
use super::*;

fn ready(e: &mut WorktreeEngine, now: u64) {
    until(|| {
        assert!(pump(e, now).is_none());
        e.control().ready
    });
}

fn lookup(t: &Scratch, body: &str) -> WorktreeEngine {
    scratch::project(
        t,
        ".tmp/\n",
        &[],
        &[".tmp/input", ".tmp/peer-0", ".tmp/peer-1", ".tmp/peer-2"],
        body,
    );
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    ready(&mut e, 0);
    assert!(e.status().files[0].phase.is_none());
    e
}

fn grow(e: &mut WorktreeEngine, path: &str) {
    let f = &e.status().files[0].file;
    let evidence = object! {"observed" => array![object! {
        "testFile" => object! {"project" => f.project.clone(), "path" => f.path.clone()},
        "paths" => array![path], "directories" => array![]
    }]};
    assert!(e.merge_shared(Some(&evidence), &[]).unwrap());
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn idle_lookup_miss_stays_unrun_but_a_named_wait_run_or_retry_starts_it() {
    for ask in 0..3 {
        let t = Scratch::new("idle");
        let mut e = lookup(&t, "");
        let key = e.status().files[0].key.clone();
        grow(&mut e, ".tmp/input");
        ready(&mut e, 0);
        let f = &e.status().files[0];
        assert_ne!(f.key, key);
        assert!(!f.current && f.known.is_none());
        assert_eq!(f.phase, None);
        let files = [f.file.clone()];
        match ask {
            0 => e.request(&files, 60_000),
            1 => e.request_backlog(&files),
            _ => e.request_live_forced(&files),
        }
        .unwrap();
        scratch::saves(&mut e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_old_pass_is_not_a_baseline_miss() {
    let t = Scratch::new("pass");
    let mut e = lookup(&t, "");
    let file = e.status().files[0].file.clone();
    e.request(&[file], 60_000).unwrap();
    scratch::saves(&mut e);
    let key = e.status().files[0].key.clone();
    grow(&mut e, ".tmp/input");
    ready(&mut e, 0);
    let f = &e.status().files[0];
    assert_ne!(f.key, key);
    assert!(!f.current);
    assert!(matches!(f.phase, Some(Phase::Queued | Phase::Running(_))));
    scratch::saves(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn peer_reads_keep_the_count_and_rest_until_an_import_changes() {
    let t = Scratch::new("rest");
    let mut e = lookup(
        &t,
        "await import('./n.mjs');fs.writeFileSync('.tmp/input',String(Math.random()));\
         fs.readFileSync('.tmp/input');",
    );
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    for i in 0..3 {
        assert_eq!(refused(&mut e, i * HOLD), i == 2);
        let key = e.status().files[0].key.clone();
        grow(&mut e, &format!(".tmp/peer-{i}"));
        ready(&mut e, i * HOLD);
        assert_ne!(e.status().files[0].key, key);
    }
    quiet(&mut e, 2 * HOLD + 29_000);
    assert!(reason(&e).contains("3 runs in a row"));
    t.write("n.mjs", "export default 3;");
    e.reconcile();
    rests(&mut e, 2 * HOLD + 29_000);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn peer_growth_does_not_hide_an_edit_or_its_pending_run() {
    let t = Scratch::new("edit");
    let mut e = lookup(
        &t,
        "const n=(await import('./n.mjs')).default;await pause();if(n!==3)throw Error('wrong');",
    );
    fs::write(t.0.join("gate"), "").unwrap();
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    grow(&mut e, ".tmp/peer");
    scratch::paused(&t, &mut e);
    let f = e.status_view().edit_files(false, || false).next().unwrap();
    assert!(!f.current && f.edit.unwrap().0.closed.is_none());
    assert!(matches!(f.phase, Some(Phase::Running(_))));
    t.write("n.mjs", "export default 3;");
    grow(&mut e, ".tmp/input");
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    scratch::saves(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn passive_wake_does_not_start_a_miss_but_a_request_at_any_point_does() {
    for when in ["before", "during", "after"] {
        let t = Scratch::new("wake");
        let mut e = lookup(&t, "");
        let file = [e.status().files[0].file.clone()];
        e.hold_until(Some(100));
        if when == "before" {
            e.request(&file, 60_000).unwrap();
        }
        assert!(e.quiet().unwrap());
        grow(&mut e, ".tmp/input");
        assert!(e.control().quiet);
        if when == "during" {
            e.request(&file, 60_000).unwrap();
        } else {
            assert!(e.look_after_rest());
        }
        ready(&mut e, 0);
        if when == "after" {
            assert_eq!(e.status().files[0].phase, None);
            e.request(&file, 60_000).unwrap();
        }
        assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
        e.hold_until(None);
        scratch::saves(&mut e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_refusal_rest_crosses_sleep_and_growth_until_the_next_try() {
    let t = Scratch::new("sleep");
    let mut e = start(
        &t,
        ".tmp/\n",
        &[],
        &[".tmp/input", ".tmp/peer"],
        "fs.writeFileSync('.tmp/input',String(Math.random()));fs.readFileSync('.tmp/input');",
    );
    let now = rests(&mut e, 0);
    assert!(e.quiet().unwrap());
    grow(&mut e, ".tmp/peer");
    assert!(e.look_after_rest());
    ready(&mut e, now + 10_000);
    quiet(&mut e, now + 29_000);
    assert!(refused(&mut e, now + 30_000));
    assert!(reason(&e).contains("4 runs in a row"));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn watch_new_inputs_before_the_full_key_pass() {
    let t = Scratch::new("growth");
    let mut e = lookup(&t, "");
    let key = e.status().files[0].key.clone();
    grow(&mut e, ".tmp/input");
    let mut looks = 0;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            looks += usize::from(matches!(write, Write::Revision(_)));
            e.ack(token).unwrap();
        }
        e.control().ready
    });
    assert_ne!(e.status().files[0].key, key);
    // Before discovery, its fence, and once with the new exact inputs.
    assert!(looks <= 3, "{looks} full passes for one new read");
    e.shutdown().unwrap();
}
