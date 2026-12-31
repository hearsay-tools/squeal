//! PROBE BRANCH ONLY (032-1313). The keying of the base and that of the head, over random projects and changes.
//! C1313_SEEDS=from..to; C1313_SAME=1 compares the base with itself.
use crate::{listing::Listing, revision::{Content, Ledger}};
use squeal_json::{Value, array, object};
use squeal_keys::{environment::RunnerEnvironment, packages::{PackageImport, RunnerPackages}};
use squeal_store::repos::TestFileRef;
use squeal_watch::{Batch, Watch};
use squeal_wire::runner::{Closure, Environment, FileImports, ModuleGlobs};
use squeal_worktree::WorktreeEnv;
use std::{collections::{BTreeMap, HashMap}, fs, os::unix::fs::{DirBuilderExt, symlink}, path::{Path, PathBuf}, process::Command, sync::Arc, time::Duration};

pub struct Rng(u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() >> 11) as usize % n.max(1) }
    pub fn one(&mut self, n: usize) -> bool { self.below(n) == 0 }
    pub fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T { &all[self.below(all.len())] }
    pub fn some(&mut self, all: &[String], most: usize) -> Vec<String> { let n = if all.is_empty() { 0 } else { self.below(most + 1) }; (0..n).map(|_| self.of(all).clone()).collect() }
}

/// What the runner and the runs say, the same for both sides.
pub struct World { pub policy: squeal_json::Object, pub environments: Vec<Environment>, pub closures: Vec<Closure>, pub version: usize, pub other: bool, pub whole: bool, pub part: usize }

macro_rules! side { ($name:ident, $keying:ident) => { pub mod $name {
    use super::*;
    use crate::$keying::{Identity, Keying, Observation, Producer, OtherMachine, Others, Index};
    pub struct Side { env: Arc<WorktreeEnv>, ledger: Ledger, listing: Listing, watch: Watch, keying: Keying, last: Option<Index> }
    impl Side {
        pub fn new(env: Arc<WorktreeEnv>) -> Self {
            let ledger = Ledger::default();
            let listing = Listing::new(&env, Duration::from_secs(20)).unwrap();
            let watch = Watch::start(env.root(), listing.watch_spec(&ledger).unwrap(), 0).unwrap();
            Self { env, ledger, listing, watch, keying: Keying::default(), last: None }
        }
        pub fn learn(&mut self, report: &Value, merge: bool) -> String {
            let all = [report.clone()];
            all.iter().map(|r| if merge {
                match self.keying.merge_shared(&mut self.ledger, |p| p != "far", |_, _| true, Some(r), &[]) { Ok(mut g) => { g.files.sort(); format!("{:?} {} {}", g.files, g.shared, g.other) } Err(e) => format!("{e:?}") }
            } else { format!("{:?}", self.keying.learn(&mut self.ledger, r)) }).collect()
        }
        fn pass(&mut self) -> std::io::Result<()> {
            let batch = Batch { paths: vec![], lost: None, reconcile: true };
            let pass = self.listing.stage(&mut self.ledger, &mut self.watch, &batch, 100, 1234)?;
            self.listing.accept(&mut self.ledger, pass)
        }
        pub fn step(&mut self, w: &World, foresee: bool) -> (Vec<String>, bool) {
            let mut said = vec![];
            if foresee { said.push(format!("{:?}", self.keying.foresee(&self.ledger, &mut self.listing).map_err(|e| e.to_string()))); }
            let producers: Vec<_> = w.environments.iter().map(|e| {
                let version = ["v22.19.0", "v26.13.0"][(w.version + usize::from(w.version >= 10 && e.runner.project == "unit")) % 2];
                let identity = match e.runner.runner_name.as_str() { "pytest" => Identity::native(), _ => Identity::container(version, "linux", "x64").unwrap() };
                (e.runner.project.clone(), Producer { identity, env: self.env.clone() })
            }).collect();
            for turn in 0..7 {
                if let Err(e) = self.pass() { said.push(format!("pass {e}")); return (said, false); }
                let shown = if w.whole { w.closures.len() } else { w.part.min(w.closures.len()) };
                let read = Observation { policy: &w.policy, producers: &producers, environments: &w.environments, closures: &w.closures[..shown] };
                let mut other = Others::new();
                if w.other { for c in w.closures.iter().take(2) {
                    let core = Identity::container("v22.19.0", "linux", "arm64").unwrap().core("none", vec![]);
                    other.insert(c.test_file.clone(), OtherMachine { actual: (&core).into(), key: None });
                } }
                let got = self.keying.refresh_for(&mut self.ledger, &mut self.listing, &read, &mut [&mut other], w.whole);
                let mut keys: Vec<_> = other.iter().map(|(f, o)| format!("{f:?} {:?}", o.key)).collect(); keys.sort();
                said.push(format!("turn {turn} others {keys:?}"));
                match got {
                    Err(e) => { said.push(format!("error {:?} {e}", e.kind())); said.push(self.keying.dump(&self.ledger)); return (said, false) }
                    Ok(None) => said.push(self.keying.dump(&self.ledger)),
                    Ok(Some(index)) => {
                        said.push(index.dump()); said.push(self.keying.dump(&self.ledger));
                        said.push(format!("stands {:?}", self.keying.stands(&index, &self.ledger, &self.listing, &read).map_err(|e| e.to_string())));
                        let delta = self.keying.listing_delta(&self.ledger).map(|mut d| { d.sort_by_key(|x| format!("{x:?}")); d });
                        said.push(format!("{delta:?}"));
                        if turn % 2 == 0 { self.keying.ack_globs(); }
                        self.last = Some(index);
                        return (said, true);
                    }
                }
            }
            said.push("not settled".into());
            (said, false)
        }
        pub fn count(&self) -> usize { self.last.as_ref().map_or(0, |i| i.rows().len()) }
        pub fn hash(&self, p: &str) -> bool { self.ledger.paths().lookup(p.as_bytes()).is_some_and(|i| matches!(self.ledger.hash(i), Content::Present(_))) }
    }
} } }
side!(old, old_keying);
side!(new, keying);

