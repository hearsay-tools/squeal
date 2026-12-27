//! An edit that reaches every test of a runner that does not say what a file
//! loads (032-982). Its first files run as any edit's do, and the others in
//! several runs beside them.
#[cfg(target_os = "linux")]
use super::kept::{calls, count};
use super::*;
use crate::lanes::{FAIL, PASS, Watched};

const FILES: usize = 30;

/// Each file imports `m.py` and fails if that says 0. At 2 it leaves a name in
/// `began` and waits while `hold` stands.
fn project(t: &Scratch, reg: Registration, (place, more): (&str, &str)) -> Watched {
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"pytest":[{{"name":"py","include":["test_n*.py"],"python":".venv/bin/python"{place}}}]{more},"baseline":{{"onStart":"lookup-then-run-missing"}},"env":{{"allowlist":["PATH"]}}}}"#
        ),
    );
    t.write("m.py", "V = 1\n");
    let (hold, began) = (t.0.join("hold"), t.0.join("began"));
    fs::create_dir(&began).unwrap();
    let body = format!(
        "import os, time, m\ndef test_it():\n    end = time.time() + 15\n\
         \x20   if m.V == 2:\n        open(f'{}/{{os.getpid()}}', 'w').close()\n\
         \x20   while m.V == 2 and os.path.exists('{}'):\n\
         \x20       assert time.time() < end\n        time.sleep(.01)\n\
         \x20   assert m.V\n",
        began.display(),
        hold.display()
    );
    for n in 0..FILES {
        t.write(&format!("test_n{n:02}.py"), &body);
    }
    fs::write(hold, "").unwrap();
    Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap())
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
    let began = t.0.join("began");
    w.until("in their tests", |_| {
        fs::read_dir(&began).unwrap().count() >= 5
    });
    // What they still say is of a text that is gone.
    t.write("m.py", "V = 0\n");
    fs::remove_file(t.0.join("hold")).unwrap();
    w.settled();
    for n in 0..FILES {
        let mut said = w.said(&format!("test_n{n:02}.py"));
        said.retain(|(decision, _)| *decision == Decision::Accepted);
        assert_eq!(said, [PASS, FAIL], "{n}: {:?}", w.batches);
    }
    w.e.shutdown().unwrap();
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
