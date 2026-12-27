//! An edit that reaches every test of a container (032-982). Its first files
//! run as any edit's do, and the others in several runs beside them.
use super::kept::{calls, count};
use super::*;
use crate::lanes::{FAIL, PASS, Watched};

const FILES: usize = 30;

/// Each file imports `m.py`, waits while `hold` stands if that said 2, and
/// fails at 0.
fn project(t: &Scratch) -> Watched {
    let reg = fixture(t);
    t.write(
        "squeal.config.json",
        r#"{"pytest":[{"name":"py","include":["test_n*.py"],"python":".venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"env":{"allowlist":["PATH"]}}"#,
    );
    t.write("m.py", "V = 1\n");
    let hold = t.0.join("hold");
    let body = format!(
        "import os, time, m\ndef test_it():\n    end = time.time() + 15\n\
         \x20   while m.V == 2 and os.path.exists('{}'):\n\
         \x20       assert time.time() < end\n        time.sleep(.01)\n\
         \x20   assert m.V\n",
        hold.display()
    );
    for n in 0..FILES {
        t.write(&format!("test_n{n:02}.py"), &body);
    }
    fs::write(hold, "").unwrap();
    allow(t, true);
    Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap())
}

#[test]
fn an_edit_that_reaches_every_file_opens_several_runs_and_the_next_one_counts() {
    let t = Scratch::new("broad");
    let mut w = project(&t);
    w.settled();
    t.write("m.py", "V = 2\n");
    // The first ones, and beside them as many runs as the background has.
    w.until("several", |w| w.e.active_tiers().count() == 5);
    let files: Vec<_> = w.e.active_tiers().flat_map(|t| t.files.clone()).collect();
    let once: std::collections::BTreeSet<_> = files.iter().copied().collect();
    assert_eq!((files.len(), once.len()), (24, 24));
    // What they still say is of a text that is gone.
    t.write("m.py", "V = 0\n");
    fs::remove_file(t.0.join("hold")).unwrap();
    w.settled();
    for n in 0..FILES {
        let mut said = w.said(&format!("test_n{n:02}.py"));
        said.retain(|(decision, _)| *decision == Decision::Accepted);
        assert_eq!(said, [PASS, FAIL], "{n}: {:?}", w.batches);
    }
    assert_eq!(count(&t, "run") + count(&t, "rm"), 1, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}
