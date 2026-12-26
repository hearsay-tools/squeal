//! 032-880: a link in the project that leads outside it. Nothing tells of an edit
//! there, so a test that goes through it keeps no result, and it alone.
use super::repo::Repo;
use std::{fs, os::unix::fs::symlink};

const LOADS: [&str; 3] = [
    "import x from './sub/x.mjs';",
    "import x from './helper.mjs';",
    "const n='x.mjs',x=(await import('./sub/'+n)).default;",
];

fn one_test_alone(vitest: bool, option: &str) {
    let r = Repo::new();
    if vitest {
        r.only_vitest("globals:false", option);
    } else {
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
    }
    let from = if vitest { "vitest" } else { "node:test" };
    let out = r.root.with_file_name("out");
    for dir in [&out, &r.root.join("sub")] {
        fs::create_dir(dir).unwrap();
        fs::write(dir.join("x.mjs"), "export default 1;").unwrap();
    }
    r.put(
        "helper.mjs",
        "import x from './sub/x.mjs';export default x;",
    );
    r.put(
        "plain.test.mjs",
        &format!("import {{test}} from '{from}';test('plain',()=>{{}});"),
    );
    // Those of the last letter come when the link is there, so no run knows of `sub`.
    let put = |letter| {
        for (i, load) in LOADS.iter().enumerate() {
            let body = "test('linked',()=>{if(x!==1)throw Error('ouch')});";
            let text = format!("import {{test}} from '{from}';{load}{body}");
            r.put(&format!("{letter}{i}.test.mjs"), &text);
        }
    };
    put('a');
    r.cli(&["run", "--all", "--wait", "30000"], 0);
    // A folder of the project becomes the link, then another daemon starts on it.
    fs::remove_dir_all(r.root.join("sub")).unwrap();
    symlink("../out", r.root.join("sub")).unwrap();
    put('b');
    for text in ["1", "2"] {
        fs::write(out.join("x.mjs"), format!("export default {text};")).unwrap();
        let code = if text == "1" { 3 } else { 1 };
        r.cli(&["run", "--all", "--wait", "30000"], code);
        for i in ["a0", "a1", "a2", "b0", "b1", "b2"] {
            r.cli(&["status", "--wait", "5000", &format!("{i}.test.mjs")], 3);
        }
        r.cli(&["status", "--wait", "5000", "plain.test.mjs"], 0);
        r.stop();
    }
}
/// The first run of a new daemon is the one that tells of the file. Then no
/// listing was due, as it read nothing else that was new.
fn from_the_first_run(vitest: bool) {
    let r = Repo::new();
    let out = r.root.with_file_name("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("x.mjs"), "export default 1;").unwrap();
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
    }
    symlink("../out", r.root.join("sub")).unwrap();
    let from = if vitest { "vitest" } else { "node:test" };
    let body = "test('linked',()=>{if(x!==1)throw Error('ouch')});";
    let text = format!("import {{test}} from '{from}';{}{body}", LOADS[0]);
    r.put("a.test.mjs", &text);
    r.cli(&["run", "--all", "--wait", "30000"], 3);
    r.cli(&["status", "--wait", "5000", "a.test.mjs"], 3);
}
#[test]
fn a_link_that_leads_outside_costs_the_test_its_result_from_the_first_run() {
    from_the_first_run(false);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_a_link_that_leads_outside_costs_the_test_its_result_from_the_first_run() {
    from_the_first_run(true);
}

#[test]
fn a_link_that_leads_outside_costs_the_test_that_uses_it_alone() {
    one_test_alone(false, "");
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_a_link_that_leads_outside_costs_the_test_that_uses_it_alone() {
    one_test_alone(true, "");
    one_test_alone(true, "resolve:{preserveSymlinks:true},");
}
