//! 032-761. Which tests of an edit run at once and which in the background is
//! the same whether the daemon ran at the edit, had just started, or was down.
//! And a runner's settings name no test: they run everything in the background.
use super::{discovery::busy::now, *};
use squeal_engine::{assembly::FileStatus, outcomes::FileOutcome};
use squeal_scheduler::{Kind, RunId};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const TESTS: usize = 24;
const TIER: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum When {
    Down,
    Listing,
    Up,
}

pub(super) fn test(n: usize) -> String {
    format!("t{n:02}.test.mjs")
}

/// Every test reads `core.mjs` through a module of its own, but for its
/// namesake, one that loads it itself and one that loads nothing.
pub(super) fn repo(name: &str, vitest: bool) -> Scratch {
    let t = Scratch::new(name);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    super::discovery::install(&t);
    let from = if vitest { "vitest" } else { "node:test" };
    let runner = match vitest {
        true => "",
        false => r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#,
    };
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{{runner}"baseline":{{"onStart":"lookup-only"}},"coverage":{{"enabled":false}},"runner":{{"tierSize":{TIER}}}}}"#
        ),
    );
    if vitest {
        settings(&t, 1);
    }
    let body = format!("import {{test}} from '{from}';test('x',()=>{{}});");
    t.write("core.mjs", "export default 1;");
    t.write("core.test.mjs", &format!("import './core.mjs';{body}"));
    t.write("own.test.mjs", &format!("import './core.mjs';{body}"));
    t.write("none.test.mjs", &body);
    for n in 0..TESTS {
        t.write(&format!("m{n:02}.mjs"), "import './core.mjs';");
        t.write(&test(n), &format!("import './m{n:02}.mjs';{body}"));
    }
    t
}
fn settings(t: &Scratch, version: u32) {
    t.write(
        "vitest.config.mjs",
        &format!(
            "export default {{test:{{include:['**/*.test.mjs'],name:'v',env:{{V:'{version}'}}}}}};"
        ),
    );
}

pub(super) struct Bed {
    pub(super) e: WorktreeEngine,
    /// Hours pass here when only a wait is left.
    ahead: u64,
    seen: BTreeSet<RunId>,
    pub(super) tiers: Vec<(Kind, Vec<String>)>,
    /// Each result that was told, in order.
    pub(super) told: Vec<FileOutcome>,
    /// Files that an edit moved. None is current before its run is told.
    pub(super) due: BTreeSet<String>,
}
impl Bed {
    pub(super) fn start(t: &Scratch, seed: Seed) -> Self {
        let mut reg = t.reg();
        reg.incarnation = format!("at-{}", seed.revision);
        Self {
            e: WorktreeEngine::start(reg, seed, 0).unwrap(),
            ahead: 0,
            seen: BTreeSet::new(),
            tiers: vec![],
            told: vec![],
            due: BTreeSet::new(),
        }
    }
    pub(super) fn step(&mut self) {
        for file in pump(&mut self.e, now() + self.ahead)
            .into_iter()
            .flat_map(|r| r.files)
        {
            self.due.remove(&file.file.path);
            self.told.push(file);
        }
        let s = self.e.status();
        let current = |f: &&FileStatus| f.current && self.due.contains(&f.file.path);
        assert!(!s.ready || !s.files.iter().any(|f| current(&f)), "{s:?}");
        assert!(s.problem.is_none(), "{s:?}");
        for tier in self.e.active_tiers() {
            if self.seen.insert(tier.id) {
                let mine = |f: &&FileStatus| f.phase == Some(Phase::Running(tier.id));
                let files = s.files.iter().filter(mine);
                let files = files.map(|f| f.file.path.clone()).collect();
                // The rest of very many importers is an edit's work (032-907).
                let kind = if tier.many { Kind::Edit } else { tier.kind };
                self.tiers.push((kind, files));
            }
        }
    }
    #[track_caller]
    pub(super) fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            self.step();
            let late = start.elapsed() > Duration::from_secs(20);
            assert!(!late, "{:?}, {:?}", self.tiers, self.e.status());
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    /// Until every file that waits has run. Says how long they waited.
    #[track_caller]
    pub(super) fn rest(&mut self) -> u64 {
        let mut waited = 0;
        loop {
            let mut idle = 0;
            self.until(|b| {
                let s = b.e.status();
                idle = if s.ready && !s.running { idle + 1 } else { 0 };
                idle > 50
            });
            let s = self.e.status();
            if !s.files.iter().any(|f| f.phase == Some(Phase::Queued)) {
                return waited;
            }
            self.ahead += 10_000;
            waited += 10_000;
            assert!(waited < 200_000, "{s:?}");
        }
    }
    /// Makes the edit at this moment. It moves at least the files `due`.
    pub(super) fn edited(
        self,
        t: &Scratch,
        when: When,
        due: BTreeSet<String>,
        edit: impl Fn(),
    ) -> (Self, u64) {
        let mut b = self;
        if when != When::Up {
            let seed = b.stop();
            if when == When::Down {
                edit();
            }
            b = Bed::start(t, seed);
        }
        if when == When::Listing {
            b.until(|b| b.e.ledger().head().is_some());
            assert!(!b.e.status().ready);
        }
        b.tiers.clear();
        b.told.clear();
        if when != When::Down {
            edit();
            b.e.reconcile();
            b.step();
        }
        b.due = due;
        b.until(|b| b.e.status().ready && !b.tiers.is_empty());
        let waited = b.rest();
        (b, waited)
    }
    /// What the next daemon finds in the store.
    pub(super) fn stop(self) -> Seed {
        stored(self.e)
    }
    /// The files of the edit's own runs, and the largest run of each kind.
    pub(super) fn kinds(&self) -> (BTreeSet<&str>, BTreeMap<String, usize>) {
        let edits = self.tiers.iter().filter(|t| t.0 == Kind::Edit);
        let edits = edits.flat_map(|t| t.1.iter().map(String::as_str)).collect();
        let mut sizes = BTreeMap::new();
        for (kind, files) in &self.tiers {
            let size = sizes.entry(format!("{kind:?}")).or_default();
            *size = files.len().max(*size);
        }
        (edits, sizes)
    }
    pub(super) fn ran(&self) -> BTreeSet<&str> {
        let all = self.tiers.iter().flat_map(|t| &t.1);
        all.map(String::as_str).collect()
    }
}

