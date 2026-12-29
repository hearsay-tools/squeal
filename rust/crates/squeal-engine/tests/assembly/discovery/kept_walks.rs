use super::*;
use squeal_engine::assembly::CancelCause;

// 032-550: the walks of a large repository take minutes. Being asked again, a
// run that ended or a pause is no reason to ask for them once more.

fn lists_asked(t: &Scratch) -> usize {
    let lists = fs::read(t.0.join("lists")).unwrap().len();
    fs::write(t.0.join("lists"), "").unwrap();
    lists
}

/// The keys of a fresh engine on the same tree.
pub(super) fn assert_true(t: &Scratch, mut e: WorktreeEngine) {
    let keys = |e: &WorktreeEngine| -> Vec<_> {
        let files = e.status().files;
        // A renamed test gets a later id here than in a fresh engine.
        let mut keys: Vec<_> = files.into_iter().map(|f| (f.file.path, f.key)).collect();
        keys.sort();
        keys
    };
    let kept = keys(&e);
    e.shutdown().unwrap();
    e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    busy::ready(&mut e);
    assert_eq!(kept, keys(&e));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn asking_again_lists_the_files_and_keeps_their_walks() {
    let t = Scratch::new("ask-again");
    let mut e = vitest(&t);
    lists_asked(&t);
    e.reconcile();
    busy::ready(&mut e);
    assert_eq!(calls(&t), Vec::<String>::new());
    assert_eq!(lists_asked(&t), 1);
    assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_written_again_as_it_was_costs_only_the_walks_that_name_it() {
    let t = Scratch::new("touched");
    let mut e = vitest(&t);
    let epoch = e.ledger().epoch();
    std::thread::sleep(Duration::from_millis(20));
    let same = fs::read_to_string(t.0.join("repo/n.mjs")).unwrap();
    t.write("n.mjs", &same);
    until(|| {
        pump(&mut e, busy::now());
        e.ledger().epoch() > epoch
    });
    busy::ready(&mut e);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_after_a_pause_goes_on_from_the_walks_before_it() {
    let t = Scratch::new("pause");
    let mut e = vitest(&t);
    let host = e.status().hosts[0];
    assert!(e.quiet().unwrap());
    assert_eq!(e.control().hosts, 0);
    let before = e.status().revision;
    t.write("n.mjs", "export default 2;");
    busy::settle(&mut e, before);
    assert_ne!(e.status().hosts[0], host);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    assert_true(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_install_during_a_pause_drops_every_walk() {
    let t = Scratch::new("pause-install");
    let mut e = vitest(&t);
    let before = e.status().revision;
    t.write(".gitignore", "node_modules/\npatches/\n");
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{}}"#,
    );
    fs::create_dir(t.0.join("repo/patches")).unwrap();
    t.write("patches/a.patch", "old");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.control().ready && e.status().revision > before
    });
    let revision = e.status().revision;
    until(|| {
        pump(&mut e, busy::now());
        e.quiet().unwrap()
    });
    calls(&t);
    // Git ignores it, so only a look at the installed packages tells.
    t.write("patches/a.patch", "new");
    until(|| {
        pump(&mut e, busy::now() + 60_000);
        e.control().ready && !e.control().quiet
    });
    assert_eq!(e.status().revision, revision);
    assert_eq!(calls(&t).len(), 35);
    assert_true(&t, e);
}

/// An edit is keyed beside the run of another file. When that run ends, its
/// publication cannot judge it, which used to list the whole worktree again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_an_edit_overtook_lists_only_its_own_file_again() {
    let t = Scratch::new("overtaken");
    let mut e = vitest(&t);
    let before = e.status().revision;
    t.write("m.mjs", "export default 1;");
    t.write(
        "b1.test.mjs",
        "import {it} from 'vitest'; import './m.mjs'; it('b',()=>{});",
    );
    busy::settle(&mut e, before);
    calls(&t);
    fs::write(t.0.join("gate"), "").unwrap();
    let _ = fs::remove_file(t.0.join("entered"));
    let a = busy::file(&e, "a.test.mjs").file;
    e.request_forced(&[a], busy::now() + 60_000).unwrap();
    until(|| {
        pump(&mut e, busy::now());
        t.0.join("entered").exists()
    });
    calls(&t);
    let before = e.status().revision;
    t.write("m.mjs", "export default 2;");
    until(|| {
        pump(&mut e, busy::now());
        e.status().revision > before
    });
    fs::remove_file(t.0.join("gate")).unwrap();
    until(|| {
        pump(&mut e, busy::now());
        let s = e.status();
        s.ready && !s.running && s.files.iter().all(|f| !f.key.is_empty())
    });
    let calls = calls(&t);
    assert!(
        calls
            .iter()
            .all(|c| c == "a.test.mjs" || c == "b1.test.mjs"),
        "{calls:?}"
    );
    e.shutdown().unwrap();
}

/// 032-777. A run that is cut for other work, or at its time limit, ends with
/// files that have no result. That says nothing of what the others load.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_cut_run_lists_only_its_own_file_again() {
    for limit in [false, true] {
        let t = Scratch::new(if limit { "limit" } else { "cut" });
        let mut e = vitest(&t);
        if limit {
            t.write(
                "squeal.config.json",
                r#"{"coverage":{"enabled":false},"runner":{"timeoutMs":1500}}"#,
            );
            let before = e.status().revision;
            busy::settle(&mut e, before);
        }
        fs::write(t.0.join("gate"), "").unwrap();
        let _ = fs::remove_file(t.0.join("entered"));
        let a = busy::file(&e, "a.test.mjs").file;
        e.request_forced(&[a], busy::now() + 60_000).unwrap();
        until(|| {
            pump(&mut e, busy::now());
            t.0.join("entered").exists()
        });
        let host = e.status().hosts[0];
        calls(&t);
        if !limit {
            assert!(e.cancel_with(CancelCause::Supersession).unwrap());
        }
        until(|| pump(&mut e, busy::now()).is_some());
        fs::remove_file(t.0.join("gate")).unwrap();
        e.reconcile();
        until(|| {
            pump(&mut e, busy::now());
            let s = e.status();
            s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued))
        });
        assert_eq!(e.status().hosts[0], host);
        let calls = calls(&t);
        assert!(
            calls.iter().all(|c| c == "a.test.mjs"),
            "{limit}: {calls:?}"
        );
        assert_true(&t, e);
    }
}

/// Saved between the last look at the files and their keys.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_saved_while_it_is_keyed_starts_nothing_again() {
    let t = Scratch::new("keyed-edit");
    let mut e = vitest(&t);
    let host = e.status().hosts[0];
    let before = e.status().revision;
    e.reconcile();
    // One pass opens the scan, the next closes it, right before the keys.
    let mut passes = 0;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            passes += usize::from(matches!(write, Write::Revision(_)));
            e.ack(token).unwrap();
        }
        passes == 2
    });
    t.write("n.mjs", "export default 2;");
    until(|| {
        pump(&mut e, 0);
        e.control().ready && e.status().revision > before
    });
    assert_eq!(e.status().hosts[0], host);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    assert_true(&t, e);
}
