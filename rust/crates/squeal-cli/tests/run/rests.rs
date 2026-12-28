//! 032-585. A test that changes what it reads with every run rests after three
//! refused runs. A request then says so, and does not wait for it.
use super::{Repo, repairs::until};
use std::{fs, os::unix::fs::symlink, path::Path};

/// It changes what it reads with every run.
const CHANGES: &str = "fs.writeFileSync('left',s);if(fs.readFileSync('left','utf8')!==s)throw 1";
/// It puts its input back, so the key stays as it was asked for. `b` loads
/// beside it, so the file is never empty.
const RESTORES: &str = "const p='package.json',was=fs.readFileSync(p);\
const put=t=>{fs.writeFileSync('left',t);fs.renameSync('left',p)};put(s);\
if(fs.readFileSync(p,'utf8')!==s)throw 1;put(was)";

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

/// The answer of `squeal run suite`. A slow computer sees what `RESTORES`
/// writes before it is taken back. The request follows that (032-697).
fn ask(r: &Repo) -> String {
    r.cli(&["run", "suite", "--wait", "20000"], 3)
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
    let before = runs(&r);
    let text = r.cli(&["run", "--all", "--force", "--wait", "20000"], 3);
    assert!(runs(&r) > before);
    ends_after_three_runs(&r, &text, before);
    r.stop();
}

