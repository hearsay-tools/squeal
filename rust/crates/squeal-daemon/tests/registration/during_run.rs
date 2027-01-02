//! A question that arrives while tests run compares the published keys with
//! the disk. It does not begin the listing again, behind which the results of
//! the run would wait (032-600).
use super::fixture::*;
use squeal_daemon::{registration::Handle, registration::Owners};
use squeal_engine::{assembly::FileStatus, outcomes::Outcome};
use std::{
    fs, io,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

mod goes_on;

const READS: &str = "import test from 'node:test';import a from './value.mjs';import b from 'dep';test('y',()=>{if(a+b!==2)throw Error('wrong')});";

/// `y` has its result, and an edited `x` runs until `go` is there.
struct Running {
    h: Handle,
    before: Vec<FileStatus>,
    _pool: Owners,
    repo: Repo,
}
fn install(repo: &Repo, n: u8) {
    let modules = repo.root.join("node_modules");
    fs::create_dir_all(modules.join("dep")).unwrap();
    let write = |name: &str, text: String| fs::write(modules.join(name), text).unwrap();
    write("dep/index.js", format!("export default {n};"));
    write(
        "dep/package.json",
        format!(r#"{{"name":"dep","version":"{n}.0.0","type":"module"}}"#),
    );
    write(
        ".package-lock.json",
        format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#),
    );
}
fn files(h: &Handle) -> Vec<FileStatus> {
    h.status(true, end()).unwrap().detail.unwrap().files
}
fn named<'a>(files: &'a [FileStatus], name: &str) -> Option<&'a FileStatus> {
    files.iter().find(|f| f.file.path == name)
}
fn outcome(files: &[FileStatus], name: &str) -> Option<Outcome> {
    let file = named(files, name).filter(|f| f.current)?;
    Some(file.known.as_ref()?.states[0].outcome)
}
impl Running {
    fn new() -> Self {
        Self::with(BLOCK)
    }
    fn with(runs: &str) -> Self {
        let repo = Repo::live(BLOCK, true);
        let write = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
        write("value.mjs", "export default 1;");
        write("y.test.mjs", READS);
        install(&repo, 1);
        let (pool, _) = single_slot(&repo);
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| h.temp().join("starts").exists());
        fs::write(h.temp().join("go"), "").unwrap();
        wait(|| {
            let files = files(&h);
            files.len() == 2
                && files.iter().all(|f| f.current && !f.looks_again)
                && !h.last().unwrap().running
        });
        assert_eq!(outcome(&files(&h), "y.test.mjs"), Some(Outcome::Pass));
        fs::remove_file(h.temp().join("go")).unwrap();
        write("x.test.mjs", &format!("{runs}\n// edit"));
        wait(|| fs::read(h.temp().join("starts")).unwrap() == b"xxx");
        wait(|| h.last().unwrap().executing);
        Self {
            before: files(&h),
            h,
            _pool: pool,
            repo,
        }
    }
    /// The same, and since the run began the engine has looked at the disk and
    /// found something new that no test reads (032-1446).
    fn after_a_look() -> Self {
        let r = Self::new();
        let before = r.h.last().unwrap().revision;
        r.write("notes.txt", "nobody reads this");
        r.looked(before)
    }
    /// The same, and it was another test that was edited: that waits now.
    fn after_an_edit() -> Self {
        let r = Self::new();
        let before = r.h.last().unwrap().revision;
        r.write("y.test.mjs", &format!("{READS}\n// edit"));
        r.looked(before)
    }
    fn looked(self, before: i64) -> Self {
        wait(|| {
            let now = self.h.last().unwrap();
            now.revision > before && now.ready
        });
        assert!(self.h.last().unwrap().executing);
        self
    }
    fn go(&self) {
        fs::write(self.h.temp().join("go"), "").unwrap();
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.repo.root.join(name), text).unwrap();
    }
    fn starts(&self) -> usize {
        fs::read(self.h.temp().join("starts")).unwrap().len()
    }
    /// As a client does: again when another question is being answered.
    fn ask(&self, end: Instant) -> io::Result<i64> {
        loop {
            match self.h.refresh(false, end) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                answer => return answer.map(|s| s.observation.revision),
            }
        }
    }
    /// What a question shows that is asked now. A changed input ends the run
    /// or waits for it, so that is let go a little later.
    fn answer_after_a_change(&self) -> Vec<FileStatus> {
        thread::scope(|s| {
            let asked = s.spawn(|| {
                self.ask(end()).unwrap();
                files(&self.h)
            });
            thread::sleep(Duration::from_millis(200));
            self.go();
            asked.join().unwrap()
        })
    }
    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(3)
    }
    fn ends(self, name: &str, expected: &Outcome) {
        wait(|| outcome(&files(&self.h), name).as_ref() == Some(expected));
        assert!(!self.h.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn questions_at_once_are_answered_beside_a_run_that_then_saves() {
    for start in [Running::new, Running::after_a_look, Running::after_an_edit] {
        let r = start();
        // The published keys stand all the time: the listing never begins again.
        let answered = AtomicBool::new(false);
        let listings = thread::scope(|s| {
            let stood = s.spawn(|| {
                let (mut listings, mut ready) = (0, true);
                while !answered.load(Ordering::Acquire) {
                    let now = r.h.last().unwrap().ready;
                    listings += usize::from(ready && !now);
                    ready = now;
                    thread::sleep(Duration::from_micros(500));
                }
                listings
            });
            // Two at once, and then one after the other.
            let asked = [(); 2].map(|()| s.spawn(|| r.ask(Running::soon())));
            let mut answers = Vec::from(asked.map(|a| a.join().unwrap()));
            answers.extend((0..3).map(|_| r.ask(Running::soon())));
            answered.store(true, Ordering::Release);
            for answer in answers {
                assert_eq!(answer.unwrap(), r.h.last().unwrap().revision);
            }
            stood.join().unwrap()
        });
        assert_eq!(listings, 0, "a question began a listing");
        // Nobody released the run in the meantime.
        assert!(r.h.last().unwrap().executing);
        r.go();
        wait(|| outcome(&files(&r.h), "x.test.mjs") == Some(Outcome::Fail));
        assert_eq!(r.starts(), 3);
        r.ends("y.test.mjs", &Outcome::Pass);
    }
}

/// Every change is made right before the question, so no event has told of it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_question_is_never_answered_from_before_a_change() {
    type Change = fn(&Running);
    let changes: [(&str, Change, &str, Option<Outcome>); 7] = [
        (
            "an edited module",
            |r| r.write("value.mjs", "export default 2;"),
            "y.test.mjs",
            Some(Outcome::Fail),
        ),
        (
            "a deleted module",
            |r| fs::remove_file(r.repo.root.join("value.mjs")).unwrap(),
            "y.test.mjs",
            Some(Outcome::Fail),
        ),
        (
            "a new test",
            |r| r.write("z.test.mjs", READS),
            "z.test.mjs",
            Some(Outcome::Pass),
        ),
        (
            "a deleted test",
            |r| fs::remove_file(r.repo.root.join("y.test.mjs")).unwrap(),
            "y.test.mjs",
            None,
        ),
        (
            "an install",
            |r| install(&r.repo, 2),
            "y.test.mjs",
            Some(Outcome::Fail),
        ),
        (
            "the settings",
            |r| {
                let path = r.repo.root.join("squeal.config.json");
                let text = fs::read_to_string(&path).unwrap();
                fs::write(path, text.replace("**/*.test.mjs", "**/x.test.mjs")).unwrap();
            },
            "y.test.mjs",
            None,
        ),
        (
            "the test that runs",
            |r| {
                r.write(
                    "x.test.mjs",
                    &BLOCK.replace("throw Error('failed')", "return"),
                )
            },
            "x.test.mjs",
            Some(Outcome::Pass),
        ),
    ];
    for (what, change, name, expected) in changes {
        let r = Running::after_a_look();
        // The question before the change is answered beside the run.
        r.ask(Running::soon()).unwrap();
        assert!(r.h.last().unwrap().executing, "{what}");
        let key = |files: &[FileStatus]| named(files, name).map(|f| f.key.clone());
        change(&r);
        assert_ne!(key(&r.answer_after_a_change()), key(&r.before), "{what}");
        // Also while the run is cut, or has ended and its result is not saved.
        wait(|| {
            r.ask(end()).unwrap();
            let files = files(&r.h);
            let told = outcome(&files, name);
            assert!(told.is_none() || told == expected, "{what}: {told:?}");
            match &expected {
                None => named(&files, name).is_none(),
                expected => outcome(&files, name) == *expected,
            }
        });
        let _ = r.h.retire(end()).unwrap();
    }
}

/// The second question comes while the first one is compared, or right after.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_between_two_questions_at_once_is_in_the_second_answer() {
    for wait_ms in [0, 3, 12] {
        let r = Running::after_a_look();
        let after = thread::scope(|s| {
            let first = s.spawn(|| r.ask(end()));
            thread::sleep(Duration::from_millis(wait_ms));
            r.write("value.mjs", "export default 2;");
            let after = r.answer_after_a_change();
            first.join().unwrap().unwrap();
            after
        });
        let key = |files| named(files, "y.test.mjs").unwrap().key.clone();
        assert_ne!(key(&after), key(&r.before), "{wait_ms}");
        r.ends("y.test.mjs", &Outcome::Fail);
    }
}
