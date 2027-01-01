//! 032-1394. A program that writes all the time in a folder that one test lists
//! holds up no other test, however long a look at the files takes.
use super::scratch::{project, spec};
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Longer than the pause of the writer, so the folder has moved after each look.
const GIT: &str = "#!/bin/sh\n/bin/sleep LAG\nexec /usr/bin/git \"$@\"\n";
const PAUSE: Duration = Duration::from_millis(100);

struct Writer(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Writer {
    fn new(t: &Scratch) -> Self {
        let dir = t.0.join("repo/data");
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            for n in 1.. {
                let at = dir.join(format!("made-{}.tmp", n % 5));
                if fs::remove_dir_all(&at).is_err() {
                    fs::create_dir(&at).unwrap();
                    fs::write(at.join("x.mjs"), n.to_string()).unwrap();
                }
                if seen.load(Relaxed) {
                    break;
                }
                std::thread::sleep(PAUSE);
            }
        });
        Self(stop, Some(thread))
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        self.1.take().unwrap().join().unwrap();
    }
}

fn body(n: u32) -> String {
    format!("if({n}%2)throw Error('wrong {n}')")
}

fn tries(lag: &str, first: bool) {
    let t = Scratch::new(&format!("busy-{lag}-{first}"));
    fs::create_dir(t.0.join("repo/data")).unwrap();
    project(
        &t,
        "*.tmp\n",
        &["data/keep.txt"],
        &[],
        "fs.readdirSync('data',{recursive:true});",
    );
    spec(&t, "b.test.mjs", &body(0));
    for n in 0..20 {
        spec(&t, &format!("more-{n}.test.mjs"), "");
    }
    let own = t.0.join("git");
    fs::write(&own, GIT.replace("LAG", lag)).unwrap();
    fs::set_permissions(&own, fs::Permissions::from_mode(0o755)).unwrap();
    let mut reg = t.reg();
    if first {
        (reg.whole_listing, reg.long_listing) = (1, 1);
    }
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let clock = Instant::now();
    let now = || clock.elapsed().as_millis() as u64;
    until_in(60, || {
        pump(&mut e, now());
        let s = e.status();
        s.files.len() == 22 && s.files.iter().all(|f| f.current) && !s.running
    });
    let writer = Writer::new(&t);
    std::thread::sleep(Duration::from_millis(500));
    let mut took = vec![];
    for n in 1..5 {
        let start = Instant::now();
        spec(&t, "b.test.mjs", &body(n));
        let want = [Outcome::Pass, Outcome::Fail][n as usize % 2];
        let mut told = false;
        while !told && start.elapsed() < Duration::from_secs(10) {
            if let Some(batch) = pump(&mut e, now()) {
                told = (batch.files.iter()).any(|f| {
                    f.file.path == "b.test.mjs"
                        && f.decision == Decision::Accepted
                        && f.states.iter().any(|s| s.outcome == want)
                });
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        took.push(told.then(|| start.elapsed().as_millis()));
    }
    println!("TOOK lag {lag} first {first} {took:?}");
    drop(writer);
    e.shutdown().unwrap();
    assert!(took.iter().all(Option::is_some), "{took:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_between_the_looks_holds_up_no_other_test() {
    tries("0.15", false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_between_the_looks_holds_up_no_first_part() {
    tries("0.15", true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn quick_git() {
    tries("0", true);
}
