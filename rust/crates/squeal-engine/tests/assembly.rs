use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "assembly-{}-{}-{name}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let t = Self(dir.canonicalize().unwrap());
        fs::create_dir(t.0.join("tmp")).unwrap();
        assert!(
            Command::new("/usr/bin/git")
                .env_clear()
                .args(["init", "-q"])
                .arg(t.0.join("repo"))
                .status()
                .unwrap()
                .success()
        );
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write("a.test.mjs","import test from 'node:test';import n from './n.mjs';test('works',()=>{if(n!==1)throw Error('wrong')})");
        t.write("n.mjs", "export default 1;");
        t
    }
    fn write(&self, path: &str, data: &str) {
        fs::write(self.0.join("repo").join(path), data).unwrap();
    }
    fn reg(&self) -> Registration {
        let node =
            PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap_or_else(|| "/no/node".into()));
        let env = WorktreeEnv::new(
            self.0.join("repo"),
            self.0.join("tmp"),
            self.0.clone(),
            "/usr/bin/git".into(),
            Some(node.clone()),
            [(
                "PATH".into(),
                squeal_worktree::path_first(&node, None).unwrap(),
            )]
            .into(),
        )
        .unwrap();
        Registration::new(
            env,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
            "test".into(),
        )
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn writes_do_not_publish_before_ack() {
    let t = Scratch::new("one");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            e.status()
        );
        e.step(started.elapsed().as_millis() as u64, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            let results = matches!(write, Write::Results(_));
            assert!(e.ack(token + 1).is_err());
            assert_eq!(e.pending().unwrap().0, token);
            if results {
                assert!(!e.status().files[0].current);
            }
            e.ack(token).unwrap();
            if results {
                assert!(e.status().files[0].current, "{:?}", e.status());
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    e.shutdown().unwrap();
}

use squeal_engine::outcomes::{Decision, End, Outcome, ResultBatch};
use squeal_json::{array, object};
use squeal_scheduler::Phase;

// Keep the watch clock fixed unless a test advances it. The transport runs on real deadlines.
fn pump(e: &mut WorktreeEngine, now: u64) -> Option<ResultBatch> {
    let next = e.step(now, 1_000 + now as i64).unwrap();
    assert!(next >= now);
    let (token, write) = e.pending()?;
    let report = match write {
        Write::Results(r) => Some(r.clone()),
        _ => None,
    };
    e.ack(token).unwrap();
    report
}
fn until(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(12));
        std::thread::sleep(Duration::from_millis(4));
    }
}
fn result(e: &mut WorktreeEngine, now: u64) -> ResultBatch {
    let mut batch = None;
    until(|| {
        batch = pump(e, now);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        batch.is_some()
    });
    batch.unwrap()
}

#[test]
fn rejects_unsupported_execution_and_waits_for_exact_revision_ack() {
    let t = Scratch::new("reject");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.step(1, 1_000).unwrap();
    let (token, Write::Revision(stage)) = e.pending().unwrap() else {
        panic!()
    };
    assert!(stage.updates().len() >= 3);
    e.step(2, 1_001).unwrap();
    assert!(!e.status().ready);
    assert_eq!(e.ledger().epoch(), 0);
    assert!(e.step(1, 1_000).is_err());
    e.ack(token).unwrap();
    assert!(e.ack(token).is_err());
    assert_eq!(e.ledger().epoch(), 1);
    e.shutdown().unwrap();
    t.write(
        "squeal.config.json",
        r#"{"pytest":[{"name":"p","include":["test.py"]}]}"#,
    );
    assert!(
        WorktreeEngine::start(t.reg(), Seed::default(), 0)
            .err()
            .unwrap()
            .to_string()
            .contains("pytest")
    );
}

