//! 032-1082. A worktree takes over the walks that another one of the clone
//! made, with a real Vitest and an installation as pnpm makes it.
use super::*;
use squeal_engine::{
    assembly::{WalkMark, WalkPrint, WalkScope, WalkStore},
    outcomes::Decision,
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Closure;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io,
    path::Path,
    sync::{Arc, Mutex},
};

#[path = "shared_walks/late.rs"]
mod late;
#[path = "shared_walks/marks.rs"]
mod marks;
#[path = "pnpm.rs"]
mod pnpm;

const TESTS: usize = 6;

/// Another worktree with the same files.
fn worktree(name: &str) -> Scratch {
    let t = Scratch::new(name);
    for old in ["a.test.mjs", "n.mjs"] {
        fs::remove_file(t.0.join("repo").join(old)).unwrap();
    }
    pnpm::install(&t.0.join("repo"));
    fs::create_dir(t.0.join("repo/src")).unwrap();
    t.write(".gitignore", "node_modules/\n");
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {resolve:{alias:{'~':import.meta.dirname+'/src'}},
          test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
    for n in 0..TESTS {
        t.write(
            &format!("t{n}.test.mjs"),
            &format!(
                "import {{it,expect}} from 'vitest';import v from '~/s{n}';
                 it('works',()=>expect(v).toBeTruthy());"
            ),
        );
        let source = "import all from './all.mjs';export default all;";
        t.write(&format!("src/s{n}.mjs"), source);
    }
    t.write("src/all.mjs", "export default 1;");
    t
}

/// Without an alias: one that can have marks.
fn plain(name: &str) -> Scratch {
    let t = worktree(name);
    no_alias(&t);
    t
}
fn no_alias(t: &Scratch) {
    let config = fs::read_to_string(t.0.join("repo/vitest.config.mjs")).unwrap();
    let (start, end) = (
        config.find("resolve:{alias:{").unwrap(),
        config.find("}},").unwrap(),
    );
    t.write(
        "vitest.config.mjs",
        &format!("{}{}", &config[..start], &config[end + 3..]),
    );
    for n in 0..TESTS {
        let path = t.0.join(format!("repo/t{n}.test.mjs"));
        let text = fs::read_to_string(path).unwrap();
        t.write(&format!("t{n}.test.mjs"), &text.replace("'~/", "'./src/"));
    }
}

type Row = (WalkScope, WalkPrint, Closure);

fn same(c: &Closure) -> Closure {
    Closure {
        test_file: c.test_file.clone(),
        paths: c.paths.clone(),
        packages: c.packages.clone(),
        imports: c.imports.clone(),
        globs: None,
        own_walk: c.own_walk,
    }
}

#[derive(Default)]
struct Store {
    rows: Mutex<Vec<Row>>,
    /// Called at each read, before it answers.
    read: Mutex<Option<Box<dyn FnMut() + Send>>>,
    marks: Mutex<HashMap<PathBuf, HashSet<WalkMark>>>,
}
impl WalkStore for Store {
    fn is_empty(&self) -> bool {
        self.rows.lock().unwrap().is_empty()
    }
    fn read(
        &self,
        scope: &WalkScope,
        files: &HashSet<&TestFileRef>,
    ) -> io::Result<Vec<(WalkPrint, Closure)>> {
        if let Some(read) = &mut *self.read.lock().unwrap() {
            read();
        }
        let rows = self.rows.lock().unwrap();
        let of = |r: &&Row| r.0 == *scope && files.contains(&r.2.test_file);
        Ok(rows
            .iter()
            .rev()
            .filter(of)
            .map(|r| (r.1, same(&r.2)))
            .collect())
    }
    fn write(&self, walks: &[Row]) -> io::Result<()> {
        let new = walks.iter().map(|(s, p, c)| (*s, *p, same(c)));
        self.rows.lock().unwrap().extend(new);
        Ok(())
    }
    fn marks(&self, root: &Path) -> HashSet<WalkMark> {
        let all = self.marks.lock().unwrap();
        all.get(root).cloned().unwrap_or_default()
    }
    fn mark(&self, root: &Path, new: &[WalkMark]) -> io::Result<()> {
        let mut all = self.marks.lock().unwrap();
        all.entry(root.into()).or_default().extend(new);
        Ok(())
    }
}

/// What an engine says of its walks.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<String>>>);
impl Said {
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    #[track_caller]
    fn has(&self, text: &str) {
        let all = self.all();
        assert!(
            all.iter().any(|line| line.contains(text)),
            "{text}: {all:?}"
        );
    }
}

fn start(t: &Scratch, store: Option<&Arc<Store>>) -> (WorktreeEngine, Said) {
    start_with(t.reg(), store)
}
fn start_with(mut reg: Registration, store: Option<&Arc<Store>>) -> (WorktreeEngine, Said) {
    // A runner that starts beside the last write of a file marks nothing.
    std::thread::sleep(Duration::from_millis(100));
    let said = Said::default();
    let log = said.0.clone();
    reg.log_host = Arc::new(move |line| {
        if line.starts_with("walks of test files") {
            log.lock().unwrap().push(line.into());
        }
    });
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    if let Some(store) = store {
        e.share_walks(store.clone());
    }
    (e, said)
}

/// Until each test has a result at its key. Returns the keys.
#[track_caller]
fn settled(e: &mut WorktreeEngine) -> BTreeMap<String, String> {
    until_in(30, || {
        pump(e, 0);
        let s = e.status();
        assert!(s.problem.is_none(), "{s:?}");
        s.ready && !s.running && s.files.len() == TESTS && s.files.iter().all(|f| f.current)
    });
    let files = e.status().files.into_iter();
    files.map(|f| (f.file.path, f.key)).collect()
}

/// The keys of an engine that walks every file itself.
fn alone(t: &Scratch) -> BTreeMap<String, String> {
    let (mut e, _) = start(t, None);
    let keys = settled(&mut e);
    e.shutdown().unwrap();
    keys
}

/// A worktree has made all walks, and they are stored.
fn filled(name: &str) -> (Scratch, Arc<Store>, BTreeMap<String, String>) {
    let (t, store) = (worktree(name), Arc::new(Store::default()));
    let (mut e, said) = start(&t, Some(&store));
    let keys = settled(&mut e);
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end && !said.all().iter().any(|line| line.contains("stored")) {
        std::thread::sleep(Duration::from_millis(4));
    }
    said.has("0 taken over from other worktrees, 0 refused, 0 always made here; 6 made here");
    said.has("6 of 6 stored for other worktrees");
    e.shutdown().unwrap();
    (t, store, keys)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_second_worktree_walks_nothing_and_has_the_same_keys() {
    let (_a, store, keys) = filled("first");
    let b = worktree("second");
    let (mut e, said) = start(&b, Some(&store));
    assert_eq!(settled(&mut e), keys);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here; 0 made here");
    // An edit drops the walk that it reaches, whoever made it.
    b.write("src/new.mjs", "export default 2;");
    b.write(
        "src/s1.mjs",
        "import all from './new.mjs';export default all;",
    );
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        let files = e.status().files;
        let mut moved = files.iter().filter(|f| keys[&f.file.path] != f.key);
        e.status().ready && moved.next().is_some_and(|f| f.current)
    });
    let edited = settled(&mut e);
    b.write("src/new.mjs", "export default 3;");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.status()
            .files
            .iter()
            .any(|f| f.file.path == "t1.test.mjs" && f.key != edited["t1.test.mjs"])
    });
    let last = settled(&mut e);
    e.shutdown().unwrap();
    assert_eq!(last, alone(&b));
}

