//! 032-1128: the checkpoint owns fresh runs, not a stored result.
use super::*;

#[test]
fn warmup_reruns_current_tests_and_owns_only_this_checkpoints_reads() {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "observe":{"runtimeInputs":false},"slow":{"include":["x.test.mjs"]},
        "baseline":{"onStart":"lookup-only"}}"#,
    )
    .unwrap();
    fs::write(r.root.join(".gitignore"), "one.dat\ntwo.dat\n").unwrap();
    for path in ["one.dat", "two.dat"] {
        fs::write(r.root.join(path), path).unwrap();
    }
    fs::write(
        r.root.join("x.test.mjs"),
        r#"import test from 'node:test'; import fs from 'node:fs';
        test('fresh',()=>{let second=fs.existsSync('../flag');
            fs.appendFileSync('../runs','x');
            fs.readFileSync(second?'two.dat':'one.dat');
            if(second)throw Error('fresh failure')});"#,
    )
    .unwrap();
    let runs = || fs::read_to_string(r.home.join("runs")).unwrap();
    let first = r.run(&["warmup"], 0);
    assert_eq!(runs(), "x");
    fs::write(r.home.join("flag"), "").unwrap();
    let second = r.run(&["warmup"], 1);
    assert_eq!(runs(), "xx");
    assert!(
        first.contains("one.dat") && !first.contains("two.dat"),
        "{first}"
    );
    assert!(
        second.contains("two.dat")
            && !second.contains("one.dat")
            && second.contains("fresh failure"),
        "{second}"
    );
}

#[test]
fn warmup_caps_reads_and_leaves_out_a_declared_ignored_path() {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "slow":{"include":["x.test.mjs"]}, "inputs":["data/00"],
        "baseline":{"onStart":"lookup-only"}}"#,
    )
    .unwrap();
    fs::write(r.root.join(".gitignore"), "data/\n").unwrap();
    fs::create_dir(r.root.join("data")).unwrap();
    for i in 0..53 {
        fs::write(r.root.join(format!("data/{i:02}")), "").unwrap();
    }
    fs::write(r.root.join("x.test.mjs"),r#"import t from 'node:test';import fs from 'node:fs';
        t('reads',()=>{for(let i=52;i>=0;i--)fs.readFileSync(`data/${String(i).padStart(2,'0')}`)})"#).unwrap();
    let out = r.run(&["warmup"], 0);
    assert!(
        out.contains("52 gitignored paths") && out.contains("and 2 more"),
        "{out}"
    );
    assert!(out.contains("data/01") && out.contains("data/50"), "{out}");
    assert!(
        !out.contains("data/00") && !out.contains("data/51"),
        "{out}"
    );
}

#[test]
fn no_files_cannot_prove_a_warmup_pass() {
    let r = Repo::new();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    let out = r.run(&["warmup"], 3);
    assert!(out.contains("listed no test files"), "{out}");
}

/// Inject the conflicting fact in the same commit, before any client can
/// see the close. A real pass at the same file key is already available.
#[test]
fn warmup_requires_its_own_completed_full_checkpoint_at_this_revision() {
    for (change, reason) in [
        ("revision=revision+1", "worktree changed"),
        ("end_state='abandoned'", "checkpoint was abandoned"),
        ("worktree_id='peer'", "checkpoint provenance changed"),
    ] {
        let r = Repo::new();
        r.run(&["warmup"], 0);
        let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
        db.execute_batch(&format!(
            "CREATE TRIGGER mismatch AFTER UPDATE OF end_state ON checkpoints
             WHEN OLD.end_state IS NULL AND NEW.end_state='completed' BEGIN
               UPDATE checkpoints SET {change} WHERE id=NEW.id;
             END;"
        ))
        .unwrap();
        let out = r.run(&["warmup"], 3);
        assert!(out.contains(reason), "{change}: {out}");
    }
}

#[test]
fn a_second_warmup_cannot_take_or_replace_the_first_receipt() {
    use squeal_daemon::{
        launch,
        socket::{Explicit, Refusal},
    };
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"}}"#).unwrap();
    fs::write(r.root.join("x.test.mjs"), r#"import t from 'node:test';import fs from 'node:fs';
        t('gate',async()=>{fs.appendFileSync('../runs','x');const end=Date.now()+30000;
        while(!fs.existsSync('../release') && Date.now()<end)await new Promise(r=>setTimeout(r,10));});"#).unwrap();
    let first = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .arg("warmup")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while !r.home.join("runs").exists() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(10));
    }
    let layout = r.layout().unwrap();
    let owner = socket::ping(&layout, end).unwrap();
    let stats = socket::call(&layout, &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let registration = launch::registration(&stats, &owner.incarnation, &id)
        .unwrap()
        .unwrap();
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    let revision = db
        .query_row(
            "SELECT revision FROM checkpoints WHERE end_state IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let asked = Request::Explicit {
        root: r.root.clone(),
        registration,
        action: Explicit::Warmup(revision),
    };
    let second = socket::call(&layout, &owner, &asked, end);
    fs::write(r.home.join("release"), "").unwrap();
    if !matches!(&second, Ok(Err(Refusal::Busy))) {
        r.stop();
    }
    let out = first.wait_with_output().unwrap();
    assert_eq!(second.unwrap().unwrap_err(), Refusal::Busy);
    assert!(out.status.success(), "{out:?}");
    r.run(&["warmup"], 0);
    assert_eq!(fs::read_to_string(r.home.join("runs")).unwrap(), "xx");
}

#[test]
fn a_tracked_read_is_clean_but_another_checkpoints_record_is_not_evidence() {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "slow":{"include":["x.test.mjs"]}, "observe":{"runtimeInputs":false}}"#,
    )
    .unwrap();
    fs::write(r.root.join("tracked.dat"), "data").unwrap();
    assert!(
        r.cmd("git")
            .args(["add", "tracked.dat"])
            .status()
            .unwrap()
            .success()
    );
    fs::write(
        r.root.join("x.test.mjs"),
        r#"import t from 'node:test';import fs from 'node:fs';
        t('reads',()=>{fs.readFileSync('tracked.dat')})"#,
    )
    .unwrap();
    let clean = "x.test.mjs read no ignored path";
    let own = r.run(&["warmup"], 0);
    assert!(own.contains(clean), "{own}");
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute_batch("CREATE TRIGGER replaced AFTER UPDATE OF end_state ON checkpoints BEGIN
        UPDATE meta SET value=replace(value,NEW.id,'another') WHERE key='ignored-reads:'||NEW.worktree_id;
        END;").unwrap();
    let other = r.run(&["warmup"], 0);
    assert!(
        other.contains("not observed by this warm-up") && !other.contains(clean),
        "{other}"
    );
}
