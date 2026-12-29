//! 032-904, spec 001 D6: a new failure is told at once, and its file runs once
//! more by itself.
use super::fixture::*;
use squeal_daemon::registration::Handle;
use squeal_engine::{assembly::FileStatus, outcomes::Outcome};
use squeal_json::{Value, parse};
use squeal_scheduler::Phase;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const X: &str = "x.test.mjs";
/// For a set-up of many runs, on a slow machine.
const SLOW: Duration = Duration::from_secs(120);

/// A test that marks each of its runs with one byte beside the checkout, fails
/// in the first `red` of them, and stays in run `n` while `hold<n>` exists.
fn flaky(repo: &Repo, name: &str, red: usize) {
    let dir = repo.root.parent().unwrap().to_str().unwrap();
    let text = format!(
        "import test from 'node:test';
import {{appendFileSync,existsSync,readFileSync}} from 'node:fs';
const at='{dir}/{name}.runs';
appendFileSync(at,'x');
const n=readFileSync(at,'utf8').length;
test('works',async()=>{{
 while(existsSync('{dir}/hold'+n))await new Promise(r=>setTimeout(r,10));
 if(n<={red})throw Error('red');
}});
test('other',()=>{{}});
"
    );
    fs::write(repo.root.join(name), text).unwrap();
}
fn repo(red: usize) -> Repo {
    let repo = Repo::live("", true);
    flaky(&repo, X, red);
    repo
}
fn hold(repo: &Repo, n: usize) -> PathBuf {
    let path = repo.root.parent().unwrap().join(format!("hold{n}"));
    fs::write(&path, "").unwrap();
    path
}
/// How often the file itself began.
fn began(repo: &Repo, name: &str) -> usize {
    let at = repo.root.parent().unwrap().join(format!("{name}.runs"));
    fs::read(at).map_or(0, |b| b.len())
}
fn meta(repo: &Repo, name: &str) -> Value {
    use rusqlite::OptionalExtension;
    let text: Option<String> = repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
            .optional()
    });
    text.map_or(Value::Null, |t| parse(&t).unwrap())
}
fn wt(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}
/// The paths of the remembered looks, with whether each is still to come.
fn looks(repo: &Repo) -> Vec<(String, bool)> {
    let row = meta(repo, &format!("reruns:{}", wt(&repo.root)));
    let entry = |v: &Value| {
        let path = v["testFile"]["path"].as_str().unwrap().to_owned();
        (path, v["pending"].as_bool().unwrap())
    };
    let mut looks: Vec<_> = row.as_array().into_iter().flatten().map(entry).collect();
    looks.sort();
    looks
}
fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}
fn news(repo: &Repo) -> Vec<String> {
    repo.read(|tx| {
        tx.prepare(
            "SELECT t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
             WHERE c.kind='test' ORDER BY t.id",
        )?
        .query_map([], |r| r.get(0))?
        .collect()
    })
}
fn file(h: &Handle, name: &str) -> Option<FileStatus> {
    let files = h.status(true, end()).unwrap().detail.unwrap().files;
    files.into_iter().find(|f| f.file.path == name)
}
fn has(h: &Handle, name: &str, outcome: Outcome) -> bool {
    file(h, name).is_some_and(|f| {
        f.current && {
            let red = f
                .known
                .unwrap()
                .states
                .iter()
                .any(|s| s.outcome == Outcome::Fail);
            red == (outcome == Outcome::Fail)
        }
    })
}
/// Another file changes and runs: whatever was still queued has had its turn.
fn settle(repo: &Repo, h: &Handle) {
    let name = "settle.test.mjs";
    let text = format!(
        "import test from 'node:test';test('{}',()=>{{}});",
        runs(repo)
    );
    fs::write(repo.root.join(name), text).unwrap();
    let before = runs(repo);
    wait(|| runs(repo) > before && has(h, name, Outcome::Pass));
    wait(|| !h.last().unwrap().running);
}
fn start(repo: &Repo) -> (squeal_daemon::registration::Owners, Handle) {
    let (pool, _) = single_slot(repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    (pool, h)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_is_told_at_once_and_a_pass_of_the_second_run_replaces_it() {
    let repo = repo(1);
    let second = hold(&repo, 2);
    let (_pool, h) = start(&repo);
    wait(|| began(&repo, X) == 2);
    // It is told and stands while the second run is open, which is no news.
    assert_eq!(news(&repo), ["first-seen-fail"]);
    let during = file(&h, X).unwrap();
    assert!(during.current && has(&h, X, Outcome::Fail), "{during:?}");
    assert_eq!(during.phase, Some(Phase::Settled));
    let pending: Option<String> =
        repo.read(|tx| tx.query_row("SELECT pending FROM test_file_keys", [], |r| r.get(0)));
    assert_eq!(pending, None);
    assert_eq!(looks(&repo), [(X.to_owned(), true)]);
    // A hook has the whole proof as well.
    let proof = h.evidence(end()).unwrap();
    assert!(proof.fresh && proof.files[0].current, "{proof:?}");
    assert!(h.recheck(&proof, end()).unwrap());
    fs::remove_file(second).unwrap();
    wait(|| has(&h, X, Outcome::Pass));
    assert_eq!(news(&repo), ["first-seen-fail", "fail-to-pass"]);
    assert_eq!(looks(&repo), [(X.to_owned(), false)]);
    let flaky = meta(&repo, "flaky-checks");
    let note = flaky.as_object().unwrap().iter().next().unwrap().1;
    assert_eq!(
        (&note["from"], &note["to"]),
        (&"fail".into(), &"pass".into())
    );
    settle(&repo, &h);
    assert_eq!(began(&repo, X), 2);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_test_that_fails_twice_is_told_once_and_stays_red_over_an_edit_without_another_look() {
    let repo = repo(9);
    let (_pool, h) = start(&repo);
    wait(|| looks(&repo) == [(X.to_owned(), false)]);
    settle(&repo, &h);
    assert_eq!((began(&repo, X), has(&h, X, Outcome::Fail)), (2, true));
    assert_eq!(news(&repo), ["first-seen-fail"]);
    let key = file(&h, X).unwrap().key;
    let at = repo.root.join(X);
    let text = fs::read_to_string(&at).unwrap();
    fs::write(&at, text + "// edit").unwrap();
    wait(|| file(&h, X).is_some_and(|f| f.current && f.key != key));
    settle(&repo, &h);
    assert_eq!(began(&repo, X), 3);
    assert!(!h.retire(end()).unwrap().failed);
}

/// Two at once, and a pass that an edit breaks.
#[test]
#[ignore = "requires paired Node executables"]
fn two_new_failures_of_one_tier_each_run_once_more() {
    let repo = repo(0);
    flaky(&repo, "y.test.mjs", 0);
    let (_pool, h) = start(&repo);
    let both = |o| has(&h, X, o) && has(&h, "y.test.mjs", o);
    wait(|| both(Outcome::Pass));
    flaky(&repo, X, 2);
    flaky(&repo, "y.test.mjs", 9);
    let done = |n: &str| (n.to_owned(), false);
    wait(|| looks(&repo) == [done(X), done("y.test.mjs")]);
    settle(&repo, &h);
    assert!(has(&h, X, Outcome::Pass) && has(&h, "y.test.mjs", Outcome::Fail));
    assert_eq!((began(&repo, X), began(&repo, "y.test.mjs")), (3, 3));
    let news = news(&repo);
    let count = |k: &str| news.iter().filter(|n| *n == k).count();
    assert_eq!((count("pass-to-fail"), count("fail-to-pass")), (2, 1));
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn more_than_eight_new_failures_of_one_tier_run_once_and_a_note_says_so() {
    let repo = repo(0);
    let names: Vec<_> = (0..9).map(|n| format!("n{n}.test.mjs")).collect();
    fs::write(repo.root.join("shared.mjs"), "export const red=false;").unwrap();
    let dir = repo.root.parent().unwrap().to_str().unwrap();
    for n in &names {
        let text = format!(
            "import test from 'node:test';import {{red}} from './shared.mjs';
import {{appendFileSync}} from 'node:fs';appendFileSync('{dir}/{n}.runs','x');
test('works',()=>{{if(red)throw Error('red')}});"
        );
        fs::write(repo.root.join(n), text).unwrap();
    }
    // One tier takes them all.
    let config = repo.root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let size = r#"{"runner":{"tierSize":9},"#;
    fs::write(config, text.replacen('{', size, 1)).unwrap();
    let (_pool, h) = start(&repo);
    wait(|| names.iter().all(|n| has(&h, n, Outcome::Pass)));
    fs::write(repo.root.join("shared.mjs"), "export const red=true;").unwrap();
    wait(|| names.iter().all(|n| has(&h, n, Outcome::Fail)));
    settle(&repo, &h);
    let counts: Vec<_> = names.iter().map(|n| began(&repo, n)).collect();
    assert_eq!(counts, [2; 9], "{:?} {:?}", looks(&repo), runs(&repo));
    assert_eq!(looks(&repo), []);
    let notes = meta(&repo, &format!("notes.{}", wt(&repo.root)));
    let notes = notes.as_array().unwrap();
    // The host can also warn about the bare x and settle tests (032-1126).
    let mut breaks = notes
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .filter(|s| s.contains("a mass break"));
    let text = breaks.next().expect("the mass break note");
    assert_eq!(breaks.next(), None, "{notes:?}");
    let named = text
        .strip_prefix(
            "9 test files failed anew in one tier, more than the 8 Squeal re-runs: \
             a mass break is not re-run (",
        )
        .and_then(|t| t.strip_suffix(" and 4 more)"));
    let mut named: Vec<_> = named.expect(text).split(", ").collect();
    named.sort_unstable();
    named.dedup();
    assert!(named.len() == 5 && named.iter().all(|n| names.iter().any(|m| m == n)));
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_second_run_that_a_restart_cut_is_made_by_the_next_daemon() {
    for (lookup_only, edited) in [(false, false), (true, false), (true, true)] {
        let repo = repo(1);
        let second = hold(&repo, 2);
        let (pool, h) = start(&repo);
        wait(|| began(&repo, X) == 2);
        assert!(!h.retire(end()).unwrap().failed);
        fs::remove_file(second).unwrap();
        assert_eq!(looks(&repo), [(X.to_owned(), true)]);
        if lookup_only {
            let at = repo.root.join("squeal.config.json");
            let text = fs::read_to_string(&at).unwrap();
            fs::write(&at, text.replace("lookup-then-run-missing", "lookup-only")).unwrap();
        }
        if edited {
            // Its key moved, so the look is over: a miss like any other.
            fs::write(
                repo.root.join(X),
                "import test from 'node:test';test('a',()=>{});",
            )
            .unwrap();
        }
        let h = pool.start(settings(&repo.root)).unwrap();
        if edited {
            settle(&repo, &h);
            assert_eq!(began(&repo, X), 2);
        } else {
            wait(|| has(&h, X, Outcome::Pass));
            assert_eq!(news(&repo), ["first-seen-fail", "fail-to-pass"]);
            assert_eq!(looks(&repo), [(X.to_owned(), false)]);
            settle(&repo, &h);
            assert_eq!(began(&repo, X), 3);
        }
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// Meanwhile an edit: the run at the new key is an ordinary one.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_during_the_second_run_ends_it_and_runs_once() {
    let repo = repo(9);
    let second = hold(&repo, 2);
    let (_pool, h) = start(&repo);
    wait(|| began(&repo, X) == 2);
    let key = file(&h, X).unwrap().key;
    let at = repo.root.join(X);
    let text = fs::read_to_string(&at).unwrap();
    fs::write(&at, text + "// edit").unwrap();
    // The edited file is owed a run, which is seen again.
    wait(|| file(&h, X).is_some_and(|f| f.key != key));
    fs::remove_file(second).unwrap();
    wait(|| file(&h, X).is_some_and(|f| f.current && f.key != key));
    settle(&repo, &h);
    assert_eq!(began(&repo, X), 3);
    assert_eq!(looks(&repo), [(X.to_owned(), false)]);
    assert!(!h.retire(end()).unwrap().failed);
}

/// 001-170 has it run here before it counts. Two runs failed then.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_of_another_worktree_runs_here_once_and_not_again() {
    let repo = repo(9);
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "flaky"]);
    let peer = repo.linked();
    let (pool, _) = single_slot(&repo);
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| looks(&repo) == [(X.to_owned(), false)]);
    assert!(!a.retire(end()).unwrap().failed);
    assert_eq!(began(&repo, X), 2);
    let b = pool.start(settings(&peer)).unwrap();
    wait(|| has(&b, X, Outcome::Fail) && !b.last().unwrap().running);
    fs::write(
        peer.join("z.test.mjs"),
        "import test from 'node:test';test('z',()=>{});",
    )
    .unwrap();
    wait(|| has(&b, "z.test.mjs", Outcome::Pass) && !b.last().unwrap().running);
    assert_eq!(began(&repo, X), 3);
    assert_eq!(meta(&repo, &format!("reruns:{}", wt(&peer))), Value::Null);
    assert!(!b.retire(end()).unwrap().failed);
}

/// A run of a named group can cost minutes, so its failures stand. But an error after all
/// its tests passed is looked at again, and `why` keeps the first one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_of_a_named_group_runs_again_only_for_a_failure_after_its_tests_passed() {
    for after in [false, true] {
        let repo = repo(1);
        let at = repo.root.join(X);
        if after {
            let text = fs::read_to_string(&at).unwrap();
            let text = text.replace("if(n<=1)throw Error('red');", "");
            let exit = "process.on('exit',()=>{if(n<=1)process.exitCode=7});";
            fs::write(&at, text + exit).unwrap();
        }
        let config = repo.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let slow = r#"{"checks":[{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"edit"}],"#;
        fs::write(&config, text.replacen('{', slow, 1)).unwrap();
        let (_pool, h) = start(&repo);
        if after {
            wait(|| has(&h, X, Outcome::Pass));
            let first = meta(&repo, "rerun-first-failures");
            let first = first.as_object().unwrap().iter().next().unwrap().1;
            assert!(first["failure"].as_str().is_some_and(|f| !f.is_empty()));
            assert_eq!(first["worktreeId"], wt(&repo.root).as_str());
        } else {
            wait(|| has(&h, X, Outcome::Fail));
            assert_eq!(looks(&repo), []);
        }
        settle(&repo, &h);
        assert_eq!(began(&repo, X), 1 + usize::from(after));
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// 032-985: the runner of the file can be away for a while.
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_run_comes_also_when_its_runner_was_away() {
    for case in ["settings", "restart", "gone"] {
        let repo = repo(1);
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let link = repo.root.parent().unwrap().join("app-node");
        let there = || std::os::unix::fs::symlink(&node, &link).unwrap();
        there();
        let policy = |app: &str| {
            let text = format!(
                r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[
                {{"name":"app","node":"{app}","include":["x.test.mjs"]}},
                {{"name":"other","node":"{node}","include":["settle.test.mjs","y.test.mjs"]}}],
                "coverage":{{"enabled":false}}}}"#
            );
            fs::write(repo.root.join("squeal.config.json"), text).unwrap();
        };
        let app = link.to_str().unwrap();
        policy(app);
        flaky(&repo, "y.test.mjs", 0);
        let second = hold(&repo, 2);
        let (pool, mut h) = start(&repo);
        wait(|| began(&repo, X) == 2);
        match case {
            "gone" => fs::remove_file(&link).unwrap(),
            "settings" => policy("/nonexistent/node"),
            _ => {
                assert!(!h.retire(end()).unwrap().failed);
                policy("/nonexistent/node");
                h = pool.start(settings(&repo.root)).unwrap();
            }
        }
        flaky(&repo, "y.test.mjs", 0);
        wait(|| h.last().is_ok_and(|o| o.failed_runners == 1));
        fs::remove_file(second).unwrap();
        settle(&repo, &h);
        match case {
            "gone" => there(),
            _ => policy(app),
        }
        wait(|| h.last().is_ok_and(|o| o.ready && o.failed_runners == 0));
        wait(|| has(&h, X, Outcome::Pass));
        settle(&repo, &h);
        assert_eq!(began(&repo, X), 3, "{case}");
        assert_eq!(looks(&repo), [(X.to_owned(), false)]);
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// 032-985: before what changed while no daemon ran, also when an edit comes
/// meanwhile. That one goes first.
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_run_does_not_wait_for_the_files_that_changed_before_the_start() {
    for edited in [false, true] {
        let repo = repo(0);
        let dir = repo.root.parent().unwrap().to_str().unwrap().to_owned();
        let shared = repo.root.join("shared.mjs");
        fs::write(&shared, "export default 1;").unwrap();
        for i in 0..60 {
            let text = format!(
                "import test from 'node:test';import './shared.mjs';
import {{appendFileSync}} from 'node:fs';
test('works',()=>{{appendFileSync('{dir}/old','x')}});"
            );
            fs::write(repo.root.join(format!("n{i:02}.test.mjs")), text).unwrap();
        }
        let old = || fs::read(format!("{dir}/old")).map_or(0, |b| b.len());
        let (pool, h) = start(&repo);
        // 62 files, two at a time: a Mac of the CI can need more than one wait.
        let all = |n: usize| crate::poll::until(Instant::now() + SLOW, 20, || old() == n);
        all(60);
        wait(|| has(&h, X, Outcome::Pass));
        wait(|| !h.last().unwrap().running);
        assert!(!h.retire(end()).unwrap().failed);
        // It fails in its next run, and every other file runs again as well.
        let at = repo.root.join(X);
        let text = fs::read_to_string(&at).unwrap();
        fs::write(&at, text.replace("n<=0", "n==2")).unwrap();
        fs::write(&shared, "export default 2;").unwrap();
        let first = hold(&repo, 2);
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| began(&repo, X) == 2);
        if edited {
            flaky(&repo, "y.test.mjs", 0);
        }
        let before = old();
        fs::remove_file(first).unwrap();
        wait(|| began(&repo, X) == 3);
        let during = old() - before;
        // Its own run and the edit's have some places left for them.
        assert!(during <= 12, "{during} older files ran before it");
        if edited {
            assert_eq!(began(&repo, "y.test.mjs"), 1);
        }
        all(120);
        wait(|| has(&h, X, Outcome::Pass));
        assert!(!h.retire(end()).unwrap().failed);
    }
}