/// Vite adds a plugin of its own when an agent started it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn walks_are_shared_whoever_started_the_daemon() {
    let (_a, store, keys) = filled("terminal");
    let b = worktree("agent");
    let reg = b.reg();
    let git = "/usr/bin/git".into();
    let reg = b.reg_as(git, reg.cli, &[("CLAUDECODE", "1"), ("CLAUDE_CODE", "1")]);
    let (mut e, said) = start_with(reg, Some(&store));
    assert_eq!(settled(&mut e), keys);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here; 0 made here");
    e.shutdown().unwrap();
}

/// Both walk or both take over, whatever is there when each looks.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_worktrees_that_join_at_once_share() {
    let (_a, full, keys) = filled("before");
    for (store, taken) in [
        (Arc::new(Store::default()), None),
        (full, Some("6 taken over")),
    ] {
        let run = |name: &'static str| {
            let (store, keys) = (store.clone(), keys.clone());
            let join = move || {
                let t = worktree(name);
                let (mut e, said) = start(&t, Some(&store));
                assert_eq!(settled(&mut e), keys, "{name}");
                if let Some(taken) = taken {
                    said.has(taken);
                }
                e.shutdown().unwrap();
            };
            // The name of a thread is part of its folder.
            std::thread::Builder::new()
                .name(name.into())
                .spawn(join)
                .unwrap()
        };
        let both = [run("join-one"), run("join-two")];
        for thread in both {
            thread.join().unwrap();
        }
        // Whoever comes later takes the walks of either.
        until(|| !store.is_empty());
        let t = worktree("join-three");
        let (mut e, said) = start(&t, Some(&store));
        assert_eq!(settled(&mut e), keys);
        said.has("0 refused");
        e.shutdown().unwrap();
    }
}

