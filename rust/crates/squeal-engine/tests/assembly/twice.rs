//! 032-559. A run whose files had to be keyed again is not keyed a second
//! time when nothing moved while the new keys were saved. When something did
//! move, no result of that run is taken.
use super::{discovery::busy::now, *};
use std::path::Path;

const LOCK: &str = "node_modules/.package-lock.json";

/// `grow` reads a file that no key holds, so its run ends with new keys. The
/// other two ran beside it.
/// With `exclude` the settings leave a fourth file out on purpose (032-583).
fn project(name: &str, exclude: bool) -> Scratch {
    let t = Scratch::new(name);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    super::discovery::install(&t);
    t.write(".gitignore", "node_modules/\nout/\n");
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":["declared-*"]}"#,
    );
    if exclude {
        t.write("out.test.mjs", "import {it} from 'vitest';it('t',()=>{});");
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":["declared-*"],"vitest":{"exclude":["out.test.mjs"]}}"#,
        );
    }
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1}};",
    );
    fs::create_dir_all(t.0.join("repo/parts/out")).unwrap();
    fs::create_dir_all(t.0.join("repo/node_modules/dep")).unwrap();
    t.write(LOCK, r#"{"lockfileVersion":3,"packages":{}}"#);
    t.write(
        "node_modules/dep/package.json",
        r#"{"name":"dep","version":"1.0.0","type":"module","main":"i.js"}"#,
    );
    t.write("node_modules/dep/i.js", "export default 1;");
    t.write("parts/out/one.mjs", "export default 1;");
    t.write("n.mjs", "export default 1;");
    t.write("data.txt", "1");
    t.write("grow.test.mjs", "import {it} from 'vitest';it('t',()=>{});");
    for (name, from) in [
        (
            "import",
            "import n from './n.mjs';import d from 'dep';const v=[n,d];",
        ),
        (
            "glob",
            "const v=import.meta.glob('./parts/**/*.mjs',{eager:true,import:'default'});",
        ),
    ] {
        t.write(
            &format!("{name}.test.mjs"),
            &format!(
                "import {{it}} from 'vitest';import {{writeFileSync}} from 'node:fs';{from}
it('t',()=>writeFileSync('../{name}',JSON.stringify(v)));"
            ),
        );
    }
    t
}

/// Until every file has a result at its key. The change is made while the
/// keys that the run needed are being saved.
fn settle(e: &mut WorktreeEngine, mut at_save: impl FnMut(&WorktreeEngine)) -> Vec<ResultBatch> {
    let mut batches = vec![];
    until(|| {
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Inventory(_) => at_save(e),
                Write::Results(r) => batches.push(r.clone()),
                _ => (),
            }
            e.ack(token).unwrap();
        }
        let s = e.status();
        assert!(e.control().problem.is_none(), "{s:?}");
        e.control().ready && !s.running && s.files.len() == 3 && s.files.iter().all(|f| f.current)
    });
    batches
}

fn edit(t: &Scratch) {
    for name in ["import", "glob"] {
        let file = t.0.join(format!("repo/{name}.test.mjs"));
        let text = fs::read_to_string(&file).unwrap() + "\n//";
        fs::write(file, text).unwrap();
        fs::remove_file(t.0.join(name)).unwrap();
    }
    t.write(
        "grow.test.mjs",
        "import {it} from 'vitest';import {readFileSync} from 'node:fs';it('t',()=>{readFileSync('data.txt')});",
    );
}

/// The first decision on each file, and how often the engine keyed.
fn change(
    name: &str,
    exclude: bool,
    make: Option<fn(&Path)>,
) -> (Scratch, Vec<(String, Decision)>, u64) {
    change_in(project(name, exclude), exclude, make)
}

fn change_in(
    t: Scratch,
    exclude: bool,
    make: Option<fn(&Path)>,
) -> (Scratch, Vec<(String, Decision)>, u64) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    settle(&mut e, |_| ());
    assert_eq!(e.status_view().omitted(), Some(usize::from(exclude)));
    let before = e.status().revision;
    edit(&t);
    until(|| {
        pump(&mut e, now());
        e.status().revision > before
    });
    let repo = t.0.join("repo");
    let (mut keyed, mut saves) = (0, 0);
    let batches = settle(&mut e, |e| {
        let ran = t.0.join("import").exists() && t.0.join("glob").exists();
        if ran {
            saves += 1;
        }
        if ran && saves == 1 {
            keyed = e.key_steps();
            if let Some(make) = make {
                make(&repo);
            }
        }
    });
    assert!(saves > 0, "{batches:?}");
    let first = |path: String| {
        let mut files = batches.iter().flat_map(|b| &b.files);
        let d = files.find(|f| f.file.path == path).unwrap().decision;
        (path, d)
    };
    let said = ["glob", "import"].map(|n| first(format!("{n}.test.mjs")));
    let keyed = e.key_steps() - keyed;
    e.shutdown().unwrap();
    (t, said.into(), keyed)
}

