//! A file comes, goes or gets another name, and an import that nobody touched
//! now means another file. Beside it stands an edit whose own test runs first.
use super::*;
use std::collections::BTreeMap;

const TESTS: [&str; 7] = ["dir", "ext", "miss", "mock", "own", "plain", "two"];

fn project(name: &str) -> Scratch {
    let t = Scratch::new(name);
    remove(&t, "a.test.mjs");
    super::super::discovery::install(&t);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        r"import {existsSync} from 'node:fs';import {resolve} from 'node:path';
const two = {name:'two',resolveId(id){ if (id !== '#x') return;
  return [resolve('a/x.mjs'),resolve('b/x.mjs')].find(existsSync); }};
export default {plugins:[two],resolve:{extensions:['.mts','.web.mjs','.mjs']},
  test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
    for dir in ["src/__mocks__", "lib/bar", "later", "a", "b"] {
        fs::create_dir_all(t.0.join("repo").join(dir)).unwrap();
    }
    for file in [
        "src/foo",
        "src/dep",
        "src/own",
        "src/plain",
        "lib/bar/index",
        "b/x",
    ] {
        t.write(&format!("{file}.mjs"), &value(file));
    }
    let imports = |from: &str| format!("import v from '{from}';");
    let miss = "const v=await import('./later/miss.mjs').then(m=>m.default,()=>'none');";
    let mock =
        "vi.mock('./src/dep.mjs');import * as m from './src/dep.mjs';const v=String(m.default);";
    for (name, get) in [
        ("dir", imports("./lib/bar")),
        ("ext", imports("./src/foo")),
        ("miss", miss.into()),
        ("mock", mock.into()),
        ("own", imports("./src/own.mjs")),
        ("plain", imports("./src/plain.mjs")),
        ("two", imports("#x")),
    ] {
        let text = "import {it,vi} from 'vitest';import {writeFileSync} from 'node:fs';";
        let run = format!("it('x',()=>writeFileSync('../seen-{name}',v));");
        t.write(&format!("{name}.test.mjs"), &format!("{text}{get}{run}"));
    }
    t
}
fn value(name: &str) -> String {
    format!("export default '{name}';")
}

/// What each test got when it ran last.
fn seen(t: &Scratch) -> [String; 7] {
    TESTS.map(|n| fs::read_to_string(t.0.join(format!("seen-{n}"))).unwrap())
}

/// Until each test has a result at its key. Returns the keys.
fn settle(log: &mut Log, e: &mut WorktreeEngine) -> BTreeMap<String, String> {
    log.until(e, |_, e| {
        let s = e.status();
        s.ready && !s.running && s.files.len() == 7 && s.files.iter().all(|f| f.current)
    });
    let files = e.status().files.into_iter();
    files.map(|f| (f.file.path, f.key)).collect()
}
fn timed() -> Log {
    Log {
        clock: Some(Instant::now()),
        ..Log::default()
    }
}

struct Change {
    what: &'static str,
    make: fn(&Scratch),
    /// The test that gets another file for it.
    moves: &'static str,
    now: &'static str,
}
const CHANGES: [Change; 11] = [
    Change {
        what: "an extension that goes first",
        make: |t| t.write("src/foo.mts", &value("typed")),
        moves: "ext",
        now: "typed",
    },
    Change {
        what: "a file beside a folder",
        make: |t| t.write("lib/bar.mjs", &value("file")),
        moves: "dir",
        now: "file",
    },
    Change {
        what: "a missing file",
        make: |t| t.write("later/miss.mjs", &value("there")),
        moves: "miss",
        now: "there",
    },
    Change {
        what: "another folder that goes first",
        make: |t| t.write("a/x.mjs", &value("first")),
        moves: "two",
        now: "first",
    },
    Change {
        what: "a mock",
        make: |t| t.write("src/__mocks__/dep.mjs", &value("mock")),
        moves: "mock",
        now: "mock",
    },
    Change {
        what: "it is deleted",
        make: |t| remove(t, "src/foo.mts"),
        moves: "ext",
        now: "src/foo",
    },
    Change {
        what: "an extension of two parts",
        make: |t| t.write("src/foo.web.mjs", &value("web")),
        moves: "ext",
        now: "web",
    },
    Change {
        what: "that one is deleted",
        make: |t| remove(t, "src/foo.web.mjs"),
        moves: "ext",
        now: "src/foo",
    },
    Change {
        what: "it gets another name",
        make: |t| fs::rename(t.0.join("repo/lib/bar.mjs"), t.0.join("repo/lib/baz.mjs")).unwrap(),
        moves: "dir",
        now: "lib/bar/index",
    },
    Change {
        what: "it leaves again",
        make: |t| remove(t, "later/miss.mjs"),
        moves: "miss",
        now: "none",
    },
    Change {
        what: "for the edited test itself",
        make: |t| {
            fs::create_dir(t.0.join("repo/src/own")).unwrap();
            t.write("src/own/index.mjs", &value("folder"));
            t.write("own.test.mjs", &{
                let old = fs::read_to_string(t.0.join("repo/own.test.mjs")).unwrap();
                old.replace("./src/own.mjs", "./src/own")
            });
            remove(t, "src/own.mjs");
        },
        moves: "own",
        now: "folder",
    },
];

fn follow(name: &str, paused: bool) {
    let t = project(name);
    let mut e = restart(&t, Seed::default());
    let mut log = timed();
    settle(&mut log, &mut e);
    let clock = log.clock;
    // A warm Vitest keeps what a plugin resolved: aliases and `paths` are not
    // modelled (001 D3).
    let known = |c: &&Change| paused || c.moves != "two";
    for (n, c) in CHANGES.iter().filter(known).enumerate() {
        let mut log = Log {
            clock,
            ..Log::default()
        };
        if paused {
            log.until(&mut e, |_, e| e.control().ready);
            assert!(e.quiet().unwrap());
        }
        (c.make)(&t);
        if t.0.join("repo/src/own.mjs").exists() {
            t.write("src/own.mjs", &value(&format!("own{n}")));
        }
        e.reconcile();
        let keys = settle(&mut log, &mut e);
        // The edited test came first, and one that waited for this very file.
        let own = "own.test.mjs".to_owned();
        let first = log.first_parts();
        assert!(
            first.len() == 1 && first[0].contains(&own),
            "{}: {first:?}",
            c.what
        );
        assert!(log.runs[0].contains(&own), "{}: {:?}", c.what, log.runs);
        let runs = |name: &str| {
            let name = format!("{name}.test.mjs");
            log.runs.iter().flatten().filter(|f| **f == name).count()
        };
        assert_eq!(
            (runs("own"), runs("plain")),
            (1, 0),
            "{}: {:?}",
            c.what,
            log.runs
        );
        assert_eq!(runs(c.moves), 1, "{}: {:?}", c.what, log.runs);
        let got = seen(&t);
        let at = TESTS.iter().position(|n| *n == c.moves).unwrap();
        assert_eq!(got[at], c.now, "{}", c.what);
        // As a runner says that never saw another state of these files.
        let mut fresh = restart(&t, Seed::default());
        assert_eq!(keys, settle(&mut timed(), &mut fresh), "{}", c.what);
        fresh.shutdown().unwrap();
        assert_eq!(got, seen(&t), "{}", c.what);
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_import_that_means_another_file_now_is_never_missed() {
    follow("elsewhere", false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_import_that_means_another_file_after_a_pause_is_never_missed() {
    follow("elsewhere-paused", true);
}

/// Its name, what it does, and what the own test gets then.
type Step = (&'static str, fn(&Scratch), &'static str);

/// The first part's own import moves, though nobody touched that test. It runs
/// once, with the file that its import means now, before the rest is listed.
fn the_first_test_follows(name: &str, paused: bool) {
    let t = project(name);
    let old = fs::read_to_string(t.0.join("repo/own.test.mjs")).unwrap();
    t.write("own.test.mjs", &old.replace("own.mjs", "own"));
    let mut e = restart(&t, Seed::default());
    let mut log = timed();
    settle(&mut log, &mut e);
    let clock = log.clock;
    let steps: [Step; 3] = [
        (
            "created",
            |t| t.write("src/own.mts", &value("typed")),
            "typed",
        ),
        ("deleted", |t| remove(t, "src/own.mts"), "deleted"),
        (
            "renamed",
            |t| fs::rename(t.0.join("repo/a/own.mts"), t.0.join("repo/src/own.mts")).unwrap(),
            "moved",
        ),
    ];
    t.write("a/own.mts", &value("moved"));
    settle(&mut log, &mut e);
    for (what, make, now) in steps {
        let mut log = Log {
            clock,
            ..Log::default()
        };
        if paused {
            log.until(&mut e, |_, e| e.control().ready);
            assert!(e.quiet().unwrap());
        }
        make(&t);
        t.write("src/own.mjs", &value(what));
        e.reconcile();
        log.until(&mut e, |log, _| !log.runs.is_empty());
        assert!(log.lists.iter().all(|l| l.0), "{what}: {:?}", log.lists);
        assert_eq!(log.runs, [["own.test.mjs"]], "{what}");
        assert_eq!(seen(&t)[4], now, "{what}");
        let keys = settle(&mut log, &mut e);
        assert_eq!(log.runs, [["own.test.mjs"]], "{what}");
        let mut fresh = restart(&t, Seed::default());
        assert_eq!(keys, settle(&mut timed(), &mut fresh), "{what}");
        fresh.shutdown().unwrap();
    }
    e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_first_test_gets_the_file_its_import_means_now() {
    the_first_test_follows("first-follows", false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_first_test_gets_the_file_its_import_means_after_a_pause() {
    the_first_test_follows("first-follows-paused", true);
}