/// An edit while the store answers, before the files are compared and after.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_take_over_counts() {
    let (_a, store, keys) = filled("source");
    for after in [false, true] {
        let b = worktree(if after { "after" } else { "between" });
        let repo = b.0.join("repo");
        let edit = move || {
            fs::write(repo.join("src/new.mjs"), "export default 2;").unwrap();
            let text = "import all from './new.mjs';export default all;";
            fs::write(repo.join("src/s1.mjs"), text).unwrap();
        };
        let read = Arc::new(Mutex::new(false));
        let seen = read.clone();
        let now = (!after).then(|| edit.clone());
        *store.read.lock().unwrap() = Some(Box::new(move || {
            if let (Some(edit), false) = (&now, *seen.lock().unwrap()) {
                edit();
            }
            *seen.lock().unwrap() = true;
        }));
        let (mut e, _) = start(&b, Some(&store));
        until(|| {
            pump(&mut e, 0);
            *read.lock().unwrap()
        });
        if after {
            // The engine has not looked yet: nothing steps it here.
            std::thread::sleep(Duration::from_millis(300));
            edit();
        }
        e.reconcile();
        until_in(30, || {
            pump(&mut e, 0);
            let files = e.status().files;
            files
                .iter()
                .any(|f| f.file.path == "t1.test.mjs" && f.key != keys["t1.test.mjs"])
        });
        let have = settled(&mut e);
        e.shutdown().unwrap();
        *store.read.lock().unwrap() = None;
        let own = alone(&b);
        assert_eq!(have, own, "after: {after}");
        let moved: Vec<_> = own
            .iter()
            .filter(|(test, key)| keys[*test] != **key)
            .collect();
        assert_eq!(moved.len(), 1);
    }
}

/// Three files that only the second worktree has, and that no path of the walks
/// in the first one names: two behind an alias, where the runner told of a package
/// `~` or `opt`, and the source of a script that `twin.js.jsx` had answered for.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_only_this_worktree_has_is_not_left_out() {
    let gaps = |name: &str| {
        let t = worktree(name);
        let test = |code: &str| format!("import {{it}} from 'vitest';{code};it('works',()=>{{}});");
        t.write("t0.test.mjs", &test("import('~/later').catch(()=>0)"));
        t.write("t1.test.mjs", &test("import '~/user'"));
        t.write("t2.test.mjs", &test("import('opt/gone').catch(()=>0)"));
        // A package of the workspace, where the package manager links it.
        t.write(
            "vitest.config.mjs",
            "export default {resolve:{alias:{'~':import.meta.dirname+'/src',
              opt:import.meta.dirname+'/node_modules/own'}},
              test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
        );
        let own = t.0.join("repo/packages/own");
        fs::create_dir_all(&own).unwrap();
        t.write("packages/own/package.json", r#"{"name":"own"}"#);
        let link = t.0.join("repo/node_modules/own");
        std::os::unix::fs::symlink("../packages/own", link).unwrap();
        t.write("src/user.ts", "import './twin.js';");
        t.write("src/twin.js.jsx", "export default 1;");
        t
    };
    let (a, store) = (gaps("lacks"), Arc::new(Store::default()));
    let (mut e, said) = start(&a, Some(&store));
    settled(&mut e);
    until_in(10, || said.all().iter().any(|line| line.contains("stored")));
    e.shutdown().unwrap();
    let b = gaps("has");
    b.write("src/later.mjs", "export default 1;");
    b.write("src/twin.ts", "export default 1;");
    b.write("packages/own/gone.mjs", "export default 1;");
    let (mut e, said) = start(&b, Some(&store));
    let keys = settled(&mut e);
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
    said.has("walks of test files: 3 taken over from other worktrees");
}

