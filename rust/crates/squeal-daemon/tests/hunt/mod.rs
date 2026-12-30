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

mod extra;
mod known;
mod life;
mod machine;
mod steps;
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
            let key = consumers::Key::new(&of, &of, "main")?;
            let facts = consumers::Facts::new(100, Harness::ClaudeCode);
            let origin = Origin::Start { source: None };
            Ok(consumers::open(tx, &key, &origin, &facts)?.consumer)
        });
        let Ok(mut ticket) = self.repo.writer.submit(job.declared(crate::writer::Effect::no_result)) else {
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

    fn count(&mut self, what: impl Into<String>) {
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

    fn settle(&mut self, at: usize) -> bool {
        let files = world::truth(&self.root(at)).len();
        let whole = self.trees[at].settle(files);
        self.count(if whole { "settled" } else { "not settled" });
        self.check(at, "after settling", whole);
        whole
    }

    fn session(&mut self, at: usize) {
        use crate::{receipts::{Authority,Route},settlement::{Held,Action,Bundle},lifecycle};
        use squeal_hooks::{Hook, Lifecycle, stop::Idle};
        let c = self.agents[at].clone();
        let root = self.root(at);
        let book = Authority::<Held, ()>::new(Route{server:"a".repeat(32),registration:"b".repeat(32),root:root.to_str().unwrap().into()},&self.repo.writers);
        let end = || Instant::now()+Duration::from_secs(10);
        let mut pin = book.enroll(Hook{harness:Harness::ClaudeCode,session:self.trees[at].id.as_str().into(),agent:"main".into(),action:c.generation().clone()}).unwrap();
        for action in [Action::Prompt,Action::End{idle:Idle::default(),at_revision:None}]{
            pin=book.immediate(&pin,&c,action,end(),|_| Ok(true)).unwrap();
        }
        let bundle=self.repo.read(|tx| Bundle::new(&c).heard(tx,true));
        let vote=book.offer(book.reserve(&pin,end()).unwrap(),bundle).unwrap();
        book.verdict(&pin,&vote,true,105,end()).unwrap().unwrap();
        let owner=lifecycle::Owner::new(&self.repo.scratch,&self.repo.writers,crate::context::forget);
        let hook=Hook{harness:Harness::ClaudeCode,session:self.trees[at].id.as_str().into(),agent:"main".into(),action:Lifecycle::EndSession{generation:Some(c.generation().clone())}};
        assert_eq!(owner.end(&root,&hook,110,&mut lifecycle::Offline,end()).unwrap().len(),1);
        self.agents[at]=self.agent(&self.trees[at].id);
        self.count("peer session cycles");
    }
    fn step(&mut self, step: &Step, r: &mut Random) {
        let at = r.below(self.trees.len());
        // Sometimes in the middle of what the last step began.
        for _ in 0..r.below(8) {
            self.trees[at].turn();
        }
        self.session(1-at);
        self.news("after sibling prompt and stop");
        self.now = step.name;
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
        for _ in 0..r.below(4) {
            self.trees[at].turn();
        }
        let narrow = self.trees[at].look();
        self.count(format!(
            "{} {}",
            if narrow.is_some() { "narrow" } else { "whole" },
            step.name
        ));
        self.check(at, DIRECTLY, false);
        if r.below(4) < number("UNSETTLED", 1) {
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
    let steps: Vec<&Step> = STEPS.iter().chain(extra::STEPS).filter(named).collect();
    assert!(!steps.is_empty(), "no step is named {only}");
    let seed = number("HUNT_SEED", 1) as u64;
    let mut r = Random::seeded(seed);
    let mut h = Hunt::new(seed);
    let mut first = steps.clone();
    let mut order = Random::seeded(10_000 + (seed - 1) % 4);
    let bag: Vec<&Step> = steps
        .iter()
        .flat_map(|s| std::iter::repeat_n(*s, s.weight))
        .collect();
    let count = number("HUNT_STEPS", 2 * steps.len());
    for _ in 0..count {
        let step = match first.len() {
            0 => r.of(&bag),
            n => first.swap_remove(order.below(n)),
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
    let settled = |what: &str| h.counts.get(what).copied().unwrap_or(0);
    eprintln!("HUNT CLEAN seed {seed}, {count} steps: {:#?}", h.counts);
    assert!(
        settled("settled") > settled("not settled"),
        "HUNT compared too little"
    );
    h.trees.into_iter().for_each(Life::end);
}

use crate::{inventory::Delta, writer::Effect};
use squeal_json::{array, object};

impl Hunt {
    fn holds(&self, at: usize) -> bool {
        let id = self.trees[at].id.clone();
        let job = Job::journal(id, Priority::Ledger, |_, yes| Ok((yes, Effect::Unchanged)));
        let Ok(mut ticket) = self.repo.writer.submit(job) else { panic!("no writer") };
        loop {
            match ticket.poll() {
                Some(Completion::Committed(yes)) => return yes,
                Some(_) => panic!("no answer"),
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
    }
    fn say(&mut self, what: String) {
        eprintln!("CASE {what}");
        self.log.push(what);
        self.now = "case";
    }
    fn set(&mut self, at: usize, module: usize, value: usize) {
        let note = self.fresh();
        self.say(format!("tree {at}: m{module}={value} // {note}"));
        world::put(&self.root(at), &format!("src/m{module}.mjs"), &format!("export default {value}; // {note}\n"));
    }
    fn kind(&mut self, name: &str, at: usize, r: &mut Random) {
        let step = STEPS.iter().find(|s| s.name == name).unwrap();
        let did = (step.run)(self, at, r);
        self.say(format!("tree {at}: {name} {did}"));
    }
    fn turns(&mut self, at: usize, n: usize) {
        for _ in 0..n { self.trees[at].turn(); }
    }
    /// Look, compare, settle, compare, and plain Vitest.
    fn judge(&mut self, at: usize) -> Option<usize> {
        let narrow = self.trees[at].look();
        self.check(at, DIRECTLY, false);
        assert!(self.settle(at), "NOT SETTLED {:?}", self.log);
        let root = self.root(at);
        assert_eq!(world::plain(&root), world::truth(&root));
        narrow
    }
    fn one(&self, sql: &str, id: &str) -> i64 {
        self.repo.fault_db().query_row(sql, [id], |r| r.get::<_, i64>(0)).unwrap()
    }
    fn done(self, name: &str) {
        eprintln!("CASES CLEAN {name}: {:?}", self.counts);
        self.trees.into_iter().for_each(Life::end);
    }
}

/// 1220: the clean-up of old names, in the start of the other tree and of this one.
#[test]
#[ignore]
fn case_names() {
    for of in [1, 0] {
        let mut h = Hunt::new(102);
        let project: String = h.repo.fault_db().query_row("SELECT project FROM test_file_keys WHERE path='p1.test.mjs' LIMIT 1", [], |r| r.get(0)).unwrap();
        let paths: Vec<_> = (0..300).map(|i| format!("fix/.tmp/{i:08x}-6a0c-4d53-9c1e-2f3f5a7d8e90/f")).collect();
        let rows = array![object! {"testFile" => object! {"project" => project.as_str(), "path" => "p1.test.mjs"}, "paths" => paths}];
        let delta = Delta::new(Some(&object! {"observed" => rows}), vec![]).unwrap();
        crate::journal::plant(&h.repo.writer, &h.trees[1].id, delta).unwrap();
        let planted = h.one("SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND path='p1.test.mjs' AND key IS NULL", &h.trees[0].id);
        eprintln!("RESULT names of={of} planted, p1 of tree 0 without a key={planted}");
        h.set(0, 2, 4);
        // Keys with the old names, and the results to them. A new engine lets go of
        // the names at its start, so it is no measure before the clean-up.
        let with = |h: &Hunt| h.repo.fault_db().query_row("SELECT key FROM test_file_keys WHERE worktree_id=? AND path='p1.test.mjs'", [&h.trees[0].id], |r| r.get::<_, Option<String>>(0)).unwrap();
        h.trees[0].look();
        let files = world::truth(&h.root(0)).len();
        assert!(h.trees[0].settle(files), "NOT SETTLED with the names");
        let named = with(&h);
        let proof = h.holds(0);
        h.say(format!("tree {of} starts again, proof of 0 before {proof}"));
        h.trees[of].restart(&h.repo, "returned", of == 1);
        let after = h.holds(0);
        let id = h.trees[0].id.clone();
        let none = h.one("SELECT count(*) FROM test_file_keys WHERE worktree_id=? AND path='p1.test.mjs' AND key IS NULL", &id);
        eprintln!("RESULT names of={of} key with the names {:?}, after the clean-up {:?}", named, with(&h));
        let mark = h.one("SELECT count(*) FROM meta WHERE key LIKE 'observed.%' AND value LIKE '%p1.test.mjs/made-up:%' AND ?1<>''", &id);
        h.set(0, 0, 3);
        let narrow = h.judge(0);
        eprintln!("RESULT names of={of} proof {proof}->{after} p1-without-key={none} mark={mark} edit narrow={narrow:?}");
        h.set(0, 1, 5);
        let next = h.judge(0);
        eprintln!("RESULT names of={of} next edit, of p1 itself, narrow={next:?}");
        h.judge(1);
        h.done("names");
    }
}

/// 1223: states that another version wrote give way to a stored pass, not to a stored failure.
#[test]
#[ignore]
fn case_states() {
    for of in [1, 0] {
        let mut h = Hunt::new(102);
        for at in [0, 1] { h.set(at, 5, 3); h.judge(at); }
        let id = h.trees[of].id.clone();
        let n = h.repo.fault_db().execute("UPDATE known_states SET observed_at=999999,validity='stale' WHERE worktree_id=? AND check_id IN (SELECT id FROM checks WHERE test_path IN ('p1.test.mjs','p5.test.mjs'))", [&id]).unwrap();
        h.set(0, 2, 4);
        if of == 1 { h.judge(0); }
        let (proof, runs) = (h.holds(0), h.one("SELECT count(*) FROM runs WHERE worktree_id=?", &id));
        h.say(format!("tree {of} starts again"));
        h.trees[of].restart(&h.repo, "returned", of == 1);
        h.judge(of);
        let after = h.holds(0);
        let left = h.one("SELECT count(*) FROM known_states WHERE worktree_id=? AND observed_at=999999", &id);
        let now = h.one("SELECT count(*) FROM runs WHERE worktree_id=?", &id);
        h.set(0, 0, 3);
        let narrow = h.judge(0);
        eprintln!("RESULT states of={of} rows changed={n} left={left} runs {runs}->{now} proof {proof}->{after} edit narrow={narrow:?}");
        h.set(0, 1, 7);
        eprintln!("RESULT states of={of} edit of p1, narrow={:?}", h.judge(0));
        h.judge(1);
        h.done("states");
    }
}

/// 1214: a commit or a checkout while the lists are read again after a new file.
#[test]
#[ignore]
fn case_relist() {
    let mut h = Hunt::new(103);
    let mut r = Random::seeded(259);
    for k in 0..12 {
        h.kind("new-file", 0, &mut r);
        if k % 4 != 3 { h.trees[0].look(); }
        h.turns(0, k);
        let ready = h.trees[0].engine().control().ready;
        h.set(0, k, if k % 2 == 0 { 3 } else { 8 });
        h.kind(if k % 3 == 2 { "checkout" } else { "commit" }, 0, &mut r);
        let narrow = h.judge(0);
        eprintln!("RESULT relist turns={k} ready={ready} narrow={narrow:?}");
    }
    h.done("relist");
}

/// 1219 with 1214: a commit in the other tree beside a prompt, a Stop and an edit here.
#[test]
#[ignore]
fn case_sibling() {
    let mut h = Hunt::new(104);
    let mut r = Random::seeded(1259);
    for k in 0..12 {
        h.set(1, k, if k % 2 == 0 { 3 } else { 6 });
        h.kind("commit", 1, &mut r);
        let head = h.heads.last().unwrap().clone();
        h.turns(1, k % 5);
        let before = h.holds(0);
        h.session(0);
        let after = h.holds(0);
        if k % 3 == 0 {
            crate::common::git(&h.root(0), &["checkout", "-qf", &head]);
            h.say("tree 0 takes the commit of tree 1".into());
        }
        h.set(0, (k + 1) % 20, if k % 4 < 2 { 5 } else { 2 });
        if k % 2 == 1 { h.session(1); }
        let narrow = h.judge(0);
        h.session(0);
        h.news("after the edit");
        let other = h.judge(1);
        eprintln!("RESULT sibling k={k} proof {before}->{after} narrow={narrow:?} other={other:?}");
    }
    h.done("sibling");
}

/// Row 1208 beside a commit: it only says what the store answers, for both versions.
#[test]
#[ignore]
fn case_shadow() {
    for with in ["alone", "commit", "commit later", "new file and commit"] {
        let mut h = Hunt::new(105);
        let mut r = Random::seeded(7);
        if with == "new file and commit" { h.kind("new-file", 0, &mut r); h.trees[0].look(); h.turns(0, 3); }
        known::toggle(&h.root(0));
        if with != "alone" && with != "commit later" { h.kind("commit", 0, &mut r); }
        h.trees[0].look();
        if with == "commit later" { h.turns(0, 2); h.kind("commit", 0, &mut r); h.trees[0].look(); }
        let mut said = vec![];
        for again in [false, true] {
            if again { h.trees[0].restart(&h.repo, "again", false); h.trees[0].look(); }
            let files = world::truth(&h.root(0));
            let whole = h.trees[0].settle(files.len());
            let id = h.trees[0].id.clone();
            let pass = h.one("SELECT min(s.outcome='pass') FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.validity='current' AND c.test_path='name.test.mjs'", &id);
            said.push((whole, pass == 1, files["name.test.mjs"]));
        }
        eprintln!("RESULT shadow {with}: (whole, says pass, truth) before and after a restart {said:?}");
        h.done("shadow");
    }
}
