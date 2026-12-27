//! 032-981. Whether a pytest listing still stands is asked of its producer and
//! of the disk, without a new listing. Whatever changes meanwhile, no result
//! is told that the disk does not support.
use super::lanes::{FAIL, PASS, Watched};
use super::native::registration;
use super::python::{python, site};
use super::{discovery::busy::now, *};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};

const CONFIG: &str = r#"{"pytest":[{"name":"py","include":["test_?.py"],"batchSize":1,"env":{"VALUE":"1"}}],"baseline":{"onStart":"lookup-then-run-missing"}}"#;

/// `test_a.py` waits for `../hold`, and says when it began and ended.
fn started(name: &str) -> (Scratch, Watched) {
    let t = Scratch::new(name);
    python(&t);
    t.write("squeal.config.json", CONFIG);
    t.write("mod_a.py", "N = 1\n");
    let at = |f: &str| format!("{:?}", t.0.join(f));
    t.write(
        "test_a.py",
        &format!(
            "import mod_a, os, time
def test_it():
    open({0}, 'a').write('x')
    while os.path.exists({1}): time.sleep(.01)
    open({2}, 'a').write('x')
    assert mod_a.N == 1 and os.environ['VALUE'] == '1'
",
            at("began"),
            at("hold"),
            at("ended"),
        ),
    );
    t.write("test_b.py", "def test_it(): pass\n");
    let e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let mut w = Watched::new(e);
    w.settled();
    (t, w)
}
fn count(t: &Scratch, name: &str) -> usize {
    fs::read(t.0.join(name)).map_or(0, |b| b.len())
}

