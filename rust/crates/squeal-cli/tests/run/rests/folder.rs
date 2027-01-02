//! 032-1394. A program writes in a folder that `a` lists. Once it has ended, who
//! asks waits for the folder to stand still, and has the verdict.
use super::{Repo, repo, rests, until};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

/// Eight times a second, as in the comparison of speed (`bench/d17`).
struct Writer(Arc<AtomicBool>, Option<thread::JoinHandle<()>>);
impl Writer {
    fn new(data: PathBuf) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let write = move || {
            for n in (0..).take_while(|_| !seen.load(Relaxed)) {
                let at = data.join(format!(".tmp/p{}", n % 5));
                let _ = fs::remove_dir_all(&at);
                fs::create_dir_all(&at).unwrap();
                fs::write(at.join("x.js"), n.to_string()).unwrap();
                thread::sleep(Duration::from_millis(125));
            }
        };
        Self(stop, Some(thread::spawn(write)))
    }
    /// After this nobody writes.
    fn end(mut self) {
        self.0.store(true, Relaxed);
        self.1.take().unwrap().join().unwrap();
    }
}

/// `a` has a result, and then none as the folder moves all the time.
/// `edits`: of `b` meanwhile. Without any nothing else looks at the folder.
fn moving(edits: u32) -> (Repo, Writer) {
    let r = repo("", "fs.readdirSync('data',{recursive:true})");
    r.put(".gitignore", "node_modules/\n.tmp/\n");
    fs::create_dir(r.root.join("data")).unwrap();
    r.put("data/keep.txt", "");
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    let writer = Writer::new(Path::new(&r.root).join("data"));
    until(|| rests(&r));
    // Each look after an edit finds another move, so soon nobody lists it.
    for n in 0..4 * edits {
        let body = format!("import {{it}} from 'vitest';it('works',()=>{{}});//{n}");
        r.put("b.test.mjs", &body);
        thread::sleep(Duration::from_millis(750));
    }
    thread::sleep(Duration::from_secs(3 * u64::from(edits == 0)));
    (r, writer)
}

fn has_the_verdict_after_the_writing(args: &[&str]) {
    for edits in [0, 1] {
        let (r, writer) = moving(edits);
        writer.end();
        r.cli(&[args, &["--wait", "20000"]].concat(), 0);
        r.stop();
    }
}
#[test]
#[ignore = "requires pnpm install"]
fn run_all_right_after_the_writing_has_the_verdict() {
    has_the_verdict_after_the_writing(&["run", "--all"]);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_group_right_after_the_writing_has_the_verdict() {
    has_the_verdict_after_the_writing(&["run", "tests"]);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_path_right_after_the_writing_has_the_verdict() {
    has_the_verdict_after_the_writing(&["run", "tests", "a.test.mjs"]);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_status_right_after_the_writing_has_the_verdict() {
    has_the_verdict_after_the_writing(&["status", "a.test.mjs"]);
}

/// The writing has no end that one could wait for.
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_while_a_program_writes_hears_so_soon() {
    let (r, writer) = moving(1);
    for args in [
        &["run", "--all"][..],
        &["run", "tests"],
        &["status", "a.test.mjs"],
    ] {
        let began = Instant::now();
        let text = r.cli(&[args, &["--wait", "60000"]].concat(), 3);
        println!("{args:?}: {:?} {text}", began.elapsed());
        assert!(began.elapsed() < Duration::from_secs(20), "{text}");
        assert!(text.contains("a.test.mjs"), "{text}");
    }
    writer.end();
    r.stop();
}

/// The next daemon knows nothing of the hidden folder. As before, `a` has no result
/// while the program writes, and has one soon after that, whether the writing ends
/// before or after the start.
#[test]
#[ignore = "requires pnpm install"]
fn the_next_daemon_has_the_verdict_after_the_writing() {
    for ends_first in [true, false] {
        let (r, writer) = moving(1);
        r.stop();
        let ask = ["status", "a.test.mjs", "--wait", "20000"];
        if ends_first {
            writer.end();
            r.cli(&["start"], 0);
        } else {
            r.cli(&["start"], 0);
            r.cli(&["status", "b.test.mjs", "--wait", "20000"], 0);
            let text = r.cli(&ask, 3);
            assert!(text.contains("a.test.mjs"), "{text}");
            writer.end();
        }
        let began = Instant::now();
        r.cli(&ask, 0);
        println!("ends first {ends_first}: {:?}", began.elapsed());
        r.stop();
    }
}
