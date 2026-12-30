//! 032-1176. Paired logical-write measurement. No physical WAL claim.
//! Copy this test unchanged onto beta.255 for the before leg. Test files are
//! held, so only one shared-module edit's publication is counted.
use crate::registration::faults::fixture::journal as fixture;
use fixture::*;
use squeal_daemon::{
    journal::queue::Request,
    writer::{Effect, Job, Priority},
};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

/// A partial page is not the measured edit. Advance through its final ACK.
fn publication(journal: &mut squeal_daemon::journal::Journal, after: Option<i64>) {
    let began = Instant::now();
    loop {
        assert!(began.elapsed() < Duration::from_secs(120));
        if journal.engine().pending().is_none() {
            journal.sync_shared().unwrap();
        }
        journal.engine_mut().step(1, 1000).unwrap();
        assert!(journal.engine().control().problem.is_none());
        journal.poll(1000).unwrap();
        let c = journal.engine().control();
        if c.ready
            && !journal.engine().partial_inventory()
            && journal.engine().pending().is_none()
            && after.is_none_or(|rev| c.revision > rev)
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn audit(repo: &Repo) {
    let job = Job::journal("audit", Priority::Ledger, |tx, _| {
        tx.execute_batch("CREATE TEMP TABLE writes(tab TEXT,op TEXT,bytes INTEGER,k TEXT)")?;
        let tables = tx.prepare("SELECT name FROM main.sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")?
            .query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for table in tables {
            let quoted = format!("\"{table}\"");
            let cols = tx
                .prepare(&format!("PRAGMA main.table_info({quoted})"))?
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for op in ["INSERT", "UPDATE", "DELETE"] {
                let prefix = if op == "DELETE" { "OLD" } else { "NEW" };
                let bytes = cols
                    .iter()
                    .map(|c| format!("coalesce(length(CAST({prefix}.\"{c}\" AS BLOB)),0)"))
                    .collect::<Vec<_>>()
                    .join("+");
                let key = if table == "meta" {
                    format!("{prefix}.key")
                } else {
                    "''".into()
                };
                tx.execute_batch(&format!(
                    "CREATE TEMP TRIGGER \"audit_{table}_{op}\" AFTER {op} ON main.{quoted}
                    BEGIN INSERT INTO writes VALUES('{table}','{op}',{bytes},{key}); END;"
                ))?;
            }
        }
        Ok(((), Effect::Settlement))
    });
    Request::new(job).wait(&repo.writer).unwrap();
}

fn report(repo: &Repo, edit: usize, began: Instant) {
    let job = Job::journal("audit", Priority::Ledger, move |tx, _| {
        let mut rows = vec![];
        let mut stmt = tx.prepare(
            "SELECT tab,op,count(*),sum(bytes) FROM writes GROUP BY tab,op ORDER BY tab,op",
        )?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (tab, op, count, bytes) = row?;
            rows.push(squeal_json::array![tab, op, count, bytes]);
        }
        let (count,bytes): (i64,i64) = tx.query_row("SELECT count(*),coalesce(sum(bytes),0) FROM writes WHERE tab='meta' AND k LIKE 'rekeyed.%'", [], |r| Ok((r.get(0)?,r.get(1)?)))?;
        let files: i64 = tx.query_row("SELECT count(*) FROM meta,json_each(meta.value) WHERE meta.key LIKE 'rekeyed.%' AND instr(json_each.key,char(0))>0", [], |r| r.get(0))?;
        eprintln!(
            "LOGICAL_EDIT {}",
            squeal_json::object! {"edit"=>edit as i64,"files"=>files,"attribution_rows"=>count,"attribution_bytes"=>bytes,"all_writes"=>rows,"publication_ms"=>began.elapsed().as_secs_f64()*1000.}
        );
        if std::env::var_os("EXPECT_NATIVE_EDIT").is_some() {
            assert_eq!((count, files), (1, 2600));
        }
        tx.execute("DELETE FROM writes", [])?;
        Ok(((), Effect::Settlement))
    });
    Request::new(job).wait(&repo.writer).unwrap();
}

#[test]
#[ignore = "paired measurement: requires Node executables; run in isolated CI"]
fn ten_attended_edits_of_2600_files() {
    let repo = Repo::live("import './shared.mjs';", false);
    fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
    fs::write(repo.root.join("shared.mjs"), "export const value = 0;").unwrap();
    for i in 0..2600 {
        fs::write(
            repo.root.join(format!("t{i:04}.test.mjs")),
            "import './shared.mjs';\nimport test from 'node:test';\ntest('ok',()=>{});",
        )
        .unwrap();
    }
    let mut journal = repo.start("cost");
    journal.engine_mut().hold_until(Some(u64::MAX));
    publication(&mut journal, None);
    let id = journal.engine().worktree().to_owned();
    let job = Job::journal("session", Priority::Ledger, move |tx, _| {
        tx.execute(
            "INSERT INTO consumers VALUES (?,'cost','main',1,1,NULL)",
            [&id],
        )?;
        Ok(((), Effect::Settlement))
    });
    Request::new(job).wait(&repo.writer).unwrap();
    audit(&repo);
    // Empty the audit before the first measured edit.
    let job = Job::journal("audit", Priority::Ledger, |tx, _| {
        tx.execute("DELETE FROM writes", [])?;
        Ok(((), Effect::Settlement))
    });
    Request::new(job).wait(&repo.writer).unwrap();
    for edit in 1..=10 {
        fs::write(
            repo.root.join("shared.mjs"),
            format!("export const value = {edit};"),
        )
        .unwrap();
        let before = journal.engine().control().revision;
        journal.engine_mut().reconcile();
        let began = Instant::now();
        publication(&mut journal, Some(before));
        report(&repo, edit, began);
    }
    journal.retire().unwrap();
}