/// The runner names the package `ui` of `ui?local/later`, and `kit` of
/// `kit?later`. What the alias itself leads to tells of no file here. The others
/// it tells as a module of Node, as paths that the alias has nothing to do with,
/// and not at all.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_alias_that_reads_as_something_else_is_not_left_out() {
    let mut wrong = vec![];
    for (n, find, to, from) in [
        (0, "'ui?local'", "/src", "ui?local/later"),
        (1, r"/^kit\?(.+)$/", "/src/$1.mjs", "kit?later"),
        (2, "'util'", "/src", "util/later"),
        (3, r"/^\.\/virt-(.*)$/", "/src/$1.mjs", "./virt-later"),
        (4, r"/^\/app\/(.*)$/", "/src/$1.mjs", "/app/later"),
        (5, r"/^app:(.*)$/", "/src/$1.mjs", "app:later"),
        (6, r"/^\/@app\/(.*)$/", "/src/$1.mjs", "/@app/later"),
    ] {
        let gaps = |name: &str| {
            let t = worktree(&format!("{name}{n}"));
            let test = format!(
                "import {{it}} from 'vitest';import('{from}').catch(()=>0);it('works',()=>{{}});"
            );
            t.write("t0.test.mjs", &test);
            let config = format!(
                "export default {{resolve:{{alias:[{{find:{find},replacement:import.meta.dirname+'{to}'}}]}},
                  test:{{cache:false,include:['*.test.mjs'],maxWorkers:2}}}};"
            );
            t.write("vitest.config.mjs", &config);
            t
        };
        let (a, store) = (gaps("query-lacks"), Arc::new(Store::default()));
        let (mut e, said) = start(&a, Some(&store));
        settled(&mut e);
        until_in(10, || said.all().iter().any(|line| line.contains("stored")));
        e.shutdown().unwrap();
        let b = gaps("query-has");
        b.write("src/later.mjs", "export default 1;");
        let (mut e, said) = start(&b, Some(&store));
        let keys = settled(&mut e);
        e.shutdown().unwrap();
        // Only the walk that can lack the file is made here.
        said.has("walks of test files: 5 taken over from other worktrees");
        // Not even until the confirmation finds that it is another one.
        let corrected = |line: &String| line.contains("is another here");
        if keys != alone(&b) || said.all().iter().any(corrected) {
            wrong.push(find);
        }
    }
    assert_eq!(wrong, [""; 0]);
}

/// Vite writes the imports of these from the files that are there. No path of
/// the walk names a file that only the other worktree has.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_module_that_imports_what_a_folder_holds_is_walked_in_each_worktree() {
    let lists = |name: &str| {
        let t = worktree(name);
        fs::create_dir(t.0.join("repo/src/x")).unwrap();
        t.write("src/x/a.mjs", "export default 'a';");
        for (n, file, list) in [
            (0, "typed.ts", "(import.meta as any).glob('./x/*.mjs')"),
            (1, "lines.ts", "import.meta\n  .glob('./x/*.mjs')"),
            (
                2,
                "named.mjs",
                "(n)=>import(/* any: \"x\" */ `./x/${n}.mjs`)",
            ),
        ] {
            t.write(&format!("src/{file}"), &format!("export default {list};"));
            let source = format!("import all from './{file}';export default all;");
            t.write(&format!("src/s{n}.mjs"), &source);
        }
        t
    };
    let (a, store) = (lists("lists"), Arc::new(Store::default()));
    let (mut e, _) = start(&a, Some(&store));
    let before = settled(&mut e);
    until_in(10, || !store.is_empty());
    e.shutdown().unwrap();
    let b = lists("more");
    b.write("src/x/b.mjs", "export default 'b';");
    let (mut e, said) = start(&b, Some(&store));
    let keys = settled(&mut e);
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
    said.has("3 taken over from other worktrees, 0 refused, 3 always made here");
    for (test, key) in &keys {
        let lists = ["t0.", "t1.", "t2."].iter().any(|t| test.starts_with(t));
        assert_eq!(before[test] != *key, lists, "{test}");
    }
}

