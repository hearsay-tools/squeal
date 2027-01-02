//! 032-1415. Real Vitest, whose global setup fails. It starts once for each
//! change of the files, and all files run once it works.
use super::*;

#[path = "broken_setup/repairs.rs"]
mod repairs;

/// Nine tests. `mode` beside the worktree says what the setup does, and `starts`
/// has a line for each start.
struct Setup {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    /// Added to the clock.
    later: u64,
    /// Runs that recorded a setup as failed.
    told: usize,
}

const TESTS: usize = 9;
const ORDINARY: &str = "";
const AT_EDIT: &str = r#""checks":[{"name":"suite","runner":"vitest","at":"edit"}],"#;
const MANUAL: &str = r#""checks":[{"name":"suite","runner":"vitest","at":"manual"}],"#;
const TWO: &str = r#""checks":[
{"name":"one","runner":"vitest","at":"edit","tests":["t0.test.mjs","t1.test.mjs","t2.test.mjs","t3.test.mjs","t4.test.mjs"]},
{"name":"two","runner":"vitest","at":"edit","tests":["t5.test.mjs","t6.test.mjs","t7.test.mjs","t8.test.mjs"]}],"#;

impl Setup {
    fn new(name: &str, checks: &str, mode: &str) -> Self {
        let t = Scratch::new(name);
        super::discovery::install(&t);
        t.write(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['t*.test.mjs'],globalSetup:['./global.mjs']}};",
        );
        t.write(
            "global.mjs",
            "import fs from 'node:fs';
export default async()=>{
const mode=fs.readFileSync('../mode','utf8');
fs.appendFileSync('../starts',mode+'\\n');
if(mode.includes('writes'))fs.writeFileSync('log.txt',String(Date.now()));
if(mode.includes('module'))fs.writeFileSync('made.mjs','export const at='+Date.now());
if(mode.includes('slow'))await new Promise(r=>setTimeout(r,1500));
if(mode.includes('broken'))throw new Error('the database is away');
};",
        );
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{{checks}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        t.write("log.txt", "0");
        t.write("made.mjs", "export const at=0");
        for n in 0..TESTS {
            t.write(
                &format!("t{n}.test.mjs"),
                &format!("import './made.mjs';import {{it}} from 'vitest';it('t{n}',()=>{{}});"),
            );
        }
        fs::write(t.0.join("mode"), mode).unwrap();
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let (clock, later) = (Instant::now(), 0);
        Self {
            t,
            e,
            clock,
            later,
            told: 0,
        }
    }
    fn mode(&self, mode: &str) {
        fs::write(self.t.0.join("mode"), mode).unwrap();
    }
    fn starts(&self) -> usize {
        let text = fs::read_to_string(self.t.0.join("starts")).unwrap_or_default();
        text.lines().count()
    }
    fn step(&mut self) {
        let now = self.clock.elapsed().as_millis() as u64 + self.later;
        let run = pump(&mut self.e, now);
        self.told += usize::from(run.is_some_and(|run| !run.setups.failed.is_empty()));
        let s = self.e.status();
        assert!(s.problem.is_none(), "{s:?}");
    }
    fn wait(&mut self, ms: u64) {
        let since = Instant::now();
        until(|| {
            self.step();
            since.elapsed() > Duration::from_millis(ms)
        });
    }
    /// Until nothing runs or is queued any more.
    #[track_caller]
    fn settles(&mut self) {
        until_in(40, || {
            self.step();
            let s = self.e.status();
            let mut waits = s.files.iter().filter_map(|f| f.phase);
            s.ready && !s.running && !waits.any(|p| p.goes_on(&[]))
        });
    }
    /// Until it has started so often.
    #[track_caller]
    fn begins(&mut self, starts: usize) {
        until_in(40, || {
            self.step();
            self.starts() >= starts
        });
    }
    fn current(&self) -> usize {
        self.e.status().files.iter().filter(|f| f.current).count()
    }
    #[track_caller]
    fn all_current(&mut self) {
        until_in(40, || {
            self.step();
            self.current() == TESTS
        });
    }
    fn edit(&mut self, path: &str, text: &str) {
        // The time of a file stands still for some milliseconds. In those an edit
        // counts as made before the setup ended.
        std::thread::sleep(Duration::from_millis(20));
        self.t.write(path, text);
        self.e.reconcile();
        self.wait(300);
    }
    fn ask(&mut self, n: usize) {
        let path = format!("t{n}.test.mjs");
        let files = self.e.status().files;
        let file = files.iter().find(|f| f.file.path == path).unwrap();
        let file = std::slice::from_ref(&file.file);
        self.e.request(file, u64::MAX).unwrap();
    }
}