/// 032-735: a checkpoint follows a file to its new key, but not one that moves
/// its own with every run. Three of `a`, one of `b`, and nothing after the end.
#[track_caller]
fn ends_after_three_runs(r: &Repo, text: &str, before: i64) {
    let id = text.split_whitespace().nth(1).unwrap();
    let end: Option<String> = r
        .db()
        .query_row("SELECT end_state FROM checkpoints WHERE id=?", [id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(end.as_deref(), Some("abandoned"), "{text}");
    let after = runs(r);
    assert!(after <= before + 4, "{before} {after}: {text}");
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(runs(r), after);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_test_that_moves_its_own_key_ends_a_checkpoint_after_three_runs() {
    for args in [&["run", "--all"][..], &["run", "--all", "--force"]] {
        let r = repo("", CHANGES);
        r.cli(&["start"], 0);
        let text = inspect(&r, args);
        // `start` can finish its own three attempts before `--force` wakes
        // the resting file. Count the two sets separately, even when the
        // checkpoint joins a run that started before the request.
        let sql = "SELECT count(*) FROM runs WHERE checkpoint_id IS NULL";
        let baseline: i64 = r.db().query_row(sql, [], |row| row.get(0)).unwrap();
        assert!(baseline <= 4, "{baseline} startup runs: {text}");
        ends_after_three_runs(&r, &text, baseline);
        r.stop();
    }
}

/// 032-697: nor does a group's request go on for ever.
#[test]
#[ignore = "requires pnpm install"]
fn a_test_that_moves_its_own_key_ends_a_groups_request_after_three_runs() {
    for args in [&["run", "tests"][..], &["run", "tests", "a.test.mjs"]] {
        let r = repo("", CHANGES);
        r.cli(&["start"], 0);
        let text = r.cli(&[args, &["--wait", "20000"]].concat(), 3);
        assert!(text.contains("inputs changed during 3 runs"), "{text}");
        let after = runs(&r);
        assert!(after <= 4, "{after}: {text}");
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert_eq!(runs(&r), after);
        r.stop();
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn a_file_of_a_manual_group_runs_again_only_when_asked() {
    let r = repo(
        r#""checks":[{"name":"suite","runner":"vitest","tests":["a.test.mjs"],"at":"manual"}],"#,
        RESTORES,
    );
    // The first run learns what the test reads, which moves the key, and the
    // request goes on at the new one.
    let text = ask(&r);
    let of_a = "SELECT count(*) FROM runs WHERE test_files LIKE '%a.test.mjs%'";
    let of_a = r.db().query_row(of_a, [], |row| row.get::<_, i64>(0));
    assert_eq!(of_a, Ok(3), "{text}");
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
    let text = ask(&r);
    assert!(text.contains(why), "{text}");
    assert_eq!(runs(&r) - before, 3, "{text}");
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
    let text = ask(&r);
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

/// 032-735. The first run of a test reads a file that nobody knew, which moves
/// its key at the same revision. Found with 100 files right after a start.
#[test]
#[ignore = "requires pnpm install"]
fn run_all_after_a_start_has_a_verdict_when_a_first_run_learns_what_it_reads() {
    for args in [
        &["run", "--all"][..],
        &["run", "--all", "--force"],
        &["run", "--fast"],
        // 032-697.
        &["run", "tests"],
        &["run", "tests", "data.txt", "a.test.mjs", "b.test.mjs"],
    ] {
        let r = repo("", "void s;fs.readFileSync('data.txt')");
        let config = r.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        fs::write(
            config,
            text.replace("lookup-then-run-missing", "lookup-only"),
        )
        .unwrap();
        r.put("data.txt", "1");
        r.cli(&["start"], 0);
        let text = r.cli(&[args, &["--wait", "20000"]].concat(), 0);
        assert!(text.contains("no known failures; 2 test files, "), "{text}");
        let line = if args[1].starts_with("--") {
            ", 0 already current, 2 run now"
        } else {
            ", 2 queued by this request"
        };
        assert!(text.contains(line), "{text}");
        assert_eq!(runs(&r), 1);
        r.stop();
    }
}

fn trace(db: &rusqlite::Connection, sql: &str) -> Vec<String> {
    let mut q = db.prepare(sql).unwrap();
    let n = q.column_count();
    q.query_map([], |row| Ok((0..n).map(|i| match row.get_ref(i).unwrap(){
        rusqlite::types::ValueRef::Null => "-".into(),
        rusqlite::types::ValueRef::Text(s) => String::from_utf8_lossy(s).into_owned(),
        v => format!("{v:?}"),
    }).collect::<Vec<_>>().join(" "))).unwrap().map(Result::unwrap).collect()
}

fn inspect(r: &Repo, args: &[&str]) -> String {
    use std::{sync::mpsc, thread, time::{Duration, SystemTime, UNIX_EPOCH}};
    let (tx, rx) = mpsc::channel();
    let db = r.db();
    let monitor = thread::spawn(move || {
        let mut steps = Vec::new();
        let mut version = -1;
        let mut prev = Vec::new();
        loop {
            let v: i64 = db.query_row("pragma data_version", [], |r| r.get(0)).unwrap();
            if v != version {
                version = v;
                let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
                let data = trace(&db,"select k.path,k.revision,k.key,k.pending,s.origin_kind,s.observed_at,s.summary from test_file_keys k left join checks c on c.test_path=k.path and c.kind='file' left join known_states s on s.check_id=c.id order by k.path");
                for line in &data { if !prev.contains(line) { steps.push(format!("{stamp} {line}")); } }
                prev = data;
            }
            if !matches!(rx.recv_timeout(Duration::from_millis(5)), Err(mpsc::RecvTimeoutError::Timeout)) {break;}
        }
        steps
    });
    let trial = std::env::var("TRIAL").unwrap().parse::<u64>().unwrap();
    match trial {
        1..=4 => until(|| rests(r)),
        5..=8 => until(|| runs(r) >= 1),
        9..=12 => until(|| runs(r) >= 2),
        _ => thread::sleep(Duration::from_millis(100 + (trial-13)*65)),
    }
    let text = r.cli(&[args, &["--wait", "20000"]].concat(), 3);
    tx.send(()).unwrap();
    let steps = monitor.join().unwrap();
    let db = r.db();
    println!("{args:?} {} rows: {text}",runs(r));
    for step in steps {println!("KEY {step}");}
    for table in ["runs", "checkpoints", "revisions", "known_states"] {
        for row in trace(&db,&format!("select * from {table} order by rowid")) { println!("{table} {row}"); }
    }
    text
}
