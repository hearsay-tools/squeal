//! 032-559. A walk with an `import.meta.glob` is kept like any other. What
//! the engine knows after each change must equal what a runner that starts on
//! the same files now would say, and a test must run with the files on disk.
use super::{discovery::busy::now, *};
use changes::*;
use std::{collections::BTreeMap, path::Path};

#[path = "globs/changes.rs"]
mod changes;
#[path = "globs/first_look.rs"]
mod first_look;

const GLOB: &str = "import.meta.glob('./parts/**/*.mjs',{eager:true,import:'default'})";
const TESTS: usize = 6;

/// Three tests reach a glob through another module, three have none.
fn project(name: &str) -> Scratch {
    let t = Scratch::new(name);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    super::discovery::install(&t);
    t.write(".gitignore", "node_modules/\n*.gen.mjs\n/src/parts/out/\n");
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
if (!globalThis.listening) {
  globalThis.listening = true;
  createInterface({input:process.stdin}).on('line', line => {
    const {m,a} = JSON.parse(line.slice(20));
    if (m === 'closure') appendFileSync('../calls', a[0].path+'\n');
  });
}
export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};
"#,
    );
    fs::create_dir_all(t.0.join("repo/src/parts/sub")).unwrap();
    t.write("src/index.mjs", &format!("export const found = {GLOB};"));
    t.write("src/via.mjs", "export {found} from './index.mjs';");
    t.write("src/parts/one.mjs", "export default 1;");
    t.write("src/parts/sub/two.mjs", "export default 2;");
    for i in 0..3 {
        t.write(
            &format!("g{i}.test.mjs"),
            &format!(
                "import {{it}} from 'vitest';import {{writeFileSync}} from 'node:fs';
import {{found}} from './src/via.mjs';
it('g',()=>writeFileSync('../seen{i}',JSON.stringify(found)));"
            ),
        );
        t.write(
            &format!("p{i}.test.mjs"),
            "import {it} from 'vitest';import './n.mjs';it('p',()=>{});",
        );
    }
    t
}

type Walks = BTreeMap<String, Vec<String>>;

/// Marks a link that ever led to a module of the test (032-1005).
const LED: &str = "/link:";

/// A test keeps such a link, also once it is gone. A new worktree never had it.
fn without_gone_links(repo: &Path, mut walks: Walks) -> Walks {
    for paths in walks.values_mut() {
        let led = paths.iter().filter_map(|p| p.split_once(LED));
        let gone: Vec<_> = led
            .map(|(_, link)| link.trim_end_matches('/').to_owned())
            .filter(|link| fs::symlink_metadata(repo.join(link)).is_err())
            .collect();
        paths.retain(|p| !p.contains(LED) && !gone.contains(p));
    }
    walks
}

/// The walks of the publication that waits for its writer.
fn note(e: &WorktreeEngine, write: Write<'_>, walks: &mut Walks) {
    let Write::Inventory(index) = write else {
        return;
    };
    walks.clear();
    for file in e.inventory_files() {
        let key = index.get(e.ledger(), &file).unwrap();
        let mut paths = key.closure_paths(e.ledger()).unwrap();
        paths.retain(|p| !p.ends_with('/') || p.contains(LED));
        walks.insert(file.path, paths);
    }
}

