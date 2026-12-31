//! 032-1272: git does not tell of a name that it ignores, and only a listing
//! knows which folders the tests list. A start compares them before that.
use super::*;

const ALL: &str = "all 2 test files current";

/// `a.test.mjs` passes with one name in `out/`, which git ignores. Vitest runs
/// it: nobody records what a test of node:test lists.
fn listing() -> Linked {
    let linked = Linked::new();
    let root = &linked.repo.root;
    let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    std::os::unix::fs::symlink(vitest, linked.shared[0].join("vitest")).unwrap();
    let config = "export default {test:{cache:false,include:['a.test.mjs']}};";
    fs::write(root.join("vitest.config.mjs"), config).unwrap();
    let config = r#"{"nodeTest":[{"name":"sub","cwd":"sub","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
    fs::write(root.join("squeal.config.json"), config).unwrap();
    fs::write(root.join(".gitignore"), "node_modules\nout/\n").unwrap();
    fs::create_dir(root.join("out")).unwrap();
    fs::write(root.join("out/one"), "").unwrap();
    let test = "import {test} from 'vitest'; import fs from 'node:fs'; \
                test('a',()=>{if(fs.readdirSync('out').length!==1)throw Error('wrong')});";
    fs::write(root.join("a.test.mjs"), test).unwrap();
    linked.settle(0);
    linked
}

/// No runner answers here before the start does.
#[test]
#[ignore = "requires pnpm install"]
fn a_name_that_git_ignores_and_that_came_while_stopped_leaves_no_pass_current() {
    let linked = listing();
    let repo = &linked.repo;
    let hold = repo.runtime.join("hold");
    let two = repo.root.join("out/two");
    let none = || {
        let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "DELETE FROM meta WHERE key LIKE 'dev.ledger.%.folders'";
        assert_eq!(db.execute(sql, []).unwrap(), 1);
    };
    let cases: [(&str, bool, i32, &dyn Fn()); 6] = [
        ("unchanged", true, 0, &|| {}),
        ("it came", false, 1, &|| fs::write(&two, "").unwrap()),
        ("a failure is current too", true, 1, &|| {}),
        ("it went", false, 0, &|| fs::remove_file(&two).unwrap()),
        ("a daemon that does not write the row", false, 0, &none),
        ("unchanged again", true, 0, &|| {}),
    ];
    for (name, current, exit, change) in cases {
        stop(repo);
        change();
        fs::write(&hold, "").unwrap();
        let text = linked.start();
        assert_eq!(text.contains(ALL), current, "{name}: {text}");
        let text = say(&mut repo.cli(), &["status"]).1;
        assert_eq!(text.contains(ALL), current, "{name}: {text}");
        fs::remove_file(&hold).unwrap();
        linked.settle(exit);
    }
}

/// The start keeps its word until the next look, though no listing has ended.
#[test]
#[ignore = "requires pnpm install"]
fn a_name_that_git_ignores_and_that_comes_after_a_start_is_seen_by_the_next_look() {
    let linked = listing();
    let repo = &linked.repo;
    let mute = repo.runtime.join("mute");
    stop(repo);
    fs::write(&mute, "").unwrap();
    let text = linked.start();
    assert!(text.contains(ALL), "{text}");
    fs::write(repo.root.join("out/two"), "").unwrap();
    // A commit takes no key back, but the daemon looks.
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "look"];
    let done = repo.command("git").args(who).args(commit).status();
    assert!(done.unwrap().success());
    let changed = Instant::now();
    while say(&mut repo.cli(), &["status"]).1.contains(ALL) {
        assert!(changed.elapsed() < BOUND);
        thread::sleep(Duration::from_millis(50));
    }
    fs::remove_file(&mute).unwrap();
    linked.settle(1);
}