/// The import of one source leads nowhere in the first worktree and to a file
/// in the second. The look before the first key finds that file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_import_that_led_nowhere_is_looked_for() {
    let loose = |name: &str| {
        let t = worktree(name);
        let source = "export default await import('./gone.mjs').then(m=>m.default,()=>'none');";
        t.write("src/s0.mjs", source);
        t
    };
    let walked = |t: &Scratch| {
        let store = Arc::new(Store::default());
        let (mut e, said) = start(t, Some(&store));
        let keys = settled(&mut e);
        until_in(10, || said.all().iter().any(|line| line.contains("stored")));
        said.has("6 of 6 stored for other worktrees");
        e.shutdown().unwrap();
        (store, keys)
    };
    let (store, before) = walked(&loose("nowhere-one"));
    let same = loose("nowhere-same");
    let (mut e, said) = start(&same, Some(&store));
    assert_eq!(settled(&mut e), before);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here");
    e.shutdown().unwrap();

    let b = loose("nowhere-two");
    b.write("src/gone.mjs", "export default 'here';");
    let (_, keys) = walked(&b);
    assert_ne!(keys["t0.test.mjs"], before["t0.test.mjs"]);
    let (mut e, said) = start(&b, Some(&store));
    assert_eq!(settled(&mut e), keys);
    said.has("5 taken over from other worktrees, 1 refused, 0 always made here");
    e.shutdown().unwrap();
}

/// Resolves by a file that no key and no print holds: the filter does not see a
/// plugin that changes another one when the settings are read. It has the name of
/// a plugin whose code was read, or none of its walks would be remembered.
const HIDDEN: &str = "import {existsSync,readFileSync} from 'node:fs';
 const at=import.meta.dirname;
 export default {resolve:{alias:{'~':at+'/src'}},
  plugins:[{name:'vite:react-refresh',configResolved(c){
   const alias=c.plugins.find(p=>p.name==='alias'),old=alias.resolveId;
   const next=old?.handler??old;
   alias.resolveId=async function(id,...rest){
    if(id==='./pick.mjs'&&existsSync(at+'/node_modules/.slow'))
     await new Promise(done=>setTimeout(done,1500));
    const to=id==='./pick.mjs'&&at+'/src/'+readFileSync(at+'/node_modules/.pick','utf8')+'.mjs';
    if(to&&existsSync(to))return to;
    return next?.call(this,id,...rest);
   };
  }}],
  test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};";

/// Three tests read what `pick.mjs` leads to, which is `to` here.
fn picks(name: &str, to: &str) -> Scratch {
    let t = worktree(name);
    t.write("vitest.config.mjs", HIDDEN);
    t.write("node_modules/.pick", to);
    for file in ["one", "two", "pick"] {
        t.write(
            &format!("src/{file}.mjs"),
            &format!("export default '{file}';"),
        );
    }
    for n in 0..3 {
        let source = "import all from './pick.mjs';export default all;";
        t.write(&format!("src/s{n}.mjs"), source);
    }
    t
}
fn picked(name: &str) -> (Scratch, Arc<Store>, BTreeMap<String, String>) {
    let (a, store) = (picks(name, "one"), Arc::new(Store::default()));
    let (mut e, _) = start(&a, Some(&store));
    let keys = settled(&mut e);
    until_in(10, || !store.is_empty());
    e.shutdown().unwrap();
    (a, store, keys)
}
/// Each wrong walk is found at most once: a run that ends meanwhile can make its
/// file walked again before.
#[track_caller]
fn corrected(said: &Said) {
    said.has("all confirmed here");
    let all = said.all();
    for n in 0..TESTS {
        let of = format!("the one of t{n}.test.mjs is another here");
        let found = all.iter().filter(|line| line.contains(&of)).count();
        assert!(found <= usize::from(n < 3), "{of}: {all:?}");
    }
    assert!(
        all.iter().any(|line| line.contains("another here")),
        "{all:?}"
    );
}
/// Until each walk is one of this worktree.
#[track_caller]
fn confirmed(e: &mut WorktreeEngine) -> BTreeMap<String, String> {
    until_in(30, || {
        pump(e, 0);
        e.unconfirmed() == 0 && e.status().ready
    });
    settled(e)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_wrong_walk_gives_the_first_key_and_is_corrected() {
    let (_a, store, one) = picked("pick-one");
    let b = picks("pick-two", "two");
    let (mut e, said) = start(&b, Some(&store));
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    said.has("6 taken over from other worktrees");
    let first = e.status().files.into_iter();
    let first: BTreeMap<_, _> = first.map(|f| (f.file.path, f.key)).collect();
    assert_eq!(first, one, "the first answer");
    assert!(e.unconfirmed() > 0);
    assert!(!e.quiet().unwrap(), "a rest before the walks are confirmed");
    let keys = confirmed(&mut e);
    corrected(&said);
    assert!(e.quiet().unwrap());
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
    for (test, key) in &keys {
        let picks = ["t0.", "t1.", "t2."].iter().any(|t| test.starts_with(t));
        assert_eq!(one[test] != *key, picks, "{test}");
    }
}

/// The look cannot see that the import leads to a file here: the confirmation
/// finds it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_import_that_led_nowhere_is_found_by_the_confirmation() {
    let loose = |name: &str, to: &str| {
        let t = picks(name, to);
        fs::remove_file(t.0.join("repo/src/pick.mjs")).unwrap();
        for n in 0..3 {
            let source = "export default await import('./pick.mjs').then(m=>m.default,()=>'none');";
            t.write(&format!("src/s{n}.mjs"), source);
        }
        t
    };
    let (a, store) = (loose("unseen-one", "none"), Arc::new(Store::default()));
    let (mut e, said) = start(&a, Some(&store));
    let nowhere = settled(&mut e);
    until_in(10, || said.all().iter().any(|line| line.contains("stored")));
    said.has("6 of 6 stored for other worktrees");
    e.shutdown().unwrap();

    let b = loose("unseen-two", "two");
    let (mut e, said) = start(&b, Some(&store));
    let keys = confirmed(&mut e);
    said.has("6 taken over from other worktrees");
    corrected(&said);
    e.shutdown().unwrap();
    assert_ne!(keys, nowhere);
    assert_eq!(keys, alone(&b));
}