/// Everything has run at its key. Return the files each key holds.
/// After a run that was cut short, background work rests for 20 s.
fn settle(e: &mut WorktreeEngine, walks: &mut Walks) {
    let start = Instant::now();
    loop {
        let late = start.elapsed() > Duration::from_secs(40);
        assert!(!late, "{:?}", e.status());
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            note(e, write, walks);
            e.ack(token).unwrap();
        }
        let s = e.status();
        assert!(e.control().problem.is_none(), "{s:?}");
        if e.control().ready
            && !s.running
            && s.files.len() == TESTS
            && s.files.iter().all(|f| f.current)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn calls(t: &Scratch) -> Vec<String> {
    let file = t.0.join("calls");
    let mut calls: Vec<_> = fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();
    fs::write(&file, "").unwrap();
    calls.sort();
    calls
}

/// What a runner says and runs that has never seen another state of these
/// files: a new worktree, with nothing known of this one.
fn fresh(t: &Scratch) -> (Walks, [String; 3]) {
    let other = Scratch::new("fresh");
    let copy = Command::new("/bin/sh")
        .args(["-c", "rm -r \"$2\" && cp -a \"$1\" \"$2\"", "cp"])
        .args([t.0.join("repo"), other.0.join("repo")])
        .status();
    assert!(copy.unwrap().success());
    let mut e = WorktreeEngine::start(other.reg(), Seed::default(), 0).unwrap();
    let mut walks = Walks::new();
    settle(&mut e, &mut walks);
    e.shutdown().unwrap();
    (walks, seen(&other))
}

/// What each test that reaches the glob found when it ran last.
fn seen(t: &Scratch) -> [String; 3] {
    [0, 1, 2].map(|i| fs::read_to_string(t.0.join(format!("seen{i}"))).unwrap())
}

fn git(repo: &Path, args: &[&str]) {
    let ok = Command::new("/usr/bin/git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(ok.status.success(), "{ok:?}");
}

struct Change {
    what: &'static str,
    make: fn(&Path),
    /// The glob finds something else than before.
    moves: bool,
}

/// Compare the walks and the runs after each change. `between` is what else
/// happens to the engine before it.
fn follow(name: &str, between: fn(&mut WorktreeEngine), changes: &[Change]) {
    let t = project(name);
    let repo = t.0.join("repo");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "one"]);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut walks = Walks::new();
    settle(&mut e, &mut walks);
    let mut wrong = vec![];
    for c in changes {
        let before = seen(&t);
        between(&mut e);
        (c.make)(&repo);
        e.reconcile();
        settle(&mut e, &mut walks);
        let (now, found) = fresh(&t);
        assert_eq!(found != before, c.moves, "{}: {found:?}", c.what);
        if without_gone_links(&repo, walks.clone()) != without_gone_links(&repo, now) {
            wrong.push(format!("{}: walks {:?}", c.what, walks["g0.test.mjs"]));
        }
        if seen(&t) != found {
            wrong.push(format!("{}: ran with {:?}", c.what, seen(&t)));
        }
    }
    e.shutdown().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

macro_rules! follows {
    ($($name:ident $between:expr, $changes:ident;)*) => {$(
        #[test]
        #[ignore = "requires SQUEAL_NODE and pnpm install"]
        fn $name() {
            follow(stringify!($name), $between, $changes);
        }
    )*};
}
follows! {
    ignored |_| (), IGNORED;
    tree |_| (), TREE;
    unnamed_after_a_pause pause, UNNAMED;
    together |_| (), TOGETHER;
    links |_| (), LINKS;
    branch |_| (), BRANCH;
    module |_| (), MODULE;
    ignored_after_a_pause pause, IGNORED;
    tree_after_a_pause pause, TREE;
}

fn pause(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, now());
        e.quiet().unwrap()
    });
}

/// The files whose walks one change and the runs after it asked for.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn only_the_walks_a_change_can_touch_are_asked_again() {
    let t = project("asked");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut walks = Walks::new();
    settle(&mut e, &mut walks);
    let g = ["g0.test.mjs", "g1.test.mjs", "g2.test.mjs"];
    let steps: [(&str, &str, &[&str]); 5] = [
        ("g1.test.mjs", "//", &g[1..2]),
        ("p0.test.mjs", "//", &["p0.test.mjs"]),
        ("src/parts/one.mjs", "//", &g),
        ("src/index.mjs", "//", &g),
        ("src/parts/a.gen.mjs", "export default 3;", &g),
    ];
    for (path, more, reached) in steps {
        calls(&t);
        let file = t.0.join("repo").join(path);
        let old = fs::read_to_string(&file).unwrap_or_default();
        t.write(path, &(old + more));
        e.reconcile();
        settle(&mut e, &mut walks);
        let mut asked = calls(&t);
        asked.dedup();
        assert_eq!(asked, reached, "{path}");
    }
    e.shutdown().unwrap();
}

