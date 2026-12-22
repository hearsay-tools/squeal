//! 032-525: the end of a routed run used to ask the lane for every walk again.
use super::*;

const FILES: usize = 8;

fn walks(t: &Scratch) -> usize {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    calls
        .lines()
        .filter(|l| l.ends_with("there closure"))
        .count()
}

/// Run every file once, then only one again. Return that run and its walks.
fn rerun(t: &Scratch, between: impl FnOnce()) -> (WorktreeEngine, ResultBatch, usize) {
    let names: Vec<_> = (0..FILES).map(|n| format!("w{n}.test.mjs")).collect();
    for name in &names {
        t.write(name, "import test from 'node:test';test('works',()=>{})");
    }
    let files = Value::Array(names.iter().map(|n| n.as_str().into()).collect());
    let mut e = setup(
        t,
        lane("box", "not-run"),
        object! {"files"=>files,"imports"=>true,"trace"=>true},
    );
    e.wake_remote(true).unwrap();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        !s.running && s.files.len() == FILES && s.files.iter().all(|f| f.current)
    });
    let one = e.status().files[0].file.clone();
    let before = walks(t);
    between();
    e.request_live_forced(&[one]).unwrap();
    let batch = result(&mut e, 0);
    let after = walks(t) - before;
    (e, batch, after)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_finished_routed_run_asks_only_for_its_own_walks() {
    let t = Scratch::new("regrow");
    let (e, batch, walks) = rerun(&t, || {});
    assert_eq!(batch.files.len(), 1, "{batch:?}");
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    // One proves the run, one is for the file's next key.
    assert_eq!(walks, 2);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn another_configuration_on_the_lane_drops_every_walk() {
    let t = Scratch::new("resolved");
    let (e, _, walks) = rerun(&t, || {
        fs::write(t.0.join("resolved"), r#"{"alias":"moved"}"#).unwrap();
    });
    assert!(walks > FILES, "{walks}");
    e.shutdown().unwrap();
}
