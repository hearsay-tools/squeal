//! cargo test --locked --release -p squeal-daemon --features dev-harness --test store_and_engine
//! results::legacy_steps::timing::takeover -- --ignored --nocapture
//! Copy this module and its `mod timing;` declaration to time an older revision.
use super::{NOTE, PROOFS, count, history, many};
use std::time::Instant;

// Keep x.js, its failure and its original run. Put the passing files into
// tiers of eight, four interleaved runs, or one large run.
fn sample(files: usize, layout: &str, per_run: usize) {
    let (repo, wt) = many(files - 1);
    let mut db = repo.fault_db();
    let group = match layout {
        "tiers" => "(n-1)/8",
        "mixed" => "n%4",
        "wide" => "0",
        _ => unreachable!(),
    };
    db.execute_batch(&format!(
        "CREATE TEMP TABLE batches AS SELECT project,path,printf('batch-%d',{group}) AS batch
         FROM (SELECT project,path,row_number() OVER (ORDER BY path) AS n FROM test_file_keys WHERE path!='x.js');
         CREATE UNIQUE INDEX lookup ON batches(path);
         UPDATE runs SET test_files='[{{\"project\":\"p\",\"path\":\"x.js\"}}]';
         INSERT INTO runs SELECT batch,worktree_id,revision,json_group_array(json_object('project',project,'path',path)),
            checkpoint_id,log_dir,started_at,ended_at,end_state FROM runs,batches GROUP BY batch;
         UPDATE results SET run_id=batch FROM checks JOIN batches ON test_path=path WHERE checks.id=results.check_id;"
    )).unwrap();
    let mut bytes = 0;
    if per_run > 0 {
        let map = (0..1024)
            .map(|i| {
                let entries = (0..per_run)
                    .map(|j| {
                        format!(
                            r#""p\u0000test/m{}.test.js":"build-machine""#,
                            (i + j) % files
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(r#""00000000-0000-4000-8000-{i:012}":{{{entries}}}"#)
            })
            .collect::<Vec<_>>()
            .join(",");
        let value = format!("{{{map}}}");
        bytes = value.len();
        db.execute("INSERT INTO meta VALUES ('failed-run-remotes',?)", [value])
            .unwrap();
    }
    let start = Instant::now();
    let journal = repo.start("takeover");
    let elapsed = start.elapsed();
    assert_eq!(count(&db, PROOFS), files as i64);
    assert_eq!(count(&db, NOTE), 0);
    assert_eq!(history(&mut db, &wt).len(), files);
    journal.retire().unwrap();
    println!("{files} {layout} {bytes} {} us", elapsed.as_micros());
}

#[test]
#[ignore = "manual release measurement of Journal::start, not CLI wall time"]
fn takeover() {
    for (files, layout, per_run) in [
        (8, "tiers", 0),
        (500, "tiers", 0),
        (500, "tiers", 1),
        (2000, "tiers", 0),
        (2000, "wide", 0),
        (2000, "mixed", 0),
        (2000, "tiers", 8),
        (2000, "tiers", 32),
    ] {
        sample(files, layout, per_run);
    }
}