/// Only the right walk knows the file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_before_the_confirmation_is_found_by_it() {
    let (_a, store, _) = picked("edit-one");
    let b = picks("edit-two", "two");
    let (mut e, _) = start(&b, Some(&store));
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    assert!(e.unconfirmed() > 0);
    b.write("src/two.mjs", "export default 'edited';");
    e.reconcile();
    let keys = confirmed(&mut e);
    b.write("src/two.mjs", "export default 'again';");
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        let files = e.status().files;
        files.iter().any(|f| f.key != keys[&f.file.path])
    });
    let last = settled(&mut e);
    e.shutdown().unwrap();
    assert_eq!(last, alone(&b));
}

/// No walk that was not made here is stored, and a start after it goes on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_daemon_that_ends_before_confirms_after_its_next_start() {
    let (_a, store, one) = picked("stop-one");
    let had = store.rows.lock().unwrap().len();
    let b = picks("stop-two", "two");
    let (mut e, _) = start(&b, Some(&store));
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    assert!(e.unconfirmed() > 0);
    e.shutdown().unwrap();
    assert_eq!(store.rows.lock().unwrap().len(), had);
    let (mut e, said) = start(&b, Some(&store));
    let keys = confirmed(&mut e);
    said.has("6 taken over from other worktrees");
    corrected(&said);
    e.shutdown().unwrap();
    assert_ne!(keys, one);
    assert_eq!(keys, alone(&b));
}

/// Runs every test in `b`: which results at the key of the wrong walk were
/// dropped, and which were saved too early or at that key.
fn saved(
    b: &Scratch,
    store: &Arc<Store>,
    one: &BTreeMap<String, String>,
) -> (HashSet<String>, Vec<String>) {
    let (mut e, _) = start(b, Some(store));
    let (mut runs, mut dropped, mut wrong) = (0, HashSet::new(), vec![]);
    until_in(60, || {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write {
                for file in &batch.files {
                    let path = &file.file.path;
                    let picks = ["t0.", "t1.", "t2."].iter().any(|t| path.starts_with(t));
                    let old = picks && one[path] == file.key;
                    if file.decision != Decision::Accepted {
                        if old && file.decision == Decision::Stale {
                            dropped.insert(path.clone());
                        }
                        continue;
                    }
                    runs += 1;
                    if old || e.has_unconfirmed(&file.file) {
                        wrong.push(path.clone());
                    }
                }
            }
            e.ack(token).unwrap();
        }
        let s = e.status();
        e.unconfirmed() == 0 && s.ready && !s.running && s.files.iter().all(|f| f.current)
    });
    let keys: BTreeMap<_, _> = (e.status().files.into_iter())
        .map(|f| (f.file.path, f.key))
        .collect();
    e.shutdown().unwrap();
    assert!(runs >= TESTS, "{runs}");
    for test in ["t0.test.mjs", "t1.test.mjs", "t2.test.mjs"] {
        assert_ne!(keys[test], one[test], "{test}");
    }
    (dropped, wrong)
}

