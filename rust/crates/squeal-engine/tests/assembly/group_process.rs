//! 032-1407. The batches of a named check share one runner process, as in the
//! stable. It ends with the check's last batch, with any change of the files,
//! and after ten seconds without a batch.
use super::*;
use std::{io::Write, sync::Arc};

#[path = "group_process/fence.rs"]
mod fence;

const TESTS: usize = 9;

/// Nine tests of the check `suite`, so three batches. Each notes the process
/// that started its worker, what it read, and what the setup file says.
struct Suite {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    /// Added to the clock.
    later: u64,
    /// The engine sees no later time than this.
    latest: u64,
}

fn spec(n: usize, version: &str) -> String {
    format!(
        "import {{it}} from 'vitest';import fs from 'node:fs';import source from './n.mjs';
it('t{n}',async()=>{{
fs.appendFileSync('../said',`{n} ${{process.ppid}} {version}-${{source}}-${{globalThis.setup}}-${{process.env.FROM_CONFIG}}\\n`);
while(fs.existsSync('../gate-{n}'))await new Promise(r=>setTimeout(r,10));
}},60000);"
    )
}
fn config(version: &str) -> String {
    format!(
        "export default {{test:{{cache:false,include:['t*.test.mjs'],setupFiles:['./setup.mjs'],env:{{FROM_CONFIG:'{version}'}}}}}};"
    )
}

impl Suite {
    /// `held` are the tests that wait until `open` lets them end.
    fn new(name: &str, check: &str, held: &[usize]) -> Self {
        Self::with(name, check, held, |_| ())
    }
    fn with(name: &str, check: &str, held: &[usize], more: impl Fn(&Scratch)) -> Self {
        let t = Scratch::new(name);
        super::discovery::install(&t);
        t.write("vitest.config.mjs", &config("one"));
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{"checks":[{{"name":"suite","runner":"vitest",{check}}}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        t.write("n.mjs", "export default 'one';");
        t.write("setup.mjs", "globalThis.setup='one';");
        for n in 0..TESTS {
            t.write(&format!("t{n}.test.mjs"), &spec(n, "one"));
        }
        more(&t);
        for n in held {
            fs::write(t.0.join(format!("gate-{n}")), "").unwrap();
        }
        let (mut reg, log) = (t.reg(), t.0.join("log"));
        reg.log_host = Arc::new(move |line| {
            let mut log = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
                .unwrap();
            writeln!(log, "{line}").unwrap();
        });
        let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let (clock, later, latest) = (Instant::now(), 0, u64::MAX);
        Self {
            t,
            e,
            clock,
            later,
            latest,
        }
    }
    fn step(&mut self) {
        let now = self.now().min(self.latest);
        pump(&mut self.e, now);
        let s = self.e.status();
        assert!(s.problem.is_none(), "{s:?}");
    }
    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64 + self.later
    }
    fn open(&self, n: usize) {
        fs::remove_file(self.t.0.join(format!("gate-{n}"))).unwrap();
    }
    /// Test, process and text of each run so far.
    fn said(&self) -> Vec<(usize, u32, String)> {
        let text = fs::read_to_string(self.t.0.join("said")).unwrap_or_default();
        let row = |line: &str| {
            let mut words = line.split(' ');
            let mut word = || words.next().unwrap().to_owned();
            (word().parse().unwrap(), word().parse().unwrap(), word())
        };
        text.lines().map(row).collect()
    }
    fn current(&self) -> usize {
        self.e.status().files.iter().filter(|f| f.current).count()
    }
    #[track_caller]
    fn until_current(&mut self, tests: usize) {
        until_in(40, || {
            self.step();
            self.current() == tests && !self.e.status().running
        });
    }
    /// For the engine three seconds pass at most, so its limit of ten seconds
    /// for a process that waits is not what ends it.
    #[track_caller]
    fn until_gone(&mut self, process: u32) {
        self.latest = self.now() + 3_000;
        until(|| {
            self.step();
            !alive(process)
        });
        self.latest = u64::MAX;
    }
}
/// It exists, and has not only its exit code left.
fn alive(process: u32) -> bool {
    let Ok(stat) = Command::new("ps")
        .args(["-o", "stat=", "-p", &process.to_string()])
        .output()
    else {
        panic!("no ps")
    };
    let stat = String::from_utf8_lossy(&stat.stdout).trim().to_owned();
    !stat.is_empty() && !stat.starts_with('Z')
}
fn processes(said: &[(usize, u32, String)]) -> Vec<u32> {
    let mut all: Vec<_> = said.iter().map(|(_, process, _)| *process).collect();
    all.sort_unstable();
    all.dedup();
    all
}

const AT_EDIT: &str = r#""at":"edit""#;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_batches_of_a_named_check_share_a_process_that_ends_with_them() {
    let mut s = Suite::new("group-process", AT_EDIT, &[]);
    s.until_current(TESTS);
    let first = s.said();
    assert_eq!(first.len(), TESTS, "{first:?}");
    let [process] = processes(&first)[..] else {
        panic!("{first:?}")
    };
    s.until_gone(process);
    // One edit that reaches all of them.
    s.t.write("n.mjs", "export default 'two';");
    s.e.reconcile();
    until_in(40, || {
        s.step();
        s.said().len() > first.len()
    });
    s.until_current(TESTS);
    let second = s.said().split_off(first.len());
    assert_eq!(second.len(), TESTS, "{second:?}");
    assert!(second.iter().all(|(_, _, text)| text == "one-two-one-one"));
    let [next] = processes(&second)[..] else {
        panic!("{second:?}")
    };
    assert_ne!(next, process);
    s.until_gone(next);
    s.e.shutdown().unwrap();
}

