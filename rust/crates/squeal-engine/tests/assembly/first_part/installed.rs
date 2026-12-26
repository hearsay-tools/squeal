//! 032-952: the first start after an install of the packages. Vite then makes
//! `node_modules/.vite-temp` while the tests are listed.
use super::*;

const TESTS: usize = 6;
fn spec(n: usize) -> String {
    format!("t{n:02}.spec.mjs")
}
fn install(t: &Scratch, version: u8) {
    let modules = t.0.join("repo/node_modules");
    let _ = fs::remove_dir_all(&modules);
    discovery::install(t);
    let write = |name: &str, text: &str| t.write(&format!("node_modules/{name}"), text);
    fs::create_dir_all(modules.join("dep")).unwrap();
    write("dep/index.js", &format!("export default {version};"));
    write(
        "dep/package.json",
        &format!(r#"{{"name":"dep","version":"{version}.0.0","type":"module"}}"#),
    );
    write(
        ".package-lock.json",
        &format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{version}.0.0"}}}}}}"#),
    );
}
/// The store of a daemon that has listed every test, and then `change`.
fn listed(name: &str, change: impl FnOnce(&Scratch)) -> (Scratch, Seed) {
    let t = Scratch::new(name);
    install(&t, 1);
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['*.spec.mjs']}};",
    );
    for n in 0..TESTS {
        t.write(&format!("t{n:02}.mjs"), "export default 1;");
        let text = format!(
            "import {{expect,it}} from 'vitest';import n from 'dep';import './t{n:02}.mjs';it('x',()=>expect(n).toBe(1));"
        );
        t.write(&spec(n), &text);
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    Log::default().rest(&mut e);
    let ledger = e.ledger();
    let row = |id| {
        let name = ledger.paths().require(id).unwrap().to_vec();
        (name, ledger.record(id).unwrap().clone())
    };
    let mut seed = Seed {
        revision: ledger.number(),
        rows: ledger.present().map(row).collect(),
        ..Seed::default()
    };
    seed.rows.sort_by(|a, b| b.0.cmp(&a.0));
    e.shutdown().unwrap();
    change(&t);
    (t, seed)
}

/// The store has another copy of the lock file, as in a new worktree, and this
/// one is surely older than the runners. Only its folder is not: Vite makes
/// `.vite-temp` in it.
fn without_temp(t: &Scratch) {
    let modules = t.0.join("repo/node_modules");
    for name in [".vite", ".vite-temp"] {
        let _ = fs::remove_dir_all(modules.join(name));
    }
    let lock = modules.join(".package-lock.json");
    let text = fs::read(&lock).unwrap();
    fs::remove_file(&lock).unwrap();
    fs::write(&lock, text).unwrap();
    // More than the engine's margin for two clocks.
    std::thread::sleep(Duration::from_millis(2_200));
}
fn edited_first(name: &str, change: impl FnOnce(&Scratch)) {
    let (t, seed) = listed(name, change);
    let mut e = restart(&t, seed);
    begun(&mut e);
    edit(&t, &mut e, "t05.mjs");
    let mut log = Log::default();
    log.rest(&mut e);
    assert!(t.0.join("repo/node_modules/.vite-temp").is_dir());
    assert_eq!(log.first_parts(), [[spec(5)]]);
    assert_eq!(log.runs.first(), Some(&vec![spec(5)]));
    assert_eq!(e.status().files.len(), TESTS);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_vite_makes_does_not_cost_an_edit_its_place() {
    edited_first("vite-temp", without_temp);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_install_does_not_cost_an_edit_its_place() {
    edited_first("new-install", |t| install(t, 1));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nothing_new_keeps_the_place() {
    edited_first("nothing-new", |_| ());
}

/// The place is kept, but no list and no result from before the news.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_install_or_a_configuration_during_the_first_part_still_counts() {
    type News = fn(&Scratch);
    let cases: [(&str, News, usize, Outcome); 3] = [
        ("packages", |t| install(t, 2), TESTS, Outcome::Fail),
        // Without a new lock file, as when somebody edits a package in place.
        (
            "package-edit",
            |t| t.write("node_modules/dep/index.js", "export default 3;"),
            TESTS,
            Outcome::Fail,
        ),
        (
            "configuration",
            |t| {
                t.write(
                    "vitest.config.mjs",
                    "export default {test:{include:['*.spec.mjs'],exclude:['t00*','node_modules']}};",
                )
            },
            TESTS - 1,
            Outcome::Pass,
        ),
    ];
    for (name, news, files, outcome) in cases {
        // Before the first keys, and while the first part is being published.
        for early in [true, false] {
            let (t, seed) = listed(&format!("{name}-{early}"), |t| install(t, 1));
            let mut e = restart(&t, seed);
            begun(&mut e);
            edit(&t, &mut e, "t05.mjs");
            let mut log = Log::default();
            log.until(&mut e, |log, e| {
                e.discovered_closures() > 0 && early || !log.lists.is_empty()
            });
            news(&t);
            e.reconcile();
            log.rest(&mut e);
            let s = e.status();
            assert_eq!(s.files.len(), files, "{name} {early}");
            let file = s.files.iter().find(|f| f.file.path == spec(5)).unwrap();
            assert!(file.current, "{name} {early}: {file:?}");
            let known = file.known.as_ref().unwrap();
            assert_eq!(known.states[0].outcome, outcome, "{name} {early}");
            e.shutdown().unwrap();
        }
    }
}
