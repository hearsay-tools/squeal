//! 032-1082. A worktree takes over the walks that another one of the clone
//! made, with a real Vitest and an installation as pnpm makes it.
use super::*;
use squeal_engine::assembly::{WalkPrint, WalkScope, WalkStore};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Closure;
use std::{
    collections::{BTreeMap, HashSet},
    io,
    os::unix::fs::symlink,
    path::Path,
    sync::{Arc, Mutex},
};

const TESTS: usize = 6;

/// Vitest and what it needs, as pnpm links them. A package outside the
/// worktree is one that nothing compares, so a link to the one of this
/// repository would share nothing. The bytes are hard links.
fn install(t: &Scratch) {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
    let new = t.0.join("repo/node_modules");
    fs::create_dir_all(new.join(".pnpm")).unwrap();
    let vitest = fs::read_link(own.join("vitest")).unwrap();
    let mut open = vec![vitest.components().nth(1).unwrap().as_os_str().to_owned()];
    let mut done = HashSet::new();
    while let Some(package) = open.pop() {
        if !done.insert(package.clone()) {
            continue;
        }
        let (from, to) = (
            own.join(".pnpm").join(&package),
            new.join(".pnpm").join(&package),
        );
        let store = own.join(".pnpm").canonicalize().unwrap();
        copy(&from, &to, &mut |link| {
            // Only what the package needs, not its own commands.
            if let Ok(real) = link.canonicalize()
                && let Ok(inside) = real.strip_prefix(&store)
            {
                open.push(inside.components().next().unwrap().as_os_str().to_owned());
            }
        });
    }
    symlink(vitest, new.join("vitest")).unwrap();
    // Without it nothing tells which packages these are.
    let lock = ".pnpm/lock.yaml";
    fs::copy(own.join(lock), new.join(lock)).unwrap();
}
fn copy(from: &Path, to: &Path, linked: &mut impl FnMut(&Path)) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (kind, to) = (entry.file_type().unwrap(), to.join(entry.file_name()));
        if kind.is_symlink() {
            linked(&entry.path());
            symlink(fs::read_link(entry.path()).unwrap(), to).unwrap();
        } else if kind.is_dir() {
            copy(&entry.path(), &to, linked);
        } else if fs::hard_link(entry.path(), &to).is_err() {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// Another worktree with the same files.
fn worktree(name: &str) -> Scratch {
    let t = Scratch::new(name);
    for old in ["a.test.mjs", "n.mjs"] {
        fs::remove_file(t.0.join("repo").join(old)).unwrap();
    }
    install(&t);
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

fn start(t: &Scratch, store: Option<&Arc<Store>>, check: bool) -> (WorktreeEngine, Said) {
    start_with(t.reg(), store, check)
}
fn start_with(
    mut reg: Registration,
    store: Option<&Arc<Store>>,
    check: bool,
) -> (WorktreeEngine, Said) {
    let said = Said::default();
    let log = said.0.clone();
    reg.log_host = Arc::new(move |line| {
        if line.starts_with("walks of test files") {
            log.lock().unwrap().push(line.into());
        }
    });
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    if let Some(store) = store {
        e.share_walks(store.clone(), check);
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
    let (mut e, _) = start(t, None, false);
    let keys = settled(&mut e);
    e.shutdown().unwrap();
    keys
}

/// A worktree has made all walks, and they are stored.
fn filled(name: &str) -> (Scratch, Arc<Store>, BTreeMap<String, String>) {
    let (t, store) = (worktree(name), Arc::new(Store::default()));
    let (mut e, said) = start(&t, Some(&store), false);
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
    let (mut e, said) = start(&b, Some(&store), false);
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
    let (mut e, said) = start_with(reg, Some(&store), false);
    assert_eq!(settled(&mut e), keys);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here; 0 made here");
    e.shutdown().unwrap();
}

/// The development switch walks each file as well, and a difference is a fault.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_check_passes_a_right_walk_and_fails_a_wrong_one() {
    let (_a, store, keys) = filled("checked");
    let b = worktree("check");
    let (mut e, said) = start(&b, Some(&store), true);
    assert_eq!(settled(&mut e), keys);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here; 6 made here");
    e.shutdown().unwrap();
    for (_, _, walk) in store.rows.lock().unwrap().iter_mut() {
        walk.packages.as_mut().unwrap().builtins.push("vm".into());
    }
    let (mut e, _) = start(&b, Some(&store), true);
    let mut problem = String::new();
    until_in(30, || {
        let step = e.step(0, 1000);
        problem = format!("{step:?} {:?} {:?}", e.status().problem, e.failed_runners());
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        problem.contains("a shared walk of")
    });
    let _ = e.shutdown();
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
                let (mut e, said) = start(&t, Some(&store), false);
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
        let (mut e, said) = start(&t, Some(&store), false);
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
        let (mut e, _) = start(&b, Some(&store), false);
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
    let (mut e, _) = start(&a, Some(&store), false);
    let before = settled(&mut e);
    until_in(10, || !store.is_empty());
    e.shutdown().unwrap();
    let b = lists("more");
    b.write("src/x/b.mjs", "export default 'b';");
    let (mut e, said) = start(&b, Some(&store), false);
    let keys = settled(&mut e);
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&b));
    said.has("3 taken over from other worktrees, 0 refused, 3 always made here");
    for (test, key) in &keys {
        let lists = ["t0.", "t1.", "t2."].iter().any(|t| test.starts_with(t));
        assert_eq!(before[test] != *key, lists, "{test}");
    }
}
