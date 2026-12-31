//! 032-726. The runs of node:test and Jest give records too, and a record that
//! never comes is not waited for without end.
use super::*;
use rusqlite::{Connection, OpenFlags};
use std::{path::PathBuf, process::Command};

const NODE: &str = "import test from 'node:test'; import {score} from './subject.js';";
const NODE_TEST: &str = r#""nodeTest":[{"name":"app","include":["*.check.mjs"]}]"#;
const CALLS: &str = "[0,1,2,3].map(score)";

/// `score_project` with these runners. Its Vitest file is gone.
fn runners(projects: &str) -> Repo {
    let repo = score_project();
    let root = &repo.root;
    fs::remove_file(root.join("x.test.mjs")).unwrap();
    let config = fs::read_to_string(root.join("squeal.config.json")).unwrap();
    let config = config.replacen('{', &format!("{{{projects},"), 1);
    fs::write(root.join("squeal.config.json"), config).unwrap();
    repo
}
pub(super) fn node_test(calls: &str) -> Repo {
    let repo = runners(NODE_TEST);
    let test = format!("{NODE} test('works',()=>{{{calls}}});");
    fs::write(repo.root.join("a.check.mjs"), test).unwrap();
    repo
}
fn jest() -> Repo {
    let repo = runners(r#""jest":[{"name":"kit","config":"jest.config.js"}]"#);
    let root = &repo.root;
    let tmp = root.with_file_name("tmp");
    fs::create_dir(&tmp).unwrap();
    let out = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .env("TMPDIR", tmp)
        .args(["--import", "tsx", "--input-type=module", "-e"])
        .arg(
            "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));",
        )
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    let install = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    symlink(
        install.join("node_modules/jest").canonicalize().unwrap(),
        root.join("node_modules/jest"),
    )
    .unwrap();
    let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
    write("package.json", r#"{"name":"kit","private":true}"#);
    write(
        "jest.config.js",
        "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.jest.js']};",
    );
    let subject = fs::read_to_string(root.join("subject.js")).unwrap();
    let subject = subject.replace("export function", "function");
    write(
        "subject.js",
        &format!("{subject}\nmodule.exports={{score}};"),
    );
    write("a.jest.js", &jest_file(""));
    repo
}
fn jest_file(calls: &str) -> String {
    format!("const {{score}}=require('./subject.js'); test('works',()=>{{{calls}}});")
}

fn crap(h: &Handle, fail: i64) {
    wait(|| {
        let p = h.last().unwrap().analysis[0];
        p.revision.is_some() && !p.pending && p.measures == Some([0, fail, 0])
    });
}
/// A store as an older version leaves it: no records, and results of this age.
pub(in crate::registration) fn aged(repo: &Repo, ms: i64) {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let open = |kind| Connection::open_with_flags(repo.scratch.database(kind).unwrap(), flags);
    open(StoreKind::Code)
        .unwrap()
        .execute_batch("DELETE FROM coverage; DELETE FROM meta WHERE key LIKE 'coverage:%'")
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let at = now.as_millis() as i64 - ms;
    let main = open(StoreKind::Main).unwrap();
    // A result is taken over only if its run ended at the same time.
    for sql in [
        "UPDATE results SET recorded_at=?",
        "UPDATE runs SET ended_at=?",
    ] {
        assert!(main.execute(sql, [at]).unwrap() > 0);
    }
    // With another time, the last state proves nothing. The result does.
    main.execute("DELETE FROM main.known_states", []).unwrap();
}
pub(in crate::registration) fn unknown(repo: &Repo) -> bool {
    writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.query_row(
            r#"SELECT count(*)=1 FROM meta WHERE key LIKE 'coverage:%'
               AND json_extract(value,'$.files."subject.js".cause')='no-record'
               AND json_extract(value,'$.files."subject.js".runners') IS NULL"#,
            [],
            |r| r.get(0),
        )
    })
    .unwrap()
}

