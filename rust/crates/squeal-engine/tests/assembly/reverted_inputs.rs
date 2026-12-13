use super::*;
use squeal_json::Value;

const NEED_FLAG: &str = r#"import test from 'node:test';
import fs from 'node:fs';
const tmp = process.env.TMPDIR + '/';
async function wait(name) {
  for (let i = 0; i < 1000; ++i) {
    if (fs.existsSync(tmp + name)) return;
    await new Promise(resolve => setTimeout(resolve, 10));
  }
  throw Error('timeout: ' + name);
}
test('need flag', async () => {
  fs.writeFileSync(tmp + 'started', '');
  await wait('go');
  const ok = fs.existsSync('INPUT');
  fs.writeFileSync(tmp + 'seen', String(ok));
  await wait('done');
  if (!ok) throw Error('no flag');
});"#;

fn start(t: &Scratch, input: &str, inputs: Option<Value>) -> WorktreeEngine {
    seeded(t, input, inputs, Seed::default())
}

fn seeded(t: &Scratch, input: &str, inputs: Option<Value>, seed: Seed) -> WorktreeEngine {
    with_test(t, &NEED_FLAG.replace("INPUT", input), inputs, seed)
}

fn with_test(t: &Scratch, test: &str, inputs: Option<Value>, seed: Seed) -> WorktreeEngine {
    let mut policy = object! {
        "nodeTest" => array![object! {"name" => "app", "include" => array!["**/*.test.mjs"]}],
        "baseline" => object! {"onStart" => "lookup-then-run-missing"},
        "coverage" => object! {"enabled" => false},
        "observe" => object! {"runtimeInputs" => false}
    };
    if let (Value::Object(policy), Some(inputs)) = (&mut policy, inputs) {
        policy.insert("inputs", inputs);
    }
    t.write("squeal.config.json", &squeal_json::to_string(&policy));
    t.write("a.test.mjs", test);
    WorktreeEngine::start(t.reg(), seed, 0).unwrap()
}

fn wait_started(t: &Scratch, e: &mut WorktreeEngine) {
    until(|| {
        assert!(pump(e, 0).is_none());
        t.0.join("tmp/started").exists()
    });
}

// Native events only. Both revisions must reach the writer before the runner returns.
fn revert(t: &Scratch, e: &mut WorktreeEngine, path: &str) -> (ResultBatch, u64) {
    let tmp = t.0.join("tmp");
    wait_started(t, e);
    let key = e.status().files[0].key.clone();
    let mut now = 0;
    let mut advance = |revision| {
        until(|| {
            now += 5;
            assert!(now < 10_000);
            assert!(pump(e, now).is_none());
            e.status().revision == revision
        });
    };
    t.write(path, "y");
    advance(1);
    fs::write(tmp.join("go"), "").unwrap();
    until(|| fs::read_to_string(tmp.join("seen")).is_ok_and(|s| s == "true"));
    fs::remove_file(t.0.join("repo").join(path)).unwrap();
    advance(2);
    fs::write(tmp.join("done"), "").unwrap();
    let batch = result(e, now);
    assert_eq!(batch.end, End::Completed);
    assert_eq!((batch.run.revision, batch.revision), (0, 2));
    assert_eq!(e.status().files[0].key, key);
    (batch, now)
}

fn held_revert(t: &Scratch, path: &str, physical: &str, inputs: Option<Value>) {
    let mut e = start(t, path, inputs);
    // Hold admission and preemption, not observation, once the run has started.
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().executing
    });
    e.hold_until(Some(10_000));
    let (batch, now) = revert(t, &mut e, physical);
    check_retry(t, e, batch, now);
}

fn check_retry(t: &Scratch, mut e: WorktreeEngine, batch: ResultBatch, now: u64) {
    let file = batch
        .files
        .iter()
        .find(|f| f.file.path == "a.test.mjs")
        .unwrap();
    for barred in &batch.files {
        assert_eq!(barred.decision, Decision::Stale, "{batch:?}");
        assert!(barred.states.is_empty());
        assert!(barred.transitions.is_empty());
    }
    for status in e.status().files {
        assert!(status.known.is_none());
        assert_eq!(status.phase, Some(Phase::Queued));
    }
    assert!(pump(&mut e, now).is_none());
    assert!(!e.status().running);

    e.hold_until(None);
    let retry = result(&mut e, now);
    assert_eq!(
        (retry.run.revision, retry.revision),
        (batch.revision, batch.revision)
    );
    let retried = retry
        .files
        .iter()
        .find(|f| f.file.path == file.file.path)
        .unwrap();
    assert_eq!(retried.key, file.key);
    assert_eq!(retried.decision, Decision::Accepted);
    assert_eq!(retried.states[0].outcome, Outcome::Fail);
    assert_eq!(fs::read_to_string(t.0.join("tmp/seen")).unwrap(), "false");
    // A fresh pass over the same inputs must not requeue the just-settled retry.
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, now).is_none());
        e.status().ready
    });
    assert!(
        e.status()
            .files
            .iter()
            .any(|f| f.file == file.file && f.current)
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_declared_member() {
    let t = Scratch::new("declared");
    held_revert(&t, "flag.txt", "flag.txt", Some(array!["*.txt"]));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_install_patch() {
    let t = Scratch::new("patch");
    fs::create_dir(t.0.join("repo/patches")).unwrap();
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{}}"#,
    );
    held_revert(&t, "patches/flag.patch", "patches/flag.patch", None);
}

