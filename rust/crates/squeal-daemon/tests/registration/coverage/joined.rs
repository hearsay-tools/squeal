//! 032-726. Runs that end while a helper is busy share the next one, and none
//! of them loses its record.
use super::*;
use rusqlite::types::FromSql;

/// The first helper waits for `release`. One that gets a job number `ends` ends there.
fn held(repo: &Repo, ends: usize) -> Settings {
    let s = local_bundle(repo);
    let local = s.home.join("dist");
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
    symlink(dist.join("node-test"), local.join("node-test")).unwrap();
    let map = local.join("cli/coverage-map.mjs");
    fs::rename(&map, map.with_file_name("map.mjs")).unwrap();
    let gate = r#"
        import {existsSync,writeFileSync} from 'node:fs';
        import {parentPort} from 'node:worker_threads';
        writeFileSync('../started', String(process.pid));
        while(!existsSync('../release')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
        parentPort.on('message', ({type,id})=>{ if(type==='job'&&id===ENDS) process.exit(1); });
        await import('./map.mjs');
    "#;
    fs::write(map, gate.replace("ENDS", &ends.to_string())).unwrap();
    s
}
pub(super) fn node_tests(files: usize) -> Repo {
    let repo = every_runner::node_test("");
    for i in 1..files {
        let text = format!("import test from 'node:test'; test('works',()=>{{}}); // {i}");
        fs::write(repo.root.join(format!("n{i}.check.mjs")), text).unwrap();
    }
    repo
}
fn all<T: FromSql>(repo: &Repo, kind: StoreKind, sql: &str) -> Vec<(T, i64)> {
    writer::snapshot(&repo.scratch, kind, |tx| {
        tx.prepare(sql)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    })
    .unwrap()
}
/// Every file has run while the first helper waits. Then it goes on.
fn behind_the_first(files: usize, ends: usize) -> (Repo, u64) {
    let repo = node_tests(files);
    let (pool, _) = single_slot(&repo);
    let h = pool.start(held(&repo, ends)).unwrap();
    started(&repo);
    wait(|| {
        let s = h.status(true, end()).unwrap();
        s.detail
            .is_some_and(|d| d.files.len() == files && d.files.iter().all(|f| f.current))
    });
    assert_eq!(runs(&repo), files as i64);
    let waits = h.last().unwrap().coverage;
    assert!(waits.pending && waits.helpers == 1, "{waits:?}");
    fs::write(repo.root.with_file_name("release"), "").unwrap();
    wait(|| !h.last().unwrap().coverage.pending);
    let done = h.last().unwrap().coverage;
    assert_eq!((done.drops, keys(&repo).len()), (0, files), "{done:?}");
    cleaned(h.temp());
    assert!(!h.retire(end()).unwrap().failed);
    (repo, done.helpers)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn each_run_that_waits_for_the_helper_gets_its_record() {
    let (repo, helpers) = behind_the_first(8, usize::MAX);
    assert_eq!(helpers, 2);
    // Each has the time of its own run, not of the helper that they share.
    let records = "SELECT result_key,recorded_at FROM coverage ORDER BY 1";
    let results = "SELECT DISTINCT key,recorded_at FROM results ORDER BY 1";
    assert_eq!(
        all::<String>(&repo, StoreKind::Code, records),
        all::<String>(&repo, StoreKind::Main, results)
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn at_most_25_runs_share_a_helper() {
    assert_eq!(behind_the_first(28, usize::MAX).1, 3);
}

/// Not even one that would take the others with it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn runs_whose_shared_helper_fails_are_mapped_alone() {
    assert_eq!(behind_the_first(5, 1).1, 1 + 1 + 4);
}

/// The helper gets the code of a Vitest file with its run. Two runs of one
/// file with two texts, in one helper: the same bytes as with one helper each.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_source_with_another_text_in_the_same_helper_keeps_its_own() {
    let records = |together: bool| {
        let repo = score_project();
        let (pool, _) = single_slot(&repo);
        let s = if together {
            held(&repo, usize::MAX)
        } else {
            settings(&repo.root)
        };
        let h = pool.start(s).unwrap();
        let mapped = || wait(|| !h.last().unwrap().coverage.pending);
        let source = fs::read_to_string(repo.root.join("subject.js")).unwrap();
        for rev in 0..3 {
            if rev > 0 {
                let text = format!("{}{source}", "// moved\n".repeat(rev));
                fs::write(repo.root.join("subject.js"), text).unwrap();
            }
            current(&h, rev as i64);
            if !together {
                mapped();
            }
        }
        fs::write(repo.root.with_file_name("release"), "").unwrap();
        mapped();
        let done = h.last().unwrap().coverage;
        let helpers = if together { 2 } else { 3 };
        assert_eq!((done.helpers, done.drops), (helpers, 0), "{done:?}");
        assert!(!h.retire(end()).unwrap().failed);
        let sql = "SELECT record,0 FROM coverage ORDER BY recorded_at";
        let parts = "SELECT hash,id FROM coverage_parts ORDER BY id";
        (
            all::<Vec<u8>>(&repo, StoreKind::Code, sql),
            all::<String>(&repo, StoreKind::Code, parts),
        )
    };
    let alone = records(false);
    assert_eq!(alone.0.len(), 3);
    assert_eq!(records(true), alone);
}

/// Its record could be one of those that still wait for the helper. So a
/// result of any age waits too, until the helper has nothing left.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_old_result_waits_for_its_record_while_a_helper_is_busy() {
    let repo = every_runner::node_test("");
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    current(&h, 0);
    wait(|| !h.last().unwrap().coverage.pending && !keys(&repo).is_empty());
    assert!(!h.retire(end()).unwrap().failed);
    every_runner::aged(&repo, 60_000);
    let other = "import test from 'node:test'; test('works',()=>{});";
    fs::write(repo.root.join("b.check.mjs"), other).unwrap();
    let h = pool.start(held(&repo, usize::MAX)).unwrap();
    started(&repo);
    wait(|| summaries(&repo, "pending", Some("record")) == 1);
    assert!(h.last().unwrap().coverage.pending);
    fs::write(repo.root.with_file_name("release"), "").unwrap();
    wait(|| every_runner::unknown(&repo));
    assert_eq!(runs(&repo), 2);
    assert!(!h.retire(end()).unwrap().failed);
}
