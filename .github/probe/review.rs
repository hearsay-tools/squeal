//! Review probe 032-1199 part 2: random steps beside the real `Work::take`,
//! stopped after each of its transactions. Real engines, node:test, one writer.
use super::*;
use crate::{
    journal::Journal,
    random::Random,
    registration::analysis::ReviewLists,
    results,
    review_engine::journal::{PASS, Repo},
    writer::Effect,
};
use squeal_engine::outcomes::{Check, Known, Outcome};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, mpsc},
    thread::JoinHandle,
};

type Gate = (mpsc::Sender<()>, mpsc::Receiver<()>);
thread_local! { static GATE: RefCell<Option<Gate>> = const { RefCell::new(None) }; }
/// After each committed write of an import.
pub(in crate::registration::shared) fn between() {
    GATE.with_borrow(|g| {
        if let Some((paused, go)) = g {
            let _ = paused.send(());
            let _ = go.recv();
        }
    });
}

const TESTS: usize = 14;
const MODULES: usize = 5;
const DYNAMIC: usize = 4;
fn code(i: usize, note: usize) -> String {
    let m = i % MODULES;
    if i % 7 == 4 {
        format!("// {note}\nimport test from 'node:test';const n=['d','{}'].join('_');test('works',async()=>{{const v=process.getBuiltinModule('node:module').createRequire(import.meta.url)('./'+n+'.mjs').default;if(v<0)throw Error('red')}});", note % DYNAMIC)
    } else {
        format!("// {note}\nimport test from 'node:test';import v from './m{m}.mjs';test('works',()=>{{if(v<0)throw Error('red')}});")
    }
}
/// What the test at this path does with what is on the disk now.
fn passes(root: &Path, path: &str) -> Option<bool> {
    let text = fs::read_to_string(root.join(path)).ok()?;
    let module = (0..MODULES)
        .map(|m| format!("m{m}.mjs"))
        .find(|m| text.contains(m.as_str()))
        .unwrap_or_else(|| format!("d_{}.mjs", &text.split("['d','").nth(1).unwrap()[..1]));
    let value = fs::read_to_string(root.join(module)).unwrap();
    Some(!value.contains('-'))
}

struct Tree {
    root: PathBuf,
    id: String,
    j: Option<Journal>,
    lists: ReviewLists,
}
struct Import {
    paused: mpsc::Receiver<()>,
    go: mpsc::Sender<()>,
    stop: Arc<AtomicBool>,
    join: JoinHandle<io::Result<()>>,
    waits: bool,
    writes: usize,
}
impl Import {
    /// To the end of the next write. True: the import is over.
    fn next(&mut self) -> bool {
        if std::mem::take(&mut self.waits) {
            let _ = self.go.send(());
        }
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            match self.paused.recv_timeout(Duration::from_millis(5)) {
                Ok(()) => {
                    self.waits = true;
                    self.writes += 1;
                    return false;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return true,
                Err(_) if self.join.is_finished() => return true,
                Err(_) => assert!(Instant::now() < end, "the import hangs"),
            }
        }
    }
}

#[derive(Default)]
struct Stats(BTreeMap<String, usize>);
impl Stats {
    fn add(&mut self, name: &str) {
        *self.0.entry(name.into()).or_default() += 1;
    }
}

struct World {
    repo: Repo,
    donor: Repo,
    trees: Vec<Tree>,
    from: Instant,
    names: usize,
    heads: Vec<String>,
    stats: Stats,
    bad: Vec<String>,
    seed: u64,
    wild: bool,
}