fn linked_patch(target: &str) -> Scratch {
    let t = Scratch::new("linked");
    for dir in ["patches", "other", "node_modules"] {
        fs::create_dir(t.0.join("repo").join(dir)).unwrap();
    }
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{}}"#,
    );
    std::os::unix::fs::symlink(target, t.0.join("repo/patches/linked")).unwrap();
    t
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_linked_patch() {
    let t = linked_patch("../other");
    held_revert(&t, "patches/linked/flag.patch", "other/flag.patch", None);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn unrelated_edits_do_not_bar_the_run() {
    let t = Scratch::new("unrelated");
    let mut e = start(&t, "n.mjs", Some(array!["*.txt"]));
    let (batch, _) = revert(&t, &mut e, "other.md");
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(batch.files[0].states[0].outcome, Outcome::Pass);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn only_the_declared_reader_is_barred_in_a_shared_tier() {
    let t = Scratch::new("siblings");
    t.write(
        "b.test.mjs",
        "import test from 'node:test'; test('sibling', () => {});",
    );
    let mut e = start(
        &t,
        "flag.txt",
        Some(object! {"a.test.mjs" => array!["*.txt"]}),
    );
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().ready
    });
    // Promote both files into one tier. No hold: the unaffected sibling prevents preemption.
    let files: Vec<_> = e.inventory_files().collect();
    e.request(&files, 10_000).unwrap();
    let (batch, _) = revert(&t, &mut e, "flag.txt");
    assert_eq!(batch.files.len(), 2);
    let reader = batch
        .files
        .iter()
        .find(|f| f.file.path == "a.test.mjs")
        .unwrap();
    let sibling = batch
        .files
        .iter()
        .find(|f| f.file.path == "b.test.mjs")
        .unwrap();
    assert_eq!(reader.decision, Decision::Stale);
    assert_eq!(sibling.decision, Decision::Accepted);
    assert_eq!(sibling.states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_patch_past_missing_component() {
    let t = linked_patch("../missing/../other");
    let mut e = start(&t, "patches/linked/flag.patch", None);
    wait_started(&t, &mut e);
    e.hold_until(Some(10_000));
    fs::create_dir(t.0.join("repo/missing")).unwrap();
    let (batch, now) = revert(&t, &mut e, "other/flag.patch");
    check_retry(&t, e, batch, now);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_patch_seen_only_by_sibling_listing() {
    let t = linked_patch("../other");
    t.write(".gitignore", "other/*\n");
    t.write(
        "b.test.mjs",
        "import test from 'node:test'; test('sibling', () => {});",
    );
    let evidence = object! {"observed" => array![object! {
        "testFile" => object! {"project" => "app", "path" => "b.test.mjs"},
        "paths" => array![], "directories" => array!["other"]
    }]};
    let mut e = seeded(
        &t,
        "patches/linked/flag.patch",
        None,
        Seed {
            observed: Some(evidence),
            ..Seed::default()
        },
    );
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().ready
    });
    let files: Vec<_> = e.inventory_files().collect();
    e.request(&files, 10_000).unwrap();
    let tmp = t.0.join("tmp");
    wait_started(&t, &mut e);
    let original = e.status().files;
    e.hold_until(Some(10_000));
    let mut observe = || {
        e.reconcile();
        e.step(1, 1001).unwrap();
        let (token, Write::Revision(stage)) = e.pending().unwrap() else {
            panic!()
        };
        assert!(stage.number().is_none());
        assert!(stage.changes().is_empty());
        assert!(stage.touched().is_empty());
        e.ack(token).unwrap();
    };
    t.write("other/flag.patch", "y");
    observe();
    fs::write(tmp.join("go"), "").unwrap();
    until(|| fs::read_to_string(tmp.join("seen")).is_ok_and(|s| s == "true"));
    fs::remove_file(t.0.join("repo/other/flag.patch")).unwrap();
    observe();
    fs::write(tmp.join("done"), "").unwrap();
    let batch = result(&mut e, 1);
    assert_eq!(batch.end, End::Completed);
    assert_eq!((batch.run.revision, batch.revision), (0, 0));
    assert_eq!(batch.files.len(), 2);
    for f in &batch.files {
        assert!(original.iter().any(|o| o.file == f.file && o.key == f.key));
    }
    check_retry(&t, e, batch, 1);
}

#[path = "patch_alias.rs"]
mod patch_alias;
