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
    /// What a hook or a wait is told now (beta.267, second reviewer).
    fn asks(&mut self, at: usize, when: &str) {
        self.cold = None;
        for named in [true, false] {
            let kind = if named { "named" } else { "whole" };
            let (part, files) = match self.trees[at].ask(named) {
                Ok(said) => said,
                Err(why) => {
                    self.count(format!("look {kind} {why}"));
                    continue;
                }
            };
            self.count(format!("look {kind} {}", if part { "answered by a part" } else { "answered" }));
            let (cold, truth) = (self.cold(at), world::truth(&self.root(at)));
            for (file, key, pass) in &files {
                if cold.get(file) != Some(key) || truth.get(file) != Some(pass) {
                    let what = format!("WRONG LOOK {kind} {file}: pass={pass}, the files give {:?}, old key {}", truth.get(file), cold.get(file) != Some(key));
                    self.found(&what, when);
                }
            }
            *self.counts.entry("looks compared".into()).or_default() += files.len();
        }
    }

    fn step(&mut self, step: &Step, r: &mut Random) {
        let at = r.below(self.trees.len());
        // Sometimes in the middle of what the last step began.
        for _ in 0..r.below(8) {
            self.trees[at].turn();
        }
        self.asks(at, "before the step");
        self.session(1-at);
        self.news("after sibling prompt and stop");
        self.now = step.name;
        eprintln!("order {} step {}",(self.seed-1)%4,step.name);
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
        self.asks(at, "right after the step");
        for _ in 0..r.below(4) {
            self.trees[at].turn();
        }
        self.asks(at, "some turns after the step");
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
        if r.below(4) < number("UNSETTLED", 1) {
            for _ in 0..3 {
                self.trees[at].turn();
                self.asks(at, "while it goes on");
            }
            return self.count("left unsettled");
        }
        self.settle(at);
        self.asks(at, "after settling");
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
    for tick in 0..count {
        if tick == 6 && h.machine.is_some() {
            let home=h.machine.as_ref().unwrap().home.path().to_owned();
            for (ix,msg) in ["Connection reset by peer", "Connection refused"].iter().enumerate() {
                fs::write(home.join("cut"),format!("{msg}\n")).unwrap();
                let at=ix;
                h.trees[at].restart(&h.repo,&format!("out{ix}"),true);
                h.known.restarted.insert(at);
                world::put(&h.root(at),"src/m0.mjs",&format!("export default 3; // cut{ix}\n"));
                h.trees[at].look();
                let stop=Instant::now()+Duration::from_secs(8);
                while !fs::read_to_string(home.join("got")).unwrap_or_default().contains(msg) && Instant::now()<stop {h.trees[at].turn()}
                for _ in 0..60 {h.trees[at].turn()}
                eprintln!("CUT {msg} observed {:?}",fs::read_to_string(home.join("got")));
                fs::rename(home.join("cut"),home.join("past")).unwrap();
                h.cold=None;
                h.check(at,DIRECTLY,false);
                h.trees[at].restart(&h.repo,&format!("back{ix}"),false);
                h.trees[at].look();
                eprintln!("BACK {msg} settled {}",h.settle(at));
            }
        }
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