/// The file loads the function and does not call it. Then it does.
fn a_function_nobody_calls(repo: Repo, file: &str, calls: &str) {
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let key = current(&h, 0);
    crap(&h, 1);
    assert_eq!(keys(&repo), [key]);
    assert_eq!(summaries(&repo, "judged", None), 1);
    fs::write(repo.root.join(file), calls).unwrap();
    current(&h, 1);
    crap(&h, 0);
    let stats = h.last().unwrap().coverage;
    assert_eq!((stats.commits, stats.drops), (2, 0), "{stats:?}");
    assert_eq!(keys(&repo).len(), 2);
    cleaned(h.temp());
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_function_that_node_test_loads_and_never_calls_is_reported() {
    let calls = format!("{NODE} test('works',()=>{{{CALLS}}});");
    a_function_nobody_calls(node_test(""), "a.check.mjs", &calls);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_function_that_jest_loads_and_never_calls_is_reported() {
    a_function_nobody_calls(jest(), "a.jest.js", &jest_file(CALLS));
}

/// The record of the Vitest file proves every line. It counts only once the
/// other file that loads the source has a record too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_source_that_vitest_and_node_test_load_keeps_the_result_of_vitest() {
    let repo = node_test("");
    let test = format!(
        "import {{it}} from 'vitest'; import {{score}} from './subject.js'; it('works',()=>{{{CALLS}}});"
    );
    fs::write(repo.root.join("x.test.mjs"), test).unwrap();
    let package = r#"{"type":"module","devDependencies":{"vitest":"*"}}"#;
    fs::write(repo.root.join("package.json"), package).unwrap();
    fs::write(repo.root.join("node_modules/.package-lock.json"), "{}").unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| keys(&repo).len() == 2);
    wait(|| summaries(&repo, "judged", None) == 1);
    crap(&h, 0);
    assert!(!h.retire(end()).unwrap().failed);
}

/// A preload runs in the process of each file, so each file loads what it does.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_source_of_a_node_test_preload_is_loaded_by_each_file() {
    let repo = runners(
        r#""nodeTest":[{"name":"app","argv":["--import","./setup.mjs"],"include":["*.check.mjs"]}]"#,
    );
    let write = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
    write(
        "setup.mjs",
        "import {score} from './subject.js'; globalThis.score=score;",
    );
    // This one loads it by itself too, and calls nothing.
    write("a.check.mjs", &format!("{NODE} test('works',()=>{{}});"));
    let other =
        "import test from 'node:test'; test('works',()=>{[0,1,2,3].map(globalThis.score)});";
    write("b.check.mjs", other);
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| keys(&repo).len() == 2);
    wait(|| summaries(&repo, "judged", None) == 1);
    crap(&h, 0);
    assert!(!h.retire(end()).unwrap().failed);
}

/// An older version kept no record of node:test. The result stays, so the file
/// does not run, and its source is unknown until it does.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_old_result_without_a_record_is_not_waited_for() {
    let repo = node_test("");
    let start = |pool: &squeal_daemon::registration::Owners| {
        let h = pool.start(settings(&repo.root)).unwrap();
        current(&h, 0);
        h
    };
    let (pool, _) = single_slot(&repo);
    let h = start(&pool);
    wait(|| {
        !h.last().unwrap().coverage.pending && h.last().unwrap().analysis[0].revision.is_some()
    });
    assert!(!h.retire(end()).unwrap().failed);
    aged(&repo, 60_000);
    let h = start(&pool);
    wait(|| unknown(&repo));
    assert!(!h.retire(end()).unwrap().failed);
    // Of this one, the record could still come. Nothing but time moves then.
    aged(&repo, 33_000);
    let h = start(&pool);
    wait(|| summaries(&repo, "pending", Some("record")) == 1);
    // It is no work that a checkpoint would wait for.
    wait(|| {
        let p = h.last().unwrap().analysis[0];
        p.wake_at.is_some() && !p.pending
    });
    wait(|| unknown(&repo));
    assert_eq!(runs(&repo), 1);
    // The next run gives it.
    let text = format!("{NODE} test('works',()=>{{}});\n// newer");
    fs::write(repo.root.join("a.check.mjs"), text).unwrap();
    crap(&h, 1);
    assert_eq!(summaries(&repo, "judged", None), 1);
    assert!(!h.retire(end()).unwrap().failed);
}

const HOLDS: &str = "import {it} from 'vitest'; import {existsSync,writeFileSync} from 'node:fs';
    import './subject.js'; it('works',async()=>{ if(!existsSync('../hold')) return;
    writeFileSync('../inside',''); while(!existsSync('../go')) await new Promise(r=>setTimeout(r,10)); });";