struct Bed { rng: Rng, root: PathBuf, out: PathBuf, names: HashMap<String, Arc<str>>, modules: BTreeMap<String, Arc<FileImports>>, dirs: Vec<String>, files: Vec<String>, tests: Vec<String>, odd: Vec<String> }
fn git(root: &Path, args: &[&str]) {
    let s = Command::new("/usr/bin/git").env_clear().env("HOME", root).current_dir(root).args(args).output().unwrap();
    assert!(s.status.success(), "{args:?} {}", String::from_utf8_lossy(&s.stderr));
}
impl Bed {
    fn write(&mut self, p: &str) {
        let text = format!("{p} {}\n", self.rng.below(5));
        let to = self.root.join(p);
        let _ = fs::create_dir_all(to.parent().unwrap());
        let _ = fs::write(to, text);
    }
    fn text(&mut self, s: &str) -> Arc<str> {
        if self.rng.one(12) { return s.into(); } // a text of its own
        self.names.entry(s.into()).or_insert_with(|| s.into()).clone()
    }
    fn module(&mut self, p: &str) -> Arc<FileImports> {
        let bytes = fs::read(self.root.join(p)).unwrap_or_default();
        let sha1 = squeal_keys::digest::sha1_hex(&[&bytes]);
        if let Some(m) = self.modules.get(p) && m.sha1 == sha1 && !self.rng.one(15) { return m.clone(); }
        let sha1 = if self.rng.one(300) { "stale".into() } else { sha1 };
        let (a, b) = (self.rng.some(&self.files.clone(), 2), self.rng.some(&self.files.clone(), 1));
        let m = Arc::new(FileImports { path: self.text(p), sha1, static_paths: a.iter().map(|s| self.text(s)).collect(), dynamic: b.iter().map(|s| self.text(s)).collect() });
        self.modules.insert(p.into(), m.clone());
        m
    }
    fn closure(&mut self, project: &str, test: &str) -> Closure {
        let mut all = self.rng.some(&self.files.clone(), 14);
        if self.rng.one(3) { all.extend(self.rng.some(&self.odd.clone(), 3)); }
        if self.rng.one(3) { all.push(test.into()); }
        if self.rng.one(2) { all.sort(); }
        let there: Vec<String> = all.iter().filter(|p| self.files.contains(p) && self.root.join(p).is_file() && !self.root.join(p).is_symlink() && !p.starts_with("way/")).cloned().collect();
        let imports = (!self.rng.one(6)).then(|| there.iter().map(|p| self.module(p)).collect());
        let globs = self.rng.one(6).then(|| {
            let n = self.rng.below(3);
            (0..n).map(|_| {
                let path = self.rng.of(&all_or(&all, test)).clone();
                let dirs = self.rng.some(&self.dirs.clone(), 3);
                let recursive = dirs.iter().filter(|_| self.rng.one(2)).cloned().collect();
                if !all.contains(&path) && self.rng.one(2) { all.push(path.clone()); }
                ModuleGlobs { path, directories: dirs, recursive }
            }).collect()
        });
        let packages = (!self.rng.one(4)).then(|| self.packages());
        Closure { test_file: TestFileRef::new(project, test), paths: all.iter().map(|s| self.text(s)).collect(), packages, imports, globs, own_walk: self.rng.one(2) }
    }
    fn packages(&mut self) -> RunnerPackages {
        let mut import = |_| PackageImport { from: ["", "a", "test"][self.rng.below(3)].into(), name: ["dep", "gone", "@s/x"][self.rng.below(3)].into(), manifest: self.rng.one(9) };
        let imports = (0..2).map(&mut import).collect();
        let builtins = match self.rng.below(4) { 0 => vec!["module".into()], 1 => vec!["child_process".into(), "fs".into()], _ => vec!["fs".into()] };
        RunnerPackages { imports, builtins, runner: vec![] }
    }
    fn report(&mut self) -> Value {
        let mut rows = vec![];
        for _ in 0..1 + self.rng.below(3) {
            let test = self.rng.of(&self.tests).clone();
            let project = ["app", "unit", "far"][self.rng.below(3)];
            let mut pool = self.files.clone(); pool.extend(self.odd.clone());
            let (paths, modules, direct) = (self.rng.some(&pool, 6), self.rng.some(&self.files.clone(), 4), self.rng.some(&pool, 1));
            let mut dirs = self.rng.some(&self.dirs.clone(), 3);
            if self.rng.one(3) { dirs.push(String::new()); }
            if self.rng.one(9) { dirs.push("../up".into()); }
            let recursive: Vec<String> = dirs.iter().filter(|_| self.rng.one(2)).cloned().collect();
            let outside: Vec<String> = if self.rng.one(5) { vec![self.out.join("lib.js").display().to_string()] } else { vec![] };
            rows.push(object! {"testFile" => object! {"project" => project, "path" => test}, "paths" => paths, "modules" => modules, "direct" => direct,
                "directories" => dirs, "recursive" => recursive, "outside" => outside});
        }
        let startup = if self.rng.one(6) { array![object! {"project" => "app", "paths" => self.rng.some(&self.files.clone(), 2)}] } else { array![] };
        object! {"observed" => Value::Array(rows), "environmentObserved" => startup}
    }
    fn policy(&mut self) -> squeal_json::Object {
        let mut p = squeal_policy::LoadedPolicy::defaults().policy;
        let globs = ["a/**", "data/*.json", "**/*.js", "gen/**", "!a/x1.js", "test/**", "none/**", "node_modules/dep/**"];
        let mut list = |r: &mut Rng| -> Value { let mut l: Vec<String> = (0..1 + r.below(3)).map(|_| (*r.of(&globs)).into()).collect(); l.sort_by_key(|g| g.starts_with('!')); if l[0].starts_with('!') { l.insert(0, "a/**".into()); } l.into() };
        let inputs = match self.rng.below(4) {
            0 => array![], 1 => list(&mut self.rng),
            _ => { let mut m = squeal_json::Object::new(); for t in ["test/t1*", "**/*.test.js", "test/t2.test.js", "nothing"] { if self.rng.one(2) { m.insert(t, list(&mut self.rng)); } } Value::Object(m) }
        };
        p.insert("inputs", inputs);
        if self.rng.one(3) {
            let mut paths = self.rng.some(&self.files.clone(), 2); paths.push("made/by-run.txt".into());
            p.insert("runtimeFiles", array![object! {"project" => "app", "tests" => array!["test/**"], "paths" => paths, "createdByRun" => self.rng.one(2)}]);
        }
        let observe = !self.rng.one(6);
        p.insert("observe", object! {"runtimeInputs" => observe});
        p
    }
    fn environments(&mut self) -> Vec<Environment> {
        let mut all = vec![];
        for (project, runner) in [("app", "vitest"), ("unit", "node-test"), ("py", "pytest")] {
            let mut files = self.rng.some(&self.files.clone(), 2);
            if self.rng.one(6) { files.push("a/".into()); }
            if self.rng.one(9) { files.push("/etc/hostname".into()); }
            files.dedup();
            let modules = self.rng.some(&files.clone(), 1).into_iter().filter(|p| self.root.join(p).is_file() && !self.root.join(p).is_symlink() && !p.ends_with('/') && !p.starts_with('/') && !p.starts_with("way/")).collect::<Vec<_>>();
            all.push(Environment { runner: RunnerEnvironment { project: project.into(), runner_name: runner.into(), runner_version: "3".into(), adapter_version: "1".into(), resolved_config: "{\"root\":\".\"}".into(), files },
                root: self.rng.one(3).then(|| "a".into()), observed_loads: runner != "vitest", filters_from: None, optional_files: if runner == "vitest" { vec![".env".into(), "a/.env".into()] } else { vec![] },
                elsewhere: self.rng.one(8).then(Default::default), walks: None, packages: (!self.rng.one(4)).then(|| self.packages()),
                imports: self.rng.one(2).then(|| modules.iter().map(|p| self.module(p)).collect()), roots: self.rng.one(2).then(|| vec!["test".into()]) });
        }
        all
    }
    fn change(&mut self) -> String {
        match self.rng.below(12) {
            0..=3 => { let p = self.rng.of(&self.files).clone(); self.write(&p); format!("edit {p}") }
            4 => { let p = self.rng.of(&self.files).clone(); let _ = fs::remove_file(self.root.join(&p)); format!("remove {p}") }
            5 => { let p = format!("{}/new{}.js", self.rng.of(&self.dirs), self.rng.below(4)); self.write(&p); self.files.push(p.clone()); format!("add {p}") }
            6 => { // a link moves
                let l = self.root.join(["link.js", "way", "test/up"][self.rng.below(3)]); let to = ["a/x1.js", "b", "a", "gone"][self.rng.below(4)];
                let _ = fs::remove_file(&l); let _ = symlink(self.root.join(to), &l); format!("link {l:?} to {to}")
            }
            7 => { let l = self.root.join("out"); if fs::remove_file(&l).is_err() { let _ = symlink(&self.out, &l); } "outside link".into() }
            8 => { let p = ["gen/one.js", "gen/deep/two.json", "nest/in.js", "nest/lib/package.json", ".env", "node_modules/dep/package.json"][self.rng.below(6)]; self.write(p); format!("write {p}") }
            9 => { let p = self.root.join(".gitignore"); let t = ["node_modules\ngen\n", "node_modules\ngen\ndata\n", "node_modules\n"][self.rng.below(3)]; fs::write(p, t).unwrap(); "ignore".into() }
            10 => { let p = self.rng.of(&self.files).clone(); let to = self.root.join(&p); if fs::remove_file(&to).is_ok() { let _ = fs::create_dir(&to); } format!("folder {p}") }
            _ => "nothing".into(),
        }
    }
}
fn all_or(all: &[String], test: &str) -> Vec<String> { if all.is_empty() { vec![test.into()] } else { all.to_vec() } }

