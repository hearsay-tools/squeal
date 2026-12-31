//! 032-467: a wait stack is still dormant during its walk. Order the bind
//! against the writer token, not wall time. Only the mid-ack case supplies saved walks.
use super::*;
use squeal_remote::pool_router::WalkCut;
use std::sync::{Mutex, mpsc};

fn fixture(start: &str, list: bool) -> Scratch {
    let t = Scratch::new("provisional");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"a.test.mjs":["n.mjs"]},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#);
    t.write("b.test.mjs", "export default 1;");
    for args in [["add", "."].as_slice(), &["commit", "-qm", "base"]] {
        let mut git = Command::new("/usr/bin/git");
        git.current_dir(t.0.join("repo"))
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1");
        git.args(["-c", "gc.auto=0"]);
        git.args(["-c", "user.name=test", "-c", "user.email=test@example.org"]);
        assert!(git.args(args).status().unwrap().success());
    }
    let provider = t.0.join("provider");
    script(
        &provider,
        r#"if [ "$1" = acquire ]; then echo '{"v":1,"id":"one","destination":"box"}'; fi"#,
    );
    let hook = |op: &str| array![provider.to_str().unwrap(), op];
    let pool = object! {
        "provider"=>"command", "providerConfig"=>object! {
            "acquire"=>hook("acquire"), "wake"=>hook("wake"), "release"=>hook("release")
        },
        "maxLeases"=>1, "runners"=>"all", "lanes"=>"all", "planning"=>"remote",
        "whenLost"=>"not-run", "environmentMode"=>"remote-key", "diskCheck"=>object!{"enabled"=>false}
    };
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let entry = object! {"stack"=>array!["guests"],"start"=>start,"whenFull"=>"wait","listWhenDormant"=>list};
    let settings = object! {
        "repositories"=>object!{t.0.join("repo").to_str().unwrap()=>entry},
        "pools"=>object!{"guests"=>pool}
    };
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    t
}

fn submitted(e: &mut WorktreeEngine) -> u64 {
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        assert!(!matches!(write, Write::Results(_)));
        if matches!(write, Write::Inventory(_)) {
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    e.pending().unwrap().0
}

fn inventory(e: &mut WorktreeEngine, tentative: bool) {
    let token = submitted(e);
    assert_eq!(e.tentative_inventory(), tentative);
    e.ack(token).unwrap();
    assert_eq!(e.control().files, 2);
}

fn snapshot(t: &Scratch) -> Seed {
    t.write("n.mjs", "export default 2;");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let token = submitted(&mut e);
    let exact = Some(e.inventory_inputs().unwrap());
    e.ack(token).unwrap();
    let ledger = e.ledger();
    let mut seed = Seed {
        revision: ledger.number(),
        exact,
        ..Seed::default()
    };
    for id in ledger.present() {
        let path = ledger.paths().require(id).unwrap().to_vec();
        seed.rows.push((path, ledger.record(id).unwrap().clone()));
    }
    e.shutdown().unwrap();
    seed
}

fn start(t: &Scratch, seed: Seed) -> (WorktreeEngine, mpsc::Sender<()>) {
    let peer = object! {"files"=>array!["a.test.mjs","b.test.mjs"],"trace"=>true};
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let e = seeded_peer(t, peer, None, t.reg(), seed, |o| {
        let m = o.machine.lock().unwrap();
        let meta = to_string(
            &object! {"nodeVersion"=>&m.node_version,"platform"=>&m.platform,"arch"=>&m.arch,"at"=>1},
        );
        o.get_meta = Arc::new(move |k| k.starts_with("remote-machine:").then(|| meta.clone()));
        let launch = o.start_host.clone();
        o.start_host = Arc::new(move |opts| {
            gate.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))
                .map_err(|_| "bind gate closed")?;
            launch(opts)
        });
    });
    (e, release)
}

fn check_dormant(e: &WorktreeEngine) {
    let cut = e.remote().unwrap().cut();
    assert!(matches!(cut, Some(WalkCut::Unbound(_))), "{cut:?}");
    no_work(e);
}

fn no_work(e: &WorktreeEngine) {
    for f in e.status().files {
        assert!(f.phase.is_none() && !f.current, "{f:?}");
    }
}

fn bind(e: &WorktreeEngine, gate: mpsc::Sender<()>) {
    let remote = e.remote().unwrap();
    assert!(matches!(remote.cut(), Some(WalkCut::Walking(_))));
    assert!(remote.dormant());
    gate.send(()).unwrap();
    until(|| matches!(remote.cut(), Some(WalkCut::Bound)));
}

fn runs(t: &Scratch) -> usize {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    calls.matches(" ran ").count()
}

