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
        let text = format!("import {{expect,it}} from 'vitest';import n from 'dep';import './t{n:02}.mjs';it('x',()=>expect(n).toBe(1));");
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

/// As after an install: the folders that Vite makes for itself are gone.
fn without_temp(t: &Scratch) {
    for name in [".vite", ".vite-temp"] {
        let _ = fs::remove_dir_all(t.0.join("repo/node_modules").join(name));
    }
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