fn differ(a: &[String], b: &[String]) -> Option<String> {
    if a == b { return None; }
    let (a, b) = (a.join("\n"), b.join("\n"));
    let (x, y): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    let at = x.iter().zip(&y).position(|(p, q)| p != q).unwrap_or(x.len().min(y.len()));
    let show = |l: &Vec<&str>| l[at.saturating_sub(6)..(at + 6).min(l.len())].join("\n");
    Some(format!("line {at}\nOLD\n{}\nNEW\n{}", show(&x), show(&y)))
}

fn hunt(seed: u64, counts: &mut BTreeMap<&'static str, usize>) {
    let tmp = std::env::temp_dir().canonicalize().unwrap().join(format!("k1313-{}-{seed}", std::process::id()));
    let (root, out) = (tmp.join("root"), tmp.join("beside"));
    for d in [&tmp, &root, &out] { fs::DirBuilder::new().mode(0o700).create(d).unwrap(); }
    fs::write(out.join("lib.js"), "lib").unwrap();
    git(&root, &["init", "-q"]);
    let env = Arc::new(WorktreeEnv::new(root.clone(), tmp.clone(), tmp.clone(), "/usr/bin/git".into(), None, Default::default()).unwrap());
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for _ in 0..5 { rng.next(); }
    let dirs: Vec<String> = ["a", "b", "b/c", "data", "test", "nest", "nest/lib", "a/deep/er", "b2", "way2", "nest2"].map(Into::into).into();
    let mut files: Vec<String> = vec!["package.json".into(), "squeal.config.json".into(), "nest/in.js".into(), "nest/lib/index.js".into(), "link.js".into(), "way/y1.js".into(), "gen/one.js".into(), "b2/z.js".into(), "way2/z.js".into(), "nest2/z.js".into(), "a2/z.js".into()];
    for (i, d) in ["a", "b", "b/c", "data", "a/deep/er", "test"].iter().cycle().take(18).enumerate() { files.push(format!("{d}/{}{}.{}", ["x", "y", "\u{e000}", "\u{10000}"][i % 4], i % 7, ["js", "js", "json", "ts"][i % 4])); }
    let tests: Vec<String> = (0..6).map(|i| format!("test/t{i}.test.js")).collect();
    let odd = ["./a/x1.js", "a//x1.js", "../far.js", "/abs/x.js", "a/", "./", "b/c/", "missing.js", "node_modules/dep/index.js", ".git", ".git/HEAD", ".git/config", ".git/HEAD^{commit}", "data/none.json", "out/lib.js", "nest/lib/", "a\\x1.js", "gen/deep/two.json"].map(String::from).into();
    let mut bed = Bed { rng, root: root.clone(), out, names: HashMap::new(), modules: BTreeMap::new(), dirs, files, tests, odd };
    for p in [bed.files.clone(), bed.tests.clone()].concat() { if p != "link.js" && !p.starts_with("way/") { bed.write(&p); } }
    fs::write(root.join("package.json"), "{\"name\":\"app\"}").unwrap();
    fs::write(root.join(".gitignore"), "node_modules\ngen\n").unwrap();
    fs::create_dir_all(root.join("node_modules/dep")).unwrap();
    fs::write(root.join("node_modules/dep/package.json"), "{\"name\":\"dep\",\"version\":\"1.0.0\"}").unwrap();
    fs::write(root.join("node_modules/dep/index.js"), "1").unwrap();
    if bed.rng.one(2) { fs::write(root.join("node_modules/.package-lock.json"), "{\"lockfileVersion\":3,\"packages\":{\"node_modules/dep\":{\"version\":\"1.0.0\"}}}").unwrap(); }
    symlink(root.join("a/x0.js"), root.join("link.js")).unwrap();
    symlink(root.join("b"), root.join("way")).unwrap();
    let nested = bed.rng.one(3);
    if nested { git(&root.join("nest"), &["init", "-q"]); fs::write(root.join("nest/lib/package.json"), "{\"main\":\"index.js\"}").unwrap(); }
    git(&root, &["add", "-A", "--", "a", "b", "data", "test", "package.json", "link.js", "way", ".gitignore"]);
    let mut world = World { policy: bed.policy(), environments: bed.environments(), closures: vec![], version: 0, other: false, whole: true, part: 0 };
    let fresh = |bed: &mut Bed| -> Vec<Closure> {
        let mut all = vec![];
        for t in bed.tests.clone() { for p in ["app", "unit", "py"] { if bed.rng.one(2) { all.push(bed.closure(p, &t)); } } }
        all
    };
    world.closures = fresh(&mut bed);
    let same = std::env::var("C1313_SAME").is_ok();
    let mut a = old::Side::new(env.clone());
    let (mut b, mut c) = (new::Side::new(env.clone()), old::Side::new(env.clone()));
    let mut story = vec![];
    for step in 0..14 {
        let mut did = vec![];
        if step > 0 {
            for _ in 0..bed.rng.below(3) { did.push(bed.change()); }
            // The walks of the files that changed come anew. Seldom one is left as it was.
            for i in 0..world.closures.len() {
                let stale = world.closures[i].imports.iter().flatten().any(|m| fs::read(root.join(&*m.path)).map(|x| squeal_keys::digest::sha1_hex(&[&x])).unwrap_or_default() != m.sha1);
                if stale && !bed.rng.one(12) || bed.rng.one(9) { let f = world.closures[i].test_file.clone();
                    if bed.rng.one(2) { // the same modules, which now import others
                        let mut rows: Vec<_> = world.closures[i].imports.iter().flatten().cloned().collect();
                        for m in &mut rows { let p = m.path.to_string(); if root.join(&p).is_file() { if bed.rng.one(2) { bed.modules.remove(&p); } *m = bed.module(&p); } }
                        if world.closures[i].imports.is_some() { world.closures[i].imports = Some(rows); }
                        did.push(format!("edges {f:?}"));
                    } else { world.closures[i] = bed.closure(&f.project, &f.path); did.push(format!("walk {f:?}")); } }
            }
            if bed.rng.one(7) { world.policy = bed.policy(); did.push("policy".into()); }
            if bed.rng.one(7) { world.environments = bed.environments(); did.push("environments".into()); }
            if bed.rng.one(9) { world.closures = fresh(&mut bed); did.push("all walks".into()); }
            if bed.rng.one(9) { world.version += 1; did.push("node".into()); }
            world.other = bed.rng.one(7);
            world.whole = !bed.rng.one(6);
            world.part = bed.rng.below(world.closures.len() + 1);
            if bed.rng.one(2) {
                let (r, merge) = (bed.report(), bed.rng.one(2));
                let (x, y) = (a.learn(&r, merge), if same { c.learn(&r, merge) } else { b.learn(&r, merge) });
                assert_eq!(x, y, "seed {seed} step {step} learn");
                did.push(format!("learn {merge}"));
            }
        }
        let foresee = bed.rng.one(2);
        story.push(format!("{step}: {did:?} whole {} other {} foresee {foresee}", world.whole, world.other));
        let (x, done) = a.step(&world, foresee);
        let (y, _) = if same { c.step(&world, foresee) } else { b.step(&world, foresee) };
        if let Some(why) = differ(&x, &y) { panic!("seed {seed} step {step}\n{}\n{why}", story.join("\n")); }
        *counts.entry(if done { "indexes" } else if x.iter().any(|s| s.starts_with("error")) { "errors" } else { "other ends" }).or_default() += 1;
        if done { *counts.entry("keys").or_default() += a.count(); }
        if !done && let Some(e) = x.iter().find(|s| s.starts_with("error") || s.starts_with("pass")) { if std::env::var("C1313_SAY").is_ok() { println!("{seed}/{step} {e}"); } }
        for (what, has) in [("nested", "nested:"), ("links", "/link:"), ("tops", "Top"), ("partial", "//partial"), ("beyond", "a file behind"), ("conflicts", "installed dependency"), ("refused", "squeal-refused"), ("runtime", "squeal-runtime"), ("marked", "squeal-outside-git")] {
            if x.iter().any(|s| s.contains(has)) { *counts.entry(what).or_default() += 1; }
        }
        if nested { *counts.entry("steps with a nested repository").or_default() += 1; }
    }
    drop((a, b, c));
    fs::remove_dir_all(&tmp).unwrap();
}