/// What the store has of this engine for the next one.
pub(super) fn stored(e: WorktreeEngine) -> Seed {
    let ledger = e.ledger();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    let mut rows: Vec<_> = ledger.present().map(row).collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let known = e.status().files.into_iter();
    let known = known.filter_map(|f| Some((f.file, f.known?))).collect();
    let seed = Seed {
        revision: ledger.number(),
        rows,
        known,
        ..Seed::default()
    };
    e.shutdown().unwrap();
    seed
}

/// Makes the edit at this moment, and lets everything run that it moved.
pub(super) fn edited(t: &Scratch, when: When, edit: impl Fn()) -> (Bed, u64) {
    let mut b = Bed::start(t, Seed::default());
    b.until(|b| b.e.status().ready);
    assert_eq!(b.tiers, []);
    b.edited(t, when, BTreeSet::new(), edit)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_first_list_cuts_an_edit_as_every_other_one() {
    for vitest in [true, false] {
        for when in [When::Up, When::Listing, When::Down] {
            let label = format!("vitest {vitest}, {when:?}");
            let t = repo(&format!("cut-{vitest}-{when:?}").to_lowercase(), vitest);
            let (b, waited) = edited(&t, when, || t.write("core.mjs", "export default 2;"));
            let (edits, sizes) = b.kinds();
            // The namesake, then the shortest others, whoever loads it first.
            let own = ["core.test.mjs", "own.test.mjs", "t00.test.mjs"];
            // Vitest's second run has a free place, and the next one gets it.
            let filled = vitest.then_some("t01.test.mjs");
            let first = own.into_iter().chain(filled).collect();
            assert_eq!(edits, first, "{label}: {:?}", b.tiers);
            assert!(b.tiers[0].1.iter().any(|f| f == own[0]), "{:?}", b.tiers);
            // All the others run too, together where the runner can.
            let together = if vitest { TESTS - 2 } else { 1 };
            assert_eq!(sizes["Backlog"], together, "{label}: {:?}", b.tiers);
            assert_eq!(b.ran().len(), TESTS + 2, "{label}");
            // Nobody edits now what changed before the start.
            let at_once = when == When::Down || !vitest;
            assert_eq!(waited == 0, at_once, "{label}: {waited}");
            b.stop();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn new_settings_of_a_runner_run_everything_in_the_background() {
    for when in [When::Up, When::Listing, When::Down] {
        let t = repo(&format!("settings-{when:?}").to_lowercase(), true);
        let (b, waited) = edited(&t, when, || settings(&t, 2));
        assert_eq!(waited, 0, "{when:?}");
        let all = b.ran().len();
        assert_eq!(
            (b.tiers.len(), all),
            (1, TESTS + 3),
            "{when:?}: {:?}",
            b.tiers
        );
        assert_eq!(b.tiers[0].0, Kind::Backlog, "{when:?}");
        b.stop();
    }
}

/// A test that loads the settings itself has them as code, and a test that is
/// edited with them is edited.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_of_the_settings_stays_an_edits_work() {
    for when in [When::Up, When::Down] {
        let t = repo(&format!("both-{when:?}").to_lowercase(), true);
        let body = "import {test} from 'vitest';test('x',()=>{});";
        t.write(&test(3), &format!("import './vitest.config.mjs';{body}"));
        let (b, _) = edited(&t, when, || {
            settings(&t, 2);
            t.write(&test(5), &format!("import './m05.mjs';{body}\n"));
        });
        let (edits, sizes) = b.kinds();
        let own = [test(3), test(5)];
        assert_eq!(edits, own.iter().map(String::as_str).collect(), "{when:?}");
        assert_eq!(b.ran().len(), TESTS + 3, "{when:?}");
        assert_eq!(sizes["Backlog"], TESTS + 1, "{when:?}");
        b.stop();
    }
}

/// What waits in the background when squeal.config.json changes goes on there,
/// but for a file that somebody waits for.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn new_settings_of_squeal_make_no_edit_of_what_waits() {
    let t = repo("reload", true);
    let mut b = Bed::start(&t, Seed::default());
    b.until(|b| b.e.status().ready);
    t.write("core.mjs", "export default 2;");
    b.e.reconcile();
    b.until(|b| b.tiers.len() == 2 && !b.e.status().running);
    let text = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    let more = text.replacen('{', "{\"complexity\":{\"enabled\":false},", 1);
    t.write("squeal.config.json", &more);
    let files = b.e.status().files.into_iter().map(|f| f.file);
    let asked: Vec<_> = files.filter(|f| f.path == test(20)).collect();
    b.e.request(&asked, u64::MAX).unwrap();
    b.e.reconcile();
    b.step();
    b.until(|b| b.e.status().ready);
    b.rest();
    assert!(b.tiers[2].1.contains(&test(20)), "{:?}", b.tiers);
    let (edits, sizes) = b.kinds();
    assert_eq!(
        (edits.len(), sizes["Backlog"]),
        (4 + TIER, TESTS - 2 - TIER),
        "{:?}",
        b.tiers
    );
    b.stop();
}