const BLOCK: &str = r#"import test from 'node:test';import n from './n.mjs';import fs from 'node:fs';
test('hold',async()=>{const p=process.env.TMPDIR;fs.writeFileSync(p+'/started','');
for(let i=0;i<500&&!fs.existsSync(p+'/done');++i)await new Promise(r=>setTimeout(r,10));
if(n!==1)throw Error('wrong')});"#;
fn block(t: &Scratch, seed: Seed) -> WorktreeEngine {
    t.write("a.test.mjs", BLOCK);
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        t.0.join("tmp/started").exists()
    });
    e
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn blocked_root_does_not_block_another_and_completion_fences_without_debounce() {
    let a = Scratch::new("a");
    let b = Scratch::new("b");
    let mut first = block(&a, Seed::default());
    let mut second = WorktreeEngine::start(b.reg(), Seed::default(), 0).unwrap();
    let old = first.status().files[0].key.clone();
    assert_eq!(result(&mut second, 0).files[0].decision, Decision::Accepted);
    assert!(first.status().running);
    assert!(!b.0.join("tmp/started").exists());
    a.write("n.mjs", "export default 2;");
    fs::write(a.0.join("tmp/done"), "").unwrap();
    let stale = result(&mut first, 0);
    assert_ne!(stale.files[0].decision, Decision::Accepted);
    assert!(stale.files[0].transitions.is_empty());
    assert_ne!(first.status().files[0].key, old);
    assert_eq!(
        result(&mut first, 0).files[0].states[0].outcome,
        Outcome::Fail
    );
    assert!(second.status().files[0].current);
    first.shutdown().unwrap();
    second.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn directory_only_pass_bars_even_a_reverted_listing() {
    let t = Scratch::new("listing");
    fs::create_dir(t.0.join("repo/dir")).unwrap();
    t.write(".gitignore", "dir/\n");
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["dir"]}]};
    let mut e = block(
        &t,
        Seed {
            observed: Some(evidence),
            ..Seed::default()
        },
    );
    let key = e.status().files[0].key.clone();
    t.write("dir/name", "value");
    e.reconcile();
    pump(&mut e, 0);
    assert_eq!(e.status().revision, 0);
    fs::remove_file(t.0.join("repo/dir/name")).unwrap();
    fs::write(t.0.join("tmp/done"), "").unwrap();
    e.reconcile();
    pump(&mut e, 0);
    let batch = result(&mut e, 0);
    assert_eq!(batch.files[0].decision, Decision::Stale);
    assert_eq!(e.status().files[0].key, key);
    assert!(!e.status().files[0].current);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn learns_runtime_growth_then_restores_acknowledged_evidence() {
    let t = Scratch::new("runtime");
    t.write("a.test.mjs",r#"import test from 'node:test'; test('dynamic',async()=>{const name='n';await import('./'+name+'.mjs')});"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut observed = None;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, w)) = e.pending() {
            if let Write::Results(r) = w {
                assert_ne!(r.files[0].decision, Decision::Accepted, "{:?}", e.learned());
                observed = e.learned().cloned();
            }
            e.ack(id).unwrap();
        }
        observed.is_some()
    });
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    let file = e.status().files.pop().unwrap();
    let ledger = e.ledger();
    let seed = Seed {
        revision: 42,
        rows: ledger
            .present()
            .map(|id| {
                (
                    ledger.paths().require(id).unwrap().to_vec(),
                    ledger.record(id).unwrap().clone(),
                )
            })
            .collect(),
        known: vec![(file.file, file.known.unwrap())],
        observed,
    };
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert_eq!(e.status().revision, 42);
    assert!(e.status().files[0].current, "{:?}", e.status());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn deadline_and_idle_bound_fire_without_an_edit() {
    let t = Scratch::new("clock");
    let mut e = block(&t, Seed::default());
    let batch = result(&mut e, 600_001);
    assert_eq!(batch.end, End::TimedOut);
    assert!(!e.status().files[0].current);
    e.set_idle(true);
    until(|| {
        pump(&mut e, 4_200_001);
        e.status().idle_due
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn host_death_is_visible_and_cannot_settle_selected_work() {
    let t = Scratch::new("lost");
    let mut e = block(&t, Seed::default());
    let pid = e.status().hosts[0];
    assert!(pid > 1);
    assert!(
        Command::new("/bin/kill")
            .env_clear()
            .args(["-KILL", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().last_loss.is_some()
    });
    assert!(!e.status().ready);
    let mut batch = None;
    until(|| {
        batch = pump(&mut e, 1_001);
        batch.is_some()
    });
    let batch = batch.unwrap();
    assert_eq!(batch.end, End::Lost);
    assert_ne!(batch.files[0].decision, Decision::Accepted);
    assert_ne!(e.status().files[0].phase, Some(Phase::Settled));
    assert!(e.status().last_loss.is_some());
    e.shutdown().unwrap();
}

#[path = "assembly/policy.rs"]
mod policy;
