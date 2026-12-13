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
    t.write("a.test.mjs", &NEED_FLAG.replace("INPUT", input));
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

// Native events only. Both revisions must reach the writer before the runner returns.
fn revert(t: &Scratch, e: &mut WorktreeEngine, path: &str) -> (ResultBatch, u64) {
    let tmp = t.0.join("tmp");
    until(|| {
        assert!(pump(e, 0).is_none());
        tmp.join("started").exists()
    });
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
    let file = &batch.files[0];
    assert_eq!(file.decision, Decision::Stale, "{batch:?}");
    assert!(file.states.is_empty());
    assert!(file.transitions.is_empty());
    assert!(e.status().files[0].known.is_none());
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    assert!(pump(&mut e, now).is_none());
    assert!(!e.status().running);

    e.hold_until(None);
    let retry = result(&mut e, now);
    assert_eq!((retry.run.revision, retry.revision), (2, 2));
    assert_eq!(retry.files[0].key, file.key);
    assert_eq!(retry.files[0].decision, Decision::Accepted);
    assert_eq!(retry.files[0].states[0].outcome, Outcome::Fail);
    assert_eq!(fs::read_to_string(t.0.join("tmp/seen")).unwrap(), "false");
    // A fresh pass over the same inputs must not requeue the just-settled retry.
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, now).is_none());
        e.status().ready
    });
    assert!(e.status().files[0].current);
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

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reverted_linked_patch() {
    let t = Scratch::new("linked");
    for dir in ["patches", "other", "node_modules"] {
        fs::create_dir(t.0.join("repo").join(dir)).unwrap();
    }
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{}}"#,
    );
    std::os::unix::fs::symlink("../other", t.0.join("repo/patches/linked")).unwrap();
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