/// The setup fails, then works. Nothing runs before the next change, and then
/// all files do, although that change reaches none of them. `once`: the starts
/// for one change. Two checks run beside each other, each in its own process.
fn comes_back(name: &str, checks: &str, once: usize) {
    let mut s = Setup::new(name, checks, "broken");
    s.settles();
    assert_eq!((s.starts(), s.current()), (once, 0));
    s.edit("other.mjs", "export default 1;");
    s.settles();
    assert_eq!((s.starts(), s.current()), (2 * once, 0));
    s.mode("works");
    s.later += 3_600_000;
    s.wait(500);
    assert_eq!((s.starts(), s.current()), (2 * once, 0));
    s.edit("other.mjs", "export default 2;");
    s.all_current();
    s.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn ordinary_tests_come_back_with_any_change() {
    comes_back("setup-ordinary", ORDINARY, 1);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_check_comes_back_with_any_change() {
    comes_back("setup-check", AT_EDIT, 1);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_checks_with_one_setup_come_back_with_any_change() {
    comes_back("setup-two", TWO, 2);
}

/// Asking for one file is enough, and the others follow without a change.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_works_for_one_file_brings_back_the_others() {
    for (name, checks, once) in [("setup-one", ORDINARY, 1), ("setup-one-check", TWO, 2)] {
        let mut s = Setup::new(name, checks, "broken");
        s.settles();
        assert_eq!((s.starts(), s.current()), (once, 0));
        s.mode("works");
        s.ask(8);
        s.all_current();
        s.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_check_on_request_only_waits_again() {
    let mut s = Setup::new("setup-manual", MANUAL, "broken");
    let waits = |s: &Setup| {
        let files = s.e.status().files;
        files
            .iter()
            .filter(|f| f.phase == Some(Phase::Queued))
            .count()
    };
    until_in(40, || {
        s.step();
        waits(&s) == TESTS
    });
    assert_eq!(s.starts(), 0);
    (0..TESTS).for_each(|n| s.ask(n));
    s.settles();
    assert_eq!((s.starts(), s.current()), (1, 0));
    s.mode("works");
    s.edit("other.mjs", "export default 1;");
    s.wait(1_000);
    assert_eq!((waits(&s), s.starts(), s.current()), (TESTS, 1, 0));
    (0..TESTS).for_each(|n| s.ask(n));
    s.all_current();
    s.e.shutdown().unwrap();
}

/// What it writes before it fails looks like an edit. It is no reason to start.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_broken_setup_that_writes_a_file_does_not_start_itself_for_ever() {
    for (name, mode) in [
        ("setup-writes", "broken writes"),
        ("setup-writes-slow", "broken writes slow"),
        // Its tests import this one, so their keys move too.
        ("setup-module", "broken module"),
        ("setup-module-slow", "broken module slow"),
    ] {
        let mut s = Setup::new(name, ORDINARY, mode);
        s.settles();
        for _ in 0..8 {
            s.e.reconcile();
            s.wait(500);
        }
        assert_eq!((s.starts(), s.current()), (1, 0), "{mode}");
        s.mode("works");
        s.edit("other.mjs", "export default 1;");
        s.all_current();
        s.e.shutdown().unwrap();
    }
}

/// As in stable: an edit while a broken setup starts waits for the next one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_a_start_that_fails_waits_for_the_next_edit() {
    for (name, path) in [
        ("setup-burst", "other.mjs"),
        ("setup-burst-test", "t3.test.mjs"),
    ] {
        let mut s = Setup::new(name, ORDINARY, "broken slow");
        s.begins(1);
        for n in 0..3 {
            let text = format!("import {{it}} from 'vitest';it('t{n}',()=>{{}});");
            s.edit(path, &text);
        }
        s.settles();
        s.wait(500);
        assert_eq!((s.starts(), s.current()), (1, 0), "{path}");
        s.mode("works");
        s.edit("log.txt", "1");
        s.all_current();
        s.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_stays_while_the_setup_fails_for_another_file() {
    let mut s = Setup::new("setup-pass", AT_EDIT, "works");
    s.all_current();
    s.settles();
    s.mode("broken");
    s.edit("t3.test.mjs", "import {it} from 'vitest';it('new',()=>{});");
    s.settles();
    assert_eq!(s.current(), TESTS - 1);
    s.edit("other.mjs", "export default 1;");
    s.settles();
    assert_eq!(s.current(), TESTS - 1);
    s.e.shutdown().unwrap();
}

/// The setup is a file like others: its repair moves every key.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_repairs_the_setup_brings_back_every_file() {
    let mut s = Setup::new("setup-repaired", ORDINARY, "broken");
    s.settles();
    s.edit("global.mjs", "export default ()=>{};");
    s.all_current();
    assert_eq!(s.starts(), 1);
    s.e.shutdown().unwrap();
}
