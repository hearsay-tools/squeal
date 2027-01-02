//! 032-1443. `runtimeFiles` names a file that a test itself writes. A run in the
//! background gives way to an edit that reaches one of its tests. New bytes in
//! such a file are none for the test that is declared to write it.
use super::*;

const SOURCE: &str = "made.mjs";

struct Scene {
    t: Scratch,
    e: WorktreeEngine,
    start: Instant,
    seen: usize,
    told: Vec<(String, Outcome)>,
}

impl Scene {
    /// `a` fails if the file was not there when it began. The `other` test, `b`,
    /// imports the file, and is not declared to write it.
    fn new(created: bool, writes: bool, other: bool) -> Self {
        let t = Scratch::new("declared-writes");
        let rule = format!(
            r#"{{"project":"app","tests":["a.test.mjs"],"paths":["{SOURCE}"],"createdByRun":{created}}}"#
        );
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],"runtimeFiles":[{rule}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        t.write(SOURCE, "export default 1;");
        let write = format!("fs.writeFileSync('{SOURCE}','export default 1;//'+Date.now());");
        let write = if writes { write.as_str() } else { "" };
        t.write(
            "a.test.mjs",
            &format!(
                "import test from 'node:test';import fs from 'node:fs';
test('a',async()=>{{const there=fs.existsSync('{SOURCE}');fs.appendFileSync('../starts','x');{write}
await new Promise(r=>setTimeout(r,1100));if(!there)throw Error('not there')}});"
            ),
        );
        if other {
            let text = "import test from 'node:test';import v from './made.mjs';
test('b',()=>{if(v!==1)throw Error('wrong')});";
            t.write("b.test.mjs", text);
        }
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let (start, seen, told) = (Instant::now(), 0, vec![]);
        Self {
            t,
            e,
            start,
            seen,
            told,
        }
    }
    fn begun(&self) -> usize {
        fs::read(self.t.0.join("starts")).map_or(0, |s| s.len())
    }
    /// Looks at the disk while a test runs, as a watch makes it.
    fn pump(&mut self) {
        let now = self.start.elapsed().as_millis() as u64;
        for f in pump(&mut self.e, now).into_iter().flat_map(|b| b.files) {
            if f.decision == Decision::Accepted {
                let failed = f.states.iter().any(|s| s.outcome == Outcome::Fail);
                let outcome = if failed { Outcome::Fail } else { Outcome::Pass };
                self.told.push((f.file.path, outcome));
            }
        }
        if self.begun() > self.seen {
            self.seen = self.begun();
            self.e.reconcile();
        }
    }
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        until_in(20, || {
            self.pump();
            done(self) || self.seen >= 8
        });
    }
    fn told(&self, name: &str, outcome: Outcome) -> bool {
        self.told.iter().any(|(f, o)| f == name && *o == outcome)
    }
    /// How often `a` has begun when nothing more comes of it.
    fn rests(mut self) -> usize {
        self.e.reconcile();
        let end = Instant::now() + Duration::from_millis(2500);
        until_in(20, || {
            self.pump();
            Instant::now() > end
        });
        self.e.shutdown().unwrap();
        self.seen
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_background_run_goes_on_when_its_test_writes_its_own_file() {
    for created in [true, false] {
        let mut s = Scene::new(created, true, false);
        s.until(|s| s.told("a.test.mjs", Outcome::Pass));
        assert_eq!(s.told.len(), 1, "createdByRun {created}: {:?}", s.told);
        assert_eq!(s.rests(), 1, "createdByRun {created}");
    }
}

/// The bytes are not in the key of `a`, whoever writes them: also an edit between
/// two runs starts none. An engine cannot tell one writer from the other.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn new_bytes_by_somebody_else_are_no_edit_for_it_either() {
    let mut s = Scene::new(false, false, false);
    s.until(|s| s.seen == 1);
    s.t.write(SOURCE, "export default 2;");
    s.e.reconcile();
    s.until(|s| s.told("a.test.mjs", Outcome::Pass));
    s.t.write(SOURCE, "export default 3;");
    assert_eq!(s.rests(), 1);
}

/// That the file is there is in the key. Its run does not count, and the next
/// one says what the test does without the file.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_that_somebody_takes_away_repeats_the_run() {
    let mut s = Scene::new(false, false, false);
    s.until(|s| s.seen == 1);
    fs::remove_file(s.t.0.join("repo").join(SOURCE)).unwrap();
    s.e.reconcile();
    s.until(|s| s.told("a.test.mjs", Outcome::Fail));
    assert!(!s.told("a.test.mjs", Outcome::Pass), "{:?}", s.told);
    assert_eq!(s.rests(), 2);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn another_test_that_reads_the_file_has_its_edit() {
    let mut s = Scene::new(false, false, true);
    s.until(|s| s.seen == 1);
    s.t.write(SOURCE, "export default 2;");
    s.e.reconcile();
    s.until(|s| s.told("b.test.mjs", Outcome::Fail) && s.told("a.test.mjs", Outcome::Pass));
    assert!(s.told("b.test.mjs", Outcome::Fail), "{:?}", s.told);
    assert!(s.told("a.test.mjs", Outcome::Pass), "{:?}", s.told);
    s.e.shutdown().unwrap();
}