/// The first batch has ended in the process that the second one uses, and then
/// `file` changes. Every test that runs after that has the new text.
fn sees_a_change(name: &str, file: &str, text: &str, wants: impl Fn(usize) -> &'static str) {
    let mut s = Suite::new(name, AT_EDIT, &(0..TESTS).collect::<Vec<_>>());
    let batch = |s: &mut Suite, after: usize| {
        until_in(40, || {
            s.step();
            s.said().len() == after + 4
        });
        let said = s.said().split_off(after);
        said.iter().map(|row| row.0).collect::<Vec<_>>()
    };
    let first = batch(&mut s, 0);
    first.iter().for_each(|&n| s.open(n));
    let second = batch(&mut s, 4);
    assert_eq!(processes(&s.said()).len(), 1, "{:?}", s.said());
    let old = s.said()[0].1;
    s.t.write(file, text);
    s.e.reconcile();
    for n in 0..TESTS {
        if !first.contains(&n) && !second.contains(&n) {
            s.open(n);
        }
    }
    // The runs of the old content may end, or an edit cuts them.
    let since = Instant::now();
    until(|| {
        s.step();
        since.elapsed() > Duration::from_millis(300)
    });
    second.iter().for_each(|&n| s.open(n));
    s.until_current(TESTS);
    let said = s.said();
    for n in 0..TESTS {
        let last = said.iter().rfind(|row| row.0 == n).unwrap();
        assert_eq!(last.2, wants(n), "{n} of {file}: {said:?}");
    }
    s.until_gone(old);
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_sees_an_edited_test() {
    let text = spec(8, "two");
    sees_a_change("group-test", "t8.test.mjs", &text, |n| match n {
        8 => "two-one-one-one",
        _ => "one-one-one-one",
    });
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_sees_an_edited_source() {
    let text = "export default 'two';";
    sees_a_change("group-source", "n.mjs", text, |_| "one-two-one-one");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_sees_an_edited_setup_file() {
    let text = "globalThis.setup='two';";
    sees_a_change("group-setup", "setup.mjs", text, |_| "one-one-two-one");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_sees_an_edited_config() {
    let text = config("two");
    sees_a_change(
        "group-config",
        "vitest.config.mjs",
        &text,
        |_| "one-one-one-two",
    );
}

/// A check at Stop: one pause starts one batch. The process waits for the next
/// one, for ten seconds at most, and not when the agent works on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_ends_after_ten_seconds_without_a_batch() {
    let mut s = Suite::new("group-rest", r#""at":"stop""#, &[]);
    let pause = |s: &mut Suite, tests: usize| {
        s.e.set_paused(Some(true));
        s.until_current(tests);
    };
    s.e.set_paused(Some(false));
    until_in(40, || {
        s.step();
        s.e.status().ready
    });
    pause(&mut s, 4);
    // Not known yet: does the agent still rest?
    s.e.set_paused(None);
    let first = s.said()[0].1;
    s.later += 8_000;
    (0..20).for_each(|_| s.step());
    assert!(alive(first));
    pause(&mut s, 8);
    s.e.set_paused(None);
    assert_eq!(processes(&s.said()), [first]);
    s.later += 11_000;
    s.until_gone(first);
    pause(&mut s, TESTS);
    assert_eq!(processes(&s.said()).len(), 2);
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_kept_process_ends_when_the_agent_works_on() {
    let mut s = Suite::new("group-works-on", r#""at":"stop""#, &[]);
    s.e.set_paused(Some(true));
    s.until_current(4);
    s.e.set_paused(None);
    let first = s.said()[0].1;
    (0..20).for_each(|_| s.step());
    assert!(alive(first));
    s.e.set_paused(Some(false));
    s.until_gone(first);
    s.e.shutdown().unwrap();
}

/// The source changes while no batch runs, and the process waits.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_waiting_process_ends_with_a_change() {
    let mut s = Suite::new("group-waits", r#""at":"stop""#, &[]);
    s.e.set_paused(Some(true));
    s.until_current(4);
    s.e.set_paused(None);
    let first = s.said()[0].1;
    (0..20).for_each(|_| s.step());
    assert!(alive(first));
    s.t.write("n.mjs", "export default 'two';");
    s.e.reconcile();
    s.until_gone(first);
    for tests in [4, 8, TESTS] {
        s.e.set_paused(Some(true));
        s.until_current(tests);
        s.e.set_paused(Some(false));
    }
    let after = s.said().split_off(4);
    assert!(after.iter().all(|(_, _, text)| text == "one-two-one-one"));
    assert_eq!(processes(&after).len(), 1, "{after:?}");
    s.e.shutdown().unwrap();
}
