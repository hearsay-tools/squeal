//! A hold, a conflict or a lost key during a look.
use super::*;

fn held(r: &Repo) {
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let held = object! {"v"=>1,"entries"=>vec![object!{
        "command"=>"c","token"=>"t","since"=>1,"until"=>9_000_000_000_000_i64,
        "child"=>Value::Null,"wrapper"=>Value::Null,"placement"=>"p","remoteMachineId"=>"m"
    }]};
    let row = (format!("command-hold:{id}"), to_string(&held));
    db(r).execute("INSERT INTO meta VALUES (?,?)", row).unwrap();
}

/// It is told once nothing else lands, and nothing starts under a hold.
#[test]
fn a_hold_that_begins_is_told() {
    for at in STEPS {
        let told = wait_and(&with(PASS), (20_000, &[FILE]), at, held, false);
        told.again();
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["outcome"], "on-hold", "{}", told.why);
    }
}

fn git(r: &Repo, args: &[&str]) {
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    let out = r.cmd("git").args(who).args(args).output().unwrap();
    assert!(
        out.status.success() || args[0] == "merge",
        "{args:?} {out:?}"
    );
}

/// Two branches that conflict in a file which no test reads.
fn branched() -> Arc<Repo> {
    let r = with(PASS);
    git(&r, &["add", "."]);
    git(&r, &["commit", "-qm", "base"]);
    git(&r, &["branch", "-M", "ours"]);
    git(&r, &["checkout", "-qb", "side"]);
    for branch in ["side", "ours"] {
        git(&r, &["checkout", "-q", branch]);
        fs::write(r.root.join("a"), branch).unwrap();
        git(&r, &["add", "a"]);
        git(&r, &["commit", "-qm", branch]);
    }
    r.status(&["--wait=20000", FILE], 0);
    r
}

fn held_by_merge(r: &Repo, held: bool) {
    until("the hold of a merge", || {
        let sql = "SELECT count(*) FROM meta WHERE key LIKE 'merge-hold:%'";
        let n: i64 = db(r).query_row(sql, [], |row| row.get(0)).unwrap();
        (n > 0) == held
    });
}

/// No path that the test reads is part of it.
#[test]
fn a_conflict_that_begins_is_told() {
    for at in STEPS {
        let told = wait(&branched(), (20_000, &[FILE]), at, |r| {
            git(r, &["merge", "side"]);
            held_by_merge(r, true);
        });
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["outcome"], "on-hold", "{}", told.why);
    }
}

/// The daemon had it when the look began, and nothing of it is there when it ends.
#[test]
fn a_hold_that_ends_is_no_hold() {
    let r = with(PASS);
    held(&r);
    let free = sql("DELETE FROM meta WHERE key LIKE 'command-hold:%'");
    let told = wait(&r, (20_000, &["m.mjs"]), Step::Before, free);
    told.ends(0, "pass");
    told.again();
}

pub(super) fn sql(text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| {
        let db = db(r);
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db.execute_batch(text).unwrap();
    }
}

const GONE: &str = "UPDATE test_file_keys SET key=key||'-gone'";

#[test]
fn a_key_that_is_gone_is_no_verdict() {
    for at in STEPS {
        for test in [PASS, FAIL] {
            let told = wait(&with(test), (2500, &[FILE]), at, sql(GONE));
            assert_eq!(told.code, Some(3), "{}", told.why);
            assert_eq!(told.selection()["result"], "none", "{}", told.why);
        }
    }
}

/// It is away only while the status is read, which so has no failure to show.
#[test]
fn a_key_that_came_back_is_the_same_result() {
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let r = with(test);
        let (here, due) = (r.clone(), AtomicBool::new(true));
        let relay = Relay::crowded(&r, move |step| {
            match step {
                Step::Before if due.load(Ordering::Acquire) => sql(GONE)(&here),
                Step::Proof if due.swap(false, Ordering::AcqRel) => {
                    sql("UPDATE test_file_keys SET key=replace(key,'-gone','')")(&here);
                }
                _ => (),
            }
            true
        });
        let (child, _) = spawn_via(&r, &relay, &["--wait=20000", FILE]);
        ended(child, &relay).ends(code, result);
    }
}