fn verdict(t: &Scratch, e: &mut WorktreeEngine) {
    inventory(e, false);
    let status = e.status();
    for f in &status.files {
        let expected = (f.file.path == "a.test.mjs").then_some(Phase::Queued);
        assert_eq!(f.phase, expected, "{status:?}");
    }
    let batch = result(e, 0);
    assert_eq!(batch.files.len(), 1);
    assert_eq!(batch.files[0].file.path, "a.test.mjs");
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(batch.files[0].remote.as_deref(), Some("cmd:one"));
    for f in e.status().files {
        assert_eq!(f.current, f.file.path == "a.test.mjs");
    }
    assert_eq!(runs(t), 1);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn bind_before_submission() {
    let t = fixture("eager", true);
    let seed = snapshot(&t);
    t.write("n.mjs", "export default 3;");
    let (mut e, gate) = start(&t, seed);
    bind(&e, gate);
    verdict(&t, &mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn bind_between_submission_and_ack() {
    let t = fixture("eager", true);
    let seed = snapshot(&t);
    t.write("n.mjs", "export default 3;");
    let (mut e, gate) = start(&t, seed);
    e.dormant_walks(|files| {
        Ok(files
            .iter()
            .map(|f| (f.clone(), vec![f.path.clone()]))
            .collect())
    });
    let token = submitted(&mut e);
    assert!(e.tentative_inventory());
    bind(&e, gate);
    e.step(0, 1000).unwrap();
    assert!(!e.control().ready);
    e.ack(token).unwrap();
    assert!(e.tentative_inventory());
    verdict(&t, &mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn bind_after_ack_then_reuse_the_trusted_result() {
    let t = fixture("eager", true);
    let mut seed = snapshot(&t);
    t.write("n.mjs", "export default 3;");
    let (mut e, gate) = start(&t, seed.clone());
    inventory(&mut e, true);
    assert_eq!(e.control().revision, seed.revision + 1);
    assert!(e.ledger().head().unwrap().dirty);
    no_work(&e);
    for f in e.status_view().file_details() {
        assert!(matches!(f.saving, Saving::NotYet(_)));
    }
    assert!(!t.0.join("calls").exists());
    bind(&e, gate);
    verdict(&t, &mut e);
    let a = e.status().files.into_iter().find(|f| f.current).unwrap();
    seed.known.push((a.file, a.known.unwrap()));
    e.shutdown().unwrap();

    // Replay the same ledger delta, this time with evidence at the real key.
    let (mut e, gate) = start(&t, seed);
    inventory(&mut e, true);
    bind(&e, gate);
    inventory(&mut e, false);
    for f in e.status().files {
        assert_eq!(f.current, f.file.path == "a.test.mjs");
    }
    assert!(pump(&mut e, 0).is_none());
    e.shutdown().unwrap();
    assert_eq!(runs(&t), 1);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn clean_revert_waits_for_explicit_wake_with_or_without_listing() {
    for list in [false, true] {
        let t = fixture("on-demand", list);
        let seed = snapshot(&t);
        let revision = seed.revision + 1;
        t.write("n.mjs", "export default 1;");
        let (mut e, gate) = start(&t, seed);
        if list {
            inventory(&mut e, true);
            check_dormant(&e);
            // Neither quiet reconciliation nor a new docs edit replays the hint.
            e.reconcile();
            inventory(&mut e, true);
            check_dormant(&e);
            t.write("README.md", "unrelated");
            e.reconcile();
            inventory(&mut e, true);
        } else {
            until(|| {
                assert!(pump(&mut e, 0).is_none());
                e.control().revision == revision
            });
            assert!(pump(&mut e, 0).is_none());
            assert!(!e.ledger().head().unwrap().dirty);
            assert!(!t.0.join("local").exists());
        }
        check_dormant(&e);
        e.admit_remote_wake();
        bind(&e, gate);
        verdict(&t, &mut e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn first_seed_stays_dormant_until_a_later_code_edit() {
    let t = fixture("on-demand", true);
    let (mut e, gate) = start(&t, Seed::default());
    inventory(&mut e, true);
    assert_eq!(e.control().revision, 0);
    check_dormant(&e);
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        matches!(e.remote().unwrap().cut(), Some(WalkCut::Walking(_)))
    });
    bind(&e, gate);
    verdict(&t, &mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn neither_first_seed_nor_unchanged_dirty_restart_runs_baseline_misses() {
    for first in [true, false] {
        let t = fixture("eager", true);
        let seed = if first { Seed::default() } else { snapshot(&t) };
        let revision = seed.revision;
        let (mut e, gate) = start(&t, seed);
        inventory(&mut e, true);
        bind(&e, gate);
        inventory(&mut e, false);
        assert_eq!(e.control().revision, revision);
        no_work(&e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn affected_manual_group_still_waits_for_its_moment() {
    let t = fixture("eager", true);
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"a.test.mjs":["n.mjs"]},"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#);
    let seed = snapshot(&t);
    t.write("n.mjs", "export default 3;");
    let (mut e, gate) = start(&t, seed);
    inventory(&mut e, true);
    bind(&e, gate);
    inventory(&mut e, false);
    assert!(pump(&mut e, 0).is_none());
    for f in e.status_view().files() {
        assert_eq!(f.awaits_moment, f.path == "a.test.mjs");
    }
    assert!(!e.control().running);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn restart_debt_does_not_repeat_a_failed_acquire_on_each_step() {
    let t = fixture("on-demand", false);
    script(
        &t.0.join("provider"),
        "echo \"$1\" >> \"$HOME/operations\"; exit 1",
    );
    let (mut e, _gate) = start(&t, Seed::default());
    e.owe([squeal_store::repos::TestFileRef::new("app", "a.test.mjs")]);
    let ops = t.0.join("operations");
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        ops.exists() && matches!(e.remote().unwrap().cut(), Some(WalkCut::Unbound(_)))
    });
    // While the walk's normal retry is not due, owner turns do not start a walk.
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        check_dormant(&e);
    }
    assert_eq!(fs::read_to_string(ops).unwrap(), "acquire\n");
    e.shutdown().unwrap();
}
