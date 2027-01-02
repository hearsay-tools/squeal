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

/// The request ends at its own limit, and not before: the writing can end sooner.
#[test]
#[ignore = "requires pnpm install"]
fn who_asks_while_a_program_writes_waits_to_the_limit() {
    let (r, writer) = moving(1);
    for args in [
        &["run", "--all"][..],
        &["run", "tests"],
        &["status", "a.test.mjs"],
    ] {
        let began = Instant::now();
        let text = r.cli(&[args, &["--wait", "6000"]].concat(), 3);
        println!("{args:?}: {:?} {text}", began.elapsed());
        assert!((5..10).contains(&began.elapsed().as_secs()), "{text}");
        let why = match args[1] {
            "--all" => "writes in data all the time",
            _ => "a.test.mjs",
        };
        assert!(text.contains(why), "{text}");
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

/// The program already writes when the first runs begin, and so many tests list the
/// folder. Each round of refused runs is one for the folder, however many they are.
/// `bursts`: it ends and begins again so often, each time during the next runs.
fn read_by(readers: usize, bursts: u32) -> Repo {
    // With bursts each test takes a second.
    let slow = "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1000);";
    let slow = if bursts > 0 { slow } else { "" };
    let list = format!("{slow}fs.readdirSync('data',{{recursive:true}})");
    let r = repo("", &list);
    r.put(".gitignore", "node_modules/\n.tmp/\n");
    for n in 1..readers {
        let text = fs::read_to_string(r.root.join("a.test.mjs")).unwrap();
        r.put(&format!("a{n}.test.mjs"), &text);
    }
    fs::create_dir(r.root.join("data")).unwrap();
    r.put("data/keep.txt", "");
    let write = || Writer::new(Path::new(&r.root).join("data"));
    let writer = write();
    r.cli(&["start"], 0);
    until(|| rests(&r));
    thread::sleep(Duration::from_secs(4));
    writer.end();
    for _ in 0..bursts {
        thread::sleep(Duration::from_millis(2_000));
        let writer = write();
        thread::sleep(Duration::from_secs(5));
        writer.end();
    }
    r
}
fn soon(r: &Repo, args: &[&str]) {
    let began = Instant::now();
    let out = (r.cmd(env!("CARGO_BIN_EXE_squeal")).args(args))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    println!("{args:?} {:?}: {:?}", out.status.code(), began.elapsed());
    assert_eq!(out.status.code(), Some(0), "{args:?}: {text}");
    assert!(began.elapsed() < Duration::from_secs(12), "{args:?}");
}
const STATUS: &[&str] = &["status", "a.test.mjs", "--wait", "20000"];

#[test]
#[ignore = "requires pnpm install"]
fn a_folder_that_one_test_lists_has_its_verdict_after_the_writing() {
    let r = read_by(1, 0);
    soon(&r, STATUS);
    r.stop();
}
#[test]
#[ignore = "requires pnpm install"]
fn a_folder_that_many_tests_list_has_their_verdicts_after_the_writing() {
    let r = read_by(12, 0);
    soon(&r, STATUS);
    soon(&r, &["run", "--all", "--wait", "20000"]);
    r.stop();
}
#[test]
#[ignore = "requires pnpm install"]
fn a_retry_right_after_the_writing_has_the_verdict() {
    let r = read_by(12, 0);
    r.cli(&["retry", "a.test.mjs"], 0);
    soon(&r, STATUS);
    r.stop();
}
#[test]
#[ignore = "requires pnpm install"]
fn a_folder_that_somebody_writes_in_again_and_again_has_its_verdicts() {
    let r = read_by(4, 3);
    soon(&r, STATUS);
    r.stop();
}
/// Nobody asks. What the last line says was there before it.
fn has_them_without_a_request(readers: usize, bursts: u32) {
    let r = read_by(readers, bursts);
    thread::sleep(Duration::from_secs(40));
    r.cli(&["status"], 0);
    r.stop();
}
#[test]
#[ignore = "requires pnpm install"]
fn without_a_request_many_tests_have_their_verdicts_after_the_writing() {
    has_them_without_a_request(12, 0);
}
#[test]
#[ignore = "requires pnpm install"]
fn without_a_request_tests_have_their_verdicts_after_the_last_of_some_bursts() {
    has_them_without_a_request(4, 3);
}
