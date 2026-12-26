//! 032-767: a test imports a file of a nested repository, whose folder git
//! does not describe. The file is an input, and the rest there stays outside.
use super::*;

fn git(dir: PathBuf, args: &[&str]) {
    let mut git = Command::new("/usr/bin/git");
    git.current_dir(dir).env_clear().args([
        "-c",
        "protocol.file.allow=always",
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.org",
    ]);
    assert!(git.args(args).status().unwrap().success(), "{args:?}");
}
const PASS: &str = "export default 1;";
fn node_test(from: &str) -> String {
    format!(
        "import test from 'node:test';import n from '{from}';test('works',()=>{{if(n!==1)throw Error('wrong')}})"
    )
}
/// `a` stands alone, `b` imports from `sub`.
fn scratch(name: &str) -> Scratch {
    let t = Scratch::new(name);
    t.write("b.test.mjs", &node_test("./sub/x.mjs"));
    t
}
fn folder(t: &Scratch) {
    fs::create_dir(t.0.join("repo/sub")).unwrap();
    t.write("sub/x.mjs", PASS);
}
fn commit(t: &Scratch) {
    git(t.0.join("repo"), &["add", "."]);
    git(t.0.join("repo"), &["commit", "-qm", "all"]);
}
fn library(t: &Scratch) -> PathBuf {
    let lib = t.0.join("lib");
    fs::create_dir(&lib).unwrap();
    fs::write(lib.join("x.mjs"), PASS).unwrap();
    git(lib.clone(), &["init", "-q"]);
    git(lib.clone(), &["add", "."]);
    git(lib.clone(), &["commit", "-qm", "lib"]);
    lib
}
fn start(t: &Scratch) -> WorktreeEngine {
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}
fn row(e: &WorktreeEngine, path: &str) -> (bool, Option<String>) {
    let view = e.status_view();
    let row = view.file_details().find(|r| r.file.path == path).unwrap();
    let why = match row.saving {
        Saving::Never(why) => Some(why.to_owned()),
        Saving::Yes => None,
        other => panic!("{other:?}"),
    };
    (row.file.current, why)
}
fn settled(e: &WorktreeEngine) -> bool {
    e.control().ready && e.pending().is_none() && row(e, "a.test.mjs").0
}
/// Each of these has a result, with no reason beside it, and the keys stay.
#[track_caller]
fn stays(e: &mut WorktreeEngine, files: &[(&str, &str)]) {
    until(|| {
        pump(e, now());
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        settled(e) && files.iter().all(|(f, _)| row(e, f) == (true, None))
    });
    for (file, outcome) in files {
        assert_eq!(told(e, file), *outcome, "{file}");
    }
    let before = e.status_view().withdrawals();
    for at in 1000..1003 {
        assert!(e.confirm_inputs(at).unwrap());
    }
    let end = Instant::now() + Duration::from_millis(1500);
    until(|| {
        pump(e, now());
        Instant::now() > end && settled(e)
    });
    assert_eq!(e.status_view().withdrawals(), before);
}
fn told(e: &WorktreeEngine, path: &str) -> &'static str {
    let view = e.status_view();
    let row = view.file_details().find(|r| r.file.path == path).unwrap();
    let known = row.file.known.unwrap();
    match known.states.iter().all(|s| s.outcome == Outcome::Pass) {
        true => "pass",
        false => "fail",
    }
}
/// The watch waits for quiet, so its clock has to go.
fn now() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}
/// After a change, without a reconcile: the watch has to see it.
#[track_caller]
fn becomes(e: &mut WorktreeEngine, path: &str, outcome: &str) {
    until(|| {
        pump(e, now());
        settled(e) && row(e, path).0 && told(e, path) == outcome
    });
}
const WRONG: &str = "export default 2;";

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_repository_made_in_a_tracked_folder_leaves_its_readers_their_results() {
    for ignored in [false, true] {
        let t = scratch(if ignored { "ignored" } else { "tracked" });
        folder(&t);
        if ignored {
            t.write(".gitignore", "sub/\n");
        }
        commit(&t);
        let mut e = start(&t);
        let both = [("a.test.mjs", "pass"), ("b.test.mjs", "pass")];
        stays(&mut e, &both);
        git(t.0.join("repo/sub"), &["init", "-q"]);
        e.reconcile();
        stays(&mut e, &both);
        t.write("sub/x.mjs", WRONG);
        becomes(&mut e, "b.test.mjs", "fail");
        // The marker goes, and the watch stays at the file.
        fs::remove_dir_all(t.0.join("repo/sub/.git")).unwrap();
        stays(&mut e, &[("b.test.mjs", "fail")]);
        t.write("sub/x.mjs", PASS);
        becomes(&mut e, "b.test.mjs", "pass");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_file_of_a_submodule_or_a_linked_worktree_is_an_input_like_any_other() {
    for linked in [false, true] {
        let t = scratch(if linked { "worktree" } else { "submodule" });
        let lib = library(&t);
        let to = t.0.join("repo/sub");
        if linked {
            let to = to.to_str().unwrap();
            git(lib.clone(), &["worktree", "add", "-q", "--detach", to]);
        } else {
            let from = lib.to_str().unwrap();
            git(t.0.join("repo"), &["submodule", "add", "-q", from, "sub"]);
            commit(&t);
        }
        let mut e = start(&t);
        stays(&mut e, &[("a.test.mjs", "pass"), ("b.test.mjs", "pass")]);
        // What no test reads there stays outside.
        t.write("sub/other.mjs", WRONG);
        fs::create_dir(t.0.join("repo/sub/deep")).unwrap();
        t.write("sub/deep/x.mjs", WRONG);
        stays(&mut e, &[("b.test.mjs", "pass")]);
        assert!(e.ledger().paths().lookup(b"sub/other.mjs").is_none());
        t.write("sub/x.mjs", WRONG);
        becomes(&mut e, "b.test.mjs", "fail");
        t.write("sub/x.mjs", PASS);
        becomes(&mut e, "b.test.mjs", "pass");
        // Another commit there replaces the file, as `git submodule update` does.
        fs::write(lib.join("x.mjs"), WRONG).unwrap();
        git(lib.clone(), &["commit", "-qam", "wrong"]);
        let mut head = Command::new("/usr/bin/git");
        let head = head.current_dir(&lib).args(["rev-parse", "HEAD"]).output();
        let head = String::from_utf8(head.unwrap().stdout).unwrap();
        if !linked {
            git(to.clone(), &["fetch", "-q", "origin", "HEAD"]);
        }
        git(to.clone(), &["checkout", "-q", "--detach", head.trim()]);
        becomes(&mut e, "b.test.mjs", "fail");
        // A file that is gone is a change too.
        fs::remove_file(to.join("x.mjs")).unwrap();
        until(|| {
            pump(&mut e, now());
            settled(&e) && !row(&e, "b.test.mjs").0
        });
        t.write("sub/x.mjs", PASS);
        becomes(&mut e, "b.test.mjs", "pass");
        e.shutdown().unwrap();
    }
}

/// The runner finds the test there by its own globs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_of_a_nested_repository_has_its_own_result() {
    let t = scratch("inner");
    folder(&t);
    t.write("sub/c.test.mjs", &node_test("./x.mjs"));
    git(t.0.join("repo/sub"), &["init", "-q"]);
    let mut e = start(&t);
    let names = ["a.test.mjs", "b.test.mjs", "sub/c.test.mjs"];
    stays(&mut e, &names.map(|n| (n, "pass")));
    t.write("sub/x.mjs", WRONG);
    becomes(&mut e, "sub/c.test.mjs", "fail");
    becomes(&mut e, "b.test.mjs", "fail");
    e.shutdown().unwrap();
}

/// Vitest names every module that it transforms, with the hash of its bytes.
/// A folder that a glob names there counts by the names in it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn vitest_has_the_same_answer() {
    let t = Scratch::new("vitest");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(".gitignore", "node_modules/\n");
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['*.test.mjs']}};",
    );
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    let test = |from: &str| {
        format!(
            "import {{it,expect}} from 'vitest';import n from '{from}';it('works',()=>expect(n).toBe(1));"
        )
    };
    t.write("a.test.mjs", &test("./n.mjs"));
    t.write("b.test.mjs", &test("./sub/x.mjs"));
    t.write(
        "c.test.mjs",
        "import {it} from 'vitest';import.meta.glob('./sub/*.mjs');it('works',()=>{});",
    );
    folder(&t);
    git(t.0.join("repo/sub"), &["init", "-q"]);
    let mut e = start(&t);
    let names = ["a.test.mjs", "b.test.mjs", "c.test.mjs"];
    stays(&mut e, &names.map(|n| (n, "pass")));
    let run = |e: &WorktreeEngine| {
        let view = e.status_view();
        let mut rows = view.file_details();
        let row = rows.find(|r| r.file.path == "c.test.mjs").unwrap();
        row.file.known.unwrap().run.run_id.clone()
    };
    let before = run(&e);
    t.write("sub/new.mjs", PASS);
    until(|| {
        pump(&mut e, now());
        settled(&e) && run(&e) != before
    });
    stays(&mut e, &names.map(|n| (n, "pass")));
    t.write("sub/x.mjs", WRONG);
    becomes(&mut e, "b.test.mjs", "fail");
    e.shutdown().unwrap();
}

/// The store has one list of a test's reads for all worktrees. A nested file
/// that only another one's text imports costs no result here.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_read_that_another_worktree_made_costs_no_result_here() {
    for there in [true, false] {
        let t = Scratch::new(if there { "there" } else { "absent" });
        t.write("b.test.mjs", &node_test("./n.mjs"));
        folder(&t);
        if !there {
            fs::remove_file(t.0.join("repo/sub/x.mjs")).unwrap();
        }
        git(t.0.join("repo/sub"), &["init", "-q"]);
        let evidence = object! {"observed" => array![object! {
            "testFile" => object! {"project" => "app", "path" => "b.test.mjs"},
            "paths" => array!["sub/x.mjs"], "directories" => array![]
        }]};
        let seed = Seed {
            observed: Some(evidence),
            ..Seed::default()
        };
        let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        let both = [("a.test.mjs", "pass"), ("b.test.mjs", "pass")];
        stays(&mut e, &both);
        t.write("sub/x.mjs", WRONG);
        e.reconcile();
        stays(&mut e, &both);
        e.shutdown().unwrap();
    }
}
