//! 032-1361. Background tests of other worktrees hold every place in the pool.
//! A check that an edit starts needs none, as in the stable.
use super::*;
use squeal_scheduler::capacity::{Admission, Capacity, host::Lane as Pool};

struct Tree {
    t: Scratch,
    e: WorktreeEngine,
    seat: Admission,
    lanes: Vec<Pool>,
}
impl Tree {
    /// `quick` holds `a`, and `low` is of low priority. The tests in `low/`
    /// wait for the file `release`.
    fn new(name: &str, quick: &str, low: &[&str], pool: &Capacity) -> Self {
        let t = Scratch::new(name);
        t.write(
            "squeal.config.json",
            &format!(
                r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
"checks":[{{"name":"quick","runner":"nodeTest","tests":["a.test.mjs"],{quick}}},
{{"name":"low","runner":"nodeTest","tests":["low/**"],"at":"edit","limits":{{"priority":"low","maxParallel":2}}}}],
"slow":{{"include":["slow/**"],"trigger":"continuous"}},
"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            ),
        );
        t.write("a.test.mjs", &test("a", 1));
        for dir in ["repo/low", "repo/slow"] {
            fs::create_dir(t.0.join(dir)).unwrap();
        }
        for file in low {
            t.write(file, &test("held", 1));
        }
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let seat = pool.register().unwrap();
        let lanes = vec![];
        Self { t, e, seat, lanes }
    }
    fn step(&mut self) {
        let mut turn = self.seat.turn(0);
        let lanes = &mut self.lanes;
        let offer = |ask: squeal_scheduler::Ask| {
            lanes.push(ask.pool.lane);
            turn.offer(ask)
        };
        self.e.step_with(0, 1000, offer, |_| {}).unwrap();
        turn.finish(self.e.charged_tiers());
        if let Some((token, _)) = self.e.pending() {
            self.e.ack(token).unwrap();
        }
    }
    /// Until it asks a pool without a place, with the clock `from` there.
    fn asks(&mut self, from: u64) {
        self.lanes.clear();
        let start = Instant::now();
        until(|| {
            let now = from + start.elapsed().as_millis() as u64;
            let lanes = &mut self.lanes;
            let none = |ask: squeal_scheduler::Ask| {
                lanes.push(ask.pool.lane);
                None
            };
            self.e.step_with(now, 1000, none, |_| {}).unwrap();
            if let Some((token, _)) = self.e.pending() {
                self.e.ack(token).unwrap();
            }
            !self.lanes.is_empty()
        });
    }
    fn said(&self, text: &str) -> usize {
        let said = fs::read_to_string(self.t.0.join("said")).unwrap_or_default();
        said.lines().filter(|l| *l == text).count()
    }
    fn current(&self) -> bool {
        let files = self.e.status().files;
        !files.is_empty() && files.iter().all(|f| f.current)
    }
}
fn test(name: &str, version: u32) -> String {
    let wait = if name == "held" {
        "while(!fs.existsSync('../release'))await new Promise(r=>setTimeout(r,10));"
    } else {
        ""
    };
    format!(
        "import fs from 'node:fs';import it from 'node:test';
it('x',async()=>{{fs.appendFileSync('../said','{name} {version}\\n');{wait}}});"
    )
}
fn pool(places: usize) -> Capacity {
    Capacity::new(places.try_into().unwrap(), 3.try_into().unwrap())
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_check_runs_beside_a_pool_full_of_low_tests() {
    let pool = pool(2);
    let mut edited = Tree::new("lane-edit", r#""at":"edit""#, &[], &pool);
    until(|| {
        edited.step();
        edited.current()
    });
    let mut low = ["lane-low", "lane-slow"]
        .map(|name| Tree::new(name, r#""at":"edit""#, &["low/b.test.mjs"], &pool));
    until(|| {
        edited.step(); // gives its place back
        low.iter_mut().for_each(Tree::step);
        low.iter().all(|t| t.said("held 1") == 1)
    });
    assert_eq!(pool.usage().local, 2);
    edited.t.write("a.test.mjs", &test("a", 2));
    edited.e.reconcile();
    until(|| {
        low.iter_mut().for_each(Tree::step);
        edited.step();
        edited.said("a 2") == 1 && edited.current()
    });
    assert_eq!(pool.usage().local, 2);
    // They lose nothing by it, and a low one waits for no edit that is done.
    for tree in &low {
        fs::write(tree.t.0.join("release"), "").unwrap();
    }
    until(|| {
        low.iter_mut().for_each(Tree::step);
        low.iter().all(Tree::current)
    });
    assert!(low.iter().all(|t| t.said("held 1") == 1));
    edited.e.shutdown().unwrap();
    low.into_iter().for_each(|t| t.e.shutdown().unwrap());
}

/// What the stable gates waits for a place, and the slow lane is for the slow
/// tests and low checks alone.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn which_checks_ask_and_where() {
    for (quick, low, lane) in [
        (r#""at":"edit","limits":{"maxWorkers":1}"#, None, Pool::Fast),
        (r#""at":"edit","quietMs":1"#, None, Pool::Fast),
        (r#""at":"edit","after":["low"]"#, None, Pool::Fast),
        (
            r#""at":"edit","limits":{"priority":"low"}"#,
            None,
            Pool::Slow,
        ),
        (r#""at":"manual""#, Some("low/b.test.mjs"), Pool::Slow),
        (r#""at":"manual""#, Some("slow/b.test.mjs"), Pool::Slow),
    ] {
        let pool = pool(1);
        let files: Vec<_> = low.into_iter().collect();
        let mut tree = Tree::new("lane-asks", quick, &files, &pool);
        fs::write(tree.t.0.join("release"), "").unwrap();
        tree.asks(0);
        assert_eq!(tree.lanes[0], lane, "{quick} {low:?}");
        // An edit asks as well.
        tree.t.write("a.test.mjs", &test("a", 2));
        tree.e.reconcile();
        tree.asks(20_000);
        assert!(tree.lanes.iter().all(|l| *l == lane), "{quick}");
        assert_eq!(tree.said("a 2"), 0, "{quick}");
        tree.e.shutdown().unwrap();
    }
}