/// An ignored file appears while the first listing, a listing after an edit
/// or a run is open.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_file_meanwhile() {
    for (name, edit, running) in [
        ("first", false, false),
        ("later", true, false),
        ("run", false, true),
    ] {
        let t = project(name);
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut walks = Walks::new();
        if edit {
            settle(&mut e, &mut walks);
            calls(&t);
            t.write("src/via.mjs", "export {found} from './index.mjs';//");
            e.reconcile();
        }
        until(|| {
            pump(&mut e, now());
            if running {
                e.status().running
            } else {
                fs::read_to_string(t.0.join("calls")).is_ok_and(|c| c.contains('g'))
            }
        });
        t.write("src/parts/a.gen.mjs", "export default 3;");
        e.reconcile();
        settle(&mut e, &mut walks);
        assert_eq!((walks, seen(&t)), fresh(&t), "{name}");
        assert!(seen(&t)[0].contains("a.gen"), "{name}");
        e.shutdown().unwrap();
    }
}

/// It may find what this engine was not told (`unnamed_after_a_pause`). One
/// starts for the listing beside a long run (032-354).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_listing_session_is_asked_for_every_walk_with_a_glob() {
    let t = project("beside");
    t.write(
        "p2.test.mjs",
        "import {it} from 'vitest';import {existsSync,writeFileSync} from 'node:fs';
it('p',{timeout:60000},async()=>{if(!existsSync('../gate'))return;writeFileSync('../entered','');
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));});",
    );
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, now());
        e.control().ready
    });
    let host = e.status().hosts[0];
    fs::write(t.0.join("gate"), "").unwrap();
    let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        pump(&mut e, now());
        t.0.join("entered").exists()
    });
    calls(&t);
    // On hold the edit does not cut the run at once (`early_cut.rs`).
    e.hold_until(Some(u64::MAX));
    t.write("n.mjs", "//");
    e.reconcile();
    until(|| {
        pump(&mut e, now());
        e.control().ready
    });
    assert_ne!(e.status().hosts[0], host);
    let mut asked = calls(&t);
    asked.dedup();
    let read = ["g0", "g1", "g2", "p0", "p1"].map(|n| format!("{n}.test.mjs"));
    assert_eq!(asked, read);
    fs::remove_file(t.0.join("gate")).unwrap();
    e.shutdown().unwrap();
}

/// Walks are never stored. A restart brings back the folders the globs list.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_restart_asks_for_every_walk() {
    let t = project("restart");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut globs = vec![];
    until(|| {
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Inventory(_)) {
                globs.extend(e.inventory_globs().unwrap());
            }
            e.ack(token).unwrap();
        }
        e.control().ready && e.status().files.iter().all(|f| f.current)
    });
    assert_eq!(globs[0].module, "src/index.mjs");
    pause(&mut e);
    e.shutdown().unwrap();
    calls(&t);
    t.write("src/parts/a.gen.mjs", "export default 3;");
    let seed = Seed {
        globs,
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    let mut walks = Walks::new();
    settle(&mut e, &mut walks);
    let mut asked = calls(&t);
    asked.dedup();
    assert_eq!(asked.len(), TESTS);
    assert_eq!((walks, seen(&t)), fresh(&t));
    e.shutdown().unwrap();
}

/// 032-1183: cost is zero keys taken for new bytes outside every walk.
/// A new name in a listed directory, or new bytes of a matched module,
/// reaches three of six files, above the quarter that allows a subset.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn unrelated_bytes_keep_glob_readers_but_names_and_matches_do_not() {
    let t = project("glob-withdrawal");
    t.write("other.mts", "export default 1;");
    t.write("src/shadow.js", "export default 1;");
    t.write(
        "src/via.mjs",
        "import './shadow';export {found} from './index.mjs';",
    );
    let repo = t.0.join("repo");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "one"]);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut walks = Walks::new();
    settle(&mut e, &mut walks);
    let mut after = |path, text| {
        t.write(path, text);
        assert!(!e.confirm_inputs(1000).unwrap());
        let count = e.pending_withdrawal().map(|files| files.len());
        settle(&mut e, &mut walks);
        count
    };
    assert_eq!(after("other.mts", "export default 2;"), Some(0));
    let before = seen(&t);
    assert_eq!(after("src/parts/one.mjs", "export default 7;"), None);
    let changed = seen(&t);
    assert_ne!(before, changed);
    assert_eq!(after("src/parts/three.mjs", "export default 3;"), None);
    assert_ne!(changed, seen(&t));
    // A higher-priority resolution of the same extensionless import.
    assert_eq!(after("src/shadow.mjs", "export default 4;"), None);
    assert_eq!(after("tsconfig.json", "{}"), None);
    e.shutdown().unwrap();
}
