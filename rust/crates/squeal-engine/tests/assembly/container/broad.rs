//! An edit that reaches every test of a project (032-982). Its first files run
//! as any edit's do, and the others in several runs beside them.
#[cfg(target_os = "linux")]
use super::kept::{calls, count};
use super::*;
use crate::lanes::{FAIL, PASS, Watched};

const FILES: usize = 30;

/// Each file imports `m.py` and fails if that says 0. At 2 it leaves a name in
/// `began` and goes on until it is cut.
fn project(t: &Scratch, reg: Registration, (place, more): (&str, &str)) -> Watched {
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"pytest":[{{"name":"py","include":["test_n*.py"],"python":".venv/bin/python"{place}}}]{more},"baseline":{{"onStart":"lookup-then-run-missing"}},"env":{{"allowlist":["PATH"]}}}}"#
        ),
    );
    t.write("m.py", "V = 1\n");
    let began = t.0.join("began");
    fs::create_dir(&began).unwrap();
    let body = format!(
        "import os, time, m\ndef test_it():\n    if m.V == 2:\n\
         \x20       open(f'{}/{{os.getpid()}}', 'w').close()\n        time.sleep(30)\n\
         \x20   assert m.V\n",
        began.display()
    );
    for n in 0..FILES {
        t.write(&format!("test_n{n:02}.py"), &body);
    }
    Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap())
}

/// Until this many processes are in a test that only a cut ends.
fn in_their_tests(t: &Scratch, w: &mut Watched, runs: usize) {
    let began = t.0.join("began");
    w.until("in their tests", |_| {
        fs::read_dir(&began).unwrap().count() >= runs
    });
}
fn passed_then_failed(w: &mut Watched, name: fn(usize) -> String) {
    w.settled();
    for n in 0..FILES {
        let mut said = w.said(&name(n));
        said.retain(|(decision, _)| *decision == Decision::Accepted);
        assert_eq!(said, [PASS, FAIL], "{n}: {:?}", w.batches);
    }
    w.e.shutdown().unwrap();
}

fn several_runs_and_the_next_edit_counts(t: &Scratch, mut w: Watched) {
    w.settled();
    t.write("m.py", "V = 2\n");
    // The first ones, and beside them as many runs as the background has.
    w.until("several", |w| w.e.active_tiers().count() == 5);
    let files: Vec<_> = w.e.active_tiers().flat_map(|t| t.files.clone()).collect();
    let once: std::collections::BTreeSet<_> = files.iter().copied().collect();
    assert_eq!((files.len(), once.len()), (24, 24));
    // One that is cut as its client starts can be lost, and its container.
    in_their_tests(t, &mut w, 5);
    t.write("m.py", "V = 0\n");
    passed_then_failed(&mut w, |n| format!("test_n{n:02}.py"));
}

// The stand-in for a daemon that goes on when its client ends needs Linux.
#[cfg(target_os = "linux")]
#[test]
fn an_edit_that_reaches_every_file_opens_several_runs_in_one_container() {
    let t = Scratch::new("broad");
    fs::write(t.0.join("daemon"), "").unwrap();
    let reg = fixture(&t);
    allow(&t, true);
    let place = (
        r#","container":"backend""#,
        r#","containers":{"backend":{"image":"demo","keyMode":"image-id"}}"#,
    );
    several_runs_and_the_next_edit_counts(&t, project(&t, reg, place));
    // The runs that were cut ended alone.
    assert_eq!(
        (count(&t, "run"), count(&t, "rm")),
        (1, 1),
        "{:?}",
        calls(&t)
    );
}

#[test]
#[ignore = "requires Python"]
fn an_edit_that_reaches_every_file_opens_several_runs_outside_a_container() {
    let t = Scratch::new("broad-native");
    python(&t);
    let w = project(&t, registration(&t), ("", ""));
    several_runs_and_the_next_edit_counts(&t, w);
}

/// Node:test here says what a file loads, and has one file in each run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_reaches_every_file_of_node_test_opens_several_runs() {
    let t = Scratch::new("broad-node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["n*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("m.mjs", "export default 1;");
    let began = t.0.join("began");
    fs::create_dir(&began).unwrap();
    let body = format!(
        "import fs from 'node:fs';import test from 'node:test';import v from './m.mjs';
test('x',async()=>{{if(v===2){{fs.writeFileSync('{}/'+process.pid,'');await new Promise(r=>setTimeout(r,30000));}}
if(!v)throw Error('zero');}});",
        began.display()
    );
    for n in 0..FILES {
        t.write(&format!("n{n:02}.test.mjs"), &body);
    }
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    t.write("m.mjs", "export default 2;");
    in_their_tests(&t, &mut w, 4);
    t.write("m.mjs", "export default 0;");
    passed_then_failed(&mut w, |n| format!("n{n:02}.test.mjs"));
}
