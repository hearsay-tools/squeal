//! 032-880: a file of a nested repository or submodule that a test reads is an
//! input of that test alone. Its result is saved, and an edit there counts.
use super::repo::Repo;
use std::{fs, path::Path};

const D: &str = "d.test.mjs";
const ALL: [&str; 4] = ["run", "--all", "--wait", "30000"];

fn git(r: &Repo, dir: &Path, args: &[&str]) {
    let mut cmd = r.cmd("git");
    cmd.args(["-c", "user.name=t", "-c", "user.email=t@example.org"]);
    cmd.args(["-c", "protocol.file.allow=always"]).args(args);
    let done = cmd.current_dir(dir).status();
    assert!(done.unwrap().success(), "{args:?}");
}
#[track_caller]
fn run(r: &Repo, dir: &Path, code: i32) -> String {
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let out = cmd.args(ALL).current_dir(dir).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(code), "{dir:?}: {text}");
    assert!(!text.contains("no result of it"), "{text}");
    text
}
/// How often the test has run in any worktree.
fn runs(r: &Repo) -> i64 {
    let sql = "SELECT count(*) FROM runs WHERE test_files LIKE '%d.test.mjs%'";
    r.db().query_row(sql, [], |r| r.get(0)).unwrap()
}
/// `sub` with `x.mjs`, a repository of its own or a submodule.
fn nested(r: &Repo, submodule: bool) {
    let made = r.root.join(if submodule { "lib" } else { "sub" });
    fs::create_dir(&made).unwrap();
    git(r, &made, &["init", "-q"]);
    fs::write(made.join("x.mjs"), "export default 1;").unwrap();
    if submodule {
        git(r, &made, &["add", "."]);
        git(r, &made, &["commit", "-qm", "x"]);
        let add = ["submodule", "add", "-q", "./lib/.git", "sub"];
        git(r, &r.root, &add);
        fs::remove_dir_all(made).unwrap();
    }
}
/// The test with and without its import.
fn texts(from: &str) -> [String; 2] {
    let test = format!(
        "import {{test}} from '{from}';test('works',()=>{{if(typeof x!=='undefined'&&x!==1)throw Error('ouch')}});"
    );
    [format!("import x from './sub/x.mjs';{test}"), test]
}

fn saved(vitest: bool, submodule: bool) {
    let r = Repo::new();
    if vitest {
        r.only_vitest("globals:false", "");
    } else {
        // As a user has it: coverage is on.
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}]}"#;
        r.put("squeal.config.json", config);
    }
    nested(&r, submodule);
    let [with, without] = texts(if vitest { "vitest" } else { "node:test" });
    r.put(D, &with);
    run(&r, &r.root, 0);
    let first = runs(&r);
    run(&r, &r.root, 0);
    r.stop();
    run(&r, &r.root, 0);
    assert_eq!(runs(&r), first, "a saved result needs no other run");

    // An edit there counts, while a daemon runs and while none does.
    for stopped in [false, true] {
        for (text, code) in [("2", 1), ("1", 0)] {
            if stopped {
                r.stop();
            }
            r.put("sub/x.mjs", &format!("export default {text};"));
            run(&r, &r.root, code);
        }
    }
    // Neither does the import hurt once it is gone, nor when it is back.
    r.put(D, &without);
    run(&r, &r.root, 0);
    let gone = runs(&r);
    r.put("sub/x.mjs", "export default 2;");
    run(&r, &r.root, 0);
    r.stop();
    run(&r, &r.root, 0);
    r.put(D, &with);
    run(&r, &r.root, 1);
    assert!(runs(&r) <= gone + 2, "{} {gone}", runs(&r));
}
#[test]
fn an_import_from_a_nested_repository_is_saved_and_an_edit_there_counts() {
    saved(false, false);
    saved(false, true);
}
#[test]
#[ignore = "requires pnpm install"]
fn vitest_saves_an_import_from_a_nested_repository_too() {
    saved(true, false);
    saved(true, true);
}

/// An import in one worktree has cost the same test its result in each other
/// one, also in one made later, and in its own after it was gone again.
#[test]
fn an_import_from_a_nested_repository_costs_no_other_worktree_its_result() {
    let r = Repo::new();
    let [with, without] = texts("node:test");
    r.put(D, &without);
    r.put(".gitignore", "sub/\n");
    git(&r, &r.root, &["add", "."]);
    git(&r, &r.root, &["commit", "-qm", "all"]);
    nested(&r, false);
    let other = |name: &str| {
        let dir = r.root.with_file_name(name);
        let place = format!("../{name}");
        git(&r, &r.root, &["worktree", "add", "-q", "--detach", &place]);
        fs::create_dir(dir.join("sub")).unwrap();
        git(&r, &dir, &["init", "-q", "sub"]);
        fs::write(dir.join("sub/x.mjs"), "export default 1;").unwrap();
        dir
    };
    let two = other("two");
    run(&r, &r.root, 0);
    run(&r, &two, 0);
    fs::write(two.join(D), &with).unwrap();
    run(&r, &two, 0);
    run(&r, &r.root, 0);
    run(&r, &other("three"), 0);
    // What the file holds there is no news in another worktree.
    fs::write(two.join("sub/x.mjs"), "export default 2;").unwrap();
    run(&r, &two, 1);
    run(&r, &r.root, 0);
    fs::write(two.join(D), &without).unwrap();
    run(&r, &two, 0);
    r.stop();
    run(&r, &r.root, 0);
}

/// Only the run names such an import, and a file that comes tells of it.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_that_a_test_looked_for_in_a_nested_repository_comes_and_goes() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    fs::create_dir(r.root.join("sub")).unwrap();
    git(&r, &r.root, &["init", "-q", "sub"]);
    r.put(D, "import {test} from 'vitest';const n='x.mjs',x=(await import('./sub/'+n).catch(()=>({default:1}))).default;test('nested',()=>{if(x!==1)throw Error('ouch')});");
    for stopped in [false, true] {
        run(&r, &r.root, 0);
        if stopped {
            r.stop();
        }
        r.put("sub/x.mjs", "export default 2;");
        run(&r, &r.root, 1);
        if stopped {
            r.stop();
        }
        fs::remove_file(r.root.join("sub/x.mjs")).unwrap();
    }
    run(&r, &r.root, 0);
}
