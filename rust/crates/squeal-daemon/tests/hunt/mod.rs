//! One random hunt for all reviews (032-1212). README.md here says how to use
//! it. Real engines and real Vitest runs over two worktrees of one store.
//! Directly after each step, and again when all is settled:
//! - what the store calls current has the key that a cold engine makes from
//!   the same disk, and the verdict that the files give;
//! - what this process keeps of the store is what the store has.
use crate::{
    consumers::{self, Pin},
    hunt_engine::journal::Repo,
    random::Random,
    test_news,
    writer::{self, Completion, Job, Priority},
};
use known::{Known, SHADOW};
use life::Life;
use machine::Machine;
use rusqlite::Transaction;
use squeal_hooks::{
    Harness, Origin,
    news::{State, TempRoots},
};
use squeal_store::StoreKind;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};
use steps::{STEPS, Step};

mod beside;
mod disturb;
mod extra;
mod groups;
mod known;
mod life;
mod lists;
mod machine;
mod steps;
mod walks;
mod world;

type Keys = BTreeMap<String, String>;
type Observed = Vec<(String, String)>;

const DIRECTLY: &str = "directly after the step";
const UNREAD: &str = "no read";

/// The keys that a cold engine made, for one disk and one list of reads.
struct Cold {
    at: usize,
    step: usize,
    observed: Observed,
    keys: Keys,
}

pub struct Hunt {
    seed: u64,
    repo: Repo,
    machine: Option<Rc<Machine>>,
    trees: Vec<Life>,
    /// Commits that a checkout can go to.
    heads: Vec<String>,
    agents: Vec<Pin>,
    names: usize,
    /// The step that runs, or was the last one.
    now: &'static str,
    log: Vec<String>,
    cold: Option<Cold>,
    known: Known,
    counts: BTreeMap<String, usize>,
}

impl Hunt {
    fn new(seed: u64) -> Self {
        let repo = Repo::init(world::create);
        let peer = repo.linked();
        world::ignored(&peer);
        let mut h = Self {
            seed,
            machine: machine::asked().then(|| Rc::new(Machine::new())),
            trees: vec![],
            heads: vec![],
            agents: vec![],
            names: 0,
            now: "",
            log: vec![],
            cold: None,
            known: Known::default(),
            counts: BTreeMap::new(),
            repo,
        };
        for (i, root) in [h.repo.root.clone(), peer].iter().enumerate() {
            h.trees.push(Life::new(
                &h.repo,
                root,
                &format!("start{i}"),
                h.machine.clone(),
            ));
            let files = world::truth(root).len();
            assert!(h.trees[i].settle(files), "HUNT no start");
            let pin = h.agent(&h.trees[i].id);
            h.agents.push(pin);
        }
        for at in 0..h.trees.len() {
            assert_eq!(world::plain(&h.root(at)), world::truth(&h.root(at)));
            h.check(at, "at the start", true);
        }
        h
    }

