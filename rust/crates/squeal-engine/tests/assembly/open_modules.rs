//! 032-701: a `node_modules` that Git does not ignore. Only an installation
//! counts there, as with the usual `.gitignore`.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Git {
    Ignores,
    Shows,
    Holds,
}
fn git(t: &Scratch, args: &[&str]) {
    let mut git = Command::new("/usr/bin/git");
    git.current_dir(t.0.join("repo"))
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1");
    git.args(["-c", "user.name=test", "-c", "user.email=test@example.org"]);
    assert!(git.args(args).status().unwrap().success());
}
fn put(t: &Scratch, path: &str, text: &str) {
    let at = t.0.join("repo").join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}
fn commit(t: &Scratch, state: Git, modules: &str) {
    if let Git::Ignores = state {
        t.write(".gitignore", "node_modules/\n");
    }
    git(t, &["add", "."]);
    if let Git::Shows = state {
        git(t, &["rm", "-rq", "--cached", modules]);
    }
    git(t, &["commit", "-qm", "first"]);
}

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    from: Instant,
    said: Vec<String>,
    edits: usize,
}
impl Bed {
    fn step(&mut self) {
        let now = self.from.elapsed().as_millis() as u64;
        for f in pump(&mut self.e, now).into_iter().flat_map(|b| b.files) {
            let of = f.states.first().map(|s| s.outcome);
            self.said
                .push(format!("{} {:?} {of:?}", f.file.path, f.decision));
        }
        assert!(self.e.status().problem.is_none(), "{:?}", self.e.status());
    }
    /// All that is said until nothing more is due.
    fn rest(&mut self) -> Vec<String> {
        let mut since = Instant::now();
        until(|| {
            self.step();
            if !self.e.control().ready || self.e.status().running {
                since = Instant::now();
            }
            since.elapsed() > Duration::from_millis(700)
        });
        let mut said = std::mem::take(&mut self.said);
        let old = self.e.status().files.into_iter().filter(|f| !f.current);
        said.extend(old.map(|f| format!("{} is not current", f.file.path)));
        said
    }
}

impl Bed {
    /// An edit starts a run, and `change` is there before it ends.
    fn during(&mut self, base: &str, change: &dyn Fn(&Scratch)) -> Vec<String> {
        let [entered, gate] = ["entered", "gate"].map(|n| self.t.0.join(n));
        let _ = fs::remove_file(&entered);
        fs::write(&gate, "").unwrap();
        self.edits += 1;
        let text = format!("export default {};", self.edits);
        put(&self.t, &format!("{base}n.mjs"), &text);
        self.e.reconcile();
        until(|| {
            self.step();
            entered.exists()
        });
        change(&self.t);
        self.e.reconcile();
        fs::remove_file(&gate).unwrap();
        self.rest()
    }
}