/// `x` changes while it runs beside `y`, and `ends` says when.
fn x_changes_while_it_runs(y: &str, ends: impl Fn(&Repo, &Handle)) {
    let repo = score_project();
    let near = |name: &str| repo.root.with_file_name(name);
    for (name, text) in [("x.test.mjs", HOLDS), ("y.test.mjs", y)] {
        fs::write(repo.root.join(name), text).unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    // The keys of both, once both are current.
    let all_current = |rev| {
        let mut now = vec![];
        wait(|| {
            let s = h.status(true, end()).unwrap();
            let files = s.detail.unwrap().files;
            now = files.iter().map(|f| f.key.clone()).collect();
            s.observation.revision == rev && files.len() == 2 && files.iter().all(|f| f.current)
        });
        now
    };
    let mut expected = all_current(0);
    fs::write(near("hold"), "").unwrap();
    let text = fs::read_to_string(repo.root.join("subject.js")).unwrap();
    fs::write(repo.root.join("subject.js"), format!("{text}\n// newer")).unwrap();
    wait(|| near("inside").exists());
    // The source waits for the run, not for a record.
    wait(|| summaries(&repo, "pending", Some("run")) == 1);
    ends(&repo, &h);
    expected.extend(all_current(2));
    expected.sort();
    // Two at first, one of the run that `x` left, one of the changed file.
    // None of `x` as it was in that run.
    let kept = || {
        let mut kept = keys(&repo);
        kept.sort();
        kept
    };
    wait(|| kept().len() >= expected.len());
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(kept(), expected);
}
fn change(repo: &Repo, h: &Handle, text: &str) {
    fs::write(repo.root.join("x.test.mjs"), text).unwrap();
    wait(|| h.status(false, end()).unwrap().observation.revision == 2);
}

/// One of two files changes while both run. The run goes on for the other one.
/// What it measured of the changed file is not kept for the old text.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_changed_while_it_ran_gives_no_record() {
    x_changes_while_it_runs(HOLDS, |repo, h| {
        change(repo, h, &format!("{HOLDS}\n// newer"));
        fs::write(repo.root.with_file_name("go"), "").unwrap();
    });
}

/// The other one had ended, so the run is cut. Its result is current and it
/// does not run again: without this record, its source would stay unknown.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_ended_before_its_run_was_cut_keeps_its_record() {
    let quick = "import {it} from 'vitest'; import {existsSync,writeFileSync} from 'node:fs';
        import './subject.js'; it('works',()=>{ if(existsSync('../hold')) writeFileSync('../ended',''); });";
    x_changes_while_it_runs(quick, |repo, h| {
        wait(|| repo.root.with_file_name("ended").exists());
        change(
            repo,
            h,
            "import {it} from 'vitest'; import './subject.js'; it('works',()=>{});",
        );
    });
}

/// Only the files that the run itself wrote, at the place where its runner
/// writes them, are taken over.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_payload_of_node_test_at_another_place_is_not_taken() {
    let outside = "const out=process.cwd()+'/../outside.json';";
    for transform in [
        "fs.unlinkSync(file.payload); fs.symlinkSync(out, file.payload);",
        "file.payload=out;",
        "const up=file.payload.split('/node-test/')[0]; fs.copyFileSync(out,up+'/a.json'); file.payload=up+'/a.json';",
        "file.payload=file.payload.replace(/[^/]+$/,'../../../../outside.json');",
        "const up=file.payload.split('/node-test/')[0]; fs.copyFileSync(out,up+'/a.json'); for(const d of ['jest','cov'])fs.mkdirSync(up+'/'+d); file.payload=up+'/jest/../cov/../a.json';",
        "file.payload=file.payload.replace('/.writer-run-','/.writer-run-0');",
        "file.ownRoot='/';",
    ] {
        let repo = node_test("");
        let s = local_bundle(&repo);
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
        symlink(dist.join("node-test"), s.home.join("dist/node-test")).unwrap();
        let target = s.home.join("outside.json");
        fs::write(&target, r#"{"result":[]}"#).unwrap();
        rewrite(&s, &format!("{outside}{transform}"));
        let (pool, _) = single_slot(&repo);
        let h = pool.start(s).unwrap();
        current(&h, 0);
        wait(|| h.last().unwrap().coverage.drops > 0);
        let done = h.last().unwrap().coverage;
        assert_eq!(
            (done.helpers, done.commits, done.drops),
            (0, 0, 1),
            "{transform}"
        );
        assert!(keys(&repo).is_empty());
        assert!(!h.retire(end()).unwrap().failed);
        assert_eq!(fs::read_to_string(target).unwrap(), r#"{"result":[]}"#);
    }
}