fn out(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("/usr/bin/git")
        .args(args)
        .current_dir(root)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
fn git(root: &Path, args: &[&str]) {
    crate::common::git(root, args);
}

impl World {
    fn new(seed: u64) -> Self {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        assert!(!PASS.is_empty());
        let repo = Repo::init(|root| {
            let policy = format!(
                r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}}}}"#
            );
            fs::write(root.join("squeal.config.json"), policy).unwrap();
            fs::create_dir(root.join("node_modules")).unwrap();
            fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
            for i in 0..TESTS {
                fs::write(root.join(format!("{i}.test.mjs")), code(i, 0)).unwrap();
            }
            for m in 0..MODULES {
                fs::write(root.join(format!("m{m}.mjs")), "export default 1;").unwrap();
            }
            for d in 0..DYNAMIC {
                fs::write(root.join(format!("d_{d}.mjs")), "export default 1;").unwrap();
            }
        });
        let donor = Repo::cloned(&repo.root);
        let first = out(&repo.root, &["rev-parse", "HEAD"]);
        let mut world = Self {
            trees: vec![],
            donor,
            from: Instant::now(),
            names: 0,
            heads: vec![first],
            stats: Stats::default(),
            bad: vec![],
            seed,
            wild: std::env::var_os("REVIEW_WILD").is_some(),
            repo,
        };
        let parent = world.repo.root.parent().unwrap().to_owned();
        let mut roots = vec![world.repo.root.clone()];
        // `equal` stays at the first commit, two others go their own way.
        for (n, name) in ["equal", "other1", "other2"].iter().enumerate() {
            let at = parent.join(name);
            git(&world.repo.root, &["worktree", "add", "-qd", at.to_str().unwrap()]);
            fs::create_dir(at.join("node_modules")).unwrap();
            if n > 0 {
                fs::write(at.join(format!("m{n}.mjs")), format!("export default {};", 10 + n)).unwrap();
                fs::write(at.join(format!("{n}.test.mjs")), code(n, n)).unwrap();
                git(&at, &["commit", "-qam", name]);
                world.heads.push(out(&at, &["rev-parse", "HEAD"]));
            }
            roots.push(at);
        }
        for root in roots {
            let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
            world.trees.push(Tree { root, id, j: None, lists: Default::default() });
        }
        for k in 0..world.trees.len() {
            world.open(k);
        }
        world.settle(true);
        world
    }
    fn now(&self) -> u64 {
        self.from.elapsed().as_millis() as u64
    }
    fn open(&mut self, k: usize) {
        self.names += 1;
        let mut j = self.repo.at(&self.trees[k].root, &format!("i{}", self.names));
        j.enable_result_lookup();
        j.engine_mut().hold_until(Some(u64::MAX));
        self.trees[k].j = Some(j);
        self.trees[k].lists = Default::default();
    }
    fn turn(t: &mut Tree, now: u64) -> bool {
        let at = 1_000_000 + now as i64;
        let j = t.j.as_mut().unwrap();
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
        }
        j.engine_mut().step(now, at).unwrap();
        if j.engine().control().problem.is_some() {
            return false;
        }
        t.lists.stage(j.engine());
        if let crate::journal::Progress::Committed(_) = j.poll(at).unwrap() {
            t.lists.acknowledge();
        }
        true
    }
    fn reopen(&mut self, k: usize, hold: bool) {
        let why = self.trees[k].j.as_ref().unwrap().engine().status().problem;
        eprintln!("PROBLEM seed={} tree={k} {why:?}", self.seed);
        self.stats.add("problem.reopened");
        self.trees[k].j.take().unwrap().retire().unwrap();
        self.open(k);
        if !hold {
            self.trees[k].j.as_mut().unwrap().engine_mut().hold_until(None);
        }
    }
    fn turns(&mut self, n: usize) {
        for _ in 0..n {
            let now = self.now();
            for k in 0..self.trees.len() {
                if !Self::turn(&mut self.trees[k], now) {
                    self.reopen(k, true);
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    /// Until each has listed what is on the disk and runs nothing.
    fn settle(&mut self, hold: bool) {
        for t in &mut self.trees {
            let until = hold.then_some(u64::MAX);
            t.j.as_mut().unwrap().engine_mut().hold_until(until);
        }
        let start = Instant::now();
        let mut calm = Instant::now();
        loop {
            let now = self.now();
            let mut still = true;
            for k in 0..self.trees.len() {
                if !Self::turn(&mut self.trees[k], now) {
                    self.reopen(k, hold);
                }
                let e = self.trees[k].j.as_ref().unwrap().engine();
                let c = e.control();
                still &= c.ready && !c.running && !c.pending && !c.quiet;
                still &= hold || e.unfinished().next().is_none();
            }
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "seed {} hold {hold}: {:?}",
                self.seed,
                self.trees.iter().map(|t| t.j.as_ref().unwrap().engine().status()).collect::<Vec<_>>()
            );
            if !still {
                calm = Instant::now();
            } else if calm.elapsed() > Duration::from_millis(100) {
                let mut same = true;
                for t in &mut self.trees {
                    let j = t.j.as_mut().unwrap();
                    same &= !j.refresh_shared().unwrap()
                        && j.engine_mut().confirm_inputs(1_000_000 + now as i64).unwrap_or(false);
                }
                if same {
                    return;
                }
                calm = Instant::now();
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
    fn fault(&mut self, text: String) {
        eprintln!("VIOLATION seed={} {text}", self.seed);
        self.bad.push(text);
    }

    /// I1: what counts as verified is what a full comparison of the rows gives.
    fn rows(&mut self, when: &str) {
        for k in 0..self.trees.len() {
            let id = self.trees[k].id.clone();
            let job = Job::journal(id.clone(), Priority::Ledger, |_, yes| Ok((yes, Effect::Unchanged)));
            let verified = Request::new(job).wait(&self.repo.writer).unwrap();
            if !verified {
                self.stats.add(&format!("{when}.unverified"));
                continue;
            }
            self.stats.add(&format!("{when}.verified"));
            let tmp = tempfile::tempdir().unwrap();
            let copy = tmp.path().join("copy.sqlite");
            let db = self.repo.fault_db();
            db.execute("VACUUM INTO ?", [copy.to_str().unwrap()]).unwrap();
            let mut db = rusqlite::Connection::open(copy).unwrap();
            let tx = db.transaction().unwrap();
            let rows = || {
                let mut q = tx
                    .prepare("SELECT s.check_id,c.test_path||':'||c.kind,s.validity,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=?")
                    .unwrap();
                q.query_map([&id], |r| {
                    Ok((r.get::<_, i64>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?)))
                })
                .unwrap()
                .collect::<rusqlite::Result<BTreeMap<_, _>>>()
                .unwrap()
            };
            let kept = rows();
            results::reclassify(&tx, &id, &[]).unwrap();
            let whole = rows();
            for (check, was) in &kept {
                let is = &whole[check];
                if was != is {
                    let kind = if was.1 == "current" { "WRONG-ROW" } else { "ROW" };
                    self.fault(format!("{kind} {when} tree={k} {was:?} should be {is:?}"));
                }
            }
        }
    }
    /// A result that counts is what the test does with the files of now.
    fn truth(&mut self, when: &str) {
        for k in 0..self.trees.len() {
            let files = self.trees[k].j.as_ref().unwrap().engine().status().files;
            for f in files {
                let Some(expected) = passes(&self.trees[k].root, &f.file.path) else {
                    self.fault(format!("GONE {when} tree={k} {}", f.file.path));
                    continue;
                };
                if !f.current {
                    self.stats.add(&format!("{when}.missing"));
                    continue;
                }
                self.stats.add(&format!("{when}.current"));
                let known = f.known.unwrap();
                if fs::read_to_string(self.trees[k].root.join(&f.file.path)).unwrap().contains("['d',") {
                    let from = if known.run.run_id.starts_with("import:") { "import" } else { "run" };
                    self.stats.add(&format!("{when}.dynamic-from-{from}"));
                }
                let pass = known.states.iter().all(|s| s.outcome != Outcome::Fail);
                if pass != expected {
                    self.fault(format!("WRONG-RESULT {when} tree={k} {} says pass={pass} run={}", f.file.path, known.run.run_id));
                }
            }
        }
    }
    fn stored(&self) -> std::collections::HashSet<String> {
        self.repo.read(|tx| tx.prepare("SELECT DISTINCT key FROM results")?.query_map([], |r| r.get(0))?.collect())
    }
    /// A result that was there at the end of an import, for a file without one.
    fn lost(&mut self, there: &std::collections::HashSet<String>, when: &str) {
        for k in 0..self.trees.len() {
            let id = self.trees[k].id.clone();
            let e = self.trees[k].j.as_ref().unwrap().engine();
            let misses: Vec<_> = e
                .status()
                .files
                .into_iter()
                .filter(|f| !f.current && there.contains(&f.key))
                .filter(|f| f.known.as_ref().is_none_or(|k| k.key.as_ref() != Some(&f.key)))
                .map(|f| (f.file, f.key))
                .collect();
            let hits = self.repo.read(|tx| results::dormant::lookup(tx, &id, &misses));
            let usable = |k: &Known| {
                k.states.iter().any(|s| s.check == Check::File)
                    && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
                    && (k.run.worktree == id || k.states.iter().all(|s| s.outcome != Outcome::Fail))
            };
            let lost: Vec<_> = hits.iter().filter(|(_, k)| usable(k)).map(|(f, k)| (f.path.clone(), k.run.run_id.clone())).collect();
            for _ in 0..misses.len() - lost.len() {
                self.stats.add(&format!("{when}.unusable"));
            }
            if lost.is_empty() {
                continue;
            }
            self.cold(k);
            let files = self.trees[k].j.as_ref().unwrap().engine().status().files;
            let current: Vec<_> = files.into_iter().filter(|f| f.current).map(|f| f.file.path).collect();
            let (lost, refused): (Vec<_>, Vec<_>) = lost.into_iter().partition(|(f, _)| current.contains(f));
            refused.iter().for_each(|_| self.stats.add(&format!("{when}.refused-cold-too")));
            if !lost.is_empty() {
                let e: Vec<_> = lost.iter().map(|(f, _)| misses_of(&self.trees[k], f)).collect();
                self.fault(format!("LOST {when} tree={k} {} {lost:?} keys {e:?}", self.trees[k].id));
            }
        }
    }
    /// A new engine on the same tree and store must say the same.
    fn cold(&mut self, k: usize) {
        let view = |t: &Tree| -> BTreeMap<String, (String, bool)> {
            let files = t.j.as_ref().unwrap().engine().status().files;
            files.into_iter().map(|f| (f.file.path, (f.key, f.current))).collect()
        };
        let live = view(&self.trees[k]);
        self.trees[k].j.take().unwrap().retire().unwrap();
        self.open(k);
        self.settle(true);
        let cold = view(&self.trees[k]);
        self.stats.add("cold");
        for (path, (key, current)) in &live {
            match cold.get(path) {
                Some((k2, c2)) if k2 == key && (*c2 || !current) => {
                    if c2 != current {
                        self.stats.add("cold.found-more");
                    }
                }
                other => self.fault(format!("COLD tree={k} {path} live={key} {current} cold={other:?}")),
            }
        }
        if cold.len() != live.len() {
            self.fault(format!("COLD tree={k} files {} {}", live.len(), cold.len()));
        }
    }

    fn op(&mut self, rng: &mut Random, k: usize) {
        let root = self.trees[k].root.clone();
        self.names += 1;
        let note = self.names;
        let put = |name: String, text: String| fs::write(root.join(name), text).unwrap();
        let op = rng.below(if self.wild { 13 } else { 12 });
        let name = match op {
            0 | 1 => {
                let v = if rng.below(3) == 0 { -1 } else { 1 + rng.below(3) as i64 };
                put(format!("m{}.mjs", rng.below(MODULES)), format!("export default {v};"));
                "edit module"
            }
            2 => {
                put(format!("{}.test.mjs", rng.below(TESTS)), code(rng.below(TESTS), note));
                "edit test"
            }
            3 => {
                let v = if rng.below(3) == 0 { -1 } else { 1 + rng.below(3) as i64 };
                put(format!("d_{}.mjs", rng.below(DYNAMIC)), format!("export default {v};"));
                "edit dynamic"
            }
            4 => {
                put(format!("new{}.test.mjs", rng.below(3)), code(rng.below(TESTS), rng.below(2)));
                "new test"
            }
            5 => {
                let gone = root.join(format!("{}.test.mjs", rng.below(TESTS)));
                let _ = fs::remove_file(gone);
                "delete test"
            }
            6 => {
                self.commit(k);
                "commit"
            }
            7 => {
                git(&root, &["checkout", "-qf", "."]);
                git(&root, &["clean", "-qfd"]);
                let to = self.heads[rng.below(self.heads.len())].clone();
                git(&root, &["checkout", "-qf", &to]);
                "checkout"
            }
            8 => {
                git(&root, &["checkout", "-qf", "."]);
                git(&root, &["clean", "-qfd"]);
                "undo"
            }
            9 => {
                let db = self.repo.fault_db();
                db.execute("INSERT OR REPLACE INTO meta VALUES('review.outside',?)", [note.to_string()]).unwrap();
                "foreign write"
            }
            10 => {
                self.trees[k].j.take().unwrap().retire().unwrap();
                self.open(k);
                "restart"
            }
            11 => {
                let hold = (rng.below(2) == 0).then_some(u64::MAX);
                self.trees[k].j.as_mut().unwrap().engine_mut().hold_until(hold);
                "hold or run"
            }
            _ => {
                // The control: a write in this process that nothing declares.
                let id = self.trees[k].id.clone();
                let job = Job::new(id.clone(), Priority::Ledger, move |tx| {
                    tx.execute("UPDATE test_file_keys SET key='moved' WHERE worktree_id=? AND key IS NOT NULL", [&id])
                });
                Request::new(job).wait(&self.repo.writer).unwrap();
                "undeclared key"
            }
        };
        self.stats.add(&format!("op.{name}"));
        eprintln!("T {} op {name} tree={k} {}", self.now(), self.trees[k].id);
    }
    fn commit(&mut self, k: usize) {
        let root = &self.trees[k].root;
        git(root, &["add", "-A"]);
        git(root, &["commit", "--allow-empty", "-qm", "step"]);
        self.heads.push(out(root, &["rev-parse", "HEAD"]));
    }
    /// What CI would publish for this commit: its passes only.
    fn donate(&mut self, commit: &str) -> Vec<u8> {
        git(&self.repo.root, &["branch", "-qf", "donated", commit]);
        let d = self.donor.root.clone();
        git(&d, &["fetch", "-q", self.repo.root.to_str().unwrap(), "donated"]);
        git(&d, &["checkout", "-qf", "FETCH_HEAD"]);
        self.names += 1;
        let mut j = self.donor.start(&format!("d{}", self.names));
        j.enable_result_lookup();
        let mut asked = false;
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(60), "donor {:?}", j.engine().status());
            let now = self.now();
            if j.engine().pending().is_none() {
                j.sync_shared().unwrap();
            }
            j.engine_mut().step(now, 1_000_000 + now as i64).unwrap();
            j.poll(1_000_000 + now as i64).unwrap();
            let c = j.engine().control();
            if c.ready && !c.pending && !c.running {
                let files: Vec<_> = j.engine().status().files.into_iter().filter(|f| !f.current).map(|f| f.file).collect();
                if files.is_empty() {
                    break;
                }
                if !asked || j.engine().unfinished().next().is_none() {
                    j.engine_mut().request(&files, u64::MAX).unwrap();
                    asked = true;
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        let id = j.engine().worktree().to_owned();
        let header = transfer::export_header(&d, epoch().unwrap()).unwrap();
        let store = self.donor.scratch.database(StoreKind::Main).unwrap();
        j.retire().unwrap();
        let bundle = transfer::export_at(&store, &id, &header).unwrap().bundle;
        squeal_ci::codec::gzip(to_string(&bundle).as_bytes())
    }
    fn import(&self, k: usize, commit: String, bytes: Vec<u8>) -> Import {
        let t = &self.trees[k];
        let stop = Arc::new(AtomicBool::new(false));
        let input = Input {
            id: t.id.clone(),
            env: t.j.as_ref().unwrap().engine().analysis_environment().0,
            head: commit.clone(),
            prefix: "refs/squeal".into(),
            lists: t.lists.view(),
            every: Duration::from_secs(1),
            window: Duration::from_secs(1),
            stop: stop.clone(),
            served: Default::default(),
        };
        let ctx = Context { scratch: self.repo.scratch.clone(), writer: self.repo.writer.clone() };
        let (paused_at, paused) = mpsc::channel();
        let (go, wait) = mpsc::channel();
        let join = thread::spawn(move || {
            GATE.set(Some((paused_at, wait)));
            Work { ctx: &ctx, input: &input }.take(&commit, &bytes, false, None) // the development layout has no place for kept exports
        });
        Import { paused, go, stop, join, waits: false, writes: 0 }
    }
}

fn misses_of(t: &Tree, path: &str) -> String {
    let files = t.j.as_ref().unwrap().engine().status().files;
    files.into_iter().find(|f| f.file.path == path).map_or(String::new(), |f| f.key[..8].to_owned())
}
fn rounds(seed: u64, rounds: usize) {
    let mut rng = Random::seeded(seed);
    let mut w = World::new(seed);
    let mut bundles: Vec<(String, Vec<u8>)> = vec![];
    for round in 0..rounds {
        // Some steps before CI has anything.
        for _ in 0..rng.below(4) {
            let k = rng.below(4);
            w.op(&mut rng, k);
            w.turns(rng.below(12));
        }
        let mut pick = |w: &mut World, rng: &mut Random| {
            if !bundles.is_empty() && rng.below(4) == 0 {
                return bundles[rng.below(bundles.len())].clone();
            }
            let commit = if rng.below(3) == 0 {
                w.heads[rng.below(w.heads.len())].clone()
            } else {
                out(&w.trees[rng.below(4)].root, &["rev-parse", "HEAD"])
            };
            let bytes = w.donate(&commit);
            bundles.push((commit.clone(), bytes.clone()));
            (commit, bytes)
        };
        let count = 1 + usize::from(rng.below(4) == 0);
        let mut ready: Vec<_> = (0..count).map(|_| pick(&mut w, &mut rng)).collect();
        if rng.below(2) == 0 {
            w.settle(true); // Verified and still: what an import in a pause of the agents finds.
        }
        let mut running: Vec<Import> = vec![];
        let mut there = Default::default();
        let mut ended = 0;
        let quiet = rng.below(3) == 0; // Nothing but the import: nothing else can hide a lost look.
        while !ready.is_empty() || !running.is_empty() {
            if !ready.is_empty() && (running.is_empty() || rng.below(2) == 0) {
                let (commit, bytes) = ready.pop().unwrap();
                running.push(w.import(rng.below(4), commit, bytes));
                w.stats.add("imports");
            }
            let n = rng.below(running.len());
            if running[n].next() {
                let i = running.remove(n);
                let writes = i.writes;
                match i.join.join().unwrap() {
                    Ok(()) => {
                        w.stats.add("imports.whole");
                        ended += 1;
                        there = w.stored();
                    }
                    Err(e) => w.stats.add(&format!("imports.{:?}", e.kind())),
                }
                eprintln!("seed={seed} round={round} import of {writes} writes");
            } else if !quiet && rng.below(25) == 0 {
                running[n].stop.store(true, Ordering::Release);
                w.stats.add("imports.cut");
            }
            eprintln!("T {} write done, running={} ended={ended}", w.now(), running.len());
            w.rows("group");
            if !quiet {
                for _ in 0..rng.below(3) {
                    let k = rng.below(4);
                    w.op(&mut rng, k);
                }
            }
            w.turns(rng.below(15));
            w.rows("steps");
        }
        eprintln!("T {} settle", w.now());
        w.settle(true);
        eprintln!("T {} settled", w.now());
        for (k, t) in w.trees.iter().enumerate() {
            for f in t.j.as_ref().unwrap().engine().status().files {
                if !f.current {
                    let known = f.known.as_ref().map(|k| (k.run.run_id.clone(), k.key.as_ref().map(|k| k[..8.min(k.len())].to_owned())));
                    eprintln!("T     tree={k} {} missing {}@{} known={known:?}", t.id, f.file.path, &f.key[..8]);
                }
            }
        }
        w.rows("held");
        w.truth("held");
        if ended > 0 {
            w.lost(&there, "held");
        }
        w.cold(rng.below(4));
        if rng.below(2) == 0 {
            w.settle(false);
            w.rows("ran");
            w.truth("ran");
            w.settle(true);
        }
    }
    let sync: Vec<_> = crate::journal::REVIEW_SYNC.iter().map(|n| n.load(Ordering::Relaxed)).collect();
    println!("STATS seed={seed} rounds={rounds} sync[imported,changed,candidate,skipped]={sync:?} {:?}", w.stats.0);
    println!("TOTAL seed={seed} violations={} {:?}", w.bad.len(), w.bad.iter().take(6).collect::<Vec<_>>());
    for t in w.trees {
        t.j.unwrap().retire().unwrap();
    }
    assert!(w.bad.is_empty(), "{} violations", w.bad.len());
}

#[test]
#[ignore = "review probe"]
fn random_steps() {
    let n = |name: &str, d: u64| std::env::var(name).map_or(d, |v| v.parse().unwrap());
    rounds(n("REVIEW_SEED", 1), n("REVIEW_ROUNDS", 6) as usize);
}

/// A forced run waits for its turn, an import ends, and the worktree goes to
/// the state that import is of: before or after the end of the import.
#[test]
#[ignore = "review probe"]
fn orders() {
    for (forced, listed_first) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut w = World::new(1);
        let root = w.trees[0].root.clone();
        fs::write(root.join("m3.mjs"), "export default 7;").unwrap();
        w.commit(0);
        let commit = w.heads.last().unwrap().clone();
        let bytes = w.donate(&commit);
        fs::write(root.join("m3.mjs"), "export default 2;").unwrap();
        w.settle(false);
        w.settle(true);
        let view = |w: &World| -> Vec<(TestFileRef, String, bool, String)> {
            let files = w.trees[0].j.as_ref().unwrap().engine().status().files;
            let ours = files.into_iter().filter(|f| ["3.test.mjs", "8.test.mjs", "13.test.mjs"].contains(&f.file.path.as_str()));
            ours.map(|f| (f.file, f.key, f.current, f.known.map_or(String::new(), |k| k.run.run_id))).collect()
        };
        let old = view(&w);
        assert!(old.len() == 3 && old.iter().all(|f| f.2), "{old:?}");
        if forced {
            let files: Vec<_> = old.iter().map(|f| f.0.clone()).collect();
            w.trees[0].j.as_mut().unwrap().engine_mut().request_forced(&files, u64::MAX).unwrap();
        }
        let mut i = w.import(1, commit, bytes);
        for _ in 0..5 {
            assert!(!i.next());
        }
        w.turns(5);
        let back = || fs::write(root.join("m3.mjs"), "export default 7;").unwrap();
        if listed_first {
            back();
            let start = Instant::now();
            while view(&w).iter().zip(&old).any(|(a, b)| a.1 == b.1) || !w.trees[0].j.as_ref().unwrap().engine().control().ready {
                assert!(start.elapsed() < Duration::from_secs(20));
                w.turns(1);
            }
            w.turns(5);
        }
        assert!(!i.next(), "the end of the import is a write");
        if !listed_first {
            back();
        }
        assert!(i.next());
        i.join.join().unwrap().unwrap();
        w.settle(true);
        let held = view(&w);
        let from = |v: &[(TestFileRef, String, bool, String)]| {
            let n = |f: &dyn Fn(&(TestFileRef, String, bool, String)) -> bool| v.iter().filter(|x| f(x)).count();
            format!("from import {} from own run {} without {}", n(&|x| x.2 && x.3.starts_with("import:")), n(&|x| x.2 && !x.3.starts_with("import:")), n(&|x| !x.2))
        };
        let start = Instant::now();
        w.settle(false);
        println!("ORDER forced={forced} checkout_seen={} held: {} | then: {} after {} ms", if listed_first { "before the import ends" } else { "after the import ends" }, from(&held), from(&view(&w)), start.elapsed().as_millis());
        w.truth("orders");
        assert!(w.bad.is_empty());
        for t in w.trees {
            t.j.unwrap().retire().unwrap();
        }
    }
}