/// Every result is saved at the key of a walk that was made here.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_result_is_saved_before_the_walks_of_its_files_are_confirmed() {
    let (_a, store, one) = picked("save-one");
    let b = picks("save-two", "two");
    assert_eq!(saved(&b, &store, &one).1, Vec::<String>::new());
}

/// The run ends first. Its result is of the key of the wrong walk.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_result_whose_walk_turns_out_different_is_dropped() {
    let (_a, store, one) = picked("drop-one");
    let b = picks("drop-two", "two");
    b.write("node_modules/.slow", "");
    let (dropped, wrong) = saved(&b, &store, &one);
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(dropped.len(), 3, "{dropped:?}");
}

/// 032-1085: the other worktree stores its results after this one has listed.
/// They count for the first keys as those of the first look do, and go with a
/// walk that turns out different.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_result_stored_later_does_not_outlive_a_walk_that_turns_out_different() {
    let (a, store) = (picks("later-one", "one"), Arc::new(Store::default()));
    let (mut e, _) = start(&a, Some(&store));
    let one = settled(&mut e);
    let files = e.status().files.into_iter();
    let results: HashMap<_, _> = files.map(|f| (f.file, f.known.unwrap())).collect();
    until_in(10, || !store.is_empty());
    e.shutdown().unwrap();

    let b = picks("later-two", "two");
    let (mut e, _) = start(&b, Some(&store));
    let stored = Arc::new(Mutex::new(false));
    let (there, known) = (stored.clone(), results.clone());
    e.dormant_results(move |asked| {
        let mut found = HashMap::new();
        for (file, key) in asked.iter().filter(|_| *there.lock().unwrap()) {
            let result = known.get(file);
            let result = result.filter(|k| k.key.as_ref() == Some(key));
            found.extend(result.map(|k| (file.clone(), k.clone())));
        }
        Ok(found)
    });
    // Nothing is confirmed while somebody waits, and nothing runs here.
    e.set_asked(true);
    let step = |e: &mut WorktreeEngine, now: u64| {
        e.step_with(now, 1000 + now as i64, |_| None, |_| {})
            .unwrap();
        if let Some((token, write)) = e.pending() {
            assert!(!matches!(write, Write::Results(_)));
            e.ack(token).unwrap();
        }
    };
    let current = |e: &WorktreeEngine| -> HashSet<String> {
        let files = e.status().files.into_iter().filter(|f| f.current);
        files.map(|f| f.file.path).collect()
    };
    until_in(30, || {
        step(&mut e, 0);
        e.status().ready
    });
    assert_eq!(e.unconfirmed(), TESTS);
    assert_eq!(current(&e), HashSet::new());

    *stored.lock().unwrap() = true;
    let told: Vec<_> = results
        .iter()
        .map(|(f, k)| (f.clone(), k.key.clone().unwrap()))
        .collect();
    e.stored_elsewhere(0, Some(&told), false);
    until_in(30, || {
        step(&mut e, 3000);
        e.take_later(3000);
        e.status().ready && current(&e).len() == TESTS
    });
    assert_eq!(e.unconfirmed(), TESTS);

    e.set_asked(false);
    until_in(30, || {
        step(&mut e, 3000);
        e.unconfirmed() == 0 && e.status().ready
    });
    let same = (3..TESTS).map(|n| format!("t{n}.test.mjs"));
    assert_eq!(current(&e), same.collect());
    for f in e.status().files {
        let differs = ["t0.", "t1.", "t2."]
            .iter()
            .any(|t| f.file.path.starts_with(t));
        assert_eq!(f.key != one[&f.file.path], differs, "{}", f.file.path);
    }
    e.shutdown().unwrap();
}

/// A listing of more files than `over` has a first part with an edit's tests.
fn start_first(b: &Scratch, store: &Arc<Store>, over: usize) -> (WorktreeEngine, Said) {
    let mut reg = b.reg();
    reg.whole_listing = over;
    start_with(reg, Some(store))
}
/// Until a run has ended whose files wait for their walks.
fn held(e: &mut WorktreeEngine) {
    until_in(30, || {
        pump(e, 0);
        let s = e.control();
        s.settling && e.unconfirmed() > 0
    });
}

/// It runs and is saved before anything is confirmed.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_waits_for_no_walk() {
    let (a, store, one) = picked("first-one");
    let b = picks("first-two", "two");
    fs::remove_file(b.0.join("repo/t0.test.mjs")).unwrap();
    let (mut e, _) = start_first(&b, &store, 3);
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    let test = fs::read_to_string(a.0.join("repo/t0.test.mjs")).unwrap();
    b.write("t0.test.mjs", &test);
    e.reconcile();
    let keys = confirmed(&mut e);
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
    assert_ne!(keys, one);
}