fn seen(t: &Scratch) -> [String; 2] {
    ["glob", "import"].map(|n| fs::read_to_string(t.0.join(n)).unwrap())
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_unchanged_worktree_is_keyed_once_after_a_run() {
    for exclude in [false, true] {
        let (t, said, keyed) = change(&format!("once{exclude}"), exclude, None);
        assert!(said.iter().all(|s| s.1 == Decision::Accepted), "{said:?}");
        assert_eq!(keyed, 0, "{exclude}");
        assert_eq!(seen(&t), [r#"{"./parts/out/one.mjs":1}"#, "[1,1]"]);
    }
}

/// What changed, the tests whose result may not stand, and what both see in
/// the end.
type Row = (
    &'static str,
    fn(&Path),
    &'static [&'static str],
    [&'static str; 2],
);

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_while_the_keys_are_saved_takes_no_result() {
    const GLOB: &str = r#"{"./parts/out/one.mjs":1}"#;
    let rows: [Row; 7] = [
        (
            "edit",
            |r| {
                let file = r.join("import.test.mjs");
                let text = fs::read_to_string(&file)
                    .unwrap()
                    .replace("[n,d]", "[n,d,9]");
                fs::write(file, text).unwrap();
            },
            &["import"],
            [GLOB, "[1,1,9]"],
        ),
        (
            "imported",
            |r| fs::write(r.join("n.mjs"), "export default 2;").unwrap(),
            &["import"],
            [GLOB, "[2,1]"],
        ),
        (
            "imported, same time",
            |r| {
                let file = r.join("n.mjs");
                let time = fs::metadata(&file).unwrap().modified().unwrap();
                fs::write(&file, "export default 2;").unwrap();
                let file = fs::File::options().write(true).open(file).unwrap();
                file.set_modified(time).unwrap();
            },
            &["import"],
            [GLOB, "[2,1]"],
        ),
        (
            "ignored, in a glob",
            |r| fs::write(r.join("parts/out/one.mjs"), "export default 2;").unwrap(),
            &["glob"],
            [r#"{"./parts/out/one.mjs":2}"#, "[1,1]"],
        ),
        (
            "ignored, new in a glob",
            |r| fs::write(r.join("parts/out/two.mjs"), "export default 2;").unwrap(),
            &["glob"],
            [
                r#"{"./parts/out/one.mjs":1,"./parts/out/two.mjs":2}"#,
                "[1,1]",
            ],
        ),
        (
            "install",
            |r| {
                fs::write(r.join("node_modules/dep/i.js"), "export default 2;").unwrap();
                let lock =
                    r#"{"lockfileVersion":3,"packages":{"node_modules/dep":{"version":"2.0.0"}}}"#;
                fs::write(r.join(LOCK), lock).unwrap();
            },
            &["glob", "import"],
            [GLOB, "[1,2]"],
        ),
        (
            "install without its lock",
            |r| {
                fs::rename(r.join("node_modules/dep"), r.join("node_modules/old")).unwrap();
                fs::create_dir(r.join("node_modules/dep")).unwrap();
                fs::write(
                    r.join("node_modules/dep/package.json"),
                    r#"{"name":"dep","version":"2.0.0","type":"module","main":"i.js"}"#,
                )
                .unwrap();
                fs::write(r.join("node_modules/dep/i.js"), "export default 2;").unwrap();
            },
            &["import"],
            [GLOB, "[1,2]"],
        ),
    ];
    for (n, (what, make, stale, last)) in rows.into_iter().enumerate() {
        let (t, said, _) = change(&format!("save{n}"), n % 2 == 1, Some(make));
        for name in stale {
            let path = format!("{name}.test.mjs");
            let (_, d) = said.iter().find(|s| s.0 == path).unwrap();
            assert_ne!(*d, Decision::Accepted, "{what}: {said:?}");
        }
        assert_eq!(seen(&t), last, "{what}");
    }
}

/// 032-603: the packages are a link to a folder outside the worktree. The
/// ledger holds nothing behind it, but the lockfile there is no news.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn packages_behind_a_link_are_no_reason_to_key_twice() {
    fn install(r: &Path) {
        fs::write(r.join("node_modules/dep/i.js"), "export default 2;").unwrap();
        let package = r#"{"name":"dep","version":"2.0.0","type":"module","main":"i.js"}"#;
        fs::write(r.join("node_modules/dep/package.json"), package).unwrap();
        let lock = r#"{"lockfileVersion":3,"packages":{"node_modules/dep":{"version":"2.0.0"}}}"#;
        fs::write(r.join(LOCK), lock).unwrap();
    }
    // Without a lockfile before, the install brings a new one.
    for (n, lock) in [true, false].into_iter().enumerate() {
        for make in [None, Some(install as fn(&Path))] {
            let t = project(&format!("linked{n}{}", make.is_some()), false);
            let (inside, shared) = (t.0.join("repo/node_modules"), t.0.join("shared"));
            fs::rename(&inside, &shared).unwrap();
            std::os::unix::fs::symlink(&shared, &inside).unwrap();
            if !lock {
                fs::remove_file(t.0.join("repo").join(LOCK)).unwrap();
            }
            let (t, said, keyed) = change_in(t, false, make);
            let import = said.iter().find(|s| s.0 == "import.test.mjs").unwrap();
            assert_eq!(
                import.1 == Decision::Accepted,
                make.is_none(),
                "{lock}: {keyed} {said:?}"
            );
            assert_eq!(keyed == 0, make.is_none(), "{lock}: {keyed}");
            let sees = if make.is_some() { "[1,2]" } else { "[1,1]" };
            assert_eq!(seen(&t)[1], sees, "{lock}");
        }
    }
}