/// The keys are made once for an edit: neither the end of its run nor the
/// question of a hook lists the tests again.
#[test]
fn an_edit_is_listed_once() {
    let (t, mut w) = started("stands-once");
    for (n, says) in [(2, FAIL), (1, PASS), (3, FAIL)] {
        let (keyed, runs) = (w.e.key_steps(), w.said("test_a.py").len());
        t.write("mod_a.py", &format!("N = {n}\n"));
        w.until("the edit", |w| w.said("test_a.py").len() > runs);
        w.settled();
        assert_eq!(w.said("test_a.py").last(), Some(&says));
        // The first failure can add what only a failing run reads.
        if n != 2 {
            assert_eq!(w.e.key_steps(), keyed + 1);
        }
        let keyed = w.e.key_steps();
        assert!(w.e.can_ask_producers());
        assert!(w.e.confirm_inputs(now() as i64).unwrap());
        assert_eq!(w.e.key_steps(), keyed);
    }
    w.e.shutdown().unwrap();
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Edit,
    NewTest,
    RemovedTest,
    Conftest,
    Ini,
    Pyproject,
    Install,
    Value,
}
use Change::*;
const CHANGES: [Change; 8] = [
    Edit,
    NewTest,
    RemovedTest,
    Conftest,
    Ini,
    Pyproject,
    Install,
    Value,
];
impl Change {
    fn make(self, repo: &std::path::Path, site: &std::path::Path) {
        let write = |name: &str, text: &str| fs::write(repo.join(name), text).unwrap();
        match self {
            Edit => write("mod_a.py", "N = 2\n"),
            NewTest => write("test_c.py", "def test_it(): assert False\n"),
            RemovedTest => fs::remove_file(repo.join("test_b.py")).unwrap(),
            // The second one is for the small pytest of `python.rs`.
            Conftest => write(
                "conftest.py",
                "import pytest\n@pytest.fixture(autouse=True)\ndef no(): assert False\ndef broken(): assert False\n",
            ),
            Ini => write("pytest.ini", "[pytest]\naddopts = -q\n"),
            Pyproject => write(
                "pyproject.toml",
                "[tool.pytest.ini_options]\naddopts = \"-q\"\n",
            ),
            Install => fs::write(site.join("extra.pth"), "# changed\n").unwrap(),
            Value => write(
                "squeal.config.json",
                &CONFIG.replace(r#""VALUE":"1""#, r#""VALUE":"2""#),
            ),
        }
    }
    /// What the files say that count as current, `began` runs after the change.
    fn holds(self, w: &Watched, began: usize) -> bool {
        let files = w.e.status().files;
        let says = |path: &str| {
            let file = files.iter().find(|f| f.file.path == path)?;
            let known = file.known.as_ref().filter(|_| file.current)?;
            Some(known.states.iter().all(|s| s.outcome == Outcome::Pass))
        };
        let a = says("test_a.py");
        match self {
            Edit | Conftest | Value => a != Some(true),
            NewTest => {
                files.iter().any(|f| f.file.path == "test_c.py") && says("test_c.py") != Some(true)
            }
            RemovedTest => files.iter().all(|f| f.file.path != "test_b.py"),
            Ini | Pyproject | Install => a.is_none() || began > 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Moment {
    /// The run has ended and nobody has asked yet.
    BeforeAnswer,
    AfterAnswer,
    /// The result waits for its writer.
    BeforeSave,
    /// A hook has its answer from the producer, and not yet from the disk.
    HookAsks,
}

#[test]
fn a_change_after_the_listing_leaves_no_wrong_result() {
    use Moment::*;
    for moment in [BeforeAnswer, AfterAnswer, BeforeSave, HookAsks] {
        std::thread::scope(|all| {
            for change in CHANGES {
                // A scratch folder is named after its thread.
                let thread = std::thread::Builder::new().name("stands".into());
                thread
                    .spawn_scoped(all, move || changed(change, moment))
                    .unwrap();
            }
        });
    }
}

fn changed(change: Change, moment: Moment) {
    let name = format!("{change:?} {moment:?}");
    let (t, mut w) = started(&format!("stands-{change:?}-{moment:?}"));
    let (repo, site) = (t.0.join("repo"), site(&t));
    // A run that passes, of an edit that says the same.
    let (began, ended) = (count(&t, "began"), count(&t, "ended"));
    fs::write(t.0.join("hold"), "").unwrap();
    t.write("mod_a.py", "N = 1 # again\n");
    w.until("a run", |_| count(&t, "began") > began);
    let made = Arc::new(AtomicBool::new(false));
    let make = {
        let made = made.clone();
        move || {
            if !made.swap(true, SeqCst) {
                change.make(&repo, &site);
            }
        }
    };
    let on_answer = |e: &mut WorktreeEngine| {
        let make = make.clone();
        e.kit_confirmation(move |at| {
            if matches!(at, squeal_engine::assembly::kit::Confirmation::BeforeSend) {
                make();
            }
        });
    };
    if moment == Moment::AfterAnswer {
        on_answer(&mut w.e);
    }
    fs::remove_file(t.0.join("hold")).unwrap();
    until(|| count(&t, "ended") > ended);
    std::thread::sleep(Duration::from_millis(400));
    if moment == Moment::BeforeAnswer {
        make();
    }
    let end = Instant::now() + Duration::from_secs(60);
    let mut hook = moment != Moment::HookAsks;
    loop {
        assert!(Instant::now() < end, "{name}: {:?}", w.e.status());
        let at = now();
        w.e.step(at, 1_000 + at as i64).unwrap();
        if let Some((token, write)) = w.e.pending() {
            if let Write::Results(batch) = write {
                w.batches.push(batch.clone());
                if moment == Moment::BeforeSave {
                    make();
                }
            }
            w.e.ack(token).unwrap();
            continue;
        }
        std::thread::sleep(Duration::from_millis(3));
        let c = w.e.control();
        if !c.ready || c.running {
            continue;
        }
        if !hook {
            on_answer(&mut w.e);
            hook = true;
        }
        // What a hook does before it tells anything. An edit made while it asks
        // is found by the look at the disk that follows. No look finds an
        // install made after the environment was read, so that answer is the one
        // from before it, and the next question must find it.
        let before = made.load(SeqCst);
        if !w.e.confirm_inputs(at as i64).unwrap() {
            continue;
        }
        if !made.load(SeqCst) || change == Install && !before {
            continue;
        }
        let again = count(&t, "began") - began - 1;
        assert!(change.holds(&w, again), "{name}: {:?}", w.e.status());
        if w.e.status().files.iter().all(|f| f.current) {
            break;
        }
    }
    w.once();
    w.e.shutdown().unwrap();
}