/// The edited source has the name of a test that does not load it. The first
/// part walks that test, and is given up as no test of the edit. The listing
/// after it goes on from the walks that were taken over.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_first_part_keeps_no_walk_that_was_taken_over() {
    let (_a, store, _) = picked("early-one");
    let b = picks("early-two", "two");
    b.write("src/t0.mjs", "export default 0;");
    let (mut e, _) = start_first(&b, &store, 3);
    until_in(30, || {
        pump(&mut e, 0);
        e.unconfirmed() == TESTS
    });
    assert!(!e.status().ready);
    b.write("src/t0.mjs", "export default 1;");
    let own = alone(&b);
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    for f in e.status().files {
        let known = e.has_unconfirmed(&f.file) || f.key == own[&f.file.path];
        assert!(known, "{}", f.file.path);
    }
    assert_eq!(confirmed(&mut e), own);
    e.shutdown().unwrap();
}

/// Nothing confirms a walk after a stop, so its runs are not kept for that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_stop_waits_for_no_walk() {
    let (_a, store, one) = picked("end-one");
    let b = picks("end-two", "two");
    b.write("node_modules/.slow", "");
    let (mut e, _) = start(&b, Some(&store));
    held(&mut e);
    e.stop_runs().unwrap();
    let mut wrong = 0;
    until_in(3, || {
        for file in pump(&mut e, 0).into_iter().flat_map(|batch| batch.files) {
            let path = &file.file.path;
            let picks = ["t0.", "t1.", "t2."].iter().any(|t| path.starts_with(t));
            let saved = file.decision == Decision::Accepted;
            wrong += usize::from(saved && picks && one[path] == file.key);
        }
        !e.has_unsaved_runs()
    });
    assert_eq!(wrong, 0);
    e.shutdown().unwrap();
}

/// The run that waits is the only one that would ask it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_runner_that_ends_before_the_walks_are_confirmed_starts_again() {
    let (_a, store, _) = picked("dead-one");
    let b = picks("dead-two", "two");
    b.write("node_modules/.slow", "");
    let (mut e, _) = start(&b, Some(&store));
    held(&mut e);
    for pid in e.status().hosts {
        let kill = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
        assert!(kill.unwrap().success());
    }
    // The engine finds its end and the unanswered walks at the same look.
    std::thread::sleep(Duration::from_millis(500));
    fs::remove_file(b.0.join("repo/node_modules/.slow")).unwrap();
    let begin = Instant::now();
    until_in(40, || {
        pump(&mut e, begin.elapsed().as_millis() as u64);
        let s = e.status();
        let all = s.files.len() == TESTS && s.files.iter().all(|f| f.current);
        e.unconfirmed() == 0 && s.ready && !s.running && all
    });
    let keys: BTreeMap<_, _> = (e.status().files.into_iter())
        .map(|f| (f.file.path, f.key))
        .collect();
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
}

/// Whoever waits for an answer has the runner. A file that somebody asks about
/// comes first all the same.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_confirmation_gives_way_to_a_question_and_starts_with_named_files() {
    let (_a, store, one) = picked("ask-one");
    let b = picks("ask-two", "two");
    let (mut e, _) = start(&b, Some(&store));
    e.hold_until(Some(u64::MAX));
    e.set_asked(true);
    until_in(30, || {
        pump(&mut e, 0);
        e.status().ready
    });
    for _ in 0..200 {
        pump(&mut e, 0);
    }
    assert_eq!(e.unconfirmed(), TESTS);
    let named = TestFileRef::new("", "t1.test.mjs");
    e.await_files(&[(named.clone(), one["t1.test.mjs"].clone())]);
    until_in(10, || {
        pump(&mut e, 0);
        !e.has_unconfirmed(&named) && e.status().ready
    });
    assert_eq!(e.unconfirmed(), TESTS - 1);
    let files = e.status().files;
    let key = files.iter().find(|f| f.file == named).unwrap();
    assert_ne!(key.key, one["t1.test.mjs"]);
    e.set_asked(false);
    until_in(10, || {
        pump(&mut e, 0);
        e.unconfirmed() == 0 && e.status().ready
    });
    e.shutdown().unwrap();
}
