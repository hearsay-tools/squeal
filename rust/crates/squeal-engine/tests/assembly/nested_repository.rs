//! 032-767: a test imports a file of a nested repository, whose folder git
//! does not describe. That cost every test of the project its result.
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
/// `a` has its result, `b` says why it has none, and the keys stay.
#[track_caller]
fn tells(e: &mut WorktreeEngine, why: &str) {
    until(|| {
        pump(e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        settled(e) && row(e, "b.test.mjs").1.is_some()
    });
    assert_eq!(row(e, "b.test.mjs"), (false, Some(why.into())));
    let before = e.status_view().withdrawals();
    for at in 1000..1003 {
        assert!(e.confirm_inputs(at).unwrap());
    }
    let end = Instant::now() + Duration::from_millis(1500);
    until(|| {
        pump(e, 0);
        Instant::now() > end && settled(e)
    });
    assert_eq!(e.status_view().withdrawals(), before);
}
const NESTED: &str = "it imports sub/x.mjs, a file of the nested repository sub";

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_repository_made_in_a_tracked_folder_costs_only_its_readers() {
    for ignored in [false, true] {
        let t = scratch(if ignored { "ignored" } else { "tracked" });
        folder(&t);
        if ignored {
            t.write(".gitignore", "sub/\n");
        }
        commit(&t);
        let mut e = start(&t);
        until(|| {
            pump(&mut e, 0);
            e.control().ready && row(&e, "a.test.mjs").0 && row(&e, "b.test.mjs").0
        });
        git(t.0.join("repo/sub"), &["init", "-q"]);
        e.reconcile();
        tells(&mut e, NESTED);
        // It ends with the repository.
        fs::remove_dir_all(t.0.join("repo/sub/.git")).unwrap();
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            settled(&e) && row(&e, "b.test.mjs") == (true, None)
        });
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_submodule_and_a_linked_worktree_cost_only_their_readers() {
    for linked in [false, true] {
        let t = scratch(if linked { "worktree" } else { "submodule" });
        let lib = library(&t);
        let to = t.0.join("repo/sub");
        if linked {
            let to = to.to_str().unwrap();
            git(lib, &["worktree", "add", "-q", "--detach", to]);
        } else {
            let lib = lib.to_str().unwrap();
            git(t.0.join("repo"), &["submodule", "add", "-q", lib, "sub"]);
            commit(&t);
        }
        let mut e = start(&t);
        tells(&mut e, NESTED);
        e.shutdown().unwrap();
    }
}

/// The runner finds the test there by its own globs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_of_a_nested_repository_costs_no_other_its_result() {
    let t = scratch("inner");
    folder(&t);
    t.write("sub/c.test.mjs", &node_test("./x.mjs"));
    git(t.0.join("repo/sub"), &["init", "-q"]);
    let mut e = start(&t);
    tells(&mut e, NESTED);
    let own = "it is a file of the nested repository sub";
    assert_eq!(row(&e, "sub/c.test.mjs"), (false, Some(own.into())));
    e.shutdown().unwrap();
}

/// Vitest names every module that it transforms, with the hash of its bytes.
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
    tells(&mut e, NESTED);
    assert!(row(&e, "c.test.mjs").1.is_some());
    e.shutdown().unwrap();
}
