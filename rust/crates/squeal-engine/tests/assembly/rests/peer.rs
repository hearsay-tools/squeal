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

/// The full passes until the worktree is ready again.
fn looks(e: &mut WorktreeEngine) -> usize {
    let mut looks = 0;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            looks += usize::from(matches!(write, Write::Revision(_)));
            e.ack(token).unwrap();
        }
        e.control().ready
    });
    looks
}

fn reads(e: &WorktreeEngine, paths: &[&str], folders: &[&str]) -> squeal_json::Value {
    let f = &e.status().files[0].file;
    let list = |names: &[&str]| -> squeal_json::Value {
        let names = names.iter().map(|&n| squeal_json::Value::from(n));
        names.collect::<Vec<_>>().into()
    };
    object! {"observed" => array![object! {
        "testFile" => object! {"project" => f.project.clone(), "path" => f.path.clone()},
        "paths" => list(paths), "directories" => list(folders)
    }]}
}

/// The look that closes the listing has the new names already. One before it
/// comes only where the watch does not tell all. A plan made without the names
/// is made again after one more (032-1220).
/// Every key is the one that a start with the same reads gives.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn watch_new_inputs_before_the_full_key_pass() {
    type Names = &'static [&'static str];
    let cases: [(Names, Names); 8] = [
        (&[".tmp/input"], &[]),
        (&[".tmp/input", ".tmp/peer-0", ".tmp/none"], &[]),
        (&["later/none.txt"], &[]),
        // No input of a key, and nothing to look at.
        (&["node_modules/none/a.js", "../beyond"], &[]),
        (&[], &[".tmp"]),
        (&[".tmp/input"], &[".tmp"]),
        (&[], &["", "none/there"]),
        (&[".tmp/none"], &["", ".tmp"]),
    ];
    let most = if cfg!(target_os = "linux") { 1 } else { 2 };
    for (paths, folders) in cases {
        let t = Scratch::new("growth");
        let mut e = lookup(&t, "");
        let key = e.status().files[0].key.clone();
        let evidence = reads(&e, paths, folders);
        assert!(e.merge_shared(Some(&evidence), &[]).unwrap());
        let looks = looks(&mut e);
        assert!(
            looks <= most,
            "{looks} full passes for {paths:?} {folders:?}"
        );
        let grown = e.status().files[0].key.clone();
        // A name without a file is in no key, but the file that comes is.
        let missing = paths == ["later/none.txt"];
        assert_eq!(grown == key, missing, "{paths:?} {folders:?}");
        if missing {
            fs::create_dir(t.0.join("repo/later")).unwrap();
            t.write("later/none.txt", "now");
            e.reconcile();
            ready(&mut e, 0);
            assert_ne!(e.status().files[0].key, grown);
            fs::remove_dir_all(t.0.join("repo/later")).unwrap();
        }
        e.shutdown().unwrap();
        let seed = Seed {
            observed: Some(evidence),
            ..Seed::default()
        };
        let mut again = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        ready(&mut again, 0);
        assert_eq!(again.status().files[0].key, grown, "{paths:?} {folders:?}");
        again.shutdown().unwrap();
    }
}

/// The new input changes, appears or goes at each step of the listing that
/// takes it in, or right after it. The key is in the end that of the disk.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_of_a_foreseen_input_at_any_step_is_seen() {
    for (path, folders, text) in [
        (".tmp/input", &[][..], Some("other")),
        (".tmp/none", &[], Some("new")),
        (".tmp/peer-0", &[], None),
        (".tmp/none", &[".tmp"], Some("new")),
        (".tmp/peer-0", &[".tmp"], None),
    ] {
        for at in 0..12 {
            let t = Scratch::new("foreseen");
            let mut e = lookup(&t, "");
            let paths = if folders.is_empty() { &[path][..] } else { &[] };
            let evidence = reads(&e, paths, folders);
            assert!(e.merge_shared(Some(&evidence), &[]).unwrap());
            let mut turns = 0;
            until(|| {
                if turns == at {
                    match text {
                        Some(text) => t.write(path, text),
                        None => fs::remove_file(t.0.join("repo").join(path)).unwrap(),
                    }
                }
                turns += 1;
                assert!(pump(&mut e, 0).is_none());
                turns > at && e.control().ready
            });
            // The watch tells it, or here the next whole look.
            e.reconcile();
            ready(&mut e, 0);
            let key = e.status().files[0].key.clone();
            e.shutdown().unwrap();
            let seed = Seed {
                observed: Some(evidence),
                ..Seed::default()
            };
            let mut again = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
            ready(&mut again, 0);
            assert_eq!(
                again.status().files[0].key,
                key,
                "{path} {folders:?} at {at}"
            );
            again.shutdown().unwrap();
        }
    }
}

/// A run elsewhere and a new glob here name the same folder. The runner lists
/// it before the look does, so its walk is older than a file that came between.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_a_new_glob_names_too_is_walked_after_its_first_look() {
    for at in 0..16 {
        let t = Scratch::new("globbed");
        scratch::project(&t, "made/\n", &[], &["made/one.mjs"], "");
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
        );
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        ready(&mut e, 0);
        t.write(
            "a.test.mjs",
            "import {it} from 'vitest';const all=import.meta.glob('./made/*.mjs');\
             it('works',()=>{if(!all)throw 0});",
        );
        let evidence = reads(&e, &[], &["made"]);
        assert!(e.merge_shared(Some(&evidence), &[]).unwrap());
        e.reconcile();
        let mut turns = 0;
        until(|| {
            if turns == at {
                t.write("made/two.mjs", "export default 2;");
            }
            turns += 1;
            assert!(pump(&mut e, 0).is_none());
            turns > at && e.control().ready
        });
        e.reconcile();
        ready(&mut e, 0);
        let key = e.status().files[0].key.clone();
        e.shutdown().unwrap();
        let seed = Seed {
            observed: Some(evidence),
            ..Seed::default()
        };
        let mut again = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        ready(&mut again, 0);
        assert_eq!(again.status().files[0].key, key, "at {at}");
        again.shutdown().unwrap();
    }
}
