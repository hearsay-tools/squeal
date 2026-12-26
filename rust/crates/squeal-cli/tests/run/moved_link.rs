//! 032-1005: a link that stays in the project is moved to another folder. A
//! runner names a module by its real path, so nothing says that a link led
//! there, and no file that the test loaded has changed.
use super::repo::Repo;
use std::{fs, os::unix::fs::symlink};

const NODE: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.*js"]}]}"#;
const REQUIRE: &str = "import {createRequire} from 'node:module';\
    const require=createRequire(import.meta.url);";

/// Each load, and if it asks for a folder or a file.
const LOADS: [(&str, &str); 6] = [
    ("static", "import x from './link/index.js';"),
    ("file", "const x=require('./link/index.js');"),
    ("folder", "const x=require('./link');"),
    (
        "computed",
        "const x=(await import(['./link/index.js'].join())).default;",
    ),
    ("itself", "import x from './itself.js';"),
    ("through", "import x from './link/inner/index.js';"),
];

fn point(r: &Repo, link: &str, to: &str) {
    let link = r.root.join(link);
    let _ = fs::remove_file(&link);
    symlink(to, link).unwrap();
}

/// Two folders that differ in what each load finds there.
fn folders(r: &Repo, export: &str) {
    for x in [1, 2] {
        let text = format!("{export}{x};");
        for dir in [format!("pkg/v{x}"), format!("pkg/far{x}")] {
            fs::create_dir_all(r.root.join(&dir)).unwrap();
            r.put(&format!("{dir}/index.js"), &text);
        }
        point(r, &format!("pkg/v{x}/inner"), &format!("../far{x}"));
    }
}

fn moves(r: &Repo, export: &str, head: &str, loads: &[(&str, &str)]) {
    folders(r, export);
    let both = |x| {
        point(r, "link", &format!("pkg/v{x}"));
        point(r, "itself.js", &format!("pkg/v{x}/index.js"));
    };
    both(1);
    for (name, load) in loads {
        let require = if load.contains("require(") {
            REQUIRE
        } else {
            ""
        };
        let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
        r.put(
            &format!("{name}.test.mjs"),
            &format!("{head}{require}{load}{body}"),
        );
    }
    r.put("other.test.mjs", &format!("{head}test('is',()=>{{}});"));
    for args in [&["add", "."][..], &["commit", "-qm", "links"]] {
        let mut git = r.cmd("git");
        git.args(["-c", "user.name=a", "-c", "user.email=a@b"]);
        assert!(git.args(args).status().unwrap().success());
    }
    for stopped in [false, true] {
        for (x, code) in [(1, 0), (2, 1), (1, 0)] {
            if stopped {
                r.stop();
            }
            both(x);
            println!("stopped {stopped}, to {x}");
            r.cli(&["run", "tests", "--wait", "30000"], code);
            for (name, _) in loads {
                println!("{name}");
                r.cli(
                    &["status", "--wait", "5000", &format!("{name}.test.mjs")],
                    code,
                );
            }
            r.cli(&["status", "--wait", "5000", "other.test.mjs"], 0);
        }
    }
}

/// Every wait ends with the outcome that the files have by then.
fn follows(r: &Repo, names: &[&str], code: i32) {
    r.cli(&["run", "tests", "--wait", "30000"], code);
    for name in names {
        println!("{name}");
        let file = format!("{name}.test.mjs");
        r.cli(&["status", "--wait", "5000", &file], code);
    }
}

/// One rename puts a file where the link was, as `git checkout` and editors do.
fn a_file_takes_its_place(r: &Repo, export: &str, head: &str, load: &str) {
    folders(r, export);
    point(r, "itself.js", "pkg/v1/index.js");
    let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
    r.put("itself.test.mjs", &format!("{head}{load}{body}"));
    follows(r, &["itself"], 0);
    for (x, code) in [(2, 1), (1, 0)] {
        r.put("new", &format!("{export}{x};"));
        fs::rename(r.root.join("new"), r.root.join("itself.js")).unwrap();
        follows(r, &["itself"], code);
        point(r, "itself.js", "pkg/v1/index.js");
        follows(r, &["itself"], 0);
    }
}

#[test]
fn a_file_in_the_place_of_the_link_ends_it_too() {
    let r = Repo::new();
    r.put("squeal.config.json", NODE);
    r.put("package.json", r#"{"type":"commonjs"}"#);
    let head = "import {test} from 'node:test';";
    a_file_takes_its_place(&r, "module.exports=", head, "import x from './itself.js';");
}

#[test]
#[ignore = "requires pnpm install"]
fn also_in_vitest() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    let head = "import {test} from 'vitest';";
    a_file_takes_its_place(&r, "export default ", head, "import x from './itself.js';");
}

/// The failed run names the import that it did not find, by the link.
#[test]
fn the_link_goes_and_comes_back() {
    let r = Repo::new();
    r.put("squeal.config.json", NODE);
    r.put("package.json", r#"{"type":"commonjs"}"#);
    folders(&r, "module.exports=");
    let names: Vec<_> = LOADS.iter().map(|(name, _)| *name).collect();
    for (name, load) in LOADS {
        let body = "test('loads',()=>{if(x!==1)throw Error('ouch')});";
        let head = "import {test} from 'node:test';";
        r.put(
            &format!("{name}.test.mjs"),
            &format!("{head}{REQUIRE}{load}{body}"),
        );
    }
    let links = ["link", "itself.js"];
    for _ in 0..2 {
        point(&r, links[0], "pkg/v1");
        point(&r, links[1], "pkg/v1/index.js");
        follows(&r, &names, 0);
        r.stop();
        follows(&r, &names, 0);
        for link in links {
            fs::remove_file(r.root.join(link)).unwrap();
        }
        follows(&r, &names, 1);
    }
}

#[test]
fn a_moved_link_ends_the_pass_of_a_test_that_loads_through_it() {
    let r = Repo::new();
    r.put("squeal.config.json", NODE);
    r.put("package.json", r#"{"type":"commonjs"}"#);
    let head = "import {test} from 'node:test';";
    moves(&r, "module.exports=", head, &LOADS);
}

/// Vitest names what `require` loads by the link: no saved result (032-767).
#[test]
#[ignore = "requires pnpm install"]
fn nor_does_vitest_keep_it() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    let loads: Vec<_> = LOADS
        .into_iter()
        .filter(|(_, load)| !load.contains("require("))
        .collect();
    let head = "import {test} from 'vitest';";
    moves(&r, "export default ", head, &loads);
}