    /// A session, for the news that it would get.
    fn agent(&self, id: &str) -> Pin {
        let of = id.to_owned();
        let job = Job::new(id.to_owned(), Priority::Edit, move |tx| {
            let key = consumers::Key::new(&of, "s", "main")?;
            let facts = consumers::Facts::new(100, Harness::ClaudeCode);
            let origin = Origin::Start { source: None };
            Ok(consumers::open(tx, &key, &origin, &facts)?.consumer)
        });
        let Ok(mut ticket) = self.repo.writer.submit(job) else {
            panic!("no session")
        };
        loop {
            match ticket.poll() {
                Some(Completion::Committed(pin)) => return pin,
                Some(_) => panic!("no session"),
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    pub fn root(&self, at: usize) -> PathBuf {
        self.trees[at].root.clone()
    }

    /// A number that nothing else in this hunt has.
    pub fn fresh(&mut self) -> usize {
        self.names += 1;
        self.names
    }

    pub fn count(&mut self, what: impl Into<String>) {
        *self.counts.entry(what.into()).or_default() += 1;
    }

    fn found(&self, what: &str, when: &str) -> ! {
        let from = self.log.len().saturating_sub(8);
        panic!(
            "HUNT FOUND {what}, {when}. HUNT_SEED={} last steps: {:#?}",
            self.seed,
            &self.log[from..]
        )
    }

    /// What a reader with this process's cache says, against one without it.
    pub fn news(&self, when: &str) {
        for (tree, pin) in self.trees.iter().zip(&self.agents) {
            // Not `Repo::read`, which goes past the cache.
            let read = |tx: &Transaction<'_>| Ok(told(tx, pin));
            let cached = writer::snapshot(&self.repo.scratch, StoreKind::Main, read).unwrap();
            let mut db = self.repo.fault_db();
            squeal_store::withdrawn::hide(&db, false).unwrap();
            let tx = db.transaction().unwrap();
            let fresh = told(&tx, pin);
            if let Some(error) = [&cached, &fresh].iter().find(|t| t.starts_with(UNREAD)) {
                self.found(
                    &format!("NO NEWS in {}: {error}", tree.root.display()),
                    when,
                );
            }
            if cached != fresh {
                let what = format!(
                    "OLD NEWS in {}\ncached {cached}\nin the store {fresh}",
                    tree.root.display()
                );
                self.found(&what, when);
            }
        }
    }

    /// Reads that runs reported. A key depends on them beside the disk.
    fn observed(&self) -> Observed {
        self.repo.read(|tx| {
            tx.prepare(
                "SELECT key,CAST(value AS TEXT) FROM meta WHERE key LIKE 'observed%'
                 OR key LIKE 'globListings%' OR key LIKE 'dev.inventory.recursive.%' ORDER BY key",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
        })
    }

    /// The keys of a new engine with an empty store, on a copy of this disk.
    fn cold(&mut self, at: usize) -> Keys {
        let (step, observed) = (self.log.len(), self.observed());
        let known = |c: &&Cold| c.at == at && c.step == step && c.observed == observed;
        if let Some(cold) = self.cold.as_ref().filter(known) {
            return cold.keys.clone();
        }
        let keys = self.make(&self.root(at), &observed);
        self.cold = Some(Cold {
            at,
            step,
            observed,
            keys: keys.clone(),
        });
        keys
    }

    fn make(&mut self, root: &Path, observed: &Observed) -> Keys {
        let copy = Repo::init(|to| copy(root, to));
        for row in observed {
            let sql = "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)";
            copy.fault_db().execute(sql, (&row.0, &row.1)).unwrap();
        }
        let mut life = Life::new(&copy, &copy.root, "cold", self.machine.clone());
        life.hold();
        let end = Instant::now() + Duration::from_secs(60);
        while !life.engine().control().ready || life.engine().pending().is_some() {
            assert!(
                Instant::now() < end,
                "HUNT cold engine: {:?}",
                life.engine().status()
            );
            life.turn();
        }
        let files = life.engine().status().files.into_iter();
        let keys: Keys = files.map(|f| (f.file.path, f.key)).collect();
        life.end();
        copy.close().unwrap();
        self.count("cold engines");
        keys
    }

    /// `whole`: every test has to have an answer.
    fn check(&mut self, at: usize, when: &str, whole: bool) {
        let direct = when == DIRECTLY && self.now == SHADOW;
        let engine = self.trees[at].engine();
        if engine.unconfirmed() > 0 {
            // It still asks its runner whether the lists that it took over are
            // right, and who waits for a test waits for that too (032-1082).
            return self.count("checks before all lists were confirmed");
        }
        if engine.control().ready && !engine.partial_inventory() && self.known.restarted.remove(&at)
        {
            self.known.shadowed.remove(&at);
        }
        self.news(when);
        let id = self.trees[at].id.clone();
        let (unlooked, keys, says) = self.repo.read(|tx| {
            let mark = squeal_store::repos::unlooked_meta_key(&id);
            let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key=?)";
            let unlooked: bool = tx.query_row(sql, [&mark], |r| r.get(0))?;
            let sql = "SELECT path,key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL";
            let keys = tx
                .prepare(sql)?
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Keys>>()?;
            let says = tx
                .prepare(
                    "SELECT c.test_path,min(s.outcome='pass') FROM known_states s
                     JOIN checks c ON c.id=s.check_id
                     WHERE s.worktree_id=? AND s.validity='current' GROUP BY c.test_path",
                )?
                .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<BTreeMap<String, bool>>>()?;
            Ok((unlooked, keys, says))
        });
        if unlooked {
            // The store says itself that this daemon has not looked yet, and
            // readers then call nothing current (032-1051).
            return self.count("checks before the first look");
        }
        let (cold, truth) = (self.cold(at), world::truth(&self.root(at)));
        let (mut expected, mut excused) = (truth.clone(), 0);
        for (file, pass) in &says {
            let Some(key) = keys.get(file) else {
                self.found(&format!("CURRENT WITHOUT A KEY {file}"), when)
            };
            let right = truth.get(file);
            let old = cold.get(file) != Some(key);
            if (old || right != Some(pass))
                && !direct
                && self.is_row_1208(at, file, key, old, *pass)
            {
                self.count("ROW 032-1208 seen");
                expected.insert(file.clone(), *pass);
                excused += 1;
                continue;
            }
            if old {
                self.heal(at, file, key, cold.get(file), when);
                let what = format!("OLD KEY {file}: says pass={pass}, the files give {right:?}");
                self.found(&what, when);
            }
            if right != Some(pass) {
                let what = format!("WRONG RESULT {file}: says pass={pass}, not {right:?}");
                self.found(&what, when);
            }
        }
        if whole && says != expected {
            self.found(&format!("NO ANSWER: {says:?} of {expected:?}"), when);
        }
        *self.counts.entry("results compared".into()).or_default() += says.len() - excused;
    }

    /// PROBE: how long the old key stays, and what is saved under it.
    fn heal(&mut self, at: usize, file: &str, old: &str, want: Option<&String>, when: &str) {
        let (id, begin) = (self.trees[at].id.clone(), Instant::now());
        let truth = world::truth(&self.root(at)).get(file).copied();
        println!("HEAL {file} {when}: old {old}, right {want:?}, files give {truth:?}");
        let mut last = String::new();
        let mut healed = None;
        while begin.elapsed() < Duration::from_secs(100) {
            let now = self.repo.read(|tx| {
                let key: Option<String> = tx
                    .query_row(
                        "SELECT key FROM test_file_keys WHERE worktree_id=? AND path=?",
                        [&id, file],
                        |r| r.get(0),
                    )
                    .unwrap_or(None);
                let states: String = tx
                    .prepare(
                        "SELECT s.validity||' '||coalesce(s.outcome,'-') FROM known_states s
                         JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.test_path=?",
                    )?
                    .query_map([&id, file], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .join(",");
                let saved: String = tx
                    .prepare(
                        "SELECT r.key||' '||r.outcome||' at '||r.recorded_at FROM results r
                         JOIN checks c ON c.id=r.check_id WHERE c.test_path=? AND r.key IN (?,?)",
                    )?
                    .query_map([file, old, want.map_or("", |w| w)], |r| {
                        r.get::<_, String>(0)
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .join(", ");
                Ok((key, states, saved))
            });
            let text = format!("key {:?}, {}, saved [{}]", now.0, now.1, now.2);
            if text != last {
                println!("HEAL {} ms: {text}", begin.elapsed().as_millis());
                last = text;
            }
            let right = now.0.as_ref() == want && now.1.starts_with("current");
            if right && healed.is_none() {
                healed = Some(begin.elapsed());
            }
            if healed.is_some_and(|h| begin.elapsed() > h + Duration::from_secs(3)) {
                break;
            }
            self.trees[at].turn();
        }
        println!("HEALED {file} after {healed:?}");
    }

    /// Does the store say that nothing of this worktree is proven (032-1256)?
    fn withdrawn(&self, at: usize) -> bool {
        let key = format!("{}{}", squeal_store::withdrawn::KEY, self.trees[at].id);
        let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key=?)";
        self.repo.read(|tx| tx.query_row(sql, [&key], |r| r.get(0)))
    }

    fn settle(&mut self, at: usize) -> bool {
        let files = world::truth(&self.root(at)).len();
        let whole = self.trees[at].settle(files);
        self.count(if whole { "settled" } else { "not settled" });
        self.check(at, "after settling", whole);
        whole
    }

    fn step(&mut self, step: &Step, r: &mut Random) {
        let at = r.below(self.trees.len());
        // Sometimes in the middle of what the last step began.
        for _ in 0..r.below(8) {
            self.trees[at].turn();
        }
        self.now = step.name;
        let told = beside::asked() && beside::TOLD.contains(&step.name);
        let writer = told.then(|| self.write_beside(at, r));
        let did = (step.run)(self, at, r);
        let nothing = did.starts_with(steps::NOTHING);
        self.count(if nothing {
            "steps that did nothing"
        } else {
            "steps done"
        });
        self.count(format!(
            "{} {}",
            if nothing { "skipped" } else { "step" },
            step.name
        ));
        self.log
            .push(format!("{} in worktree {at}: {did}", step.name));
        eprintln!("seed {} {}", self.seed, self.log.last().unwrap());
        if let Some(writer) = writer {
            self.compare_told(at, writer, r);
        }
        for _ in 0..r.below(4) {
            self.trees[at].turn();
        }
        if disturb::asked() && disturb::STEPS.contains(&step.name) {
            self.disturb(at);
        }
        let narrow = self.trees[at].look();
        self.count(format!(
            "{} {}",
            if narrow.is_some() { "narrow" } else { "whole" },
            step.name
        ));
        self.check(at, DIRECTLY, false);
        // Reads up to the listing that ends a withdrawal of all, or not so far.
        let mut turns = r.of(&[0, 20, 5000, 5000]);
        while turns > 0 && self.withdrawn(at) {
            self.check(at, DIRECTLY, false);
            self.count("checks before a listing");
            self.trees[at].turn();
            turns -= 1;
        }
        if r.below(4) == 0 {
            return self.count("left unsettled");
        }
        self.settle(at);
        // The other one hears of what the runs read, or of another list.
        let other = 1 - at;
        for _ in 0..5 {
            self.trees[other].turn();
        }
        self.check(other, "in the other worktree", false);
    }
}

fn told(tx: &Transaction<'_>, pin: &Pin) -> String {
    let read = match test_news::read(tx, pin, 200, None) {
        Ok(read) => read,
        Err(e) => return format!("{UNREAD}: {e}"),
    };
    let roots = TempRoots::new::<&str>(&[]);
    let now = read.snapshot(&roots);
    let mut text = format!("revision {}\n", now.revision);
    for s in now.states {
        let State {
            check,
            seen,
            validity,
            born,
            ..
        } = s;
        writeln!(text, "{check:?} {seen:?} {validity:?} {born:?}").unwrap();
    }
    text
}

fn copy(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().unwrap() != ".git" {
            let done = Command::new("cp").arg("-a").arg(&path).arg(to).status();
            assert!(done.unwrap().success());
        }
    }
}

fn number(name: &str, or: usize) -> usize {
    std::env::var(name).map_or(or, |v| v.parse().expect(name))
}

/// Each step once in some order, then by weight. `HUNT_ONLY` names the steps.
#[test]
#[ignore = "random-hunt.yml runs it; it needs pnpm install"]
fn random_steps() {
    let only = std::env::var("HUNT_ONLY").unwrap_or_default();
    let shadow = std::env::var("HUNT_SHADOW").is_ok_and(|v| v == "1");
    let named = |s: &&Step| match only.as_str() {
        "" => shadow || s.name != SHADOW,
        only => only.split(',').any(|n| n == s.name),
    };
    let all = STEPS.iter().chain(extra::STEPS);
    let all = all.chain(groups::asked().then_some(groups::STEP));
    let all = all.chain(lists::asked().then_some(lists::STEP));
    let steps: Vec<&Step> = all.filter(named).collect();
    assert!(!steps.is_empty(), "no step is named {only}");
    let seed = number("HUNT_SEED", 1) as u64;
    let mut r = Random::seeded(seed);
    let mut h = Hunt::new(seed);
    if disturb::asked() {
        h.disturb(0);
        h.check(0, "after the first writer", false);
    }
    let mut first = steps.clone();
    let bag: Vec<&Step> = steps
        .iter()
        .flat_map(|s| std::iter::repeat_n(*s, s.weight))
        .collect();
    let count = number("HUNT_STEPS", 2 * steps.len());
    for _ in 0..count {
        let step = match first.len() {
            0 => r.of(&bag),
            n => first.swap_remove(r.below(n)),
        };
        h.step(step, &mut r);
    }
    for at in 0..h.trees.len() {
        h.trees[at].look();
        if !h.settle(at) {
            h.found("NO ANSWER for some tests", "at the end");
        }
        let root = h.root(at);
        assert_eq!(world::plain(&root), world::truth(&root), "HUNT's own idea");
    }
    if groups::asked() {
        let (all, shared) = groups::processes();
        h.counts.insert("processes of named checks".into(), all);
        h.counts
            .insert("of them with more than a batch".into(), shared);
    }
    let settled = |what: &str| h.counts.get(what).copied().unwrap_or(0);
    assert!(
        !lists::asked() || lists::were_shared(&h.repo),
        "HUNT shared no list"
    );
    eprintln!("HUNT CLEAN seed {seed}, {count} steps: {:#?}", h.counts);
    assert!(
        settled("settled") > settled("not settled"),
        "HUNT compared too little"
    );
    h.trees.into_iter().for_each(Life::end);
}
