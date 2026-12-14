use super::{live::harness, tree, write};
use squeal_hosts::process::pool::ProcessPoolSlots;
use squeal_hosts::pytest::{
    Project,
    environment::read_environment,
    run::{RunOptions, run_pytest},
};
use std::{fs, sync::Mutex};

const SLOT: &str = "import os\nopen(__file__ + '.slot', 'w').write(os.environ['SQUEAL_SLOT'])";

#[test]
fn sequential_batches_reuse_the_lowest_slot() {
    let (_dir, w) = tree();
    harness(w.root());
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let files = ["a.py", "b.py"];
    for file in files {
        write(w.root(), file, SLOT);
    }
    let mut opts = RunOptions {
        batch_size: 1,
        ..Default::default()
    };
    opts.pool.concurrency = Some(1);
    let run = run_pytest(&env, &files.map(str::to_string), &opts).unwrap();
    assert_eq!(run.completed.len(), 2, "{run:?}");
    assert_eq!(
        files.map(|f| fs::read_to_string(w.root().join(format!("{f}.slot"))).unwrap()),
        ["1", "1"]
    );
}

struct Slots(Mutex<Vec<usize>>);
impl ProcessPoolSlots for Slots {
    fn try_acquire(&self) -> Option<usize> {
        self.0.lock().unwrap().pop()
    }
    fn release(&self, n: usize) {
        self.0.lock().unwrap().push(n);
    }
}

#[test]
fn concurrent_runs_use_distinct_permits_and_release_them() {
    let (_dir, w) = tree();
    harness(w.root());
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let slots = Slots(Mutex::new(vec![8, 7]));
    for shared in [false, true] {
        // Both children have to be running before either one can exit.
        let files = if shared {
            ["c.py", "d.py"]
        } else {
            ["a.py", "b.py"]
        };
        let run = |file: &str, peer: &str| {
            write(
                w.root(),
                file,
                &format!(
                    "{SLOT}\nimport time\nwhile not os.path.exists('{peer}.slot'): time.sleep(0.01)"
                ),
            );
            let mut opts = RunOptions::default();
            opts.pool.timeout_ms = Some(10000);
            if shared {
                opts.pool.slots = Some(&slots);
            }
            let run = run_pytest(&env, &[file.into()], &opts).unwrap();
            assert_eq!(run.completed.len(), 1, "{run:?}");
            fs::read_to_string(w.root().join(format!("{file}.slot"))).unwrap()
        };
        let [a, b] = files;
        let mut ids = std::thread::scope(|s| {
            let first = s.spawn(|| run(a, b));
            let second = run(b, a);
            [first.join().unwrap(), second]
        });
        ids.sort();
        assert_eq!(ids, if shared { ["7", "8"] } else { ["1", "2"] });
    }
    assert_eq!(slots.0.lock().unwrap().len(), 2);
}