/// What version `n` of the package leaves, without the installer's own list.
fn package(t: &Scratch, base: &str, n: u8) {
    let at = format!("{base}node_modules/dep");
    put(
        t,
        &format!("{at}/index.js"),
        &format!("export default {n};"),
    );
    let json = format!(r#"{{"name":"dep","version":"{n}.0.0","type":"module"}}"#);
    put(t, &format!("{at}/package.json"), &json);
    put(t, &format!("{at}/lib/data.json"), "1");
}
fn install(t: &Scratch, base: &str, n: u8) {
    package(t, base, n);
    let list = format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#);
    put(t, &format!("{base}node_modules/.package-lock.json"), &list);
}
/// What tools keep below it, another content each time.
fn caches(t: &Scratch, base: &str, n: u8) {
    for name in [
        ".vite/vitest/da39/results.json",
        &format!(".vite/deps/chunk-{n}.js"),
        ".cache/tool/state",
        ".vitest/last",
        "dep/node_modules/.cache/state",
    ] {
        put(t, &format!("{base}node_modules/{name}"), &n.to_string());
    }
}

/// `config` replaces the usual one.
fn bed(state: Git, base: &str, config: Option<&str>) -> Bed {
    let t = Scratch::new(&format!("{state:?}"));
    if let Some(config) = config {
        t.write("squeal.config.json", config);
    }
    let test = "import test from 'node:test';import n from 'dep';import m from './n.mjs';
import {existsSync,writeFileSync} from 'node:fs';
test('works',async()=>{writeFileSync(process.env.HOME+'/entered','');
while(existsSync(process.env.HOME+'/gate')) await new Promise(r=>setTimeout(r,10));
if(n!==1)throw Error('wrong')});";
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    put(&t, &format!("{base}a.test.mjs"), test);
    put(&t, &format!("{base}n.mjs"), "export default 1;");
    caches(&t, base, 1);
    // Last, as npm does: a list older than a package's folder is not believed.
    install(&t, base, 1);
    commit(&t, state, &format!("{base}node_modules"));
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    Bed {
        t,
        e,
        from: Instant::now(),
        said: vec![],
        edits: 1,
    }
}

/// Each step with what it made run.
fn story(state: Git, base: &str) -> Vec<(&'static str, Vec<String>)> {
    let mut b = bed(state, base, None);
    let mut steps = vec![("start", b.rest())];
    caches(&b.t, base, 2);
    b.e.reconcile();
    steps.push(("caches", b.rest()));

    let said = b.during(base, &|t| caches(t, base, 3));
    steps.push(("caches during a run", said));
    let said = b.during(base, &|t| package(t, base, 1));
    steps.push(("a package's file during a run", said));
    package(&b.t, base, 2);
    b.e.reconcile();
    steps.push(("a hand edit", b.rest()));
    // The folder is newer than the installer's list now, which npm then doubts.
    put(&b.t, &format!("{base}node_modules/dep/new.js"), "1");
    b.e.reconcile();
    steps.push(("a new file in a package", b.rest()));
    install(&b.t, base, 3);
    b.e.reconcile();
    steps.push(("an install", b.rest()));
    let said = b.during(base, &|t| install(t, base, 1));
    steps.push(("an install during a run", said));
    b.e.shutdown().unwrap();
    steps
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn only_an_installation_counts() {
    let usual = story(Git::Ignores, "");
    let pass = vec!["a.test.mjs Accepted Some(Pass)".to_owned()];
    let fail = vec!["a.test.mjs Accepted Some(Fail)".to_owned()];
    assert_eq!(
        usual[..7],
        [
            ("start", pass.clone()),
            ("caches", vec![]),
            ("caches during a run", pass.clone()),
            ("a package's file during a run", pass.clone()),
            ("a hand edit", vec![]),
            ("a new file in a package", fail.clone()),
            ("an install", fail),
        ]
    );
    assert_eq!(usual[7].1.last(), pass.last(), "{usual:?}");
    assert_eq!(story(Git::Shows, ""), usual);
    assert_eq!(story(Git::Holds, ""), usual);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_nested_package_is_no_different() {
    let usual = story(Git::Ignores, "packages/one/");
    assert_eq!(usual[1], ("caches", vec![]));
    assert_eq!(story(Git::Shows, "packages/one/"), usual);
    assert_eq!(story(Git::Holds, "packages/one/"), usual);
}

/// Vitest writes the durations of a run below `node_modules` as it ends.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_has_a_result_from_its_first_run_on() {
    for state in [Git::Shows, Git::Holds] {
        let t = Scratch::new(&format!("{state:?}"));
        discovery::install(&t);
        fs::remove_file(t.0.join("repo/.gitignore")).unwrap();
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
        );
        t.write("vitest.config.mjs", "export default {test:{}};");
        t.write("a.test.js", "import {expect,it} from 'vitest';import n from './n.mjs';it('a',()=>expect(n).toBeGreaterThan(0));");
        commit(&t, state, "node_modules");
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut b = Bed {
            t,
            e,
            from: Instant::now(),
            said: vec![],
            edits: 1,
        };
        let pass = ["a.test.js Accepted Some(Pass)"];
        assert_eq!(b.rest(), pass, "{state:?}");
        let wrote = b.t.0.join("repo/node_modules/.vite/vitest");
        assert!(wrote.exists(), "Vitest keeps nothing here any more");
        for n in 2..4 {
            b.t.write("n.mjs", &format!("export default {n};"));
            b.e.reconcile();
            assert_eq!(b.rest(), pass, "{state:?}");
        }
        b.e.shutdown().unwrap();
    }
}

/// A glob that names it takes its files if git ignores them (032-717). If git
/// lists them they are in no key, as in the stable (`closure.ts`), so they need
/// no look either.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_declared_input_below_it_counts_only_where_git_ignores_it() {
    let config = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":["node_modules/dep/**","**/*.json"]}"#;
    let pass = ["a.test.mjs Accepted Some(Pass)"];
    for state in [Git::Ignores, Git::Shows, Git::Holds] {
        let mut b = bed(state, "", Some(config));
        assert_eq!(b.rest(), pass);
        let key = |b: &Bed| b.e.status().files[0].key.clone();
        let remove = |t: &Scratch, path: &str| fs::remove_file(t.0.join("repo").join(path));
        for path in ["node_modules/dep/lib/new.json", "data/new.json"] {
            let counts = path.starts_with("data") || matches!(state, Git::Ignores);
            let before = key(&b);
            put(&b.t, path, "1");
            b.e.reconcile();
            let said = b.rest();
            assert_eq!(!said.is_empty(), counts, "{state:?} {path}: {said:?}");
            assert_eq!(key(&b) != before, counts, "{state:?} {path}");
            remove(&b.t, path).unwrap();
            b.e.reconcile();
            b.rest();
            assert_eq!(key(&b), before, "{state:?} {path}");
            let added = b.during("", &|t| put(t, path, "1"));
            let gone = b.during("", &|t| remove(t, path).unwrap());
            for said in [added, gone] {
                assert_eq!(said.len() > 1, counts, "{state:?} {path}: {said:?}");
                assert_eq!(said.last().unwrap(), pass[0]);
            }
        }
        b.e.shutdown().unwrap();
    }
}
