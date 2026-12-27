//! Real Vitest and provider, with barriers only at the bundled Worker boundary.
use super::*;
use squeal_daemon::{registration::Handle, socket::Settings, writer};
use squeal_store::{StoreKind, layout::worktree_id_for};
use std::{fs, os::unix::fs::symlink, path::Path};

pub(super) mod every_runner;
mod joined;
mod paced;

const PASS: &str = "import {it} from 'vitest'; it('works',()=>{});";
fn project() -> Repo {
    Repo::init(|root| {
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        symlink(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../node_modules/vitest")
                .canonicalize()
                .unwrap(),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        fs::write(
            root.join("squeal.config.json"),
            r#"{
            "baseline":{"onStart":"lookup-then-run-missing"},"observe":{"runtimeInputs":false},
            "coverage":{"enabled":true},"lint":{"enabled":false},"complexity":{"enabled":true}
        }"#,
        )
        .unwrap();
        fs::write(root.join("x.test.mjs"), PASS).unwrap();
    })
}
fn local_bundle(repo: &Repo) -> Settings {
    let mut s = settings(&repo.root);
    let dist = s
        .bundle
        .canonicalize()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let local = s.home.join("dist");
    for name in [
        "cli/squeal.mjs",
        "coverage/provider.mjs",
        "cli/coverage-map.mjs",
    ] {
        fs::create_dir_all(local.join(name).parent().unwrap()).unwrap();
        fs::copy(dist.join(name), local.join(name)).unwrap();
    }
    s.bundle = local.join("cli/squeal.mjs");
    s
}
fn gated(repo: &Repo) -> Settings {
    let mut s = local_bundle(repo);
    let local = s.home.join("dist");
    s.env.insert("EXPECTED_NODE".into(), s.node.clone().into());
    fs::rename(
        local.join("cli/coverage-map.mjs"),
        local.join("cli/map.mjs"),
    )
    .unwrap();
    fs::write(local.join("cli/coverage-map.mjs"),r#"
        import {existsSync,writeFileSync} from 'node:fs';
        import {parentPort} from 'node:worker_threads';
        if(process.execPath!==process.env.EXPECTED_NODE) throw Error('wrong Node');
        if(existsSync('../started')) {
            parentPort.once('message', ({id})=>parentPort.postMessage({id,type:'error',message:'forced drop'}));
        } else {
            writeFileSync('../started', String(process.pid));
            while(!existsSync('../release')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
            await import('./map.mjs');
        }
    "#).unwrap();
    s
}
fn current(h: &Handle, rev: i64) -> String {
    let mut key = None;
    wait(|| {
        let s = h.status(true, end()).unwrap();
        if s.observation.revision == rev
            && let Some(file) = s.detail.unwrap().files.first().filter(|f| f.current)
        {
            key = Some(file.key.clone());
            return true;
        }
        false
    });
    key.unwrap()
}
fn keys(repo: &Repo) -> Vec<String> {
    writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.prepare("SELECT result_key FROM coverage WHERE provider_version=4")?
            .query_map([], |r| r.get(0))?
            .collect()
    })
    .unwrap()
}
fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}
fn started(repo: &Repo) -> rustix::process::Pid {
    let path = repo.root.with_file_name("started");
    wait(|| fs::read_to_string(&path).is_ok_and(|s| !s.is_empty()));
    rustix::process::Pid::from_raw(fs::read_to_string(path).unwrap().parse().unwrap()).unwrap()
}
fn cleaned(path: &Path) {
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(
            !name.starts_with("registration-")
                && !(name.starts_with("coverage-") && name.ends_with(".json")),
            "{}",
            entry.path().display()
        );
        if entry.file_type().unwrap().is_dir() {
            cleaned(&entry.path());
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn later_edit_cannot_rebind_the_held_record_and_mapper_error_never_replays_main() {
    let repo = project();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(gated(&repo)).unwrap();
    let pid = started(&repo);
    let old = current(&h, 0);
    assert!(keys(&repo).is_empty());
    assert_eq!(runs(&repo), 1);
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}\n// newer")).unwrap();
    let newer = current(&h, 1);
    assert_ne!(old, newer);
    assert!(keys(&repo).is_empty());
    let held = h.last().unwrap().coverage;
    assert!(held.pending && held.helpers == 1, "{held:?}");
    fs::write(repo.root.with_file_name("release"), "").unwrap();
    wait(|| !h.last().unwrap().coverage.pending);
    let done = h.last().unwrap().coverage;
    assert_eq!((done.helpers, done.commits, done.drops), (2, 1, 1));
    assert_eq!(keys(&repo), [old]);
    assert_eq!(current(&h, 1), newer);
    assert_eq!(runs(&repo), 2);
    assert_eq!(repo.writer.stats().failures, 0);
    assert_eq!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    );
    cleaned(h.temp());
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn dropping_registration_stops_and_reaps_the_stuck_mapper() {
    let repo = project();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(gated(&repo)).unwrap();
    let pid = started(&repo);
    rustix::process::test_kill_process(pid).unwrap();
    assert!(h.last().unwrap().coverage.pending);
    let exit = h.retire(end()).unwrap();
    assert!(!exit.failed && !exit.cleanup_failed);
    assert!(!h.temp().exists());
    assert_eq!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    );
    assert!(keys(&repo).is_empty());
    assert_eq!(runs(&repo), 1);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn failed_code_transaction_drops_only_the_sidecar() {
    use rusqlite::OpenFlags as Flags;
    let repo = project();
    let db = rusqlite::Connection::open_with_flags(
        repo.scratch.database(StoreKind::Code).unwrap(),
        Flags::SQLITE_OPEN_READ_WRITE | Flags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap();
    // Exhaust only the scratch parts table's AUTOINCREMENT range. The
    // existing schema still validates, so the real Code job rolls back.
    db.execute_batch(
        "INSERT INTO sqlite_sequence(name,seq) VALUES('coverage_parts',9223372036854775807)",
    )
    .unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let key = current(&h, 0);
    wait(|| !h.last().unwrap().coverage.pending);
    let done = h.last().unwrap().coverage;
    assert_eq!((done.helpers, done.commits, done.drops), (1, 0, 1));
    assert_eq!(current(&h, 0), key);
    assert_eq!(runs(&repo), 1);
    assert_eq!(repo.writer.stats().failures, 0);
    assert!(keys(&repo).is_empty());
    assert_eq!(
        db.query_row("SELECT count(*) FROM coverage_parts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    cleaned(h.temp());
    assert!(!h.retire(end()).unwrap().failed);
}

// Change only the wire form. Use the same Vitest host, provider and Worker.
fn rewrite(s: &Settings, transform: &str) {
    fs::rename(&s.bundle, s.bundle.with_file_name("original.mjs")).unwrap();
    fs::write(
        &s.bundle,
        format!(
            r#"
        import * as fs from 'node:fs';
        const prefix='\u0001squeal-runner-host ';
        const write=process.stdout.write.bind(process.stdout);
        process.stdout.write=(chunk,...args)=>{{
            if(String(chunk).startsWith(prefix)) {{
                const frame=JSON.parse(String(chunk).slice(prefix.length));
                if(frame.ev==='coverage') {{
                    const run=frame.run, file=run.files[0];
                    {transform}
                    chunk=prefix+JSON.stringify(frame)+'\n';
                }}
            }}
            return write(chunk,...args);
        }};
        await import('./original.mjs');
    "#
        ),
    )
    .unwrap();
}

fn score_project() -> Repo {
    let repo = project();
    fs::write(repo.root.join("subject.js"), "export function score(x){\nif(x===0)return 0;\nif(x===1)return 1;\nif(x===2)return 2;\nreturn 3;\n}").unwrap();
    fs::write(repo.root.join("x.test.mjs"), "import {it} from 'vitest'; import {score} from './subject.js'; it('works',()=>{score(0)});").unwrap();
    fs::write(
        repo.root.join("squeal.config.json"),
        r#"{
        "baseline":{"onStart":"lookup-then-run-missing"},"observe":{"runtimeInputs":false},
        "coverage":{"enabled":true,"untested":false},"lint":{"enabled":false},
        "complexity":{"enabled":true,"threshold":20,"include":["subject.js"]},
        "crap":{"enabled":true,"threshold":4}
    }"#,
    )
    .unwrap();
    repo
}

fn summaries(repo: &Repo, state: &str, reason: Option<&str>) -> i64 {
    writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.query_row(
            r#"SELECT count(*) FROM meta WHERE key LIKE 'coverage:%'
               AND json_extract(value,'$.files."subject.js".state')=?
               AND json_extract(value,'$.files."subject.js".reason') IS ?"#,
            rusqlite::params![state, reason],
            |r| r.get(0),
        )
    })
    .unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn warm_sibling_rejudges_shared_coverage_even_while_quiet() {
    for quiet in [false, true] {
        let repo = score_project();
        crate::common::git(&repo.root, &["add", "."]);
        crate::common::git(&repo.root, &["commit", "-qm", "score"]);
        let peer = repo.linked();
        symlink(
            repo.root
                .join("node_modules/vitest")
                .canonicalize()
                .unwrap(),
            peer.join("node_modules/vitest"),
        )
        .unwrap();
        let pool = if quiet {
            owners(&repo)
        } else {
            single_slot(&repo).0
        };
        let mut s = gated(&repo);
        let a = pool.start(s.clone()).unwrap();
        started(&repo);
        let key = current(&a, 0);
        s.root = peer;
        let b = pool.start(s).unwrap();
        let inherited = b
            .refresh(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .remove(0);
        assert!(inherited.current);
        assert_eq!(inherited.key, key);
        assert_eq!(
            inherited.known.unwrap().run.worktree,
            worktree_id_for(&repo.root).unwrap()
        );
        wait(|| summaries(&repo, "pending", Some("record")) == 2);
        if quiet {
            wait(|| b.last().unwrap().quiet);
        }
        assert!(keys(&repo).is_empty());
        assert_eq!(runs(&repo), 1);
        fs::write(repo.root.with_file_name("release"), "").unwrap();
        // No API call wakes B. Even its parked Code lane must see A's commit.
        for h in [&a, &b] {
            wait(|| h.last().unwrap().analysis[0].measures == Some([0, 1, 0]));
            let obs = h.last().unwrap();
            assert_eq!((obs.revision, obs.analysis[0].fail), (0, 1));
        }
        assert_eq!(summaries(&repo, "judged", None), 2);
        assert_eq!(b.last().unwrap().quiet, quiet);
        let fresh = b.refresh(true, end()).unwrap();
        assert_eq!(fresh.observation.revision, 0);
        assert!(fresh.detail.unwrap().files[0].current);
        assert_eq!(keys(&repo), [key]);
        assert_eq!(runs(&repo), 1);
        assert!(!b.retire(end()).unwrap().failed);
        assert!(!a.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn legacy_sources_rejudge_after_main_and_complexity_settle_without_a_revision() {
    let repo = score_project();
    let s = gated(&repo);
    rewrite(
        &s,
        "file.sources=run.tables[file.table]; delete file.table; delete run.tables;",
    );
    let (pool, _) = single_slot(&repo);
    let h = pool.start(s).unwrap();
    started(&repo);
    let key = current(&h, 0);
    // 'record', not 'run': the analysis lane has consumed the committed
    // test result already. Only the sidecar commit can change its input.
    wait(|| {
        writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
            tx.query_row(
                r#"SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'coverage:%'
               AND json_extract(value,'$.files."subject.js".reason')='record')
            AND EXISTS(SELECT 1 FROM states WHERE measure='complexity' AND outcome='pass')"#,
                [],
                |r| r.get(0),
            )
        })
        .unwrap()
    });
    assert!(keys(&repo).is_empty());
    fs::write(repo.root.with_file_name("release"), "").unwrap();
    wait(|| h.last().unwrap().analysis[0].measures == Some([0, 1, 0]));
    assert_eq!(keys(&repo), [key]);
    assert_eq!(h.last().unwrap().revision, 0);
    assert_eq!(runs(&repo), 1);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn payload_link_is_not_followed_or_sent_to_node() {
    let repo = project();
    let s = local_bundle(&repo);
    let target = s.home.join("outside");
    fs::write(&target, r#"{"result":[]}"#).unwrap();
    rewrite(
        &s,
        "fs.unlinkSync(file.payload); fs.symlinkSync(process.cwd()+'/../outside', file.payload);",
    );
    let (pool, _) = single_slot(&repo);
    let h = pool.start(s).unwrap();
    current(&h, 0);
    let done = h.last().unwrap().coverage;
    assert_eq!((done.helpers, done.commits, done.drops), (0, 0, 1));
    assert!(keys(&repo).is_empty());
    cleaned(h.temp());
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(fs::read_to_string(target).unwrap(), r#"{"result":[]}"#);
}
