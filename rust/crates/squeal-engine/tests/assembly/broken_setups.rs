//! 032-1415. Two Vitest projects whose global setups both fail and write a
//! tracked file each time. Neither may start the other one for ever.
use super::*;

const ORDINARY: &str = "";
/// Two checks of the left project, each in its own process, and the right one.
const CHECKS: &str = r#""checks":[
{"name":"one","runner":"vitest","at":"edit","tests":["left/t0.test.mjs","left/t1.test.mjs","left/t2.test.mjs"]},
{"name":"two","runner":"vitest","at":"edit","tests":["left/t3.test.mjs","left/t4.test.mjs","left/t5.test.mjs"]}],"#;
const BROKEN: &str = "broken writes";

/// Six tests each. `mode` beside the worktree says what the setups do, and
/// `starts-<project>` has a line for each start.
struct Setups {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
}

fn config() -> String {
    let project = |name: &str| {
        format!(
            "{{test:{{name:'{name}',cache:false,include:['{name}/t*.test.mjs'],globalSetup:['./{name}/global.mjs']}}}}"
        )
    };
    let (left, right) = (project("left"), project("right"));
    format!("export default {{test:{{projects:[{left},{right}]}}}};")
}

impl Setups {
    fn new(name: &str, checks: &str, logs: [&str; 2], mode: &str) -> Self {
        let t = Scratch::new(name);
        super::discovery::install(&t);
        t.write("vitest.config.mjs", &config());
        for (name, log) in ["left", "right"].into_iter().zip(logs) {
            let setup = format!(
                "import fs from 'node:fs';
export default async()=>{{
const mode=fs.readFileSync('../mode','utf8');
fs.appendFileSync('../starts-{name}','.');
if(mode.includes('writes'))fs.appendFileSync('{log}','{name}\\n');
await new Promise(r=>setTimeout(r,500));
if(mode.includes('broken'))throw new Error('the database is away');
}};"
            );
            fs::create_dir(t.0.join("repo").join(name)).unwrap();
            t.write(&format!("{name}/global.mjs"), &setup);
            t.write(log, "");
            for n in 0..6 {
                t.write(
                    &format!("{name}/t{n}.test.mjs"),
                    &format!("import {{it}} from 'vitest';it('t{n}',()=>{{}});"),
                );
            }
        }
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{{checks}"runner":{{"tierSize":1}},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        fs::write(t.0.join("mode"), mode).unwrap();
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        Self {
            t,
            e,
            clock: Instant::now(),
        }
    }
    fn mode(&self, mode: &str) {
        fs::write(self.t.0.join("mode"), mode).unwrap();
    }
    fn starts(&self) -> [usize; 2] {
        ["starts-left", "starts-right"]
            .map(|name| fs::read(self.t.0.join(name)).map_or(0, |text| text.len()))
    }
    fn step(&mut self) {
        pump(&mut self.e, self.clock.elapsed().as_millis() as u64);
        let s = self.e.status();
        assert!(s.problem.is_none(), "{s:?}");
    }
    /// What starts in this time, beyond `before`. Each start takes half a second.
    fn watched(&mut self, before: [usize; 2], secs: u64) -> [usize; 2] {
        for _ in 0..secs * 4 {
            self.e.reconcile();
            let since = Instant::now();
            until(|| {
                self.step();
                since.elapsed() > Duration::from_millis(250)
            });
        }
        let now = self.starts();
        [now[0] - before[0], now[1] - before[1]]
    }
    fn edit(&mut self, path: &str, text: &str) {
        self.t.write(path, text);
        self.e.reconcile();
    }
    #[track_caller]
    fn all_current(&mut self) {
        until_in(40, || {
            self.step();
            self.e.status().files.iter().filter(|f| f.current).count() == 12
        });
    }
}

/// From the first start, after an edit that reaches no test, and back.
fn ends(name: &str, checks: &str, logs: [&str; 2], most: [usize; 2]) {
    let mut s = Setups::new(name, checks, logs, BROKEN);
    let started = s.watched([0, 0], 9);
    assert!(started[0] >= 1 && started[1] >= 1, "{started:?}");
    let few = |n: [usize; 2]| n[0] <= most[0] && n[1] <= most[1];
    assert!(few(started), "{started:?}");
    let before = s.starts();
    s.edit("other.mjs", "export default 1;");
    let edited = s.watched(before, 6);
    assert!(
        edited[0] >= 1 && edited[1] >= 1 && few(edited),
        "{edited:?}"
    );
    s.mode("works");
    s.edit("other.mjs", "export default 2;");
    s.all_current();
    s.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_with_one_log_end() {
    ends(
        "setups-one-log",
        ORDINARY,
        ["tracked.log", "tracked.log"],
        [1, 1],
    );
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_with_a_log_each_end() {
    ends("setups-logs", ORDINARY, ["left.log", "right.log"], [1, 1]);
}
/// A start for each of its checks.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_checks_of_one_project_beside_another_project_end() {
    ends(
        "setups-checks",
        CHECKS,
        ["tracked.log", "tracked.log"],
        [2, 1],
    );
}

/// All passed, then one edit of the configuration, and both break.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_that_worked_and_break_end() {
    let logs = ["tracked.log", "tracked.log"];
    let mut s = Setups::new("setups-break", ORDINARY, logs, "works");
    s.all_current();
    let before = s.starts();
    s.mode(BROKEN);
    let edited = config() + "\n// edited\n";
    s.edit("vitest.config.mjs", &edited);
    let started = s.watched(before, 9);
    assert!(started.iter().all(|n| *n == 1), "{started:?}");
    s.mode("works");
    s.edit("other.mjs", "export default 2;");
    s.all_current();
    s.e.shutdown().unwrap();
}

/// The configuration is an input of both setups, and the service is back.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_during_the_first_start_of_two_starts_both() {
    let logs = ["tracked.log", "tracked.log"];
    let mut s = Setups::new("setups-edit", ORDINARY, logs, "broken");
    until_in(40, || {
        s.step();
        s.starts() != [0, 0]
    });
    s.mode("works");
    s.edit("vitest.config.mjs", &(config() + "\n// repaired\n"));
    s.all_current();
    s.e.shutdown().unwrap();
}
