//! 032-585. A test that changes what it reads with every run rests after three
//! refused runs. A request then says so, and does not wait for it.
use super::{Repo, repairs::until};
use std::{fs, os::unix::fs::symlink, path::Path};

/// It changes what it reads with every run.
const CHANGES: &str = "fs.writeFileSync('left',s);if(fs.readFileSync('left','utf8')!==s)throw 1";
/// It puts its input back, so the key stays as it was asked for.
const RESTORES: &str = "const p='package.json',was=fs.readFileSync(p);fs.writeFileSync(p,s);\
if(fs.readFileSync(p,'utf8')!==s)throw 1;fs.writeFileSync(p,was)";

const ID: [&str; 4] = ["-c", "user.name=T", "-c", "user.email=t@example.org"];

/// `a` has this body, `b` is an ordinary test.
fn repo(checks: &str, body: &str) -> Repo {
    let r = Repo::new();
    let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    let modules = r.root.join("node_modules");
    let _ = fs::create_dir(&modules);
    symlink(vitest.canonicalize().unwrap(), modules.join("vitest")).unwrap();
    r.put(
        "squeal.config.json",
        &format!(
            r#"{{{checks}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
        ),
    );
    r.put(".gitignore", "node_modules/\nleft\n");
    r.put("package.json", r#"{"type":"module"}"#);
    r.put(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs']}};",
    );
    r.put(
        "a.test.mjs",
        &format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';it('works',()=>{{const s=String(Math.random());{body}}});"
        ),
    );
    r.put(
        "b.test.mjs",
        "import {it} from 'vitest';it('works',()=>{});",
    );
    let _ = fs::remove_file(r.root.join("x.test.mjs"));
    r
}

/// The runs of `a`, one of which can be refused.
fn runs(r: &Repo) -> i64 {
    r.db()
        .query_row("SELECT count(*) FROM runs", [], |row| row.get(0))
        .unwrap()
}

fn rests(r: &Repo) -> bool {
    r.db()
        .query_row(
            "SELECT count(*) FROM known_states WHERE summary LIKE '%3 runs in a row%'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .is_ok_and(|n| n > 0)
}

/// The answer of `squeal run suite`, and whether it took one request. A slow
/// computer sees what `RESTORES` writes before it is taken back. That is a new
/// revision, and the request rightly ends there without a verdict: ask again.
fn ask(r: &Repo) -> (String, bool) {
    let mut once = true;
    loop {
        let text = r.cli(&["run", "suite", "--wait", "20000"], 3);
        if !text.contains("was recorded after the request's revision") {
            return (text, once);
        }
        once = false;
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn run_all_takes_a_resting_file_as_unknown_and_names_it() {
    let r = repo("", CHANGES);
    r.cli(&["start"], 0);
    until(|| rests(&r));
    let before = runs(&r);
    let text = r.cli(&["run", "--all", "--wait", "10000"], 3);
    let why = "1 test file without a current result at revision";
    assert!(text.contains(why), "{text}");
    let why = "\n  a.test.mjs: inputs changed during 3 runs in a row (left); next run not before ";
    assert!(text.contains(why), "{text}");
    let line = "0 test files to run, 1 already current, 1 not run after refused runs";
    assert!(text.contains(line), "{text}");
    assert_eq!(runs(&r), before);
    // What can run does, and a change of what the other tests read ends nothing.
    r.put(
        "b.test.mjs",
        "import {it} from 'vitest';it('works',()=>{});//",
    );
    let text = r.cli(&["run", "--all", "--wait", "10000"], 3);
    assert!(text.contains("(1 unknown):\n  a.test.mjs: "), "{text}");
    assert_eq!(runs(&r), before + 1);
    let full = &r.json(&["status", "--json"], 0)["fullSuite"];
    assert_eq!(full["lastCompletedRevision"], squeal_json::Value::Null);
    // Asked for by force, it runs.
    r.cli(&["run", "--all", "--force", "--wait", "10000"], 3);
    assert!(runs(&r) > before + 1);
    r.stop();
}

#[test]
#[ignore = "requires pnpm install"]
fn a_file_of_a_manual_group_runs_again_only_when_asked() {
    let r = repo(
        r#""checks":[{"name":"suite","runner":"vitest","tests":["a.test.mjs"],"at":"manual"}],"#,
        RESTORES,
    );
    // The first run learns what the test reads, which moves the key. A run
    // that was asked for at the old key does not go on at the new one.
    let (text, once) = ask(&r);
    let new = text.contains("(1 unknown):\n  a.test.mjs\n");
    assert!(new || !once, "{text}");
    let (text, _) = ask(&r);
    let why = "; it runs again only when you ask (`squeal run suite`)";
    assert!(text.contains(why), "{text}");
    assert!(
        text.contains("a.test.mjs: inputs changed during 3 runs in a row (package.json)"),
        "{text}"
    );
    r.cli(&["status", "--wait", "20000", "b.test.mjs"], 0);
    let before = runs(&r);
    let status = r.cli(&["status", "--full"], 0);
    assert!(status.contains(why), "{status}");
    assert!(!status.contains("next run"), "{status}");
    assert_eq!(runs(&r), before);
    let text = r.cli(&["run", "--all", "--wait", "10000"], 3);
    assert!(text.contains(why), "{text}");
    assert_eq!(runs(&r), before);
    // Asked again, it has three runs again.
    let (text, once) = ask(&r);
    assert!(text.contains(why), "{text}");
    let more = runs(&r) - before;
    assert!(more == 3 || !once && more > 3, "{more} runs");
    // A wait that names it asks for a run too, and ends with the answer.
    // It has none when it saw the revision of `ask` above.
    until(|| {
        let text = r.cli(&["status", "--wait", "20000", "a.test.mjs"], 3);
        assert!(!text.contains("deadline"), "{text}");
        text.contains(why)
    });
    r.stop();
}

/// The commit moves no key and no path that the test reads.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_of_a_commit_group_gets_one_run_at_each_new_commit() {
    let r = repo(
        r#""checks":[{"name":"suite","runner":"vitest","tests":["a.test.mjs"],"at":"commit"}],"#,
        RESTORES,
    );
    let git = |args: &[&str]| {
        let out = r.cmd("git").args(ID).args(args).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    git(&["add", "."]);
    git(&["commit", "-qm", "first"]);
    ask(&r);
    let (text, _) = ask(&r);
    let why = "; it runs again only at the next commit or when you ask (`squeal run suite`)";
    assert!(text.contains(why), "{text}");
    r.cli(&["status", "--wait", "20000", "b.test.mjs"], 0);
    let mut before = runs(&r);
    // Each wait looks at the worktree, so a commit is seen. None: no run.
    let looks = |times: usize| (0..times).for_each(|_| r.wait_for_status());
    looks(3);
    assert_eq!(runs(&r), before);
    for readme in [false, true] {
        if readme {
            r.put("README.md", "new");
            git(&["add", "README.md"]);
        }
        git(&["commit", "--allow-empty", "-qm", "next"]);
        until(|| {
            r.wait_for_status();
            runs(&r) > before
        });
        looks(4);
        before += 1;
        assert_eq!(runs(&r), before, "one run, readme: {readme}");
        let text = r.cli(&["status", "a.test.mjs"], 3);
        assert!(text.contains(why), "{text}");
    }
    r.stop();
}