#[test]
#[ignore = "probe"]
fn old_and_new_say_the_same() {
    let seeds = std::env::var("C1313_SEEDS").unwrap_or("0..40".into());
    let (from, to) = seeds.split_once("..").unwrap();
    let mut counts = BTreeMap::new();
    for seed in from.parse().unwrap()..to.parse().unwrap() { hunt(seed, &mut counts); }
    println!("COMPARED seeds {seeds}: {counts:?}");
}

#[test]
#[ignore]
fn review_shapes() {
    for shape in ["config", "wide", "links", "graph"] {
        let tmp = std::env::temp_dir().canonicalize().unwrap().join(format!("own-{}-{shape}",std::process::id()));
        let root=tmp.join("p");
        for d in [&tmp, &root] {fs::DirBuilder::new().mode(0o700).create(d).unwrap();}
        git(&root,&["init","-q"]);
        let env=Arc::new(WorktreeEnv::new(root.clone(),tmp.clone(),tmp.clone(),"/usr/bin/git".into(),None,Default::default()).unwrap());
        let mut a=old::Side::new(env.clone()); let mut b=new::Side::new(env.clone());
        for d in ["src","nest","test","hidden","src2"] {fs::create_dir(root.join(d)).unwrap();}
        fs::write(tmp.join("ext"),"outside").unwrap();
        for f in ["src/z.js","src2/z.js","nest/n.js","test/a.js","test/b.js","test/c.js","test/d.js","test/e.js","test/f.js"] {fs::write(root.join(f),"ok").unwrap();}
        fs::write(root.join(".gitignore"),"hidden/\n").unwrap();
        git(&root,&["add","test","src",".gitignore"]);
        let mut w=World{policy:squeal_policy::LoadedPolicy::defaults().policy,environments:vec![],closures:vec![],version:10,whole:true,other:false,part:2};
        let mut names:Vec<Arc<str>>=vec!["src/z.js".into(),"nest/n.js".into(),"src2/z.js".into()];
        if shape=="config" {names.extend([Arc::from(".git/config"),Arc::from(".git/HEAD")]);}
        if shape=="wide" {
            for i in 0..1027 {let f=format!("src/{}-{i}",["Å","A\u{30a}","é","e\u{301}","E","e","\u{10000}","\u{e000}"][i%8]);fs::write(root.join(&f),&f).unwrap();names.push(f.into());}
            names.extend([Arc::from("src/"),Arc::from("./"),Arc::from("src"),Arc::from("src//z.js"),Arc::from("./src/z.js"),Arc::from("absent")]);
        }
        if shape=="links" { for f in ["way/z.js","way2/z.js","chain/z.js","out/ext","hidden/alias/z.js"] {names.push(f.into());} }
        let row=|p:&str, bad:bool, flip:bool| Arc::new(FileImports {path:p.into(),sha1:if bad {"bad".into()} else {squeal_keys::digest::sha1_hex(&[b"ok"])},static_paths:if flip {vec![]} else {vec!["src2/z.js".into()]},dynamic:if flip {vec!["src2/z.js".into()]} else {vec![]}});
        for (project, runner) in [("app","vitest"),("unit","node-test"),("py","pytest")] {
            w.environments.push(Environment{runner:RunnerEnvironment{project:project.into(),runner_name:runner.into(),runner_version:"3".into(),adapter_version:"1".into(),resolved_config:format!("{{\"conditions\":[\"{project}\"]}}"),files:vec![]},root:None,observed_loads:runner!="vitest",filters_from:None,optional_files:vec![],elsewhere:(shape=="config").then(||squeal_wire::runner::Places{settings:Some("other".into()),here:vec!["test/a.js".into()],either:vec!["test/b.js".into()],files:vec![]}),walks:None,packages:None,imports:None,roots:None});
            for t in ["test/a.js","test/b.js","test/c.js"] {
                let mut paths=names.clone(); if t.ends_with("b.js") {paths.reverse(); paths.push("src/z.js".into());}
                if shape=="wide" && t.ends_with("c.js") {paths.clear();}
                w.closures.push(Closure {test_file:TestFileRef::new(project,t),paths,packages:None,imports:None,globs:None,own_walk:false});
            }
        }
        for n in 0..12 {
            w.other=n==5; w.whole=n!=3; w.version=10+usize::from(n>=9);
            if shape=="graph" {
                let shared=row("src/z.js",false,(3..8).contains(&n));
                for (i,c) in w.closures.iter_mut().enumerate() {
                    let mut graph=vec![shared.clone(),row("src2/z.js",false,false),row("src/z.js",i==1 && n==7,false)];
                    if (4..7).contains(&n) {graph.swap(0,1);}
                    c.imports=(n!=9).then_some(graph);
                }
            }
            if shape=="links" {
                match n {
                    1=>symlink("src",root.join("way")).unwrap(),2=>symlink("way",root.join("chain")).unwrap(),
                    3=>symlink("../src",root.join("hidden/alias")).unwrap(),4=>symlink("..",root.join("out")).unwrap(),
                    5=>git(&root.join("nest"),&["init","-q"]),6=>fs::rename(root.join("nest/.git"),tmp.join("dotgit")).unwrap(),
                    7=>fs::remove_file(root.join("out")).unwrap(),8=>fs::remove_file(root.join("way")).unwrap(),
                    9=>fs::remove_file(root.join("chain")).unwrap(),10=>fs::remove_file(root.join("hidden/alias")).unwrap(),_=>()
                }
            }
            if shape=="wide" {match n {2=>fs::write(root.join("absent"),"x").unwrap(),4=>{fs::remove_file(root.join("absent")).unwrap();fs::create_dir(root.join("absent")).unwrap();},6=>fs::remove_dir(root.join("absent")).unwrap(),_=>()}}
            if shape=="config" && n==6 {git(&root,&["config","user.name","Changed"]);}
            if n==1 || n==8 {
                let mut entry=object!{"testFile"=>object!{"project"=>"app","path"=>"test/a.js"},"paths"=>array!["src/z.js","src2/z.js","gone","absent"],"modules"=>array!["src/z.js"],"directories"=>array!["","src"]};
                if n==8 { let mut e=entry.as_object().unwrap().clone(); e.insert("forgotten",object!{"paths"=>array!["gone"]});entry=Value::Object(e); }
                let report=object!{"observed"=>array![entry]};
                assert_eq!(a.learn(&report,n==8),b.learn(&report,n==8));
            }
            let (x,done)=a.step(&w,true); let (y,other)=b.step(&w,true);
            if let Some(why)=differ(&x,&y){panic!("shape {shape} step {n}\n{why}");}
            assert_eq!(done,other);
            println!("SHAPE {shape} {n} keys {} {:?}", if done {a.count()} else {0},x.iter().find(|s|s.starts_with("error")||s.starts_with("pass")));
        }
        drop((a,b)); fs::remove_dir_all(&tmp).unwrap();
    }
}
